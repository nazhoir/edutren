//! Registry catalog from manifests, the dependency resolver,
//! and cross-instance cache invalidation through `LISTEN/NOTIFY`.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is not set.

mod common;

use edutren_core::tenant::{self, TenantContext};
use std::time::{Duration, Instant};

use edutren_core::db::create_pg_pool;
use edutren_core::registry::{ModuleRegistry, ScopeType};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("registri modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 4).await.expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

async fn actor(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Admin Uji Modul', 'x')",
    )
    .bind(id)
    .bind(format!("modul-{id}@uji.local"))
    .execute(pool)
    .await
    .expect("user uji");
    id
}

async fn cleanup(pool: &PgPool, scope_id: Uuid) {
    let _ = sqlx::query("DELETE FROM core_workspace_modules WHERE scope_id = $1")
        .bind(scope_id)
        .execute(pool)
        .await;
}

#[tokio::test]
async fn install_pulls_prerequisites_and_blocks_disable() {
    let Some(pool) = setup().await else { return };
    let registry = ModuleRegistry::new(pool.clone());
    registry.sync_catalog().await.expect("sinkron katalog");

    let scope_id = Uuid::now_v7();
    let actor_id = actor(&pool).await;

    // BR-MOD-01: prasyarat keras dipasang otomatis, target terakhir.
    let steps = registry
        .install_module(ScopeType::Institution, scope_id, "cbt", actor_id, None)
        .await
        .expect("pasang cbt");
    assert!(steps.len() > 1, "cbt harus menarik prasyarat: {steps:?}");
    assert_eq!(steps.last().map(String::as_str), Some("cbt"));
    for prerequisite in ["students", "employees", "academic"] {
        assert!(
            steps.iter().any(|module| module == prerequisite),
            "prasyarat {prerequisite} tidak ikut: {steps:?}"
        );
    }

    // BR-MOD-02: a prerequisite may not be uninstalled while the target is active.
    let err = registry
        .disable_module(ScopeType::Institution, scope_id, "academic")
        .await
        .expect_err("copot academic harus ditolak");
    assert!(
        format!("{err:?}").contains("MODULE_DEPENDENT_ACTIVE"),
        "kode galat salah: {err:?}"
    );

    // A module without active dependents can still be uninstalled.
    registry
        .disable_module(ScopeType::Institution, scope_id, "cbt")
        .await
        .expect("copot cbt");

    cleanup(&pool, scope_id).await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(actor_id)
        .execute(&pool)
        .await;
}

#[tokio::test]
async fn catalog_rows_match_manifests() {
    let Some(pool) = setup().await else { return };
    let registry = ModuleRegistry::new(pool.clone());
    registry.sync_catalog().await.expect("sinkron katalog");
    let catalog = registry.catalog().await.expect("katalog");
    assert!(catalog.iter().any(|module| module.id == "pos"));
    assert!(
        catalog
            .iter()
            .any(|module| module.id == "payments_gateway" && module.kind == "platform")
    );
}

#[tokio::test]
async fn disable_on_one_instance_reaches_other_instance_within_five_seconds() {
    let Some(pool) = setup().await else { return };
    let reader = ModuleRegistry::new(pool.clone());
    let writer = ModuleRegistry::new(pool.clone());
    reader.sync_catalog().await.expect("sinkron katalog");
    writer.sync_catalog().await.expect("sinkron katalog");
    reader.spawn_invalidation_listener().await;

    let scope_id = Uuid::now_v7();
    let actor_id = actor(&pool).await;
    writer
        .install_module(ScopeType::Institution, scope_id, "students", actor_id, None)
        .await
        .expect("pasang students");

    let before = reader
        .enabled_ids(ScopeType::Institution, scope_id)
        .await
        .expect("cache awal");
    assert!(before.contains("students"));

    // The writer instance uninstalls a module; the reader must follow within ≤ 5 seconds.
    writer
        .disable_module(ScopeType::Institution, scope_id, "students")
        .await
        .expect("copot students");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = false;
    while Instant::now() < deadline {
        let ids = reader
            .enabled_ids(ScopeType::Institution, scope_id)
            .await
            .expect("cache pembaca");
        if !ids.contains("students") {
            seen = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(seen, "cache instance pembaca tidak terinvalidasi ≤ 5 detik");

    cleanup(&pool, scope_id).await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(actor_id)
        .execute(&pool)
        .await;
}

#[tokio::test]
async fn install_follows_institution_applicability_and_capabilities() {
    let Some(pool) = setup().await else { return };
    let registry = ModuleRegistry::new(pool.clone());
    registry.sync_catalog().await.expect("sinkron katalog");
    let actor_id = actor(&pool).await;

    let institution_id = Uuid::now_v7();
    let suffix = institution_id.simple().to_string();
    sqlx::query(
        "INSERT INTO core_institutions
            (id, governance_mode, category, sub_type, code, name, timezone)
         VALUES ($1, 'STANDALONE', 'FORMAL', 'SMA', $2, 'SMA Uji Modul', 'Asia/Jakarta')",
    )
    .bind(institution_id)
    .bind(format!("SMA-UJI-{}", &suffix[..8]))
    .execute(&pool)
    .await
    .expect("lembaga uji");
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institution_capabilities (id, scope_type, scope_id, capability)
         VALUES ($1, 'INSTITUTION', $2, 'boarding')",
        )
        .bind(Uuid::now_v7())
        .bind(institution_id)
        .execute(&pool),
    )
    .await
    .expect("kapabilitas boarding");

    // Workspace facts are readable by the fit engine.
    let facts = registry
        .workspace_facts(ScopeType::Institution, institution_id)
        .await
        .expect("fakta ruang kerja");
    assert_eq!(facts.category.as_deref(), Some("FORMAL"));
    assert_eq!(facts.institution_type.as_deref(), Some("SMA"));
    assert_eq!(facts.capabilities, vec!["boarding".to_string()]);

    // Higher education modules cannot be installed in a formal school.
    let err = registry
        .install_module(
            ScopeType::Institution,
            institution_id,
            "pddikti_connector",
            actor_id,
            None,
        )
        .await
        .expect_err("modul PT harus ditolak di sekolah formal");
    assert!(
        format!("{err:?}").contains("MODULE_NOT_APPLICABLE"),
        "kode galat salah: {err:?}"
    );

    // The `boarding` capability unlocks the dormitory module.
    registry
        .install_module(
            ScopeType::Institution,
            institution_id,
            "boarding",
            actor_id,
            None,
        )
        .await
        .expect("pasang boarding");

    let _ = sqlx::query("DELETE FROM core_workspace_modules WHERE scope_id = $1")
        .bind(institution_id)
        .execute(&pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_institution_capabilities WHERE scope_id = $1")
        .bind(institution_id)
        .execute(&pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_institutions WHERE id = $1")
        .bind(institution_id)
        .execute(&pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(actor_id)
        .execute(&pool)
        .await;
}

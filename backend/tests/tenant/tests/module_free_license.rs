//! F2.02: a free license without module `limits` claims can install all built-in modules
//! that apply to the institution (K-67: all modules are free). Real database; skipped when
//! `DATABASE_URL` is unavailable.

mod common;

use edutren_core::db::create_pg_pool;
use edutren_core::license::LicenseLimits;
use edutren_core::module_catalog;
use edutren_core::registry::{ModuleRegistry, ScopeType};
use edutren_core::tenant::{self, TenantContext};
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
        eprintln!("uji lisensi gratis dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

/// A standalone institution and one installing user (`installed_by_user_id` references `core_users`).
async fn institution_and_actor(pool: &PgPool) -> (Uuid, Uuid) {
    let scope = Uuid::now_v7();
    let actor = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
             VALUES ($1, $2, 'Pemasang Lisensi', 'x', TRUE, FALSE)",
        )
        .bind(actor)
        .bind(format!("lisensi-{}@uji.test", actor.simple()))
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Lisensi Gratis')",
        )
        .bind(scope)
        .bind(format!("LSG-{}", &scope.simple().to_string()[16..]))
        .execute(pool)
        .await
        .unwrap();
    })
    .await;
    (scope, actor)
}

#[test]
fn klaim_lisensi_tanpa_batas_modul_tidak_membawa_kolom_modul() {
    // The `limits` structure only holds workspaces and institutions; there is no module counter.
    let limits = LicenseLimits {
        workspaces: 1,
        institutions: 25,
    };
    let json = serde_json::to_value(&limits).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert!(!keys.iter().any(|key| key.contains("module")), "{keys:?}");
}

#[tokio::test]
async fn lisensi_gratis_memasang_seluruh_modul_yang_berlaku() {
    let Some(pool) = setup().await else {
        return;
    };
    let (scope, actor) = institution_and_actor(&pool).await;
    let registry = ModuleRegistry::new(pool.clone());
    let all: Vec<String> = module_catalog::builtin()
        .iter()
        .map(|manifest| manifest.id.clone())
        .collect();
    assert!(all.len() >= 30, "katalog bawaan {} modul", all.len());

    // The only valid restrictions are the institution's category and capabilities (MODULE_NOT_APPLICABLE),
    // not the license. Applicable modules are all installed; the rest must be rejected
    // for that reason, never because of the module count.
    let mut applicable: Vec<String> = Vec::new();
    for id in &all {
        match tenant::scope(
            TenantContext {
                institution_id: Some(scope),
                ..TenantContext::default()
            },
            registry.plan_install(ScopeType::Institution, scope, &[id.as_str()], None),
        )
        .await
        {
            Ok(_) => applicable.push(id.clone()),
            Err(err) => assert_eq!(
                err.status_and_code().1,
                "MODULE_NOT_APPLICABLE",
                "{id}: penolakan harus soal kategori/kapabilitas"
            ),
        }
    }
    assert!(
        applicable.len() >= 20,
        "modul berlaku: {}",
        applicable.len()
    );

    let targets: Vec<&str> = applicable.iter().map(String::as_str).collect();
    let installed = tenant::scope(
        TenantContext {
            institution_id: Some(scope),
            ..TenantContext::default()
        },
        registry.install_many(ScopeType::Institution, scope, &targets, actor, None),
    )
    .await
    .expect("pasang seluruh modul yang berlaku tanpa batas lisensi");

    let enabled = registry
        .enabled_ids(ScopeType::Institution, scope)
        .await
        .expect("baca modul aktif");
    let missing: Vec<&String> = applicable
        .iter()
        .filter(|id| !enabled.contains(*id))
        .collect();
    assert!(missing.is_empty(), "modul tidak aktif: {missing:?}");
    assert!(
        installed.len() >= applicable.len(),
        "{} langkah",
        installed.len()
    );
}

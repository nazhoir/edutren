//! T-213/T-216: pratinjau operasi, log operasi modul, dan grup modul
//! (pasang all-or-nothing, copot yang melewati dependen aktif).
//!
//! Uji memakai database sungguhan; dilewati bila `DATABASE_URL` tidak di-set.

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::lifecycle;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn auth_for(scope_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji lifecycle dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    state.modules.sync_catalog().await.expect("sinkron katalog");
    Some((state, pool))
}

async fn insert_institution(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    let suffix = id.simple().to_string();
    sqlx::query(
        "INSERT INTO core_institutions
            (id, governance_mode, category, sub_type, code, name, timezone)
         VALUES ($1, 'STANDALONE', 'FORMAL', 'SMA', $2, 'SMA Uji Lifecycle', 'Asia/Jakarta')",
    )
    .bind(id)
    .bind(format!("SMA-LC-{}", &suffix[..8]))
    .execute(pool)
    .await
    .expect("lembaga uji");
    id
}

async fn insert_user(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Admin Uji Lifecycle', 'x')",
    )
    .bind(id)
    .bind(format!("lifecycle-{id}@uji.local"))
    .execute(pool)
    .await
    .expect("pengguna uji");
    id
}

async fn cleanup(pool: &PgPool, scope_id: Uuid, user_id: Uuid) {
    tenant::scope(bypass(), async {
        for table in [
            "core_module_operations",
            "core_workspace_groups",
            "core_workspace_modules",
        ] {
            let _ = sqlx::query(&format!("DELETE FROM {table} WHERE scope_id = $1"))
                .bind(scope_id)
                .execute(pool)
                .await;
        }
    })
    .await;
    let _ = sqlx::query("DELETE FROM core_institutions WHERE id = $1")
        .bind(scope_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await;
}

#[tokio::test]
async fn install_group_is_atomic_and_disable_group_skips_dependents() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope_id = insert_institution(&pool).await;
    let user_id = insert_user(&pool).await;
    let auth = auth_for(scope_id, user_id);

    // T-213: pratinjau tidak menulis apa pun.
    let preview = lifecycle::preview_operation(
        State(state.clone()),
        auth.clone(),
        Json(lifecycle::PreviewRequest {
            action: "install".to_string(),
            targets: vec!["academic".to_string()],
            group: None,
        }),
    )
    .await
    .expect("pratinjau pasang")
    .0
    .data;
    assert!(preview.steps.contains(&"academic".to_string()));
    assert!(preview.steps.contains(&"students".to_string()));
    let written: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT count(*) FROM core_workspace_modules WHERE scope_id = $1")
            .bind(scope_id)
            .fetch_one(&pool),
    )
    .await
    .expect("hitung modul");
    assert_eq!(written, 0, "pratinjau tidak boleh menulis");

    // T-216: pasang grup wajib sekaligus.
    let installed = lifecycle::install_group(
        State(state.clone()),
        auth.clone(),
        Path("formal".to_string()),
    )
    .await
    .expect("pasang grup formal")
    .0
    .data;
    for module in [
        "students",
        "employees",
        "academic",
        "invoicing",
        "approvals",
    ] {
        assert!(
            installed.installed_modules.contains(&module.to_string()),
            "anggota wajib {module} tidak terpasang: {:?}",
            installed.installed_modules
        );
    }
    let group_row: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM core_workspace_groups
             WHERE scope_id = $1 AND group_code = 'formal'",
        )
        .bind(scope_id)
        .fetch_one(&pool),
    )
    .await
    .expect("grup terpasang");
    assert_eq!(group_row, 1);

    // T-216: copot grup melewati anggota yang masih dibutuhkan.
    let disabled = lifecycle::disable_group(
        State(state.clone()),
        auth.clone(),
        Path("formal".to_string()),
    )
    .await
    .expect("copot grup formal")
    .0
    .data;
    assert!(
        disabled.disabled_modules.contains(&"approvals".to_string()),
        "approvals harus tercopot: {:?}",
        disabled.disabled_modules
    );
    assert!(
        disabled
            .skipped
            .iter()
            .any(|entry| entry.starts_with("students")),
        "students masih dibutuhkan academic: {:?}",
        disabled.skipped
    );

    // T-213: kedua operasi tercatat.
    let operations = lifecycle::list_operations(State(state.clone()), auth)
        .await
        .expect("riwayat operasi")
        .0
        .data;
    let actions: Vec<&str> = operations
        .iter()
        .map(|operation| operation.action.as_str())
        .collect();
    assert!(actions.contains(&"INSTALL_GROUP"), "{actions:?}");
    assert!(actions.contains(&"DISABLE_GROUP"), "{actions:?}");
    assert_eq!(
        operations
            .iter()
            .filter(|operation| operation.action == "INSTALL_GROUP")
            .count(),
        1
    );
    assert!(
        operations
            .iter()
            .all(|operation| operation.status == "SUCCEEDED")
    );

    cleanup(&pool, scope_id, user_id).await;
}

/// T-282 → T-216: paket statis dan grup di database tidak boleh menyimpang.
#[tokio::test]
async fn group_seed_covers_bundle_recommendations() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    for bundle in edutren_shared::BUNDLES {
        for module in bundle.modules {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS (
                    SELECT 1 FROM core_module_group_members
                    WHERE group_code = $1 AND module_id = $2)",
            )
            .bind(bundle.id)
            .bind(module)
            .fetch_one(&pool)
            .await
            .expect("anggota grup");
            assert!(exists, "grup {} kehilangan anggota {module}", bundle.id);
        }
    }
}

//! Aturan pembuatan ruang kerja tingkat instalasi:
//! - Lembaga mandiri hanya satu, dan tidak bisa dicampur dengan Yayasan.
//! - Yayasan hanya satu, dan tidak bisa dicampur dengan lembaga mandiri.
//! - Lembaga di bawah Yayasan tidak dibatasi.
//!
//! Uji mengubah tabel tingkat instalasi, jadi hanya berjalan pada database kosong
//! (DATABASE_URL sebaiknya database sementara). Bila sudah ada ruang kerja, uji
//! dilewati dengan pesan jelas, bukan diam-diam dianggap lulus.

use axum::{Json, extract::State};
use postren_core::config::AppConfig;
use postren_core::db::create_pg_pool;
use postren_core::middleware::{AuthContext, ClientPlatform};
use postren_core::org::{
    CreateFoundationRequest, CreateInstitutionRequest, create_foundation, create_institution,
    workspace_options,
};
use postren_core::state::AppState;
use postren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(user: Uuid, foundation: Option<Uuid>) -> AuthContext {
    AuthContext {
        user_id: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: foundation,
        institution_id: None,
        role_code: Some("FOUNDATION_ADMIN".into()),
        is_superadmin: true,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji aturan ruang kerja dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

/// Pembuatan ruang kerja menautkan membership ke pengguna, jadi pengguna uji harus
/// ada lebih dulu (FK `core_context_memberships.user_id`).
async fn seed_user(pool: &PgPool) -> Uuid {
    let user = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash) VALUES ($1, $2, $3, 'uji')",
    )
    .bind(user)
    .bind(format!("uji-{user}@example.test"))
    .bind("Pengguna Uji")
    .execute(pool)
    .await
    .expect("pengguna uji");
    user
}

fn foundation_req(code: &str) -> CreateFoundationRequest {
    serde_json::from_value(serde_json::json!({
        "code": code,
        "name": format!("Yayasan {code}"),
        "postren_token": "tokenuji-1234",
    }))
    .unwrap()
}

fn institution_req(code: &str) -> CreateInstitutionRequest {
    serde_json::from_value(serde_json::json!({
        "code": code,
        "name": format!("Lembaga {code}"),
        "category": "FORMAL",
        "postren_token": "tokenuji-1234",
    }))
    .unwrap()
}

fn code_of(err: &AppError) -> String {
    format!("{err:?}")
}

#[tokio::test]
async fn aturan_bentuk_instalasi_saling_mengunci() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let empty: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM core_foundations) + (SELECT count(*) FROM core_institutions)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    if empty != 0 {
        eprintln!("uji aturan ruang kerja dilewati: instalasi sudah berisi ruang kerja");
        return;
    }
    let user = seed_user(&pool).await;
    let opts = |foundation| {
        let state = state.clone();
        async move {
            workspace_options(State(state), auth(user, foundation))
                .await
                .unwrap()
                .0
                .data
        }
    };

    // Awal: boleh Yayasan atau Lembaga mandiri.
    let o = opts(None).await;
    assert!(o.can_create_foundation && o.can_create_standalone_institution);

    // Setup dengan Lembaga mandiri: tidak boleh ada Yayasan lagi (aturan 1).
    let _ = create_institution(
        State(state.clone()),
        auth(user, None),
        Json(institution_req("MANDIRI")),
    )
    .await
    .expect("lembaga mandiri pertama");
    let err = create_foundation(
        State(state.clone()),
        auth(user, None),
        Json(foundation_req("YYS1")),
    )
    .await
    .unwrap_err();
    assert!(code_of(&err).contains("FOUNDATION_NOT_ALLOWED"), "{err:?}");
    let o = opts(None).await;
    assert!(!o.can_create_foundation && !o.can_create_standalone_institution);

    // Lembaga mandiri kedua ditolak (aturan 3).
    let err = create_institution(
        State(state.clone()),
        auth(user, None),
        Json(institution_req("MANDIRI2")),
    )
    .await
    .unwrap_err();
    assert!(
        code_of(&err).contains("STANDALONE_INSTITUTION_EXISTS"),
        "{err:?}"
    );
}

#[tokio::test]
async fn yayasan_satu_dan_lembaga_di_bawahnya_tanpa_batas() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let empty: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM core_foundations) + (SELECT count(*) FROM core_institutions)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    if empty != 0 {
        eprintln!("uji yayasan dilewati: instalasi sudah berisi ruang kerja");
        return;
    }
    let user = seed_user(&pool).await;
    let (_, Json(foundation)) = create_foundation(
        State(state.clone()),
        auth(user, None),
        Json(foundation_req("YYS2")),
    )
    .await
    .expect("yayasan pertama");
    let yayasan = foundation.data.id;

    // Yayasan kedua ditolak (aturan 2).
    let err = create_foundation(
        State(state.clone()),
        auth(user, None),
        Json(foundation_req("YYS3")),
    )
    .await
    .unwrap_err();
    assert!(
        code_of(&err).contains("FOUNDATION_ALREADY_EXISTS"),
        "{err:?}"
    );

    // Lembaga mandiri ditolak ketika instalasi sudah Yayasan (aturan 1 kebalikannya).
    let err = create_institution(
        State(state.clone()),
        auth(user, None),
        Json(institution_req("MANDIRI3")),
    )
    .await
    .unwrap_err();
    assert!(code_of(&err).contains("STANDALONE_NOT_ALLOWED"), "{err:?}");

    // Lembaga di bawah Yayasan tanpa batas (aturan 4).
    for i in 0..3 {
        let _ = create_institution(
            State(state.clone()),
            auth(user, Some(yayasan)),
            Json(institution_req(&format!("UNIT{i}"))),
        )
        .await
        .expect("lembaga di bawah yayasan");
    }
    let o = workspace_options(State(state.clone()), auth(user, Some(yayasan)))
        .await
        .unwrap()
        .0
        .data;
    assert!(o.can_create_institution_under_foundation);
    assert!(!o.can_create_foundation && !o.can_create_standalone_institution);
}

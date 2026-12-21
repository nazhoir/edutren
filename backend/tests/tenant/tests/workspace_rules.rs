//! Installation-level workspace creation rules:
//! - Only one standalone institution, and it cannot be mixed with a Foundation.
//! - Only one Foundation, and it cannot be mixed with a standalone institution.
//! - Institutions under a Foundation are unlimited.
//!
//! The test changes installation-level tables, so it only runs on an empty database
//! (DATABASE_URL should be a temporary database). When workspaces already exist, the test
//! is skipped with a clear message, not silently counted as passed.

mod common;

use axum::{Json, extract::State};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::org::{
    CreateFoundationRequest, CreateInstitutionRequest, create_foundation, create_institution,
    workspace_options,
};
use edutren_core::state::AppState;
use edutren_shared::AppError;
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
        permissions: None,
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
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

/// Workspace creation links the membership to a user, so the test user must
/// exist first (FK `core_context_memberships.user_id`).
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
        "edutren_token": "tokenuji-1234",
    }))
    .unwrap()
}

fn institution_req(code: &str) -> CreateInstitutionRequest {
    serde_json::from_value(serde_json::json!({
        "code": code,
        "name": format!("Lembaga {code}"),
        "category": "FORMAL",
        "edutren_token": "tokenuji-1234",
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

    // Start: either a Foundation or a standalone institution is allowed.
    let o = opts(None).await;
    assert!(o.can_create_foundation && o.can_create_standalone_institution);

    // Set up with a standalone institution: no Foundation allowed anymore (rule 1).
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

    // A second standalone institution is rejected (rule 3).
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

    // A second Foundation is rejected (rule 2).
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

    // A standalone institution is rejected when the installation is already a Foundation (rule 1 reversed).
    let err = create_institution(
        State(state.clone()),
        auth(user, None),
        Json(institution_req("MANDIRI3")),
    )
    .await
    .unwrap_err();
    assert!(code_of(&err).contains("STANDALONE_NOT_ALLOWED"), "{err:?}");

    // Institutions under a Foundation are unlimited (rule 4).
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

/// K-56: a new institution inherits the Foundation's modules, but only the ones that apply to
/// the institution's own category/type/capabilities.
#[tokio::test]
async fn lembaga_baru_mewarisi_modul_yayasan_sesuai_jenis() {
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
        eprintln!("uji warisan modul dilewati: instalasi sudah berisi ruang kerja");
        return;
    }
    let user = seed_user(&pool).await;
    let (_, Json(foundation)) = create_foundation(
        State(state.clone()),
        auth(user, None),
        Json(foundation_req("YYS-MODUL")),
    )
    .await
    .expect("yayasan uji modul");
    let yayasan = foundation.data.id;

    // `journal` only applies to higher education; `invoicing` applies generally.
    for code in ["invoicing", "journal"] {
        sqlx::query(
            "INSERT INTO core_workspace_modules
                 (id, scope_type, scope_id, module_code, is_enabled, installed_version, state)
             VALUES ($1, 'FOUNDATION', $2, $3, TRUE, '0.1.0', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(yayasan)
        .bind(code)
        .execute(&pool)
        .await
        .expect("modul yayasan uji");
    }

    let create = |code: &'static str, category: &'static str| {
        let state = state.clone();
        async move {
            let req: CreateInstitutionRequest = serde_json::from_value(serde_json::json!({
                "code": code,
                "name": format!("Lembaga {code}"),
                "category": category,
            }))
            .unwrap();
            create_institution(State(state), auth(user, Some(yayasan)), Json(req))
                .await
                .expect("lembaga di bawah yayasan")
                .1
                .0
                .data
                .id
        }
    };

    let modules_of = |institution: Uuid| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT module_code FROM core_workspace_modules
                  WHERE scope_type = 'INSTITUTION' AND scope_id = $1 AND is_enabled = TRUE
                  ORDER BY module_code",
            )
            .bind(institution)
            .fetch_all(&pool)
            .await
            .expect("modul lembaga")
        }
    };

    let formal = create("UNIT-FORMAL", "FORMAL").await;
    let formal_modules = modules_of(formal).await;
    assert!(formal_modules.contains(&"invoicing".to_string()));
    assert!(!formal_modules.contains(&"journal".to_string()));

    let higher = create("UNIT-PT", "HIGHER_ED").await;
    let higher_modules = modules_of(higher).await;
    assert!(higher_modules.contains(&"invoicing".to_string()));
    assert!(higher_modules.contains(&"journal".to_string()));
}

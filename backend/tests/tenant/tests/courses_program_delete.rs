//! Delete a course program (G-06): a program that still has batches must be rejected with
//! `COURSE_PROGRAM_HAS_BATCHES` (409), not an FK error (500); ids outside the workspace
//! must get `COURSE_PROGRAM_NOT_FOUND` (404); a program without batches is deleted (200).
//! Real database; skipped when `DATABASE_URL` is unavailable.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::StatusCode,
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji hapus program dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    Some((AppState::new(pool.clone(), config), pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/courses", mod_courses::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, scope: Uuid) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some("INSTITUTION_ADMIN".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji")
}

async fn send(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, String) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("idempotency-key", Uuid::new_v4().to_string());
    let request_body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let mut request = builder.body(request_body).expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.7:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

async fn institution(pool: &PgPool) -> (Uuid, Uuid) {
    let scope = Uuid::new_v4();
    let user = Uuid::new_v4();
    let code = format!("CRS{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Kursus')",
        )
        .bind(scope)
        .bind(&code)
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("admin-{code}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    (scope, user)
}

fn data_id(body: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(body).expect("json respons");
    value["data"]["id"]
        .as_str()
        .expect("id dalam data")
        .to_string()
}

#[tokio::test]
async fn program_dengan_batch_ditolak_dan_program_kosong_terhapus() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user) = institution(&pool).await;
    let router = app(&state);
    let token = token(&state, user, scope);

    // Program A: has batches -> must be rejected with a business error.
    let (status, body) = send(
        &router,
        &token,
        "POST",
        "/courses/programs",
        Some(serde_json::json!({ "code": "PRG-A", "name": "Program A" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let program_a = data_id(&body);

    let today = chrono::Utc::now().date_naive();
    let (status, body) = send(
        &router,
        &token,
        "POST",
        "/courses/batches",
        Some(serde_json::json!({
            "program_id": program_a,
            "name": "Batch 1",
            "starts_on": today,
            "ends_on": today,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(
        &router,
        &token,
        "DELETE",
        &format!("/courses/programs/{program_a}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body.contains("COURSE_PROGRAM_HAS_BATCHES"), "{body}");

    // Program A still exists after the rejection.
    let program_a_id = Uuid::parse_str(&program_a).expect("uuid program");
    let remaining: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT count(*) FROM m_courses.crs_programs WHERE id = $1")
            .bind(program_a_id)
            .fetch_one(&pool)
            .await
            .expect("hitung program")
    })
    .await;
    assert_eq!(remaining, 1);

    // Program B: no batches -> deleted.
    let (status, body) = send(
        &router,
        &token,
        "POST",
        "/courses/programs",
        Some(serde_json::json!({ "code": "PRG-B", "name": "Program B" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let program_b = data_id(&body);
    let (status, body) = send(
        &router,
        &token,
        "DELETE",
        &format!("/courses/programs/{program_b}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // An id that does not exist in this workspace -> 404, not a fake ok.
    let (status, body) = send(
        &router,
        &token,
        "DELETE",
        &format!("/courses/programs/{}", Uuid::new_v4()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body.contains("COURSE_PROGRAM_NOT_FOUND"), "{body}");
}

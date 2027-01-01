//! The gateway when modules run as separate processes (`EDUTREN_MODULES=sidecar`): people stay
//! signed in, and only a superadmin may restart the service (K-125). Real database; skipped
//! without `DATABASE_URL`.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn sign_in(pool: &PgPool, superadmin: bool) -> String {
    let id = Uuid::now_v7();
    let bypass = TenantContext {
        bypass: true,
        ..TenantContext::default()
    };
    tenant::scope(bypass, async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
             VALUES ($1, $2, 'Pengelola Server', 'x', TRUE, $3)",
        )
        .bind(id)
        .bind(format!("{}@uji.test", id.simple()))
        .bind(superadmin)
        .execute(pool)
        .await
        .expect("akun uji");
    })
    .await;
    let claims = JwtClaims {
        sub: id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: None,
        role_code: None,
        permissions: None,
        is_superadmin: superadmin,
        token_version: 0,
        exp: 4_000_000_000,
        iat: 0,
    };
    let secret = std::env::var("JWT_ACCESS_SECRET").expect("JWT_ACCESS_SECRET");
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .unwrap()
}

async fn call(app: &Router, token: &str, method: &str, path: &str) -> (StatusCode, Value) {
    let reply = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = reply.status();
    let bytes = axum::body::to_bytes(reply.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn people_stay_signed_in_and_only_a_superadmin_restarts() {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji gateway sidecar dilewati: DATABASE_URL tidak di-set");
        return;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let (private_key, public_key) =
        edutren_module_gateway::module_host::generate_identity().unwrap();
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_private_key = Some(private_key);
    config.module_identity_public_key = Some(public_key);
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .merge(edutren_api::api_v1_router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);

    let boss = sign_in(&pool, true).await;
    let (status, body) = call(&app, &boss, "GET", "/auth/me").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let other = sign_in(&pool, false).await;
    let (status, _) = call(&app, &other, "POST", "/system/restart").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, body) = call(&app, &boss, "GET", "/system/readiness").await;
    assert_eq!(body["data"]["restartable"], false, "{body}");
    // This process was not started by systemd: stopping it would leave it down.
    let (status, body) = call(&app, &boss, "POST", "/system/restart").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "RESTART_UNSUPPORTED");
}

//! K-51: the `/api/v1/settings` allowlist (rejects unknown keys, validates values,
//! deleting restores the default) and the public `GET /api/v1/system/status`.
//! Real database; skipped when `DATABASE_URL` is unavailable.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::{Method, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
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
        eprintln!("uji setelan dilewati: DATABASE_URL tidak di-set");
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
        .nest(
            "/api/v1/settings",
            edutren_core::settings::settings_router(),
        )
        .nest("/api/v1/system", edutren_core::settings::status_router())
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

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let bytes = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            serde_json::to_vec(&value).unwrap()
        }
        None => Vec::new(),
    };
    let mut request = builder.body(Body::from(bytes)).expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn institution(pool: &PgPool) -> (Uuid, Uuid, String) {
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let tag = Uuid::new_v4().simple().to_string()[..10].to_string();
    let code = format!("SET{tag}");
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Setelan')",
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
        .bind(format!("setelan-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    (scope, user, code)
}

#[tokio::test]
async fn settings_rejects_unknown_keys_and_invalid_values() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, _) = institution(&pool).await;
    let router = app(&state);
    let token = token(&state, user, scope);

    for legacy in [
        "identitas",
        "penomoran",
        "mobile",
        "pembayaran",
        "keamanan",
        "sembarang",
    ] {
        let (status, body) = call(
            &router,
            Method::PUT,
            &format!("/api/v1/settings/{legacy}"),
            Some(&token),
            Some(json!({ "value": "x" })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{legacy}: {body}");
        assert_eq!(
            body["error"]["code"], "SETTING_KEY_NOT_ALLOWED",
            "{legacy}: {body}"
        );
    }

    // Values of the wrong type/out of bounds are rejected with fixed error codes.
    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/notification_digest",
        Some(&token),
        Some(json!({ "value": "ya" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "SETTING_INVALID_VALUE", "{body}");

    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/session_timeout_minutes",
        Some(&token),
        Some(json!({ "value": 1 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "SETTING_INVALID_VALUE", "{body}");

    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/maintenance_banner",
        Some(&token),
        Some(json!({ "value": "x".repeat(501) })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "SETTING_INVALID_VALUE", "{body}");
}

#[tokio::test]
async fn settings_whitelist_round_trip_and_status() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user, code) = institution(&pool).await;
    let router = app(&state);
    let token = token(&state, user, scope);

    // Save valid values for all three keys.
    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/notification_digest",
        Some(&token),
        Some(json!({ "value": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/session_timeout_minutes",
        Some(&token),
        Some(json!({ "value": 45 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(
        &router,
        Method::PUT,
        "/api/v1/settings/maintenance_banner",
        Some(&token),
        Some(json!({ "value": "Pemeliharaan malam ini pukul 22.00" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // Daftar hanya memuat kunci berdaftar.
    let (status, body) = call(&router, Method::GET, "/api/v1/settings", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let keys: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["setting_key"].as_str())
        .collect();
    assert!(keys.contains(&"notification_digest"), "{keys:?}");
    assert!(keys.contains(&"session_timeout_minutes"), "{keys:?}");
    assert!(keys.contains(&"maintenance_banner"), "{keys:?}");
    assert!(
        keys.iter()
            .all(|k| !["identitas", "penomoran", "mobile", "pembayaran", "keamanan"].contains(k))
    );

    // Public status: even without a token it returns the banner, without leaking other keys.
    let (status, body) = call(&router, Method::GET, "/api/v1/system/status", None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["maintenance_banner"], "Pemeliharaan malam ini pukul 22.00",
        "{body}"
    );
    assert!(
        body["data"].get("session_timeout_minutes").is_none(),
        "{body}"
    );

    // Deleting the key returns the status to the default (no banner).
    let (status, body) = call(
        &router,
        Method::DELETE,
        "/api/v1/settings/maintenance_banner",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["deleted"], true, "{body}");
    let (status, body) = call(&router, Method::GET, "/api/v1/system/status", None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_ne!(
        body["data"]["maintenance_banner"], "Pemeliharaan malam ini pukul 22.00",
        "{body}"
    );

    // Clean up the test rows.
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_settings WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .expect("hapus setelan uji");
    })
    .await;
    let _ = code;
}

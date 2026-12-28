//! F1.07: authentication policy. Password policy (length, common passwords,
//! identity), changing the password revokes all sessions, security settings are only for the global
//! admin and audited, and login lockout follows the settings.
//! Real database; skipped when `DATABASE_URL` is unavailable.
mod common;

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

/// Security settings are a single global row; tests that change it run in turn.
static SETTINGS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const PASSWORD: &str = "Benar-Sekali-2026";

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji kebijakan autentikasi dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let config = AppConfig::from_env().expect("konfigurasi uji");
    Some((AppState::new(pool.clone(), config), pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/auth", edutren_identity::auth::router())
        .nest("/api/v1/system", edutren_core::security::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, superadmin: bool, version: i64) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: None,
        role_code: None,
        is_superadmin: superadmin,
        token_version: version,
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
    body: Value,
    ip: &str,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let mut request = builder
        .body(Body::from(body.to_string()))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        format!("{ip}:40000")
            .parse::<std::net::SocketAddr>()
            .unwrap(),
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

struct User {
    id: Uuid,
    email: String,
}

async fn user(pool: &PgPool, superadmin: bool) -> User {
    let id = Uuid::now_v7();
    let email = format!("kebijakan-{}@uji.test", id.simple());
    let hash = edutren_identity::auth::hash_password(PASSWORD).expect("hash");
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
             VALUES ($1, $2, 'Pengguna Uji Kebijakan', $3, TRUE, $4)",
        )
        .bind(id)
        .bind(&email)
        .bind(&hash)
        .bind(superadmin)
        .execute(pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
             VALUES ($1, $2, $3, NOW() + INTERVAL '1 day')",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(format!("hash-{}", id.simple()))
        .execute(pool)
        .await
        .expect("refresh token uji");
    })
    .await;
    User { id, email }
}

async fn scalar_i64(pool: &PgPool, sql: &str, id: Uuid) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(sql)
            .bind(id)
            .fetch_one(pool)
            .await
            .expect("baca uji")
    })
    .await
}

async fn cleanup(pool: &PgPool, users: &[&User]) {
    tenant::scope(bypass(), async {
        for u in users {
            for sql in [
                "DELETE FROM core_refresh_tokens WHERE user_id = $1",
                "DELETE FROM core_users WHERE id = $1",
            ] {
                let _ = sqlx::query(sql).bind(u.id).execute(pool).await;
            }
            let _ = sqlx::query("DELETE FROM core_login_attempts WHERE key_value = $1")
                .bind(&u.email)
                .execute(pool)
                .await;
        }
    })
    .await;
}

async fn put_settings(app: &Router, token: &str, body: Value) -> (StatusCode, Value) {
    call(
        app,
        Method::PUT,
        "/api/v1/system/security-settings",
        Some(token),
        body,
        "203.0.113.70",
    )
    .await
}

fn defaults() -> Value {
    json!({
        "password_min_length": 8,
        "login_max_failures_account": 5,
        "login_max_failures_ip": 20,
        "lockout_minutes": 15
    })
}

#[tokio::test]
async fn ganti_sandi_menegakkan_kebijakan_dan_mencabut_sesi() {
    let _guard = SETTINGS_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let router = app(&state);
    let member = user(&pool, false).await;
    let tok = token(&state, member.id, false, 0);
    let change =
        |current: &str, new: &str| json!({ "current_password": current, "new_password": new });
    let uri = "/api/v1/auth/password";
    let ip = "203.0.113.71";

    let (status, body) = call(
        &router,
        Method::POST,
        uri,
        Some(&tok),
        change("salah-sama-sekali", "Sandi-Baru-2026"),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "CURRENT_PASSWORD_INVALID");

    for (new, code) in [
        ("pendek1", "PASSWORD_TOO_SHORT"),
        ("Password123", "PASSWORD_TOO_COMMON"),
        (PASSWORD, "PASSWORD_UNCHANGED"),
    ] {
        let (status, body) = call(
            &router,
            Method::POST,
            uri,
            Some(&tok),
            change(PASSWORD, new),
            ip,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{new}: {body}");
        assert_eq!(body["error"]["code"], code, "{new}: {body}");
    }
    let (status, body) = call(
        &router,
        Method::POST,
        uri,
        Some(&tok),
        change(PASSWORD, &member.email),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "PASSWORD_MATCHES_IDENTITY");

    // Minimum length follows the admin setting.
    let admin = user(&pool, true).await;
    let admin_tok = token(&state, admin.id, true, 0);
    let mut stricter = defaults();
    stricter["password_min_length"] = json!(20);
    let (status, body) = put_settings(&router, &admin_tok, stricter).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = call(
        &router,
        Method::POST,
        uri,
        Some(&tok),
        change(PASSWORD, "Sandi-Baru-2026"),
        ip,
    )
    .await;
    let (restore_status, _) = put_settings(&router, &admin_tok, defaults()).await;
    assert_eq!(restore_status, StatusCode::OK);
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "PASSWORD_TOO_SHORT");

    // Success: the refresh token is revoked, the token version is bumped, the old token is rejected, audited.
    let (status, body) = call(
        &router,
        Method::POST,
        uri,
        Some(&tok),
        change(PASSWORD, "Sandi-Baru-2026"),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["sessions_revoked"], 1);
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT COUNT(*) FROM core_refresh_tokens WHERE user_id = $1 AND revoked_at IS NULL",
            member.id
        )
        .await,
        0
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT token_version FROM core_users WHERE id = $1",
            member.id
        )
        .await,
        1
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT COUNT(*) FROM core_audit_logs WHERE entity_id = $1 AND action = 'PASSWORD_CHANGED'",
            member.id
        )
        .await,
        1
    );
    let (status, body) = call(
        &router,
        Method::POST,
        uri,
        Some(&tok),
        change("Sandi-Baru-2026", "Sandi-Lain-2027"),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"]["code"], "TOKEN_REVOKED");

    // Logging in with the new password succeeds, the old password is rejected.
    let login = |password: &str| json!({ "identifier": member.email, "password": password });
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        login(PASSWORD),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        login("Sandi-Baru-2026"),
        ip,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    cleanup(&pool, &[&member, &admin]).await;
}

#[tokio::test]
async fn setelan_keamanan_hanya_admin_global_teraudit_dan_tervalidasi() {
    let _guard = SETTINGS_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let router = app(&state);
    let member = user(&pool, false).await;
    let admin = user(&pool, true).await;
    let member_tok = token(&state, member.id, false, 0);
    let admin_tok = token(&state, admin.id, true, 0);

    let (status, body) = call(
        &router,
        Method::GET,
        "/api/v1/system/security-settings",
        Some(&member_tok),
        Value::Null,
        "203.0.113.72",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, body) = put_settings(&router, &member_tok, defaults()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "SUPERADMIN_ONLY");

    let mut out_of_range = defaults();
    out_of_range["password_min_length"] = json!(6);
    let (status, body) = put_settings(&router, &admin_tok, out_of_range).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "SECURITY_SETTING_OUT_OF_RANGE");

    let mut changed = defaults();
    changed["lockout_minutes"] = json!(30);
    let (status, body) = put_settings(&router, &admin_tok, changed).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["lockout_minutes"], 30);
    let (status, body) = call(
        &router,
        Method::GET,
        "/api/v1/system/security-settings",
        Some(&admin_tok),
        Value::Null,
        "203.0.113.72",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["lockout_minutes"], 30);
    let audited = scalar_i64(
        &pool,
        "SELECT COUNT(*) FROM core_audit_logs
          WHERE actor_user_id = $1 AND action = 'SECURITY_SETTINGS_UPDATED'
            AND after_state->>'lockout_minutes' = '30'",
        admin.id,
    )
    .await;
    assert_eq!(audited, 1);

    let (status, _) = put_settings(&router, &admin_tok, defaults()).await;
    assert_eq!(status, StatusCode::OK);
    cleanup(&pool, &[&member, &admin]).await;
}

#[tokio::test]
async fn lockout_login_mengikuti_setelan() {
    let _guard = SETTINGS_LOCK.lock().await;
    let Some((state, pool)) = setup().await else {
        return;
    };
    let router = app(&state);
    let member = user(&pool, false).await;
    let admin = user(&pool, true).await;
    let admin_tok = token(&state, admin.id, true, 0);
    let mut strict = defaults();
    strict["login_max_failures_account"] = json!(3);
    strict["lockout_minutes"] = json!(7);
    let (status, body) = put_settings(&router, &admin_tok, strict).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let wrong = json!({ "identifier": member.email, "password": "bukan-sandinya-123" });
    let ip = format!("203.0.113.{}", 100 + (member.id.as_u128() % 100) as u8);
    let mut statuses = Vec::new();
    for _ in 0..3 {
        let (status, _) = call(
            &router,
            Method::POST,
            "/api/v1/auth/login",
            None,
            wrong.clone(),
            &ip,
        )
        .await;
        statuses.push(status);
    }
    // Even the correct password is rejected while locked, with the lock duration from the settings.
    let right = json!({ "identifier": member.email, "password": PASSWORD });
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        right,
        &ip,
    )
    .await;

    let (restore, _) = put_settings(&router, &admin_tok, defaults()).await;
    assert_eq!(restore, StatusCode::OK);
    assert!(
        statuses.iter().all(|s| *s == StatusCode::UNAUTHORIZED),
        "{statuses:?}"
    );
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "LOGIN_LOCKED");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("7 menit"),
        "{body}"
    );
    cleanup(&pool, &[&member, &admin]).await;
}

/// F1.10: atomic refresh token rotation; an old token reused outside the
/// parallel tab tolerance window is treated as stolen, so all the user's sessions are revoked and audited.
#[tokio::test]
async fn pemakaian_ulang_refresh_token_mencabut_semua_sesi() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let router = app(&state);
    let member = user(&pool, false).await;
    let ip = format!("198.51.100.{}", 1 + (member.id.as_u128() % 200) as u8);
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        json!({ "identifier": member.email, "password": PASSWORD }),
        &ip,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let first = body["data"]["refresh_token"]
        .as_str()
        .expect("refresh")
        .to_string();

    let refresh = |token: String| {
        let router = router.clone();
        let ip = ip.clone();
        async move {
            call(
                &router,
                Method::POST,
                "/api/v1/auth/refresh",
                None,
                json!({ "refresh_token": token }),
                &ip,
            )
            .await
        }
    };
    let (status, body) = refresh(first.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let second = body["data"]["refresh_token"]
        .as_str()
        .expect("rotasi")
        .to_string();

    // Within the tolerance window: rejected without revoking other sessions.
    let (status, body) = refresh(first.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let active_sql =
        "SELECT COUNT(*) FROM core_refresh_tokens WHERE user_id = $1 AND revoked_at IS NULL";
    assert!(scalar_i64(&pool, active_sql, member.id).await >= 2);

    // Outside the window: treated as theft.
    tenant::scope(bypass(), async {
        sqlx::query(
            "UPDATE core_refresh_tokens SET revoked_at = NOW() - INTERVAL '5 minutes'
             WHERE user_id = $1 AND revoked_at IS NOT NULL",
        )
        .bind(member.id)
        .execute(&pool)
        .await
        .expect("mundurkan waktu cabut");
    })
    .await;
    let (status, body) = refresh(first).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(scalar_i64(&pool, active_sql, member.id).await, 0);
    let audits = scalar_i64(
        &pool,
        "SELECT COUNT(*) FROM core_audit_logs WHERE actor_user_id = $1 AND action = 'REFRESH_TOKEN_REUSE'",
        member.id,
    )
    .await;
    assert_eq!(audits, 1);
    let (status, _) = refresh(second).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    cleanup(&pool, &[&member]).await;
}

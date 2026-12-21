//! Tests of the installation lock from the console license (`license_lock.rs`).
//!
//! - a console token with a past `lock_after`, or revoked/expired: locked;
//! - `lock_after` still ahead: not locked;
//! - old rows without `lock_after` (`EDT1` tokens) never lock;
//! - the gateway layer rejects writes with `403 LICENSE_LOCKED`, but reads and the
//!   login/license paths stay open.
//!
//! All steps are in one test because the lock state is read from all active tokens.
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
    routing::{get, post},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::license::token_hash;
use edutren_core::license_lock;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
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
        eprintln!("uji kunci lisensi dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    // The lock only applies when license verification is active; its value is not used here.
    config.license_public_key =
        Some("k4.public.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into());
    Some((AppState::new(pool.clone(), config), pool))
}

async fn set_status(pool: &PgPool, token: &str, status: &str, lock_after_sql: &str) {
    let sql = format!(
        "INSERT INTO core_license_status (id, token_hash, status, lock_after)
         VALUES ($1, $2, $3, {lock_after_sql})
         ON CONFLICT (token_hash) DO UPDATE
            SET status = EXCLUDED.status, lock_after = EXCLUDED.lock_after"
    );
    tenant::scope(bypass(), async {
        sqlx::query(&sql)
            .bind(Uuid::now_v7())
            .bind(token_hash(token))
            .bind(status)
            .execute(pool)
            .await
            .unwrap();
    })
    .await;
    license_lock::invalidate();
}

async fn call(app: &Router, method: &str, path: &str) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 1 << 16)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&body).to_string())
}

#[tokio::test]
async fn kunci_lisensi_menolak_tulis_setelah_lock_after() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let foundation = Uuid::now_v7();
    let token = format!("v4.public.uji-kunci-{}", foundation.simple());
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name, edutren_license_token)
             VALUES ($1, $2, 'Yayasan Uji Kunci', $3)",
        )
        .bind(foundation)
        .bind(format!("KN{}", &foundation.simple().to_string()[..10]))
        .bind(&token)
        .execute(&pool)
        .await
        .unwrap();
    })
    .await;

    // Still within the limit: not locked.
    set_status(&pool, &token, "VALID", "NOW() + INTERVAL '1 day'").await;
    assert!(!license_lock::locked_now(&pool).await.unwrap());

    // Old rows without lock_after do not lock even when revoked.
    set_status(&pool, &token, "REVOKED", "NULL").await;
    assert!(!license_lock::locked_now(&pool).await.unwrap());

    // Dicabut menurut console (lock_after terisi): terkunci.
    set_status(&pool, &token, "REVOKED", "NOW() + INTERVAL '1 day'").await;
    assert!(license_lock::locked_now(&pool).await.unwrap());

    // Console statuses other than active (e.g. not_yet_valid -> PENDING): locked.
    set_status(&pool, &token, "PENDING", "NOW() + INTERVAL '1 day'").await;
    assert!(license_lock::locked_now(&pool).await.unwrap());

    // Console tak terjangkau (UNVERIFIED) masih menunggu lock_after.
    set_status(&pool, &token, "UNVERIFIED", "NOW() + INTERVAL '1 day'").await;
    assert!(!license_lock::locked_now(&pool).await.unwrap());

    // The last report is past the limit: locked.
    set_status(&pool, &token, "VALID", "NOW() - INTERVAL '1 minute'").await;
    assert!(license_lock::locked_now(&pool).await.unwrap());

    // Gateway layer: writes are rejected, reads and recovery paths stay open.
    let api = Router::new()
        .route(
            "/api/v1/students",
            get(|| async { "ok" }).post(|| async { "ok" }),
        )
        .route("/api/v1/auth/login", post(|| async { "ok" }))
        .route("/api/v1/license-status/token", post(|| async { "ok" }))
        .layer(from_fn_with_state(state.clone(), license_lock::lock_guard))
        .with_state(state.clone());
    let (status, body) = call(&api, "POST", "/api/v1/students").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains("LICENSE_LOCKED"), "{body}");
    assert_eq!(
        call(&api, "GET", "/api/v1/students").await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&api, "POST", "/api/v1/auth/login").await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&api, "POST", "/api/v1/license-status/token").await.0,
        StatusCode::OK
    );

    // A successful report again (lock_after moves forward): unlocked.
    set_status(&pool, &token, "VALID", "NOW() + INTERVAL '7 days'").await;
    assert_eq!(
        call(&api, "POST", "/api/v1/students").await.0,
        StatusCode::OK
    );

    tenant::scope(bypass(), async {
        let _ = sqlx::query("DELETE FROM core_foundations WHERE id = $1")
            .bind(foundation)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM core_license_status WHERE token_hash = $1")
            .bind(token_hash(&token))
            .execute(&pool)
            .await;
    })
    .await;
    license_lock::invalidate();
}

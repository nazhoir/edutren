//! Updating from the web (K-124): only a superadmin, only to the release on the screen, one at a
//! time; the request names a version and nothing else, and the outcome is what root or the panel
//! reports. Real database; skipped without `DATABASE_URL`.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::{Body, Bytes},
    http::{HeaderMap, Request, StatusCode},
    middleware::from_fn_with_state,
    routing::post,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{JwtClaims, tenant_scope},
    state::AppState,
    system_update::{READY_FILE, UpdateSettings},
    system_version::current_version,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const NEWER: &str = "99.1.0";

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn user(pool: &PgPool, superadmin: bool) -> Uuid {
    let id = Uuid::now_v7();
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
    id
}

fn token(user: Uuid, superadmin: bool) -> String {
    let claims = JwtClaims {
        sub: user,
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

async fn call(app: &Router, token: &str, method: &str, body: Value) -> (StatusCode, Value) {
    let reply = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri("/system/update")
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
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

fn app(pool: &PgPool, update: UpdateSettings) -> Router {
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.update = update;
    let state = AppState::new(pool.clone(), config);
    Router::new()
        .merge(edutren_api::api_v1_router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state)
}

/// One test, because only one update can run on a server at a time.
#[tokio::test]
async fn an_update_is_started_followed_and_closed() {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji pembaruan dilewati: DATABASE_URL tidak di-set");
        return;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let (boss, other) = tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_update_runs")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO core_version_state (id, latest_version) VALUES (1, $1)
             ON CONFLICT (id) DO UPDATE SET latest_version = EXCLUDED.latest_version",
        )
        .bind(NEWER)
        .execute(&pool)
        .await
        .unwrap();
        (user(&pool, true).await, user(&pool, false).await)
    })
    .await;
    let boss = token(boss, true);

    let dir: PathBuf = std::env::temp_dir().join(format!("edutren-update-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(READY_FILE), "").unwrap();
    let request_file = dir.join("update-request.json");
    let server = app(
        &pool,
        UpdateSettings {
            request_file: request_file.clone(),
            state_dir: dir.clone(),
            ..UpdateSettings::default()
        },
    );

    // Not for anyone else, and not for a version that was not on the screen.
    for method in ["GET", "POST"] {
        let (status, _) = call(
            &server,
            &token(other, false),
            method,
            json!({ "version": NEWER }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method}");
    }
    let (status, body) = call(&server, &boss, "POST", json!({ "version": "99.0.0" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "UPDATE_VERSION_CHANGED");
    assert!(!request_file.exists());

    // Started: the request holds the run and the release tag, nothing more.
    let (status, body) = call(&server, &boss, "POST", json!({ "version": NEWER })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let run = body["data"]["runs"][0].clone();
    assert_eq!(run["status"], "RUNNING");
    assert_eq!(run["requested_by_name"], "Pengelola Server");
    let request: Value = serde_json::from_slice(&std::fs::read(&request_file).unwrap()).unwrap();
    assert_eq!(
        request,
        json!({ "id": run["id"], "version": format!("v{NEWER}") })
    );
    let (_, body) = call(&server, &boss, "POST", json!({ "version": NEWER })).await;
    assert_eq!(body["error"]["code"], "UPDATE_RUNNING");

    // What root reports is what the screen shows.
    std::fs::remove_file(&request_file).unwrap();
    let report = |state: &str, message: Value| {
        std::fs::write(
            dir.join("status.json"),
            json!({ "id": run["id"], "state": state, "message": message, "finished_at": null })
                .to_string(),
        )
        .unwrap();
    };
    report("RUNNING", Value::Null);
    std::fs::write(dir.join("step"), "BACKUP\n").unwrap();
    std::fs::write(dir.join("log.txt"), "Mencadangkan database\n").unwrap();
    let (_, body) = call(&server, &boss, "GET", Value::Null).await;
    assert_eq!(body["data"]["step"], "BACKUP");
    assert_eq!(body["data"]["log"], "Mencadangkan database");
    report("FAILED", json!("disk penuh."));
    let (_, body) = call(&server, &boss, "GET", Value::Null).await;
    assert_eq!(body["data"]["runs"][0]["status"], "FAILED");
    assert_eq!(body["data"]["runs"][0]["message"], "disk penuh.");
    assert_eq!(body["data"]["step"], Value::Null);

    // Nobody picked it up: closed, and taken back so it does not start later.
    let (status, _) = call(&server, &boss, "POST", json!({ "version": NEWER })).await;
    assert_eq!(status, StatusCode::OK);
    sqlx::query(
        "UPDATE core_update_runs SET requested_at = NOW() - INTERVAL '3 minutes'
         WHERE status = 'RUNNING'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (_, body) = call(&server, &boss, "GET", Value::Null).await;
    assert_eq!(body["data"]["runs"][0]["status"], "FAILED");
    assert!(!request_file.exists());
    std::fs::remove_dir_all(&dir).unwrap();

    // A panel: called once with its token and body, and only after a backup is confirmed.
    type Seen = Arc<Mutex<Vec<(String, String, String)>>>;
    let seen: Seen = Arc::default();
    let log = seen.clone();
    let panel = Router::new()
        .route(
            "/deploy",
            post(move |headers: HeaderMap, body: Bytes| async move {
                let get = |name: &str| {
                    headers
                        .get(name)
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or_default()
                        .to_string()
                };
                log.lock().unwrap().push((
                    get("authorization"),
                    get("x-api-key"),
                    String::from_utf8_lossy(&body).into_owned(),
                ));
            }),
        )
        .route("/refuse", post(|| async { StatusCode::UNAUTHORIZED }));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, panel).await });
    let settings = |path: &str| UpdateSettings {
        state_dir: dir.clone(),
        webhook_url: Some(format!("http://{address}/{path}")),
        webhook_token: Some("rahasia-uji".into()),
        webhook_body: Some("{\"composeId\":\"abc\"}".into()),
        ..UpdateSettings::default()
    };

    let server = app(&pool, settings("deploy"));
    let (_, body) = call(&server, &boss, "POST", json!({ "version": NEWER })).await;
    assert_eq!(body["error"]["code"], "UPDATE_BACKUP_UNCONFIRMED");
    let (status, body) = call(
        &server,
        &boss,
        "POST",
        json!({ "version": NEWER, "backup_confirmed": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body.to_string().contains("rahasia-uji"));
    assert_eq!(
        *seen.lock().unwrap(),
        [(
            "Bearer rahasia-uji".to_string(),
            "rahasia-uji".to_string(),
            "{\"composeId\":\"abc\"}".to_string()
        )]
    );
    // The new version answers: it is running, so the update succeeded.
    sqlx::query("UPDATE core_update_runs SET from_version = '0.0.1' WHERE status = 'RUNNING'")
        .execute(&pool)
        .await
        .unwrap();
    let (_, body) = call(&server, &boss, "GET", Value::Null).await;
    assert_eq!(body["data"]["runs"][0]["status"], "SUCCEEDED");

    let server = app(&pool, settings("refuse"));
    let (_, body) = call(
        &server,
        &boss,
        "POST",
        json!({ "version": NEWER, "backup_confirmed": true }),
    )
    .await;
    assert_eq!(body["error"]["code"], "UPDATE_NOT_STARTED", "{body}");
    assert!(!body.to_string().contains(&address.to_string()));

    // Nothing newer: nothing to do.
    sqlx::query("UPDATE core_version_state SET latest_version = $1 WHERE id = 1")
        .bind(current_version())
        .execute(&pool)
        .await
        .unwrap();
    let (_, body) = call(
        &server,
        &boss,
        "POST",
        json!({ "version": current_version(), "backup_confirmed": true }),
    )
    .await;
    assert_eq!(body["error"]["code"], "UPDATE_NOT_NEEDED", "{body}");

    let audited: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT count(*) FROM core_audit_logs
             WHERE action = 'SYSTEM_UPDATE_STARTED' AND entity_id = $1::uuid",
        )
        .bind(run["id"].as_str().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!(audited, 1);
}

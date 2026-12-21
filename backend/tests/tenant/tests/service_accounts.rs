//! Service accounts + API keys — the hash is stored, permissions follow a non-admin role,
//! rotation and revocation take effect immediately. Skipped without `DATABASE_URL`.
mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, JwtClaims};
use edutren_core::permissions::{Permission, require_permission};
use edutren_core::service_accounts;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::{ApiResponse, AppError};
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

fn suffix() -> String {
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji akun layanan dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

struct Fixture {
    pool: PgPool,
    state: AppState,
    institution: Uuid,
    admin_token: String,
    teacher_token: String,
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let institution = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga API Key')",
        )
        .bind(institution)
        .bind(format!("LMB-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);

    let mut tokens = Vec::new();
    for role in ["INSTITUTION_ADMIN", "TEACHER"] {
        let user = Uuid::now_v7();
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, $3, 'tidak-dipakai')",
            )
            .bind(user)
            .bind(format!("{}-{}@uji.local", role.to_lowercase(), suffix()))
            .bind(role)
            .execute(&pool),
        )
        .await
        .expect("pengguna uji");
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, institution_id, role_code)
                 VALUES ($1, $2, 'INSTITUTION', $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(user)
            .bind(institution)
            .bind(role)
            .execute(&pool),
        )
        .await
        .expect("keanggotaan uji");
        let claims = JwtClaims {
            sub: user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: None,
            institution_id: Some(institution),
            role_code: Some(role.to_string()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        tokens.push(
            encode(
                &Header::default(),
                &claims,
                &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
            )
            .expect("token uji"),
        );
    }
    let teacher_token = tokens.pop().expect("token guru");
    let admin_token = tokens.pop().expect("token admin");

    Some(Fixture {
        pool,
        state,
        institution,
        admin_token,
        teacher_token,
    })
}

/// `whoami` proves the API key becomes a valid `AuthContext`; `admin-only`
/// proves the key does not get the `manage` permission.
async fn whoami(auth: AuthContext) -> axum::Json<ApiResponse<Value>> {
    axum::Json(ApiResponse::new(json!({
        "user_id": auth.user_id,
        "role_code": auth.role_code,
        "institution_id": auth.institution_id,
        "is_superadmin": auth.is_superadmin,
    })))
}

async fn admin_only(auth: AuthContext) -> Result<axum::Json<ApiResponse<bool>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    Ok(axum::Json(ApiResponse::new(true)))
}

fn api(state: &AppState) -> Router {
    service_accounts::router()
        .route("/whoami", get(whoami))
        .route("/admin-only", get(admin_only))
        .with_state(state.clone())
}

async fn call(
    app: &Router,
    token: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body uji");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// The lock/job/queue tables are shared state; tests that write them run one at a time
/// in this file so they do not interfere with each other in parallel.
static CATALOG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn akun_layanan_dibuat_didaftar_dan_peran_admin_ditolak() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    let (status, created) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        "/service-accounts",
        Some(json!({
            "name": "Integrasi Keuangan",
            "description": "Sinkronisasi tagihan",
            "role_code": "FINANCE",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat akun: {created}");
    let raw = created["data"]["api_key"].as_str().expect("kunci mentah");
    assert!(raw.starts_with("pk_"), "format kunci: {raw}");
    let account_id = created["data"]["account"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    assert_eq!(created["data"]["account"]["role_code"], "FINANCE");
    assert!(created["data"]["account"]["key_prefix"].as_str().is_some());

    // Only the hash is stored — the raw key is not in the database.
    let stored: Vec<String> = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT key_hash FROM core_api_keys WHERE service_account_id = $1")
            .bind(Uuid::parse_str(&account_id).expect("uuid"))
            .fetch_all(&fx.pool),
    )
    .await
    .expect("hash tersimpan");
    assert_eq!(stored.len(), 1);
    assert_ne!(stored[0], raw, "yang disimpan harus hash, bukan kunci");

    let (status, list) = call(
        &app,
        Some(&fx.admin_token),
        "GET",
        "/service-accounts",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "daftar: {list}");
    let rows = list["data"].as_array().expect("array");
    assert_eq!(rows.len(), 1);
    assert!(rows[0]["key_prefix"].as_str().is_some());

    // Roles with admin permission are rejected (no admin rights).
    let (status, denied) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        "/service-accounts",
        Some(json!({ "name": "Integrasi Admin", "role_code": "ADMIN" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "peran admin: {denied}");
    assert_eq!(denied["error"]["code"], "SERVICE_ACCOUNT_ROLE_NOT_ALLOWED");

    let (status, unknown) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        "/service-accounts",
        Some(json!({ "name": "Integrasi Aneh", "role_code": "TUKANG_SAPU" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "peran asing: {unknown}");
    assert_eq!(unknown["error"]["code"], "SERVICE_ACCOUNT_ROLE_UNKNOWN");

    // Non-admin users may not manage service accounts.
    let (status, denied) = call(
        &app,
        Some(&fx.teacher_token),
        "POST",
        "/service-accounts",
        Some(json!({ "name": "Integrasi Guru", "role_code": "FINANCE" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "guru: {denied}");
    assert_eq!(denied["error"]["code"], "PERMISSION_DENIED");
    let (status, _) = call(
        &app,
        Some(&fx.teacher_token),
        "GET",
        "/service-accounts",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&app, None, "GET", "/service-accounts", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kunci_api_berperan_terbatas_dan_rotasi_langsung_berlaku() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    let (status, created) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        "/service-accounts",
        Some(json!({ "name": "Integrasi Kasir", "role_code": "CASHIER" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat: {created}");
    let first_key = created["data"]["api_key"]
        .as_str()
        .expect("kunci")
        .to_string();
    let account_id = created["data"]["account"]["id"]
        .as_str()
        .expect("id")
        .to_string();

    // The API key is authenticated by the middleware and uses its account's role.
    let (status, whoami_body) = call(&app, Some(&first_key), "GET", "/whoami", None).await;
    assert_eq!(status, StatusCode::OK, "whoami: {whoami_body}");
    assert_eq!(whoami_body["data"]["role_code"], "CASHIER");
    assert_eq!(
        whoami_body["data"]["institution_id"],
        json!(fx.institution.to_string())
    );
    assert_eq!(whoami_body["data"]["is_superadmin"], false);
    // The CASHIER role has no `manage` permission.
    let (status, denied) = call(&app, Some(&first_key), "GET", "/admin-only", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "izin admin: {denied}");
    assert_eq!(denied["error"]["code"], "PERMISSION_DENIED");

    // Rotation: the old key dies instantly, the new key works.
    let (status, rotated) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        &format!("/service-accounts/{account_id}/keys"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "rotasi: {rotated}");
    let second_key = rotated["data"]["api_key"]
        .as_str()
        .expect("kunci baru")
        .to_string();
    assert_ne!(second_key, first_key);
    let (status, denied) = call(&app, Some(&first_key), "GET", "/whoami", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "kunci lama: {denied}");
    assert_eq!(denied["error"]["code"], "API_KEY_INVALID");
    let (status, _) = call(&app, Some(&second_key), "GET", "/whoami", None).await;
    assert_eq!(status, StatusCode::OK, "kunci baru harus hidup");

    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs
         WHERE action IN ('SERVICE_ACCOUNT_CREATED', 'SERVICE_ACCOUNT_KEY_ROTATED')",
    )
    .fetch_one(&fx.pool)
    .await
    .expect("audit");
    assert!(audited >= 2, "audit pembuatan dan rotasi");

    // Revoking the account disables all of its keys.
    let (status, _) = call(
        &app,
        Some(&fx.admin_token),
        "DELETE",
        &format!("/service-accounts/{account_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, denied) = call(&app, Some(&second_key), "GET", "/whoami", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "setelah cabut: {denied}");
    assert_eq!(denied["error"]["code"], "API_KEY_INVALID");

    // A revoked account cannot be rotated again.
    let (status, _) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        &format!("/service-accounts/{account_id}/keys"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kunci_kedaluwarsa_ditolak() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let (status, created) = call(
        &app,
        Some(&fx.admin_token),
        "POST",
        "/service-accounts",
        Some(json!({ "name": "Integrasi Lama", "role_code": "HR", "expires_in_days": 1 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat: {created}");
    let key = created["data"]["api_key"]
        .as_str()
        .expect("kunci")
        .to_string();
    tenant::scope(
        bypass(),
        sqlx::query("UPDATE core_api_keys SET expires_at = NOW() - INTERVAL '1 minute'")
            .execute(&fx.pool),
    )
    .await
    .expect("kedaluwarsakan");
    let (status, denied) = call(&app, Some(&key), "GET", "/whoami", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "kedaluwarsa: {denied}");
    assert_eq!(denied["error"]["code"], "API_KEY_INVALID");
}

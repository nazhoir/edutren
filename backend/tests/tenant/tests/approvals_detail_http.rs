//! Detail permintaan persetujuan lewat HTTP (`GET /api/v1/approvals/{id}`):
//! kolom rinci, peran penyetuju langkah aktif, dan `404` untuk id asing.
//! Database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::{Next, from_fn_with_state},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, JwtClaims, RouteAudience, module_guard, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::ModuleCode;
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
        eprintln!("uji detail approval dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    Some((state, pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest(
            "/api/v1/approvals",
            mod_approvals::router().layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Approvals,
                        req,
                        next,
                    )
                },
            )),
        )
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

async fn call(app: &Router, token: &str, method: &str, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("request uji");
    let mut request = request;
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

struct Fixture {
    scope: Uuid,
    user: Uuid,
    request: Uuid,
}

async fn seed(pool: &PgPool) -> Fixture {
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let request = Uuid::now_v7();
    let category = Uuid::now_v7();
    let code = format!("UJI{}", &scope.simple().to_string()[24..]);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Detail')",
        )
        .bind(scope)
        .bind(&code)
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pemohon Uji', 'x')",
        )
        .bind(user)
        .bind(format!("detail-{code}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES ($1, 'INSTITUTION', $2, 'approvals')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(pool)
        .await
        .expect("modul approvals aktif");
        sqlx::query(
            "INSERT INTO mod_approval_categories (id, scope_type, scope_id, code, name)
             VALUES ($1, 'INSTITUTION', $2, 'UJI', 'Kategori Uji')",
        )
        .bind(category)
        .bind(scope)
        .execute(pool)
        .await
        .expect("kategori uji");
        for (order, role) in [(1_i32, "PRINCIPAL"), (2, "INSTITUTION_ADMIN")] {
            sqlx::query(
                "INSERT INTO mod_approval_steps (id, category_id, step_order, approver_role)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(category)
            .bind(order)
            .bind(role)
            .execute(pool)
            .await
            .expect("langkah uji");
        }
        sqlx::query(
            "INSERT INTO mod_approval_requests
                 (id, scope_type, scope_id, module_code, entity_id, stage, status,
                  requester_id, category_id, current_step, title)
             VALUES ($1, 'INSTITUTION', $2, 'academic', $3, 'create', 'PENDING',
                     $4, $5, 2, 'Tambah Tahun Ajaran')",
        )
        .bind(request)
        .bind(scope)
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(category)
        .execute(pool)
        .await
        .expect("permintaan uji");
    })
    .await;
    Fixture {
        scope,
        user,
        request,
    }
}

#[tokio::test]
async fn detail_menyertakan_kolom_rinci_dan_peran_penyetuju() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let router = app(&state);
    let auth = token(&state, fx.user, fx.scope);

    let (status, body) = call(
        &router,
        &auth,
        "GET",
        &format!("/api/v1/approvals/{}", fx.request),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["id"], json!(fx.request));
    assert_eq!(body["data"]["title"], json!("Tambah Tahun Ajaran"));
    assert_eq!(body["data"]["current_step"], json!(2));
    assert_eq!(
        body["data"]["approver_role"],
        json!("INSTITUTION_ADMIN"),
        "peran penyetuju mengikuti langkah aktif"
    );
}

#[tokio::test]
async fn daftar_menyertakan_langkah_dan_peran_penyetuju() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let router = app(&state);
    let auth = token(&state, fx.user, fx.scope);

    let (status, body) = call(&router, &auth, "GET", "/api/v1/approvals").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let item = body["data"]
        .as_array()
        .expect("daftar")
        .iter()
        .find(|row| row["id"] == json!(fx.request))
        .expect("permintaan uji ada di daftar");
    assert_eq!(item["current_step"], json!(2));
    assert_eq!(item["approver_role"], json!("INSTITUTION_ADMIN"));
}

#[tokio::test]
async fn detail_id_asing_404() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let router = app(&state);
    let auth = token(&state, fx.user, fx.scope);

    let (status, body) = call(
        &router,
        &auth,
        "GET",
        &format!("/api/v1/approvals/{}", Uuid::now_v7()),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("APPROVAL_NOT_FOUND"));
}

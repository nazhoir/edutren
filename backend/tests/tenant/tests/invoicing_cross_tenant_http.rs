//! Bills owned by foundation B cannot be paid or charged from foundation A's token
//! (`POST /api/v1/invoicing/parent-invoices/{id}/pay` and `.../{id}/gateway-charge`).
//! The scope comes from the token (F1.02). Real database; skipped when `DATABASE_URL` is unavailable.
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
        eprintln!("uji tagihan lintas yayasan dilewati: DATABASE_URL tidak di-set");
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
            "/api/v1/invoicing",
            mod_invoicing::router().layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Invoicing,
                        req,
                        next,
                    )
                },
            )),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn role_token(state: &AppState, user: Uuid, foundation: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: Some(foundation),
        institution_id: None,
        role_code: Some(role.into()),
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

async fn post_json(app: &Router, token: &str, uri: &str, body: Value) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

struct Fixture {
    foundation_a: Uuid,
    user: Uuid,
    invoice_b: Uuid,
}

/// Foundation A (with the invoicing module active) and a bill owned by foundation B.
/// `gateway` adds the payment provider module for foundation A.
async fn seed(pool: &PgPool, gateway: bool) -> Fixture {
    let foundation_a = Uuid::now_v7();
    let foundation_b = Uuid::now_v7();
    let user = Uuid::now_v7();
    let student_b = Uuid::now_v7();
    let invoice_b = Uuid::now_v7();
    let tag = &invoice_b.simple().to_string()[20..];

    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Bendahara Uji A', 'x')",
        )
        .bind(user)
        .bind(format!("xtenant-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
        let mut modules = vec!["invoicing"];
        if gateway {
            modules.push("payments_gateway");
            // The gateway-charge route belongs to the `payments` facet (edutren-shared/src/facets.rs).
            modules.push("payments");
        }
        for module in modules {
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                 VALUES ($1, 'FOUNDATION', $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(foundation_a)
            .bind(module)
            .execute(pool)
            .await
            .expect("modul yayasan A");
        }
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'FOUNDATION', $2, $3, 'Siswa Uji B', '2010-01-01')",
        )
        .bind(student_b)
        .bind(foundation_b)
        .bind(format!("X{tag}"))
        .execute(pool)
        .await
        .expect("siswa uji yayasan B");
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoices
                 (id, scope_type, scope_id, invoice_number, student_id, total_minor, status)
             VALUES ($1, 'FOUNDATION', $2, $3, $4, 100000, 'UNPAID')",
        )
        .bind(invoice_b)
        .bind(foundation_b)
        .bind(format!("INV-XT-{tag}"))
        .bind(student_b)
        .execute(pool)
        .await
        .expect("tagihan uji yayasan B");
    })
    .await;

    Fixture {
        foundation_a,
        user,
        invoice_b,
    }
}

async fn invoice_state(pool: &PgPool, invoice: Uuid) -> (i64, String) {
    tenant::scope(bypass(), async {
        sqlx::query_as("SELECT paid_minor, status FROM m_invoicing.mod_invoices WHERE id = $1")
            .bind(invoice)
            .fetch_one(pool)
            .await
            .expect("baca tagihan uji")
    })
    .await
}

#[tokio::test]
async fn tagihan_yayasan_lain_tidak_dapat_dibayar() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool, false).await;
    let app = app(&state);
    let token = role_token(&state, fx.user, fx.foundation_a, "TREASURER");
    let uri = format!("/api/v1/invoicing/parent-invoices/{}/pay", fx.invoice_b);
    let (status, body) = post_json(
        &app,
        &token,
        &uri,
        json!({ "channel": "CASH", "amount_minor": 1000 }),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "respons: {body}");
    assert!(body.contains("INVOICE_NOT_FOUND"), "respons: {body}");
    let (paid, status_db) = invoice_state(&pool, fx.invoice_b).await;
    assert_eq!(paid, 0, "tagihan yayasan B tidak boleh berubah");
    assert_eq!(status_db, "UNPAID");
}

#[tokio::test]
async fn tagihan_yayasan_lain_tidak_dapat_ditagihkan_ke_gateway() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool, true).await;
    let app = app(&state);
    let token = role_token(&state, fx.user, fx.foundation_a, "TREASURER");
    let uri = format!("/api/v1/invoicing/{}/gateway-charge", fx.invoice_b);
    let (status, body) = post_json(&app, &token, &uri, json!({ "method": "VA_BCA" })).await;

    assert_eq!(status, StatusCode::NOT_FOUND, "respons: {body}");
    assert!(body.contains("INVOICE_NOT_FOUND"), "respons: {body}");
    let (_, status_db) = invoice_state(&pool, fx.invoice_b).await;
    assert_eq!(status_db, "UNPAID", "tagihan yayasan B tidak boleh berubah");
}

#[tokio::test]
async fn admin_yayasan_tidak_mengisi_pembayaran() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool, false).await;
    let token = role_token(&state, fx.user, fx.foundation_a, "FOUNDATION_ADMIN");
    let uri = format!("/api/v1/invoicing/parent-invoices/{}/pay", fx.invoice_b);
    let (status, body) = post_json(
        &app(&state),
        &token,
        &uri,
        json!({ "channel": "CASH", "amount_minor": 1000 }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "respons: {body}");
    assert!(
        body.contains("FOUNDATION_ADMIN_READ_ONLY"),
        "respons: {body}"
    );
}

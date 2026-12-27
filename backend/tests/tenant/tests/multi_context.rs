//! F2.05: one account, many roles. One account is a Foundation admin, a teacher in institution A,
//! a guardian in institution B, and an employee in institution C. Switching context through
//! `POST /api/v1/auth/switch-context` without logging in again; the active context in the new token
//! matches the chosen membership; memberships of other accounts or inactive ones are rejected.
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
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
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
        eprintln!("uji multi-konteks dilewati: DATABASE_URL tidak di-set");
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
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: None,
        role_code: None,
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

async fn call(app: &Router, token: &str, body: Value) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/switch-context")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "10.20.0.5:40000".parse::<std::net::SocketAddr>().unwrap(),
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

/// (id, user, scope, foundation, institution, role, aktif)
type MembershipRow = (
    Uuid,
    Uuid,
    &'static str,
    Option<Uuid>,
    Option<Uuid>,
    &'static str,
    bool,
);

struct Fixture {
    user: Uuid,
    other_user: Uuid,
    foundation: Uuid,
    lembaga_a: Uuid,
    lembaga_b: Uuid,
    lembaga_c: Uuid,
    m_yayasan: Uuid,
    m_guru_a: Uuid,
    m_wali_b: Uuid,
    m_pegawai_c: Uuid,
    m_orang_lain: Uuid,
    m_nonaktif: Uuid,
}

async fn seed(pool: &PgPool) -> Fixture {
    let suffix = Uuid::now_v7().simple().to_string();
    let tag = &suffix[20..];
    let user = Uuid::now_v7();
    let other_user = Uuid::now_v7();
    let foundation = Uuid::now_v7();
    let lembaga_a = Uuid::now_v7();
    let lembaga_b = Uuid::now_v7();
    let lembaga_c = Uuid::now_v7();
    let lembaga_d = Uuid::now_v7();
    let hash = edutren_identity::auth::hash_password("Benar-Sekali-2026").expect("hash");

    tenant::scope(bypass(), async {
        for (id, label) in [(user, "utama"), (other_user, "lain")] {
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
                 VALUES ($1, $2, $3, $4, TRUE, FALSE)",
            )
            .bind(id)
            .bind(format!("multi-{label}-{}@uji.test", id.simple()))
            .bind(format!("Pengguna Multi {label}"))
            .bind(&hash)
            .execute(pool)
            .await
            .expect("akun uji");
        }
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji Multi Konteks')",
        )
        .bind(foundation)
        .bind(format!("MCF{tag}"))
        .execute(pool)
        .await
        .expect("yayasan uji");
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji A')",
        )
        .bind(lembaga_a)
        .bind(foundation)
        .bind(format!("MCA{tag}"))
        .execute(pool)
        .await
        .expect("lembaga A");
        for (id, code, name) in [
            (lembaga_b, format!("MCB{tag}"), "Lembaga Uji B"),
            (lembaga_c, format!("MCC{tag}"), "Lembaga Uji C"),
            (lembaga_d, format!("MCD{tag}"), "Lembaga Uji D"),
        ] {
            sqlx::query(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                 VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, $3)",
            )
            .bind(id)
            .bind(code)
            .bind(name)
            .execute(pool)
            .await
            .expect("lembaga mandiri uji");
        }
    })
    .await;

    let m_yayasan = Uuid::now_v7();
    let m_guru_a = Uuid::now_v7();
    let m_wali_b = Uuid::now_v7();
    let m_pegawai_c = Uuid::now_v7();
    let m_orang_lain = Uuid::now_v7();
    let m_nonaktif = Uuid::now_v7();
    tenant::scope(bypass(), async {
        let rows: [MembershipRow; 6] = [
            (
                m_yayasan,
                user,
                "FOUNDATION",
                Some(foundation),
                None,
                "FOUNDATION_ADMIN",
                true,
            ),
            (
                m_guru_a,
                user,
                "INSTITUTION",
                None,
                Some(lembaga_a),
                "TEACHER",
                true,
            ),
            (
                m_wali_b,
                user,
                "GUARDIAN",
                None,
                Some(lembaga_b),
                "GUARDIAN",
                true,
            ),
            (
                m_pegawai_c,
                user,
                "INSTITUTION",
                None,
                Some(lembaga_c),
                "STAFF",
                true,
            ),
            (
                m_orang_lain,
                other_user,
                "INSTITUTION",
                None,
                Some(lembaga_d),
                "STAFF",
                true,
            ),
            (
                m_nonaktif,
                user,
                "INSTITUTION",
                None,
                Some(lembaga_d),
                "STAFF",
                false,
            ),
        ];
        for (id, owner, scope, foundation_id, institution_id, role, active) in rows {
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, foundation_id, institution_id, role_code, is_active)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(id)
            .bind(owner)
            .bind(scope)
            .bind(foundation_id)
            .bind(institution_id)
            .bind(role)
            .bind(active)
            .execute(pool)
            .await
            .expect("keanggotaan uji");
        }
    })
    .await;

    Fixture {
        user,
        other_user,
        foundation,
        lembaga_a,
        lembaga_b,
        lembaga_c,
        m_yayasan,
        m_guru_a,
        m_wali_b,
        m_pegawai_c,
        m_orang_lain,
        m_nonaktif,
    }
}

async fn cleanup(pool: &PgPool, fx: &Fixture) {
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_context_memberships WHERE user_id = ANY($1)")
            .bind(vec![fx.user, fx.other_user])
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_users WHERE id = ANY($1)")
            .bind(vec![fx.user, fx.other_user])
            .execute(pool)
            .await
            .ok();
    })
    .await;
}

fn decode_claims(state: &AppState, jwt: &str) -> JwtClaims {
    decode::<JwtClaims>(
        jwt,
        &DecodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
        &Validation::default(),
    )
    .expect("token hasil pindah konteks harus valid")
    .claims
}

#[tokio::test]
async fn satu_akun_pindah_konteks_tanpa_login_ulang() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let app = app(&state);
    let mut jwt = token(&state, fx.user);

    // The context list holds all active memberships (four), without the inactive one.
    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_guru_a })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let contexts = body["data"]["available_contexts"]
        .as_array()
        .expect("daftar konteks");
    assert_eq!(contexts.len(), 4, "{contexts:?}");
    assert!(
        contexts.iter().all(|c| c["id"] != json!(fx.m_nonaktif)),
        "keanggotaan nonaktif tidak boleh tampil"
    );

    // Teacher in institution A.
    let active = &body["data"]["active_context"];
    assert_eq!(active["role_code"], "TEACHER");
    assert_eq!(active["institution_id"], json!(fx.lembaga_a));
    let claims = decode_claims(&state, body["data"]["access_token"].as_str().unwrap());
    assert_eq!(claims.sub, fx.user);
    assert_eq!(claims.institution_id, Some(fx.lembaga_a));
    assert_eq!(claims.role_code.as_deref(), Some("TEACHER"));
    jwt = body["data"]["access_token"].as_str().unwrap().to_string();

    // Switch to guardian in institution B with the newly issued token.
    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_wali_b })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["active_context"]["role_code"], "GUARDIAN");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_b)
    );
    let claims = decode_claims(&state, body["data"]["access_token"].as_str().unwrap());
    assert_eq!(claims.institution_id, Some(fx.lembaga_b));
    jwt = body["data"]["access_token"].as_str().unwrap().to_string();

    // Switch to Foundation admin: foundation context, without an institution.
    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_yayasan })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["active_context"]["foundation_id"],
        json!(fx.foundation)
    );
    assert!(body["data"]["active_context"]["institution_id"].is_null());
    let claims = decode_claims(&state, body["data"]["access_token"].as_str().unwrap());
    assert_eq!(claims.foundation_id, Some(fx.foundation));
    assert_eq!(claims.institution_id, None);
    jwt = body["data"]["access_token"].as_str().unwrap().to_string();

    // Employee in institution C.
    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_pegawai_c })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["active_context"]["role_code"], "STAFF");
    assert_eq!(
        body["data"]["active_context"]["institution_id"],
        json!(fx.lembaga_c)
    );

    cleanup(&pool, &fx).await;
}

#[tokio::test]
async fn pindah_ke_keanggotaan_orang_lain_atau_nonaktif_ditolak() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let fx = seed(&pool).await;
    let app = app(&state);
    let jwt = token(&state, fx.user);

    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_orang_lain })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "CONTEXT_NOT_ACCESSIBLE");

    let (status, body) = call(&app, &jwt, json!({ "membership_id": fx.m_nonaktif })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "CONTEXT_NOT_ACCESSIBLE");

    // Another account cannot use this account's memberships.
    let other_jwt = token(&state, fx.other_user);
    let (status, body) = call(&app, &other_jwt, json!({ "membership_id": fx.m_guru_a })).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"]["code"], "CONTEXT_NOT_ACCESSIBLE");

    cleanup(&pool, &fx).await;
}

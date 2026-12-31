//! K-51 (P0-1): one numbering source `core_number_formats`. An e2e test without HTTP:
//! changing the pattern through the domain `upsert`/preview functions makes the next issuers
//! (invoices/invoicing, letters per kind, journals) produce numbers that follow the pattern;
//! the preview and issuance use the same renderer.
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
use edutren_core::middleware::{
    AuthContext, ClientPlatform, ContextScopeType, JwtClaims, tenant_scope,
};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::SequenceNumberEngine;
use edutren_shared::numbering::{
    PatternContext, next_number, next_number_with_kind, render_pattern_at,
};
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
        eprintln!("uji penomoran dilewati: DATABASE_URL tidak di-set");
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
        .nest("/api/v1/number-formats", edutren_core::numbering::router())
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

fn auth(user: Uuid, scope: Uuid) -> AuthContext {
    AuthContext {
        user_id: user,
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope),
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some("INSTITUTION_ADMIN".into()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"));
    let bytes = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            serde_json::to_vec(&value).unwrap()
        }
        None => Vec::new(),
    };
    let mut request = builder.body(Body::from(bytes)).expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.11:40000"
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

async fn institution(pool: &PgPool) -> (Uuid, Uuid) {
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let tag = Uuid::new_v4().simple().to_string()[..10].to_string();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Nomor')",
        )
        .bind(scope)
        .bind(format!("NUM{tag}"))
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("nomor-{tag}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    (scope, user)
}

async fn cleanup(pool: &PgPool, scope: Uuid) {
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_sequences WHERE scope_id = $1")
            .bind(scope)
            .execute(pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_number_formats WHERE scope_id = $1")
            .bind(scope)
            .execute(pool)
            .await
            .ok();
    })
    .await;
}

#[tokio::test]
async fn pola_invoice_dari_numbering_menentukan_nomor_faktur_berikutnya() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user) = institution(&pool).await;
    let router = app(&state);
    let tok = token(&state, user, scope);

    // Before it is set: the default format of the INVOICE subject.
    let now = edutren_shared::numbering::indonesian_now();
    let year = chrono::Datelike::year(&now);
    let month = chrono::Datelike::month(&now);
    let mut tx = edutren_core::db::begin_tenant_tx(&pool, None, Some(scope))
        .await
        .unwrap();
    let first = SequenceNumberEngine::next_formatted(&mut tx, scope, "invoice", "INV")
        .await
        .unwrap();
    assert_eq!(first, format!("INV/{year}/{month:02}/00001"));

    // Change the invoice pattern through the `/numbering` API (the same endpoint the page calls).
    // The reset period stays MONTHLY so the running sequence bucket is used.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({
            "subject": "INVOICE",
            "pattern": "FAK/{TAHUN}/{BULAN_ROMAWI}/{SEQ:4}",
            "reset_period": "MONTHLY",
            "padding": 4
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"]["pattern"],
        "FAK/{TAHUN}/{BULAN_ROMAWI}/{SEQ:4}"
    );

    // The next issuer (the invoicing module calls `next_formatted(..., "invoice", ...)`)
    // follows the new pattern right away; the sequence continues (2) in the same monthly bucket.
    let second = SequenceNumberEngine::next_formatted(&mut tx, scope, "invoice", "INV")
        .await
        .unwrap();
    let roman = [
        "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
    ][month as usize - 1];
    assert_eq!(second, format!("FAK/{year}/{roman}/0002"));

    // Preview parity: the same pattern + `seq` gives a result identical to the issuer.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats/preview",
        &tok,
        Some(json!({ "pattern": "FAK/{TAHUN}/{BULAN_ROMAWI}/{SEQ:4}", "seq": 2, "padding": 4 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["preview"], second.as_str(), "{body}");
    let direct = render_pattern_at(
        "FAK/{TAHUN}/{BULAN_ROMAWI}/{SEQ:4}",
        2,
        4,
        &PatternContext::default(),
        now,
    );
    assert_eq!(direct, second);
    tx.commit().await.unwrap();
    cleanup(&pool, scope).await;
}

#[tokio::test]
async fn surat_per_jenis_memakai_format_kind_dan_fallback_subjek() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user) = institution(&pool).await;
    let router = app(&state);
    let tok = token(&state, user, scope);

    // The LETTER subject default format.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({ "subject": "LETTER", "pattern": "SUR/{TAHUN}/{SEQ:4}", "reset_period": "YEARLY" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // A format specific to the UNDANGAN kind (the same reset bucket as the subject format so
    // the sequence source is the same; the pattern and digit width differ).
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({
            "subject": "LETTER", "kind": "UNDANGAN",
            "pattern": "UND/{TAHUN}/{SEQ:3}", "reset_period": "YEARLY", "padding": 3
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // The list holds two different formats for the same subject.
    let (status, body) = call(
        &router,
        Method::GET,
        "/api/v1/number-formats?subject=LETTER",
        &tok,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let kinds: Vec<Option<&str>> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["kind"].as_str())
        .collect();
    assert!(kinds.contains(&None), "{kinds:?}");
    assert!(kinds.contains(&Some("UNDANGAN")), "{kinds:?}");

    let ctx = PatternContext::default();
    let year = chrono::Datelike::year(&edutren_shared::numbering::indonesian_now());
    let mut tx = edutren_core::db::begin_tenant_tx(&pool, None, Some(scope))
        .await
        .unwrap();
    // One `core_sequences` sequence source per subject: different kinds take the next
    // sequence number but the pattern + digit width follow their kind's format.
    let undangan = next_number_with_kind(&mut tx, scope, None, "LETTER", Some("UNDANGAN"), &ctx)
        .await
        .unwrap();
    assert_eq!(undangan, format!("UND/{year}/001"));
    // Other kinds without a specific format use the LETTER subject default format.
    let sk = next_number_with_kind(&mut tx, scope, None, "LETTER", Some("SK"), &ctx)
        .await
        .unwrap();
    assert_eq!(sk, format!("SUR/{year}/0002"));
    // Letters without a kind also use the subject default format; `undangan` is normalized → UNDANGAN.
    let undangan2 = next_number_with_kind(&mut tx, scope, None, "LETTER", Some("undangan"), &ctx)
        .await
        .unwrap();
    assert_eq!(undangan2, format!("UND/{year}/003"));
    let plain = next_number(&mut tx, scope, None, "LETTER", &ctx)
        .await
        .unwrap();
    assert_eq!(plain, format!("SUR/{year}/0004"));
    tx.commit().await.unwrap();
    cleanup(&pool, scope).await;
}

#[tokio::test]
async fn issue_surat_memakai_jenis_dan_subjek_baru_ditolak_tak_dikenal() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (scope, user) = institution(&pool).await;
    let router = app(&state);
    let tok = token(&state, user, scope);

    // Unknown subject/kind is rejected.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({ "subject": "TIDAK_ADA", "pattern": "X/{SEQ:3}" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_SUBJECT", "{body}");

    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({ "subject": "LETTER", "kind": "ada spasi", "pattern": "X/{SEQ:3}" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_KIND", "{body}");

    // A pattern without a sequence token is rejected.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({ "subject": "LETTER", "pattern": "TANPA-URUTAN" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "INVALID_PATTERN", "{body}");

    // Issuing a real letter via `mod-letters` selects `(LETTER, UNDANGAN)`.
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/number-formats",
        &tok,
        Some(json!({
            "subject": "LETTER", "kind": "UNDANGAN",
            "pattern": "UND/{TAHUN}/{BULAN}/{SEQ:3}", "reset_period": "YEARLY", "padding": 3
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (id, number) = mod_letters::issue_letter_number(
        &state,
        &auth(user, scope),
        "Rapat wali murid",
        "Mohon hadir.",
        Some("UNDANGAN"),
    )
    .await
    .expect("terbit surat");
    let now = edutren_shared::numbering::indonesian_now();
    let expected = format!(
        "UND/{}/{:02}/001",
        chrono::Datelike::year(&now),
        chrono::Datelike::month(&now)
    );
    assert_eq!(number, expected);

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM m_letters.mod_letters WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .ok();
    })
    .await;
    cleanup(&pool, scope).await;
}

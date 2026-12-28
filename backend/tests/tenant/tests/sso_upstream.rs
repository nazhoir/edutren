//! External IdPs (Google Workspace / Microsoft Entra) are tested against a
//! fake IdP server on localhost (`EDUTREN_SSO_UPSTREAM_BASE_URL`), so the
//! start → callback → ticket exchange flow runs without internet. Skipped when
//! `DATABASE_URL` is missing.
mod common;

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    extract::{Query, State},
    http::{Request, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::JwtClaims;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_identity::sso;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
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
        eprintln!("uji SSO upstream dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

/// The identity returned by the fake IdP; tests change its content per case.
#[derive(Clone)]
struct FakeIdentity {
    email: String,
    email_verified: bool,
}

struct FakeIdp {
    base_url: String,
    identity: Arc<std::sync::Mutex<FakeIdentity>>,
}

struct FakeState {
    base_url: String,
    encoding: EncodingKey,
    jwk: Value,
    client_id: String,
    identity: Arc<std::sync::Mutex<FakeIdentity>>,
}

/// Fake IdP: `/google/authorize` redirects back with a code, `/google/token`
/// exchanges that code for an EdDSA `id_token`, `/google/jwks` publishes the key.
async fn start_fake_idp(client_id: String, email: String) -> Option<FakeIdp> {
    let (signing_key, key_id) = sso::generate_signing_key().ok()?;
    let pkcs8 = hex::decode(&signing_key).ok()?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(&pkcs8).ok()?;
    use ring::signature::KeyPair as _;
    let public = URL_SAFE_NO_PAD.encode(keypair.public_key().as_ref());
    let identity = Arc::new(std::sync::Mutex::new(FakeIdentity {
        email,
        email_verified: true,
    }));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.ok()?;
    let addr = listener.local_addr().ok()?;
    let base_url = format!("http://{addr}");
    let state = Arc::new(FakeState {
        base_url: base_url.clone(),
        encoding: EncodingKey::from_ed_der(&pkcs8),
        jwk: json!({
            "kty": "OKP",
            "crv": "Ed25519",
            "x": public,
            "kid": key_id,
            "alg": "EdDSA",
            "use": "sig",
        }),
        client_id,
        identity: identity.clone(),
    });

    let app = Router::new()
        .route(
            "/google/authorize",
            get(|Query(query): Query<HashMap<String, String>>| async move {
                // Provider behavior: code + state are returned to redirect_uri.
                let redirect = query.get("redirect_uri").cloned().unwrap_or_default();
                let state = query.get("state").cloned().unwrap_or_default();
                let target = format!("{redirect}?code=FAKE_CODE&state={state}");
                Redirect::temporary(&target).into_response()
            }),
        )
        .route("/google/token", post(fake_token))
        .route("/google/jwks", get(fake_jwks))
        .with_state(state);

    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("IdP palsu berhenti: {error}");
        }
    });

    Some(FakeIdp { base_url, identity })
}

async fn fake_token(State(state): State<Arc<FakeState>>) -> Response {
    let identity = state.identity.lock().map(|v| v.clone()).ok();
    let Some(identity) = identity else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let claims = json!({
        "iss": format!("{}/google", state.base_url),
        "aud": state.client_id,
        "sub": "fake-subject",
        "email": identity.email,
        "email_verified": identity.email_verified,
        "name": "Guru SSO",
        "iat": 1_700_000_000u32,
        "exp": 4_000_000_000u32,
    });
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(
        state
            .jwk
            .get("kid")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    );
    let Ok(id_token) = encode(&header, &claims, &state.encoding) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    axum::Json(json!({
        "access_token": "fake-access",
        "id_token": id_token,
        "token_type": "Bearer",
        "expires_in": 3600,
    }))
    .into_response()
}

async fn fake_jwks(State(state): State<Arc<FakeState>>) -> Response {
    axum::Json(json!({ "keys": [state.jwk] })).into_response()
}

struct Fixture {
    pool: PgPool,
    state: AppState,
    institution: Uuid,
    user: Uuid,
    token: String,
    host: String,
    idp: FakeIdp,
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let client_id = format!("google-{}", suffix());
    let institution = Uuid::now_v7();
    let code = format!("LMB-{}", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga SSO Upstream')",
        )
        .bind(institution)
        .bind(&code)
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");

    let host = format!("upstream-{}.uji.local", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_domain_bindings
                 (id, scope_type, scope_id, target_type, hostname, verification_status)
             VALUES ($1, 'INSTITUTION', $2, 'WORKSPACE', $3, 'VERIFIED')",
        )
        .bind(Uuid::now_v7())
        .bind(institution)
        .bind(&host)
        .execute(&pool),
    )
    .await
    .expect("binding domain uji");

    let user = Uuid::now_v7();
    let email = format!("guru-{}@uji.local", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Guru SSO', 'tidak-dipakai')",
        )
        .bind(user)
        .bind(&email)
        .execute(&pool),
    )
    .await
    .expect("pengguna uji");
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_context_memberships
                 (id, user_id, scope_type, institution_id, role_code)
             VALUES ($1, $2, 'INSTITUTION', $3, 'INSTITUTION_ADMIN')",
        )
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(institution)
        .execute(&pool),
    )
    .await
    .expect("keanggotaan uji");

    let idp = start_fake_idp(client_id.clone(), email).await?;

    let (signing_key, key_id) = sso::generate_signing_key().expect("kunci uji");
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    config.sso_signing_key = Some(signing_key);
    config.sso_key_id = Some(key_id);
    config.sso_issuer = "https://sso.uji.local".to_string();
    config.sso_google_client_id = Some(client_id);
    config.sso_google_client_secret = Some("rahasia-uji".to_string());
    config.sso_upstream_base_url = Some(idp.base_url.clone());
    let state = AppState::new(pool.clone(), config);

    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution),
        role_code: Some("INSTITUTION_ADMIN".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji");

    Some(Fixture {
        pool,
        state,
        institution,
        user,
        token,
        host,
        idp,
    })
}

fn api(state: &AppState) -> Router {
    sso::router()
        .merge(Router::new().nest("/public", sso::public_router()))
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
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn call_redirect(app: &Router, uri: &str) -> (StatusCode, Option<String>) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    (
        response.status(),
        response
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string),
    )
}

/// Run start → browser → callback → ticket exchange until a session is obtained.
async fn sso_login(app: &Router, host: &str) -> Result<(StatusCode, Value), String> {
    let (status, start) = call(
        app,
        None,
        "GET",
        &format!("/public/upstream/google/start?host={host}"),
        None,
    )
    .await;
    if status != StatusCode::OK {
        return Ok((status, start));
    }
    let authorize_url = start["data"]["authorize_url"]
        .as_str()
        .ok_or("authorize_url tidak ada")?
        .to_string();
    // The "browser" opens the provider URL; the provider redirects back to the callback.
    // The redirect is not followed: its target is a callback host without DNS.
    let browser = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("klien uji: {e}"))?
        .get(&authorize_url)
        .send()
        .await
        .map_err(|e| format!("{e}"))?;
    let callback_url = browser
        .headers()
        .get(header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or("penyedia tidak mengalihkan")?;
    let query = callback_url
        .split_once('?')
        .map(|(_, q)| q)
        .unwrap_or_default();
    let (_status, location) =
        call_redirect(app, &format!("/public/upstream/google/callback?{query}")).await;
    let Some(location) = location else {
        // Error: take its JSON envelope so the error code can be checked.
        let uri = format!("/public/upstream/google/callback?{query}");
        return Ok(call(app, None, "GET", &uri, None).await);
    };
    let ticket = location
        .split_once("ticket=")
        .map(|(_, value)| value.to_string())
        .unwrap_or_default();
    let (status, session) = call(
        app,
        None,
        "POST",
        "/public/upstreams/redeem",
        Some(json!({ "ticket": ticket })),
    )
    .await;
    Ok((status, session))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn login_upstream_google_dan_tukar_tiket() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // Per-workspace policy: only the test domain, no auto-provision.
    let (status, policy) = call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": ["@uji.local"], "auto_provision": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "kebijakan: {policy}");
    assert_eq!(policy["data"]["provider"], "GOOGLE");
    assert_eq!(policy["data"]["allowed_domains"][0], "uji.local");
    assert_eq!(policy["data"]["is_enabled"], true);

    let (status, list) = call(&app, Some(&fx.token), "GET", "/upstreams", None).await;
    assert_eq!(status, StatusCode::OK, "daftar kebijakan: {list}");
    // Every provider is offered; only the one that was saved is on.
    let listed: Vec<(&str, bool, bool)> = list["data"]
        .as_array()
        .expect("daftar penyedia")
        .iter()
        .map(|item| {
            (
                item["provider"].as_str().unwrap_or_default(),
                item["is_enabled"].as_bool().unwrap_or_default(),
                item["configured"].as_bool().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(listed.len(), 3);
    assert!(listed.contains(&("GOOGLE", true, true)));
    assert!(listed.contains(&("MICROSOFT", false, false)));

    let (status, edutren) = call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/EDUTREN",
        Some(json!({ "is_enabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "nyalakan akun Edutren: {edutren}");

    // The login button only appears when the provider is active + credentials are set.
    let (status, providers) = call(
        &app,
        None,
        "GET",
        &format!("/public/upstreams?host={}", fx.host),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "provider: {providers}");
    assert_eq!(providers["data"][0]["provider"], "GOOGLE");

    let (status, session) = sso_login(&app, &fx.host).await.expect("alur SSO");
    assert_eq!(status, StatusCode::OK, "sesi: {session}");
    let access = session["data"]["access_token"]
        .as_str()
        .expect("access token");
    assert!(session["data"]["refresh_token"].as_str().is_some());
    let claims = jsonwebtoken::decode::<JwtClaims>(
        access,
        &jsonwebtoken::DecodingKey::from_secret(fx.state.config.jwt_access_secret.as_bytes()),
        &jsonwebtoken::Validation::default(),
    )
    .expect("token platform sah")
    .claims;
    assert_eq!(claims.sub, fx.user);
    assert_eq!(claims.institution_id, Some(fx.institution));

    // The upstream login is recorded in the audit log.
    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs WHERE action = 'SSO_UPSTREAM_LOGIN'",
    )
    .fetch_one(&fx.pool)
    .await
    .expect("audit");
    assert!(audited >= 1, "audit login upstream");
    let policy_audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs
         WHERE action = 'SSO_UPSTREAM_POLICY_UPDATED' AND entity_id IS NOT NULL",
    )
    .fetch_one(&fx.pool)
    .await
    .expect("audit kebijakan");
    assert!(policy_audited >= 1, "audit kebijakan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tiket_sekali_pakai_dan_provider_nonaktif_ditolak() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // The provider has no policy yet: start is rejected.
    let (status, denied) = call(
        &app,
        None,
        "GET",
        &format!("/public/upstream/google/start?host={}", fx.host),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "tanpa kebijakan: {denied}");
    assert_eq!(denied["error"]["code"], "SSO_PROVIDER_DISABLED");

    call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [], "auto_provision": false })),
    )
    .await;

    // The ticket from the full flow is used once.
    let (status, start) = call(
        &app,
        None,
        "GET",
        &format!("/public/upstream/google/start?host={}", fx.host),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "start: {start}");
    let authorize_url = start["data"]["authorize_url"].as_str().expect("url");
    assert!(
        authorize_url.starts_with(&fx.idp.base_url),
        "endpoint diarahkan ke IdP uji"
    );
    let browser = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("klien uji")
        .get(authorize_url)
        .send()
        .await
        .expect("browser uji");
    let callback = browser
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .expect("callback location")
        .to_string();
    let query = callback
        .split_once('?')
        .map(|(_, q)| q.to_string())
        .unwrap_or_default();
    let (status, location) =
        call_redirect(&app, &format!("/public/upstream/google/callback?{query}")).await;
    assert_eq!(status, StatusCode::FOUND, "callback: {location:?}");
    let ticket = location
        .as_deref()
        .and_then(|value| value.split_once("ticket="))
        .map(|(_, value)| value.to_string())
        .expect("tiket");

    let (status, first) = call(
        &app,
        None,
        "POST",
        "/public/upstreams/redeem",
        Some(json!({ "ticket": ticket })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "tukar pertama: {first}");
    let (status, second) = call(
        &app,
        None,
        "POST",
        "/public/upstreams/redeem",
        Some(json!({ "ticket": ticket })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "tukar kedua: {second}");
    assert_eq!(second["error"]["code"], "SSO_TICKET_EXPIRED");

    // The provider is turned off through the policy: the button disappears and start is rejected.
    call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [], "auto_provision": false, "is_enabled": false })),
    )
    .await;
    let (_, providers) = call(
        &app,
        None,
        "GET",
        &format!("/public/upstreams?host={}", fx.host),
        None,
    )
    .await;
    assert!(providers["data"].as_array().is_some_and(Vec::is_empty));
    let (status, denied) = call(
        &app,
        None,
        "GET",
        &format!("/public/upstream/google/start?host={}", fx.host),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "provider mati: {denied}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn domain_email_dan_akun_tak_dikenal_ditolak() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // Emails outside the domain list are rejected at the callback.
    call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": ["lain.local"], "auto_provision": true })),
    )
    .await;
    let (status, denied) = sso_login(&app, &fx.host).await.expect("alur SSO");
    assert_eq!(status, StatusCode::FORBIDDEN, "domain ditolak: {denied}");
    assert_eq!(denied["error"]["code"], "SSO_UPSTREAM_DOMAIN_DENIED");

    // Email not verified by the provider: rejected before the account lookup.
    call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [], "auto_provision": false })),
    )
    .await;
    if let Ok(mut identity) = fx.idp.identity.lock() {
        identity.email_verified = false;
    }
    let (status, denied) = sso_login(&app, &fx.host).await.expect("alur SSO");
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "email belum verifikasi: {denied}"
    );
    assert_eq!(denied["error"]["code"], "SSO_UPSTREAM_EMAIL_UNVERIFIED");

    // A verified email that is not an Edutren user, with auto-provision off.
    if let Ok(mut identity) = fx.idp.identity.lock() {
        identity.email_verified = true;
        identity.email = format!("asing-{}@uji.local", suffix());
    }
    let (status, denied) = sso_login(&app, &fx.host).await.expect("alur SSO");
    assert_eq!(status, StatusCode::FORBIDDEN, "akun asing: {denied}");
    assert_eq!(denied["error"]["code"], "SSO_UPSTREAM_ACCOUNT_UNKNOWN");

    // Auto-provision creates a new account without a known password.
    call(
        &app,
        Some(&fx.token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [], "auto_provision": true })),
    )
    .await;
    let new_email = format!("baru-{}@uji.local", suffix());
    if let Ok(mut identity) = fx.idp.identity.lock() {
        identity.email = new_email.clone();
    }
    let (status, session) = sso_login(&app, &fx.host).await.expect("alur SSO");
    assert_eq!(status, StatusCode::OK, "auto-provision: {session}");
    let provisioned: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM core_users WHERE email = $1 AND is_active")
            .bind(&new_email)
            .fetch_optional(&fx.pool)
            .await
            .expect("cari akun");
    assert!(provisioned.is_some(), "akun hasil auto-provision ada");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn provider_wajib_diaktifkan_admin_ruang_kerja() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    // Users without an admin role may not change the policy.
    let stranger = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Guru Biasa', 'tidak-dipakai')",
        )
        .bind(stranger)
        .bind(format!("biasa-{}@uji.local", suffix()))
        .execute(&fx.pool),
    )
    .await
    .expect("pengguna lain");
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_context_memberships
                 (id, user_id, scope_type, institution_id, role_code)
             VALUES ($1, $2, 'INSTITUTION', $3, 'TEACHER')",
        )
        .bind(Uuid::now_v7())
        .bind(stranger)
        .bind(fx.institution)
        .execute(&fx.pool),
    )
    .await
    .expect("keanggotaan guru");
    let claims = JwtClaims {
        sub: stranger,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(fx.institution),
        role_code: Some("TEACHER".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    let teacher_token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(fx.state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token guru");

    let (status, denied) = call(
        &app,
        Some(&teacher_token),
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [] })),
    )
    .await;
    assert!(status.is_client_error(), "guru ditolak: {denied}");
    let (status, denied) = call(&app, Some(&teacher_token), "GET", "/upstreams", None).await;
    assert!(status.is_client_error(), "guru tak boleh baca: {denied}");
    let (status, denied) = call(
        &app,
        None,
        "PUT",
        "/upstreams/GOOGLE",
        Some(json!({ "allowed_domains": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "tanpa token: {denied}");
}

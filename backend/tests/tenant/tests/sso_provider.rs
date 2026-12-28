//! Full OIDC flow on a real database — automatic clients
//! from domain bindings, authorization code + PKCE, per-client `aud` tokens,
//! userinfo, and back-channel logout. Skipped without `DATABASE_URL`.
mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::JwtClaims;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_identity::sso;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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
        eprintln!("uji sso dilewati: DATABASE_URL tidak di-set");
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
    user: Uuid,
    token: String,
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let institution = Uuid::now_v7();
    let code = format!("LMB-{}", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga SSO')",
        )
        .bind(institution)
        .bind(&code)
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");

    let user = Uuid::now_v7();
    let email = format!("sso-{}@uji.local", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pengguna SSO', 'tidak-dipakai')",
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

    let (signing_key, key_id) = sso::generate_signing_key().expect("kunci uji");
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    config.sso_signing_key = Some(signing_key);
    config.sso_key_id = Some(key_id);
    config.sso_issuer = "https://sso.uji.local".to_string();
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
    })
}

fn api(state: &AppState) -> Router {
    sso::router()
        // Public routes are mounted at `/public` as in the gateway, so they do not
        // collide with the admin routes' `/upstreams`.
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

async fn call_redirect(app: &Router, token: &str, uri: &str) -> (StatusCode, Option<String>) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    (status, location)
}

fn query_value(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value.to_string())
}

fn pkce_pair() -> (String, String) {
    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let challenge = base64_url(&Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

fn base64_url(bytes: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD.encode(bytes)
}

fn form_body(value: Value) -> String {
    value
        .as_object()
        .expect("objek form")
        .iter()
        .filter_map(|(key, value)| value.as_str().map(|value| (key.as_str(), value)))
        .map(|(key, value)| format!("{key}={}", urlencode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn urlencode(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            other => format!("%{:02X}", other as u32),
        })
        .collect()
}

async fn post_form(app: &Router, uri: &str, body: String) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(body))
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

#[tokio::test]
async fn alur_oidc_lengkap_dengan_pkce_dan_logout() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let host = format!("sso-{}.test", suffix());

    // A verified domain binding automatically becomes an OIDC client.
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_domain_bindings
                 (id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
                  kind, is_primary, verification_status, tls_status)
             VALUES ($1, 'INSTITUTION', $2, 'WORKSPACE', NULL, $3, '/',
                     'PLATFORM_SUBDOMAIN', TRUE, 'VERIFIED', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(fx.institution)
        .bind(&host)
        .execute(&fx.pool),
    )
    .await
    .expect("binding domain");

    let (status, client) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/clients",
        Some(json!({
            "name": "Domain Uji",
            "target_type": "WORKSPACE",
            "redirect_uris": [format!("https://{host}/auth/callback")],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat klien: {client}");
    let client_id = client["data"]["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();
    let client_secret = client["data"]["client_secret"]
        .as_str()
        .expect("client_secret")
        .to_string();
    assert!(client_secret.starts_with("psso_"));
    assert_eq!(client["data"]["is_public"], false);
    assert!(
        client["data"].get("client_secret_hash").is_none(),
        "hash tidak boleh bocor"
    );

    // A second client for a module target (used by the aud test).
    let (status, other) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/clients",
        Some(json!({
            "name": "Modul Akademik",
            "target_type": "MODULE",
            "target_code": "academic",
            "redirect_uris": [format!("https://akademik.{host}/auth/callback")],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "klien modul: {other}");
    let other_client_id = other["data"]["client_id"]
        .as_str()
        .expect("client_id modul")
        .to_string();

    // An unregistered redirect URI is rejected before the code is created.
    let (verifier, challenge) = pkce_pair();
    let (status, rejected) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}&state=abc",
            urlencode("https://jahat.test/callback")
        ),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "redirect asing: {rejected}"
    );

    let (status, authorized) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}&code_challenge_method=S256&scope=openid%20profile&state=abc&nonce=n-1",
            urlencode(&format!("https://{host}/auth/callback"))
        ),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "otorisasi: {authorized}");
    let code = authorized["data"]["code"]
        .as_str()
        .expect("kode")
        .to_string();
    assert_eq!(authorized["data"]["state"], "abc");
    assert_eq!(authorized["data"]["expires_in"], 300);

    // Wrong verifier → rejected, the code stays unused.
    let (status, wrong) = post_form(
        &app,
        "/public/token",
        form_body(json!({
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": format!("https://{host}/auth/callback"),
            "client_id": client_id,
            "client_secret": client_secret,
            "code_verifier": "x".repeat(64),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "PKCE salah: {wrong}");
    assert_eq!(wrong["error"]["code"], "SSO_PKCE_INVALID");

    let (status, tokens) = post_form(
        &app,
        "/public/token",
        form_body(json!({
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": format!("https://{host}/auth/callback"),
            "client_id": client_id,
            "client_secret": client_secret,
            "code_verifier": verifier,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "token: {tokens}");
    let access_token = tokens["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_string();
    let id_token = tokens["data"]["id_token"]
        .as_str()
        .expect("id token")
        .to_string();
    assert_eq!(tokens["data"]["token_type"], "Bearer");

    // One-time code.
    let (status, replay) = post_form(
        &app,
        "/public/token",
        form_body(json!({
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": format!("https://{host}/auth/callback"),
            "client_id": client_id,
            "client_secret": client_secret,
            "code_verifier": verifier,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "pakai ulang: {replay}");
    assert_eq!(replay["error"]["code"], "SSO_CODE_EXPIRED");

    // Per-client `aud`: module A's token is not valid for module B.
    assert_eq!(
        sso::verify_access_token(&fx.state.config, &access_token, Some(&client_id))
            .expect("aud klien sendiri")
            .sub,
        fx.user
    );
    assert!(
        sso::verify_access_token(&fx.state.config, &access_token, Some(&other_client_id)).is_err(),
        "token modul A tidak berlaku untuk modul B"
    );

    // Userinfo uses the access token and maps the context.
    let (status, info) = call(&app, Some(&access_token), "GET", "/public/userinfo", None).await;
    assert_eq!(status, StatusCode::OK, "userinfo: {info}");
    assert_eq!(info["data"]["sub"], fx.user.to_string());
    assert_eq!(info["data"]["institution_id"], fx.institution.to_string());
    assert_eq!(info["data"]["role_code"], "INSTITUTION_ADMIN");
    assert_eq!(info["data"]["name"], "Pengguna SSO");

    // Back-channel logout revokes the session; the old token dies immediately.
    let (status, revoked) = call(
        &app,
        Some(&access_token),
        "POST",
        "/logout",
        Some(json!({ "id_token_hint": id_token })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "logout: {revoked}");
    assert_eq!(revoked["data"]["revoked"], true);
    let (status, after) = call(&app, Some(&access_token), "GET", "/public/userinfo", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "setelah logout: {after}");
    assert_eq!(after["error"]["code"], "SSO_SESSION_REVOKED");

    // The next login creates a new live session again.
    let (_, challenge) = pkce_pair();
    let (status, authorized) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}",
            urlencode(&format!("https://{host}/auth/callback"))
        ),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "otorisasi ulang: {authorized}");
}

#[tokio::test]
async fn klien_ruang_kerja_lain_dan_secret_salah_ditolak() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let host = format!("sso-lain-{}.test", suffix());
    let (status, client) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/clients",
        Some(json!({
            "name": "Domain Lain",
            "target_type": "WORKSPACE",
            "redirect_uris": [format!("https://{host}/auth/callback")],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat klien: {client}");
    let client_id = client["data"]["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();

    // Another workspace (a second institution) may not use this client.
    let other_institution = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga Lain')",
        )
        .bind(other_institution)
        .bind(format!("LMB-{}", suffix()))
        .execute(&fx.pool),
    )
    .await
    .expect("lembaga kedua");
    let claims = JwtClaims {
        sub: fx.user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(other_institution),
        role_code: Some("INSTITUTION_ADMIN".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    let other_token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(fx.state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token lembaga lain");

    let (_, challenge) = pkce_pair();
    let (status, mismatch) = call(
        &app,
        Some(&other_token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}",
            urlencode(&format!("https://{host}/auth/callback"))
        ),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "scope klien: {mismatch}");
    assert_eq!(mismatch["error"]["code"], "SSO_CLIENT_SCOPE_MISMATCH");

    // A wrong client_secret is rejected at the token endpoint.
    let (verifier, challenge) = pkce_pair();
    let (_, authorized) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}",
            urlencode(&format!("https://{host}/auth/callback"))
        ),
        None,
    )
    .await;
    let code = authorized["data"]["code"]
        .as_str()
        .expect("kode")
        .to_string();
    let (status, invalid) = post_form(
        &app,
        "/public/token",
        form_body(json!({
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": format!("https://{host}/auth/callback"),
            "client_id": client_id,
            "client_secret": "salah",
            "code_verifier": verifier,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "secret salah: {invalid}");
    assert_eq!(invalid["error"]["code"], "SSO_CLIENT_SECRET_INVALID");
}

/// Registering a domain through `domains::create_binding` immediately creates
/// an OIDC client for that target in the same transaction.
#[tokio::test]
async fn domain_baru_otomatis_menjadi_klien_oidc() {
    let Some(fx) = fixture().await else {
        return;
    };
    // Like production: /api/v1 routes run under `tenant_scope` (context from the token).
    let app = edutren_core::domains::router()
        .layer(axum::middleware::from_fn_with_state(
            fx.state.clone(),
            edutren_core::middleware::tenant_scope,
        ))
        .with_state(fx.state.clone());
    let host = format!("otomatis-{}.test", suffix());
    let (status, created) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/domains/bindings",
        Some(json!({
            "target_type": "WORKSPACE",
            "hostname": host,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat binding: {created}");

    let row: Option<(String, Vec<String>, String)> = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT client_id, redirect_uris, audience FROM core_sso_clients
             WHERE scope_type = 'INSTITUTION' AND scope_id = $1
               AND target_type = 'WORKSPACE' AND target_code IS NULL",
        )
        .bind(fx.institution)
        .fetch_optional(&fx.pool),
    )
    .await
    .expect("baca klien otomatis");
    let Some((client_id, redirect_uris, audience)) = row else {
        panic!("klien OIDC tidak dibuat untuk binding domain");
    };
    assert!(client_id.starts_with("edutren-workspace-"));
    assert_eq!(audience, client_id);
    assert_eq!(redirect_uris, vec![format!("https://{host}/auth/callback")]);
}

/// A public client (mobile app) uses `edutren://` + PKCE S256,
/// authorize replies with a 302 to the registered redirect, and the token needs no secret.
#[tokio::test]
async fn klien_publik_mobile_dengan_pkce_s256() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let redirect = "edutren-sekolah-ku://auth/callback";
    let (status, client) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/clients",
        Some(json!({
            "name": "Aplikasi Mobile",
            "target_type": "MODULE",
            "target_code": "academic",
            "redirect_uris": [redirect],
            "public_client": true,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "buat klien publik: {client}");
    assert_eq!(client["data"]["is_public"], true);
    assert_eq!(client["data"]["client_secret"], Value::Null);
    let client_id = client["data"]["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();

    // A confidential client may not use an app scheme.
    let (status, rejected) = call(
        &app,
        Some(&fx.token),
        "POST",
        "/clients",
        Some(json!({
            "name": "Web Salah",
            "target_type": "WORKSPACE",
            "redirect_uris": ["edutren://auth/callback"],
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "skema tanpa publik: {rejected}"
    );
    assert_eq!(rejected["error"]["code"], "SSO_REDIRECT_INVALID");

    // response_mode=query → 302 to the registered redirect with code + state.
    let (verifier, challenge) = pkce_pair();
    let (status, location) = call_redirect(
        &app,
        &fx.token,
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}&scope=openid&state=st-1&response_mode=query",
            urlencode(redirect)
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FOUND, "harus 302");
    let location = location.expect("Location wajib ada");
    assert!(location.starts_with(redirect), "Location: {location}");
    assert_eq!(query_value(&location, "state").as_deref(), Some("st-1"));
    let code = query_value(&location, "code").expect("code di Location");

    // Token tanpa client_secret: klien publik sah selama PKCE S256.
    let (status, tokens) = post_form(
        &app,
        "/public/token",
        form_body(json!({
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": redirect,
            "client_id": client_id,
            "code_verifier": verifier,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "token publik: {tokens}");
    let access_token = tokens["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_string();
    assert_eq!(
        sso::verify_access_token(&fx.state.config, &access_token, Some(&client_id))
            .expect("aud klien publik")
            .sub,
        fx.user
    );

    // A foreign `response_mode` is rejected, not silently ignored.
    let (_, challenge) = pkce_pair();
    let (status, mode) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}&response_mode=form_post",
            urlencode(redirect)
        ),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "response_mode: {mode}");
    assert_eq!(mode["error"]["code"], "SSO_RESPONSE_MODE_UNSUPPORTED");

    // An SSO code is exchanged for a platform session (access + 30-day refresh).
    let (verifier, challenge) = pkce_pair();
    let (_, authorized) = call(
        &app,
        Some(&fx.token),
        "GET",
        &format!(
            "/authorize?client_id={client_id}&redirect_uri={}&response_type=code&code_challenge={challenge}&scope=openid",
            urlencode(redirect)
        ),
        None,
    )
    .await;
    let code = authorized["data"]["code"]
        .as_str()
        .expect("kode")
        .to_string();
    let (status, session) = call(
        &app,
        None,
        "POST",
        "/public/session",
        Some(json!({
            "client_id": client_id,
            "code": code,
            "redirect_uri": redirect,
            "code_verifier": verifier,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "sesi platform: {session}");
    let platform_token = session["data"]["access_token"]
        .as_str()
        .expect("access token platform");
    assert!(session["data"]["refresh_token"].as_str().is_some());
    assert!(session["data"]["expires_in_secs"].as_i64().unwrap_or(0) > 0);
    // The platform token is used to call a regular API (core middleware).
    let claims = jsonwebtoken::decode::<edutren_core::middleware::JwtClaims>(
        platform_token,
        &jsonwebtoken::DecodingKey::from_secret(fx.state.config.jwt_access_secret.as_bytes()),
        &jsonwebtoken::Validation::default(),
    )
    .expect("token platform harus sah")
    .claims;
    assert_eq!(claims.sub, fx.user);
    assert_eq!(claims.institution_id, Some(fx.institution));

    // One-time session code: the second attempt fails.
    let (status, replay) = call(
        &app,
        None,
        "POST",
        "/public/session",
        Some(json!({
            "client_id": client_id,
            "code": code,
            "redirect_uri": redirect,
            "code_verifier": "",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "pakai ulang: {replay}");
}

#[tokio::test]
async fn metadata_dan_jwks_konsisten() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let (status, discovery) = call(
        &app,
        None,
        "GET",
        "/public/.well-known/openid-configuration",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(discovery["issuer"], "https://sso.uji.local");
    assert_eq!(
        discovery["jwks_uri"],
        "https://sso.uji.local/api/v1/public/sso/jwks"
    );
    assert_eq!(discovery["code_challenge_methods_supported"][0], "S256");

    let (status, jwks) = call(&app, None, "GET", "/public/jwks", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(jwks["keys"][0]["kty"], "OKP");
    assert_eq!(jwks["keys"][0]["crv"], "Ed25519");
    assert_eq!(
        jwks["keys"][0]["kid"],
        fx.state.config.sso_key_id.as_deref().unwrap_or_default()
    );
    assert_eq!(
        jwks["keys"][0]["x"].as_str().map(str::len),
        Some(43),
        "kunci publik Ed25519 base64url 32 byte"
    );
}

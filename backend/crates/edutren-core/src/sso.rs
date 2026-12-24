//! `sso` OIDC provider and per-domain clients.
//!
//! The scope is intentionally narrow: Authorization Code + PKCE (S256/plain), discovery,
//! JWKS, token, userinfo, and back-channel logout. No SAML/LDAP/refresh
//! tokens. The Ed25519 signing key comes from `EDUTREN_SSO_SIGNING_KEY` (PKCS#8
//! hex) so `id_token` can be verified through JWKS.
use axum::{
    Form, Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{middleware::AuthContext, state::AppState};

/// Authorization code lifetime (OIDC suggests ≤ 10 minutes).
const AUTH_CODE_TTL_SECS: i64 = 300;
/// Lifetime of the `id_token`/access token.
const TOKEN_TTL_SECS: i64 = 900;
const SESSION_TTL_DAYS: i64 = 14;

#[derive(Debug, sqlx::FromRow)]
struct ClientRow {
    id: Uuid,
    scope_type: String,
    scope_id: Uuid,
    client_id: String,
    client_secret_hash: Option<String>,
    name: String,
    target_type: String,
    target_code: Option<String>,
    redirect_uris: Vec<String>,
    post_logout_redirect_uris: Vec<String>,
    audience: String,
    is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SsoClientDto {
    pub id: Uuid,
    pub client_id: String,
    pub name: String,
    pub target_type: String,
    pub target_code: Option<String>,
    pub redirect_uris: Vec<String>,
    pub post_logout_redirect_uris: Vec<String>,
    pub audience: String,
    pub is_active: bool,
    /// Public clients do not use `client_secret` (mobile apps).
    pub is_public: bool,
}

impl From<ClientRow> for SsoClientDto {
    fn from(row: ClientRow) -> Self {
        Self {
            id: row.id,
            client_id: row.client_id,
            name: row.name,
            target_type: row.target_type,
            target_code: row.target_code,
            redirect_uris: row.redirect_uris,
            post_logout_redirect_uris: row.post_logout_redirect_uris,
            audience: row.audience,
            is_active: row.is_active,
            is_public: row.client_secret_hash.is_none(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedClientDto {
    #[serde(flatten)]
    pub client: SsoClientDto,
    /// Only shown once when a confidential client is registered; store it on the client side.
    pub client_secret: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateClientRequest {
    pub name: String,
    /// `WORKSPACE`, `GROUP`, or `MODULE`.
    pub target_type: String,
    pub target_code: Option<String>,
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub post_logout_redirect_uris: Vec<String>,
    /// Public client (mobile app): no `client_secret`, PKCE S256 required.
    #[serde(default)]
    pub public_client: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AuthorizeQuery {
    pub client_id: String,
    pub redirect_uri: String,
    pub response_type: String,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: String,
    pub code_challenge_method: Option<String>,
    pub nonce: Option<String>,
    /// `query` = reply with a 302 to `redirect_uri` (OIDC/browser client).
    /// Empty = a JSON reply for a frontend calling with a Bearer token.
    pub response_mode: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthorizeDto {
    pub code: String,
    pub state: Option<String>,
    pub redirect_uri: String,
    pub expires_in: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TokenRequest {
    pub grant_type: String,
    pub code: String,
    pub redirect_uri: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub code_verifier: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TokenResponseDto {
    pub access_token: String,
    pub id_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub scope: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserInfoDto {
    pub sub: String,
    pub aud: String,
    pub name: Option<String>,
    pub role_code: Option<String>,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub scope: String,
    pub auth_time: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LogoutRequest {
    /// `id_token_hint`/access token; sesi yang dirujuk `sid` dicabut.
    pub id_token_hint: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LogoutDto {
    pub revoked: bool,
}

/// Session routes: OIDC clients and the authorization flow.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/clients", get(list_clients).post(create_client))
        .route("/sync-edutren", post(sync_edutren_sso_members))
        .route("/authorize", get(authorize))
        .route("/logout", post(logout))
        .route("/upstreams", get(list_upstream_policies))
        .route(
            "/upstreams/{provider}",
            axum::routing::put(upsert_upstream_policy),
        )
}

pub fn system_router() -> Router<AppState> {
    Router::new().route(
        "/sso",
        get(get_edutren_sso_config).put(put_edutren_sso_config),
    )
}

/// Public OIDC routes (no Bearer): discovery, JWKS, token, userinfo.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/jwks", get(jwks))
        .route("/token", post(token))
        .route("/userinfo", get(userinfo))
        // An SSO code is exchanged for a platform session for the mobile app.
        .route("/session", post(exchange_session))
        // Edutren central SSO (`api.edutren.com`) id_token exchange for mobile apps.
        .route("/edutren/exchange", post(exchange_edutren_sso))
        // Login through an external IdP (Google/Microsoft/Edutren).
        .route("/upstreams", get(upstream_providers))
        .route("/upstreams/redeem", post(redeem_login_ticket))
        .route("/upstream/{provider}/start", get(upstream_start))
        .route("/upstream/{provider}/callback", get(upstream_callback))
}

// ---------------------------------------------------------------- utilitas

fn issuer(config: &crate::config::AppConfig) -> String {
    config.sso_issuer.trim_end_matches('/').to_string()
}

fn sha256_hex(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn constant_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Signing key: PKCS#8 Ed25519 (hex) → `EncodingKey`, `kid`, and the public
/// JWK. `kid` = the first 8 bytes of the public key's SHA-256.
struct SigningMaterial {
    kid: String,
    encoding: EncodingKey,
    public_raw: [u8; 32],
}

/// Read `EDUTREN_SSO_SIGNING_KEY`. Both PKCS#8 forms are accepted: the one of
/// `edutren-server sso-key` and the shorter one `openssl genpkey` writes, which leaves out the
/// public key.
pub fn parse_signing_key(
    hex_key: &str,
) -> Result<(Vec<u8>, ring::signature::Ed25519KeyPair), &'static str> {
    let pkcs8 = hex::decode(hex_key.trim())
        .map_err(|_| "EDUTREN_SSO_SIGNING_KEY harus berupa hex, bukan PEM atau base64")?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8_maybe_unchecked(&pkcs8).map_err(
        |_| "EDUTREN_SSO_SIGNING_KEY bukan kunci Ed25519 PKCS#8; buat dengan `edutren-server sso-key`",
    )?;
    Ok((pkcs8, keypair))
}

fn signing_material(config: &crate::config::AppConfig) -> Result<SigningMaterial, AppError> {
    let hex_key = config.sso_signing_key.as_deref().ok_or_else(|| {
        AppError::Internal(
            "Kunci penanda tangan SSO belum dikonfigurasi (EDUTREN_SSO_SIGNING_KEY).".to_string(),
        )
    })?;
    let (pkcs8, keypair) =
        parse_signing_key(hex_key).map_err(|reason| AppError::Internal(reason.to_string()))?;
    use ring::signature::KeyPair as _;
    let mut public_raw = [0u8; 32];
    public_raw.copy_from_slice(keypair.public_key().as_ref());
    let kid = config
        .sso_key_id
        .clone()
        .unwrap_or_else(|| sha256_hex(&hex::encode(public_raw))[..16].to_string());
    Ok(SigningMaterial {
        kid,
        encoding: EncodingKey::from_ed_der(pkcs8.as_ref()),
        public_raw,
    })
}

fn decoding_key(public_raw: &[u8; 32]) -> DecodingKey {
    // jsonwebtoken verifies EdDSA with a raw 32-byte public key
    // (`UnparsedPublicKey`), not SubjectPublicKeyInfo.
    DecodingKey::from_ed_der(public_raw)
}

/// New key pair (PKCS#8 hex, `kid`) for dev/testing and manual rotation.
pub fn generate_signing_key() -> Result<(String, String), AppError> {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| AppError::Internal("gagal membuat kunci SSO".to_string()))?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| AppError::Internal("kunci SSO tidak sah".to_string()))?;
    use ring::signature::KeyPair as _;
    let kid = sha256_hex(&hex::encode(keypair.public_key().as_ref()))[..16].to_string();
    Ok((hex::encode(pkcs8.as_ref()), kid))
}

/// Compact JWS for the mobile screen manifest, with the same signing key
/// as the IdP. `None` when `EDUTREN_SSO_SIGNING_KEY` is not set yet.
pub fn sign_jws(
    config: &crate::config::AppConfig,
    payload: &str,
) -> Result<Option<(String, String)>, AppError> {
    let Some(hex_key) = config.sso_signing_key.as_deref() else {
        return Ok(None);
    };
    let (_, keypair) =
        parse_signing_key(hex_key).map_err(|reason| AppError::Internal(reason.to_string()))?;
    use ring::signature::KeyPair as _;
    let kid = config.sso_key_id.clone().unwrap_or_else(|| {
        sha256_hex(&hex::encode(keypair.public_key().as_ref()))[..16].to_string()
    });
    let header = json!({ "alg": "EdDSA", "kid": kid, "typ": "JWT" }).to_string();
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.as_bytes()),
        URL_SAFE_NO_PAD.encode(payload.as_bytes())
    );
    let signature = URL_SAFE_NO_PAD.encode(keypair.sign(signing_input.as_bytes()).as_ref());
    Ok(Some((kid, format!("{signing_input}.{signature}"))))
}

/// PKCE: `S256` compares `BASE64URL(SHA256(verifier))`, `plain` compares
/// directly. The verifier length is bounded by RFC 7636 (43–128).
pub fn pkce_matches(verifier: &str, challenge: &str, method: &str) -> bool {
    if !(43..=128).contains(&verifier.len()) {
        return false;
    }
    match method {
        "plain" => constant_eq(verifier, challenge),
        _ => constant_eq(&base64url(&Sha256::digest(verifier.as_bytes())), challenge),
    }
}

/// Redirect URIs must be registered exactly; `http` only for development loopback
/// and the `edutren://`/`edutren-<slug>://` schemes for white-label mobile apps.
fn redirect_allowed(uri: &str, allowed: &[String]) -> bool {
    if !allowed.iter().any(|item| item == uri) {
        return false;
    }
    uri.starts_with("https://")
        || uri.starts_with("http://localhost")
        || uri.starts_with("http://127.0.0.1")
        || native_redirect(uri)
}

/// Skema aplikasi mobile: `edutren://…` atau `edutren-<slug>://…`.
fn native_redirect(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("edutren") else {
        return false;
    };
    let Some((label, _)) = rest.split_once("://") else {
        return false;
    };
    label.is_empty()
        || (label.starts_with('-')
            && label[1..]
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

fn require_scope_name(value: &str) -> Result<String, AppError> {
    let scope = value.trim();
    if scope.is_empty() {
        return Ok("openid profile".to_string());
    }
    if !scope
        .split_whitespace()
        .all(|item| item == "openid" || item == "profile" || item == "email")
    {
        return Err(AppError::bad_request(
            "SSO_SCOPE_UNSUPPORTED",
            "scope yang didukung: openid, profile, email.",
        ));
    }
    Ok(scope.to_string())
}

fn client_id_for(target_type: &str, id: Uuid) -> String {
    format!(
        "edutren-{}-{}",
        target_type.to_ascii_lowercase(),
        id.simple()
    )
}

fn scope_target_allowed(target_type: &str, target_code: Option<&str>) -> bool {
    match target_type {
        "WORKSPACE" => target_code.is_none(),
        "GROUP" | "MODULE" => target_code.is_some(),
        _ => false,
    }
}

// ---------------------------------------------------------- klien OIDC

fn ensure_admin(auth: &AuthContext) -> Result<(), AppError> {
    let allowed = auth.is_superadmin
        || auth
            .role_code
            .as_deref()
            .is_some_and(|role| role.contains("ADMIN"));
    if allowed {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            None,
            "Hanya Admin ruang kerja atau Superadmin yang dapat mengelola klien SSO.",
        ))
    }
}

const CLIENT_COLUMNS: &str = "id, scope_type, scope_id, client_id, client_secret_hash, name,
     target_type, target_code, redirect_uris, post_logout_redirect_uris, audience, is_active";

#[utoipa::path(
    get,
    path = "/api/v1/sso/clients",
    tag = "SSO",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<SsoClientDto>>))
)]
pub async fn list_clients(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SsoClientDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<ClientRow> = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY target_type, target_code NULLS FIRST"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter().map(SsoClientDto::from).collect(),
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/sso/clients",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = CreateClientRequest,
    responses((status = 200, body = ApiResponse<CreatedClientDto>))
)]
pub async fn create_client(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<CreateClientRequest>,
) -> Result<Json<ApiResponse<CreatedClientDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !scope_target_allowed(&payload.target_type, payload.target_code.as_deref()) {
        return Err(AppError::bad_request(
            "SSO_TARGET_INVALID",
            "target_type harus WORKSPACE (tanpa kode), GROUP, atau MODULE (dengan kode).",
        ));
    }
    if payload.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "SSO_CLIENT_NAME_REQUIRED",
            "Nama klien wajib diisi.",
        ));
    }
    if payload.redirect_uris.is_empty() {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_REQUIRED",
            "Minimal satu redirect URI terdaftar.",
        ));
    }
    let public_client = payload.public_client.unwrap_or(false);
    for uri in payload
        .redirect_uris
        .iter()
        .chain(payload.post_logout_redirect_uris.iter())
    {
        if !redirect_allowed(uri, std::slice::from_ref(uri)) {
            return Err(AppError::bad_request(
                "SSO_REDIRECT_INVALID",
                format!("Redirect URI {uri} harus https:// atau skema aplikasi edutren."),
            ));
        }
        if native_redirect(uri) && !public_client {
            return Err(AppError::bad_request(
                "SSO_REDIRECT_INVALID",
                "Skema edutren:// hanya untuk klien publik (aplikasi mobile).",
            ));
        }
    }

    let id = Uuid::new_v4();
    let client_id = client_id_for(&payload.target_type, id);
    // Public clients do not store a secret; PKCE S256 is the only proof.
    let secret = (!public_client).then(|| format!("psso_{}", Uuid::new_v4().simple()));
    let secret_hash = match secret.as_deref() {
        Some(secret) => Some(crate::auth::hash_password(secret)?),
        None => None,
    };

    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_sso_clients
                       WHERE scope_type = $1 AND scope_id = $2
                         AND target_type = $3 AND target_code IS NOT DISTINCT FROM $4)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&payload.target_type)
    .bind(&payload.target_code)
    .fetch_one(&mut *tx)
    .await?;
    if existing {
        return Err(AppError::conflict(
            "SSO_CLIENT_EXISTS",
            None,
            "Target tersebut sudah punya klien SSO.",
        ));
    }
    sqlx::query(
        "INSERT INTO core_sso_clients
         (id, scope_type, scope_id, client_id, client_secret_hash, name, target_type,
          target_code, redirect_uris, post_logout_redirect_uris, audience)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $4)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&client_id)
    .bind(&secret_hash)
    .bind(payload.name.trim())
    .bind(&payload.target_type)
    .bind(&payload.target_code)
    .bind(&payload.redirect_uris)
    .bind(&payload.post_logout_redirect_uris)
    .execute(&mut *tx)
    .await?;
    let row: ClientRow = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients WHERE id = $1"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sso_clients",
            entity_id: id,
            action: "SSO_CLIENT_CREATED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client_id,
                "target_type": payload.target_type,
                "redirect_uris": payload.redirect_uris,
                "public_client": public_client,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(CreatedClientDto {
        client: SsoClientDto::from(row),
        client_secret: secret,
    })))
}

/// Every verified domain binding automatically becomes an OIDC client.
/// Called inside the `domains` tenant transaction so a new domain
/// can use SSO right away without manual registration.
pub async fn ensure_client_for_binding(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    target_type: &str,
    target_code: Option<&str>,
    hostname: &str,
) -> Result<Uuid, AppError> {
    let redirect = format!("https://{hostname}/auth/callback");
    let existing: Option<(Uuid, Vec<String>)> = sqlx::query_as(
        "SELECT id, redirect_uris FROM core_sso_clients
         WHERE scope_type = $1 AND scope_id = $2
           AND target_type = $3 AND target_code IS NOT DISTINCT FROM $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(target_type)
    .bind(target_code)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((id, uris)) = existing {
        if !uris.iter().any(|item| item == &redirect) {
            let mut updated = uris;
            updated.push(redirect);
            sqlx::query(
                "UPDATE core_sso_clients SET redirect_uris = $2, updated_at = NOW() WHERE id = $1",
            )
            .bind(id)
            .bind(&updated)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(id);
    }
    let id = Uuid::new_v4();
    let client_id = client_id_for(target_type, id);
    sqlx::query(
        "INSERT INTO core_sso_clients
         (id, scope_type, scope_id, client_id, name, target_type, target_code,
          redirect_uris, audience)
         VALUES ($1, $2, $3, $4, $5, $6, $7, ARRAY[$8], $4)",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(&client_id)
    .bind(hostname)
    .bind(target_type)
    .bind(target_code)
    .bind(&redirect)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

// ------------------------------------------------------- authorization flow

async fn load_client(pool: &PgPool, client_id: &str) -> Result<ClientRow, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row: Option<ClientRow> = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients WHERE client_id = $1"
    ))
    .bind(client_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    row.ok_or_else(|| AppError::unauthorized("SSO_CLIENT_UNKNOWN", "client_id tidak terdaftar."))
}

#[utoipa::path(
    get,
    path = "/api/v1/sso/authorize",
    tag = "SSO",
    security(("bearer_auth" = [])),
    params(
        ("client_id" = String, Query),
        ("redirect_uri" = String, Query),
        ("response_type" = String, Query),
        ("code_challenge" = String, Query),
        ("code_challenge_method" = Option<String>, Query),
        ("scope" = Option<String>, Query),
        ("state" = Option<String>, Query),
        ("nonce" = Option<String>, Query),
        ("response_mode" = Option<String>, Query),
    ),
    responses((status = 200, body = ApiResponse<AuthorizeDto>))
)]
pub async fn authorize(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<AuthorizeQuery>,
) -> Result<Response, AppError> {
    let redirect_response = match query.response_mode.as_deref() {
        None => false,
        Some("query") => true,
        Some(_) => {
            return Err(AppError::bad_request(
                "SSO_RESPONSE_MODE_UNSUPPORTED",
                "response_mode yang didukung: query.",
            ));
        }
    };
    if query.response_type != "code" {
        return Err(AppError::bad_request(
            "SSO_RESPONSE_TYPE_UNSUPPORTED",
            "response_type harus code.",
        ));
    }
    let method = query
        .code_challenge_method
        .as_deref()
        .unwrap_or("S256")
        .to_ascii_uppercase();
    if method != "S256" && method != "PLAIN" {
        return Err(AppError::bad_request(
            "SSO_PKCE_METHOD_INVALID",
            "code_challenge_method harus S256 atau plain.",
        ));
    }
    // Panjang minimum RFC 7636 untuk challenge (43 karakter base64url).
    if query.code_challenge.len() < 43 {
        return Err(AppError::bad_request(
            "SSO_PKCE_CHALLENGE_INVALID",
            "code_challenge terlalu pendek (minimal 43 karakter).",
        ));
    }
    let scope = require_scope_name(query.scope.as_deref().unwrap_or("openid profile"))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let client = load_client(&state.pool, &query.client_id).await?;
    if !client.is_active {
        return Err(AppError::forbidden(
            "SSO_CLIENT_INACTIVE",
            None,
            "Klien SSO tidak aktif.",
        ));
    }
    if client.scope_type != scope_type.as_str() || client.scope_id != scope_id {
        return Err(AppError::forbidden(
            "SSO_CLIENT_SCOPE_MISMATCH",
            None,
            "Klien SSO milik ruang kerja lain.",
        ));
    }
    if !redirect_allowed(&query.redirect_uri, &client.redirect_uris) {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_NOT_REGISTERED",
            "redirect_uri tidak terdaftar pada klien ini.",
        ));
    }

    let now = Utc::now();
    let code = format!("psso_code_{}", Uuid::new_v4().simple());
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // One active session per (user, workspace) is reused across domains,
    // so logging out on one domain kills the other domains' tokens.
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_sso_sessions
         WHERE user_id = $1 AND scope_type = $2 AND scope_id = $3
           AND revoked_at IS NULL AND expires_at > NOW()
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(auth.user_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let session_id = match existing {
        Some(id) => {
            sqlx::query(
                "UPDATE core_sso_sessions
                 SET last_seen_at = NOW(), expires_at = $2, token_version = $3
                 WHERE id = $1",
            )
            .bind(id)
            .bind(now + Duration::days(SESSION_TTL_DAYS))
            .bind(auth.token_version)
            .execute(&mut *tx)
            .await?;
            id
        }
        None => {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO core_sso_sessions
                 (id, scope_type, scope_id, user_id, session_hash, token_version, user_agent,
                  ip_address, expires_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(auth.user_id)
            .bind(sha256_hex(&format!(
                "{}|{}|{}",
                auth.user_id,
                scope_id,
                Uuid::new_v4()
            )))
            .bind(auth.token_version)
            .bind(auth.user_agent.as_deref())
            .bind(auth.client_ip.as_deref())
            .bind(now + Duration::days(SESSION_TTL_DAYS))
            .execute(&mut *tx)
            .await?;
            id
        }
    };
    sqlx::query(
        "INSERT INTO core_sso_auth_codes
         (id, scope_type, scope_id, client_id, session_id, user_id, code_hash, redirect_uri,
          code_challenge, code_challenge_method, scope, nonce, authenticated_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW(), $13)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&client.client_id)
    .bind(session_id)
    .bind(auth.user_id)
    .bind(sha256_hex(&code))
    .bind(&query.redirect_uri)
    .bind(&query.code_challenge)
    .bind(&method)
    .bind(&scope)
    .bind(query.nonce.as_deref())
    .bind(now + Duration::seconds(AUTH_CODE_TTL_SECS))
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sso_sessions",
            entity_id: session_id,
            action: "SSO_AUTHORIZATION_ISSUED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client.client_id,
                "scope": scope,
                "session_id": session_id,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let dto = AuthorizeDto {
        code,
        state: query.state,
        redirect_uri: query.redirect_uri,
        expires_in: AUTH_CODE_TTL_SECS,
    };
    if redirect_response {
        // May only point to a registered URI (already checked above).
        let mut location = dto.redirect_uri.clone();
        location.push(if location.contains('?') { '&' } else { '?' });
        location.push_str("code=");
        location.push_str(&urlencode(&dto.code));
        if let Some(state) = dto.state.as_deref() {
            location.push_str("&state=");
            location.push_str(&urlencode(state));
        }
        return Ok((StatusCode::FOUND, [(header::LOCATION, location)]).into_response());
    }
    Ok(Json(ApiResponse::new(dto)).into_response())
}

/// Minimal percent-encoding for query values in `Location` (RFC 3986 unreserved).
pub(crate) fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn basic_credentials(headers: &HeaderMap) -> Option<(String, String)> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())?;
    let encoded = value
        .strip_prefix("Basic ")
        .or_else(|| value.strip_prefix("basic "))?;
    let decoded = URL_SAFE_NO_PAD.decode(encoded.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (client_id, secret) = text.split_once(':')?;
    Some((client_id.to_string(), secret.to_string()))
}

async fn authenticate_client(
    pool: &PgPool,
    client_id: &str,
    secret: &str,
) -> Result<ClientRow, AppError> {
    let client = load_client(pool, client_id).await?;
    match client.client_secret_hash.as_deref() {
        Some(hash) => {
            if secret.is_empty() {
                return Err(AppError::unauthorized(
                    "SSO_CLIENT_AUTH_REQUIRED",
                    "Klien rahasia wajib mengirim client_secret.",
                ));
            }
            if !crate::auth::verify_password(secret, hash) {
                return Err(AppError::unauthorized(
                    "SSO_CLIENT_SECRET_INVALID",
                    "client_secret tidak sah.",
                ));
            }
        }
        // Public client (mobile app): PKCE S256 is the only proof.
        None if secret.is_empty() => {}
        None => {
            return Err(AppError::unauthorized(
                "SSO_CLIENT_SECRET_UNEXPECTED",
                "Klien publik tidak memakai client_secret.",
            ));
        }
    }
    Ok(client)
}

#[derive(Debug, sqlx::FromRow)]
struct CodeRow {
    id: Uuid,
    scope_type: String,
    scope_id: Uuid,
    session_id: Uuid,
    user_id: Uuid,
    redirect_uri: String,
    code_challenge: String,
    code_challenge_method: String,
    scope: String,
    nonce: Option<String>,
    authenticated_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
}

/// Validate the authorization code (client, redirect, PKCE) and then mark it used.
/// The conditional consumption marker `consumed_at IS NULL` keeps two parallel
/// requests from both succeeding.
async fn consume_code(
    tx: &mut sqlx::PgTransaction<'_>,
    client: &ClientRow,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<CodeRow, AppError> {
    let row: Option<CodeRow> = sqlx::query_as(
        "SELECT c.id, c.scope_type, c.scope_id, c.session_id, c.user_id, c.redirect_uri,
                c.code_challenge, c.code_challenge_method, c.scope, c.nonce,
                c.authenticated_at, c.expires_at, c.consumed_at
         FROM core_sso_auth_codes c
         WHERE c.code_hash = $1 AND c.client_id = $2",
    )
    .bind(sha256_hex(code))
    .bind(&client.client_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return Err(AppError::unauthorized(
            "SSO_CODE_INVALID",
            "Kode otorisasi tidak sah.",
        ));
    };
    if row.consumed_at.is_some() || row.expires_at <= Utc::now() {
        return Err(AppError::unauthorized(
            "SSO_CODE_EXPIRED",
            "Kode otorisasi sudah dipakai atau kedaluwarsa.",
        ));
    }
    if row.redirect_uri != redirect_uri {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_MISMATCH",
            "redirect_uri tidak sama dengan saat otorisasi.",
        ));
    }
    if client.client_secret_hash.is_none() && row.code_challenge_method != "S256" {
        return Err(AppError::bad_request(
            "SSO_PKCE_METHOD_INVALID",
            "Klien publik wajib memakai PKCE S256.",
        ));
    }
    if !pkce_matches(
        code_verifier,
        &row.code_challenge,
        &row.code_challenge_method,
    ) {
        return Err(AppError::unauthorized(
            "SSO_PKCE_INVALID",
            "code_verifier tidak cocok dengan code_challenge.",
        ));
    }
    let consumed = sqlx::query(
        "UPDATE core_sso_auth_codes SET consumed_at = NOW()
         WHERE id = $1 AND consumed_at IS NULL",
    )
    .bind(row.id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if consumed != 1 {
        return Err(AppError::unauthorized(
            "SSO_CODE_EXPIRED",
            "Kode otorisasi sudah dipakai.",
        ));
    }
    Ok(row)
}

#[utoipa::path(
    post,
    path = "/api/v1/public/sso/token",
    tag = "SSO",
    request_body = TokenRequest,
    responses((status = 200, body = ApiResponse<TokenResponseDto>))
)]
pub async fn token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(payload): Form<TokenRequest>,
) -> Result<Json<ApiResponse<TokenResponseDto>>, AppError> {
    if payload.grant_type != "authorization_code" {
        // shortcut: only Authorization Code is supported; add refresh_token
        // when mobile clients need long sessions without logging in again.
        return Err(AppError::bad_request(
            "SSO_GRANT_UNSUPPORTED",
            "grant_type yang didukung: authorization_code.",
        ));
    }
    let (client_id, secret) = match basic_credentials(&headers) {
        Some(credentials) => credentials,
        None => (
            payload.client_id.clone().unwrap_or_default(),
            payload.client_secret.clone().unwrap_or_default(),
        ),
    };
    if client_id.is_empty() {
        return Err(AppError::unauthorized(
            "SSO_CLIENT_AUTH_REQUIRED",
            "Klien wajib mengirim client_id.",
        ));
    }
    let client = authenticate_client(&state.pool, &client_id, &secret).await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let row = consume_code(
        &mut tx,
        &client,
        &payload.code,
        &payload.redirect_uri,
        &payload.code_verifier,
    )
    .await?;

    let material = signing_material(&state.config)?;
    let now = Utc::now();
    let issuer = issuer(&state.config);
    let user_name: Option<String> =
        sqlx::query_scalar("SELECT full_name FROM core_users WHERE id = $1")
            .bind(row.user_id)
            .fetch_optional(&mut *tx)
            .await?;

    let id_claims = json!({
        "iss": issuer,
        "sub": row.user_id,
        "aud": client.audience,
        "exp": (now + Duration::seconds(TOKEN_TTL_SECS)).timestamp(),
        "iat": now.timestamp(),
        "auth_time": row.authenticated_at.timestamp(),
        "nonce": row.nonce,
        "sid": row.session_id,
        "name": user_name,
        "scope": row.scope,
    });
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(material.kid.clone());
    let id_token = encode(&header, &id_claims, &material.encoding)
        .map_err(|e| AppError::Internal(format!("gagal menandatangani id_token: {e}")))?;
    let access_claims = json!({
        "iss": issuer,
        "sub": row.user_id,
        "aud": client.audience,
        "exp": (now + Duration::seconds(TOKEN_TTL_SECS)).timestamp(),
        "iat": now.timestamp(),
        "auth_time": row.authenticated_at.timestamp(),
        "sid": row.session_id,
        "scope": row.scope,
        "token_type": "access",
    });
    let access_token = encode(&header, &access_claims, &material.encoding)
        .map_err(|e| AppError::Internal(format!("gagal menandatangani access token: {e}")))?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(row.user_id),
            foundation_id: (row.scope_type == "FOUNDATION").then_some(row.scope_id),
            institution_id: (row.scope_type == "INSTITUTION").then_some(row.scope_id),
            entity_table: "core_sso_sessions",
            entity_id: row.session_id,
            action: "SSO_TOKEN_ISSUED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client.client_id,
                "scope": row.scope,
                "aud": client.audience,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(TokenResponseDto {
        access_token,
        id_token,
        token_type: "Bearer".to_string(),
        expires_in: TOKEN_TTL_SECS,
        scope: row.scope,
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SessionExchangeRequest {
    pub client_id: String,
    pub code: String,
    pub redirect_uri: String,
    pub code_verifier: String,
}

/// The mobile app exchanges an SSO code (PKCE S256) for a regular platform
/// session — a 15-minute access token + a 30-day refresh token — so module APIs
/// keep using platform tokens, not module `aud` tokens.
#[utoipa::path(
    post,
    path = "/api/v1/public/sso/session",
    tag = "SSO",
    request_body = SessionExchangeRequest,
    responses((status = 200, body = ApiResponse<crate::auth::AuthTokenResponse>))
)]
pub async fn exchange_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<SessionExchangeRequest>,
) -> Result<Json<ApiResponse<crate::auth::AuthTokenResponse>>, AppError> {
    let client = load_client(&state.pool, &payload.client_id).await?;
    if !client.is_active {
        return Err(AppError::forbidden(
            "SSO_CLIENT_INACTIVE",
            None,
            "Klien SSO tidak aktif.",
        ));
    }
    if client.client_secret_hash.is_some() {
        return Err(AppError::forbidden(
            "SSO_CLIENT_NOT_PUBLIC",
            None,
            "Penukaran sesi hanya untuk klien publik (aplikasi mobile).",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let row = consume_code(
        &mut tx,
        &client,
        &payload.code,
        &payload.redirect_uri,
        &payload.code_verifier,
    )
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(row.user_id),
            foundation_id: (row.scope_type == "FOUNDATION").then_some(row.scope_id),
            institution_id: (row.scope_type == "INSTITUTION").then_some(row.scope_id),
            entity_table: "core_sso_sessions",
            entity_id: row.session_id,
            action: "SSO_SESSION_EXCHANGED",
            before_state: None,
            after_state: Some(json!({ "client_id": client.client_id })),
            ip_address: headers
                .get("x-forwarded-for")
                .and_then(|value| value.to_str().ok()),
        },
    )
    .await?;
    tx.commit().await?;

    let session = crate::auth::issue_session(&state, &headers, row.user_id).await?;
    Ok(Json(ApiResponse::new(session)))
}

/// Verified access token claims.
#[derive(Debug, Serialize)]
pub struct AccessClaims {
    pub sub: Uuid,
    pub aud: String,
    pub sid: Uuid,
    pub scope: String,
    pub auth_time: i64,
}

/// Verify the signature + `aud`. A module calls this with its own `client_id`
/// so module A's tokens are not valid in module B.
pub fn verify_access_token(
    config: &crate::config::AppConfig,
    token: &str,
    expected_audience: Option<&str>,
) -> Result<AccessClaims, AppError> {
    let material = signing_material(config)?;
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[issuer(config)]);
    match expected_audience {
        Some(audience) => validation.set_audience(&[audience]),
        // Userinfo does not know the calling client; `aud` is returned as is.
        None => validation.validate_aud = false,
    }
    let data =
        decode::<Value>(token, &decoding_key(&material.public_raw), &validation).map_err(|_| {
            AppError::unauthorized(
                "SSO_TOKEN_INVALID",
                "Access token tidak sah atau kedaluwarsa.",
            )
        })?;
    let claims = data.claims;
    Ok(AccessClaims {
        sub: claims
            .get("sub")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_INVALID", "sub tidak sah."))?,
        aud: claims
            .get("aud")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        sid: claims
            .get("sid")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_INVALID", "sid tidak sah."))?,
        scope: claims
            .get("scope")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        auth_time: claims
            .get("auth_time")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
    })
}

async fn session_revoked(pool: &PgPool, session_id: Uuid) -> Result<bool, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let revoked: Option<Option<DateTime<Utc>>> =
        sqlx::query_scalar("SELECT revoked_at FROM core_sso_sessions WHERE id = $1")
            .bind(session_id)
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(matches!(revoked, None | Some(Some(_))))
}

fn bearer(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            value
                .strip_prefix("Bearer ")
                .or_else(|| value.strip_prefix("bearer "))
        })
        .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_REQUIRED", "Access token wajib dikirim."))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/sso/userinfo",
    tag = "SSO",
    params(("authorization" = String, Header, description = "Bearer access token")),
    responses((status = 200, body = ApiResponse<UserInfoDto>))
)]
pub async fn userinfo(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<UserInfoDto>>, AppError> {
    let claims = verify_access_token(&state.config, bearer(&headers)?, None)?;
    if session_revoked(&state.pool, claims.sid).await? {
        return Err(AppError::unauthorized(
            "SSO_SESSION_REVOKED",
            "Sesi sudah berakhir; login ulang.",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    #[derive(sqlx::FromRow)]
    struct UserInfoRow {
        full_name: String,
        institution_id: Option<Uuid>,
        foundation_id: Option<Uuid>,
        parent_foundation: Option<Uuid>,
        role_code: Option<String>,
    }
    let row: Option<UserInfoRow> = sqlx::query_as(
        "SELECT u.full_name,
                    CASE WHEN s.scope_type = 'INSTITUTION' THEN s.scope_id END AS institution_id,
                    CASE WHEN s.scope_type = 'FOUNDATION' THEN s.scope_id END AS foundation_id,
                    (SELECT i.foundation_id FROM core_institutions i
                      WHERE i.id = s.scope_id AND s.scope_type = 'INSTITUTION') AS parent_foundation,
                    (SELECT m.role_code FROM core_context_memberships m
                      WHERE m.user_id = u.id AND m.is_active
                        AND ((m.foundation_id = s.scope_id AND s.scope_type = 'FOUNDATION')
                          OR (m.institution_id = s.scope_id AND s.scope_type = 'INSTITUTION'))
                      ORDER BY m.created_at
                      LIMIT 1) AS role_code
             FROM core_users u
             JOIN core_sso_sessions s ON s.id = $2 AND s.user_id = u.id
             WHERE u.id = $1",
    )
    .bind(claims.sub)
    .bind(claims.sid)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(row) = row else {
        return Err(AppError::unauthorized(
            "SSO_USER_UNKNOWN",
            "Pengguna tidak ditemukan.",
        ));
    };
    Ok(Json(ApiResponse::new(UserInfoDto {
        sub: claims.sub.to_string(),
        aud: claims.aud,
        name: Some(row.full_name),
        role_code: row.role_code,
        foundation_id: row.foundation_id.or(row.parent_foundation),
        institution_id: row.institution_id,
        scope: claims.scope,
        auth_time: claims.auth_time,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/sso/logout",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = LogoutRequest,
    responses((status = 200, body = ApiResponse<LogoutDto>))
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LogoutRequest>,
) -> Result<Json<ApiResponse<LogoutDto>>, AppError> {
    let claims = verify_access_token(&state.config, &payload.id_token_hint, None)?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let revoked = sqlx::query(
        "UPDATE core_sso_sessions SET revoked_at = NOW()
         WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(claims.sid)
    .bind(claims.sub)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(claims.sub),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_sso_sessions",
            entity_id: claims.sid,
            action: "SSO_SESSION_REVOKED",
            before_state: None,
            after_state: Some(json!({ "aud": claims.aud, "revoked": revoked == 1 })),
            ip_address: headers
                .get("x-forwarded-for")
                .and_then(|value| value.to_str().ok()),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(LogoutDto {
        revoked: revoked == 1,
    })))
}

// ------------------------------------------------ IdP eksternal

/// Lifetime of the upstream OAuth `state` and the one-time login ticket.
const UPSTREAM_STATE_TTL_SECS: i64 = 600;
const LOGIN_TICKET_TTL_SECS: i64 = 120;

/// (id, user_id, consumed_at, expires_at) tiket login.
type TicketRow = (Uuid, Uuid, Option<DateTime<Utc>>, DateTime<Utc>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Upstream {
    Edutren,
    Google,
    Microsoft,
}

impl Upstream {
    fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_uppercase().as_str() {
            "EDUTREN" => Some(Self::Edutren),
            "GOOGLE" => Some(Self::Google),
            "MICROSOFT" => Some(Self::Microsoft),
            _ => None,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Edutren => "EDUTREN",
            Self::Google => "GOOGLE",
            Self::Microsoft => "MICROSOFT",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Edutren => "Akun Edutren",
            Self::Google => "Google Workspace",
            Self::Microsoft => "Microsoft Entra",
        }
    }

    fn password_url(self, edutren_issuer: &str) -> String {
        match self {
            Self::Edutren => format!("{edutren_issuer}/oidc/forgot-password"),
            Self::Google => "https://accounts.google.com/signin/recovery".into(),
            Self::Microsoft => "https://passwordreset.microsoftonline.com/".into(),
        }
    }

    /// (authorize, token, jwks). `EDUTREN_SSO_UPSTREAM_BASE_URL` redirects
    /// all three to one test server so CI can run without internet.
    fn endpoints_with_issuer(
        self,
        config: &crate::config::AppConfig,
        edutren_issuer_override: Option<&str>,
    ) -> (String, String, String) {
        if let Some(base) = config.sso_upstream_base_url.as_deref() {
            let base = base.trim_end_matches('/');
            let slug = self.code().to_ascii_lowercase();
            return (
                format!("{base}/{slug}/authorize"),
                format!("{base}/{slug}/token"),
                format!("{base}/{slug}/jwks"),
            );
        }
        let tenant = config.sso_microsoft_tenant.as_str();
        match self {
            Self::Edutren => {
                let origin = edutren_issuer_override
                    .map(|v| v.trim().trim_end_matches('/').to_string())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| default_edutren_sso_issuer(config));
                (
                    format!("{origin}/oidc/authorize"),
                    format!("{origin}/oidc/token"),
                    format!("{origin}/oidc/jwks"),
                )
            }
            Self::Google => (
                "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
                "https://oauth2.googleapis.com/token".to_string(),
                "https://www.googleapis.com/oauth2/v3/certs".to_string(),
            ),
            Self::Microsoft => (
                format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize"),
                format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token"),
                format!("https://login.microsoftonline.com/{tenant}/discovery/v2.0/keys"),
            ),
        }
    }

    /// The expected `iss`. Microsoft puts the tenant ID inside `iss`, so
    /// only Google can be matched exactly when tenant = `common`.
    fn expected_issuer_with_override(
        self,
        config: &crate::config::AppConfig,
        edutren_issuer_override: Option<&str>,
    ) -> Option<String> {
        if let Some(base) = config.sso_upstream_base_url.as_deref() {
            return Some(format!(
                "{}/{}",
                base.trim_end_matches('/'),
                self.code().to_ascii_lowercase()
            ));
        }
        match self {
            Self::Edutren => {
                let origin = edutren_issuer_override
                    .map(|v| v.trim().trim_end_matches('/').to_string())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| default_edutren_sso_issuer(config));
                Some(origin)
            }
            Self::Google => Some("https://accounts.google.com".to_string()),
            Self::Microsoft
                if config.sso_microsoft_tenant != "common"
                    && config.sso_microsoft_tenant != "organizations" =>
            {
                Some(format!(
                    "https://login.microsoftonline.com/{}/v2.0",
                    config.sso_microsoft_tenant
                ))
            }
            Self::Microsoft => None,
        }
    }
}

fn upstream_redirect_uri(config: &crate::config::AppConfig, provider: Upstream) -> String {
    format!(
        "{}/api/v1/public/sso/upstream/{}/callback",
        issuer(config),
        provider.code().to_ascii_lowercase()
    )
}

#[derive(Debug, Clone)]
struct UpstreamCredentials {
    client_id: String,
    client_secret: String,
}

fn upstream_credentials(
    config: &crate::config::AppConfig,
    provider: Upstream,
) -> Option<UpstreamCredentials> {
    let (id, secret) = match provider {
        Upstream::Edutren => (
            config.sso_edutren_client_id.clone(),
            config.sso_edutren_client_secret.clone(),
        ),
        Upstream::Google => (
            config.sso_google_client_id.clone(),
            config.sso_google_client_secret.clone(),
        ),
        Upstream::Microsoft => (
            config.sso_microsoft_client_id.clone(),
            config.sso_microsoft_client_secret.clone(),
        ),
    };
    match (id, secret) {
        (Some(client_id), Some(client_secret))
            if !client_id.trim().is_empty() && !client_secret.trim().is_empty() =>
        {
            Some(UpstreamCredentials {
                client_id,
                client_secret,
            })
        }
        _ => None,
    }
}

/// `state` is signed with HS256 using the internal JWT secret: enough to
/// prove the callback comes from our own `start` request within
/// 10 minutes, without an extra table.
#[derive(Debug, Serialize, Deserialize)]
struct UpstreamState {
    provider: String,
    scope_type: String,
    scope_id: Uuid,
    nonce: String,
    exp: i64,
}

fn sign_upstream_state(
    config: &crate::config::AppConfig,
    state: &UpstreamState,
) -> Result<String, AppError> {
    let header = Header::new(Algorithm::HS256);
    encode(
        &header,
        state,
        &EncodingKey::from_secret(config.jwt_access_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("gagal menandatangani state SSO: {e}")))
}

fn verify_upstream_state(
    config: &crate::config::AppConfig,
    token: &str,
) -> Result<UpstreamState, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = false;
    let data = decode::<UpstreamState>(
        token,
        &DecodingKey::from_secret(config.jwt_access_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| {
        AppError::bad_request("SSO_STATE_INVALID", "state SSO tidak sah atau kedaluwarsa.")
    })?;
    if data.claims.exp <= Utc::now().timestamp() {
        return Err(AppError::bad_request(
            "SSO_STATE_INVALID",
            "state SSO sudah kedaluwarsa; ulangi login.",
        ));
    }
    Ok(data.claims)
}

fn email_domain_allowed(email: &str, allowed: &[String]) -> bool {
    if allowed.is_empty() {
        return true;
    }
    let Some((_, domain)) = email.rsplit_once('@') else {
        return false;
    };
    let domain = domain.trim().to_ascii_lowercase();
    allowed
        .iter()
        .any(|item| item.trim().trim_start_matches('@').to_ascii_lowercase() == domain)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpstreamProviderDto {
    pub provider: String,
    pub label: String,
    /// Where a forgotten password of this provider is reset.
    pub password_url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpstreamStartDto {
    pub authorize_url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpstreamPolicyDto {
    pub provider: String,
    pub allowed_domains: Vec<String>,
    pub auto_provision: bool,
    pub is_enabled: bool,
    pub default_role_code: Option<String>,
    pub label: String,
    /// The operator has filled in the client id and secret; without them no button is shown.
    pub configured: bool,
    /// Address to register at the provider.
    pub callback_url: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpstreamPolicyRequest {
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub auto_provision: bool,
    #[serde(default = "default_true")]
    pub is_enabled: bool,
    /// Optional least-privilege role for newly auto-provisioned accounts.
    /// Allowed: STUDENT, GUARDIAN, TEACHER, STAFF (empty string clears to NULL).
    /// When omitted on INSTITUTION with auto_provision=true, defaults to STUDENT.
    #[serde(default)]
    pub default_role_code: Option<String>,
}

const SSO_ALLOWED_DEFAULT_ROLES: &[&str] = &["STUDENT", "GUARDIAN", "TEACHER", "STAFF"];

fn normalize_default_role_code(
    scope_type: &str,
    auto_provision: bool,
    raw: Option<&str>,
) -> Result<Option<String>, AppError> {
    match raw {
        None => {
            if auto_provision && scope_type == "INSTITUTION" {
                Ok(Some("STUDENT".to_string()))
            } else {
                Ok(None)
            }
        }
        Some(value) if value.trim().is_empty() => Ok(None),
        Some(value) => {
            let role = value.trim().to_ascii_uppercase();
            if !SSO_ALLOWED_DEFAULT_ROLES.contains(&role.as_str()) {
                return Err(AppError::validation(
                    "SSO_DEFAULT_ROLE_FORBIDDEN",
                    None,
                    "Peran default SSO hanya boleh STUDENT, GUARDIAN, TEACHER, atau STAFF. Peran istimewa seperti ADMIN, PRINCIPAL, TREASURER, atau HR harus ditetapkan manual oleh admin.",
                    vec![edutren_shared::FieldError {
                        field: "default_role_code".to_string(),
                        issue:
                            "Pilih salah satu: STUDENT, GUARDIAN, TEACHER, STAFF, atau kosongkan."
                                .to_string(),
                    }],
                ));
            }
            if scope_type == "FOUNDATION" && matches!(role.as_str(), "STUDENT" | "GUARDIAN") {
                return Err(AppError::validation(
                    "SSO_DEFAULT_ROLE_SCOPE_INVALID",
                    None,
                    "Peran portal (STUDENT/GUARDIAN) hanya berlaku untuk ruang kerja lembaga (INSTITUTION), bukan yayasan (FOUNDATION). Gunakan TEACHER, STAFF, atau kosongkan.",
                    vec![edutren_shared::FieldError {
                        field: "default_role_code".to_string(),
                        issue: "Gunakan TEACHER, STAFF, atau kosongkan untuk ruang kerja yayasan."
                            .to_string(),
                    }],
                ));
            }
            Ok(Some(role))
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpstreamRedeemRequest {
    pub ticket: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EdutrenSsoExchangeRequest {
    pub id_token: String,
}

#[derive(Debug, Deserialize, Default, ToSchema)]
pub struct SyncEdutrenSsoRequest {
    /// If true, sends 1-click activation emails for unverified members billed to the
    /// institution's Layanan Email quota on `edutren-website`.
    #[serde(default)]
    pub send_invite: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SyncEdutrenSsoResponse {
    pub total_users: usize,
    pub batches: usize,
    pub synced: usize,
    pub invited: usize,
    pub skipped: Vec<String>,
    pub invite_errors: Vec<String>,
}

fn map_edutren_sso_role(role_code: Option<&str>) -> &'static str {
    let Some(raw) = role_code else {
        return "member";
    };
    let upper = raw.to_ascii_uppercase();
    if upper.contains("ADMIN") || upper == "OWNER" || upper == "KEPALA_SEKOLAH" {
        "admin"
    } else {
        "member"
    }
}

#[derive(Debug, Deserialize)]
pub struct UpstreamHostQuery {
    pub host: Option<String>,
}

/// Workspace that owns the Host, from a verified domain binding.
async fn scope_from_host(state: &AppState, host: Option<&str>) -> Result<(String, Uuid), AppError> {
    let host = host
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::bad_request("SSO_HOST_REQUIRED", "Parameter host wajib diisi."))?;
    if let Some(binding) = crate::domains::resolve(state, host, "/").await? {
        return Ok((binding.scope_type, binding.scope_id));
    }
    main_workspace(state, host).await?.ok_or_else(|| {
        AppError::not_found(
            "SSO_HOST_UNKNOWN",
            "Host ini belum terhubung ke ruang kerja mana pun.",
        )
    })
}

/// The installation's own address needs no domain binding: one installation holds one workspace
/// (K-67), the foundation or else its only institution. With several (a demo server) the
/// address says nothing, so nothing is guessed.
async fn main_workspace(state: &AppState, host: &str) -> Result<Option<(String, Uuid)>, AppError> {
    let own_host = reqwest::Url::parse(&state.config.sso_issuer)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase));
    if own_host != Some(host_name(host)) {
        return Ok(None);
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let sole = crate::branding::sole_workspace(&mut tx).await?;
    tx.commit().await?;
    Ok(sole.map(|(scope_type, id)| (scope_type.as_str().to_string(), id)))
}

/// `School.example:8443` → `school.example`.
fn host_name(host: &str) -> String {
    let host = host.trim().to_ascii_lowercase();
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name.to_string(),
        _ => host,
    }
}

const CONFIG_KEY_EDUTREN_SSO: &str = "sso_edutren";
const EDUTREN_SSO_SECRET_LABEL: &[u8] = b"edutren-sso-cfg:";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StoredEdutrenSso {
    #[serde(default)]
    issuer: String,
    #[serde(default)]
    client_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EdutrenSsoPublicConfig {
    pub issuer: String,
    pub issuer_override: String,
    pub default_issuer: String,
    pub client_id: String,
    pub has_client_secret: bool,
    /// `database`, `env`, or `none`.
    pub source: String,
    pub callback_url: String,
    pub configured: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEdutrenSsoRequest {
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub clear: bool,
}

struct ResolvedEdutrenSso {
    issuer: String,
    issuer_override: String,
    credentials: Option<UpstreamCredentials>,
    source: &'static str,
}

fn default_edutren_sso_issuer(config: &crate::config::AppConfig) -> String {
    config
        .license_activate_url
        .as_deref()
        .and_then(crate::license_console::console_api_origin)
        .unwrap_or_else(|| "https://api.edutren.com".to_string())
}

fn validate_sso_issuer(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().any(char::is_whitespace) || trimmed.contains('?') || trimmed.contains('#') {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO tidak boleh mengandung spasi, query, atau fragmen.",
        ));
    }
    let is_https = trimmed.starts_with("https://");
    let is_local_http = trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://[::1]");
    if !is_https && !is_local_http {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO wajib menggunakan https:// (http:// hanya untuk localhost).",
        ));
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or("");
    if rest.is_empty() {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO harus mencantumkan nama host yang valid.",
        ));
    }
    Ok(trimmed.to_string())
}

async fn load_edutren_sso_db(
    state: &AppState,
) -> Result<Option<(StoredEdutrenSso, Option<String>)>, AppError> {
    let row: Option<(Value, Option<String>)> =
        sqlx::query_as("SELECT value, secret_enc FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY_EDUTREN_SSO)
            .fetch_optional(&state.pool)
            .await?;
    let Some((val, secret_enc)) = row else {
        return Ok(None);
    };
    let stored: StoredEdutrenSso = serde_json::from_value(val).unwrap_or_default();
    let secret = secret_enc.as_deref().and_then(|enc| {
        crate::storage_bridge::decrypt_secret(
            &state.config.jwt_access_secret,
            EDUTREN_SSO_SECRET_LABEL,
            enc,
        )
        .ok()
    });
    Ok(Some((stored, secret)))
}

async fn resolve_edutren_sso(state: &AppState) -> ResolvedEdutrenSso {
    let default_issuer = default_edutren_sso_issuer(&state.config);
    let db = load_edutren_sso_db(state).await.ok().flatten();
    let issuer_override = db
        .as_ref()
        .map(|(s, _)| s.issuer.trim().trim_end_matches('/').to_string())
        .unwrap_or_default();
    let issuer = if issuer_override.is_empty() {
        default_issuer
    } else {
        issuer_override.clone()
    };

    if let Some((stored, Some(secret))) = db {
        let client_id = stored.client_id.trim();
        if !client_id.is_empty() && !secret.trim().is_empty() {
            return ResolvedEdutrenSso {
                issuer,
                issuer_override,
                credentials: Some(UpstreamCredentials {
                    client_id: client_id.to_string(),
                    client_secret: secret,
                }),
                source: "database",
            };
        }
    }

    let env_creds = upstream_credentials(&state.config, Upstream::Edutren);
    let source = if env_creds.is_some() { "env" } else { "none" };
    ResolvedEdutrenSso {
        issuer,
        issuer_override,
        credentials: env_creds,
        source,
    }
}

/// Name and password page of the provider an account signs in with.
pub(crate) async fn password_page(
    state: &AppState,
    provider: &str,
) -> Option<(&'static str, String)> {
    let provider = Upstream::parse(provider)?;
    let issuer = resolve_edutren_sso(state).await.issuer;
    Some((provider.label(), provider.password_url(&issuer)))
}

fn public_edutren_sso_dto(
    config: &crate::config::AppConfig,
    resolved: ResolvedEdutrenSso,
) -> EdutrenSsoPublicConfig {
    let configured = resolved.credentials.is_some();
    let client_id = resolved
        .credentials
        .as_ref()
        .map(|c| c.client_id.clone())
        .unwrap_or_default();
    EdutrenSsoPublicConfig {
        issuer: resolved.issuer,
        issuer_override: resolved.issuer_override,
        default_issuer: default_edutren_sso_issuer(config),
        client_id,
        has_client_secret: configured,
        source: resolved.source.to_string(),
        callback_url: upstream_redirect_uri(config, Upstream::Edutren),
        configured,
    }
}

async fn get_edutren_sso_config(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<EdutrenSsoPublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let resolved = resolve_edutren_sso(&state).await;
    Ok(Json(ApiResponse::new(public_edutren_sso_dto(
        &state.config,
        resolved,
    ))))
}

async fn put_edutren_sso_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateEdutrenSsoRequest>,
) -> Result<Json<ApiResponse<EdutrenSsoPublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let existing = load_edutren_sso_db(&state).await?;

    if req.clear {
        let mut tx = crate::db::begin_system_tx(&state.pool).await?;
        sqlx::query("DELETE FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY_EDUTREN_SSO)
            .execute(&mut *tx)
            .await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "core_platform_config",
                entity_id: Uuid::nil(),
                action: "SSO_EDUTREN_CONFIG_CLEARED",
                before_state: existing.as_ref().map(|(s, secret)| {
                    json!({
                        "issuer": s.issuer,
                        "client_id": s.client_id,
                        "has_client_secret": secret.is_some(),
                    })
                }),
                after_state: None,
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        tx.commit().await?;
        let resolved = resolve_edutren_sso(&state).await;
        return Ok(Json(ApiResponse::new(public_edutren_sso_dto(
            &state.config,
            resolved,
        ))));
    }

    let issuer_override = validate_sso_issuer(req.issuer.as_deref().unwrap_or(""))?;
    let client_id = req
        .client_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if client_id.is_empty() || client_id.len() > 200 || client_id.chars().any(char::is_whitespace) {
        return Err(AppError::bad_request(
            "SSO_CLIENT_ID_INVALID",
            "Client ID SSO Edutren wajib diisi (tanpa spasi, maksimal 200 karakter).",
        ));
    }

    let old_secret = existing.as_ref().and_then(|(_, s)| s.clone());
    let env_fallback = match (
        state.config.sso_edutren_client_id.as_deref().map(str::trim),
        state.config.sso_edutren_client_secret.as_deref(),
    ) {
        (Some(env_id), Some(env_secret))
            if env_id == client_id && !env_secret.trim().is_empty() =>
        {
            Some(env_secret.to_string())
        }
        _ => None,
    };
    let next_secret = match req
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(s.to_string()),
        None => old_secret.or(env_fallback),
    };
    let Some(plain_secret) = next_secret else {
        return Err(AppError::bad_request(
            "SSO_CLIENT_SECRET_REQUIRED",
            "Client secret SSO Edutren wajib diisi.",
        ));
    };

    let secret_enc = crate::storage_bridge::encrypt_secret(
        &state.config.jwt_access_secret,
        EDUTREN_SSO_SECRET_LABEL,
        &plain_secret,
    )?;
    let stored = StoredEdutrenSso {
        issuer: issuer_override.clone(),
        client_id: client_id.clone(),
    };
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_platform_config (key, value, secret_enc, updated_at)
         VALUES ($1, $2, $3, NOW())
         ON CONFLICT (key) DO UPDATE SET
            value = EXCLUDED.value,
            secret_enc = EXCLUDED.secret_enc,
            updated_at = NOW()",
    )
    .bind(CONFIG_KEY_EDUTREN_SSO)
    .bind(serde_json::to_value(&stored).unwrap_or_else(|_| json!({})))
    .bind(secret_enc)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_platform_config",
            entity_id: Uuid::nil(),
            action: "SSO_EDUTREN_CONFIG_UPDATED",
            before_state: existing.as_ref().map(|(s, secret)| {
                json!({
                    "issuer": s.issuer,
                    "client_id": s.client_id,
                    "has_client_secret": secret.is_some(),
                })
            }),
            after_state: Some(json!({
                "issuer": stored.issuer,
                "client_id": stored.client_id,
                "has_client_secret": true,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let resolved = resolve_edutren_sso(&state).await;
    Ok(Json(ApiResponse::new(public_edutren_sso_dto(
        &state.config,
        resolved,
    ))))
}

/// Providers enabled for the workspace that owns the Host (for login buttons).
#[utoipa::path(
    get,
    path = "/api/v1/public/sso/upstreams",
    tag = "SSO",
    params(("host" = Option<String>, Query, description = "Host halaman login")),
    responses((status = 200, body = ApiResponse<Vec<UpstreamProviderDto>>))
)]
pub async fn upstream_providers(
    State(state): State<AppState>,
    Query(query): Query<UpstreamHostQuery>,
) -> Result<Json<ApiResponse<Vec<UpstreamProviderDto>>>, AppError> {
    let Ok((scope_type, scope_id)) = scope_from_host(&state, query.host.as_deref()).await else {
        // Unknown Host: no buttons, not an error for the login page.
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let providers: Vec<String> = sqlx::query_scalar(
        "SELECT provider FROM core_sso_upstream_policies
         WHERE scope_type = $1 AND scope_id = $2 AND is_enabled
         ORDER BY provider",
    )
    .bind(&scope_type)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let edutren_sso = resolve_edutren_sso(&state).await;
    let list = providers
        .into_iter()
        .filter_map(|code| Upstream::parse(&code))
        .filter(|provider| {
            if *provider == Upstream::Edutren {
                edutren_sso.credentials.is_some()
            } else {
                upstream_credentials(&state.config, *provider).is_some()
            }
        })
        .map(|provider| UpstreamProviderDto {
            provider: provider.code().to_string(),
            label: provider.label().to_string(),
            password_url: provider.password_url(&edutren_sso.issuer),
        })
        .collect();
    Ok(Json(ApiResponse::new(list)))
}

/// Start an upstream login: return the provider's authorization URL.
#[utoipa::path(
    get,
    path = "/api/v1/public/sso/upstream/{provider}/start",
    tag = "SSO",
    params(
        ("provider" = String, Path, description = "google atau microsoft"),
        ("host" = Option<String>, Query, description = "Host halaman login")
    ),
    responses((status = 200, body = ApiResponse<UpstreamStartDto>))
)]
pub async fn upstream_start(
    State(state): State<AppState>,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Query(query): Query<UpstreamHostQuery>,
) -> Result<Json<ApiResponse<UpstreamStartDto>>, AppError> {
    let provider = Upstream::parse(&provider)
        .ok_or_else(|| AppError::not_found("SSO_PROVIDER_UNKNOWN", "Provider tidak dikenal."))?;
    let edutren_sso = if provider == Upstream::Edutren {
        Some(resolve_edutren_sso(&state).await)
    } else {
        None
    };
    let credentials = if let Some(resolved) = &edutren_sso {
        resolved.credentials.clone()
    } else {
        upstream_credentials(&state.config, provider)
    }
    .ok_or_else(|| {
        AppError::bad_request(
            "SSO_PROVIDER_NOT_CONFIGURED",
            "Kredensial OAuth provider ini belum diisi operator.",
        )
    })?;
    let (scope_type, scope_id) = scope_from_host(&state, query.host.as_deref()).await?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let enabled: Option<bool> = sqlx::query_scalar(
        "SELECT is_enabled FROM core_sso_upstream_policies
         WHERE scope_type = $1 AND scope_id = $2 AND provider = $3",
    )
    .bind(&scope_type)
    .bind(scope_id)
    .bind(provider.code())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    if enabled != Some(true) {
        return Err(AppError::forbidden(
            "SSO_PROVIDER_DISABLED",
            None,
            "Provider ini tidak diaktifkan untuk ruang kerja tersebut.",
        ));
    }

    let state_token = sign_upstream_state(
        &state.config,
        &UpstreamState {
            provider: provider.code().to_string(),
            scope_type,
            scope_id,
            nonce: Uuid::new_v4().simple().to_string(),
            exp: (Utc::now() + Duration::seconds(UPSTREAM_STATE_TTL_SECS)).timestamp(),
        },
    )?;
    let (authorize_url, _, _) = provider.endpoints_with_issuer(
        &state.config,
        edutren_sso.as_ref().map(|r| r.issuer.as_str()),
    );
    let mut url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&response_mode=query&scope={}&state={}",
        authorize_url,
        urlencode(&credentials.client_id),
        urlencode(&upstream_redirect_uri(&state.config, provider)),
        urlencode("openid email profile"),
        urlencode(&state_token),
    );
    if provider == Upstream::Microsoft {
        url.push_str("&prompt=select_account");
    } else {
        url.push_str("&access_type=online&prompt=select_account");
    }
    Ok(Json(ApiResponse::new(UpstreamStartDto {
        authorize_url: url,
    })))
}

#[derive(Debug, Deserialize)]
struct UpstreamIdTokenClaims {
    email: Option<String>,
    preferred_username: Option<String>,
    email_verified: Option<Value>,
    name: Option<String>,
}

fn claim_true(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => text == "true",
        _ => false,
    }
}

/// Verifikasi `id_token` dengan JWKS penyedia (RS256 untuk Google/Microsoft, EdDSA untuk Edutren).
async fn verify_upstream_id_token(
    config: &crate::config::AppConfig,
    provider: Upstream,
    client_id: &str,
    id_token: &str,
    edutren_issuer_override: Option<&str>,
) -> Result<UpstreamIdTokenClaims, AppError> {
    verify_upstream_id_token_audiences(
        config,
        provider,
        &[client_id],
        id_token,
        edutren_issuer_override,
    )
    .await
}

async fn verify_upstream_id_token_audiences(
    config: &crate::config::AppConfig,
    provider: Upstream,
    audiences: &[&str],
    id_token: &str,
    edutren_issuer_override: Option<&str>,
) -> Result<UpstreamIdTokenClaims, AppError> {
    let (_, _, jwks_url) = provider.endpoints_with_issuer(config, edutren_issuer_override);
    let jwks: Value = reqwest::Client::new()
        .get(jwks_url)
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("JWKS provider tidak dapat diambil: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("JWKS provider tidak sah: {e}")))?;
    let header = jsonwebtoken::decode_header(id_token)
        .map_err(|_| AppError::unauthorized("SSO_UPSTREAM_TOKEN_INVALID", "id_token tidak sah."))?;
    if provider == Upstream::Edutren && header.alg != Algorithm::EdDSA {
        return Err(AppError::unauthorized(
            "SSO_UPSTREAM_TOKEN_INVALID",
            "Algoritma id_token Edutren SSO harus EdDSA.",
        ));
    }
    let kid = header.kid.unwrap_or_default();
    let key = jwks
        .get("keys")
        .and_then(Value::as_array)
        .and_then(|keys| {
            keys.iter()
                .find(|key| key.get("kid").and_then(Value::as_str) == Some(kid.as_str()))
        })
        .ok_or_else(|| {
            AppError::unauthorized(
                "SSO_UPSTREAM_TOKEN_INVALID",
                "Kunci penanda tangan id_token tidak ditemukan.",
            )
        })?;
    let jwk: jsonwebtoken::jwk::Jwk = serde_json::from_value(key.clone()).map_err(|_| {
        AppError::unauthorized("SSO_UPSTREAM_TOKEN_INVALID", "Kunci JWKS tidak sah.")
    })?;
    let decoding = DecodingKey::from_jwk(&jwk).map_err(|_| {
        AppError::unauthorized("SSO_UPSTREAM_TOKEN_INVALID", "Kunci JWKS tidak sah.")
    })?;
    let mut validation = Validation::new(header.alg);
    validation.set_audience(audiences);
    if let Some(expected) = provider.expected_issuer_with_override(config, edutren_issuer_override)
    {
        validation.set_issuer(&[expected]);
    }
    let claims = decode::<UpstreamIdTokenClaims>(id_token, &decoding, &validation)
        .map_err(|_| {
            AppError::unauthorized(
                "SSO_UPSTREAM_TOKEN_INVALID",
                "id_token tidak sah atau aud/iss tidak cocok.",
            )
        })?
        .claims;
    Ok(claims)
}

fn accepted_edutren_audiences_with(
    config: &crate::config::AppConfig,
    override_client_id: Option<&str>,
) -> Vec<String> {
    let mut list = vec!["edutren-mobile".to_string()];
    let candidate = override_client_id
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or_else(|| {
            config
                .sso_edutren_client_id
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
        });
    if let Some(cid) = candidate
        && !list.iter().any(|existing| existing == cid)
    {
        list.push(cid.to_string());
    }
    list
}

#[cfg(test)]
fn accepted_edutren_audiences(config: &crate::config::AppConfig) -> Vec<String> {
    accepted_edutren_audiences_with(config, None)
}

/// Browser callback from the provider: exchange the code, verify the identity, then
/// redirect to the login page with a one-time ticket.
#[utoipa::path(
    get,
    path = "/api/v1/public/sso/upstream/{provider}/callback",
    tag = "SSO",
    params(("provider" = String, Path, description = "google atau microsoft")),
    responses((status = 302, description = "Alihkan ke halaman login dengan tiket"))
)]
pub async fn upstream_callback(
    State(state): State<AppState>,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let provider = Upstream::parse(&provider)
        .ok_or_else(|| AppError::not_found("SSO_PROVIDER_UNKNOWN", "Provider tidak dikenal."))?;
    let edutren_sso = if provider == Upstream::Edutren {
        Some(resolve_edutren_sso(&state).await)
    } else {
        None
    };
    let credentials = if let Some(resolved) = &edutren_sso {
        resolved.credentials.clone()
    } else {
        upstream_credentials(&state.config, provider)
    }
    .ok_or_else(|| {
        AppError::bad_request(
            "SSO_PROVIDER_NOT_CONFIGURED",
            "Kredensial OAuth provider ini belum diisi operator.",
        )
    })?;
    let state_token = query.get("state").cloned().unwrap_or_default();
    let code = query.get("code").cloned().unwrap_or_default();
    if code.is_empty() {
        return Err(AppError::bad_request(
            "SSO_UPSTREAM_CODE_MISSING",
            "Penyedia tidak mengirim kode otorisasi.",
        ));
    }
    let previous = verify_upstream_state(&state.config, &state_token)?;
    if previous.provider != provider.code() {
        return Err(AppError::bad_request(
            "SSO_STATE_INVALID",
            "state SSO milik provider lain.",
        ));
    }

    let (_, token_url, _) = provider.endpoints_with_issuer(
        &state.config,
        edutren_sso.as_ref().map(|r| r.issuer.as_str()),
    );
    let token_response = reqwest::Client::new()
        .post(token_url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            (
                "redirect_uri",
                &upstream_redirect_uri(&state.config, provider),
            ),
            ("client_id", credentials.client_id.as_str()),
            ("client_secret", credentials.client_secret.as_str()),
        ])
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("token provider gagal: {e}")))?;
    let token_body: Value = token_response
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("balasan token provider tidak sah: {e}")))?;
    let id_token = token_body
        .get("id_token")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            AppError::unauthorized(
                "SSO_UPSTREAM_TOKEN_INVALID",
                "Penyedia tidak mengembalikan id_token.",
            )
        })?;
    let claims = verify_upstream_id_token(
        &state.config,
        provider,
        &credentials.client_id,
        id_token,
        edutren_sso.as_ref().map(|r| r.issuer.as_str()),
    )
    .await?;
    let email = claims
        .email
        .or(claims.preferred_username)
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| value.contains('@'))
        .ok_or_else(|| {
            AppError::unauthorized(
                "SSO_UPSTREAM_EMAIL_MISSING",
                "Penyedia tidak memberikan email pengguna.",
            )
        })?;
    // Proof of email ownership: the `email_verified` claim must be true.
    if !claim_true(claims.email_verified.as_ref()) {
        return Err(AppError::unauthorized(
            "SSO_UPSTREAM_EMAIL_UNVERIFIED",
            "Email dari penyedia belum terverifikasi.",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let policy: Option<(Vec<String>, bool, Option<String>)> = sqlx::query_as(
        "SELECT allowed_domains, auto_provision, default_role_code FROM core_sso_upstream_policies
         WHERE scope_type = $1 AND scope_id = $2 AND provider = $3 AND is_enabled",
    )
    .bind(&previous.scope_type)
    .bind(previous.scope_id)
    .bind(provider.code())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((allowed_domains, auto_provision, default_role_code)) = policy else {
        return Err(AppError::forbidden(
            "SSO_PROVIDER_DISABLED",
            None,
            "Provider ini tidak diaktifkan untuk ruang kerja tersebut.",
        ));
    };
    if !email_domain_allowed(&email, &allowed_domains) {
        return Err(AppError::forbidden(
            "SSO_UPSTREAM_DOMAIN_DENIED",
            None,
            "Domain email ini tidak diizinkan masuk ke ruang kerja tersebut.",
        ));
    }
    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM core_users WHERE email = $1 AND is_active")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?;
    let mut provisioned_role: Option<String> = None;
    let user_id = match existing {
        Some(id) => id,
        None if auto_provision => {
            let id = Uuid::now_v7();
            let password = crate::auth::hash_password(&Uuid::new_v4().simple().to_string())?;
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash, sso_provider)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(id)
            .bind(&email)
            .bind(claims.name.clone().unwrap_or_else(|| email.clone()))
            .bind(password)
            .bind(provider.code())
            .execute(&mut *tx)
            .await?;
            if let Some(ref role) = default_role_code
                && SSO_ALLOWED_DEFAULT_ROLES.contains(&role.as_str())
                && !(previous.scope_type == "FOUNDATION"
                    && matches!(role.as_str(), "STUDENT" | "GUARDIAN"))
            {
                let (membership_scope, foundation_id, institution_id) =
                    if previous.scope_type == "FOUNDATION" {
                        (previous.scope_type.as_str(), Some(previous.scope_id), None)
                    } else {
                        let fid: Option<Uuid> = sqlx::query_scalar(
                            "SELECT foundation_id FROM core_institutions WHERE id = $1",
                        )
                        .bind(previous.scope_id)
                        .fetch_optional(&mut *tx)
                        .await?
                        .flatten();
                        let scope = if matches!(role.as_str(), "STUDENT" | "GUARDIAN") {
                            role.as_str()
                        } else {
                            previous.scope_type.as_str()
                        };
                        (scope, fid, Some(previous.scope_id))
                    };
                sqlx::query(
                    "INSERT INTO core_context_memberships
                         (id, user_id, scope_type, foundation_id, institution_id, role_code)
                     VALUES ($1, $2, $3, $4, $5, $6)",
                )
                .bind(Uuid::now_v7())
                .bind(id)
                .bind(membership_scope)
                .bind(foundation_id)
                .bind(institution_id)
                .bind(role)
                .execute(&mut *tx)
                .await?;
                provisioned_role = Some(role.clone());
            }
            id
        }
        None => {
            return Err(AppError::forbidden(
                "SSO_UPSTREAM_ACCOUNT_UNKNOWN",
                None,
                "Akun Edutren dengan email tersebut belum ada; hubungi admin sekolah.",
            ));
        }
    };
    let ticket = format!("ptkt_{}", Uuid::new_v4().simple());
    sqlx::query(
        "INSERT INTO core_sso_login_tickets
         (id, scope_type, scope_id, provider, user_id, ticket_hash, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::now_v7())
    .bind(&previous.scope_type)
    .bind(previous.scope_id)
    .bind(provider.code())
    .bind(user_id)
    .bind(sha256_hex(&ticket))
    .bind(Utc::now() + Duration::seconds(LOGIN_TICKET_TTL_SECS))
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: (previous.scope_type == "FOUNDATION").then_some(previous.scope_id),
            institution_id: (previous.scope_type == "INSTITUTION").then_some(previous.scope_id),
            entity_table: "core_users",
            entity_id: user_id,
            action: "SSO_UPSTREAM_LOGIN",
            before_state: None,
            after_state: Some(json!({
                "provider": provider.code(),
                "email": email,
                "auto_provision": existing.is_none(),
                "default_role_code": provisioned_role,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    let location = format!(
        "{}/login?sso=1&ticket={}",
        issuer(&state.config),
        urlencode(&ticket)
    );
    Ok((StatusCode::FOUND, [(header::LOCATION, location)]).into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/sso/upstreams",
    tag = "SSO",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<UpstreamPolicyDto>>))
)]
pub async fn list_upstream_policies(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<UpstreamPolicyDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    type UpstreamPolicyRow = (String, Vec<String>, bool, bool, Option<String>);
    let rows: Vec<UpstreamPolicyRow> = sqlx::query_as(
        "SELECT provider, allowed_domains, auto_provision, is_enabled, default_role_code
         FROM core_sso_upstream_policies
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY provider",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    // Every provider is listed, also the ones never set, so the settings page can offer them.
    let mut list = Vec::new();
    for provider in [Upstream::Edutren, Upstream::Google, Upstream::Microsoft] {
        let (_, allowed_domains, auto_provision, is_enabled, default_role_code) = rows
            .iter()
            .find(|row| row.0 == provider.code())
            .cloned()
            .unwrap_or_default();
        list.push(UpstreamPolicyDto {
            provider: provider.code().to_string(),
            allowed_domains,
            auto_provision,
            is_enabled,
            default_role_code,
            label: provider.label().to_string(),
            configured: provider_configured(&state, provider).await,
            callback_url: upstream_redirect_uri(&state.config, provider),
        });
    }
    Ok(Json(ApiResponse::new(list)))
}

async fn provider_configured(state: &AppState, provider: Upstream) -> bool {
    match provider {
        Upstream::Edutren => resolve_edutren_sso(state).await.credentials.is_some(),
        _ => upstream_credentials(&state.config, provider).is_some(),
    }
}

#[utoipa::path(
    put,
    path = "/api/v1/sso/upstreams/{provider}",
    tag = "SSO",
    security(("bearer_auth" = [])),
    params(("provider" = String, Path, description = "EDUTREN, GOOGLE, atau MICROSOFT")),
    request_body = UpstreamPolicyRequest,
    responses((status = 200, body = ApiResponse<UpstreamPolicyDto>))
)]
pub async fn upsert_upstream_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Json(payload): Json<UpstreamPolicyRequest>,
) -> Result<Json<ApiResponse<UpstreamPolicyDto>>, AppError> {
    ensure_admin(&auth)?;
    let provider = Upstream::parse(&provider)
        .ok_or_else(|| AppError::not_found("SSO_PROVIDER_UNKNOWN", "Provider tidak dikenal."))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let default_role_code = normalize_default_role_code(
        scope_type.as_str(),
        payload.auto_provision,
        payload.default_role_code.as_deref(),
    )?;
    // The domain is normalized: drop a leading `@`, lowercase.
    let domains: Vec<String> = payload
        .allowed_domains
        .iter()
        .map(|domain| domain.trim().trim_start_matches('@').to_ascii_lowercase())
        .filter(|domain| !domain.is_empty())
        .collect();
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_sso_upstream_policies
         (id, scope_type, scope_id, provider, allowed_domains, auto_provision, is_enabled, default_role_code)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (scope_type, scope_id, provider) DO UPDATE
         SET allowed_domains = EXCLUDED.allowed_domains,
             auto_provision = EXCLUDED.auto_provision,
             is_enabled = EXCLUDED.is_enabled,
             default_role_code = EXCLUDED.default_role_code,
             updated_at = NOW()",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(provider.code())
    .bind(&domains)
    .bind(payload.auto_provision)
    .bind(payload.is_enabled)
    .bind(default_role_code.as_deref())
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sso_upstream_policies",
            entity_id: id,
            action: "SSO_UPSTREAM_POLICY_UPDATED",
            before_state: None,
            after_state: Some(json!({
                "provider": provider.code(),
                "allowed_domains": domains,
                "auto_provision": payload.auto_provision,
                "is_enabled": payload.is_enabled,
                "default_role_code": default_role_code,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(UpstreamPolicyDto {
        provider: provider.code().to_string(),
        allowed_domains: domains,
        auto_provision: payload.auto_provision,
        is_enabled: payload.is_enabled,
        default_role_code,
        label: provider.label().to_string(),
        configured: provider_configured(&state, provider).await,
        callback_url: upstream_redirect_uri(&state.config, provider),
    })))
}

/// Exchange a one-time login ticket (from the upstream callback) for a platform
/// session. The ticket only lives 2 minutes and dies after use.
#[utoipa::path(
    post,
    path = "/api/v1/public/sso/upstreams/redeem",
    tag = "SSO",
    request_body = UpstreamRedeemRequest,
    responses((status = 200, body = ApiResponse<crate::auth::AuthTokenResponse>))
)]
pub async fn redeem_login_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<UpstreamRedeemRequest>,
) -> Result<Json<ApiResponse<crate::auth::AuthTokenResponse>>, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    // (id, user_id, consumed_at, expires_at)
    let row: Option<TicketRow> = sqlx::query_as(
        "SELECT id, user_id, consumed_at, expires_at FROM core_sso_login_tickets
         WHERE ticket_hash = $1",
    )
    .bind(sha256_hex(&payload.ticket))
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, user_id, consumed_at, expires_at)) = row else {
        return Err(AppError::unauthorized(
            "SSO_TICKET_INVALID",
            "Tiket login tidak sah.",
        ));
    };
    if consumed_at.is_some() || expires_at <= Utc::now() {
        return Err(AppError::unauthorized(
            "SSO_TICKET_EXPIRED",
            "Tiket login sudah dipakai atau kedaluwarsa.",
        ));
    }
    let consumed = sqlx::query(
        "UPDATE core_sso_login_tickets SET consumed_at = NOW()
         WHERE id = $1 AND consumed_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if consumed != 1 {
        return Err(AppError::unauthorized(
            "SSO_TICKET_EXPIRED",
            "Tiket login sudah dipakai.",
        ));
    }
    tx.commit().await?;
    let session = crate::auth::issue_session(&state, &headers, user_id).await?;
    Ok(Json(ApiResponse::new(session)))
}

/// Exchanges a verified central Edutren SSO `id_token` (signed with EdDSA by `api.edutren.com`
/// for the public mobile client `edutren-mobile`) into a local institution session
/// (`access_token` + 30-day `refresh_token`).
#[utoipa::path(
    post,
    path = "/api/v1/public/sso/edutren/exchange",
    tag = "SSO",
    request_body = EdutrenSsoExchangeRequest,
    responses((status = 200, body = ApiResponse<crate::auth::AuthTokenResponse>))
)]
pub async fn exchange_edutren_sso(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<EdutrenSsoExchangeRequest>,
) -> Result<Json<ApiResponse<crate::auth::AuthTokenResponse>>, AppError> {
    let raw_token = payload.id_token.trim();
    if raw_token.is_empty() {
        return Err(AppError::bad_request(
            "SSO_ID_TOKEN_REQUIRED",
            "id_token SSO Edutren wajib diisi.",
        ));
    }
    let edutren_sso = resolve_edutren_sso(&state).await;
    let auds = accepted_edutren_audiences_with(
        &state.config,
        edutren_sso
            .credentials
            .as_ref()
            .map(|c| c.client_id.as_str()),
    );
    let aud_refs: Vec<&str> = auds.iter().map(String::as_str).collect();
    let claims = verify_upstream_id_token_audiences(
        &state.config,
        Upstream::Edutren,
        &aud_refs,
        raw_token,
        Some(edutren_sso.issuer.as_str()),
    )
    .await?;
    let email = claims
        .email
        .or(claims.preferred_username)
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| value.contains('@'))
        .ok_or_else(|| {
            AppError::unauthorized(
                "SSO_UPSTREAM_EMAIL_MISSING",
                "Token SSO Edutren tidak menyertakan alamat email.",
            )
        })?;
    if !claim_true(claims.email_verified.as_ref()) {
        return Err(AppError::unauthorized(
            "SSO_UPSTREAM_EMAIL_UNVERIFIED",
            "Email akun SSO Edutren belum terverifikasi.",
        ));
    }

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    // Enforce EDUTREN upstream policy if explicitly configured for any workspace on this server.
    let policies: Vec<(Vec<String>, bool)> = sqlx::query_as(
        "SELECT allowed_domains, is_enabled FROM core_sso_upstream_policies WHERE provider = 'EDUTREN'",
    )
    .fetch_all(&mut *tx)
    .await?;
    if !policies.is_empty() {
        let enabled: Vec<&Vec<String>> = policies
            .iter()
            .filter(|(_, is_enabled)| *is_enabled)
            .map(|(domains, _)| domains)
            .collect();
        if enabled.is_empty() {
            return Err(AppError::forbidden(
                "SSO_PROVIDER_DISABLED",
                None,
                "Masuk melalui SSO Edutren sedang dinonaktifkan oleh admin lembaga.",
            ));
        }
        if !enabled
            .iter()
            .any(|allowed| email_domain_allowed(&email, allowed))
        {
            return Err(AppError::forbidden(
                "SSO_UPSTREAM_DOMAIN_DENIED",
                None,
                "Domain email ini tidak diizinkan masuk ke lembaga ini.",
            ));
        }
    }

    let user_id: Uuid =
        sqlx::query_scalar("SELECT id FROM core_users WHERE lower(email) = $1 AND is_active")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| {
                AppError::forbidden(
                    "SSO_UPSTREAM_ACCOUNT_UNKNOWN",
                    None,
                    "Akun dengan email ini belum terdaftar atau nonaktif di lembaga ini. Hubungi admin sekolah.",
                )
            })?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_users",
            entity_id: user_id,
            action: "SSO_MOBILE_EXCHANGE",
            before_state: None,
            after_state: Some(json!({ "provider": "EDUTREN", "email": email })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    let session = crate::auth::issue_session(&state, &headers, user_id).await?;
    Ok(Json(ApiResponse::new(session)))
}

/// Syncs active local users with valid email addresses to Edutren central SSO
/// (`POST /v1/bridge/sso/members/sync`, free unlimited SSO).
/// Optionally sends 1-click activation invitations billed to the institution's Layanan Email quota.
#[utoipa::path(
    post,
    path = "/api/v1/sso/sync-edutren",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = SyncEdutrenSsoRequest,
    responses((status = 200, body = ApiResponse<SyncEdutrenSsoResponse>))
)]
pub async fn sync_edutren_sso_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<SyncEdutrenSsoRequest>,
) -> Result<Json<ApiResponse<SyncEdutrenSsoResponse>>, AppError> {
    if !auth.is_superadmin {
        crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    }

    let (scope_opt, sid) = auth
        .active_module_scope()
        .map(|(st, id)| (Some(st.as_str().to_string()), Some(id)))
        .unwrap_or((None, None));
    let (origin, token, inst_id) =
        crate::storage_bridge::bridge_credentials_for(&state, scope_opt.as_deref(), sid).await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows: Vec<(String, String, Option<String>)> = match (scope_opt.as_deref(), sid) {
        (Some("FOUNDATION"), Some(fid)) => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, m.role_code
                 FROM core_users u
                 JOIN core_context_memberships m ON m.user_id = u.id AND m.is_active
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1
                   AND m.foundation_id = $1",
            )
            .bind(fid)
            .fetch_all(&mut *tx)
            .await?
        }
        (Some("INSTITUTION"), Some(iid)) => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, m.role_code
                 FROM core_users u
                 JOIN core_context_memberships m ON m.user_id = u.id AND m.is_active
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1
                   AND m.institution_id = $1",
            )
            .bind(iid)
            .fetch_all(&mut *tx)
            .await?
        }
        _ => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, NULL::text
                 FROM core_users u
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1",
            )
            .fetch_all(&mut *tx)
            .await?
        }
    };
    tx.commit().await?;

    let mut dedup: std::collections::BTreeMap<String, (String, &'static str)> =
        std::collections::BTreeMap::new();
    for (raw_email, full_name, role_code) in rows {
        let email = raw_email.trim().to_ascii_lowercase();
        if email.is_empty() || !email.contains('@') {
            continue;
        }
        let mapped = map_edutren_sso_role(role_code.as_deref());
        dedup
            .entry(email)
            .and_modify(|existing| {
                if mapped == "admin" {
                    existing.1 = "admin";
                }
                if existing.0.trim().is_empty() && !full_name.trim().is_empty() {
                    existing.0 = full_name.trim().to_string();
                }
            })
            .or_insert_with(|| (full_name.trim().to_string(), mapped));
    }

    let members: Vec<Value> = dedup
        .into_iter()
        .map(|(email, (name, role))| {
            json!({
                "email": email,
                "name": if name.is_empty() { Value::Null } else { Value::String(name) },
                "role": role,
            })
        })
        .collect();

    if members.is_empty() {
        return Ok(Json(ApiResponse::new(SyncEdutrenSsoResponse {
            total_users: 0,
            batches: 0,
            synced: 0,
            invited: 0,
            skipped: Vec::new(),
            invite_errors: Vec::new(),
        })));
    }

    let client = crate::storage_bridge::bridge_http_client();
    let mut batches = 0usize;
    let mut synced = 0usize;
    let mut invited = 0usize;
    let mut skipped = Vec::new();
    let mut invite_errors = Vec::new();

    for chunk in members.chunks(500) {
        batches += 1;
        let res = client
            .post(format!("{origin}/v1/bridge/sso/members/sync"))
            .timeout(std::time::Duration::from_secs(60))
            .header("x-edutren-license-token", &token)
            .header("x-edutren-installation-id", &inst_id)
            .json(&json!({
                "members": chunk,
                "send_invite": payload.send_invite,
            }))
            .send()
            .await
            .map_err(|e| {
                AppError::service_unavailable(
                    "SSO_SYNC_UNREACHABLE",
                    format!("Layanan SSO Edutren tidak terjangkau: {e}"),
                )
            })?;
        let status = res.status();
        let body: Value = res.json().await.unwrap_or_else(|_| json!({}));
        if !status.is_success() {
            let err_msg = body["error"]["message"]
                .as_str()
                .or_else(|| body["message"].as_str())
                .unwrap_or("Sinkronisasi anggota SSO gagal.")
                .to_string();
            return Err(AppError::service_unavailable("SSO_SYNC_FAILED", err_msg));
        }
        synced += body["synced"].as_u64().unwrap_or(0) as usize;
        invited += body["invited"].as_u64().unwrap_or(0) as usize;
        if let Some(arr) = body["skipped"].as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    skipped.push(s.to_string());
                }
            }
        }
        if let Some(arr) = body["invite_errors"].as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    invite_errors.push(s.to_string());
                }
            }
        }
    }

    let mut audit_tx = crate::db::begin_system_tx(&state.pool).await?;
    AuditRecorder::record(
        &mut audit_tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: (scope_opt.as_deref() == Some("FOUNDATION"))
                .then_some(sid)
                .flatten(),
            institution_id: (scope_opt.as_deref() == Some("INSTITUTION"))
                .then_some(sid)
                .flatten(),
            entity_table: "core_users",
            entity_id: sid.unwrap_or(auth.user_id),
            action: "SSO_MEMBERS_SYNCED",
            before_state: None,
            after_state: Some(json!({
                "total_users": members.len(),
                "synced": synced,
                "invited": invited,
                "send_invite": payload.send_invite,
            })),
            ip_address: None,
        },
    )
    .await?;
    audit_tx.commit().await?;

    Ok(Json(ApiResponse::new(SyncEdutrenSsoResponse {
        total_users: members.len(),
        batches,
        synced,
        invited,
        skipped,
        invite_errors,
    })))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/sso/.well-known/openid-configuration",
    tag = "SSO",
    responses((status = 200, body = serde_json::Value))
)]
pub async fn discovery(State(state): State<AppState>) -> Json<Value> {
    let base = format!("{}/api/v1/public/sso", issuer(&state.config));
    Json(json!({
        "issuer": issuer(&state.config),
        "authorization_endpoint": format!("{}/api/v1/sso/authorize", issuer(&state.config)),
        "token_endpoint": format!("{base}/token"),
        "userinfo_endpoint": format!("{base}/userinfo"),
        "jwks_uri": format!("{base}/jwks"),
        "end_session_endpoint": format!("{}/api/v1/sso/logout", issuer(&state.config)),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code"],
        "code_challenge_methods_supported": ["S256", "plain"],
        "scopes_supported": ["openid", "profile", "email"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
        "subject_types_supported": ["public"],
        "claims_supported": ["sub", "aud", "iss", "exp", "iat", "auth_time", "nonce", "name", "role_code"],
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/sso/jwks",
    tag = "SSO",
    responses((status = 200, body = serde_json::Value))
)]
pub async fn jwks(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let material = signing_material(&state.config)?;
    Ok(Json(json!({
        "keys": [{
            "kty": "OKP",
            "crv": "Ed25519",
            "x": base64url(&material.public_raw),
            "kid": material.kid,
            "use": "sig",
            "alg": "EdDSA",
        }]
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verifier() -> String {
        "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJ".to_string()
    }

    #[test]
    fn signing_keys_from_openssl_and_from_the_server_both_work() {
        let (own, _) = generate_signing_key().expect("kunci");
        assert!(parse_signing_key(&own).is_ok());
        // `openssl genpkey -algorithm ed25519 -outform DER`: version 0, no public key.
        let openssl = format!("302e020100300506032b657004220420{}", "42".repeat(32));
        assert!(parse_signing_key(&openssl).is_ok());
        assert!(parse_signing_key("bukan-hex").is_err());
        assert!(parse_signing_key(&"42".repeat(32)).is_err());
    }

    #[test]
    fn host_names_drop_the_port() {
        assert_eq!(host_name("School.Example:8443"), "school.example");
        assert_eq!(host_name("school.example"), "school.example");
    }

    #[test]
    fn pkce_s256_dan_plain_berperilaku_benar() {
        let verifier = verifier();
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        assert!(pkce_matches(&verifier, &challenge, "S256"));
        assert!(!pkce_matches(&verifier, "salah", "S256"));
        assert!(pkce_matches(&verifier, &verifier, "plain"));
        assert!(
            !pkce_matches("pendek", "pendek", "plain"),
            "minimal 43 karakter"
        );
        assert!(!pkce_matches(&verifier, &challenge, "plain"));
    }

    #[test]
    fn redirect_uri_harus_terdaftar_dan_https() {
        let allowed = vec!["https://erp.sekolah.sch.id/auth/callback".to_string()];
        assert!(redirect_allowed(
            "https://erp.sekolah.sch.id/auth/callback",
            &allowed
        ));
        assert!(!redirect_allowed(
            "https://jahat.example/callback",
            &allowed
        ));
        assert!(!redirect_allowed(
            "https://erp.sekolah.sch.id/auth/callback/../x",
            &allowed
        ));
        let local = vec!["http://localhost:5173/auth/callback".to_string()];
        assert!(redirect_allowed(
            "http://localhost:5173/auth/callback",
            &local
        ));
        let http = vec!["http://erp.sekolah.sch.id/auth/callback".to_string()];
        assert!(!redirect_allowed(
            "http://erp.sekolah.sch.id/auth/callback",
            &http
        ));
    }

    #[test]
    fn skema_aplikasi_mobile_diterima() {
        for uri in [
            "edutren://auth/callback",
            "edutren-sekolah-ku://auth/callback",
            "edutren-abc123://auth/callback",
        ] {
            assert!(native_redirect(uri), "{uri} harus diterima");
            assert!(redirect_allowed(uri, &[uri.to_string()]));
        }
        for uri in [
            "edutren-ABC://auth",
            "edutren-abc/x://auth",
            "https://jahat.test/callback",
            "edutrenx://auth",
            "edutren-abc:auth",
        ] {
            assert!(!native_redirect(uri), "{uri} harus ditolak");
        }
    }

    #[test]
    fn urlencode_mempertahankan_unreserved() {
        assert_eq!(urlencode("abc-._~09"), "abc-._~09");
        assert_eq!(urlencode("a b&c=d"), "a%20b%26c%3Dd");
    }

    #[test]
    fn scope_dibatasi() {
        assert_eq!(require_scope_name("").unwrap(), "openid profile");
        assert_eq!(require_scope_name("openid email").unwrap(), "openid email");
        assert!(require_scope_name("openid admin").is_err());
    }

    #[test]
    fn target_klien_konsisten() {
        assert!(scope_target_allowed("WORKSPACE", None));
        assert!(!scope_target_allowed("WORKSPACE", Some("akademik")));
        assert!(scope_target_allowed("MODULE", Some("academic")));
        assert!(!scope_target_allowed("MODULE", None));
        assert!(!scope_target_allowed("SOMETHING", None));
    }

    #[test]
    fn token_eddsa_terverifikasi_dan_aud_dicek() {
        let (key, kid) = generate_signing_key().expect("kunci uji");
        let mut config = crate::config::AppConfig::from_env().expect("konfigurasi uji");
        config.sso_signing_key = Some(key);
        config.sso_key_id = Some(kid.clone());
        config.sso_issuer = "https://erp.sekolah.sch.id".to_string();

        let material = signing_material(&config).expect("materi tanda tangan");
        assert_eq!(material.kid, kid);
        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some(kid);
        let claims = json!({
            "iss": "https://erp.sekolah.sch.id",
            "sub": Uuid::now_v7(),
            "aud": "edutren-module-a",
            "sid": Uuid::now_v7(),
            "scope": "openid",
            "auth_time": 1_700_000_000,
            "exp": 4_000_000_000i64,
            "iat": 1_700_000_000,
        });
        let token = encode(&header, &claims, &material.encoding).expect("tanda tangan");

        let parsed = verify_access_token(&config, &token, Some("edutren-module-a")).expect("aud A");
        assert_eq!(parsed.aud, "edutren-module-a");
        assert!(
            verify_access_token(&config, &token, Some("edutren-module-b")).is_err(),
            "token modul A tidak berlaku untuk modul B"
        );
        assert!(verify_access_token(&config, "bukan-token", None).is_err());
    }

    #[test]
    fn kunci_rusak_ditolak() {
        let mut config = crate::config::AppConfig::from_env().expect("konfigurasi uji");
        config.sso_signing_key = None;
        assert!(signing_material(&config).is_err());
        config.sso_signing_key = Some("bukanhex".to_string());
        assert!(signing_material(&config).is_err());
        config.sso_signing_key = Some("00".repeat(48));
        assert!(signing_material(&config).is_err());
    }

    #[test]
    fn audiens_edutren_sso_selalu_mencakup_mobile() {
        let mut config = crate::config::AppConfig::from_env().expect("konfigurasi uji");
        config.sso_edutren_client_id = None;
        assert_eq!(accepted_edutren_audiences(&config), vec!["edutren-mobile"]);

        config.sso_edutren_client_id = Some("token-uuid-123".to_string());
        assert_eq!(
            accepted_edutren_audiences(&config),
            vec!["edutren-mobile", "token-uuid-123"]
        );
    }

    #[test]
    fn pemetaan_peran_sso_edutren() {
        assert_eq!(map_edutren_sso_role(Some("SUPERADMIN")), "admin");
        assert_eq!(map_edutren_sso_role(Some("INSTITUTION_ADMIN")), "admin");
        assert_eq!(map_edutren_sso_role(Some("KEPALA_SEKOLAH")), "admin");
        assert_eq!(map_edutren_sso_role(Some("GURU")), "member");
        assert_eq!(map_edutren_sso_role(None), "member");
    }

    #[test]
    fn validasi_alamat_sso_edutren() {
        assert_eq!(validate_sso_issuer("").unwrap(), "");
        assert_eq!(
            validate_sso_issuer("https://api.edutren.com/").unwrap(),
            "https://api.edutren.com"
        );
        assert_eq!(
            validate_sso_issuer("http://localhost:8787/").unwrap(),
            "http://localhost:8787"
        );
        assert!(validate_sso_issuer("http://contoh.test").is_err());
        assert!(validate_sso_issuer("ftp://api.edutren.com").is_err());
        assert!(validate_sso_issuer("https://api.edutren.com?foo=1").is_err());
        assert!(validate_sso_issuer("https://api.edutren.com/ada spasi").is_err());
    }

    #[test]
    fn validasi_default_role_code_sso() {
        assert_eq!(
            normalize_default_role_code("INSTITUTION", true, None).unwrap(),
            Some("STUDENT".to_string())
        );
        assert_eq!(
            normalize_default_role_code("INSTITUTION", false, None).unwrap(),
            None
        );
        assert_eq!(
            normalize_default_role_code("FOUNDATION", true, None).unwrap(),
            None
        );
        assert_eq!(
            normalize_default_role_code("INSTITUTION", true, Some("  ")).unwrap(),
            None
        );
        assert_eq!(
            normalize_default_role_code("INSTITUTION", true, Some("teacher")).unwrap(),
            Some("TEACHER".to_string())
        );
        assert_eq!(
            normalize_default_role_code("FOUNDATION", true, Some("staff")).unwrap(),
            Some("STAFF".to_string())
        );
        assert!(normalize_default_role_code("FOUNDATION", true, Some("STUDENT")).is_err());
        assert!(normalize_default_role_code("INSTITUTION", true, Some("GUARDIAN")).is_ok());
        for forbidden in ["ADMIN", "SUPERADMIN", "PRINCIPAL", "TREASURER", "HR"] {
            assert!(
                normalize_default_role_code("INSTITUTION", true, Some(forbidden)).is_err(),
                "role {forbidden} should be forbidden"
            );
        }
    }
}

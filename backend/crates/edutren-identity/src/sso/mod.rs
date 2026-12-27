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

mod clients;
mod edutren_sso;
mod flow;
mod upstream;
mod util;

pub use clients::*;
pub use edutren_sso::*;
pub use flow::*;
pub use upstream::*;
pub use util::*;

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

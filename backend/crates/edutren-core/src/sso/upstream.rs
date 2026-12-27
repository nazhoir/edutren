//! External IdP login (Google, Microsoft, Edutren): state, policies, start and callback.

use super::*;

/// Lifetime of the upstream OAuth `state` and the one-time login ticket.
pub(super) const UPSTREAM_STATE_TTL_SECS: i64 = 600;
pub(super) const LOGIN_TICKET_TTL_SECS: i64 = 120;

/// (id, user_id, consumed_at, expires_at) tiket login.
pub(super) type TicketRow = (Uuid, Uuid, Option<DateTime<Utc>>, DateTime<Utc>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Upstream {
    Edutren,
    Google,
    Microsoft,
}

impl Upstream {
    pub(super) fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_uppercase().as_str() {
            "EDUTREN" => Some(Self::Edutren),
            "GOOGLE" => Some(Self::Google),
            "MICROSOFT" => Some(Self::Microsoft),
            _ => None,
        }
    }

    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Edutren => "EDUTREN",
            Self::Google => "GOOGLE",
            Self::Microsoft => "MICROSOFT",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Edutren => "Akun Edutren",
            Self::Google => "Google Workspace",
            Self::Microsoft => "Microsoft Entra",
        }
    }

    pub(super) fn password_url(self, edutren_issuer: &str) -> String {
        match self {
            Self::Edutren => format!("{edutren_issuer}/oidc/forgot-password"),
            Self::Google => "https://accounts.google.com/signin/recovery".into(),
            Self::Microsoft => "https://passwordreset.microsoftonline.com/".into(),
        }
    }

    /// (authorize, token, jwks). `EDUTREN_SSO_UPSTREAM_BASE_URL` redirects
    /// all three to one test server so CI can run without internet.
    pub(super) fn endpoints_with_issuer(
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
    pub(super) fn expected_issuer_with_override(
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

pub(super) fn upstream_redirect_uri(
    config: &crate::config::AppConfig,
    provider: Upstream,
) -> String {
    format!(
        "{}/api/v1/public/sso/upstream/{}/callback",
        issuer(config),
        provider.code().to_ascii_lowercase()
    )
}

#[derive(Debug, Clone)]
pub(super) struct UpstreamCredentials {
    pub(super) client_id: String,
    pub(super) client_secret: String,
}

pub(super) fn upstream_credentials(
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
pub(super) struct UpstreamState {
    pub(super) provider: String,
    pub(super) scope_type: String,
    pub(super) scope_id: Uuid,
    pub(super) nonce: String,
    pub(super) exp: i64,
}

pub(super) fn sign_upstream_state(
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

pub(super) fn verify_upstream_state(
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

pub(super) fn email_domain_allowed(email: &str, allowed: &[String]) -> bool {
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

pub(super) const SSO_ALLOWED_DEFAULT_ROLES: &[&str] = &["STUDENT", "GUARDIAN", "TEACHER", "STAFF"];

pub(super) fn normalize_default_role_code(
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

pub(super) fn default_true() -> bool {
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

pub(super) fn map_edutren_sso_role(role_code: Option<&str>) -> &'static str {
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
pub(super) async fn scope_from_host(
    state: &AppState,
    host: Option<&str>,
) -> Result<(String, Uuid), AppError> {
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
pub(super) async fn main_workspace(
    state: &AppState,
    host: &str,
) -> Result<Option<(String, Uuid)>, AppError> {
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
pub(super) fn host_name(host: &str) -> String {
    let host = host.trim().to_ascii_lowercase();
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name.to_string(),
        _ => host,
    }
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
pub(super) struct UpstreamIdTokenClaims {
    pub(super) email: Option<String>,
    pub(super) preferred_username: Option<String>,
    pub(super) email_verified: Option<Value>,
    pub(super) name: Option<String>,
}

pub(super) fn claim_true(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => text == "true",
        _ => false,
    }
}

/// Verifikasi `id_token` dengan JWKS penyedia (RS256 untuk Google/Microsoft, EdDSA untuk Edutren).
pub(super) async fn verify_upstream_id_token(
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

pub(super) async fn verify_upstream_id_token_audiences(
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

pub(super) fn accepted_edutren_audiences_with(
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
pub(super) fn accepted_edutren_audiences(config: &crate::config::AppConfig) -> Vec<String> {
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

pub(super) async fn provider_configured(state: &AppState, provider: Upstream) -> bool {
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

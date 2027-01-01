use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts, Request, State},
    http::{HeaderMap, request::Parts},
    middleware::Next,
    response::Response,
};
use edutren_shared::{AppError, ModuleCode};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    impersonation::{self, Impersonation},
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContextScopeType {
    Foundation,
    Institution,
    Guardian,
    Student,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: Uuid,
    pub ctx_type: Option<ContextScopeType>,
    pub ctx_id: Option<Uuid>,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub role_code: Option<String>,
    /// Effective permissions resolved when the token was issued: built-in roles from
    /// `ROLE_GRANTS`, custom roles from `core_custom_role_permissions`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Vec<String>>,
    #[serde(default)]
    pub is_superadmin: bool,
    /// Account token version; tokens with an old version are rejected.
    #[serde(default)]
    pub token_version: i64,
    pub exp: usize,
    pub iat: usize,
}

/// What an access token holds: the claims, and who is really behind them when an administrator
/// works in someone else's account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessToken {
    #[serde(flatten)]
    pub claims: JwtClaims,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acting: Option<Impersonation>,
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: Uuid,
    pub ctx_type: Option<ContextScopeType>,
    pub ctx_id: Option<Uuid>,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub role_code: Option<String>,
    /// Effective permissions carried by the token (built-in or custom roles). `None` makes
    /// the check fall back to the static `ROLE_GRANTS` catalog (old tokens).
    pub permissions: Option<Vec<String>>,
    /// Admin global instalasi (pemilik instance open-source).
    pub is_superadmin: bool,
    /// Account token version when the token was issued; bumped on logout/forced revocation.
    pub token_version: i64,
    pub client_platform: ClientPlatform,
    pub brand_app_id: Option<String>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
}

impl AuthContext {
    /// Only the installation's global admin (instance owner) may change
    /// module placement, the server binary, or restart the service.
    pub fn require_superadmin(&self) -> Result<(), AppError> {
        if self.is_superadmin {
            return Ok(());
        }
        Err(AppError::forbidden(
            "SUPERADMIN_ONLY",
            None,
            "Hanya admin global yang dapat mengubah pengaturan server.",
        ))
    }

    /// System identity for the outbox worker: not a user session, but
    /// uses the event's source workspace so RLS and audit stay bound.
    pub fn system(
        user_id: Uuid,
        foundation_id: Option<Uuid>,
        institution_id: Option<Uuid>,
    ) -> Self {
        Self {
            user_id,
            ctx_type: institution_id
                .map(|_| ContextScopeType::Institution)
                .or_else(|| foundation_id.map(|_| ContextScopeType::Foundation)),
            ctx_id: institution_id.or(foundation_id),
            foundation_id,
            institution_id,
            role_code: None,
            permissions: None,
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        }
    }

    /// An institution under a Foundation. Basic academic data is managed by the
    /// Foundation, so this context is read-only (K-61).
    pub fn is_foundation_managed_institution(&self) -> bool {
        self.institution_id.is_some() && self.foundation_id.is_some()
    }

    /// Owner of records every institution of a Foundation uses together, such as wallets: the
    /// Foundation when there is one, else the institution itself.
    pub fn shared_scope(&self) -> Result<(ScopeType, Uuid), AppError> {
        match self.foundation_id {
            Some(fid) => Ok((ScopeType::Foundation, fid)),
            None => self.active_module_scope(),
        }
    }

    pub fn active_module_scope(&self) -> Result<(ScopeType, Uuid), AppError> {
        if let Some(iid) = self.institution_id {
            return Ok((ScopeType::Institution, iid));
        }
        if let Some(fid) = self.foundation_id {
            return Ok((ScopeType::Foundation, fid));
        }
        Err(AppError::bad_request(
            "NO_ACTIVE_WORKSPACE",
            "Pilih atau buat ruang kerja Yayasan/Lembaga terlebih dahulu.",
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientPlatform {
    Web,
    Android,
    Ios,
}

impl ClientPlatform {
    pub fn from_headers(headers: &HeaderMap) -> Self {
        match headers
            .get("x-client-platform")
            .and_then(|v| v.to_str().ok())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("android") => Self::Android,
            Some("ios") => Self::Ios,
            _ => Self::Web,
        }
    }

    pub fn is_mobile(self) -> bool {
        matches!(self, Self::Android | Self::Ios)
    }
}

/// Sets up the tenant context (RLS) for the whole request from the JWT claims.
/// Public routes without a token run without context; queries that are really public
/// use `begin_system_tx` to bypass RLS deliberately.
pub async fn tenant_scope(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|token| decode_access_token(&state.config, token));
    let acting = token.as_ref().and_then(|token| token.acting);
    if let Some(visit) = acting {
        impersonation::check_request(req.method(), req.uri().path())?;
        if state.config.revalidate_sessions {
            impersonation::check_open(&state.pool, visit).await?;
        }
    }
    let claims = token.map(|token| token.claims);
    let mut tenant = claims
        .as_ref()
        .map(|claims| crate::tenant::TenantContext {
            foundation_id: claims.foundation_id,
            institution_id: claims.institution_id,
            bypass: claims.is_superadmin,
        })
        .unwrap_or_default();
    if let Some(claims) = &claims
        && let Some(institution) = crate::oversight::institution_of_request(
            &state.pool,
            claims,
            req.method(),
            req.uri().path(),
        )
        .await?
    {
        tenant.institution_id = Some(institution);
        req.extensions_mut()
            .insert(crate::oversight::InstitutionView(institution));
    }
    Ok(impersonation::scope(acting, crate::tenant::scope(tenant, next.run(req))).await)
}

/// Public routes without login (document verification, website, OAI) read cross-tenant
/// data with an intentional RLS bypass — same as `begin_system_tx`.
/// Only mounted on the public router, never on guarded routes.
pub async fn public_scope(req: Request, next: Next) -> Response {
    crate::tenant::scope(
        crate::tenant::TenantContext {
            bypass: true,
            ..crate::tenant::TenantContext::default()
        },
        next.run(req),
    )
    .await
}

/// Client IP for audit/signatures. The `X-Forwarded-For` header is only
/// trusted when the connection comes from a registered proxy; otherwise the socket address.
pub fn client_ip(
    config: &crate::config::AppConfig,
    headers: &HeaderMap,
    peer: Option<std::net::SocketAddr>,
) -> Option<String> {
    let trusted = peer.is_some_and(|addr| config.trusts_proxy(addr.ip()));
    if !trusted {
        return peer.map(|addr| addr.ip().to_string());
    }
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string)
        })
        .or_else(|| peer.map(|addr| addr.ip().to_string()))
}

/// Access token verification. The gateway uses `JWT_ACCESS_SECRET`; module processes
/// (sidecars) only hold the gateway's public key, so they do not need the JWT secret.
fn decode_access_token(config: &crate::config::AppConfig, token: &str) -> Option<AccessToken> {
    // The gateway of a sidecar installation holds the private key too, and issued this token itself.
    let in_module = config.module_identity_private_key.is_none();
    if let Some(public_hex) = config
        .module_identity_public_key
        .as_deref()
        .filter(|_| in_module)
    {
        let der = hex::decode(public_hex).ok()?;
        let key = DecodingKey::from_ed_der(&der);
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.validate_exp = true;
        return decode::<AccessToken>(token, &key, &validation)
            .ok()
            .map(|decoded| decoded.claims);
    }
    decode::<AccessToken>(
        token,
        &DecodingKey::from_secret(config.jwt_access_secret.as_bytes()),
        &Validation::default(),
    )
    .ok()
    .map(|decoded| decoded.claims)
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = AppError;
    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AppError::unauthorized("MISSING_AUTH_HEADER", "Header Authorization diperlukan.")
            })?;

        let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::unauthorized("INVALID_AUTH_SCHEME", "Format Authorization harus Bearer.")
        })?;

        // Service account API keys (`pk_...`) are authenticated through a hash in the
        // database, not a JWT. Permissions follow the account's role (without admin rights).
        if token.starts_with("pk_") {
            let identity = crate::service_accounts::authenticate(&state.pool, token)
                .await
                .ok_or_else(|| {
                    AppError::unauthorized(
                        "API_KEY_INVALID",
                        "Kunci API tidak valid, sudah dicabut, atau kedaluwarsa.",
                    )
                })?;
            let (ctx_type, foundation_id, institution_id) = match identity.scope_type {
                ContextScopeType::Foundation => (
                    Some(ContextScopeType::Foundation),
                    Some(identity.scope_id),
                    None,
                ),
                _ => (
                    Some(ContextScopeType::Institution),
                    None,
                    Some(identity.scope_id),
                ),
            };
            return Ok(Self {
                user_id: identity.account_id,
                ctx_type,
                ctx_id: Some(identity.scope_id),
                foundation_id,
                institution_id,
                role_code: Some(identity.role_code),
                permissions: None,
                is_superadmin: false,
                token_version: 0,
                client_platform: ClientPlatform::from_headers(&parts.headers),
                brand_app_id: None,
                client_ip: None,
                user_agent: None,
            });
        }

        let AccessToken { claims, acting } =
            decode_access_token(&state.config, token).ok_or_else(|| {
                AppError::unauthorized(
                    "INVALID_OR_EXPIRED_TOKEN",
                    "Token akses tidak valid atau sudah kedaluwarsa.",
                )
            })?;
        // `tenant_scope` checks the visit and names the administrator in the audit log; a route
        // that was mounted without it must not accept the token.
        if acting != impersonation::current() {
            return Err(AppError::unauthorized(
                "IMPERSONATION_ENDED",
                "Waktu masuk sebagai pengguna lain sudah berakhir. Anda kembali ke akun sendiri.",
            ));
        }

        // Revocation: inactive accounts and old-version tokens die immediately without
        // waiting for the access TTL. `core_users` has no RLS, so it is safe without context.
        if state.config.revalidate_sessions {
            let account =
                sqlx::query("SELECT is_active, token_version FROM core_users WHERE id = $1")
                    .bind(claims.sub)
                    .fetch_optional(&state.pool)
                    .await?;
            let Some(account) = account else {
                return Err(AppError::unauthorized(
                    "INVALID_OR_EXPIRED_TOKEN",
                    "Token akses tidak valid atau sudah kedaluwarsa.",
                ));
            };
            if !account.get::<bool, _>("is_active") {
                return Err(AppError::forbidden(
                    "ACCOUNT_DISABLED",
                    None,
                    "Akun Anda sedang dinonaktifkan.",
                ));
            }
            if account.get::<i64, _>("token_version") != claims.token_version {
                return Err(AppError::unauthorized(
                    "TOKEN_REVOKED",
                    "Sesi telah dicabut, silakan login ulang.",
                ));
            }
        }

        let client_platform = ClientPlatform::from_headers(&parts.headers);
        let brand_app_id = parts
            .headers
            .get("x-tenant-brand-id")
            .or_else(|| parts.headers.get("x-brand-app-id"))
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        // Client IP for audit (BR-GOV-02, NFR-INT-04). Proxy headers are only trusted
        // when the socket comes from a registered proxy; otherwise the socket address.
        let peer = parts
            .extensions
            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
            .map(|info| info.0);
        let client_ip = client_ip(&state.config, &parts.headers, peer);
        let user_agent = parts
            .headers
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let mut ctx = AuthContext {
            user_id: claims.sub,
            ctx_type: claims.ctx_type,
            ctx_id: claims.ctx_id,
            foundation_id: claims.foundation_id,
            institution_id: claims.institution_id,
            role_code: claims.role_code,
            permissions: claims.permissions,
            is_superadmin: claims.is_superadmin,
            token_version: claims.token_version,
            client_platform,
            brand_app_id,
            client_ip,
            user_agent,
        };

        // The official mobile app may be used freely; white-label apps only for the
        // workspace that owns their brand (BR-MOD-05).
        if ctx.client_platform.is_mobile()
            && let Some(ref req_brand) = ctx.brand_app_id
            && let Ok((scope_type, scope_id)) = ctx.active_module_scope()
        {
            let brand = load_brand_slug(state, scope_type, scope_id).await?;
            if brand.as_deref() != Some(req_brand.as_str()) {
                return Err(AppError::forbidden(
                    "BRAND_TENANT_MISMATCH",
                    Some("BR-MOD-05"),
                    "Aplikasi bermerek ini terkunci untuk ruang kerja pemiliknya.",
                ));
            }
        }

        // A token is only valid on domains owned by its workspace. Unknown
        // hosts (IP, localhost, API domain) do not bind the context.
        if let Some(host) = parts
            .headers
            .get(axum::http::header::HOST)
            .and_then(|v| v.to_str().ok())
            && let Some(binding) = crate::domains::resolve(state, host, parts.uri.path()).await?
            && !binding.permits(ctx.foundation_id, ctx.institution_id, ctx.is_superadmin)
        {
            return Err(AppError::forbidden(
                "HOST_CONTEXT_MISMATCH",
                Some("NFR-SEC-02"),
                "Token ini tidak berlaku pada domain ruang kerja tersebut.",
            ));
        }

        if let Some(view) = parts.extensions.get::<crate::oversight::InstitutionView>() {
            crate::oversight::enter(&mut ctx, *view);
        }

        Ok(ctx)
    }
}

/// Some MFA handlers accept an active session *or* a login challenge, so
/// optional authentication is needed without duplicating the token check.
impl OptionalFromRequestParts<AppState> for AuthContext {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        Ok(
            <Self as FromRequestParts<AppState>>::from_request_parts(parts, state)
                .await
                .ok(),
        )
    }
}

/// Role tokens for sensitive actions (FR-CORE-01). A role code matches when it contains
/// any listed token, so `INSTITUTION_ADMIN` and `FOUNDATION_ADMIN` both satisfy `ADMIN`.
/// Module data is narrowed further for `FOUNDATION_ADMIN` (see `foundation_policy`).
/// Whether the `allowed` list is one of the canonical role groups (compared whole,
/// not as a substring, because every group also contains the `ADMIN` token).
fn same_roles(allowed: &[&str], group: &[&str]) -> bool {
    allowed.len() == group.len() && allowed.iter().all(|token| group.contains(token))
}

/// Custom roles have no name tokens; canonical role groups are translated to equivalent
/// permissions so custom roles with `MANAGE`/finance/HR can still use endpoints that
/// still use `require_roles` instead of `require_permission`.
fn custom_role_matches(auth: &AuthContext, allowed: &[&str]) -> bool {
    let Some(permissions) = auth.permissions.as_deref() else {
        return false;
    };
    let has = |permission: &str| {
        permissions
            .iter()
            .any(|granted| granted.eq_ignore_ascii_case(permission))
    };
    if same_roles(allowed, ADMIN_ROLES) {
        return has("MANAGE");
    }
    if same_roles(allowed, FINANCE_ROLES) {
        return has("FINANCE_READ") || has("FINANCE_WRITE");
    }
    if same_roles(allowed, HR_ROLES) {
        return has("HR_READ") || has("HR_WRITE");
    }
    if same_roles(allowed, ACADEMIC_ROLES) {
        return has("ACADEMIC_READ") || has("ACADEMIC_WRITE");
    }
    false
}

pub const ADMIN_ROLES: &[&str] = &["ADMIN"];
pub const FINANCE_ROLES: &[&str] = &[
    "ADMIN",
    "TREASURER",
    "FINANCE",
    "BENDAHARA",
    "CASHIER",
    "KASIR",
];
pub const HR_ROLES: &[&str] = &["ADMIN", "HR", "SDM", "HEAD", "KEPALA"];
pub const ACADEMIC_ROLES: &[&str] = &["ADMIN", "TEACHER", "GURU", "HEAD", "KEPALA", "STAFF"];

/// Roles that may only use the PPDB/PSB (applicant) channel, not ERP modules.
/// An admin can promote them through the Users menu.
pub const RESTRICTED_ROLES: &[&str] = &["PPDB_APPLICANT"];

pub fn has_restricted_role(auth: &AuthContext) -> bool {
    auth.role_code
        .as_deref()
        .map(str::to_ascii_uppercase)
        .is_some_and(|role| RESTRICTED_ROLES.iter().any(|token| role.contains(token)))
}

/// Who may use a module route. Staff routes reject guardian/student contexts
/// (FR-CORE-01); portal routes only serve the caller's own data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteAudience {
    Staff,
    Portal,
}

impl RouteAudience {
    pub fn admits(self, auth: &AuthContext) -> bool {
        match self {
            Self::Staff => !matches!(
                auth.ctx_type,
                Some(ContextScopeType::Guardian | ContextScopeType::Student)
            ),
            Self::Portal => true,
        }
    }
}

/// Portal contexts (guardian and student) never reach staff-only actions, whatever
/// their role code says.
pub fn require_roles(auth: &AuthContext, allowed: &[&str]) -> Result<(), AppError> {
    // The global admin manages the instance and does not always have a role in the workspace.
    if auth.is_superadmin {
        return Ok(());
    }
    if matches!(
        auth.ctx_type,
        Some(ContextScopeType::Guardian | ContextScopeType::Student)
    ) {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa tidak dapat menjalankan aksi ini.",
        ));
    }
    let role = auth
        .role_code
        .as_deref()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let is_builtin = edutren_shared::roles::ROLE_SPECS
        .iter()
        .any(|spec| spec.code == role)
        || crate::permissions::role_is_static_token(&role);
    // Built-in roles: a token in the role code (e.g. `INSTITUTION_ADMIN` satisfies `ADMIN`).
    if is_builtin && allowed.iter().any(|token| role.contains(token)) {
        return Ok(());
    }
    // Custom roles: the code carries no meaning, so the token's permissions decide.
    if !is_builtin && custom_role_matches(auth, allowed) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "ROLE_NOT_ALLOWED",
        Some("FR-CORE-01"),
        "Peran Anda tidak memiliki izin untuk aksi ini.",
    ))
}

/// Slug of the Play Store app that may open the workspace. A MANAGED institution without
/// its own app is opened by its Foundation's app (BR-MOD-05).
pub async fn load_brand_slug(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Option<String>, AppError> {
    if let Some(cached) = state.brand_slugs.get(&(scope_type, scope_id)).await {
        return Ok(cached);
    }
    // Cross-workspace read (brand lookup before the scope is known): system transaction.
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let slug = crate::branding::store_app_slug(&mut sys_tx, scope_type, scope_id).await?;
    sys_tx.commit().await?;
    state
        .brand_slugs
        .insert((scope_type, scope_id), slug.clone())
        .await;
    Ok(slug)
}

/// Module access check by raw code (dynamic modules from
/// packages have no `ModuleCode` variant). Used by static guards and the dynamic
/// route dispatcher.
pub async fn authorize_module(
    state: &AppState,
    auth: &AuthContext,
    audience: RouteAudience,
    module: &str,
) -> Result<(), AppError> {
    if !audience.admits(auth) {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Konteks wali atau siswa tidak dapat mengakses rute staf.",
        ));
    }

    if has_restricted_role(auth) {
        return Err(AppError::forbidden(
            "MODULE_ACCESS_RESTRICTED",
            Some("FR-CORE-01"),
            "Akun pendaftaran hanya dapat mengakses layanan PPDB/PSB. Minta admin menaikkan peran Anda.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let enabled = state.modules.enabled_ids(scope_type, scope_id).await?;
    if !enabled.contains(module) {
        return Err(AppError::forbidden(
            "MODULE_NOT_ENABLED",
            Some("NFR-SEC-02"),
            format!(
                "Modul '{module}' belum diaktifkan pada ruang kerja ini. Aktifkan melalui menu Apps."
            ),
        ));
    }
    Ok(())
}

/// Middleware helper that protects any module's routes by checking L1 Moka cache (NFR-SEC-02).
pub async fn module_guard(
    State(state): State<AppState>,
    auth: AuthContext,
    audience: RouteAudience,
    module: ModuleCode,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    authorize_module(&state, &auth, audience, module.as_str()).await?;
    let staff = matches!(audience, RouteAudience::Staff);
    let method = req.method().clone();
    // Features split into their own modules (facets) are still served by the parent crate; facet
    // routes also need the facet to be active. The original path is used because the nested router
    // has already stripped the parent prefix from `uri()`.
    let path = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|original| original.0.path().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    if staff {
        crate::foundation_policy::authorize(&auth, module.as_str(), &method, &path)?;
    }
    if let Some(facet) = edutren_shared::facets::facet_for_path(module, &path) {
        authorize_module(&state, &auth, audience, facet.as_str()).await?;
        if staff {
            crate::foundation_policy::authorize(&auth, facet.as_str(), &method, &path)?;
        }
    }
    let mut req = req;
    req.extensions_mut().insert(auth.clone());
    // Every module write endpoint is recorded in `core_audit_logs`.
    Ok(crate::write_audit::audit_write(&state, &auth, module.as_str(), req, next).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth(ctx_type: Option<ContextScopeType>) -> AuthContext {
        AuthContext {
            user_id: Uuid::nil(),
            ctx_type,
            ctx_id: None,
            foundation_id: None,
            institution_id: None,
            role_code: Some("GUARDIAN".to_string()),
            permissions: None,
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        }
    }

    #[test]
    fn staff_audience_rejects_portal_contexts() {
        for ctx_type in [ContextScopeType::Guardian, ContextScopeType::Student] {
            assert!(!RouteAudience::Staff.admits(&auth(Some(ctx_type))));
            assert!(RouteAudience::Portal.admits(&auth(Some(ctx_type))));
        }
    }

    #[test]
    fn staff_audience_admits_institution_contexts() {
        assert!(RouteAudience::Staff.admits(&auth(Some(ContextScopeType::Institution))));
        assert!(RouteAudience::Staff.admits(&auth(None)));
    }

    #[test]
    fn builtin_role_tokens_still_match_by_substring() {
        let mut admin = auth(Some(ContextScopeType::Institution));
        admin.role_code = Some("INSTITUTION_ADMIN".to_string());
        assert!(require_roles(&admin, ADMIN_ROLES).is_ok());

        let mut head = auth(Some(ContextScopeType::Institution));
        head.role_code = Some("KEPALA".to_string());
        assert!(require_roles(&head, HR_ROLES).is_ok());
        assert!(require_roles(&head, FINANCE_ROLES).is_err());
    }

    #[test]
    fn custom_role_guards_follow_permissions_not_name() {
        let mut auditor = auth(Some(ContextScopeType::Institution));
        auditor.role_code = Some("AUDITOR".to_string());
        auditor.permissions = Some(vec!["MANAGE".to_string()]);
        assert!(require_roles(&auditor, ADMIN_ROLES).is_ok());
        assert!(require_roles(&auditor, FINANCE_ROLES).is_err());

        // Names containing ADMIN/FINANCE do not pass automatically: permissions decide.
        let mut fake_admin = auth(Some(ContextScopeType::Institution));
        fake_admin.role_code = Some("FINANCE_ADMIN".to_string());
        fake_admin.permissions = Some(vec!["FINANCE_READ".to_string()]);
        assert!(require_roles(&fake_admin, ADMIN_ROLES).is_err());
        assert!(require_roles(&fake_admin, FINANCE_ROLES).is_ok());
    }
}

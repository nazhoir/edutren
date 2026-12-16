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
    registry::ScopeType,
    state::{AppState, WorkspaceEntitlement},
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
    #[serde(default)]
    pub is_superadmin: bool,
    /// Versi token akun; token dengan versi lama ditolak (T-061).
    #[serde(default)]
    pub token_version: i64,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: Uuid,
    pub ctx_type: Option<ContextScopeType>,
    pub ctx_id: Option<Uuid>,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub role_code: Option<String>,
    /// Admin global instalasi (pemilik instance open-source).
    pub is_superadmin: bool,
    /// Versi token akun saat token diterbitkan; naik saat logout/pemaksaan cabut (T-061).
    pub token_version: i64,
    pub client_platform: ClientPlatform,
    pub brand_app_id: Option<String>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
}

impl AuthContext {
    /// Hanya admin global instalasi (pemilik instance) yang boleh mengubah
    /// penempatan modul, binary server, atau me-restart layanan.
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

    /// Identitas sistem untuk worker outbox (T-030): bukan sesi pengguna, tetapi
    /// memakai ruang kerja sumber event agar RLS dan audit tetap terikat.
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
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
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

/// Menyiapkan konteks tenant (RLS) untuk seluruh request dari klaim JWT.
/// Rute publik tanpa token berjalan tanpa konteks; query yang memang publik
/// memakai `begin_system_tx` agar melewati RLS secara sadar.
pub async fn tenant_scope(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let tenant = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|token| decode_access_claims(&state.config, token))
        .map(|claims| crate::tenant::TenantContext {
            foundation_id: claims.foundation_id,
            institution_id: claims.institution_id,
            bypass: claims.is_superadmin,
        })
        .unwrap_or_default();
    crate::tenant::scope(tenant, next.run(req)).await
}

/// Rute publik tanpa login (verifikasi dokumen, website, OAI) membaca data lintas
/// tenant dengan bypass RLS yang disengaja — sama seperti `begin_system_tx`.
/// Hanya dipasang pada router publik, tidak pernah pada rute ber-guard.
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

/// IP klien untuk audit/tanda tangan (T-063). Header `X-Forwarded-For` hanya
/// dipercaya bila koneksi berasal dari proxy terdaftar; selain itu alamat soket.
pub fn client_ip(
    config: &crate::config::AppConfig,
    headers: &HeaderMap,
    peer: Option<std::net::SocketAddr>,
) -> Option<String> {
    let trusted = peer.is_some_and(|addr| config.trusted_proxies.contains(&addr.ip()));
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

/// Verifikasi token akses. Gateway memakai `JWT_ACCESS_SECRET`; proses modul
/// (sidecar) hanya memegang kunci publik gateway, sehingga tidak perlu rahasia JWT.
fn decode_access_claims(config: &crate::config::AppConfig, token: &str) -> Option<JwtClaims> {
    if let Some(public_hex) = config.module_identity_public_key.as_deref() {
        let der = hex::decode(public_hex).ok()?;
        let key = DecodingKey::from_ed_der(&der);
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.validate_exp = true;
        return decode::<JwtClaims>(token, &key, &validation)
            .ok()
            .map(|decoded| decoded.claims);
    }
    decode::<JwtClaims>(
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

        // T-244: kunci API akun layanan (`pk_...`) diautentikasi lewat hash di
        // database, bukan JWT. Izin mengikuti peran akun (tanpa hak admin).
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
                is_superadmin: false,
                token_version: 0,
                client_platform: ClientPlatform::from_headers(&parts.headers),
                brand_app_id: None,
                client_ip: None,
                user_agent: None,
            });
        }

        let claims = decode_access_claims(&state.config, token).ok_or_else(|| {
            AppError::unauthorized(
                "INVALID_OR_EXPIRED_TOKEN",
                "Token akses tidak valid atau sudah kedaluwarsa.",
            )
        })?;

        // Revokasi (T-061): akun nonaktif dan token versi lama langsung mati tanpa
        // menunggu TTL access. `core_users` tidak ber-RLS sehingga aman tanpa konteks.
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

        // IP klien untuk audit (BR-GOV-02, NFR-INT-04). Header proxy hanya dipercaya
        // bila soket berasal dari proxy terdaftar (T-063); selain itu alamat soket.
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

        let ctx = AuthContext {
            user_id: claims.sub,
            ctx_type: claims.ctx_type,
            ctx_id: claims.ctx_id,
            foundation_id: claims.foundation_id,
            institution_id: claims.institution_id,
            role_code: claims.role_code,
            is_superadmin: claims.is_superadmin,
            token_version: claims.token_version,
            client_platform,
            brand_app_id,
            client_ip,
            user_agent,
        };

        // Enforce paid Mobile App & Custom Branding lock when accessing from Android/iOS (BR-MOD-04, BR-MOD-05)
        if ctx.client_platform.is_mobile()
            && let Ok((scope_type, scope_id)) = ctx.active_module_scope()
        {
            let ent = load_entitlement(state, scope_type, scope_id).await?;
            if !ent.mobile_app_enabled {
                return Err(AppError::forbidden(
                    "MOBILE_SUBSCRIPTION_REQUIRED",
                    Some("BR-MOD-04"),
                    "Organisasi ini belum mengaktifkan langganan Mobile App. Silakan gunakan Desktop Web Browser (Gratis).",
                ));
            }
            if let Some(ref req_brand) = ctx.brand_app_id {
                let matched = ent.brand_slug.as_deref() == Some(req_brand.as_str());
                if !matched {
                    return Err(AppError::forbidden(
                        "BRAND_TENANT_MISMATCH",
                        Some("BR-MOD-05"),
                        "Aplikasi Custom Branding ini terkunci untuk institusi pemiliknya.",
                    ));
                }
            }
        }

        // T-231: token hanya sah pada domain milik ruang kerjanya. Host tak
        // dikenal (IP, localhost, domain API) tidak mengikat konteks.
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

        Ok(ctx)
    }
}

/// T-246: sebagian handler MFA menerima sesi aktif *atau* tantangan login, jadi
/// autentikasi opsional diperlukan tanpa menggandakan pemeriksaan token.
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

/// Peran yang hanya boleh memakai kanal PPDB/PSB (pendaftar), bukan modul ERP.
/// Admin dapat menaikkan perannya lewat menu Pengguna.
pub const RESTRICTED_ROLES: &[&str] = &["PPDB_APPLICANT"];

pub fn has_restricted_role(auth: &AuthContext) -> bool {
    auth.role_code
        .as_deref()
        .map(str::to_ascii_uppercase)
        .is_some_and(|role| RESTRICTED_ROLES.iter().any(|token| role.contains(token)))
}

/// Siapa yang boleh memakai satu rute modul. Rute staf menolak konteks wali/siswa
/// (FR-CORE-01, T-011), rute portal hanya melayani data milik sendiri.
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
    // Admin global mengelola instance dan tidak selalu punya peran di ruang kerja.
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
    if allowed.iter().any(|token| role.contains(token)) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "ROLE_NOT_ALLOWED",
        Some("FR-CORE-01"),
        "Peran Anda tidak memiliki izin untuk aksi ini.",
    ))
}

async fn fetch_entitlement_row(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Option<WorkspaceEntitlement>, AppError> {
    let row = sqlx::query(
        r#"
        SELECT e.mobile_app_enabled, e.custom_branding_enabled, e.plan_type,
               e.max_paid_modules, e.valid_until, b.brand_slug
        FROM core_workspace_entitlements e
        LEFT JOIN core_mobile_brand_configs b
            ON b.scope_type = e.scope_type AND b.scope_id = e.scope_id
        WHERE e.scope_type = $1 AND e.scope_id = $2
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;

    Ok(row.map(|r| {
        let valid_until: Option<chrono::DateTime<chrono::Utc>> = r.get("valid_until");
        let plan_type: String = r.get("plan_type");
        let expired = valid_until.is_some_and(|until| until < chrono::Utc::now())
            && !matches!(plan_type.as_str(), "ONE_APP_FREE" | "SELF_HOSTED_CE");
        if expired {
            // An expired paid plan falls back to the free tier (BR-MOD-03).
            return WorkspaceEntitlement {
                mobile_app_enabled: false,
                custom_branding_enabled: false,
                plan_type: "ONE_APP_FREE".to_string(),
                max_paid_modules: 1,
                brand_slug: r.get("brand_slug"),
            };
        }
        WorkspaceEntitlement {
            mobile_app_enabled: r.get("mobile_app_enabled"),
            custom_branding_enabled: r.get("custom_branding_enabled"),
            plan_type,
            max_paid_modules: r.get("max_paid_modules"),
            brand_slug: r.get("brand_slug"),
        }
    }))
}

pub async fn load_entitlement(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<WorkspaceEntitlement, AppError> {
    if let Some(cached) = state.entitlements.get(&(scope_type, scope_id)).await {
        return Ok(cached);
    }

    let own = fetch_entitlement_row(state, scope_type, scope_id).await?;

    // A MANAGED unit inherits the Yayasan subscription and white-label brand, so the
    // brand lock never rejects the unit's own parent app (BR-MOD-05, TC-MOD-04).
    let parent = if scope_type == ScopeType::Institution {
        let foundation_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT foundation_id FROM core_institutions WHERE id = $1 AND governance_mode = 'MANAGED'",
        )
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .flatten();
        match foundation_id {
            Some(fid) => fetch_entitlement_row(state, ScopeType::Foundation, fid).await?,
            None => None,
        }
    } else {
        None
    };

    let ent = match (own, parent) {
        (Some(mut own), Some(parent)) => {
            if own.brand_slug.is_none() {
                own.brand_slug = parent.brand_slug;
            }
            own
        }
        (Some(own), None) => own,
        (None, Some(parent)) => parent,
        (None, None) => WorkspaceEntitlement {
            mobile_app_enabled: false,
            custom_branding_enabled: false,
            plan_type: "ONE_APP_FREE".to_string(),
            max_paid_modules: 1,
            brand_slug: None,
        },
    };

    state
        .entitlements
        .insert((scope_type, scope_id), ent.clone())
        .await;
    Ok(ent)
}

/// Pemeriksaan akses modul berdasarkan kode mentah (T-217: modul dinamis dari
/// paket tidak punya varian `ModuleCode`). Dipakai guard statis dan dispatcher
/// rute dinamis.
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
    let mut req = req;
    req.extensions_mut().insert(auth.clone());
    // T-070: setiap endpoint tulis modul tercatat di `core_audit_logs`.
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
}

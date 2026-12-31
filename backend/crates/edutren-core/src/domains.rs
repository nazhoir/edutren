//! Application domains: per-target binding, Host resolver, and
//! custom domain + registered TLS verification.
use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, ModuleCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{middleware::AuthContext, registry::ScopeType, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleDomainDto {
    pub module_code: ModuleCode,
    pub subdomain: String,
    pub hostname: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GroupDomainDto {
    pub group_code: String,
    pub subdomain: String,
    pub hostname: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DomainSettingsDto {
    pub configured: bool,
    /// `SINGLE` (one domain for all modules) or `SUBDOMAIN`.
    pub mode: String,
    /// Main domain (`SINGLE` mode) or base domain (`SUBDOMAIN` mode).
    pub hostname: String,
    pub modules: Vec<ModuleDomainDto>,
    #[serde(default)]
    pub groups: Vec<GroupDomainDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ModuleDomainEntry {
    pub module_code: String,
    /// Subdomain label without dots, e.g. `akademik`.
    pub subdomain: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GroupDomainEntry {
    pub group_code: String,
    /// Subdomain label without dots, e.g. `akademik`.
    pub subdomain: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateDomainRequest {
    /// `SINGLE` or `SUBDOMAIN`.
    pub mode: String,
    /// Application domain (SINGLE) or base domain (SUBDOMAIN), without a scheme.
    pub domain: String,
    #[serde(default)]
    pub modules: Vec<ModuleDomainEntry>,
    #[serde(default)]
    pub groups: Vec<GroupDomainEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BindingDto {
    pub id: Uuid,
    pub target_type: String,
    pub target_code: Option<String>,
    pub hostname: String,
    pub path_prefix: String,
    pub kind: String,
    pub is_primary: bool,
    pub verification_status: String,
    pub verification_token: Option<String>,
    pub tls_status: String,
}

impl From<BindingRow> for BindingDto {
    fn from(row: BindingRow) -> Self {
        Self {
            id: row.id,
            target_type: row.target_type,
            target_code: row.target_code,
            hostname: row.hostname,
            path_prefix: row.path_prefix,
            kind: row.kind,
            is_primary: row.is_primary,
            verification_status: row.verification_status,
            verification_token: row.verification_token,
            tls_status: row.tls_status,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct BindingRow {
    id: Uuid,
    target_type: String,
    target_code: Option<String>,
    hostname: String,
    path_prefix: String,
    kind: String,
    is_primary: bool,
    verification_status: String,
    verification_token: Option<String>,
    tls_status: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateBindingRequest {
    /// `WORKSPACE`, `GROUP`, or `MODULE`.
    pub target_type: String,
    pub target_code: Option<String>,
    /// The institution's custom hostname, e.g. `erp.sekolahku.com`.
    pub hostname: String,
    #[serde(default = "root_path")]
    pub path_prefix: String,
}

fn root_path() -> String {
    "/".to_string()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DomainAskQuery {
    pub domain: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DomainAskDto {
    pub allowed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TlsReportRequest {
    /// Hostname whose certificate was just issued/failed to be issued.
    pub domain: String,
    /// `ACTIVE` (certificate issued) or `FAILED`.
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TlsReportDto {
    pub domain: String,
    pub tls_status: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CookieDomainQuery {
    pub host: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CookieDomainDto {
    /// For example `.sekolah.sch.id`; null means a host-only cookie.
    pub cookie_domain: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct HostContextQuery {
    pub host: String,
    /// Page path for a shared domain (`/keuangan/...`); empty = `/`.
    #[serde(default)]
    pub path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HostContextDto {
    /// `WORKSPACE`, `GROUP`, or `MODULE`; null when the Host is not bound to a domain.
    pub target_type: Option<String>,
    pub target_code: Option<String>,
    pub path_prefix: Option<String>,
    /// Modules shown in this domain's menu; empty = no restriction.
    pub modules: Vec<String>,
    /// Name, color, and images of the workspace; also set on an unbound Host when the
    /// installation has a single organization.
    pub brand: Option<crate::branding::WorkspaceBrand>,
    /// Name of the workspace that owns the Host, for the public page header.
    #[serde(default)]
    pub workspace_name: Option<String>,
    /// Active modules that have a public page (`website`, `students`, `repository`,
    /// `journal`, `sign`); the public site menu only shows the ones listed here.
    #[serde(default)]
    pub public_modules: Vec<String>,
    /// Target institution for self-service PPDB/PMB registration: only set when the Host belongs to an
    /// institution and the `students` module is active.
    #[serde(default)]
    pub admission_institution_id: Option<Uuid>,
    /// Someone takes applications at this address, so the "Pendaftaran" page exists.
    #[serde(default)]
    pub admission_available: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/domains",
            get(get_domain_settings).put(update_domain_settings),
        )
        .route("/domains/bindings", get(list_bindings).post(create_binding))
        .route("/domains/bindings/{id}/verify", post(verify_binding))
        .nest("/internal", internal_router())
}

/// Internal reverse proxy endpoint (on-demand TLS): only verified hostnames
/// get a 200.
pub fn internal_router() -> Router<AppState> {
    Router::new()
        .route("/domain-ask", get(domain_ask))
        .route("/domain-tls", post(report_tls_status))
}

/// Called by the login page (without a session) to learn the session cookie scope
/// when a module is opened from its own subdomain.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/domain-cookie", get(public_cookie_domain))
        .route("/host-context", get(host_context))
}

/// One verified `core_domain_bindings` row, used by the Host resolver
/// and the token check.
#[derive(Debug, Clone, Serialize)]
pub struct HostBinding {
    pub scope_type: String,
    pub scope_id: Uuid,
    pub target_type: String,
    pub target_code: Option<String>,
    pub hostname: String,
    pub path_prefix: String,
    /// Parent foundation when the binding is institution-scoped.
    pub parent_foundation: Option<Uuid>,
}

/// A token is only valid in the workspace that owns the Host binding. The parent
/// foundation context may open its institutions' domains; other institutions are rejected.
impl HostBinding {
    pub fn permits(
        &self,
        foundation_id: Option<Uuid>,
        institution_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> bool {
        if is_superadmin {
            return true;
        }
        match scope_type_from(&self.scope_type) {
            Some(ScopeType::Foundation) => foundation_id == Some(self.scope_id),
            Some(ScopeType::Institution) => {
                institution_id == Some(self.scope_id)
                    || (institution_id.is_none()
                        && foundation_id.is_some()
                        && foundation_id == self.parent_foundation)
            }
            None => false,
        }
    }
}

pub fn scope_type_from(value: &str) -> Option<ScopeType> {
    match value {
        "FOUNDATION" => Some(ScopeType::Foundation),
        "INSTITUTION" => Some(ScopeType::Institution),
        _ => None,
    }
}

/// Row from the binding + parent foundation join (`lookup` resolver).
type BindingLookup = (
    String,
    Uuid,
    String,
    Option<String>,
    String,
    String,
    Option<Uuid>,
);

/// Host tanpa port/titik akhir, huruf kecil.
pub(crate) fn normalize_host(input: &str) -> String {
    input
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Find the target for `Host` + path. The longest path wins, then the
/// most specific target (MODULE > GROUP > WORKSPACE). Only VERIFIED bindings
/// are served. The query bypasses RLS because it is used precisely to reject tokens
/// of other workspaces (it must see other tenants' bindings).
pub async fn lookup(
    pool: &PgPool,
    host: &str,
    path: &str,
) -> Result<Option<HostBinding>, AppError> {
    let host = normalize_host(host);
    if host.is_empty() || host.len() > 253 {
        return Ok(None);
    }
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row: Option<BindingLookup> = sqlx::query_as(
        "SELECT b.scope_type, b.scope_id, b.target_type, b.target_code, b.hostname,
                    b.path_prefix, i.foundation_id
             FROM core_domain_bindings b
             LEFT JOIN core_institutions i
                    ON b.scope_type = 'INSTITUTION' AND i.id = b.scope_id
             WHERE b.hostname = $1 AND b.verification_status = 'VERIFIED'
               AND (b.path_prefix = '/' OR $2 = b.path_prefix OR $2 LIKE b.path_prefix || '/%')
             ORDER BY length(b.path_prefix) DESC,
                      CASE b.target_type WHEN 'MODULE' THEN 3 WHEN 'GROUP' THEN 2 ELSE 1 END DESC,
                      b.path_prefix
             LIMIT 1",
    )
    .bind(&host)
    .bind(path)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.map(
        |(scope_type, scope_id, target_type, target_code, hostname, path_prefix, parent)| {
            HostBinding {
                scope_type,
                scope_id,
                target_type,
                target_code,
                hostname,
                path_prefix,
                parent_foundation: parent,
            }
        },
    ))
}

/// Cached version for the middleware; the 5-second TTL limits how late
/// binding changes in other instances are seen.
pub async fn resolve(
    state: &AppState,
    host: &str,
    path: &str,
) -> Result<Option<HostBinding>, AppError> {
    let key = (normalize_host(host), path.to_string());
    if let Some(hit) = state.host_bindings.get(&key).await {
        return Ok(hit);
    }
    let found = lookup(&state.pool, &key.0, &key.1).await?;
    state.host_bindings.insert(key, found.clone()).await;
    Ok(found)
}

fn invalidate_host_cache(state: &AppState) {
    state.host_bindings.invalidate_all();
}

async fn record_binding_change(
    state: &AppState,
    auth: &AuthContext,
    action: &str,
    entity_id: Uuid,
    after: serde_json::Value,
) -> Result<(), AppError> {
    let mut conn = state.pool.acquire().await?;
    AuditRecorder::record(
        &mut conn,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_domain_bindings",
            entity_id,
            action,
            before_state: None,
            after_state: Some(after),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

#[utoipa::path(
    get,
    path = "/api/v1/public/domain-cookie",
    tag = "Domains",
    params(("host" = String, Query, description = "Hostname halaman yang sedang dibuka")),
    responses((status = 200, body = ApiResponse<CookieDomainDto>))
)]
pub async fn public_cookie_domain(
    State(state): State<AppState>,
    Query(query): Query<CookieDomainQuery>,
) -> Result<Json<ApiResponse<CookieDomainDto>>, AppError> {
    let host = normalize_host(&query.host);
    let none = ApiResponse::new(CookieDomainDto {
        cookie_domain: None,
    });
    if host.is_empty() || host.len() > 253 {
        return Ok(Json(none));
    }
    let Some(binding) = lookup(&state.pool, &host, "/").await? else {
        return Ok(Json(none));
    };

    // Subdomain mode = a module/group binding exists; without one a host-only cookie is enough.
    let main: Option<String> = sqlx::query_scalar(
        "SELECT hostname FROM core_domain_bindings
         WHERE scope_type = $1 AND scope_id = $2 AND target_type = 'WORKSPACE'
         ORDER BY is_primary DESC LIMIT 1",
    )
    .bind(&binding.scope_type)
    .bind(binding.scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let has_modules: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM core_domain_bindings
             WHERE scope_type = $1 AND scope_id = $2 AND target_type IN ('MODULE', 'GROUP')
         )",
    )
    .bind(&binding.scope_type)
    .bind(binding.scope_id)
    .fetch_one(&state.pool)
    .await?;

    let cookie_domain = main.and_then(|base| {
        let belongs = host == base || host.ends_with(&format!(".{base}"));
        (has_modules && belongs).then(|| format!(".{base}"))
    });
    Ok(Json(ApiResponse::new(CookieDomainDto { cookie_domain })))
}

/// Modules shown in the menu for one Host binding — a single module,
/// members of a module group, or (for a workspace domain) no limit.
pub async fn host_modules(pool: &PgPool, binding: &HostBinding) -> Result<Vec<String>, AppError> {
    Ok(
        match (binding.target_type.as_str(), binding.target_code.as_deref()) {
            ("MODULE", Some(code)) => vec![code.to_string()],
            ("GROUP", Some(code)) => {
                sqlx::query_scalar(
                    "SELECT module_id FROM core_module_group_members
                 WHERE group_code = $1 ORDER BY sort, module_id",
                )
                .bind(code)
                .fetch_all(pool)
                .await?
            }
            _ => Vec::new(),
        },
    )
}

/// Host context for the web shell — module limits on module/group
/// domains, and workspace branding. Display hints only; authorization still
/// comes from the token and the `HOST_CONTEXT_MISMATCH` middleware.
#[utoipa::path(
    get,
    path = "/api/v1/public/host-context",
    tag = "Domains",
    params(
        ("host" = String, Query, description = "Hostname halaman yang sedang dibuka"),
        ("path" = Option<String>, Query, description = "Path halaman untuk domain bersama")
    ),
    responses((status = 200, body = ApiResponse<HostContextDto>))
)]
pub async fn host_context(
    State(state): State<AppState>,
    Query(query): Query<HostContextQuery>,
) -> Result<Json<ApiResponse<HostContextDto>>, AppError> {
    let host = normalize_host(&query.host);
    let path = if query.path.starts_with('/') {
        query.path.clone()
    } else {
        "/".to_string()
    };
    let mut unresolvable = ApiResponse::new(HostContextDto {
        target_type: None,
        target_code: None,
        path_prefix: None,
        modules: Vec::new(),
        brand: None,
        workspace_name: None,
        public_modules: Vec::new(),
        admission_institution_id: None,
        admission_available: false,
    });
    if host.is_empty() || host.len() > 253 {
        return Ok(Json(unresolvable));
    }
    let Some(binding) = resolve(&state, &host, &path).await? else {
        let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
        unresolvable.data.brand = crate::branding::sole_workspace_brand(&mut sys_tx).await?;
        let sole = crate::branding::sole_workspace(&mut sys_tx).await?;
        sys_tx.commit().await?;
        unresolvable.data.admission_available =
            !crate::public_site::admission_institutions(&state, &host)
                .await?
                .is_empty();
        // A school without its own domain still takes applications at the installation's address.
        if let Some((scope_type @ ScopeType::Institution, scope_id)) = sole {
            let tenant = crate::public_site::PublicTenant {
                scope_type,
                scope_id,
            };
            let modules = crate::public_site::public_modules(&state, tenant).await?;
            unresolvable.data.admission_institution_id = modules
                .iter()
                .any(|code| code == "students")
                .then_some(scope_id);
        }
        return Ok(Json(unresolvable));
    };
    let modules = host_modules(&state.pool, &binding).await?;
    // The host context runs without a token: reading the brand uses a system transaction (F1.04).
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let brand = match crate::public_site::scope_type_of(&binding.scope_type) {
        Some(scope_type) => {
            crate::branding::workspace_brand(&mut sys_tx, scope_type, binding.scope_id, None)
                .await?
        }
        None => None,
    };
    sys_tx.commit().await?;
    let tenant = crate::public_site::scope_type_of(&binding.scope_type).map(|scope_type| {
        crate::public_site::PublicTenant {
            scope_type,
            scope_id: binding.scope_id,
        }
    });
    let (workspace_name, public_modules) = match tenant {
        Some(tenant) => (
            workspace_name(&state.pool, tenant).await?,
            crate::public_site::public_modules(&state, tenant).await?,
        ),
        None => (None, Vec::new()),
    };
    let admission_institution_id = tenant
        .filter(|tenant| tenant.scope_type == ScopeType::Institution)
        .filter(|_| public_modules.iter().any(|code| code == "students"))
        .map(|tenant| tenant.scope_id);
    let admission_available = !crate::public_site::admission_institutions(&state, &host)
        .await?
        .is_empty();
    Ok(Json(ApiResponse::new(HostContextDto {
        target_type: Some(binding.target_type),
        target_code: binding.target_code,
        path_prefix: Some(binding.path_prefix),
        modules,
        brand,
        workspace_name,
        public_modules,
        admission_institution_id,
        admission_available,
    })))
}

async fn workspace_name(
    pool: &PgPool,
    tenant: crate::public_site::PublicTenant,
) -> Result<Option<String>, AppError> {
    let sql = match tenant.scope_type {
        ScopeType::Foundation => "SELECT name FROM core_foundations WHERE id = $1",
        ScopeType::Institution => "SELECT name FROM core_institutions WHERE id = $1",
    };
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let name: Option<String> = sqlx::query_scalar(sql)
        .bind(tenant.scope_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(name)
}

#[utoipa::path(
    get,
    path = "/api/v1/domains",
    tag = "Domains",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<DomainSettingsDto>))
)]
pub async fn get_domain_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<DomainSettingsDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(Json(ApiResponse::new(
        load_settings(&state, scope_type, scope_id).await?,
    )))
}

async fn load_settings(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<DomainSettingsDto, AppError> {
    let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT target_type, target_code, hostname FROM core_domain_bindings
         WHERE scope_type = $1 AND scope_id = $2 AND kind = 'PLATFORM_SUBDOMAIN'
         ORDER BY target_type, target_code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;

    let main = rows
        .iter()
        .find(|(target, _, _)| target == "WORKSPACE")
        .map(|(_, _, host)| host.clone());
    let modules: Vec<ModuleDomainDto> = rows
        .iter()
        .filter(|(target, _, _)| target == "MODULE")
        .filter_map(|(_, code, hostname)| {
            Some(ModuleDomainDto {
                module_code: ModuleCode::parse(code.as_deref()?)?,
                subdomain: hostname.split('.').next().unwrap_or_default().to_string(),
                hostname: hostname.clone(),
            })
        })
        .collect();
    let groups: Vec<GroupDomainDto> = rows
        .iter()
        .filter(|(target, _, _)| target == "GROUP")
        .filter_map(|(_, code, hostname)| {
            Some(GroupDomainDto {
                group_code: code.clone()?,
                subdomain: hostname.split('.').next().unwrap_or_default().to_string(),
                hostname: hostname.clone(),
            })
        })
        .collect();

    let mode = if modules.is_empty() && groups.is_empty() {
        "SINGLE"
    } else {
        "SUBDOMAIN"
    };
    Ok(DomainSettingsDto {
        configured: main.is_some(),
        mode: mode.to_string(),
        hostname: main.unwrap_or_default(),
        modules,
        groups,
    })
}

#[utoipa::path(
    put,
    path = "/api/v1/domains",
    tag = "Domains",
    security(("bearer_auth" = [])),
    request_body = UpdateDomainRequest,
    responses((status = 200, body = ApiResponse<DomainSettingsDto>))
)]
pub async fn update_domain_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<UpdateDomainRequest>,
) -> Result<Json<ApiResponse<DomainSettingsDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;

    let mode = payload.mode.trim().to_ascii_uppercase();
    if mode != "SINGLE" && mode != "SUBDOMAIN" {
        return Err(AppError::bad_request(
            "DOMAIN_MODE_INVALID",
            "Mode domain harus SINGLE atau SUBDOMAIN.",
        ));
    }
    let base = normalize_domain(&payload.domain)?;

    let mut modules: HashMap<ModuleCode, String> = HashMap::new();
    let mut groups: HashMap<String, String> = HashMap::new();
    if mode == "SUBDOMAIN" {
        for entry in &payload.modules {
            let code = ModuleCode::parse(entry.module_code.trim()).ok_or_else(|| {
                AppError::bad_request(
                    "MODULE_NOT_FOUND",
                    format!("Modul '{}' tidak dikenali.", entry.module_code),
                )
            })?;
            let label = normalize_label(&entry.subdomain)?;
            if modules.insert(code, label).is_some() {
                return Err(AppError::bad_request(
                    "DOMAIN_DUPLICATE_MODULE",
                    format!("Modul {} didaftarkan lebih dari sekali.", entry.module_code),
                ));
            }
        }
        for entry in &payload.groups {
            let code = entry.group_code.trim().to_string();
            let label = normalize_label(&entry.subdomain)?;
            if groups.insert(code.clone(), label).is_some() {
                return Err(AppError::bad_request(
                    "DOMAIN_DUPLICATE_GROUP",
                    format!("Grup {code} didaftarkan lebih dari sekali."),
                ));
            }
        }
        let codes: Vec<String> = groups.keys().cloned().collect();
        let known: Vec<String> =
            sqlx::query_scalar("SELECT code FROM core_module_groups WHERE code = ANY($1)")
                .bind(&codes)
                .fetch_all(&state.pool)
                .await?;
        for code in &codes {
            if !known.contains(code) {
                return Err(AppError::bad_request(
                    "MODULE_GROUP_NOT_FOUND",
                    format!("Grup modul '{code}' tidak ada."),
                ));
            }
        }
    }

    // SINGLE mode uses the full domain; SUBDOMAIN uses the base domain + label.
    let mut hosts: Vec<(String, Option<String>, String)> =
        vec![("WORKSPACE".to_string(), None, base.clone())];
    let mut seen = HashMap::from([(base.clone(), "domain utama".to_string())]);
    let mut module_labels: Vec<(ModuleCode, String)> = modules.into_iter().collect();
    module_labels.sort_by_key(|(code, _)| code.as_str());
    for (code, label) in module_labels {
        let hostname = format!("{label}.{base}");
        if let Some(previous) = seen.insert(hostname.clone(), code.as_str().to_string()) {
            return Err(AppError::bad_request(
                "DOMAIN_DUPLICATE_HOST",
                format!("Hostname {hostname} dipakai oleh {previous}."),
            ));
        }
        hosts.push((
            "MODULE".to_string(),
            Some(code.as_str().to_string()),
            hostname,
        ));
    }
    let mut group_labels: Vec<(String, String)> = groups.into_iter().collect();
    group_labels.sort_by(|a, b| a.0.cmp(&b.0));
    for (code, label) in group_labels {
        let hostname = format!("{label}.{base}");
        if let Some(previous) = seen.insert(hostname.clone(), format!("grup {code}")) {
            return Err(AppError::bad_request(
                "DOMAIN_DUPLICATE_HOST",
                format!("Hostname {hostname} dipakai oleh {previous}."),
            ));
        }
        hosts.push(("GROUP".to_string(), Some(code), hostname));
    }

    let hostnames: Vec<String> = hosts.iter().map(|(_, _, host)| host.clone()).collect();
    // Conflicts with other workspaces are only visible through a system transaction (RLS).
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let conflict: Option<String> = sqlx::query_scalar(
        "SELECT hostname FROM core_domain_bindings \
         WHERE hostname = ANY($1) AND NOT (scope_type = $2 AND scope_id = $3) LIMIT 1",
    )
    .bind(&hostnames)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *sys_tx)
    .await?;
    sys_tx.commit().await?;
    if let Some(hostname) = conflict {
        return Err(AppError::conflict(
            "DOMAIN_ALREADY_USED",
            None,
            format!("Domain {hostname} sudah dipakai ruang kerja lain."),
        ));
    }

    let mut tx = state.pool.begin().await?;
    // Custom bindings are not deleted when the subdomain pattern changes.
    sqlx::query(
        "DELETE FROM core_domain_bindings
         WHERE scope_type = $1 AND scope_id = $2 AND kind = 'PLATFORM_SUBDOMAIN'",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    for (target_type, target_code, hostname) in &hosts {
        sqlx::query(
            "INSERT INTO core_domain_bindings
             (id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
              kind, is_primary, verification_status, tls_status)
             VALUES ($1, $2, $3, $4, $5, $6, '/', 'PLATFORM_SUBDOMAIN', TRUE, 'VERIFIED', 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(target_type)
        .bind(target_code)
        .bind(hostname)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    invalidate_host_cache(&state);

    record_binding_change(
        &state,
        &auth,
        "DOMAIN_SETTINGS_UPDATED",
        scope_id,
        serde_json::json!({ "mode": mode, "hostname": base, "hosts": hostnames }),
    )
    .await?;
    Ok(Json(ApiResponse::new(
        load_settings(&state, scope_type, scope_id).await?,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/domains/bindings",
    tag = "Domains",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<BindingDto>>))
)]
pub async fn list_bindings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<BindingDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows: Vec<BindingRow> = sqlx::query_as(
        "SELECT id, target_type, target_code, hostname, path_prefix, kind, is_primary,
                verification_status, verification_token, tls_status
         FROM core_domain_bindings
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY target_type, target_code, hostname",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter().map(BindingDto::from).collect(),
    )))
}

/// Add a custom hostname for one target. Custom bindings start as
/// `PENDING` and are only served after DNS verification.
#[utoipa::path(
    post,
    path = "/api/v1/domains/bindings",
    tag = "Domains",
    security(("bearer_auth" = [])),
    request_body = CreateBindingRequest,
    responses((status = 200, body = ApiResponse<BindingDto>))
)]
pub async fn create_binding(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<CreateBindingRequest>,
) -> Result<Json<ApiResponse<BindingDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let target_type = payload.target_type.trim().to_ascii_uppercase();
    let target_code = payload
        .target_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(str::to_string);

    match target_type.as_str() {
        "WORKSPACE" if target_code.is_some() => {
            return Err(AppError::bad_request(
                "DOMAIN_TARGET_INVALID",
                "Target WORKSPACE tidak memakai target_code.",
            ));
        }
        "MODULE" => {
            let code = target_code.as_deref().ok_or_else(|| {
                AppError::bad_request("DOMAIN_TARGET_INVALID", "Target MODULE wajib target_code.")
            })?;
            if !crate::module_catalog::builtin()
                .iter()
                .any(|module| module.id == code)
            {
                return Err(AppError::bad_request(
                    "MODULE_NOT_FOUND",
                    format!("Modul '{code}' tidak dikenali."),
                ));
            }
        }
        "GROUP" => {
            let code = target_code.as_deref().ok_or_else(|| {
                AppError::bad_request("DOMAIN_TARGET_INVALID", "Target GROUP wajib target_code.")
            })?;
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM core_module_groups WHERE code = $1)",
            )
            .bind(code)
            .fetch_one(&state.pool)
            .await?;
            if !exists {
                return Err(AppError::bad_request(
                    "MODULE_GROUP_NOT_FOUND",
                    format!("Grup modul '{code}' tidak ada."),
                ));
            }
        }
        "WORKSPACE" => {}
        _ => {
            return Err(AppError::bad_request(
                "DOMAIN_TARGET_INVALID",
                "target_type harus WORKSPACE, GROUP, atau MODULE.",
            ));
        }
    }

    let hostname = normalize_domain(&payload.hostname)?;
    let path_prefix = normalize_path(&payload.path_prefix)?;
    // Hostnames are unique across the installation: the cross-workspace check uses a system
    // transaction (under RLS a tenant context only sees its own bindings).
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_domain_bindings
                       WHERE hostname = $1 AND path_prefix = $2)",
    )
    .bind(&hostname)
    .bind(&path_prefix)
    .fetch_one(&mut *sys_tx)
    .await?;
    sys_tx.commit().await?;
    if taken {
        return Err(AppError::conflict(
            "DOMAIN_ALREADY_USED",
            None,
            format!("Hostname {hostname}{path_prefix} sudah terdaftar."),
        ));
    }
    let is_primary: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM core_domain_bindings
                           WHERE scope_type = $1 AND scope_id = $2 AND target_type = $3
                             AND target_code IS NOT DISTINCT FROM $4 AND is_primary)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&target_type)
    .bind(&target_code)
    .fetch_one(&state.pool)
    .await?;

    let id = Uuid::now_v7();
    let token = format!("edutren-verify-{}", Uuid::new_v4().simple());
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_domain_bindings
         (id, scope_type, scope_id, target_type, target_code, hostname, path_prefix,
          kind, is_primary, verification_status, verification_token, tls_status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'CUSTOM', $8, 'PENDING', $9, 'PENDING')",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&target_type)
    .bind(&target_code)
    .bind(&hostname)
    .bind(&path_prefix)
    .bind(is_primary)
    .bind(&token)
    .execute(&mut *tx)
    .await?;
    // A new domain becomes an OIDC client right away in the same transaction.
    crate::oidc_clients::ensure_client_for_binding(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        &target_type,
        target_code.as_deref(),
        &hostname,
    )
    .await?;
    tx.commit().await?;
    invalidate_host_cache(&state);
    record_binding_change(
        &state,
        &auth,
        "DOMAIN_BINDING_CREATED",
        id,
        serde_json::json!({
            "target_type": target_type,
            "target_code": target_code,
            "hostname": hostname,
            "path_prefix": path_prefix,
        }),
    )
    .await?;

    let row: BindingRow = sqlx::query_as(
        "SELECT id, target_type, target_code, hostname, path_prefix, kind, is_primary,
                verification_status, verification_token, tls_status
         FROM core_domain_bindings WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(BindingDto::from(row))))
}

/// Check DNS, then mark VERIFIED/FAILED. Only VERIFIED hostnames are
/// served by the resolver and `domain-ask`.
#[utoipa::path(
    post,
    path = "/api/v1/domains/bindings/{id}/verify",
    tag = "Domains",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<BindingDto>))
)]
pub async fn verify_binding(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<BindingDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row: Option<BindingRow> = sqlx::query_as(
        "SELECT id, target_type, target_code, hostname, path_prefix, kind, is_primary,
                verification_status, verification_token, tls_status
         FROM core_domain_bindings
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(row) = row else {
        return Err(AppError::not_found(
            "DOMAIN_BINDING_NOT_FOUND",
            "Binding domain tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if row.verification_status == "VERIFIED" {
        return Ok(Json(ApiResponse::new(BindingDto::from(row))));
    }

    let token = row
        .verification_token
        .clone()
        .unwrap_or_else(|| format!("edutren-verify-{}", Uuid::new_v4().simple()));
    let verified = dns_verified(&row.hostname, &token).await;
    let (status, tls) = if verified {
        ("VERIFIED", "PENDING")
    } else {
        ("FAILED", "FAILED")
    };
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE core_domain_bindings
         SET verification_status = $2, verification_token = $3, tls_status = $4, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(&token)
    .bind(tls)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    invalidate_host_cache(&state);
    record_binding_change(
        &state,
        &auth,
        "DOMAIN_BINDING_VERIFIED",
        id,
        serde_json::json!({
            "hostname": row.hostname,
            "verification_status": status,
            "tls_status": tls,
        }),
    )
    .await?;

    Ok(Json(ApiResponse::new(BindingDto {
        verification_status: status.to_string(),
        verification_token: Some(token),
        tls_status: tls.to_string(),
        ..BindingDto::from(row)
    })))
}

/// The reverse proxy (Caddy `on_demand_tls.ask`) may only issue
/// certificates for registered and verified hostnames.
#[utoipa::path(
    get,
    path = "/api/v1/internal/domain-ask",
    tag = "Domains",
    params(("domain" = String, Query, description = "Hostname yang diminta proxy")),
    responses((status = 200, body = ApiResponse<DomainAskDto>))
)]
pub async fn domain_ask(
    State(state): State<AppState>,
    Query(query): Query<DomainAskQuery>,
) -> Result<Json<ApiResponse<DomainAskDto>>, AppError> {
    let allowed = tls_allowed(&state.pool, &query.domain).await?;
    if !allowed {
        return Err(AppError::not_found(
            "DOMAIN_NOT_VERIFIED",
            "Hostname belum terdaftar atau belum terverifikasi.",
        ));
    }
    Ok(Json(ApiResponse::new(DomainAskDto { allowed })))
}

/// The reverse proxy reports certificate issuance results to
/// `core_domain_bindings.tls_status`. Protected by the shared key
/// `EDUTREN_PROXY_SECRET`; empty = callback disabled (403).
#[utoipa::path(
    post,
    path = "/api/v1/internal/domain-tls",
    tag = "Domains",
    params((
        "x-edutren-proxy-secret" = String,
        Header,
        description = "Kunci bersama reverse proxy"
    )),
    request_body = TlsReportRequest,
    responses((status = 200, body = ApiResponse<TlsReportDto>))
)]
pub async fn report_tls_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<TlsReportRequest>,
) -> Result<Json<ApiResponse<TlsReportDto>>, AppError> {
    require_proxy_secret(&state, &headers)?;
    let status = match payload.status.to_ascii_uppercase().as_str() {
        "ACTIVE" => "ACTIVE",
        "FAILED" => "FAILED",
        _ => {
            return Err(AppError::bad_request(
                "TLS_STATUS_INVALID",
                "status harus ACTIVE atau FAILED.",
            ));
        }
    };
    let host = normalize_host(&payload.domain);
    if host.is_empty() || host.len() > 253 {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Hostname tidak sah, mis. erp.sekolahku.com.",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let updated: Option<(Uuid, String, Uuid)> = sqlx::query_as(
        "UPDATE core_domain_bindings SET tls_status = $2, updated_at = NOW()
         WHERE hostname = $1 AND verification_status = 'VERIFIED'
         RETURNING id, scope_type, scope_id",
    )
    .bind(&host)
    .bind(status)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, scope_type, scope_id)) = updated else {
        tx.rollback().await?;
        return Err(AppError::not_found(
            "DOMAIN_NOT_VERIFIED",
            "Hostname belum terdaftar atau belum terverifikasi.",
        ));
    };
    tx.commit().await?;

    let mut conn = state.pool.acquire().await?;
    AuditRecorder::record(
        &mut conn,
        AuditEntry {
            actor_user_id: None,
            foundation_id: (scope_type == "FOUNDATION").then_some(scope_id),
            institution_id: (scope_type == "INSTITUTION").then_some(scope_id),
            entity_table: "core_domain_bindings",
            entity_id: id,
            action: "DOMAIN_TLS_STATUS_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "hostname": host, "tls_status": status })),
            ip_address: None,
        },
    )
    .await?;

    Ok(Json(ApiResponse::new(TlsReportDto {
        domain: host,
        tls_status: status.to_string(),
    })))
}

fn require_proxy_secret(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let Some(expected) = state.config.proxy_secret.as_deref() else {
        return Err(AppError::forbidden(
            "PROXY_CALLBACK_DISABLED",
            None,
            "Callback TLS proxy belum dikonfigurasi (EDUTREN_PROXY_SECRET).",
        ));
    };
    let presented = headers
        .get("x-edutren-proxy-secret")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if secret_matches(presented, expected) {
        Ok(())
    } else {
        Err(AppError::unauthorized(
            "PROXY_SECRET_INVALID",
            "Kunci callback proxy tidak sah.",
        ))
    }
}

/// Constant-time comparison so the key's length/prefix does not leak through timing.
fn secret_matches(presented: &str, expected: &str) -> bool {
    let (presented, expected) = (presented.as_bytes(), expected.as_bytes());
    presented.len() == expected.len()
        && presented
            .iter()
            .zip(expected)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Only verified hostnames may get a certificate.
pub async fn tls_allowed(pool: &PgPool, host: &str) -> Result<bool, AppError> {
    let host = normalize_host(host);
    if host.is_empty() || host.len() > 253 {
        return Ok(false);
    }
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let allowed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_domain_bindings
                       WHERE hostname = $1 AND verification_status = 'VERIFIED'
                         AND tls_status <> 'FAILED')",
    )
    .bind(&host)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(allowed)
}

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
            "Hanya Admin ruang kerja atau Superadmin yang dapat mengatur domain aplikasi.",
        ))
    }
}

/// Domain without a scheme, slash, port, or spaces. `localhost` is allowed
/// for self-hosted installs on a local network.
fn normalize_domain(input: &str) -> Result<String, AppError> {
    let value = input.trim().trim_end_matches('.').to_ascii_lowercase();
    if value.is_empty() {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Domain wajib diisi.",
        ));
    }
    if value.len() > 253
        || value.contains("://")
        || value.contains('/')
        || value.contains(':')
        || value.contains(' ')
    {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Tulis domain tanpa http://, garis miring, port, atau spasi.",
        ));
    }
    if value != "localhost" && !value.contains('.') {
        return Err(AppError::bad_request(
            "DOMAIN_INVALID",
            "Domain harus memuat titik, mis. erp.sekolah.sch.id.",
        ));
    }
    for label in value.split('.') {
        validate_label(label)?;
    }
    Ok(value)
}

fn normalize_label(input: &str) -> Result<String, AppError> {
    let value = input.trim().to_ascii_lowercase();
    validate_label(&value)?;
    Ok(value)
}

fn normalize_path(input: &str) -> Result<String, AppError> {
    let value = input.trim();
    let value = value.trim_end_matches('/');
    let value = if value.is_empty() { "/" } else { value };
    if !value.starts_with('/') || value.len() > 120 || value.contains(char::is_whitespace) {
        return Err(AppError::bad_request(
            "DOMAIN_PATH_INVALID",
            "path_prefix harus diawali '/' tanpa spasi.",
        ));
    }
    Ok(value.to_string())
}

fn validate_label(label: &str) -> Result<(), AppError> {
    let valid = !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valid {
        Ok(())
    } else {
        Err(AppError::bad_request(
            "DOMAIN_INVALID",
            format!("Bagian domain '{label}' hanya boleh huruf, angka, dan tanda hubung."),
        ))
    }
}

/// TXT `_edutren-verify.<host>` whose value is the token, or CNAME
/// `_edutren-verify.<host>` pointing to `<token>.<target>`.
fn txt_matches(records: &[String], token: &str) -> bool {
    records.iter().any(|value| {
        value
            .trim()
            .trim_matches('"')
            .trim_end_matches('.')
            .eq_ignore_ascii_case(token)
    })
}

fn cname_matches(records: &[String], token: &str) -> bool {
    let prefix = format!("{token}.");
    records.iter().any(|value| {
        value
            .trim()
            .trim_end_matches('.')
            .to_ascii_lowercase()
            .starts_with(&prefix)
    })
}

pub async fn dns_verified(hostname: &str, token: &str) -> bool {
    let name = format!("_edutren-verify.{hostname}");
    if txt_matches(&doh(&name, "TXT").await, token) {
        return true;
    }
    cname_matches(&doh(&name, "CNAME").await, token)
}

/// DNS-over-HTTPS (JSON) query. Chosen so verification works behind
/// NAT/containers without local resolver configuration.
/// shortcut: Cloudflare public DNS; switch to the system resolver if verification
/// must run without outbound internet.
async fn doh(name: &str, record_type: &str) -> Vec<String> {
    let resolver = std::env::var("EDUTREN_DOH_RESOLVER")
        .unwrap_or_else(|_| "https://cloudflare-dns.com/dns-query".to_string());
    let response = reqwest::Client::new()
        .get(resolver)
        .query(&[("name", name), ("type", record_type)])
        .header("accept", "application/dns-json")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
    let Ok(response) = response else {
        return Vec::new();
    };
    let Ok(body) = response.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    body.get("Answer")
        .and_then(|answer| answer.as_array())
        .map(|answers| {
            answers
                .iter()
                .filter_map(|answer| answer.get("data")?.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_rejects_domains() {
        assert_eq!(
            normalize_domain(" ERP.Sekolah.sch.id. ").unwrap(),
            "erp.sekolah.sch.id"
        );
        assert_eq!(normalize_domain("localhost").unwrap(), "localhost");
        assert!(normalize_domain("https://erp.sekolah.sch.id").is_err());
        assert!(normalize_domain("erp.sekolah.sch.id:8080").is_err());
        assert!(normalize_domain("sekolah").is_err());
        assert!(normalize_domain("-erp.sekolah.sch.id").is_err());
    }

    #[test]
    fn validates_single_subdomain_label() {
        assert_eq!(normalize_label("akademik").unwrap(), "akademik");
        assert!(normalize_label("akademik.sch.id").is_err());
        assert!(normalize_label("akademik_1").is_err());
    }

    #[test]
    fn normalizes_path_prefix() {
        assert_eq!(normalize_path("/").unwrap(), "/");
        assert_eq!(normalize_path("/akademik/").unwrap(), "/akademik");
        assert!(normalize_path("akademik").is_err());
        assert!(normalize_path("/a b").is_err());
    }

    #[test]
    fn matches_txt_and_cname_verification() {
        let token = "edutren-verify-abc";
        assert!(txt_matches(&[format!("\"{token}\"")], token));
        assert!(!txt_matches(&["\"lain\"".to_string()], token));
        assert!(cname_matches(
            &["edutren-verify-abc.verify.edutren.id.".to_string()],
            token
        ));
        assert!(!cname_matches(&["verify.edutren.id.".to_string()], token));
    }

    #[test]
    fn host_token_must_match_workspace_scope() {
        let institution = Uuid::now_v7();
        let foundation = Uuid::now_v7();
        let binding = HostBinding {
            scope_type: "INSTITUTION".to_string(),
            scope_id: institution,
            target_type: "WORKSPACE".to_string(),
            target_code: None,
            hostname: "sekolah-a.sch.id".to_string(),
            path_prefix: "/".to_string(),
            parent_foundation: Some(foundation),
        };
        assert!(binding.permits(Some(foundation), Some(institution), false));
        assert!(
            binding.permits(Some(foundation), None, false),
            "yayasan induk boleh membuka domain lembaga"
        );
        assert!(!binding.permits(Some(Uuid::now_v7()), None, false));
        assert!(
            !binding.permits(Some(foundation), Some(Uuid::now_v7()), false),
            "token lembaga lain ditolak"
        );
        assert!(binding.permits(None, None, true), "superadmin dikecualikan");
    }

    #[test]
    fn proxy_secret_compared_exactly() {
        assert!(secret_matches("rahasia-proxy", "rahasia-proxy"));
        assert!(!secret_matches("rahasia-prox", "rahasia-proxy"));
        assert!(!secret_matches("rahasia-proxyz", "rahasia-proxy"));
        assert!(!secret_matches("", "rahasia-proxy"));
        assert!(secret_matches("", ""));
    }
}

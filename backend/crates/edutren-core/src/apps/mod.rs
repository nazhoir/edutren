use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post, put},
};
use edutren_shared::{ApiResponse, AppError, ModuleCode, ModuleTier};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    config::ModulesMode,
    middleware::AuthContext,
    module_artifacts::{ensure_binary, services_for_module},
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct AppCatalogItemDto {
    pub code: String,
    /// `domain`, `platform`, or `connector` (from the manifest).
    pub kind: String,
    pub name: String,
    pub summary: String,
    pub category: String,
    /// `core` = master data, `plugin` = add-on.
    pub tier: ModuleTier,
    pub depends_on: Vec<String>,
    pub is_enabled: bool,
    /// `NOT_INSTALLED`, `ACTIVE`, or `INACTIVE` (installed earlier, currently disabled).
    pub state: String,
    /// `required`, `recommended`, `optional`, or `hidden`.
    pub fit: String,
    /// Institution capability requirements not met yet (the module cannot be installed).
    pub unavailable_reason: Option<String>,
    /// Package recommended for this institution category.
    #[serde(default)]
    pub in_bundle: bool,
}

/// One module web menu entry (`ui.web.menu` in the manifest).
#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleMenuItemDto {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub route: String,
    /// Manifest permission key (`<module>.<action>`); empty = open to staff.
    pub permission: Option<String>,
}

/// One module web page (`ui.web.pages` in the manifest).
#[derive(Debug, Serialize, ToSchema)]
pub struct ModulePageDto {
    pub id: String,
    #[serde(rename = "type")]
    pub page_type: String,
    pub entity: Option<String>,
    pub route: String,
    pub permission: Option<String>,
}

/// Web menu and pages of one active module (audit 1797561512 Phase 3).
#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleUiDto {
    pub code: String,
    pub name: String,
    pub category: String,
    pub menu: Vec<ModuleMenuItemDto>,
    pub pages: Vec<ModulePageDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstallModuleResponse {
    pub installed_modules: Vec<String>,
    /// Sidecar mode: the module binary is downloaded now and only becomes active after a restart.
    pub restart_required: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub binary_errors: Vec<String>,
}

/// Catalog display order: required modules first, then recommended ones.
fn fit_rank(fit: &str) -> u8 {
    match fit {
        "required" => 0,
        "recommended" => 1,
        "optional" => 2,
        _ => 3,
    }
}

fn category_rank(category: &str) -> u8 {
    match category {
        "finance" => 0,
        "operations" => 1,
        "human_resources" => 2,
        "governance" => 3,
        "web_learning" => 4,
        "education" => 5,
        "higher_education" => 6,
        _ => 7,
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_apps))
        .route("/ui", get(list_module_ui))
        .route("/foundation-overview", get(foundation_module_overview))
        .route("/bundle", get(get_bundle))
        .route("/bundle/install", post(install_bundle))
        .route("/{code}/install", post(install_app))
        .route("/{code}", delete(uninstall_app))
        .route("/{code}/disable", post(disable_app))
        .route("/{code}/archive", post(archive_app))
        .route("/{code}/purge", post(purge_app))
        .route("/{code}/import", post(import_app))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundationChildUnitDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundationModuleStatusDto {
    pub code: String,
    pub name: String,
    pub category: String,
    pub scope_only_institution: bool,
    pub active_institution_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundationModuleOverviewDto {
    pub institutions: Vec<FoundationChildUnitDto>,
    pub modules: Vec<FoundationModuleStatusDto>,
}

/// `GET /api/v1/apps/foundation-overview`: lets a foundation monitor which modules
/// are active across every child institution, including institution-only modules.
pub async fn foundation_module_overview(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<FoundationModuleOverviewDto>>, AppError> {
    if auth.ctx_type != Some(crate::middleware::ContextScopeType::Foundation) {
        return Err(AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            None,
            "Ringkasan modul yayasan hanya tersedia dalam konteks yayasan.",
        ));
    }
    if !auth.is_superadmin {
        crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    }
    let Some(foundation_id) = auth.foundation_id else {
        return Ok(Json(ApiResponse::new(FoundationModuleOverviewDto {
            institutions: Vec::new(),
            modules: Vec::new(),
        })));
    };
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(
        "SELECT id, code, name, category FROM core_institutions
         WHERE foundation_id = $1 AND deleted_at IS NULL
         ORDER BY name",
    )
    .bind(foundation_id)
    .fetch_all(&mut *sys_tx)
    .await?;
    let institutions: Vec<FoundationChildUnitDto> = rows
        .into_iter()
        .map(|(id, code, name, category)| FoundationChildUnitDto {
            id,
            code,
            name,
            category,
        })
        .collect();
    let child_ids: Vec<Uuid> = institutions.iter().map(|i| i.id).collect();
    let active_pairs: Vec<(Uuid, String)> = if child_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as(
            "SELECT scope_id, module_code FROM core_workspace_modules
             WHERE scope_type = 'INSTITUTION' AND scope_id = ANY($1) AND is_enabled = TRUE",
        )
        .bind(&child_ids)
        .fetch_all(&mut *sys_tx)
        .await?
    };
    sys_tx.commit().await?;

    let mut active_by_module: std::collections::HashMap<String, Vec<Uuid>> =
        std::collections::HashMap::new();
    for (inst_id, mod_code) in active_pairs {
        active_by_module.entry(mod_code).or_default().push(inst_id);
    }

    let mut modules: Vec<FoundationModuleStatusDto> = state
        .modules
        .catalog()
        .await?
        .into_iter()
        .map(|manifest| {
            let inst_only = manifest.applies_to.scopes.len() == 1
                && manifest.applies_to.scopes[0] == "institution";
            let active_institution_ids = active_by_module.remove(&manifest.id).unwrap_or_default();
            FoundationModuleStatusDto {
                code: manifest.id,
                name: manifest.name.id,
                category: manifest.category,
                scope_only_institution: inst_only,
                active_institution_ids,
            }
        })
        .collect();
    modules.sort_by(|a, b| {
        b.scope_only_institution
            .cmp(&a.scope_only_institution)
            .then(a.name.cmp(&b.name))
    });

    Ok(Json(ApiResponse::new(FoundationModuleOverviewDto {
        institutions,
        modules,
    })))
}

/// FR-MOD-04: tenant brand profile read by the white-label app login screen and
/// written by the org admin.
pub fn branding_router() -> Router<AppState> {
    Router::new()
        .route(
            "/public/mobile-brand/{brand_slug}",
            get(public_mobile_brand),
        )
        .route("/settings/mobile-branding", put(update_mobile_branding))
}

#[utoipa::path(
    get,
    path = "/api/v1/apps",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<AppCatalogItemDto>>))
)]
pub async fn list_apps(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AppCatalogItemDto>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let active = state.modules.enabled_ids(scope_type, scope_id).await?;
    let states = state.modules.module_states(scope_type, scope_id).await?;

    // The catalog is read from the registry table (filled from the manifests) so
    // new modules appear without recompiling; embedded manifests are the fallback.
    // Modules that do not apply to the institution's category/type/capabilities
    // are not shown; the rest get a `fit` label.
    let facts = state.modules.workspace_facts(scope_type, scope_id).await?;
    let child_categories = if scope_type == ScopeType::Foundation {
        Some(state.modules.foundation_child_categories(scope_id).await?)
    } else {
        None
    };
    let bundle = facts
        .category
        .as_deref()
        .and_then(edutren_shared::bundle_for);
    let mut items: Vec<AppCatalogItemDto> = state
        .modules
        .catalog()
        .await?
        .into_iter()
        .filter_map(|manifest| {
            let verdict = manifest.applies_to.verdict(&facts);
            if !verdict.installable {
                return None;
            }
            let foundation_reason = child_categories.as_ref().and_then(|cats| {
                crate::registry::ModuleRegistry::foundation_category_block(&manifest, cats)
            });
            Some(AppCatalogItemDto {
                tier: ModuleCode::parse(&manifest.id)
                    .map(ModuleCode::tier)
                    .unwrap_or(ModuleTier::Plugin),
                depends_on: manifest
                    .dependencies
                    .requires
                    .iter()
                    .map(|dependency| dependency.module.clone())
                    .collect(),
                is_enabled: active.contains(&manifest.id),
                state: if active.contains(&manifest.id) {
                    "ACTIVE".to_string()
                } else if states.contains_key(&manifest.id) {
                    "INACTIVE".to_string()
                } else {
                    "NOT_INSTALLED".to_string()
                },
                in_bundle: bundle
                    .is_some_and(|bundle| bundle.modules.contains(&manifest.id.as_str())),
                fit: verdict.fit,
                unavailable_reason: foundation_reason.or(verdict.reason),
                code: manifest.id,
                kind: manifest.kind,
                name: manifest.name.id,
                summary: manifest.summary.id,
                category: manifest.category,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        fit_rank(&a.fit)
            .cmp(&fit_rank(&b.fit))
            .then(a.tier.rank().cmp(&b.tier.rank()))
            .then(category_rank(&a.category).cmp(&category_rank(&b.category)))
            .then(a.name.cmp(&b.name))
    });

    Ok(Json(ApiResponse::new(items)))
}

/// Web menu of the modules that are **active** in the token's workspace, from the catalog manifests
/// (built-in or `.pmod` packages). The web merges it with the local screen
/// registry: modules without local configuration still get a generic menu and pages.
#[utoipa::path(
    get,
    path = "/api/v1/apps/ui",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<ModuleUiDto>>))
)]
pub async fn list_module_ui(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ModuleUiDto>>>, AppError> {
    // PPDB applicant accounts do not use ERP modules (see `authorize_module`).
    if crate::middleware::has_restricted_role(&auth) {
        return Ok(Json(ApiResponse::new(Vec::new())));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let active = state.modules.enabled_ids(scope_type, scope_id).await?;
    let items = state
        .modules
        .catalog()
        .await?
        .into_iter()
        .filter(|manifest| active.contains(&manifest.id))
        .map(|manifest| {
            let web = manifest.safe_web_ui();
            ModuleUiDto {
                menu: web
                    .menu
                    .into_iter()
                    .map(|item| ModuleMenuItemDto {
                        id: item.id,
                        label: item.label.id,
                        icon: item.icon,
                        route: item.route,
                        permission: item.permission,
                    })
                    .collect(),
                pages: web
                    .pages
                    .into_iter()
                    .map(|page| ModulePageDto {
                        id: page.id,
                        page_type: page.page_type,
                        entity: page.entity,
                        route: page.route,
                        permission: page.permission,
                    })
                    .collect(),
                code: manifest.id,
                name: manifest.name.id,
                category: manifest.category,
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/install",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<InstallModuleResponse>))
)]
pub async fn install_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<InstallModuleResponse>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin Yayasan atau Admin Lembaga yang dapat mengelola modul.",
        ));
    }
    let active = state.modules.enabled_ids(scope_type, scope_id).await?;
    let already_enabled = active.contains(&code);

    // BR-MOD-01: hard prerequisites are installed automatically by the resolver. An institution can
    // use prerequisites installed by the foundation when the dependency is `inheritable`.
    let foundation = (scope_type == ScopeType::Institution)
        .then_some(auth.foundation_id)
        .flatten()
        .map(|foundation_id| (ScopeType::Foundation, foundation_id));
    let installed = state
        .modules
        .install_module(scope_type, scope_id, &code, auth.user_id, foundation)
        .await?;

    // Sidecar mode: download the binary of the newly activated module so restarting
    // the service starts its process right away. A download failure does not cancel
    // activation; the admin sees a message and can try again.
    let sidecar = state.config.modules_mode == ModulesMode::Sidecar;
    let mut binary_errors = Vec::new();
    if sidecar && !already_enabled {
        for module in &installed {
            let Some(module) = ModuleCode::parse(module) else {
                continue;
            };
            for service in services_for_module(module) {
                if let Err(err) = ensure_binary(&state, service).await {
                    binary_errors.push(format!("{service}: {err}"));
                }
            }
        }
    }

    Ok(Json(ApiResponse::new(InstallModuleResponse {
        installed_modules: installed,
        restart_required: sidecar,
        binary_errors,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/disable",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn disable_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin yang dapat menonaktifkan modul.",
        ));
    }

    // BR-MOD-02: a module still needed by active dependents cannot be uninstalled.
    state
        .modules
        .disable_module(scope_type, scope_id, &code)
        .await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "disabled": code
    }))))
}

#[utoipa::path(
    delete,
    path = "/api/v1/apps/{code}",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
/// Uninstall a module from the workspace (F2.01). Only modules without data; modules with data
/// must be disabled (`/disable`), or archived and then permanently deleted.
pub async fn uninstall_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_module_admin(&auth, "mencopot")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let counts = crate::archive::data_counts(&state.pool, scope_type, scope_id, &code).await?;
    if !counts.is_empty() {
        let total: i64 = counts.iter().map(|(_, rows)| rows).sum();
        return Err(AppError::conflict(
            "MODULE_HAS_DATA",
            Some("K-67"),
            format!(
                "Modul '{code}' masih memiliki {total} baris data. Nonaktifkan modul, atau arsipkan lalu hapus permanen sebelum mencopot."
            ),
        ));
    }
    state
        .modules
        .uninstall_module(scope_type, scope_id, &code)
        .await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    edutren_shared::AuditRecorder::record(
        &mut tx,
        edutren_shared::AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_workspace_modules",
            entity_id: scope_id,
            action: "UNINSTALL",
            before_state: None,
            after_state: Some(serde_json::json!({ "module": code })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "uninstalled": code
    }))))
}

/// Only Foundation/Institution Admins may manage the module lifecycle.
fn require_module_admin(auth: &AuthContext, action: &str) -> Result<(), AppError> {
    if auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "ROLE_NOT_ALLOWED",
        Some("FR-CORE-01"),
        format!("Hanya Admin yang dapat {action} modul."),
    ))
}

/// Record module lifecycle actions in `core_audit_logs` (AGENDA §5.2).
async fn record_lifecycle(
    state: &AppState,
    auth: &AuthContext,
    action: &str,
    module: &str,
    archive_id: Uuid,
    after: serde_json::Value,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_audit_logs
             (id, actor_user_id, foundation_id, institution_id, entity_table, entity_id,
              action, after_state, ip_address)
         VALUES ($1, $2, $3, $4, 'core_tenant_archives', $5, $6, $7, $8)",
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(auth.foundation_id)
    .bind(auth.institution_id)
    .bind(archive_id)
    .bind(format!("{action}:{module}"))
    .bind(after)
    .bind(auth.client_ip.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArchiveResponse {
    pub archive_id: Uuid,
    pub rows_total: i64,
    pub checksum: String,
    pub tables: Vec<crate::archive::TableDigest>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PurgeResponse {
    pub module: String,
    pub deleted: Vec<(String, i64)>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportRequest {
    pub archive_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportResponse {
    pub module: String,
    pub imported: Vec<(String, i64)>,
}

/// Archive all module data in the active workspace (versioned NDJSON
/// + checksum). Data is not deleted; the archive is used before a purge and
/// for reinstalling.
#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/archive",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<ArchiveResponse>))
)]
pub async fn archive_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<ArchiveResponse>>, AppError> {
    require_module_admin(&auth, "mengarsipkan")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let export = crate::archive::export(&state.pool, scope_type, scope_id, &code).await?;
    let rows_total: i64 = export.manifest.tables.iter().map(|table| table.rows).sum();
    let archive_id = Uuid::now_v7();
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_tenant_archives
             (id, scope_type, scope_id, module_code, format, checksum, rows_total, content, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(archive_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .bind(&export.manifest.format)
    .bind(&export.checksum)
    .bind(rows_total)
    .bind(&export.ndjson)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    record_lifecycle(
        &state,
        &auth,
        "ARCHIVE",
        &code,
        archive_id,
        serde_json::json!({ "rows_total": rows_total, "checksum": export.checksum }),
    )
    .await?;
    Ok(Json(ApiResponse::new(ArchiveResponse {
        archive_id,
        rows_total,
        checksum: export.checksum,
        tables: export.manifest.tables,
    })))
}

/// Permanently delete module data. An archive must exist first, and it may only
/// be run from the foundation/superadmin context (foundation admin approval).
#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/purge",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<PurgeResponse>))
)]
pub async fn purge_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<PurgeResponse>>, AppError> {
    require_module_admin(&auth, "menghapus permanen")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if scope_type == ScopeType::Institution && !auth.is_superadmin {
        return Err(AppError::forbidden(
            "FOUNDATION_APPROVAL_REQUIRED",
            Some("FR-CORE-01"),
            "Hapus permanen data modul hanya dapat dijalankan admin yayasan.",
        ));
    }
    let archive_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_tenant_archives
         WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .fetch_optional(&state.pool)
    .await?;
    let Some(archive_id) = archive_id else {
        return Err(AppError::conflict(
            "ARCHIVE_REQUIRED",
            None,
            "Buat arsip modul sebelum menghapus permanen.",
        ));
    };
    let deleted = crate::archive::purge(&state.pool, scope_type, scope_id, &code).await?;
    record_lifecycle(
        &state,
        &auth,
        "PURGE",
        &code,
        archive_id,
        serde_json::json!({ "deleted": deleted }),
    )
    .await?;
    Ok(Json(ApiResponse::new(PurgeResponse {
        module: code,
        deleted,
    })))
}

/// Restore module data from an archive (safe to repeat, `ON CONFLICT DO NOTHING`).
#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/import",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<ImportResponse>))
)]
pub async fn import_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
    Json(req): Json<ImportRequest>,
) -> Result<Json<ApiResponse<ImportResponse>>, AppError> {
    require_module_admin(&auth, "memulihkan")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let content: Option<String> = sqlx::query_scalar(
        "SELECT content FROM core_tenant_archives
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND module_code = $4",
    )
    .bind(req.archive_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .fetch_optional(&state.pool)
    .await?;
    let Some(content) = content else {
        return Err(AppError::not_found(
            "ARCHIVE_NOT_FOUND",
            "Arsip tidak ditemukan pada ruang kerja ini.",
        ));
    };
    let imported = crate::archive::import(&state.pool, &content).await?;
    record_lifecycle(
        &state,
        &auth,
        "IMPORT",
        &code,
        req.archive_id,
        serde_json::json!({ "imported": imported }),
    )
    .await?;
    Ok(Json(ApiResponse::new(ImportResponse {
        module: code,
        imported,
    })))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BundleDto {
    pub id: String,
    pub label: String,
    pub modules: Vec<String>,
}

/// Package suggestions for the active workspace's institution category.
#[utoipa::path(
    get,
    path = "/api/v1/apps/bundle",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Option<BundleDto>>))
)]
pub async fn get_bundle(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Option<BundleDto>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let facts = state.modules.workspace_facts(scope_type, scope_id).await?;
    let bundle = facts
        .category
        .as_deref()
        .and_then(edutren_shared::bundle_for)
        .map(|bundle| BundleDto {
            id: bundle.id.to_string(),
            label: bundle.label.to_string(),
            modules: bundle.modules.iter().map(|m| m.to_string()).collect(),
        });
    Ok(Json(ApiResponse::new(bundle)))
}

/// Install the packages the admin approved in one operation. Modules that
/// do not apply to the institution are skipped with their reason.
#[utoipa::path(
    post,
    path = "/api/v1/apps/bundle/install",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<InstallBundleResponse>))
)]
pub async fn install_bundle(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<InstallBundleResponse>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin Yayasan atau Admin Lembaga yang dapat mengelola modul.",
        ));
    }
    let facts = state.modules.workspace_facts(scope_type, scope_id).await?;
    let Some(bundle) = facts
        .category
        .as_deref()
        .and_then(edutren_shared::bundle_for)
    else {
        return Err(AppError::bad_request(
            "BUNDLE_NOT_FOUND",
            "Kategori lembaga ini belum punya paket modul yang disarankan.",
        ));
    };
    let foundation = (scope_type == ScopeType::Institution)
        .then_some(auth.foundation_id)
        .flatten()
        .map(|foundation_id| (ScopeType::Foundation, foundation_id));
    let mut installed = Vec::new();
    let mut skipped = Vec::new();
    for module in bundle.modules {
        match state
            .modules
            .install_module(scope_type, scope_id, module, auth.user_id, foundation)
            .await
        {
            Ok(steps) => installed.extend(steps),
            Err(err) => skipped.push(format!("{module}: {err}")),
        }
    }
    installed.sort();
    installed.dedup();
    Ok(Json(ApiResponse::new(InstallBundleResponse {
        bundle: bundle.id.to_string(),
        installed_modules: installed,
        skipped,
    })))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstallBundleResponse {
    pub bundle: String,
    pub installed_modules: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MobileBrandDto {
    pub brand_slug: String,
    pub app_display_name: String,
    pub primary_color_hex: String,
    pub icon_asset_key: Option<String>,
    pub splash_asset_key: Option<String>,
    pub android_package_name: Option<String>,
    pub ios_bundle_id: Option<String>,
    pub latest_android_version: Option<String>,
    pub latest_ios_version: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateMobileBrandingRequest {
    pub brand_slug: String,
    pub app_display_name: String,
    #[serde(default)]
    pub primary_color_hex: Option<String>,
    #[serde(default)]
    pub icon_asset_key: Option<String>,
    #[serde(default)]
    pub splash_asset_key: Option<String>,
    #[serde(default)]
    pub android_package_name: Option<String>,
    #[serde(default)]
    pub ios_bundle_id: Option<String>,
    #[serde(default)]
    pub latest_android_version: Option<String>,
    #[serde(default)]
    pub latest_ios_version: Option<String>,
}

const BRAND_COLUMNS: &str = "brand_slug, app_display_name, primary_color_hex, icon_asset_key, \
     splash_asset_key, android_package_name, ios_bundle_id, latest_android_version, latest_ios_version";

fn clean_brand_text(value: Option<String>, max: usize) -> Result<Option<String>, AppError> {
    match value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        Some(v) if v.len() > max => Err(AppError::bad_request(
            "BRAND_FIELD_TOO_LONG",
            format!("Nilai branding maksimal {max} karakter."),
        )),
        other => Ok(other),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/public/mobile-brand/{brand_slug}",
    tag = "Branding Mobile",
    params(("brand_slug" = String, Path, description = "Slug merek aplikasi")),
    responses((status = 200, body = ApiResponse<MobileBrandDto>))
)]
pub async fn public_mobile_brand(
    State(state): State<AppState>,
    Path(brand_slug): Path<String>,
) -> Result<Json<ApiResponse<MobileBrandDto>>, AppError> {
    let row = sqlx::query_as::<_, MobileBrandDto>(&format!(
        "SELECT {BRAND_COLUMNS} FROM core_mobile_brand_configs WHERE lower(brand_slug) = lower($1)"
    ))
    .bind(brand_slug.trim())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "BRAND_NOT_FOUND",
            "Konfigurasi merek aplikasi tidak ditemukan.",
        )
    })?;
    Ok(Json(ApiResponse::new(row)))
}

#[utoipa::path(
    put,
    path = "/api/v1/settings/mobile-branding",
    tag = "Branding Mobile",
    security(("bearer_auth" = [])),
    request_body = UpdateMobileBrandingRequest,
    responses((status = 200, body = ApiResponse<MobileBrandDto>))
)]
/// BR-MOD-05: the brand profile is owned by exactly one workspace, and its slug is
/// unique because the white-label login resolves tenant by slug.
pub async fn update_mobile_branding(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateMobileBrandingRequest>,
) -> Result<Json<ApiResponse<MobileBrandDto>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-MOD-04"),
            "Hanya Admin Yayasan atau Admin Lembaga yang dapat mengubah branding.",
        ));
    }

    let brand_slug = req.brand_slug.trim().to_ascii_lowercase();
    if brand_slug.is_empty()
        || brand_slug.len() > 60
        || !brand_slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::bad_request(
            "BRAND_SLUG_INVALID",
            "Slug merek hanya boleh huruf kecil, angka, dan tanda hubung (maksimal 60).",
        ));
    }
    let app_display_name = req.app_display_name.trim();
    if app_display_name.is_empty() || app_display_name.len() > 60 {
        return Err(AppError::bad_request(
            "BRAND_NAME_INVALID",
            "Nama aplikasi wajib diisi, maksimal 60 karakter.",
        ));
    }
    let primary_color_hex = req
        .primary_color_hex
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("#0F766E")
        .to_string();
    if primary_color_hex.len() != 7
        || !primary_color_hex.starts_with('#')
        || !primary_color_hex[1..]
            .chars()
            .all(|c| c.is_ascii_hexdigit())
    {
        return Err(AppError::bad_request(
            "BRAND_COLOR_INVALID",
            "Warna primer harus berformat #RRGGBB.",
        ));
    }

    let icon_asset_key = clean_brand_text(req.icon_asset_key, 512)?;
    let splash_asset_key = clean_brand_text(req.splash_asset_key, 512)?;
    let android_package_name = clean_brand_text(req.android_package_name, 120)?;
    let ios_bundle_id = clean_brand_text(req.ios_bundle_id, 120)?;
    let latest_android_version = clean_brand_text(req.latest_android_version, 20)?;
    let latest_ios_version = clean_brand_text(req.latest_ios_version, 20)?;

    // Slug check across workspaces: intentionally uses a system transaction (F1.04).
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let taken: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM core_mobile_brand_configs
        WHERE brand_slug = $1 AND NOT (scope_type = $2 AND scope_id = $3)
        "#,
    )
    .bind(&brand_slug)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *sys_tx)
    .await?;
    if taken.is_some() {
        return Err(AppError::conflict(
            "BRAND_SLUG_TAKEN",
            Some("BR-MOD-05"),
            "Slug merek sudah dipakai ruang kerja lain.",
        ));
    }

    let mut tx = match scope_type {
        ScopeType::Foundation => {
            crate::db::begin_tenant_tx(&state.pool, Some(scope_id), None).await?
        }
        ScopeType::Institution => {
            crate::db::begin_tenant_tx(&state.pool, None, Some(scope_id)).await?
        }
    };
    let row = sqlx::query_as::<_, MobileBrandDto>(&format!(
        r#"
        INSERT INTO core_mobile_brand_configs
            (id, scope_type, scope_id, brand_slug, app_display_name, android_package_name,
             ios_bundle_id, primary_color_hex, icon_asset_key, splash_asset_key,
             latest_android_version, latest_ios_version)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (scope_type, scope_id) DO UPDATE SET
            brand_slug = EXCLUDED.brand_slug,
            app_display_name = EXCLUDED.app_display_name,
            android_package_name = EXCLUDED.android_package_name,
            ios_bundle_id = EXCLUDED.ios_bundle_id,
            primary_color_hex = EXCLUDED.primary_color_hex,
            icon_asset_key = EXCLUDED.icon_asset_key,
            splash_asset_key = EXCLUDED.splash_asset_key,
            latest_android_version = COALESCE(EXCLUDED.latest_android_version, core_mobile_brand_configs.latest_android_version),
            latest_ios_version = COALESCE(EXCLUDED.latest_ios_version, core_mobile_brand_configs.latest_ios_version),
            updated_at = NOW()
        RETURNING {BRAND_COLUMNS}
        "#
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&brand_slug)
    .bind(app_display_name)
    .bind(android_package_name)
    .bind(ios_bundle_id)
    .bind(&primary_color_hex)
    .bind(icon_asset_key)
    .bind(splash_asset_key)
    .bind(latest_android_version)
    .bind(latest_ios_version)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    // Branding applies immediately: drop the brand slug cache (F1.08). An institution slug can
    // come from its parent foundation, so the whole cache is cleared.
    state.brand_slugs.invalidate_all();

    Ok(Json(ApiResponse::new(row)))
}

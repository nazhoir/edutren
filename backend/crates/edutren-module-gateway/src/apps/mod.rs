use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post},
};
use edutren_shared::{ApiResponse, AppError, ModuleCode, ModuleTier};
use serde::{Deserialize, Serialize};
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
                unavailable_reason: ModuleCode::parse(&manifest.id)
                    .and_then(ModuleCode::not_ready)
                    .map(str::to_string)
                    .or(foundation_reason)
                    .or(verdict.reason),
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
    crate::license::ensure_purchased(&state, scope_type, scope_id, &[&code], foundation).await?;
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
        let bought =
            crate::license::ensure_purchased(&state, scope_type, scope_id, &[module], foundation)
                .await;
        if let Err(err) = bought {
            skipped.push(format!("{module}: {err}"));
            continue;
        }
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

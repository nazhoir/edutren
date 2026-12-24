//! Module lifecycle manager.
//!
//! Every module status change is recorded as an **operation** (`core_module_operations`):
//! a preview (dry-run) showing the plan, the steps run, the modules
//! skipped, the actor, and its errors. Installing a module group is all-or-nothing
//! (one transaction, rolled back together on failure); uninstalling a group skips members
//! that are still needed and reports them.
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};

/// Limit of the operation history returned by the list.
const OPERATION_LIMIT: i64 = 50;

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct ModuleOperationDto {
    pub id: Uuid,
    pub module_id: Option<String>,
    pub action: String,
    pub status: String,
    /// Ordered `{ "module": "...", "status": "SUCCEEDED" }` steps.
    pub steps: Value,
    pub skipped: Value,
    pub error: Option<String>,
    pub actor_user_id: Option<Uuid>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GroupMemberDto {
    pub module_id: String,
    pub required: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModuleGroupDto {
    pub code: String,
    pub label: String,
    /// `BUNDLE` (install/uninstall together) or `SUITE` (runtime group under one menu).
    pub kind: String,
    pub category: String,
    pub members: Vec<GroupMemberDto>,
    /// The group has already been installed in this workspace.
    pub installed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PreviewRequest {
    /// `INSTALL` or `DISABLE`.
    pub action: String,
    #[serde(default)]
    pub targets: Vec<String>,
    /// Group name; its required members are added to `targets`.
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreviewDto {
    pub action: String,
    /// Modules to be installed/disabled, in execution order.
    pub steps: Vec<String>,
    /// Suggested modules (not blocking).
    pub recommended: Vec<String>,
    /// Optional capabilities without a provider; related features stay hidden.
    pub unavailable_optional: Vec<String>,
    /// Modules/groups that cannot be executed, with their reasons.
    pub blocked: Vec<String>,
    /// Capabilities provided by modules in the plan (impact on other features).
    pub provides_capabilities: Vec<String>,
    /// Data schemas that will be touched (migration/backup impact).
    pub data_schemas: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GroupOperationDto {
    pub operation_id: Uuid,
    pub group: String,
    pub installed_modules: Vec<String>,
    pub disabled_modules: Vec<String>,
    /// Modules skipped because other active modules still need them.
    pub skipped: Vec<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/operations", get(list_operations))
        .route("/operations/preview", post(preview_operation))
        .route("/groups", get(list_groups))
        .route("/groups/{code}/install", post(install_group))
        .route("/groups/{code}/disable", post(disable_group))
}

fn normalize_action(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_uppercase().as_str() {
        "INSTALL" => Some("INSTALL"),
        "DISABLE" => Some("DISABLE"),
        _ => None,
    }
}

/// RLS GUCs that must be set for the active workspace (`edutren_scope_allowed`).
fn tenant_ids(scope_type: ScopeType, scope_id: Uuid) -> (Option<Uuid>, Option<Uuid>) {
    match scope_type {
        ScopeType::Foundation => (Some(scope_id), None),
        ScopeType::Institution => (None, Some(scope_id)),
    }
}

/// Group members installed along: required ones only, ordered by `sort`.
fn required_members(members: &[(String, bool)]) -> Vec<String> {
    let mut out: Vec<String> = members
        .iter()
        .filter(|(_, required)| *required)
        .map(|(module, _)| module.clone())
        .collect();
    out.dedup();
    out
}

#[derive(Debug, FromRow)]
struct GroupRow {
    code: String,
    label: String,
    kind: String,
    category: String,
}

async fn load_groups(state: &AppState) -> Result<Vec<ModuleGroupDto>, AppError> {
    let groups = sqlx::query_as::<_, GroupRow>(
        "SELECT code, label, kind, category FROM core_module_groups ORDER BY sort, code",
    )
    .fetch_all(&state.pool)
    .await?;
    let members = sqlx::query_as::<_, (String, String, bool)>(
        "SELECT group_code, module_id, required FROM core_module_group_members
         ORDER BY group_code, sort, module_id",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(groups
        .into_iter()
        .map(|group| ModuleGroupDto {
            members: members
                .iter()
                .filter(|(code, _, _)| *code == group.code)
                .map(|(_, module_id, required)| GroupMemberDto {
                    module_id: module_id.clone(),
                    required: *required,
                })
                .collect(),
            code: group.code,
            label: group.label,
            kind: group.kind,
            category: group.category,
            installed: false,
        })
        .collect())
}

async fn installed_groups(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Vec<String>, AppError> {
    let (foundation_id, institution_id) = tenant_ids(scope_type, scope_id);
    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    let rows = sqlx::query_scalar::<_, String>(
        "SELECT group_code FROM core_workspace_groups
         WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.rollback().await?;
    Ok(rows)
}

/// Per-workspace lock: two module operations must not run at the same time.
async fn lock_workspace(conn: &mut PgConnection, scope_id: Uuid) -> Result<bool, AppError> {
    Ok(
        sqlx::query_scalar::<_, bool>("SELECT pg_try_advisory_lock(hashtext($1))")
            .bind(format!("edutren:module_ops:{scope_id}"))
            .fetch_one(conn)
            .await?,
    )
}

async fn unlock_workspace(conn: &mut PgConnection, scope_id: Uuid) {
    let _ = sqlx::query("SELECT pg_advisory_unlock(hashtext($1))")
        .bind(format!("edutren:module_ops:{scope_id}"))
        .execute(conn)
        .await;
}

struct OperationLog<'a> {
    scope_type: ScopeType,
    scope_id: Uuid,
    module_id: Option<&'a str>,
    action: &'a str,
    status: &'a str,
    steps: &'a Value,
    skipped: &'a Value,
    error: Option<&'a str>,
    actor_user_id: Uuid,
}

async fn record_operation(state: &AppState, log: OperationLog<'_>) -> Result<Uuid, AppError> {
    let OperationLog {
        scope_type,
        scope_id,
        module_id,
        action,
        status,
        steps,
        skipped,
        error,
        actor_user_id,
    } = log;
    let id = Uuid::now_v7();
    let (foundation_id, institution_id) = tenant_ids(scope_type, scope_id);
    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO core_module_operations
            (id, scope_type, scope_id, module_id, action, status, steps, skipped, error,
             actor_user_id, finished_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                CASE WHEN $6 = 'RUNNING' THEN NULL ELSE NOW() END)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(module_id)
    .bind(action)
    .bind(status)
    .bind(steps)
    .bind(skipped)
    .bind(error)
    .bind(actor_user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

fn step_list(steps: &[String]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|module| json!({ "module": module, "status": "SUCCEEDED" }))
            .collect(),
    )
}

/// Module operation history of the active workspace (ADMIN).
#[utoipa::path(
    get,
    path = "/api/v1/apps/operations",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<ModuleOperationDto>>))
)]
pub async fn list_operations(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ModuleOperationDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (foundation_id, institution_id) = tenant_ids(scope_type, scope_id);
    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    let rows = sqlx::query_as::<_, ModuleOperationDto>(
        r#"
        SELECT id, module_id, action, status, steps, skipped, error, actor_user_id,
               started_at, finished_at
        FROM core_module_operations
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY started_at DESC, id DESC
        LIMIT $3
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(OPERATION_LIMIT)
    .fetch_all(&mut *tx)
    .await?;
    tx.rollback().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Install/uninstall preview (dry-run) — writes nothing.
#[utoipa::path(
    post,
    path = "/api/v1/apps/operations/preview",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    request_body = PreviewRequest,
    responses((status = 200, body = ApiResponse<PreviewDto>))
)]
pub async fn preview_operation(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PreviewRequest>,
) -> Result<Json<ApiResponse<PreviewDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let action = normalize_action(&req.action).ok_or_else(|| {
        AppError::bad_request(
            "MODULE_OPERATION_INVALID",
            "Aksi operasi harus INSTALL atau DISABLE.",
        )
    })?;

    let mut targets = req.targets.clone();
    if let Some(group) = req.group.as_deref() {
        let groups = load_groups(&state).await?;
        let found = groups.iter().find(|g| g.code == group).ok_or_else(|| {
            AppError::not_found("MODULE_GROUP_NOT_FOUND", "Grup modul tidak ada.")
        })?;
        targets.extend(required_members(
            &found
                .members
                .iter()
                .map(|m| (m.module_id.clone(), m.required))
                .collect::<Vec<_>>(),
        ));
    }
    targets.sort();
    targets.dedup();
    if targets.is_empty() {
        return Err(AppError::bad_request(
            "MODULE_OPERATION_EMPTY",
            "Pilih modul atau grup yang akan diproses.",
        ));
    }
    let targets: Vec<&str> = targets.iter().map(String::as_str).collect();

    let foundation = (scope_type == ScopeType::Institution)
        .then_some(auth.foundation_id)
        .flatten()
        .map(|foundation_id| (ScopeType::Foundation, foundation_id));
    let catalog = state.modules.catalog().await?;

    let mut preview = PreviewDto {
        action: action.to_string(),
        steps: Vec::new(),
        recommended: Vec::new(),
        unavailable_optional: Vec::new(),
        blocked: Vec::new(),
        provides_capabilities: Vec::new(),
        data_schemas: Vec::new(),
    };

    match action {
        "INSTALL" => match state
            .modules
            .plan_install(scope_type, scope_id, &targets, foundation)
            .await
        {
            Ok(plan) => {
                preview.steps = plan.steps;
                preview.recommended = plan.recommended;
                preview.unavailable_optional = plan.unavailable_optional;
            }
            Err(err) => preview.blocked.push(err.to_string()),
        },
        _ => {
            for target in targets {
                match state
                    .modules
                    .plan_disable(scope_type, scope_id, target)
                    .await
                {
                    Ok(warnings) => {
                        preview.steps.push(target.to_string());
                        preview.blocked.extend(warnings);
                    }
                    Err(err) => preview.blocked.push(format!("{target}: {err}")),
                }
            }
        }
    }

    for step in &preview.steps {
        if let Some(manifest) = catalog.iter().find(|manifest| &manifest.id == step) {
            preview
                .provides_capabilities
                .extend(manifest.dependencies.capabilities.provides.iter().cloned());
            preview.data_schemas.push(manifest.data.schema.clone());
        }
    }
    preview.provides_capabilities.sort();
    preview.provides_capabilities.dedup();
    preview.data_schemas.sort();
    preview.data_schemas.dedup();
    Ok(Json(ApiResponse::new(preview)))
}

/// Module groups with their members and installation status.
#[utoipa::path(
    get,
    path = "/api/v1/apps/groups",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<ModuleGroupDto>>))
)]
pub async fn list_groups(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ModuleGroupDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let installed = installed_groups(&state, scope_type, scope_id).await?;
    let enabled = state.modules.enabled_ids(scope_type, scope_id).await?;
    let mut groups = load_groups(&state).await?;
    for group in &mut groups {
        let required: Vec<&str> = group
            .members
            .iter()
            .filter(|m| m.required)
            .map(|m| m.module_id.as_str())
            .collect();
        group.installed = installed.contains(&group.code)
            || (!required.is_empty() && required.iter().all(|code| enabled.contains(*code)));
    }
    Ok(Json(ApiResponse::new(groups)))
}

async fn group_members(
    state: &AppState,
    code: &str,
) -> Result<(GroupRow, Vec<(String, bool)>), AppError> {
    let group = sqlx::query_as::<_, GroupRow>(
        "SELECT code, label, kind, category FROM core_module_groups WHERE code = $1",
    )
    .bind(code)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("MODULE_GROUP_NOT_FOUND", "Grup modul tidak ada."))?;
    let members = sqlx::query_as::<_, (String, bool)>(
        "SELECT module_id, required FROM core_module_group_members
         WHERE group_code = $1 ORDER BY sort, module_id",
    )
    .bind(code)
    .fetch_all(&state.pool)
    .await?;
    Ok((group, members))
}

/// Install the group's required members in one operation. One failed step =
/// nothing is written (the whole transaction is compensated).
#[utoipa::path(
    post,
    path = "/api/v1/apps/groups/{code}/install",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<GroupOperationDto>))
)]
pub async fn install_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<GroupOperationDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (group, members) = group_members(&state, &code).await?;
    let targets = required_members(&members);
    if targets.is_empty() {
        return Err(AppError::bad_request(
            "MODULE_GROUP_EMPTY",
            "Grup ini tidak punya anggota wajib untuk dipasang.",
        ));
    }

    let target_refs: Vec<&str> = targets.iter().map(String::as_str).collect();
    let foundation = (scope_type == ScopeType::Institution)
        .then_some(auth.foundation_id)
        .flatten()
        .map(|foundation_id| (ScopeType::Foundation, foundation_id));
    crate::license::ensure_purchased(&state, scope_type, scope_id, &target_refs, foundation)
        .await?;

    let mut conn = state.pool.acquire().await?;
    if !lock_workspace(&mut conn, scope_id).await? {
        return Err(AppError::conflict(
            "MODULE_OPERATION_IN_PROGRESS",
            Some("BR-MOD-01"),
            "Operasi modul lain sedang berjalan di ruang kerja ini. Coba lagi.",
        ));
    }

    let result = state
        .modules
        .install_many(scope_type, scope_id, &target_refs, auth.user_id, foundation)
        .await;

    let (status, steps, error) = match &result {
        Ok(steps) => ("SUCCEEDED", step_list(steps), None),
        Err(err) => ("FAILED", json!([]), Some(err.to_string())),
    };
    let operation_id = record_operation(
        &state,
        OperationLog {
            scope_type,
            scope_id,
            module_id: Some(&group.code),
            action: "INSTALL_GROUP",
            status,
            steps: &steps,
            skipped: &json!([]),
            error: error.as_deref(),
            actor_user_id: auth.user_id,
        },
    )
    .await?;

    if result.is_ok() {
        let (foundation_id, institution_id) = tenant_ids(scope_type, scope_id);
        let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
        sqlx::query(
            "INSERT INTO core_workspace_groups (scope_type, scope_id, group_code)
             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&group.code)
        .execute(&mut *tx)
        .await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "core_module_operations",
                entity_id: operation_id,
                action: "MODULE_GROUP_INSTALLED",
                before_state: None,
                after_state: Some(json!({
                    "group": group.code,
                    "modules": steps,
                })),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        tx.commit().await?;
    }

    let installed = result?;
    unlock_workspace(&mut conn, scope_id).await;
    Ok(Json(ApiResponse::new(GroupOperationDto {
        operation_id,
        group: group.code,
        installed_modules: installed,
        disabled_modules: Vec::new(),
        skipped: Vec::new(),
    })))
}

/// Uninstall group members. Members still needed are skipped and
/// reported, instead of failing the whole operation.
#[utoipa::path(
    post,
    path = "/api/v1/apps/groups/{code}/disable",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<GroupOperationDto>))
)]
pub async fn disable_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<GroupOperationDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (group, members) = group_members(&state, &code).await?;
    let targets: Vec<&str> = members.iter().map(|(module, _)| module.as_str()).collect();

    let mut conn = state.pool.acquire().await?;
    if !lock_workspace(&mut conn, scope_id).await? {
        return Err(AppError::conflict(
            "MODULE_OPERATION_IN_PROGRESS",
            Some("BR-MOD-02"),
            "Operasi modul lain sedang berjalan di ruang kerja ini. Coba lagi.",
        ));
    }

    let (disabled, skipped) = state
        .modules
        .disable_many(scope_type, scope_id, &targets)
        .await;
    let operation_id = record_operation(
        &state,
        OperationLog {
            scope_type,
            scope_id,
            module_id: Some(&group.code),
            action: "DISABLE_GROUP",
            status: "SUCCEEDED",
            steps: &step_list(&disabled),
            skipped: &json!(skipped),
            error: None,
            actor_user_id: auth.user_id,
        },
    )
    .await?;

    let (foundation_id, institution_id) = tenant_ids(scope_type, scope_id);
    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    sqlx::query(
        "DELETE FROM core_workspace_groups
         WHERE scope_type = $1 AND scope_id = $2 AND group_code = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&group.code)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_module_operations",
            entity_id: operation_id,
            action: "MODULE_GROUP_DISABLED",
            before_state: None,
            after_state: Some(json!({ "group": group.code, "disabled": disabled })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    unlock_workspace(&mut conn, scope_id).await;

    Ok(Json(ApiResponse::new(GroupOperationDto {
        operation_id,
        group: group.code,
        installed_modules: Vec::new(),
        disabled_modules: disabled,
        skipped,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_required_members_are_installed_in_order() {
        let members = vec![
            ("students".to_string(), true),
            ("library".to_string(), false),
            ("academic".to_string(), true),
        ];
        assert_eq!(required_members(&members), vec!["students", "academic"]);
        assert!(required_members(&[("library".to_string(), false)]).is_empty());
    }

    #[test]
    fn action_is_normalized_and_unknown_rejected() {
        assert_eq!(normalize_action(" install "), Some("INSTALL"));
        assert_eq!(normalize_action("Disable"), Some("DISABLE"));
        assert_eq!(normalize_action("ARCHIVE"), None);
    }

    #[test]
    fn steps_are_recorded_with_status_per_module() {
        let steps = step_list(&["students".to_string(), "academic".to_string()]);
        assert_eq!(steps[0]["module"], "students");
        assert_eq!(steps[1]["status"], "SUCCEEDED");
    }
}

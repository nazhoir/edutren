//! Organizational units and Google groups.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    input::{optional_text, required_text},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    addresses::check_email,
    google::{Directory, GoogleGroup, OrgUnit},
    workspace::{self, Scope, Workspace, audit, ensure_visible},
};

const MEMBER_LIMIT: usize = 50;

pub async fn list_org_units(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OrgUnit>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let found = workspace::required(&state, scope).await?;
    let mut units = found.directory(&state).await?.org_units().await?;
    units.retain(|unit| found.may_see_unit(&unit.path));
    Ok(Json(ApiResponse::new(units)))
}

#[derive(Debug, Deserialize)]
pub struct OrgUnitRequest {
    pub name: String,
    pub parent_path: Option<String>,
}

pub async fn create_org_unit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OrgUnitRequest>,
) -> Result<Json<ApiResponse<OrgUnit>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let name = required_text(&req.name, "name", 100)?;
    if name.contains('/') {
        return Err(AppError::bad_request(
            "GWS_ORG_UNIT_INVALID",
            "Nama unit organisasi tidak boleh memakai garis miring.",
        ));
    }
    let found = workspace::required(&state, scope).await?;
    let parent = found.org_unit(req.parent_path.as_deref(), None)?;
    let unit = found
        .directory(&state)
        .await?
        .create_org_unit(&name, &parent)
        .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_connections",
        found.connection.id,
        "GWS_ORG_UNIT_CREATED",
        json!({ "org_unit_path": unit.path }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(unit)))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Group {
    pub id: Uuid,
    #[serde(skip)]
    pub connection_id: Uuid,
    #[serde(skip)]
    pub google_group_id: String,
    pub email: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

const GROUP_COLUMNS: &str =
    "id, connection_id, google_group_id, email, name, description, created_at";

pub async fn list_groups(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Group>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<Group> = sqlx::query_as(&format!(
        "SELECT {GROUP_COLUMNS} FROM m_google_workspace.gws_groups
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY LOWER(name), id"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_all(&mut *tx)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn record_group(
    state: &AppState,
    auth: &AuthContext,
    scope: Scope,
    found: &Workspace,
    group: &GoogleGroup,
    action: &str,
) -> Result<Group, AppError> {
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Option<Group> = sqlx::query_as(&format!(
        "INSERT INTO m_google_workspace.gws_groups
             (id, scope_type, scope_id, connection_id, google_group_id, email, name, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT DO NOTHING RETURNING {GROUP_COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(found.connection.id)
    .bind(&group.id)
    .bind(group.email.to_lowercase())
    .bind(group.name.chars().take(120).collect::<String>())
    .bind(
        (!group.description.is_empty())
            .then(|| group.description.chars().take(300).collect::<String>()),
    )
    .fetch_optional(&mut *tx)
    .await?;
    let row = row.ok_or_else(|| {
        AppError::conflict(
            "GWS_ALREADY_LINKED",
            None,
            "Grup ini sudah tercatat di Edutren.",
        )
    })?;
    audit(
        &mut tx,
        auth,
        scope,
        "gws_groups",
        row.id,
        action,
        json!({ "email": row.email, "name": row.name }),
    )
    .await?;
    tx.commit().await?;
    Ok(row)
}

#[derive(Debug, Deserialize)]
pub struct GroupRequest {
    pub name: String,
    pub email: String,
    pub description: Option<String>,
}

pub async fn create_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<GroupRequest>,
) -> Result<Json<ApiResponse<Group>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let name = required_text(&req.name, "name", 120)?;
    let description = optional_text(req.description.as_deref(), "description", 300)?;
    let (email, domain) = check_email(&req.email)?;
    let found = workspace::required(&state, scope).await?;
    found.check_domain(&domain)?;
    let mut group = found
        .directory(&state)
        .await?
        .create_group(&email, &name, description.as_deref())
        .await?;
    group.name = name;
    let row = record_group(&state, &auth, scope, &found, &group, "GWS_GROUP_CREATED").await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct LinkGroupRequest {
    pub email: String,
}

/// Brings a group that already exists at Google under Edutren.
pub async fn link_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<LinkGroupRequest>,
) -> Result<Json<ApiResponse<Group>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let (email, _) = check_email(&req.email)?;
    let found = workspace::required(&state, scope).await?;
    if found.is_shared() {
        // Groups have no organizational unit, so nothing shows whose group it is.
        return Err(AppError::forbidden(
            "GWS_SHARED_GROUP_LINK",
            None,
            "Di Google Workspace yayasan, lembaga hanya mengelola grup yang dibuatnya sendiri di sini.",
        ));
    }
    let group = found.directory(&state).await?.group(&email).await?;
    let row = record_group(&state, &auth, scope, &found, &group, "GWS_GROUP_LINKED").await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn load_group(
    state: &AppState,
    scope: Scope,
    id: Uuid,
) -> Result<(Group, Directory), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let group: Group = sqlx::query_as(&format!(
        "SELECT {GROUP_COLUMNS} FROM m_google_workspace.gws_groups
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("GWS_GROUP_NOT_FOUND", "Grup tidak ditemukan."))?;
    tx.commit().await?;
    let directory = workspace::of_connection(state, scope, group.connection_id)
        .await?
        .directory(state)
        .await?;
    Ok((group, directory))
}

#[derive(Debug, Deserialize)]
pub struct RemoveGroupRequest {
    /// Also delete it at Google. Otherwise only Edutren forgets the group.
    pub delete_at_google: bool,
}

pub async fn remove_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RemoveGroupRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let (group, directory) = load_group(&state, scope, id).await?;
    if req.delete_at_google {
        directory.delete_group(&group.google_group_id).await?;
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query("DELETE FROM m_google_workspace.gws_groups WHERE id = $1 AND scope_id = $2")
        .bind(id)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_groups",
        id,
        "GWS_GROUP_REMOVED",
        json!({ "email": group.email, "deleted_at_google": req.delete_at_google }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "id": id, "removed": true }))))
}

pub async fn list_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let (group, directory) = load_group(&state, scope, id).await?;
    let members = directory.members(&group.google_group_id).await?;
    let emails: Vec<String> = members.iter().map(|m| m.email.to_lowercase()).collect();
    let mut tx = begin_system_tx(&state.pool).await?;
    let names: std::collections::HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
        "SELECT email, full_name FROM m_google_workspace.gws_accounts
         WHERE email = ANY($1) AND scope_type = $2 AND scope_id = $3",
    )
    .bind(&emails)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    Ok(Json(ApiResponse::new(
        members
            .into_iter()
            .map(|member| {
                json!({
                    "id": member.id,
                    "full_name": names.get(&member.email.to_lowercase()),
                    "email": member.email,
                    "role": member.role,
                })
            })
            .collect(),
    )))
}

#[derive(Debug, Deserialize)]
pub struct MembersRequest {
    pub account_ids: Vec<Uuid>,
}

pub async fn add_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<MembersRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    if req.account_ids.is_empty() || req.account_ids.len() > MEMBER_LIMIT {
        return Err(AppError::bad_request(
            "GWS_BATCH_SIZE",
            format!("Tambahkan 1 sampai {MEMBER_LIMIT} anggota sekali jalan."),
        ));
    }
    let (group, directory) = load_group(&state, scope, id).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let emails: Vec<String> = sqlx::query_scalar(
        "SELECT email FROM m_google_workspace.gws_accounts
         WHERE id = ANY($1) AND scope_type = $2 AND scope_id = $3",
    )
    .bind(&req.account_ids)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut added = Vec::new();
    let mut failed = Vec::new();
    for email in emails {
        match directory.add_member(&group.google_group_id, &email).await {
            Ok(()) => added.push(email),
            Err(error) => failed.push(json!({ "email": email, "message": error.message() })),
        }
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_groups",
        id,
        "GWS_GROUP_MEMBERS_ADDED",
        json!({ "email": group.email, "members": added }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "added": added.len(), "failed": failed }),
    )))
}

pub async fn remove_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, member_id)): Path<(Uuid, String)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let (group, directory) = load_group(&state, scope, id).await?;
    directory
        .remove_member(&group.google_group_id, &member_id)
        .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_groups",
        id,
        "GWS_GROUP_MEMBER_REMOVED",
        json!({ "email": group.email, "member_id": member_id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "removed": true }))))
}

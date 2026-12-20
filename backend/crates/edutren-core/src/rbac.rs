//! ACT-10 & ACT-11: peran kustom, akses fitur per layar (`view/create/edit/delete`),
//! dan kebijakan persetujuan CRUD berjenjang (`mod_approval_policies`).

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get},
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};

#[derive(Debug, Serialize)]
pub struct CustomRoleDto {
    pub id: Uuid,
    pub code: String,
    pub label: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomRoleRequest {
    pub code: String,
    pub label: String,
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct FeatureGrantDto {
    pub feature_key: String,
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
}

#[derive(Debug, Deserialize)]
pub struct PutFeatureGrantsRequest {
    pub grants: Vec<FeatureGrantDto>,
}

#[derive(Debug, Serialize)]
pub struct ApprovalPolicyDto {
    pub id: Uuid,
    pub feature_key: String,
    pub actions: Vec<String>,
    pub approver_roles: Vec<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpsertApprovalPolicyRequest {
    pub feature_key: String,
    pub actions: Vec<String>,
    pub approver_roles: Vec<String>,
    pub is_active: Option<bool>,
}

pub fn roles_ext_router() -> Router<AppState> {
    Router::new()
        .route("/custom", get(list_custom_roles).post(create_custom_role))
        .route("/custom/{id}", delete(delete_custom_role))
        .route(
            "/{code}/features",
            get(get_feature_grants).put(put_feature_grants),
        )
}

pub fn approval_policies_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_policies).post(upsert_policy))
        .route("/{id}", delete(delete_policy))
}

async fn list_custom_roles(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CustomRoleDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let roles = sqlx::query(
        "SELECT id, code, label, description, is_active
         FROM core_custom_roles
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut out = Vec::with_capacity(roles.len());
    for r in roles {
        let id: Uuid = r.get("id");
        let perms = sqlx::query(
            "SELECT permission FROM core_custom_role_permissions WHERE role_id = $1 ORDER BY permission",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|p| p.get::<String, _>("permission"))
        .collect();
        out.push(CustomRoleDto {
            id,
            code: r.get("code"),
            label: r.get("label"),
            description: r.get("description"),
            is_active: r.get("is_active"),
            permissions: perms,
        });
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(out)))
}

async fn create_custom_role(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCustomRoleRequest>,
) -> Result<Json<ApiResponse<CustomRoleDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let code = req.code.trim().to_ascii_uppercase();
    if code.is_empty()
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(AppError::bad_request(
            "INVALID_ROLE_CODE",
            "Kode peran wajib huruf besar, angka, atau garis bawah.",
        ));
    }
    if req.permissions.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_PERMISSIONS",
            "Pilih minimal satu izin.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_custom_roles (id, scope_type, scope_id, code, label, description, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, TRUE)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .bind(req.label.trim())
    .bind(req.description.as_deref())
    .execute(&mut *tx)
    .await?;

    let mut clean_perms = Vec::new();
    for p in &req.permissions {
        let perm = p.trim().to_ascii_uppercase();
        if perm.parse::<Permission>().is_err() {
            return Err(AppError::bad_request(
                "INVALID_PERMISSION",
                format!("Izin {perm} tidak dikenal."),
            ));
        }
        sqlx::query(
            "INSERT INTO core_custom_role_permissions (id, scope_type, scope_id, role_id, permission)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (role_id, permission) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(&perm)
        .execute(&mut *tx)
        .await?;
        clean_perms.push(perm);
    }
    tx.commit().await?;

    Ok(Json(ApiResponse::new(CustomRoleDto {
        id,
        code,
        label: req.label.trim().to_string(),
        description: req.description,
        is_active: true,
        permissions: clean_perms,
    })))
}

async fn delete_custom_role(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let role_code: String = sqlx::query(
        "SELECT code FROM core_custom_roles WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Peran kustom tidak ditemukan."))?
    .get("code");

    let in_use: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_context_memberships
         WHERE role_code = $1 AND is_active = TRUE
           AND (institution_id = $2 OR foundation_id = $2)",
    )
    .bind(&role_code)
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if in_use > 0 {
        return Err(AppError::conflict(
            "ROLE_IN_USE",
            Some("FR-CORE-01"),
            "Peran masih digunakan oleh akun aktif; pindahkan akun terlebih dahulu.",
        ));
    }

    // Override akses fitur ikut dibuang agar kode peran yang dipakai ulang tidak
    // mewarisi izin layar lama.
    sqlx::query(
        "DELETE FROM core_role_feature_grants
         WHERE scope_type = $1 AND scope_id = $2 AND role_code = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&role_code)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM core_custom_roles WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

/// Override akses fitur untuk satu peran pada ruang kerja aktif.
///
/// Dipakai endpoint `/roles/{code}/features` (admin) dan `/auth/me` (UI menyembunyikan
/// tombol yang pasti ditolak server).
pub async fn load_feature_grants(
    state: &AppState,
    auth: &AuthContext,
    role_code: &str,
) -> Result<Vec<FeatureGrantDto>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT feature_key, can_view, can_create, can_edit, can_delete
         FROM core_role_feature_grants
         WHERE scope_type = $1 AND scope_id = $2 AND role_code = $3
         ORDER BY feature_key",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(role_code.trim().to_ascii_uppercase())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .map(|r| FeatureGrantDto {
            feature_key: r.get("feature_key"),
            can_view: r.get("can_view"),
            can_create: r.get("can_create"),
            can_edit: r.get("can_edit"),
            can_delete: r.get("can_delete"),
        })
        .collect())
}

async fn get_feature_grants(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<Vec<FeatureGrantDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    Ok(Json(ApiResponse::new(
        load_feature_grants(&state, &auth, &code).await?,
    )))
}

async fn put_feature_grants(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
    Json(req): Json<PutFeatureGrantsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let role_code = code.trim().to_ascii_uppercase();
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for g in &req.grants {
        sqlx::query(
            "INSERT INTO core_role_feature_grants
                (id, scope_type, scope_id, role_code, feature_key, can_view, can_create, can_edit, can_delete)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (scope_id, role_code, feature_key) DO UPDATE SET
                can_view = EXCLUDED.can_view,
                can_create = EXCLUDED.can_create,
                can_edit = EXCLUDED.can_edit,
                can_delete = EXCLUDED.can_delete,
                updated_at = NOW()",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&role_code)
        .bind(g.feature_key.trim())
        .bind(g.can_view)
        .bind(g.can_create)
        .bind(g.can_edit)
        .bind(g.can_delete)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

async fn list_policies(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ApprovalPolicyDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, feature_key, actions, approver_roles, is_active
         FROM m_approvals.mod_approval_policies
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY feature_key",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|r| ApprovalPolicyDto {
                id: r.get("id"),
                feature_key: r.get("feature_key"),
                actions: r.get("actions"),
                approver_roles: r.get("approver_roles"),
                is_active: r.get("is_active"),
            })
            .collect(),
    )))
}

async fn upsert_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertApprovalPolicyRequest>,
) -> Result<Json<ApiResponse<ApprovalPolicyDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    if req.approver_roles.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_APPROVERS",
            "Tentukan minimal satu peran penyetuju.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let is_active = req.is_active.unwrap_or(true);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO m_approvals.mod_approval_policies
            (id, scope_type, scope_id, feature_key, actions, approver_roles, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (scope_id, feature_key) DO UPDATE SET
            actions = EXCLUDED.actions,
            approver_roles = EXCLUDED.approver_roles,
            is_active = EXCLUDED.is_active,
            updated_at = NOW()
         RETURNING id, feature_key, actions, approver_roles, is_active",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.feature_key.trim())
    .bind(&req.actions)
    .bind(&req.approver_roles)
    .bind(is_active)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(ApprovalPolicyDto {
        id: r.get("id"),
        feature_key: r.get("feature_key"),
        actions: r.get("actions"),
        approver_roles: r.get("approver_roles"),
        is_active: r.get("is_active"),
    })))
}

async fn delete_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "DELETE FROM m_approvals.mod_approval_policies WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureAction {
    View,
    Create,
    Edit,
    Delete,
}

/// Evaluasi override akses fitur per peran (`core_role_feature_grants`).
/// Mengembalikan `Some(bool)` bila ada aturan eksplisit, atau `None` bila jatuh ke bawaan izin.
pub async fn check_feature_override(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    role_code: &str,
    feature_key: &str,
    action: FeatureAction,
) -> Result<Option<bool>, AppError> {
    let row = sqlx::query(
        "SELECT can_view, can_create, can_edit, can_delete
         FROM core_role_feature_grants
         WHERE scope_type = $1 AND scope_id = $2 AND role_code = $3 AND feature_key = $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(role_code.trim().to_ascii_uppercase())
    .bind(feature_key.trim())
    .fetch_optional(&mut **tx)
    .await?;

    Ok(row.map(|r| match action {
        FeatureAction::View => r.get("can_view"),
        FeatureAction::Create => r.get("can_create"),
        FeatureAction::Edit => r.get("can_edit"),
        FeatureAction::Delete => r.get("can_delete"),
    }))
}

/// Periksa apakah aksi CRUD pada `feature_key` wajib ditahan menjadi permintaan
/// persetujuan berjenjang (`mod_approval_policies`).
pub async fn matching_approval_policy(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    feature_key: &str,
    action: &str,
) -> Result<Option<Vec<String>>, AppError> {
    let rows = sqlx::query(
        "SELECT feature_key, actions, approver_roles
         FROM m_approvals.mod_approval_policies
         WHERE scope_type = $1 AND scope_id = $2 AND is_active = TRUE
           AND (feature_key = $3 OR feature_key = '*')
         ORDER BY CASE WHEN feature_key = '*' THEN 1 ELSE 0 END
         LIMIT 1",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(feature_key)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some(r) = rows {
        let actions: Vec<String> = r.get("actions");
        if actions.iter().any(|a| a.eq_ignore_ascii_case(action)) {
            let roles: Vec<String> = r.get("approver_roles");
            if !roles.is_empty() {
                return Ok(Some(roles));
            }
        }
    }
    Ok(None)
}

/// Kategori approval untuk kebijakan CRUD: dipakai ulang bila sudah ada, dibuat bila belum.
///
/// Satu kategori per (modul, aksi) dengan satu langkah per peran approver. Mengembalikan
/// `category_id` yang siap dipakai `mod_approval_requests`, sehingga jalur generik tidak
/// bergantung pada `mod-approvals` (batas modul GUIDELINE §5.4).
pub async fn ensure_approval_category(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    module_code: &str,
    approver_roles: &[String],
) -> Result<Option<Uuid>, AppError> {
    let code = format!("CRUD_{}_{}", module_code.to_ascii_uppercase(), "POLICY");
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_approvals.mod_approval_categories
         WHERE scope_type = $1 AND scope_id = $2 AND code = $3",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(&code)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(id) = existing {
        return Ok(Some(id));
    }

    let category_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_approvals.mod_approval_categories (id, scope_type, scope_id, code, name, min_amount_minor)
         VALUES ($1, $2, $3, $4, $5, 0)
         ON CONFLICT (scope_id, code) DO NOTHING",
    )
    .bind(category_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(&code)
    .bind(format!("Persetujuan perubahan data {module_code}"))
    .execute(&mut **tx)
    .await?;
    // Bila baris lain menang balapan, pakai id yang sudah ada.
    let category_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM m_approvals.mod_approval_categories
         WHERE scope_type = $1 AND scope_id = $2 AND code = $3",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(&code)
    .fetch_one(&mut **tx)
    .await?;

    for (index, role) in approver_roles.iter().enumerate() {
        sqlx::query(
            "INSERT INTO m_approvals.mod_approval_steps (id, category_id, step_order, approver_role)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (category_id, step_order) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(category_id)
        .bind(i32::try_from(index).unwrap_or(i32::MAX) + 1)
        .bind(role)
        .execute(&mut **tx)
        .await?;
    }
    Ok(Some(category_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_action_variants_are_distinct() {
        assert_ne!(FeatureAction::View, FeatureAction::Create);
        assert_ne!(FeatureAction::Edit, FeatureAction::Delete);
    }
}

//! Internal work units (K-66 Stage 5): foundations, institutions, and their child units
//! (administration office, study programs, dormitories, laboratories).
//!
//! The `core_org_units` table is core data across modules, so its routes live
//! in the core (`/api/v1/org-units`) and not in the staffing module. Isolation uses
//! `foundation_id`/`institution_id` from the token; the body never decides the
//! workspace. All writes are recorded in `core_audit_logs`.
use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_read_permission},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

const KINDS: &[&str] = &[
    "YAYASAN", "SEKOLAH", "PRODI", "TU", "ASRAMA", "LAB", "LAINNYA",
];
const STATUSES: &[&str] = &["ACTIVE", "INACTIVE"];

#[derive(Debug, Serialize, FromRow)]
pub struct OrgUnitRow {
    pub id: Uuid,
    pub foundation_id: Uuid,
    pub institution_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub sort_order: i32,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub institution_id: Option<Uuid>,
    /// Include `INACTIVE` units (default: active only).
    #[serde(default)]
    pub include_inactive: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub code: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub institution_id: Option<Uuid>,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateRequest {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub parent_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub notes: Option<Option<String>>,
    #[serde(default)]
    pub status: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", patch(update).delete(deactivate))
}

fn clean(value: &str) -> String {
    value.trim().to_string()
}

fn upper(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn validate_kind(kind: &str) -> Result<String, AppError> {
    let kind = upper(kind);
    if KINDS.contains(&kind.as_str()) {
        Ok(kind)
    } else {
        Err(AppError::validation(
            "INVALID_ORG_UNIT_KIND",
            None,
            "Jenis unit tidak dikenali.",
            vec![FieldError {
                field: "kind".to_string(),
                issue: format!("Pilih salah satu: {}.", KINDS.join(", ")),
            }],
        ))
    }
}

fn validate_code(code: &str) -> Result<String, AppError> {
    let code = upper(code);
    if code.is_empty() || code.len() > 32 {
        return Err(AppError::validation(
            "INVALID_ORG_UNIT_CODE",
            None,
            "Kode unit wajib 1–32 karakter.",
            vec![FieldError {
                field: "code".to_string(),
                issue: "Isi kode singkat, mis. TU atau PRODI-TI.".to_string(),
            }],
        ));
    }
    Ok(code)
}

fn validate_name(name: &str) -> Result<String, AppError> {
    let name = clean(name);
    if name.is_empty() || name.chars().count() > 200 {
        return Err(AppError::validation(
            "INVALID_ORG_UNIT_NAME",
            None,
            "Nama unit wajib 1–200 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: "Isi nama unit kerja.".to_string(),
            }],
        ));
    }
    Ok(name)
}

fn foundation_of(auth: &AuthContext) -> Result<Uuid, AppError> {
    auth.foundation_id.ok_or_else(|| {
        AppError::bad_request(
            "NO_ACTIVE_WORKSPACE",
            "Pilih ruang kerja yayasan/lembaga terlebih dahulu.",
        )
    })
}

fn select_columns() -> &'static str {
    "id, foundation_id, institution_id, parent_id, code, name, kind, status,
     sort_order, notes, created_at, updated_at"
}

async fn ensure_institution(
    state: &AppState,
    foundation_id: Uuid,
    institution_id: Uuid,
) -> Result<(), AppError> {
    let found: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, foundation_id FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?;
    match found {
        Some((_, Some(fid))) if fid == foundation_id => Ok(()),
        Some(_) => Err(AppError::forbidden(
            "ORG_UNIT_INSTITUTION_OUT_OF_SCOPE",
            None,
            "Lembaga tujuan berada di luar yayasan Anda.",
        )),
        None => Err(AppError::not_found(
            "INSTITUTION_NOT_FOUND",
            "Lembaga tidak ditemukan.",
        )),
    }
}

/// Rejects cycles: `parent_id` may not be itself or one of its descendants.
async fn ensure_no_cycle(
    state: &AppState,
    foundation_id: Uuid,
    unit_id: Uuid,
    parent_id: Option<Uuid>,
) -> Result<(), AppError> {
    let Some(mut parent) = parent_id else {
        return Ok(());
    };
    for _ in 0..32 {
        if parent == unit_id {
            return Err(AppError::validation(
                "ORG_UNIT_CYCLE",
                None,
                "Unit tidak boleh menjadi induk dirinya sendiri atau turunannya.",
                vec![FieldError {
                    field: "parent_id".to_string(),
                    issue: "Pilih unit induk lain.".to_string(),
                }],
            ));
        }
        let next: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT parent_id FROM core_org_units WHERE id = $1 AND foundation_id = $2",
        )
        .bind(parent)
        .bind(foundation_id)
        .fetch_optional(&state.pool)
        .await?;
        match next {
            Some(Some(up)) => parent = up,
            Some(None) => return Ok(()),
            None => {
                return Err(AppError::not_found(
                    "ORG_UNIT_PARENT_NOT_FOUND",
                    "Unit induk tidak ditemukan pada yayasan ini.",
                ));
            }
        }
    }
    Err(AppError::validation(
        "ORG_UNIT_CYCLE",
        None,
        "Hierarki unit terlalu dalam atau melingkar.",
        vec![FieldError {
            field: "parent_id".to_string(),
            issue: "Periksa kembali unit induk.".to_string(),
        }],
    ))
}

/// `GET /api/v1/org-units`: units of the foundation (or one institution).
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<ApiResponse<Vec<OrgUnitRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let foundation_id = foundation_of(&auth)?;
    let institution_filter = match auth.institution_id {
        Some(iid) => {
            if query
                .institution_id
                .is_some_and(|requested| requested != iid)
            {
                return Err(AppError::forbidden(
                    "ORG_UNIT_OUT_OF_SCOPE",
                    None,
                    "Anda hanya dapat melihat unit lembaga aktif.",
                ));
            }
            Some(iid)
        }
        None => query.institution_id,
    };
    let sql = format!(
        "SELECT {}
         FROM core_org_units
         WHERE foundation_id = $1
           AND ($2::uuid IS NULL OR institution_id = $2 OR institution_id IS NULL)
           AND ($3::boolean OR status = 'ACTIVE')
         ORDER BY sort_order, name",
        select_columns()
    );
    let rows = sqlx::query_as::<_, OrgUnitRow>(&sql)
        .bind(foundation_id)
        .bind(institution_filter)
        .bind(query.include_inactive)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// `POST /api/v1/org-units`: create a new unit (foundation, institution, or internal unit).
pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<OrgUnitRow>>, AppError> {
    require_any_permission(&auth, &[Permission::Manage, Permission::HrWrite])?;
    let foundation_id = foundation_of(&auth)?;
    let code = validate_code(&req.code)?;
    let name = validate_name(&req.name)?;
    let kind = validate_kind(&req.kind)?;
    let institution_id = match (auth.institution_id, req.institution_id) {
        (Some(mine), Some(requested)) if requested != mine => {
            return Err(AppError::forbidden(
                "ORG_UNIT_OUT_OF_SCOPE",
                None,
                "Anda hanya dapat membuat unit pada lembaga aktif.",
            ));
        }
        (Some(mine), _) => Some(mine),
        (None, requested) => requested,
    };
    if let Some(iid) = institution_id {
        ensure_institution(&state, foundation_id, iid).await?;
    }
    if let Some(parent_id) = req.parent_id {
        let parent_institution: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT institution_id FROM core_org_units WHERE id = $1 AND foundation_id = $2",
        )
        .bind(parent_id)
        .bind(foundation_id)
        .fetch_optional(&state.pool)
        .await?;
        let Some(parent_institution) = parent_institution else {
            return Err(AppError::not_found(
                "ORG_UNIT_PARENT_NOT_FOUND",
                "Unit induk tidak ditemukan pada yayasan ini.",
            ));
        };
        if parent_institution.is_some() && parent_institution != institution_id {
            return Err(AppError::validation(
                "ORG_UNIT_PARENT_SCOPE",
                None,
                "Unit induk harus berada pada lembaga yang sama.",
                vec![FieldError {
                    field: "parent_id".to_string(),
                    issue: "Pilih induk pada lembaga yang sama atau unit yayasan.".to_string(),
                }],
            ));
        }
    }
    let duplicate: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_org_units
         WHERE foundation_id = $1 AND code = $2
           AND ((institution_id IS NULL AND $3::uuid IS NULL) OR institution_id = $3)
         LIMIT 1",
    )
    .bind(foundation_id)
    .bind(&code)
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?;
    if duplicate.is_some() {
        return Err(AppError::conflict(
            "ORG_UNIT_CODE_USED",
            None,
            "Kode unit sudah dipakai pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, OrgUnitRow>(&format!(
        "INSERT INTO core_org_units
             (id, foundation_id, institution_id, parent_id, code, name, kind, sort_order, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING {}",
        select_columns()
    ))
    .bind(id)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(req.parent_id)
    .bind(&code)
    .bind(&name)
    .bind(&kind)
    .bind(req.sort_order.unwrap_or(0))
    .bind(
        req.notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_org_units",
            entity_id: id,
            action: "ORG_UNIT_CREATED",
            before_state: None,
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /api/v1/org-units/{id}`: change a unit's name/code/parent/status.
pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRequest>,
) -> Result<Json<ApiResponse<OrgUnitRow>>, AppError> {
    require_any_permission(&auth, &[Permission::Manage, Permission::HrWrite])?;
    let foundation_id = foundation_of(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, OrgUnitRow>(&format!(
        "SELECT {} FROM core_org_units WHERE id = $1 AND foundation_id = $2 FOR UPDATE",
        select_columns()
    ))
    .bind(id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("ORG_UNIT_NOT_FOUND", "Unit tidak ditemukan."))?;
    if let Some(mine) = auth.institution_id
        && existing.institution_id != Some(mine)
    {
        return Err(AppError::forbidden(
            "ORG_UNIT_OUT_OF_SCOPE",
            None,
            "Anda hanya dapat mengubah unit lembaga aktif.",
        ));
    }

    let code = match req.code.as_deref() {
        Some(value) => Some(validate_code(value)?),
        None => None,
    };
    let name = match req.name.as_deref() {
        Some(value) => Some(validate_name(value)?),
        None => None,
    };
    let kind = match req.kind.as_deref() {
        Some(value) => Some(validate_kind(value)?),
        None => None,
    };
    let status = match req.status.as_deref() {
        Some(value) => {
            let value = upper(value);
            if !STATUSES.contains(&value.as_str()) {
                return Err(AppError::bad_request(
                    "INVALID_ORG_UNIT_STATUS",
                    "Status unit harus ACTIVE atau INACTIVE.",
                ));
            }
            Some(value)
        }
        None => None,
    };
    if let Some(requested_parent) = req.parent_id {
        if let Some(parent_id) = requested_parent {
            let parent_institution: Option<Option<Uuid>> = sqlx::query_scalar(
                "SELECT institution_id FROM core_org_units WHERE id = $1 AND foundation_id = $2",
            )
            .bind(parent_id)
            .bind(foundation_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(parent_institution) = parent_institution else {
                return Err(AppError::not_found(
                    "ORG_UNIT_PARENT_NOT_FOUND",
                    "Unit induk tidak ditemukan pada yayasan ini.",
                ));
            };
            if parent_institution.is_some() && parent_institution != existing.institution_id {
                return Err(AppError::validation(
                    "ORG_UNIT_PARENT_SCOPE",
                    None,
                    "Unit induk harus berada pada lembaga yang sama.",
                    vec![FieldError {
                        field: "parent_id".to_string(),
                        issue: "Pilih induk pada lembaga yang sama atau unit yayasan.".to_string(),
                    }],
                ));
            }
        }
        ensure_no_cycle(&state, foundation_id, id, requested_parent).await?;
    }
    if let Some(code) = &code {
        let duplicate: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core_org_units
             WHERE foundation_id = $1 AND code = $2 AND id <> $3
               AND ((institution_id IS NULL AND $4::uuid IS NULL) OR institution_id = $4)
             LIMIT 1",
        )
        .bind(foundation_id)
        .bind(code)
        .bind(id)
        .bind(existing.institution_id)
        .fetch_optional(&mut *tx)
        .await?;
        if duplicate.is_some() {
            return Err(AppError::conflict(
                "ORG_UNIT_CODE_USED",
                None,
                "Kode unit sudah dipakai pada ruang kerja ini.",
            ));
        }
    }

    let row = sqlx::query_as::<_, OrgUnitRow>(&format!(
        "UPDATE core_org_units SET
             code = COALESCE($3, code),
             name = COALESCE($4, name),
             kind = COALESCE($5, kind),
             parent_id = CASE WHEN $6::boolean THEN $7::uuid ELSE parent_id END,
             sort_order = COALESCE($8, sort_order),
             notes = CASE WHEN $9::boolean THEN $10 ELSE notes END,
             status = COALESCE($11, status),
             updated_at = NOW()
         WHERE id = $1 AND foundation_id = $2
         RETURNING {}",
        select_columns()
    ))
    .bind(id)
    .bind(foundation_id)
    .bind(code.as_deref())
    .bind(name.as_deref())
    .bind(kind.as_deref())
    .bind(req.parent_id.is_some())
    .bind(req.parent_id.flatten())
    .bind(req.sort_order)
    .bind(req.notes.is_some())
    .bind(req.notes.clone().flatten())
    .bind(status.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_org_units",
            entity_id: id,
            action: "ORG_UNIT_UPDATED",
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `DELETE /api/v1/org-units/{id}`: deactivate a unit (does not delete history).
pub async fn deactivate(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<OrgUnitRow>>, AppError> {
    require_any_permission(&auth, &[Permission::Manage, Permission::HrWrite])?;
    let foundation_id = foundation_of(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, OrgUnitRow>(&format!(
        "SELECT {} FROM core_org_units WHERE id = $1 AND foundation_id = $2 FOR UPDATE",
        select_columns()
    ))
    .bind(id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("ORG_UNIT_NOT_FOUND", "Unit tidak ditemukan."))?;
    if let Some(mine) = auth.institution_id
        && existing.institution_id != Some(mine)
    {
        return Err(AppError::forbidden(
            "ORG_UNIT_OUT_OF_SCOPE",
            None,
            "Anda hanya dapat menonaktifkan unit lembaga aktif.",
        ));
    }
    let row = sqlx::query_as::<_, OrgUnitRow>(&format!(
        "UPDATE core_org_units SET status = 'INACTIVE', updated_at = NOW()
         WHERE id = $1 AND foundation_id = $2
         RETURNING {}",
        select_columns()
    ))
    .bind(id)
    .bind(foundation_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_org_units",
            entity_id: id,
            action: "ORG_UNIT_DEACTIVATED",
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&row).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_codes_are_validated() {
        assert!(validate_kind("tu").is_ok());
        assert!(validate_kind("GUDANG").is_err());
        assert_eq!(validate_code(" prodi-ti ").unwrap(), "PRODI-TI");
        assert!(validate_code("").is_err());
        assert!(validate_code(&"X".repeat(33)).is_err());
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!(validate_name("  Tata Usaha ").unwrap(), "Tata Usaha");
        assert!(validate_name("   ").is_err());
        assert!(validate_name(&"X".repeat(201)).is_err());
    }
}

//! Education history of one employee. The last education on the profile follows from these rows
//! (trigger `trg_sync_last_education`), so it is never typed.

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{EducationInput, EducationRow, cleaned, education_row_errors, filled};

const COLUMNS: &str = "id, employee_id, level, year_in, year_out, school_name, diploma_number, diploma_key, created_at";

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<EducationRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, EducationRow>(
        "SELECT e.id, e.employee_id, e.level, e.year_in, e.year_out, e.school_name,
                e.diploma_number, e.diploma_key, e.created_at
         FROM m_employees.mod_employee_educations e
         JOIN m_employees.mod_employees m ON m.id = e.employee_id
         WHERE e.employee_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
         ORDER BY m_employees.education_rank(e.level) DESC, e.year_out DESC",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// A stored scan must be a private file of this workspace.
async fn check_scan(
    state: &AppState,
    auth: &AuthContext,
    key: Option<&str>,
) -> Result<(), AppError> {
    let Some(key) = key else {
        return Ok(());
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    edutren_core::files::ensure_private_ref(
        &state.pool,
        scope_type.as_str(),
        scope_id,
        key,
        edutren_core::files::FilePurpose::EmployeeDocument,
    )
    .await
}

fn check(input: &EducationInput) -> Result<(), AppError> {
    let mut errors = education_row_errors(input);
    if input.level.trim().is_empty() {
        errors.push(("level", "Jenjang wajib dipilih."));
    }
    if !filled(input.school_name.as_deref()) {
        errors.push((
            "school_name",
            "Nama sekolah/lembaga/perguruan tinggi wajib diisi.",
        ));
    }
    if errors.is_empty() {
        return Ok(());
    }
    Err(AppError::validation(
        "INVALID_EDUCATION",
        Some("BR-HR-01"),
        "Riwayat pendidikan belum lengkap.",
        errors
            .into_iter()
            .map(|(field, issue)| FieldError {
                field: field.to_string(),
                issue: issue.to_string(),
            })
            .collect(),
    ))
}

/// The table keeps one row per level.
fn taken(error: sqlx::Error) -> AppError {
    if error
        .as_database_error()
        .is_some_and(|db| db.is_unique_violation())
    {
        return AppError::conflict(
            "EDUCATION_LEVEL_TAKEN",
            None,
            "Jenjang ini sudah tercatat; ubah baris yang ada.",
        );
    }
    error.into()
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    id: Uuid,
    action: &'static str,
    before: Option<&EducationRow>,
    after: Option<&EducationRow>,
) -> Result<(), AppError> {
    // The diploma may still be a data URL, which does not belong in the log.
    let state = |row: &EducationRow| {
        serde_json::json!({
            "employee_id": row.employee_id,
            "level": row.level,
            "year_in": row.year_in,
            "year_out": row.year_out,
            "school_name": row.school_name,
        })
    };
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employee_educations",
            entity_id: id,
            action,
            before_state: before.map(state),
            after_state: after.map(state),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(input): Json<EducationInput>,
) -> Result<Json<ApiResponse<EducationRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    check(&input)?;
    check_scan(&state, &auth, input.diploma_key.as_deref()).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, EducationRow>(&format!(
        "INSERT INTO m_employees.mod_employee_educations
             (id, scope_type, scope_id, employee_id, level, year_in, year_out, school_name,
              diploma_number, diploma_key)
         SELECT $1, scope_type, scope_id, id, $5, $6, $7, $8, $9, $10
         FROM m_employees.mod_employees
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING {COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(input.level.trim())
    .bind(input.year_in)
    .bind(input.year_out)
    .bind(cleaned(input.school_name.as_deref()))
    .bind(cleaned(input.diploma_number.as_deref()))
    .bind(cleaned(input.diploma_key.as_deref()))
    .fetch_optional(&mut *tx)
    .await
    .map_err(taken)?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Pegawai tidak ditemukan."))?;
    audit(&mut tx, &auth, row.id, "CREATED", None, Some(&row)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn locked(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    employee_id: Uuid,
    id: Uuid,
) -> Result<EducationRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as::<_, EducationRow>(&format!(
        "SELECT {COLUMNS} FROM m_employees.mod_employee_educations
         WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4
         FOR UPDATE"
    ))
    .bind(id)
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Riwayat pendidikan tidak ditemukan."))
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, id)): Path<(Uuid, Uuid)>,
    Json(mut input): Json<EducationInput>,
) -> Result<Json<ApiResponse<EducationRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    check_scan(&state, &auth, input.diploma_key.as_deref()).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = locked(&mut tx, &auth, employee_id, id).await?;
    // Without a new scan the stored one stays.
    if !filled(input.diploma_key.as_deref()) {
        input.diploma_key = before.diploma_key.clone();
    }
    check(&input)?;
    let row = sqlx::query_as::<_, EducationRow>(&format!(
        "UPDATE m_employees.mod_employee_educations
         SET level = $4, year_in = $5, year_out = $6, school_name = $7, diploma_number = $8,
             diploma_key = $9
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(input.level.trim())
    .bind(input.year_in)
    .bind(input.year_out)
    .bind(cleaned(input.school_name.as_deref()))
    .bind(cleaned(input.diploma_number.as_deref()))
    .bind(cleaned(input.diploma_key.as_deref()))
    .fetch_one(&mut *tx)
    .await
    .map_err(taken)?;
    audit(&mut tx, &auth, id, "UPDATED", Some(&before), Some(&row)).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn remove(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((employee_id, id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = locked(&mut tx, &auth, employee_id, id).await?;
    sqlx::query(
        "DELETE FROM m_employees.mod_employee_educations
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, &auth, id, "DELETED", Some(&before), None).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "id": id }))))
}

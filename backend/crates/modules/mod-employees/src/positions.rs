//! ACT-13: positions (`hr_positions`), position assignments (`hr_position_assignments`),
//! and GTK transfers/additional duties (`hr_transfers`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    input::optional_text,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    refs::{ensure_in_use, ensure_reference},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct PositionRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub level: String,
    pub equivalent_hours: i32,
    pub description: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreatePositionRequest {
    pub name: String,
    pub kind: String,
    pub level: Option<String>,
    pub equivalent_hours: Option<i32>,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PositionAssignmentRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub position_id: Uuid,
    pub sk_number: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub status: String,
    pub assignment_kind: Option<String>,
    pub tmt: Option<NaiveDate>,
    pub notes: Option<String>,
    /// Semester the assignment started in.
    pub period_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssignmentRequest {
    pub employee_id: Uuid,
    pub position_id: Uuid,
    pub sk_number: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub assignment_kind: Option<String>,
    pub tmt: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HrTransferRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub to_unit_id: Option<Uuid>,
    pub position_label: String,
    pub effective_on: NaiveDate,
    pub reason: Option<String>,
    pub status: String,
    pub sk_number: Option<String>,
    pub period_id: Option<Uuid>,
}

const TRANSFER_COLUMNS: &str = "id, employee_id, kind, from_unit_id, to_unit_id, position_label, \
     effective_on, reason, status, sk_number, period_id";

/// The institution the employee leaves is the active one and is not asked.
#[derive(Debug, Deserialize)]
pub struct CreateHrTransferRequest {
    pub employee_id: Uuid,
    /// `MUTASI` or `TUGAS_TAMBAHAN`.
    pub kind: String,
    pub to_unit_id: Option<Uuid>,
    pub position_label: String,
    pub effective_on: NaiveDate,
    pub reason: Option<String>,
    pub sk_number: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/positions", get(list_positions).post(create_position))
        .route(
            "/position-assignments",
            get(list_assignments).post(create_assignment),
        )
        .route("/transfers", get(list_transfers).post(create_transfer))
        .route("/transfers/{id}", patch(update_transfer))
        .route("/transfers/{id}/status", post(update_transfer_status))
}

fn invalid(code: &'static str, field: &str, message: &str) -> AppError {
    AppError::validation(
        code,
        None,
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: message.to_string(),
        }],
    )
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    table: &'static str,
    id: Uuid,
    action: &'static str,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table,
            entity_id: id,
            action,
            before_state: before,
            after_state: after,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

async fn list_positions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PositionRow>>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PositionRow>(
        "SELECT id, name, kind, level, equivalent_hours, description, status
         FROM m_employees.hr_positions
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_position(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePositionRequest>,
) -> Result<Json<ApiResponse<PositionRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PositionRow>(
        "INSERT INTO m_employees.hr_positions
            (id, scope_type, scope_id, name, kind, level, equivalent_hours, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, name, kind, level, equivalent_hours, description, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(
        req.level
            .unwrap_or_else(|| "LEMBAGA".into())
            .to_ascii_uppercase(),
    )
    .bind(req.equivalent_hours.unwrap_or(0))
    .bind(req.description.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PositionAssignmentRow>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PositionAssignmentRow>(
        "SELECT id, employee_id, position_id, sk_number, starts_on, ends_on, status, assignment_kind, tmt, notes, period_id
         FROM m_employees.hr_position_assignments
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (starts_on, id) < (SELECT starts_on, id FROM m_employees.hr_position_assignments WHERE id = $3))
        ORDER BY starts_on DESC, id DESC LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateAssignmentRequest>,
) -> Result<Json<ApiResponse<PositionAssignmentRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if req.ends_on.is_some_and(|end| end < req.starts_on) {
        return Err(invalid(
            "INVALID_DATE_RANGE",
            "ends_on",
            "Tanggal selesai tidak boleh sebelum tanggal mulai.",
        ));
    }
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (source, field, value) in [
        ("m_employees.mod_employees", "employee_id", req.employee_id),
        ("m_employees.hr_positions", "position_id", req.position_id),
    ] {
        ensure_reference(&mut *tx, source, field, &auth, Some(value)).await?;
    }
    ensure_in_use(
        &mut *tx,
        "m_employees.hr_positions",
        "position_id",
        Some(req.position_id),
        &["INACTIVE"],
        "Jabatan ini nonaktif. Aktifkan dulu atau pilih jabatan lain.",
    )
    .await?;
    let row = sqlx::query_as::<_, PositionAssignmentRow>(
        "INSERT INTO m_employees.hr_position_assignments
            (id, scope_type, scope_id, employee_id, position_id, sk_number, starts_on, ends_on, assignment_kind, tmt, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, employee_id, position_id, sk_number, starts_on, ends_on, status, assignment_kind, tmt, notes, period_id",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.position_id)
    .bind(req.sk_number.as_deref())
    .bind(req.starts_on)
    .bind(req.ends_on)
    .bind(optional_text(req.assignment_kind.as_deref(), "assignment_kind", 16)?.map(|v| v.to_ascii_uppercase()))
    .bind(req.tmt)
    .bind(optional_text(req.notes.as_deref(), "notes", 2000)?)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "hr_position_assignments",
        id,
        "CREATED",
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_transfers(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, HrTransferRow>(&format!(
        "SELECT {TRANSFER_COLUMNS}
         FROM m_employees.hr_transfers
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_employees.hr_transfers WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// Kind, destination, position, and reason after checking them against the workspace.
struct CheckedTransfer {
    kind: &'static str,
    to: Option<Uuid>,
    position: String,
    reason: Option<String>,
    sk_number: Option<String>,
}

async fn check_transfer(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    req: &CreateHrTransferRequest,
) -> Result<CheckedTransfer, AppError> {
    ensure_reference(
        &mut *conn,
        "m_employees.mod_employees",
        "employee_id",
        auth,
        Some(req.employee_id),
    )
    .await?;
    let kind = match req.kind.trim().to_ascii_uppercase().as_str() {
        "MUTASI" => "MUTASI",
        "TUGAS_TAMBAHAN" => "TUGAS_TAMBAHAN",
        _ => {
            return Err(invalid(
                "INVALID_TRANSFER_KIND",
                "kind",
                "Jenis adalah mutasi atau tugas tambahan.",
            ));
        }
    };
    let to = if kind == "MUTASI" {
        let target = req
            .to_unit_id
            .ok_or_else(|| invalid("TARGET_REQUIRED", "to_unit_id", "Pilih lembaga tujuan."))?;
        if Some(target) == auth.institution_id {
            return Err(invalid(
                "TRANSFER_TARGET_INVALID",
                "to_unit_id",
                "Lembaga tujuan harus berbeda dari lembaga asal.",
            ));
        }
        Some(target)
    } else {
        // An additional duty stays at the own institution unless another one is picked.
        req.to_unit_id.or(auth.institution_id)
    };
    ensure_reference(&mut *conn, "institutions", "to_unit_id", auth, to).await?;
    Ok(CheckedTransfer {
        kind,
        to,
        position: optional_text(Some(&req.position_label), "position_label", 120)?.ok_or_else(
            || {
                invalid(
                    "POSITION_REQUIRED",
                    "position_label",
                    "Jabatan wajib diisi.",
                )
            },
        )?,
        reason: optional_text(req.reason.as_deref(), "reason", 2000)?,
        sk_number: optional_text(req.sk_number.as_deref(), "sk_number", 80)?,
    })
}

async fn find_transfer(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<HrTransferRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as::<_, HrTransferRow>(&format!(
        "SELECT {TRANSFER_COLUMNS} FROM m_employees.hr_transfers
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Mutasi pegawai tidak ditemukan."))
}

async fn create_transfer(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHrTransferRequest>,
) -> Result<Json<ApiResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let checked = check_transfer(&mut tx, &auth, &req).await?;
    let row = sqlx::query_as::<_, HrTransferRow>(&format!(
        "INSERT INTO m_employees.hr_transfers
            (id, scope_type, scope_id, employee_id, kind, from_unit_id, to_unit_id,
             position_label, effective_on, reason, sk_number)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING {TRANSFER_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(checked.kind)
    .bind(auth.institution_id)
    .bind(checked.to)
    .bind(checked.position)
    .bind(req.effective_on)
    .bind(checked.reason)
    .bind(checked.sk_number)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "hr_transfers",
        id,
        "CREATED",
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /employees/transfers/{id}`: correct a transfer that nobody decided on yet.
async fn update_transfer(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(patch): Json<serde_json::Value>,
) -> Result<Json<ApiResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find_transfer(&mut tx, &auth, id).await?;
    if !matches!(before.status.as_str(), "DRAFT" | "SUBMITTED") {
        return Err(AppError::conflict(
            "TRANSFER_DECIDED",
            None,
            "Mutasi yang sudah diputuskan tidak dapat diubah.",
        ));
    }
    let unreadable =
        |_| AppError::bad_request("INVALID_PAYLOAD", "Isian mutasi pegawai tidak lengkap.");
    let mut merged = serde_json::to_value(&before).map_err(unreadable)?;
    if let (Some(target), Some(changes)) = (merged.as_object_mut(), patch.as_object()) {
        for (key, value) in changes {
            target.insert(key.clone(), value.clone());
        }
    }
    let req: CreateHrTransferRequest = serde_json::from_value(merged).map_err(unreadable)?;
    let checked = check_transfer(&mut tx, &auth, &req).await?;
    let row = sqlx::query_as::<_, HrTransferRow>(&format!(
        "UPDATE m_employees.hr_transfers SET employee_id = $4, kind = $5, to_unit_id = $6,
            position_label = $7, effective_on = $8, reason = $9, sk_number = $10,
            updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {TRANSFER_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(checked.kind)
    .bind(checked.to)
    .bind(checked.position)
    .bind(req.effective_on)
    .bind(checked.reason)
    .bind(checked.sk_number)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "hr_transfers",
        id,
        "UPDATED",
        serde_json::to_value(&before).ok(),
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

fn transition_allowed(current: &str, target: &str) -> bool {
    matches!(
        (current, target),
        ("DRAFT", "SUBMITTED" | "APPROVED" | "REJECTED")
            | ("SUBMITTED", "APPROVED" | "REJECTED")
            | ("APPROVED", "DONE")
    )
}

async fn update_transfer_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let target = req.status.trim().to_ascii_uppercase();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find_transfer(&mut tx, &auth, id).await?;
    if !transition_allowed(&before.status, &target) {
        return Err(invalid(
            "INVALID_STATUS_TRANSITION",
            "status",
            "Status mutasi tidak dapat diubah ke pilihan itu.",
        ));
    }
    let row = sqlx::query_as::<_, HrTransferRow>(&format!(
        "UPDATE m_employees.hr_transfers SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING {TRANSFER_COLUMNS}"
    ))
    .bind(&target)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "hr_transfers",
        id,
        "STATUS_CHANGED",
        Some(serde_json::json!({ "status": before.status })),
        Some(serde_json::json!({ "status": target })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::transition_allowed;

    #[test]
    fn a_decided_transfer_does_not_go_back() {
        assert!(transition_allowed("SUBMITTED", "APPROVED"));
        assert!(!transition_allowed("DRAFT", "DONE"));
        assert!(!transition_allowed("DONE", "DRAFT"));
        assert!(!transition_allowed("DRAFT", "BEBAS"));
    }
}

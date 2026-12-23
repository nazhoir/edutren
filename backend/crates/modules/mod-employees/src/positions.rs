//! ACT-13: positions (`hr_positions`), position assignments (`hr_position_assignments`),
//! and GTK transfers/additional duties (`hr_transfers`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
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
}

#[derive(Debug, Deserialize)]
pub struct CreateHrTransferRequest {
    pub employee_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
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
        .route("/transfers/{id}/status", post(update_transfer_status))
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
        "SELECT id, employee_id, position_id, sk_number, starts_on, ends_on, status, assignment_kind, tmt, notes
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
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PositionAssignmentRow>(
        "INSERT INTO m_employees.hr_position_assignments
            (id, scope_type, scope_id, employee_id, position_id, sk_number, starts_on, ends_on, assignment_kind, tmt, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, employee_id, position_id, sk_number, starts_on, ends_on, status, assignment_kind, tmt, notes",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.position_id)
    .bind(req.sk_number.as_deref())
    .bind(req.starts_on)
    .bind(req.ends_on)
    .bind(edutren_core::input::optional_text(req.assignment_kind.as_deref(), "assignment_kind", 16)?.map(|v| v.to_ascii_uppercase()))
    .bind(req.tmt)
    .bind(edutren_core::input::optional_text(req.notes.as_deref(), "notes", 2000)?)
    .fetch_one(&mut *tx)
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
    let rows = sqlx::query_as::<_, HrTransferRow>(
        "SELECT id, employee_id, kind, from_unit_id, to_unit_id, position_label,
                effective_on, reason, status, sk_number
         FROM m_employees.hr_transfers
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_employees.hr_transfers WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4",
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

async fn create_transfer(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHrTransferRequest>,
) -> Result<Json<ApiResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, HrTransferRow>(
        "INSERT INTO m_employees.hr_transfers
            (id, scope_type, scope_id, employee_id, kind, from_unit_id, to_unit_id,
             position_label, effective_on, reason, sk_number)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, employee_id, kind, from_unit_id, to_unit_id, position_label,
                   effective_on, reason, status, sk_number",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.from_unit_id)
    .bind(req.to_unit_id)
    .bind(req.position_label.trim())
    .bind(req.effective_on)
    .bind(req.reason.as_deref())
    .bind(edutren_core::input::optional_text(
        req.sk_number.as_deref(),
        "sk_number",
        80,
    )?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_transfer_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<HrTransferRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, HrTransferRow>(
        "UPDATE m_employees.hr_transfers SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING id, employee_id, kind, from_unit_id, to_unit_id, position_label,
                   effective_on, reason, status, sk_number",
    )
    .bind(req.status.trim().to_ascii_uppercase())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Mutasi pegawai tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

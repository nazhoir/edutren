//! ACT-12: PPDB online (`ppdb_waves`, `ppdb_applications`) dan mutasi peserta didik (`stu_transfers`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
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
pub struct PpdbWaveRow {
    pub id: Uuid,
    pub name: String,
    pub track: String,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub quota: i32,
    pub form_fee_minor: i64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateWaveRequest {
    pub name: String,
    pub track: String,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub quota: i32,
    pub form_fee_minor: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PpdbApplicationRow {
    pub id: Uuid,
    pub wave_id: Uuid,
    pub registration_number: String,
    pub nik: String,
    pub full_name: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateApplicationRequest {
    pub wave_id: Uuid,
    pub registration_number: String,
    pub nik: String,
    pub full_name: String,
    pub birth_date: NaiveDate,
    pub gender: Option<String>,
    pub origin_school: Option<String>,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TransferRow {
    pub id: Uuid,
    pub transfer_number: Option<String>,
    pub student_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub to_unit_id: Option<Uuid>,
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferRequest {
    pub student_id: Uuid,
    pub kind: String,
    pub from_unit_id: Option<Uuid>,
    pub to_unit_id: Option<Uuid>,
    pub school_name: Option<String>,
    pub reason: String,
    pub effective_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStatusRequest {
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ppdb-waves", get(list_waves).post(create_wave))
        .route("/ppdb-applications", get(list_apps).post(create_app))
        .route("/ppdb-applications/{id}", patch(update_app_status))
        .route("/transfers", get(list_transfers).post(create_transfer))
        .route("/transfers/{id}/status", post(update_transfer_status))
}

async fn list_waves(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PpdbWaveRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PpdbWaveRow>(
        "SELECT id, name, track, opens_on, closes_on, quota, form_fee_minor, status
         FROM m_students.ppdb_waves
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY opens_on DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_wave(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateWaveRequest>,
) -> Result<Json<ApiResponse<PpdbWaveRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.closes_on < req.opens_on {
        return Err(AppError::bad_request(
            "INVALID_DATE_RANGE",
            "Tanggal tutup harus setelah atau sama dengan tanggal buka.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PpdbWaveRow>(
        "INSERT INTO m_students.ppdb_waves
            (id, scope_type, scope_id, name, track, opens_on, closes_on, quota, form_fee_minor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id, name, track, opens_on, closes_on, quota, form_fee_minor, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.track.trim().to_ascii_uppercase())
    .bind(req.opens_on)
    .bind(req.closes_on)
    .bind(req.quota)
    .bind(req.form_fee_minor.unwrap_or(0))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_apps(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PpdbApplicationRow>(
        "SELECT id, wave_id, registration_number, nik, full_name, birth_date, gender, origin_school, status
         FROM m_students.ppdb_applications
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_students.ppdb_applications WHERE id = $3))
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

async fn create_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateApplicationRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PpdbApplicationRow>(
        "INSERT INTO m_students.ppdb_applications
            (id, scope_type, scope_id, wave_id, registration_number, nik, full_name,
             birth_date, gender, origin_school, guardian_name, guardian_phone)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING id, wave_id, registration_number, nik, full_name, birth_date, gender, origin_school, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.wave_id)
    .bind(req.registration_number.trim())
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(req.birth_date)
    .bind(req.gender.as_deref())
    .bind(req.origin_school.as_deref())
    .bind(req.guardian_name.as_deref())
    .bind(req.guardian_phone.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_app_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStatusRequest>,
) -> Result<Json<ApiResponse<PpdbApplicationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PpdbApplicationRow>(
        "UPDATE m_students.ppdb_applications SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING id, wave_id, registration_number, nik, full_name, birth_date, gender, origin_school, status",
    )
    .bind(req.status.trim().to_ascii_uppercase())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Pendaftaran PPDB tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_transfers(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TransferRow>(
        "SELECT id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                school_name, reason, effective_on, status
         FROM m_students.stu_transfers
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_students.stu_transfers WHERE id = $3))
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
    Json(req): Json<CreateTransferRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, TransferRow>(
        "INSERT INTO m_students.stu_transfers
            (id, scope_type, scope_id, student_id, kind, from_unit_id, to_unit_id,
             school_name, reason, effective_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                   school_name, reason, effective_on, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.from_unit_id)
    .bind(req.to_unit_id)
    .bind(req.school_name.as_deref())
    .bind(req.reason.trim())
    .bind(req.effective_on)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_transfer_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStatusRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, TransferRow>(
        "UPDATE m_students.stu_transfers SET status = $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING id, transfer_number, student_id, kind, from_unit_id, to_unit_id,
                   school_name, reason, effective_on, status",
    )
    .bind(req.status.trim().to_ascii_uppercase())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Data mutasi tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

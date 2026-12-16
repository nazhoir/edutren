//! ACT-16 & ACT-18: pengaturan akademik (tahun ajaran, mapel, ruang, slot jam, kalender)
//! serta batch kenaikan kelas/kelulusan.

use axum::{Json, Router, extract::State, routing::get};
use chrono::NaiveDate;
use postren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};
use postren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct AcademicYearRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAcademicYearRequest {
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubjectRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub category: String,
    pub weekly_hours: i32,
    pub kktp_default: i32,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubjectRequest {
    pub code: String,
    pub name: String,
    pub category: String,
    pub weekly_hours: Option<i32>,
    pub kktp_default: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RoomRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub capacity: Option<i32>,
    pub building: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoomRequest {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub capacity: Option<i32>,
    pub building: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CalendarEventRow {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub audience: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCalendarEventRequest {
    pub title: String,
    pub kind: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub audience: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PromotionBatchRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreatePromotionBatchRequest {
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/years", get(list_years).post(create_year))
        .route("/subjects", get(list_subjects).post(create_subject))
        .route("/rooms", get(list_rooms).post(create_room))
        .route("/calendar-events", get(list_events).post(create_event))
        .route("/promotions", get(list_promotions).post(create_promotion))
}

async fn list_years(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AcademicYearRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, AcademicYearRow>(
        "SELECT id, name, starts_on, ends_on, status FROM m_academic.edu_academic_years
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY starts_on DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_year(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateAcademicYearRequest>,
) -> Result<Json<ApiResponse<AcademicYearRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.ends_on < req.starts_on {
        return Err(AppError::bad_request(
            "INVALID_DATE_RANGE",
            "Tanggal selesai harus setelah tanggal mulai.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, AcademicYearRow>(
        "INSERT INTO m_academic.edu_academic_years (id, scope_type, scope_id, name, starts_on, ends_on)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, name, starts_on, ends_on, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.starts_on)
    .bind(req.ends_on)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_subjects(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SubjectRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, SubjectRow>(
        "SELECT id, code, name, category, weekly_hours, kktp_default, status FROM m_academic.edu_subjects
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_subject(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSubjectRequest>,
) -> Result<Json<ApiResponse<SubjectRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, SubjectRow>(
        "INSERT INTO m_academic.edu_subjects (id, scope_type, scope_id, code, name, category, weekly_hours, kktp_default)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, code, name, category, weekly_hours, kktp_default, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.category.trim().to_ascii_uppercase())
    .bind(req.weekly_hours.unwrap_or(2))
    .bind(req.kktp_default.unwrap_or(75))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_rooms(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RoomRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RoomRow>(
        "SELECT id, code, name, kind, capacity, building, status FROM m_academic.edu_rooms
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_room(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRoomRequest>,
) -> Result<Json<ApiResponse<RoomRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, RoomRow>(
        "INSERT INTO m_academic.edu_rooms (id, scope_type, scope_id, code, name, kind, capacity, building)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, code, name, kind, capacity, building, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.capacity)
    .bind(req.building.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_events(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CalendarEventRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CalendarEventRow>(
        "SELECT id, title, kind, starts_on, ends_on, audience FROM m_academic.edu_calendar_events
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY starts_on",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_event(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCalendarEventRequest>,
) -> Result<Json<ApiResponse<CalendarEventRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, CalendarEventRow>(
        "INSERT INTO m_academic.edu_calendar_events (id, scope_type, scope_id, title, kind, starts_on, ends_on, audience)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, title, kind, starts_on, ends_on, audience",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.title.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.starts_on)
    .bind(req.ends_on)
    .bind(
        req.audience
            .unwrap_or_else(|| "SEMUA".into())
            .to_ascii_uppercase(),
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_promotions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PromotionBatchRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PromotionBatchRow>(
        "SELECT id, name, kind, period_from_id, academic_year_to, status FROM m_academic.edu_promotion_batches
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY created_at DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePromotionBatchRequest>,
) -> Result<Json<ApiResponse<PromotionBatchRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PromotionBatchRow>(
        "INSERT INTO m_academic.edu_promotion_batches (id, scope_type, scope_id, name, kind, period_from_id, academic_year_to)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, name, kind, period_from_id, academic_year_to, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.period_from_id)
    .bind(req.academic_year_to.trim())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

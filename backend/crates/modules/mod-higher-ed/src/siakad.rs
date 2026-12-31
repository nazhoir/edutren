//! ACT-22: SIAKAD Perguruan Tinggi (`pt_courses`, `pt_class_offerings`, `pt_krs_items`,
//! `pt_grades`, `pt_ceremonies`, `pt_tracer_studies`).

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::refs::ensure_reference;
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
pub struct CourseRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub credits: i16,
    pub semester_no: Option<i16>,
    pub is_active: bool,
    pub study_program_id: Option<Uuid>,
    pub prerequisite_course_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCourseRequest {
    pub study_program_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub credits: i16,
    pub semester_no: Option<i16>,
    pub prerequisite_course_id: Option<Uuid>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OfferingRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub course_id: Uuid,
    pub class_code: String,
    pub room: Option<String>,
    pub capacity: i32,
    pub lecturer_employee_id: Option<Uuid>,
    pub schedule_label: Option<String>,
    /// The caller fills in the grades of this class.
    pub taught_by_me: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateOfferingRequest {
    pub period_id: Uuid,
    pub course_id: Uuid,
    pub class_code: String,
    pub room: Option<String>,
    pub capacity: Option<i32>,
    pub lecturer_employee_id: Option<Uuid>,
    pub schedule_label: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CeremonyRow {
    pub id: Uuid,
    pub name: String,
    pub held_on: NaiveDate,
    pub location: Option<String>,
    pub status: String,
    pub quota: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCeremonyRequest {
    pub name: String,
    pub held_on: NaiveDate,
    pub location: Option<String>,
    pub quota: Option<i32>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/courses", get(list_courses).post(create_course))
        .route(
            "/class-offerings",
            get(list_offerings).post(create_offering),
        )
        .route("/ceremonies", get(list_ceremonies).post(create_ceremony))
}

async fn list_courses(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CourseRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CourseRow>(
        "SELECT id, code, name, credits, semester_no, is_active, study_program_id, prerequisite_course_id FROM m_academic.pt_courses
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_course(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCourseRequest>,
) -> Result<Json<ApiResponse<CourseRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1..=12).contains(&req.credits) {
        return Err(AppError::bad_request(
            "INVALID_CREDITS",
            "SKS harus antara 1 sampai 12.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_academic.pt_courses",
        "prerequisite_course_id",
        &auth,
        req.prerequisite_course_id,
    )
    .await?;
    ensure_reference(
        &mut *tx,
        "study-programs",
        "study_program_id",
        &auth,
        req.study_program_id,
    )
    .await?;
    let row = sqlx::query_as::<_, CourseRow>(
        "INSERT INTO m_academic.pt_courses (id, scope_type, scope_id, study_program_id, code, name, credits, semester_no, prerequisite_course_id, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, code, name, credits, semester_no, is_active, study_program_id, prerequisite_course_id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.study_program_id)
    .bind(req.code.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.credits)
    .bind(req.semester_no)
    .bind(req.prerequisite_course_id)
    .bind(req.is_active.unwrap_or(true))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_offerings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<OfferingRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, OfferingRow>(
        "SELECT id, period_id, course_id, class_code, room, capacity, lecturer_employee_id, schedule_label,
                COALESCE(lecturer_employee_id = $5, FALSE) AS taught_by_me FROM m_academic.pt_class_offerings
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (class_code, id) > (SELECT class_code, id FROM m_academic.pt_class_offerings WHERE id = $3))
        ORDER BY class_code, id LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_offering(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateOfferingRequest>,
) -> Result<Json<ApiResponse<OfferingRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let me = auth.linked_employee(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "employees",
        "lecturer_employee_id",
        &auth,
        req.lecturer_employee_id,
    )
    .await?;
    ensure_reference(&mut *tx, "periods", "period_id", &auth, Some(req.period_id)).await?;
    ensure_reference(
        &mut *tx,
        "m_academic.pt_courses",
        "course_id",
        &auth,
        Some(req.course_id),
    )
    .await?;
    let row = sqlx::query_as::<_, OfferingRow>(
        "INSERT INTO m_academic.pt_class_offerings (id, scope_type, scope_id, period_id, course_id, class_code, room, capacity, lecturer_employee_id, schedule_label)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, period_id, course_id, class_code, room, capacity, lecturer_employee_id, schedule_label,
                   COALESCE(lecturer_employee_id = $11, FALSE) AS taught_by_me",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.course_id)
    .bind(req.class_code.trim())
    .bind(req.room.as_deref())
    .bind(req.capacity.unwrap_or(40))
    .bind(req.lecturer_employee_id)
    .bind(edutren_core::input::optional_text(req.schedule_label.as_deref(), "schedule_label", 120)?)
    .bind(me)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_ceremonies(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CeremonyRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CeremonyRow>(
        "SELECT id, name, held_on, location, status, quota FROM m_academic.pt_ceremonies
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY held_on DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_ceremony(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCeremonyRequest>,
) -> Result<Json<ApiResponse<CeremonyRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, CeremonyRow>(
        "INSERT INTO m_academic.pt_ceremonies (id, scope_type, scope_id, name, held_on, location, quota)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, name, held_on, location, status, quota",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.held_on)
    .bind(req.location.as_deref())
    .bind(req.quota)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

//! ACT-19: full pesantren features (`pst_halaqahs`, `pst_kitabs`, `pst_prayer_attendance`,
//! `pst_visits`, `pst_room_inspections`). Santri violations moved to the Violation
//! Points module (`mod-discipline`, migration `20261210000115_discipline_module.sql`).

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
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct HalaqahRow {
    /// Semester the halaqah started in.
    pub period_id: Option<Uuid>,
    pub id: Uuid,
    pub name: String,
    pub teacher_employee_id: Option<Uuid>,
    pub schedule_label: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateHalaqahRequest {
    pub name: String,
    pub teacher_employee_id: Option<Uuid>,
    pub schedule_label: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct KitabRow {
    pub id: Uuid,
    pub title: String,
    pub author: Option<String>,
    pub fan: Option<String>,
    pub total_pages: Option<i32>,
    pub level_label: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateKitabRequest {
    pub title: String,
    pub author: Option<String>,
    pub fan: Option<String>,
    pub total_pages: Option<i32>,
    pub level_label: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct VisitRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub visitor_name: String,
    pub visit_date: NaiveDate,
    pub slot_label: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateVisitRequest {
    pub student_id: Uuid,
    pub visitor_name: String,
    pub visit_date: NaiveDate,
    pub slot_label: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/halaqahs", get(list_halaqahs).post(create_halaqah))
        .route("/kitabs", get(list_kitabs).post(create_kitab))
        .route("/visits", get(list_visits).post(create_visit))
}

async fn list_halaqahs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<HalaqahRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, HalaqahRow>(
        "SELECT id, name, teacher_employee_id, schedule_label, status, period_id FROM m_boarding.pst_halaqahs
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_halaqah(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHalaqahRequest>,
) -> Result<Json<ApiResponse<HalaqahRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "employees",
        "teacher_employee_id",
        &auth,
        req.teacher_employee_id,
    )
    .await?;
    let row = sqlx::query_as::<_, HalaqahRow>(
        "INSERT INTO m_boarding.pst_halaqahs (id, scope_type, scope_id, name, teacher_employee_id, schedule_label)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, name, teacher_employee_id, schedule_label, status, period_id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.teacher_employee_id)
    .bind(req.schedule_label.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_kitabs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<KitabRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, KitabRow>(
        "SELECT id, title, author, fan, total_pages, level_label FROM m_boarding.pst_kitabs
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY title",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_kitab(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateKitabRequest>,
) -> Result<Json<ApiResponse<KitabRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, KitabRow>(
        "INSERT INTO m_boarding.pst_kitabs (id, scope_type, scope_id, title, author, fan, total_pages, level_label)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, title, author, fan, total_pages, level_label",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.title.trim())
    .bind(req.author.as_deref())
    .bind(req.fan.as_deref())
    .bind(req.total_pages)
    .bind(edutren_core::input::optional_text(req.level_label.as_deref(), "level_label", 40)?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_visits(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<VisitRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, VisitRow>(
        "SELECT id, student_id, visitor_name, visit_date, slot_label, status FROM m_boarding.pst_visits
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR (visit_date, id) < (SELECT visit_date, id FROM m_boarding.pst_visits WHERE id = $3))
         ORDER BY visit_date DESC, id DESC LIMIT $4",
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

async fn create_visit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateVisitRequest>,
) -> Result<Json<ApiResponse<VisitRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "students",
        "student_id",
        &auth,
        Some(req.student_id),
    )
    .await?;
    let row = sqlx::query_as::<_, VisitRow>(
        "INSERT INTO m_boarding.pst_visits (id, scope_type, scope_id, student_id, visitor_name, visit_date, slot_label, qr_token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, student_id, visitor_name, visit_date, slot_label, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.visitor_name.trim())
    .bind(req.visit_date)
    .bind(req.slot_label.as_deref())
    .bind(format!("VST-{id}"))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

//! ACT-20: full extension of the counseling (BK) module (`bk_programs`, `bk_referrals`, `bk_requests`).

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    input::{field_error, one_of, required_text},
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
pub struct ProgramRow {
    pub period_id: Option<Uuid>,
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub component: String,
    pub field: String,
    pub objective: String,
    pub status: String,
    pub target_group: Option<String>,
    pub planned_hours: Option<i32>,
    pub evaluation: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProgramRequest {
    pub name: String,
    pub kind: String,
    pub component: String,
    pub field: String,
    pub objective: String,
    pub target_group: Option<String>,
    pub planned_hours: Option<i32>,
    pub evaluation: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BkRequestRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub requested_by: String,
    pub topic: String,
    pub description: String,
    pub preferred_on: Option<NaiveDate>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBkRequest {
    pub student_id: Uuid,
    pub requested_by: String,
    pub topic: String,
    pub description: String,
    pub preferred_on: Option<NaiveDate>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/programs", get(list_programs).post(create_program))
        .route("/requests", get(list_requests).post(create_request))
}

async fn list_programs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ProgramRow>>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, ProgramRow>(
        "SELECT id, name, kind, component, field, objective, status, target_group, planned_hours, evaluation, period_id FROM m_counseling.bk_programs
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY created_at DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_program(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateProgramRequest>,
) -> Result<Json<ApiResponse<ProgramRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let name = required_text(&req.name, "name", 200)?;
    let kind = one_of(&req.kind, "kind", &["TAHUNAN", "SEMESTERAN"])?;
    let component = one_of(
        &req.component,
        "component",
        &["LAYANAN_DASAR", "PEMINATAN", "RESPONSIF", "DUKUNGAN_SISTEM"],
    )?;
    let field = one_of(
        &req.field,
        "field",
        &["PRIBADI", "SOSIAL", "BELAJAR", "KARIR"],
    )?;
    let objective = required_text(&req.objective, "objective", 4000)?;
    if req.planned_hours.is_some_and(|hours| hours < 0) {
        return Err(field_error(
            "planned_hours",
            "VALUE_OUT_OF_RANGE",
            "Isi 0 atau lebih.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ProgramRow>(
        "INSERT INTO m_counseling.bk_programs (id, scope_type, scope_id, name, kind, component, field, objective, target_group, planned_hours, evaluation)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, name, kind, component, field, objective, status, target_group, planned_hours, evaluation, period_id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(kind)
    .bind(component)
    .bind(field)
    .bind(objective)
    .bind(edutren_core::input::optional_text(req.target_group.as_deref(), "target_group", 120)?)
    .bind(req.planned_hours)
    .bind(edutren_core::input::optional_text(req.evaluation.as_deref(), "evaluation", 4000)?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BkRequestRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, BkRequestRow>(
        "SELECT id, student_id, requested_by, topic, description, preferred_on, status, created_at FROM m_counseling.bk_requests
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_counseling.bk_requests WHERE id = $3))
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

async fn create_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBkRequest>,
) -> Result<Json<ApiResponse<BkRequestRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, BkRequestRow>(
        "INSERT INTO m_counseling.bk_requests (id, scope_type, scope_id, student_id, requested_by, topic, description, preferred_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, student_id, requested_by, topic, description, preferred_on, status, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.requested_by.trim().to_ascii_uppercase())
    .bind(req.topic.trim().to_ascii_uppercase())
    .bind(req.description.trim())
    .bind(req.preferred_on)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

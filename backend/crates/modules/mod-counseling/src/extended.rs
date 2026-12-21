//! ACT-20: full extension of the counseling (BK) module (`bk_programs`, `bk_referrals`, `bk_requests`).

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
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
pub struct ProgramRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub component: String,
    pub field: String,
    pub objective: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateProgramRequest {
    pub name: String,
    pub kind: String,
    pub component: String,
    pub field: String,
    pub objective: String,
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
        "SELECT id, name, kind, component, field, objective, status FROM m_counseling.bk_programs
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
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ProgramRow>(
        "INSERT INTO m_counseling.bk_programs (id, scope_type, scope_id, name, kind, component, field, objective)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, name, kind, component, field, objective, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.component.trim().to_ascii_uppercase())
    .bind(req.field.trim().to_ascii_uppercase())
    .bind(req.objective.trim())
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
        "SELECT id, student_id, requested_by, topic, description, preferred_on, status FROM m_counseling.bk_requests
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
         RETURNING id, student_id, requested_by, topic, description, preferred_on, status",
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

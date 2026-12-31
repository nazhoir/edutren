mod members;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/extracurriculars",
            get(list_extracurriculars).post(create_extracurricular),
        )
        .route(
            "/extracurriculars/mine",
            get(members::list_my_extracurriculars),
        )
        .route(
            "/extracurriculars/{id}/members",
            get(members::show_extracurricular_members).patch(members::save_extracurricular_members),
        )
        .route("/orgs", get(list_orgs).post(create_org))
}

#[derive(Debug, Deserialize)]
pub struct CreateExtracurricularRequest {
    pub name: String,
    pub coach_employee_id: Option<Uuid>,
    pub schedule_note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ExtracurricularRow {
    pub id: Uuid,
    pub name: String,
    pub coach_employee_id: Option<Uuid>,
    pub schedule_note: Option<String>,
    /// The caller fills in the members and grades of this activity.
    pub coached_by_me: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_extracurriculars(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ExtracurricularRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let me = auth.linked_employee(&state.pool).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ExtracurricularRow>(
        r#"
        SELECT id, name, coach_employee_id, schedule_note,
               COALESCE(coach_employee_id = $5, FALSE) AS coached_by_me, created_at
        FROM m_student_affairs.saf_extracurriculars
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_student_affairs.saf_extracurriculars WHERE id = $3))
        ORDER BY name, id LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(me)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_extracurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateExtracurricularRequest>,
) -> Result<Json<ApiResponse<ExtracurricularRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "SAF_NAME_INVALID",
            Some("FR-EDU-10"),
            "Nama ekskul wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(coach) = req.coach_employee_id
        && !edutren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, coach)
            .await?
    {
        return Err(AppError::not_found(
            "SAF_COACH_NOT_FOUND",
            "Pembina tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_extracurriculars
            (id, scope_type, scope_id, name, coach_employee_id, schedule_note)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(req.coach_employee_id)
    .bind(
        req.schedule_note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_EXTRACURRICULAR_DUPLICATE",
            Some("FR-EDU-10"),
            "Nama ekskul sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, ExtracurricularRow>(
        r#"
        SELECT id, name, coach_employee_id, schedule_note,
               COALESCE(coach_employee_id = $4, FALSE) AS coached_by_me, created_at
        FROM m_student_affairs.saf_extracurriculars WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.linked_employee(&state.pool).await?)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateOrgRequest {
    pub name: String,
    pub org_type: String,
    /// Empty: the current academic year.
    #[serde(default)]
    pub period_label: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OrgRow {
    pub period_id: Option<Uuid>,
    pub id: Uuid,
    pub name: String,
    pub org_type: String,
    pub period_label: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_orgs(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<OrgRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // period_label DESC, name ASC, id ASC: the cursor is compared part by part.
    let rows = sqlx::query_as::<_, OrgRow>(
        r#"
        SELECT id, name, org_type, period_label, period_id, created_at
        FROM m_student_affairs.saf_student_orgs
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR period_label < (
                SELECT period_label FROM m_student_affairs.saf_student_orgs WHERE id = $3)
              OR (period_label = (
                    SELECT period_label FROM m_student_affairs.saf_student_orgs WHERE id = $3)
                  AND (name, id) > (
                    SELECT name, id FROM m_student_affairs.saf_student_orgs WHERE id = $3)))
        ORDER BY period_label DESC, name, id LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

pub async fn create_org(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateOrgRequest>,
) -> Result<Json<ApiResponse<OrgRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "SAF_NAME_INVALID",
            Some("FR-EDU-10"),
            "Nama organisasi wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let org_type = allowed(
        &req.org_type,
        &["OSIS", "OPPM", "BEM"],
        "org_type",
        "SAF_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let period_label = if req.period_label.trim().is_empty() {
        // Without a period the organisation serves the current academic year.
        edutren_core::refs::current_academic_year(&state.pool, scope_type.as_str(), scope_id)
            .await?
    } else {
        clean_text(&req.period_label, 40)
    }
    .ok_or_else(|| {
        invalid(
            "period_label",
            "SAF_PERIOD_INVALID",
            Some("FR-EDU-10"),
            "Periode wajib diisi, maksimal 40 karakter.",
            &req.period_label,
        )
    })?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_student_orgs (id, scope_type, scope_id, name, org_type, period_label)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, org_type, period_label) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(org_type)
    .bind(&period_label)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_ORG_DUPLICATE",
            Some("FR-EDU-10"),
            "Organisasi dengan tipe dan periode itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, OrgRow>(
        "SELECT id, name, org_type, period_label, period_id, created_at FROM m_student_affairs.saf_student_orgs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_org_types() {
        assert_eq!(
            allowed(
                "osis",
                &["OSIS", "OPPM", "BEM"],
                "org_type",
                "SAF_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "OSIS"
        );
        assert!(
            allowed(
                "KARANG_TARUNA",
                &["OSIS", "OPPM", "BEM"],
                "org_type",
                "SAF_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }
}

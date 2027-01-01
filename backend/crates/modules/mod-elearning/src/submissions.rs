//! ACT-21: LMS assignment submission & grading (`lms_submissions`).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::{DateTime, Utc};
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, auth_grants, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, FieldError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct SubmissionRow {
    pub id: Uuid,
    pub assignment_id: Uuid,
    pub student_id: Uuid,
    pub answer_text: Option<String>,
    pub file_key: Option<String>,
    pub score: Option<f64>,
    pub feedback: Option<String>,
    pub status: String,
    pub submitted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct SubmitRequest {
    pub assignment_id: Uuid,
    pub student_id: Uuid,
    pub answer_text: Option<String>,
    pub file_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GradeSubmissionRequest {
    pub score: f64,
    pub feedback: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/submissions",
            get(list_submissions).post(submit_assignment),
        )
        .route("/submissions/{id}/grade", patch(grade_submission))
        .route("/assignments/{id}/submit", post(submit_assignment))
}

async fn list_submissions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, SubmissionRow>(
        "SELECT id, assignment_id, student_id, answer_text, file_key,
                score::float8 AS score, feedback, status, submitted_at
         FROM m_elearning.lms_submissions
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_elearning.lms_submissions WHERE id = $3))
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

async fn submit_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SubmitRequest>,
) -> Result<Json<ApiResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    // A pupil hands in their own work; a teacher may record it for the pupil.
    if !auth_grants(&auth, Permission::TeachingWrite) && !auth.is_superadmin {
        auth.require_self_student(&state.pool, req.student_id)
            .await?;
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_elearning.lms_assignments",
        "assignment_id",
        &auth,
        Some(req.assignment_id),
    )
    .await?;
    ensure_reference(
        &mut *tx,
        "students",
        "student_id",
        &auth,
        Some(req.student_id),
    )
    .await?;
    let row = sqlx::query_as::<_, SubmissionRow>(
        "INSERT INTO m_elearning.lms_submissions
            (id, scope_type, scope_id, assignment_id, student_id, answer_text, file_key, status, submitted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'SUBMITTED', NOW())
         ON CONFLICT (assignment_id, student_id) DO UPDATE SET
            answer_text = EXCLUDED.answer_text,
            file_key = EXCLUDED.file_key,
            status = 'SUBMITTED',
            submitted_at = NOW(),
            updated_at = NOW()
         RETURNING id, assignment_id, student_id, answer_text, file_key,
                   score::float8 AS score, feedback, status, submitted_at",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.assignment_id)
    .bind(req.student_id)
    .bind(req.answer_text.as_deref())
    .bind(req.file_key.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn grade_submission(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<GradeSubmissionRequest>,
) -> Result<Json<ApiResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, SubmissionRow>(
        "UPDATE m_elearning.lms_submissions SET
            score = $1,
            feedback = $2,
            status = 'GRADED',
            updated_at = NOW()
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5
         RETURNING id, assignment_id, student_id, answer_text, file_key,
                   score::float8 AS score, feedback, status, submitted_at",
    )
    .bind(req.score)
    .bind(req.feedback.as_deref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Pengumpulan tugas tidak ditemukan."))?;
    let context: Option<(i16, Uuid, String, String)> = sqlx::query_as(
        r#"
        SELECT a.max_score, c.study_group_id, c.subject, c.title
        FROM m_elearning.lms_assignments a
        JOIN m_elearning.lms_courses c ON c.id = a.course_id
        WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3
        "#,
    )
    .bind(row.assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((max_score, study_group_id, subject, course_title)) = context {
        if !(0.0..=f64::from(max_score)).contains(&req.score) {
            return Err(AppError::validation(
                "INVALID_SCORE",
                None,
                format!("Nilai tugas ini harus 0 sampai {max_score}."),
                vec![FieldError {
                    field: "score".to_string(),
                    issue: format!("Isi 0 sampai {max_score}."),
                }],
            ));
        }
        let normalized = ((req.score / f64::from(max_score.max(1))) * 100.0).clamp(0.0, 100.0);
        let normalized = (normalized * 100.0).round() / 100.0;
        let note = format!("LMS: {course_title}");
        mod_academic::sync_external_score_tx(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            &mod_academic::ExternalScore {
                study_group_id,
                subject: &subject,
                student_id: row.student_id,
                score: normalized,
                source_type: "LMS",
                source_id: row.id,
                note: Some(&note),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

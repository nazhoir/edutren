//! Quizzes of a class: questions come from a CBT question bank and students work on them in the
//! exam room of the CBT module.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, KeysetQuery, ModuleCode, PaginatedResponse,
    http_helpers::{clean_text, invalid},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/courses/{id}/quizzes", get(list_quizzes).post(create_quiz))
        .route("/quizzes/{id}", delete(delete_quiz))
        .route("/quizzes/{id}/results", get(quiz_results))
}

#[derive(Debug, Deserialize)]
pub struct CreateQuizRequest {
    pub title: String,
    pub quiz_type: Option<String>,
    pub kktp: Option<i16>,
    pub bank_id: Uuid,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: DateTime<Utc>,
    pub duration_minutes: Option<i16>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct QuizRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub quiz_type: String,
    pub kktp: i16,
    pub question_count: i16,
    pub bank_id: Option<Uuid>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub duration_minutes: Option<i16>,
    pub cbt_session_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, course_id, title, quiz_type, kktp, question_count, bank_id, starts_at,
    ends_at, duration_minutes, cbt_session_id, created_at";

/// Times and the number of questions can be changed on the exam, so they are read from there.
pub(crate) async fn refresh(
    tx: &mut sqlx::PgConnection,
    rows: &mut [QuizRow],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = rows.iter().filter_map(|row| row.cbt_session_id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let sessions = mod_cbt::quiz::quiz_sessions(tx, &ids).await?;
    for row in rows {
        let session = sessions
            .iter()
            .find(|session| Some(session.session_id) == row.cbt_session_id);
        if let Some(session) = session {
            row.starts_at = Some(session.starts_at);
            row.ends_at = Some(session.ends_at);
            row.duration_minutes = Some(session.duration_minutes);
            row.question_count = i16::try_from(session.question_count).unwrap_or(i16::MAX);
        }
    }
    Ok(())
}

/// Quizzes of one class, the newest first.
pub(crate) async fn of_course(
    tx: &mut sqlx::PgConnection,
    (scope_type, scope_id): (&str, Uuid),
    course_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<Vec<QuizRow>, AppError> {
    let mut rows: Vec<QuizRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_elearning.lms_quizzes
         WHERE course_id = $1 AND scope_type = $2 AND scope_id = $3
           AND ($4::uuid IS NULL OR (created_at, id) < (
                SELECT created_at, id FROM m_elearning.lms_quizzes WHERE id = $4))
         ORDER BY created_at DESC, id DESC LIMIT $5"
    ))
    .bind(course_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(cursor)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    refresh(tx, &mut rows).await?;
    Ok(rows)
}

async fn list_quizzes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<QuizRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = of_course(
        &mut tx,
        (scope_type.as_str(), scope_id),
        course_id,
        page.cursor,
        limit + 1,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_quiz(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Json(req): Json<CreateQuizRequest>,
) -> Result<Json<ApiResponse<QuizRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "LMS_TITLE_INVALID",
            Some("FR-EDU-07"),
            "Judul kuis wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let quiz_type = match req.quiz_type.as_deref().map(str::trim) {
        None | Some("") => "QUIZ",
        Some(value) if value.eq_ignore_ascii_case("REMEDIAL") => "REMEDIAL",
        Some(value) if value.eq_ignore_ascii_case("QUIZ") => "QUIZ",
        Some(value) => {
            return Err(invalid(
                "quiz_type",
                "LMS_QUIZ_TYPE_INVALID",
                Some("FR-EDU-07"),
                "Jenis kuis harus Kuis atau Remedial.",
                value,
            ));
        }
    };
    let kktp = req.kktp.unwrap_or(75);
    if !(0..=100).contains(&kktp) {
        return Err(invalid(
            "kktp",
            "LMS_KKTP_INVALID",
            Some("FR-EDU-07"),
            "KKTP harus 0 sampai 100.",
            &kktp.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !state
        .modules
        .is_enabled(scope_type, scope_id, ModuleCode::Cbt)
        .await?
    {
        return Err(AppError::conflict(
            "CBT_NOT_ACTIVE",
            None,
            "Kuis memakai bank soal. Aktifkan modul Ujian CBT dulu di menu Aplikasi.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let course: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT study_group_id, status FROM m_elearning.lms_courses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (study_group_id, status) = course.ok_or_else(|| {
        AppError::not_found("LMS_COURSE_NOT_FOUND", "Kelas daring tidak ditemukan.")
    })?;
    if status == "ARCHIVED" {
        return Err(AppError::conflict(
            "REFERENCE_NOT_IN_USE",
            None,
            "Kelas daring ini sudah diarsipkan.",
        ));
    }
    let starts_at = req.starts_at.unwrap_or_else(Utc::now);
    let duration_minutes = req.duration_minutes.unwrap_or(30);
    let session_id = mod_cbt::quiz::schedule_quiz(
        &mut tx,
        &auth,
        &mod_cbt::quiz::QuizPlan {
            bank_id: req.bank_id,
            study_group_id,
            title: &title,
            starts_at,
            ends_at: req.ends_at,
            duration_minutes,
        },
    )
    .await?;
    let row: QuizRow = sqlx::query_as(&format!(
        "INSERT INTO m_elearning.lms_quizzes
            (id, scope_type, scope_id, course_id, title, quiz_type, kktp, bank_id, starts_at,
             ends_at, duration_minutes, cbt_session_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING {COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(&title)
    .bind(quiz_type)
    .bind(kktp)
    .bind(req.bank_id)
    .bind(starts_at)
    .bind(req.ends_at)
    .bind(duration_minutes)
    .bind(session_id)
    .fetch_one(&mut *tx)
    .await?;
    let mut rows = [row];
    refresh(&mut tx, &mut rows).await?;
    let [row] = rows;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "QUIZ_SCHEDULED",
            table: "lms_quizzes",
            id: row.id,
            before: None,
            after: Some(json!({ "title": title, "cbt_session_id": session_id })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Title, KKTP, and session of a quiz in the active workspace.
async fn quiz_in_scope(
    tx: &mut sqlx::PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<QuizRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_elearning.lms_quizzes
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| AppError::not_found("LMS_QUIZ_NOT_FOUND", "Kuis tidak ditemukan."))
}

/// Remove a quiz nobody worked on yet, together with its exam.
async fn delete_quiz(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let quiz = quiz_in_scope(&mut tx, &auth, id).await?;
    if let Some(session_id) = quiz.cbt_session_id {
        mod_cbt::quiz::cancel_quiz(&mut tx, &auth, session_id).await?;
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "DELETE FROM m_elearning.lms_quizzes
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "QUIZ_DELETED",
            table: "lms_quizzes",
            id,
            before: Some(json!({ "title": quiz.title, "course_id": quiz.course_id })),
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "id": id }))))
}

#[derive(Debug, Serialize)]
struct ResultRow {
    student_id: Uuid,
    student_name: String,
    submitted_at: Option<DateTime<Utc>>,
    score: Option<f64>,
    /// `NOT_STARTED`, or the status of the attempt.
    status: String,
    /// Reached the KKTP; empty while there is no score.
    passed: Option<bool>,
}

#[derive(Debug, Serialize)]
struct QuizResults {
    kktp: i16,
    rows: Vec<ResultRow>,
}

/// The whole class: who worked on the quiz, their score, and who has not reached the KKTP.
async fn quiz_results(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<QuizResults>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let quiz = quiz_in_scope(&mut tx, &auth, id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let group: Uuid = sqlx::query_scalar(
        "SELECT study_group_id FROM m_elearning.lms_courses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(quiz.course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let results = match quiz.cbt_session_id {
        Some(session_id) => mod_cbt::quiz::quiz_results(&mut tx, &auth, session_id, None).await?,
        None => Vec::new(),
    };
    let mut students = mod_academic::group_student_ids(&mut tx, group).await?;
    students.extend(results.iter().map(|result| result.student_id));
    students.sort_unstable();
    students.dedup();
    let names = edutren_core::refs::labels(
        &mut *tx,
        "students",
        scope_type.as_str(),
        scope_id,
        auth.foundation_id,
        &students,
    )
    .await?;
    tx.commit().await?;
    let mut rows: Vec<ResultRow> = students
        .into_iter()
        .map(|student_id| {
            let result = results.iter().find(|row| row.student_id == student_id);
            let score = result.and_then(|row| row.score);
            ResultRow {
                student_id,
                student_name: names.get(&student_id).cloned().unwrap_or_default(),
                submitted_at: result.and_then(|row| row.submitted_at),
                score,
                status: result.map_or("NOT_STARTED".into(), |row| row.status.clone()),
                passed: score.map(|score| score >= f64::from(quiz.kktp)),
            }
        })
        .collect();
    rows.sort_by(|a, b| a.student_name.cmp(&b.student_name));
    Ok(Json(ApiResponse::new(QuizResults {
        kktp: quiz.kktp,
        rows,
    })))
}

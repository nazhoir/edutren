//! What a student does in a class: read lessons and notices, hand in assignments, and see quizzes.
//! Guardians see the same class of their child without handing anything in.
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    files::{self, FileLinkDto, FilePurpose, PrivateFileDto},
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    portal_self::{self, PortalActor},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ModuleCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::submissions::SubmissionRow;

const MAX_ANSWER_CHARS: usize = 20_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/courses/{id}", get(classroom))
        .route("/assignments/{id}/submission", post(hand_in))
        .route(
            "/assignments/{id}/files",
            post(upload_work).layer(DefaultBodyLimit::max(files::UPLOAD_BODY_LIMIT)),
        )
        .route("/files/{id}/link", post(own_file))
}

/// Students follow the online classes of their class: someone who joined the class later is
/// enrolled when they open the list.
pub(crate) async fn follow_classes(
    state: &AppState,
    auth: &AuthContext,
    actor: &PortalActor,
) -> Result<(), AppError> {
    let students = portal_self::owned_student_ids(state, actor).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for student_id in students {
        let groups = mod_academic::student_group_ids(&mut tx, student_id).await?;
        sqlx::query(
            "INSERT INTO m_elearning.lms_enrollments (id, scope_type, scope_id, course_id, student_id)
             SELECT gen_random_uuid(), c.scope_type, c.scope_id, c.id, $1
             FROM m_elearning.lms_courses c
             WHERE c.study_group_id = ANY($2) AND c.status = 'ACTIVE'
               AND c.scope_type = $3 AND c.scope_id = $4
             ON CONFLICT (course_id, student_id) DO NOTHING",
        )
        .bind(student_id)
        .bind(&groups)
        .bind(&actor.scope_type)
        .bind(actor.scope_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Serialize, FromRow)]
struct Lesson {
    id: Uuid,
    title: String,
    content: Value,
}

#[derive(Debug, Serialize, FromRow)]
struct Notice {
    id: Uuid,
    title: String,
    body: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct Task {
    id: Uuid,
    title: String,
    instructions: Option<String>,
    due_at: Option<DateTime<Utc>>,
    max_score: i16,
    submitted_at: Option<DateTime<Utc>>,
    status: Option<String>,
    answer_text: Option<String>,
    file_key: Option<String>,
    score: Option<f64>,
    feedback: Option<String>,
}

#[derive(Debug, Serialize)]
struct Quiz {
    id: Uuid,
    title: String,
    quiz_type: String,
    kktp: i16,
    question_count: i16,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    duration_minutes: Option<i16>,
    /// Where the student works on it.
    session_id: Uuid,
    /// Status of the student's attempt; empty when they have not started.
    status: Option<String>,
    score: Option<f64>,
}

#[derive(Debug, Serialize)]
struct Classroom {
    id: Uuid,
    title: String,
    subject: String,
    description: Option<String>,
    status: String,
    student_name: String,
    /// The account is the student, so it may hand in work.
    own: bool,
    lessons: Vec<Lesson>,
    tasks: Vec<Task>,
    quizzes: Vec<Quiz>,
    notices: Vec<Notice>,
}

#[derive(Debug, FromRow)]
struct Course {
    title: String,
    subject: String,
    description: Option<String>,
    status: String,
    student_id: Uuid,
}

async fn classroom(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Classroom>>, AppError> {
    let actor = portal_self::actor(&state, &auth).await?;
    let own_id = portal_self::own_student_id(&state, &actor).await?;
    let students = portal_self::owned_student_ids(&state, &actor).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let course: Option<Course> = sqlx::query_as(
        "SELECT c.title, c.subject, c.description, c.status, e.student_id
         FROM m_elearning.lms_courses c
         JOIN m_elearning.lms_enrollments e ON e.course_id = c.id
         WHERE c.id = $1 AND c.scope_type = $2 AND c.scope_id = $3 AND c.status <> 'DRAFT'
           AND e.student_id = ANY($4)
         ORDER BY e.student_id = $5 DESC LIMIT 1",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&students)
    .bind(own_id)
    .fetch_optional(&mut *tx)
    .await?;
    let course = course.ok_or_else(|| {
        AppError::not_found("LMS_COURSE_NOT_FOUND", "Kelas daring tidak ditemukan.")
    })?;
    let lessons = sqlx::query_as(
        "SELECT id, title, content FROM m_elearning.lms_lessons
         WHERE course_id = $1 AND published_at <= NOW() ORDER BY position, created_at, id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let notices = sqlx::query_as(
        "SELECT id, title, body, created_at FROM m_elearning.lms_class_announcements
         WHERE course_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let tasks = sqlx::query_as(
        "SELECT a.id, a.title, a.instructions, a.due_at, a.max_score, s.submitted_at, s.status,
                s.answer_text, s.file_key, s.score::float8 AS score, s.feedback
         FROM m_elearning.lms_assignments a
         LEFT JOIN m_elearning.lms_submissions s
                ON s.assignment_id = a.id AND s.student_id = $2
         WHERE a.course_id = $1 ORDER BY a.due_at NULLS LAST, a.created_at",
    )
    .bind(id)
    .bind(course.student_id)
    .fetch_all(&mut *tx)
    .await?;
    let quizzes = if state
        .modules
        .is_enabled(scope_type, scope_id, ModuleCode::Cbt)
        .await?
    {
        student_quizzes(&mut tx, &auth, id, course.student_id).await?
    } else {
        Vec::new()
    };
    let student_name =
        edutren_core::people::student_name(&mut *tx, scope_type, scope_id, course.student_id)
            .await?
            .unwrap_or_default();
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Classroom {
        id,
        title: course.title,
        subject: course.subject,
        description: course.description,
        own: own_id == Some(course.student_id) && course.status == "ACTIVE",
        status: course.status,
        student_name,
        lessons,
        tasks,
        quizzes,
        notices,
    })))
}

async fn student_quizzes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    course_id: Uuid,
    student_id: Uuid,
) -> Result<Vec<Quiz>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = crate::quizzes::of_course(tx, (scope_type.as_str(), scope_id), course_id, None, 100)
        .await?;
    let mut quizzes = Vec::with_capacity(rows.len());
    for row in rows {
        // Quizzes from before they had questions cannot be worked on.
        let Some(session_id) = row.cbt_session_id else {
            continue;
        };
        let result = mod_cbt::quiz::quiz_results(tx, auth, session_id, Some(student_id))
            .await?
            .into_iter()
            .next();
        quizzes.push(Quiz {
            id: row.id,
            title: row.title,
            quiz_type: row.quiz_type,
            kktp: row.kktp,
            question_count: row.question_count,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
            duration_minutes: row.duration_minutes,
            session_id,
            score: result.as_ref().and_then(|result| result.score),
            status: result.map(|result| result.status),
        });
    }
    Ok(quizzes)
}

/// The assignment as the student may work on it now: in an open class they follow, not graded yet.
async fn open_task(
    tx: &mut sqlx::PgConnection,
    auth: &AuthContext,
    assignment_id: Uuid,
    student_id: Uuid,
) -> Result<Option<DateTime<Utc>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let task: Option<(Option<DateTime<Utc>>, String, Option<String>)> = sqlx::query_as(
        "SELECT a.due_at, c.status, s.status
         FROM m_elearning.lms_assignments a
         JOIN m_elearning.lms_courses c ON c.id = a.course_id
         JOIN m_elearning.lms_enrollments e ON e.course_id = c.id AND e.student_id = $2
         LEFT JOIN m_elearning.lms_submissions s
                ON s.assignment_id = a.id AND s.student_id = $2
         WHERE a.id = $1 AND a.scope_type = $3 AND a.scope_id = $4 AND c.status <> 'DRAFT'",
    )
    .bind(assignment_id)
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await?;
    let (due_at, course, submission) = task
        .ok_or_else(|| AppError::not_found("LMS_ASSIGNMENT_NOT_FOUND", "Tugas tidak ditemukan."))?;
    if course != "ACTIVE" {
        return Err(AppError::conflict(
            "LMS_COURSE_CLOSED",
            None,
            "Kelas ini sudah ditutup, jadi tugas tidak bisa dikumpulkan lagi.",
        ));
    }
    if submission.as_deref() == Some("GRADED") {
        return Err(AppError::conflict(
            "LMS_SUBMISSION_GRADED",
            None,
            "Tugas ini sudah dinilai, jadi tidak bisa dikirim ulang.",
        ));
    }
    Ok(due_at)
}

#[derive(Debug, Deserialize)]
struct HandInRequest {
    answer_text: Option<String>,
    file_key: Option<String>,
}

/// Hand in an assignment, or replace what was handed in while it is not graded.
async fn hand_in(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<HandInRequest>,
) -> Result<Json<ApiResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let trimmed = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let (answer, file_key) = (trimmed(&req.answer_text), trimmed(&req.file_key));
    if answer.is_none() && file_key.is_none() {
        return Err(edutren_core::input::field_error(
            "answer_text",
            "LMS_ANSWER_REQUIRED",
            "Tulis jawaban atau lampirkan berkas.",
        ));
    }
    if answer
        .as_deref()
        .is_some_and(|text| text.chars().count() > MAX_ANSWER_CHARS)
    {
        return Err(edutren_core::input::field_error(
            "answer_text",
            "LMS_ANSWER_TOO_LONG",
            "Jawaban maksimal 20.000 karakter. Lampirkan sebagai berkas bila lebih panjang.",
        ));
    }
    if let Some(key) = file_key.as_deref() {
        if files::parse_file_ref(key).is_none() {
            return Err(edutren_core::input::field_error(
                "file_key",
                "PRIVATE_FILE_NOT_FOUND",
                "Lampirkan berkas lewat tombol unggah.",
            ));
        }
        files::ensure_private_ref(
            &state.pool,
            scope_type.as_str(),
            scope_id,
            key,
            FilePurpose::StudentWork,
        )
        .await?;
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let due_at = open_task(&mut tx, &auth, id, student_id).await?;
    let late = due_at.is_some_and(|due_at| Utc::now() > due_at);
    let row: SubmissionRow = sqlx::query_as(
        "INSERT INTO m_elearning.lms_submissions
            (id, scope_type, scope_id, assignment_id, student_id, answer_text, file_key, status, submitted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
         ON CONFLICT (assignment_id, student_id) DO UPDATE SET
            answer_text = EXCLUDED.answer_text, file_key = EXCLUDED.file_key,
            status = EXCLUDED.status, submitted_at = NOW(), updated_at = NOW()
         RETURNING id, assignment_id, student_id, answer_text, file_key,
                   score::float8 AS score, feedback, status, submitted_at",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(student_id)
    .bind(answer)
    .bind(file_key)
    .bind(if late { "LATE" } else { "SUBMITTED" })
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "WORK_HANDED_IN",
            table: "lms_submissions",
            id: row.id,
            before: None,
            after: Some(json!({ "assignment_id": id, "status": row.status })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
struct UploadWork {
    file_name: String,
    mime_type: String,
    content_base64: String,
}

async fn upload_work(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UploadWork>,
) -> Result<Json<ApiResponse<PrivateFileDto>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let student_id = auth.current_student(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    open_task(&mut tx, &auth, id, student_id).await?;
    tx.commit().await?;
    let saved = files::store_private(
        &state,
        &auth,
        FilePurpose::StudentWork,
        &req.file_name,
        &req.mime_type,
        &req.content_base64,
    )
    .await?;
    Ok(Json(ApiResponse::new(saved)))
}

async fn own_file(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<FileLinkDto>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    Ok(Json(ApiResponse::new(
        files::link_own_work(&state, &auth, id).await?,
    )))
}

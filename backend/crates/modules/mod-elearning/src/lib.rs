pub mod submissions;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{clean_text, in_scope, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

/// Read port: the LMS course subject in that workspace; `None` when there is none.
pub async fn course_subject<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    course_id: Uuid,
) -> Result<Option<String>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT subject FROM m_elearning.lms_courses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(course_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// Write port: other teaching modules publish LMS lessons through the table's
/// owner. Returns the new `lms_lessons.id`.
pub async fn publish_lesson(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    course_id: Uuid,
    teaching_module_id: Uuid,
    title: &str,
    content: &Value,
) -> Result<Uuid, AppError> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_elearning.lms_lessons
            (id, scope_type, scope_id, course_id, teaching_module_id, title, content)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(course_id)
    .bind(teaching_module_id)
    .bind(title)
    .bind(content)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(submissions::router())
        .route("/courses", get(list_courses).post(create_course))
        .route("/courses/{id}/enroll", post(enroll))
        .route(
            "/courses/{id}/announcements",
            get(list_announcements).post(create_announcement),
        )
        .route(
            "/courses/{id}/lessons",
            get(list_lessons).post(create_lesson),
        )
        .route(
            "/courses/{id}/assignments",
            get(list_assignments).post(create_assignment),
        )
        .route("/courses/{id}/quizzes", get(list_quizzes).post(create_quiz))
}

/// Student/guardian portal route: e-learning classes the student/child attends.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/courses", get(portal_courses))
}

pub async fn portal_courses(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT DISTINCT ON (c.id) to_jsonb(c) AS row
            FROM m_elearning.lms_courses c
            JOIN m_elearning.lms_enrollments e ON e.course_id = c.id
            WHERE c.scope_type = $1 AND c.scope_id = $2
              AND e.scope_type = $1 AND e.scope_id = $2
              AND {}
              AND ($4::uuid IS NULL OR c.id > $4)
            ORDER BY c.id LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("e")
        ),
        &page,
    )
    .await
}

fn parse_json_object(value: Option<Value>, field: &'static str) -> Result<Value, AppError> {
    let value = value.unwrap_or_else(|| serde_json::json!({}));
    if !value.is_object() {
        return Err(invalid(
            field,
            "LMS_JSON_OBJECT_REQUIRED",
            Some("FR-EDU-07"),
            "Nilai harus berupa objek JSON.",
            &value.to_string(),
        ));
    }
    Ok(value)
}

#[derive(Debug, Deserialize)]
pub struct CreateCourseRequest {
    pub study_group_id: Uuid,
    pub subject: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CourseRow {
    /// Semester of the class.
    pub period_id: Option<Uuid>,
    pub id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_courses(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CourseRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CourseRow>(
        r#"
        SELECT id, study_group_id, subject, title, description, status, period_id, created_at
        FROM m_elearning.lms_courses
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_elearning.lms_courses WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_course(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCourseRequest>,
) -> Result<Json<ApiResponse<CourseRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        invalid(
            "subject",
            "LMS_SUBJECT_INVALID",
            Some("FR-EDU-07"),
            "Mapel wajib diisi, maksimal 80 karakter.",
            &req.subject,
        )
    })?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "LMS_TITLE_INVALID",
            Some("FR-EDU-07"),
            "Judul wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let description = req
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(2000).collect::<String>());

    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_academic.edu_study_groups",
        req.study_group_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_courses (id, scope_type, scope_id, study_group_id, subject, title, description)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_id, study_group_id, subject) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(&title)
    .bind(&description)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LMS_COURSE_DUPLICATE",
            Some("FR-EDU-07"),
            "Course untuk rombel dan mapel itu sudah ada.",
        ));
    }

    let row = sqlx::query_as::<_, CourseRow>(
        r#"
        SELECT id, study_group_id, subject, title, description, status, period_id, created_at
        FROM m_elearning.lms_courses WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct EnrollRequest {
    pub student_id: Uuid,
}

pub async fn enroll(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Json(req): Json<EnrollRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    auth.require_self_student(&state.pool, req.student_id)
        .await?;
    if !in_scope(
        &state.pool,
        "m_elearning.lms_courses",
        course_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_COURSE_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if !edutren_core::people::student_in_scope(&state.pool, scope_type, scope_id, req.student_id)
        .await?
    {
        return Err(AppError::not_found(
            "LMS_STUDENT_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_enrollments (id, scope_type, scope_id, course_id, student_id)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (course_id, student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(req.student_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LMS_ENROLLMENT_DUPLICATE",
            Some("FR-EDU-07"),
            "Siswa sudah terdaftar pada course ini.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "course_id": course_id, "student_id": req.student_id }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct CreateAnnouncementRequest {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AnnouncementRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_announcements(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AnnouncementRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, AnnouncementRow>(
        r#"
        SELECT id, course_id, title, body, created_at
        FROM m_elearning.lms_class_announcements
        WHERE course_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_elearning.lms_class_announcements WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5
        "#,
    )
    .bind(course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_announcement(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Json(req): Json<CreateAnnouncementRequest>,
) -> Result<Json<ApiResponse<AnnouncementRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "LMS_TITLE_INVALID",
            Some("FR-EDU-07"),
            "Judul wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let body = clean_text(&req.body, 4000).ok_or_else(|| {
        invalid(
            "body",
            "LMS_BODY_INVALID",
            Some("FR-EDU-07"),
            "Isi pengumuman wajib diisi, maksimal 4000 karakter.",
            &req.body,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_elearning.lms_courses",
        course_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_COURSE_NOT_FOUND",
            "Course tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_class_announcements (id, scope_type, scope_id, course_id, title, body)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(&title)
    .bind(&body)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, AnnouncementRow>(
        "SELECT id, course_id, title, body, created_at FROM m_elearning.lms_class_announcements WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateLessonRequest {
    pub title: String,
    #[serde(default)]
    pub content: Option<Value>,
    pub position: Option<i16>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LessonRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub teaching_module_id: Option<Uuid>,
    pub title: String,
    pub content: Value,
    pub position: i16,
    pub published_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_lessons(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LessonRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, LessonRow>(
        r#"
        SELECT id, course_id, teaching_module_id, title, content, position, published_at, created_at
        FROM m_elearning.lms_lessons
        WHERE course_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (position, created_at, id) > (SELECT position, created_at, id FROM m_elearning.lms_lessons WHERE id = $4))
        ORDER BY position, created_at, id LIMIT $5
        "#,
    )
    .bind(course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_lesson(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Json(req): Json<CreateLessonRequest>,
) -> Result<Json<ApiResponse<LessonRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "LMS_TITLE_INVALID",
            Some("FR-EDU-07"),
            "Judul materi wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let content = parse_json_object(req.content, "content")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_elearning.lms_courses",
        course_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_COURSE_NOT_FOUND",
            "Course tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_lessons (id, scope_type, scope_id, course_id, title, content, position)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(&title)
    .bind(&content)
    .bind(req.position.unwrap_or(0))
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, LessonRow>(
        r#"
        SELECT id, course_id, teaching_module_id, title, content, position, published_at, created_at
        FROM m_elearning.lms_lessons WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateAssignmentRequest {
    pub title: String,
    pub instructions: Option<String>,
    pub due_at: Option<String>,
    pub max_score: Option<i16>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssignmentRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub instructions: Option<String>,
    pub due_at: Option<DateTime<Utc>>,
    pub max_score: i16,
    pub created_at: DateTime<Utc>,
}

pub async fn list_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AssignmentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, AssignmentRow>(
        r#"
        SELECT id, course_id, title, instructions, due_at, max_score, created_at
        FROM m_elearning.lms_assignments
        WHERE course_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_elearning.lms_assignments WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5
        "#,
    )
    .bind(course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Json(req): Json<CreateAssignmentRequest>,
) -> Result<Json<ApiResponse<AssignmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "LMS_TITLE_INVALID",
            Some("FR-EDU-07"),
            "Judul tugas wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let max_score = req.max_score.unwrap_or(100);
    if !(1..=1000).contains(&max_score) {
        return Err(invalid(
            "max_score",
            "LMS_MAX_SCORE_INVALID",
            Some("FR-EDU-07"),
            "max_score harus 1-1000.",
            &max_score.to_string(),
        ));
    }
    let due_at = match req
        .due_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(
            DateTime::parse_from_rfc3339(value)
                .map_err(|_| {
                    invalid(
                        "due_at",
                        "LMS_DUE_AT_INVALID",
                        Some("FR-EDU-07"),
                        "due_at harus RFC 3339, mis. 2026-07-10T17:00:00+07:00.",
                        value,
                    )
                })?
                .with_timezone(&Utc),
        ),
        None => None,
    };
    let instructions = req
        .instructions
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(4000).collect::<String>());
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_elearning.lms_courses",
        course_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_COURSE_NOT_FOUND",
            "Course tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_assignments
            (id, scope_type, scope_id, course_id, title, instructions, due_at, max_score)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(&title)
    .bind(&instructions)
    .bind(due_at)
    .bind(max_score)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, AssignmentRow>(
        r#"
        SELECT id, course_id, title, instructions, due_at, max_score, created_at
        FROM m_elearning.lms_assignments WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateQuizRequest {
    pub title: String,
    pub quiz_type: Option<String>,
    pub kktp: Option<i16>,
    pub question_count: Option<i16>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct QuizRow {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub quiz_type: String,
    pub kktp: i16,
    pub question_count: i16,
    pub created_at: DateTime<Utc>,
}

pub async fn list_quizzes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(course_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<QuizRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, QuizRow>(
        r#"
        SELECT id, course_id, title, quiz_type, kktp, question_count, created_at
        FROM m_elearning.lms_quizzes
        WHERE course_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_elearning.lms_quizzes WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5
        "#,
    )
    .bind(course_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_quiz(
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
    let quiz_type = match req.quiz_type.as_deref() {
        None => "QUIZ",
        Some(value) if value.trim().eq_ignore_ascii_case("REMEDIAL") => "REMEDIAL",
        Some(value) if value.trim().eq_ignore_ascii_case("QUIZ") => "QUIZ",
        Some(value) => {
            return Err(invalid(
                "quiz_type",
                "LMS_QUIZ_TYPE_INVALID",
                Some("FR-EDU-07"),
                "quiz_type harus QUIZ atau REMEDIAL.",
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
            "kktp harus 0-100.",
            &kktp.to_string(),
        ));
    }
    let question_count = req.question_count.unwrap_or(0);
    if question_count < 0 {
        return Err(invalid(
            "question_count",
            "LMS_QUESTION_COUNT_INVALID",
            Some("FR-EDU-07"),
            "question_count tidak boleh negatif.",
            &question_count.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_elearning.lms_courses",
        course_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LMS_COURSE_NOT_FOUND",
            "Course tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_elearning.lms_quizzes
            (id, scope_type, scope_id, course_id, title, quiz_type, kktp, question_count)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course_id)
    .bind(&title)
    .bind(quiz_type)
    .bind(kktp)
    .bind(question_count)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, QuizRow>(
        r#"
        SELECT id, course_id, title, quiz_type, kktp, question_count, created_at
        FROM m_elearning.lms_quizzes WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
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
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  Materi 1 ", 120), Some("Materi 1".to_string()));
        assert_eq!(clean_text("   ", 120), None);
        assert_eq!(clean_text(&"a".repeat(121), 120), None);
    }

    #[test]
    fn rejects_non_object_json() {
        assert!(parse_json_object(Some(serde_json::json!([1, 2])), "content").is_err());
        assert!(parse_json_object(None, "content").unwrap().is_object());
    }
}

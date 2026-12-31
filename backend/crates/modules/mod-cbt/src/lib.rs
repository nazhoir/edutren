pub mod exam_room;
pub mod grading;
pub mod quiz;
pub mod shared_banks;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, in_scope, invalid};
use edutren_shared::{ApiResponse, AppError, FieldError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/banks", get(list_banks).post(create_bank))
        .route(
            "/banks/{id}/questions",
            get(list_questions).post(create_question),
        )
        .route(
            "/questions/{id}",
            patch(update_question).delete(delete_question),
        )
        .merge(shared_banks::router())
        .route("/exams", get(list_exams).post(create_exam))
        .route(
            "/exams/{id}/sessions",
            get(list_sessions).post(create_session),
        )
        .route("/sessions", get(list_all_sessions))
        .route("/sessions/{id}/status", post(set_session_status))
        .route("/sessions/{id}/attempts", get(list_attempts))
        .route("/attempts", get(list_all_attempts))
        .route("/sessions/{id}/proctor-report", post(proctor_report))
        .merge(grading::router())
}

/// Participant routes (student context). The student identity always comes from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/sessions/{id}/attempts", post(start_attempt))
        .route("/attempts", get(portal_attempts))
        .route("/sessions/{id}/questions", get(participant_questions))
        .route("/attempts/{id}/submit", post(submit_attempt))
        .route("/attempts/{id}/anti-cheat", post(log_anti_cheat))
        .merge(exam_room::router())
}

const QUESTION_TYPES: &[&str] = &[
    "SINGLE_CHOICE",
    "MULTIPLE_CHOICE",
    "MATCHING",
    "SHORT_ANSWER",
    "ESSAY",
];

/// Read aloud in the room, so without the characters that sound or look alike (0/O, 1/I).
const TOKEN_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The token students need to start an exam. It has to be random: one that follows from the
/// time the exam was made could be worked out before the proctor reads it.
fn new_token() -> String {
    Uuid::new_v4().as_bytes()[..6]
        .iter()
        .map(|byte| char::from(TOKEN_ALPHABET[usize::from(byte & 31)]))
        .collect()
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "CBT_TIMESTAMP_INVALID",
                Some("FR-EDU-08"),
                "Waktu harus RFC 3339, mis. 2026-07-10T08:00:00+07:00.",
                value,
            )
        })
}

fn parse_json_object(
    value: Option<Value>,
    field: &'static str,
    default: Value,
) -> Result<Value, AppError> {
    let value = value.unwrap_or(default);
    if !value.is_object() && !value.is_array() {
        return Err(invalid(
            field,
            "CBT_JSON_INVALID",
            Some("FR-EDU-08"),
            "Nilai harus objek atau array JSON.",
            &value.to_string(),
        ));
    }
    Ok(value)
}

#[derive(Debug, Deserialize)]
pub struct CreateBankRequest {
    pub name: String,
    pub subject: String,
    #[serde(default)]
    pub shared_with_foundation: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BankRow {
    pub id: Uuid,
    pub name: String,
    pub subject: String,
    pub shared_with_foundation: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_banks(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BankRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // Keyset on (name, id): the position is found from the cursor row, so the cursor can just be a UUID.
    let rows = sqlx::query_as::<_, BankRow>(
        r#"
        SELECT id, name, subject, shared_with_foundation, created_at
        FROM m_cbt.cbt_question_banks
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR (name, id) > (
                SELECT name, id FROM m_cbt.cbt_question_banks WHERE id = $3))
        ORDER BY name, id
        LIMIT $4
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

pub async fn create_bank(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBankRequest>,
) -> Result<Json<ApiResponse<BankRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "CBT_BANK_NAME_INVALID",
            Some("FR-EDU-08"),
            "Nama bank soal wajib, maks 80 karakter.",
            &req.name,
        )
    })?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        invalid(
            "subject",
            "CBT_SUBJECT_INVALID",
            Some("FR-EDU-08"),
            "Mapel wajib, maks 80 karakter.",
            &req.subject,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_question_banks
            (id, scope_type, scope_id, name, subject, shared_with_foundation)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(&subject)
    .bind(req.shared_with_foundation)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_BANK_DUPLICATE",
            Some("FR-EDU-08"),
            "Nama bank soal sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, BankRow>(
        "SELECT id, name, subject, shared_with_foundation, created_at FROM m_cbt.cbt_question_banks WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateQuestionRequest {
    pub question_type: String,
    pub prompt: String,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub answer_key: Option<Value>,
    pub media_key: Option<String>,
}

/// A question that passed the checks shared by adding and editing.
struct ValidQuestion {
    question_type: &'static str,
    prompt: String,
    options: Value,
    answer_key: Value,
    media_key: Option<String>,
}

impl CreateQuestionRequest {
    fn validate(self) -> Result<ValidQuestion, AppError> {
        let question_type = allowed(
            &self.question_type,
            QUESTION_TYPES,
            "question_type",
            "CBT_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?;
        let prompt = clean_text(&self.prompt, 5000).ok_or_else(|| {
            invalid(
                "prompt",
                "CBT_PROMPT_INVALID",
                Some("FR-EDU-08"),
                "Pertanyaan wajib, maks 5000 karakter.",
                &self.prompt,
            )
        })?;
        Ok(ValidQuestion {
            question_type,
            prompt,
            options: parse_json_object(self.options, "options", serde_json::json!([]))?,
            answer_key: parse_json_object(self.answer_key, "answer_key", serde_json::json!({}))?,
            media_key: self
                .media_key
                .map(|key| key.trim().to_string())
                .filter(|key| !key.is_empty()),
        })
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct QuestionRow {
    pub id: Uuid,
    pub bank_id: Uuid,
    pub question_type: String,
    pub prompt: String,
    pub options: Value,
    pub answer_key: Value,
    pub media_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Full questions with `answer_key` are only for authors.
pub async fn list_questions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(bank_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<QuestionRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, QuestionRow>(
        r#"
        SELECT id, bank_id, question_type, prompt, options, answer_key, media_key, created_at
        FROM m_cbt.cbt_questions
        WHERE bank_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (created_at, id) > (SELECT created_at, id FROM m_cbt.cbt_questions WHERE id = $4))
        ORDER BY created_at, id LIMIT $5
        "#,
    )
    .bind(bank_id)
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

pub async fn create_question(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(bank_id): Path<Uuid>,
    Json(req): Json<CreateQuestionRequest>,
) -> Result<Json<ApiResponse<QuestionRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let question = req.validate()?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_cbt.cbt_question_banks",
        bank_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "CBT_BANK_NOT_FOUND",
            "Bank soal tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_questions
            (id, scope_type, scope_id, bank_id, question_type, prompt, options, answer_key, media_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(bank_id)
    .bind(question.question_type)
    .bind(&question.prompt)
    .bind(&question.options)
    .bind(&question.answer_key)
    .bind(&question.media_key)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, QuestionRow>(
        r#"
        SELECT id, bank_id, question_type, prompt, options, answer_key, media_key, created_at
        FROM m_cbt.cbt_questions WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Lock a question for a change, or say why it can no longer change.
///
/// Answers are graded against the stored question, so it must stay as the students saw it: no
/// change while an exam on its bank is open, and none after a student has answered it.
async fn lock_question(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(), AppError> {
    let bank_id: Uuid = sqlx::query_scalar(
        "SELECT bank_id FROM m_cbt.cbt_questions
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("CBT_QUESTION_NOT_FOUND", "Soal tidak ditemukan."))?;
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM m_cbt.cbt_exam_sessions s
             JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
             WHERE e.bank_id = $1 AND s.status = 'OPEN')",
    )
    .bind(bank_id)
    .fetch_one(&mut **tx)
    .await?;
    if open {
        return Err(AppError::conflict(
            "CBT_QUESTION_IN_EXAM",
            Some("FR-EDU-08"),
            "Ujian dengan bank soal ini sedang berlangsung. Tutup sesinya sebelum mengubah soal.",
        ));
    }
    let answered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_cbt.cbt_attempt_answers WHERE question_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if answered {
        return Err(AppError::conflict(
            "CBT_QUESTION_ANSWERED",
            Some("FR-EDU-08"),
            "Soal ini sudah dijawab siswa dan ikut dinilai, jadi tidak bisa diubah atau dihapus. \
             Tambahkan soal baru untuk ujian berikutnya.",
        ));
    }
    Ok(())
}

pub async fn update_question(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateQuestionRequest>,
) -> Result<Json<ApiResponse<QuestionRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let question = req.validate()?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_question(&mut tx, id, scope_type.as_str(), scope_id).await?;
    let row = sqlx::query_as::<_, QuestionRow>(
        r#"
        UPDATE m_cbt.cbt_questions
        SET question_type = $1, prompt = $2, options = $3, answer_key = $4, media_key = $5
        WHERE id = $6 AND scope_type = $7 AND scope_id = $8
        RETURNING id, bank_id, question_type, prompt, options, answer_key, media_key, created_at
        "#,
    )
    .bind(question.question_type)
    .bind(&question.prompt)
    .bind(&question.options)
    .bind(&question.answer_key)
    .bind(&question.media_key)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn delete_question(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_question(&mut tx, id, scope_type.as_str(), scope_id).await?;
    sqlx::query(
        "DELETE FROM m_cbt.cbt_questions WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct CreateExamRequest {
    pub bank_id: Uuid,
    pub title: String,
    pub starts_at: String,
    pub ends_at: String,
    pub duration_minutes: i16,
    pub mode: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ExamRow {
    pub id: Uuid,
    pub bank_id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub duration_minutes: i16,
    pub mode: String,
    pub token: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_exams(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ExamRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ExamRow>(
        r#"
        SELECT id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token, created_at
        FROM m_cbt.cbt_exams
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (starts_at, id) < (SELECT starts_at, id FROM m_cbt.cbt_exams WHERE id = $3))
        ORDER BY starts_at DESC, id DESC LIMIT $4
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

pub async fn create_exam(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateExamRequest>,
) -> Result<Json<ApiResponse<ExamRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "CBT_TITLE_INVALID",
            Some("FR-EDU-08"),
            "Judul ujian wajib, maks 120 karakter.",
            &req.title,
        )
    })?;
    let starts_at = parse_ts(&req.starts_at, "starts_at")?;
    let ends_at = parse_ts(&req.ends_at, "ends_at")?;
    if ends_at <= starts_at {
        return Err(invalid(
            "ends_at",
            "CBT_RANGE_INVALID",
            Some("FR-EDU-08"),
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    if !(1..=600).contains(&req.duration_minutes) {
        return Err(invalid(
            "duration_minutes",
            "CBT_DURATION_INVALID",
            Some("FR-EDU-08"),
            "duration_minutes harus 1-600.",
            &req.duration_minutes.to_string(),
        ));
    }
    let mode = match req.mode.as_deref() {
        None => "ONLINE",
        Some(value) => allowed(
            value,
            &["ONLINE"],
            "mode",
            "CBT_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_cbt.cbt_question_banks",
        req.bank_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "CBT_BANK_NOT_FOUND",
            "Bank soal tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_exams
            (id, scope_type, scope_id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.bank_id)
    .bind(&title)
    .bind(starts_at)
    .bind(ends_at)
    .bind(req.duration_minutes)
    .bind(mode)
    .bind(new_token())
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, ExamRow>(
        r#"
        SELECT id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token, created_at
        FROM m_cbt.cbt_exams WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateSessionRequest {
    pub study_group_id: Uuid,
    pub room: Option<String>,
    pub mode: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub exam_id: Uuid,
    pub study_group_id: Uuid,
    pub room: Option<String>,
    pub mode: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// All exam sessions of a workspace, newest first — used by the "Sessions & proctoring" screen
/// that is not tied to one exam. `?exam_id=` filters to one exam.
pub async fn list_all_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(filter): axum::extract::Query<SessionFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SessionRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM m_cbt.cbt_exam_sessions
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR exam_id = $3)
        AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_cbt.cbt_exam_sessions WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.exam_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Deserialize)]
pub struct SessionFilter {
    pub exam_id: Option<Uuid>,
}

pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(exam_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SessionRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM m_cbt.cbt_exam_sessions
        WHERE exam_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (created_at, id) > (SELECT created_at, id FROM m_cbt.cbt_exam_sessions WHERE id = $4))
        ORDER BY created_at, id LIMIT $5
        "#,
    )
    .bind(exam_id)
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

pub async fn create_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(exam_id): Path<Uuid>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mode = match req.mode.as_deref() {
        None => "ONLINE",
        Some(value) => allowed(
            value,
            &["ONLINE"],
            "mode",
            "CBT_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_cbt.cbt_exams",
        exam_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "CBT_EXAM_NOT_FOUND",
            "Ujian tidak ditemukan.",
        ));
    }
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
            "CBT_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_exam_sessions
            (id, scope_type, scope_id, exam_id, study_group_id, room, mode)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (exam_id, study_group_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(exam_id)
    .bind(req.study_group_id)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(mode)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_SESSION_DUPLICATE",
            Some("FR-EDU-08"),
            "Sesi ujian untuk rombel ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM m_cbt.cbt_exam_sessions WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct SessionStatusRequest {
    pub status: String,
}

pub async fn set_session_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    Json(req): Json<SessionStatusRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["SCHEDULED", "OPEN", "CLOSED"],
        "status",
        "CBT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let updated = sqlx::query(
        "UPDATE m_cbt.cbt_exam_sessions SET status = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "CBT_SESSION_NOT_FOUND",
            "Sesi ujian tidak ditemukan.",
        ));
    }
    if status == "CLOSED" {
        exam_room::finish_overdue(&mut tx, &auth, Some(session_id)).await?;
    }
    let row = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM m_cbt.cbt_exam_sessions WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Serialize, FromRow)]
pub struct AttemptRow {
    pub id: Uuid,
    pub session_id: Uuid,
    pub student_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub status: String,
}

const ATTEMPT_COLUMNS: &str =
    "id, session_id, student_id, started_at, submitted_at, score::float8 AS score, status";

pub async fn list_attempts(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    exam_room::finish_overdue(&mut tx, &auth, Some(session_id)).await?;
    tx.commit().await?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ATTEMPT_COLUMNS} FROM m_cbt.cbt_student_attempts
         WHERE session_id = $1 AND scope_type = $2 AND scope_id = $3
         AND ($4::uuid IS NULL OR (started_at, id) > (SELECT started_at, id FROM m_cbt.cbt_student_attempts WHERE id = $4))
        ORDER BY started_at, id LIMIT $5"
    );
    let rows = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(session_id)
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

/// All exam attempts in the active workspace ("Exam results" screen).
pub async fn list_all_attempts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    exam_room::finish_overdue(&mut tx, &auth, None).await?;
    tx.commit().await?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ATTEMPT_COLUMNS} FROM m_cbt.cbt_student_attempts
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (started_at, id) < (SELECT started_at, id FROM m_cbt.cbt_student_attempts WHERE id = $3))
        ORDER BY started_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, AttemptRow>(&sql)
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

/// Own exam attempts (student) or a child's (guardian) per the token.
pub async fn portal_attempts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    exam_room::finish_overdue(&mut tx, &auth, None).await?;
    tx.commit().await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT jsonb_build_object(
                       'id', a.id, 'session_id', a.session_id, 'student_id', a.student_id,
                       'started_at', a.started_at, 'submitted_at', a.submitted_at,
                       'score', a.score::float8, 'status', a.status,
                       'exam_name', e.title) AS row
            FROM m_cbt.cbt_student_attempts a
            JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
            JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
            WHERE a.scope_type = $1 AND a.scope_id = $2 AND {}
              AND ($4::uuid IS NULL OR (a.started_at, a.id) < (
                  SELECT started_at, id FROM m_cbt.cbt_student_attempts WHERE id = $4))
            ORDER BY a.started_at DESC, a.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("a")
        ),
        &page,
    )
    .await
}

#[derive(Debug, Deserialize)]
pub struct StartAttemptRequest {
    /// The exam token the proctor reads out in the room; a quiz has none.
    #[serde(default)]
    pub token: String,
}

/// Status, study group, exam token, start, and end of the session a student wants to start.
type SessionToStart = (String, Uuid, String, DateTime<Utc>, DateTime<Utc>);

pub async fn start_attempt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    Json(req): Json<StartAttemptRequest>,
) -> Result<Json<ApiResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // The participating student is always the owner of the login, never a value from the body.
    let student_id = auth.current_student(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let session: Option<SessionToStart> = sqlx::query_as(
        "SELECT s.status, s.study_group_id, e.token, e.starts_at, e.ends_at
         FROM m_cbt.cbt_exam_sessions s JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3 FOR SHARE OF s",
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, group_id, token, starts_at, ends_at)) = session else {
        return Err(AppError::not_found(
            "CBT_SESSION_NOT_FOUND",
            "Sesi ujian tidak ditemukan.",
        ));
    };
    if status != "OPEN" {
        return Err(AppError::conflict(
            "CBT_SESSION_NOT_OPEN",
            Some("FR-EDU-08"),
            "Sesi ujian belum dibuka atau sudah ditutup.",
        ));
    }
    let now = Utc::now();
    if now < starts_at || now >= ends_at {
        return Err(AppError::conflict(
            "CBT_OUTSIDE_SCHEDULE",
            Some("FR-EDU-08"),
            if now < starts_at {
                "Jam ujian belum tiba."
            } else {
                "Jam ujian sudah lewat."
            },
        ));
    }
    let member = mod_academic::is_group_member(&mut tx, group_id, student_id).await?;
    if !member {
        return Err(AppError::validation(
            "CBT_STUDENT_NOT_IN_GROUP",
            Some("FR-EDU-08"),
            "Siswa bukan anggota rombel sesi ujian ini.",
            vec![FieldError {
                field: "student_id".to_string(),
                issue: student_id.to_string(),
            }],
        ));
    }

    if !token.trim().is_empty() && !req.token.trim().eq_ignore_ascii_case(token.trim()) {
        return Err(edutren_core::input::field_error(
            "token",
            "CBT_TOKEN_INVALID",
            "Token ujian salah. Tanyakan token kepada pengawas.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_student_attempts (id, scope_type, scope_id, session_id, student_id)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (session_id, student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(session_id)
    .bind(student_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_ATTEMPT_DUPLICATE",
            Some("FR-EDU-08"),
            "Siswa sudah memulai percobaan untuk sesi ini.",
        ));
    }
    let sql = format!(
        "SELECT {ATTEMPT_COLUMNS} FROM m_cbt.cbt_student_attempts WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct AnswerInput {
    pub question_id: Uuid,
    pub answer: Value,
}

/// Fields other than `answers` (e.g. `score` from the client) are ignored: the score is computed by the server.
#[derive(Debug, Deserialize)]
pub struct SubmitAttemptRequest {
    #[serde(default)]
    pub answers: Vec<AnswerInput>,
}

fn norm_text(value: &Value) -> Option<String> {
    let raw = match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(collapsed.to_uppercase())
}

fn norm_set(value: &Value) -> Option<Vec<String>> {
    let mut items = value
        .as_array()?
        .iter()
        .map(norm_text)
        .collect::<Option<Vec<_>>>()?;
    items.sort();
    items.dedup();
    Some(items)
}

fn norm_map(value: &Value) -> Option<Vec<(String, String)>> {
    let mut items = value
        .as_object()?
        .iter()
        .map(|(k, v)| Some((k.trim().to_uppercase(), norm_text(v)?)))
        .collect::<Option<Vec<_>>>()?;
    items.sort();
    Some(items)
}

/// Score of one answer from `answer_key.correct`. `None` = needs manual grading
/// (essays, or a key that is not in a shape that can be graded automatically).
fn grade_answer(question_type: &str, answer_key: &Value, answer: Option<&Value>) -> Option<bool> {
    if question_type == "ESSAY" {
        // An essay left empty earns nothing; there is nothing for a teacher to read.
        return answer.is_none().then_some(false);
    }
    let key = answer_key.get("correct")?;
    let Some(answer) = answer else {
        // Unanswered objective questions count as wrong, as long as the key is valid.
        let key_valid = match question_type {
            "MULTIPLE_CHOICE" => norm_set(key).is_some(),
            "MATCHING" => norm_map(key).is_some(),
            "SHORT_ANSWER" => norm_text(key).is_some() || norm_set(key).is_some(),
            _ => norm_text(key).is_some(),
        };
        return key_valid.then_some(false);
    };
    match question_type {
        "SINGLE_CHOICE" => {
            let key = norm_text(key)?;
            Some(norm_text(answer).is_some_and(|a| a == key))
        }
        "MULTIPLE_CHOICE" => {
            let key = norm_set(key)?;
            Some(norm_set(answer).is_some_and(|a| a == key))
        }
        "MATCHING" => {
            let key = norm_map(key)?;
            Some(norm_map(answer).is_some_and(|a| a == key))
        }
        "SHORT_ANSWER" => {
            let accepted = norm_set(key).or_else(|| norm_text(key).map(|k| vec![k]))?;
            Some(norm_text(answer).is_some_and(|a| accepted.contains(&a)))
        }
        _ => None,
    }
}

/// The average of the points of every question; `None` while one still waits for a teacher.
fn compute_score(points: &[Option<f64>]) -> Option<f64> {
    if points.is_empty() {
        return Some(0.0);
    }
    let total: f64 = points.iter().copied().sum::<Option<f64>>()?;
    Some((total * 100.0 / points.len() as f64).round() / 100.0)
}

pub async fn submit_attempt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
    Json(req): Json<SubmitAttemptRequest>,
) -> Result<Json<ApiResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (mut tx, attempt) = exam_room::open_attempt(tx, &auth, student_id, attempt_id).await?;
    // Handing in after the time is allowed, but only what was saved in time counts.
    if attempt.in_time() {
        exam_room::store_answers(&mut tx, &auth, &attempt, req.answers).await?;
    }
    exam_room::finish(&mut tx, &auth, attempt.id).await?;
    let sql = format!(
        "SELECT {ATTEMPT_COLUMNS} FROM m_cbt.cbt_student_attempts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(attempt_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Serialize, FromRow)]
pub struct ParticipantQuestion {
    pub id: Uuid,
    pub question_type: String,
    pub prompt: String,
    pub options: Value,
    pub media_key: Option<String>,
}

/// Questions for participants: without `answer_key`, in a stable random order per attempt,
/// only while the session is `OPEN` and the student's attempt is still running.
pub async fn participant_questions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<ParticipantQuestion>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let attempt: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT a.id
        FROM m_cbt.cbt_student_attempts a
        JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
        WHERE a.session_id = $1 AND a.student_id = $2
          AND a.scope_type = $3 AND a.scope_id = $4
          AND a.status = 'IN_PROGRESS' AND s.status = 'OPEN'
        "#,
    )
    .bind(session_id)
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(attempt_id) = attempt else {
        return Err(AppError::conflict(
            "CBT_ATTEMPT_NOT_OPEN",
            Some("FR-EDU-08"),
            "Mulai percobaan pada sesi yang sedang dibuka terlebih dahulu.",
        ));
    };
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ParticipantQuestion>(
        r#"
        SELECT q.id, q.question_type, q.prompt, q.options, q.media_key
        FROM m_cbt.cbt_exam_sessions s
        JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
        JOIN m_cbt.cbt_questions q ON q.bank_id = e.bank_id
        WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3
          AND ($6::uuid IS NULL OR (md5(q.id::text || $4::text), q.id) > (
                SELECT md5(q2.id::text || $4::text), q2.id
                FROM m_cbt.cbt_questions q2 WHERE q2.id = $6))
        ORDER BY md5(q.id::text || $4::text), q.id
        LIMIT $5
        "#,
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(attempt_id)
    .bind(limit + 1)
    .bind(page.cursor)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

#[derive(Debug, Deserialize)]
pub struct AntiCheatRequest {
    pub event_type: String,
    pub detail: Option<String>,
}

pub async fn log_anti_cheat(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
    Json(req): Json<AntiCheatRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let event_type = clean_text(&req.event_type, 40).ok_or_else(|| {
        invalid(
            "event_type",
            "CBT_EVENT_INVALID",
            Some("FR-EDU-08"),
            "event_type wajib, maks 40 karakter.",
            &req.event_type,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let owned: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM m_cbt.cbt_student_attempts
         WHERE id = $1 AND student_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(attempt_id)
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if owned.is_none() {
        return Err(AppError::not_found(
            "CBT_ATTEMPT_NOT_FOUND",
            "Percobaan tidak ditemukan untuk akun ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_anti_cheat_events
            (id, scope_type, scope_id, attempt_id, event_type, detail)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(attempt_id)
    .bind(&event_type)
    .bind(
        req.detail
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "attempt_id": attempt_id }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct ProctorReportRequest {
    pub notes: String,
    pub signed_document_key: Option<String>,
}

pub async fn proctor_report(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    Json(req): Json<ProctorReportRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let notes = clean_text(&req.notes, 4000).ok_or_else(|| {
        invalid(
            "notes",
            "CBT_NOTES_INVALID",
            Some("FR-EDU-08"),
            "Catatan wajib, maks 4000 karakter.",
            &req.notes,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_cbt.cbt_exam_sessions",
        session_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "CBT_SESSION_NOT_FOUND",
            "Sesi ujian tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cbt.cbt_proctor_reports
            (id, scope_type, scope_id, session_id, notes, signed_document_key)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (session_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(session_id)
    .bind(&notes)
    .bind(
        req.signed_document_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_PROCTOR_REPORT_DUPLICATE",
            Some("FR-EDU-08"),
            "Berita acara untuk sesi ini sudah ada.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "session_id": session_id }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exam_tokens_are_short_and_differ() {
        let tokens: std::collections::HashSet<String> = (0..50).map(|_| new_token()).collect();
        assert_eq!(
            tokens.len(),
            50,
            "ujian yang dibuat beruntun tidak berbagi token"
        );
        assert!(tokens.iter().all(|token| token.len() == 6
            && token.bytes().all(|c| TOKEN_ALPHABET.contains(&c))));
    }

    #[test]
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  Soal 1 ", 80), Some("Soal 1".to_string()));
        assert_eq!(clean_text("  ", 80), None);
    }

    #[test]
    fn normalizes_allowed_values() {
        assert_eq!(
            allowed(
                "essay",
                QUESTION_TYPES,
                "question_type",
                "CBT_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "ESSAY"
        );
        assert!(
            allowed(
                "HOTS",
                QUESTION_TYPES,
                "question_type",
                "CBT_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }

    #[test]
    fn grades_objective_answers_on_server() {
        let key = serde_json::json!({ "correct": "b" });
        assert_eq!(
            grade_answer("SINGLE_CHOICE", &key, Some(&serde_json::json!(" B "))),
            Some(true)
        );
        assert_eq!(
            grade_answer("SINGLE_CHOICE", &key, Some(&serde_json::json!("C"))),
            Some(false)
        );
        assert_eq!(
            grade_answer("SINGLE_CHOICE", &key, Some(&serde_json::json!(["B"]))),
            Some(false)
        );
        assert_eq!(grade_answer("SINGLE_CHOICE", &key, None), Some(false));

        let multi = serde_json::json!({ "correct": ["A", "C"] });
        assert_eq!(
            grade_answer(
                "MULTIPLE_CHOICE",
                &multi,
                Some(&serde_json::json!(["c", "a"]))
            ),
            Some(true)
        );
        assert_eq!(
            grade_answer("MULTIPLE_CHOICE", &multi, Some(&serde_json::json!(["A"]))),
            Some(false)
        );

        let matching = serde_json::json!({ "correct": { "1": "x", "2": "y" } });
        assert_eq!(
            grade_answer(
                "MATCHING",
                &matching,
                Some(&serde_json::json!({ "2": "Y", "1": "X" }))
            ),
            Some(true)
        );
        assert_eq!(
            grade_answer(
                "MATCHING",
                &matching,
                Some(&serde_json::json!({ "1": "y", "2": "x" }))
            ),
            Some(false)
        );

        let short = serde_json::json!({ "correct": ["Jakarta", "DKI Jakarta"] });
        assert_eq!(
            grade_answer(
                "SHORT_ANSWER",
                &short,
                Some(&serde_json::json!("  dki   jakarta "))
            ),
            Some(true)
        );
    }

    #[test]
    fn essays_and_keyless_questions_wait_for_manual_grading() {
        let key = serde_json::json!({ "correct": "A" });
        assert_eq!(
            grade_answer("ESSAY", &key, Some(&serde_json::json!("teks"))),
            None
        );
        assert_eq!(
            grade_answer(
                "SINGLE_CHOICE",
                &serde_json::json!({}),
                Some(&serde_json::json!("A"))
            ),
            None
        );
        assert_eq!(grade_answer("ESSAY", &key, None), Some(false));
        assert_eq!(compute_score(&[Some(100.0), None]), None);
    }

    #[test]
    fn score_is_server_computed_percentage() {
        assert_eq!(
            compute_score(&[Some(100.0), Some(0.0), Some(100.0)]),
            Some(66.67)
        );
        assert_eq!(compute_score(&[Some(100.0), Some(75.5)]), Some(87.75));
        assert_eq!(compute_score(&[]), Some(0.0));
    }

    #[test]
    fn client_score_field_is_ignored() {
        let req: SubmitAttemptRequest =
            serde_json::from_value(serde_json::json!({ "score": 100, "answers": [] })).unwrap();
        assert!(req.answers.is_empty());
    }

    #[test]
    fn participant_question_has_no_answer_key() {
        let row = ParticipantQuestion {
            id: Uuid::nil(),
            question_type: "SINGLE_CHOICE".into(),
            prompt: "?".into(),
            options: serde_json::json!(["A", "B"]),
            media_key: None,
        };
        let json = serde_json::to_value(row).unwrap();
        assert!(json.get("answer_key").is_none());
    }

    #[test]
    fn rejects_invalid_timestamp() {
        assert!(parse_ts("10-07-2026", "starts_at").is_err());
        assert!(parse_ts("2026-07-10T08:00:00+07:00", "starts_at").is_ok());
    }
}

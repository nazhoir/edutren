use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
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
        .route("/exams", get(list_exams).post(create_exam))
        .route(
            "/exams/{id}/sessions",
            get(list_sessions).post(create_session),
        )
        .route("/sessions/{id}/status", post(set_session_status))
        .route(
            "/sessions/{id}/attempts",
            get(list_attempts).post(start_attempt),
        )
        .route("/attempts/{id}/submit", post(submit_attempt))
        .route("/attempts/{id}/anti-cheat", post(log_anti_cheat))
        .route("/sessions/{id}/proctor-report", post(proctor_report))
}

const QUESTION_TYPES: &[&str] = &[
    "SINGLE_CHOICE",
    "MULTIPLE_CHOICE",
    "MATCHING",
    "SHORT_ANSWER",
    "ESSAY",
];

fn clean_text(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return None;
    }
    Some(trimmed.to_string())
}

fn invalid(field: &'static str, code: &'static str, message: &'static str, raw: &str) -> AppError {
    AppError::validation(
        code,
        Some("FR-EDU-08"),
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: raw.to_string(),
        }],
    )
}

fn allowed<'a>(value: &str, list: &[&'a str], field: &'static str) -> Result<&'a str, AppError> {
    let normalized = value.trim().to_ascii_uppercase();
    list.iter()
        .copied()
        .find(|item| *item == normalized)
        .ok_or_else(|| invalid(field, "CBT_VALUE_INVALID", "Nilai tidak dikenal.", value))
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "CBT_TIMESTAMP_INVALID",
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
            "Nilai harus objek atau array JSON.",
            &value.to_string(),
        ));
    }
    Ok(value)
}

async fn in_scope(
    state: &AppState,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    // table names are internal constants, never user input.
    let sql = format!("SELECT 1 FROM {table} WHERE id = $1 AND scope_type = $2 AND scope_id = $3");
    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(found.is_some())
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
) -> Result<Json<ApiResponse<Vec<BankRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, BankRow>(
        r#"
        SELECT id, name, subject, shared_with_foundation, created_at
        FROM cbt_question_banks
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY name LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_bank(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBankRequest>,
) -> Result<Json<ApiResponse<BankRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "CBT_BANK_NAME_INVALID",
            "Nama bank soal wajib, maks 80 karakter.",
            &req.name,
        )
    })?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        invalid(
            "subject",
            "CBT_SUBJECT_INVALID",
            "Mapel wajib, maks 80 karakter.",
            &req.subject,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO cbt_question_banks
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
        "SELECT id, name, subject, shared_with_foundation, created_at FROM cbt_question_banks WHERE id = $1",
    )
    .bind(id)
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

pub async fn list_questions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(bank_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<QuestionRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, QuestionRow>(
        r#"
        SELECT id, bank_id, question_type, prompt, options, answer_key, media_key, created_at
        FROM cbt_questions
        WHERE bank_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY created_at LIMIT 500
        "#,
    )
    .bind(bank_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_question(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(bank_id): Path<Uuid>,
    Json(req): Json<CreateQuestionRequest>,
) -> Result<Json<ApiResponse<QuestionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let question_type = allowed(&req.question_type, QUESTION_TYPES, "question_type")?;
    let prompt = clean_text(&req.prompt, 5000).ok_or_else(|| {
        invalid(
            "prompt",
            "CBT_PROMPT_INVALID",
            "Pertanyaan wajib, maks 5000 karakter.",
            &req.prompt,
        )
    })?;
    let options = parse_json_object(req.options, "options", serde_json::json!([]))?;
    let answer_key = parse_json_object(req.answer_key, "answer_key", serde_json::json!({}))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "cbt_question_banks",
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
        INSERT INTO cbt_questions
            (id, scope_type, scope_id, bank_id, question_type, prompt, options, answer_key, media_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(bank_id)
    .bind(question_type)
    .bind(&prompt)
    .bind(&options)
    .bind(&answer_key)
    .bind(req.media_key.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, QuestionRow>(
        r#"
        SELECT id, bank_id, question_type, prompt, options, answer_key, media_key, created_at
        FROM cbt_questions WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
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
) -> Result<Json<ApiResponse<Vec<ExamRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ExamRow>(
        r#"
        SELECT id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token, created_at
        FROM cbt_exams
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY starts_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    if !(1..=600).contains(&req.duration_minutes) {
        return Err(invalid(
            "duration_minutes",
            "CBT_DURATION_INVALID",
            "duration_minutes harus 1-600.",
            &req.duration_minutes.to_string(),
        ));
    }
    let mode = match req.mode.as_deref() {
        None => "ONLINE",
        Some(value) => allowed(value, &["ONLINE", "LAN_SYNC"], "mode")?,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "cbt_question_banks",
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
        INSERT INTO cbt_exams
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
    .bind(Uuid::now_v7().simple().to_string()[..8].to_ascii_uppercase())
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, ExamRow>(
        r#"
        SELECT id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token, created_at
        FROM cbt_exams WHERE id = $1
        "#,
    )
    .bind(id)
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

pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(exam_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<SessionRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM cbt_exam_sessions
        WHERE exam_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY created_at LIMIT 200
        "#,
    )
    .bind(exam_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
        Some(value) => allowed(value, &["ONLINE", "LAN_SYNC"], "mode")?,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(&state, "cbt_exams", exam_id, scope_type.as_str(), scope_id).await? {
        return Err(AppError::not_found(
            "CBT_EXAM_NOT_FOUND",
            "Ujian tidak ditemukan.",
        ));
    }
    if !in_scope(
        &state,
        "edu_study_groups",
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
        INSERT INTO cbt_exam_sessions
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
        FROM cbt_exam_sessions WHERE id = $1
        "#,
    )
    .bind(id)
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
    let status = allowed(&req.status, &["SCHEDULED", "OPEN", "CLOSED"], "status")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE cbt_exam_sessions SET status = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "CBT_SESSION_NOT_FOUND",
            "Sesi ujian tidak ditemukan.",
        ));
    }
    let row = sqlx::query_as::<_, SessionRow>(
        r#"
        SELECT id, exam_id, study_group_id, room, mode, status, created_at
        FROM cbt_exam_sessions WHERE id = $1
        "#,
    )
    .bind(session_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct StartAttemptRequest {
    pub student_id: Uuid,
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
) -> Result<Json<ApiResponse<Vec<AttemptRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {ATTEMPT_COLUMNS} FROM cbt_student_attempts
         WHERE session_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY started_at LIMIT 1000"
    );
    let rows = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(session_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn start_attempt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
    Json(req): Json<StartAttemptRequest>,
) -> Result<Json<ApiResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    auth.require_self_student(&state.pool, req.student_id)
        .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let session: Option<(String, Uuid)> = sqlx::query_as(
        "SELECT status, study_group_id FROM cbt_exam_sessions WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, group_id)) = session else {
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
    let member: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM edu_study_group_memberships WHERE study_group_id = $1 AND student_id = $2",
    )
    .bind(group_id)
    .bind(req.student_id)
    .fetch_optional(&mut *tx)
    .await?;
    if member.is_none() {
        return Err(AppError::validation(
            "CBT_STUDENT_NOT_IN_GROUP",
            Some("FR-EDU-08"),
            "Siswa bukan anggota rombel sesi ujian ini.",
            vec![FieldError {
                field: "student_id".to_string(),
                issue: req.student_id.to_string(),
            }],
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO cbt_student_attempts (id, scope_type, scope_id, session_id, student_id)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (session_id, student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(session_id)
    .bind(req.student_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_ATTEMPT_DUPLICATE",
            Some("FR-EDU-08"),
            "Siswa sudah memulai percobaan untuk sesi ini.",
        ));
    }
    let sql = format!("SELECT {ATTEMPT_COLUMNS} FROM cbt_student_attempts WHERE id = $1");
    let row = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct SubmitAttemptRequest {
    pub score: f64,
}

pub async fn submit_attempt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
    Json(req): Json<SubmitAttemptRequest>,
) -> Result<Json<ApiResponse<AttemptRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    if !req.score.is_finite() || !(0.0..=100.0).contains(&req.score) {
        return Err(invalid(
            "score",
            "CBT_SCORE_INVALID",
            "Skor harus 0-100.",
            &req.score.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        r#"
        UPDATE cbt_student_attempts
        SET submitted_at = NOW(), score = $1::numeric, status = 'SUBMITTED'
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'IN_PROGRESS'
        "#,
    )
    .bind(req.score.to_string())
    .bind(attempt_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CBT_ATTEMPT_NOT_OPEN",
            Some("FR-EDU-08"),
            "Percobaan tidak ditemukan atau sudah dikumpulkan.",
        ));
    }
    let sql = format!("SELECT {ATTEMPT_COLUMNS} FROM cbt_student_attempts WHERE id = $1");
    let row = sqlx::query_as::<_, AttemptRow>(&sql)
        .bind(attempt_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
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
            "event_type wajib, maks 40 karakter.",
            &req.event_type,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "cbt_student_attempts",
        attempt_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "CBT_ATTEMPT_NOT_FOUND",
            "Percobaan tidak ditemukan.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO cbt_anti_cheat_events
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
            "Catatan wajib, maks 4000 karakter.",
            &req.notes,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "cbt_exam_sessions",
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
        INSERT INTO cbt_proctor_reports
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
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  Soal 1 ", 80), Some("Soal 1".to_string()));
        assert_eq!(clean_text("  ", 80), None);
    }

    #[test]
    fn normalizes_allowed_values() {
        assert_eq!(
            allowed("essay", QUESTION_TYPES, "question_type").unwrap(),
            "ESSAY"
        );
        assert!(allowed("HOTS", QUESTION_TYPES, "question_type").is_err());
    }

    #[test]
    fn rejects_invalid_timestamp() {
        assert!(parse_ts("10-07-2026", "starts_at").is_err());
        assert!(parse_ts("2026-07-10T08:00:00+07:00", "starts_at").is_ok());
    }
}

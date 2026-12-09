use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/{id}/status", post(set_session_status))
        .route("/cases", get(list_cases).post(create_case))
        .route("/interests", get(list_interests).post(create_interest))
        .route(
            "/home-visits",
            get(list_home_visits).post(create_home_visit),
        )
        .route("/summons", get(list_summons).post(create_summons))
}

fn clean_text(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return None;
    }
    Some(trimmed.to_string())
}

fn invalid(field: &'static str, message: &'static str, raw: &str) -> AppError {
    AppError::validation(
        "BK_INVALID",
        Some("FR-EDU-09"),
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
        .ok_or_else(|| invalid(field, "Nilai tidak dikenal.", value))
}

fn parse_date(value: &str, field: &'static str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| invalid(field, "Tanggal harus berformat YYYY-MM-DD.", value))
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "Waktu harus RFC 3339, mis. 2026-07-10T08:00:00+07:00.",
                value,
            )
        })
}

async fn student_in_scope(
    state: &AppState,
    student_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM mod_students WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(found.is_some())
}

async fn require_student(
    state: &AppState,
    student_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if student_in_scope(state, student_id, scope_type, scope_id).await? {
        return Ok(());
    }
    Err(AppError::not_found(
        "BK_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct SessionFilter {
    pub student_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    pub student_id: Uuid,
    pub counselor_employee_id: Option<Uuid>,
    pub trigger_source: Option<String>,
    pub scheduled_at: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub share_with_guardian: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub counselor_employee_id: Option<Uuid>,
    pub trigger_source: String,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub status: String,
    pub notes: Option<String>,
    pub share_with_guardian: bool,
    pub created_at: DateTime<Utc>,
}

const SESSION_COLUMNS: &str = r#"
    id, student_id, counselor_employee_id, trigger_source, scheduled_at, status,
    notes, share_with_guardian, created_at
"#;

pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(filter): axum::extract::Query<SessionFilter>,
) -> Result<Json<ApiResponse<Vec<SessionRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {SESSION_COLUMNS} FROM bk_sessions
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR student_id = $3)
         ORDER BY created_at DESC LIMIT 300"
    );
    let rows = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.student_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let trigger_source = match req.trigger_source.as_deref() {
        None => "BOOKING",
        Some(value) => allowed(
            value,
            &[
                "BOOKING",
                "ATTENDANCE_ALERT",
                "DISCIPLINE_ALERT",
                "GRADE_DROP",
            ],
            "trigger_source",
        )?,
    };
    let scheduled_at = match req
        .scheduled_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(parse_ts(value, "scheduled_at")?),
        None => None,
    };
    let notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(4000).collect::<String>());

    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    if let Some(employee_id) = req.counselor_employee_id {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "BK_COUNSELOR_NOT_FOUND",
                "Guru BK tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO bk_sessions
            (id, scope_type, scope_id, student_id, counselor_employee_id,
             trigger_source, scheduled_at, notes, share_with_guardian)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.counselor_employee_id)
    .bind(trigger_source)
    .bind(scheduled_at)
    .bind(&notes)
    .bind(req.share_with_guardian)
    .execute(&state.pool)
    .await?;

    let sql = format!("SELECT {SESSION_COLUMNS} FROM bk_sessions WHERE id = $1");
    let row = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_session_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let status = allowed(
        &req.status,
        &["REQUESTED", "SCHEDULED", "DONE", "CANCELLED"],
        "status",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE bk_sessions SET status = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "BK_SESSION_NOT_FOUND",
            "Sesi konseling tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!("SELECT {SESSION_COLUMNS} FROM bk_sessions WHERE id = $1");
    let row = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateCaseRequest {
    pub student_id: Uuid,
    pub severity: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub share_with_guardian: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CaseRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub severity: String,
    pub summary: String,
    pub status: String,
    pub share_with_guardian: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_cases(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CaseRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, CaseRow>(
        r#"
        SELECT id, student_id, severity, summary, status, share_with_guardian, created_at
        FROM bk_cases
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_case(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCaseRequest>,
) -> Result<Json<ApiResponse<CaseRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let summary = clean_text(&req.summary, 200).ok_or_else(|| {
        invalid(
            "summary",
            "Ringkasan kasus wajib diisi, maksimal 200 karakter.",
            &req.summary,
        )
    })?;
    let severity = match req.severity.as_deref() {
        None => "LOW",
        Some(value) => allowed(value, &["LOW", "MEDIUM", "HIGH"], "severity")?,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO bk_cases
            (id, scope_type, scope_id, student_id, severity, summary, share_with_guardian)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(severity)
    .bind(&summary)
    .bind(req.share_with_guardian)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, CaseRow>(
        r#"
        SELECT id, student_id, severity, summary, status, share_with_guardian, created_at
        FROM bk_cases WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateInterestRequest {
    pub student_id: Uuid,
    pub instrument: String,
    #[serde(default)]
    pub result: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct InterestRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub instrument: String,
    pub result: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn list_interests(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<InterestRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, InterestRow>(
        r#"
        SELECT id, student_id, instrument, result, created_at
        FROM bk_interest_assessments
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_interest(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateInterestRequest>,
) -> Result<Json<ApiResponse<InterestRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let instrument = clean_text(&req.instrument, 80).ok_or_else(|| {
        invalid(
            "instrument",
            "Nama instrumen wajib diisi, maksimal 80 karakter.",
            &req.instrument,
        )
    })?;
    let result = req.result.unwrap_or_else(|| serde_json::json!({}));
    if !result.is_object() {
        return Err(invalid(
            "result",
            "Hasil asesmen harus berupa objek JSON.",
            &result.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO bk_interest_assessments
            (id, scope_type, scope_id, student_id, instrument, result)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&instrument)
    .bind(&result)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, InterestRow>(
        "SELECT id, student_id, instrument, result, created_at FROM bk_interest_assessments WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateHomeVisitRequest {
    pub student_id: Uuid,
    pub visited_on: String,
    pub findings: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HomeVisitRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub visited_on: NaiveDate,
    pub findings: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_home_visits(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<HomeVisitRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, HomeVisitRow>(
        r#"
        SELECT id, student_id, visited_on, findings, created_at
        FROM bk_home_visits
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY visited_on DESC LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_home_visit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHomeVisitRequest>,
) -> Result<Json<ApiResponse<HomeVisitRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let visited_on = parse_date(&req.visited_on, "visited_on")?;
    let findings = clean_text(&req.findings, 4000).ok_or_else(|| {
        invalid(
            "findings",
            "Temuan kunjungan wajib diisi, maksimal 4000 karakter.",
            &req.findings,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO bk_home_visits (id, scope_type, scope_id, student_id, visited_on, findings)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(visited_on)
    .bind(&findings)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, HomeVisitRow>(
        "SELECT id, student_id, visited_on, findings, created_at FROM bk_home_visits WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateSummonsRequest {
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SummonsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_summons(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SummonsRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, SummonsRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, created_at
        FROM bk_parent_summons
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY issued_on DESC LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_summons(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSummonsRequest>,
) -> Result<Json<ApiResponse<SummonsRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let level = allowed(&req.level, &["SP1", "SP2", "SP3", "CALL"], "level")?;
    let reason = clean_text(&req.reason, 2000).ok_or_else(|| {
        invalid(
            "reason",
            "Alasan panggilan wajib diisi, maksimal 2000 karakter.",
            &req.reason,
        )
    })?;
    let issued_on = match req
        .issued_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => parse_date(value, "issued_on")?,
        None => Utc::now().date_naive(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO bk_parent_summons
            (id, scope_type, scope_id, student_id, level, reason, issued_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(level)
    .bind(&reason)
    .bind(issued_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, SummonsRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, created_at
        FROM bk_parent_summons WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_trigger_sources() {
        assert_eq!(
            allowed("grade_drop", &["BOOKING", "GRADE_DROP"], "trigger_source").unwrap(),
            "GRADE_DROP"
        );
        assert!(allowed("WHATSAPP", &["BOOKING", "GRADE_DROP"], "trigger_source").is_err());
    }

    #[test]
    fn parses_dates_and_timestamps() {
        assert_eq!(
            parse_date("2026-07-06", "visited_on").unwrap().to_string(),
            "2026-07-06"
        );
        assert!(parse_date("06-07-2026", "visited_on").is_err());
        assert!(parse_ts("2026-07-06T09:00:00+07:00", "scheduled_at").is_ok());
        assert!(parse_ts("2026-07-06 09:00", "scheduled_at").is_err());
    }
}

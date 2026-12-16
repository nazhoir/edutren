use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission, require_read_permission};
use postren_core::{
    db::begin_tenant_tx,
    middleware::{AuthContext, ContextScopeType},
    registry::ScopeType,
    state::AppState,
};
use postren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/discipline-points", get(list_points).post(create_points))
        .route("/warning-letters", get(list_letters).post(create_letter))
        .route(
            "/extracurriculars",
            get(list_extracurriculars).post(create_extracurricular),
        )
        .route("/orgs", get(list_orgs).post(create_org))
        .route(
            "/evote/elections",
            get(list_elections).post(create_election),
        )
        .route("/evote/elections/{id}/status", post(set_election_status))
        .route("/evote/elections/{id}/voters", post(add_voter))
        .route("/evote/elections/{id}/results", get(results))
}

/// Rute pemilih (konteks siswa). Identitas pemilih selalu dari token (T-051).
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/evote/elections", get(portal_elections))
        .route("/evote/elections/{id}/ballots", post(cast_ballot))
        .route("/discipline-points", get(portal_points))
}

/// Poin tata tertib siswa/anak — dibaca dari token, bukan parameter.
pub async fn portal_points(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = postren_core::portal_self::actor(&state, &auth).await?;
    postren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(p) AS row
            FROM m_student_affairs.saf_discipline_points p
            WHERE p.scope_type = $1 AND p.scope_id = $2 AND {}
            ORDER BY p.recorded_on DESC LIMIT 200
            "#,
            postren_core::portal_self::owned_person("p")
        ),
    )
    .await
}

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
        Some("FR-EDU-10"),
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
        .ok_or_else(|| invalid(field, "SAF_VALUE_INVALID", "Nilai tidak dikenal.", value))
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "SAF_TIMESTAMP_INVALID",
                "Waktu harus RFC 3339, mis. 2026-09-01T08:00:00+07:00.",
                value,
            )
        })
}

fn valid_window(start: DateTime<Utc>, end: DateTime<Utc>) -> bool {
    end > start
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

async fn require_student(
    state: &AppState,
    student_id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if postren_core::people::student_in_scope(&state.pool, scope_type, scope_id, student_id).await?
    {
        return Ok(());
    }
    Err(AppError::not_found(
        "SAF_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreatePointsRequest {
    pub student_id: Uuid,
    pub points: i16,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PointsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub points: i16,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_points(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PointsRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, created_at
        FROM m_student_affairs.saf_discipline_points
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY recorded_on DESC, created_at DESC LIMIT 500
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_points(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePointsRequest>,
) -> Result<Json<ApiResponse<PointsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1..=100).contains(&req.points) {
        return Err(invalid(
            "points",
            "SAF_POINTS_INVALID",
            "points harus 1-100.",
            &req.points.to_string(),
        ));
    }
    let category = clean_text(&req.category, 60).ok_or_else(|| {
        invalid(
            "category",
            "SAF_CATEGORY_INVALID",
            "Kategori wajib diisi, maksimal 60 karakter.",
            &req.category,
        )
    })?;
    let recorded_on = match req
        .recorded_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
            invalid(
                "recorded_on",
                "SAF_DATE_INVALID",
                "Tanggal harus YYYY-MM-DD.",
                value,
            )
        })?,
        None => Utc::now().date_naive(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_discipline_points
            (id, scope_type, scope_id, student_id, points, category, note, recorded_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.points)
    .bind(&category)
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(recorded_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, created_at
        FROM m_student_affairs.saf_discipline_points WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateLetterRequest {
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub signed_document_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LetterRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: NaiveDate,
    pub signed_document_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_letters(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<LetterRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_student_affairs.saf_warning_letters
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

pub async fn create_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateLetterRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let level = allowed(&req.level, &["SP1", "SP2", "SP3"], "level")?;
    let reason = clean_text(&req.reason, 2000).ok_or_else(|| {
        invalid(
            "reason",
            "SAF_REASON_INVALID",
            "Alasan wajib diisi, maksimal 2000 karakter.",
            &req.reason,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_warning_letters
            (id, scope_type, scope_id, student_id, level, reason, signed_document_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(level)
    .bind(&reason)
    .bind(
        req.signed_document_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_student_affairs.saf_warning_letters WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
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
    pub created_at: DateTime<Utc>,
}

pub async fn list_extracurriculars(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ExtracurricularRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ExtracurricularRow>(
        r#"
        SELECT id, name, coach_employee_id, schedule_note, created_at
        FROM m_student_affairs.saf_extracurriculars
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY name LIMIT 100
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
            "Nama ekskul wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(coach) = req.coach_employee_id
        && !postren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, coach)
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
        SELECT id, name, coach_employee_id, schedule_note, created_at
        FROM m_student_affairs.saf_extracurriculars WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateOrgRequest {
    pub name: String,
    pub org_type: String,
    pub period_label: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OrgRow {
    pub id: Uuid,
    pub name: String,
    pub org_type: String,
    pub period_label: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_orgs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OrgRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, OrgRow>(
        r#"
        SELECT id, name, org_type, period_label, created_at
        FROM m_student_affairs.saf_student_orgs
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY period_label DESC, name LIMIT 100
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
            "Nama organisasi wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let org_type = allowed(&req.org_type, &["OSIS", "OPPM", "BEM"], "org_type")?;
    let period_label = clean_text(&req.period_label, 40).ok_or_else(|| {
        invalid(
            "period_label",
            "SAF_PERIOD_INVALID",
            "Periode wajib diisi, maksimal 40 karakter.",
            &req.period_label,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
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
        "SELECT id, name, org_type, period_label, created_at FROM m_student_affairs.saf_student_orgs WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateElectionRequest {
    pub title: String,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ElectionRow {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const ELECTION_COLUMNS: &str = "id, title, starts_at, ends_at, status, created_at";

pub async fn list_elections(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ElectionRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_student_affairs.saf_evote_elections
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY starts_at DESC LIMIT 100"
    );
    let rows = sqlx::query_as::<_, ElectionRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_election(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateElectionRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "SAF_TITLE_INVALID",
            "Judul pemilihan wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let starts_at = parse_ts(&req.starts_at, "starts_at")?;
    let ends_at = parse_ts(&req.ends_at, "ends_at")?;
    if !valid_window(starts_at, ends_at) {
        return Err(invalid(
            "ends_at",
            "SAF_RANGE_INVALID",
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_evote_elections
            (id, scope_type, scope_id, title, starts_at, ends_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(starts_at)
    .bind(ends_at)
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_student_affairs.saf_evote_elections WHERE id = $1"
    );
    let row = sqlx::query_as::<_, ElectionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ElectionStatusRequest {
    pub status: String,
}

pub async fn set_election_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ElectionStatusRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "OPEN", "CLOSED", "PUBLISHED"],
        "status",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_student_affairs.saf_evote_elections SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "SAF_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_student_affairs.saf_evote_elections WHERE id = $1"
    );
    let row = sqlx::query_as::<_, ElectionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct AddVoterRequest {
    pub student_id: Uuid,
}

pub async fn add_voter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<AddVoterRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "m_student_affairs.saf_evote_elections",
        election_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "SAF_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_evote_voter_roll (id, scope_type, scope_id, election_id, student_id)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (election_id, student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(req.student_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_VOTER_DUPLICATE",
            Some("FR-EDU-10"),
            "Siswa sudah terdaftar sebagai pemilih pada pemilihan ini.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "election_id": election_id, "student_id": req.student_id }),
    )))
}

/// `student_id` tidak diterima: pemilih selalu pemilik token.
#[derive(Debug, Deserialize)]
pub struct CastBallotRequest {
    pub candidate_ref: String,
}

fn require_student_context(auth: &AuthContext) -> Result<(), AppError> {
    if auth.ctx_type == Some(ContextScopeType::Student) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "STUDENT_CONTEXT_REQUIRED",
        Some("BR-VOTE-01"),
        "Pemungutan suara hanya dari konteks siswa.",
    ))
}

/// Pemilihan yang memuat pemanggil di DPT, beserta status sudah memilih.
#[derive(Debug, Serialize, FromRow)]
pub struct PortalElectionRow {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: String,
    pub has_voted: bool,
}

pub async fn portal_elections(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PortalElectionRow>>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    require_student_context(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let rows = sqlx::query_as::<_, PortalElectionRow>(
        r#"
        SELECT e.id, e.title, e.starts_at, e.ends_at, e.status, r.has_voted
        FROM m_student_affairs.saf_evote_elections e
        JOIN m_student_affairs.saf_evote_voter_roll r ON r.election_id = e.id
        WHERE r.student_id = $1 AND e.scope_type = $2 AND e.scope_id = $3
        ORDER BY e.starts_at DESC LIMIT 100
        "#,
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn cast_ballot(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<CastBallotRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    require_student_context(&auth)?;
    let candidate_ref = clean_text(&req.candidate_ref, 80).ok_or_else(|| {
        invalid(
            "candidate_ref",
            "SAF_CANDIDATE_INVALID",
            "Kandidat wajib diisi, maksimal 80 karakter.",
            &req.candidate_ref,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let election: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_student_affairs.saf_evote_elections
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(status) = election else {
        return Err(AppError::not_found(
            "SAF_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if status != "OPEN" {
        return Err(AppError::conflict(
            "SAF_ELECTION_NOT_OPEN",
            Some("FR-EDU-10"),
            "Pemilihan belum dibuka atau sudah ditutup.",
        ));
    }
    // Penanda hak pilih di-update lebih dulu; kotak suara tetap anonim (BR-VOTE-01).
    let marked = sqlx::query(
        "UPDATE m_student_affairs.saf_evote_voter_roll SET has_voted = TRUE
         WHERE election_id = $1 AND student_id = $2 AND has_voted = FALSE",
    )
    .bind(election_id)
    .bind(student_id)
    .execute(&mut *tx)
    .await?;
    if marked.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_ALREADY_VOTED",
            Some("BR-VOTE-01"),
            "Siswa tidak terdaftar sebagai pemilih atau sudah memilih.",
        ));
    }
    // UUIDv4 (bukan v7) dan `cast_at` presisi hari: id surat suara tidak membawa
    // waktu yang dapat dikorelasikan dengan urutan penanda DPT.
    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_evote_ballots (id, scope_type, scope_id, election_id, candidate_ref)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(&candidate_ref)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "ballot_id": id }),
    )))
}

fn results_visible(status: &str) -> bool {
    matches!(status, "CLOSED" | "PUBLISHED")
}

#[derive(Debug, Serialize, FromRow)]
pub struct ResultRow {
    pub candidate_ref: String,
    pub votes: i64,
}

pub async fn results(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ResultRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_student_affairs.saf_evote_elections WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(status) = status else {
        return Err(AppError::not_found(
            "SAF_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if !results_visible(&status) {
        return Err(AppError::conflict(
            "SAF_RESULTS_SEALED",
            Some("BR-VOTE-01"),
            "Hasil baru dapat dibaca setelah pemilihan ditutup.",
        ));
    }
    let rows = sqlx::query_as::<_, ResultRow>(
        r#"
        SELECT candidate_ref, count(*) AS votes
        FROM m_student_affairs.saf_evote_ballots
        WHERE election_id = $1 AND scope_type = $2 AND scope_id = $3
        GROUP BY candidate_ref
        ORDER BY votes DESC
        "#,
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_org_types() {
        assert_eq!(
            allowed("osis", &["OSIS", "OPPM", "BEM"], "org_type").unwrap(),
            "OSIS"
        );
        assert!(allowed("KARANG_TARUNA", &["OSIS", "OPPM", "BEM"], "org_type").is_err());
    }

    #[test]
    fn results_sealed_until_closed() {
        assert!(!results_visible("DRAFT"));
        assert!(!results_visible("OPEN"));
        assert!(results_visible("CLOSED"));
        assert!(results_visible("PUBLISHED"));
    }

    #[test]
    fn ballot_body_cannot_name_a_voter() {
        let req: CastBallotRequest = serde_json::from_value(serde_json::json!({
            "student_id": "00000000-0000-0000-0000-000000000001",
            "candidate_ref": "A"
        }))
        .unwrap();
        assert_eq!(req.candidate_ref, "A");
    }

    #[test]
    fn rejects_inverted_election_window() {
        let start = parse_ts("2026-09-01T10:00:00+07:00", "starts_at").unwrap();
        let end = parse_ts("2026-09-01T08:00:00+07:00", "ends_at").unwrap();
        let same = parse_ts("2026-09-01T10:00:00+07:00", "ends_at").unwrap();
        assert!(!valid_window(start, end));
        assert!(!valid_window(start, same));
        assert!(valid_window(end, start));
    }
}

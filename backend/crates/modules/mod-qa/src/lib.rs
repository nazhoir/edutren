// Quality assurance SPMI/SPME (FR-PT-04) and LPPM/BKD (FR-PT-05).
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, in_scope, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

pub fn spmi_router() -> Router<AppState> {
    Router::new()
        .route("/standards", get(list_standards).post(create_standard))
        .route("/cycles", get(list_cycles).post(create_cycle))
        .route("/cycles/{id}/status", post(set_cycle_status))
        .route("/findings", get(list_findings).post(create_finding))
        .route("/findings/{id}/status", post(set_finding_status))
        .route("/findings/{id}/ptk", get(list_ptk).post(create_ptk))
        .route("/ptk/{id}/verify", post(verify_ptk))
        .route("/rtm", get(list_rtm).post(create_rtm))
        .route(
            "/accreditations",
            get(list_accreditations).post(create_accreditation),
        )
        .route(
            "/accreditations/{id}/status",
            post(set_accreditation_status),
        )
        .route(
            "/accreditations/{id}/lkps/{table_code}/generate",
            post(generate_lkps),
        )
}

pub fn lppm_router() -> Router<AppState> {
    Router::new()
        .route("/grants", get(list_grants).post(create_grant))
        .route("/grants/{id}/status", post(set_grant_status))
        .route("/outputs", get(list_outputs).post(create_output))
        .route("/bkd", get(list_bkd).post(upsert_bkd))
        .route("/activities", get(list_activities).post(create_activity))
        .route("/activities/{id}/status", post(set_activity_status))
}

#[derive(Debug, Deserialize)]
pub struct CreateStandardRequest {
    pub doc_type: String,
    pub title: String,
    pub version: String,
    pub file_key: Option<String>,
    pub approved_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StandardRow {
    pub id: Uuid,
    pub doc_type: String,
    pub title: String,
    pub version: String,
    pub file_key: Option<String>,
    pub approved_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_standards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<StandardRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, StandardRow>(
        r#"
        SELECT id, doc_type, title, version, file_key, approved_on, created_at
        FROM m_quality_assurance.qa_spmi_standards
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR (doc_type, title, id) > (
              SELECT doc_type, title, id FROM m_quality_assurance.qa_spmi_standards WHERE id = $3))
        ORDER BY doc_type, title, id LIMIT $4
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

pub async fn create_standard(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateStandardRequest>,
) -> Result<Json<ApiResponse<StandardRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let doc_type = allowed(
        &req.doc_type,
        &["KEBIJAKAN", "MANUAL", "STANDAR"],
        "doc_type",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let title = clean_text(&req.title, 200).ok_or_else(|| {
        invalid(
            "title",
            "QA_TITLE_INVALID",
            Some("FR-PT-04"),
            "Judul dokumen wajib diisi, maksimal 200 karakter.",
            &req.title,
        )
    })?;
    let version = clean_text(&req.version, 20).ok_or_else(|| {
        invalid(
            "version",
            "QA_VERSION_INVALID",
            Some("FR-PT-04"),
            "Versi wajib diisi, maksimal 20 karakter.",
            &req.version,
        )
    })?;
    let approved_on = match req.approved_on.as_deref() {
        Some(value) => Some(parse_date(value, "approved_on", "QA_DATE_INVALID", None)?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_spmi_standards
            (id, scope_type, scope_id, doc_type, title, version, file_key, approved_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, doc_type, title, version) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(doc_type)
    .bind(&title)
    .bind(&version)
    .bind(optional_text(req.file_key.as_deref()))
    .bind(approved_on)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "QA_STANDARD_DUPLICATE",
            Some("FR-PT-04"),
            "Dokumen dengan tipe, judul, dan versi itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, StandardRow>(
        r#"
        SELECT id, doc_type, title, version, file_key, approved_on, created_at
        FROM m_quality_assurance.qa_spmi_standards WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Deserialize)]
pub struct CreateCycleRequest {
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CycleRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_cycles(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CycleRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CycleRow>(
        r#"
        SELECT id, name, starts_on, ends_on, status, created_at
        FROM m_quality_assurance.qa_ami_cycles
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (starts_on, id) < (SELECT starts_on, id FROM m_quality_assurance.qa_ami_cycles WHERE id = $3))
        ORDER BY starts_on DESC, id DESC LIMIT $4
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

pub async fn create_cycle(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCycleRequest>,
) -> Result<Json<ApiResponse<CycleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 160).ok_or_else(|| {
        invalid(
            "name",
            "QA_NAME_INVALID",
            Some("FR-PT-04"),
            "Nama siklus wajib diisi, maksimal 160 karakter.",
            &req.name,
        )
    })?;
    let starts_on = parse_date(&req.starts_on, "starts_on", "QA_DATE_INVALID", None)?;
    let ends_on = parse_date(&req.ends_on, "ends_on", "QA_DATE_INVALID", None)?;
    if ends_on < starts_on {
        return Err(invalid(
            "ends_on",
            "QA_RANGE_INVALID",
            Some("FR-PT-04"),
            "ends_on harus setelah starts_on.",
            &req.ends_on,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_ami_cycles (id, scope_type, scope_id, name, starts_on, ends_on)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, CycleRow>(
        r#"
        SELECT id, name, starts_on, ends_on, status, created_at
        FROM m_quality_assurance.qa_ami_cycles WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_cycle_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<CycleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["PLANNED", "RUNNING", "CLOSED"],
        "status",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_quality_assurance.qa_ami_cycles SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_cycle());
    }
    let row = sqlx::query_as::<_, CycleRow>(
        r#"
        SELECT id, name, starts_on, ends_on, status, created_at
        FROM m_quality_assurance.qa_ami_cycles WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn not_found_cycle() -> AppError {
    AppError::not_found(
        "QA_CYCLE_NOT_FOUND",
        "Siklus AMI tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Deserialize)]
pub struct CreateFindingRequest {
    pub cycle_id: Uuid,
    pub standard_id: Option<Uuid>,
    pub finding_type: String,
    pub description: String,
    pub root_cause: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct FindingRow {
    pub id: Uuid,
    pub cycle_id: Uuid,
    pub standard_id: Option<Uuid>,
    pub finding_type: String,
    pub description: String,
    pub root_cause: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const FINDING_COLUMNS: &str =
    "id, cycle_id, standard_id, finding_type, description, root_cause, status, created_at";

#[derive(Debug, Deserialize)]
pub struct CycleQuery {
    pub cycle_id: Option<Uuid>,
}

pub async fn list_findings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<CycleQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<FindingRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {FINDING_COLUMNS} FROM m_quality_assurance.qa_ami_findings
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR cycle_id = $3)
         AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_quality_assurance.qa_ami_findings WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, FindingRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.cycle_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_finding(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateFindingRequest>,
) -> Result<Json<ApiResponse<FindingRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let finding_type = allowed(
        &req.finding_type,
        &["KTS", "OB"],
        "finding_type",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let description = clean_text(&req.description, 4000).ok_or_else(|| {
        invalid(
            "description",
            "QA_DESCRIPTION_INVALID",
            Some("FR-PT-04"),
            "Deskripsi temuan wajib diisi.",
            &req.description,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_quality_assurance.qa_ami_cycles",
        req.cycle_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_cycle());
    }
    if let Some(standard_id) = req.standard_id
        && !in_scope(
            &state.pool,
            "m_quality_assurance.qa_spmi_standards",
            standard_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "QA_STANDARD_NOT_FOUND",
            "Dokumen SPMI tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_ami_findings
            (id, scope_type, scope_id, cycle_id, standard_id, finding_type, description, root_cause)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.cycle_id)
    .bind(req.standard_id)
    .bind(finding_type)
    .bind(&description)
    .bind(optional_text(req.root_cause.as_deref()))
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {FINDING_COLUMNS} FROM m_quality_assurance.qa_ami_findings WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, FindingRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_finding_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<FindingRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["OPEN", "IN_PROGRESS", "CLOSED"],
        "status",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_quality_assurance.qa_ami_findings SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_finding());
    }
    let sql = format!(
        "SELECT {FINDING_COLUMNS} FROM m_quality_assurance.qa_ami_findings WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, FindingRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn not_found_finding() -> AppError {
    AppError::not_found(
        "QA_FINDING_NOT_FOUND",
        "Temuan AMI tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Deserialize)]
pub struct CreatePtkRequest {
    pub action: String,
    pub evidence_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PtkRow {
    pub id: Uuid,
    pub finding_id: Uuid,
    pub action: String,
    pub evidence_key: Option<String>,
    pub verified_at: Option<DateTime<Utc>>,
    pub verified_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

const PTK_COLUMNS: &str =
    "id, finding_id, action, evidence_key, verified_at, verified_by, created_at";

pub async fn list_ptk(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(finding_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PtkRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {PTK_COLUMNS} FROM m_quality_assurance.qa_ptk_actions
         WHERE finding_id = $1 AND scope_type = $2 AND scope_id = $3
         AND ($4::uuid IS NULL OR (created_at, id) > (SELECT created_at, id FROM m_quality_assurance.qa_ptk_actions WHERE id = $4))
        ORDER BY created_at, id LIMIT $5"
    );
    let rows = sqlx::query_as::<_, PtkRow>(&sql)
        .bind(finding_id)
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

pub async fn create_ptk(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(finding_id): Path<Uuid>,
    Json(req): Json<CreatePtkRequest>,
) -> Result<Json<ApiResponse<PtkRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let action = clean_text(&req.action, 4000).ok_or_else(|| {
        invalid(
            "action",
            "QA_ACTION_INVALID",
            Some("FR-PT-04"),
            "Tindakan koreksi wajib diisi.",
            &req.action,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_quality_assurance.qa_ami_findings",
        finding_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_finding());
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_ptk_actions (id, scope_type, scope_id, finding_id, action, evidence_key)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(finding_id)
    .bind(&action)
    .bind(optional_text(req.evidence_key.as_deref()))
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {PTK_COLUMNS} FROM m_quality_assurance.qa_ptk_actions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PtkRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct VerifyPtkRequest {
    pub verified_by: String,
}

pub async fn verify_ptk(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<VerifyPtkRequest>,
) -> Result<Json<ApiResponse<PtkRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let verified_by = clean_text(&req.verified_by, 160).ok_or_else(|| {
        invalid(
            "verified_by",
            "QA_VERIFIER_INVALID",
            Some("FR-PT-04"),
            "Nama auditor wajib diisi.",
            &req.verified_by,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_quality_assurance.qa_ptk_actions
         SET verified_at = NOW(), verified_by = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND verified_at IS NULL",
    )
    .bind(&verified_by)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "QA_PTK_NOT_PENDING",
            Some("FR-PT-04"),
            "Tindakan tidak ditemukan atau sudah diverifikasi.",
        ));
    }
    let sql = format!(
        "SELECT {PTK_COLUMNS} FROM m_quality_assurance.qa_ptk_actions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PtkRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateRtmRequest {
    pub cycle_id: Option<Uuid>,
    pub held_on: String,
    pub minutes: String,
    pub attendees: Option<Vec<String>>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RtmRow {
    pub id: Uuid,
    pub cycle_id: Option<Uuid>,
    pub held_on: NaiveDate,
    pub minutes: String,
    pub attendees: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn list_rtm(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<RtmRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, RtmRow>(
        r#"
        SELECT id, cycle_id, held_on, minutes, attendees, created_at
        FROM m_quality_assurance.qa_rtm_minutes
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (held_on, id) < (SELECT held_on, id FROM m_quality_assurance.qa_rtm_minutes WHERE id = $3))
        ORDER BY held_on DESC, id DESC LIMIT $4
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

pub async fn create_rtm(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRtmRequest>,
) -> Result<Json<ApiResponse<RtmRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let minutes = clean_text(&req.minutes, 100_000).ok_or_else(|| {
        invalid(
            "minutes",
            "QA_MINUTES_INVALID",
            Some("FR-PT-04"),
            "Notulen wajib diisi.",
            &req.minutes,
        )
    })?;
    let held_on = parse_date(&req.held_on, "held_on", "QA_DATE_INVALID", None)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(cycle_id) = req.cycle_id
        && !in_scope(
            &state.pool,
            "m_quality_assurance.qa_ami_cycles",
            cycle_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(not_found_cycle());
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_rtm_minutes (id, scope_type, scope_id, cycle_id, held_on, minutes, attendees)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.cycle_id)
    .bind(held_on)
    .bind(&minutes)
    .bind(json!(req.attendees.unwrap_or_default()))
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, RtmRow>(
        r#"
        SELECT id, cycle_id, held_on, minutes, attendees, created_at
        FROM m_quality_assurance.qa_rtm_minutes WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateAccreditationRequest {
    pub instrument: String,
    pub score: Option<f64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AccreditationRow {
    pub id: Uuid,
    pub instrument: String,
    pub status: String,
    pub ledger: Value,
    pub score: Option<f64>,
    pub created_at: DateTime<Utc>,
}

const ACCREDITATION_COLUMNS: &str =
    "id, instrument, status, ledger, score::float8 AS score, created_at";

pub async fn list_accreditations(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AccreditationRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ACCREDITATION_COLUMNS} FROM m_quality_assurance.qa_spme_accreditations
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_quality_assurance.qa_spme_accreditations WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, AccreditationRow>(&sql)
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

pub async fn create_accreditation(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateAccreditationRequest>,
) -> Result<Json<ApiResponse<AccreditationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let instrument = allowed(
        &req.instrument,
        &["BAN_PT", "LAMDIK", "LAMEMBA", "LAM_INFOKOM"],
        "instrument",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_quality_assurance.qa_spme_accreditations (id, scope_type, scope_id, instrument, score)
        VALUES ($1, $2, $3, $4, $5::float8::numeric)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(instrument)
    .bind(req.score)
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {ACCREDITATION_COLUMNS} FROM m_quality_assurance.qa_spme_accreditations WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, AccreditationRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_accreditation_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<AccreditationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "SUBMITTED", "ASSESSED"],
        "status",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_quality_assurance.qa_spme_accreditations SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_accreditation());
    }
    let sql = format!(
        "SELECT {ACCREDITATION_COLUMNS} FROM m_quality_assurance.qa_spme_accreditations WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, AccreditationRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn not_found_accreditation() -> AppError {
    AppError::not_found(
        "QA_ACCREDITATION_NOT_FOUND",
        "Akreditasi tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Serialize, FromRow)]
pub struct LkpsRow {
    pub id: Uuid,
    pub accreditation_id: Uuid,
    pub table_code: String,
    pub payload: Value,
    pub source_modules: Value,
    pub score_simulation: Option<f64>,
    pub generated_at: DateTime<Utc>,
}

const LKPS_COLUMNS: &str = "id, accreditation_id, table_code, payload, source_modules, score_simulation::float8 AS score_simulation, generated_at";

/// LKPS auto-population: row counts per source module, one query per selected table.
pub async fn generate_lkps(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, table_code)): Path<(Uuid, String)>,
) -> Result<Json<ApiResponse<LkpsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let code = allowed(
        &table_code,
        &[
            "STUDENTS",
            "EMPLOYEES",
            "GRANTS",
            "THESES",
            "PUBLICATIONS",
            "COURSES",
        ],
        "table_code",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (table, source) = match code {
        "STUDENTS" => ("m_students.mod_students", "students"),
        "EMPLOYEES" => ("m_employees.mod_employees", "employees"),
        "GRANTS" => ("m_lppm_activities.lppm_grants", "lppm_activities"),
        "THESES" => ("m_academic.pt_theses", "academic"),
        "PUBLICATIONS" => ("m_lppm_activities.lppm_outputs_hki", "lppm_activities"),
        _ => ("m_elearning.lms_courses", "elearning"),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_quality_assurance.qa_spme_accreditations",
        id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_accreditation());
    }
    // table/source names are internal constants, never user input.
    let count: i64 = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM {table} WHERE scope_type = $1 AND scope_id = $2"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    let payload = json!({ "count": count });
    let sources = json!([source]);
    let row = sqlx::query_as::<_, LkpsRow>(&format!(
        r#"
        INSERT INTO m_quality_assurance.qa_lkps_snapshots
            (id, scope_type, scope_id, accreditation_id, table_code, payload, source_modules)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (accreditation_id, table_code) DO UPDATE
        SET payload = EXCLUDED.payload,
            source_modules = EXCLUDED.source_modules,
            generated_at = NOW()
        RETURNING {LKPS_COLUMNS}
        "#
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(code)
    .bind(&payload)
    .bind(&sources)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateGrantRequest {
    pub title: String,
    pub scheme: String,
    pub leader_employee_id: Uuid,
    pub members: Option<String>,
    pub budget: Option<f64>,
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub contract_file_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct GrantRow {
    pub id: Uuid,
    pub title: String,
    pub scheme: String,
    pub leader_employee_id: Uuid,
    pub members: Option<String>,
    pub budget: f64,
    pub status: String,
    pub review_note: Option<String>,
    pub starts_on: Option<NaiveDate>,
    pub ends_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub contract_file_key: Option<String>,
}

const GRANT_COLUMNS: &str = "id, title, scheme, leader_employee_id, members, budget::float8 AS budget, status, review_note, starts_on, ends_on, created_at, contract_file_key";

pub async fn list_grants(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GrantRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {GRANT_COLUMNS} FROM m_lppm_activities.lppm_grants
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_lppm_activities.lppm_grants WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, GrantRow>(&sql)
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

pub async fn create_grant(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateGrantRequest>,
) -> Result<Json<ApiResponse<GrantRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "LPPM_TITLE_INVALID",
            Some("FR-PT-04"),
            "Judul usulan wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let scheme = allowed(
        &req.scheme,
        &["PENELITIAN", "PKM"],
        "scheme",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let budget = req.budget.unwrap_or(0.0);
    if !budget.is_finite() || budget < 0.0 {
        return Err(invalid(
            "budget",
            "LPPM_BUDGET_INVALID",
            Some("FR-PT-04"),
            "Budget tidak boleh negatif.",
            &budget.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_employees.mod_employees",
        req.leader_employee_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LPPM_LEADER_NOT_FOUND",
            "Ketua pelaksana tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let starts_on = match req.starts_on.as_deref() {
        Some(value) => Some(parse_date(value, "starts_on", "QA_DATE_INVALID", None)?),
        None => None,
    };
    let ends_on = match req.ends_on.as_deref() {
        Some(value) => Some(parse_date(value, "ends_on", "QA_DATE_INVALID", None)?),
        None => None,
    };
    if let (Some(start), Some(end)) = (starts_on, ends_on)
        && end < start
    {
        return Err(invalid(
            "ends_on",
            "LPPM_RANGE_INVALID",
            Some("FR-PT-04"),
            "ends_on harus setelah starts_on.",
            &req.ends_on.unwrap_or_default(),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_lppm_activities.lppm_grants
            (id, scope_type, scope_id, title, scheme, leader_employee_id, members,
             budget, starts_on, ends_on, contract_file_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(scheme)
    .bind(req.leader_employee_id)
    .bind(optional_text(req.members.as_deref()))
    .bind(budget.to_string())
    .bind(starts_on)
    .bind(ends_on)
    .bind(edutren_core::input::optional_text(
        req.contract_file_key.as_deref(),
        "contract_file_key",
        300,
    )?)
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {GRANT_COLUMNS} FROM m_lppm_activities.lppm_grants WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, GrantRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct GrantStatusRequest {
    pub status: String,
    pub review_note: Option<String>,
}

pub async fn set_grant_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<GrantStatusRequest>,
) -> Result<Json<ApiResponse<GrantRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &[
            "PROPOSED",
            "REVIEWED",
            "APPROVED",
            "CONTRACTED",
            "MONEV",
            "CLOSED",
            "REJECTED",
        ],
        "status",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_lppm_activities.lppm_grants
         SET status = $1, review_note = COALESCE($2, review_note)
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(status)
    .bind(optional_text(req.review_note.as_deref()))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_grant());
    }
    let sql = format!(
        "SELECT {GRANT_COLUMNS} FROM m_lppm_activities.lppm_grants WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, GrantRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn not_found_grant() -> AppError {
    AppError::not_found(
        "LPPM_GRANT_NOT_FOUND",
        "Hibah tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Deserialize)]
pub struct CreateOutputRequest {
    pub grant_id: Option<Uuid>,
    pub output_type: String,
    pub title: String,
    pub identifier: Option<String>,
    pub published_on: Option<String>,
    pub evidence_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OutputRow {
    pub id: Uuid,
    pub grant_id: Option<Uuid>,
    pub output_type: String,
    pub title: String,
    pub identifier: Option<String>,
    pub published_on: Option<NaiveDate>,
    pub evidence_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_outputs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<OutputRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, OutputRow>(
        r#"
        SELECT id, grant_id, output_type, title, identifier, published_on, evidence_key, created_at
        FROM m_lppm_activities.lppm_outputs_hki
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_lppm_activities.lppm_outputs_hki WHERE id = $3))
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

pub async fn create_output(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateOutputRequest>,
) -> Result<Json<ApiResponse<OutputRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let output_type = allowed(
        &req.output_type,
        &["PUBLIKASI", "BUKU", "PATEN", "HKI"],
        "output_type",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "LPPM_TITLE_INVALID",
            Some("FR-PT-04"),
            "Judul luaran wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(grant_id) = req.grant_id
        && !in_scope(
            &state.pool,
            "m_lppm_activities.lppm_grants",
            grant_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(not_found_grant());
    }
    let published_on = match req.published_on.as_deref() {
        Some(value) => Some(parse_date(value, "published_on", "QA_DATE_INVALID", None)?),
        None => None,
    };
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_lppm_activities.lppm_outputs_hki
            (id, scope_type, scope_id, grant_id, output_type, title, identifier, published_on, evidence_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.grant_id)
    .bind(output_type)
    .bind(&title)
    .bind(optional_text(req.identifier.as_deref()))
    .bind(published_on)
    .bind(optional_text(req.evidence_key.as_deref()))
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, OutputRow>(
        r#"
        SELECT id, grant_id, output_type, title, identifier, published_on, evidence_key, created_at
        FROM m_lppm_activities.lppm_outputs_hki WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct UpsertBkdRequest {
    pub employee_id: Uuid,
    pub period_label: String,
    pub pendidikan_sks: Option<f64>,
    pub penelitian_sks: Option<f64>,
    pub pengabdian_sks: Option<f64>,
    pub penunjang_sks: Option<f64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BkdRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub period_label: String,
    pub pendidikan_sks: f64,
    pub penelitian_sks: f64,
    pub pengabdian_sks: f64,
    pub penunjang_sks: f64,
    pub sister_payload: Value,
    pub created_at: DateTime<Utc>,
}

const BKD_COLUMNS: &str = "id, employee_id, period_label, pendidikan_sks::float8 AS pendidikan_sks, penelitian_sks::float8 AS penelitian_sks, pengabdian_sks::float8 AS pengabdian_sks, penunjang_sks::float8 AS penunjang_sks, sister_payload, created_at";

fn valid_sks(value: f64, field: &'static str) -> Result<String, AppError> {
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(invalid(
            field,
            "LPPM_SKS_INVALID",
            Some("FR-PT-04"),
            "SKS harus 0-100.",
            &value.to_string(),
        ));
    }
    Ok(value.to_string())
}

pub async fn list_bkd(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BkdRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // Mixed order (period_label DESC, employee_id ASC): the cursor is compared part by part.
    let sql = format!(
        "SELECT {BKD_COLUMNS} FROM m_lppm_activities.lppm_bkd_summaries
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR period_label < (
                  SELECT period_label FROM m_lppm_activities.lppm_bkd_summaries WHERE id = $3)
                OR (period_label = (
                      SELECT period_label FROM m_lppm_activities.lppm_bkd_summaries WHERE id = $3)
                    AND (employee_id, id) > (
                      SELECT employee_id, id FROM m_lppm_activities.lppm_bkd_summaries WHERE id = $3)))
         ORDER BY period_label DESC, employee_id, id LIMIT $4"
    );
    let rows = sqlx::query_as::<_, BkdRow>(&sql)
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

pub async fn upsert_bkd(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertBkdRequest>,
) -> Result<Json<ApiResponse<BkdRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let period_label = clean_text(&req.period_label, 40).ok_or_else(|| {
        invalid(
            "period_label",
            "LPPM_PERIOD_INVALID",
            Some("FR-PT-04"),
            "Periode BKD wajib diisi, maksimal 40 karakter.",
            &req.period_label,
        )
    })?;
    let pendidikan = valid_sks(req.pendidikan_sks.unwrap_or(0.0), "pendidikan_sks")?;
    let penelitian = valid_sks(req.penelitian_sks.unwrap_or(0.0), "penelitian_sks")?;
    let pengabdian = valid_sks(req.pengabdian_sks.unwrap_or(0.0), "pengabdian_sks")?;
    let penunjang = valid_sks(req.penunjang_sks.unwrap_or(0.0), "penunjang_sks")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_employees.mod_employees",
        req.employee_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LPPM_EMPLOYEE_NOT_FOUND",
            "Dosen tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sister = json!({
        "employee_id": req.employee_id,
        "period_label": period_label.clone(),
        "pendidikan_sks": req.pendidikan_sks.unwrap_or(0.0),
        "penelitian_sks": req.penelitian_sks.unwrap_or(0.0),
        "pengabdian_sks": req.pengabdian_sks.unwrap_or(0.0),
        "penunjang_sks": req.penunjang_sks.unwrap_or(0.0),
    });
    let row = sqlx::query_as::<_, BkdRow>(&format!(
        r#"
        INSERT INTO m_lppm_activities.lppm_bkd_summaries
            (id, scope_type, scope_id, employee_id, period_label,
             pendidikan_sks, penelitian_sks, pengabdian_sks, penunjang_sks, sister_payload)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7::numeric, $8::numeric, $9::numeric, $10)
        ON CONFLICT (scope_id, employee_id, period_label) DO UPDATE
        SET pendidikan_sks = EXCLUDED.pendidikan_sks,
            penelitian_sks = EXCLUDED.penelitian_sks,
            pengabdian_sks = EXCLUDED.pengabdian_sks,
            penunjang_sks = EXCLUDED.penunjang_sks,
            sister_payload = EXCLUDED.sister_payload
        RETURNING {BKD_COLUMNS}
        "#
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(&period_label)
    .bind(pendidikan)
    .bind(penelitian)
    .bind(pengabdian)
    .bind(penunjang)
    .bind(sister)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateActivityRequest {
    pub title: String,
    pub activity_date: String,
    pub budget: Option<f64>,
    pub photo_key: Option<String>,
    pub evidence_standard_id: Option<Uuid>,
    pub report_file_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ActivityRow {
    pub id: Uuid,
    pub title: String,
    pub activity_date: NaiveDate,
    pub budget: f64,
    pub status: String,
    pub report_file_key: Option<String>,
    pub photo_key: Option<String>,
    pub evidence_standard_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

const ACTIVITY_COLUMNS: &str = "id, title, activity_date, budget::float8 AS budget, status, report_file_key, photo_key, evidence_standard_id, created_at";

pub async fn list_activities(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ActivityRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ACTIVITY_COLUMNS} FROM m_lppm_activities.lppm_campus_activities
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (activity_date, id) < (SELECT activity_date, id FROM m_lppm_activities.lppm_campus_activities WHERE id = $3))
        ORDER BY activity_date DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, ActivityRow>(&sql)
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

pub async fn create_activity(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateActivityRequest>,
) -> Result<Json<ApiResponse<ActivityRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "LPPM_TITLE_INVALID",
            Some("FR-PT-04"),
            "Judul kegiatan wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let activity_date = parse_date(&req.activity_date, "activity_date", "QA_DATE_INVALID", None)?;
    let budget = req.budget.unwrap_or(0.0);
    if !budget.is_finite() || budget < 0.0 {
        return Err(invalid(
            "budget",
            "LPPM_BUDGET_INVALID",
            Some("FR-PT-04"),
            "Budget tidak boleh negatif.",
            &budget.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(standard_id) = req.evidence_standard_id
        && !in_scope(
            &state.pool,
            "m_quality_assurance.qa_spmi_standards",
            standard_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "QA_STANDARD_NOT_FOUND",
            "Dokumen SPMI tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_lppm_activities.lppm_campus_activities
            (id, scope_type, scope_id, title, activity_date, budget, photo_key, evidence_standard_id, report_file_key)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(activity_date)
    .bind(budget.to_string())
    .bind(optional_text(req.photo_key.as_deref()))
    .bind(req.evidence_standard_id)
    .bind(edutren_core::input::optional_text(req.report_file_key.as_deref(), "report_file_key", 300)?)
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {ACTIVITY_COLUMNS} FROM m_lppm_activities.lppm_campus_activities WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ActivityRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_activity_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<ActivityRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["PROPOSED", "APPROVED", "DONE"],
        "status",
        "QA_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_lppm_activities.lppm_campus_activities SET status = $1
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
            "LPPM_ACTIVITY_NOT_FOUND",
            "Kegiatan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {ACTIVITY_COLUMNS} FROM m_lppm_activities.lppm_campus_activities WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ActivityRow>(&sql)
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
    fn bounds_bkd_sks() {
        assert!(valid_sks(0.0, "pendidikan_sks").is_ok());
        assert!(valid_sks(100.0, "pendidikan_sks").is_ok());
        assert!(valid_sks(-1.0, "pendidikan_sks").is_err());
        assert!(valid_sks(101.0, "pendidikan_sks").is_err());
        assert!(valid_sks(f64::NAN, "pendidikan_sks").is_err());
    }

    #[test]
    fn normalizes_finding_types() {
        assert_eq!(
            allowed(
                "kts",
                &["KTS", "OB"],
                "finding_type",
                "QA_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "KTS"
        );
        assert!(
            allowed(
                "MAYOR",
                &["KTS", "OB"],
                "finding_type",
                "QA_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }
}

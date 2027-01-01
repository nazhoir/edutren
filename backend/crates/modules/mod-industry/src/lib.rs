use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, refs::ensure_in_use, state::AppState};
use edutren_shared::http_helpers::{clean_text, in_scope, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/partners", get(list_partners).post(create_partner))
        .route("/placements", get(list_placements).post(create_placement))
        .route(
            "/placements/{id}/journals",
            get(list_journals).post(create_journal),
        )
        .route("/journals/{id}/validate", post(validate_journal))
        .route("/bkk-jobs", get(list_jobs).post(create_job))
}

/// Student portal route: own internship (PKL) placement (identity from the token).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/placements", get(portal_placements))
}

pub async fn portal_placements(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        r#"
        SELECT to_jsonb(p) || jsonb_build_object('partner_name', d.name) AS row
        FROM m_industry.ind_pkl_placements p
        LEFT JOIN m_industry.ind_partners_dudi d ON d.id = p.partner_id
        WHERE p.scope_type = $1 AND p.scope_id = $2
          AND (p.person_id = $3 OR p.person_id IN (
              SELECT student_person_id FROM core_guardianships
              WHERE guardian_person_id = $3))
        ORDER BY p.starts_on DESC LIMIT 50
        "#,
    )
    .await
}

fn to_f64(value: Option<f64>, field: &'static str) -> Result<Option<String>, AppError> {
    match value {
        None => Ok(None),
        Some(v) if !v.is_finite() || !(-180.0..=180.0).contains(&v) => Err(invalid(
            field,
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Nilai harus angka derajat yang valid.",
            &v.to_string(),
        )),
        Some(v) => Ok(Some(v.to_string())),
    }
}

#[derive(Debug, Deserialize)]
pub struct CreatePartnerRequest {
    pub name: String,
    pub sector: Option<String>,
    pub mou_number: Option<String>,
    pub mou_signed_on: Option<String>,
    pub mou_document_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PartnerRow {
    pub id: Uuid,
    pub name: String,
    pub sector: Option<String>,
    pub mou_number: Option<String>,
    pub mou_signed_on: Option<NaiveDate>,
    pub mou_document_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_partners(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PartnerRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PartnerRow>(
        r#"
        SELECT id, name, sector, mou_number, mou_signed_on, mou_document_key, created_at
        FROM m_industry.ind_partners_dudi
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_industry.ind_partners_dudi WHERE id = $3))
        ORDER BY name, id LIMIT $4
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

pub async fn create_partner(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePartnerRequest>,
) -> Result<Json<ApiResponse<PartnerRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 120).ok_or_else(|| {
        invalid(
            "name",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Nama mitra wajib diisi, maksimal 120 karakter.",
            &req.name,
        )
    })?;
    let mou_signed_on = match req
        .mou_signed_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(parse_date(value, "mou_signed_on", "IND_INVALID", None)?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_industry.ind_partners_dudi
            (id, scope_type, scope_id, name, sector, mou_number, mou_signed_on, mou_document_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(
        req.sector
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.mou_number
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(mou_signed_on)
    .bind(
        req.mou_document_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "IND_PARTNER_DUPLICATE",
            Some("FR-EDU-11"),
            "Nama mitra DU/DI sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, PartnerRow>(
        r#"
        SELECT id, name, sector, mou_number, mou_signed_on, mou_document_key, created_at
        FROM m_industry.ind_partners_dudi WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreatePlacementRequest {
    pub partner_id: Uuid,
    pub student_id: Uuid,
    pub starts_on: String,
    pub ends_on: String,
    pub mentor_name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PlacementRow {
    pub id: Uuid,
    pub partner_id: Uuid,
    pub student_id: Uuid,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub mentor_name: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_placements(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PlacementRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PlacementRow>(
        r#"
        SELECT id, partner_id, student_id, starts_on, ends_on, mentor_name, status, created_at
        FROM m_industry.ind_pkl_placements
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (starts_on, id) < (SELECT starts_on, id FROM m_industry.ind_pkl_placements WHERE id = $3))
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

pub async fn create_placement(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePlacementRequest>,
) -> Result<Json<ApiResponse<PlacementRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let starts_on = parse_date(&req.starts_on, "starts_on", "IND_INVALID", None)?;
    let ends_on = parse_date(&req.ends_on, "ends_on", "IND_INVALID", None)?;
    if ends_on < starts_on {
        return Err(invalid(
            "ends_on",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "ends_on harus setelah starts_on.",
            &req.ends_on,
        ));
    }
    let mentor_name = clean_text(&req.mentor_name, 120).ok_or_else(|| {
        invalid(
            "mentor_name",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Nama pembimbing wajib diisi, maksimal 120 karakter.",
            &req.mentor_name,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_industry.ind_partners_dudi",
        req.partner_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "IND_PARTNER_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        ));
    }
    // Person identity through the kernel port, not by reading `mod_students`.
    let person_id =
        edutren_core::people::student_person(&state.pool, scope_type, scope_id, req.student_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(
                    "IND_STUDENT_NOT_FOUND",
                    "Siswa tidak ditemukan pada ruang kerja ini.",
                )
            })?;
    edutren_core::people::assert_role(
        &state.pool,
        person_id,
        edutren_core::people::PersonRole::Student,
        scope_type,
        scope_id,
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_industry.ind_pkl_placements
            (id, scope_type, scope_id, partner_id, student_id, person_id, starts_on, ends_on, mentor_name)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (student_id, starts_on) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.partner_id)
    .bind(req.student_id)
    .bind(person_id)
    .bind(starts_on)
    .bind(ends_on)
    .bind(&mentor_name)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "IND_PLACEMENT_DUPLICATE",
            Some("FR-EDU-11"),
            "Siswa sudah punya penempatan PKL pada tanggal mulai itu.",
        ));
    }
    let row = sqlx::query_as::<_, PlacementRow>(
        r#"
        SELECT id, partner_id, student_id, starts_on, ends_on, mentor_name, status, created_at
        FROM m_industry.ind_pkl_placements WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateJournalRequest {
    pub journal_date: String,
    pub activity: String,
    pub photo_key: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JournalRow {
    pub id: Uuid,
    pub placement_id: Uuid,
    pub journal_date: NaiveDate,
    pub activity: String,
    pub photo_key: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub validated_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const JOURNAL_COLUMNS: &str = r#"
    id, placement_id, journal_date, activity, photo_key,
    latitude::float8 AS latitude, longitude::float8 AS longitude, validated_at, created_at
"#;

pub async fn list_journals(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(placement_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<JournalRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {JOURNAL_COLUMNS} FROM m_industry.ind_pkl_daily_journals
         WHERE placement_id = $1 AND scope_type = $2 AND scope_id = $3
         AND ($4::uuid IS NULL OR (journal_date, id) < (SELECT journal_date, id FROM m_industry.ind_pkl_daily_journals WHERE id = $4))
        ORDER BY journal_date DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, JournalRow>(&sql)
        .bind(placement_id)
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

pub async fn create_journal(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(placement_id): Path<Uuid>,
    Json(req): Json<CreateJournalRequest>,
) -> Result<Json<ApiResponse<JournalRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let journal_date = parse_date(&req.journal_date, "journal_date", "IND_INVALID", None)?;
    let activity = clean_text(&req.activity, 4000).ok_or_else(|| {
        invalid(
            "activity",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Aktivitas wajib diisi, maksimal 4000 karakter.",
            &req.activity,
        )
    })?;
    let latitude = to_f64(req.latitude, "latitude")?;
    let longitude = to_f64(req.longitude, "longitude")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_industry.ind_pkl_placements",
        placement_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "IND_PLACEMENT_NOT_FOUND",
            "Penempatan PKL tidak ditemukan pada ruang kerja ini.",
        ));
    }
    ensure_in_use(
        &state.pool,
        "m_industry.ind_pkl_placements",
        "placement_id",
        Some(placement_id),
        &["COMPLETED"],
        "PKL ini sudah selesai, jadi jurnalnya tidak bisa ditambah lagi.",
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_industry.ind_pkl_daily_journals
            (id, scope_type, scope_id, placement_id, journal_date, activity,
             photo_key, latitude, longitude, validation_token)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric, $9::numeric, $10)
        ON CONFLICT (placement_id, journal_date) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(placement_id)
    .bind(journal_date)
    .bind(&activity)
    .bind(
        req.photo_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(&latitude)
    .bind(&longitude)
    .bind(Uuid::now_v7().simple().to_string()[..8].to_ascii_uppercase())
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "IND_JOURNAL_DUPLICATE",
            Some("FR-EDU-11"),
            "Jurnal untuk tanggal itu sudah ada.",
        ));
    }
    let sql = format!(
        "SELECT {JOURNAL_COLUMNS} FROM m_industry.ind_pkl_daily_journals WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, JournalRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ValidateJournalRequest {
    pub validation_token: String,
}

pub async fn validate_journal(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ValidateJournalRequest>,
) -> Result<Json<ApiResponse<JournalRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let token = clean_text(&req.validation_token, 16).ok_or_else(|| {
        invalid(
            "validation_token",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Token validasi wajib diisi.",
            &req.validation_token,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        r#"
        UPDATE m_industry.ind_pkl_daily_journals
        SET validated_at = NOW()
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
          AND validation_token = $4 AND validated_at IS NULL
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&token)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "IND_JOURNAL_VALIDATION_REJECTED",
            Some("FR-EDU-11"),
            "Token salah, jurnal tidak ditemukan, atau sudah divalidasi.",
        ));
    }
    let sql = format!(
        "SELECT {JOURNAL_COLUMNS} FROM m_industry.ind_pkl_daily_journals WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, JournalRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateJobRequest {
    pub title: String,
    pub company: String,
    pub description: Option<String>,
    pub closes_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub title: String,
    pub company: String,
    pub description: Option<String>,
    pub closes_on: Option<NaiveDate>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_jobs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<JobRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, JobRow>(
        r#"
        SELECT id, title, company, description, closes_on, status, created_at
        FROM m_industry.ind_bkk_jobs
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_industry.ind_bkk_jobs WHERE id = $3))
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

pub async fn create_job(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateJobRequest>,
) -> Result<Json<ApiResponse<JobRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Judul lowongan wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let company = clean_text(&req.company, 120).ok_or_else(|| {
        invalid(
            "company",
            "IND_INVALID",
            Some("FR-EDU-11"),
            "Nama perusahaan wajib diisi, maksimal 120 karakter.",
            &req.company,
        )
    })?;
    let closes_on = match req
        .closes_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(parse_date(value, "closes_on", "IND_INVALID", None)?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_industry.ind_bkk_jobs
            (id, scope_type, scope_id, title, company, description, closes_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(&company)
    .bind(
        req.description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(closes_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, JobRow>(
        r#"
        SELECT id, title, company, description, closes_on, status, created_at
        FROM m_industry.ind_bkk_jobs WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
    fn bounds_coordinates() {
        assert!(to_f64(Some(90.0), "latitude").unwrap().is_some());
        assert!(to_f64(Some(181.0), "latitude").is_err());
        assert!(to_f64(Some(f64::NAN), "latitude").is_err());
        assert_eq!(to_f64(None, "latitude").unwrap(), None);
    }

    #[test]
    fn parses_iso_dates() {
        assert!(parse_date("2026-09-01", "starts_on", "IND_INVALID", None).is_ok());
        assert!(parse_date("01-09-2026", "starts_on", "IND_INVALID", None).is_err());
    }
}

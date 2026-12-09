use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dormitories", get(list_dormitories).post(create_dormitory))
        .route("/placements", get(list_placements).post(create_placement))
        .route("/placements/{id}/checkout", post(checkout))
        .route("/tahfidz", get(list_tahfidz).post(create_tahfidz))
        .route("/leave-permits", get(list_permits).post(create_permit))
        .route("/leave-permits/{id}/status", post(set_permit_status))
        .route("/health-visits", get(list_health).post(create_health))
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
        Some("FR-EDU-13"),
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
        .ok_or_else(|| {
            invalid(
                field,
                "BOARDING_VALUE_INVALID",
                "Nilai tidak dikenal.",
                value,
            )
        })
}

fn parse_date(value: &str, field: &'static str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        invalid(
            field,
            "BOARDING_DATE_INVALID",
            "Tanggal harus berformat YYYY-MM-DD.",
            value,
        )
    })
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "BOARDING_TIMESTAMP_INVALID",
                "Waktu harus RFC 3339, mis. 2026-07-10T08:00:00+07:00.",
                value,
            )
        })
}

fn valid_ayah_range(from: i16, to: i16) -> bool {
    from > 0 && to >= from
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
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if in_scope(state, "mod_students", student_id, scope_type, scope_id).await? {
        return Ok(());
    }
    Err(AppError::not_found(
        "BOARDING_STUDENT_NOT_FOUND",
        "Santri tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreateDormitoryRequest {
    pub name: String,
    pub gender: String,
    pub capacity: i16,
}

#[derive(Debug, Serialize, FromRow)]
pub struct DormitoryRow {
    pub id: Uuid,
    pub name: String,
    pub gender: String,
    pub capacity: i16,
    pub created_at: DateTime<Utc>,
}

pub async fn list_dormitories(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<DormitoryRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, DormitoryRow>(
        r#"
        SELECT id, name, gender, capacity, created_at
        FROM edu_dormitories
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

pub async fn create_dormitory(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateDormitoryRequest>,
) -> Result<Json<ApiResponse<DormitoryRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "BOARDING_NAME_INVALID",
            "Nama asrama wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let gender = allowed(&req.gender, &["PUTRA", "PUTRI"], "gender")?;
    if !(1..=500).contains(&req.capacity) {
        return Err(invalid(
            "capacity",
            "BOARDING_CAPACITY_INVALID",
            "capacity harus 1-500.",
            &req.capacity.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_dormitories (id, scope_type, scope_id, name, gender, capacity)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(gender)
    .bind(req.capacity)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BOARDING_DORM_DUPLICATE",
            Some("FR-EDU-13"),
            "Nama asrama sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, DormitoryRow>(
        "SELECT id, name, gender, capacity, created_at FROM edu_dormitories WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreatePlacementRequest {
    pub dormitory_id: Uuid,
    pub student_id: Uuid,
    pub room: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PlacementRow {
    pub id: Uuid,
    pub dormitory_id: Uuid,
    pub student_id: Uuid,
    pub room: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

const PLACEMENT_COLUMNS: &str =
    "id, dormitory_id, student_id, room, starts_on, ends_on, created_at";

pub async fn list_placements(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PlacementRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {PLACEMENT_COLUMNS} FROM edu_dorm_placements
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY created_at DESC LIMIT 500"
    );
    let rows = sqlx::query_as::<_, PlacementRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_placement(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePlacementRequest>,
) -> Result<Json<ApiResponse<PlacementRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let dorm: Option<(i16, String)> = sqlx::query_as(
        "SELECT capacity, gender FROM edu_dormitories
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(req.dormitory_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((capacity, _gender)) = dorm else {
        return Err(AppError::not_found(
            "BOARDING_DORM_NOT_FOUND",
            "Asrama tidak ditemukan pada ruang kerja ini.",
        ));
    };
    let student: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_students WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if student.is_none() {
        return Err(AppError::not_found(
            "BOARDING_STUDENT_NOT_FOUND",
            "Santri tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let occupied: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM edu_dorm_placements
         WHERE dormitory_id = $1 AND ends_on IS NULL",
    )
    .bind(req.dormitory_id)
    .fetch_one(&mut *tx)
    .await?;
    if occupied >= i64::from(capacity) {
        return Err(AppError::conflict(
            "BOARDING_DORM_FULL",
            Some("FR-EDU-13"),
            "Kapasitas asrama sudah penuh.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_dorm_placements
            (id, scope_type, scope_id, dormitory_id, student_id, room)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (student_id) WHERE ends_on IS NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.dormitory_id)
    .bind(req.student_id)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BOARDING_STUDENT_PLACED",
            Some("FR-EDU-13"),
            "Santri masih menempati kamar aktif; akhiri penempatan lama lebih dulu.",
        ));
    }
    let sql = format!("SELECT {PLACEMENT_COLUMNS} FROM edu_dorm_placements WHERE id = $1");
    let row = sqlx::query_as::<_, PlacementRow>(&sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn checkout(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PlacementRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE edu_dorm_placements SET ends_on = CURRENT_DATE
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND ends_on IS NULL",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BOARDING_PLACEMENT_NOT_ACTIVE",
            Some("FR-EDU-13"),
            "Penempatan tidak ditemukan atau sudah berakhir.",
        ));
    }
    let sql = format!("SELECT {PLACEMENT_COLUMNS} FROM edu_dorm_placements WHERE id = $1");
    let row = sqlx::query_as::<_, PlacementRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateTahfidzRequest {
    pub student_id: Uuid,
    pub surah: String,
    pub ayah_from: i16,
    pub ayah_to: i16,
    pub grade: String,
    pub note: Option<String>,
    pub recorded_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TahfidzRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub surah: String,
    pub ayah_from: i16,
    pub ayah_to: i16,
    pub grade: String,
    pub note: Option<String>,
    pub recorded_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_tahfidz(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<TahfidzRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, TahfidzRow>(
        r#"
        SELECT id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on, created_at
        FROM edu_tahfidz_logs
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

pub async fn create_tahfidz(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTahfidzRequest>,
) -> Result<Json<ApiResponse<TahfidzRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let surah = clean_text(&req.surah, 60).ok_or_else(|| {
        invalid(
            "surah",
            "BOARDING_SURAH_INVALID",
            "Surah wajib diisi, maksimal 60 karakter.",
            &req.surah,
        )
    })?;
    if !valid_ayah_range(req.ayah_from, req.ayah_to) {
        return Err(invalid(
            "ayah_range",
            "BOARDING_AYAH_INVALID",
            "Rentang ayat tidak valid.",
            &format!("{}-{}", req.ayah_from, req.ayah_to),
        ));
    }
    let grade = allowed(&req.grade, &["A", "B", "C", "D"], "grade")?;
    let recorded_on = match req
        .recorded_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => parse_date(value, "recorded_on")?,
        None => Utc::now().date_naive(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO edu_tahfidz_logs
            (id, scope_type, scope_id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&surah)
    .bind(req.ayah_from)
    .bind(req.ayah_to)
    .bind(grade)
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(recorded_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, TahfidzRow>(
        r#"
        SELECT id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on, created_at
        FROM edu_tahfidz_logs WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreatePermitRequest {
    pub student_id: Uuid,
    pub purpose: String,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PermitRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub purpose: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub qr_token: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const PERMIT_COLUMNS: &str =
    "id, student_id, purpose, starts_at, ends_at, qr_token, status, created_at";

pub async fn list_permits(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PermitRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {PERMIT_COLUMNS} FROM edu_leave_permits
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY starts_at DESC LIMIT 300"
    );
    let rows = sqlx::query_as::<_, PermitRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_permit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePermitRequest>,
) -> Result<Json<ApiResponse<PermitRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let purpose = clean_text(&req.purpose, 200).ok_or_else(|| {
        invalid(
            "purpose",
            "BOARDING_PURPOSE_INVALID",
            "Keperluan izin wajib diisi, maksimal 200 karakter.",
            &req.purpose,
        )
    })?;
    let starts_at = parse_ts(&req.starts_at, "starts_at")?;
    let ends_at = parse_ts(&req.ends_at, "ends_at")?;
    if ends_at <= starts_at {
        return Err(invalid(
            "ends_at",
            "BOARDING_RANGE_INVALID",
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO edu_leave_permits
            (id, scope_type, scope_id, student_id, purpose, starts_at, ends_at, qr_token)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&purpose)
    .bind(starts_at)
    .bind(ends_at)
    .bind(Uuid::now_v7().simple().to_string())
    .execute(&state.pool)
    .await?;
    let sql = format!("SELECT {PERMIT_COLUMNS} FROM edu_leave_permits WHERE id = $1");
    let row = sqlx::query_as::<_, PermitRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct PermitStatusRequest {
    pub status: String,
}

pub async fn set_permit_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PermitStatusRequest>,
) -> Result<Json<ApiResponse<PermitRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["REQUESTED", "APPROVED", "REJECTED", "RETURNED"],
        "status",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE edu_leave_permits SET status = $1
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
            "BOARDING_PERMIT_NOT_FOUND",
            "Izin tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!("SELECT {PERMIT_COLUMNS} FROM edu_leave_permits WHERE id = $1");
    let row = sqlx::query_as::<_, PermitRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateHealthVisitRequest {
    pub student_id: Uuid,
    pub complaint: String,
    pub treatment: Option<String>,
    #[serde(default)]
    pub referred: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HealthRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub complaint: String,
    pub treatment: Option<String>,
    pub referred: bool,
    pub visited_at: DateTime<Utc>,
}

pub async fn list_health(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<HealthRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, HealthRow>(
        r#"
        SELECT id, student_id, complaint, treatment, referred, visited_at
        FROM edu_health_visits
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY visited_at DESC LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_health(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHealthVisitRequest>,
) -> Result<Json<ApiResponse<HealthRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let complaint = clean_text(&req.complaint, 200).ok_or_else(|| {
        invalid(
            "complaint",
            "BOARDING_COMPLAINT_INVALID",
            "Keluhan wajib diisi, maksimal 200 karakter.",
            &req.complaint,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO edu_health_visits
            (id, scope_type, scope_id, student_id, complaint, treatment, referred)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&complaint)
    .bind(
        req.treatment
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.referred)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, HealthRow>(
        r#"
        SELECT id, student_id, complaint, treatment, referred, visited_at
        FROM edu_health_visits WHERE id = $1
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
    fn normalizes_gender_and_grade() {
        assert_eq!(
            allowed("putra", &["PUTRA", "PUTRI"], "gender").unwrap(),
            "PUTRA"
        );
        assert_eq!(allowed("c", &["A", "B", "C", "D"], "grade").unwrap(), "C");
        assert!(allowed("E", &["A", "B", "C", "D"], "grade").is_err());
    }

    #[test]
    fn rejects_invalid_ayah_range() {
        assert!(valid_ayah_range(1, 5));
        assert!(valid_ayah_range(3, 3));
        assert!(!valid_ayah_range(0, 3));
        assert!(!valid_ayah_range(5, 2));
    }
}

pub mod care;
pub mod pesantren;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::notifications::GuardianNotice;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::{ensure_in_use, ensure_reference};
use edutren_core::{
    db::begin_tenant_tx, middleware::AuthContext, registry::ScopeType, state::AppState,
};
use edutren_shared::http_helpers::{allowed, clean_text, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(pesantren::router())
        .merge(care::router())
        .route("/dormitories", get(list_dormitories).post(create_dormitory))
        .route("/placements", get(list_placements).post(create_placement))
        .route("/placements/{id}/checkout", post(checkout))
        .route("/tahfidz", get(list_tahfidz).post(create_tahfidz))
        .route("/prayer", get(list_prayer))
        .route("/leave-permits", get(list_permits).post(create_permit))
        .route("/leave-permits/{id}/status", post(set_permit_status))
        .route("/health-visits", get(list_health).post(create_health))
}

/// Student & guardian portal routes: worship attendance, tahfidz recitations, dormitory placement,
/// home leave, and family visits — only for themselves/their children.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/prayer", get(portal_prayer))
        .route("/tahfidz", get(portal_tahfidz))
        .route("/placements", get(portal_placements))
        .route("/leave-permits", get(portal_permits))
        .route("/visits", get(portal_visits))
}

/// Memorization recitations of the student/child.
pub async fn portal_tahfidz(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(t) AS row
            FROM m_boarding.edu_tahfidz_logs t
            WHERE t.scope_type = $1 AND t.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (t.recorded_on, t.created_at, t.id) < (SELECT recorded_on, created_at, id FROM m_boarding.edu_tahfidz_logs WHERE id = $4))
            ORDER BY t.recorded_on DESC, t.created_at DESC, t.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("t")
        ),
        &page,
    )
    .await
}

/// Ongoing dormitory placement of the student/child.
pub async fn portal_placements(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(p) || jsonb_build_object('dormitory_name', d.name) AS row
            FROM m_boarding.edu_dorm_placements p
            LEFT JOIN m_boarding.edu_dormitories d ON d.id = p.dormitory_id
            WHERE p.scope_type = $1 AND p.scope_id = $2 AND {}
            ORDER BY p.starts_on DESC LIMIT 50
            "#,
            edutren_core::portal_self::owned_person("p")
        ),
    )
    .await
}

/// Home leave of the student/child.
pub async fn portal_permits(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(l) AS row
            FROM m_boarding.edu_leave_permits l
            WHERE l.scope_type = $1 AND l.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (l.starts_at, l.id) < (SELECT starts_at, id FROM m_boarding.edu_leave_permits WHERE id = $4))
            ORDER BY l.starts_at DESC, l.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("l")
        ),
        &page,
    )
    .await
}

/// Family visit schedule for the student/child.
pub async fn portal_visits(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(v) AS row
            FROM m_boarding.pst_visits v
            WHERE v.scope_type = $1 AND v.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (v.visit_date, v.id) < (SELECT visit_date, id FROM m_boarding.pst_visits WHERE id = $4))
            ORDER BY v.visit_date DESC, v.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("v")
        ),
        &page,
    )
    .await
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "BOARDING_TIMESTAMP_INVALID",
                Some("FR-EDU-13"),
                "Waktu harus RFC 3339, mis. 2026-07-10T08:00:00+07:00.",
                value,
            )
        })
}

fn valid_ayah_range(from: i16, to: i16) -> bool {
    from > 0 && to >= from
}

async fn require_student(
    state: &AppState,
    student_id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if edutren_core::people::student_in_scope(&state.pool, scope_type, scope_id, student_id).await?
    {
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<DormitoryRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, DormitoryRow>(
        r#"
        SELECT id, name, gender, capacity, created_at
        FROM m_boarding.edu_dormitories
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_boarding.edu_dormitories WHERE id = $3))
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
            Some("FR-EDU-13"),
            "Nama asrama wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let gender = allowed(
        &req.gender,
        &["PUTRA", "PUTRI"],
        "gender",
        "BOARDING_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    if !(1..=500).contains(&req.capacity) {
        return Err(invalid(
            "capacity",
            "BOARDING_CAPACITY_INVALID",
            Some("FR-EDU-13"),
            "capacity harus 1-500.",
            &req.capacity.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_boarding.edu_dormitories (id, scope_type, scope_id, name, gender, capacity)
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
        "SELECT id, name, gender, capacity, created_at FROM m_boarding.edu_dormitories WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
    pub dormitory_id: Uuid,
    pub student_id: Uuid,
    pub room: Option<String>,
    pub starts_on: Option<NaiveDate>,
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
    pub status: String,
}

const PLACEMENT_COLUMNS: &str =
    "id, dormitory_id, student_id, room, starts_on, ends_on, created_at, status";

pub async fn list_placements(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PlacementRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {PLACEMENT_COLUMNS} FROM m_boarding.edu_dorm_placements
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_boarding.edu_dorm_placements WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, PlacementRow>(&sql)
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
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let dorm: Option<(i16, String)> = sqlx::query_as(
        "SELECT capacity, gender FROM m_boarding.edu_dormitories
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(req.dormitory_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((capacity, dorm_gender)) = dorm else {
        return Err(AppError::not_found(
            "BOARDING_DORM_NOT_FOUND",
            "Asrama tidak ditemukan pada ruang kerja ini.",
        ));
    };
    let student =
        edutren_core::people::student_in_scope(&mut *tx, scope_type, scope_id, req.student_id)
            .await?;
    if !student {
        return Err(AppError::not_found(
            "BOARDING_STUDENT_NOT_FOUND",
            "Santri tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let gender =
        edutren_core::people::student_gender(&mut *tx, scope_type, scope_id, req.student_id)
            .await?;
    if gender.is_some_and(|gender| (gender == "L") != (dorm_gender == "PUTRA")) {
        return Err(AppError::conflict(
            "BOARDING_DORM_GENDER",
            Some("FR-EDU-13"),
            format!(
                "Asrama ini untuk {}. Pilih asrama yang sesuai dengan jenis kelamin santri.",
                dorm_gender.to_lowercase()
            ),
        ));
    }
    let occupied: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM m_boarding.edu_dorm_placements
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
        INSERT INTO m_boarding.edu_dorm_placements
            (id, scope_type, scope_id, dormitory_id, student_id, room, starts_on)
        VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, CURRENT_DATE))
        ON CONFLICT (student_id) WHERE ends_on IS NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.dormitory_id)
    .bind(req.student_id)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.starts_on)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BOARDING_STUDENT_PLACED",
            Some("FR-EDU-13"),
            "Santri masih menempati kamar aktif; akhiri penempatan lama lebih dulu.",
        ));
    }
    let sql = format!(
        "SELECT {PLACEMENT_COLUMNS} FROM m_boarding.edu_dorm_placements WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PlacementRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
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
        "UPDATE m_boarding.edu_dorm_placements SET ends_on = CURRENT_DATE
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
    let sql = format!(
        "SELECT {PLACEMENT_COLUMNS} FROM m_boarding.edu_dorm_placements WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PlacementRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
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
    pub kind: Option<String>,
    pub juz: Option<i16>,
    pub halaqah_id: Option<Uuid>,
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
    pub kind: Option<String>,
    pub juz: Option<i16>,
    pub halaqah_id: Option<Uuid>,
}

pub async fn list_tahfidz(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TahfidzRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, TahfidzRow>(
        r#"
        SELECT id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on, created_at, kind, juz, halaqah_id
        FROM m_boarding.edu_tahfidz_logs
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (recorded_on, created_at, id) < (SELECT recorded_on, created_at, id FROM m_boarding.edu_tahfidz_logs WHERE id = $3))
        ORDER BY recorded_on DESC, created_at DESC, id DESC LIMIT $4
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

#[derive(Debug, Serialize, FromRow)]
pub struct PrayerRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub prayer_date: NaiveDate,
    pub prayer: String,
    pub status: String,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Worship attendance (subuh–isya) in the active workspace.
pub async fn list_prayer(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PrayerRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PrayerRow>(
        r#"
        SELECT id, student_id, prayer_date, prayer, status, note, created_at
        FROM m_boarding.pst_prayer_attendance
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (prayer_date, created_at, id) < (SELECT prayer_date, created_at, id FROM m_boarding.pst_prayer_attendance WHERE id = $3))
        ORDER BY prayer_date DESC, created_at DESC, id DESC LIMIT $4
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

/// Own worship attendance (student) or a child's (guardian) per the token.
pub async fn portal_prayer(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(p) AS row
            FROM m_boarding.pst_prayer_attendance p
            WHERE p.scope_type = $1 AND p.scope_id = $2 AND {}
              AND ($4::uuid IS NULL OR (p.prayer_date, p.created_at, p.id) < (
                    SELECT prayer_date, created_at, id FROM m_boarding.pst_prayer_attendance WHERE id = $4))
            ORDER BY p.prayer_date DESC, p.created_at DESC, p.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("p")
        ),
        &page,
    )
    .await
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
            Some("FR-EDU-13"),
            "Surah wajib diisi, maksimal 60 karakter.",
            &req.surah,
        )
    })?;
    if !valid_ayah_range(req.ayah_from, req.ayah_to) {
        return Err(invalid(
            "ayah_range",
            "BOARDING_AYAH_INVALID",
            Some("FR-EDU-13"),
            "Rentang ayat tidak valid.",
            &format!("{}-{}", req.ayah_from, req.ayah_to),
        ));
    }
    let grade = allowed(
        &req.grade,
        &["A", "B", "C", "D"],
        "grade",
        "BOARDING_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let recorded_on = match req
        .recorded_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => parse_date(value, "recorded_on", "BOARDING_DATE_INVALID", None)?,
        None => edutren_core::input::today(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    ensure_reference(
        &state.pool,
        "m_boarding.pst_halaqahs",
        "halaqah_id",
        &auth,
        req.halaqah_id,
    )
    .await?;
    ensure_in_use(
        &state.pool,
        "m_boarding.pst_halaqahs",
        "halaqah_id",
        req.halaqah_id,
        &["INACTIVE"],
        "Halaqah ini nonaktif. Pilih halaqah lain.",
    )
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_boarding.edu_tahfidz_logs
            (id, scope_type, scope_id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on, kind, juz, halaqah_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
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
    .bind(edutren_core::input::optional_text(req.kind.as_deref(), "kind", 20)?.map(|v| v.to_ascii_uppercase()))
    .bind(req.juz)
    .bind(req.halaqah_id)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, TahfidzRow>(
        r#"
        SELECT id, student_id, surah, ayah_from, ayah_to, grade, note, recorded_on, created_at, kind, juz, halaqah_id
        FROM m_boarding.edu_tahfidz_logs WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreatePermitRequest {
    pub student_id: Uuid,
    pub purpose: String,
    pub starts_at: String,
    pub ends_at: String,
    pub kind: Option<String>,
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
    pub kind: Option<String>,
}

const PERMIT_COLUMNS: &str =
    "id, student_id, purpose, starts_at, ends_at, qr_token, status, created_at, kind";

pub async fn list_permits(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PermitRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {PERMIT_COLUMNS} FROM m_boarding.edu_leave_permits
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (starts_at, id) < (SELECT starts_at, id FROM m_boarding.edu_leave_permits WHERE id = $3))
        ORDER BY starts_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, PermitRow>(&sql)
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
            Some("FR-EDU-13"),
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
            Some("FR-EDU-13"),
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_boarding.edu_leave_permits
            (id, scope_type, scope_id, student_id, purpose, starts_at, ends_at, qr_token, kind)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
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
    .bind(
        edutren_core::input::optional_text(req.kind.as_deref(), "kind", 20)?
            .map(|v| v.to_ascii_uppercase()),
    )
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {PERMIT_COLUMNS} FROM m_boarding.edu_leave_permits WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PermitRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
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
        "BOARDING_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_boarding.edu_leave_permits
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let before = before.ok_or_else(|| {
        AppError::not_found(
            "BOARDING_PERMIT_NOT_FOUND",
            "Izin tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    sqlx::query(
        "UPDATE m_boarding.edu_leave_permits SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let sql = format!(
        "SELECT {PERMIT_COLUMNS} FROM m_boarding.edu_leave_permits WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PermitRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    let told = match status {
        "APPROVED" => Some("disetujui"),
        "REJECTED" => Some("ditolak"),
        "RETURNED" => Some("selesai, sudah kembali"),
        _ => None,
    };
    if let Some(told) = told.filter(|_| before != status) {
        GuardianNotice::new(
            &auth,
            row.student_id,
            "boarding.permit.decided",
            "/guardian/leave-permits",
            format!("boarding-permit:{id}:{status}"),
            [
                ("status", told.to_string()),
                ("purpose", row.purpose.clone()),
                ("from", local_day(row.starts_at)),
                ("until", local_day(row.ends_at)),
            ],
        )
        .enqueue(&mut tx)
        .await?;
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "edu_leave_permits",
            entity_id: id,
            action: "PERMIT_STATUS",
            before_state: Some(serde_json::json!({ "status": before })),
            after_state: Some(serde_json::json!({ "status": status })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

fn local_day(at: DateTime<Utc>) -> String {
    (at + chrono::Duration::hours(7))
        .format("%d-%m-%Y")
        .to_string()
}

#[derive(Debug, Deserialize)]
pub struct CreateHealthVisitRequest {
    pub student_id: Uuid,
    pub complaint: String,
    pub treatment: Option<String>,
    #[serde(default)]
    pub referred: bool,
    pub visited_at: Option<String>,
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<HealthRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, HealthRow>(
        r#"
        SELECT id, student_id, complaint, treatment, referred, visited_at
        FROM m_boarding.edu_health_visits
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (visited_at, id) < (SELECT visited_at, id FROM m_boarding.edu_health_visits WHERE id = $3))
        ORDER BY visited_at DESC, id DESC LIMIT $4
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
            Some("FR-EDU-13"),
            "Keluhan wajib diisi, maksimal 200 karakter.",
            &req.complaint,
        )
    })?;
    let visited_at = match req.visited_at.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_ts(value, "visited_at")?),
        _ => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_boarding.edu_health_visits
            (id, scope_type, scope_id, student_id, complaint, treatment, referred, visited_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, COALESCE($8, NOW()))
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
    .bind(visited_at)
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, HealthRow>(
        r#"
        SELECT id, student_id, complaint, treatment, referred, visited_at
        FROM m_boarding.edu_health_visits WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    // Health details stay with the officer: emails and lock screens are read by others too.
    GuardianNotice::new(
        &auth,
        row.student_id,
        "boarding.health.visited",
        "/guardian/notifications",
        format!("health-visit:{}", row.id),
        [
            ("date", local_day(row.visited_at)),
            (
                "outcome",
                if row.referred {
                    "Dirujuk ke fasilitas kesehatan."
                } else {
                    "Sudah ditangani petugas."
                }
                .to_string(),
            ),
        ],
    )
    .enqueue(&mut tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "edu_health_visits",
            entity_id: row.id,
            action: "HEALTH_VISIT_RECORDED",
            before_state: None,
            after_state: Some(
                serde_json::json!({ "student_id": row.student_id, "referred": row.referred }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_gender_and_grade() {
        assert_eq!(
            allowed(
                "putra",
                &["PUTRA", "PUTRI"],
                "gender",
                "BOARDING_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "PUTRA"
        );
        assert_eq!(
            allowed(
                "c",
                &["A", "B", "C", "D"],
                "grade",
                "BOARDING_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "C"
        );
        assert!(
            allowed(
                "E",
                &["A", "B", "C", "D"],
                "grade",
                "BOARDING_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_invalid_ayah_range() {
        assert!(valid_ayah_range(1, 5));
        assert!(valid_ayah_range(3, 3));
        assert!(!valid_ayah_range(0, 3));
        assert!(!valid_ayah_range(5, 2));
    }
}

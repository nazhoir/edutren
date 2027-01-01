//! Violation Points & Care (`discipline`): a separate module for all
//! institution types (schools, pesantren, higher education).
//!
//! The `saf_discipline_points` and `saf_warning_letters` tables were moved from the
//! Student Affairs schema to `m_discipline` (migration `20261210000115_discipline_module.sql`),
//! and pesantren violation records (`pst_violations`) were merged here.
//! Students and guardians read their points through the portal. The BK module (`counseling`) is linked
//! through referrals: `POST /points/{id}/refer` queues the
//! `discipline.point.referred.v1` event in the outbox, then BK creates a session with source
//! `DISCIPLINE_ALERT`. BK reads points per student with `?student_id=`.
//! A new record is also queued as a notice for the student's guardians.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    db::begin_tenant_tx, middleware::AuthContext, notifications::GuardianNotice,
    registry::ScopeType, state::AppState,
};
use edutren_shared::http_helpers::{allowed, clean_text, invalid};
use edutren_shared::{ApiResponse, AppError, DISCIPLINE_REFERRAL_EVENT, DisciplineReferral};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// `/api/v1/discipline`
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/points", get(list_points).post(create_points))
        .route("/points/{id}/status", post(set_point_status))
        .route("/points/{id}/refer", post(refer_point))
        .route("/warning-letters", get(list_letters).post(create_letter))
}

/// Voter routes (student context). The voter identity always comes from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/points", get(portal_points))
}

/// Code of conduct points of the student/child — read from the token, not a parameter.
pub async fn portal_points(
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
            SELECT to_jsonb(p) AS row
            FROM m_discipline.saf_discipline_points p
            WHERE p.scope_type = $1 AND p.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (p.recorded_on, p.id) < (SELECT recorded_on, id FROM m_discipline.saf_discipline_points WHERE id = $4))
            ORDER BY p.recorded_on DESC, p.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("p")
        ),
    &page,
    )
    .await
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
        "SAF_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreatePointsRequest {
    pub student_id: Uuid,
    pub points: i32,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: Option<String>,
    /// The sanction given (e.g. pesantren ta'zir), may be empty.
    pub sanction: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PointsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub points: i32,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: NaiveDate,
    pub sanction: Option<String>,
    pub status: String,
    /// When this record was referred to BK; `None` when not yet.
    pub referred_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct PointsQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    /// Filter one student (e.g. from the BK screen).
    pub student_id: Option<Uuid>,
    pub status: Option<String>,
}

pub async fn list_points(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<PointsQuery>,
) -> Result<Json<PaginatedResponse<PointsRow>>, AppError> {
    let page = KeysetQuery {
        cursor: query.cursor,
        limit: query.limit,
    };
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, sanction, status, referred_at, created_at
        FROM m_discipline.saf_discipline_points
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (recorded_on, created_at, id) < (SELECT recorded_on, created_at, id FROM m_discipline.saf_discipline_points WHERE id = $3))
        AND ($5::uuid IS NULL OR student_id = $5)
        AND ($6::text IS NULL OR status = $6)
        ORDER BY recorded_on DESC, created_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(query.student_id)
    .bind(
        query
            .status
            .as_deref()
            .map(|value| value.trim().to_ascii_uppercase())
            .filter(|value| !value.is_empty()),
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_points(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePointsRequest>,
) -> Result<Json<ApiResponse<PointsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(0..=100).contains(&req.points) {
        return Err(invalid(
            "points",
            "SAF_POINTS_INVALID",
            Some("FR-EDU-10"),
            "points harus 0-100.",
            &req.points.to_string(),
        ));
    }
    let category = clean_text(&req.category, 60).ok_or_else(|| {
        invalid(
            "category",
            "SAF_CATEGORY_INVALID",
            Some("FR-EDU-10"),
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
                Some("FR-EDU-10"),
                "Tanggal harus YYYY-MM-DD.",
                value,
            )
        })?,
        None => edutren_core::input::today(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_discipline.saf_discipline_points
            (id, scope_type, scope_id, student_id, points, category, note, recorded_on, sanction)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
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
    .bind(clean_text(req.sanction.as_deref().unwrap_or(""), 500))
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, sanction, status, referred_at, created_at
        FROM m_discipline.saf_discipline_points WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    // The note stays in the portal: emails and lock screens are read by others too.
    GuardianNotice {
        foundation_id: auth.foundation_id,
        institution_id: auth.institution_id,
        student_id: row.student_id,
        event_code: "discipline.point.recorded".to_string(),
        link: "/guardian/student-affairs".to_string(),
        dedupe_key: format!("discipline-point:{}", row.id),
        vars: [
            ("category", serde_json::json!(row.category)),
            ("points", serde_json::json!(row.points)),
            (
                "date",
                serde_json::json!(row.recorded_on.format("%d-%m-%Y").to_string()),
            ),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect(),
    }
    .enqueue(&mut tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateLetterRequest {
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub signed_document_key: Option<String>,
    pub issued_on: Option<chrono::NaiveDate>,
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_discipline.saf_warning_letters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (issued_on, id) < (SELECT issued_on, id FROM m_discipline.saf_warning_letters WHERE id = $3))
        ORDER BY issued_on DESC, id DESC LIMIT $4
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

pub async fn create_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateLetterRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let level = allowed(
        &req.level,
        &["SP1", "SP2", "SP3"],
        "level",
        "SAF_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let reason = clean_text(&req.reason, 2000).ok_or_else(|| {
        invalid(
            "reason",
            "SAF_REASON_INVALID",
            Some("FR-EDU-10"),
            "Alasan wajib diisi, maksimal 2000 karakter.",
            &req.reason,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_discipline.saf_warning_letters
            (id, scope_type, scope_id, student_id, level, reason, signed_document_key, issued_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, COALESCE($8, CURRENT_DATE))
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
    .bind(req.issued_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_discipline.saf_warning_letters WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct PointStatusRequest {
    pub status: String,
    /// The sanction may be completed while the case is being handled.
    pub sanction: Option<String>,
}

/// Change the handling status: `OPEN → PROCESSED → CLOSED` (may go straight to `CLOSED`).
pub async fn set_point_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PointStatusRequest>,
) -> Result<Json<ApiResponse<PointsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["OPEN", "PROCESSED", "CLOSED"],
        "status",
        "SAF_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = sqlx::query_as::<_, PointsRow>(
        r#"
        UPDATE m_discipline.saf_discipline_points
        SET status = $4, sanction = COALESCE($5, sanction)
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        RETURNING id, student_id, points, category, note, recorded_on, sanction, status, referred_at, created_at
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(status)
    .bind(clean_text(req.sanction.as_deref().unwrap_or(""), 500))
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("SAF_POINT_NOT_FOUND", "Catatan poin tidak ditemukan."))?;
    Ok(Json(ApiResponse::new(row)))
}

/// Refer one point record to BK.
///
/// The record is marked `referred_at` and its status moves to `PROCESSED` when it is still
/// `OPEN`, then the `discipline.point.referred.v1` event is queued to the outbox. The gateway
/// worker forwards it to BK, which creates a session with source `DISCIPLINE_ALERT`.
/// The modules stay separate: no cross-schema queries.
pub async fn refer_point(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PointsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !state
        .modules
        .is_enabled(scope_type, scope_id, edutren_shared::ModuleCode::Counseling)
        .await?
    {
        return Err(AppError::conflict(
            "SAF_COUNSELING_DISABLED",
            None,
            "Modul BK belum aktif di lembaga ini.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PointsRow>(
        r#"
        UPDATE m_discipline.saf_discipline_points
        SET referred_at = NOW(),
            status = CASE WHEN status = 'OPEN' THEN 'PROCESSED' ELSE status END
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND referred_at IS NULL
        RETURNING id, student_id, points, category, note, recorded_on, sanction, status, referred_at, created_at
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_discipline.saf_discipline_points
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3)",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        return Err(if exists {
            AppError::conflict(
                "SAF_POINT_ALREADY_REFERRED",
                None,
                "Catatan poin ini sudah dirujuk ke BK.",
            )
        } else {
            AppError::not_found("SAF_POINT_NOT_FOUND", "Catatan poin tidak ditemukan.")
        });
    };
    DisciplineReferral {
        event: DISCIPLINE_REFERRAL_EVENT.to_string(),
        point_id: row.id,
        student_id: row.student_id,
        points: row.points,
        category: row.category.clone(),
        note: row.note.clone(),
        recorded_on: row.recorded_on,
        referred_by: auth.user_id,
        foundation_id: auth.foundation_id,
        institution_id: auth.institution_id,
    }
    .enqueue(&mut tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

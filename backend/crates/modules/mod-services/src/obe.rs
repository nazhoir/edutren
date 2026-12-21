//! Kurikulum OBE: Capaian Pembelajaran Lulusan (CPL) per prodi, pemetaan CPL ke
//! mata kuliah, ketercapaian per periode, dan laporan capaian terhadap target.

use axum::{
    Json,
    extract::{Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing};

const OUTCOMES: Listing = Listing {
    table: "m_obe.obe_outcomes",
    search: Some("code"),
    has_status: false,
    parent: None,
};
const MAPS: Listing = Listing {
    table: "m_obe.obe_course_maps",
    search: Some("course_code"),
    has_status: false,
    parent: Some("outcome_id"),
};
const ATTAINMENTS: Listing = Listing {
    table: "m_obe.obe_attainments",
    search: Some("period_label"),
    has_status: false,
    parent: Some("outcome_id"),
};

pub const DOMAINS: &[&str] = &["ATTITUDE", "KNOWLEDGE", "GENERAL_SKILL", "SPECIFIC_SKILL"];

#[derive(Debug, Deserialize)]
pub struct OutcomeRequest {
    pub program_code: String,
    pub code: String,
    pub description: String,
    pub domain: Option<String>,
    pub target_percent: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CourseMapRequest {
    pub outcome_id: Uuid,
    pub course_code: String,
    pub contribution_percent: i32,
}

#[derive(Debug, Deserialize)]
pub struct AttainmentRequest {
    pub outcome_id: Uuid,
    pub period_label: String,
    pub attained_percent: i32,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub program_code: Option<String>,
}

fn percent(value: i32, code: &'static str) -> Result<i32, AppError> {
    if !(0..=100).contains(&value) {
        return Err(AppError::bad_request(
            code,
            "Persentase harus 0 sampai 100.",
        ));
    }
    Ok(value)
}

pub async fn list_obe_outcomes(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(common::page(&state, &auth, &OUTCOMES, &query).await?))
}

pub async fn create_obe_outcome(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OutcomeRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let program = common::required(
        &req.program_code,
        "PROGRAM_REQUIRED",
        "Kode prodi wajib diisi.",
    )?;
    let code = common::required(&req.code, "OUTCOME_CODE_REQUIRED", "Kode CPL wajib diisi.")?;
    let description = common::required(
        &req.description,
        "OUTCOME_DESCRIPTION_REQUIRED",
        "Rumusan CPL wajib diisi.",
    )?;
    let domain = common::optional(&req.domain).unwrap_or("KNOWLEDGE");
    if !DOMAINS.contains(&domain) {
        return Err(AppError::bad_request(
            "INVALID_DOMAIN",
            "Ranah CPL tidak dikenal.",
        ));
    }
    let target = percent(req.target_percent.unwrap_or(70), "INVALID_TARGET")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_obe.obe_outcomes (id, scope_type, scope_id, program_code, code, description, domain, target_percent)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_type, scope_id, program_code, code) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(program)
    .bind(code)
    .bind(description)
    .bind(domain)
    .bind(target)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "OUTCOME_EXISTS",
            None,
            "Kode CPL ini sudah ada di prodi tersebut.",
        ));
    }
    let row = common::one(&mut tx, OUTCOMES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_obe_course_maps(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(common::page(&state, &auth, &MAPS, &query).await?))
}

/// Petakan CPL ke mata kuliah; total kontribusi satu CPL tidak boleh lebih dari 100%.
pub async fn map_obe_course(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CourseMapRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let course = common::required(
        &req.course_code,
        "COURSE_CODE_REQUIRED",
        "Kode mata kuliah wajib diisi.",
    )?;
    if !(1..=100).contains(&req.contribution_percent) {
        return Err(AppError::bad_request(
            "INVALID_CONTRIBUTION",
            "Kontribusi harus 1 sampai 100 persen.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    common::one(
        &mut tx,
        OUTCOMES.table,
        req.outcome_id,
        scope_type,
        scope_id,
    )
    .await?;
    // Kunci baris CPL supaya dua pemetaan bersamaan tidak sama-sama lolos cek 100%.
    sqlx::query(
        "SELECT id FROM m_obe.obe_outcomes \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(req.outcome_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let used: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(contribution_percent), 0)::BIGINT FROM m_obe.obe_course_maps \
         WHERE outcome_id = $1 AND scope_type = $2 AND scope_id = $3 AND course_code <> $4",
    )
    .bind(req.outcome_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(course)
    .fetch_one(&mut *tx)
    .await?;
    if used + i64::from(req.contribution_percent) > 100 {
        return Err(AppError::conflict(
            "CONTRIBUTION_OVER_100",
            None,
            format!("Sisa kontribusi CPL ini {}%.", 100 - used),
        ));
    }
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO m_obe.obe_course_maps (id, scope_type, scope_id, outcome_id, course_code, contribution_percent)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (outcome_id, course_code) DO UPDATE
        SET contribution_percent = EXCLUDED.contribution_percent, updated_at = NOW()
        RETURNING id
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.outcome_id)
    .bind(course)
    .bind(req.contribution_percent)
    .fetch_one(&mut *tx)
    .await?;
    let row = common::one(&mut tx, MAPS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_obe_attainments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(
        common::page(&state, &auth, &ATTAINMENTS, &query).await?,
    ))
}

/// Catat (atau perbarui) ketercapaian CPL untuk satu periode.
pub async fn record_obe_attainment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AttainmentRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let period = common::required(&req.period_label, "PERIOD_REQUIRED", "Periode wajib diisi.")?;
    let attained = percent(req.attained_percent, "INVALID_ATTAINMENT")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    common::one(
        &mut tx,
        OUTCOMES.table,
        req.outcome_id,
        scope_type,
        scope_id,
    )
    .await?;
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO m_obe.obe_attainments (id, scope_type, scope_id, outcome_id, period_label, attained_percent, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (outcome_id, period_label) DO UPDATE
        SET attained_percent = EXCLUDED.attained_percent, note = EXCLUDED.note, updated_at = NOW()
        RETURNING id
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.outcome_id)
    .bind(period)
    .bind(attained)
    .bind(common::optional(&req.note))
    .fetch_one(&mut *tx)
    .await?;
    let row = common::one(&mut tx, ATTAINMENTS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Laporan CPL: ketercapaian periode terakhir dibanding target.
pub async fn obe_report(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        r#"
        SELECT jsonb_build_object(
                   'outcome_id', o.id, 'program_code', o.program_code, 'code', o.code,
                   'description', o.description, 'target_percent', o.target_percent,
                   'mapped_percent', COALESCE((SELECT SUM(m.contribution_percent)
                                               FROM m_obe.obe_course_maps m WHERE m.outcome_id = o.id), 0),
                   'latest_period', a.period_label, 'attained_percent', a.attained_percent,
                   'met', a.attained_percent IS NOT NULL AND a.attained_percent >= o.target_percent)
        FROM m_obe.obe_outcomes o
        LEFT JOIN LATERAL (SELECT period_label, attained_percent FROM m_obe.obe_attainments
                           WHERE outcome_id = o.id ORDER BY updated_at DESC LIMIT 1) a ON TRUE
        WHERE o.scope_type = $1 AND o.scope_id = $2 AND ($3::text IS NULL OR o.program_code = $3)
        ORDER BY o.program_code, o.code
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(common::optional(&query.program_code))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

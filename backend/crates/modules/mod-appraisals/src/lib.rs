use axum::{Json, Router, extract::State, routing::get};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    middleware::AuthContext,
    refs::{ensure_in_use, ensure_reference},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CycleRequest {
    pub name: String,
    pub period: String,
}

#[derive(Debug, Deserialize)]
pub struct AppraisalRequest {
    pub employee_id: Uuid,
    pub kpi_score: i32,
    pub supervision_note: Option<String>,
    /// The newest cycle when empty.
    pub cycle_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CycleRow {
    pub id: Uuid,
    pub name: String,
    pub period: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub status: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AppraisalRow {
    pub id: Uuid,
    pub cycle_id: Uuid,
    pub employee_id: Uuid,
    pub kpi_score: i32,
    pub supervision_note: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/cycles", get(list_cycles).post(create_cycle))
        .route("/records", get(list_appraisals).post(create_appraisal))
}

/// Employee portal route: the caller's own performance appraisal results.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/records", get(portal_records))
}

pub async fn portal_records(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(a) || jsonb_build_object('cycle_name', c.name) AS row
            FROM m_appraisals.mod_appraisals a
            JOIN m_appraisals.mod_appraisal_cycles c ON c.id = a.cycle_id
            WHERE c.scope_type = $1 AND c.scope_id = $2 AND {}
            ORDER BY a.created_at DESC LIMIT 50
            "#,
            edutren_core::portal_self::owned_employee_person("a")
        ),
    )
    .await
}

pub fn performance_band(score: i32) -> &'static str {
    if score >= 85 {
        "EXCELLENT"
    } else if score >= 70 {
        "GOOD"
    } else if score >= 50 {
        "NEEDS_IMPROVEMENT"
    } else {
        "POOR"
    }
}

pub async fn list_cycles(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CycleRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, CycleRow>(
        "SELECT id, name, period, created_at, status FROM m_appraisals.mod_appraisal_cycles WHERE scope_type = $1 AND scope_id = $2 ORDER BY period DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_cycle(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CycleRequest>,
) -> Result<Json<ApiResponse<CycleRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.name.trim().is_empty() || req.period.trim().is_empty() {
        return Err(AppError::bad_request(
            "CYCLE_INCOMPLETE",
            "Nama dan periode wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO m_appraisals.mod_appraisal_cycles (id, scope_type, scope_id, name, period) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scope_id, name, period) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.period.trim())
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CYCLE_EXISTS",
            None,
            "Siklus ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, CycleRow>(
        "SELECT id, name, period, created_at, status FROM m_appraisals.mod_appraisal_cycles WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_appraisals(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AppraisalRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, AppraisalRow>(
        r#"
        SELECT a.id, a.cycle_id, a.employee_id, a.kpi_score, a.supervision_note, a.created_at, a.status
        FROM m_appraisals.mod_appraisals a
        JOIN m_appraisals.mod_appraisal_cycles c ON c.id = a.cycle_id
        WHERE c.scope_type = $1 AND c.scope_id = $2
        AND ($3::uuid IS NULL OR (a.created_at, a.id) < (
              SELECT created_at, id FROM m_appraisals.mod_appraisals WHERE id = $3))
        ORDER BY a.created_at DESC, a.id DESC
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

pub async fn create_appraisal(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AppraisalRequest>,
) -> Result<Json<ApiResponse<AppraisalRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if !(0..=100).contains(&req.kpi_score) {
        return Err(AppError::bad_request(
            "INVALID_SCORE",
            "Skor KPI harus antara 0 dan 100.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    ensure_reference(
        &state.pool,
        "m_appraisals.mod_appraisal_cycles",
        "cycle_id",
        &auth,
        req.cycle_id,
    )
    .await?;
    ensure_in_use(
        &state.pool,
        "m_appraisals.mod_appraisal_cycles",
        "cycle_id",
        req.cycle_id,
        &["CLOSED"],
        "Siklus penilaian ini sudah ditutup. Buka lagi siklusnya atau pilih siklus lain.",
    )
    .await?;
    let cycle: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_appraisals.mod_appraisal_cycles
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR id = $3)
           AND status = 'OPEN'
         ORDER BY id DESC LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.cycle_id)
    .fetch_optional(&state.pool)
    .await?;
    let cycle_id = cycle.ok_or_else(|| {
        AppError::not_found(
            "CYCLE_NOT_FOUND",
            "Belum ada siklus penilaian yang terbuka. Buat atau buka siklusnya dulu.",
        )
    })?;
    if !edutren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, req.employee_id)
        .await?
    {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }

    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO m_appraisals.mod_appraisals (id, cycle_id, employee_id, kpi_score, supervision_note) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (cycle_id, employee_id) DO NOTHING",
    )
    .bind(id)
    .bind(cycle_id)
    .bind(req.employee_id)
    .bind(req.kpi_score)
    .bind(req.supervision_note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "APPRAISAL_EXISTS",
            None,
            "Penilaian untuk siklus ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, AppraisalRow>(
        "SELECT id, cycle_id, employee_id, kpi_score, supervision_note, created_at, status FROM m_appraisals.mod_appraisals WHERE id = $1",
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
    fn performance_bands_are_ordered() {
        assert_eq!(performance_band(90), "EXCELLENT");
        assert_eq!(performance_band(72), "GOOD");
        assert_eq!(performance_band(55), "NEEDS_IMPROVEMENT");
        assert_eq!(performance_band(40), "POOR");
    }

    #[test]
    fn score_bounds_are_explicit() {
        assert!((0..=100).contains(&100));
        assert!(!(0..=100).contains(&101));
    }
}

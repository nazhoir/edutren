use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct BalanceRequest {
    pub employee_id: Uuid,
    pub leave_type: String,
    pub period: String,
    pub quota_days: i32,
}

#[derive(Debug, Deserialize)]
pub struct LeaveRequest {
    pub employee_id: Uuid,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DecisionRequest {
    pub decision: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BalanceRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub leave_type: String,
    pub period: String,
    pub quota_days: i32,
    pub used_days: i32,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LeaveRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub leave_type: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub reason: Option<String>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_requests).post(create_request))
        .route("/balances", get(list_balances).post(create_balance))
        .route("/requests", get(list_requests).post(create_request))
        .route("/requests/{id}/decide", post(decide))
}

pub fn requested_days(start: NaiveDate, end: NaiveDate) -> i32 {
    if end < start {
        return 0;
    }
    (end - start).num_days() as i32 + 1
}

pub async fn list_balances(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<BalanceRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, BalanceRow>(
        r#"
        SELECT id, employee_id, leave_type, period, quota_days, used_days
        FROM mod_time_off_balances WHERE scope_type = $1 AND scope_id = $2
        ORDER BY period DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_balance(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BalanceRequest>,
) -> Result<Json<ApiResponse<BalanceRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.leave_type.trim().is_empty() || req.period.trim().is_empty() || req.quota_days < 0 {
        return Err(AppError::bad_request(
            "INVALID_BALANCE",
            "Jenis cuti, periode, dan kuota wajib valid.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        r#"
        INSERT INTO mod_time_off_balances
            (id, scope_type, scope_id, employee_id, leave_type, period, quota_days)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_id, employee_id, leave_type, period) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.leave_type.trim().to_uppercase())
    .bind(req.period.trim())
    .bind(req.quota_days)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BALANCE_EXISTS",
            None,
            "Kuota periode ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, BalanceRow>(
        "SELECT id, employee_id, leave_type, period, quota_days, used_days FROM mod_time_off_balances WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_requests(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<LeaveRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM mod_leave_requests WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<LeaveRequest>,
) -> Result<Json<ApiResponse<LeaveRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let start = NaiveDate::parse_from_str(req.start_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    let end = NaiveDate::parse_from_str(req.end_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    let days = requested_days(start, end);
    if days <= 0 {
        return Err(AppError::bad_request(
            "INVALID_RANGE",
            "Tanggal akhir harus sama atau setelah tanggal mulai.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth.owns_employee(&state.pool, req.employee_id).await? {
        return Err(AppError::forbidden(
            "NOT_YOUR_RECORD",
            None,
            "Cuti hanya dapat diajukan untuk pegawai milik akun ini.",
        ));
    }
    let overlapping: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM mod_attendance
        WHERE scope_id = $1 AND person_id = $2 AND attendance_date BETWEEN $3 AND $4
        LIMIT 1
        "#,
    )
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(start)
    .bind(end)
    .fetch_optional(&state.pool)
    .await?;
    if overlapping.is_some() {
        return Err(AppError::conflict(
            "ATTENDANCE_EXISTS",
            None,
            "Sudah ada presensi pada rentang tanggal ini.",
        ));
    }

    let leave_type = req.leave_type.trim().to_uppercase();
    let period = start.format("%Y").to_string();
    let balance: Option<(i32, i32)> = sqlx::query_as(
        r#"
        SELECT quota_days, used_days FROM mod_time_off_balances
        WHERE scope_type = $1 AND scope_id = $2 AND employee_id = $3
          AND leave_type = $4 AND period = $5
        LIMIT 1
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(&leave_type)
    .bind(&period)
    .fetch_optional(&state.pool)
    .await?;
    if let Some((quota_days, used_days)) = balance
        && used_days + days > quota_days
    {
        return Err(AppError::conflict(
            "QUOTA_EXCEEDED",
            Some("BR-HR-03"),
            "Kuota cuti tidak mencukupi.",
        ));
    }

    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO mod_leave_requests
            (id, scope_type, scope_id, employee_id, leave_type, start_date, end_date, reason)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.leave_type.trim().to_uppercase())
    .bind(start)
    .bind(end)
    .bind(
        req.reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;

    let row = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM mod_leave_requests WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn decide(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DecisionRequest>,
) -> Result<Json<ApiResponse<LeaveRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let decision = req.decision.trim().to_uppercase();
    if decision != "APPROVED" && decision != "REJECTED" {
        return Err(AppError::bad_request(
            "INVALID_DECISION",
            "Keputusan tidak valid.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let leave: LeaveRow = sqlx::query_as(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM mod_leave_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("LEAVE_NOT_FOUND", "Permohonan tidak ditemukan."))?;
    if leave.status != "PENDING" {
        return Err(AppError::conflict(
            "ALREADY_DECIDED",
            None,
            "Permohonan sudah diputuskan.",
        ));
    }
    // BR-GOV-01: pegawai tidak boleh memutuskan cutinya sendiri.
    if auth.owns_employee(&state.pool, leave.employee_id).await? {
        return Err(AppError::forbidden(
            "SELF_APPROVAL_FORBIDDEN",
            Some("BR-GOV-01"),
            "Pegawai tidak dapat memutuskan cutinya sendiri.",
        ));
    }

    let days = requested_days(leave.start_date, leave.end_date);
    let period = format!("{:04}", leave.start_date.year());
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if decision == "APPROVED" {
        let updated = sqlx::query(
            r#"
            UPDATE mod_time_off_balances
            SET used_days = used_days + $1
            WHERE scope_id = $2 AND employee_id = $3 AND leave_type = $4 AND period = $5
              AND used_days + $1 <= quota_days
            "#,
        )
        .bind(days)
        .bind(scope_id)
        .bind(leave.employee_id)
        .bind(&leave.leave_type)
        .bind(&period)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(AppError::bad_request(
                "QUOTA_EXCEEDED",
                "Kuota cuti tidak mencukupi.",
            ));
        }
        sqlx::query(
            r#"
            INSERT INTO mod_substitute_triggers
                (id, scope_type, scope_id, leave_request_id, employee_id, start_date, end_date)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(leave.employee_id)
        .bind(leave.start_date)
        .bind(leave.end_date)
        .execute(&mut *tx)
        .await?;
        // Cuti disetujui menjadi presensi LEAVE agar rekap GTK tidak menghitung alpa.
        sqlx::query(
            r#"
            INSERT INTO mod_attendance
                (id, scope_type, scope_id, person_id, person_type, attendance_date, method, check_in)
            SELECT gen_random_uuid(), $1, $2, COALESCE(e.person_id, e.id), 'GTK', d::date, 'LEAVE', NOW()
            FROM generate_series($3::date, $4::date, '1 day') d
            JOIN mod_employees e ON e.id = $5
            ON CONFLICT (scope_id, person_id, attendance_date) DO NOTHING
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(leave.start_date)
        .bind(leave.end_date)
        .bind(leave.employee_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE mod_leave_requests SET status = $1, decided_by = $2
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(&decision)
    .bind(auth.user_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM mod_leave_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
    fn requested_days_is_inclusive() {
        let start = NaiveDate::parse_from_str("2026-12-01", "%Y-%m-%d").unwrap();
        let end = NaiveDate::parse_from_str("2026-12-03", "%Y-%m-%d").unwrap();
        assert_eq!(requested_days(start, end), 3);
    }

    #[test]
    fn reversed_range_has_no_days() {
        let start = NaiveDate::parse_from_str("2026-12-05", "%Y-%m-%d").unwrap();
        let end = NaiveDate::parse_from_str("2026-12-03", "%Y-%m-%d").unwrap();
        assert_eq!(requested_days(start, end), 0);
    }
}

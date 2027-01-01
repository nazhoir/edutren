use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, require_read_permission,
};
use edutren_core::refs::ensure_reference;
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use edutren_shared::{KeysetQuery, PaginatedResponse};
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
    /// Left out by the form: leave is always requested for the caller.
    pub employee_id: Option<Uuid>,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DecisionRequest {
    pub decision: String,
    pub note: Option<String>,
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

/// Employee portal route: the caller's own leave requests (identity from the token).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/requests", get(portal_requests))
}

pub async fn portal_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(l) AS row
            FROM m_time_off.mod_leave_requests l
            WHERE l.scope_type = $1 AND l.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (l.created_at, l.id) < (SELECT created_at, id FROM m_time_off.mod_leave_requests WHERE id = $4))
            ORDER BY l.created_at DESC, l.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_employee_person("l")
        ),
    &page,
    )
    .await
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BalanceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, BalanceRow>(
        r#"
        SELECT id, employee_id, leave_type, period, quota_days, used_days
        FROM m_time_off.mod_time_off_balances WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (period, id) < (SELECT period, id FROM m_time_off.mod_time_off_balances WHERE id = $3))
        ORDER BY period DESC, id DESC LIMIT $4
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
    ensure_reference(
        &state.pool,
        "employees",
        "employee_id",
        &auth,
        Some(req.employee_id),
    )
    .await?;
    let result = sqlx::query(
        r#"
        INSERT INTO m_time_off.mod_time_off_balances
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
        "SELECT id, employee_id, leave_type, period, quota_days, used_days FROM m_time_off.mod_time_off_balances WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LeaveRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM m_time_off.mod_leave_requests WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_time_off.mod_leave_requests WHERE id = $3))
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
    let employee_id = auth.own_employee(&state.pool, req.employee_id).await?;
    let overlapping =
        mod_attendance::has_attendance_between(&state.pool, scope_id, employee_id, start, end)
            .await?;
    if overlapping {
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
        SELECT quota_days, used_days FROM m_time_off.mod_time_off_balances
        WHERE scope_type = $1 AND scope_id = $2 AND employee_id = $3
          AND leave_type = $4 AND period = $5
        LIMIT 1
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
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
        INSERT INTO m_time_off.mod_leave_requests
            (id, scope_type, scope_id, employee_id, leave_type, start_date, end_date, reason)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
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

    // Leave goes into the LEAVE category approval flow so approvers/role order
    // are consistent with other modules.
    let approval_id = mod_approvals::issue_request_with_category(
        &state, &auth, "time_off", id, "LEAVE", None, None,
    )
    .await?;
    let mut kind = leave_type.to_lowercase().replace('_', " ");
    if let Some(first) = kind.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let title = format!(
        "{kind} {} sampai {} ({days} hari)",
        start.format("%d/%m/%Y"),
        end.format("%d/%m/%Y"),
    );
    mod_approvals::describe_request(&state, &auth, approval_id, &title).await?;
    sqlx::query(
        "UPDATE m_time_off.mod_leave_requests SET approval_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(approval_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;

    let row = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM m_time_off.mod_leave_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
    // HR (HrWrite) and supervisors (Approve) are both authorized.
    require_any_permission(&auth, &[Permission::Approve, Permission::HrWrite])?;
    let decision = mod_approvals::validate_decision(&req.decision)?;
    let note = edutren_core::input::optional_text(req.note.as_deref(), "note", 500)?;
    if decision == "REVISE" {
        return Err(AppError::bad_request(
            "INVALID_DECISION",
            "Keputusan cuti hanya APPROVED atau REJECTED.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let found: Option<(String, Uuid, Option<Uuid>)> = sqlx::query_as(
        r#"
        SELECT status, employee_id, approval_id FROM m_time_off.mod_leave_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (status, employee_id, approval_id) = found
        .ok_or_else(|| AppError::not_found("LEAVE_NOT_FOUND", "Permohonan tidak ditemukan."))?;
    if status != "PENDING" {
        return Err(AppError::conflict(
            "ALREADY_DECIDED",
            None,
            "Permohonan sudah diputuskan.",
        ));
    }
    // BR-GOV-01: an employee may not decide their own leave.
    if auth.owns_employee(&state.pool, employee_id).await? {
        return Err(AppError::forbidden(
            "SELF_APPROVAL_FORBIDDEN",
            Some("BR-GOV-01"),
            "Pegawai tidak dapat memutuskan cutinya sendiri.",
        ));
    }

    match approval_id {
        Some(approval_id) => {
            let approval = mod_approvals::decide_request(
                &state,
                &auth,
                approval_id,
                &decision,
                note.as_deref(),
            )
            .await?;
            // Intermediate step: the leave does not change until the final decision.
            if approval.status == "APPROVED" || approval.status == "REJECTED" {
                apply_decision(&state, &auth, id, &decision).await?;
            }
        }
        // Old data without approval: apply directly.
        None => {
            apply_decision(&state, &auth, id, &decision).await?;
        }
    }

    let row = sqlx::query_as::<_, LeaveRow>(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM m_time_off.mod_leave_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// The only place leave balances, LEAVE attendance, and substitute triggers
/// are applied. Safe to repeat: the row is locked and the status is changed conditionally on
/// `PENDING`, so of two concurrent decisions only one takes effect.
pub async fn apply_decision(
    state: &AppState,
    auth: &AuthContext,
    leave_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED" | "CANCELLED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let leave: Option<LeaveRow> = sqlx::query_as(
        r#"
        SELECT id, employee_id, leave_type, start_date, end_date, reason, status, created_at
        FROM m_time_off.mod_leave_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING'
        FOR UPDATE
        "#,
    )
    .bind(leave_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(leave) = leave else {
        return Ok(false);
    };

    if decision == "APPROVED" {
        let days = requested_days(leave.start_date, leave.end_date);
        let period = format!("{:04}", leave.start_date.year());
        // BR-HR-03: only quota-based types are validated; types without a balance
        // (permission/salary deduction) do not reduce the balance.
        let balance: Option<i32> = sqlx::query_scalar(
            r#"
            SELECT used_days FROM m_time_off.mod_time_off_balances
            WHERE scope_id = $1 AND employee_id = $2 AND leave_type = $3 AND period = $4
            FOR UPDATE
            "#,
        )
        .bind(scope_id)
        .bind(leave.employee_id)
        .bind(&leave.leave_type)
        .bind(&period)
        .fetch_optional(&mut *tx)
        .await?;
        if balance.is_some() {
            let updated = sqlx::query(
                r#"
                UPDATE m_time_off.mod_time_off_balances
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
                return Err(AppError::conflict(
                    "QUOTA_EXCEEDED",
                    Some("BR-HR-03"),
                    "Kuota cuti tidak mencukupi.",
                ));
            }
        }
        sqlx::query(
            r#"
            INSERT INTO m_time_off.mod_substitute_triggers
                (id, scope_type, scope_id, leave_request_id, employee_id, start_date, end_date)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(leave.id)
        .bind(leave.employee_id)
        .bind(leave.start_date)
        .bind(leave.end_date)
        .execute(&mut *tx)
        .await?;
        // BR-HR-04: approved leave becomes LEAVE attendance so the summary does not count absences.
        mod_attendance::record_leave_days(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            leave.employee_id,
            leave.start_date,
            leave.end_date,
        )
        .await?;
    }

    let updated = sqlx::query(
        "UPDATE m_time_off.mod_leave_requests SET status = $1, decided_by = $2
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5 AND status = 'PENDING'",
    )
    .bind(decision)
    .bind(auth.user_id)
    .bind(leave_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_leave_requests",
            entity_id: leave_id,
            action: "LEAVE_DECIDE",
            before_state: Some(serde_json::json!({ "status": "PENDING" })),
            after_state: Some(serde_json::json!({ "status": decision })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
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

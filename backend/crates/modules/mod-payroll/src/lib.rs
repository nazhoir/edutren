use axum::{Json, Router, extract::State, routing::get};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RunRequest {
    pub period: String,
    /// Tanggal batas klaim biaya yang ikut digaji pada periode ini.
    pub cutoff_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PayslipRequest {
    pub employee_id: Uuid,
    pub base_minor: i64,
    pub teaching_hours: i32,
    pub substitute_hours: i32,
    pub employer_bpjs_minor: i64,
    pub pph21_minor: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RunRow {
    pub id: Uuid,
    pub period: String,
    pub cutoff_date: Option<chrono::NaiveDate>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PayslipRow {
    pub id: Uuid,
    pub run_id: Uuid,
    pub employee_id: Uuid,
    pub base_minor: i64,
    pub teaching_hours: i32,
    pub substitute_hours: i32,
    pub expenses_minor: i64,
    pub employer_bpjs_minor: i64,
    pub pph21_minor: i64,
    pub gross_minor: i64,
    pub net_minor: i64,
}

pub const TEACHING_RATE_MINOR: i64 = 50_000;
pub const SUBSTITUTE_RATE_MINOR: i64 = 75_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_runs).post(create_run))
        .route("/runs", get(list_runs).post(create_run))
        .route(
            "/runs/{id}/payslips",
            get(list_payslips).post(create_payslip),
        )
}

/// Net pay is take-home pay. Employer BPJS is a company cost and is not deducted here.
pub fn calculate_pay(
    base_minor: i64,
    teaching_hours: i32,
    substitute_hours: i32,
    expenses_minor: i64,
    pph21_minor: i64,
) -> (i64, i64) {
    let teaching = i64::from(teaching_hours.max(0)) * TEACHING_RATE_MINOR;
    let substitute = i64::from(substitute_hours.max(0)) * SUBSTITUTE_RATE_MINOR;
    let gross = base_minor.max(0) + teaching + substitute + expenses_minor.max(0);
    let net = (gross - pph21_minor.max(0)).max(0);
    (gross, net)
}

pub async fn list_runs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RunRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, RunRow>(
        "SELECT id, period, cutoff_date, status, created_at FROM mod_payroll_runs WHERE scope_type = $1 AND scope_id = $2 ORDER BY period DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_run(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RunRequest>,
) -> Result<Json<ApiResponse<RunRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.period.trim().is_empty() {
        return Err(AppError::bad_request(
            "PERIOD_REQUIRED",
            "Periode wajib diisi.",
        ));
    }
    let cutoff = match req
        .cutoff_date
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(value) => Some(
            chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .map_err(|_| AppError::bad_request("INVALID_CUTOFF", "Cutoff harus YYYY-MM-DD."))?,
        ),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO mod_payroll_runs (id, scope_type, scope_id, period, cutoff_date) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scope_id, period) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period.trim())
    .bind(cutoff)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "RUN_EXISTS",
            None,
            "Periode ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, RunRow>(
        "SELECT id, period, cutoff_date, status, created_at FROM mod_payroll_runs WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_payslips(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(run_id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PayslipRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let run: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_payroll_runs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if run.is_none() {
        return Err(AppError::not_found(
            "RUN_NOT_FOUND",
            "Periode gaji tidak ditemukan.",
        ));
    }
    let rows = sqlx::query_as::<_, PayslipRow>(
        r#"
        SELECT id, run_id, employee_id, base_minor, teaching_hours, substitute_hours,
               expenses_minor, employer_bpjs_minor, pph21_minor, gross_minor, net_minor
        FROM mod_payslips WHERE run_id = $1 ORDER BY created_at
        "#,
    )
    .bind(run_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_payslip(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(run_id): axum::extract::Path<Uuid>,
    Json(req): Json<PayslipRequest>,
) -> Result<Json<ApiResponse<PayslipRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let run: Option<(String, Option<chrono::NaiveDate>)> = sqlx::query_as(
        "SELECT period, cutoff_date FROM mod_payroll_runs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (period, cutoff_date) =
        run.ok_or_else(|| AppError::not_found("RUN_NOT_FOUND", "Periode gaji tidak ditemukan."))?;

    let employee: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if employee.is_none() {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // T-033: klaim yang masuk slip ditandai agar tidak dibayar dua kali. Baris
    // dikunci sebelum dijumlah supaya slip paralel tidak memakai klaim yang sama.
    let claims: Vec<(Uuid, i64)> = sqlx::query_as(
        r#"
        SELECT id, amount_minor FROM mod_expense_claims
        WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'APPROVED'
          AND TO_CHAR(created_at, 'YYYY-MM') = $4
          AND ($5::date IS NULL OR created_at::date <= $5::date)
        ORDER BY id
        FOR UPDATE
        "#,
    )
    .bind(req.employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&period)
    .bind(cutoff_date)
    .fetch_all(&mut *tx)
    .await?;
    let expenses_minor: i64 = claims.iter().map(|(_, amount)| *amount).sum();
    let (gross, net) = calculate_pay(
        req.base_minor,
        req.teaching_hours,
        req.substitute_hours,
        expenses_minor,
        req.pph21_minor,
    );
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO mod_payslips
            (id, run_id, employee_id, base_minor, teaching_hours, substitute_hours,
             expenses_minor, employer_bpjs_minor, pph21_minor, gross_minor, net_minor)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(run_id)
    .bind(req.employee_id)
    .bind(req.base_minor.max(0))
    .bind(req.teaching_hours.max(0))
    .bind(req.substitute_hours.max(0))
    .bind(expenses_minor)
    .bind(req.employer_bpjs_minor.max(0))
    .bind(req.pph21_minor.max(0))
    .bind(gross)
    .bind(net)
    .execute(&mut *tx)
    .await?;
    if !claims.is_empty() {
        // Hanya klaim yang persis masuk slip ini yang ditandai.
        sqlx::query(
            "UPDATE mod_expense_claims SET status = 'REIMBURSED_IN_PAYROLL' WHERE id = ANY($1)",
        )
        .bind(claims.iter().map(|(id, _)| *id).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let row = sqlx::query_as::<_, PayslipRow>(
        r#"
        SELECT id, run_id, employee_id, base_minor, teaching_hours, substitute_hours,
               expenses_minor, employer_bpjs_minor, pph21_minor, gross_minor, net_minor
        FROM mod_payslips WHERE id = $1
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
    fn teaching_and_substitute_hours_are_paid() {
        let (gross, net) = calculate_pay(1_000_000, 2, 1, 50_000, 25_000);
        assert_eq!(gross, 1_000_000 + 100_000 + 75_000 + 50_000);
        assert_eq!(net, gross - 25_000);
    }

    #[test]
    fn net_pay_never_goes_negative() {
        let (_, net) = calculate_pay(100, 0, 0, 0, 500);
        assert_eq!(net, 0);
    }
}

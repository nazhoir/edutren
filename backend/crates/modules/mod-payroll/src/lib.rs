use std::collections::HashSet;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::audit::{AuditEntry, AuditRecorder};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

const BP_DENOMINATOR: i64 = 10_000;

#[derive(Debug, Deserialize)]
pub struct RunRequest {
    pub period: String,
    /// Cutoff date for expense claims included in this period's payroll.
    pub cutoff_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PayslipRequest {
    pub employee_id: Uuid,
    pub base_minor: i64,
    pub teaching_hours: i32,
    pub substitute_hours: i32,
}

#[derive(Debug, Deserialize)]
pub struct PayslipUpdateRequest {
    pub base_minor: i64,
    pub teaching_hours: i32,
    pub substitute_hours: i32,
}

#[derive(Debug, Deserialize)]
pub struct TerBracketRequest {
    pub category: String,
    pub lower_minor: i64,
    pub upper_minor: Option<i64>,
    pub rate_bp: i32,
}

#[derive(Debug, Deserialize)]
pub struct RateConfigRequest {
    pub effective_from: String,
    pub effective_to: Option<String>,
    pub source: String,
    pub teaching_rate_minor: i64,
    pub substitute_rate_minor: i64,
    pub bpjs_kesehatan_employee_bp: i32,
    pub bpjs_kesehatan_employer_bp: i32,
    pub bpjs_kesehatan_cap_minor: i64,
    pub bpjs_jht_employee_bp: i32,
    pub bpjs_jht_employer_bp: i32,
    pub bpjs_jp_employee_bp: i32,
    pub bpjs_jp_employer_bp: i32,
    pub bpjs_jp_cap_minor: i64,
    pub bpjs_jkk_employer_bp: i32,
    pub bpjs_jkm_employer_bp: i32,
    pub default_ter_category: Option<String>,
    #[serde(default)]
    pub ter_brackets: Vec<TerBracketRequest>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RunRow {
    pub id: Uuid,
    pub period: String,
    pub cutoff_date: Option<NaiveDate>,
    pub status: String,
    pub created_at: DateTime<Utc>,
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
    pub employee_bpjs_minor: i64,
    pub pph21_minor: i64,
    pub gross_minor: i64,
    pub net_minor: i64,
    pub alpha_days: i32,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RateConfigRow {
    pub id: Uuid,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub source: String,
    pub teaching_rate_minor: i64,
    pub substitute_rate_minor: i64,
    pub bpjs_kesehatan_employee_bp: i32,
    pub bpjs_kesehatan_employer_bp: i32,
    pub bpjs_kesehatan_cap_minor: i64,
    pub bpjs_jht_employee_bp: i32,
    pub bpjs_jht_employer_bp: i32,
    pub bpjs_jp_employee_bp: i32,
    pub bpjs_jp_employer_bp: i32,
    pub bpjs_jp_cap_minor: i64,
    pub bpjs_jkk_employer_bp: i32,
    pub bpjs_jkm_employer_bp: i32,
    pub default_ter_category: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TerBracketRow {
    pub id: Uuid,
    pub category: String,
    pub lower_minor: i64,
    pub upper_minor: Option<i64>,
    pub rate_bp: i32,
}

#[derive(Debug, Serialize)]
pub struct RateConfigView {
    /// Flattened, so a rate reads like any other row of a list.
    #[serde(flatten)]
    pub config: RateConfigRow,
    pub brackets: Vec<TerBracketRow>,
}

#[derive(Debug, Clone)]
pub struct TerBracketRate {
    pub category: String,
    pub lower_minor: i64,
    pub upper_minor: Option<i64>,
    pub rate_bp: i32,
}

/// Date-effective rates used to compute one payslip (K-21).
#[derive(Debug, Clone)]
pub struct RateSet {
    pub config_id: Uuid,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub source: String,
    pub teaching_rate_minor: i64,
    pub substitute_rate_minor: i64,
    pub bpjs_kesehatan_employee_bp: i32,
    pub bpjs_kesehatan_employer_bp: i32,
    pub bpjs_kesehatan_cap_minor: i64,
    pub bpjs_jht_employee_bp: i32,
    pub bpjs_jht_employer_bp: i32,
    pub bpjs_jp_employee_bp: i32,
    pub bpjs_jp_employer_bp: i32,
    pub bpjs_jp_cap_minor: i64,
    pub bpjs_jkk_employer_bp: i32,
    pub bpjs_jkm_employer_bp: i32,
    pub default_ter_category: String,
    pub ter_brackets: Vec<TerBracketRate>,
}

#[derive(Debug, Serialize)]
pub struct PayComponents {
    pub gross_minor: i64,
    pub employee_bpjs_minor: i64,
    pub employer_bpjs_minor: i64,
    pub pph21_minor: i64,
    pub net_minor: i64,
    pub rate_snapshot: Value,
}

fn round_bp(amount: i64, bp: i32) -> i64 {
    if amount <= 0 || bp <= 0 {
        return 0;
    }
    (amount.saturating_mul(i64::from(bp)) + BP_DENOMINATOR / 2) / BP_DENOMINATOR
}

fn parse_period(period: &str) -> Result<(NaiveDate, NaiveDate), AppError> {
    let start = NaiveDate::parse_from_str(&format!("{}-01", period.trim()), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_PERIOD", "Periode harus YYYY-MM."))?;
    let (year, month) = if start.month() == 12 {
        (start.year() + 1, 1)
    } else {
        (start.year(), start.month() + 1)
    };
    let next = NaiveDate::from_ymd_opt(year, month, 1).expect("tanggal valid");
    let end = next.pred_opt().expect("tanggal valid");
    Ok((start, end))
}

fn parse_optional_date(
    value: Option<&str>,
    code: &'static str,
    message: &str,
) -> Result<Option<NaiveDate>, AppError> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| {
            NaiveDate::parse_from_str(v, "%Y-%m-%d")
                .map_err(|_| AppError::bad_request(code, message.to_string()))
        })
        .transpose()
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_runs).post(create_run))
        .route("/runs", get(list_runs).post(create_run))
        .route("/payslips", get(list_all_payslips))
        .route("/payslips/{id}", patch(update_payslip))
        .route("/rates", get(list_rates).post(create_rate))
        .route(
            "/runs/{id}/payslips",
            get(list_payslips).post(create_payslip),
        )
        .route("/runs/{id}/post", post(post_run))
        .route("/runs/{id}/calculate", post(calculate_run))
}

/// Employee portal route: the caller's own payslips.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/payslips", get(portal_payslips))
}

/// Gross = base + teaching fees + substitute fees + claim reimbursements.
/// Net = gross − employee BPJS − PPh 21; employer BPJS does not reduce net.
pub fn calculate_pay(
    base_minor: i64,
    teaching_hours: i32,
    substitute_hours: i32,
    expenses_minor: i64,
    ter_category: Option<&str>,
    rates: &RateSet,
) -> PayComponents {
    let base = base_minor.max(0);
    let teaching = i64::from(teaching_hours.max(0)) * rates.teaching_rate_minor.max(0);
    let substitute = i64::from(substitute_hours.max(0)) * rates.substitute_rate_minor.max(0);
    let expenses = expenses_minor.max(0);
    let wage = base + teaching + substitute;
    let gross = wage + expenses;

    let kesehatan_base = if rates.bpjs_kesehatan_cap_minor > 0 {
        wage.min(rates.bpjs_kesehatan_cap_minor)
    } else {
        wage
    };
    let jp_base = if rates.bpjs_jp_cap_minor > 0 {
        wage.min(rates.bpjs_jp_cap_minor)
    } else {
        wage
    };
    let employee_bpjs_minor = round_bp(kesehatan_base, rates.bpjs_kesehatan_employee_bp)
        + round_bp(wage, rates.bpjs_jht_employee_bp)
        + round_bp(jp_base, rates.bpjs_jp_employee_bp);
    let employer_bpjs_minor = round_bp(kesehatan_base, rates.bpjs_kesehatan_employer_bp)
        + round_bp(wage, rates.bpjs_jht_employer_bp)
        + round_bp(jp_base, rates.bpjs_jp_employer_bp)
        + round_bp(wage, rates.bpjs_jkk_employer_bp)
        + round_bp(wage, rates.bpjs_jkm_employer_bp);

    let category = ter_category
        .filter(|c| matches!(*c, "A" | "B" | "C"))
        .unwrap_or(rates.default_ter_category.as_str());
    let bracket = rates.ter_brackets.iter().find(|b| {
        b.category == category
            && wage >= b.lower_minor
            && b.upper_minor.is_none_or(|upper| wage <= upper)
    });
    let pph21_minor = bracket.map_or(0, |b| round_bp(wage, b.rate_bp));
    let net_minor = (gross - employee_bpjs_minor - pph21_minor).max(0);

    let rate_snapshot = json!({
        "config_id": rates.config_id,
        "effective_from": rates.effective_from,
        "effective_to": rates.effective_to,
        "source": rates.source,
        "teaching_rate_minor": rates.teaching_rate_minor,
        "substitute_rate_minor": rates.substitute_rate_minor,
        "bpjs": {
            "kesehatan_employee_bp": rates.bpjs_kesehatan_employee_bp,
            "kesehatan_employer_bp": rates.bpjs_kesehatan_employer_bp,
            "kesehatan_cap_minor": rates.bpjs_kesehatan_cap_minor,
            "jht_employee_bp": rates.bpjs_jht_employee_bp,
            "jht_employer_bp": rates.bpjs_jht_employer_bp,
            "jp_employee_bp": rates.bpjs_jp_employee_bp,
            "jp_employer_bp": rates.bpjs_jp_employer_bp,
            "jp_cap_minor": rates.bpjs_jp_cap_minor,
            "jkk_employer_bp": rates.bpjs_jkk_employer_bp,
            "jkm_employer_bp": rates.bpjs_jkm_employer_bp,
        },
        "ter": {
            "category": category,
            "lower_minor": bracket.map(|b| b.lower_minor),
            "upper_minor": bracket.and_then(|b| b.upper_minor),
            "rate_bp": bracket.map(|b| b.rate_bp),
        },
    });

    PayComponents {
        gross_minor: gross,
        employee_bpjs_minor,
        employer_bpjs_minor,
        pph21_minor,
        net_minor,
        rate_snapshot,
    }
}

async fn load_rates(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    on_date: NaiveDate,
) -> Result<RateSet, AppError> {
    let row = sqlx::query_as::<_, RateConfigRow>(
        r#"
        SELECT id, effective_from, effective_to, source, teaching_rate_minor, substitute_rate_minor,
               bpjs_kesehatan_employee_bp, bpjs_kesehatan_employer_bp, bpjs_kesehatan_cap_minor,
               bpjs_jht_employee_bp, bpjs_jht_employer_bp, bpjs_jp_employee_bp, bpjs_jp_employer_bp,
               bpjs_jp_cap_minor, bpjs_jkk_employer_bp, bpjs_jkm_employer_bp, default_ter_category,
               created_at
        FROM m_payroll.mod_payroll_rate_configs
        WHERE scope_type = $1 AND scope_id = $2
          AND effective_from <= $3 AND (effective_to IS NULL OR effective_to >= $3)
        ORDER BY effective_from DESC LIMIT 1
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(on_date)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| {
        AppError::bad_request(
            "PAYROLL_RATE_NOT_FOUND",
            "Tarif payroll untuk periode ini belum diatur.",
        )
    })?;
    let brackets = sqlx::query_as::<_, TerBracketRow>(
        r#"
        SELECT id, category, lower_minor, upper_minor, rate_bp
        FROM m_payroll.mod_payroll_ter_brackets
        WHERE config_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY category, lower_minor
        "#,
    )
    .bind(row.id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(RateSet {
        config_id: row.id,
        effective_from: row.effective_from,
        effective_to: row.effective_to,
        source: row.source,
        teaching_rate_minor: row.teaching_rate_minor,
        substitute_rate_minor: row.substitute_rate_minor,
        bpjs_kesehatan_employee_bp: row.bpjs_kesehatan_employee_bp,
        bpjs_kesehatan_employer_bp: row.bpjs_kesehatan_employer_bp,
        bpjs_kesehatan_cap_minor: row.bpjs_kesehatan_cap_minor,
        bpjs_jht_employee_bp: row.bpjs_jht_employee_bp,
        bpjs_jht_employer_bp: row.bpjs_jht_employer_bp,
        bpjs_jp_employee_bp: row.bpjs_jp_employee_bp,
        bpjs_jp_employer_bp: row.bpjs_jp_employer_bp,
        bpjs_jp_cap_minor: row.bpjs_jp_cap_minor,
        bpjs_jkk_employer_bp: row.bpjs_jkk_employer_bp,
        bpjs_jkm_employer_bp: row.bpjs_jkm_employer_bp,
        default_ter_category: row.default_ter_category,
        ter_brackets: brackets
            .into_iter()
            .map(|b| TerBracketRate {
                category: b.category,
                lower_minor: b.lower_minor,
                upper_minor: b.upper_minor,
                rate_bp: b.rate_bp,
            })
            .collect(),
    })
}

async fn lock_claims(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    period: &str,
    cutoff_date: Option<NaiveDate>,
) -> Result<(Vec<Uuid>, i64), AppError> {
    // Claims included in a payslip are marked so they are not paid twice. Rows
    // are locked before summing so parallel payslips do not use the same claims.
    let claims = mod_expenses::claims_for_payroll(
        conn,
        scope_type,
        scope_id,
        employee_id,
        period,
        cutoff_date,
    )
    .await?;
    let total = claims.iter().map(|(_, amount)| *amount).sum();
    Ok((claims.into_iter().map(|(id, _)| id).collect(), total))
}

async fn mark_claims(conn: &mut PgConnection, claim_ids: &[Uuid]) -> Result<(), AppError> {
    mod_expenses::mark_claims_reimbursed(&mut *conn, claim_ids).await
}

struct PayslipInsert<'a> {
    id: Uuid,
    run_id: Uuid,
    employee_id: Uuid,
    base_minor: i64,
    teaching_hours: i32,
    substitute_hours: i32,
    expenses_minor: i64,
    pay: &'a PayComponents,
    alpha_days: i32,
}

async fn insert_payslip(conn: &mut PgConnection, slip: &PayslipInsert<'_>) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO m_payroll.mod_payslips
            (id, run_id, employee_id, base_minor, teaching_hours, substitute_hours,
             expenses_minor, employer_bpjs_minor, employee_bpjs_minor, pph21_minor,
             gross_minor, net_minor, alpha_days, rate_snapshot)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(slip.id)
    .bind(slip.run_id)
    .bind(slip.employee_id)
    .bind(slip.base_minor.max(0))
    .bind(slip.teaching_hours.max(0))
    .bind(slip.substitute_hours.max(0))
    .bind(slip.expenses_minor)
    .bind(slip.pay.employer_bpjs_minor)
    .bind(slip.pay.employee_bpjs_minor)
    .bind(slip.pay.pph21_minor)
    .bind(slip.pay.gross_minor)
    .bind(slip.pay.net_minor)
    .bind(slip.alpha_days)
    .bind(&slip.pay.rate_snapshot)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

const PAYSLIP_COLUMNS: &str = r#"
    id, run_id, employee_id, base_minor, teaching_hours, substitute_hours,
    expenses_minor, employer_bpjs_minor, employee_bpjs_minor, pph21_minor,
    gross_minor, net_minor, alpha_days
"#;

async fn fetch_payslip(pool: &PgPool, id: Uuid) -> Result<PayslipRow, AppError> {
    let sql = format!("SELECT {PAYSLIP_COLUMNS} FROM m_payroll.mod_payslips WHERE id = $1");
    Ok(sqlx::query_as::<_, PayslipRow>(&sql)
        .bind(id)
        .fetch_one(pool)
        .await?)
}

async fn employee_ter_category(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Option<String>, AppError> {
    let found = mod_employees::ter_category(&mut *conn, scope_type, scope_id, employee_id).await?;
    found.ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))
}

pub async fn list_runs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RunRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, RunRow>(
        "SELECT id, period, cutoff_date, status, created_at FROM m_payroll.mod_payroll_runs WHERE scope_type = $1 AND scope_id = $2 ORDER BY period DESC",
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
    parse_period(&req.period)?;
    let cutoff = parse_optional_date(
        req.cutoff_date.as_deref(),
        "INVALID_CUTOFF",
        "Cutoff harus YYYY-MM-DD.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO m_payroll.mod_payroll_runs (id, scope_type, scope_id, period, cutoff_date) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scope_id, period) DO NOTHING",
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
        "SELECT id, period, cutoff_date, status, created_at FROM m_payroll.mod_payroll_runs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// DRAFT → POSTED; payslips are locked and the cutoff is recorded.
pub async fn post_run(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(run_id): Path<Uuid>,
) -> Result<Json<ApiResponse<RunRow>>, AppError> {
    require_permission(&auth, Permission::PayrollPost)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(String, Option<NaiveDate>, String)> = sqlx::query_as(
        r#"
        SELECT period, cutoff_date, status FROM m_payroll.mod_payroll_runs
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (period, cutoff_date, status) = found
        .ok_or_else(|| AppError::not_found("RUN_NOT_FOUND", "Periode gaji tidak ditemukan."))?;
    if status == "POSTED" {
        return Err(AppError::conflict(
            "RUN_ALREADY_POSTED",
            None,
            "Periode gaji sudah diposting.",
        ));
    }
    let cutoff = cutoff_date.unwrap_or_else(|| {
        parse_period(&period)
            .map(|(_, end)| end)
            .unwrap_or_else(|_| edutren_core::input::today())
    });
    sqlx::query(
        "UPDATE m_payroll.mod_payroll_runs SET status = 'POSTED', cutoff_date = $3 WHERE id = $1 AND scope_type = $2 AND scope_id = $4",
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(cutoff)
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    // Posting payroll records salary expense, salary payable, and tax withholding.
    let totals: Option<(i64, i64)> = sqlx::query_as(
        "SELECT COALESCE(SUM(gross_minor), 0)::int8, COALESCE(SUM(net_minor), 0)::int8
         FROM m_payroll.mod_payslips WHERE run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((gross, net)) = totals {
        let tax = (gross - net).max(0);
        if gross > 0 {
            let payable = gross - tax;
            let mut lines = vec![edutren_shared::journal::JournalEntryLine {
                mapping_key: "SALARY_EXPENSE",
                debit_minor: gross,
                credit_minor: 0,
            }];
            if payable > 0 {
                lines.push(edutren_shared::journal::JournalEntryLine {
                    mapping_key: "SALARY_PAYABLE",
                    debit_minor: 0,
                    credit_minor: payable,
                });
            }
            if tax > 0 {
                lines.push(edutren_shared::journal::JournalEntryLine {
                    mapping_key: "TAX_PAYABLE",
                    debit_minor: 0,
                    credit_minor: tax,
                });
            }
            edutren_shared::journal::post_journal_in_tx(
                &mut tx,
                scope_type.as_str(),
                scope_id,
                "payroll_run",
                run_id,
                &format!("Posting gaji periode {period}"),
                &lines,
            )
            .await?;
        }
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_payroll_runs",
            entity_id: run_id,
            action: "POST",
            before_state: Some(json!({ "status": status })),
            after_state: Some(json!({ "status": "POSTED", "cutoff_date": cutoff })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let row = sqlx::query_as::<_, RunRow>(
        "SELECT id, period, cutoff_date, status, created_at FROM m_payroll.mod_payroll_runs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_payslips(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(run_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PayslipRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let run: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_payroll.mod_payroll_runs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
    let sql = format!(
        "SELECT {PAYSLIP_COLUMNS} FROM m_payroll.mod_payslips WHERE run_id = $1 ORDER BY created_at"
    );
    let rows = sqlx::query_as::<_, PayslipRow>(&sql)
        .bind(run_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// All payslips in the active workspace (teachers' "Payslips" screen).
pub async fn list_all_payslips(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<PayslipRow>>, AppError> {
    require_permission(&auth, Permission::FinanceRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // period DESC, created_at ASC, id ASC: the cursor is compared part by part.
    let rows = sqlx::query_as::<_, PayslipRow>(
        r#"
        SELECT p.id, p.run_id, p.employee_id, p.base_minor, p.teaching_hours, p.substitute_hours,
               p.expenses_minor, p.employer_bpjs_minor, p.employee_bpjs_minor, p.pph21_minor,
               p.gross_minor, p.net_minor, p.alpha_days
        FROM m_payroll.mod_payslips p
        JOIN m_payroll.mod_payroll_runs r ON r.id = p.run_id
        WHERE r.scope_type = $1 AND r.scope_id = $2
          AND ($3::uuid IS NULL OR r.period < (
                SELECT r2.period FROM m_payroll.mod_payslips p2
                JOIN m_payroll.mod_payroll_runs r2 ON r2.id = p2.run_id WHERE p2.id = $3)
              OR (r.period = (
                    SELECT r2.period FROM m_payroll.mod_payslips p2
                    JOIN m_payroll.mod_payroll_runs r2 ON r2.id = p2.run_id WHERE p2.id = $3)
                  AND (p.created_at, p.id) > (
                    SELECT p2.created_at, p2.id FROM m_payroll.mod_payslips p2 WHERE p2.id = $3)))
        ORDER BY r.period DESC, p.created_at, p.id LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

/// Payslips of the employee in the token. A slip is shown once its period is posted;
/// until then the amounts can still change.
pub async fn portal_payslips(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT jsonb_build_object(
                       'id', p.id, 'run_id', p.run_id, 'period', r.period,
                       'employee_id', p.employee_id, 'base_minor', p.base_minor,
                       'teaching_hours', p.teaching_hours,
                       'substitute_hours', p.substitute_hours,
                       'expenses_minor', p.expenses_minor,
                       'employer_bpjs_minor', p.employer_bpjs_minor,
                       'employee_bpjs_minor', p.employee_bpjs_minor,
                       'pph21_minor', p.pph21_minor, 'gross_minor', p.gross_minor,
                       'net_minor', p.net_minor, 'alpha_days', p.alpha_days) AS row
            FROM m_payroll.mod_payslips p
            JOIN m_payroll.mod_payroll_runs r ON r.id = p.run_id
            WHERE r.scope_type = $1 AND r.scope_id = $2 AND {}
              AND r.status = 'POSTED'
              AND ($4::uuid IS NULL OR (r.period, p.id) < (
                    SELECT cr.period, cp.id FROM m_payroll.mod_payslips cp
                    JOIN m_payroll.mod_payroll_runs cr ON cr.id = cp.run_id
                    WHERE cp.id = $4))
            ORDER BY r.period DESC, p.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_employee_person("p")
        ),
        &page,
    )
    .await
}

pub async fn create_payslip(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(run_id): Path<Uuid>,
    Json(req): Json<PayslipRequest>,
) -> Result<Json<ApiResponse<PayslipRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let run: Option<(String, Option<NaiveDate>, String)> = sqlx::query_as(
        r#"
        SELECT period, cutoff_date, status FROM m_payroll.mod_payroll_runs
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (period, cutoff_date, status) =
        run.ok_or_else(|| AppError::not_found("RUN_NOT_FOUND", "Periode gaji tidak ditemukan."))?;
    if status == "POSTED" {
        return Err(AppError::conflict(
            "RUN_POSTED",
            None,
            "Periode gaji sudah diposting; slip terkunci.",
        ));
    }
    let (start, end) = parse_period(&period)?;
    let effective_to = cutoff_date.map(|c| c.min(end)).unwrap_or(end);

    if !edutren_core::people::employee_in_scope(&mut *tx, scope_type, scope_id, req.employee_id)
        .await?
    {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }
    let ter_category =
        employee_ter_category(&mut tx, scope_type.as_str(), scope_id, req.employee_id).await?;
    let rates = load_rates(&mut tx, scope_type.as_str(), scope_id, effective_to).await?;
    let attendance = mod_attendance::attendance_summary(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        req.employee_id,
        start,
        effective_to,
    )
    .await?;
    let (claim_ids, expenses_minor) = lock_claims(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        req.employee_id,
        &period,
        cutoff_date,
    )
    .await?;
    let pay = calculate_pay(
        req.base_minor,
        req.teaching_hours,
        req.substitute_hours,
        expenses_minor,
        ter_category.as_deref(),
        &rates,
    );
    let id = Uuid::now_v7();
    insert_payslip(
        &mut tx,
        &PayslipInsert {
            id,
            run_id,
            employee_id: req.employee_id,
            base_minor: req.base_minor,
            teaching_hours: req.teaching_hours,
            substitute_hours: req.substitute_hours,
            expenses_minor,
            pay: &pay,
            alpha_days: attendance.alpha_days,
        },
    )
    .await?;
    mark_claims(&mut tx, &claim_ids).await?;
    tx.commit().await?;
    let row = fetch_payslip(&state.pool, id).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// A-06: change a payslip in a DRAFT period; rejected after the period is POSTED.
pub async fn update_payslip(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(payslip_id): Path<Uuid>,
    Json(req): Json<PayslipUpdateRequest>,
) -> Result<Json<ApiResponse<PayslipRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(Uuid, i64, String, Option<NaiveDate>, String)> = sqlx::query_as(
        r#"
        SELECT p.employee_id, p.expenses_minor, r.period, r.cutoff_date, r.status
        FROM m_payroll.mod_payslips p
        JOIN m_payroll.mod_payroll_runs r ON r.id = p.run_id
        WHERE p.id = $1 AND r.scope_type = $2 AND r.scope_id = $3
        FOR UPDATE OF p, r
        "#,
    )
    .bind(payslip_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (employee_id, expenses_minor, period, cutoff_date, status) = found
        .ok_or_else(|| AppError::not_found("PAYSLIP_NOT_FOUND", "Slip gaji tidak ditemukan."))?;
    if status == "POSTED" {
        return Err(AppError::conflict(
            "RUN_POSTED",
            None,
            "Periode gaji sudah diposting; slip terkunci.",
        ));
    }
    let (_, end) = parse_period(&period)?;
    let effective_to = cutoff_date.map(|c| c.min(end)).unwrap_or(end);
    if !edutren_core::people::employee_in_scope(&mut *tx, scope_type, scope_id, employee_id).await?
    {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }
    let ter_category =
        employee_ter_category(&mut tx, scope_type.as_str(), scope_id, employee_id).await?;
    let rates = load_rates(&mut tx, scope_type.as_str(), scope_id, effective_to).await?;
    let (start, _) = parse_period(&period)?;
    let attendance = mod_attendance::attendance_summary(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        employee_id,
        start,
        effective_to,
    )
    .await?;
    let pay = calculate_pay(
        req.base_minor,
        req.teaching_hours,
        req.substitute_hours,
        expenses_minor,
        ter_category.as_deref(),
        &rates,
    );
    sqlx::query(
        r#"
        UPDATE m_payroll.mod_payslips
        SET base_minor = $2, teaching_hours = $3, substitute_hours = $4,
            employer_bpjs_minor = $5, employee_bpjs_minor = $6, pph21_minor = $7,
            gross_minor = $8, net_minor = $9, alpha_days = $10, rate_snapshot = $11
        WHERE id = $1
        "#,
    )
    .bind(payslip_id)
    .bind(req.base_minor.max(0))
    .bind(req.teaching_hours.max(0))
    .bind(req.substitute_hours.max(0))
    .bind(pay.employer_bpjs_minor)
    .bind(pay.employee_bpjs_minor)
    .bind(pay.pph21_minor)
    .bind(pay.gross_minor)
    .bind(pay.net_minor)
    .bind(attendance.alpha_days)
    .bind(&pay.rate_snapshot)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row = fetch_payslip(&state.pool, payslip_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// B-01: compute payslips for all active employees in a DRAFT period from schedules, attendance,
/// claims up to the cutoff, and date-effective rates.
pub async fn calculate_run(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(run_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PayslipRow>>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let run: Option<(String, Option<NaiveDate>, String)> = sqlx::query_as(
        r#"
        SELECT period, cutoff_date, status FROM m_payroll.mod_payroll_runs
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(run_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (period, cutoff_date, status) =
        run.ok_or_else(|| AppError::not_found("RUN_NOT_FOUND", "Periode gaji tidak ditemukan."))?;
    if status == "POSTED" {
        return Err(AppError::conflict(
            "RUN_POSTED",
            None,
            "Periode gaji sudah diposting; slip terkunci.",
        ));
    }
    let (start, end) = parse_period(&period)?;
    let effective_to = cutoff_date.map(|c| c.min(end)).unwrap_or(end);
    let rates = load_rates(&mut tx, scope_type.as_str(), scope_id, effective_to).await?;

    let employees =
        mod_employees::active_payroll_baselines(&mut *tx, scope_type.as_str(), scope_id).await?;
    let existing: Vec<Uuid> =
        sqlx::query_scalar("SELECT employee_id FROM m_payroll.mod_payslips WHERE run_id = $1")
            .bind(run_id)
            .fetch_all(&mut *tx)
            .await?;
    let existing: HashSet<Uuid> = existing.into_iter().collect();

    let mut created_ids = Vec::new();
    for (employee_id, base_salary, ter_category) in employees {
        if existing.contains(&employee_id) {
            continue;
        }
        let hours = mod_academic::teaching_hours_for_period(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            employee_id,
            start,
            effective_to,
        )
        .await?;
        let attendance = mod_attendance::attendance_summary(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            employee_id,
            start,
            effective_to,
        )
        .await?;
        let (claim_ids, expenses_minor) = lock_claims(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            employee_id,
            &period,
            cutoff_date,
        )
        .await?;
        let pay = calculate_pay(
            base_salary,
            hours.teaching_hours,
            hours.substitute_hours,
            expenses_minor,
            ter_category.as_deref(),
            &rates,
        );
        let id = Uuid::now_v7();
        insert_payslip(
            &mut tx,
            &PayslipInsert {
                id,
                run_id,
                employee_id,
                base_minor: base_salary,
                teaching_hours: hours.teaching_hours,
                substitute_hours: hours.substitute_hours,
                expenses_minor,
                pay: &pay,
                alpha_days: attendance.alpha_days,
            },
        )
        .await?;
        mark_claims(&mut tx, &claim_ids).await?;
        created_ids.push(id);
    }
    tx.commit().await?;

    if created_ids.is_empty() {
        return Ok(Json(ApiResponse::new(Vec::new())));
    }
    let sql = format!(
        "SELECT {PAYSLIP_COLUMNS} FROM m_payroll.mod_payslips WHERE id = ANY($1) ORDER BY created_at"
    );
    let rows = sqlx::query_as::<_, PayslipRow>(&sql)
        .bind(&created_ids)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn list_rates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RateConfigView>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let configs = sqlx::query_as::<_, RateConfigRow>(
        r#"
        SELECT id, effective_from, effective_to, source, teaching_rate_minor, substitute_rate_minor,
               bpjs_kesehatan_employee_bp, bpjs_kesehatan_employer_bp, bpjs_kesehatan_cap_minor,
               bpjs_jht_employee_bp, bpjs_jht_employer_bp, bpjs_jp_employee_bp, bpjs_jp_employer_bp,
               bpjs_jp_cap_minor, bpjs_jkk_employer_bp, bpjs_jkm_employer_bp, default_ter_category,
               created_at
        FROM m_payroll.mod_payroll_rate_configs
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY effective_from DESC
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    let brackets = sqlx::query_as::<_, (Uuid, Uuid, String, i64, Option<i64>, i32)>(
        r#"
        SELECT id, config_id, category, lower_minor, upper_minor, rate_bp
        FROM m_payroll.mod_payroll_ter_brackets
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY category, lower_minor
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    let views = configs
        .into_iter()
        .map(|config| {
            let config_brackets = brackets
                .iter()
                .filter(|b| b.1 == config.id)
                .map(|b| TerBracketRow {
                    id: b.0,
                    category: b.2.clone(),
                    lower_minor: b.3,
                    upper_minor: b.4,
                    rate_bp: b.5,
                })
                .collect();
            RateConfigView {
                config,
                brackets: config_brackets,
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(views)))
}

/// H-04: set date-effective honorarium/BPJS/TER rates (K-21).
pub async fn create_rate(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RateConfigRequest>,
) -> Result<Json<ApiResponse<RateConfigView>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let effective_from = parse_optional_date(
        Some(&req.effective_from),
        "INVALID_EFFECTIVE_DATE",
        "Tanggal mulai harus YYYY-MM-DD.",
    )?
    .ok_or_else(|| {
        AppError::bad_request("INVALID_EFFECTIVE_DATE", "Tanggal mulai harus YYYY-MM-DD.")
    })?;
    let effective_to = parse_optional_date(
        req.effective_to.as_deref(),
        "INVALID_EFFECTIVE_DATE",
        "Tanggal akhir harus YYYY-MM-DD.",
    )?;
    if effective_to.is_some_and(|to| to < effective_from) {
        return Err(AppError::bad_request(
            "INVALID_EFFECTIVE_RANGE",
            "Tanggal akhir harus >= tanggal mulai.",
        ));
    }
    if req.source.trim().is_empty() {
        return Err(AppError::bad_request(
            "SOURCE_REQUIRED",
            "Sumber regulasi wajib diisi.",
        ));
    }
    let category = req
        .default_ter_category
        .as_deref()
        .unwrap_or("A")
        .trim()
        .to_uppercase();
    if !matches!(category.as_str(), "A" | "B" | "C") {
        return Err(AppError::bad_request(
            "INVALID_TER_CATEGORY",
            "Kategori TER harus A, B, atau C.",
        ));
    }
    let negative = req.teaching_rate_minor < 0
        || req.substitute_rate_minor < 0
        || req.bpjs_kesehatan_employee_bp < 0
        || req.bpjs_kesehatan_employer_bp < 0
        || req.bpjs_kesehatan_cap_minor < 0
        || req.bpjs_jht_employee_bp < 0
        || req.bpjs_jht_employer_bp < 0
        || req.bpjs_jp_employee_bp < 0
        || req.bpjs_jp_employer_bp < 0
        || req.bpjs_jp_cap_minor < 0
        || req.bpjs_jkk_employer_bp < 0
        || req.bpjs_jkm_employer_bp < 0;
    if negative {
        return Err(AppError::bad_request(
            "INVALID_RATE",
            "Tarif tidak boleh negatif.",
        ));
    }
    let mut seen = HashSet::new();
    let mut brackets = Vec::with_capacity(req.ter_brackets.len());
    for bracket in &req.ter_brackets {
        let bracket_category = bracket.category.trim().to_uppercase();
        if !matches!(bracket_category.as_str(), "A" | "B" | "C") {
            return Err(AppError::bad_request(
                "INVALID_TER_CATEGORY",
                "Kategori TER harus A, B, atau C.",
            ));
        }
        if bracket.lower_minor < 0 || bracket.rate_bp < 0 {
            return Err(AppError::bad_request(
                "INVALID_RATE",
                "Tarif tidak boleh negatif.",
            ));
        }
        if bracket
            .upper_minor
            .is_some_and(|upper| upper < bracket.lower_minor)
        {
            return Err(AppError::bad_request(
                "INVALID_TER_BRACKET",
                "Batas atas bracket harus >= batas bawah.",
            ));
        }
        if !seen.insert((bracket_category.clone(), bracket.lower_minor)) {
            return Err(AppError::bad_request(
                "DUPLICATE_TER_BRACKET",
                "Bracket TER untuk kategori dan batas bawah yang sama sudah ada.",
            ));
        }
        brackets.push((
            Uuid::now_v7(),
            bracket_category,
            bracket.lower_minor,
            bracket.upper_minor,
            bracket.rate_bp,
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_payroll.mod_payroll_rate_configs WHERE scope_type = $1 AND scope_id = $2 AND effective_from = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(effective_from)
    .fetch_optional(&mut *tx)
    .await?;
    if exists.is_some() {
        return Err(AppError::conflict(
            "RATE_EXISTS",
            None,
            "Tarif untuk tanggal mulai tersebut sudah ada.",
        ));
    }
    let id = Uuid::now_v7();
    let source = req.source.trim();
    let created_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        INSERT INTO m_payroll.mod_payroll_rate_configs
            (id, scope_type, scope_id, effective_from, effective_to, source,
             teaching_rate_minor, substitute_rate_minor,
             bpjs_kesehatan_employee_bp, bpjs_kesehatan_employer_bp, bpjs_kesehatan_cap_minor,
             bpjs_jht_employee_bp, bpjs_jht_employer_bp, bpjs_jp_employee_bp, bpjs_jp_employer_bp,
             bpjs_jp_cap_minor, bpjs_jkk_employer_bp, bpjs_jkm_employer_bp, default_ter_category)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        RETURNING created_at
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(effective_from)
    .bind(effective_to)
    .bind(source)
    .bind(req.teaching_rate_minor)
    .bind(req.substitute_rate_minor)
    .bind(req.bpjs_kesehatan_employee_bp)
    .bind(req.bpjs_kesehatan_employer_bp)
    .bind(req.bpjs_kesehatan_cap_minor)
    .bind(req.bpjs_jht_employee_bp)
    .bind(req.bpjs_jht_employer_bp)
    .bind(req.bpjs_jp_employee_bp)
    .bind(req.bpjs_jp_employer_bp)
    .bind(req.bpjs_jp_cap_minor)
    .bind(req.bpjs_jkk_employer_bp)
    .bind(req.bpjs_jkm_employer_bp)
    .bind(&category)
    .fetch_one(&mut *tx)
    .await?;
    let mut bracket_rows = Vec::with_capacity(brackets.len());
    for (bracket_id, bracket_category, lower, upper, rate_bp) in brackets {
        sqlx::query(
            r#"
            INSERT INTO m_payroll.mod_payroll_ter_brackets
                (id, scope_type, scope_id, config_id, category, lower_minor, upper_minor, rate_bp)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(bracket_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(&bracket_category)
        .bind(lower)
        .bind(upper)
        .bind(rate_bp)
        .execute(&mut *tx)
        .await?;
        bracket_rows.push(TerBracketRow {
            id: bracket_id,
            category: bracket_category,
            lower_minor: lower,
            upper_minor: upper,
            rate_bp,
        });
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(RateConfigView {
        config: RateConfigRow {
            id,
            effective_from,
            effective_to,
            source: source.to_string(),
            teaching_rate_minor: req.teaching_rate_minor,
            substitute_rate_minor: req.substitute_rate_minor,
            bpjs_kesehatan_employee_bp: req.bpjs_kesehatan_employee_bp,
            bpjs_kesehatan_employer_bp: req.bpjs_kesehatan_employer_bp,
            bpjs_kesehatan_cap_minor: req.bpjs_kesehatan_cap_minor,
            bpjs_jht_employee_bp: req.bpjs_jht_employee_bp,
            bpjs_jht_employer_bp: req.bpjs_jht_employer_bp,
            bpjs_jp_employee_bp: req.bpjs_jp_employee_bp,
            bpjs_jp_employer_bp: req.bpjs_jp_employer_bp,
            bpjs_jp_cap_minor: req.bpjs_jp_cap_minor,
            bpjs_jkk_employer_bp: req.bpjs_jkk_employer_bp,
            bpjs_jkm_employer_bp: req.bpjs_jkm_employer_bp,
            default_ter_category: category,
            created_at,
        },
        brackets: bracket_rows,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rates() -> RateSet {
        RateSet {
            config_id: Uuid::nil(),
            effective_from: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            effective_to: None,
            source: "uji".to_string(),
            teaching_rate_minor: 50_000,
            substitute_rate_minor: 75_000,
            bpjs_kesehatan_employee_bp: 100,
            bpjs_kesehatan_employer_bp: 400,
            bpjs_kesehatan_cap_minor: 12_000_000,
            bpjs_jht_employee_bp: 200,
            bpjs_jht_employer_bp: 370,
            bpjs_jp_employee_bp: 100,
            bpjs_jp_employer_bp: 200,
            bpjs_jp_cap_minor: 10_000_000,
            bpjs_jkk_employer_bp: 24,
            bpjs_jkm_employer_bp: 30,
            default_ter_category: "A".to_string(),
            ter_brackets: vec![
                TerBracketRate {
                    category: "A".to_string(),
                    lower_minor: 0,
                    upper_minor: Some(4_000_000),
                    rate_bp: 0,
                },
                TerBracketRate {
                    category: "A".to_string(),
                    lower_minor: 4_000_001,
                    upper_minor: None,
                    rate_bp: 50,
                },
            ],
        }
    }

    #[test]
    fn bpjs_and_ter_follow_reference_formula() {
        let rates = sample_rates();
        let pay = calculate_pay(4_000_000, 2, 1, 50_000, Some("A"), &rates);
        assert_eq!(pay.gross_minor, 4_225_000);
        assert_eq!(pay.employee_bpjs_minor, 167_000);
        assert_eq!(pay.employer_bpjs_minor, 427_520);
        assert_eq!(pay.pph21_minor, 20_875);
        assert_eq!(pay.net_minor, 4_037_125);
    }

    #[test]
    fn bpjs_caps_limb_kesehatan_and_jp() {
        let mut rates = sample_rates();
        rates.ter_brackets = vec![];
        let pay = calculate_pay(15_000_000, 0, 0, 0, Some("A"), &rates);
        // Kesehatan: 1% x 12jt = 120.000; JHT: 2% x 15jt = 300.000; JP: 1% x 10jt = 100.000.
        assert_eq!(pay.employee_bpjs_minor, 520_000);
        // Kesehatan 4% x 12jt + JHT 3,7% x 15jt + JP 2% x 10jt + JKK 0,24% + JKM 0,3%.
        assert_eq!(
            pay.employer_bpjs_minor,
            480_000 + 555_000 + 200_000 + 36_000 + 45_000
        );
        assert_eq!(pay.pph21_minor, 0);
    }

    #[test]
    fn net_pay_never_goes_negative() {
        let mut rates = sample_rates();
        rates.ter_brackets = vec![TerBracketRate {
            category: "A".to_string(),
            lower_minor: 0,
            upper_minor: None,
            rate_bp: 10_000,
        }];
        let pay = calculate_pay(100, 0, 0, 0, Some("A"), &rates);
        assert_eq!(pay.net_minor, 0);
    }

    #[test]
    fn period_parses_to_month_bounds() {
        let (start, end) = parse_period("2026-02").unwrap();
        assert_eq!(start, NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
        assert_eq!(end, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert!(parse_period("2026-13").is_err());
    }
}

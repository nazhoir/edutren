//! Agregasi beranda (`/api/v1/dashboard`).
//!
//! Sebelumnya beranda memanggil 9 endpoint daftar penuh (masing-masing hingga 200 baris)
//! hanya untuk beberapa bilangan; itu memperlambat muat pertama dan membebani DB.
//! Endpoint ini menghitung ringkasan di database dalam satu permintaan.
//!
//! Ditempatkan di gateway, bukan `postren-core`, karena membaca tabel modul — inti sudah
//! punya `cross_sql` beku dan tidak boleh bertambah (GUIDELINE §5.4).
use axum::{Json, Router, extract::State, routing::get};
use postren_core::middleware::AuthContext;
use postren_core::state::AppState;
use postren_shared::{ApiResponse, AppError};
use serde::Serialize;
use sqlx::Row;

/// Ringkasan satu ruang kerja; setiap bagian `None` bila modulnya tidak aktif.
#[derive(Debug, Default, Serialize)]
pub struct DashboardSummary {
    pub students: Option<StudentsSummary>,
    pub employees: Option<EmployeesSummary>,
    pub invoicing: Option<InvoicingSummary>,
    pub wallet: Option<WalletSummary>,
    pub approvals: Option<ApprovalsSummary>,
    pub letters: Option<LettersSummary>,
    pub leave: Option<LeaveSummary>,
}

#[derive(Debug, Default, Serialize)]
pub struct StudentsSummary {
    pub total: i64,
    pub active: i64,
    pub ppdb_submitted: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct EmployeesSummary {
    pub active: i64,
    pub pending_sk: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct InvoicingSummary {
    pub unpaid_count: i64,
    pub outstanding_minor: i64,
    pub by_status: Vec<StatusCount>,
}

#[derive(Debug, Default, Serialize)]
pub struct WalletSummary {
    pub balance_total_minor: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct ApprovalsSummary {
    pub pending: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct LettersSummary {
    pub open: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct LeaveSummary {
    pub pending: i64,
}

#[derive(Debug, Serialize)]
pub struct StatusCount {
    pub status: String,
    pub count: i64,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/dashboard", get(summary))
}

/// Hanya ringkasan angka; tidak ada baris mentah maupun kolom pribadi yang keluar.
pub async fn summary(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<DashboardSummary>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str().to_string();
    let mut out = DashboardSummary::default();

    if module_enabled(&state, &auth, "students").await? {
        let row = sqlx::query(
            "SELECT COUNT(*) AS total,
                    COUNT(*) FILTER (WHERE status IS NULL OR status = 'ACTIVE') AS active
             FROM m_students.mod_students WHERE scope_type = $1 AND scope_id = $2",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        let ppdb: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_students.ppdb_applications
             WHERE scope_type = $1 AND scope_id = $2 AND status = 'SUBMITTED'",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.students = Some(StudentsSummary {
            total: row.get("total"),
            active: row.get("active"),
            ppdb_submitted: ppdb,
        });
    }

    if module_enabled(&state, &auth, "employees").await? {
        let row = sqlx::query(
            "SELECT COUNT(*) FILTER (WHERE status IS NULL OR status = 'ACTIVE') AS active,
                    COUNT(*) FILTER (WHERE status = 'PENDING_SK') AS pending_sk
             FROM m_employees.mod_employees WHERE scope_type = $1 AND scope_id = $2",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.employees = Some(EmployeesSummary {
            active: row.get("active"),
            pending_sk: row.get("pending_sk"),
        });
    }

    if module_enabled(&state, &auth, "invoicing").await? {
        let rows = sqlx::query(
            "SELECT status, COUNT(*) AS count,
                    COALESCE(SUM(total_minor - paid_minor), 0) AS outstanding_minor
             FROM m_invoicing.mod_invoices
             WHERE scope_type = $1 AND scope_id = $2 AND status IN ('UNPAID', 'PARTIAL')
             GROUP BY status",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
        let mut summary = InvoicingSummary::default();
        for row in rows {
            let count: i64 = row.get("count");
            summary.unpaid_count += count;
            summary.outstanding_minor += row.get::<i64, _>("outstanding_minor");
            summary.by_status.push(StatusCount {
                status: row.get("status"),
                count,
            });
        }
        out.invoicing = Some(summary);
    }

    if module_enabled(&state, &auth, "wallet").await? {
        let total: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(balance_minor), 0) FROM m_wallet.mod_wallets
             WHERE scope_type = $1 AND scope_id = $2",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.wallet = Some(WalletSummary {
            balance_total_minor: total,
        });
    }

    if module_enabled(&state, &auth, "approvals").await? {
        let pending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_approvals.mod_approval_requests
             WHERE scope_type = $1 AND scope_id = $2 AND status = 'PENDING'",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.approvals = Some(ApprovalsSummary { pending });
    }

    if module_enabled(&state, &auth, "letters").await? {
        let open: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_letters.ltr_requests
             WHERE scope_type = $1 AND scope_id = $2 AND status IN ('SUBMITTED', 'PROCESSING')",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.letters = Some(LettersSummary { open });
    }

    if module_enabled(&state, &auth, "time_off").await? {
        let pending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_time_off.mod_leave_requests
             WHERE scope_type = $1 AND scope_id = $2 AND status = 'PENDING'",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        out.leave = Some(LeaveSummary { pending });
    }

    Ok(Json(ApiResponse::new(out)))
}

/// Modul aktif pada ruang kerja ini? Beranda tidak boleh menampilkan angka modul mati.
async fn module_enabled(
    state: &AppState,
    auth: &AuthContext,
    code: &str,
) -> Result<bool, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
             SELECT 1 FROM core_workspace_modules
             WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3
               AND is_enabled = TRUE
         )",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(code)
    .fetch_one(&state.pool)
    .await?)
}

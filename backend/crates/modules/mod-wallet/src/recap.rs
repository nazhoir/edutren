//! What each institution received and gave out for the shared wallets in one month.
//!
//! Money put in at one institution can be spent at another, while both keep their own books. The
//! difference is what an institution holds for the others, or gets back from them.
use axum::{
    Json,
    extract::{Query, State},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::{
    db::begin_system_tx,
    middleware::AuthContext,
    permissions::{Permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RecapQuery {
    /// `YYYY-MM`; empty means this month.
    pub month: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RecapRow {
    /// `null` for the Foundation's own office.
    pub institution_id: Option<Uuid>,
    pub institution_name: Option<String>,
    pub topup_minor: i64,
    /// Sales, invoices, and cash withdrawals.
    pub spent_minor: i64,
    pub refund_minor: i64,
    /// Received minus given out: above zero is money held for other institutions.
    pub difference_minor: i64,
}

#[derive(Debug, Serialize)]
pub struct Recap {
    pub month: String,
    /// Balance of all wallets now, savings included.
    pub balance_minor: i64,
    pub wallet_count: i64,
    pub rows: Vec<RecapRow>,
}

fn month_start(month: Option<&str>) -> Result<NaiveDate, AppError> {
    match month.map(str::trim).filter(|month| !month.is_empty()) {
        Some(month) => NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
            .map_err(|_| AppError::bad_request("INVALID_MONTH", "Bulan harus berformat YYYY-MM.")),
        None => {
            let today = edutren_core::input::today();
            Ok(today.with_day(1).unwrap_or(today))
        }
    }
}

/// `GET /wallet/recap`: the Foundation sees every institution, an institution only itself.
pub async fn show_recap(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<RecapQuery>,
) -> Result<Json<ApiResponse<Recap>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.shared_scope()?;
    let month = month_start(query.month.as_deref())?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let (balance_minor, wallet_count): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(w.balance_minor + COALESCE(s.saved_minor, 0)), 0)::bigint,
                COUNT(*)
         FROM m_wallet.mod_wallets w
         LEFT JOIN (SELECT wallet_id, SUM(saved_minor)::bigint AS saved_minor
                    FROM m_wallet.mod_savings GROUP BY wallet_id) s ON s.wallet_id = w.id
         WHERE w.scope_type = $1 AND w.scope_id = $2",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    // Moves between a wallet and its own savings are not money received or given out.
    let rows = sqlx::query_as(
        "SELECT institution_id, institution_name, topup_minor, spent_minor, refund_minor,
                topup_minor - spent_minor + refund_minor AS difference_minor
         FROM (
             SELECT t.institution_id, i.name AS institution_name,
                    COALESCE(SUM(t.amount_minor) FILTER (WHERE t.tx_type = 'TOPUP'), 0)::bigint
                        AS topup_minor,
                    COALESCE(SUM(t.amount_minor) FILTER (WHERE t.tx_type = 'DEBIT'), 0)::bigint
                        AS spent_minor,
                    COALESCE(SUM(t.amount_minor) FILTER (WHERE t.tx_type = 'REVERSAL'), 0)::bigint
                        AS refund_minor
             FROM m_wallet.mod_wallet_transactions t
             JOIN m_wallet.mod_wallets w ON w.id = t.wallet_id
             LEFT JOIN core_institutions i ON i.id = t.institution_id
             WHERE w.scope_type = $1 AND w.scope_id = $2
               AND t.tx_type IN ('TOPUP', 'DEBIT', 'REVERSAL')
               AND COALESCE(t.reference, '') NOT IN ('SAVINGS', 'SAVINGS_WITHDRAWAL')
               AND t.created_at >= $3::timestamp AT TIME ZONE 'Asia/Jakarta'
               AND t.created_at < ($3::timestamp + INTERVAL '1 month') AT TIME ZONE 'Asia/Jakarta'
               AND ($4::uuid IS NULL OR t.institution_id = $4)
             GROUP BY t.institution_id, i.name
         ) moved
         ORDER BY institution_name NULLS FIRST, institution_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(month)
    .bind(auth.institution_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(Recap {
        month: month.format("%Y-%m").to_string(),
        balance_minor,
        wallet_count,
        rows,
    })))
}

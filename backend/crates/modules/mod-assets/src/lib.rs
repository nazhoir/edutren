use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{Datelike, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub asset_code: String,
    pub name: String,
    pub purchase_minor: i64,
    pub useful_life_months: i32,
    pub acquired_at: String,
}

#[derive(Debug, Deserialize)]
pub struct TicketRequest {
    pub note: String,
}

#[derive(Debug, Deserialize)]
pub struct LoanRequest {
    pub borrower: String,
    pub due_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssetRow {
    pub id: Uuid,
    pub asset_code: String,
    pub name: String,
    pub purchase_minor: i64,
    pub useful_life_months: i32,
    pub acquired_at: chrono::NaiveDate,
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create_asset))
        .route("/{id}/depreciation", get(depreciation))
        .route("/{id}/tickets", post(create_ticket))
        .route("/{id}/loans", post(create_loan))
        .route("/loans/{id}/return", post(return_loan))
}

/// Straight-line depreciation in minor units, clamped to zero.
pub fn monthly_depreciation(purchase_minor: i64, life_months: i32) -> i64 {
    if life_months <= 0 {
        return 0;
    }
    purchase_minor / i64::from(life_months)
}

pub fn book_value(purchase_minor: i64, life_months: i32, elapsed_months: i32) -> i64 {
    let monthly = monthly_depreciation(purchase_minor, life_months);
    (purchase_minor - monthly * i64::from(elapsed_months.max(0))).max(0)
}

fn months_since(acquired: chrono::NaiveDate) -> i32 {
    let now = Utc::now().date_naive();
    (now.year() - acquired.year()) * 12 + now.month() as i32 - acquired.month() as i32
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<AssetRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::AssetManage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, AssetRow>(
        r#"
        SELECT id, asset_code, name, purchase_minor, useful_life_months, acquired_at, status
        FROM m_assets.mod_assets WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (asset_code, id) > (
              SELECT asset_code, id FROM m_assets.mod_assets WHERE id = $3))
        ORDER BY asset_code, id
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

async fn fetch_asset(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<AssetRow, AppError> {
    sqlx::query_as::<_, AssetRow>(
        r#"
        SELECT id, asset_code, name, purchase_minor, useful_life_months, acquired_at, status
        FROM m_assets.mod_assets WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("ASSET_NOT_FOUND", "Aset tidak ditemukan."))
}

pub async fn create_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<AssetRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.asset_code.trim().is_empty()
        || req.name.trim().is_empty()
        || req.purchase_minor < 0
        || req.useful_life_months <= 0
    {
        return Err(AppError::bad_request(
            "ASSET_INCOMPLETE",
            "Kode, nama, nilai, dan umur pakai aset wajib valid.",
        ));
    }
    let acquired = chrono::NaiveDate::parse_from_str(req.acquired_at.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        r#"
        INSERT INTO m_assets.mod_assets
            (id, scope_type, scope_id, asset_code, name, purchase_minor, useful_life_months, acquired_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, asset_code) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.asset_code.trim().to_uppercase())
    .bind(req.name.trim())
    .bind(req.purchase_minor)
    .bind(req.useful_life_months)
    .bind(acquired)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ASSET_CODE_EXISTS",
            None,
            "Kode aset sudah ada.",
        ));
    }
    fetch_asset(&state, id, scope_type.as_str(), scope_id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

pub async fn depreciation(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::AssetManage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let asset = fetch_asset(&state, id, scope_type.as_str(), scope_id).await?;
    let elapsed = months_since(asset.acquired_at);
    Ok(Json(ApiResponse::new(serde_json::json!({
        "monthly_depreciation_minor": monthly_depreciation(asset.purchase_minor, asset.useful_life_months),
        "elapsed_months": elapsed,
        "book_value_minor": book_value(asset.purchase_minor, asset.useful_life_months, elapsed)
    }))))
}

pub async fn create_ticket(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TicketRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.note.trim().is_empty() {
        return Err(AppError::bad_request(
            "NOTE_REQUIRED",
            "Catatan kerusakan wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    fetch_asset(&state, id, scope_type.as_str(), scope_id).await?;
    let ticket_id = Uuid::now_v7();
    sqlx::query("INSERT INTO m_assets.mod_asset_tickets (id, asset_id, note) VALUES ($1, $2, $3)")
        .bind(ticket_id)
        .bind(id)
        .bind(req.note.trim())
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "ticket_id": ticket_id }),
    )))
}

pub async fn create_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LoanRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.borrower.trim().is_empty() {
        return Err(AppError::bad_request(
            "BORROWER_REQUIRED",
            "Peminjam wajib diisi.",
        ));
    }
    let due = chrono::NaiveDate::parse_from_str(req.due_at.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let asset = fetch_asset(&state, id, scope_type.as_str(), scope_id).await?;
    if asset.status == "DISPOSED" {
        return Err(AppError::bad_request(
            "ASSET_DISPOSED",
            "Aset sudah dihapus.",
        ));
    }
    let loan_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_assets.mod_asset_loans (id, asset_id, borrower, due_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(loan_id)
    .bind(id)
    .bind(req.borrower.trim())
    .bind(due)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "loan_id": loan_id }),
    )))
}

pub async fn return_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let result = sqlx::query(
        r#"
        UPDATE m_assets.mod_asset_loans l SET returned_at = CURRENT_DATE
        WHERE l.id = $1 AND l.returned_at IS NULL
          AND EXISTS (
              SELECT 1 FROM m_assets.mod_assets a
              WHERE a.id = l.asset_id AND a.scope_type = $2 AND a.scope_id = $3
          )
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "LOAN_NOT_FOUND",
            "Peminjaman tidak ditemukan.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "returned": true }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depreciation_is_straight_line() {
        assert_eq!(monthly_depreciation(1_200_000, 12), 100_000);
    }

    #[test]
    fn book_value_never_goes_negative() {
        assert_eq!(book_value(1_200_000, 12, 12), 0);
        assert_eq!(book_value(1_200_000, 12, 24), 0);
        assert_eq!(book_value(1_200_000, 12, 3), 900_000);
    }

    #[test]
    fn zero_life_has_no_depreciation() {
        assert_eq!(monthly_depreciation(1_000, 0), 0);
    }
}

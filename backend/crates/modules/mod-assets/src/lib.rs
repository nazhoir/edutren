use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::Datelike;
use edutren_core::input::{field_error, one_of, required_text, today};
use edutren_core::permissions::{Permission, require_any_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::numbering::{CodeList, next_code};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, KeysetQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// Left empty, the next code of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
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

const ASSET_CODES: CodeList = CodeList {
    table: "m_assets.mod_assets",
    column: "asset_code",
    prefix: "AST",
    digits: 4,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create_asset))
        .route("/{id}/depreciation", get(depreciation))
        .route("/{id}/tickets", post(create_ticket))
        .route("/{id}/loans", post(create_loan))
        .route("/{id}/dispose", post(dispose_asset))
        .route("/tickets/{id}/status", post(set_ticket_status))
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
    let now = edutren_core::input::today();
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
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    if req.name.trim().is_empty() || req.purchase_minor < 0 || req.useful_life_months <= 0 {
        return Err(AppError::bad_request(
            "ASSET_INCOMPLETE",
            "Nama, nilai, dan umur pakai aset wajib valid.",
        ));
    }
    let acquired = chrono::NaiveDate::parse_from_str(req.acquired_at.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let asset_code = match req.asset_code.trim() {
        "" => next_code(&mut tx, &ASSET_CODES, scope_type.as_str(), scope_id).await?,
        typed => typed.to_uppercase(),
    };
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
    .bind(&asset_code)
    .bind(req.name.trim())
    .bind(req.purchase_minor)
    .bind(req.useful_life_months)
    .bind(acquired)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ASSET_CODE_EXISTS",
            None,
            "Kode aset sudah ada.",
        ));
    }
    audit(
        &mut tx,
        &auth,
        "mod_assets",
        id,
        "ASSET_REGISTERED",
        serde_json::json!({ "asset_code": asset_code, "name": req.name.trim() }),
    )
    .await?;
    tx.commit().await?;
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

#[derive(Debug, Deserialize)]
pub struct TicketStatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct DisposeRequest {
    pub reason: String,
}

/// The asset, locked, so two people cannot lend or write off the same item at once.
async fn lock_asset(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
) -> Result<String, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_assets.mod_assets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    let status =
        status.ok_or_else(|| AppError::not_found("ASSET_NOT_FOUND", "Aset tidak ditemukan."))?;
    if status == "DISPOSED" {
        return Err(AppError::conflict(
            "ASSET_DISPOSED",
            None,
            "Aset ini sudah dihapuskan dari daftar.",
        ));
    }
    Ok(status)
}

async fn set_asset_status(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    status: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_assets.mod_assets SET status = $4
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(status)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    entity_table: &'static str,
    entity_id: Uuid,
    action: &'static str,
    after_state: serde_json::Value,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table,
            entity_id,
            action,
            before_state: None,
            after_state: Some(after_state),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

/// A damage report marks the asset as damaged until its last ticket is closed.
pub async fn create_ticket(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TicketRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    let note = required_text(&req.note, "note", 2000)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_asset(&mut tx, &auth, id).await?;
    let ticket_id = Uuid::now_v7();
    sqlx::query("INSERT INTO m_assets.mod_asset_tickets (id, asset_id, note) VALUES ($1, $2, $3)")
        .bind(ticket_id)
        .bind(id)
        .bind(&note)
        .execute(&mut *tx)
        .await?;
    set_asset_status(&mut tx, &auth, id, "DAMAGED").await?;
    audit(
        &mut tx,
        &auth,
        "mod_asset_tickets",
        ticket_id,
        "ASSET_TICKET_OPENED",
        serde_json::json!({ "asset_id": id, "note": note }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "ticket_id": ticket_id }),
    )))
}

pub async fn set_ticket_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TicketStatusRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    let status = one_of(&req.status, "status", &["OPEN", "IN_PROGRESS", "CLOSED"])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let asset_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT t.asset_id FROM m_assets.mod_asset_tickets t
         JOIN m_assets.mod_assets a ON a.id = t.asset_id
         WHERE t.id = $1 AND a.scope_type = $2 AND a.scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let asset_id = asset_id
        .ok_or_else(|| AppError::not_found("ASSET_TICKET_NOT_FOUND", "Tiket tidak ditemukan."))?;
    lock_asset(&mut tx, &auth, asset_id).await?;
    sqlx::query("UPDATE m_assets.mod_asset_tickets SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(status)
        .execute(&mut *tx)
        .await?;
    let asset_status: String = sqlx::query_scalar(
        "UPDATE m_assets.mod_assets a SET status = CASE WHEN EXISTS (
                SELECT 1 FROM m_assets.mod_asset_tickets t
                WHERE t.asset_id = a.id AND t.status <> 'CLOSED'
            ) THEN 'DAMAGED' ELSE 'IN_USE' END
         WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3 RETURNING a.status",
    )
    .bind(asset_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "mod_asset_tickets",
        id,
        "ASSET_TICKET_STATUS",
        serde_json::json!({ "status": status, "asset_status": asset_status }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "status": status, "asset_status": asset_status }),
    )))
}

pub async fn create_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LoanRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    let borrower = required_text(&req.borrower, "borrower", 160)?;
    let due = chrono::NaiveDate::parse_from_str(req.due_at.trim(), "%Y-%m-%d")
        .map_err(|_| field_error("due_at", "INVALID_DATE", "Tanggal harus YYYY-MM-DD."))?;
    if due < today() {
        return Err(field_error(
            "due_at",
            "ASSET_LOAN_DUE_PAST",
            "Jatuh tempo kembali tidak boleh sebelum hari ini.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if lock_asset(&mut tx, &auth, id).await? == "DAMAGED" {
        return Err(AppError::conflict(
            "ASSET_DAMAGED",
            None,
            "Aset ini masih rusak. Tutup tiket kerusakannya sebelum dipinjamkan.",
        ));
    }
    let holder: Option<String> = sqlx::query_scalar(
        "SELECT borrower FROM m_assets.mod_asset_loans
         WHERE asset_id = $1 AND returned_at IS NULL LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(holder) = holder {
        return Err(AppError::conflict(
            "ASSET_ON_LOAN",
            None,
            format!("Aset ini masih dipinjam {holder}. Catat pengembaliannya dulu."),
        ));
    }
    let loan_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_assets.mod_asset_loans (id, asset_id, borrower, due_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(loan_id)
    .bind(id)
    .bind(&borrower)
    .bind(due)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "mod_asset_loans",
        loan_id,
        "ASSET_LOANED",
        serde_json::json!({ "asset_id": id, "borrower": borrower, "due_at": due }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "loan_id": loan_id }),
    )))
}

pub async fn return_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        UPDATE m_assets.mod_asset_loans l SET returned_at = $4, status = 'RETURNED'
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
    .bind(today())
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "LOAN_NOT_FOUND",
            "Peminjaman tidak ditemukan atau sudah dikembalikan.",
        ));
    }
    audit(
        &mut tx,
        &auth,
        "mod_asset_loans",
        id,
        "ASSET_RETURNED",
        serde_json::json!({ "returned_at": today() }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "returned": true }),
    )))
}

/// Write the asset off: it stays on the list for the record, no longer depreciates, and cannot be
/// lent or repaired.
pub async fn dispose_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DisposeRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_any_permission(&auth, &[Permission::FinanceWrite, Permission::AssetManage])?;
    let reason = required_text(&req.reason, "reason", 500)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    lock_asset(&mut tx, &auth, id).await?;
    let on_loan: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_assets.mod_asset_loans
                        WHERE asset_id = $1 AND returned_at IS NULL)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if on_loan {
        return Err(AppError::conflict(
            "ASSET_ON_LOAN",
            None,
            "Aset ini masih dipinjam. Catat pengembaliannya sebelum menghapuskan.",
        ));
    }
    set_asset_status(&mut tx, &auth, id, "DISPOSED").await?;
    sqlx::query(
        "UPDATE m_assets.mod_asset_tickets SET status = 'CLOSED'
         WHERE asset_id = $1 AND status <> 'CLOSED'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "mod_assets",
        id,
        "ASSET_DISPOSED",
        serde_json::json!({ "status": "DISPOSED", "reason": reason }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "status": "DISPOSED" }),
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

pub mod store;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, require_read_permission,
};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, ModuleCode, SequenceNumberEngine,
};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct SaleItem {
    pub item_id: Option<Uuid>,
    pub item_name: Option<String>,
    pub quantity: i64,
    /// Only set by `StoreManage` permission holders as a price override.
    #[serde(default)]
    pub price_minor: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SaleRequest {
    pub items: Vec<SaleItem>,
    pub payment_method: String,
    pub client_nonce: String,
    pub wallet_id: Option<Uuid>,
    pub card_uid: Option<String>,
    #[serde(alias = "fingerprint_id")]
    pub fingerprint_template: Option<String>,
    pub pin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VoidRequest {
    pub reason: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SaleRow {
    pub id: Uuid,
    pub sale_number: String,
    pub payment_method: String,
    pub total_minor: i64,
    pub client_nonce: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

struct ResolvedItem {
    item_id: Option<Uuid>,
    item_name: String,
    quantity: i64,
    price_minor: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create_sale))
        .route("/{id}/void", post(request_void))
        .merge(store::router())
}

fn valid_method(method: &str) -> bool {
    matches!(
        method.to_uppercase().as_str(),
        "CASH" | "QRIS" | "WALLET_CARD" | "WALLET_FINGERPRINT"
    )
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SaleRow>>, AppError> {
    require_read_permission(
        &auth,
        &[
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::FinanceRead,
        ],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SaleRow>(
        r#"
        SELECT id, sale_number, payment_method, total_minor, client_nonce, status, created_at
        FROM m_pos.mod_pos_sales WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_pos.mod_pos_sales WHERE id = $3))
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

pub async fn create_sale(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SaleRequest>,
) -> Result<Json<ApiResponse<SaleRow>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::FinanceWrite,
        ],
    )?;
    if req.items.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_SALE",
            "Penjualan harus punya item.",
        ));
    }
    if req
        .items
        .iter()
        .any(|item| item.quantity <= 0 || item.price_minor.is_some_and(|price| price < 0))
    {
        return Err(AppError::bad_request(
            "INVALID_SALE_ITEM",
            "Jumlah dan harga item tidak valid.",
        ));
    }
    let method = req.payment_method.trim().to_uppercase();
    if !valid_method(&method) {
        return Err(AppError::bad_request(
            "INVALID_PAYMENT_METHOD",
            "Metode harus CASH, QRIS, WALLET_CARD, atau WALLET_FINGERPRINT.",
        ));
    }
    if req.client_nonce.trim().is_empty() {
        return Err(AppError::bad_request(
            "NONCE_REQUIRED",
            "client_nonce wajib diisi untuk antrean offline.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let duplicate: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_pos.mod_pos_sales WHERE scope_id = $1 AND client_nonce = $2",
    )
    .bind(scope_id)
    .bind(req.client_nonce.trim())
    .fetch_optional(&state.pool)
    .await?;
    if duplicate.is_some() {
        return Err(AppError::conflict(
            "DUPLICATE_SALE",
            None,
            "Transaksi dengan nonce ini sudah tercatat.",
        ));
    }

    let inventory_enabled = state
        .modules
        .is_enabled(scope_type, scope_id, ModuleCode::Inventory)
        .await?;
    // The price comes from the item master; an override needs the store manager permission.
    if inventory_enabled && req.items.iter().any(|item| item.price_minor.is_some()) {
        require_permission(&auth, Permission::StoreManage)?;
    }

    let id = Uuid::now_v7();
    // One transaction covers price lookup, wallet debit, stock cut, sale rows
    // and journal posting: a failure rolls everything back (NFR-INT-02).
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    let mut resolved = Vec::with_capacity(req.items.len());
    for item in &req.items {
        if inventory_enabled {
            let item_id = item.item_id.ok_or_else(|| {
                AppError::bad_request("ITEM_REQUIRED", "item_id wajib diisi saat Inventory aktif.")
            })?;
            let (name, master_price) =
                mod_inventory::item_price_tx(&mut tx, &auth, item_id).await?;
            resolved.push(ResolvedItem {
                item_id: Some(item_id),
                item_name: name,
                quantity: item.quantity,
                price_minor: item.price_minor.unwrap_or(master_price),
            });
        } else {
            let name = item
                .item_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .ok_or_else(|| {
                    AppError::bad_request(
                        "ITEM_NAME_REQUIRED",
                        "item_name wajib diisi saat Inventory tidak aktif.",
                    )
                })?;
            let price = item.price_minor.ok_or_else(|| {
                AppError::bad_request(
                    "PRICE_REQUIRED",
                    "price_minor wajib diisi saat Inventory tidak aktif.",
                )
            })?;
            resolved.push(ResolvedItem {
                item_id: None,
                item_name: name.to_string(),
                quantity: item.quantity,
                price_minor: price,
            });
        }
    }
    let total = resolved.iter().try_fold(0i64, |acc, item| {
        item.quantity
            .checked_mul(item.price_minor)
            .and_then(|line| acc.checked_add(line))
            .ok_or_else(|| {
                AppError::bad_request("INVALID_SALE_ITEM", "Total penjualan tidak valid.")
            })
    })?;

    let wallet_id = if method.starts_with("WALLET_") {
        let wallet_id = req.wallet_id.ok_or_else(|| {
            AppError::bad_request("WALLET_REQUIRED", "Pembayaran dompet memerlukan wallet_id.")
        })?;
        let (card_uid, fingerprint) = if method == "WALLET_CARD" {
            let card_uid = req.card_uid.as_deref().ok_or_else(|| {
                AppError::bad_request("CARD_REQUIRED", "Pembayaran kartu memerlukan card_uid.")
            })?;
            (Some(card_uid), None)
        } else {
            let template = req.fingerprint_template.as_deref().ok_or_else(|| {
                AppError::bad_request(
                    "FINGERPRINT_REQUIRED",
                    "Pembayaran sidik jari memerlukan fingerprint_id dari perangkat.",
                )
            })?;
            (None, Some(template))
        };
        mod_wallet::pos_debit_tx(
            &mut tx,
            &state,
            &auth,
            wallet_id,
            total,
            card_uid,
            fingerprint,
            req.pin.as_deref(),
        )
        .await?;
        Some(wallet_id)
    } else {
        None
    };

    let sale_number =
        SequenceNumberEngine::next_formatted(&mut tx, scope_id, "pos_sale", "POS").await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_pos.mod_pos_sales
            (id, scope_type, scope_id, sale_number, payment_method, total_minor, client_nonce,
             wallet_id, synced_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
        ON CONFLICT (scope_id, client_nonce) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&sale_number)
    .bind(&method)
    .bind(total)
    .bind(req.client_nonce.trim())
    .bind(wallet_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "DUPLICATE_SALE",
            None,
            "Transaksi dengan nonce ini sudah tercatat.",
        ));
    }

    for item in &resolved {
        if inventory_enabled {
            let item_id = item.item_id.unwrap_or_default();
            mod_inventory::deduct_stock_tx(&mut tx, &auth, item_id, item.quantity).await?;
        }
        sqlx::query(
            "INSERT INTO m_pos.mod_pos_sale_items (id, sale_id, item_id, item_name, quantity, price_minor) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(item.item_id)
        .bind(&item.item_name)
        .bind(item.quantity)
        .bind(item.price_minor)
        .execute(&mut *tx)
        .await?;
    }

    // A POS sale produces one balanced journal entry.
    let debit_account = if method.starts_with("WALLET_") {
        "WALLET_LIABILITY"
    } else {
        "CASH"
    };
    edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        "pos_sale",
        id,
        &format!("Penjualan POS {sale_number}"),
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: debit_account,
                debit_minor: total,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "REVENUE",
                debit_minor: 0,
                credit_minor: total,
            },
        ],
    )
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, SaleRow>(
        r#"
        SELECT id, sale_number, payment_method, total_minor, client_nonce, status, created_at
        FROM m_pos.mod_pos_sales
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Requests a sale void; stock, wallet, and journal are reversed
/// after approval (`apply_void_decision`).
pub async fn request_void(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<VoidRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(AppError::bad_request(
            "REASON_REQUIRED",
            "Alasan pembatalan wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sale: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT status, total_minor, sale_number FROM m_pos.mod_pos_sales
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (status, total_minor, _) =
        sale.ok_or_else(|| AppError::not_found("SALE_NOT_FOUND", "Penjualan tidak ditemukan."))?;
    if status != "COMPLETED" {
        return Err(AppError::conflict(
            "SALE_NOT_VOIDABLE",
            None,
            "Penjualan ini tidak dapat dibatalkan.",
        ));
    }
    let request_id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let pending: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_pos.mod_pos_void_requests
         WHERE sale_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING' LIMIT 1",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if pending.is_some() {
        return Err(AppError::conflict(
            "VOID_PENDING",
            None,
            "Penjualan ini masih punya permintaan void yang menunggu keputusan.",
        ));
    }
    let inserted = sqlx::query(
        "INSERT INTO m_pos.mod_pos_void_requests
            (id, scope_type, scope_id, sale_id, reason, requested_by_user_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (sale_id) WHERE status = 'PENDING' DO NOTHING",
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(reason)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "VOID_PENDING",
            None,
            "Penjualan ini masih punya permintaan void yang menunggu keputusan.",
        ));
    }
    tx.commit().await?;
    let approval_id = match mod_approvals::issue_request_with_category(
        &state,
        &auth,
        "pos",
        request_id,
        "VOID",
        None,
        Some(total_minor),
    )
    .await
    {
        Ok(approval_id) => approval_id,
        Err(error) => {
            // Do not leave an orphaned PENDING request that blocks a later void.
            let _ = sqlx::query(
                "DELETE FROM m_pos.mod_pos_void_requests
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING'",
            )
            .bind(request_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&state.pool)
            .await;
            return Err(error);
        }
    };
    sqlx::query(
        "UPDATE m_pos.mod_pos_void_requests SET approval_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(approval_id)
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "void_request_id": request_id,
        "status": "PENDING",
    }))))
}

#[derive(FromRow)]
struct VoidSaleRow {
    sale_id: Uuid,
    status: String,
    reason: String,
    sale_status: String,
    total_minor: i64,
    payment_method: String,
    wallet_id: Option<Uuid>,
}

/// Applies a POS void approval decision atomically (one transaction):
/// stock is returned, the wallet balance is returned, the sales journal entry is reversed.
pub async fn apply_void_decision(
    state: &AppState,
    auth: &AuthContext,
    request_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Option<VoidSaleRow> = sqlx::query_as(
        r#"
        SELECT v.sale_id, v.status, v.reason, s.status AS sale_status,
               s.total_minor, s.payment_method, s.wallet_id
        FROM m_pos.mod_pos_void_requests v
        JOIN m_pos.mod_pos_sales s ON s.id = v.sale_id
        WHERE v.id = $1 AND v.scope_type = $2 AND v.scope_id = $3
        FOR UPDATE OF v, s
        "#,
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(VoidSaleRow {
        sale_id,
        status: request_status,
        reason,
        sale_status,
        total_minor,
        payment_method: method,
        wallet_id,
    }) = row
    else {
        return Ok(false);
    };
    if request_status != "PENDING" {
        return Ok(false);
    }
    if decision == "REJECTED" {
        sqlx::query(
            "UPDATE m_pos.mod_pos_void_requests SET status = 'REJECTED'
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(request_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(true);
    }
    if sale_status != "COMPLETED" {
        return Err(AppError::conflict(
            "SALE_NOT_VOIDABLE",
            None,
            "Penjualan ini sudah tidak berstatus selesai.",
        ));
    }

    let items: Vec<(Option<Uuid>, i64)> =
        sqlx::query_as("SELECT item_id, quantity FROM m_pos.mod_pos_sale_items WHERE sale_id = $1")
            .bind(sale_id)
            .fetch_all(&mut *tx)
            .await?;
    for (item_id, quantity) in items {
        if let Some(item_id) = item_id {
            mod_inventory::restore_stock_tx(&mut tx, auth, item_id, quantity).await?;
        }
    }
    if method.starts_with("WALLET_") {
        let wallet_id = wallet_id.ok_or_else(|| {
            AppError::conflict(
                "WALLET_MISSING",
                None,
                "Dompet pembayaran penjualan ini tidak tercatat.",
            )
        })?;
        mod_wallet::refund_tx(
            &mut tx,
            auth,
            wallet_id,
            total_minor,
            &format!("POS_VOID:{sale_id}"),
        )
        .await?;
    }
    sqlx::query(
        "UPDATE m_pos.mod_pos_sales
         SET status = 'VOIDED', voided_at = NOW(), void_reason = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(&reason)
    .bind(sale_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    edutren_shared::journal::reverse_source_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        "pos_sale",
        sale_id,
        &format!("Pembatalan penjualan POS {sale_id}"),
    )
    .await?;
    sqlx::query(
        "UPDATE m_pos.mod_pos_void_requests SET status = 'APPLIED', applied_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_pos_sales",
            entity_id: sale_id,
            action: "POS_SALE_VOIDED",
            before_state: Some(serde_json::json!({ "status": "COMPLETED" })),
            after_state: Some(serde_json::json!({
                "status": "VOIDED",
                "reason": reason,
                "total_minor": total_minor,
            })),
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
    fn payment_methods_are_explicit() {
        assert!(valid_method("cash"));
        assert!(valid_method("wallet_card"));
        assert!(!valid_method("coin"));
    }

    #[test]
    fn client_price_is_optional_for_master_pricing() {
        let item: SaleItem = serde_json::from_str(r#"{"quantity":2}"#).unwrap();
        assert!(item.price_minor.is_none());
    }
}

use axum::{Json, Router, extract::State, routing::get};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, ModuleCode, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct SaleItem {
    pub item_id: Option<Uuid>,
    pub item_name: Option<String>,
    pub quantity: i64,
    pub price_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct SaleRequest {
    pub items: Vec<SaleItem>,
    pub payment_method: String,
    pub client_nonce: String,
    pub wallet_id: Option<Uuid>,
    pub card_uid: Option<String>,
    pub fingerprint_template: Option<String>,
    pub pin: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SaleRow {
    pub id: Uuid,
    pub sale_number: String,
    pub payment_method: String,
    pub total_minor: i64,
    pub client_nonce: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(list).post(create_sale))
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
) -> Result<Json<ApiResponse<Vec<SaleRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, SaleRow>(
        r#"
        SELECT id, sale_number, payment_method, total_minor, client_nonce, created_at
        FROM mod_pos_sales WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_sale(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SaleRequest>,
) -> Result<Json<ApiResponse<SaleRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.items.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_SALE",
            "Penjualan harus punya item.",
        ));
    }
    if req
        .items
        .iter()
        .any(|item| item.quantity <= 0 || item.price_minor < 0)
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
        "SELECT id FROM mod_pos_sales WHERE scope_id = $1 AND client_nonce = $2",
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

    let total: i64 = req.items.iter().map(|i| i.quantity * i.price_minor).sum();
    let id = Uuid::now_v7();
    // One transaction covers wallet debit, stock cut and sale rows: a failed stock
    // check rolls the wallet back too (NFR-INT-02, TC-FIN-01).
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    if method.starts_with("WALLET_") {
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
                    "Pembayaran sidik jari memerlukan fingerprint_template.",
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
    }

    let sale_number =
        SequenceNumberEngine::next_formatted(&mut tx, scope_id, "pos_sale", "POS").await?;
    sqlx::query(
        r#"
        INSERT INTO mod_pos_sales
            (id, scope_type, scope_id, sale_number, payment_method, total_minor, client_nonce, synced_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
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
    .execute(&mut *tx)
    .await?;

    // POS keeps working when Inventory is off (BR-OPS-01, TC-OPS-02).
    let inventory_enabled = state
        .modules
        .is_enabled(scope_type, scope_id, ModuleCode::Inventory)
        .await?;

    for item in &req.items {
        let item_id = if inventory_enabled {
            item.item_id
        } else {
            None
        };
        if inventory_enabled {
            let item_id = item_id.ok_or_else(|| {
                AppError::bad_request("ITEM_REQUIRED", "item_id wajib diisi saat Inventory aktif.")
            })?;
            mod_inventory::deduct_stock_tx(&mut tx, &auth, item_id, item.quantity).await?;
        } else if item
            .item_name
            .as_deref()
            .is_none_or(|n| n.trim().is_empty())
        {
            return Err(AppError::bad_request(
                "ITEM_NAME_REQUIRED",
                "item_name wajib diisi saat Inventory tidak aktif.",
            ));
        }
        sqlx::query(
            "INSERT INTO mod_pos_sale_items (id, sale_id, item_id, item_name, quantity, price_minor) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(item_id)
        .bind(item.item_name.as_deref().map(str::trim))
        .bind(item.quantity)
        .bind(item.price_minor)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let row = sqlx::query_as::<_, SaleRow>(
        r#"
        SELECT id, sale_number, payment_method, total_minor, client_nonce, created_at
        FROM mod_pos_sales WHERE id = $1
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
    fn total_multiplies_quantity_and_price() {
        let items = [
            SaleItem {
                item_id: Some(Uuid::now_v7()),
                item_name: None,
                quantity: 2,
                price_minor: 5_000,
            },
            SaleItem {
                item_id: Some(Uuid::now_v7()),
                item_name: None,
                quantity: 1,
                price_minor: 7_500,
            },
        ];
        let total: i64 = items.iter().map(|i| i.quantity * i.price_minor).sum();
        assert_eq!(total, 17_500);
    }

    #[test]
    fn payment_methods_are_explicit() {
        assert!(valid_method("cash"));
        assert!(valid_method("wallet_card"));
        assert!(!valid_method("coin"));
    }
}

//! The stock of shop products. Sales, voids, received purchases, and hand counts all change the
//! one number on the product and leave a stock movement behind.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::{
    input::{field_error, one_of, optional_text},
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    rbac::FeatureAction,
    records::Records,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, ListQuery, PaginatedResponse,
    journal::{JournalEntryLine, post_journal_in_tx},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

const PRODUCTS: Records = Records {
    module: "pos",
    table: "pos_products",
    stamped: true,
    duplicate: "",
};
const MOVES: Records = Records {
    module: "pos",
    table: "pos_stock_moves",
    stamped: false,
    duplicate: "",
};

/// More than any shop counts; keeps the sums inside the column.
pub(crate) const MAX_STOCK: i32 = 10_000_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/products/{id}/stock", post(correct_stock))
        .route("/stock-moves", get(list_moves))
        .route("/stock-moves/{id}", get(show_move))
}

#[derive(Debug, Deserialize)]
struct MoveFilter {
    product_id: Option<Uuid>,
}

async fn list_moves(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<MoveFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    MOVES
        .list(&state, &auth, &query, &[("product_id", only.product_id)])
        .await
}

async fn show_move(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    MOVES.show(&state, &auth, id).await
}

#[derive(Debug, FromRow)]
pub(crate) struct Product {
    pub id: Uuid,
    pub outlet_id: Uuid,
    pub name: String,
    pub price_minor: i64,
    pub cost_minor: i64,
    pub stock_qty: i32,
    pub track_stock: bool,
    pub is_consignment: bool,
    /// Who put the goods on consignment.
    pub consignor_id: Option<Uuid>,
    status: String,
}

impl Product {
    /// Goods the shop bought itself, whose cost sits in the inventory account.
    pub(crate) fn owned(&self) -> bool {
        self.track_stock && !self.is_consignment
    }
}

/// The products of one sale, held until the transaction ends. All of them must belong to one
/// outlet, so the sale has an outlet too.
pub(crate) async fn hold(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    ids: &[Uuid],
) -> Result<Vec<Product>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // One order for everyone, so two sales of the same goods do not wait for each other.
    let products: Vec<Product> = sqlx::query_as(
        "SELECT id, outlet_id, name, price_minor, cost_minor, stock_qty, track_stock,
                is_consignment, consignor_id, status
         FROM m_pos.pos_products
         WHERE id = ANY($1) AND scope_type = $2 AND scope_id = $3
         ORDER BY id FOR UPDATE",
    )
    .bind(ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    if ids
        .iter()
        .any(|id| products.iter().all(|product| product.id != *id))
    {
        return Err(AppError::not_found(
            "POS_PRODUCT_NOT_FOUND",
            "Produk tidak ditemukan di toko ini. Muat ulang layar kasir.",
        ));
    }
    if let Some(off) = products.iter().find(|product| product.status != "ACTIVE") {
        return Err(AppError::conflict(
            "POS_PRODUCT_INACTIVE",
            None,
            format!("{} sudah tidak dijual.", off.name),
        ));
    }
    if products
        .windows(2)
        .any(|pair| pair[0].outlet_id != pair[1].outlet_id)
    {
        return Err(AppError::conflict(
            "POS_SALE_TWO_OUTLETS",
            None,
            "Satu penjualan hanya untuk barang dari satu outlet.",
        ));
    }
    Ok(products)
}

/// Take sold goods from the stock. Refused when the shop does not have that many.
pub(crate) async fn sell(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    product: &Product,
    quantity: i64,
    sale_number: &str,
) -> Result<(), AppError> {
    if !product.track_stock {
        return Ok(());
    }
    if quantity > i64::from(product.stock_qty) {
        return Err(AppError::conflict(
            "INSUFFICIENT_STOCK",
            None,
            format!("Stok {} tinggal {}.", product.name, product.stock_qty),
        ));
    }
    // Fits: it is not more than the stock.
    let quantity = quantity as i32;
    change(tx, auth, product.id, -quantity).await?;
    record_move(
        tx,
        auth,
        product.id,
        "PENJUALAN",
        -quantity,
        sale_number,
        None,
    )
    .await?;
    Ok(())
}

/// Return the goods of a voided sale: exactly what that sale took.
pub(crate) async fn put_back(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    sale_number: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let taken: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT product_id, quantity FROM m_pos.pos_stock_moves
         WHERE scope_type = $1 AND scope_id = $2 AND kind = 'PENJUALAN' AND reference = $3
         ORDER BY product_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(sale_number)
    .fetch_all(&mut **tx)
    .await?;
    for (product_id, quantity) in taken {
        change(tx, auth, product_id, -quantity).await?;
        record_move(tx, auth, product_id, "RETUR", -quantity, sale_number, None).await?;
    }
    Ok(())
}

async fn change(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    product_id: Uuid,
    quantity: i32,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_pos.pos_products SET stock_qty = stock_qty + $1, updated_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(quantity)
    .bind(product_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// `quantity` is what the stock changed by: negative when goods left.
pub(crate) async fn record_move(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    product_id: Uuid,
    kind: &str,
    quantity: i32,
    reference: &str,
    note: Option<&str>,
) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_pos.pos_stock_moves
            (id, scope_type, scope_id, product_id, kind, quantity, reference, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(product_id)
    .bind(kind)
    .bind(quantity)
    .bind(reference)
    .bind(note)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

#[derive(Debug, Deserialize)]
pub struct CorrectStockRequest {
    /// `OPNAME` (the goods were counted) or `RUSAK` (goods broke or got lost).
    pub kind: String,
    /// Counted goods for `OPNAME`, lost goods for `RUSAK`.
    pub quantity: i32,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct StockValues {
    stock_qty: i32,
    track_stock: bool,
}

/// Set the stock to what is on the shelf. From then on the product's stock is counted.
async fn correct_stock(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CorrectStockRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let kind = one_of(&req.kind, "kind", &["OPNAME", "RUSAK"])?;
    let note = optional_text(req.note.as_deref(), "note", 500)?;
    let mut tx = PRODUCTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PRODUCTS.lock(&mut tx, &auth, id).await?;
    let stock = before["stock_qty"].as_i64().unwrap_or_default() as i32;
    let after = stock_after(kind, stock, req.quantity)?;
    let values = StockValues {
        stock_qty: after,
        track_stock: true,
    };
    let row = PRODUCTS.update(&mut tx, &auth, &before, &values).await?;
    if after != stock {
        let reference = if kind == "OPNAME" {
            "Stok opname"
        } else {
            "Rusak atau hilang"
        };
        let change = after - stock;
        let move_id =
            record_move(&mut tx, &auth, id, kind, change, reference, note.as_deref()).await?;
        // The first count of a product opens its stock; there is no loss or gain to book yet.
        if before["track_stock"] == true && before["is_consignment"] != true {
            let cost = before["cost_minor"].as_i64().unwrap_or_default();
            let value = i64::from(change.abs()).checked_mul(cost).ok_or_else(|| {
                field_error("quantity", "POS_QUANTITY_INVALID", "Jumlah terlalu besar.")
            })?;
            let (debit, credit) = if change < 0 {
                ("EXPENSE", "INVENTORY")
            } else {
                ("INVENTORY", "EXPENSE")
            };
            let name = before["name"].as_str().unwrap_or_default();
            post_journal_in_tx(
                &mut tx,
                auth.active_module_scope()?.0.as_str(),
                auth.active_module_scope()?.1,
                "pos_stock_correction",
                move_id,
                &format!("{reference}: {name}"),
                &JournalEntryLine::pair(debit, credit, value),
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

fn stock_after(kind: &str, stock: i32, quantity: i32) -> Result<i32, AppError> {
    let refuse = |message: String| Err(field_error("quantity", "POS_QUANTITY_INVALID", message));
    if kind == "OPNAME" {
        return if (0..=MAX_STOCK).contains(&quantity) {
            Ok(quantity)
        } else {
            refuse(format!("Isi 0 sampai {MAX_STOCK}."))
        };
    }
    if quantity < 1 {
        return refuse("Isi minimal 1.".to_string());
    }
    if quantity > stock {
        return refuse(format!("Stok tercatat hanya {stock}."));
    }
    Ok(stock - quantity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_replaces_and_a_loss_subtracts() {
        assert_eq!(stock_after("OPNAME", 5, 0).unwrap(), 0);
        assert_eq!(stock_after("OPNAME", 5, 12).unwrap(), 12);
        assert!(stock_after("OPNAME", 5, -1).is_err());
        assert_eq!(stock_after("RUSAK", 5, 2).unwrap(), 3);
        assert!(stock_after("RUSAK", 5, 6).is_err());
        assert!(stock_after("RUSAK", 5, 0).is_err());
    }
}

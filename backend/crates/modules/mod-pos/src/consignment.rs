//! What the shop owes for goods on consignment. Selling such goods adds a due for their owner,
//! voiding the sale takes it back, and a payout settles everything open for one consignor.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    input::{not_in_future, optional_text, today},
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    rbac::FeatureAction,
    records::{Records, id_of, require_status, text_in},
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, ListQuery, PaginatedResponse,
    journal::{JournalEntryLine, post_journal_in_tx, undo_source_journal_in_tx},
    numbering::{PatternContext, next_number},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::{purchases::SUPPLIERS, stock::Product};

const PAYOUTS: Records = Records {
    module: "pos",
    table: "pos_consignment_payouts",
    stamped: true,
    duplicate: "Nomor pembayaran ini sudah dipakai. Coba bayar sekali lagi.",
};
const JOURNAL: &str = "pos_consignment_payout";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/consignment", get(list_dues))
        .route(
            "/consignment-payouts",
            get(list_payouts).post(create_payout),
        )
        .route("/consignment-payouts/{id}", get(show_payout))
        .route("/consignment-payouts/{id}/cancel", post(cancel_payout))
}

const READERS: &[Permission] = &[Permission::StoreManage, Permission::FinanceRead];

/// Sold goods of one product, and what their owner gets for them.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct SoldGoods {
    pub product_id: Uuid,
    pub product_name: String,
    pub quantity: i64,
    pub amount_minor: i64,
}

#[derive(Debug, Serialize)]
pub struct ConsignorDue {
    /// Empty for goods whose owner is not filled in yet; those cannot be paid.
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub total_minor: i64,
    pub items: Vec<SoldGoods>,
}

#[derive(FromRow)]
struct DueRow {
    supplier_id: Option<Uuid>,
    supplier_name: Option<String>,
    #[sqlx(flatten)]
    goods: SoldGoods,
}

/// What every consignor is owed now, with the goods it is for.
async fn list_dues(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ConsignorDue>>>, AppError> {
    require_any_permission(&auth, READERS)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<DueRow> = sqlx::query_as(
        "SELECT d.supplier_id, s.name AS supplier_name, d.product_id, p.name AS product_name,
                SUM(d.quantity)::bigint AS quantity, SUM(d.amount_minor)::bigint AS amount_minor
         FROM m_pos.pos_consignment_dues d
         JOIN m_pos.pos_products p ON p.id = d.product_id
         LEFT JOIN m_pos.pos_suppliers s ON s.id = d.supplier_id
         WHERE d.scope_type = $1 AND d.scope_id = $2 AND d.payout_id IS NULL
         GROUP BY d.supplier_id, s.name, d.product_id, p.name
         HAVING SUM(d.quantity) <> 0 OR SUM(d.amount_minor) <> 0
         ORDER BY s.name NULLS FIRST, d.supplier_id, p.name, d.product_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(by_consignor(rows))))
}

/// Rows of one consignor stand next to each other.
fn by_consignor(rows: Vec<DueRow>) -> Vec<ConsignorDue> {
    let mut dues: Vec<ConsignorDue> = Vec::new();
    for row in rows {
        match dues.last_mut() {
            Some(due) if due.supplier_id == row.supplier_id => {
                due.total_minor += row.goods.amount_minor;
                due.items.push(row.goods);
            }
            _ => dues.push(ConsignorDue {
                supplier_id: row.supplier_id,
                supplier_name: row.supplier_name,
                total_minor: row.goods.amount_minor,
                items: vec![row.goods],
            }),
        }
    }
    dues
}

#[derive(Debug, Deserialize)]
struct PayoutFilter {
    supplier_id: Option<Uuid>,
}

async fn list_payouts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<PayoutFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, READERS)?;
    PAYOUTS
        .list(&state, &auth, &query, &[("supplier_id", only.supplier_id)])
        .await
}

async fn show_payout(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, READERS)?;
    PAYOUTS.show(&state, &auth, id).await
}

#[derive(Debug, Deserialize)]
pub struct PayoutRequest {
    pub supplier_id: Uuid,
    /// The amount on the screen. A sale may have come in since, and then nothing is paid.
    pub expected_minor: i64,
    /// Today when it is left out.
    pub paid_on: Option<NaiveDate>,
    pub note: Option<String>,
}

#[derive(Serialize)]
struct PayoutValues {
    payout_number: String,
    supplier_id: Uuid,
    paid_on: NaiveDate,
    total_minor: i64,
    items: Vec<SoldGoods>,
    note: Option<String>,
    paid_by_user_id: Uuid,
}

#[derive(Serialize)]
struct PayoutStatus {
    status: &'static str,
}

#[derive(FromRow)]
struct OpenDue {
    due_id: Uuid,
    #[sqlx(flatten)]
    goods: SoldGoods,
}

async fn create_payout(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PayoutRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let paid_on = not_in_future(req.paid_on.unwrap_or_else(today), "paid_on")?;
    let note = optional_text(req.note.as_deref(), "note", 500)?;
    let mut tx = PAYOUTS.begin(&state, &auth, FeatureAction::Create).await?;
    let supplier = SUPPLIERS.lock(&mut tx, &auth, req.supplier_id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let open: Vec<OpenDue> = sqlx::query_as(
        "SELECT d.id AS due_id, d.product_id, p.name AS product_name, d.quantity, d.amount_minor
         FROM m_pos.pos_consignment_dues d
         JOIN m_pos.pos_products p ON p.id = d.product_id
         WHERE d.scope_type = $1 AND d.scope_id = $2 AND d.supplier_id = $3
           AND d.payout_id IS NULL
         ORDER BY p.name, d.product_id, d.id
         FOR UPDATE OF d",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.supplier_id)
    .fetch_all(&mut *tx)
    .await?;
    let total: i64 = open.iter().map(|due| due.goods.amount_minor).sum();
    if total != req.expected_minor {
        return Err(AppError::conflict(
            "POS_CONSIGNMENT_CHANGED",
            None,
            "Utang ke penitip ini baru saja berubah. Muat ulang, lalu periksa jumlahnya lagi.",
        ));
    }
    if total <= 0 {
        return Err(AppError::conflict(
            "POS_CONSIGNMENT_NOTHING_DUE",
            None,
            "Tidak ada yang perlu dibayar ke penitip ini.",
        ));
    }
    let payout_number = next_number(
        &mut tx,
        scope_id,
        auth.foundation_id,
        "POS_CONSIGNMENT_PAYOUT",
        &PatternContext::default(),
    )
    .await?;
    let ids: Vec<Uuid> = open.iter().map(|due| due.due_id).collect();
    let row = PAYOUTS
        .insert(
            &mut tx,
            &auth,
            &PayoutValues {
                payout_number,
                supplier_id: req.supplier_id,
                paid_on,
                total_minor: total,
                items: per_product(open.into_iter().map(|due| due.goods)),
                note,
                paid_by_user_id: auth.user_id,
            },
        )
        .await?;
    sqlx::query(
        "UPDATE m_pos.pos_consignment_dues SET payout_id = $1
         WHERE id = ANY($2) AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id_of(&row))
    .bind(&ids)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    post_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        JOURNAL,
        id_of(&row),
        &format!(
            "Pembayaran titipan {} ke {}",
            text_in(&row, "payout_number"),
            text_in(&supplier, "name")
        ),
        &JournalEntryLine::pair("ACCOUNTS_PAYABLE", "CASH", total),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// One line per product; a product whose sales were all voided is left out.
fn per_product(goods: impl Iterator<Item = SoldGoods>) -> Vec<SoldGoods> {
    let mut lines: Vec<SoldGoods> = Vec::new();
    for sold in goods {
        match lines.last_mut() {
            Some(line) if line.product_id == sold.product_id => {
                line.quantity += sold.quantity;
                line.amount_minor += sold.amount_minor;
            }
            _ => lines.push(sold),
        }
    }
    lines.retain(|line| line.quantity != 0 || line.amount_minor != 0);
    lines
}

/// The money was not handed over after all: what it paid for is owed again.
async fn cancel_payout(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PAYOUTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PAYOUTS.lock(&mut tx, &auth, id).await?;
    require_status(&before, &["PAID"], "Pembayaran ini sudah dibatalkan.")?;
    let status = PayoutStatus {
        status: "CANCELLED",
    };
    let row = PAYOUTS.update(&mut tx, &auth, &before, &status).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_pos.pos_consignment_dues SET payout_id = NULL
         WHERE payout_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    undo_source_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        JOURNAL,
        id,
        &format!(
            "Pembayaran titipan {} dibatalkan",
            text_in(&before, "payout_number")
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Owe the consignor for goods that were just sold.
pub(crate) async fn owe(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    sale_id: Uuid,
    product: &Product,
    quantity: i64,
    amount_minor: i64,
) -> Result<(), AppError> {
    if amount_minor == 0 {
        return Ok(());
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "INSERT INTO m_pos.pos_consignment_dues
            (id, scope_type, scope_id, product_id, sale_id, supplier_id, quantity, amount_minor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(product.id)
    .bind(sale_id)
    .bind(product.consignor_id)
    .bind(quantity)
    .bind(amount_minor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Take back what a voided sale owed. If that was paid already, the next payout is lower.
pub(crate) async fn take_back(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    sale_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "INSERT INTO m_pos.pos_consignment_dues
            (id, scope_type, scope_id, product_id, sale_id, supplier_id, quantity, amount_minor)
         SELECT gen_random_uuid(), scope_type, scope_id, product_id, sale_id, supplier_id,
                -quantity, -amount_minor
         FROM m_pos.pos_consignment_dues
         WHERE sale_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(sale_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Sales from before the product had a consignor belong to the one it gets now.
pub(crate) async fn adopt(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    product_id: Uuid,
    supplier_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_pos.pos_consignment_dues SET supplier_id = $1
         WHERE product_id = $2 AND scope_type = $3 AND scope_id = $4 AND supplier_id IS NULL",
    )
    .bind(supplier_id)
    .bind(product_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sold(product: u128, quantity: i64, amount_minor: i64) -> SoldGoods {
        SoldGoods {
            product_id: Uuid::from_u128(product),
            product_name: format!("Barang {product}"),
            quantity,
            amount_minor,
        }
    }

    #[test]
    fn a_payout_shows_each_product_once_and_drops_voided_ones() {
        let lines = per_product(
            [
                sold(1, 2, 2_000),
                sold(1, 3, 3_000),
                sold(2, 1, 500),
                sold(2, -1, -500),
                sold(3, -1, -700),
            ]
            .into_iter(),
        );
        let seen: Vec<_> = lines.iter().map(|l| (l.quantity, l.amount_minor)).collect();
        assert_eq!(seen, [(5, 5_000), (-1, -700)]);
    }

    #[test]
    fn dues_are_grouped_by_consignor() {
        let row = |supplier: Option<u128>, goods| DueRow {
            supplier_id: supplier.map(Uuid::from_u128),
            supplier_name: supplier.map(|n| format!("Penitip {n}")),
            goods,
        };
        let dues = by_consignor(vec![
            row(None, sold(9, 1, 100)),
            row(Some(1), sold(1, 1, 1_000)),
            row(Some(1), sold(2, 1, 2_000)),
            row(Some(2), sold(3, 1, 4_000)),
        ]);
        let totals: Vec<_> = dues
            .iter()
            .map(|d| (d.items.len(), d.total_minor))
            .collect();
        assert_eq!(totals, [(1, 100), (2, 3_000), (1, 4_000)]);
        assert!(dues[0].supplier_id.is_none());
    }
}

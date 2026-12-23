//! Purchases from suppliers. A purchase is a draft until it is ordered; receiving it adds the
//! goods to the stock of the outlet.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::{
    input::{field_error, not_in_future, one_of, optional_text, required_text, today},
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    rbac::FeatureAction,
    records::{Records, deleted, id_of, require_status, text_in, uuid_in},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, ListQuery, PaginatedResponse,
    journal::{JournalEntryLine, post_journal_in_tx, undo_source_journal_in_tx},
    numbering::{PatternContext, next_number},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{consignment, stock::record_move};

pub(crate) const SUPPLIERS: Records = Records {
    module: "pos",
    table: "pos_suppliers",
    stamped: true,
    duplicate: "",
};
const PURCHASES: Records = Records {
    module: "pos",
    table: "pos_purchases",
    stamped: true,
    duplicate: "Nomor pembelian ini sudah dipakai.",
};
const PURCHASE_ITEMS: Records = Records {
    module: "pos",
    table: "pos_purchase_items",
    stamped: false,
    duplicate: "",
};

/// Different products one purchase may hold.
const MAX_LINES: i64 = 200;
const MAX_QUANTITY: i32 = 100_000;
/// Keeps the total of a full purchase inside a 64-bit number.
pub(crate) const MAX_COST_MINOR: i64 = 100_000_000_000;

const NOT_DRAFT: &str = "Pembelian yang sudah dipesan tidak dapat diubah atau dihapus. \
                         Kembalikan ke draf dulu.";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/suppliers", get(list_suppliers).post(create_supplier))
        .route(
            "/suppliers/{id}",
            get(show_supplier)
                .patch(update_supplier)
                .delete(delete_supplier),
        )
        .route("/purchases", get(list_purchases).post(create_purchase))
        .route(
            "/purchases/{id}",
            get(show_purchase)
                .patch(update_purchase)
                .delete(delete_purchase),
        )
        .route("/purchases/{id}/status", post(set_purchase_status))
        .route("/purchases/{id}/payment", post(set_purchase_payment))
        .route(
            "/purchase-items",
            get(list_purchase_items).post(create_purchase_item),
        )
        .route(
            "/purchase-items/{id}",
            get(show_purchase_item)
                .patch(update_purchase_item)
                .delete(delete_purchase_item),
        )
}

// Suppliers

#[derive(Debug, Deserialize)]
pub struct SupplierRequest {
    pub name: String,
    pub kind: String,
    pub contact_name: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub status: Option<String>,
}

#[derive(Serialize)]
struct SupplierValues {
    name: String,
    kind: &'static str,
    contact_name: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    status: &'static str,
}

impl SupplierRequest {
    fn values(&self) -> Result<SupplierValues, AppError> {
        Ok(SupplierValues {
            name: required_text(&self.name, "name", 160)?,
            kind: one_of(
                &self.kind,
                "kind",
                &["DISTRIBUTOR", "PRODUSEN", "KONSINYASI"],
            )?,
            contact_name: optional_text(self.contact_name.as_deref(), "contact_name", 120)?,
            phone: optional_text(self.phone.as_deref(), "phone", 30)?,
            address: optional_text(self.address.as_deref(), "address", 500)?,
            status: one_of(
                self.status.as_deref().unwrap_or("ACTIVE"),
                "status",
                &["ACTIVE", "INACTIVE"],
            )?,
        })
    }
}

async fn list_suppliers(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    SUPPLIERS.list(&state, &auth, &query, &[]).await
}

async fn show_supplier(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    SUPPLIERS.show(&state, &auth, id).await
}

async fn create_supplier(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SupplierRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = SUPPLIERS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.values()?;
    let row = SUPPLIERS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_supplier(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SupplierRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = SUPPLIERS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = SUPPLIERS.lock(&mut tx, &auth, id).await?;

    let values = req.values()?;
    let row = SUPPLIERS.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_supplier(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = SUPPLIERS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = SUPPLIERS.lock(&mut tx, &auth, id).await?;

    SUPPLIERS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

// Purchases

#[derive(Debug, Deserialize)]
pub struct NewPurchaseRequest {
    pub outlet_id: Uuid,
    pub supplier_id: Uuid,
    /// Without one, the next number is given.
    pub purchase_number: Option<String>,
    pub ordered_on: Option<NaiveDate>,
    pub note: Option<String>,
    #[serde(default)]
    pub items: Vec<PurchaseLine>,
}

#[derive(Debug, Deserialize)]
pub struct PurchaseRequest {
    pub outlet_id: Uuid,
    pub supplier_id: Uuid,
    pub purchase_number: Option<String>,
    pub ordered_on: Option<NaiveDate>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PurchaseLine {
    pub product_id: Uuid,
    pub quantity: i32,
    /// Without one, the product's current cost is used.
    pub cost_minor: Option<i64>,
}

#[derive(Serialize)]
struct PurchaseValues {
    outlet_id: Uuid,
    supplier_id: Uuid,
    purchase_number: String,
    ordered_on: NaiveDate,
    note: Option<String>,
}

#[derive(Serialize)]
struct PurchaseTotal {
    total_minor: i64,
}

/// `received_on` is the day the goods came; today when it is left out.
#[derive(Debug, Deserialize)]
pub struct PurchaseStatusRequest {
    pub status: String,
    pub received_on: Option<NaiveDate>,
}

#[derive(Serialize)]
struct PurchaseStatusValues {
    status: &'static str,
    received_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct PurchasePaymentRequest {
    pub payment_status: String,
}

#[derive(Serialize)]
struct PurchasePaymentValues {
    payment_status: &'static str,
}

impl PurchaseRequest {
    /// `number` is the number the purchase already has.
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        number: Option<String>,
    ) -> Result<PurchaseValues, AppError> {
        for (source, field, id) in [
            ("m_pos.pos_outlets", "outlet_id", self.outlet_id),
            ("m_pos.pos_suppliers", "supplier_id", self.supplier_id),
        ] {
            ensure_reference(&mut **tx, source, field, auth, Some(id)).await?;
        }
        let ordered_on = not_in_future(self.ordered_on.unwrap_or_else(today), "ordered_on")?;
        let note = optional_text(self.note.as_deref(), "note", 1000)?;
        let typed = optional_text(self.purchase_number.as_deref(), "purchase_number", 50)?;
        let purchase_number = match typed.or(number.filter(|number| !number.is_empty())) {
            Some(number) => number,
            None => free_number(tx, auth).await?,
        };
        Ok(PurchaseValues {
            outlet_id: self.outlet_id,
            supplier_id: self.supplier_id,
            purchase_number,
            ordered_on,
            note,
        })
    }
}

/// The next number that nobody typed by hand before.
async fn free_number(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
) -> Result<String, AppError> {
    let (_, scope_id) = auth.active_module_scope()?;
    loop {
        let number = next_number(
            tx,
            scope_id,
            auth.foundation_id,
            "POS_PURCHASE",
            &PatternContext::default(),
        )
        .await?;
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_pos.pos_purchases
             WHERE scope_id = $1 AND purchase_number = $2)",
        )
        .bind(scope_id)
        .bind(&number)
        .fetch_one(&mut **tx)
        .await?;
        if !taken {
            return Ok(number);
        }
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct PurchaseFilter {
    outlet_id: Option<Uuid>,
    supplier_id: Option<Uuid>,
}

async fn list_purchases(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<PurchaseFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    PURCHASES
        .list(
            &state,
            &auth,
            &query,
            &[
                ("outlet_id", only.outlet_id),
                ("supplier_id", only.supplier_id),
            ],
        )
        .await
}

async fn show_purchase(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    PURCHASES.show(&state, &auth, id).await
}

async fn create_purchase(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<NewPurchaseRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let header = PurchaseRequest {
        outlet_id: req.outlet_id,
        supplier_id: req.supplier_id,
        purchase_number: req.purchase_number,
        ordered_on: req.ordered_on,
        note: req.note,
    };
    let values = header.checked(&mut tx, &auth, None).await?;
    let mut row = PURCHASES.insert(&mut tx, &auth, &values).await?;
    for line in &req.items {
        let line = line.checked(&mut tx, &row, None).await?;
        PURCHASE_ITEMS.insert(&mut tx, &auth, &line).await?;
    }
    if !req.items.is_empty() {
        row = save_total(&mut tx, &auth, &row).await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_purchase(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PurchaseRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASES.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PURCHASES.lock(&mut tx, &auth, id).await?;
    require_status(&before, &["DRAFT"], NOT_DRAFT)?;
    let number = text_in(&before, "purchase_number").to_string();
    let values = req.checked(&mut tx, &auth, Some(number)).await?;
    if uuid_in(&before, "outlet_id") != Some(values.outlet_id)
        && !purchase_lines(&mut tx, id).await?.is_empty()
    {
        return Err(field_error(
            "outlet_id",
            "POS_PURCHASE_HAS_ITEMS",
            "Barang di pembelian ini milik outlet sebelumnya. Hapus barangnya dulu.",
        ));
    }
    let row = PURCHASES.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_purchase(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = PURCHASES.lock(&mut tx, &auth, id).await?;
    require_status(&before, &["DRAFT", "CANCELLED"], NOT_DRAFT)?;
    PURCHASES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

async fn set_purchase_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PurchaseStatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let status = one_of(
        &req.status,
        "status",
        &["DRAFT", "ORDERED", "RECEIVED", "CANCELLED"],
    )?;
    let mut tx = PURCHASES.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PURCHASES.lock(&mut tx, &auth, id).await?;
    next_step_allowed(
        text_in(&before, "status"),
        status,
        text_in(&before, "payment_status") == "PAID",
    )?;
    let mut received_on = None;
    if matches!(status, "ORDERED" | "RECEIVED") {
        let lines = purchase_lines(&mut tx, id).await?;
        if lines.is_empty() {
            return Err(AppError::conflict(
                "POS_PURCHASE_EMPTY",
                None,
                "Tambahkan barang yang dibeli dulu.",
            ));
        }
        ensure_same_consignor(&mut tx, &before).await?;
        if status == "RECEIVED" {
            let day = not_in_future(req.received_on.unwrap_or_else(today), "received_on")?;
            if text_in(&before, "ordered_on")
                .parse()
                .is_ok_and(|ordered: NaiveDate| day < ordered)
            {
                return Err(field_error(
                    "received_on",
                    "POS_RECEIVED_BEFORE_ORDER",
                    "Tanggal terima tidak boleh sebelum tanggal pesan.",
                ));
            }
            received_on = Some(day);
            receive(&mut tx, &auth, &before, &lines).await?;
        }
    }
    let values = PurchaseStatusValues {
        status,
        received_on,
    };
    let row = PURCHASES.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Draft, ordered, received. Received is final because the stock has moved; anything before that
/// can go back to draft or be cancelled.
fn next_step_allowed(from: &str, to: &str, paid: bool) -> Result<(), AppError> {
    let message = match (from, to) {
        ("RECEIVED", _) => {
            "Barang sudah diterima dan masuk stok, jadi statusnya tidak dapat diubah."
        }
        (_, "DRAFT" | "CANCELLED") if paid && from != "CANCELLED" => {
            "Pembelian ini sudah dibayar. Ubah pembayarannya menjadi belum dibayar dulu."
        }
        ("DRAFT", "ORDERED" | "RECEIVED" | "CANCELLED")
        | ("ORDERED", "RECEIVED" | "CANCELLED" | "DRAFT")
        | ("CANCELLED", "DRAFT") => return Ok(()),
        _ => "Langkah ini tidak berlaku untuk status pembelian sekarang.",
    };
    Err(AppError::conflict("STATUS_FINAL", None, message))
}

async fn purchase_lines(
    tx: &mut Transaction<'_, Postgres>,
    purchase_id: Uuid,
) -> Result<Vec<(Uuid, i32, i64)>, AppError> {
    // One order for everyone, so two receipts of the same goods do not wait for each other.
    Ok(sqlx::query_as(
        "SELECT product_id, quantity, cost_minor FROM m_pos.pos_purchase_items
         WHERE purchase_id = $1 ORDER BY product_id",
    )
    .bind(purchase_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Goods on consignment have one owner, otherwise a sale would not know whom to pay.
async fn ensure_same_consignor(
    tx: &mut Transaction<'_, Postgres>,
    purchase: &Value,
) -> Result<(), AppError> {
    let other: Option<(String, String)> = sqlx::query_as(
        "SELECT p.name, s.name
         FROM m_pos.pos_purchase_items i
         JOIN m_pos.pos_products p ON p.id = i.product_id
         JOIN m_pos.pos_suppliers s ON s.id = p.consignor_id
         WHERE i.purchase_id = $1 AND p.is_consignment AND p.consignor_id <> $2
         ORDER BY p.name LIMIT 1",
    )
    .bind(id_of(purchase))
    .bind(uuid_in(purchase, "supplier_id"))
    .fetch_optional(&mut **tx)
    .await?;
    match other {
        None => Ok(()),
        Some((product, consignor)) => Err(AppError::conflict(
            "POS_OTHER_CONSIGNOR",
            None,
            format!(
                "{product} adalah barang titipan {consignor}. Buat barang sendiri untuk pemasok ini, atau ganti penitipnya di data barang."
            ),
        )),
    }
}

/// Add the goods to the stock, take over the new cost, write the stock movement, and book what
/// the shop now owns and owes. Consigned goods stay the supplier's until they are sold.
async fn receive(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    purchase: &Value,
    lines: &[(Uuid, i32, i64)],
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let number = text_in(purchase, "purchase_number");
    let supplier_id = uuid_in(purchase, "supplier_id").unwrap_or_default();
    let mut bought = 0;
    for (product_id, quantity, cost_minor) in lines {
        let consigned: bool = sqlx::query_scalar(
            "UPDATE m_pos.pos_products
             SET stock_qty = stock_qty + $1, cost_minor = $2, track_stock = TRUE,
                 consignor_id = CASE WHEN is_consignment THEN COALESCE(consignor_id, $6) END,
                 updated_at = NOW()
             WHERE id = $3 AND scope_type = $4 AND scope_id = $5
             RETURNING is_consignment",
        )
        .bind(quantity)
        .bind(cost_minor)
        .bind(product_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(supplier_id)
        .fetch_one(&mut **tx)
        .await?;
        if consigned {
            consignment::adopt(tx, auth, *product_id, supplier_id).await?;
        } else {
            bought += i64::from(*quantity) * cost_minor;
        }
        record_move(tx, auth, *product_id, "PEMBELIAN", *quantity, number, None).await?;
    }
    post_journal_in_tx(
        tx,
        scope_type.as_str(),
        scope_id,
        "pos_purchase",
        id_of(purchase),
        &format!("Pembelian barang toko {number}"),
        &JournalEntryLine::pair("INVENTORY", "ACCOUNTS_PAYABLE", bought),
    )
    .await?;
    Ok(())
}

/// What the shop owes for the goods it buys outright. Goods on consignment become a debt when they
/// are sold, so paying them here would clear a debt that is not there yet.
async fn owned_total(
    tx: &mut Transaction<'_, Postgres>,
    purchase_id: Uuid,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(SUM(i.quantity::bigint * i.cost_minor), 0)::bigint
         FROM m_pos.pos_purchase_items i
         JOIN m_pos.pos_products p ON p.id = i.product_id
         WHERE i.purchase_id = $1 AND NOT p.is_consignment",
    )
    .bind(purchase_id)
    .fetch_one(&mut **tx)
    .await?)
}

/// Book the payment to the supplier, or take that booking back.
async fn book_payment(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    purchase: &Value,
    paid: bool,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let source = "pos_purchase_payment";
    let id = id_of(purchase);
    let number = text_in(purchase, "purchase_number");
    if paid {
        let total = owned_total(tx, id).await?;
        post_journal_in_tx(
            tx,
            scope_type.as_str(),
            scope_id,
            source,
            id,
            &format!("Pembayaran pembelian {number}"),
            &JournalEntryLine::pair("ACCOUNTS_PAYABLE", "CASH", total),
        )
        .await?;
    } else {
        undo_source_journal_in_tx(
            tx,
            scope_type.as_str(),
            scope_id,
            source,
            id,
            &format!("Pembayaran pembelian {number} dibatalkan"),
        )
        .await?;
    }
    Ok(())
}

async fn set_purchase_payment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PurchasePaymentRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let payment_status = one_of(&req.payment_status, "payment_status", &["PAID", "UNPAID"])?;
    let mut tx = PURCHASES.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PURCHASES.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["ORDERED", "RECEIVED"],
        "Pembayaran dicatat setelah pembelian dipesan.",
    )?;
    let row = PURCHASES
        .update(
            &mut tx,
            &auth,
            &before,
            &PurchasePaymentValues { payment_status },
        )
        .await?;
    book_payment(&mut tx, &auth, &before, payment_status == "PAID").await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// Goods of a purchase

#[derive(Debug, Deserialize)]
pub struct PurchaseItemRequest {
    pub purchase_id: Uuid,
    pub product_id: Uuid,
    pub quantity: i32,
    /// Without one, the product's current cost is used.
    pub cost_minor: Option<i64>,
}

#[derive(Serialize)]
struct PurchaseItemValues {
    purchase_id: Uuid,
    product_id: Uuid,
    quantity: i32,
    cost_minor: i64,
}

impl PurchaseLine {
    /// `purchase` is locked and a draft; `except` is the line being changed.
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        purchase: &Value,
        except: Option<Uuid>,
    ) -> Result<PurchaseItemValues, AppError> {
        if !(1..=MAX_QUANTITY).contains(&self.quantity) {
            return Err(field_error(
                "quantity",
                "POS_QUANTITY_INVALID",
                format!("Jumlah harus 1 sampai {MAX_QUANTITY}."),
            ));
        }
        let purchase_id = id_of(purchase);
        let product: Option<(String, i64)> = sqlx::query_as(
            "SELECT name, cost_minor FROM m_pos.pos_products
             WHERE id = $1 AND outlet_id = $2 AND scope_id = $3",
        )
        .bind(self.product_id)
        .bind(uuid_in(purchase, "outlet_id"))
        .bind(uuid_in(purchase, "scope_id"))
        .fetch_optional(&mut **tx)
        .await?;
        let Some((name, current_cost)) = product else {
            return Err(field_error(
                "product_id",
                "POS_PRODUCT_NOT_IN_OUTLET",
                "Pilih barang dari outlet pembelian ini.",
            ));
        };
        let (listed, lines): (bool, i64) = sqlx::query_as(
            "SELECT COALESCE(BOOL_OR(product_id = $2), FALSE), COUNT(*)
             FROM m_pos.pos_purchase_items
             WHERE purchase_id = $1 AND id IS DISTINCT FROM $3",
        )
        .bind(purchase_id)
        .bind(self.product_id)
        .bind(except)
        .fetch_one(&mut **tx)
        .await?;
        if listed {
            return Err(field_error(
                "product_id",
                "POS_PRODUCT_TWICE",
                format!("{name} sudah ada di pembelian ini. Ubah jumlahnya saja."),
            ));
        }
        if lines >= MAX_LINES {
            return Err(field_error(
                "product_id",
                "POS_PURCHASE_FULL",
                format!("Satu pembelian paling banyak {MAX_LINES} jenis barang."),
            ));
        }
        let cost_minor = self.cost_minor.unwrap_or(current_cost);
        if !(0..=MAX_COST_MINOR).contains(&cost_minor) {
            return Err(field_error(
                "cost_minor",
                "POS_COST_INVALID",
                "Harga beli tidak boleh kurang dari 0 atau terlalu besar.",
            ));
        }
        Ok(PurchaseItemValues {
            purchase_id,
            product_id: self.product_id,
            quantity: self.quantity,
            cost_minor,
        })
    }
}

impl PurchaseItemRequest {
    fn line(&self) -> PurchaseLine {
        PurchaseLine {
            product_id: self.product_id,
            quantity: self.quantity,
            cost_minor: self.cost_minor,
        }
    }
}

/// The purchase of a line, held for the change and still a draft.
async fn draft_purchase(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    id: Uuid,
) -> Result<Value, AppError> {
    let purchase = PURCHASES.lock(tx, auth, id).await?;
    require_status(&purchase, &["DRAFT"], NOT_DRAFT)?;
    Ok(purchase)
}

/// The purchase is always locked before its lines, whichever way a request comes in.
async fn purchase_of(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    item_id: Uuid,
) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_scalar(
        "SELECT purchase_id FROM m_pos.pos_purchase_items
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(item_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan pada ruang kerja ini.",
        )
    })
}

async fn save_total(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    purchase: &Value,
) -> Result<Value, AppError> {
    let total_minor: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(quantity * cost_minor), 0)::bigint
         FROM m_pos.pos_purchase_items WHERE purchase_id = $1",
    )
    .bind(id_of(purchase))
    .fetch_one(&mut **tx)
    .await?;
    PURCHASES
        .update(tx, auth, purchase, &PurchaseTotal { total_minor })
        .await
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct PurchaseItemFilter {
    purchase_id: Option<Uuid>,
    product_id: Option<Uuid>,
}

async fn list_purchase_items(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<PurchaseItemFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    PURCHASE_ITEMS
        .list(
            &state,
            &auth,
            &query,
            &[
                ("purchase_id", only.purchase_id),
                ("product_id", only.product_id),
            ],
        )
        .await
}

async fn show_purchase_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    PURCHASE_ITEMS.show(&state, &auth, id).await
}

async fn create_purchase_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PurchaseItemRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASE_ITEMS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let purchase = draft_purchase(&mut tx, &auth, req.purchase_id).await?;
    let values = req.line().checked(&mut tx, &purchase, None).await?;
    let row = PURCHASE_ITEMS.insert(&mut tx, &auth, &values).await?;
    save_total(&mut tx, &auth, &purchase).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_purchase_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PurchaseItemRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASE_ITEMS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let purchase_id = purchase_of(&mut tx, &auth, id).await?;
    let purchase = draft_purchase(&mut tx, &auth, purchase_id).await?;
    let before = PURCHASE_ITEMS.lock(&mut tx, &auth, id).await?;

    if req.purchase_id != purchase_id {
        return Err(field_error(
            "purchase_id",
            "POS_ITEM_MOVED",
            "Barang tidak dapat dipindah ke pembelian lain.",
        ));
    }
    let values = req.line().checked(&mut tx, &purchase, Some(id)).await?;
    let row = PURCHASE_ITEMS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    save_total(&mut tx, &auth, &purchase).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_purchase_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PURCHASE_ITEMS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let purchase_id = purchase_of(&mut tx, &auth, id).await?;
    let purchase = draft_purchase(&mut tx, &auth, purchase_id).await?;
    let before = PURCHASE_ITEMS.lock(&mut tx, &auth, id).await?;

    PURCHASE_ITEMS.delete(&mut tx, &auth, &before).await?;
    save_total(&mut tx, &auth, &purchase).await?;
    tx.commit().await?;
    Ok(deleted())
}

#[cfg(test)]
mod tests {
    use super::next_step_allowed;

    #[test]
    fn goods_that_arrived_stay_received() {
        for to in ["DRAFT", "ORDERED", "RECEIVED", "CANCELLED"] {
            assert!(next_step_allowed("RECEIVED", to, false).is_err());
        }
    }

    #[test]
    fn a_purchase_can_go_back_until_it_is_paid_or_received() {
        assert!(next_step_allowed("DRAFT", "RECEIVED", false).is_ok());
        assert!(next_step_allowed("ORDERED", "DRAFT", false).is_ok());
        assert!(next_step_allowed("ORDERED", "CANCELLED", true).is_err());
        assert!(next_step_allowed("CANCELLED", "DRAFT", false).is_ok());
        assert!(next_step_allowed("CANCELLED", "ORDERED", false).is_err());
        assert!(next_step_allowed("DRAFT", "DRAFT", false).is_err());
    }
}

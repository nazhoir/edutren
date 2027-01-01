//! ACT-24: multi-outlet shop/cooperative (`pos_outlets`, `pos_products`).
//! Uses separate permissions: `StoreSell` (cashier), `StoreManage` (store manager).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use edutren_core::{
    db::begin_tenant_tx,
    input::{field_error, one_of, optional_text, required_text},
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    rbac::FeatureAction,
    records::{Records, deleted},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::numbering::{CodeList, next_code};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, ListQuery, PaginatedResponse};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::{consignment, purchases::MAX_COST_MINOR, stock::MAX_STOCK};

const OUTLETS: Records = Records {
    module: "pos",
    table: "pos_outlets",
    stamped: true,
    duplicate: "",
};
const CATEGORIES: Records = Records {
    module: "pos",
    table: "pos_categories",
    stamped: true,
    duplicate: "",
};
const PRODUCTS: Records = Records {
    module: "pos",
    table: "pos_products",
    stamped: true,
    duplicate: "Kode barang (SKU) ini sudah dipakai produk lain.",
};

#[derive(Debug, Serialize, FromRow)]
pub struct OutletRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub location: Option<String>,
    pub status: String,
    pub manager_employee_id: Option<Uuid>,
    pub opening_hours: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OutletRequest {
    pub name: String,
    pub kind: String,
    pub location: Option<String>,
    pub manager_employee_id: Option<Uuid>,
    pub opening_hours: Option<String>,
    pub status: Option<String>,
}

#[derive(Serialize)]
struct OutletValues {
    name: String,
    kind: &'static str,
    location: Option<String>,
    manager_employee_id: Option<Uuid>,
    opening_hours: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
}

impl OutletRequest {
    fn values(&self) -> Result<OutletValues, AppError> {
        Ok(OutletValues {
            name: required_text(&self.name, "name", 120)?,
            kind: one_of(
                &self.kind,
                "kind",
                &["KOPERASI", "KANTIN", "TOKO_KITAB", "MINIMARKET"],
            )?,
            location: optional_text(self.location.as_deref(), "location", 200)?,
            manager_employee_id: self.manager_employee_id,
            opening_hours: optional_text(self.opening_hours.as_deref(), "opening_hours", 120)?,
            status: self
                .status
                .as_deref()
                .map(|status| one_of(status, "status", &["OPEN", "CLOSED"]))
                .transpose()?,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct CategoryRequest {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Serialize)]
struct CategoryValues {
    name: String,
    description: Option<String>,
}

impl CategoryRequest {
    fn values(&self) -> Result<CategoryValues, AppError> {
        Ok(CategoryValues {
            name: required_text(&self.name, "name", 100)?,
            description: optional_text(self.description.as_deref(), "description", 1000)?,
        })
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProductRow {
    pub id: Uuid,
    pub outlet_id: Uuid,
    pub sku: String,
    pub name: String,
    pub cost_minor: i64,
    pub price_minor: i64,
    pub stock_qty: i32,
    pub status: String,
    pub category_id: Option<Uuid>,
    pub barcode: Option<String>,
    pub unit: String,
    pub min_stock: i32,
    pub is_consignment: bool,
    /// Who owns the goods and gets paid once they are sold.
    pub consignor_id: Option<Uuid>,
    /// `false`: sold without a limit because nobody counts it (food made to order).
    pub track_stock: bool,
}

const PRODUCT_CODES: CodeList = CodeList {
    table: "m_pos.pos_products",
    column: "sku",
    prefix: "PRD",
    digits: 4,
};

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub outlet_id: Uuid,
    /// Left empty, the next code of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
    pub sku: String,
    pub name: String,
    pub cost_minor: Option<i64>,
    pub price_minor: i64,
    /// Goods on the shelf now. Left out, the stock of this product is not counted yet.
    pub stock_qty: Option<i32>,
    pub category_id: Option<Uuid>,
    pub barcode: Option<String>,
    pub unit: Option<String>,
    pub min_stock: Option<i32>,
    pub is_consignment: Option<bool>,
    pub consignor_id: Option<Uuid>,
}

/// A change to a product. Its stock is corrected through `/pos/products/{id}/stock`.
#[derive(Debug, Deserialize)]
pub struct ProductRequest {
    pub outlet_id: Uuid,
    pub sku: String,
    pub name: String,
    pub cost_minor: Option<i64>,
    pub price_minor: i64,
    pub category_id: Option<Uuid>,
    pub barcode: Option<String>,
    pub unit: Option<String>,
    pub min_stock: Option<i32>,
    pub is_consignment: Option<bool>,
    /// Counts from the next sale on; what was sold before is still owed to the previous one.
    #[serde(default, deserialize_with = "sent")]
    pub consignor_id: Option<Option<Uuid>>,
    pub status: Option<String>,
}

/// Tells a field that was left out from one that was sent as `null`.
fn sent<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Fields left out of a change keep what the product has.
#[derive(Serialize)]
struct ProductValues {
    outlet_id: Uuid,
    sku: String,
    name: String,
    price_minor: i64,
    category_id: Option<Uuid>,
    barcode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_stock: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_consignment: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    consignor_id: Option<Option<Uuid>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
}

#[derive(Serialize)]
struct NewProductValues {
    #[serde(flatten)]
    product: ProductValues,
    stock_qty: i32,
    track_stock: bool,
}

pub(crate) fn money(value: i64, field: &'static str) -> Result<i64, AppError> {
    if (0..=MAX_COST_MINOR).contains(&value) {
        return Ok(value);
    }
    Err(field_error(
        field,
        "POS_COST_INVALID",
        "Isi angka rupiah mulai dari 0.",
    ))
}

fn count(value: i32, field: &'static str) -> Result<i32, AppError> {
    if (0..=MAX_STOCK).contains(&value) {
        return Ok(value);
    }
    Err(field_error(
        field,
        "POS_QUANTITY_INVALID",
        format!("Isi 0 sampai {MAX_STOCK}."),
    ))
}

impl ProductRequest {
    fn values(&self) -> Result<ProductValues, AppError> {
        Ok(ProductValues {
            outlet_id: self.outlet_id,
            sku: required_text(&self.sku, "sku", 50)?.to_ascii_uppercase(),
            name: required_text(&self.name, "name", 160)?,
            price_minor: money(self.price_minor, "price_minor")?,
            category_id: self.category_id,
            barcode: optional_text(self.barcode.as_deref(), "barcode", 80)?,
            cost_minor: self
                .cost_minor
                .map(|cost| money(cost, "cost_minor"))
                .transpose()?,
            unit: self
                .unit
                .as_deref()
                .filter(|unit| !unit.trim().is_empty())
                .map(|unit| {
                    one_of(
                        unit,
                        "unit",
                        &["PCS", "PAK", "BOTOL", "BOX", "KG", "LUSIN", "EKS"],
                    )
                })
                .transpose()?,
            min_stock: self
                .min_stock
                .map(|least| count(least, "min_stock"))
                .transpose()?,
            is_consignment: self.is_consignment,
            consignor_id: self.consignor_id,
            status: self
                .status
                .as_deref()
                .map(|status| one_of(status, "status", &["ACTIVE", "INACTIVE"]))
                .transpose()?,
        })
    }
}

/// The outlet, the category, and the consignor must be this workspace's own.
async fn check_places(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    product: &ProductValues,
) -> Result<(), AppError> {
    ensure_reference(
        &mut **tx,
        "m_pos.pos_outlets",
        "outlet_id",
        auth,
        Some(product.outlet_id),
    )
    .await?;
    ensure_reference(
        &mut **tx,
        "m_pos.pos_categories",
        "category_id",
        auth,
        product.category_id,
    )
    .await?;
    ensure_reference(
        &mut **tx,
        "m_pos.pos_suppliers",
        "consignor_id",
        auth,
        product.consignor_id.flatten(),
    )
    .await
}

/// Only goods on consignment have a consignor.
fn ensure_consigned(consigned: bool, values: &mut ProductValues) -> Result<(), AppError> {
    if consigned {
        return Ok(());
    }
    if values.consignor_id.flatten().is_some() {
        return Err(field_error(
            "consignor_id",
            "POS_CONSIGNOR_NOT_NEEDED",
            "Penitip hanya diisi untuk barang titipan.",
        ));
    }
    values.consignor_id = Some(None);
    Ok(())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/outlets", get(list_outlets).post(create_outlet))
        .route("/outlets/{id}", get(show_outlet).patch(update_outlet))
        .route("/categories", get(list_categories).post(create_category))
        .route(
            "/categories/{id}",
            get(show_category)
                .patch(update_category)
                .delete(delete_category),
        )
        .route("/products", get(list_products).post(create_product))
        .route("/products/{id}", get(show_product).patch(update_product))
}

/// Finance checks the shifts of an outlet, so it reads their names too.
const OUTLET_READERS: &[Permission] = &[
    Permission::StoreSell,
    Permission::StoreManage,
    Permission::FinanceRead,
];

async fn list_outlets(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OutletRow>>>, AppError> {
    require_any_permission(&auth, OUTLET_READERS)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, OutletRow>(
        "SELECT id, name, kind, location, status, manager_employee_id, opening_hours FROM m_pos.pos_outlets
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn show_outlet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, OUTLET_READERS)?;
    OUTLETS.show(&state, &auth, id).await
}

async fn create_outlet(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OutletRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = OUTLETS.begin(&state, &auth, FeatureAction::Create).await?;
    let values = req.values()?;
    ensure_reference(
        &mut *tx,
        "employees",
        "manager_employee_id",
        &auth,
        values.manager_employee_id,
    )
    .await?;
    let row = OUTLETS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_outlet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<OutletRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = OUTLETS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = OUTLETS.lock(&mut tx, &auth, id).await?;
    let values = req.values()?;
    ensure_reference(
        &mut *tx,
        "employees",
        "manager_employee_id",
        &auth,
        values.manager_employee_id,
    )
    .await?;
    let row = OUTLETS.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_categories(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    CATEGORIES.list(&state, &auth, &query, &[]).await
}

async fn show_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    CATEGORIES.show(&state, &auth, id).await
}

async fn create_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CategoryRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = CATEGORIES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.values()?;
    let row = CATEGORIES.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CategoryRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = CATEGORIES.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = CATEGORIES.lock(&mut tx, &auth, id).await?;
    let values = req.values()?;
    let row = CATEGORIES.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Its products stay, without a category.
async fn delete_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = CATEGORIES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = CATEGORIES.lock(&mut tx, &auth, id).await?;
    CATEGORIES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

async fn list_products(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ProductRow>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, ProductRow>(
        "SELECT id, outlet_id, sku, name, cost_minor, price_minor, stock_qty, status, category_id, barcode, unit, min_stock, is_consignment, consignor_id, track_stock FROM m_pos.pos_products
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_pos.pos_products WHERE id = $3))
         ORDER BY name, id LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn show_product(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    let mut body = PRODUCTS.show(&state, &auth, id).await?;
    // Cashiers may not read suppliers, so the name comes along.
    let consignor = body.0.data["consignor_id"]
        .as_str()
        .and_then(|id| id.parse::<Uuid>().ok());
    if let Some(consignor) = consignor {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        let name: Option<String> = sqlx::query_scalar(
            "SELECT name FROM m_pos.pos_suppliers
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(consignor)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        body.0.data["consignor_name"] = json!(name);
    }
    Ok(body)
}

async fn create_product(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateProductRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PRODUCTS.begin(&state, &auth, FeatureAction::Create).await?;
    let stock = req
        .stock_qty
        .map(|stock| count(stock, "stock_qty"))
        .transpose()?;
    let sku = if req.sku.trim().is_empty() {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        next_code(&mut tx, &PRODUCT_CODES, scope_type.as_str(), scope_id).await?
    } else {
        req.sku
    };
    let product = ProductRequest {
        outlet_id: req.outlet_id,
        sku,
        name: req.name,
        cost_minor: req.cost_minor,
        price_minor: req.price_minor,
        category_id: req.category_id,
        barcode: req.barcode,
        unit: req.unit,
        min_stock: req.min_stock,
        is_consignment: req.is_consignment,
        consignor_id: Some(req.consignor_id),
        status: None,
    };
    let mut values = NewProductValues {
        product: product.values()?,
        stock_qty: stock.unwrap_or(0),
        track_stock: stock.is_some(),
    };
    ensure_consigned(
        values.product.is_consignment.unwrap_or(false),
        &mut values.product,
    )?;
    check_places(&mut tx, &auth, &values.product).await?;
    let row = PRODUCTS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Goods of the shop and goods on consignment are booked differently from the order on, so the kind
/// is fixed once the product was ordered.
async fn ensure_never_bought(
    tx: &mut Transaction<'_, Postgres>,
    product_id: Uuid,
) -> Result<(), AppError> {
    let bought: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_pos.pos_purchase_items i
                        JOIN m_pos.pos_purchases p ON p.id = i.purchase_id
                        WHERE i.product_id = $1 AND p.status IN ('ORDERED', 'RECEIVED'))",
    )
    .bind(product_id)
    .fetch_one(&mut **tx)
    .await?;
    if bought {
        return Err(AppError::conflict(
            "POS_CONSIGNMENT_FIXED",
            None,
            "Barang ini sudah ada di pembelian, jadi pilihan barang titipan tidak dapat diubah. Buat barang baru dengan kode lain.",
        ));
    }
    Ok(())
}

async fn update_product(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ProductRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let mut tx = PRODUCTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = PRODUCTS.lock(&mut tx, &auth, id).await?;
    let mut values = req.values()?;
    let consigned = values
        .is_consignment
        .unwrap_or(before["is_consignment"] == true);
    ensure_consigned(consigned, &mut values)?;
    check_places(&mut tx, &auth, &values).await?;
    if values
        .is_consignment
        .is_some_and(|consigned| before["is_consignment"] != consigned)
    {
        ensure_never_bought(&mut tx, id).await?;
    }
    let row = PRODUCTS.update(&mut tx, &auth, &before, &values).await?;
    if let Some(consignor) = values.consignor_id.flatten() {
        consignment::adopt(&mut tx, &auth, id, consignor).await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

//! Guardian Online Shop: a catalog of santri/student needs, orders from guardians through
//! the portal or recorded by staff, and order preparation by the cooperative.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, registry::ScopeType, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const PRODUCTS: Listing = Listing {
    table: "m_parent_shop.shp_products",
    search: Some("name"),
    has_status: true,
    parent: None,
};
const ORDERS: Listing = Listing {
    table: "m_parent_shop.shp_orders",
    search: Some("buyer_name"),
    has_status: true,
    parent: None,
};
const ORDER_ITEMS: Listing = Listing {
    table: "m_parent_shop.shp_order_items",
    search: None,
    has_status: false,
    parent: Some("order_id"),
};

#[derive(Debug, Deserialize)]
pub struct ProductRequest {
    pub name: String,
    pub price_minor: i64,
    pub stock: Option<i32>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OrderItemRequest {
    pub product_id: Uuid,
    pub qty: i32,
}

#[derive(Debug, Deserialize)]
pub struct OrderRequest {
    pub buyer_name: String,
    pub buyer_person_id: Option<Uuid>,
    pub recipient_name: Option<String>,
    pub note: Option<String>,
    pub items: Vec<OrderItemRequest>,
}

#[derive(Debug, Deserialize)]
pub struct PortalOrderRequest {
    pub recipient_name: Option<String>,
    pub note: Option<String>,
    pub items: Vec<OrderItemRequest>,
}

/// Valid order status transitions.
pub fn order_transition_allowed(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("PENDING", "READY")
            | ("READY", "DELIVERED")
            | ("PENDING", "CANCELLED")
            | ("READY", "CANCELLED")
    )
}

pub async fn list_shop_products(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    Ok(Json(common::page(&state, &auth, &PRODUCTS, &query).await?))
}

pub async fn create_shop_product(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ProductRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let name = common::required(
        &req.name,
        "PRODUCT_NAME_REQUIRED",
        "Nama produk wajib diisi.",
    )?;
    if req.price_minor < 0 || req.stock.is_some_and(|stock| stock < 0) {
        return Err(AppError::bad_request(
            "INVALID_PRODUCT",
            "Harga dan stok tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        "INSERT INTO m_parent_shop.shp_products (id, scope_type, scope_id, name, description, price_minor, stock) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(common::optional(&req.description))
    .bind(req.price_minor)
    .bind(req.stock.unwrap_or(0))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, PRODUCTS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Create an order: prices come from the catalog (not the client), stock is reduced
/// in the same transaction.
struct NewOrder<'a> {
    buyer_name: &'a str,
    buyer_person_id: Option<Uuid>,
    recipient_name: Option<&'a str>,
    note: Option<&'a str>,
    items: &'a [OrderItemRequest],
}

async fn place_order(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: ScopeType,
    scope_id: Uuid,
    order: NewOrder<'_>,
) -> Result<Value, AppError> {
    let NewOrder {
        buyer_name,
        buyer_person_id,
        recipient_name,
        note,
        items,
    } = order;
    if items.is_empty() || items.len() > 50 {
        return Err(AppError::bad_request(
            "ORDER_ITEMS_REQUIRED",
            "Pesanan harus berisi 1 sampai 50 barang.",
        ));
    }
    let order_id = Uuid::now_v7();
    let order_no = format!(
        "SHP-{}-{}",
        chrono::Utc::now().format("%Y%m%d"),
        &order_id.simple().to_string()[24..]
    );
    sqlx::query(
        r#"
        INSERT INTO m_parent_shop.shp_orders
            (id, scope_type, scope_id, order_no, buyer_person_id, buyer_name, recipient_name, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(order_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&order_no)
    .bind(buyer_person_id)
    .bind(buyer_name)
    .bind(recipient_name)
    .bind(note)
    .execute(&mut **tx)
    .await?;
    let mut total: i64 = 0;
    for item in items {
        if item.qty <= 0 {
            return Err(AppError::bad_request(
                "INVALID_QTY",
                "Jumlah barang harus lebih dari nol.",
            ));
        }
        let product = sqlx::query(
            "SELECT price_minor, stock, status, name FROM m_parent_shop.shp_products \
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
        )
        .bind(item.product_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::not_found("PRODUCT_NOT_FOUND", "Produk tidak ditemukan."))?;
        let status: String = product.get("status");
        let stock: i32 = product.get("stock");
        let name: String = product.get("name");
        if status != "ACTIVE" {
            return Err(AppError::conflict(
                "PRODUCT_INACTIVE",
                None,
                format!("{name} sedang tidak dijual."),
            ));
        }
        if stock < item.qty {
            return Err(AppError::conflict(
                "OUT_OF_STOCK",
                None,
                format!("Stok {name} tinggal {stock}."),
            ));
        }
        let price: i64 = product.get("price_minor");
        total += price * i64::from(item.qty);
        sqlx::query(
            "UPDATE m_parent_shop.shp_products SET stock = stock - $1, updated_at = NOW() \
             WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
        )
        .bind(item.qty)
        .bind(item.product_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO m_parent_shop.shp_order_items
                (id, scope_type, scope_id, order_id, product_id, qty, price_minor)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(order_id)
        .bind(item.product_id)
        .bind(item.qty)
        .bind(price)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "UPDATE m_parent_shop.shp_orders SET total_minor = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(total)
    .bind(order_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    common::one(tx, ORDERS.table, order_id, scope_type, scope_id).await
}

pub async fn list_shop_orders(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    Ok(Json(common::page(&state, &auth, &ORDERS, &query).await?))
}

pub async fn create_shop_order(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OrderRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreSell)?;
    let buyer = common::required(
        &req.buyer_name,
        "BUYER_REQUIRED",
        "Nama pemesan wajib diisi.",
    )?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    ensure_reference(
        &mut *tx,
        "persons",
        "buyer_person_id",
        &auth,
        req.buyer_person_id,
    )
    .await?;
    let row = place_order(
        &mut tx,
        scope_type,
        scope_id,
        NewOrder {
            buyer_name: buyer,
            buyer_person_id: req.buyer_person_id,
            recipient_name: common::optional(&req.recipient_name),
            note: common::optional(&req.note),
            items: &req.items,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Change an order's status. Cancelled orders return their stock.
pub async fn set_shop_order_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreSell)?;
    let target = req.status.trim();
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let current: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_parent_shop.shp_orders WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let current = current
        .ok_or_else(|| AppError::not_found("ORDER_NOT_FOUND", "Pesanan tidak ditemukan."))?;
    if !order_transition_allowed(&current, target) {
        return Err(AppError::conflict(
            "INVALID_ORDER_TRANSITION",
            None,
            format!("Pesanan berstatus {current} tidak bisa diubah ke {target}."),
        ));
    }
    if target == "CANCELLED" {
        sqlx::query(
            r#"
            UPDATE m_parent_shop.shp_products p
            SET stock = p.stock + i.qty, updated_at = NOW()
            FROM (
                -- One row per product: an order may list the same product on several lines.
                SELECT product_id, SUM(qty) AS qty
                FROM m_parent_shop.shp_order_items
                WHERE order_id = $1
                GROUP BY product_id
            ) i
            WHERE i.product_id = p.id
              AND p.scope_type = $2 AND p.scope_id = $3
            "#,
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let row = common::set_status(
        &mut tx,
        ORDERS.table,
        id,
        scope_type,
        scope_id,
        target,
        &["READY", "DELIVERED", "CANCELLED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_shop_order_items(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    Ok(Json(
        common::page(&state, &auth, &ORDER_ITEMS, &query).await?,
    ))
}

/// Guardian portal: products currently on sale.
pub async fn portal_shop_products(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let scope_type = actor.scope_type.clone();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        r#"
        SELECT jsonb_build_object('id', p.id, 'name', p.name, 'description', p.description,
                                  'price_minor', p.price_minor, 'in_stock', p.stock > 0)
        FROM m_parent_shop.shp_products p
        WHERE p.scope_type = $1 AND p.scope_id = $2 AND p.status = 'ACTIVE'
        ORDER BY p.name LIMIT 200
        "#,
    )
    .bind(&scope_type)
    .bind(actor.scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Guardian portal: the caller's orders.
pub async fn portal_shop_orders(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        r#"
        SELECT to_jsonb(o) AS row
        FROM m_parent_shop.shp_orders o
        WHERE o.scope_type = $1 AND o.scope_id = $2 AND o.buyer_person_id = $3
        ORDER BY o.created_at DESC LIMIT 50
        "#,
    )
    .await
}

/// Guardian portal: order items on the caller's behalf.
pub async fn portal_create_shop_order(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PortalOrderRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let buyer = edutren_core::people::lookup(&state.pool, actor.person_id)
        .await?
        .map(|person| person.full_name)
        .unwrap_or_else(|| "Wali".to_string());
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let row = place_order(
        &mut tx,
        scope_type,
        scope_id,
        NewOrder {
            buyer_name: &buyer,
            buyer_person_id: Some(actor.person_id),
            recipient_name: common::optional(&req.recipient_name),
            note: common::optional(&req.note),
            items: &req.items,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_transitions() {
        assert!(order_transition_allowed("PENDING", "READY"));
        assert!(order_transition_allowed("READY", "DELIVERED"));
        assert!(order_transition_allowed("PENDING", "CANCELLED"));
        assert!(!order_transition_allowed("DELIVERED", "CANCELLED"));
        assert!(!order_transition_allowed("CANCELLED", "READY"));
    }
}

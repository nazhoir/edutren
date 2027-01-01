use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::numbering::{CodeList, next_code};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct WarehouseRequest {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ItemRequest {
    pub warehouse_id: Uuid,
    /// Left empty, the next code of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
    pub sku: String,
    pub name: String,
    pub unit: Option<String>,
    #[serde(default)]
    pub price_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct PriceRequest {
    pub price_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct AdjustRequest {
    pub quantity_delta: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct WarehouseRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockRow {
    pub id: Uuid,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub warehouse_id: Uuid,
    pub price_minor: i64,
    pub quantity: i64,
    /// Same as `id`; the stock tab of an item looks its rows up by this name.
    pub item_id: Uuid,
}

const ITEM_CODES: CodeList = CodeList {
    table: "m_inventory.mod_inventory_items",
    column: "sku",
    prefix: "BRG",
    digits: 4,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/warehouses", get(list_warehouses).post(create_warehouse))
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}/adjust", post(adjust))
        .route("/items/{id}/price", patch(set_price))
}

pub async fn list_warehouses(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<WarehouseRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::StoreManage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, WarehouseRow>(
        "SELECT id, code, name FROM m_inventory.mod_inventory_warehouses WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_warehouse(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<WarehouseRequest>,
) -> Result<Json<ApiResponse<WarehouseRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.code.trim().is_empty() || req.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "WAREHOUSE_INCOMPLETE",
            "Kode dan nama gudang wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO m_inventory.mod_inventory_warehouses (id, scope_type, scope_id, code, name) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scope_id, code) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_uppercase())
    .bind(req.name.trim())
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WAREHOUSE_EXISTS",
            None,
            "Kode gudang sudah ada.",
        ));
    }
    fetch_warehouse(&state, id, scope_type.as_str(), scope_id)
        .await
        .map(Json)
}

pub async fn list_items(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<StockRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::StoreManage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, i.price_minor, COALESCE(s.quantity, 0) AS quantity, i.id AS item_id
        FROM m_inventory.mod_inventory_items i
        LEFT JOIN m_inventory.mod_inventory_stock s ON s.item_id = i.id
        WHERE i.scope_type = $1 AND i.scope_id = $2
          AND ($3::uuid IS NULL OR (i.name, i.id) > (SELECT name, id FROM m_inventory.mod_inventory_items WHERE id = $3))
        ORDER BY i.name, i.id LIMIT $4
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

pub async fn create_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ItemRequest>,
) -> Result<Json<ApiResponse<StockRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "ITEM_INCOMPLETE",
            "Nama barang wajib diisi.",
        ));
    }
    if req.price_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_PRICE",
            "Harga barang tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let warehouse: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_inventory.mod_inventory_warehouses WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.warehouse_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if warehouse.is_none() {
        return Err(AppError::not_found(
            "WAREHOUSE_NOT_FOUND",
            "Gudang tidak ditemukan.",
        ));
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let sku = match req.sku.trim() {
        "" => next_code(&mut tx, &ITEM_CODES, scope_type.as_str(), scope_id).await?,
        typed => typed.to_uppercase(),
    };
    let result = sqlx::query(
        "INSERT INTO m_inventory.mod_inventory_items (id, scope_type, scope_id, warehouse_id, sku, name, unit, price_minor) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (scope_id, sku) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.warehouse_id)
    .bind(&sku)
    .bind(req.name.trim())
    .bind(req.unit.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("pcs"))
    .bind(req.price_minor)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict("SKU_EXISTS", None, "SKU sudah ada."));
    }
    sqlx::query("INSERT INTO m_inventory.mod_inventory_stock (item_id, quantity) VALUES ($1, 0)")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, i.price_minor, COALESCE(s.quantity, 0) AS quantity, i.id AS item_id
        FROM m_inventory.mod_inventory_items i LEFT JOIN m_inventory.mod_inventory_stock s ON s.item_id = i.id WHERE i.id = $1 AND i.scope_type = $2 AND i.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn adjust(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AdjustRequest>,
) -> Result<Json<ApiResponse<StockRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.quantity_delta == 0 {
        return Err(AppError::bad_request(
            "NO_CHANGE",
            "Perubahan stok tidak boleh nol.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let item: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_inventory.mod_inventory_items WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if item.is_none() {
        return Err(AppError::not_found(
            "ITEM_NOT_FOUND",
            "Barang tidak ditemukan.",
        ));
    }
    if req.quantity_delta < 0 {
        deduct_stock(&state, &auth, id, -req.quantity_delta).await?;
    } else {
        sqlx::query("UPDATE m_inventory.mod_inventory_stock SET quantity = quantity + $1, updated_at = NOW() WHERE item_id = $2")
            .bind(req.quantity_delta)
            .bind(id)
            .execute(&state.pool)
            .await?;
    }
    let row = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, i.price_minor, COALESCE(s.quantity, 0) AS quantity, i.id AS item_id
        FROM m_inventory.mod_inventory_items i LEFT JOIN m_inventory.mod_inventory_stock s ON s.item_id = i.id WHERE i.id = $1 AND i.scope_type = $2 AND i.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Called by mod-pos to cut stock automatically after a sale.
pub async fn deduct_stock(
    state: &AppState,
    auth: &AuthContext,
    item_id: Uuid,
    quantity: i64,
) -> Result<(), AppError> {
    let mut tx = state.pool.begin().await?;
    deduct_stock_tx(&mut tx, auth, item_id, quantity).await?;
    tx.commit().await?;
    Ok(())
}

/// Same as `deduct_stock` but joins the caller's transaction so POS, wallet and stock
/// commit or roll back together (NFR-INT-02). Locks the stock row with FOR UPDATE.
pub async fn deduct_stock_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    item_id: Uuid,
    quantity: i64,
) -> Result<(), AppError> {
    if quantity <= 0 {
        return Err(AppError::bad_request(
            "INVALID_QUANTITY",
            "Jumlah potong stok harus positif.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scoped: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_inventory.mod_inventory_items
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(item_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    if scoped.is_none() {
        return Err(AppError::not_found(
            "ITEM_NOT_FOUND",
            "Barang tidak ditemukan.",
        ));
    }
    let current: Option<i64> = sqlx::query_scalar(
        "SELECT quantity FROM m_inventory.mod_inventory_stock WHERE item_id = $1 FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?;
    let next = apply_delta(current.unwrap_or(0), -quantity)?;
    sqlx::query(
        "UPDATE m_inventory.mod_inventory_stock SET quantity = $1, updated_at = NOW() WHERE item_id = $2",
    )
    .bind(next)
    .bind(item_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Master item prices are only changed by stock/finance managers.
pub async fn set_price(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PriceRequest>,
) -> Result<Json<ApiResponse<StockRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.price_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_PRICE",
            "Harga barang tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_inventory.mod_inventory_items SET price_minor = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(req.price_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ITEM_NOT_FOUND",
            "Barang tidak ditemukan.",
        ));
    }
    let row = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, i.price_minor, COALESCE(s.quantity, 0) AS quantity, i.id AS item_id
        FROM m_inventory.mod_inventory_items i LEFT JOIN m_inventory.mod_inventory_stock s ON s.item_id = i.id
        WHERE i.id = $1 AND i.scope_type = $2 AND i.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Item master name and price for POS inside the caller's transaction.
pub async fn item_price_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    item_id: Uuid,
) -> Result<(String, i64), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as(
        "SELECT name, price_minor FROM m_inventory.mod_inventory_items
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(item_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("ITEM_NOT_FOUND", "Barang tidak ditemukan."))
}

/// Restores stock when a sale is voided, in the caller's transaction.
pub async fn restore_stock_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    item_id: Uuid,
    quantity: i64,
) -> Result<(), AppError> {
    if quantity <= 0 {
        return Err(AppError::bad_request(
            "INVALID_QUANTITY",
            "Jumlah kembalikan stok harus positif.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scoped: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_inventory.mod_inventory_items
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(item_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    if scoped.is_none() {
        return Err(AppError::not_found(
            "ITEM_NOT_FOUND",
            "Barang tidak ditemukan.",
        ));
    }
    let current: Option<i64> = sqlx::query_scalar(
        "SELECT quantity FROM m_inventory.mod_inventory_stock WHERE item_id = $1 FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?;
    let next = apply_delta(current.unwrap_or(0), quantity)?;
    sqlx::query(
        "UPDATE m_inventory.mod_inventory_stock SET quantity = $1, updated_at = NOW() WHERE item_id = $2",
    )
    .bind(next)
    .bind(item_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn fetch_warehouse(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<ApiResponse<WarehouseRow>, AppError> {
    let row = sqlx::query_as::<_, WarehouseRow>(
        "SELECT id, code, name FROM m_inventory.mod_inventory_warehouses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("WAREHOUSE_NOT_FOUND", "Gudang tidak ditemukan."))?;
    Ok(ApiResponse::new(row))
}

pub fn apply_delta(current: i64, delta: i64) -> Result<i64, AppError> {
    let next = current + delta;
    if next < 0 {
        return Err(AppError::bad_request(
            "INSUFFICIENT_STOCK",
            "Stok tidak boleh negatif.",
        ));
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_delta_is_applied() {
        assert_eq!(apply_delta(10, 5).unwrap(), 15);
        assert_eq!(apply_delta(10, -4).unwrap(), 6);
    }

    #[test]
    fn stock_cannot_go_below_zero() {
        assert!(apply_delta(3, -5).is_err());
    }
}

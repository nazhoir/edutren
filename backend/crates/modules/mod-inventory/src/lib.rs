use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError};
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
    pub sku: String,
    pub name: String,
    pub unit: Option<String>,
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
    pub quantity: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_items).post(create_item))
        .route("/warehouses", get(list_warehouses).post(create_warehouse))
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}/adjust", post(adjust))
}

pub async fn list_warehouses(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<WarehouseRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, WarehouseRow>(
        "SELECT id, code, name FROM mod_inventory_warehouses WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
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
        "INSERT INTO mod_inventory_warehouses (id, scope_type, scope_id, code, name) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scope_id, code) DO NOTHING",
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
) -> Result<Json<ApiResponse<Vec<StockRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, COALESCE(s.quantity, 0) AS quantity
        FROM mod_inventory_items i
        LEFT JOIN mod_inventory_stock s ON s.item_id = i.id
        WHERE i.scope_type = $1 AND i.scope_id = $2
        ORDER BY i.name LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ItemRequest>,
) -> Result<Json<ApiResponse<StockRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.sku.trim().is_empty() || req.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "ITEM_INCOMPLETE",
            "SKU dan nama barang wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let warehouse: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_inventory_warehouses WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
    let result = sqlx::query(
        "INSERT INTO mod_inventory_items (id, scope_type, scope_id, warehouse_id, sku, name, unit) VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (scope_id, sku) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.warehouse_id)
    .bind(req.sku.trim().to_uppercase())
    .bind(req.name.trim())
    .bind(req.unit.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("pcs"))
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict("SKU_EXISTS", None, "SKU sudah ada."));
    }
    sqlx::query("INSERT INTO mod_inventory_stock (item_id, quantity) VALUES ($1, 0)")
        .bind(id)
        .execute(&state.pool)
        .await?;

    let row = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, COALESCE(s.quantity, 0) AS quantity
        FROM mod_inventory_items i LEFT JOIN mod_inventory_stock s ON s.item_id = i.id WHERE i.id = $1
        "#,
    )
    .bind(id)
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
        "SELECT id FROM mod_inventory_items WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
        sqlx::query("UPDATE mod_inventory_stock SET quantity = quantity + $1, updated_at = NOW() WHERE item_id = $2")
            .bind(req.quantity_delta)
            .bind(id)
            .execute(&state.pool)
            .await?;
    }
    let row = sqlx::query_as::<_, StockRow>(
        r#"
        SELECT i.id, i.sku, i.name, i.unit, i.warehouse_id, COALESCE(s.quantity, 0) AS quantity
        FROM mod_inventory_items i LEFT JOIN mod_inventory_stock s ON s.item_id = i.id WHERE i.id = $1
        "#,
    )
    .bind(id)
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
        "SELECT id FROM mod_inventory_items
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
        "SELECT quantity FROM mod_inventory_stock WHERE item_id = $1 FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?;
    let next = apply_delta(current.unwrap_or(0), -quantity)?;
    sqlx::query(
        "UPDATE mod_inventory_stock SET quantity = $1, updated_at = NOW() WHERE item_id = $2",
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
        "SELECT id, code, name FROM mod_inventory_warehouses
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

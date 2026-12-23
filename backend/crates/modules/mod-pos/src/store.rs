//! ACT-24: multi-outlet shop/cooperative (`pos_outlets`, `pos_products`, `pos_shifts`).
//! Uses separate permissions: `StoreSell` (cashier), `StoreManage` (store manager).

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct OutletRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub location: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateOutletRequest {
    pub name: String,
    pub kind: String,
    pub location: Option<String>,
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
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub outlet_id: Uuid,
    pub sku: String,
    pub name: String,
    pub cost_minor: Option<i64>,
    pub price_minor: i64,
    pub stock_qty: Option<i32>,
    pub category_id: Option<Uuid>,
    pub barcode: Option<String>,
    pub unit: Option<String>,
    pub min_stock: Option<i32>,
    pub is_consignment: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ShiftRow {
    pub id: Uuid,
    pub outlet_id: Uuid,
    pub cashier_user_id: Uuid,
    pub opening_cash_minor: i64,
    pub sales_total_minor: i64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct OpenShiftRequest {
    pub outlet_id: Uuid,
    pub opening_cash_minor: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/outlets", get(list_outlets).post(create_outlet))
        .route("/products", get(list_products).post(create_product))
        .route("/shifts", get(list_shifts).post(open_shift))
}

async fn list_outlets(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OutletRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, OutletRow>(
        "SELECT id, name, kind, location, status FROM m_pos.pos_outlets
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_outlet(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateOutletRequest>,
) -> Result<Json<ApiResponse<OutletRow>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, OutletRow>(
        "INSERT INTO m_pos.pos_outlets (id, scope_type, scope_id, name, kind, location)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, name, kind, location, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.location.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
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
        "SELECT id, outlet_id, sku, name, cost_minor, price_minor, stock_qty, status FROM m_pos.pos_products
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

async fn create_product(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateProductRequest>,
) -> Result<Json<ApiResponse<ProductRow>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let known: (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM m_pos.pos_outlets
                         WHERE id = $1 AND scope_type = $3 AND scope_id = $4),
                $2::uuid IS NULL OR EXISTS (SELECT 1 FROM m_pos.pos_categories
                         WHERE id = $2 AND scope_type = $3 AND scope_id = $4)",
    )
    .bind(req.outlet_id)
    .bind(req.category_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if !known.0 || !known.1 {
        return Err(AppError::not_found(
            "NOT_FOUND",
            "Gerai atau kategori tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let unit = req
        .unit
        .as_deref()
        .map(str::trim)
        .filter(|unit| !unit.is_empty())
        .unwrap_or("PCS")
        .to_ascii_uppercase();
    let row = sqlx::query_as::<_, ProductRow>(
        "INSERT INTO m_pos.pos_products
            (id, scope_type, scope_id, outlet_id, sku, name, cost_minor, price_minor, stock_qty,
             category_id, barcode, unit, min_stock, is_consignment)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id, outlet_id, sku, name, cost_minor, price_minor, stock_qty, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.outlet_id)
    .bind(req.sku.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.cost_minor.unwrap_or(0))
    .bind(req.price_minor)
    .bind(req.stock_qty.unwrap_or(0))
    .bind(req.category_id)
    .bind(
        req.barcode
            .as_deref()
            .map(str::trim)
            .filter(|barcode| !barcode.is_empty()),
    )
    .bind(unit)
    .bind(req.min_stock.unwrap_or(5))
    .bind(req.is_consignment.unwrap_or(false))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_shifts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ShiftRow>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::StoreSell,
            Permission::StoreManage,
            Permission::FinanceRead,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, ShiftRow>(
        "SELECT id, outlet_id, cashier_user_id, opening_cash_minor, sales_total_minor, status FROM m_pos.pos_shifts
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (opened_at, id) < (SELECT opened_at, id FROM m_pos.pos_shifts WHERE id = $3))
        ORDER BY opened_at DESC, id DESC LIMIT $4",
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

async fn open_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OpenShiftRequest>,
) -> Result<Json<ApiResponse<ShiftRow>>, AppError> {
    require_permission(&auth, Permission::StoreSell)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ShiftRow>(
        "INSERT INTO m_pos.pos_shifts (id, scope_type, scope_id, outlet_id, cashier_user_id, opening_cash_minor)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, outlet_id, cashier_user_id, opening_cash_minor, sales_total_minor, status",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.outlet_id)
    .bind(auth.user_id)
    .bind(req.opening_cash_minor.unwrap_or(0))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

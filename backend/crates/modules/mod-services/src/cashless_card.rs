//! Kartu Non-Tunai & Uang Saku: kartu/gelang/QR dengan saldo uang saku, batas
//! belanja harian dari wali, isi ulang, dan belanja di kantin/koperasi.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, require_read_permission,
};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const CARDS: Listing = Listing {
    table: "m_cashless_card.csl_cards",
    search: Some("holder_name"),
    has_status: true,
    parent: None,
};
const TRANSACTIONS: Listing = Listing {
    table: "m_cashless_card.csl_transactions",
    search: Some("merchant"),
    has_status: false,
    parent: Some("card_id"),
};

#[derive(Debug, Deserialize)]
pub struct CardRequest {
    pub card_uid: String,
    pub holder_name: String,
    pub holder_person_id: Option<Uuid>,
    pub daily_limit_minor: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct LimitRequest {
    pub daily_limit_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct TopupRequest {
    pub amount_minor: i64,
    pub client_nonce: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PurchaseRequest {
    pub card_uid: String,
    pub amount_minor: i64,
    pub merchant: Option<String>,
    /// Kunci unik per transaksi dari kasir, supaya kirim ulang tidak memotong dua kali.
    pub client_nonce: String,
}

/// Belanja hari ini ditambah belanja baru tidak boleh melewati batas (0 = tanpa batas).
pub fn within_daily_limit(limit: i64, spent_today: i64, amount: i64) -> bool {
    limit == 0 || spent_today + amount <= limit
}

pub async fn list_cashless_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::StoreSell])?;
    Ok(Json(common::page(&state, &auth, &CARDS, &query).await?))
}

pub async fn create_cashless_card(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CardRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let card_uid = common::required(
        &req.card_uid,
        "CARD_UID_REQUIRED",
        "Nomor kartu wajib diisi.",
    )?;
    let holder = common::required(
        &req.holder_name,
        "HOLDER_REQUIRED",
        "Nama pemegang kartu wajib diisi.",
    )?;
    let limit = req.daily_limit_minor.unwrap_or(0);
    if limit < 0 {
        return Err(AppError::bad_request(
            "INVALID_LIMIT",
            "Batas harian tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cashless_card.csl_cards
            (id, scope_type, scope_id, card_uid, holder_person_id, holder_name, daily_limit_minor)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_type, scope_id, card_uid) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(card_uid)
    .bind(req.holder_person_id)
    .bind(holder)
    .bind(limit)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CARD_EXISTS",
            None,
            "Nomor kartu ini sudah terdaftar.",
        ));
    }
    let row = common::one(&mut tx, CARDS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_cashless_card_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let row = common::set_status(
        &mut tx,
        CARDS.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["ACTIVE", "BLOCKED", "LOST"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_cashless_card_limit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LimitRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.daily_limit_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_LIMIT",
            "Batas harian tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let result = sqlx::query(
        "UPDATE m_cashless_card.csl_cards SET daily_limit_minor = $1, updated_at = NOW() \
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(req.daily_limit_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Kartu tidak ditemukan.",
        ));
    }
    let row = common::one(&mut tx, CARDS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn topup_cashless_card(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TopupRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_cashless_card.csl_cards \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let status =
        status.ok_or_else(|| AppError::not_found("CARD_NOT_FOUND", "Kartu tidak ditemukan."))?;
    if status == "LOST" {
        return Err(AppError::conflict(
            "CARD_LOST",
            None,
            "Kartu dilaporkan hilang; buat kartu pengganti.",
        ));
    }
    let nonce = common::optional(&req.client_nonce);
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cashless_card.csl_transactions
            (id, scope_type, scope_id, card_id, kind, amount_minor, client_nonce)
        VALUES ($1, $2, $3, $4, 'TOPUP', $5, $6)
        ON CONFLICT (card_id, client_nonce) DO NOTHING
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(amount)
    .bind(nonce)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() > 0 {
        sqlx::query(
            "UPDATE m_cashless_card.csl_cards SET balance_minor = balance_minor + $1, updated_at = NOW() \
             WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
        )
        .bind(amount)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let row = common::one(&mut tx, CARDS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Belanja dengan kartu di kasir. Kartu harus aktif, saldo cukup, dan belanja
/// hari ini tidak melewati batas harian. `client_nonce` yang sama tidak
/// memotong saldo dua kali.
pub async fn purchase_with_cashless_card(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PurchaseRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::FinanceWrite])?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let card_uid = common::required(
        &req.card_uid,
        "CARD_UID_REQUIRED",
        "Nomor kartu wajib diisi.",
    )?;
    let nonce = common::required(
        &req.client_nonce,
        "NONCE_REQUIRED",
        "Kunci transaksi wajib dikirim.",
    )?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let card = sqlx::query(
        "SELECT id, status, balance_minor, daily_limit_minor FROM m_cashless_card.csl_cards \
         WHERE card_uid = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(card_uid)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("CARD_NOT_FOUND", "Kartu tidak ditemukan."))?;
    let card_id: Uuid = card.get("id");
    let existing: Option<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(t) FROM m_cashless_card.csl_transactions t \
         WHERE t.card_id = $1 AND t.client_nonce = $2 AND t.scope_type = $3 AND t.scope_id = $4",
    )
    .bind(card_id)
    .bind(nonce)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(existing) = existing {
        tx.commit().await?;
        return Ok(Json(ApiResponse::new(existing)));
    }
    let status: String = card.get("status");
    if status != "ACTIVE" {
        return Err(AppError::conflict(
            "CARD_NOT_ACTIVE",
            None,
            "Kartu sedang diblokir atau dilaporkan hilang.",
        ));
    }
    let balance: i64 = card.get("balance_minor");
    if balance < amount {
        return Err(AppError::conflict(
            "INSUFFICIENT_BALANCE",
            None,
            "Saldo kartu tidak cukup.",
        ));
    }
    let spent_today: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_minor), 0)::BIGINT FROM m_cashless_card.csl_transactions
        WHERE card_id = $1 AND scope_type = $2 AND scope_id = $3 AND kind = 'PURCHASE'
          AND created_at >= date_trunc('day', NOW())
        "#,
    )
    .bind(card_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let limit: i64 = card.get("daily_limit_minor");
    if !within_daily_limit(limit, spent_today, amount) {
        return Err(AppError::conflict(
            "DAILY_LIMIT_EXCEEDED",
            None,
            "Belanja hari ini sudah mencapai batas dari wali.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cashless_card.csl_transactions
            (id, scope_type, scope_id, card_id, kind, amount_minor, merchant, client_nonce)
        VALUES ($1, $2, $3, $4, 'PURCHASE', $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(card_id)
    .bind(amount)
    .bind(common::optional(&req.merchant))
    .bind(nonce)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE m_cashless_card.csl_cards SET balance_minor = balance_minor - $1, updated_at = NOW() \
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(amount)
    .bind(card_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, TRANSACTIONS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_cashless_transactions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead, Permission::StoreSell])?;
    Ok(Json(
        common::page(&state, &auth, &TRANSACTIONS, &query).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_limit_zero_means_no_limit() {
        assert!(within_daily_limit(0, 1_000_000, 5_000));
        assert!(within_daily_limit(20_000, 15_000, 5_000));
        assert!(!within_daily_limit(20_000, 15_000, 5_001));
    }
}

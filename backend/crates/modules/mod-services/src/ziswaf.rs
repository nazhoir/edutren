//! ZISWAF & Donations: fundraising programs, receipts, distributions, and fund
//! balance per program.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse, money::rupiah};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const PROGRAMS: Listing = Listing {
    table: "m_ziswaf.zis_programs",
    search: Some("name"),
    has_status: true,
    parent: None,
};
const RECEIPTS: Listing = Listing {
    table: "m_ziswaf.zis_receipts",
    search: Some("donor_name"),
    has_status: false,
    parent: Some("program_id"),
};
const DISTRIBUTIONS: Listing = Listing {
    table: "m_ziswaf.zis_distributions",
    search: Some("recipient_name"),
    has_status: false,
    parent: Some("program_id"),
};

pub const FUND_KINDS: &[&str] = &["ZAKAT", "INFAK", "SEDEKAH", "WAKAF", "DONASI"];

#[derive(Debug, Deserialize)]
pub struct ProgramRequest {
    pub name: String,
    pub fund_kind: String,
    pub target_minor: Option<i64>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReceiptRequest {
    pub program_id: Uuid,
    pub donor_name: String,
    pub donor_phone: Option<String>,
    pub amount_minor: i64,
    pub received_on: NaiveDate,
    pub method: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DistributionRequest {
    pub program_id: Uuid,
    pub recipient_name: String,
    pub amount_minor: i64,
    pub distributed_on: NaiveDate,
    pub note: Option<String>,
}

pub async fn list_ziswaf_programs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &PROGRAMS, &query).await?))
}

pub async fn create_ziswaf_program(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ProgramRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let name = common::required(
        &req.name,
        "PROGRAM_NAME_REQUIRED",
        "Nama program wajib diisi.",
    )?;
    let kind = req.fund_kind.trim();
    if !FUND_KINDS.contains(&kind) {
        return Err(AppError::bad_request(
            "INVALID_FUND_KIND",
            "Jenis dana tidak dikenal.",
        ));
    }
    if req.target_minor.is_some_and(|target| target <= 0) {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Target harus lebih dari nol.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        "INSERT INTO m_ziswaf.zis_programs (id, scope_type, scope_id, name, fund_kind, target_minor, description) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(kind)
    .bind(req.target_minor)
    .bind(common::optional(&req.description))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, PROGRAMS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_ziswaf_program_status(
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
        PROGRAMS.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["ACTIVE", "CLOSED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn program_is_open(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    program_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_ziswaf.zis_programs WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(program_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    match status {
        None => Err(AppError::not_found(
            "PROGRAM_NOT_FOUND",
            "Program tidak ditemukan.",
        )),
        Some(status) => Ok(status == "ACTIVE"),
    }
}

pub async fn list_ziswaf_receipts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &RECEIPTS, &query).await?))
}

pub async fn create_ziswaf_receipt(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ReceiptRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let donor = common::required(
        &req.donor_name,
        "DONOR_REQUIRED",
        "Nama donatur wajib diisi (boleh \"Hamba Allah\").",
    )?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let method = common::optional(&req.method).unwrap_or("CASH");
    if !["CASH", "TRANSFER", "QRIS", "OTHER"].contains(&method) {
        return Err(AppError::bad_request(
            "INVALID_METHOD",
            "Cara bayar tidak dikenal.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    if !program_is_open(&mut tx, req.program_id, scope_type.as_str(), scope_id).await? {
        return Err(AppError::conflict(
            "PROGRAM_CLOSED",
            None,
            "Program ini sudah ditutup.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_ziswaf.zis_receipts
            (id, scope_type, scope_id, program_id, donor_name, donor_phone, amount_minor,
             received_on, method, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.program_id)
    .bind(donor)
    .bind(common::optional(&req.donor_phone))
    .bind(amount)
    .bind(req.received_on)
    .bind(method)
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, RECEIPTS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_ziswaf_distributions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(
        common::page(&state, &auth, &DISTRIBUTIONS, &query).await?,
    ))
}

/// A distribution may not exceed the program balance (received − distributed).
pub async fn create_ziswaf_distribution(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<DistributionRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let recipient = common::required(
        &req.recipient_name,
        "RECIPIENT_REQUIRED",
        "Nama penerima wajib diisi.",
    )?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    program_is_open(&mut tx, req.program_id, scope_type.as_str(), scope_id).await?;
    let balance: i64 = sqlx::query_scalar(
        r#"
        SELECT (COALESCE((SELECT SUM(amount_minor) FROM m_ziswaf.zis_receipts
                          WHERE program_id = $1 AND scope_type = $2 AND scope_id = $3), 0)
              - COALESCE((SELECT SUM(amount_minor) FROM m_ziswaf.zis_distributions
                          WHERE program_id = $1 AND scope_type = $2 AND scope_id = $3), 0))::BIGINT
        "#,
    )
    .bind(req.program_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if amount > balance {
        let balance = rupiah(balance);
        return Err(AppError::conflict(
            "INSUFFICIENT_FUNDS",
            None,
            format!("Saldo program hanya {balance}."),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_ziswaf.zis_distributions
            (id, scope_type, scope_id, program_id, recipient_name, amount_minor, distributed_on, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.program_id)
    .bind(recipient)
    .bind(amount)
    .bind(req.distributed_on)
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, DISTRIBUTIONS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Report per program: total received, distributed, balance, and target attainment.
pub async fn ziswaf_report(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let report: Value = sqlx::query_scalar(
        r#"
        SELECT COALESCE(jsonb_agg(jsonb_build_object(
                   'program_id', p.id, 'name', p.name, 'fund_kind', p.fund_kind,
                   'status', p.status, 'target_minor', p.target_minor,
                   'received_minor', r.total, 'distributed_minor', d.total,
                   'balance_minor', r.total - d.total) ORDER BY p.created_at DESC), '[]'::jsonb)
        FROM m_ziswaf.zis_programs p
        CROSS JOIN LATERAL (SELECT COALESCE(SUM(amount_minor), 0)::BIGINT AS total
                            FROM m_ziswaf.zis_receipts WHERE program_id = p.id) r
        CROSS JOIN LATERAL (SELECT COALESCE(SUM(amount_minor), 0)::BIGINT AS total
                            FROM m_ziswaf.zis_distributions WHERE program_id = p.id) d
        WHERE p.scope_type = $1 AND p.scope_id = $2
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(report)))
}

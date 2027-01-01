//! Cooperative & Business Units: members, principal/mandatory/voluntary savings, and member
//! loans with their installments.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::numbering::{CodeList, next_code};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse, money::rupiah};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing};

const MEMBERS: Listing = Listing {
    table: "m_cooperative.kop_members",
    search: Some("full_name"),
    has_status: true,
    parent: None,
};
const SAVINGS: Listing = Listing {
    table: "m_cooperative.kop_savings",
    search: None,
    has_status: false,
    parent: Some("member_id"),
};
const LOANS: Listing = Listing {
    table: "m_cooperative.kop_loans",
    search: None,
    has_status: true,
    parent: Some("member_id"),
};

const MEMBER_NUMBERS: CodeList = CodeList {
    table: "m_cooperative.kop_members",
    column: "member_no",
    prefix: "AGT",
    digits: 4,
};

#[derive(Debug, Deserialize)]
pub struct MemberRequest {
    /// Left empty, the next member number of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
    pub member_no: String,
    pub full_name: Option<String>,
    pub joined_on: NaiveDate,
    pub person_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SavingRequest {
    pub member_id: Uuid,
    pub saving_kind: String,
    pub direction: String,
    pub amount_minor: i64,
    pub recorded_on: NaiveDate,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoanRequest {
    pub member_id: Uuid,
    pub principal_minor: i64,
    pub tenor_months: i32,
    pub disbursed_on: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub struct LoanPaymentRequest {
    pub amount_minor: i64,
}

pub async fn list_cooperative_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &MEMBERS, &query).await?))
}

pub async fn create_cooperative_member(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<MemberRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    ensure_reference(&mut *tx, "persons", "person_id", &auth, req.person_id).await?;
    let name = common::person_name(
        &mut tx,
        &req.full_name,
        req.person_id,
        "MEMBER_NAME_REQUIRED",
        "Nama anggota wajib diisi atau pilih dari data.",
    )
    .await?;
    let member_no = match req.member_no.trim() {
        "" => next_code(&mut tx, &MEMBER_NUMBERS, scope_type.as_str(), scope_id).await?,
        typed => typed.to_string(),
    };
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_cooperative.kop_members (id, scope_type, scope_id, person_id, member_no, full_name, joined_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_type, scope_id, member_no) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.person_id)
    .bind(member_no)
    .bind(name)
    .bind(req.joined_on)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "MEMBER_EXISTS",
            None,
            "Nomor anggota ini sudah dipakai.",
        ));
    }
    let row = common::one(&mut tx, MEMBERS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Savings balance per type and the remaining active loan of one member.
pub async fn cooperative_member_balance(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let member = common::one(&mut tx, MEMBERS.table, id, scope_type, scope_id).await?;
    let savings: Value = sqlx::query_scalar(
        r#"
        SELECT COALESCE(jsonb_object_agg(saving_kind, total), '{}'::jsonb)
        FROM (SELECT saving_kind,
                     SUM(CASE WHEN direction = 'IN' THEN amount_minor ELSE -amount_minor END)::BIGINT AS total
              FROM m_cooperative.kop_savings
              WHERE member_id = $1 AND scope_type = $2 AND scope_id = $3
              GROUP BY saving_kind) s
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let loan_outstanding: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(principal_minor - paid_minor), 0)::BIGINT FROM m_cooperative.kop_loans \
         WHERE member_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "member": member,
        "savings_minor": savings,
        "loan_outstanding_minor": loan_outstanding,
    }))))
}

pub async fn list_cooperative_savings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &SAVINGS, &query).await?))
}

/// Deposit or withdraw savings. Principal and mandatory savings cannot be withdrawn while
/// the member is active; voluntary withdrawals may not exceed their balance.
pub async fn create_cooperative_saving(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SavingRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let kind = req.saving_kind.trim();
    let direction = req.direction.trim();
    if !["POKOK", "WAJIB", "SUKARELA"].contains(&kind) {
        return Err(AppError::bad_request(
            "INVALID_SAVING_KIND",
            "Jenis simpanan tidak dikenal.",
        ));
    }
    if !["IN", "OUT"].contains(&direction) {
        return Err(AppError::bad_request(
            "INVALID_DIRECTION",
            "Pilih setor atau tarik.",
        ));
    }
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let member_status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_cooperative.kop_members WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(req.member_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let member_status = member_status
        .ok_or_else(|| AppError::not_found("MEMBER_NOT_FOUND", "Anggota tidak ditemukan."))?;
    if direction == "OUT" {
        if kind != "SUKARELA" && member_status == "ACTIVE" {
            return Err(AppError::conflict(
                "SAVING_LOCKED",
                None,
                "Simpanan pokok dan wajib hanya bisa ditarik setelah keanggotaan berakhir.",
            ));
        }
        let balance: i64 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(CASE WHEN direction = 'IN' THEN amount_minor ELSE -amount_minor END), 0)::BIGINT
            FROM m_cooperative.kop_savings
            WHERE member_id = $1 AND saving_kind = $2 AND scope_type = $3 AND scope_id = $4
            "#,
        )
        .bind(req.member_id)
        .bind(kind)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
        if amount > balance {
            let balance = rupiah(balance);
            return Err(AppError::conflict(
                "INSUFFICIENT_SAVINGS",
                None,
                format!("Saldo simpanan hanya {balance}."),
            ));
        }
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cooperative.kop_savings
            (id, scope_type, scope_id, member_id, saving_kind, direction, amount_minor, recorded_on, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.member_id)
    .bind(kind)
    .bind(direction)
    .bind(amount)
    .bind(req.recorded_on)
    .bind(common::optional(&req.note))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, SAVINGS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_cooperative_loans(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::StoreManage, Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &LOANS, &query).await?))
}

pub async fn create_cooperative_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<LoanRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let principal = common::positive_amount(req.principal_minor, "INVALID_AMOUNT")?;
    if !(1..=120).contains(&req.tenor_months) {
        return Err(AppError::bad_request(
            "INVALID_TENOR",
            "Tenor harus 1 sampai 120 bulan.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_cooperative.kop_members WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.member_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if status.as_deref() != Some("ACTIVE") {
        return Err(AppError::conflict(
            "MEMBER_NOT_ACTIVE",
            None,
            "Pinjaman hanya untuk anggota aktif.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_cooperative.kop_loans
            (id, scope_type, scope_id, member_id, principal_minor, tenor_months, disbursed_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.member_id)
    .bind(principal)
    .bind(req.tenor_months)
    .bind(req.disbursed_on)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, LOANS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Bayar angsuran pinjaman; pinjaman lunas otomatis berstatus `PAID_OFF`.
pub async fn pay_cooperative_loan(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LoanPaymentRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreManage)?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let loan = sqlx::query(
        "SELECT principal_minor, paid_minor, status FROM m_cooperative.kop_loans \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("LOAN_NOT_FOUND", "Pinjaman tidak ditemukan."))?;
    let principal: i64 = loan.get("principal_minor");
    let paid: i64 = loan.get("paid_minor");
    let status: String = loan.get("status");
    if status != "ACTIVE" {
        return Err(AppError::conflict(
            "LOAN_NOT_ACTIVE",
            None,
            "Pinjaman ini sudah tidak aktif.",
        ));
    }
    if paid + amount > principal {
        let left = rupiah(principal - paid);
        return Err(AppError::bad_request(
            "OVERPAYMENT",
            format!("Sisa pinjaman hanya {left}."),
        ));
    }
    sqlx::query(
        r#"
        UPDATE m_cooperative.kop_loans
        SET paid_minor = paid_minor + $1,
            status = CASE WHEN paid_minor + $1 >= principal_minor THEN 'PAID_OFF' ELSE status END,
            updated_at = NOW()
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4
        "#,
    )
    .bind(amount)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, LOANS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

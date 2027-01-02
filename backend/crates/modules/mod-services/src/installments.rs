//! Installments & Arrears: installment plans per bill, monthly installment schedules,
//! installment payments, and the arrears list.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
};
use chrono::{Months, NaiveDate};
use edutren_core::input::optional_text;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::ports::{BillPayment, bill_port};
use edutren_core::refs::ensure_reference;
use edutren_core::registry::ScopeType;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse, money::rupiah};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const PLANS: Listing = Listing {
    table: "m_installments.ins_plans",
    search: Some("title"),
    has_status: true,
    parent: None,
};
const SCHEDULES: Listing = Listing {
    table: "m_installments.ins_schedules",
    search: None,
    has_status: false,
    parent: Some("plan_id"),
};

#[derive(Debug, Deserialize)]
pub struct PlanRequest {
    pub title: String,
    pub total_minor: i64,
    pub installment_count: i32,
    pub first_due_on: NaiveDate,
    pub invoice_ref: Option<Uuid>,
    pub payer_person_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct PayRequest {
    pub amount_minor: i64,
    /// How it was paid; cash when left out.
    pub channel: Option<String>,
    pub reference: Option<String>,
    /// Required for a transfer: `file:<id>` of its picture or receipt.
    pub proof_file_key: Option<String>,
}

const CHANNELS: [&str; 4] = ["CASH", "TRANSFER", "VA", "QRIS"];

/// Due date of installment number `index` (0 = first), once a month.
pub fn due_date(first: NaiveDate, index: u32) -> NaiveDate {
    first
        .checked_add_months(Months::new(index))
        .unwrap_or(first)
}

pub async fn list_installment_plans(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &PLANS, &query).await?))
}

pub async fn create_installment_plan(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PlanRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let title = common::required(
        &req.title,
        "PLAN_TITLE_REQUIRED",
        "Judul rencana cicilan wajib diisi.",
    )?;
    let total = common::positive_amount(req.total_minor, "INVALID_AMOUNT")?;
    if !(1..=60).contains(&req.installment_count) {
        return Err(AppError::bad_request(
            "INVALID_INSTALLMENT_COUNT",
            "Jumlah angsuran harus 1 sampai 60.",
        ));
    }
    if total < i64::from(req.installment_count) * 100 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Total terlalu kecil untuk dibagi ke semua angsuran.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    ensure_reference(
        &mut *tx,
        "persons",
        "payer_person_id",
        &auth,
        req.payer_person_id,
    )
    .await?;
    let payer = match req.invoice_ref {
        Some(invoice) => {
            let billed = invoice_payer(&mut tx, scope_type, scope_id, invoice, total).await?;
            req.payer_person_id.or(billed)
        }
        None => req.payer_person_id,
    };
    sqlx::query(
        r#"
        INSERT INTO m_installments.ins_plans
            (id, scope_type, scope_id, invoice_ref, payer_person_id, title, total_minor,
             installment_count, first_due_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.invoice_ref)
    .bind(payer)
    .bind(title)
    .bind(total)
    .bind(req.installment_count)
    .bind(req.first_due_on)
    .execute(&mut *tx)
    .await?;
    let parts = common::split_amount(total, i64::from(req.installment_count));
    for (index, amount) in parts.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO m_installments.ins_schedules
                (id, scope_type, scope_id, plan_id, seq, due_on, amount_minor)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(index as i32 + 1)
        .bind(due_date(req.first_due_on, index as u32))
        .bind(amount)
        .execute(&mut *tx)
        .await?;
    }
    let row = common::one(&mut tx, PLANS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Checks the bill a plan is for: it is of this workspace, has no other running plan, and the plan
/// does not ask more than what is still open. The bill stays locked, so two plans or a payment
/// cannot slip in between. Returns the person billed.
async fn invoice_payer(
    conn: &mut sqlx::PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    invoice: Uuid,
    total: i64,
) -> Result<Option<Uuid>, AppError> {
    let bill = bill_port()?
        .open_bill(conn, scope_type.as_str(), scope_id, invoice)
        .await?
        .ok_or_else(|| {
            AppError::bad_request("INVOICE_NOT_FOUND", "Tagihan ini tidak ditemukan.")
        })?;
    if bill.open_minor <= 0 {
        return Err(AppError::conflict(
            "INVOICE_NOT_PAYABLE",
            None,
            "Tagihan ini sudah lunas atau dibatalkan, jadi tidak bisa dicicil.",
        ));
    }
    let running: Option<String> = sqlx::query_scalar(
        "SELECT title FROM m_installments.ins_plans
         WHERE invoice_ref = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'
         LIMIT 1",
    )
    .bind(invoice)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?;
    if let Some(title) = running {
        return Err(AppError::conflict(
            "PLAN_EXISTS",
            None,
            format!("Tagihan ini sudah dicicil lewat rencana \"{title}\"."),
        ));
    }
    if total > bill.open_minor {
        return Err(AppError::bad_request(
            "PLAN_ABOVE_INVOICE",
            format!("Sisa tagihan hanya {}.", rupiah(bill.open_minor)),
        ));
    }
    Ok(bill.person_id)
}

pub async fn set_installment_plan_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    if req.status.trim() == "ACTIVE" {
        ensure_can_resume(&mut tx, scope_type, scope_id, id).await?;
    }
    let row = common::set_status(
        &mut tx,
        PLANS.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["ACTIVE", "CANCELLED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// A cancelled plan of a bill can only run again when the bill still leaves room for it.
async fn ensure_can_resume(
    conn: &mut sqlx::PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    plan: Uuid,
) -> Result<(), AppError> {
    let stopped: Option<(Uuid, i64)> = sqlx::query_as(
        "SELECT p.invoice_ref,
                (SELECT COALESCE(SUM(s.amount_minor - s.paid_minor), 0)::BIGINT
                 FROM m_installments.ins_schedules s WHERE s.plan_id = p.id)
         FROM m_installments.ins_plans p
         WHERE p.id = $1 AND p.scope_type = $2 AND p.scope_id = $3
           AND p.status = 'CANCELLED' AND p.invoice_ref IS NOT NULL",
    )
    .bind(plan)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((invoice, left)) = stopped {
        invoice_payer(conn, scope_type, scope_id, invoice, left).await?;
    }
    Ok(())
}

pub async fn list_installment_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(common::page(&state, &auth, &SCHEDULES, &query).await?))
}

/// Record the payment of one installment. Overpayment is rejected; the plan finishes when
/// all its installments are paid. An installment of a bill is a payment of that bill, with its
/// receipt and journal.
pub async fn pay_installment(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PayRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let amount = common::positive_amount(req.amount_minor, "INVALID_AMOUNT")?;
    let channel = req
        .channel
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or("CASH")
        .to_uppercase();
    if !CHANNELS.contains(&channel.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_CHANNEL",
            "Kanal harus CASH, TRANSFER, VA, atau QRIS. Untuk membayar dari dompet, buka tagihannya.",
        ));
    }
    let proof = bill_port()?
        .check_way(&state, &auth, &channel, req.proof_file_key.as_deref())
        .await?;
    let reference = optional_text(req.reference.as_deref(), "reference", 120)?;
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map_or_else(|| Uuid::now_v7().to_string(), str::to_string);
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    // The bill is locked before its plan, in the same order as a payment of the bill itself.
    let invoice: Option<Uuid> = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT p.invoice_ref FROM m_installments.ins_schedules s
         JOIN m_installments.ins_plans p ON p.id = s.plan_id
         WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    if let Some(invoice) = invoice {
        let bills = bill_port()?;
        bills
            .open_bill(&mut tx, scope_type.as_str(), scope_id, invoice)
            .await?;
        if bills.has_payment(&mut tx, invoice, &key).await? {
            let schedule = common::one(&mut tx, SCHEDULES.table, id, scope_type, scope_id).await?;
            return Ok(Json(ApiResponse::new(schedule)));
        }
    }
    let row = sqlx::query(
        r#"
        SELECT s.plan_id, s.amount_minor, s.paid_minor, p.status
        FROM m_installments.ins_schedules s
        JOIN m_installments.ins_plans p ON p.id = s.plan_id
        WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3
        FOR UPDATE OF s, p
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("SCHEDULE_NOT_FOUND", "Angsuran tidak ditemukan."))?;
    // The plan row is locked too: payments on one plan run one after another, so the
    // completion check below always sees the other schedules' committed payments.
    let plan_id: Uuid = row.get("plan_id");
    let due: i64 = row.get("amount_minor");
    let paid: i64 = row.get("paid_minor");
    let plan_status: String = row.get("status");
    if plan_status != "ACTIVE" {
        return Err(AppError::conflict(
            "PLAN_NOT_ACTIVE",
            None,
            "Rencana cicilan ini tidak aktif.",
        ));
    }
    if paid + amount > due {
        let left = rupiah(due - paid);
        return Err(AppError::bad_request(
            "OVERPAYMENT",
            format!("Sisa angsuran hanya {left}."),
        ));
    }
    sqlx::query(
        r#"
        UPDATE m_installments.ins_schedules
        SET paid_minor = paid_minor + $1,
            paid_at = CASE WHEN paid_minor + $1 >= amount_minor THEN NOW() ELSE paid_at END,
            channel = $5, reference = $6, proof_file_key = $7, updated_at = NOW()
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4
        "#,
    )
    .bind(amount)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&channel)
    .bind(&reference)
    .bind(&proof)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"
        UPDATE m_installments.ins_plans p
        SET status = 'COMPLETED', updated_at = NOW()
        WHERE p.id = $1 AND p.scope_type = $2 AND p.scope_id = $3
          AND NOT EXISTS (
              SELECT 1 FROM m_installments.ins_schedules s
              WHERE s.plan_id = p.id AND s.paid_minor < s.amount_minor)
        "#,
    )
    .bind(plan_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    // After the schedule: the bill then sees this installment paid and settles no other one.
    if let Some(invoice) = invoice {
        bill_port()?
            .pay_bill(
                &mut tx,
                &auth,
                invoice,
                BillPayment {
                    channel: &channel,
                    amount_minor: amount,
                    reference: reference.as_deref(),
                    key: &key,
                    proof: proof.as_deref(),
                },
            )
            .await?;
    }
    let schedule = common::one(&mut tx, SCHEDULES.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(schedule)))
}

/// Arrears: installments of active plans that are past due and not yet paid.
pub async fn installment_arrears(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let items: Value = sqlx::query_scalar(
        r#"
        SELECT COALESCE(jsonb_agg(jsonb_build_object(
                   'schedule_id', s.id, 'plan_id', p.id, 'title', p.title, 'seq', s.seq,
                   'due_on', s.due_on, 'outstanding_minor', s.amount_minor - s.paid_minor)
               ORDER BY s.due_on), '[]'::jsonb)
        FROM m_installments.ins_schedules s
        JOIN m_installments.ins_plans p ON p.id = s.plan_id
        WHERE s.scope_type = $1 AND s.scope_id = $2 AND p.status = 'ACTIVE'
          AND s.due_on < CURRENT_DATE AND s.paid_minor < s.amount_minor
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let total: i64 = items
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.get("outstanding_minor").and_then(Value::as_i64))
                .sum()
        })
        .unwrap_or(0);
    Ok(Json(ApiResponse::new(
        json!({ "items": items, "total_outstanding_minor": total }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_dates_are_monthly_and_clamp_month_end() {
        let first = NaiveDate::from_ymd_opt(2027, 1, 31).unwrap();
        assert_eq!(due_date(first, 0), first);
        assert_eq!(
            due_date(first, 1),
            NaiveDate::from_ymd_opt(2027, 2, 28).unwrap()
        );
        assert_eq!(
            due_date(first, 2),
            NaiveDate::from_ymd_opt(2027, 3, 31).unwrap()
        );
    }
}

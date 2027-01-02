//! Payment receipts: one numbered receipt per payment, installments included.
//!
//! Staff read the receipts of their workspace, families those of their own bills, and anyone
//! holding a printed receipt can check it against the public verification route.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::{
    db::begin_system_tx,
    middleware::AuthContext,
    permissions::{Permission, require_read_permission},
    portal_self,
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, KeysetQuery, PaginatedResponse,
    numbering::{PatternContext, next_number},
    pii,
};
use serde::Serialize;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// The next receipt number of a workspace, in the caller's transaction.
///
/// A pattern without a month can repeat a number after the monthly reset, so numbers that are
/// already on a receipt are skipped.
pub(crate) async fn next_receipt_number(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
) -> Result<String, AppError> {
    loop {
        let number = next_number(
            conn,
            scope_id,
            foundation_id,
            "RECEIPT",
            &PatternContext::default(),
        )
        .await?;
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM m_invoicing.mod_invoice_payments p
                 JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
                 WHERE p.receipt_number = $1 AND i.scope_type = $2 AND i.scope_id = $3)",
        )
        .bind(&number)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_one(&mut *conn)
        .await?;
        if !taken {
            return Ok(number);
        }
    }
}

/// One payment in the list from which a receipt is picked.
#[derive(Debug, Serialize, FromRow)]
pub struct PaymentRow {
    pub id: Uuid,
    pub receipt_number: String,
    pub paid_at: DateTime<Utc>,
    pub amount_minor: i64,
    pub channel: String,
    pub reference: Option<String>,
    /// Picture of the transfer, `file:<id>`.
    pub proof_file_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReceiptItem {
    pub label: String,
    pub amount_minor: i64,
}

#[derive(Debug, Serialize)]
pub struct Receipt {
    pub id: Uuid,
    pub receipt_number: String,
    pub paid_at: DateTime<Utc>,
    pub amount_minor: i64,
    pub channel: String,
    pub reference: Option<String>,
    /// 1 for the first payment of the bill, 2 for the second, and so on.
    pub installment: i64,
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub invoice_title: Option<String>,
    pub due_on: Option<NaiveDate>,
    pub total_minor: i64,
    pub paid_before_minor: i64,
    /// What was left to pay right after this payment.
    pub remaining_minor: i64,
    /// Given back later through credit notes, for the whole bill.
    pub credited_minor: i64,
    pub items: Vec<ReceiptItem>,
    pub payer_name: String,
    pub payer_number: Option<String>,
    pub issuer_name: String,
    /// The staff member who took the money; empty when it was not cash.
    pub received_by: Option<String>,
    /// The Foundation receipt that this payment is a share of.
    pub parent_receipt_number: Option<String>,
    pub verify_url: Option<String>,
}

#[derive(FromRow)]
struct Head {
    receipt_number: String,
    paid_at: DateTime<Utc>,
    amount_minor: i64,
    channel: String,
    reference: Option<String>,
    received_by: Option<String>,
    invoice_id: Uuid,
    scope_type: String,
    scope_id: Uuid,
    invoice_number: String,
    invoice_title: Option<String>,
    due_on: Option<NaiveDate>,
    total_minor: i64,
    student_id: Uuid,
    installment: i64,
    paid_through_minor: i64,
    credited_minor: i64,
    issuer_name: Option<String>,
    issuer_foundation: Option<Uuid>,
}

fn not_found() -> AppError {
    AppError::not_found("RECEIPT_NOT_FOUND", "Kuitansi tidak ditemukan.")
}

/// Callers check who may read the payment before they come here.
async fn load(state: &AppState, payment_id: Uuid) -> Result<Receipt, AppError> {
    // The payer of a Foundation bill is a student of one of its institutions, and a share points
    // to a Foundation receipt; neither is visible inside a single workspace.
    let mut tx = begin_system_tx(&state.pool).await?;
    let head: Head = sqlx::query_as(
        r#"
        SELECT p.receipt_number, p.paid_at, p.amount_minor, p.channel, p.reference,
               u.full_name AS received_by,
               i.id AS invoice_id, i.scope_type, i.scope_id, i.invoice_number,
               i.title AS invoice_title, i.due_on, i.total_minor, i.student_id,
               s.installment, s.paid_through_minor,
               (SELECT COALESCE(SUM(a.amount_minor), 0)::BIGINT
                FROM m_invoicing.mod_invoice_adjustments a
                WHERE a.invoice_id = i.id AND a.kind = 'CREDIT_NOTE' AND a.status = 'APPLIED')
                   AS credited_minor,
               COALESCE(n.name, f.name) AS issuer_name,
               COALESCE(n.foundation_id, f.id) AS issuer_foundation
        FROM m_invoicing.mod_invoice_payments p
        JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
        CROSS JOIN LATERAL (
            SELECT COUNT(*) AS installment, SUM(o.amount_minor)::BIGINT AS paid_through_minor
            FROM m_invoicing.mod_invoice_payments o
            WHERE o.invoice_id = p.invoice_id AND (o.paid_at, o.id) <= (p.paid_at, p.id)
        ) s
        LEFT JOIN core_users u ON u.id = p.paid_by_user_id
        LEFT JOIN core_institutions n ON i.scope_type = 'INSTITUTION' AND n.id = i.scope_id
        LEFT JOIN core_foundations f ON i.scope_type = 'FOUNDATION' AND f.id = i.scope_id
        WHERE p.id = $1
        "#,
    )
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;

    let items: Vec<ReceiptItem> = sqlx::query_as(
        "SELECT label, amount_minor FROM m_invoicing.mod_invoice_ledgers
         WHERE invoice_id = $1 ORDER BY created_at, id",
    )
    .bind(head.invoice_id)
    .fetch_all(&mut *tx)
    .await?;

    let student_scope = if head.scope_type == "FOUNDATION" {
        match head.issuer_foundation {
            Some(foundation) => edutren_core::people::student_person_in_foundation(
                &mut *tx,
                foundation,
                head.student_id,
            )
            .await?
            .map(|(_, institution)| institution),
            None => None,
        }
    } else {
        Some(head.scope_id)
    };
    let student = match student_scope {
        Some(institution) => {
            edutren_core::people::student_report_identity(
                &mut *tx,
                ScopeType::Institution,
                institution,
                head.student_id,
            )
            .await?
        }
        None => None,
    };
    let (payer_name, payer_number) = student
        .map(|(name, nis, _)| (name, nis))
        .unwrap_or_else(|| ("Peserta didik".to_string(), None));

    let parent_id = head
        .reference
        .as_deref()
        .and_then(|reference| reference.strip_prefix("PARENT:"))
        .and_then(|id| id.parse::<Uuid>().ok());
    let parent_receipt_number: Option<String> = match parent_id {
        Some(parent) => {
            sqlx::query_scalar(
                "SELECT receipt_number FROM m_invoicing.mod_invoice_payments WHERE id = $1",
            )
            .bind(parent)
            .fetch_optional(&mut *tx)
            .await?
        }
        None => None,
    };
    tx.commit().await?;

    let verify_url = state
        .config
        .public_app_url
        .as_deref()
        .map(|url| url.trim().trim_end_matches('/'))
        .filter(|url| !url.is_empty())
        .map(|url| format!("{url}/verify/{payment_id}"));
    Ok(Receipt {
        id: payment_id,
        receipt_number: head.receipt_number,
        paid_at: head.paid_at,
        amount_minor: head.amount_minor,
        received_by: head.received_by.filter(|_| head.channel == "CASH"),
        channel: head.channel,
        reference: head.reference.filter(|_| parent_id.is_none()),
        installment: head.installment,
        invoice_id: head.invoice_id,
        invoice_number: head.invoice_number,
        invoice_title: head.invoice_title,
        due_on: head.due_on,
        total_minor: head.total_minor,
        paid_before_minor: head.paid_through_minor - head.amount_minor,
        remaining_minor: (head.total_minor - head.paid_through_minor).max(0),
        credited_minor: head.credited_minor,
        items,
        payer_name,
        payer_number,
        issuer_name: head.issuer_name.unwrap_or_default(),
        parent_receipt_number,
        verify_url,
    })
}

const PAYMENTS_SQL: &str = "SELECT id, receipt_number, paid_at, amount_minor, channel,
            CASE WHEN reference LIKE 'PARENT:%' THEN NULL ELSE reference END AS reference,
            proof_file_key
     FROM m_invoicing.mod_invoice_payments
     WHERE invoice_id = $1 ORDER BY paid_at DESC, id DESC";

/// One payment in the list of the whole workspace.
#[derive(Debug, Serialize, FromRow)]
pub struct WorkspacePaymentRow {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub receipt_number: String,
    pub paid_at: DateTime<Utc>,
    pub amount_minor: i64,
    pub channel: String,
    pub reference: Option<String>,
    pub paid_by_user_id: Uuid,
    /// Picture of the transfer, `file:<id>`.
    pub proof_file_key: Option<String>,
}

/// Payments of every bill of the active workspace, newest first.
pub async fn all_payments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<WorkspacePaymentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let limit = page.limit.unwrap_or(200).clamp(1, 200);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, WorkspacePaymentRow>(
        "SELECT p.id, p.invoice_id, p.receipt_number, p.paid_at, p.amount_minor, p.channel,
                CASE WHEN p.reference LIKE 'PARENT:%' THEN NULL ELSE p.reference END AS reference,
                p.paid_by_user_id, p.proof_file_key
         FROM m_invoicing.mod_invoice_payments p
         JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
         WHERE i.scope_type = $1 AND i.scope_id = $2 AND ($3::uuid IS NULL OR p.id < $3)
         ORDER BY p.id DESC LIMIT $4",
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

/// Payments of one bill, newest first.
pub async fn payments(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(invoice_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PaymentRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    super::get_invoice(&state, &auth, invoice_id).await?;
    let rows = sqlx::query_as(PAYMENTS_SQL)
        .bind(invoice_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// One receipt of the active workspace.
pub async fn receipt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Receipt>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let allowed: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM m_invoicing.mod_invoice_payments p
             JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
             WHERE p.id = $1 AND i.scope_type = $2 AND i.scope_id = $3)",
    )
    .bind(payment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    if !allowed {
        return Err(not_found());
    }
    Ok(Json(ApiResponse::new(load(&state, payment_id).await?)))
}

/// Payments of a bill that belongs to the caller or to a child of the caller.
pub async fn portal_payments(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(invoice_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PaymentRow>>>, AppError> {
    let actor = portal_self::actor(&state, &auth).await?;
    let owned: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (
             SELECT 1 FROM m_invoicing.mod_invoices i
             WHERE i.scope_type = $1 AND i.scope_id = $2 AND {} AND i.id = $4)",
        portal_self::owned_person("i")
    ))
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(invoice_id)
    .fetch_one(&state.pool)
    .await?;
    if !owned {
        return Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        ));
    }
    let rows = sqlx::query_as(PAYMENTS_SQL)
        .bind(invoice_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// One receipt of the caller or of a child of the caller.
pub async fn portal_receipt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Receipt>>, AppError> {
    let actor = portal_self::actor(&state, &auth).await?;
    let owned: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (
             SELECT 1 FROM m_invoicing.mod_invoice_payments p
             JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_id
             WHERE i.scope_type = $1 AND i.scope_id = $2 AND {} AND p.id = $4)",
        portal_self::owned_person("i")
    ))
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(payment_id)
    .fetch_one(&state.pool)
    .await?;
    if !owned {
        return Err(not_found());
    }
    Ok(Json(ApiResponse::new(load(&state, payment_id).await?)))
}

/// What a stranger with the printed receipt may know: enough to compare it, no full name.
#[derive(Debug, Serialize)]
pub struct PublicReceipt {
    pub id: Uuid,
    pub receipt_number: String,
    pub issuer_name: String,
    pub paid_at: DateTime<Utc>,
    pub amount_minor: i64,
    pub remaining_minor: i64,
    pub channel: String,
    pub invoice_number: String,
    pub invoice_title: Option<String>,
    pub payer_masked: String,
    pub credited_minor: i64,
}

pub async fn public_receipt(
    State(state): State<AppState>,
    Path(payment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<PublicReceipt>>, AppError> {
    let receipt = load(&state, payment_id).await?;
    Ok(Json(ApiResponse::new(PublicReceipt {
        id: receipt.id,
        receipt_number: receipt.receipt_number,
        issuer_name: receipt.issuer_name,
        paid_at: receipt.paid_at,
        amount_minor: receipt.amount_minor,
        remaining_minor: receipt.remaining_minor,
        channel: receipt.channel,
        invoice_number: receipt.invoice_number,
        invoice_title: receipt.invoice_title,
        payer_masked: pii::mask_name(&receipt.payer_name),
        credited_minor: receipt.credited_minor,
    })))
}

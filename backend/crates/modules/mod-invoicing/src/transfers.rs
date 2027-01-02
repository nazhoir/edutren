//! Bank transfers a family reports from the portal: the picture of the transfer comes in, the
//! treasurer compares it with the bank statement, and only then the bill counts as paid.
use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::{
    db::begin_tenant_tx,
    files::{self, FilePurpose, MediaLinkDto, PrivateFileDto},
    input::{field_error, not_in_future, one_of, optional_text, required_text},
    middleware::AuthContext,
    notifications::{self, NotifyEvent},
    permissions::{Permission, require_permission, require_read_permission},
    portal_self, refs,
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, KeysetQuery, PaginatedResponse, money::rupiah,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{InvoiceRow, accounts, keep_proof, lock_invoice, record_payment_in_tx};

#[derive(Debug, Serialize, FromRow)]
pub struct TransferRow {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub invoice_number: String,
    pub invoice_title: Option<String>,
    pub student_id: Uuid,
    #[sqlx(default)]
    pub student_name: Option<String>,
    pub account_label: String,
    pub amount_minor: i64,
    pub paid_on: NaiveDate,
    pub sender_name: String,
    pub note: Option<String>,
    pub status: String,
    pub review_note: Option<String>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub payment_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    /// Still open on the bill.
    pub open_minor: i64,
    /// Other transfers of this workspace that came with the very same file.
    pub same_proof: i64,
}

const SELECT: &str =
    "SELECT c.id, c.invoice_id, i.invoice_number, i.title AS invoice_title, i.student_id,
        c.account_label, c.amount_minor, c.paid_on, c.sender_name, c.note, c.status,
        c.review_note, c.reviewed_at, c.payment_id, c.created_at,
        CASE WHEN i.status IN ('VOID', 'CREDITED') THEN 0
             ELSE i.total_minor - i.paid_minor END AS open_minor,
        (SELECT COUNT(*) FROM m_invoicing.mod_payment_confirmations o
         JOIN core_private_files g ON 'file:' || g.id::text = o.proof_file_key
         WHERE o.scope_type = c.scope_type AND o.scope_id = c.scope_id AND o.id <> c.id
           AND o.status <> 'REJECTED'
           AND g.sha256 = (SELECT f.sha256 FROM core_private_files f
                           WHERE 'file:' || f.id::text = c.proof_file_key)) AS same_proof
     FROM m_invoicing.mod_payment_confirmations c
     JOIN m_invoicing.mod_invoices i ON i.id = c.invoice_id
     WHERE c.scope_type = $1 AND c.scope_id = $2";

/// `GET /invoicing/transfers`: newest first.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TransferRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut rows: Vec<TransferRow> = sqlx::query_as(&format!(
        "{SELECT} AND ($3::uuid IS NULL OR c.id < $3) ORDER BY c.id DESC LIMIT $4"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    add_names(&state, scope_type, scope_id, &mut rows).await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn add_names(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    rows: &mut [TransferRow],
) -> Result<(), AppError> {
    let mut ids: Vec<Uuid> = rows.iter().map(|row| row.student_id).collect();
    ids.sort_unstable();
    ids.dedup();
    let names = refs::labels(
        &state.pool,
        "students",
        scope_type.as_str(),
        scope_id,
        None,
        &ids,
    )
    .await?;
    for row in rows {
        row.student_name = names.get(&row.student_id).cloned();
    }
    Ok(())
}

/// `GET /invoicing/transfers/{id}/proof`: a link of a few minutes to the picture.
pub async fn proof(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<MediaLinkDto>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let key: String = sqlx::query_scalar(
        "SELECT proof_file_key FROM m_invoicing.mod_payment_confirmations
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(not_found)?;
    let file = files::parse_file_ref(&key).ok_or_else(not_found)?;
    Ok(Json(ApiResponse::new(
        files::link_checked(&state, &auth, file, FilePurpose::PaymentProof).await?,
    )))
}

fn not_found() -> AppError {
    AppError::not_found("TRANSFER_NOT_FOUND", "Bukti transfer tidak ditemukan.")
}

/// Whether a transfer for this bill still waits for the treasurer.
pub(crate) async fn waiting(pool: &PgPool, invoice_id: Uuid) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_payment_confirmations
         WHERE invoice_id = $1 AND status = 'PENDING')",
    )
    .bind(invoice_id)
    .fetch_one(pool)
    .await?)
}

#[derive(Debug, Deserialize)]
pub struct ReviewRequest {
    /// `APPROVED` or `REJECTED`.
    pub decision: String,
    /// What really came in, when it differs from what the family typed.
    pub amount_minor: Option<i64>,
    /// Told to the family; required for a rejection.
    pub reason: Option<String>,
}

#[derive(FromRow)]
struct Pending {
    invoice_id: Uuid,
    account_id: Option<Uuid>,
    amount_minor: i64,
    sender_name: String,
    proof_file_key: String,
    status: String,
    submitted_by: Uuid,
}

/// `POST /invoicing/transfers/{id}/review`: accepting records the payment with its receipt and
/// journal in the same transaction.
pub async fn review(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviewRequest>,
) -> Result<Json<ApiResponse<TransferRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let decision = one_of(&req.decision, "decision", &["APPROVED", "REJECTED"])?;
    let reason = optional_text(req.reason.as_deref(), "reason", 300)?;
    if decision == "REJECTED" && reason.is_none() {
        return Err(field_error(
            "reason",
            "REASON_REQUIRED",
            "Tulis alasannya agar wali tahu apa yang harus diperbaiki.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let pending: Pending = sqlx::query_as(
        "SELECT invoice_id, account_id, amount_minor, sender_name, proof_file_key, status, submitted_by
         FROM m_invoicing.mod_payment_confirmations
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(not_found)?;
    if pending.status != "PENDING" {
        return Err(AppError::conflict(
            "TRANSFER_REVIEWED",
            None,
            "Bukti transfer ini sudah diperiksa.",
        ));
    }
    let amount = req.amount_minor.unwrap_or(pending.amount_minor);
    let mut payment_id: Option<Uuid> = None;
    if decision == "APPROVED" {
        let key = format!("transfer:{id}");
        record_payment_in_tx(
            &mut tx,
            &auth,
            pending.invoice_id,
            "TRANSFER",
            amount,
            &key,
            Some(&format!("a.n. {}", pending.sender_name)),
        )
        .await?;
        keep_proof(
            &mut tx,
            pending.invoice_id,
            &key,
            pending.account_id,
            Some(&pending.proof_file_key),
        )
        .await?;
        payment_id = sqlx::query_scalar(
            "SELECT id FROM m_invoicing.mod_invoice_payments
             WHERE invoice_id = $1 AND idempotency_key = $2",
        )
        .bind(pending.invoice_id)
        .bind(&key)
        .fetch_optional(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE m_invoicing.mod_payment_confirmations
         SET status = $4, review_note = $5, reviewed_by = $6, reviewed_at = NOW(),
             payment_id = $7, amount_minor = $8, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(decision)
    .bind(&reason)
    .bind(auth.user_id)
    .bind(payment_id)
    .bind(if decision == "APPROVED" {
        amount
    } else {
        pending.amount_minor
    })
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        id,
        if decision == "APPROVED" {
            "TRANSFER_APPROVED"
        } else {
            "TRANSFER_REJECTED"
        },
        json!({
            "invoice_id": pending.invoice_id, "reported_minor": pending.amount_minor,
            "amount_minor": amount, "reason": reason, "payment_id": payment_id,
        }),
    )
    .await?;
    tell_family(
        &state,
        &mut tx,
        &auth,
        &pending,
        decision,
        amount,
        reason.as_deref(),
    )
    .await?;
    let mut row: TransferRow = sqlx::query_as(&format!("{SELECT} AND c.id = $3"))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    add_names(&state, scope_type, scope_id, std::slice::from_mut(&mut row)).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Title and pupil of a bill, for messages about it.
pub(crate) async fn names_of(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    invoice_id: Uuid,
) -> Result<(String, String, Option<Uuid>), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (title, student, person): (String, Uuid, Option<Uuid>) = sqlx::query_as(
        "SELECT COALESCE(title, invoice_number), student_id, person_id
         FROM m_invoicing.mod_invoices
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(invoice_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    let name = refs::labels(
        &state.pool,
        "students",
        scope_type.as_str(),
        scope_id,
        None,
        &[student],
    )
    .await?
    .remove(&student)
    .unwrap_or_else(|| "peserta didik".to_string());
    Ok((title, name, person))
}

async fn tell_family(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    pending: &Pending,
    decision: &str,
    amount: i64,
    reason: Option<&str>,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (title, student, person) = names_of(state, tx, auth, pending.invoice_id).await?;
    // Pupils report their own transfers; everyone else here is a guardian.
    let own: bool = sqlx::query_scalar(
        "SELECT COALESCE((SELECT person_id = $2 FROM core_users WHERE id = $1), FALSE)",
    )
    .bind(pending.submitted_by)
    .bind(person)
    .fetch_one(&mut **tx)
    .await?;
    let approved = decision == "APPROVED";
    notifications::publish(
        state,
        tx,
        NotifyEvent {
            scope_type,
            scope_id,
            user_id: Some(pending.submitted_by),
            role_code: None,
            audience: if own { "siswa" } else { "wali" },
            kind: if approved { "INFO" } else { "WARNING" },
            event_code: if approved {
                "invoicing.transfer.approved"
            } else {
                "invoicing.transfer.rejected"
            },
            link: Some(if own {
                "/student/invoices"
            } else {
                "/guardian/invoices"
            }),
            dedupe_key: None,
            vars: vars([
                ("title", title),
                ("student", student),
                ("amount", rupiah(amount)),
                ("reason", sentence(reason.unwrap_or_default())),
            ]),
        },
    )
    .await?;
    Ok(())
}

/// The reason is followed by another sentence in the message.
fn sentence(text: &str) -> String {
    if text.is_empty() || text.ends_with(['.', '!', '?']) {
        text.to_string()
    } else {
        format!("{text}.")
    }
}

pub(crate) fn vars<const N: usize>(pairs: [(&str, String); N]) -> Map<String, Value> {
    pairs
        .into_iter()
        .map(|(key, value)| (key.to_string(), Value::from(value)))
        .collect()
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    id: Uuid,
    action: &'static str,
    after: Value,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_payment_confirmations",
            entity_id: id,
            action,
            before_state: None,
            after_state: Some(after),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// The bill is the caller's own or a child's, and still has something to pay.
pub(crate) async fn ensure_own_open_bill(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
) -> Result<(), AppError> {
    let actor = portal_self::actor(state, auth).await?;
    let open: Option<i64> = sqlx::query_scalar(&format!(
        "SELECT CASE WHEN i.status IN ('VOID', 'CREDITED') THEN 0
                     ELSE i.total_minor - i.paid_minor END
         FROM m_invoicing.mod_invoices i
         WHERE i.scope_type = $1 AND i.scope_id = $2 AND {} AND i.id = $4",
        portal_self::owned_person("i")
    ))
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(invoice_id)
    .fetch_optional(&state.pool)
    .await?;
    match open {
        None => Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        )),
        Some(0) => Err(AppError::conflict(
            "INVOICE_NOT_PAYABLE",
            None,
            "Tagihan ini sudah lunas atau dibatalkan.",
        )),
        Some(_) => Ok(()),
    }
}

#[derive(Debug, Deserialize)]
pub struct UploadProof {
    pub file_name: String,
    pub mime_type: String,
    pub content_base64: String,
}

/// `POST /portal/invoicing/{id}/transfer-proof`: families hold no permission for the file route.
pub async fn portal_upload(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UploadProof>,
) -> Result<Json<ApiResponse<PrivateFileDto>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    ensure_own_open_bill(&state, &auth, id).await?;
    Ok(Json(ApiResponse::new(
        files::store_private(
            &state,
            &auth,
            FilePurpose::PaymentProof,
            &req.file_name,
            &req.mime_type,
            &req.content_base64,
        )
        .await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct TransferRequest {
    pub account_id: Uuid,
    pub amount_minor: i64,
    pub paid_on: NaiveDate,
    pub sender_name: String,
    pub proof_file_key: String,
    pub note: Option<String>,
}

/// `POST /portal/invoicing/{id}/transfers`: reports a transfer; the bill changes once the
/// treasurer accepts it.
pub async fn portal_submit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TransferRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    ensure_own_open_bill(&state, &auth, id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sender = required_text(&req.sender_name, "sender_name", 120)?;
    let note = optional_text(req.note.as_deref(), "note", 300)?;
    let paid_on = not_in_future(req.paid_on, "paid_on")?;
    let account = accounts::pick(&state, &auth, req.account_id).await?;
    let proof = accounts::ensure_proof(&state, &auth, Some(&req.proof_file_key)).await?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (invoice, _) = lock_invoice(&mut tx, &auth, id, "").await?;
    let open = invoice.total_minor - invoice.paid_minor;
    if req.amount_minor <= 0 || req.amount_minor > open {
        return Err(field_error(
            "amount_minor",
            "INVALID_PAYMENT",
            format!("Isi nominal sampai {}, yaitu sisa tagihan.", rupiah(open)),
        ));
    }
    let uploaded: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_private_files
         WHERE 'file:' || id::text = $1 AND created_by = $2)",
    )
    .bind(&proof)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    let waiting: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_payment_confirmations
         WHERE invoice_id = $1 AND status = 'PENDING')",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !uploaded {
        return Err(AppError::not_found(
            "FILE_NOT_FOUND",
            "Berkas tidak ditemukan.",
        ));
    }
    if waiting {
        return Err(AppError::conflict(
            "TRANSFER_PENDING",
            None,
            "Bukti transfer sebelumnya untuk tagihan ini masih diperiksa. Tunggu kabar dari bagian keuangan.",
        ));
    }
    let confirmation = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_invoicing.mod_payment_confirmations
            (id, scope_type, scope_id, invoice_id, account_id, account_label, amount_minor,
             paid_on, sender_name, proof_file_key, note, submitted_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(confirmation)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(account.id)
    .bind(account.label())
    .bind(req.amount_minor)
    .bind(paid_on)
    .bind(&sender)
    .bind(&proof)
    .bind(&note)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        confirmation,
        "TRANSFER_SUBMITTED",
        json!({ "invoice_id": id, "amount_minor": req.amount_minor, "paid_on": paid_on }),
    )
    .await?;
    let (title, student, _) = names_of(&state, &mut tx, &auth, id).await?;
    notifications::tell_role(
        &state,
        &mut tx,
        scope_type,
        scope_id,
        "TREASURER",
        "invoicing.transfer.submitted",
        "/modules/payments/transfers",
        vars([
            ("title", title),
            ("student", student),
            ("sender", sender),
            ("amount", rupiah(req.amount_minor)),
        ]),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(invoice)))
}

#[cfg(test)]
mod tests {
    use super::sentence;

    #[test]
    fn a_reason_ends_as_a_sentence() {
        assert_eq!(sentence("nominal tidak cocok"), "nominal tidak cocok.");
        assert_eq!(sentence("Buram."), "Buram.");
        assert_eq!(sentence(""), "");
    }
}

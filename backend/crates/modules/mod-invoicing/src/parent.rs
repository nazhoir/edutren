//! Foundation parent bills + allocation per institution.
//!
//! Parent bills are owned by the foundation; child bills stay owned by their
//! institutions (`scope_type = INSTITUTION`). One idempotent parent payment
//! is split into the child bills and each unit's cash book in one transaction.

use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use edutren_core::{
    db::begin_system_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use super::{InvoiceItem, InvoiceRow, PayRequest};

#[derive(Debug, Deserialize)]
pub struct AllocationRequest {
    pub institution_id: Uuid,
    pub amount_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct ParentInvoiceRequest {
    pub student_id: Uuid,
    pub items: Vec<InvoiceItem>,
    pub allocations: Vec<AllocationRequest>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AllocationRow {
    pub id: Uuid,
    pub parent_invoice_id: Uuid,
    pub institution_id: Uuid,
    pub child_invoice_id: Option<Uuid>,
    pub amount_minor: i64,
}

#[derive(Debug, Serialize)]
pub struct ParentInvoiceDto {
    #[serde(flatten)]
    pub invoice: InvoiceRow,
    pub allocations: Vec<AllocationRow>,
}

fn foundation_scope(auth: &AuthContext) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if scope_type != ScopeType::Foundation {
        return Err(AppError::forbidden(
            "FOUNDATION_SCOPE_REQUIRED",
            None,
            "Tagihan induk hanya dapat dibuat dari ruang kerja yayasan.",
        ));
    }
    Ok(scope_id)
}

pub async fn create_parent_invoice(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ParentInvoiceRequest>,
) -> Result<Json<ApiResponse<ParentInvoiceDto>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let foundation_id = foundation_scope(&auth)?;
    if req.items.is_empty() || req.allocations.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_INVOICE",
            "Tagihan induk harus punya item dan alokasi lembaga.",
        ));
    }
    if req
        .items
        .iter()
        .any(|item| item.label.trim().is_empty() || item.amount_minor <= 0)
    {
        return Err(AppError::bad_request(
            "INVALID_INVOICE_ITEM",
            "Setiap item harus punya label dan jumlah positif.",
        ));
    }
    if req.allocations.iter().any(|alloc| alloc.amount_minor <= 0) {
        return Err(AppError::bad_request(
            "INVALID_ALLOCATION",
            "Alokasi lembaga harus bernilai positif.",
        ));
    }
    let mut institutions: Vec<Uuid> = req
        .allocations
        .iter()
        .map(|alloc| alloc.institution_id)
        .collect();
    institutions.sort();
    institutions.dedup();
    if institutions.len() != req.allocations.len() {
        return Err(AppError::bad_request(
            "DUPLICATE_ALLOCATION",
            "Satu lembaga hanya boleh muncul sekali dalam alokasi.",
        ));
    }
    let total: i64 = req.items.iter().map(|item| item.amount_minor).sum();
    let allocated: i64 = req.allocations.iter().map(|alloc| alloc.amount_minor).sum();
    if total != allocated {
        return Err(AppError::bad_request(
            "ALLOCATION_TOTAL_MISMATCH",
            "Jumlah alokasi harus sama dengan total tagihan induk.",
        ));
    }

    let parent_id = Uuid::now_v7();
    let mut tx = begin_system_tx(&state.pool).await?;
    let valid_institutions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_institutions WHERE id = ANY($1) AND foundation_id = $2",
    )
    .bind(&institutions)
    .bind(foundation_id)
    .fetch_one(&mut *tx)
    .await?;
    if valid_institutions != institutions.len() as i64 {
        return Err(AppError::bad_request(
            "INSTITUTION_OUTSIDE_FOUNDATION",
            "Alokasi memuat lembaga di luar yayasan ini.",
        ));
    }
    let (person_id, student_institution) =
        edutren_core::people::student_person_in_foundation(&mut *tx, foundation_id, req.student_id)
            .await?
            .ok_or_else(|| AppError::not_found("STUDENT_NOT_FOUND", "Siswa tidak ditemukan."))?;
    edutren_core::people::assert_role(
        &mut *tx,
        person_id,
        edutren_core::people::PersonRole::Student,
        ScopeType::Institution,
        student_institution,
    )
    .await?;

    let parent_number =
        SequenceNumberEngine::next_formatted(&mut tx, foundation_id, "invoice", "INV").await?;
    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor)
        VALUES ($1, 'FOUNDATION', $2, $3, $4, $5, $6)
        "#,
    )
    .bind(parent_id)
    .bind(foundation_id)
    .bind(&parent_number)
    .bind(req.student_id)
    .bind(person_id)
    .bind(total)
    .execute(&mut *tx)
    .await?;
    for item in &req.items {
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(parent_id)
        .bind(item.label.trim())
        .bind(item.amount_minor)
        .execute(&mut *tx)
        .await?;
    }

    for alloc in &req.allocations {
        let child_id = Uuid::now_v7();
        let child_number =
            SequenceNumberEngine::next_formatted(&mut tx, alloc.institution_id, "invoice", "INV")
                .await?;
        sqlx::query(
            r#"
            INSERT INTO m_invoicing.mod_invoices
                (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor,
                 parent_invoice_id)
            VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(child_id)
        .bind(alloc.institution_id)
        .bind(&child_number)
        .bind(req.student_id)
        .bind(person_id)
        .bind(alloc.amount_minor)
        .bind(parent_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(child_id)
        .bind(format!("Alokasi tagihan induk {parent_number}"))
        .bind(alloc.amount_minor)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO m_invoicing.mod_invoice_allocations
                (id, parent_invoice_id, institution_id, child_invoice_id, amount_minor)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(parent_id)
        .bind(alloc.institution_id)
        .bind(child_id)
        .bind(alloc.amount_minor)
        .execute(&mut *tx)
        .await?;
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(foundation_id),
            institution_id: None,
            entity_table: "mod_invoices",
            entity_id: parent_id,
            action: "INVOICE_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "total_minor": total,
                "student_id": req.student_id,
                "allocations": req.allocations.iter().map(|alloc| serde_json::json!({
                    "institution_id": alloc.institution_id,
                    "amount_minor": alloc.amount_minor,
                })).collect::<Vec<_>>(),
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let invoice = super::fetch_invoice(&state, parent_id).await?;
    let allocations = sqlx::query_as::<_, AllocationRow>(
        "SELECT id, parent_invoice_id, institution_id, child_invoice_id, amount_minor
         FROM m_invoicing.mod_invoice_allocations WHERE parent_invoice_id = $1 ORDER BY created_at, id",
    )
    .bind(parent_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(ParentInvoiceDto {
        invoice,
        allocations,
    })))
}

/// A single payment on a parent bill, idempotent at the parent level,
/// splitting the receipt into child bills and each unit's books in one transaction.
pub async fn pay_parent_invoice(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let foundation_id = foundation_scope(&auth)?;
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_PAYMENT",
            "Jumlah pembayaran harus positif.",
        ));
    }
    let channel = req.channel.trim().to_uppercase();
    // A bill of the Foundation is split over its institutions; a wallet pays the bill of one.
    if channel == "WALLET" || req.wallet_minor.is_some_and(|part| part != 0) {
        return Err(AppError::bad_request(
            "PAY_FROM_WALLET",
            "Tagihan induk Yayasan belum bisa dibayar dari dompet. Pilih kanal lain.",
        ));
    }
    if !matches!(channel.as_str(), "CASH" | "TRANSFER" | "VA" | "QRIS") {
        return Err(AppError::bad_request(
            "INVALID_CHANNEL",
            "Kanal harus CASH, TRANSFER, VA, atau QRIS.",
        ));
    }
    let proof = super::check_way(&state, &auth, &channel, req.proof_file_key.as_deref()).await?;
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::now_v7().to_string());
    if key.len() > 120 {
        return Err(AppError::bad_request(
            "INVALID_IDEMPOTENCY_KEY",
            "Idempotency-Key wajib 1-120 karakter.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let invoice: Option<InvoiceRow> = sqlx::query_as(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor,
               paid_minor, status, channel, created_at, title, due_on
        FROM m_invoicing.mod_invoices
        WHERE id = $1 AND scope_type = 'FOUNDATION' AND scope_id = $2
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?;
    let invoice = invoice.ok_or_else(|| {
        AppError::not_found("INVOICE_NOT_FOUND", "Tagihan induk tidak ditemukan.")
    })?;
    let replayed: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_invoicing.mod_invoice_payments WHERE invoice_id = $1 AND idempotency_key = $2",
    )
    .bind(id)
    .bind(&key)
    .fetch_optional(&mut *tx)
    .await?;
    if replayed.is_some() {
        tx.commit().await?;
        return Ok(Json(ApiResponse::new(invoice)));
    }
    if matches!(invoice.status.as_str(), "VOID" | "CREDITED") {
        return Err(AppError::conflict(
            "INVOICE_NOT_PAYABLE",
            None,
            "Tagihan yang dibatalkan atau dikreditkan tidak dapat dibayar.",
        ));
    }
    if invoice.paid_minor >= invoice.total_minor {
        return Err(AppError::conflict(
            "ALREADY_PAID",
            None,
            "Tagihan sudah lunas.",
        ));
    }
    if invoice.paid_minor + req.amount_minor > invoice.total_minor {
        return Err(AppError::bad_request(
            "OVERPAYMENT",
            "Jumlah pembayaran melebihi sisa tagihan.",
        ));
    }

    let payment_id = Uuid::now_v7();
    let receipt_number = super::receipts::next_receipt_number(
        &mut tx,
        "FOUNDATION",
        foundation_id,
        Some(foundation_id),
    )
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoice_payments
            (id, invoice_id, amount_minor, channel, reference, idempotency_key, paid_by_user_id,
             receipt_number, proof_file_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(payment_id)
    .bind(id)
    .bind(req.amount_minor)
    .bind(&channel)
    .bind(req.reference.as_deref())
    .bind(&key)
    .bind(auth.user_id)
    .bind(&receipt_number)
    .bind(&proof)
    .execute(&mut *tx)
    .await?;
    let new_paid = invoice.paid_minor + req.amount_minor;
    let status = if new_paid == invoice.total_minor {
        "PAID"
    } else {
        "PARTIAL"
    };
    sqlx::query(
        "UPDATE m_invoicing.mod_invoices SET paid_minor = $1, status = $2, channel = $3
         WHERE id = $4 AND scope_type = 'FOUNDATION' AND scope_id = $5",
    )
    .bind(new_paid)
    .bind(status)
    .bind(&channel)
    .bind(id)
    .bind(foundation_id)
    .execute(&mut *tx)
    .await?;

    let allocations: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(
        "SELECT child_invoice_id, institution_id, amount_minor
         FROM m_invoicing.mod_invoice_allocations
         WHERE parent_invoice_id = $1 AND child_invoice_id IS NOT NULL
         ORDER BY created_at, id
         FOR UPDATE",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let mut remaining = req.amount_minor;
    for (child_id, institution_id, _allocated) in allocations {
        if remaining <= 0 {
            break;
        }
        let child: Option<(i64, i64, String)> = sqlx::query_as(
            "SELECT total_minor, paid_minor, status FROM m_invoicing.mod_invoices
             WHERE id = $1 AND scope_type = 'INSTITUTION' AND scope_id = $2 FOR UPDATE",
        )
        .bind(child_id)
        .bind(institution_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((child_total, child_paid, child_status)) = child else {
            continue;
        };
        if matches!(child_status.as_str(), "VOID" | "CREDITED") || child_paid >= child_total {
            continue;
        }
        let due = child_total - child_paid;
        let applied = remaining.min(due);
        let child_payment_id = Uuid::now_v7();
        let child_key: String = format!("SPLIT:{payment_id}:{child_id}")
            .chars()
            .take(120)
            .collect();
        let child_receipt = super::receipts::next_receipt_number(
            &mut tx,
            "INSTITUTION",
            institution_id,
            Some(foundation_id),
        )
        .await?;
        sqlx::query(
            r#"
            INSERT INTO m_invoicing.mod_invoice_payments
                (id, invoice_id, amount_minor, channel, reference, idempotency_key,
                 paid_by_user_id, receipt_number)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(child_payment_id)
        .bind(child_id)
        .bind(applied)
        .bind(&channel)
        .bind(format!("PARENT:{payment_id}"))
        .bind(&child_key)
        .bind(auth.user_id)
        .bind(&child_receipt)
        .execute(&mut *tx)
        .await?;
        let child_new_paid = child_paid + applied;
        let child_new_status = if child_new_paid >= child_total {
            "PAID"
        } else {
            "PARTIAL"
        };
        sqlx::query(
            "UPDATE m_invoicing.mod_invoices SET paid_minor = $1, status = $2, channel = $3
             WHERE id = $4 AND scope_type = 'INSTITUTION' AND scope_id = $5",
        )
        .bind(child_new_paid)
        .bind(child_new_status)
        .bind(&channel)
        .bind(child_id)
        .bind(institution_id)
        .execute(&mut *tx)
        .await?;
        edutren_shared::journal::post_journal_in_tx(
            &mut tx,
            "INSTITUTION",
            institution_id,
            "invoice_payment",
            child_payment_id,
            &format!("Bagian pembayaran tagihan induk {}", invoice.invoice_number),
            &[
                edutren_shared::journal::JournalEntryLine {
                    mapping_key: "CASH",
                    debit_minor: applied,
                    credit_minor: 0,
                },
                edutren_shared::journal::JournalEntryLine {
                    mapping_key: "REVENUE",
                    debit_minor: 0,
                    credit_minor: applied,
                },
            ],
        )
        .await?;
        remaining -= applied;
    }
    if remaining > 0 {
        return Err(AppError::conflict(
            "ALLOCATION_MISMATCH",
            None,
            "Saldo alokasi tagihan anak tidak mencukupi pembayaran induk.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(foundation_id),
            institution_id: None,
            entity_table: "mod_invoices",
            entity_id: id,
            action: "PAYMENT_RECORDED",
            before_state: Some(serde_json::json!({
                "paid_minor": invoice.paid_minor,
                "status": invoice.status,
            })),
            after_state: Some(serde_json::json!({
                "paid_minor": new_paid,
                "status": status,
                "channel": channel,
                "amount_minor": req.amount_minor,
                "reference": req.reference,
                "receipt_number": receipt_number,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let row = super::fetch_invoice(&state, id).await?;
    Ok(Json(ApiResponse::new(row)))
}

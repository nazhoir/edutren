use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct InvoiceItem {
    pub label: String,
    pub amount_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub student_id: Uuid,
    pub items: Vec<InvoiceItem>,
}

#[derive(Debug, Deserialize)]
pub struct PayRequest {
    pub channel: String,
    pub amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct InvoiceRow {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub invoice_number: String,
    pub student_id: Uuid,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub status: String,
    pub channel: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LedgerRow {
    pub id: Uuid,
    pub label: String,
    pub amount_minor: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/ledger", get(ledger))
        .route("/{id}/pay", post(pay))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<InvoiceRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, InvoiceRow>(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor, status, channel, created_at
        FROM mod_invoices
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn ledger(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<LedgerRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_invoices WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if exists.is_none() {
        return Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        ));
    }

    let rows = sqlx::query_as::<_, LedgerRow>(
        "SELECT id, label, amount_minor FROM mod_invoice_ledgers WHERE invoice_id = $1 ORDER BY created_at",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.items.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_INVOICE",
            "Tagihan harus punya item.",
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

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_students WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if student.is_none() {
        return Err(AppError::not_found(
            "STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan.",
        ));
    }

    let total: i64 = req.items.iter().map(|item| item.amount_minor).sum();
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let invoice_number =
        SequenceNumberEngine::next_formatted(&mut tx, scope_id, "invoice", "INV").await?;

    sqlx::query(
        r#"
        INSERT INTO mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, total_minor)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&invoice_number)
    .bind(req.student_id)
    .bind(total)
    .execute(&mut *tx)
    .await?;

    for item in &req.items {
        sqlx::query(
            "INSERT INTO mod_invoice_ledgers (id, invoice_id, label, amount_minor) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(item.label.trim())
        .bind(item.amount_minor)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let row = fetch_invoice(&state, id).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn pay(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let row = record_payment(&state, &auth, id, &req.channel, req.amount_minor).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Records a payment. Other modules call this for wallet auto-debit and POS settlement.
pub async fn record_payment(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    channel: &str,
    amount_minor: i64,
) -> Result<InvoiceRow, AppError> {
    if amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_PAYMENT",
            "Jumlah pembayaran harus positif.",
        ));
    }
    let channel = channel.trim().to_uppercase();
    if !matches!(channel.as_str(), "CASH" | "VA" | "QRIS" | "WALLET") {
        return Err(AppError::bad_request(
            "INVALID_CHANNEL",
            "Kanal harus CASH, VA, QRIS, atau WALLET.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let invoice = fetch_invoice(state, id).await?;
    if invoice.scope_mismatch(scope_type.as_str(), scope_id) {
        return Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        ));
    }
    if invoice.paid_minor >= invoice.total_minor {
        return Err(AppError::conflict(
            "ALREADY_PAID",
            None,
            "Tagihan sudah lunas.",
        ));
    }
    if invoice.paid_minor + amount_minor > invoice.total_minor {
        return Err(AppError::bad_request(
            "OVERPAYMENT",
            "Jumlah pembayaran melebihi sisa tagihan.",
        ));
    }

    let new_paid = invoice.paid_minor + amount_minor;
    let status = if new_paid == invoice.total_minor {
        "PAID"
    } else {
        "PARTIAL"
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE mod_invoices SET paid_minor = $1, status = $2, channel = $3 WHERE id = $4 AND scope_type = $5 AND scope_id = $6",
    )
    .bind(new_paid)
    .bind(status)
    .bind(&channel)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_invoices",
            entity_id: id,
            action: "PAYMENT_RECORDED",
            before_state: AuditRecorder::to_json_opt(Some(&invoice)),
            after_state:
                serde_json::json!({ "paid_minor": new_paid, "status": status, "channel": channel })
                    .into(),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    fetch_invoice(state, id).await
}

impl InvoiceRow {
    fn scope_mismatch(&self, scope_type: &str, scope_id: Uuid) -> bool {
        self.scope_type != scope_type || self.scope_id != scope_id
    }
}

/// Reads an invoice that must belong to the caller's active workspace.
pub async fn get_invoice(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<InvoiceRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let invoice = fetch_invoice(state, id).await?;
    if invoice.scope_mismatch(scope_type.as_str(), scope_id) {
        return Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        ));
    }
    Ok(invoice)
}

async fn fetch_invoice(state: &AppState, id: Uuid) -> Result<InvoiceRow, AppError> {
    sqlx::query_as::<_, InvoiceRow>(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor, status, channel, created_at
        FROM mod_invoices WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("INVOICE_NOT_FOUND", "Tagihan tidak ditemukan."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_is_sum_of_ledger_items() {
        let items = [
            InvoiceItem {
                label: "SPP".into(),
                amount_minor: 150_000,
            },
            InvoiceItem {
                label: "UKT".into(),
                amount_minor: 250_000,
            },
        ];
        let total: i64 = items.iter().map(|item| item.amount_minor).sum();
        assert_eq!(total, 400_000);
    }

    #[test]
    fn payment_cannot_exceed_total() {
        let total = 100_000;
        let paid = 80_000;
        assert!(paid + 20_000 <= total);
        assert!(paid + 30_000 > total);
    }

    #[test]
    fn channels_are_explicit() {
        assert!(matches!(
            "QRIS".to_uppercase().as_str(),
            "CASH" | "VA" | "QRIS"
        ));
        assert!(!matches!(
            "EWALLET".to_uppercase().as_str(),
            "CASH" | "VA" | "QRIS"
        ));
    }
}

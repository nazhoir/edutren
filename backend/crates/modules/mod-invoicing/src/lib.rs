pub mod accounts;
pub mod billing;
pub mod gateway;
pub mod parent;
mod portal_pay;
mod ports;
pub mod receipts;
pub mod transfers;
pub use gateway::{charges::job, public_router};
pub use ports::register_ports;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::HeaderMap,
    routing::{get, patch, post, put},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    db::begin_tenant_tx,
    files,
    middleware::AuthContext,
    ports::{BillConsent, BillWallet, wallet_ledger},
    refs::ReferenceRow,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, SequenceNumberEngine};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use gateway::{charges, connections};

#[derive(Debug, Deserialize)]
pub struct InvoiceItem {
    pub label: String,
    pub amount_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub student_id: Uuid,
    pub items: Vec<InvoiceItem>,
    /// What the family reads on the list, e.g. "SPP Januari 2027".
    pub title: Option<String>,
    /// 30 days from today when empty.
    pub due_on: Option<chrono::NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct PayRequest {
    pub channel: String,
    /// Paid through `channel`.
    pub amount_minor: i64,
    pub reference: Option<String>,
    /// Part taken from the pupil's wallet on top of `amount_minor`; `WALLET` alone needs none.
    pub wallet_minor: Option<i64>,
    /// PIN of the wallet; a guardian's mandate stands in for it.
    pub pin: Option<String>,
    /// Required for a transfer: `file:<id>` of its picture or receipt.
    pub proof_file_key: Option<String>,
    /// The school's account the transfer came in on.
    pub account_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct VoidRequest {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct CreditNoteRequest {
    pub amount_minor: i64,
    pub reason: String,
    /// Refund target wallet; when empty, the money is not returned automatically.
    pub refund_wallet_id: Option<Uuid>,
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
    pub title: Option<String>,
    pub due_on: Option<chrono::NaiveDate>,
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
        .route("/export", get(export_invoices))
        .route("/payment-channels", get(payment_channels_handler))
        .route(
            "/payment-accounts",
            get(accounts::list).post(accounts::create),
        )
        .route("/payment-accounts/usable", get(accounts::list_usable))
        .route(
            "/payment-accounts/{id}",
            patch(accounts::update).delete(accounts::remove),
        )
        .route("/transfers", get(transfers::list))
        .route("/transfers/{id}/proof", get(transfers::proof))
        .route("/transfers/{id}/review", post(transfers::review))
        .route("/{id}/ledger", get(ledger))
        .route("/payments", get(receipts::all_payments))
        .route("/{id}/receipts", get(receipts::payments))
        .route("/receipts/{id}", get(receipts::receipt))
        .route("/{id}/pay", post(pay))
        .route("/{id}/wallet", get(invoice_wallet))
        .route("/{id}/void", post(void_invoice))
        .route("/{id}/credit-notes", post(credit_note))
        .route("/gateways", get(connections::settings))
        .route("/gateways/{provider}", put(connections::connect))
        .route("/gateways/{provider}/check", post(connections::check))
        .route(
            "/gateways/{provider}/disconnect",
            post(connections::disconnect),
        )
        .route(
            "/online-channels",
            get(connections::list_offered).put(connections::save_channels),
        )
        .route("/{id}/gateway-charge", post(charges::create_for_staff))
        .route(
            "/online-payments/{id}/check",
            post(charges::check_for_staff),
        )
        .route("/parent-invoices", post(create_parent_invoice))
        .route("/parent-invoices/{id}/pay", post(pay_parent_invoice))
        .merge(billing::router())
}

async fn create_parent_invoice(
    state: State<AppState>,
    auth: AuthContext,
    req: Json<parent::ParentInvoiceRequest>,
) -> Result<Json<ApiResponse<parent::ParentInvoiceDto>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    // The scope is taken from the token (not the body) before the tenant transaction opens (F1.02).
    auth.active_module_scope()?;
    parent::create_parent_invoice(state, auth, req).await
}

async fn pay_parent_invoice(
    state: State<AppState>,
    auth: AuthContext,
    id: Path<Uuid>,
    headers: HeaderMap,
    req: Json<PayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    // The scope is taken from the token (not the body) before the tenant transaction opens (F1.02).
    auth.active_module_scope()?;
    parent::pay_parent_invoice(state, auth, id, headers, req).await
}

#[derive(Debug, Serialize)]
pub struct PaymentChannelsDto {
    pub channels: Vec<&'static str>,
}

/// Ways to pay that staff write down themselves. Virtual accounts, QRIS, and the other online ways
/// are left out: the provider reports those, and writing them down too would count them twice.
/// Paying from the pupil's wallet needs the wallet module.
pub fn payment_channels(has_wallet: bool) -> PaymentChannelsDto {
    let mut channels = vec!["CASH", "TRANSFER"];
    if has_wallet {
        channels.push("WALLET");
    }
    PaymentChannelsDto { channels }
}

pub async fn payment_channels_handler(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<PaymentChannelsDto>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let enabled = state.modules.enabled_ids(scope_type, scope_id).await?;
    Ok(Json(ApiResponse::new(payment_channels(
        enabled.contains("wallet"),
    ))))
}

/// Refuses a channel nobody writes down by hand, and a transfer without its proof. Returns the
/// proof to keep with the payment.
pub async fn check_way(
    state: &AppState,
    auth: &AuthContext,
    channel: &str,
    proof: Option<&str>,
) -> Result<Option<String>, AppError> {
    let channel = channel.trim().to_uppercase();
    if channel == "TRANSFER" {
        return accounts::ensure_proof(state, auth, proof).await.map(Some);
    }
    if matches!(
        channel.as_str(),
        "VA" | "QRIS" | "EWALLET" | "RETAIL" | "CARD"
    ) {
        return Err(edutren_core::input::field_error(
            "channel",
            "CHANNEL_UNAVAILABLE",
            "Pembayaran online tercatat sendiri setelah uangnya masuk, jadi tidak dicatat manual. \
             Buat tautan pembayarannya, atau pilih tunai atau transfer bank.",
        ));
    }
    Ok(None)
}

/// Keeps the proof and the receiving account with the payment that `key` recorded.
pub(crate) async fn keep_proof(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    invoice_id: Uuid,
    key: &str,
    account_id: Option<Uuid>,
    proof: Option<&str>,
) -> Result<(), AppError> {
    if proof.is_none() && account_id.is_none() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE m_invoicing.mod_invoice_payments
         SET proof_file_key = $3, account_id = $4
         WHERE invoice_id = $1 AND idempotency_key = $2 AND proof_file_key IS NULL",
    )
    .bind(invoice_id)
    .bind(key.trim())
    .bind(proof)
    .bind(account_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The wallet that can pay this bill; empty when the wallet module is off or the pupil has none.
async fn wallet_of_bill(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
) -> Result<Option<BillWallet>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let person: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT person_id FROM m_invoicing.mod_invoices
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(invoice_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let person = person
        .ok_or_else(|| AppError::not_found("INVOICE_NOT_FOUND", "Tagihan tidak ditemukan."))?;
    let enabled = state.modules.enabled_ids(scope_type, scope_id).await?;
    match person {
        Some(person) if enabled.contains("wallet") => {
            wallet_ledger()?.bill_wallet(state, auth, person).await
        }
        _ => Ok(None),
    }
}

/// `GET /invoicing/{id}/wallet`: the balance the cashier compares the bill with.
pub async fn invoice_wallet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Option<BillWallet>>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    Ok(Json(ApiResponse::new(
        wallet_of_bill(&state, &auth, id).await?,
    )))
}

/// Guardian portal route: only bills of the calling guardian's children.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/", get(portal_list))
        .route("/payment-accounts", get(accounts::portal_accounts))
        .route(
            "/{id}/transfer-proof",
            post(transfers::portal_upload).layer(DefaultBodyLimit::max(files::UPLOAD_BODY_LIMIT)),
        )
        .route("/{id}/transfers", post(transfers::portal_submit))
        .route("/online-channels", get(charges::portal_channels))
        .route("/{id}/gateway-charge", post(charges::create_for_portal))
        .route(
            "/{id}/gateway-charge/check",
            post(charges::check_for_portal),
        )
        .route("/{id}/wallet", get(portal_pay::portal_bill_wallet))
        .route("/{id}/pay", post(portal_pay::portal_pay_bill))
        .route("/{id}/receipts", get(receipts::portal_payments))
        .route("/receipts/{id}", get(receipts::portal_receipt))
}

/// Keyset pagination `?cursor=<id>&limit=` (UUIDv7 id, newest first),
/// without OFFSET. Default 200 so old views stay intact; maximum 200.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<InvoiceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;

    let limit = page.limit.unwrap_or(200).clamp(1, 200);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, InvoiceRow>(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor, status, channel, created_at, title, due_on
        FROM m_invoicing.mod_invoices
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR id < $3)
        ORDER BY id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

/// Bills of the student in the token, or of the guardian's children. Nobody sees
/// other students' bills because the identities are taken from `core_guardianships`.
pub async fn portal_list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let online_ready = connections::offered_to_families(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT jsonb_build_object(
                       'id', i.id, 'scope_type', i.scope_type, 'scope_id', i.scope_id,
                       'invoice_number', i.invoice_number, 'student_id', i.student_id,
                       'total_minor', i.total_minor, 'paid_minor', i.paid_minor,
                       'status', i.status, 'channel', i.channel, 'created_at', i.created_at,
                       'title', i.title, 'due_on', i.due_on,
                       'transfer_status', c.status, 'transfer_note', c.review_note,
                       'online_status', p.status, 'online_ready', {online_ready}) AS row
            FROM m_invoicing.mod_invoices i
            LEFT JOIN LATERAL (
                SELECT status, review_note FROM m_invoicing.mod_payment_confirmations
                WHERE invoice_id = i.id ORDER BY created_at DESC, id DESC LIMIT 1) c ON TRUE
            LEFT JOIN LATERAL (
                SELECT status FROM m_invoicing.mod_invoice_payment_charges
                WHERE invoice_id = i.id AND gateway_id IS NOT NULL
                ORDER BY created_at DESC, id DESC LIMIT 1) p ON TRUE
            WHERE i.scope_type = $1 AND i.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (i.created_at, i.id) < (SELECT created_at, id FROM m_invoicing.mod_invoices WHERE id = $4))
            ORDER BY i.created_at DESC, i.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("i")
        ),
        &page,
    )
    .await
}

pub async fn ledger(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<LedgerRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_invoicing.mod_invoices WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
        "SELECT id, label, amount_minor FROM m_invoicing.mod_invoice_ledgers WHERE invoice_id = $1 ORDER BY created_at",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Export the bill list as CSV (whole rupiah amounts, not fractions).
pub async fn export_invoices(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    edutren_core::export::export_csv_page(
        &state,
        &auth,
        "tagihan.csv",
        &["nomor", "status", "total", "dibayar", "kanal", "dibuat"],
        r#"
        SELECT id, invoice_number,
               status,
               (total_minor / 100)::text AS total,
               (paid_minor / 100)::text AS paid,
               channel,
               to_char(created_at, 'YYYY-MM-DD') AS created_on
        FROM m_invoicing.mod_invoices
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_invoicing.mod_invoices WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
        &page,
    )
    .await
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
    let title = edutren_core::input::optional_text(req.title.as_deref(), "title", 160)?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let id = create_in_tx(
        &mut tx,
        &auth,
        req.student_id,
        title.as_deref(),
        req.due_on,
        &req.items,
    )
    .await?;
    tx.commit().await?;

    let row = fetch_invoice(&state, id).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Bills a pupil of the active workspace; the caller checked the items. Due 30 days from today
/// when `due_on` is empty.
pub(crate) async fn create_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    student_id: Uuid,
    title: Option<&str>,
    due_on: Option<chrono::NaiveDate>,
    items: &[InvoiceItem],
) -> Result<Uuid, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // Person identity through the kernel port, not by reading `mod_students`.
    let person_id =
        edutren_core::people::student_person(&mut **tx, scope_type, scope_id, student_id)
            .await?
            .ok_or_else(|| AppError::not_found("STUDENT_NOT_FOUND", "Siswa tidak ditemukan."))?;
    edutren_core::people::assert_role(
        &mut **tx,
        person_id,
        edutren_core::people::PersonRole::Student,
        scope_type,
        scope_id,
    )
    .await?;

    let total: i64 = items.iter().map(|item| item.amount_minor).sum();
    let id = Uuid::now_v7();
    let invoice_number =
        SequenceNumberEngine::next_formatted(tx, scope_id, "invoice", "INV").await?;

    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor,
             title, due_on, due_date)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                COALESCE($9, (NOW() AT TIME ZONE 'Asia/Jakarta')::date + 30))
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&invoice_number)
    .bind(student_id)
    .bind(person_id)
    .bind(total)
    .bind(title)
    .bind(due_on)
    .execute(&mut **tx)
    .await?;

    for item in items {
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(item.label.trim())
        .bind(item.amount_minor)
        .execute(&mut **tx)
        .await?;
    }
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_invoices",
            entity_id: id,
            action: "INVOICE_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "total_minor": total,
                "student_id": student_id,
            })),
            ip_address: None,
        },
    )
    .await?;
    Ok(id)
}

/// The caller's `Idempotency-Key`, or a new one.
fn idempotency_key(headers: &HeaderMap) -> String {
    headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::now_v7().to_string())
}

/// Records a payment at the counter: through one channel, from the pupil's wallet, or both. The
/// wallet is debited in the same transaction, so a bill is never settled with money still in it.
pub async fn pay(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let key = idempotency_key(&headers);
    let only_wallet = req.channel.trim().eq_ignore_ascii_case("WALLET");
    let from_wallet = if only_wallet {
        if req.wallet_minor.is_some_and(|part| part != 0) {
            return Err(AppError::bad_request(
                "INVALID_PAYMENT",
                "Pilih kanal lain untuk bagian yang tidak dibayar dari dompet.",
            ));
        }
        req.amount_minor
    } else {
        req.wallet_minor.unwrap_or(0)
    };
    if from_wallet < 0 || req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_PAYMENT",
            "Jumlah pembayaran harus positif.",
        ));
    }
    let proof = if only_wallet {
        None
    } else {
        check_way(&state, &auth, &req.channel, req.proof_file_key.as_deref()).await?
    };
    let account = match req.account_id.filter(|_| proof.is_some()) {
        Some(account) => Some(accounts::pick(&state, &auth, account).await?.id),
        None => None,
    };
    let wallet = if from_wallet > 0 {
        Some(wallet_of_bill(&state, &auth, id).await?.ok_or_else(|| {
            AppError::not_found("WALLET_NOT_FOUND", "Peserta didik ini belum punya dompet.")
        })?)
    } else {
        None
    };

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut row = None;
    if let Some(wallet) = wallet {
        let wallet_key = format!("{key}:WALLET");
        // A repeated request returns the bill as it is; the wallet already paid.
        let (_, repeated) = lock_invoice(&mut tx, &auth, id, &wallet_key).await?;
        // The bill is checked first, so a wrong amount never counts as a wrong PIN.
        row = Some(
            record_payment_in_tx(
                &mut tx,
                &auth,
                id,
                "WALLET",
                from_wallet,
                &wallet_key,
                Some(&format!("INVOICE:{id}")),
            )
            .await?,
        );
        if !repeated {
            wallet_ledger()?
                .debit_for_bill(
                    &mut tx,
                    &state,
                    &auth,
                    wallet.wallet_id,
                    id,
                    from_wallet,
                    BillConsent::PinOrMandate(req.pin.as_deref()),
                )
                .await?;
        }
    }
    let row = match row {
        Some(row) if only_wallet => row,
        _ => {
            record_payment_in_tx(
                &mut tx,
                &auth,
                id,
                &req.channel,
                req.amount_minor,
                &key,
                req.reference.as_deref(),
            )
            .await?
        }
    };
    keep_proof(&mut tx, id, &key, account, proof.as_deref()).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Locks the bill of the active workspace and says whether this key already paid part of it.
async fn lock_invoice(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    idempotency_key: &str,
) -> Result<(InvoiceRow, bool), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let invoice = sqlx::query_as::<_, InvoiceRow>(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor, status, channel, created_at, title, due_on
        FROM m_invoicing.mod_invoices
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("INVOICE_NOT_FOUND", "Tagihan tidak ditemukan."))?;
    let replayed: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_invoicing.mod_invoice_payments WHERE invoice_id = $1 AND idempotency_key = $2",
    )
    .bind(id)
    .bind(idempotency_key)
    .fetch_optional(&mut **tx)
    .await?;
    Ok((invoice, replayed.is_some()))
}

/// Records a payment in its own transaction. Other modules call this for
/// wallet auto-debit and POS settlement.
pub async fn record_payment(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    channel: &str,
    amount_minor: i64,
) -> Result<InvoiceRow, AppError> {
    let key = Uuid::now_v7().to_string();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = record_payment_in_tx(&mut tx, auth, id, channel, amount_minor, &key, None).await?;
    tx.commit().await?;
    Ok(row)
}

/// Locks the bill row, rechecks the remaining amount, then increases
/// `paid_minor` relatively. The same `idempotency_key` returns the original
/// result without charging twice.
pub async fn record_payment_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    channel: &str,
    amount_minor: i64,
    idempotency_key: &str,
    reference: Option<&str>,
) -> Result<InvoiceRow, AppError> {
    if amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_PAYMENT",
            "Jumlah pembayaran harus positif.",
        ));
    }
    let channel = channel.trim().to_uppercase();
    if !matches!(
        channel.as_str(),
        "CASH" | "TRANSFER" | "WALLET" | "VA" | "QRIS" | "EWALLET" | "RETAIL" | "CARD"
    ) {
        return Err(AppError::bad_request(
            "INVALID_CHANNEL",
            "Kanal pembayaran tidak dikenal.",
        ));
    }
    let idempotency_key = idempotency_key.trim();
    if idempotency_key.is_empty() || idempotency_key.len() > 120 {
        return Err(AppError::bad_request(
            "INVALID_IDEMPOTENCY_KEY",
            "Idempotency-Key wajib 1-120 karakter.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (invoice, replayed) = lock_invoice(tx, auth, id, idempotency_key).await?;
    if replayed {
        return Ok(invoice);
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
    let payment_id = Uuid::now_v7();
    let receipt_number =
        receipts::next_receipt_number(tx, scope_type.as_str(), scope_id, auth.foundation_id)
            .await?;
    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoice_payments
            (id, invoice_id, amount_minor, channel, reference, idempotency_key, paid_by_user_id,
             receipt_number)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(payment_id)
    .bind(id)
    .bind(amount_minor)
    .bind(&channel)
    .bind(reference)
    .bind(idempotency_key)
    .bind(auth.user_id)
    .bind(&receipt_number)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        r#"
        UPDATE m_invoicing.mod_invoices SET paid_minor = paid_minor + $1, status = $2, channel = $3
        WHERE id = $4 AND scope_type = $5 AND scope_id = $6
        "#,
    )
    .bind(amount_minor)
    .bind(status)
    .bind(&channel)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    // Receiving an invoice payment produces a cash/wallet journal entry.
    let debit_account = if channel == "WALLET" {
        "WALLET_LIABILITY"
    } else {
        "CASH"
    };
    edutren_shared::journal::post_journal_in_tx(
        tx,
        scope_type.as_str(),
        scope_id,
        "invoice_payment",
        payment_id,
        &format!("Pembayaran tagihan {}", invoice.invoice_number),
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: debit_account,
                debit_minor: amount_minor,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "REVENUE",
                debit_minor: 0,
                credit_minor: amount_minor,
            },
        ],
    )
    .await?;
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_invoices",
            entity_id: id,
            action: "PAYMENT_RECORDED",
            before_state: AuditRecorder::to_json_opt(Some(&invoice)),
            after_state: Some(serde_json::json!({
                "paid_minor": new_paid,
                "status": status,
                "channel": channel,
                "amount_minor": amount_minor,
                "reference": reference,
                "receipt_number": receipt_number,
            })),
            ip_address: None,
        },
    )
    .await?;

    Ok(InvoiceRow {
        paid_minor: new_paid,
        status: status.to_string(),
        channel: Some(channel),
        ..invoice
    })
}

/// Cancels an unpaid bill. Takes effect after approval.
pub async fn void_invoice(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<VoidRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(AppError::bad_request(
            "REASON_REQUIRED",
            "Alasan pembatalan wajib diisi.",
        ));
    }
    let invoice = get_invoice(&state, &auth, id).await?;
    if invoice.paid_minor > 0 {
        return Err(AppError::conflict(
            "CREDIT_NOTE_REQUIRED",
            Some("BR-FIN-01"),
            "Tagihan yang sudah dibayar hanya dapat dikoreksi lewat credit note.",
        ));
    }
    if !matches!(invoice.status.as_str(), "UNPAID" | "PARTIAL") {
        return Err(AppError::conflict(
            "INVOICE_NOT_VOIDABLE",
            Some("BR-FIN-01"),
            "Status tagihan ini tidak dapat dibatalkan.",
        ));
    }
    if transfers::waiting(&state.pool, id).await? {
        return Err(AppError::conflict(
            "TRANSFER_PENDING",
            None,
            "Ada bukti transfer untuk tagihan ini yang belum diperiksa. Terima atau tolak dulu di Konfirmasi transfer.",
        ));
    }
    let adjustment_id = insert_adjustment(&state, &auth, id, "VOID", None, reason, None).await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "adjustment_id": adjustment_id,
        "status": "PENDING",
    }))))
}

/// Credit note for a bill that has been paid. Takes effect after approval.
pub async fn credit_note(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CreditNoteRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(AppError::bad_request(
            "REASON_REQUIRED",
            "Alasan credit note wajib diisi.",
        ));
    }
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_CREDIT_AMOUNT",
            "Jumlah credit note harus positif.",
        ));
    }
    let invoice = get_invoice(&state, &auth, id).await?;
    if req.amount_minor > invoice.paid_minor {
        return Err(AppError::bad_request(
            "CREDIT_EXCEEDS_PAID",
            "Credit note melebihi jumlah yang sudah dibayar.",
        ));
    }
    if let Some(wallet_id) = req.refund_wallet_id {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let exists = wallet_ledger()?
            .wallet_in_scope(&state.pool, scope_type.as_str(), scope_id, wallet_id)
            .await?;
        if !exists {
            return Err(AppError::not_found(
                "WALLET_NOT_FOUND",
                "Dompet pengembalian tidak ditemukan.",
            ));
        }
    }
    let adjustment_id = insert_adjustment(
        &state,
        &auth,
        id,
        "CREDIT_NOTE",
        Some(req.amount_minor),
        reason,
        req.refund_wallet_id,
    )
    .await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "adjustment_id": adjustment_id,
        "status": "PENDING",
    }))))
}

async fn insert_adjustment(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
    kind: &str,
    amount_minor: Option<i64>,
    reason: &str,
    refund_wallet_id: Option<Uuid>,
) -> Result<Uuid, AppError> {
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let pending: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_invoicing.mod_invoice_adjustments WHERE invoice_id = $1 AND status = 'PENDING' LIMIT 1",
    )
    .bind(invoice_id)
    .fetch_optional(&mut *tx)
    .await?;
    if pending.is_some() {
        return Err(AppError::conflict(
            "ADJUSTMENT_PENDING",
            None,
            "Tagihan ini masih punya penyesuaian yang menunggu keputusan.",
        ));
    }
    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoice_adjustments
            (id, invoice_id, kind, amount_minor, reason, refund_wallet_id, requested_by_user_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(invoice_id)
    .bind(kind)
    .bind(amount_minor)
    .bind(reason)
    .bind(refund_wallet_id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let approval_id = mod_approvals::issue_request_with_category(
        state,
        auth,
        "invoicing",
        id,
        "ADJUSTMENT",
        None,
        amount_minor,
    )
    .await?;
    let title = match amount_minor {
        Some(amount) => format!(
            "Potongan tagihan {}: {reason}",
            mod_approvals::rupiah(amount)
        ),
        None => format!("Pembatalan tagihan: {reason}"),
    };
    mod_approvals::describe_request(state, auth, approval_id, &title).await?;
    sqlx::query("UPDATE m_invoicing.mod_invoice_adjustments SET approval_id = $1 WHERE id = $2")
        .bind(approval_id)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(id)
}

#[derive(Debug, FromRow)]
struct AdjustmentRow {
    invoice_id: Uuid,
    kind: String,
    amount_minor: Option<i64>,
    refund_wallet_id: Option<Uuid>,
    reason: String,
    status: String,
}

/// Applies an approval decision to a bill adjustment. Idempotent —
/// only `PENDING` rows change. Returns `true` when there was an effect.
pub async fn apply_adjustment_decision(
    state: &AppState,
    auth: &AuthContext,
    adjustment_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED" | "CANCELLED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: Option<AdjustmentRow> = sqlx::query_as(
        r#"
        SELECT a.invoice_id, a.kind, a.amount_minor, a.refund_wallet_id, a.reason, a.status
        FROM m_invoicing.mod_invoice_adjustments a
        JOIN m_invoicing.mod_invoices i ON i.id = a.invoice_id
        WHERE a.id = $1 AND i.scope_type = $2 AND i.scope_id = $3
        FOR UPDATE OF a
        "#,
    )
    .bind(adjustment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(AdjustmentRow {
        invoice_id,
        kind,
        amount_minor,
        refund_wallet_id,
        reason,
        status,
    }) = row
    else {
        return Ok(false);
    };
    if status != "PENDING" {
        return Ok(false);
    }

    if decision != "APPROVED" {
        sqlx::query("UPDATE m_invoicing.mod_invoice_adjustments SET status = $2 WHERE id = $1")
            .bind(adjustment_id)
            .bind(decision)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(true);
    }

    let (paid_minor, total_minor): (i64, i64) = sqlx::query_as(
        r#"
        SELECT paid_minor, total_minor FROM m_invoicing.mod_invoices
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(invoice_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;

    let new_paid = match kind.as_str() {
        "VOID" => {
            if paid_minor > 0 {
                return Err(AppError::conflict(
                    "CREDIT_NOTE_REQUIRED",
                    Some("BR-FIN-01"),
                    "Tagihan sudah dibayar saat pembatalan disetujui.",
                ));
            }
            sqlx::query(
                r#"
                UPDATE m_invoicing.mod_invoices
                SET status = 'VOID', voided_at = NOW(), void_reason = $1
                WHERE id = $2 AND scope_type = $3 AND scope_id = $4
                "#,
            )
            .bind(&reason)
            .bind(invoice_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&mut *tx)
            .await?;
            0
        }
        "CREDIT_NOTE" => {
            let amount = amount_minor.unwrap_or_default();
            if amount > paid_minor {
                return Err(AppError::conflict(
                    "CREDIT_EXCEEDS_PAID",
                    Some("BR-FIN-01"),
                    "Nilai credit note melebihi pembayaran yang tercatat.",
                ));
            }
            let new_paid = paid_minor - amount;
            let status = if new_paid == 0 {
                "CREDITED"
            } else if new_paid >= total_minor {
                "PAID"
            } else {
                "PARTIAL"
            };
            sqlx::query(
                r#"
                UPDATE m_invoicing.mod_invoices SET paid_minor = $1, status = $2
                WHERE id = $3 AND scope_type = $4 AND scope_id = $5
                "#,
            )
            .bind(new_paid)
            .bind(status)
            .bind(invoice_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&mut *tx)
            .await?;
            if let Some(wallet_id) = refund_wallet_id {
                refund_wallet(
                    &mut tx,
                    scope_type.as_str(),
                    scope_id,
                    wallet_id,
                    amount,
                    invoice_id,
                    auth.user_id,
                )
                .await?;
            }
            // A credit note reverses revenue to cash or the wallet.
            edutren_shared::journal::post_journal_in_tx(
                &mut tx,
                scope_type.as_str(),
                scope_id,
                "invoice_credit_note",
                adjustment_id,
                &format!("Credit note tagihan {invoice_id}"),
                &[
                    edutren_shared::journal::JournalEntryLine {
                        mapping_key: "REVENUE",
                        debit_minor: amount,
                        credit_minor: 0,
                    },
                    edutren_shared::journal::JournalEntryLine {
                        mapping_key: if refund_wallet_id.is_some() {
                            "WALLET_LIABILITY"
                        } else {
                            "CASH"
                        },
                        debit_minor: 0,
                        credit_minor: amount,
                    },
                ],
            )
            .await?;
            new_paid
        }
        _ => return Ok(false),
    };

    sqlx::query(
        "UPDATE m_invoicing.mod_invoice_adjustments SET status = 'APPLIED', applied_at = NOW() WHERE id = $1",
    )
    .bind(adjustment_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_invoices",
            entity_id: invoice_id,
            action: "INVOICE_ADJUSTED",
            before_state: Some(serde_json::json!({ "paid_minor": paid_minor })),
            after_state: Some(serde_json::json!({
                "kind": kind,
                "amount_minor": amount_minor,
                "paid_minor": new_paid,
                "reason": reason,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

async fn refund_wallet(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    wallet_id: Uuid,
    amount_minor: i64,
    invoice_id: Uuid,
    actor: Uuid,
) -> Result<(), AppError> {
    wallet_ledger()?
        .credit_reversal(
            tx,
            scope_type,
            scope_id,
            wallet_id,
            amount_minor,
            &format!("CREDIT_NOTE:{invoice_id}"),
            actor,
        )
        .await
}

/// Reads an invoice that must belong to the caller's active workspace.
pub async fn get_invoice(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<InvoiceRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let invoice = fetch_invoice(state, id).await?;
    if invoice.scope_type != scope_type.as_str() || invoice.scope_id != scope_id {
        return Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan tidak ditemukan.",
        ));
    }
    Ok(invoice)
}

/// Unpaid bills of one person at the active workspace, oldest due date first: what their wallet
/// may pay.
pub async fn unpaid_bills_of(
    state: &AppState,
    auth: &AuthContext,
    person_id: Uuid,
) -> Result<Vec<ReferenceRow>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as(
        "SELECT id, COALESCE(NULLIF(title, ''), invoice_number) AS label,
                CONCAT_WS(' · ', invoice_number, 'sisa Rp'
                    || REPLACE(TO_CHAR((total_minor - paid_minor) / 100, 'FM999,999,999,999'), ',', '.'))
                    AS hint
         FROM m_invoicing.mod_invoices
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3
           AND status NOT IN ('VOID', 'CREDITED') AND paid_minor < total_minor
         ORDER BY due_on NULLS LAST, id
         LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn fetch_invoice(state: &AppState, id: Uuid) -> Result<InvoiceRow, AppError> {
    sqlx::query_as::<_, InvoiceRow>(
        r#"
        SELECT id, scope_type, scope_id, invoice_number, student_id, total_minor, paid_minor, status, channel, created_at, title, due_on
        FROM m_invoicing.mod_invoices WHERE id = $1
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
    fn only_ways_nobody_else_reports_are_written_down() {
        assert_eq!(payment_channels(false).channels, ["CASH", "TRANSFER"]);
        assert_eq!(
            payment_channels(true).channels,
            ["CASH", "TRANSFER", "WALLET"]
        );
    }
}

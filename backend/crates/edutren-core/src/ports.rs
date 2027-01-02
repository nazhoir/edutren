//! In-process cross-module ports (F3.02).
//!
//! Modules may not touch other modules' tables directly (`db_lint.py cross_sql`). Modules that
//! need the wallet (`mod-invoicing` for credit notes) call this port; its implementation lives in
//! `mod-wallet` and is registered at startup. The port lives in the core so the two modules do not
//! depend on each other as crates (`mod-wallet` already depends on `mod-invoicing`).
//!
//! When no implementation has been registered, `wallet_ledger()` returns an internal error (closed, no
//! silent writes).

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use edutren_shared::AppError;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Async port result; `Send` so it can be used in Axum handlers.
pub type PortFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Wallet operations needed by other modules.
pub trait WalletLedgerPort: Send + Sync {
    /// Whether wallet `wallet_id` exists in workspace `(scope_type, scope_id)`.
    fn wallet_in_scope<'a>(
        &'a self,
        pool: &'a PgPool,
        scope_type: &'a str,
        scope_id: Uuid,
        wallet_id: Uuid,
    ) -> PortFuture<'a, bool>;

    /// Returns `amount_minor` to the wallet inside the caller's transaction (`REVERSAL`), with
    /// `reference` and `actor` as the audit trail.
    #[allow(clippy::too_many_arguments)]
    fn credit_reversal<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        scope_type: &'a str,
        scope_id: Uuid,
        wallet_id: Uuid,
        amount_minor: i64,
        reference: &'a str,
        actor: Uuid,
    ) -> PortFuture<'a, ()>;

    /// The wallet a pupil can pay a bill from, with what it holds and what the payer has to show.
    fn bill_wallet<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        person_id: Uuid,
    ) -> PortFuture<'a, Option<BillWallet>>;

    /// Takes a bill payment out of the wallet inside the caller's transaction, on the strength of
    /// `consent`.
    #[allow(clippy::too_many_arguments)]
    fn debit_for_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        wallet_id: Uuid,
        invoice_id: Uuid,
        amount_minor: i64,
        consent: BillConsent<'a>,
    ) -> PortFuture<'a, ()>;
}

/// Who agreed to a bill being paid from the wallet.
#[derive(Debug, Clone, Copy)]
pub enum BillConsent<'a> {
    /// At the counter: the owner with their PIN; without one, the guardian's mandate has to cover
    /// the amount.
    PinOrMandate(Option<&'a str>),
    /// A guardian of the owner, from their own account. The caller checked the guardianship.
    Guardian,
}

/// What the cashier has to know before a bill is paid from a wallet.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BillWallet {
    pub wallet_id: Uuid,
    pub balance_minor: i64,
    pub status: String,
    pub has_pin: bool,
    /// What the guardian's mandate still allows this month; empty without an active mandate.
    pub mandate_left_minor: Option<i64>,
}

static WALLET_LEDGER: OnceLock<Arc<dyn WalletLedgerPort>> = OnceLock::new();

/// Registers the wallet implementation. A second registration is ignored (the first implementation stays).
pub fn register_wallet_ledger(port: Arc<dyn WalletLedgerPort>) {
    let _ = WALLET_LEDGER.set(port);
}

/// Gets the registered wallet implementation.
pub fn wallet_ledger() -> Result<&'static Arc<dyn WalletLedgerPort>, AppError> {
    WALLET_LEDGER.get().ok_or_else(|| {
        AppError::Internal(
            "port dompet belum didaftarkan; panggil mod_wallet::register_ports() saat startup."
                .into(),
        )
    })
}

/// Approval queue operations needed by other modules (e.g. `mod-letters` submitting
/// letters for review before signing).
pub trait ApprovalPort: Send + Sync {
    /// Creates an approval request inside the active workspace using the module's
    /// default approval category (or explicit `category_code`).
    #[allow(clippy::too_many_arguments)]
    fn create_request<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        module_code: &'a str,
        entity_id: Uuid,
        stage: &'a str,
        category_code: Option<&'a str>,
        title: &'a str,
    ) -> PortFuture<'a, Uuid>;

    /// Records a decision on a request with the rules of the approval inbox (whose turn it is,
    /// nobody decides their own request). Returns the resulting request status.
    fn decide<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        request_id: Uuid,
        decision: &'a str,
        note: Option<&'a str>,
    ) -> PortFuture<'a, String>;

    /// Closes a request whose record was taken back; a request already decided is left alone.
    fn withdraw<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        request_id: Uuid,
        reason: &'a str,
    ) -> PortFuture<'a, ()>;
}

static APPROVAL_PORT: OnceLock<Arc<dyn ApprovalPort>> = OnceLock::new();

/// Registers the approval queue implementation.
pub fn register_approval_port(port: Arc<dyn ApprovalPort>) {
    let _ = APPROVAL_PORT.set(port);
}

/// Gets the registered approval implementation, if linked into this process.
pub fn approval_port() -> Option<&'static Arc<dyn ApprovalPort>> {
    APPROVAL_PORT.get()
}

/// Final outcome of a multi-signer document.
#[derive(Debug, Clone, Copy)]
pub enum SignedDocumentOutcome<'a> {
    /// Every signer has signed.
    Completed,
    /// One signer declined, which ends the signing process.
    Declined { reason: &'a str, actor: Uuid },
}

/// Lets the module that owns a signed document (`mod-letters`) follow the signing outcome
/// recorded by `mod-sign`, which `mod-letters` already depends on as a crate.
pub trait SignedDocumentPort: Send + Sync {
    /// Runs inside the signer's transaction. Documents the module does not own are ignored.
    fn document_settled<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        scope_type: &'a str,
        scope_id: Uuid,
        document_id: Uuid,
        outcome: SignedDocumentOutcome<'a>,
    ) -> PortFuture<'a, ()>;
}

static SIGNED_DOCUMENT_PORT: OnceLock<Arc<dyn SignedDocumentPort>> = OnceLock::new();

/// Registers the owner of signed documents.
pub fn register_signed_document_port(port: Arc<dyn SignedDocumentPort>) {
    let _ = SIGNED_DOCUMENT_PORT.set(port);
}

/// Gets the registered owner, if linked into this process.
pub fn signed_document_port() -> Option<&'static Arc<dyn SignedDocumentPort>> {
    SIGNED_DOCUMENT_PORT.get()
}

/// What is still open on a bill, and who it is for. Nothing is open on a voided or credited bill.
#[derive(Debug, Clone, Copy)]
pub struct OpenBill {
    pub open_minor: i64,
    pub person_id: Option<Uuid>,
}

/// One payment towards a bill. `key` makes a repeated request count once.
#[derive(Debug, Clone, Copy)]
pub struct BillPayment<'a> {
    pub channel: &'a str,
    pub amount_minor: i64,
    pub reference: Option<&'a str>,
    pub key: &'a str,
    /// Proof of a bank transfer, already checked with [`BillPort::check_way`].
    pub proof: Option<&'a str>,
}

/// A bank account payers transfer to.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct PayToAccount {
    pub id: Uuid,
    pub bank_name: String,
    pub account_number: String,
    pub account_holder: String,
    pub note: Option<String>,
    /// The Foundation's account stands in because the institution has none of its own.
    pub from_foundation: bool,
}

impl PayToAccount {
    /// One line that still names the account after it was changed or deleted.
    pub fn label(&self) -> String {
        format!(
            "{} {} a.n. {}",
            self.bank_name, self.account_number, self.account_holder
        )
    }
}

/// A bill that follows from a record of another module, such as a course enrolment.
#[derive(Debug, Clone, Copy)]
pub struct NewBill<'a> {
    pub student_id: Uuid,
    pub title: &'a str,
    pub amount_minor: i64,
}

/// Lets a module that arranges how a bill is paid (`mod-services` instalment plans) work with the
/// owner of bills (`mod-invoicing`).
pub trait BillPort: Send + Sync {
    /// The bill in workspace `(scope_type, scope_id)`, locked until the transaction ends; `None`
    /// when it is not there.
    fn open_bill<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        scope_type: &'a str,
        scope_id: Uuid,
        invoice_id: Uuid,
    ) -> PortFuture<'a, Option<OpenBill>>;

    /// Whether a payment with this key is already on the bill.
    fn has_payment<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        invoice_id: Uuid,
        key: &'a str,
    ) -> PortFuture<'a, bool>;

    /// Records a payment with its receipt, journal, and audit in the caller's transaction.
    fn pay_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        auth: &'a crate::middleware::AuthContext,
        invoice_id: Uuid,
        payment: BillPayment<'a>,
    ) -> PortFuture<'a, ()>;

    /// Refuses a way to pay this workspace does not offer, and a transfer without its proof.
    /// Returns the proof to keep with the payment.
    fn check_way<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        channel: &'a str,
        proof: Option<&'a str>,
    ) -> PortFuture<'a, Option<String>>;

    /// Accounts a payer of the workspace may transfer to. The connection must see both the
    /// workspace and its Foundation.
    fn pay_to_accounts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        scope_type: &'a str,
        scope_id: Uuid,
        foundation_id: Option<Uuid>,
    ) -> PortFuture<'a, Vec<PayToAccount>>;

    /// Bills a pupil in the caller's transaction; due 30 days from today.
    fn issue_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        auth: &'a crate::middleware::AuthContext,
        bill: NewBill<'a>,
    ) -> PortFuture<'a, Uuid>;
}

static BILL_PORT: OnceLock<Arc<dyn BillPort>> = OnceLock::new();

/// Registers the owner of bills.
pub fn register_bill_port(port: Arc<dyn BillPort>) {
    let _ = BILL_PORT.set(port);
}

/// Gets the registered owner; an internal error when nobody registered, so no plan is written
/// for a bill nobody checked.
pub fn bill_port() -> Result<&'static Arc<dyn BillPort>, AppError> {
    BILL_PORT.get().ok_or_else(|| {
        AppError::Internal(
            "port tagihan belum didaftarkan; panggil mod_invoicing::register_ports() saat startup."
                .into(),
        )
    })
}

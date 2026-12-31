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
use sqlx::{PgPool, Postgres, Transaction};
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
    fn create_request<'a>(
        &'a self,
        state: &'a crate::state::AppState,
        auth: &'a crate::middleware::AuthContext,
        module_code: &'a str,
        entity_id: Uuid,
        stage: &'a str,
        category_code: Option<&'a str>,
    ) -> PortFuture<'a, Uuid>;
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

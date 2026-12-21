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
}

static WALLET_LEDGER: OnceLock<Arc<dyn WalletLedgerPort>> = OnceLock::new();

/// Registers the wallet implementation. A second registration is ignored (the first implementation stays).
pub fn register_wallet_ledger(port: Arc<dyn WalletLedgerPort>) {
    let _ = WALLET_LEDGER.set(port);
}

/// Mengambil implementasi dompet yang terdaftar.
pub fn wallet_ledger() -> Result<&'static Arc<dyn WalletLedgerPort>, AppError> {
    WALLET_LEDGER.get().ok_or_else(|| {
        AppError::Internal(
            "port dompet belum didaftarkan; panggil mod_wallet::register_ports() saat startup."
                .into(),
        )
    })
}

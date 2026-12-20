//! Port lintas modul dalam proses (F3.02).
//!
//! Modul tidak boleh menyentuh tabel modul lain secara langsung (`db_lint.py cross_sql`). Modul yang
//! membutuhkan dompet (`mod-invoicing` untuk credit note) memanggil port ini; implementasinya ada di
//! `mod-wallet` dan didaftarkan saat startup. Port berada di inti agar kedua modul tidak saling
//! bergantung sebagai crate (`mod-wallet` sudah bergantung pada `mod-invoicing`).
//!
//! Bila implementasi belum didaftarkan, `wallet_ledger()` mengembalikan galat internal (tertutup, tidak ada
//! penulisan diam-diam).

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use edutren_shared::AppError;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Hasil asinkron port; `Send` agar bisa dipakai di handler Axum.
pub type PortFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Operasi dompet yang dibutuhkan modul lain.
pub trait WalletLedgerPort: Send + Sync {
    /// Apakah dompet `wallet_id` ada di ruang kerja `(scope_type, scope_id)`.
    fn wallet_in_scope<'a>(
        &'a self,
        pool: &'a PgPool,
        scope_type: &'a str,
        scope_id: Uuid,
        wallet_id: Uuid,
    ) -> PortFuture<'a, bool>;

    /// Mengembalikan `amount_minor` ke dompet di dalam transaksi pemanggil (`REVERSAL`), dengan
    /// `reference` dan `actor` sebagai jejak audit.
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

/// Mendaftarkan implementasi dompet. Pendaftaran kedua diabaikan (implementasi pertama tetap berlaku).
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

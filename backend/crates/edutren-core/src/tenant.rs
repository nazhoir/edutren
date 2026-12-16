//! Konteks tenant per request untuk RLS (T-020/T-021).
//!
//! Middleware HTTP mengisi task-local ini dari klaim JWT; `create_pg_pool`
//! menyalinnya ke GUC `app.current_*` pada setiap koneksi yang diambil dari
//! pool, sehingga query yang memakai `&state.pool` tetap terfilter RLS tanpa
//! harus membuka transaksi sendiri.

use std::future::Future;

use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TenantContext {
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    /// Hanya admin global instalasi; membuka seluruh baris lintas tenant.
    pub bypass: bool,
}

tokio::task_local! {
    static CURRENT: TenantContext;
}

/// Menjalankan `future` dengan konteks tenant tertentu.
pub async fn scope<F: Future>(ctx: TenantContext, future: F) -> F::Output {
    CURRENT.scope(ctx, future).await
}

/// Konteks tenant pada task saat ini; `None` di luar request HTTP.
pub fn current() -> Option<TenantContext> {
    CURRENT.try_with(|ctx| *ctx).ok()
}

//! Per-request tenant context for RLS.
//!
//! The HTTP middleware fills this task-local from the JWT claims; `create_pg_pool`
//! copies it into the `app.current_*` GUCs on every connection taken from the
//! pool, so queries using `&state.pool` are still RLS-filtered without
//! having to open their own transaction.

use std::future::Future;

use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TenantContext {
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    /// Only the installation's global admin; opens all rows across tenants.
    pub bypass: bool,
}

tokio::task_local! {
    static CURRENT: TenantContext;
}

/// Menjalankan `future` dengan konteks tenant tertentu.
pub async fn scope<F: Future>(ctx: TenantContext, future: F) -> F::Output {
    CURRENT.scope(ctx, future).await
}

/// Tenant context of the current task; `None` outside an HTTP request.
pub fn current() -> Option<TenantContext> {
    CURRENT.try_with(|ctx| *ctx).ok()
}

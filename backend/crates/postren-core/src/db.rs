use std::time::Duration;

use postren_shared::AppError;
use sqlx::{PgPool, Postgres, Transaction, postgres::PgPoolOptions};
use uuid::Uuid;

pub async fn create_pg_pool(
    database_url: &str,
    max_connections: u32,
) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .connect(database_url)
        .await
}

/// Begins a transaction with PostgreSQL Row-Level Security (RLS) variables bound to the active tenant.
pub async fn begin_tenant_tx(
    pool: &PgPool,
    foundation_id: Option<Uuid>,
    institution_id: Option<Uuid>,
) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;

    if let Some(fid) = foundation_id {
        sqlx::query("SELECT set_config('app.current_foundation_id', $1, true)")
            .bind(fid.to_string())
            .execute(&mut *tx)
            .await?;
    }
    if let Some(iid) = institution_id {
        sqlx::query("SELECT set_config('app.current_institution_id', $1, true)")
            .bind(iid.to_string())
            .execute(&mut *tx)
            .await?;
    }

    Ok(tx)
}

/// Begins a transaction with RLS bypass for global authentication and cross-tenant lookup.
pub async fn begin_system_tx(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.bypass_rls', 'on', true)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

use edutren_shared::AppError;
use sqlx::{PgPool, Postgres, Transaction};

/// Same as `edutren_core::db::begin_system_tx`: license tables are read across tenants.
pub(crate) async fn begin_system_tx(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.bypass_rls', 'on', true)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

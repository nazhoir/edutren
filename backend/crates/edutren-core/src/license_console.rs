//! Console license protocol: the token and answer parsing live in `edutren_licensing::console`;
//! this module adds the database parts (user statistics, installation id).

use edutren_shared::AppError;
use serde::Serialize;

pub use edutren_licensing::console::*;

/// User statistics sent with activation and heartbeat (`stats`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UserStats {
    pub total_users: i64,
    pub student: i64,
    pub teacher: i64,
    pub admin_staff: i64,
    pub guardian: i64,
    pub active_30_days: i64,
}

/// Count users for `stats`. Runs in a system transaction: memberships are RLS-scoped.
pub async fn user_stats(pool: &sqlx::PgPool) -> Result<UserStats, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        WITH members AS (
            SELECT m.user_id, m.scope_type, upper(m.role_code) AS role_code
            FROM core_context_memberships m
            JOIN core_users u ON u.id = m.user_id AND u.is_active
            WHERE m.is_active
        ),
        teachers AS (
            SELECT DISTINCT user_id FROM members
            WHERE scope_type IN ('FOUNDATION', 'INSTITUTION')
              AND (role_code LIKE '%TEACHER%' OR role_code LIKE '%GURU%')
        )
        SELECT
            (SELECT count(*) FROM core_users WHERE is_active),
            (SELECT count(DISTINCT user_id) FROM members WHERE scope_type = 'STUDENT'),
            (SELECT count(*) FROM teachers),
            (SELECT count(DISTINCT user_id) FROM members
             WHERE scope_type IN ('FOUNDATION', 'INSTITUTION')
               AND user_id NOT IN (SELECT user_id FROM teachers)),
            (SELECT count(DISTINCT user_id) FROM members WHERE scope_type = 'GUARDIAN'),
            (SELECT count(*) FROM core_users
             WHERE is_active AND last_login_at > NOW() - INTERVAL '30 days')
        "#,
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(UserStats {
        total_users: row.0,
        student: row.1,
        teacher: row.2,
        admin_staff: row.3,
        guardian: row.4,
        active_30_days: row.5,
    })
}

/// Stable installation id for activation (`installation_id`).
///
/// `EDUTREN_INSTALLATION_ID` wins when set. Otherwise a random `inst-<16 hex>` id is
/// created once and kept in `core_license_installation`, as the console contract asks.
pub async fn installation_id(
    pool: &sqlx::PgPool,
    configured: Option<&str>,
) -> Result<String, AppError> {
    if let Some(value) = configured.map(str::trim).filter(|value| !value.is_empty()) {
        return Ok(value.to_string());
    }
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let candidate = format!("inst-{}", &uuid::Uuid::new_v4().simple().to_string()[..16]);
    // Insert-or-read in one statement so two concurrent activations agree on one id.
    // `DO UPDATE` (a no-op write) always returns the winning row; a plain
    // `DO NOTHING` + re-select can miss a row committed after this statement's
    // snapshot when two first activations race.
    let id: String = sqlx::query_scalar(
        r#"
        INSERT INTO core_license_installation (singleton, installation_id)
        VALUES (TRUE, $1)
        ON CONFLICT (singleton)
        DO UPDATE SET installation_id = core_license_installation.installation_id
        RETURNING installation_id
        "#,
    )
    .bind(&candidate)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

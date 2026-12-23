//! `core_integration_outbox` consumer.
//!
//! Claims use `FOR UPDATE SKIP LOCKED` so two workers do not process
//! the same event. Failures are retried with exponential backoff; after
//! `MAX_ATTEMPTS` an event becomes dead-letter (`FAILED`) and stays stored for
//! inspection. Per-module handlers live in each module's crate; the gateway only
//! routes events (see `bins/edutren-server/src/outbox.rs`).

use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use edutren_shared::AppError;

/// Attempt limit before an event goes to the dead letter.
pub const MAX_ATTEMPTS: i32 = 5;
/// A lock counts as expired when the worker holding it has stopped.
const LOCK_TIMEOUT_SECS: i32 = 120;

#[derive(Debug, Clone)]
pub struct OutboxJob {
    pub id: Uuid,
    pub target: String,
    pub payload: Value,
    pub attempts: i32,
}

/// Delay between attempts: 30 s, 60, 120, 240, at most 1 hour.
pub fn retry_delay_secs(attempts: i32) -> i64 {
    let shift = u32::try_from(attempts.clamp(0, 7)).unwrap_or(7);
    (15i64 << shift).min(3600)
}

/// Takes one event ready to process. `attempts` is already incremented on claim so
/// workers that die midway are still counted. The pick is materialized: a plain subquery can run
/// again per joined row and lock events that are never returned.
pub async fn claim(pool: &PgPool) -> Result<Option<OutboxJob>, AppError> {
    let row = sqlx::query(
        r#"
        WITH pick AS MATERIALIZED (
            SELECT id FROM core_integration_outbox
            WHERE status = 'PENDING'
              AND next_attempt_at <= NOW()
              AND (locked_at IS NULL
                   OR locked_at < NOW() - make_interval(secs => $1::int))
            ORDER BY next_attempt_at, created_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE core_integration_outbox o
        SET locked_at = NOW(), attempts = o.attempts + 1
        FROM pick
        WHERE o.id = pick.id
        RETURNING o.id, o.target, o.payload, o.attempts
        "#,
    )
    .bind(LOCK_TIMEOUT_SECS)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|row| OutboxJob {
        id: row.get("id"),
        target: row.get("target"),
        payload: row.get("payload"),
        attempts: row.get("attempts"),
    }))
}

pub async fn complete(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE core_integration_outbox
         SET status = 'PROCESSED', processed_at = NOW(), locked_at = NULL, last_error = NULL
         WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Records a failure: the status goes back to `PENDING` with a new `next_attempt_at`,
/// or `FAILED` (dead-letter) after the attempt limit.
pub async fn fail(pool: &PgPool, id: Uuid, attempts: i32, error: &str) -> Result<(), AppError> {
    let dead = attempts >= MAX_ATTEMPTS;
    let delay = retry_delay_secs(attempts);
    sqlx::query(
        "UPDATE core_integration_outbox
         SET status = CASE WHEN $2 THEN 'FAILED' ELSE 'PENDING' END,
             last_error = $3,
             locked_at = NULL,
             next_attempt_at = CASE WHEN $2 THEN next_attempt_at
                                    ELSE NOW() + make_interval(secs => $4::int) END
         WHERE id = $1",
    )
    .bind(id)
    .bind(dead)
    .bind(error)
    .bind(delay)
    .execute(pool)
    .await?;
    Ok(())
}

/// Number of unfinished events, for the queue metrics log.
pub async fn queue_depth(pool: &PgPool) -> Result<i64, AppError> {
    let depth =
        sqlx::query_scalar("SELECT count(*) FROM core_integration_outbox WHERE status = 'PENDING'")
            .fetch_one(pool)
            .await?;
    Ok(depth)
}

/// Runs one cycle: claim and hand off to the dispatcher. `Ok(None)` when
/// the queue is empty.
pub async fn process_one<F, Fut>(pool: &PgPool, dispatch: F) -> Result<Option<Uuid>, AppError>
where
    F: FnOnce(OutboxJob) -> Fut,
    Fut: std::future::Future<Output = Result<(), AppError>>,
{
    let Some(job) = claim(pool).await? else {
        return Ok(None);
    };
    let id = job.id;
    let attempts = job.attempts;
    match dispatch(job).await {
        Ok(()) => complete(pool, id).await?,
        Err(err) => fail(pool, id, attempts, &err.to_string()).await?,
    }
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_then_caps() {
        assert_eq!(retry_delay_secs(1), 30);
        assert_eq!(retry_delay_secs(2), 60);
        assert_eq!(retry_delay_secs(3), 120);
        assert_eq!(retry_delay_secs(9), 1920);
        assert_eq!(retry_delay_secs(100), 1920);
    }
}

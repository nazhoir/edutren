//! Konsumen `core_integration_outbox` (T-030).
//!
//! Klaim memakai `FOR UPDATE SKIP LOCKED` sehingga dua worker tidak memproses
//! event yang sama. Kegagalan dicoba ulang dengan backoff eksponensial; setelah
//! `MAX_ATTEMPTS` event menjadi dead-letter (`FAILED`) dan tetap tersimpan untuk
//! diperiksa. Handler per modul ada di crate modul masing-masing; gateway hanya
//! merutekan event (lihat `bins/postren-server/src/outbox.rs`).

use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use postren_shared::AppError;

/// Batas percobaan sebelum event masuk dead-letter.
pub const MAX_ATTEMPTS: i32 = 5;
/// Kunci dianggap kedaluwarsa bila worker pemegangnya berhenti.
const LOCK_TIMEOUT_SECS: i32 = 120;

#[derive(Debug, Clone)]
pub struct OutboxJob {
    pub id: Uuid,
    pub target: String,
    pub payload: Value,
    pub attempts: i32,
}

/// Jeda antarpercobaan: 30 dtk, 60, 120, 240, maksimum 1 jam.
pub fn retry_delay_secs(attempts: i32) -> i64 {
    let shift = u32::try_from(attempts.clamp(0, 7)).unwrap_or(7);
    (15i64 << shift).min(3600)
}

/// Mengambil satu event siap proses. `attempts` sudah dinaikkan saat klaim agar
/// worker yang mati di tengah jalan tetap dihitung.
pub async fn claim(pool: &PgPool) -> Result<Option<OutboxJob>, AppError> {
    let row = sqlx::query(
        r#"
        UPDATE core_integration_outbox o
        SET locked_at = NOW(), attempts = o.attempts + 1
        FROM (
            SELECT id FROM core_integration_outbox
            WHERE status = 'PENDING'
              AND next_attempt_at <= NOW()
              AND (locked_at IS NULL
                   OR locked_at < NOW() - make_interval(secs => $1::int))
            ORDER BY next_attempt_at, created_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        ) pick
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

/// Mencatat kegagalan: status kembali `PENDING` dengan `next_attempt_at` baru,
/// atau `FAILED` (dead-letter) setelah batas percobaan.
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

/// Jumlah event yang belum selesai, untuk log metrik antrean.
pub async fn queue_depth(pool: &PgPool) -> Result<i64, AppError> {
    let depth =
        sqlx::query_scalar("SELECT count(*) FROM core_integration_outbox WHERE status = 'PENDING'")
            .fetch_one(pool)
            .await?;
    Ok(depth)
}

/// Menjalankan satu siklus: klaim lalu serahkan ke dispatcher. `Ok(None)` bila
/// antrean kosong.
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

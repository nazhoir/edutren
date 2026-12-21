//! The outbox queue is processed exactly once, retried, and then dead-lettered.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use edutren_core::db::create_pg_pool;
use edutren_core::outbox::{MAX_ATTEMPTS, claim, fail};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Tests share one global queue; serialize them so claims across tests do not steal
/// each other's rows.
static QUEUE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 2).await.expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

async fn enqueue(pool: &PgPool, ready_in_secs: i32) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_integration_outbox
             (id, idempotency_key, target, payload, status, next_attempt_at)
         VALUES ($1, $2, 'approvals', $3, 'PENDING', NOW() + ($4::int * interval '1 second'))",
    )
    .bind(id)
    .bind(format!("uji-outbox-{}", id.simple()))
    .bind(json!({ "module": "expenses", "entity_id": id }))
    .bind(ready_in_secs)
    .execute(pool)
    .await
    .expect("baris outbox uji");
    id
}

async fn cleanup(pool: &PgPool, id: Uuid) {
    sqlx::query("DELETE FROM core_integration_outbox WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .ok();
}

/// The lock/job/queue tables are shared state; tests that write them run one at a time
/// in this file so they do not interfere with each other in parallel.
static CATALOG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn claim_is_exclusive_for_concurrent_workers() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(pool) = setup().await else {
        return;
    };
    let _guard = QUEUE.lock().await;
    // The queue is shared with other modules, so the test event is made the oldest so
    // it is surely picked first and not mixed up with other tests' leftover events.
    let id = enqueue(&pool, -315_360_000).await;
    let (first, second) = tokio::join!(claim(&pool), claim(&pool));
    let claimed: Vec<_> = [first, second]
        .into_iter()
        .filter_map(|result| result.expect("klaim"))
        .collect();
    // The queue is shared with other modules, so the second worker may get another
    // event; what is tested is that this event is never claimed twice.
    let claimed_ids: Vec<_> = claimed.iter().map(|job| job.id).collect();
    assert_eq!(
        claimed_ids.iter().filter(|claimed| **claimed == id).count(),
        1,
        "event yang sama tidak boleh diklaim dua worker"
    );
    let mut unique = claimed_ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), claimed_ids.len(), "klaim harus unik");

    let attempts: i32 =
        sqlx::query_scalar("SELECT attempts FROM core_integration_outbox WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("attempts");
    assert_eq!(attempts, 1);

    cleanup(&pool, id).await;
}

#[tokio::test]
async fn claim_skips_event_scheduled_in_the_future() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(pool) = setup().await else {
        return;
    };
    let _guard = QUEUE.lock().await;
    let id = enqueue(&pool, 3600).await;

    let claimed = claim(&pool).await.expect("klaim");
    assert!(
        claimed.as_ref().is_none_or(|job| job.id != id),
        "event yang belum jatuh tempo tidak boleh diklaim"
    );

    cleanup(&pool, id).await;
}

#[tokio::test]
async fn repeated_failures_end_in_dead_letter() {
    let _catalog = CATALOG_LOCK.lock().await;
    let Some(pool) = setup().await else {
        return;
    };
    let _guard = QUEUE.lock().await;
    let id = enqueue(&pool, 0).await;

    for attempt in 1..=MAX_ATTEMPTS {
        fail(&pool, id, attempt, "uji gagal")
            .await
            .expect("catat gagal");
        let (status, last_error): (String, Option<String>) =
            sqlx::query_as("SELECT status, last_error FROM core_integration_outbox WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .expect("status");
        let expected = if attempt >= MAX_ATTEMPTS {
            "FAILED"
        } else {
            "PENDING"
        };
        assert_eq!(status, expected, "percobaan ke-{attempt}");
        assert_eq!(last_error.as_deref(), Some("uji gagal"));
    }

    cleanup(&pool, id).await;
}

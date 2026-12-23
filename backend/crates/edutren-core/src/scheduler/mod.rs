//! Database-locked job scheduler.
//!
//! Jobs are defined in code (code, default cron schedule, handler) and
//! synced to `core_scheduled_jobs`. The runner takes one due
//! job with `FOR UPDATE SKIP LOCKED` and then locks the row through
//! `locked_until`, so two instances do not run the same job.
//! Failures are recorded in `core_job_runs` and retried with backoff until
//! `max_attempts`; after that the job waits for its next cron schedule again.
//!
//! Cron schedules are evaluated in UTC (five-field cron pattern). Operators who
//! need WIB write an already shifted schedule; `Asia/Jakarta` has
//! no DST so the conversion is fixed.

use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    str::FromStr,
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use cron::Schedule;
use edutren_shared::AppError;
use sqlx::{PgPool, Row};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::state::AppState;

pub mod jobs;

pub type JobFuture = Pin<Box<dyn Future<Output = Result<usize, AppError>> + Send>>;
pub type JobHandler = Arc<dyn Fn(AppState) -> JobFuture + Send + Sync>;

/// One job definition: a stable code, a default cron schedule, and a handler.
#[derive(Clone)]
pub struct JobDefinition {
    pub code: &'static str,
    pub name: &'static str,
    pub module_code: Option<&'static str>,
    pub cron: &'static str,
    pub handler: JobHandler,
}

/// Job registry that the gateway/modules can add to at startup.
#[derive(Clone, Default)]
pub struct JobRegistry {
    jobs: Arc<RwLock<BTreeMap<String, JobDefinition>>>,
}

impl JobRegistry {
    pub fn with(definitions: Vec<JobDefinition>) -> Self {
        let jobs = definitions
            .into_iter()
            .map(|definition| (definition.code.to_string(), definition))
            .collect();
        Self {
            jobs: Arc::new(RwLock::new(jobs)),
        }
    }

    /// Adds a job at startup (used by the gateway for module jobs).
    pub async fn register(&self, definition: JobDefinition) {
        self.jobs
            .write()
            .await
            .insert(definition.code.to_string(), definition);
    }

    pub async fn get(&self, code: &str) -> Option<JobDefinition> {
        self.jobs.read().await.get(code).cloned()
    }

    pub async fn definitions(&self) -> Vec<JobDefinition> {
        self.jobs.read().await.values().cloned().collect()
    }
}

/// The next cron schedule after `after`. Five-field patterns (minute, hour,
/// day, month, weekday) are accepted like Unix cron; the cron crate uses a leading
/// seconds field, so `0` is prepended when there are only five fields.
pub fn next_after(expression: &str, after: DateTime<Utc>) -> Result<DateTime<Utc>, AppError> {
    let normalized = if expression.split_whitespace().count() == 5 {
        format!("0 {expression}")
    } else {
        expression.to_string()
    };
    let schedule = Schedule::from_str(&normalized).map_err(|error| {
        AppError::bad_request(
            "CRON_INVALID",
            format!("Jadwal cron '{expression}' tidak valid: {error}"),
        )
    })?;
    schedule.after(&after).next().ok_or_else(|| {
        AppError::bad_request(
            "CRON_EMPTY",
            format!("Jadwal cron '{expression}' tidak menghasilkan waktu berikutnya."),
        )
    })
}

/// Retry delay after a failure: 1, 2, 4, 8 minutes, at most 1 hour.
pub fn retry_delay_secs(attempts: i32) -> i64 {
    let exponent = u32::try_from(attempts.clamp(1, 10)).unwrap_or(10);
    (60i64 << exponent.saturating_sub(1)).min(3600)
}

/// Syncs code definitions to the database without overwriting schedules/active flags
/// already changed by the operator.
pub async fn sync_definitions(pool: &PgPool, registry: &JobRegistry) -> Result<(), AppError> {
    for definition in registry.definitions().await {
        sqlx::query(
            r#"
            INSERT INTO core_scheduled_jobs (id, code, name, module_code, cron)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (code) DO UPDATE
            SET name = EXCLUDED.name,
                module_code = EXCLUDED.module_code,
                updated_at = NOW()
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(definition.code)
        .bind(definition.name)
        .bind(definition.module_code)
        .bind(definition.cron)
        .execute(pool)
        .await?;
    }
    Ok(())
}

struct ClaimedJob {
    id: Uuid,
    code: String,
    cron: String,
    attempts: i32,
    max_attempts: i32,
}

/// Runs one due job, if any. `Ok(false)` means there is no
/// job ready.
pub async fn tick(state: &AppState, now: DateTime<Utc>) -> Result<bool, AppError> {
    let Some(job) = claim(state, now).await? else {
        return Ok(false);
    };
    let definition = state.jobs.get(&job.code).await;
    let started = Instant::now();
    let result = match definition {
        Some(definition) => (definition.handler)(state.clone()).await,
        None => Err(AppError::Internal(format!(
            "Job '{}' tidak memiliki handler terdaftar.",
            job.code
        ))),
    };
    let duration_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);

    match result {
        Ok(affected) => {
            finish_success(state, &job, now, duration_ms, affected).await?;
        }
        Err(error) => {
            finish_failure(state, &job, now, duration_ms, &error.to_string()).await?;
        }
    }
    Ok(true)
}

/// The pick is materialized: a plain subquery can run again per joined row and lock jobs that are
/// never returned.
async fn claim(state: &AppState, now: DateTime<Utc>) -> Result<Option<ClaimedJob>, AppError> {
    let lease_until = now + chrono::Duration::seconds(i64::from(state.config.scheduler_lease_secs));
    let row = sqlx::query(
        r#"
        WITH pick AS MATERIALIZED (
            SELECT id FROM core_scheduled_jobs
            WHERE enabled
              AND next_run_at <= $3
              AND (locked_until IS NULL OR locked_until < $3)
            ORDER BY next_run_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE core_scheduled_jobs j
        SET locked_by = $1, locked_until = $2, updated_at = NOW()
        FROM pick
        WHERE j.id = pick.id
        RETURNING j.id, j.code, j.cron, j.attempts, j.max_attempts
        "#,
    )
    .bind(&state.instance_id)
    .bind(lease_until)
    .bind(now)
    .fetch_optional(&state.pool)
    .await?;

    Ok(row.map(|row| ClaimedJob {
        id: row.get("id"),
        code: row.get("code"),
        cron: row.get("cron"),
        attempts: row.get("attempts"),
        max_attempts: row.get("max_attempts"),
    }))
}

async fn finish_success(
    state: &AppState,
    job: &ClaimedJob,
    now: DateTime<Utc>,
    duration_ms: i64,
    affected: usize,
) -> Result<(), AppError> {
    let next = next_after(&job.cron, now)?;
    let affected = i64::try_from(affected).unwrap_or(i64::MAX);
    sqlx::query(
        r#"
        UPDATE core_scheduled_jobs
        SET last_run_at = $2, last_status = 'SUCCEEDED', attempts = 0, last_error = NULL,
            next_run_at = $3, locked_by = NULL, locked_until = NULL, updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(job.id)
    .bind(now)
    .bind(next)
    .execute(&state.pool)
    .await?;
    sqlx::query(
        "INSERT INTO core_job_runs (id, job_id, status, started_at, finished_at, duration_ms, error)
         VALUES ($1, $2, 'SUCCEEDED', $3, $4, $5, NULL)",
    )
    .bind(Uuid::now_v7())
    .bind(job.id)
    .bind(now)
    .bind(now + chrono::Duration::milliseconds(duration_ms))
    .bind(duration_ms)
    .execute(&state.pool)
    .await?;
    tracing::debug!(job = %job.code, affected, "scheduler: job selesai");
    Ok(())
}

async fn finish_failure(
    state: &AppState,
    job: &ClaimedJob,
    now: DateTime<Utc>,
    duration_ms: i64,
    error: &str,
) -> Result<(), AppError> {
    let attempts = job.attempts + 1;
    // After the attempt limit, the job waits for its next cron schedule; attempts
    // are kept as a trace until the next success.
    let next = if attempts < job.max_attempts {
        now + chrono::Duration::seconds(retry_delay_secs(attempts))
    } else {
        next_after(&job.cron, now)?
    };
    sqlx::query(
        r#"
        UPDATE core_scheduled_jobs
        SET last_run_at = $2, last_status = 'FAILED', attempts = $3, last_error = $4,
            next_run_at = $5, locked_by = NULL, locked_until = NULL, updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(job.id)
    .bind(now)
    .bind(attempts)
    .bind(error)
    .bind(next)
    .execute(&state.pool)
    .await?;
    sqlx::query(
        "INSERT INTO core_job_runs (id, job_id, status, started_at, finished_at, duration_ms, error)
         VALUES ($1, $2, 'FAILED', $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(job.id)
    .bind(now)
    .bind(now + chrono::Duration::milliseconds(duration_ms))
    .bind(duration_ms)
    .bind(error)
    .execute(&state.pool)
    .await?;
    tracing::warn!(job = %job.code, attempts, error, "scheduler: job gagal");
    Ok(())
}

/// Worker loop: sync definitions, run all ready jobs, then sleep.
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        if let Err(error) = sync_definitions(&state.pool, &state.jobs).await {
            tracing::error!(%error, "scheduler: sinkronisasi definisi gagal");
        }
        let interval = Duration::from_secs(state.config.scheduler_interval_secs);
        loop {
            loop {
                match tick(&state, Utc::now()).await {
                    Ok(true) => continue,
                    Ok(false) => break,
                    Err(error) => {
                        tracing::error!(%error, "scheduler: siklus gagal");
                        break;
                    }
                }
            }
            tokio::time::sleep(interval).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn instant() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 15, 1, 30, 0).unwrap()
    }

    #[test]
    fn next_run_follows_cron() {
        // Every day at 01:00 UTC (08:00 WIB), run at 01:30 → tomorrow 01:00.
        let next = next_after("0 1 * * *", instant()).expect("cron valid");
        assert_eq!(next, Utc.with_ymd_and_hms(2026, 12, 16, 1, 0, 0).unwrap());
    }

    #[test]
    fn invalid_cron_is_rejected() {
        assert!(next_after("bukan cron", instant()).is_err());
    }

    #[test]
    fn retry_backoff_grows_then_caps() {
        assert_eq!(retry_delay_secs(1), 60);
        assert_eq!(retry_delay_secs(2), 120);
        assert_eq!(retry_delay_secs(6), 1920);
        assert_eq!(retry_delay_secs(20), 3600);
    }
}

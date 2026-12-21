//! Current vs latest Edutren version status, schema migration status, and
//! operator-configurable cron schedule (`core.version_check` in `core_scheduled_jobs`).

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post, put},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{license_console, middleware::AuthContext, scheduler, state::AppState};

pub const JOB_CODE: &str = "core.version_check";
pub const DEFAULT_CRON: &str = "0 2 * * *";
const VERSION_FILE: &str = "/opt/edutren/VERSION";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/version", get(get_version))
        .route("/version/schedule", put(update_schedule))
        .route("/version/check", post(trigger_check))
}

/// Installed version from `/opt/edutren/VERSION` (written by install.sh / update.sh),
/// falling back to the compiled Cargo package version.
pub fn current_version() -> String {
    std::fs::read_to_string(VERSION_FILE)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

/// Compares simple semver strings (`v1.2.3` or `1.2.3-rc1`).
pub fn compare_version(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split('-')
            .next()
            .unwrap_or("")
            .split('.')
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    let (mut x, mut y) = (parse(a), parse(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x.cmp(&y)
}

#[derive(Debug, Serialize)]
pub struct SystemVersionDto {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_outdated: bool,
    pub update_required: bool,
    pub release_title: Option<String>,
    pub release_notes: Option<String>,
    pub checked_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub cron: String,
    pub next_run_at: Option<DateTime<Utc>>,
    pub last_run_at: Option<DateTime<Utc>>,
    pub schema_migrations_count: i64,
    pub schema_latest_version: Option<String>,
    pub module_migrations_count: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateScheduleRequest {
    pub cron: String,
}

fn releases_url(state: &AppState) -> String {
    if let Some(activate) = state.config.license_activate_url.as_deref()
        && let Some(origin) = license_console::console_api_origin(activate)
    {
        return format!("{origin}/v1/releases");
    }
    "https://api.edutren.com/v1/releases".to_string()
}

/// Fetches the latest published release from `edutren-website` (`GET /v1/releases`)
/// and falls back to `core_license_status.update` when offline.
pub async fn check_latest_version(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let url = releases_url(state);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("edutren-platform/version-check")
        .build()
        .map_err(|e| AppError::Internal(format!("HTTP client versi: {e}")))?;

    let mut latest: Option<(String, Option<String>, Option<String>, bool)> = None;
    let mut last_error: Option<String> = None;

    let current = current_version();
    let mut any_required_newer = false;
    match client.get(&url).send().await {
        Ok(res) if res.status().is_success() => {
            if let Ok(list) = res.json::<Vec<Value>>().await {
                for item in list {
                    let Some(ver) = item["version"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        continue;
                    };
                    if item["required"].as_bool().unwrap_or(false)
                        && compare_version(ver, &current).is_gt()
                    {
                        any_required_newer = true;
                    }
                    let replace = match &latest {
                        None => true,
                        Some((cur, _, _, _)) => compare_version(ver, cur).is_gt(),
                    };
                    if replace {
                        latest = Some((
                            ver.to_string(),
                            item["title"].as_str().map(str::to_string),
                            item["note"].as_str().map(str::to_string),
                            false,
                        ));
                    }
                }
                if let Some(entry) = latest.as_mut() {
                    entry.3 = any_required_newer;
                }
            } else {
                last_error = Some("Respons daftar rilis tidak valid.".to_string());
            }
        }
        Ok(res) => {
            last_error = Some(format!(
                "Layanan rilis membalas HTTP {}.",
                res.status().as_u16()
            ));
        }
        Err(err) => {
            last_error = Some(format!("Tidak dapat menghubungi layanan rilis: {err}"));
        }
    }

    // Fallback to latest version reported by heartbeat when `/v1/releases` is unreachable or empty.
    if latest.is_none() {
        let mut tx = crate::db::begin_system_tx(&state.pool).await?;
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT update_info FROM core_license_status
             WHERE update_info IS NOT NULL AND update_info <> '{}'::jsonb
             ORDER BY checked_at DESC NULLS LAST LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await
        .ok()
        .flatten();
        let _ = tx.commit().await;
        if let Some((info,)) = row
            && let Some(ver) = info["latest_version"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            latest = Some((
                ver.to_string(),
                None,
                None,
                info["required"].as_bool().unwrap_or(false),
            ));
        }
    }

    let (latest_ver, title, notes, required) = match latest {
        Some((v, t, n, r)) => (Some(v), t, n, r),
        None => (None, None, None, false),
    };

    sqlx::query(
        "INSERT INTO core_version_state
            (id, latest_version, release_title, release_notes, update_required, checked_at, last_error, updated_at)
         VALUES (1, $1, $2, $3, $4, $5, $6, NOW())
         ON CONFLICT (id) DO UPDATE SET
            latest_version = COALESCE(EXCLUDED.latest_version, core_version_state.latest_version),
            release_title = COALESCE(EXCLUDED.release_title, core_version_state.release_title),
            release_notes = COALESCE(EXCLUDED.release_notes, core_version_state.release_notes),
            update_required = CASE WHEN EXCLUDED.latest_version IS NULL THEN core_version_state.update_required ELSE EXCLUDED.update_required END,
            checked_at = EXCLUDED.checked_at,
            last_error = EXCLUDED.last_error,
            updated_at = NOW()",
    )
    .bind(&latest_ver)
    .bind(&title)
    .bind(&notes)
    .bind(required)
    .bind(now)
    .bind(&last_error)
    .execute(&state.pool)
    .await?;

    Ok(usize::from(latest_ver.is_some()))
}

type VersionStateRow = (
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    Option<DateTime<Utc>>,
    Option<String>,
);
type VersionJobRow = (String, Option<DateTime<Utc>>, Option<DateTime<Utc>>);

async fn load_version_dto(state: &AppState) -> Result<SystemVersionDto, AppError> {
    let current = current_version();
    let state_row: Option<VersionStateRow> = sqlx::query_as(
        "SELECT latest_version, release_title, release_notes, update_required, checked_at, last_error
         FROM core_version_state WHERE id = 1",
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| {
        tracing::warn!(error = %e, "failed to load core_version_state");
        e
    })
    .ok()
    .flatten();

    let (latest_version, release_title, release_notes, update_required, checked_at, last_error) =
        state_row.unwrap_or((None, None, None, false, None, None));
    let update_outdated = latest_version
        .as_deref()
        .is_some_and(|latest| compare_version(&current, latest).is_lt());

    let job_row: Option<VersionJobRow> = sqlx::query_as(
        "SELECT cron, next_run_at, last_run_at FROM core_scheduled_jobs WHERE code = $1",
    )
    .bind(JOB_CODE)
    .fetch_optional(&state.pool)
    .await
    .ok()
    .flatten();
    let (cron, next_run_at, last_run_at) =
        job_row.unwrap_or_else(|| (DEFAULT_CRON.to_string(), None, None));

    let (schema_migrations_count, schema_latest_version): (i64, Option<String>) = sqlx::query_as(
        "SELECT count(*)::bigint, max(version)::text FROM _sqlx_migrations WHERE success = TRUE",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap_or((0, None));

    let module_migrations_count: i64 =
        sqlx::query_scalar("SELECT count(*)::bigint FROM core_module_migrations")
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);

    Ok(SystemVersionDto {
        current_version: current,
        latest_version,
        update_outdated,
        update_required: update_outdated && update_required,
        release_title,
        release_notes,
        checked_at,
        last_error,
        cron,
        next_run_at,
        last_run_at,
        schema_migrations_count,
        schema_latest_version,
        module_migrations_count,
    })
}

fn require_admin_or_super(auth: &AuthContext) -> Result<(), AppError> {
    if auth.is_superadmin {
        return Ok(());
    }
    crate::permissions::require_permission(auth, crate::permissions::Permission::Manage)
}

async fn get_version(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<SystemVersionDto>>, AppError> {
    require_admin_or_super(&auth)?;
    Ok(Json(ApiResponse::new(load_version_dto(&state).await?)))
}

async fn trigger_check(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<SystemVersionDto>>, AppError> {
    require_admin_or_super(&auth)?;
    let _ = check_latest_version(&state, Utc::now()).await?;
    Ok(Json(ApiResponse::new(load_version_dto(&state).await?)))
}

fn is_valid_cron_5_fields(expr: &str) -> bool {
    let trimmed = expr.trim();
    trimmed.split_whitespace().count() == 5 && scheduler::next_after(trimmed, Utc::now()).is_ok()
}

async fn update_schedule(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateScheduleRequest>,
) -> Result<Json<ApiResponse<SystemVersionDto>>, AppError> {
    auth.require_superadmin()?;
    let expr = req.cron.trim();
    if !is_valid_cron_5_fields(expr) {
        return Err(AppError::bad_request(
            "VERSION_CRON_INVALID",
            "Gunakan format cron 5 kolom (menit jam tanggal bulan hari), misal: 0 */6 * * *.",
        ));
    }
    let next_run = scheduler::next_after(expr, Utc::now())?;
    sqlx::query(
        "INSERT INTO core_scheduled_jobs (id, code, name, module_code, cron, next_run_at, enabled)
         VALUES ($1, $2, 'Cek versi terbaru Edutren', NULL, $3, $4, TRUE)
         ON CONFLICT (code) DO UPDATE SET
            cron = EXCLUDED.cron,
            next_run_at = EXCLUDED.next_run_at,
            enabled = TRUE,
            updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(JOB_CODE)
    .bind(expr)
    .bind(next_run)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(load_version_dto(&state).await?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_version_handles_v_prefix_and_prerelease() {
        assert_eq!(
            compare_version("v0.1.1", "0.1.1"),
            std::cmp::Ordering::Equal
        );
        assert_eq!(compare_version("0.1.0", "v0.1.1"), std::cmp::Ordering::Less);
        assert_eq!(
            compare_version("0.2.0", "0.1.9"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_version("1.0.0-beta.1", "1.0.0"),
            std::cmp::Ordering::Equal
        );
    }

    #[test]
    fn validates_five_field_cron_expressions() {
        assert!(is_valid_cron_5_fields("0 2 * * *"));
        assert!(is_valid_cron_5_fields("*/15 */6 1-15 * 1-5"));
        assert!(!is_valid_cron_5_fields("0 0 2 * * *"));
        assert!(!is_valid_cron_5_fields("0 2 * *"));
        assert!(!is_valid_cron_5_fields("not a valid cron expr"));
    }
}

//! Updating Edutren from the web (K-124): `GET|POST /system/update`, superadmin only.
//!
//! The web process never gets root. How the update runs depends on the installation:
//!
//! - **systemd** (`install.sh`): the API leaves a small request file that names only a version.
//!   `edutren-update.path` notices it and starts `edutren-server apply-update` as root, which
//!   checks the request again and runs `update.sh`. Progress comes back through a folder that
//!   only root can write to.
//! - **panel** (Dokploy, Coolify): the API calls the deploy URL the operator put in
//!   `EDUTREN_UPDATE_WEBHOOK_URL`; the panel pulls the new images and restarts the stack.
//! - anything else: the screen shows the command to run on the server.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    middleware::AuthContext,
    state::AppState,
    system_version::{compare_version, current_version},
};

/// Written by the API (user `edutren`), read and removed by root.
pub const REQUEST_FILE: &str = "/var/lib/edutren/update-request.json";
/// Owned by root and only readable by the `edutren` group, so the API cannot fake a result.
pub const STATE_DIR: &str = "/var/lib/edutren-update";
/// Present once the installer has enabled `edutren-update.path`.
pub const READY_FILE: &str = "ready";
pub const STATUS_FILE: &str = "status.json";
pub const STEP_FILE: &str = "step";
pub const LOG_FILE: &str = "log.txt";

/// The path unit reacts within a second; after this the service is clearly not listening.
const PICKUP_LIMIT: chrono::TimeDelta = chrono::TimeDelta::minutes(2);
/// `edutren-update.service` is stopped by systemd after 60 minutes.
const RUN_LIMIT: chrono::TimeDelta = chrono::TimeDelta::minutes(65);
const WEBHOOK_LIMIT: chrono::TimeDelta = chrono::TimeDelta::minutes(30);
const LOG_TAIL_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone)]
pub struct UpdateSettings {
    pub request_file: PathBuf,
    pub state_dir: PathBuf,
    /// Deploy URL of the panel. Set by the server operator only, never from the web.
    pub webhook_url: Option<String>,
    /// Secret. Sent as `Authorization: Bearer` (Coolify) and `x-api-key` (Dokploy).
    pub webhook_token: Option<String>,
    /// JSON body, e.g. `{"composeId":"..."}` for Dokploy.
    pub webhook_body: Option<String>,
    /// Image tag the compose file is pinned to; a redeploy cannot leave it.
    pub pinned_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            request_file: PathBuf::from(REQUEST_FILE),
            state_dir: PathBuf::from(STATE_DIR),
            webhook_url: None,
            webhook_token: None,
            webhook_body: None,
            pinned_version: None,
        }
    }
}

impl UpdateSettings {
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            webhook_url: get("EDUTREN_UPDATE_WEBHOOK_URL"),
            webhook_token: get("EDUTREN_UPDATE_WEBHOOK_TOKEN"),
            webhook_body: get("EDUTREN_UPDATE_WEBHOOK_BODY"),
            pinned_version: get("EDUTREN_VERSION").filter(|tag| tag != "latest"),
            ..Self::default()
        }
    }
}

/// What the API asks root to do. It names a version and nothing else: no path, no URL, no option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRequest {
    pub id: Uuid,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UpdateState {
    Running,
    Succeeded,
    Failed,
}

/// `status.json`, written by root.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub id: Uuid,
    pub state: UpdateState,
    pub message: Option<String>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Release tag for a version: `0.2.0` and `v0.2.0` both give `v0.2.0`. `None` for anything that is
/// not a plain release number, because the tag ends up in a download address and a folder name.
pub fn release_tag(version: &str) -> Option<String> {
    let bare = version.trim();
    let bare = bare.strip_prefix('v').unwrap_or(bare);
    let (numbers, suffix) = match bare.split_once('-') {
        Some((numbers, suffix)) => (numbers, Some(suffix)),
        None => (bare, None),
    };
    let parts: Vec<&str> = numbers.split('.').collect();
    let plain = parts.len() == 3
        && parts.iter().all(|part| {
            (1..=6).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        });
    let suffix_ok = suffix.is_none_or(|text| {
        (1..=20).contains(&text.len())
            && !text.contains("..")
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
    });
    (plain && suffix_ok).then(|| format!("v{bare}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UpdateMethod {
    Systemd,
    Webhook,
    Manual,
}

impl UpdateMethod {
    fn code(self) -> &'static str {
        match self {
            Self::Systemd => "SYSTEMD",
            Self::Webhook => "WEBHOOK",
            Self::Manual => "MANUAL",
        }
    }
}

/// How this installation can be updated, and why the button cannot be used when it cannot.
struct Route {
    method: UpdateMethod,
    blocked: Option<&'static str>,
    command: Option<String>,
}

fn route(settings: &UpdateSettings, in_container: bool, current: &str) -> Route {
    if settings.state_dir.join(READY_FILE).exists() {
        return Route {
            method: UpdateMethod::Systemd,
            blocked: None,
            command: None,
        };
    }
    if settings.webhook_url.is_some() {
        return Route {
            method: UpdateMethod::Webhook,
            blocked: settings.pinned_version.as_ref().map(|_| {
                "Versi dikunci lewat EDUTREN_VERSION di pengaturan server. Hapus isian itu, lalu deploy ulang sekali agar tombol ini bisa dipakai."
            }),
            command: None,
        };
    }
    if in_container {
        return Route {
            method: UpdateMethod::Manual,
            blocked: Some(
                "Instalasi Docker ini belum terhubung ke panel deploy. Isi EDUTREN_UPDATE_WEBHOOK_URL (Dokploy atau Coolify) agar pembaruan bisa dijalankan dari sini, atau jalankan perintah berikut di server.",
            ),
            command: Some("docker compose pull && docker compose up -d".to_string()),
        };
    }
    Route {
        method: UpdateMethod::Manual,
        blocked: Some(
            "Layanan pembaruan belum terpasang di server ini. Jalankan perintah berikut sekali di server; sesudahnya pembaruan cukup dari halaman ini.",
        ),
        command: Some(match release_tag(current) {
            Some(tag) => format!("sudo bash /opt/edutren/releases/{tag}/update.sh"),
            None => "sudo bash update.sh".to_string(),
        }),
    }
}

fn in_container() -> bool {
    Path::new("/.dockerenv").exists() || Path::new("/run/.containerenv").exists()
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UpdateRunDto {
    pub id: Uuid,
    pub method: String,
    pub from_version: String,
    pub target_version: String,
    pub status: String,
    pub message: Option<String>,
    pub requested_by_name: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct SystemUpdateDto {
    pub method: UpdateMethod,
    /// Why the button cannot be used here; `None` when it can.
    pub blocked_reason: Option<&'static str>,
    /// What to run on the server instead.
    pub command: Option<String>,
    /// `CHECK`, `DOWNLOAD`, `BACKUP`, `INSTALL` while `update.sh` runs.
    pub step: Option<String>,
    pub log: Option<String>,
    /// Newest first; the running one, if any, is the first.
    pub runs: Vec<UpdateRunDto>,
}

#[derive(Debug, Deserialize)]
pub struct StartUpdateRequest {
    /// The version shown on the screen, so nobody installs one they have not seen.
    pub version: String,
    /// Required for a panel, which does not back up the database itself.
    #[serde(default)]
    pub backup_confirmed: bool,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/update", get(get_update).post(start_update))
}

fn read_status(settings: &UpdateSettings) -> Option<UpdateStatus> {
    let text = std::fs::read_to_string(settings.state_dir.join(STATUS_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

fn read_log_tail(settings: &UpdateSettings) -> Option<String> {
    let text = std::fs::read(settings.state_dir.join(LOG_FILE)).ok()?;
    let start = text.len().saturating_sub(LOG_TAIL_BYTES);
    let tail = String::from_utf8_lossy(&text[start..]).trim().to_string();
    (!tail.is_empty()).then_some(tail)
}

/// Puts the request in place in one step: a reader never sees half a file, and a request that is
/// still waiting is not replaced.
fn write_request(path: &Path, request: &UpdateRequest) -> std::io::Result<()> {
    let draft = path.with_extension(format!("{}.tmp", request.id));
    let written = (|| {
        let mut file = std::fs::File::create_new(&draft)?;
        file.write_all(&serde_json::to_vec(request)?)?;
        file.sync_all()?;
        std::fs::hard_link(&draft, path)
    })();
    let _ = std::fs::remove_file(&draft);
    written
}

/// The outcome of a run that is still open in the database, or `None` while it is going on.
fn outcome(
    method: &str,
    run_id: Uuid,
    from_version: &str,
    requested_at: DateTime<Utc>,
    status: Option<&UpdateStatus>,
    current: &str,
    now: DateTime<Utc>,
) -> Option<(UpdateState, Option<String>, DateTime<Utc>)> {
    let age = now - requested_at;
    let failed = |message: &str| Some((UpdateState::Failed, Some(message.to_string()), now));
    if method == "WEBHOOK" {
        if compare_version(current, from_version).is_gt() {
            return Some((UpdateState::Succeeded, None, now));
        }
        return if age > WEBHOOK_LIMIT {
            failed("Versi belum berubah setelah 30 menit. Periksa log deploy di panel server.")
        } else {
            None
        };
    }
    match status.filter(|status| status.id == run_id) {
        Some(status) if status.state != UpdateState::Running => Some((
            status.state,
            status.message.clone(),
            status.finished_at.unwrap_or(now),
        )),
        Some(_) if age > RUN_LIMIT => failed(
            "Pembaruan terhenti sebelum selesai, misalnya karena server dimulai ulang. Periksa versi yang terpasang, lalu coba lagi.",
        ),
        Some(_) => None,
        None if age > PICKUP_LIMIT => failed(
            "Layanan pembaruan di server tidak menanggapi. Jalankan di server: sudo systemctl restart edutren-update.path",
        ),
        None => None,
    }
}

type OpenRun = (Uuid, String, String, DateTime<Utc>);

/// Closes the open run once its result is known.
async fn reconcile(
    pool: &PgPool,
    settings: &UpdateSettings,
    current: &str,
) -> Result<(), AppError> {
    let open: Option<OpenRun> = sqlx::query_as(
        "SELECT id, method, from_version, requested_at FROM core_update_runs WHERE status = 'RUNNING'",
    )
    .fetch_optional(pool)
    .await?;
    let Some((id, method, from_version, requested_at)) = open else {
        return Ok(());
    };
    let status = read_status(settings);
    let Some((state, message, finished_at)) = outcome(
        &method,
        id,
        &from_version,
        requested_at,
        status.as_ref(),
        current,
        Utc::now(),
    ) else {
        return Ok(());
    };
    if method == "SYSTEMD" && status.is_none_or(|status| status.id != id) {
        // Never picked up: take it back, or it would start much later without anyone expecting it.
        let _ = std::fs::remove_file(&settings.request_file);
    }
    sqlx::query(
        "UPDATE core_update_runs SET status = $2, message = $3, finished_at = $4
         WHERE id = $1 AND status = 'RUNNING'",
    )
    .bind(id)
    .bind(if state == UpdateState::Succeeded {
        "SUCCEEDED"
    } else {
        "FAILED"
    })
    .bind(message)
    .bind(finished_at)
    .execute(pool)
    .await?;
    Ok(())
}

async fn load(state: &AppState) -> Result<SystemUpdateDto, AppError> {
    let settings = &state.config.update;
    let current = current_version();
    reconcile(&state.pool, settings, &current).await?;
    let runs: Vec<UpdateRunDto> = sqlx::query_as(
        "SELECT r.id, r.method, r.from_version, r.target_version, r.status, r.message,
                u.full_name AS requested_by_name, r.requested_at, r.finished_at
           FROM core_update_runs r LEFT JOIN core_users u ON u.id = r.requested_by
          ORDER BY r.requested_at DESC LIMIT 5",
    )
    .fetch_all(&state.pool)
    .await?;
    let route = route(settings, in_container(), &current);
    // Root starts a new log for every run, so it only belongs to the newest one.
    let status = read_status(settings);
    let own = runs
        .first()
        .filter(|run| status.as_ref().is_some_and(|status| status.id == run.id));
    let step = own
        .filter(|run| run.status == "RUNNING")
        .and_then(|_| std::fs::read_to_string(settings.state_dir.join(STEP_FILE)).ok())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    let log = own.and_then(|_| read_log_tail(settings));
    Ok(SystemUpdateDto {
        method: route.method,
        blocked_reason: route.blocked,
        command: route.command,
        step,
        log,
        runs,
    })
}

async fn get_update(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<SystemUpdateDto>>, AppError> {
    auth.require_superadmin()?;
    Ok(Json(ApiResponse::new(load(&state).await?)))
}

async fn start_update(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<StartUpdateRequest>,
) -> Result<Json<ApiResponse<SystemUpdateDto>>, AppError> {
    auth.require_superadmin()?;
    let settings = &state.config.update;
    let current = current_version();
    let route = route(settings, in_container(), &current);
    if let Some(reason) = route.blocked {
        return Err(AppError::bad_request("UPDATE_UNAVAILABLE", reason));
    }
    if route.method == UpdateMethod::Webhook && !req.backup_confirmed {
        return Err(AppError::bad_request(
            "UPDATE_BACKUP_UNCONFIRMED",
            "Panel tidak mencadangkan database. Cadangkan dulu, lalu centang konfirmasinya.",
        ));
    }
    let latest: Option<String> =
        sqlx::query_scalar("SELECT latest_version FROM core_version_state WHERE id = 1")
            .fetch_optional(&state.pool)
            .await?
            .flatten();
    let target = latest.as_deref().and_then(release_tag).ok_or_else(|| {
        AppError::bad_request(
            "UPDATE_VERSION_UNKNOWN",
            "Versi terbaru belum diketahui. Tekan Cek versi sekarang lebih dulu.",
        )
    })?;
    if release_tag(&req.version).as_deref() != Some(target.as_str()) {
        return Err(AppError::conflict(
            "UPDATE_VERSION_CHANGED",
            None,
            "Versi terbaru sudah berubah sejak halaman dibuka. Muat ulang, lalu periksa catatan rilisnya.",
        ));
    }
    if !compare_version(&target, &current).is_gt() {
        return Err(AppError::conflict(
            "UPDATE_NOT_NEEDED",
            None,
            "Server ini sudah memakai versi terbaru.",
        ));
    }
    reconcile(&state.pool, settings, &current).await?;

    let id = Uuid::now_v7();
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let inserted = sqlx::query(
        "INSERT INTO core_update_runs (id, method, from_version, target_version, requested_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT ((TRUE)) WHERE status = 'RUNNING' DO NOTHING",
    )
    .bind(id)
    .bind(route.method.code())
    .bind(&current)
    .bind(&target)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(AppError::conflict(
            "UPDATE_RUNNING",
            None,
            "Pembaruan lain masih berjalan. Tunggu sampai selesai.",
        ));
    }
    edutren_shared::AuditRecorder::record(
        &mut tx,
        edutren_shared::AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_update_runs",
            entity_id: id,
            action: "SYSTEM_UPDATE_STARTED",
            before_state: Some(serde_json::json!({ "version": current })),
            after_state: Some(serde_json::json!({
                "version": target,
                "method": route.method.code(),
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    // Committed first: the update restarts this very process.
    tx.commit().await?;

    let started = match route.method {
        UpdateMethod::Webhook => call_webhook(settings).await,
        _ => write_request(
            &settings.request_file,
            &UpdateRequest {
                id,
                version: target.clone(),
            },
        )
        .map_err(|error| {
            tracing::error!(%error, file = %settings.request_file.display(), "update request not written");
            "Permintaan pembaruan tidak dapat ditulis di server. Periksa izin folder /var/lib/edutren.".to_string()
        }),
    };
    if let Err(message) = started {
        sqlx::query(
            "UPDATE core_update_runs SET status = 'FAILED', message = $2, finished_at = NOW()
             WHERE id = $1",
        )
        .bind(id)
        .bind(&message)
        .execute(&state.pool)
        .await?;
        return Err(AppError::conflict("UPDATE_NOT_STARTED", None, message));
    }
    tracing::info!(%id, from_version = %current, target_version = %target, method = route.method.code(), "update started");
    Ok(Json(ApiResponse::new(load(&state).await?)))
}

/// Calls the panel. The address may hold a secret, so neither it nor the reply is logged or shown.
async fn call_webhook(settings: &UpdateSettings) -> Result<(), String> {
    let Some(url) = settings.webhook_url.as_deref() else {
        return Err("EDUTREN_UPDATE_WEBHOOK_URL belum diisi.".to_string());
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("edutren-platform/update")
        .build()
        .map_err(|_| "Panel deploy tidak dapat dihubungi.".to_string())?;
    let mut request = client.post(url);
    if let Some(token) = settings.webhook_token.as_deref() {
        request = request.bearer_auth(token).header("x-api-key", token);
    }
    request = match settings.webhook_body.as_deref() {
        Some(body) => request
            .header("content-type", "application/json")
            .body(body.to_string()),
        None => request.header("content-length", "0"),
    };
    match request.send().await {
        Ok(reply) if reply.status().is_success() => Ok(()),
        Ok(reply) => Err(format!(
            "Panel deploy menolak permintaan (HTTP {}). Periksa alamat, token, dan isi webhook di pengaturan server.",
            reply.status().as_u16()
        )),
        // Some panels restart this container before they answer; the version check decides then.
        Err(error) if error.is_timeout() => Ok(()),
        Err(error) => {
            tracing::warn!(error = %error.without_url(), "deploy webhook failed");
            Err("Panel deploy tidak dapat dihubungi dari server ini.".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_release_numbers_become_a_tag() {
        assert_eq!(release_tag("0.2.0").as_deref(), Some("v0.2.0"));
        assert_eq!(release_tag(" v1.10.3 ").as_deref(), Some("v1.10.3"));
        assert_eq!(release_tag("1.0.0-rc.1").as_deref(), Some("v1.0.0-rc.1"));
        for bad in [
            "",
            "v",
            "latest",
            "main-abc1234",
            "1.0",
            "1.0.0.0",
            "1.0.x",
            "1.0.0-",
            "1.0.0-a..b",
            "1.0.0/../../etc",
            "1.0.0 --force",
            "1.0.0-rc;id",
            "1.0.0\n2",
            "vv1.0.0",
        ] {
            assert_eq!(release_tag(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_route_follows_the_installation() {
        let dir = std::env::temp_dir().join(format!("edutren-update-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut settings = UpdateSettings {
            state_dir: dir.clone(),
            ..UpdateSettings::default()
        };
        let plain = route(&settings, false, "v0.1.6");
        assert_eq!(plain.method, UpdateMethod::Manual);
        assert_eq!(
            plain.command.as_deref(),
            Some("sudo bash /opt/edutren/releases/v0.1.6/update.sh")
        );
        assert!(
            route(&settings, true, "0.1.6")
                .command
                .unwrap()
                .contains("docker")
        );

        settings.webhook_url = Some("https://panel.test/deploy".into());
        let panel = route(&settings, true, "0.1.6");
        assert_eq!(panel.method, UpdateMethod::Webhook);
        assert!(panel.blocked.is_none());
        settings.pinned_version = Some("0.1.6".into());
        assert!(route(&settings, true, "0.1.6").blocked.is_some());

        std::fs::write(dir.join(READY_FILE), "").unwrap();
        assert_eq!(
            route(&settings, false, "0.1.6").method,
            UpdateMethod::Systemd
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_waiting_request_is_not_replaced() {
        let dir = std::env::temp_dir().join(format!("edutren-update-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("update-request.json");
        let first = UpdateRequest {
            id: Uuid::now_v7(),
            version: "v0.2.0".into(),
        };
        write_request(&path, &first).unwrap();
        let second = UpdateRequest {
            id: Uuid::now_v7(),
            version: "v0.3.0".into(),
        };
        assert!(write_request(&path, &second).is_err());
        let kept: UpdateRequest = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(kept, first);
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "no draft is left behind"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_run_ends_with_its_own_result_or_when_nobody_answers() {
        let id = Uuid::now_v7();
        let now = Utc::now();
        let status = |id, state| UpdateStatus {
            id,
            state,
            message: Some("pesan".into()),
            finished_at: Some(now),
        };
        let run = |status: Option<&UpdateStatus>, minutes: i64| {
            outcome(
                "SYSTEMD",
                id,
                "v0.1.6",
                now - chrono::TimeDelta::minutes(minutes),
                status,
                "v0.1.6",
                now,
            )
            .map(|result| result.0)
        };
        assert_eq!(run(None, 1), None);
        assert_eq!(run(None, 3), Some(UpdateState::Failed));
        let running = status(id, UpdateState::Running);
        assert_eq!(run(Some(&running), 20), None);
        assert_eq!(run(Some(&running), 70), Some(UpdateState::Failed));
        assert_eq!(
            run(Some(&status(id, UpdateState::Succeeded)), 5),
            Some(UpdateState::Succeeded)
        );
        // The result of an earlier run says nothing about this one.
        let other = status(Uuid::now_v7(), UpdateState::Succeeded);
        assert_eq!(run(Some(&other), 1), None);

        let panel = |current: &str, minutes: i64| {
            outcome(
                "WEBHOOK",
                id,
                "0.1.6",
                now - chrono::TimeDelta::minutes(minutes),
                None,
                current,
                now,
            )
            .map(|result| result.0)
        };
        assert_eq!(panel("0.1.6", 5), None);
        assert_eq!(panel("0.2.0", 5), Some(UpdateState::Succeeded));
        assert_eq!(panel("0.1.6", 31), Some(UpdateState::Failed));
    }
}

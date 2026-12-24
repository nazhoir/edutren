//! License tokens of this installation: checks when a workspace is created,
//! activation, and the daily report.
//!
//! Tokens are issued by the Edutren dashboard at `api.edutren.com` as PASETO
//! `v4.public` (contract: `edutren-website/docs/LICENSE-API.md`); the token format is
//! handled in `license_console.rs`. This module:
//!
//! 1. **Offline** — checks the token signature with `EDUTREN_LICENSE_PUBLIC_KEY` when a
//!    workspace is created, without network I/O.
//! 2. **Activation** — binds the token to this installation through `activate_url`
//!    (`/etc/edutren/edutren.toml` or `EDUTREN_LICENSE_ACTIVATE_URL`).
//! 3. **Report** — a daily job sends the heartbeat and stores the answer in
//!    `core_license_status`.
//!
//! When `EDUTREN_LICENSE_PUBLIC_KEY` is empty outside production, the token is only
//! checked for length (>= 8) so development installations and tests keep working.
//! This lenient mode is logged as a warning at start.

use chrono::{DateTime, Utc};
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};

use crate::state::AppState;

/// `v` of [`LicenseClaims`]; kept for the shape stored with each workspace.
pub const TOKEN_VERSION: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LicenseLimits {
    pub workspaces: i64,
    pub institutions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LicenseClaims {
    pub v: u8,
    pub iss: String,
    pub sub: String,
    pub org_name: String,
    pub org_type: String,
    pub iat: i64,
    pub exp: i64,
    pub limits: LicenseLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseError {
    Malformed,
    InvalidSignature,
    UnsupportedVersion,
    Expired,
    WrongIssuer,
    InvalidPublicKey,
    /// Console tokens only: `nbf` is still in the future.
    NotYetValid,
}

impl LicenseError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Malformed => "LICENSE_TOKEN_MALFORMED",
            Self::InvalidSignature => "LICENSE_SIGNATURE_INVALID",
            Self::UnsupportedVersion => "LICENSE_VERSION_UNSUPPORTED",
            Self::Expired => "LICENSE_EXPIRED",
            Self::WrongIssuer => "LICENSE_ISSUER_MISMATCH",
            Self::InvalidPublicKey => "LICENSE_PUBLIC_KEY_INVALID",
            Self::NotYetValid => "LICENSE_NOT_YET_VALID",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Malformed => "Token lisensi tidak dikenali.",
            Self::InvalidSignature => "Tanda tangan token lisensi tidak sah.",
            Self::UnsupportedVersion => "Versi token lisensi tidak didukung.",
            Self::Expired => "Token lisensi sudah kedaluwarsa.",
            Self::WrongIssuer => "Token lisensi diterbitkan pihak lain.",
            Self::InvalidPublicKey => "Kunci publik console tidak valid.",
            Self::NotYetValid => "Token lisensi belum berlaku.",
        }
    }

    pub fn app_error(self) -> AppError {
        AppError::bad_request(self.code(), self.message())
    }
}

impl std::fmt::Display for LicenseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

/// Whether the installation enforces cryptographic verification (`EDUTREN_LICENSE_PUBLIC_KEY`).
pub fn enforced(config: &crate::config::AppConfig) -> bool {
    config.license_public_key.is_some()
}

/// Result of license activation at the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    /// `BOUND`, or `SKIPPED` when activation is not configured.
    pub status: String,
    /// Full answer of the Edutren console (`api.edutren.com`): token owner,
    /// entitlements, and reporting policy. `None` when activation was skipped.
    pub console: Option<crate::license_console::ConsoleReport>,
}

/// Activation URL: `activate_url` in the configuration file or
/// `EDUTREN_LICENSE_ACTIVATE_URL`.
pub fn activation_url(config: &crate::config::AppConfig) -> Option<String> {
    config
        .license_activate_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_string)
}

/// HTTP client for license activation.
pub fn activation_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .user_agent("edutren-platform/license-activate")
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|err| AppError::Internal(format!("HTTP client lisensi: {err}")))
}

/// Activate the token for this installation before the workspace is created.
///
/// Without a public key or an activation URL, the check is skipped (offline
/// mode). When the console cannot be reached, workspace creation is rejected
/// with 503 so the token cannot be used without activation.
/// The `POST /v1/licenses/activate` body follows the console contract: `token`, `installation_id`,
/// `domain` (host from `PUBLIC_APP_URL`), and `app_version`. `installation_id` is required;
/// without it activation is rejected (fail closed).
pub fn activation_payload(
    token: &str,
    installation_id: Option<&str>,
    public_app_url: Option<&str>,
) -> Result<serde_json::Value, AppError> {
    let installation_id = installation_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppError::service_unavailable(
                "LICENSE_INSTALLATION_ID_MISSING",
                "EDUTREN_INSTALLATION_ID wajib diisi untuk mengaktifkan lisensi.",
            )
        })?;
    let domain = public_app_url
        .map(host_of_url)
        .filter(|host| !host.is_empty());
    Ok(serde_json::json!({
        "token": token,
        "installation_id": installation_id,
        "domain": domain,
        "app_version": env!("CARGO_PKG_VERSION"),
    }))
}

fn host_of_url(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_lowercase()
}

pub async fn claim_activation(
    client: &reqwest::Client,
    config: &crate::config::AppConfig,
    token: &str,
) -> Result<Activation, AppError> {
    claim_activation_with_installation(
        client,
        config,
        config.license_installation_id.as_deref(),
        token,
    )
    .await
}

/// Like [`claim_activation`], but resolves `installation_id` the way the console
/// contract asks: `EDUTREN_INSTALLATION_ID` when set, otherwise an id created once
/// and kept in the database (`license_console::installation_id`).
pub async fn claim_activation_for(
    state: &AppState,
    client: &reqwest::Client,
    token: &str,
) -> Result<Activation, AppError> {
    let installation_id = if enforced(&state.config) && activation_url(&state.config).is_some() {
        Some(
            crate::license_console::installation_id(
                &state.pool,
                state.config.license_installation_id.as_deref(),
            )
            .await?,
        )
    } else {
        state.config.license_installation_id.clone()
    };
    claim_activation_with_installation(client, &state.config, installation_id.as_deref(), token)
        .await
}

async fn claim_activation_with_installation(
    client: &reqwest::Client,
    config: &crate::config::AppConfig,
    installation_id: Option<&str>,
    token: &str,
) -> Result<Activation, AppError> {
    if !enforced(config) {
        return Ok(Activation {
            status: "SKIPPED".to_string(),
            console: None,
        });
    }
    let Some(url) = activation_url(config) else {
        tracing::warn!("activate_url lisensi kosong; aktivasi token dilewati");
        return Ok(Activation {
            status: "SKIPPED".to_string(),
            console: None,
        });
    };

    let mut payload = activation_payload(token, installation_id, config.public_app_url.as_deref())?;
    // `stats` is optional for the console; it is added by the heartbeat job too.
    payload["stats"] = serde_json::json!({});
    let response = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .map_err(|err| {
            AppError::service_unavailable(
                "LICENSE_ACTIVATION_UNAVAILABLE",
                format!(
                    "Edutren tidak dapat dihubungi untuk mengaktifkan token lisensi ({}). Coba lagi.",
                    err.without_url()
                ),
            )
        })?;

    let status = response.status();
    let body: serde_json::Value = response.json().await.map_err(|_| {
        AppError::service_unavailable(
            "LICENSE_ACTIVATION_BAD_RESPONSE",
            "Respons aktivasi lisensi dari Edutren tidak dapat dibaca.",
        )
    })?;
    map_activation_response(status, &body)
}

fn map_activation_response(
    status: reqwest::StatusCode,
    body: &serde_json::Value,
) -> Result<Activation, AppError> {
    // Edutren console (`api.edutren.com`): answer at top level, lowercase codes.
    if status.is_success()
        && body.get("data").is_none()
        && let Some(report) = crate::license_console::parse_report(body)
    {
        if !report.is_active() {
            let code = match report.status.as_str() {
                "revoked" => "token_revoked",
                "expired" => "token_expired",
                "not_yet_valid" => "token_not_yet_valid",
                _ => "unknown",
            };
            return Err(crate::license_console::console_error(
                reqwest::StatusCode::FORBIDDEN,
                code,
            ));
        }
        return Ok(Activation {
            status: "BOUND".to_string(),
            console: Some(report),
        });
    }
    if !status.is_success()
        && let Some(code) = body
            .pointer("/error/code")
            .and_then(serde_json::Value::as_str)
        && code.chars().any(|ch| ch.is_ascii_lowercase())
    {
        return Err(crate::license_console::console_error(status, code));
    }
    if status.is_success() {
        return Err(AppError::service_unavailable(
            "LICENSE_ACTIVATION_BAD_RESPONSE",
            "Respons aktivasi lisensi dari Edutren tidak dapat dibaca.",
        ));
    }
    let message = body
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Aktivasi lisensi ditolak oleh Edutren.");
    if status.is_client_error() {
        return Err(AppError::forbidden(
            "LICENSE_ACTIVATION_REJECTED",
            None,
            message,
        ));
    }
    Err(AppError::service_unavailable(
        "LICENSE_ACTIVATION_REJECTED",
        format!("Aktivasi lisensi gagal ({status}): {message}"),
    ))
}

/// Check the token when a workspace is created.
///
/// Without a public key (legacy mode) only the token length is checked and
/// `Ok(None)` is returned: there are no claims to record.
pub fn verify_for_creation(
    config: &crate::config::AppConfig,
    token: &str,
    now: DateTime<Utc>,
) -> Result<Option<LicenseClaims>, AppError> {
    let Some(public_key) = config.license_public_key.as_deref() else {
        missing_key_policy(config.is_production())?;
        return Ok(None);
    };
    if !crate::license_console::is_console_token(token) {
        return Err(LicenseError::Malformed.app_error());
    }
    verify_console_for_creation(config, public_key, token, now).map(Some)
}

/// `v4.public` token from the Edutren console, mapped onto [`LicenseClaims`].
///
/// The console does not put the organisation in the token: `org_name` and `org_type`
/// stay empty here and are filled from the activation answer by [`apply_activation`].
/// `limits` is fixed at one workspace: one token is one foundation or institution
/// (K-67), and the console issues no limits.
fn verify_console_for_creation(
    config: &crate::config::AppConfig,
    public_key: &str,
    token: &str,
    now: DateTime<Utc>,
) -> Result<LicenseClaims, AppError> {
    // The token carries the console API URL as `iss`; it is compared only when
    // `EDUTREN_LICENSE_ISSUER` is set. The signature is what proves the origin.
    let issuer = config.license_issuer.as_deref();
    let claims = crate::license_console::verify_token(token, public_key, issuer, now)
        .map_err(LicenseError::app_error)?;
    Ok(LicenseClaims {
        v: TOKEN_VERSION,
        iss: claims.iss.clone(),
        sub: claims.sub.clone(),
        org_name: String::new(),
        org_type: String::new(),
        iat: claims
            .iat
            .as_deref()
            .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
            .map(|value| value.timestamp())
            .unwrap_or_else(|| now.timestamp()),
        exp: claims
            .expires_at()
            .map(|value| value.timestamp())
            .unwrap_or_default(),
        limits: LicenseLimits {
            workspaces: 1,
            institutions: 0,
        },
    })
}

/// Fill `org_name`/`org_type` of console claims from the activation answer and check
/// that the token belongs to the kind of workspace being created.
///
/// `expected` is `FOUNDATION` (create foundation) or `INSTITUTION` (standalone
/// institution). Without a console answer (activation not configured) the expected
/// type and the requested name are used, as before.
pub fn apply_activation(
    claims: &mut LicenseClaims,
    activation: &Activation,
    expected: &str,
    requested_name: &str,
) -> Result<(), AppError> {
    if let Some(entity) = activation
        .console
        .as_ref()
        .and_then(|report| report.entity.as_ref())
    {
        let org_type = entity.org_type().ok_or_else(|| {
            AppError::bad_request(
                "LICENSE_ORG_TYPE_INVALID",
                "Jenis organisasi pada token lisensi tidak dikenal.",
            )
        })?;
        if org_type != expected {
            return Err(AppError::bad_request(
                "LICENSE_ORG_TYPE_MISMATCH",
                if expected == "FOUNDATION" {
                    "Token ini terdaftar untuk lembaga, bukan yayasan. Pakai token yayasan dari dashboard Edutren."
                } else {
                    "Token ini terdaftar untuk yayasan, bukan lembaga mandiri. Pakai token lembaga dari dashboard Edutren."
                },
            ));
        }
        claims.org_type = org_type.to_string();
        claims.org_name = entity.name.clone();
        return Ok(());
    }
    if claims.org_type.is_empty() {
        claims.org_type = expected.to_string();
    }
    if claims.org_name.is_empty() {
        claims.org_name = requested_name.trim().to_string();
    }
    Ok(())
}

/// K-C: without `EDUTREN_LICENSE_PUBLIC_KEY` the token cannot be verified.
/// Dev/test still accepts tokens of ≥ 8 characters (legacy behavior); production rejects
/// workspace creation until the server operator sets the key.
pub fn missing_key_policy(is_production: bool) -> Result<(), AppError> {
    if is_production {
        return Err(AppError::service_unavailable(
            "LICENSE_KEY_NOT_CONFIGURED",
            "Server belum dikonfigurasi untuk memverifikasi token lisensi (EDUTREN_LICENSE_PUBLIC_KEY kosong). Hubungi pengelola server.",
        ));
    }
    Ok(())
}

/// Record the token used by a workspace; idempotent per token hash.
pub async fn record_token(
    tx: &mut PgConnection,
    token: &str,
    claims: Option<&LicenseClaims>,
    org_name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO core_license_status
            (id, token_hash, license_id, org_name, org_type, status, expires_at)
        VALUES ($1, $2, $3, $4, $5, 'PENDING', $6)
        ON CONFLICT (token_hash) DO UPDATE
            SET license_id = COALESCE(EXCLUDED.license_id, core_license_status.license_id),
                org_name = COALESCE(core_license_status.org_name, EXCLUDED.org_name),
                org_type = COALESCE(core_license_status.org_type, EXCLUDED.org_type),
                expires_at = COALESCE(EXCLUDED.expires_at, core_license_status.expires_at),
                updated_at = NOW()
        "#,
    )
    .bind(uuid::Uuid::now_v7())
    .bind(token_hash(token))
    .bind(claims.map(|claims| claims.sub.as_str()))
    .bind(org_name.trim())
    .bind(claims.map(|claims| claims.org_type.as_str()))
    .bind(claims.and_then(|claims| DateTime::<Utc>::from_timestamp(claims.exp, 0)))
    .execute(tx)
    .await?;
    Ok(())
}

/// Hex SHA-256 of the token; not the raw token.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
}

/// Unique tokens used by active workspaces (foundations + institutions).
pub async fn active_tokens(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT edutren_license_token FROM core_foundations
        WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL
          AND length(edutren_license_token) >= 8
        UNION
        SELECT edutren_license_token FROM core_institutions
        WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL
          AND length(edutren_license_token) >= 8
        "#,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(token,)| token).collect())
}

/// Daily job: report every active token to the Edutren console and refresh
/// `core_license_status` (see [`console_heartbeat`]).
pub async fn license_status_check(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    console_heartbeat(state, now).await
}

/// Heartbeat of every `v4.public` token to the Edutren console.
///
/// Body as activation (`token`, `installation_id`, `domain`, `app_version`) plus `stats`.
/// The answer is stored in `core_license_status` (status, `lock_after`, owner,
/// entitlements, update notice). A renewed `new_token` replaces the stored token after
/// its signature is checked. When the console says the token is not activated here
/// (`not_activated_or_different_installation`), activation is tried once.
/// Without the console key or activation URL nothing is sent (`Ok(0)`).
pub async fn console_heartbeat(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let Some(public_key) = state.config.license_public_key.as_deref() else {
        return Ok(0);
    };
    let Some(activate_url) = activation_url(&state.config) else {
        return Ok(0);
    };
    let Some(heartbeat_url) = crate::license_console::heartbeat_url(&activate_url) else {
        tracing::warn!(
            "URL aktivasi lisensi tidak berakhiran /activate; heartbeat console dilewati"
        );
        return Ok(0);
    };
    let tokens: Vec<String> = active_tokens(&state.pool)
        .await?
        .into_iter()
        .filter(|token| crate::license_console::is_console_token(token))
        .collect();
    if tokens.is_empty() {
        return Ok(0);
    }
    let installation_id = crate::license_console::installation_id(
        &state.pool,
        state.config.license_installation_id.as_deref(),
    )
    .await?;
    let stats = crate::license_console::user_stats(&state.pool).await?;
    let client = activation_client()?;

    let mut updated = 0usize;
    for token in tokens {
        let hash = token_hash(&token);
        let mut payload = activation_payload(
            &token,
            Some(&installation_id),
            state.config.public_app_url.as_deref(),
        )?;
        payload["stats"] = serde_json::json!(stats);

        let mut outcome = post_console(&client, &heartbeat_url, &payload).await;
        if let Err(ConsoleCallError::Rejected { code, .. }) = &outcome
            && code == "not_activated_or_different_installation"
        {
            outcome = post_console(&client, &activate_url, &payload).await;
        }
        match outcome {
            Ok(report) => {
                let mut tx = crate::db::begin_system_tx(&state.pool).await?;
                record_console_report(&mut tx, &token, &report, now).await?;
                if let Some(new_token) = report.new_token.as_deref()
                    && new_token != token
                {
                    replace_renewed_token(
                        &mut tx,
                        &state.config,
                        public_key,
                        &token,
                        new_token,
                        now,
                    )
                    .await?;
                }
                tx.commit().await?;
                updated += 1;
            }
            Err(error) => {
                // Last known status is kept; only the error trace is stored.
                sqlx::query(
                    r#"
                    UPDATE core_license_status
                    SET last_attempt_at = $2, last_error = $3, updated_at = NOW()
                    WHERE token_hash = $1
                    "#,
                )
                .bind(&hash)
                .bind(now)
                .bind(error.to_string().chars().take(300).collect::<String>())
                .execute(&state.pool)
                .await?;
                tracing::warn!(%hash, "heartbeat lisensi console gagal");
            }
        }
    }
    // A successful report may lift (or set) the installation lock.
    crate::license_lock::invalidate();
    if updated > 0
        && let Err(error) = crate::branding::sync(state).await
    {
        tracing::warn!(%error, "sinkronisasi merek dari laporan lisensi gagal");
    }
    Ok(updated)
}

/// Failure of one console call; never contains the token.
#[derive(Debug)]
enum ConsoleCallError {
    Network(String),
    BadResponse(reqwest::StatusCode),
    Rejected {
        status: reqwest::StatusCode,
        code: String,
    },
}

impl std::fmt::Display for ConsoleCallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(error) => write!(f, "jaringan: {error}"),
            Self::BadResponse(status) => write!(f, "respons tidak terbaca ({status})"),
            Self::Rejected { status, code } => write!(f, "{code} ({status})"),
        }
    }
}

async fn post_console(
    client: &reqwest::Client,
    url: &str,
    payload: &serde_json::Value,
) -> Result<crate::license_console::ConsoleReport, ConsoleCallError> {
    let response = client
        .post(url)
        .json(payload)
        .send()
        .await
        .map_err(|err| ConsoleCallError::Network(err.without_url().to_string()))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| ConsoleCallError::BadResponse(status))?;
    if !status.is_success() {
        let code = body
            .pointer("/error/code")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        return Err(ConsoleCallError::Rejected { status, code });
    }
    crate::license_console::parse_report(&body).ok_or(ConsoleCallError::BadResponse(status))
}

/// Store a console answer (activation or heartbeat) for `token`.
pub async fn record_console_report(
    tx: &mut PgConnection,
    token: &str,
    report: &crate::license_console::ConsoleReport,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    let entity = report
        .entity
        .as_ref()
        .and_then(|entity| serde_json::to_value(entity).ok());
    sqlx::query(
        r#"
        INSERT INTO core_license_status
            (id, token_hash, license_id, org_name, org_type, status, expires_at,
             checked_at, last_attempt_at, last_error, revoked_reason,
             environment, entity, entitlements, sso, update_info, warning,
             lock_after, heartbeat_interval_seconds, warn_after_hours, lock_after_hours)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, NULL, $9,
                $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        ON CONFLICT (token_hash) DO UPDATE
            SET license_id = COALESCE(EXCLUDED.license_id, core_license_status.license_id),
                org_name = COALESCE(EXCLUDED.org_name, core_license_status.org_name),
                org_type = COALESCE(EXCLUDED.org_type, core_license_status.org_type),
                status = EXCLUDED.status,
                expires_at = COALESCE(EXCLUDED.expires_at, core_license_status.expires_at),
                checked_at = EXCLUDED.checked_at,
                last_attempt_at = EXCLUDED.last_attempt_at,
                last_error = NULL,
                revoked_reason = EXCLUDED.revoked_reason,
                environment = EXCLUDED.environment,
                entity = COALESCE(EXCLUDED.entity, core_license_status.entity),
                entitlements = COALESCE(EXCLUDED.entitlements, core_license_status.entitlements),
                sso = COALESCE(EXCLUDED.sso, core_license_status.sso),
                update_info = EXCLUDED.update_info,
                warning = EXCLUDED.warning,
                lock_after = EXCLUDED.lock_after,
                heartbeat_interval_seconds = COALESCE(EXCLUDED.heartbeat_interval_seconds,
                                                      core_license_status.heartbeat_interval_seconds),
                warn_after_hours = COALESCE(EXCLUDED.warn_after_hours,
                                            core_license_status.warn_after_hours),
                lock_after_hours = COALESCE(EXCLUDED.lock_after_hours,
                                            core_license_status.lock_after_hours),
                updated_at = NOW()
        "#,
    )
    .bind(uuid::Uuid::now_v7())
    .bind(token_hash(token))
    .bind(report.token_id.as_deref())
    .bind(report.entity.as_ref().map(|entity| entity.name.as_str()))
    .bind(report.entity.as_ref().and_then(|entity| entity.org_type()))
    .bind(report.platform_status())
    .bind(report.valid_until)
    .bind(now)
    .bind((!report.is_active()).then(|| report.message.clone()).flatten())
    .bind(report.environment.as_deref())
    .bind(entity)
    .bind(report.entitlements.as_ref())
    .bind(report.sso.as_ref())
    .bind(report.update.as_ref())
    .bind(report.warning.as_ref())
    .bind(report.lock_after)
    .bind(report.heartbeat_interval_seconds)
    .bind(report.warn_after_hours)
    .bind(report.lock_after_hours)
    .execute(tx)
    .await?;
    Ok(())
}

/// Swap a renewed token in: workspaces and the status row now refer to `new_token`.
/// The renewed token must pass the same offline check as any console token.
async fn replace_renewed_token(
    tx: &mut PgConnection,
    config: &crate::config::AppConfig,
    public_key: &str,
    old_token: &str,
    new_token: &str,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    let issuer = config.license_issuer.as_deref();
    if crate::license_console::verify_token(new_token, public_key, issuer, now).is_err() {
        tracing::warn!(
            hash = %token_hash(old_token),
            "token perpanjangan dari console gagal verifikasi; token lama tetap dipakai"
        );
        return Ok(());
    }
    for table in ["core_foundations", "core_institutions"] {
        // Table names are constants, never user input.
        sqlx::query(&format!(
            "UPDATE {table} SET edutren_license_token = $2 WHERE edutren_license_token = $1"
        ))
        .bind(old_token)
        .bind(new_token)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        r#"
        UPDATE core_license_status SET token_hash = $2, updated_at = NOW()
        WHERE token_hash = $1
          AND NOT EXISTS (SELECT 1 FROM core_license_status WHERE token_hash = $2)
        "#,
    )
    .bind(token_hash(old_token))
    .bind(token_hash(new_token))
    .execute(&mut *tx)
    .await?;
    tracing::info!(hash = %token_hash(new_token), "token lisensi diperpanjang console dan disimpan");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kunci_kosong_hanya_ditolak_di_produksi() {
        assert!(missing_key_policy(false).is_ok());
        let err = missing_key_policy(true).expect_err("produksi menolak");
        assert!(format!("{err:?}").contains("LICENSE_KEY_NOT_CONFIGURED"));
    }

    #[test]
    fn hash_token_stabil() {
        assert_eq!(token_hash("v4.public.a"), token_hash(" v4.public.a\n"));
        assert_eq!(token_hash("v4.public.a").len(), 64);
    }

    #[test]
    fn respons_aktivasi_dipetakan() {
        let rejected = map_activation_response(
            reqwest::StatusCode::FORBIDDEN,
            &serde_json::json!({
                "error": { "code": "token_revoked", "message": "dicabut" }
            }),
        );
        assert!(rejected.is_err(), "kode console ditolak");

        let unreadable = map_activation_response(
            reqwest::StatusCode::OK,
            &serde_json::json!({ "data": { "status": "BOUND" } }),
        );
        assert!(
            matches!(unreadable, Err(AppError::ServiceUnavailable { code, .. }) if code == "LICENSE_ACTIVATION_BAD_RESPONSE"),
            "jawaban tanpa bentuk console tidak dianggap aktif"
        );

        let server_error =
            map_activation_response(reqwest::StatusCode::BAD_GATEWAY, &serde_json::json!({}));
        assert!(
            matches!(server_error, Err(AppError::ServiceUnavailable { code, .. }) if code == "LICENSE_ACTIVATION_REJECTED")
        );
    }
}

#[cfg(test)]
mod activation_contract_tests {
    use super::activation_payload;

    #[test]
    fn body_mengikuti_kontrak_console() {
        let body = activation_payload(
            "tok",
            Some(" inst-dev-laptop01 "),
            Some("https://Sekolah.Contoh.id/"),
        )
        .unwrap();
        assert_eq!(body["token"], "tok");
        assert_eq!(body["installation_id"], "inst-dev-laptop01");
        assert_eq!(body["domain"], "sekolah.contoh.id");
        assert_eq!(body["app_version"], env!("CARGO_PKG_VERSION"));
        assert!(body.get("server_ip").is_none(), "kolom lama tidak dikirim");
    }

    #[test]
    fn installation_id_kosong_ditolak() {
        for raw in [None, Some(""), Some("   ")] {
            let err = activation_payload("tok", raw, None).unwrap_err();
            assert!(err.to_string().contains("EDUTREN_INSTALLATION_ID"), "{err}");
        }
    }

    #[test]
    fn domain_kosong_dikirim_sebagai_null() {
        let body = activation_payload("tok", Some("x"), None).unwrap();
        assert!(body["domain"].is_null());
    }
}

/// License state of one workspace token as shown to admins (`GET /api/v1/license-status`).
///
/// Holds no token, entitlement detail, or partner data: only what an admin needs to act.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct LicenseStatusItem {
    pub org_name: Option<String>,
    /// `FOUNDATION` or `INSTITUTION`.
    pub org_type: Option<String>,
    /// `PENDING`, `VALID`, `EXPIRED`, `REVOKED`, or `UNVERIFIED`.
    pub status: String,
    /// Development license (`environment` = `development`).
    pub development: bool,
    /// Last successful report.
    pub checked_at: Option<DateTime<Utc>>,
    /// The console's lock deadline (`lock_after`).
    pub lock_after: Option<DateTime<Utc>>,
    /// Revoked, expired, or past `lock_after` without a successful report.
    pub locked: bool,
    /// No successful report for longer than `warn_after_hours`.
    pub report_overdue: bool,
    /// The last report attempt failed (network or console error).
    pub last_report_failed: bool,
    pub latest_version: Option<String>,
    pub update_outdated: bool,
    /// The newer release is marked as a security update.
    pub update_required: bool,
    /// Console warning code, e.g. `managed_quota_exceeded`.
    pub warning_code: Option<String>,
    pub warning_total: Option<i64>,
    pub warning_quota: Option<i64>,
    /// Active paid add-on module codes reported in `entitlements.addon_modules`.
    pub addon_modules: Vec<String>,
    /// Number of active third-party partner permissions reported in `entitlements.partner_permissions`.
    pub partner_permission_count: usize,
}

/// Verified partner permission match returned when checking a vendor `etm_...` API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartnerPermissionMatch {
    pub permission_id: Option<String>,
    pub app: String,
    pub scopes: Vec<String>,
    /// Code of the one institution the permission is for; `None` covers the license holder.
    pub institution_code: Option<String>,
}

/// Extracts active add-on module codes from `entitlements.addon_modules`.
pub fn extract_addon_modules(
    entitlements: Option<&serde_json::Value>,
    now: DateTime<Utc>,
) -> Vec<String> {
    let Some(items) = entitlements
        .and_then(|v| v.get("addon_modules"))
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    let mut codes = Vec::new();
    for item in items {
        let Some(code) = item
            .get("code")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let active = match item.get("valid_until").and_then(serde_json::Value::as_str) {
            Some(raw) => DateTime::parse_from_rfc3339(raw)
                .map(|dt| dt.with_timezone(&Utc) > now)
                .unwrap_or(false),
            None => true,
        };
        if active && !codes.iter().any(|existing| existing == code) {
            codes.push(code.to_string());
        }
    }
    codes
}

/// Checks whether a specific paid add-on module is active in `entitlements`. The code may be
/// written as the site writes it (`quality-assurance`), as the app does (`quality_assurance`),
/// or as older licenses do (`qa`).
pub fn has_addon_module(
    entitlements: Option<&serde_json::Value>,
    module_code: &str,
    now: DateTime<Utc>,
) -> bool {
    let target = module_code.trim();
    let module = edutren_shared::ModuleCode::from_catalog_key(target);
    extract_addon_modules(entitlements, now).iter().any(|code| {
        code.eq_ignore_ascii_case(target)
            || (module.is_some() && edutren_shared::ModuleCode::from_catalog_key(code) == module)
    })
}

/// Codes from `modules` that the dashboard sells separately and this license did not buy. A
/// license report without `paid_modules` (an older dashboard, a development license) sells none.
pub fn unpaid_modules(
    entitlements: Option<&serde_json::Value>,
    modules: &[String],
    now: DateTime<Utc>,
) -> Vec<String> {
    let sold: Vec<&str> = entitlements
        .and_then(|value| value.get("paid_modules"))
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let same = |code: &str, module: &str| {
        let known = edutren_shared::ModuleCode::from_catalog_key(module);
        code.eq_ignore_ascii_case(module)
            || (known.is_some() && edutren_shared::ModuleCode::from_catalog_key(code) == known)
    };
    modules
        .iter()
        .filter(|module| sold.iter().any(|code| same(code, module)))
        .filter(|module| !has_addon_module(entitlements, module, now))
        .cloned()
        .collect()
}

/// Entitlements of the license that covers a workspace: its own, or its foundation's.
async fn workspace_entitlements(
    state: &AppState,
    scope_type: crate::registry::ScopeType,
    scope_id: uuid::Uuid,
) -> Result<Option<serde_json::Value>, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let token: Option<String> = sqlx::query_scalar(
        "SELECT edutren_license_token FROM core_foundations WHERE $1 = 'FOUNDATION' AND id = $2
         UNION ALL
         SELECT COALESCE(NULLIF(trim(i.edutren_license_token), ''), f.edutren_license_token)
         FROM core_institutions i LEFT JOIN core_foundations f ON f.id = i.foundation_id
         WHERE $1 = 'INSTITUTION' AND i.id = $2",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let entitlements = match token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(token) => {
            sqlx::query_scalar("SELECT entitlements FROM core_license_status WHERE token_hash = $1")
                .bind(token_hash(token))
                .fetch_optional(&mut *tx)
                .await?
                .flatten()
        }
        None => None,
    };
    tx.commit().await?;
    Ok(entitlements)
}

/// Refuse to switch on a separately sold module that was not bought. Modules that are already
/// on are left alone. A purchase of a minute ago is not in the stored report yet, so the
/// dashboard is asked once more before refusing.
pub async fn ensure_purchased(
    state: &AppState,
    scope_type: crate::registry::ScopeType,
    scope_id: uuid::Uuid,
    targets: &[&str],
    foundation: Option<(crate::registry::ScopeType, uuid::Uuid)>,
) -> Result<(), AppError> {
    let plan = state
        .modules
        .plan_install(scope_type, scope_id, targets, foundation)
        .await?;
    let active = state.modules.enabled_ids(scope_type, scope_id).await?;
    let added: Vec<String> = plan
        .steps
        .into_iter()
        .filter(|step| !active.contains(step))
        .collect();
    let mut unpaid = Vec::new();
    for asked_again in [false, true] {
        let entitlements = workspace_entitlements(state, scope_type, scope_id).await?;
        unpaid = unpaid_modules(entitlements.as_ref(), &added, Utc::now());
        if unpaid.is_empty() {
            return Ok(());
        }
        if !asked_again {
            console_heartbeat(state, Utc::now()).await?;
        }
    }
    let names = state.modules.catalog().await?;
    let names: Vec<String> = unpaid
        .iter()
        .map(|code| {
            names
                .iter()
                .find(|manifest| &manifest.id == code)
                .map_or_else(|| code.clone(), |manifest| manifest.name.id.clone())
        })
        .collect();
    Err(AppError::payment_required(
        "MODULE_NOT_PURCHASED",
        None,
        format!(
            "Modul {} dijual terpisah. Pesan di dashboard Edutren, menu Modul tambahan, lalu pasang lagi setelah lunas.",
            names.join(", ")
        ),
    ))
}

fn constant_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Verifies a partner vendor API key (`etm_...`) against SHA-256 hashes stored in
/// `entitlements.partner_permissions`, returning the granted scopes on match.
pub fn verify_partner_key(
    entitlements: Option<&serde_json::Value>,
    raw_key: &str,
) -> Option<PartnerPermissionMatch> {
    let trimmed = raw_key.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key_sha = token_hash(trimmed);
    let items = entitlements
        .and_then(|v| v.get("partner_permissions"))
        .and_then(serde_json::Value::as_array)?;
    for item in items {
        let Some(expected_hash) = item
            .get("key_sha256")
            .and_then(serde_json::Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase())
        else {
            continue;
        };
        if constant_eq_bytes(key_sha.as_bytes(), expected_hash.as_bytes()) {
            let scopes = item
                .get("scope")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            return Some(PartnerPermissionMatch {
                permission_id: item
                    .get("permission_id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                app: item
                    .get("app")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                scopes,
                institution_code: item
                    .get("institution_code")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
            });
        }
    }
    None
}

/// Whether a stored license state locks the installation at `now`.
///
/// Follows the console contract: a status other than active, or no successful report
/// before `lock_after`, locks the installation until a report succeeds again.
pub fn is_locked(status: &str, lock_after: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    // `PENDING` with a `lock_after` is a console answer such as `not_yet_valid`:
    // any non-active status locks, not only revoked/expired.
    matches!(status, "REVOKED" | "EXPIRED")
        || (status == "PENDING" && lock_after.is_some())
        || lock_after.is_some_and(|deadline| now > deadline)
}

/// Whether the last successful report is older than `warn_after_hours`.
pub fn is_report_overdue(
    checked_at: Option<DateTime<Utc>>,
    warn_after_hours: Option<i64>,
    now: DateTime<Utc>,
) -> bool {
    match (checked_at, warn_after_hours) {
        (Some(at), Some(hours)) if hours > 0 => now - at > chrono::Duration::hours(hours),
        _ => false,
    }
}

/// License state of every token used by an active workspace on this installation.
pub async fn status_items(
    pool: &PgPool,
    now: DateTime<Utc>,
) -> Result<Vec<LicenseStatusItem>, AppError> {
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<String>,
        Option<i64>,
        Option<serde_json::Value>,
        Option<serde_json::Value>,
        Option<serde_json::Value>,
    );
    let tokens = active_tokens(pool).await?;
    let hashes: Vec<String> = tokens.iter().map(|token| token_hash(token)).collect();
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let rows: Vec<Row> = sqlx::query_as(
        r#"
        SELECT h.token_hash, s.org_name, s.org_type, s.status, s.environment,
               s.checked_at, s.last_attempt_at, s.lock_after, s.last_error,
               s.warn_after_hours, s.update_info, s.warning, s.entitlements
        FROM unnest($1::text[]) AS h(token_hash)
        LEFT JOIN core_license_status s ON s.token_hash = h.token_hash
        ORDER BY s.org_name NULLS LAST
        "#,
    )
    .bind(&hashes)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                _hash,
                org_name,
                org_type,
                status,
                environment,
                checked_at,
                last_attempt_at,
                lock_after,
                last_error,
                warn_after_hours,
                update,
                warning,
                entitlements,
            )| {
                let status = status.unwrap_or_else(|| "PENDING".to_string());
                let flag = |value: &Option<serde_json::Value>, key: &str| {
                    value
                        .as_ref()
                        .and_then(|value| value.get(key))
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false)
                };
                let addon_modules = extract_addon_modules(entitlements.as_ref(), now);
                let partner_permission_count = entitlements
                    .as_ref()
                    .and_then(|value| value.get("partner_permissions"))
                    .and_then(serde_json::Value::as_array)
                    .map(|arr| arr.len())
                    .unwrap_or(0);
                LicenseStatusItem {
                    org_name,
                    org_type,
                    locked: is_locked(&status, lock_after, now),
                    status,
                    development: environment.as_deref() == Some("development"),
                    report_overdue: is_report_overdue(checked_at, warn_after_hours, now),
                    last_report_failed: last_error.is_some()
                        && last_attempt_at.is_some()
                        && last_attempt_at > checked_at,
                    checked_at,
                    lock_after,
                    latest_version: update
                        .as_ref()
                        .and_then(|value| value.get("latest_version"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    update_outdated: flag(&update, "outdated"),
                    update_required: flag(&update, "required"),
                    warning_code: warning
                        .as_ref()
                        .and_then(|value| value.get("code"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    warning_total: warning
                        .as_ref()
                        .and_then(|value| value.pointer("/params/total"))
                        .and_then(serde_json::Value::as_i64),
                    warning_quota: warning
                        .as_ref()
                        .and_then(|value| value.pointer("/params/quota"))
                        .and_then(serde_json::Value::as_i64),
                    addon_modules,
                    partner_permission_count,
                }
            },
        )
        .collect())
}

#[cfg(test)]
mod status_tests {
    use super::{is_locked, is_report_overdue};
    use chrono::{Duration, TimeZone, Utc};

    #[test]
    fn kunci_mengikuti_status_dan_lock_after() {
        let now = Utc.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap();
        assert!(!is_locked("VALID", None, now));
        assert!(!is_locked("VALID", Some(now + Duration::hours(1)), now));
        assert!(is_locked("VALID", Some(now - Duration::seconds(1)), now));
        assert!(is_locked("REVOKED", None, now));
        assert!(is_locked("EXPIRED", None, now));
        assert!(!is_locked("PENDING", None, now));
        assert!(is_locked("PENDING", Some(now + Duration::hours(1)), now));
        assert!(!is_locked(
            "UNVERIFIED",
            Some(now + Duration::hours(1)),
            now
        ));
    }

    #[test]
    fn laporan_terlambat_setelah_warn_after_hours() {
        let now = Utc.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap();
        assert!(!is_report_overdue(
            Some(now - Duration::hours(71)),
            Some(72),
            now
        ));
        assert!(is_report_overdue(
            Some(now - Duration::hours(73)),
            Some(72),
            now
        ));
        assert!(!is_report_overdue(None, Some(72), now));
        assert!(!is_report_overdue(
            Some(now - Duration::days(30)),
            None,
            now
        ));
    }

    #[test]
    fn membaca_modul_tambahan_dan_kunci_mitra() {
        let now = Utc.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap();
        let raw_key = "etm_secret_test_key_123";
        let key_hash = super::token_hash(raw_key);
        let ent = serde_json::json!({
            "addon_modules": [
                { "code": "cbt", "valid_until": "2027-01-01T00:00:00Z" },
                { "code": "e-vote", "valid_until": "2026-01-01T00:00:00Z" }
            ],
            "partner_permissions": [
                { "permission_id": "p1", "app": "Kantin", "scope": ["student_data"], "key_sha256": key_hash }
            ]
        });
        assert!(super::has_addon_module(Some(&ent), "cbt", now));
        assert!(!super::has_addon_module(Some(&ent), "e-vote", now));
        // The site renamed some module keys; a license may carry either spelling.
        let renamed = serde_json::json!({
            "addon_modules": [
                { "code": "qa", "valid_until": "2027-01-01T00:00:00Z" },
                { "code": "question-bank", "valid_until": "2027-01-01T00:00:00Z" }
            ]
        });
        assert!(super::has_addon_module(
            Some(&renamed),
            "quality_assurance",
            now
        ));
        assert!(super::has_addon_module(
            Some(&renamed),
            "question_bank",
            now
        ));
        assert!(!super::has_addon_module(
            Some(&renamed),
            "pddikti_connector",
            now
        ));
        let matched = super::verify_partner_key(Some(&ent), raw_key).expect("key matches");
        assert_eq!(matched.app, "Kantin");
        assert_eq!(matched.scopes, vec!["student_data"]);
        assert!(super::verify_partner_key(Some(&ent), "etm_wrong").is_none());
    }
}

#[cfg(test)]
mod paid_module_tests {
    use super::unpaid_modules;

    #[test]
    fn only_modules_that_are_sold_and_not_bought_are_refused() {
        let now = chrono::Utc::now();
        let asked: Vec<String> = ["evote", "students", "cbt"].map(String::from).to_vec();
        let license = serde_json::json!({
            "paid_modules": ["e-vote", "cbt"],
            "addon_modules": [{ "code": "cbt", "valid_until": null }],
        });
        assert_eq!(
            unpaid_modules(Some(&license), &asked, now),
            vec!["evote".to_string()]
        );
        // An older dashboard does not say what is sold: nothing is blocked.
        let older = serde_json::json!({ "addon_modules": [] });
        assert!(unpaid_modules(Some(&older), &asked, now).is_empty());
        assert!(unpaid_modules(None, &asked, now).is_empty());
    }
}

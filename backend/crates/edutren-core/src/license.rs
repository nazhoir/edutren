//! Verification of license tokens issued by `edutren-console`.
//!
//! Two layers, per the `edutren-console/docs/LICENSE-TOKEN.md` contract:
//!
//! 1. **Offline** — the Ed25519 signature over `EDT1.<payload>` is checked with
//!    `EDUTREN_LICENSE_PUBLIC_KEY`; no network I/O. This keeps the
//!    platform able to start without the console running.
//! 2. **Online** — a daily job asks for the status (VALID/EXPIRED/REVOKED) from
//!    `EDUTREN_LICENSE_VERIFY_URL`; the result is stored in `core_license_status`.
//!
//! When `EDUTREN_LICENSE_PUBLIC_KEY` is empty, the legacy mode is kept: the token
//! is only checked for length (>= 8) so old installations and tests do not break.
//! This lenient mode is logged as a warning at start.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::OnceLock;

use crate::state::AppState;

pub const TOKEN_PREFIX: &str = "EDT1";
pub const TOKEN_VERSION: u8 = 1;
pub const DEFAULT_ISSUER: &str = "edutren-console";
/// Clock tolerance between the console and the platform (seconds).
const CLOCK_SKEW_SECS: i64 = 120;
/// Batas panjang token; token sah ±300–500 karakter.
const MAX_TOKEN_LEN: usize = 4096;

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

/// Full offline verification: shape, signature, version, issuer, expiry.
///
/// `public_key` accepts unpadded base64url or 32-byte hex.
pub fn verify_offline(
    token: &str,
    public_key: &str,
    issuer: &str,
    now: DateTime<Utc>,
) -> Result<LicenseClaims, LicenseError> {
    let token = token.trim();
    if token.is_empty() || token.len() > MAX_TOKEN_LEN {
        return Err(LicenseError::Malformed);
    }
    let mut parts = token.split('.');
    let (Some(prefix), Some(payload_b64), Some(signature_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LicenseError::Malformed);
    };
    if prefix != TOKEN_PREFIX || payload_b64.is_empty() || signature_b64.is_empty() {
        return Err(LicenseError::Malformed);
    }

    let key = decode_public_key(public_key)?;
    let signature = decode_base64(signature_b64).ok_or(LicenseError::Malformed)?;
    let signing_input = &token[..TOKEN_PREFIX.len() + 1 + payload_b64.len()];
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(signing_input.as_bytes(), &signature)
        .map_err(|_| LicenseError::InvalidSignature)?;

    let payload = decode_base64(payload_b64).ok_or(LicenseError::Malformed)?;
    let claims: LicenseClaims =
        serde_json::from_slice(&payload).map_err(|_| LicenseError::Malformed)?;

    if claims.v != TOKEN_VERSION {
        return Err(LicenseError::UnsupportedVersion);
    }
    if claims.iss != issuer {
        return Err(LicenseError::WrongIssuer);
    }
    if !matches!(claims.org_type.as_str(), "FOUNDATION" | "INSTITUTION")
        || claims.sub.trim().is_empty()
        || claims.org_name.trim().is_empty()
        || claims.limits.workspaces < 0
        || claims.limits.institutions < 0
    {
        return Err(LicenseError::Malformed);
    }
    if claims.exp + CLOCK_SKEW_SECS < now.timestamp() {
        return Err(LicenseError::Expired);
    }
    Ok(claims)
}

/// Whether the installation enforces cryptographic verification (`EDUTREN_LICENSE_PUBLIC_KEY`).
pub fn enforced(config: &crate::config::AppConfig) -> bool {
    config.license_public_key.is_some()
}

/// Result of license activation at the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    /// `BOUND` (first time) or `ALREADY_BOUND` (same IP).
    pub status: String,
    pub bound_ip: Option<String>,
    /// Full answer of the Edutren console (`api.edutren.com`) for `v4.public` tokens:
    /// token owner, entitlements, and reporting policy. `None` for `EDT1` tokens.
    pub console: Option<crate::license_console::ConsoleReport>,
}

/// Activation URL: `EDUTREN_LICENSE_ACTIVATE_URL`, or derived from the verify URL.
pub fn activation_url(config: &crate::config::AppConfig) -> Option<String> {
    if let Some(url) = config.license_activate_url.as_deref() {
        let url = url.trim();
        if !url.is_empty() {
            return Some(url.to_string());
        }
    }
    config
        .license_verify_url
        .as_deref()
        .and_then(derive_activate_url)
}

/// `https://console/…/licenses/verify` → `https://console/…/licenses/activate`.
fn derive_activate_url(verify_url: &str) -> Option<String> {
    let verify_url = verify_url.trim().trim_end_matches('/');
    verify_url
        .strip_suffix("/verify")
        .map(|base| format!("{base}/activate"))
}

/// Server IP sent on activation/status checks.
///
/// Order: `EDUTREN_LICENSE_SERVER_IP` (explicit, for servers behind NAT),
/// then the main interface's outbound address. When both fail, the console uses the IP
/// it sees on its side at the first activation.
pub fn server_ip(config: &crate::config::AppConfig) -> Option<IpAddr> {
    if let Some(raw) = config.license_server_ip.as_deref() {
        if let Some(ip) = parse_declared_ip(raw) {
            return Some(ip);
        }
        tracing::warn!(
            "EDUTREN_LICENSE_SERVER_IP bukan alamat IP yang sah; memakai deteksi otomatis"
        );
    }
    static DETECTED: OnceLock<Option<IpAddr>> = OnceLock::new();
    *DETECTED.get_or_init(detect_outbound_ip)
}

fn parse_declared_ip(raw: &str) -> Option<IpAddr> {
    raw.trim().parse::<IpAddr>().ok()
}

/// Outbound address without sending packets: a UDP `connect` only picks a route.
fn detect_outbound_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(1, 1, 1, 1), 80)).ok()?;
    match socket.local_addr().ok()?.ip() {
        ip if ip.is_unspecified() || ip.is_loopback() => None,
        ip => Some(ip),
    }
}

/// Host name for the admin trail; not a security basis.
pub fn hostname() -> Option<String> {
    std::env::var("HOSTNAME")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::fs::read_to_string("/proc/sys/kernel/hostname")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        })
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

/// Bind the token to this server's IP before the workspace is created.
///
/// Without a public key or an activation URL, the check is skipped (offline
/// mode). When the console cannot be reached, workspace creation is rejected
/// with 503 so the token cannot be used without an IP binding.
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
            bound_ip: None,
            console: None,
        });
    }
    let Some(url) = activation_url(config) else {
        tracing::warn!(
            "EDUTREN_LICENSE_VERIFY_URL/ACTIVATE_URL kosong; ikatan token ke IP server tidak ditegakkan"
        );
        return Ok(Activation {
            status: "SKIPPED".to_string(),
            bound_ip: None,
            console: None,
        });
    };

    let mut payload = activation_payload(token, installation_id, config.public_app_url.as_deref())?;
    if crate::license_console::is_console_token(token) {
        // `stats` is optional for the console; it is added by the heartbeat job too.
        payload["stats"] = serde_json::json!({});
    }
    let response = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .map_err(|err| {
            AppError::service_unavailable(
                "LICENSE_ACTIVATION_UNAVAILABLE",
                format!(
                    "Edutren tidak dapat dihubungi untuk mengikat token lisensi ke IP server ({}). Coba lagi.",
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
            bound_ip: None,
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
        let data = body.get("data").ok_or_else(|| {
            AppError::service_unavailable(
                "LICENSE_ACTIVATION_BAD_RESPONSE",
                "Respons aktivasi lisensi dari Edutren tanpa data.",
            )
        })?;
        return Ok(Activation {
            status: data
                .get("status")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("BOUND")
                .to_string(),
            bound_ip: data
                .get("bound_ip")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            console: None,
        });
    }

    let code = body
        .pointer("/error/code")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("LICENSE_ACTIVATION_REJECTED");
    let message = body
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Aktivasi lisensi ditolak oleh Edutren.");

    if status == reqwest::StatusCode::CONFLICT {
        return Err(AppError::forbidden(
            "LICENSE_IP_MISMATCH",
            None,
            "Token lisensi sudah diaktifkan di server lain. Satu token hanya boleh dipakai pada satu IP server. Hubungi Edutren bila server dipindahkan.",
        ));
    }
    if status.is_client_error() {
        return Err(AppError::forbidden(
            static_license_code(code),
            None,
            message,
        ));
    }
    Err(AppError::service_unavailable(
        "LICENSE_ACTIVATION_REJECTED",
        format!("Aktivasi lisensi gagal ({status}): {message}"),
    ))
}

/// Known console error codes; `AppError` needs a `&'static str`.
fn static_license_code(code: &str) -> &'static str {
    match code {
        "LICENSE_REVOKED" => "LICENSE_REVOKED",
        "LICENSE_EXPIRED" => "LICENSE_EXPIRED",
        "LICENSE_NOT_REGISTERED" => "LICENSE_NOT_REGISTERED",
        "LICENSE_TOKEN_MALFORMED" => "LICENSE_TOKEN_MALFORMED",
        "LICENSE_SIGNATURE_INVALID" => "LICENSE_SIGNATURE_INVALID",
        "LICENSE_VERSION_UNSUPPORTED" => "LICENSE_VERSION_UNSUPPORTED",
        "LICENSE_ISSUER_MISMATCH" => "LICENSE_ISSUER_MISMATCH",
        "LICENSE_IP_INVALID" => "LICENSE_IP_INVALID",
        "LICENSE_IP_MISMATCH" => "LICENSE_IP_MISMATCH",
        _ => "LICENSE_ACTIVATION_REJECTED",
    }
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
    if crate::license_console::is_console_token(token) {
        return verify_console_for_creation(config, public_key, token, now).map(Some);
    }
    let claims = verify_offline(token, public_key, config.license_issuer.as_str(), now)
        .map_err(LicenseError::app_error)?;
    if claims.org_type != "FOUNDATION" && claims.org_type != "INSTITUTION" {
        return Err(AppError::bad_request(
            "LICENSE_ORG_TYPE_INVALID",
            "Jenis organisasi pada token lisensi tidak dikenal.",
        ));
    }
    Ok(Some(claims))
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
    // `EDUTREN_LICENSE_ISSUER` still defaults to the old `edutren-console` name; the
    // console token carries its API URL as `iss`, so only a custom value is compared.
    let issuer = Some(config.license_issuer.as_str()).filter(|issuer| *issuer != DEFAULT_ISSUER);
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

/// Effective status: `UNVERIFIED` when the last successful check is older than the grace period.
pub fn effective_status(
    status: &str,
    checked_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    grace_days: i64,
) -> &'static str {
    if status == "REVOKED" || status == "EXPIRED" {
        return if status == "REVOKED" {
            "REVOKED"
        } else {
            "EXPIRED"
        };
    }
    match checked_at {
        Some(at) if now - at <= chrono::Duration::days(grace_days.max(0)) => "VALID",
        _ => "UNVERIFIED",
    }
}

/// Respons `POST /api/v1/licenses/verify` di console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteStatus {
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_reason: Option<String>,
}

/// Ask the console for the license status. Errors are returned as short text
/// (without the token) so they are safe to store in `last_error`.
pub async fn fetch_remote_status(
    client: &reqwest::Client,
    verify_url: &str,
    token: &str,
    server_ip: Option<IpAddr>,
) -> Result<RemoteStatus, String> {
    let mut payload = serde_json::json!({ "token": token });
    if let Some(ip) = server_ip {
        payload["server_ip"] = serde_json::json!(ip.to_string());
    }
    let response = client
        .post(verify_url)
        .json(&payload)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| format!("jaringan: {}", err.without_url()))?;

    let status_code = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| format!("respons bukan JSON ({status_code})"))?;

    if !status_code.is_success() {
        let code = body
            .pointer("/error/code")
            .and_then(|value| value.as_str())
            .unwrap_or("LICENSE_VERIFY_FAILED");
        return Err(format!("{code} ({status_code})"));
    }

    let data = body
        .get("data")
        .ok_or_else(|| "respons tanpa data".to_string())?;
    let status = data
        .get("status")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "respons tanpa status".to_string())?;
    let status = status.to_uppercase();
    if !matches!(status.as_str(), "VALID" | "EXPIRED" | "REVOKED") {
        return Err(format!("status tidak dikenal: {status}"));
    }
    // The console sends `expires_at` as UNIX seconds; RFC 3339 is accepted too.
    let expires_at = data.get("expires_at").and_then(|value| {
        if let Some(seconds) = value.as_i64() {
            DateTime::<Utc>::from_timestamp(seconds, 0)
        } else {
            value
                .as_str()
                .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
                .map(|dt| dt.with_timezone(&Utc))
        }
    });
    let revoked_reason = data
        .get("revoked_reason")
        .and_then(|value| value.as_str())
        .map(str::to_string);

    Ok(RemoteStatus {
        status,
        expires_at,
        revoked_reason,
    })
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

/// Daily job: refresh `core_license_status` from the console.
///
/// Without `EDUTREN_LICENSE_VERIFY_URL` the job does nothing (`Ok(0)`) —
/// installations without a network keep running with offline verification.
pub async fn license_status_check(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    // `v4.public` tokens report to the Edutren console (`/v1/licenses/heartbeat`);
    // only `EDT1` tokens use the older verify URL below.
    let console_updated = console_heartbeat(state, now).await?;
    let Some(verify_url) = state.config.license_verify_url.as_deref() else {
        return Ok(console_updated);
    };
    let tokens: Vec<String> = active_tokens(&state.pool)
        .await?
        .into_iter()
        .filter(|token| !crate::license_console::is_console_token(token))
        .collect();
    if tokens.is_empty() {
        return Ok(console_updated);
    }

    let client = reqwest::Client::builder()
        .user_agent("edutren-platform/license-check")
        .build()
        .map_err(|err| AppError::bad_request("LICENSE_CLIENT_FAILED", err.to_string()))?;
    let server_ip = server_ip(&state.config);

    let mut updated = 0usize;
    for token in tokens {
        let hash = token_hash(&token);
        match fetch_remote_status(&client, verify_url, &token, server_ip).await {
            Ok(remote) => {
                let new_status = if remote.status == "VALID" {
                    "VALID"
                } else if remote.status == "EXPIRED" {
                    "EXPIRED"
                } else {
                    "REVOKED"
                };
                sqlx::query(
                    r#"
                    INSERT INTO core_license_status
                        (id, token_hash, status, expires_at, checked_at, last_attempt_at,
                         last_error, revoked_reason)
                    VALUES ($1, $2, $3, $4, $5, $5, NULL, $6)
                    ON CONFLICT (token_hash) DO UPDATE
                        SET status = EXCLUDED.status,
                            expires_at = COALESCE(EXCLUDED.expires_at,
                                                  core_license_status.expires_at),
                            checked_at = EXCLUDED.checked_at,
                            last_attempt_at = EXCLUDED.last_attempt_at,
                            last_error = NULL,
                            revoked_reason = EXCLUDED.revoked_reason,
                            updated_at = NOW()
                    "#,
                )
                .bind(uuid::Uuid::now_v7())
                .bind(&hash)
                .bind(new_status)
                .bind(remote.expires_at)
                .bind(now)
                .bind(remote.revoked_reason)
                .execute(&state.pool)
                .await?;
                updated += 1;
            }
            Err(error) => {
                // The last status is kept; only the error trail is recorded.
                sqlx::query(
                    r#"
                    UPDATE core_license_status
                    SET last_attempt_at = $2, last_error = $3, updated_at = NOW()
                    WHERE token_hash = $1
                    "#,
                )
                .bind(&hash)
                .bind(now)
                .bind(error.chars().take(300).collect::<String>())
                .execute(&state.pool)
                .await?;
                tracing::warn!(%hash, "cek status lisensi gagal");
            }
        }
    }
    Ok(updated + console_updated)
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
    let issuer = Some(config.license_issuer.as_str()).filter(|issuer| *issuer != DEFAULT_ISSUER);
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

fn decode_public_key(raw: &str) -> Result<Vec<u8>, LicenseError> {
    let raw = raw.trim();
    // 64-character hex is also valid base64url, so the decoded length
    // decides: only 32 bytes are accepted.
    decode_base64(raw)
        .filter(|bytes| bytes.len() == 32)
        .or_else(|| decode_hex(raw).filter(|bytes| bytes.len() == 32))
        .ok_or(LicenseError::InvalidPublicKey)
}

fn decode_base64(value: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(value)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(value))
        .ok()
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    let value = value.trim();
    if !value.len().is_multiple_of(2) || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use chrono::TimeZone;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    struct TestSigner {
        pair: Ed25519KeyPair,
        public_base64: String,
    }

    #[test]
    fn kunci_kosong_hanya_ditolak_di_produksi() {
        assert!(missing_key_policy(false).is_ok());
        let err = missing_key_policy(true).expect_err("produksi menolak");
        assert!(format!("{err:?}").contains("LICENSE_KEY_NOT_CONFIGURED"));
    }

    fn signer() -> TestSigner {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci uji");
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("pkcs8 valid");
        let public_base64 = URL_SAFE_NO_PAD.encode(pair.public_key().as_ref());
        TestSigner {
            pair,
            public_base64,
        }
    }

    fn token_with(signer: &TestSigner, claims: serde_json::Value) -> String {
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
        let signing_input = format!("{TOKEN_PREFIX}.{payload}");
        let signature = signer.pair.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.as_ref())
        )
    }

    fn claims(exp: i64) -> serde_json::Value {
        serde_json::json!({
            "v": 1,
            "iss": DEFAULT_ISSUER,
            "sub": "01930c9e-5a4f-7f0e-9d33-1a2b3c4d5e6f",
            "org_name": "Yayasan Al-Hikmah",
            "org_type": "FOUNDATION",
            "iat": 1797420000,
            "exp": exp,
            "limits": { "workspaces": 1, "institutions": 25 }
        })
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 0, 0, 0).unwrap()
    }

    #[test]
    fn token_sah_lulus_dan_klaim_terbaca() {
        let signer = signer();
        let token = token_with(&signer, claims(now().timestamp() + 3600));
        let parsed = verify_offline(&token, &signer.public_base64, DEFAULT_ISSUER, now())
            .expect("token sah");
        assert_eq!(parsed.org_name, "Yayasan Al-Hikmah");
        assert_eq!(parsed.limits.institutions, 25);
    }

    #[test]
    fn kunci_hex_juga_diterima() {
        let signer = signer();
        let token = token_with(&signer, claims(now().timestamp() + 3600));
        let hex_key = hex::encode(signer.pair.public_key().as_ref());
        assert!(
            verify_offline(&token, &hex_key, DEFAULT_ISSUER, now()).is_ok(),
            "kunci hex 32 byte harus diterima"
        );
    }

    #[test]
    fn payload_diubah_ditolak() {
        let signer = signer();
        let token = token_with(&signer, claims(now().timestamp() + 3600));
        let mut parts: Vec<&str> = token.split('.').collect();
        let forged = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims(9999999999)).unwrap());
        parts[1] = &forged;
        assert_eq!(
            verify_offline(
                &parts.join("."),
                &signer.public_base64,
                DEFAULT_ISSUER,
                now()
            ),
            Err(LicenseError::InvalidSignature)
        );
    }

    #[test]
    fn kunci_lain_ditolak() {
        let signer = signer();
        let other = super::tests::signer();
        let token = token_with(&signer, claims(now().timestamp() + 3600));
        assert_eq!(
            verify_offline(&token, &other.public_base64, DEFAULT_ISSUER, now()),
            Err(LicenseError::InvalidSignature)
        );
    }

    #[test]
    fn penerbit_lain_ditolak() {
        let signer = signer();
        let mut value = claims(now().timestamp() + 3600);
        value["iss"] = serde_json::json!("console-palsu");
        let token = token_with(&signer, value);
        assert_eq!(
            verify_offline(&token, &signer.public_base64, DEFAULT_ISSUER, now()),
            Err(LicenseError::WrongIssuer)
        );
    }

    #[test]
    fn token_kedaluwarsa_ditolak_dengan_toleransi_jam() {
        let signer = signer();
        let exact = token_with(&signer, claims(now().timestamp()));
        assert!(
            verify_offline(&exact, &signer.public_base64, DEFAULT_ISSUER, now()).is_ok(),
            "toleransi jam menerima exp == sekarang"
        );
        let stale = token_with(&signer, claims(now().timestamp() - CLOCK_SKEW_SECS - 5));
        assert_eq!(
            verify_offline(&stale, &signer.public_base64, DEFAULT_ISSUER, now()),
            Err(LicenseError::Expired)
        );
    }

    #[test]
    fn versi_lain_ditolak() {
        let signer = signer();
        let mut value = claims(now().timestamp() + 3600);
        value["v"] = serde_json::json!(2);
        let token = token_with(&signer, value);
        assert_eq!(
            verify_offline(&token, &signer.public_base64, DEFAULT_ISSUER, now()),
            Err(LicenseError::UnsupportedVersion)
        );
    }

    #[test]
    fn bentuk_rusak_dan_kunci_rusak_ditolak() {
        assert_eq!(
            verify_offline("bukan-token", "abc", DEFAULT_ISSUER, now()),
            Err(LicenseError::Malformed)
        );
        assert_eq!(
            verify_offline("EDT1.a.b", "abc", DEFAULT_ISSUER, now()),
            Err(LicenseError::InvalidPublicKey)
        );
        let signer = signer();
        let token = token_with(&signer, claims(now().timestamp() + 3600));
        assert_eq!(
            verify_offline(&token, "pendek", DEFAULT_ISSUER, now()),
            Err(LicenseError::InvalidPublicKey)
        );
    }

    #[test]
    fn jenis_organisasi_aneh_ditolak() {
        let signer = signer();
        let mut value = claims(now().timestamp() + 3600);
        value["org_type"] = serde_json::json!("SEKOLAH");
        let token = token_with(&signer, value);
        assert_eq!(
            verify_offline(&token, &signer.public_base64, DEFAULT_ISSUER, now()),
            Err(LicenseError::Malformed)
        );
    }

    #[test]
    fn hash_token_stabil() {
        assert_eq!(token_hash("EDT1.a.b"), token_hash(" EDT1.a.b\n"));
        assert_eq!(token_hash("EDT1.a.b").len(), 64);
    }

    #[test]
    fn status_efektif_menghormati_masa_tenggang() {
        let checked = now() - chrono::Duration::days(10);
        assert_eq!(effective_status("VALID", Some(checked), now(), 30), "VALID");
        let old = now() - chrono::Duration::days(31);
        assert_eq!(
            effective_status("VALID", Some(old), now(), 30),
            "UNVERIFIED"
        );
        assert_eq!(effective_status("REVOKED", None, now(), 30), "REVOKED");
        assert_eq!(effective_status("VALID", None, now(), 30), "UNVERIFIED");
    }

    #[test]
    fn url_aktivasi_diturunkan_dari_verify() {
        assert_eq!(
            derive_activate_url("https://console.contoh.id/api/v1/licenses/verify").as_deref(),
            Some("https://console.contoh.id/api/v1/licenses/activate")
        );
        assert_eq!(
            derive_activate_url("https://console.contoh.id/custom/verify/").as_deref(),
            Some("https://console.contoh.id/custom/activate")
        );
        assert_eq!(derive_activate_url("https://console.contoh.id/lain"), None);
    }

    #[test]
    fn ip_server_eksplisit_divalidasi() {
        assert_eq!(
            parse_declared_ip(" 203.0.113.9 "),
            Some("203.0.113.9".parse().unwrap())
        );
        assert_eq!(
            parse_declared_ip("2001:db8::1"),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(parse_declared_ip("bukan-ip"), None);
    }

    #[test]
    fn respons_aktivasi_dipetakan() {
        let bound = map_activation_response(
            reqwest::StatusCode::OK,
            &serde_json::json!({
                "data": { "status": "BOUND", "bound_ip": "203.0.113.9" }
            }),
        )
        .expect("aktivasi pertama diterima");
        assert_eq!(bound.status, "BOUND");
        assert_eq!(bound.bound_ip.as_deref(), Some("203.0.113.9"));

        let mismatch = map_activation_response(
            reqwest::StatusCode::CONFLICT,
            &serde_json::json!({
                "error": { "code": "LICENSE_IP_MISMATCH", "message": "IP lain" }
            }),
        );
        assert!(
            matches!(mismatch, Err(AppError::Forbidden { code, .. }) if code == "LICENSE_IP_MISMATCH"),
            "409 harus menjadi LICENSE_IP_MISMATCH"
        );

        let revoked = map_activation_response(
            reqwest::StatusCode::FORBIDDEN,
            &serde_json::json!({
                "error": { "code": "LICENSE_REVOKED", "message": "dicabut" }
            }),
        );
        assert!(
            matches!(revoked, Err(AppError::Forbidden { code, .. }) if code == "LICENSE_REVOKED")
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
    );
    let tokens = active_tokens(pool).await?;
    let hashes: Vec<String> = tokens.iter().map(|token| token_hash(token)).collect();
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let rows: Vec<Row> = sqlx::query_as(
        r#"
        SELECT h.token_hash, s.org_name, s.org_type, s.status, s.environment,
               s.checked_at, s.last_attempt_at, s.lock_after, s.last_error,
               s.warn_after_hours, s.update_info, s.warning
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
            )| {
                let status = status.unwrap_or_else(|| "PENDING".to_string());
                let flag = |value: &Option<serde_json::Value>, key: &str| {
                    value
                        .as_ref()
                        .and_then(|value| value.get(key))
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false)
                };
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
}

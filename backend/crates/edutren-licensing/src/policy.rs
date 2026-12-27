//! License rules that need no storage: token claims, activation payload and answers,
//! add-on entitlements, partner keys, and lock and report deadlines. `edutren-core`
//! (`license.rs`) applies them with the database and the gateway state.

use chrono::{DateTime, Utc};
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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

/// Result of license activation at the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    /// `BOUND`, or `SKIPPED` when activation is not configured.
    pub status: String,
    /// Full answer of the Edutren console (`api.edutren.com`): token owner,
    /// entitlements, and reporting policy. `None` when activation was skipped.
    pub console: Option<crate::console::ConsoleReport>,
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

pub fn host_of_url(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_lowercase()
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

/// Hex SHA-256 of the token; not the raw token.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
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

pub fn constant_eq_bytes(a: &[u8], b: &[u8]) -> bool {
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

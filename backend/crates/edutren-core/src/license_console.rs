//! License tokens issued by the Edutren console at `api.edutren.com`.
//!
//! Contract: `edutren-website/docs/LICENSE-API.md` (repository `tanisya-labs/edutren-website`).
//!
//! - Token: PASETO `v4.public` (Ed25519), footer `{"kid": "k4.pid.…"}`, implicit
//!   assertion `edutren-license-v1`, claims `iss`, `sub` (token id), `aud` =
//!   `edutren-license`, `jti`, `iat`, `nbf`, `exp` (RFC 3339), `ent` (foundation or
//!   institution id), `pdf` (registrant id), `ver`, and `env` = `development` for
//!   development licenses.
//! - Activation: `POST /v1/licenses/activate` with `token`, `installation_id`,
//!   `domain`, `app_version`, `stats`. The answer carries the token owner (`entity`),
//!   entitlements, and the reporting policy (`license.*`, `lock_after`).
//! - Heartbeat: `POST /v1/licenses/heartbeat` with the same body; the answer may add
//!   `new_token`, `warning`, and `update`.
//!
//! `license.rs` uses this module for every token check, activation, and heartbeat.
//! The organisation name and type come from `entity` in the
//! activation answer, not from the token (the console does not put them in the token).

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::license::LicenseError;
use crate::paseto_v4;

/// Implicit assertion signed into every console license token.
pub const IMPLICIT_ASSERTION: &str = "edutren-license-v1";
/// `aud` claim of console license tokens.
pub const AUDIENCE: &str = "edutren-license";
/// `ver` claim understood by this platform.
pub const TOKEN_VERSION: u32 = 1;
/// PASERK prefix of a console public key (`k4.public.<base64url 32 bytes>`).
pub const PASERK_PUBLIC_PREFIX: &str = "k4.public.";
/// Clock tolerance between the console and this server (seconds).
const CLOCK_SKEW_SECS: i64 = 120;
/// Upper bound of a token; real tokens are a few hundred characters.
const MAX_TOKEN_LEN: usize = 4096;

/// True when `token` has the console (`v4.public`) shape.
pub fn is_console_token(token: &str) -> bool {
    token.trim().starts_with(paseto_v4::HEADER)
}

/// Claims of a console license token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsoleClaims {
    pub iss: String,
    /// Token id; also the OIDC `client_id` of the installation.
    pub sub: String,
    pub aud: String,
    #[serde(default)]
    pub jti: Option<String>,
    #[serde(default)]
    pub iat: Option<String>,
    #[serde(default)]
    pub nbf: Option<String>,
    pub exp: String,
    /// Foundation or institution id that owns the token.
    pub ent: String,
    /// Registrant id; absent on development licenses.
    #[serde(default)]
    pub pdf: Option<String>,
    pub ver: u32,
    /// `development` for development licenses; absent on production tokens.
    #[serde(default)]
    pub env: Option<String>,
}

impl ConsoleClaims {
    pub fn is_development(&self) -> bool {
        self.env.as_deref() == Some("development")
    }

    pub fn expires_at(&self) -> Option<DateTime<Utc>> {
        parse_time(&self.exp)
    }
}

/// Raw 32-byte Ed25519 key from PASERK `k4.public.…`, base64url, or hex.
pub fn decode_public_key(raw: &str) -> Option<Vec<u8>> {
    let raw = raw.trim();
    let raw = raw.strip_prefix(PASERK_PUBLIC_PREFIX).unwrap_or(raw);
    URL_SAFE_NO_PAD
        .decode(raw)
        .ok()
        .filter(|bytes| bytes.len() == 32)
        .or_else(|| hex::decode(raw).ok().filter(|bytes| bytes.len() == 32))
}

/// Offline check of a console token: signature, audience, version, issuer, time window.
///
/// `issuer` is compared only when given; the signature with the configured console key
/// is what proves the origin of the token.
pub fn verify_token(
    token: &str,
    public_key: &str,
    issuer: Option<&str>,
    now: DateTime<Utc>,
) -> Result<ConsoleClaims, LicenseError> {
    let token = token.trim();
    if token.is_empty() || token.len() > MAX_TOKEN_LEN {
        return Err(LicenseError::Malformed);
    }
    let key = decode_public_key(public_key).ok_or(LicenseError::InvalidPublicKey)?;
    let verified = paseto_v4::verify_v4_public(token, &key, IMPLICIT_ASSERTION.as_bytes())
        .map_err(|err| match err {
            paseto_v4::PasetoError::Malformed => LicenseError::Malformed,
            paseto_v4::PasetoError::InvalidSignature => LicenseError::InvalidSignature,
        })?;
    let claims: ConsoleClaims =
        serde_json::from_slice(&verified.payload).map_err(|_| LicenseError::Malformed)?;

    if claims.ver != TOKEN_VERSION {
        return Err(LicenseError::UnsupportedVersion);
    }
    if claims.aud != AUDIENCE {
        return Err(LicenseError::WrongIssuer);
    }
    if let Some(issuer) = issuer
        && claims.iss.trim_end_matches('/') != issuer.trim_end_matches('/')
    {
        return Err(LicenseError::WrongIssuer);
    }
    if claims.sub.trim().is_empty() || claims.ent.trim().is_empty() {
        return Err(LicenseError::Malformed);
    }
    let expires_at = claims.expires_at().ok_or(LicenseError::Malformed)?;
    if expires_at.timestamp() + CLOCK_SKEW_SECS < now.timestamp() {
        return Err(LicenseError::Expired);
    }
    if let Some(raw) = claims.nbf.as_deref() {
        let not_before = parse_time(raw).ok_or(LicenseError::Malformed)?;
        if not_before.timestamp() - CLOCK_SKEW_SECS > now.timestamp() {
            return Err(LicenseError::NotYetValid);
        }
    }
    Ok(claims)
}

fn parse_time(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw.trim())
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

/// `…/licenses/activate` → `…/licenses/heartbeat`.
pub fn heartbeat_url(activate_url: &str) -> Option<String> {
    activate_url
        .trim()
        .trim_end_matches('/')
        .strip_suffix("/activate")
        .map(|base| format!("{base}/heartbeat"))
}

/// `…/licenses/activate` → `…/licenses/inspect`.
pub fn inspect_url(activate_url: &str) -> Option<String> {
    activate_url
        .trim()
        .trim_end_matches('/')
        .strip_suffix("/activate")
        .map(|base| format!("{base}/inspect"))
}

/// `https://api.edutren.com/v1/licenses/activate` → `https://api.edutren.com`.
pub fn console_api_origin(activate_url: &str) -> Option<String> {
    let url = activate_url.trim();
    let (scheme, rest) = url
        .strip_prefix("https://")
        .map(|rest| ("https", rest))
        .or_else(|| url.strip_prefix("http://").map(|rest| ("http", rest)))?;
    let host = rest.split('/').next().filter(|host| !host.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

/// Keeps `null` apart from an absent key: `null` means the brand was removed on the dashboard,
/// an absent key means the console did not report it.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// Child institution registered under a foundation on `edutren-website`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsoleChildInstitution {
    pub id: String,
    #[serde(default)]
    pub code: Option<String>,
    pub name: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub number_kind: Option<String>,
    #[serde(default)]
    pub registration_number: Option<String>,
    #[serde(default)]
    pub tax_id: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub district: Option<String>,
    #[serde(default)]
    pub regency: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub postal_code: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub reviewed_admin: bool,
    /// App brand as reported; read by `branding.rs`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub brand: Option<Value>,
}

/// Platform category and type of a console institution.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct InstitutionKind {
    /// `core_institutions.category`.
    pub category: &'static str,
    /// `core_institution_types.code`, when the level or name decides it.
    pub sub_type: Option<&'static str>,
}

impl ConsoleChildInstitution {
    /// Maps the registration level (`requirements.json` in `edutren-website`) to the platform's
    /// category and type. A university's type is read from its official name.
    pub fn platform_kind(&self) -> InstitutionKind {
        let kind = |category, sub_type| InstitutionKind { category, sub_type };
        match self.level.as_deref().unwrap_or_default() {
            "paud" => kind("FORMAL", Some("PAUD")),
            "tk" => kind("FORMAL", Some("TK")),
            "sd" => kind("FORMAL", Some("SD")),
            "smp" => kind("FORMAL", Some("SMP")),
            "sma" => kind("FORMAL", Some("SMA")),
            "smk" => kind("FORMAL", Some("SMK")),
            "mi" => kind("FORMAL", Some("MI")),
            "mts" => kind("FORMAL", Some("MTS")),
            "ma" => kind("FORMAL", Some("MA")),
            "pesantren" => kind("PESANTREN", None),
            "diniyah" | "pdf" | "mdt" | "spm" => kind("DINIYAH", None),
            "lkp" => kind("NON_FORMAL", Some("LKP_KURSUS")),
            "pkbm" => kind("NON_FORMAL", Some("PKBM")),
            "pt" => {
                let name = self.name.to_lowercase();
                let sub_type = [
                    ("universitas", "UNIVERSITAS"),
                    ("institut", "INSTITUT"),
                    ("sekolah tinggi", "SEKOLAH_TINGGI"),
                    ("politeknik", "POLITEKNIK"),
                    ("akademi", "AKADEMI"),
                    ("ma'had aly", "MAHAD_ALY"),
                    ("mahad aly", "MAHAD_ALY"),
                ]
                .into_iter()
                .find(|(prefix, _)| name.starts_with(prefix))
                .map(|(_, code)| code);
                kind("HIGHER_ED", sub_type)
            }
            // `ra` and `slb` have no row in `core_institution_types`.
            _ => kind("FORMAL", None),
        }
    }

    /// Registration number when it is of the given kind (`npsn`, `nsm`, `nspp`, `pt_code`).
    pub fn number_of(&self, kind: &str) -> Option<String> {
        (self.number_kind.as_deref() == Some(kind))
            .then(|| self.registration_number.clone())
            .flatten()
    }
}

/// Token owner as reported by the console.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsoleEntity {
    pub id: String,
    /// `foundation` or `institution`.
    pub kind: String,
    #[serde(default)]
    pub code: Option<String>,
    pub name: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub number_kind: Option<String>,
    #[serde(default)]
    pub registration_number: Option<String>,
    #[serde(default)]
    pub tax_id: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub institutions: Vec<ConsoleChildInstitution>,
    /// App brand as reported; read by `branding.rs`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub brand: Option<Value>,
}

impl ConsoleEntity {
    /// Platform organisation type (`FOUNDATION`/`INSTITUTION`) for `kind`.
    pub fn org_type(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "foundation" => Some("FOUNDATION"),
            "institution" => Some("INSTITUTION"),
            _ => None,
        }
    }
}

/// Parsed activation or heartbeat answer (HTTP 200).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleReport {
    /// `active`, `revoked`, `expired`, `not_yet_valid`, or `user_limit_exceeded`
    /// (development license on a test server with more users than allowed).
    pub status: String,
    pub token_id: Option<String>,
    /// `development` for development licenses.
    pub environment: Option<String>,
    pub entity: Option<ConsoleEntity>,
    pub valid_until: Option<DateTime<Utc>>,
    pub lock_after: Option<DateTime<Utc>>,
    pub heartbeat_interval_seconds: Option<i64>,
    pub warn_after_hours: Option<i64>,
    pub lock_after_hours: Option<i64>,
    /// Renewed token to use from now on (heartbeat only).
    pub new_token: Option<String>,
    pub message: Option<String>,
    /// `entitlements` object as sent by the console.
    pub entitlements: Option<Value>,
    /// `warning` object (for example `managed_quota_exceeded`).
    pub warning: Option<Value>,
    /// `update` object (`latest_version`, `outdated`, `required`).
    pub update: Option<Value>,
    /// `sso` object (`issuer`, `client_id`, `discovery`, `available`).
    pub sso: Option<Value>,
}

impl ConsoleReport {
    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn is_development(&self) -> bool {
        self.environment.as_deref() == Some("development")
    }

    /// Status stored in `core_license_status.status`.
    pub fn platform_status(&self) -> &'static str {
        match self.status.as_str() {
            "active" => "VALID",
            "revoked" => "REVOKED",
            "expired" => "EXPIRED",
            _ => "PENDING",
        }
    }
}

/// Read a console 200 answer. The console answers at the top level (no `data` wrapper).
pub fn parse_report(body: &Value) -> Option<ConsoleReport> {
    let status = body.get("status")?.as_str()?.trim().to_lowercase();
    if status.is_empty() {
        return None;
    }
    let text = |pointer: &str| {
        body.pointer(pointer)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let time = |pointer: &str| text(pointer).as_deref().and_then(parse_time);
    let number = |pointer: &str| body.pointer(pointer).and_then(Value::as_i64);
    let object = |key: &str| body.get(key).filter(|value| value.is_object()).cloned();
    // A development license over its user limit answers `user_limit_exceeded` with
    // `params` {total, limit} and no `warning`. Store it as a warning so the admin
    // notice can name the cause instead of a failed report.
    let warning = object("warning").or_else(|| {
        (status == "user_limit_exceeded").then(|| {
            serde_json::json!({
                "code": "development_user_limit_exceeded",
                "params": {
                    "total": number("/params/total"),
                    "quota": number("/params/limit"),
                },
            })
        })
    });
    let entity = match (
        text("/entity/id"),
        text("/entity/kind"),
        text("/entity/name"),
    ) {
        (Some(id), Some(kind), Some(name)) => {
            let institutions = body
                .pointer("/entity/institutions")
                .and_then(|v| {
                    serde_json::from_value::<Vec<ConsoleChildInstitution>>(v.clone()).ok()
                })
                .unwrap_or_default();
            Some(ConsoleEntity {
                id,
                kind: kind.to_lowercase(),
                code: text("/entity/code"),
                name,
                level: text("/entity/level"),
                number_kind: text("/entity/number_kind"),
                registration_number: text("/entity/registration_number"),
                tax_id: text("/entity/tax_id"),
                address: text("/entity/address"),
                phone: text("/entity/phone"),
                email: text("/entity/email"),
                site: text("/entity/site"),
                institutions,
                brand: body.pointer("/entity/brand").cloned(),
            })
        }
        _ => None,
    };
    Some(ConsoleReport {
        status,
        token_id: text("/token_id"),
        environment: text("/environment"),
        entity,
        valid_until: time("/license/valid_until"),
        lock_after: time("/lock_after"),
        heartbeat_interval_seconds: number("/license/heartbeat_interval_seconds"),
        warn_after_hours: number("/license/warn_after_hours"),
        lock_after_hours: number("/license/lock_after_hours"),
        new_token: text("/new_token"),
        message: text("/message"),
        entitlements: object("entitlements"),
        warning,
        update: object("update"),
        sso: object("sso"),
    })
}

/// Platform error for a console error answer (`{"error": {"code", "message"}}`).
///
/// Messages are Indonesian because they reach the user; the console `message` is
/// English and meant for logs, so it is not shown.
pub fn console_error(status: reqwest::StatusCode, code: &str) -> AppError {
    let (platform_code, message): (&'static str, &'static str) = match code {
        "token_invalid" => (
            "LICENSE_SIGNATURE_INVALID",
            "Token lisensi tidak sah. Salin ulang token dari dashboard Edutren.",
        ),
        "token_unknown" => (
            "LICENSE_NOT_REGISTERED",
            "Token lisensi tidak dikenal oleh Edutren. Salin ulang token dari dashboard Edutren.",
        ),
        "token_revoked" => (
            "LICENSE_REVOKED",
            "Token lisensi sudah dicabut. Buat token baru di dashboard Edutren.",
        ),
        "token_expired" => (
            "LICENSE_EXPIRED",
            "Token lisensi sudah kedaluwarsa. Perpanjang di dashboard Edutren.",
        ),
        "token_not_yet_valid" => (
            "LICENSE_NOT_YET_VALID",
            "Token lisensi belum berlaku. Coba lagi nanti atau periksa jam server.",
        ),
        "bound_to_other_installation" => (
            "LICENSE_BOUND_ELSEWHERE",
            "Token lisensi sudah dipakai di instalasi lain. Hubungi Edutren bila server dipindahkan.",
        ),
        "ip_limit" => (
            "LICENSE_IP_LIMIT",
            "IP server ini sudah memakai token aktif sebanyak batas yang diizinkan Edutren.",
        ),
        "token_stale" => (
            "LICENSE_TOKEN_STALE",
            "Token lisensi sudah diperpanjang. Salin token terbaru dari dashboard Edutren.",
        ),
        "installation_id_invalid" => (
            "LICENSE_INSTALLATION_ID_INVALID",
            "ID instalasi server ini tidak diterima Edutren. Hubungi pengelola server.",
        ),
        "token_required" => (
            "EDUTREN_TOKEN_REQUIRED",
            "Token lisensi dari Edutren wajib diisi.",
        ),
        "development_domain_required" => (
            "LICENSE_DEVELOPMENT_DOMAIN_REQUIRED",
            "Lisensi pengembangan perlu alamat aplikasi server ini. Minta pengelola server mengisi alamat publik aplikasi.",
        ),
        "development_domain_not_allowed" => (
            "LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED",
            "Domain ini tidak diizinkan untuk lisensi pengembangan. Lisensi uji lokal hanya untuk localhost atau jaringan lokal; untuk server uji, minta admin Edutren mendaftarkan domain ini.",
        ),
        "development_ip_not_allowed" => (
            "LICENSE_DEVELOPMENT_IP_NOT_ALLOWED",
            "IP server ini tidak diizinkan untuk lisensi pengembangan. Minta admin Edutren menambahkan IP server ini.",
        ),
        "development_user_limit_exceeded" => (
            "LICENSE_DEVELOPMENT_USER_LIMIT",
            "Jumlah pengguna melebihi batas lisensi pengembangan. Kurangi pengguna uji atau minta admin Edutren menaikkan batasnya.",
        ),
        "not_activated_or_different_installation" => (
            "LICENSE_NOT_ACTIVATED",
            "Lisensi belum diaktifkan di instalasi ini.",
        ),
        _ => (
            "LICENSE_ACTIVATION_REJECTED",
            "Aktivasi lisensi ditolak oleh Edutren.",
        ),
    };
    if status.is_server_error() {
        return AppError::service_unavailable(platform_code, message);
    }
    AppError::forbidden(platform_code, None, message)
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn keypair() -> Ed25519KeyPair {
        // Fixed test seed; never a production key.
        Ed25519KeyPair::from_seed_unchecked(&[9u8; 32]).unwrap()
    }

    fn public_paserk() -> String {
        format!(
            "{PASERK_PUBLIC_PREFIX}{}",
            URL_SAFE_NO_PAD.encode(keypair().public_key().as_ref())
        )
    }

    /// Same PAE layout as `paseto_v4`, kept local so the test signs independently.
    fn pae(pieces: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(pieces.len() as u64).to_le_bytes());
        for piece in pieces {
            out.extend_from_slice(&(piece.len() as u64).to_le_bytes());
            out.extend_from_slice(piece);
        }
        out
    }

    fn sign(claims: &Value) -> String {
        let payload = serde_json::to_vec(claims).unwrap();
        let footer = br#"{"kid":"k4.pid.test"}"#;
        let message = pae(&[
            paseto_v4::HEADER.as_bytes(),
            &payload,
            footer,
            IMPLICIT_ASSERTION.as_bytes(),
        ]);
        let signature = keypair().sign(&message);
        let mut body = payload.clone();
        body.extend_from_slice(signature.as_ref());
        format!(
            "{}{}.{}",
            paseto_v4::HEADER,
            URL_SAFE_NO_PAD.encode(body),
            URL_SAFE_NO_PAD.encode(footer)
        )
    }

    fn claims() -> Value {
        serde_json::json!({
            "iss": "https://api.edutren.com",
            "sub": "tok_01",
            "aud": "edutren-license",
            "jti": "jti_01",
            "iat": "2026-12-01T00:00:00Z",
            "nbf": "2026-12-01T00:00:00Z",
            "exp": "2027-12-01T00:00:00Z",
            "ent": "ent_01",
            "pdf": "reg_01",
            "ver": 1
        })
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap()
    }

    #[test]
    fn token_console_sah_terbaca() {
        let token = sign(&claims());
        assert!(is_console_token(&token));
        let parsed = verify_token(
            &token,
            &public_paserk(),
            Some("https://api.edutren.com/"),
            now(),
        )
        .expect("token sah");
        assert_eq!(parsed.sub, "tok_01");
        assert_eq!(parsed.ent, "ent_01");
        assert!(!parsed.is_development());
    }

    #[test]
    fn kunci_base64url_mentah_juga_diterima() {
        let token = sign(&claims());
        let raw = URL_SAFE_NO_PAD.encode(keypair().public_key().as_ref());
        assert!(verify_token(&token, &raw, None, now()).is_ok());
    }

    #[test]
    fn token_pengembangan_dikenali() {
        let mut value = claims();
        value["env"] = serde_json::json!("development");
        value.as_object_mut().unwrap().remove("pdf");
        let parsed = verify_token(&sign(&value), &public_paserk(), None, now()).unwrap();
        assert!(parsed.is_development());
        assert_eq!(parsed.pdf, None);
    }

    #[test]
    fn aud_versi_penerbit_dan_waktu_ditolak() {
        let key = public_paserk();
        let mut value = claims();
        value["aud"] = serde_json::json!("lain");
        assert_eq!(
            verify_token(&sign(&value), &key, None, now()),
            Err(LicenseError::WrongIssuer)
        );

        let mut value = claims();
        value["ver"] = serde_json::json!(2);
        assert_eq!(
            verify_token(&sign(&value), &key, None, now()),
            Err(LicenseError::UnsupportedVersion)
        );

        assert_eq!(
            verify_token(&sign(&claims()), &key, Some("https://palsu.test"), now()),
            Err(LicenseError::WrongIssuer)
        );

        let mut value = claims();
        value["exp"] = serde_json::json!("2026-12-01T00:00:00Z");
        assert_eq!(
            verify_token(&sign(&value), &key, None, now()),
            Err(LicenseError::Expired)
        );

        let mut value = claims();
        value["nbf"] = serde_json::json!("2027-01-01T00:00:00Z");
        assert_eq!(
            verify_token(&sign(&value), &key, None, now()),
            Err(LicenseError::NotYetValid)
        );
    }

    #[test]
    fn tanda_tangan_kunci_lain_ditolak() {
        let other = Ed25519KeyPair::from_seed_unchecked(&[3u8; 32]).unwrap();
        let other_key = URL_SAFE_NO_PAD.encode(other.public_key().as_ref());
        assert_eq!(
            verify_token(&sign(&claims()), &other_key, None, now()),
            Err(LicenseError::InvalidSignature)
        );
        assert_eq!(
            verify_token(&sign(&claims()), "pendek", None, now()),
            Err(LicenseError::InvalidPublicKey)
        );
    }

    #[test]
    fn jawaban_aktivasi_console_dibaca() {
        let body = serde_json::json!({
            "status": "active",
            "token_id": "tok_01",
            "environment": "development",
            "entity": { "id": "ent_01", "kind": "institution", "name": "SMP Contoh", "level": "smp" },
            "entitlements": { "managed": { "active": true, "quota": 400 } },
            "sso": { "issuer": "https://api.edutren.com", "client_id": null, "available": false },
            "license": { "valid_until": "2027-01-04T00:00:00Z", "heartbeat_interval_seconds": 86400,
                         "warn_after_hours": 72, "lock_after_hours": 168 },
            "lock_after": "2026-12-28T00:00:00Z",
            "new_token": "v4.public.baru",
            "update": { "latest_version": "1.5.0", "outdated": true, "required": false }
        });
        let report = parse_report(&body).expect("jawaban terbaca");
        assert!(report.is_active());
        assert!(report.is_development());
        assert_eq!(report.platform_status(), "VALID");
        let entity = report.entity.as_ref().unwrap();
        assert_eq!(entity.org_type(), Some("INSTITUTION"));
        assert_eq!(entity.name, "SMP Contoh");
        assert_eq!(report.heartbeat_interval_seconds, Some(86400));
        assert_eq!(report.warn_after_hours, Some(72));
        assert_eq!(
            report.lock_after,
            Some(Utc.with_ymd_and_hms(2026, 12, 28, 0, 0, 0).unwrap())
        );
        assert_eq!(report.new_token.as_deref(), Some("v4.public.baru"));
        assert!(report.update.is_some() && report.entitlements.is_some());

        let revoked = parse_report(&serde_json::json!({ "status": "revoked" })).unwrap();
        assert_eq!(revoked.platform_status(), "REVOKED");
        assert!(parse_report(&serde_json::json!({ "data": {} })).is_none());
    }

    #[test]
    fn galat_console_dipetakan_ke_kode_platform() {
        let err = console_error(reqwest::StatusCode::CONFLICT, "bound_to_other_installation");
        assert!(format!("{err:?}").contains("LICENSE_BOUND_ELSEWHERE"));
        let err = console_error(reqwest::StatusCode::CONFLICT, "token_stale");
        assert!(format!("{err:?}").contains("LICENSE_TOKEN_STALE"));
        let err = console_error(reqwest::StatusCode::FORBIDDEN, "token_revoked");
        assert!(format!("{err:?}").contains("LICENSE_REVOKED"));
        let err = console_error(reqwest::StatusCode::BAD_GATEWAY, "tak_dikenal");
        assert!(format!("{err:?}").contains("LICENSE_ACTIVATION_REJECTED"));
        for (code, platform) in [
            (
                "development_domain_required",
                "LICENSE_DEVELOPMENT_DOMAIN_REQUIRED",
            ),
            (
                "development_domain_not_allowed",
                "LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED",
            ),
            (
                "development_ip_not_allowed",
                "LICENSE_DEVELOPMENT_IP_NOT_ALLOWED",
            ),
            (
                "development_user_limit_exceeded",
                "LICENSE_DEVELOPMENT_USER_LIMIT",
            ),
        ] {
            let err = console_error(reqwest::StatusCode::FORBIDDEN, code);
            let text = format!("{err:?}");
            assert!(text.contains(platform), "{code}");
            assert!(!text.contains("hanya berlaku di localhost"), "{code}");
        }
    }

    #[test]
    fn batas_pengguna_server_uji_menjadi_peringatan() {
        let report = parse_report(&serde_json::json!({
            "status": "user_limit_exceeded",
            "environment": "development",
            "message": "The development license allows at most 100 users.",
            "params": { "total": 120, "limit": 100 },
            "lock_after": "2026-12-21T00:00:00Z"
        }))
        .expect("jawaban terbaca");
        assert!(!report.is_active());
        assert_eq!(report.platform_status(), "PENDING");
        let warning = report.warning.expect("peringatan dibuat");
        assert_eq!(warning["code"], "development_user_limit_exceeded");
        assert_eq!(warning["params"]["total"], 120);
        assert_eq!(warning["params"]["quota"], 100);

        let quota = parse_report(&serde_json::json!({
            "status": "active",
            "warning": { "code": "managed_quota_exceeded", "params": { "total": 450, "quota": 400 } }
        }))
        .unwrap();
        assert_eq!(quota.warning.unwrap()["code"], "managed_quota_exceeded");
        assert!(
            parse_report(&serde_json::json!({ "status": "active" }))
                .unwrap()
                .warning
                .is_none()
        );
    }

    #[test]
    fn url_heartbeat_diturunkan_dari_aktivasi() {
        assert_eq!(
            heartbeat_url("https://api.edutren.com/v1/licenses/activate").as_deref(),
            Some("https://api.edutren.com/v1/licenses/heartbeat")
        );
        assert_eq!(heartbeat_url("https://api.edutren.com/v1/lain"), None);
    }

    #[test]
    fn jenis_lembaga_dari_jenjang_dashboard() {
        let kind = |level: &str, name: &str| {
            let item: ConsoleChildInstitution = serde_json::from_value(
                serde_json::json!({ "id": "x", "name": name, "level": level }),
            )
            .unwrap();
            let kind = item.platform_kind();
            (kind.category, kind.sub_type)
        };
        assert_eq!(kind("mts", "MTs Uji"), ("FORMAL", Some("MTS")));
        assert_eq!(kind("ra", "RA Uji"), ("FORMAL", None));
        assert_eq!(kind("slb", "SLB Uji"), ("FORMAL", None));
        assert_eq!(kind("mdt", "MDT Uji"), ("DINIYAH", None));
        assert_eq!(kind("pesantren", "PP Uji"), ("PESANTREN", None));
        assert_eq!(kind("pkbm", "PKBM Uji"), ("NON_FORMAL", Some("PKBM")));
        assert_eq!(
            kind("pt", "Institut Agama Islam Uji"),
            ("HIGHER_ED", Some("INSTITUT"))
        );
        assert_eq!(kind("pt", "STAI Uji"), ("HIGHER_ED", None));
        assert_eq!(kind("lainnya", "Uji"), ("FORMAL", None));
    }
}

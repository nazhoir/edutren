//! MFA opsional — TOTP (RFC 6238, SHA-1, 6 digit, langkah 30 dtk) plus
//! kode pemulihan sekali pakai, dengan kebijakan wajib per peran.
//!
//! Alur login: kata sandi benar → bila pengguna sudah mengaktifkan MFA atau
//! perannya diwajibkan, server mengembalikan `mfa_challenge` (JWT 5 menit,
//! khusus MFA) alih-alih sesi. Klien menukarnya lewat `/auth/mfa/verify` dengan
//! kode TOTP atau kode pemulihan. Tantangan ini juga menjadi bukti untuk
//! pendaftaran pertama, sehingga pengguna yang diwajibkan tetap bisa mendaftar
//! tanpa jalan buntu.
//!
//! shortcut: kebijakan hanya diperiksa saat login (sesi aktif tidak diputus),
//! perketat saat ada kebutuhan mencabut sesi lama.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    Extension, Json, Router,
    extract::{ConnectInfo, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::Utc;
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{AuthTokenResponse, issue_session};
use crate::middleware::{ADMIN_ROLES, AuthContext, require_roles};
use crate::state::AppState;

/// Tantangan MFA berumur pendek: cukup untuk memasukkan satu kode.
const CHALLENGE_TTL_SECS: i64 = 300;
const TOTP_STEP_SECS: u64 = 30;
const TOTP_DIGITS: u32 = 6;
const RECOVERY_CODE_COUNT: usize = 8;
/// Toleransi geser jam: satu langkah sebelum/sesudah (±30 dtk).
const TOTP_SKEW_STEPS: i64 = 1;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/mfa/status", get(status))
        .route("/mfa/enroll", post(enroll))
        .route("/mfa/verify", post(verify))
        .route("/mfa/disable", post(disable))
        .route("/mfa/policy", get(get_policy).put(update_policy))
}

pub fn is_false(value: &bool) -> bool {
    !*value
}

// ---------------------------------------------------------------- TOTP (RFC 6238)

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(
                BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize],
            ));
        }
    }
    if bits > 0 {
        out.push(char::from(
            BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize],
        ));
    }
    out
}

fn base32_decode(value: &str) -> Option<Vec<u8>> {
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    let mut out = Vec::new();
    for ch in value.chars().filter(|c| *c != '=' && !c.is_whitespace()) {
        let index = BASE32_ALPHABET
            .iter()
            .position(|candidate| char::from(*candidate).eq_ignore_ascii_case(&ch))?;
        buffer = (buffer << 5) | index as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// HOTP (RFC 4226) dengan jumlah digit yang bisa diatur agar vektor uji resmi
/// RFC 6238 (8 digit) bisa dipakai apa adanya.
fn hotp(secret: &[u8], counter: u64, digits: u32) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = ring::hmac::sign(&key, &counter.to_be_bytes());
    let bytes = tag.as_ref();
    let offset = usize::from(bytes[bytes.len() - 1] & 0x0f);
    let binary = (u32::from(bytes[offset]) & 0x7f) << 24
        | u32::from(bytes[offset + 1]) << 16
        | u32::from(bytes[offset + 2]) << 8
        | u32::from(bytes[offset + 3]);
    let modulo = 10u32.pow(digits);
    format!("{:0width$}", binary % modulo, width = digits as usize)
}

fn totp_at(secret: &[u8], unix_secs: u64, digits: u32) -> String {
    hotp(secret, unix_secs / TOTP_STEP_SECS, digits)
}

/// Cocokkan kode 6 digit dengan toleransi satu langkah ke belakang/depan.
fn totp_matches(secret: &[u8], code: &str) -> bool {
    let code = code.trim();
    if code.len() != TOTP_DIGITS as usize || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    let step = now.as_secs() / TOTP_STEP_SECS;
    (-TOTP_SKEW_STEPS..=TOTP_SKEW_STEPS).any(|offset| {
        let counter = step.saturating_add_signed(offset);
        let counter = counter.saturating_mul(TOTP_STEP_SECS);
        let candidate = totp_at(secret, counter, TOTP_DIGITS);
        constant_time_eq(candidate.as_bytes(), code.as_bytes())
    })
}

/// Perbandingan waktu tetap sederhana: panjang sama dan tidak ada byte berbeda.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

fn random_bytes(len: usize) -> Result<Vec<u8>, AppError> {
    use ring::rand::SecureRandom as _;
    let mut bytes = vec![0u8; len];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AppError::Internal("CSPRNG tidak tersedia untuk MFA.".to_string()))?;
    Ok(bytes)
}

fn sha256_hex(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

/// Kode pemulihan: 10 karakter heksadesimal, ditampilkan `xxxxx-xxxxx`.
fn normalize_recovery_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn provisioning_uri(secret: &str, account: &str) -> String {
    format!(
        "otpauth://totp/Edutren:{}?secret={}&issuer=Edutren&algorithm=SHA1&digits=6&period=30",
        crate::sso::urlencode(account),
        secret
    )
}

// ------------------------------------------------------------- tantangan MFA

#[derive(Debug, Serialize, Deserialize)]
struct MfaChallenge {
    sub: Uuid,
    purpose: String,
    exp: i64,
    iat: i64,
}

fn sign_challenge(state: &AppState, user_id: Uuid) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    encode(
        &Header::default(),
        &MfaChallenge {
            sub: user_id,
            purpose: "mfa".to_string(),
            exp: now + CHALLENGE_TTL_SECS,
            iat: now,
        },
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .map_err(|error| AppError::Internal(format!("Gagal menandatangani tantangan MFA: {error}")))
}

fn decode_challenge(state: &AppState, token: &str) -> Result<Uuid, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    let claims = decode::<MfaChallenge>(
        token,
        &DecodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| {
        AppError::unauthorized(
            "MFA_CHALLENGE_INVALID",
            "Tantangan MFA tidak valid atau sudah kedaluwarsa.",
        )
    })?
    .claims;
    if claims.purpose != "mfa" {
        return Err(AppError::unauthorized(
            "MFA_CHALLENGE_INVALID",
            "Tantangan MFA tidak valid.",
        ));
    }
    Ok(claims.sub)
}

// --------------------------------------------------------------- kebijakan

/// Apakah pengguna wajib MFA karena salah satu peran aktifnya mewajibkannya.
async fn required_by_policy(pool: &PgPool, user_id: Uuid) -> Result<bool, AppError> {
    // Keanggotaan milik pengguna lintas ruang kerja: transaksi sistem (F1.04).
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row: Option<i32> = sqlx::query_scalar(
        "SELECT 1
           FROM core_context_memberships m
           JOIN core_mfa_role_policies p
             ON p.role_code = m.role_code
            AND p.scope_type = m.scope_type
            AND p.scope_id = COALESCE(m.institution_id, m.foundation_id)
          WHERE m.user_id = $1 AND m.is_active
          LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.is_some())
}

async fn confirmed_secret(pool: &PgPool, user_id: Uuid) -> Result<Option<String>, AppError> {
    let row: Option<String> = sqlx::query_scalar(
        "SELECT secret FROM core_user_mfa WHERE user_id = $1 AND confirmed_at IS NOT NULL",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

/// Dipanggil `login` setelah kata sandi terbukti benar.
pub async fn challenge_if_required(
    state: &AppState,
    user_id: Uuid,
) -> Result<Option<String>, AppError> {
    let enabled = confirmed_secret(&state.pool, user_id).await?.is_some();
    let required = if enabled {
        true
    } else {
        required_by_policy(&state.pool, user_id).await?
    };
    if !required {
        return Ok(None);
    }
    sign_challenge(state, user_id).map(Some)
}

/// Apakah pengguna berperan diwajibkan MFA tetapi belum mengaktifkannya;
/// dipakai login untuk memberi tahu klien bahwa pendaftaran harus dilakukan.
pub async fn enrollment_pending(state: &AppState, user_id: Uuid) -> Result<bool, AppError> {
    if confirmed_secret(&state.pool, user_id).await?.is_some() {
        return Ok(false);
    }
    required_by_policy(&state.pool, user_id).await
}

// ------------------------------------------------------------------ handler

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaStatusResponse {
    pub enabled: bool,
    pub required_by_policy: bool,
    pub recovery_codes_left: i64,
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/mfa/status",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<MfaStatusResponse>))
)]
pub async fn status(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<MfaStatusResponse>>, AppError> {
    let enabled = confirmed_secret(&state.pool, auth.user_id).await?.is_some();
    let left: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_mfa_recovery_codes
          WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(auth.user_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(MfaStatusResponse {
        enabled,
        required_by_policy: required_by_policy(&state.pool, auth.user_id).await?,
        recovery_codes_left: left,
    })))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaEnrollResponse {
    /// Rahasia base32 untuk dimasukkan manual atau lewat URI di bawah.
    pub secret: String,
    pub otpauth_url: String,
    /// Kode pemulihan mentah; hanya muncul sekali.
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaChallengeRequest {
    /// Tantangan dari login. Boleh kosong bila permintaan memakai sesi aktif
    /// (pendaftaran sukarela dari halaman pengaturan).
    #[serde(default)]
    pub challenge: Option<String>,
}

/// Daftarkan (atau daftar ulang) TOTP. Wajib membawa tantangan MFA dari login
/// atau sesi aktif, sehingga hanya pemegang kata sandi yang benar yang bisa memulai.
#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/enroll",
    tag = "Auth",
    request_body = MfaChallengeRequest,
    responses((status = 200, body = ApiResponse<MfaEnrollResponse>))
)]
pub async fn enroll(
    State(state): State<AppState>,
    auth: Option<AuthContext>,
    Json(payload): Json<MfaChallengeRequest>,
) -> Result<Json<ApiResponse<MfaEnrollResponse>>, AppError> {
    let user_id = match auth {
        Some(auth) => auth.user_id,
        None => decode_challenge(&state, payload.challenge.as_deref().unwrap_or_default())?,
    };
    if confirmed_secret(&state.pool, user_id).await?.is_some() {
        return Err(AppError::conflict(
            "MFA_ALREADY_ENABLED",
            None,
            "MFA sudah aktif; nonaktifkan dulu untuk mendaftar ulang.",
        ));
    }
    let account: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(email, phone, full_name) FROM core_users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(account) = account else {
        return Err(AppError::unauthorized(
            "USER_NOT_FOUND",
            "Pengguna tidak ditemukan.",
        ));
    };

    let secret = base32_encode(&random_bytes(20)?);
    let mut codes = Vec::with_capacity(RECOVERY_CODE_COUNT);
    let mut hashes = Vec::with_capacity(RECOVERY_CODE_COUNT);
    for _ in 0..RECOVERY_CODE_COUNT {
        let raw = normalize_recovery_code(&hex::encode(random_bytes(5)?));
        codes.push(format!("{}-{}", &raw[..5], &raw[5..]));
        hashes.push(sha256_hex(&raw));
    }

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_user_mfa (user_id, secret)
         VALUES ($1, $2)
         ON CONFLICT (user_id) DO UPDATE
            SET secret = EXCLUDED.secret, confirmed_at = NULL, updated_at = NOW()",
    )
    .bind(user_id)
    .bind(&secret)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM core_mfa_recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    for hash in &hashes {
        sqlx::query(
            "INSERT INTO core_mfa_recovery_codes (id, user_id, code_hash)
             VALUES ($1, $2, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(Json(ApiResponse::new(MfaEnrollResponse {
        otpauth_url: provisioning_uri(&secret, &account),
        secret,
        recovery_codes: codes,
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaVerifyRequest {
    /// Tantangan dari login; boleh kosong bila memakai sesi aktif.
    #[serde(default)]
    pub challenge: String,
    /// Kode TOTP 6 digit atau kode pemulihan (`xxxxx-xxxxx`).
    pub code: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/verify",
    tag = "Auth",
    request_body = MfaVerifyRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    auth: Option<AuthContext>,
    Json(payload): Json<MfaVerifyRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    let user_id = match auth {
        Some(auth) => auth.user_id,
        None => decode_challenge(&state, &payload.challenge)?,
    };
    // F1.07: kode 6 digit hanya aman bila tebakan dibatasi. Kegagalan dihitung
    // per akun (kunci `mfa:<user_id>`, terpisah dari identifier login) dan per IP
    // memakai ambang `core_security_settings` yang sama dengan login.
    let attempt_key = format!("mfa:{user_id}");
    let ip =
        crate::middleware::client_ip(&state.config, &headers, peer.map(|Extension(info)| info.0));
    crate::auth::ensure_login_allowed(&state, &attempt_key, ip.as_deref()).await?;
    let row: Option<(String, bool)> = sqlx::query_as(
        "SELECT secret, confirmed_at IS NOT NULL FROM core_user_mfa WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((secret, confirmed)) = row else {
        return Err(AppError::bad_request(
            "MFA_NOT_ENROLLED",
            "MFA belum didaftarkan untuk akun ini.",
        ));
    };
    let secret_bytes = base32_decode(&secret).ok_or_else(|| {
        AppError::Internal("Rahasia TOTP tersimpan tidak dapat dibaca.".to_string())
    })?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let verified = if totp_matches(&secret_bytes, &payload.code) {
        true
    } else {
        let normalized = normalize_recovery_code(&payload.code);
        if normalized.len() < 8 {
            false
        } else {
            let consumed = sqlx::query(
                "UPDATE core_mfa_recovery_codes SET used_at = NOW()
                  WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
            )
            .bind(user_id)
            .bind(sha256_hex(&normalized))
            .execute(&mut *tx)
            .await?
            .rows_affected();
            consumed == 1
        }
    };
    if !verified {
        tx.rollback().await.ok();
        crate::auth::record_login_failure(&state, &attempt_key, ip.as_deref()).await;
        return Err(AppError::unauthorized(
            "MFA_CODE_INVALID",
            "Kode MFA salah atau kode pemulihan sudah dipakai.",
        ));
    }
    crate::auth::clear_login_failures(&state, &attempt_key).await;
    let action = if confirmed {
        "MFA_LOGIN_VERIFIED"
    } else {
        sqlx::query(
            "UPDATE core_user_mfa SET confirmed_at = NOW(), updated_at = NOW() WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        "MFA_ENROLLED"
    };
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_user_mfa",
            entity_id: user_id,
            action,
            before_state: None,
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    let token = issue_session(&state, &headers, user_id).await?;
    Ok(Json(ApiResponse::new(token)))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaDisableRequest {
    pub password: String,
    /// Kode TOTP atau kode pemulihan yang masih berlaku.
    pub code: String,
}

/// Menonaktifkan MFA butuh kata sandi dan kode yang sah, supaya sesi curian
/// tidak bisa mematikannya begitu saja.
#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/disable",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = MfaDisableRequest,
    responses((status = 200, body = ApiResponse<bool>))
)]
pub async fn disable(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<MfaDisableRequest>,
) -> Result<Json<ApiResponse<bool>>, AppError> {
    let hash: Option<String> =
        sqlx::query_scalar("SELECT password_hash FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_optional(&state.pool)
            .await?;
    let Some(hash) = hash else {
        return Err(AppError::unauthorized(
            "USER_NOT_FOUND",
            "Pengguna tidak ditemukan.",
        ));
    };
    if !crate::auth::verify_password(&payload.password, &hash) {
        return Err(AppError::unauthorized(
            "INVALID_CREDENTIALS",
            "Kata sandi salah.",
        ));
    }

    let secret = confirmed_secret(&state.pool, auth.user_id)
        .await?
        .ok_or_else(|| AppError::bad_request("MFA_NOT_ENABLED", "MFA belum aktif."))?;
    let secret_bytes = base32_decode(&secret)
        .ok_or_else(|| AppError::Internal("Rahasia TOTP rusak.".to_string()))?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let verified = if totp_matches(&secret_bytes, &payload.code) {
        true
    } else {
        let consumed = sqlx::query(
            "UPDATE core_mfa_recovery_codes SET used_at = NOW()
              WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
        )
        .bind(auth.user_id)
        .bind(sha256_hex(&normalize_recovery_code(&payload.code)))
        .execute(&mut *tx)
        .await?
        .rows_affected();
        consumed == 1
    };
    if !verified {
        tx.rollback().await.ok();
        return Err(AppError::unauthorized(
            "MFA_CODE_INVALID",
            "Kode MFA salah.",
        ));
    }
    sqlx::query("DELETE FROM core_user_mfa WHERE user_id = $1")
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM core_mfa_recovery_codes WHERE user_id = $1")
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_user_mfa",
            entity_id: auth.user_id,
            action: "MFA_DISABLED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(true)))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaPolicyDto {
    pub role_code: String,
    pub required: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/mfa/policy",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<MfaPolicyDto>>))
)]
pub async fn get_policy(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<MfaPolicyDto>>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let required: Vec<String> = sqlx::query_scalar(
        "SELECT role_code FROM core_mfa_role_policies
          WHERE scope_type = $1 AND scope_id = $2 ORDER BY role_code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        crate::permissions::ROLE_GRANTS
            .iter()
            .map(|(role, _)| MfaPolicyDto {
                role_code: (*role).to_string(),
                required: required.iter().any(|code| code == role),
            })
            .collect(),
    )))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaPolicyUpdate {
    pub role_code: String,
    pub required: bool,
}

#[utoipa::path(
    put,
    path = "/api/v1/auth/mfa/policy",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = MfaPolicyUpdate,
    responses((status = 200, body = ApiResponse<bool>))
)]
pub async fn update_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<MfaPolicyUpdate>,
) -> Result<Json<ApiResponse<bool>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let role_code = payload.role_code.trim().to_ascii_uppercase();
    if !crate::permissions::ROLE_GRANTS
        .iter()
        .any(|(code, _)| *code == role_code)
    {
        return Err(AppError::bad_request(
            "ROLE_CODE_UNKNOWN",
            "Kode peran tidak dikenal.",
        ));
    }
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if payload.required {
        sqlx::query(
            "INSERT INTO core_mfa_role_policies (scope_type, scope_id, role_code, updated_by)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (scope_type, scope_id, role_code)
             DO UPDATE SET updated_by = EXCLUDED.updated_by, updated_at = NOW()",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&role_code)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "DELETE FROM core_mfa_role_policies
              WHERE scope_type = $1 AND scope_id = $2 AND role_code = $3",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&role_code)
        .execute(&mut *tx)
        .await?;
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_mfa_role_policies",
            entity_id: scope_id,
            action: "MFA_POLICY_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "role_code": role_code,
                "required": payload.required,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vektor RFC 4648 §10 untuk base32.
    #[test]
    fn base32_bolak_balik_sesuai_rfc4648() {
        let text = b"12345678901234567890";
        assert_eq!(base32_encode(text), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
            text
        );
        assert!(
            base32_decode("GEZD1").is_none(),
            "karakter di luar alfabet ditolak"
        );
    }

    /// Vektor RFC 6238 (SHA-1) dengan 8 digit; rahasia ASCII "12345678901234567890".
    #[test]
    fn totp_vektor_rfc6238() {
        let secret = b"12345678901234567890";
        for (unix_secs, expected) in [
            (59u64, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            assert_eq!(totp_at(secret, unix_secs, 8), expected, "detik {unix_secs}");
        }
    }

    #[test]
    fn kode_pemulihan_dinormalkan() {
        assert_eq!(normalize_recovery_code("ab12c-d34e5"), "AB12CD34E5");
        assert_eq!(normalize_recovery_code(" ab12c d34e5 "), "AB12CD34E5");
    }

    #[test]
    fn kode_salah_dan_panjang_tak_lazim_ditolak() {
        let secret = base32_decode(&base32_encode(b"12345678901234567890")).unwrap();
        assert!(!totp_matches(&secret, "abc123"));
        assert!(!totp_matches(&secret, "12345"));
        assert!(
            !totp_matches(&secret, "000000"),
            "kode di luar jendela waktu"
        );
    }
}

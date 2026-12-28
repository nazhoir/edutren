//! Optional MFA — TOTP (RFC 6238, SHA-1, 6 digits, 30 s step) plus
//! one-time recovery codes, with a per-role mandatory policy.
//!
//! Login flow: correct password → when the user has enabled MFA or
//! their role requires it, the server returns an `mfa_challenge` (a 5-minute
//! MFA-only JWT) instead of a session. The client exchanges it through `/auth/mfa/verify` with
//! a TOTP code or a recovery code. This challenge is also the proof for
//! first enrollment, so users who are required to enroll can still do so
//! without a dead end.
//!
//! shortcut: the policy is only checked at login (active sessions are not cut off);
//! tighten it when there is a need to revoke old sessions.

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

use edutren_auth::totp::{base32_decode, base32_encode, normalize_recovery_code, totp_matches};

use crate::auth::{AuthTokenResponse, issue_session};
use crate::middleware::{ADMIN_ROLES, AuthContext, require_roles};
use crate::state::AppState;

/// Short-lived MFA challenge: long enough to enter one code.
const CHALLENGE_TTL_SECS: i64 = 300;
const RECOVERY_CODE_COUNT: usize = 8;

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

// --------------------------------------------------------------- policy

/// Whether the user must use MFA because one of their active roles requires it.
async fn required_by_policy(pool: &PgPool, user_id: Uuid) -> Result<bool, AppError> {
    // The user's own memberships across workspaces: system transaction (F1.04).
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

/// Called by `login` after the password is proven correct.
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

/// Whether a user's role requires MFA but they have not enabled it yet;
/// used by login to tell the client that enrollment is needed.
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
    /// Base32 secret to enter manually or through the URI below.
    pub secret: String,
    pub otpauth_url: String,
    /// Raw recovery codes; only shown once.
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaChallengeRequest {
    /// Challenge from login. May be empty when the request uses an active session
    /// (voluntary enrollment from the settings page).
    #[serde(default)]
    pub challenge: Option<String>,
}

/// Enroll (or re-enroll) TOTP. Must carry an MFA challenge from login
/// or an active session, so only someone with the correct password can start it.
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
    /// Challenge from login; may be empty when using an active session.
    #[serde(default)]
    pub challenge: String,
    /// 6-digit TOTP code or recovery code (`xxxxx-xxxxx`).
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
    // F1.07: a 6-digit code is only safe when guesses are limited. Failures are counted
    // per account (key `mfa:<user_id>`, separate from the login identifier) and per IP
    // using the same `core_security_settings` thresholds as login.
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
    /// A TOTP code or a still valid recovery code.
    pub code: String,
}

/// Disabling MFA needs the password and a valid code, so a stolen session
/// cannot simply turn it off.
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

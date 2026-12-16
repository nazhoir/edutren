//! T-244: akun layanan dan API key untuk integrasi.
//!
//! Kunci berbentuk `pk_<24 byte heksadesimal>`, hanya hash SHA-256-nya yang
//! disimpan; nilai mentah muncul sekali saat dibuat atau dirotasi. Izin mengikuti
//! `role_code` akun, dan peran yang memuat izin `manage` (admin) ditolak sehingga
//! integrasi tidak pernah mendapat hak admin.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post},
};
use chrono::{DateTime, Duration, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::middleware::{AuthContext, ContextScopeType};
use crate::permissions::{Permission, role_grants};
use crate::state::AppState;

/// Masa berlaku bawaan kunci: 1 tahun. Rotasi manual sebelum kedaluwarsa.
const DEFAULT_KEY_TTL_DAYS: i64 = 365;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/service-accounts", get(list).post(create))
        .route("/service-accounts/{id}", delete(revoke))
        .route("/service-accounts/{id}/keys", post(rotate))
}

fn sha256_hex(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn random_key() -> String {
    use ring::rand::SecureRandom as _;
    let rng = ring::rand::SystemRandom::new();
    let mut bytes = [0u8; 24];
    if rng.fill(&mut bytes).is_err() {
        // SystemRandom gagal berarti CSPRNG OS bermasalah: jangan terbitkan kunci.
        return String::new();
    }
    format!("pk_{}", hex::encode(bytes))
}

/// Satu kunci baru untuk akun layanan; nilai mentah hanya ada di respons ini.
fn issue_key() -> (String, String, String) {
    let raw = random_key();
    let prefix = raw.chars().take(10).collect::<String>();
    (raw.clone(), prefix, sha256_hex(&raw))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ServiceAccountDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub role_code: String,
    pub is_active: bool,
    pub key_prefix: Option<String>,
    pub key_expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedServiceAccountDto {
    pub account: ServiceAccountDto,
    /// Kunci mentah; tidak pernah dikembalikan lagi setelah ini.
    pub api_key: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateServiceAccountRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Peran non-admin dari `ROLE_GRANTS` (mis. `FINANCE`, `CASHIER`, `HR`).
    pub role_code: String,
    /// Masa berlaku kunci dalam hari; kosong = 365.
    #[serde(default)]
    pub expires_in_days: Option<i64>,
}

/// Identitas hasil autentikasi API key, dipakai middleware untuk membangun
/// `AuthContext`. `user_id` diganti id akun layanan agar audit menyebut
/// integrasinya, bukan pengguna manusia.
pub struct ApiKeyIdentity {
    pub account_id: Uuid,
    pub scope_type: ContextScopeType,
    pub scope_id: Uuid,
    pub role_code: String,
}

fn scope_from_auth(auth: &AuthContext) -> Result<(String, Uuid), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok((scope_type.as_str().to_string(), scope_id))
}

fn ensure_not_admin_role(role_code: &str) -> Result<(), AppError> {
    if role_grants(Some(role_code), Permission::Manage) {
        return Err(AppError::bad_request(
            "SERVICE_ACCOUNT_ROLE_NOT_ALLOWED",
            "Akun layanan tidak boleh memakai peran ber-izin admin.",
        ));
    }
    if !role_grants(Some(role_code), Permission::SelfService)
        && !Permission::ALL
            .iter()
            .any(|permission| role_grants(Some(role_code), *permission))
    {
        return Err(AppError::bad_request(
            "SERVICE_ACCOUNT_ROLE_UNKNOWN",
            "Kode peran tidak dikenal.",
        ));
    }
    Ok(())
}

const ACCOUNT_SELECT: &str = "SELECT a.id, a.code, a.name, a.description, a.role_code,
            a.is_active, a.last_used_at, a.created_at,
            (SELECT k.key_prefix FROM core_api_keys k
              WHERE k.service_account_id = a.id AND k.revoked_at IS NULL
              ORDER BY k.created_at DESC LIMIT 1) AS key_prefix,
            (SELECT k.expires_at FROM core_api_keys k
              WHERE k.service_account_id = a.id AND k.revoked_at IS NULL
              ORDER BY k.created_at DESC LIMIT 1) AS key_expires_at
       FROM core_service_accounts a";

#[derive(sqlx::FromRow)]
struct AccountListRow {
    id: Uuid,
    code: String,
    name: String,
    description: Option<String>,
    role_code: String,
    is_active: bool,
    last_used_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    key_prefix: Option<String>,
    key_expires_at: Option<DateTime<Utc>>,
}

impl From<AccountListRow> for ServiceAccountDto {
    fn from(row: AccountListRow) -> Self {
        Self {
            id: row.id,
            code: row.code,
            name: row.name,
            description: row.description,
            role_code: row.role_code,
            is_active: row.is_active,
            key_prefix: row.key_prefix,
            key_expires_at: row.key_expires_at,
            last_used_at: row.last_used_at,
            created_at: row.created_at,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/service-accounts",
    tag = "ServiceAccounts",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<ServiceAccountDto>>))
)]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ServiceAccountDto>>>, AppError> {
    crate::permissions::require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = scope_from_auth(&auth)?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, AccountListRow>(&format!(
        "{ACCOUNT_SELECT} WHERE a.scope_type = $1 AND a.scope_id = $2 ORDER BY a.code"
    ))
    .bind(&scope_type)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter().map(ServiceAccountDto::from).collect(),
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/service-accounts",
    tag = "ServiceAccounts",
    security(("bearer_auth" = [])),
    request_body = CreateServiceAccountRequest,
    responses((status = 200, body = ApiResponse<CreatedServiceAccountDto>))
)]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<CreateServiceAccountRequest>,
) -> Result<Json<ApiResponse<CreatedServiceAccountDto>>, AppError> {
    crate::permissions::require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = scope_from_auth(&auth)?;
    let name = payload.name.trim().to_string();
    if name.len() < 3 {
        return Err(AppError::bad_request(
            "SERVICE_ACCOUNT_NAME_TOO_SHORT",
            "Nama akun layanan minimal 3 karakter.",
        ));
    }
    let role_code = payload.role_code.trim().to_ascii_uppercase();
    ensure_not_admin_role(&role_code)?;

    let ttl_days = payload
        .expires_in_days
        .unwrap_or(DEFAULT_KEY_TTL_DAYS)
        .clamp(1, 730);
    let (raw, prefix, hash) = issue_key();
    if raw.is_empty() {
        return Err(AppError::Internal(
            "CSPRNG tidak tersedia untuk menerbitkan API key.".to_string(),
        ));
    }

    let account_id = Uuid::now_v7();
    let code = format!(
        "SVC-{}",
        Uuid::now_v7().simple().to_string()[..8].to_uppercase()
    );
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_service_accounts
             (id, scope_type, scope_id, code, name, description, role_code, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(account_id)
    .bind(&scope_type)
    .bind(scope_id)
    .bind(&code)
    .bind(&name)
    .bind(payload.description.as_deref())
    .bind(&role_code)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref db) if db.is_unique_violation() => AppError::conflict(
            "SERVICE_ACCOUNT_CODE_TAKEN",
            None,
            "Kode akun layanan bentrok; ulangi permintaan.",
        ),
        other => AppError::from(other),
    })?;
    let expires_at = Utc::now() + Duration::days(ttl_days);
    sqlx::query(
        "INSERT INTO core_api_keys (id, service_account_id, key_prefix, key_hash, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(account_id)
    .bind(&prefix)
    .bind(&hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_service_accounts",
            entity_id: account_id,
            action: "SERVICE_ACCOUNT_CREATED",
            before_state: None,
            // Kunci mentah tidak pernah masuk audit.
            after_state: Some(serde_json::json!({
                "code": code,
                "role_code": role_code,
                "key_prefix": prefix,
                "expires_at": expires_at,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(CreatedServiceAccountDto {
        account: ServiceAccountDto {
            id: account_id,
            code,
            name,
            description: payload.description,
            role_code,
            is_active: true,
            key_prefix: Some(prefix),
            key_expires_at: Some(expires_at),
            last_used_at: None,
            created_at: Utc::now(),
        },
        api_key: raw,
    })))
}

/// Rotasi: kunci lama langsung dicabut dan satu kunci baru diterbitkan, sehingga
/// integrasi tidak bisa memakai dua kunci sekaligus tanpa batas waktu.
#[utoipa::path(
    post,
    path = "/api/v1/service-accounts/{id}/keys",
    tag = "ServiceAccounts",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "id akun layanan")),
    responses((status = 200, body = ApiResponse<CreatedServiceAccountDto>))
)]
pub async fn rotate(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CreatedServiceAccountDto>>, AppError> {
    crate::permissions::require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = scope_from_auth(&auth)?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let account: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_service_accounts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND is_active",
    )
    .bind(id)
    .bind(&scope_type)
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if account.is_none() {
        return Err(AppError::not_found(
            "SERVICE_ACCOUNT_NOT_FOUND",
            "Akun layanan tidak ditemukan atau sudah dicabut.",
        ));
    }

    let previous: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_api_keys
         WHERE service_account_id = $1 AND revoked_at IS NULL
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE core_api_keys SET revoked_at = NOW()
         WHERE service_account_id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let (raw, prefix, hash) = issue_key();
    if raw.is_empty() {
        return Err(AppError::Internal(
            "CSPRNG tidak tersedia untuk menerbitkan API key.".to_string(),
        ));
    }
    let expires_at = Utc::now() + Duration::days(DEFAULT_KEY_TTL_DAYS);
    sqlx::query(
        "INSERT INTO core_api_keys
             (id, service_account_id, key_prefix, key_hash, expires_at, rotated_from)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(&prefix)
    .bind(&hash)
    .bind(expires_at)
    .bind(previous)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_api_keys",
            entity_id: id,
            action: "SERVICE_ACCOUNT_KEY_ROTATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "key_prefix": prefix })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let row = sqlx::query_as::<_, AccountListRow>(&format!("{ACCOUNT_SELECT} WHERE a.id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(CreatedServiceAccountDto {
        account: ServiceAccountDto::from(row),
        api_key: raw,
    })))
}

#[utoipa::path(
    delete,
    path = "/api/v1/service-accounts/{id}",
    tag = "ServiceAccounts",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "id akun layanan")),
    responses((status = 200, body = ApiResponse<bool>))
)]
pub async fn revoke(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, AppError> {
    crate::permissions::require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = scope_from_auth(&auth)?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let affected = sqlx::query(
        "UPDATE core_service_accounts
         SET is_active = FALSE, revoked_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND is_active",
    )
    .bind(id)
    .bind(&scope_type)
    .bind(scope_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::not_found(
            "SERVICE_ACCOUNT_NOT_FOUND",
            "Akun layanan tidak ditemukan atau sudah dicabut.",
        ));
    }
    sqlx::query(
        "UPDATE core_api_keys SET revoked_at = NOW()
         WHERE service_account_id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_service_accounts",
            entity_id: id,
            action: "SERVICE_ACCOUNT_REVOKED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(true)))
}

/// Autentikasi API key (`pk_...`). Kunci dicari lewat hash sehingga kebocoran
/// tabel tidak langsung memberi kunci yang bisa dipakai.
pub async fn authenticate(pool: &PgPool, raw: &str) -> Option<ApiKeyIdentity> {
    if !raw.starts_with("pk_") {
        return None;
    }
    let mut tx = crate::db::begin_system_tx(pool).await.ok()?;
    let row: Option<(Uuid, String, Uuid, String)> = sqlx::query_as(
        "SELECT a.id, a.scope_type, a.scope_id, a.role_code
         FROM core_api_keys k
         JOIN core_service_accounts a ON a.id = k.service_account_id
         WHERE k.key_hash = $1
           AND k.revoked_at IS NULL
           AND (k.expires_at IS NULL OR k.expires_at > NOW())
           AND a.is_active
           AND a.revoked_at IS NULL",
    )
    .bind(sha256_hex(raw))
    .fetch_optional(&mut *tx)
    .await
    .ok()?;
    let (account_id, scope_type, scope_id, role_code) = row?;
    // Jejak pemakaian paling banyak sekali per menit agar tidak menulis di
    // setiap permintaan.
    let _ = sqlx::query(
        "UPDATE core_api_keys SET last_used_at = NOW()
         WHERE key_hash = $1
           AND (last_used_at IS NULL OR last_used_at < NOW() - INTERVAL '1 minute')",
    )
    .bind(sha256_hex(raw))
    .execute(&mut *tx)
    .await;
    let _ = sqlx::query(
        "UPDATE core_service_accounts SET last_used_at = NOW()
         WHERE id = $1
           AND (last_used_at IS NULL OR last_used_at < NOW() - INTERVAL '1 minute')",
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await;
    let _ = tx.commit().await;
    Some(ApiKeyIdentity {
        account_id,
        scope_type: if scope_type == "FOUNDATION" {
            ContextScopeType::Foundation
        } else {
            ContextScopeType::Institution
        },
        scope_id,
        role_code,
    })
}

//! T-253: federasi lintas instance.
//!
//! Dua instance Postren bertukar dataset berbagi tanpa menyatukan database.
//! Instance pemilik data mendaftarkan peer (`fed_peers`, hanya hash kunci yang
//! disimpan) dan memberi hibah per dataset (`fed_dataset_grants`). Peer memanggil
//! `POST /api/v1/public/federation/{dataset}` dengan header peer + kunci; pemilik
//! memverifikasi kunci, mencari hibah aktif, membaca barisnya lewat read model
//! gateway inti (`postren_core::sharing::read_owner_rows`), mencatat
//! `fed_access_log`, lalu menjawab. Pencabutan hibah berlaku pada permintaan
//! berikutnya karena kebijakan selalu dibaca dari sisi pemilik.
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use postren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    sharing::{dataset_modes, read_owner_rows},
    state::AppState,
};
use postren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, DocumentPdfQrEngine};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

const PEER_ID_HEADER: &str = "x-federation-peer";
const PEER_KEY_HEADER: &str = "x-federation-key";
/// Identitas instance ini di registry peer seberang.
const PEER_ID_ENV: &str = "POSTREN_FEDERATION_PEER_ID";
/// Kunci yang kita pakai untuk memanggil peer seberang.
const PEER_KEY_ENV: &str = "POSTREN_FEDERATION_KEY";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/peers", get(list_peers).post(register_peer))
        .route("/peers/{id}/revoke", post(revoke_peer))
        .route("/peers/{id}/rotate", post(rotate_peer_key))
        .route("/grants", get(list_grants).post(upsert_grant))
        .route("/grants/{id}/revoke", post(revoke_grant))
        .route("/pull", post(pull))
}

/// Rute peer: tanpa JWT pengguna, diautentikasi kunci peer. Dipasang di
/// `/api/v1/public/federation/...` sehingga RLS dibaca lewat transaksi sistem
/// dengan predikat pemilik eksplisit dari hibah.
pub fn public_router() -> Router<AppState> {
    Router::new().route("/federation/{dataset}", post(read_for_peer))
}

fn hash_key(raw: &str) -> String {
    DocumentPdfQrEngine::sha256_hex(raw.as_bytes())
}

fn mode_rank(mode: &str) -> u8 {
    match mode {
        "READ" => 2,
        _ => 1,
    }
}

fn validate_base_url(raw: &str) -> Result<String, AppError> {
    let url = raw.trim().trim_end_matches('/');
    if (url.starts_with("https://") || url.starts_with("http://")) && url.len() > 8 {
        return Ok(url.to_string());
    }
    Err(AppError::bad_request(
        "FEDERATION_URL_INVALID",
        "Alamat instance peer harus diawali http:// atau https://.",
    ))
}

fn require_text(value: &str, code: &'static str, message: &'static str) -> Result<(), AppError> {
    if value.trim().is_empty() {
        return Err(AppError::bad_request(code, message));
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct RegisterPeerRequest {
    pub name: String,
    pub base_url: String,
    /// Kunci yang nanti dipakai peer untuk memanggil instance ini; hanya hash-nya disimpan.
    pub secret: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PeerRow {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    pub status: String,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct RotateKeyRequest {
    pub secret: String,
}

#[derive(Debug, Deserialize)]
pub struct GrantRequest {
    pub peer_id: Uuid,
    pub dataset_id: String,
    pub mode: String,
    #[serde(default)]
    pub mask_columns: Vec<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct GrantRow {
    pub id: Uuid,
    pub peer_id: Uuid,
    pub dataset_id: String,
    pub owner_scope_type: String,
    pub owner_scope_id: Uuid,
    pub mode: String,
    pub mask_columns: Vec<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_peers(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PeerRow>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let rows = sqlx::query_as::<_, PeerRow>(
        "SELECT id, name, base_url, status, last_seen_at, created_at
           FROM m_federation.fed_peers ORDER BY created_at DESC LIMIT 200",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn register_peer(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RegisterPeerRequest>,
) -> Result<Json<ApiResponse<PeerRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    require_text(
        &req.name,
        "FEDERATION_NAME_REQUIRED",
        "Nama peer wajib diisi.",
    )?;
    require_text(
        &req.secret,
        "FEDERATION_KEY_REQUIRED",
        "Kunci peer wajib diisi.",
    )?;
    let base_url = validate_base_url(&req.base_url)?;
    let id = Uuid::now_v7();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO m_federation.fed_peers (id, name, base_url, secret_hash, created_by)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(req.name.trim())
    .bind(&base_url)
    .bind(hash_key(req.secret.trim()))
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await
    .map_err(|err| match err {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "FEDERATION_PEER_EXISTS",
            Some("BR-ORG-03"),
            "Instance dengan alamat itu sudah terdaftar sebagai peer.",
        ),
        other => AppError::from(other),
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_peers",
            entity_id: id,
            action: "FED_PEER_REGISTERED",
            before_state: None,
            after_state: Some(serde_json::json!({ "base_url": base_url })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, PeerRow>(
        "SELECT id, name, base_url, status, last_seen_at, created_at FROM m_federation.fed_peers WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn revoke_peer(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        "UPDATE m_federation.fed_peers SET status = 'REVOKED', updated_at = NOW()
          WHERE id = $1 AND status = 'ACTIVE'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "FEDERATION_PEER_NOT_FOUND",
            "Peer tidak ditemukan atau sudah dicabut.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_peers",
            entity_id: id,
            action: "FED_PEER_REVOKED",
            before_state: Some(serde_json::json!({ "status": "ACTIVE" })),
            after_state: Some(serde_json::json!({ "status": "REVOKED" })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "status": "REVOKED" }),
    )))
}

pub async fn rotate_peer_key(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RotateKeyRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    require_text(
        &req.secret,
        "FEDERATION_KEY_REQUIRED",
        "Kunci peer wajib diisi.",
    )?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        "UPDATE m_federation.fed_peers SET secret_hash = $2, updated_at = NOW()
          WHERE id = $1 AND status = 'ACTIVE'",
    )
    .bind(id)
    .bind(hash_key(req.secret.trim()))
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "FEDERATION_PEER_NOT_FOUND",
            "Peer tidak ditemukan atau sudah dicabut.",
        ));
    }
    // Kunci lama langsung tidak berlaku: verifikasi selalu membandingkan hash terbaru.
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_peers",
            entity_id: id,
            action: "FED_PEER_KEY_ROTATED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "rotated": true }),
    )))
}

pub async fn list_grants(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<GrantRow>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let rows = sqlx::query_as::<_, GrantRow>(
        "SELECT id, peer_id, dataset_id, owner_scope_type, owner_scope_id, mode, mask_columns,
                status, created_at
           FROM m_federation.fed_dataset_grants ORDER BY created_at DESC LIMIT 200",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn upsert_grant(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<GrantRequest>,
) -> Result<Json<ApiResponse<GrantRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let modes = dataset_modes(&req.dataset_id).ok_or_else(|| {
        AppError::not_found(
            "FEDERATION_DATASET_UNKNOWN",
            "Dataset itu tidak dikenal gateway berbagi.",
        )
    })?;
    if !modes.contains(&req.mode.as_str()) {
        return Err(AppError::bad_request(
            "FEDERATION_MODE_INVALID",
            "Mode hibah tidak dilayani dataset tersebut.",
        ));
    }
    // Pemilik hibah selalu ruang kerja aktif token, bukan masukan badan permintaan.
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO m_federation.fed_dataset_grants
             (id, peer_id, dataset_id, owner_scope_type, owner_scope_id, mode, mask_columns, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (peer_id, dataset_id, owner_scope_type, owner_scope_id) DO UPDATE
             SET mode = EXCLUDED.mode,
                 mask_columns = EXCLUDED.mask_columns,
                 status = 'ACTIVE',
                 revoked_by = NULL,
                 revoked_at = NULL,
                 updated_at = NOW()",
    )
    .bind(id)
    .bind(req.peer_id)
    .bind(&req.dataset_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&req.mode)
    .bind(&req.mask_columns)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, GrantRow>(
        "SELECT id, peer_id, dataset_id, owner_scope_type, owner_scope_id, mode, mask_columns,
                status, created_at
           FROM m_federation.fed_dataset_grants
          WHERE peer_id = $1 AND dataset_id = $2 AND owner_scope_type = $3 AND owner_scope_id = $4",
    )
    .bind(req.peer_id)
    .bind(&req.dataset_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_dataset_grants",
            entity_id: row.id,
            action: "FED_GRANT_UPSERT",
            before_state: None,
            after_state: Some(serde_json::json!({
                "peer_id": req.peer_id,
                "dataset_id": req.dataset_id,
                "mode": req.mode,
                "mask_columns": req.mask_columns,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn revoke_grant(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        "UPDATE m_federation.fed_dataset_grants
            SET status = 'REVOKED', revoked_by = $3, revoked_at = NOW(), updated_at = NOW()
          WHERE id = $1 AND owner_scope_type = $2 AND owner_scope_id = $4 AND status = 'ACTIVE'",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(auth.user_id)
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "FEDERATION_GRANT_NOT_FOUND",
            "Hibah tidak ditemukan atau sudah dicabut.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_dataset_grants",
            entity_id: id,
            action: "FED_GRANT_REVOKED",
            before_state: Some(serde_json::json!({ "status": "ACTIVE" })),
            after_state: Some(serde_json::json!({ "status": "REVOKED" })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "status": "REVOKED" }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct PullRequest {
    pub peer_id: Uuid,
    pub dataset_id: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub mask_columns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteDataset {
    pub dataset: String,
    pub mode: String,
    pub masked_columns: Vec<String>,
    pub rows: Vec<Value>,
}

/// Amplop jawaban peer; `ApiResponse` hanya dapat diserialisasi, tidak dibaca ulang.
#[derive(Debug, Deserialize)]
struct RemoteEnvelope {
    data: RemoteDataset,
}

/// Sisi pemakai: mengambil dataset dari instance pemilik dengan kunci yang
/// dikonfigurasi lewat env (`POSTREN_FEDERATION_PEER_ID` + `POSTREN_FEDERATION_KEY`).
pub async fn pull(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PullRequest>,
) -> Result<Json<ApiResponse<RemoteDataset>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let peer = sqlx::query_as::<_, (String, String)>(
        "SELECT base_url, status FROM m_federation.fed_peers WHERE id = $1",
    )
    .bind(req.peer_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "FEDERATION_PEER_NOT_FOUND",
            "Peer tidak terdaftar di instance ini.",
        )
    })?;
    if peer.1 != "ACTIVE" {
        return Err(AppError::conflict(
            "FEDERATION_PEER_REVOKED",
            Some("BR-ORG-03"),
            "Peer sudah dicabut; daftarkan ulang sebelum mengambil data.",
        ));
    }
    let (Ok(peer_id), Ok(key)) = (std::env::var(PEER_ID_ENV), std::env::var(PEER_KEY_ENV)) else {
        return Err(AppError::bad_request(
            "FEDERATION_NOT_CONFIGURED",
            "Kunci keluar federasi belum diatur pada instance ini.",
        ));
    };

    let url = format!(
        "{}/api/v1/public/federation/{}",
        peer.0.trim_end_matches('/'),
        req.dataset_id
    );
    let mut body = serde_json::json!({ "mask_columns": req.mask_columns });
    if let Some(mode) = &req.mode {
        body["mode"] = Value::String(mode.clone());
    }
    let response = reqwest::Client::new()
        .post(&url)
        .header(PEER_ID_HEADER, peer_id)
        .header(PEER_KEY_HEADER, key)
        .json(&body)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| AppError::Internal(format!("federasi: {err}")))?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::not_found(
            "FEDERATION_NOT_GRANTED",
            "Peer tidak memberi hibah untuk dataset itu.",
        ));
    }
    if !response.status().is_success() {
        return Err(AppError::Internal(format!(
            "federasi: peer menjawab {}",
            response.status()
        )));
    }
    let payload: RemoteEnvelope = response
        .json()
        .await
        .map_err(|err| AppError::Internal(format!("federasi: jawaban tidak dikenali: {err}")))?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "fed_peers",
            entity_id: req.peer_id,
            action: "FEDERATION_PULL",
            before_state: None,
            after_state: Some(serde_json::json!({
                "dataset_id": req.dataset_id,
                "mode": payload.data.mode,
                "rows": payload.data.rows.len(),
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(payload.data)))
}

#[derive(Debug, Default, Deserialize)]
pub struct PeerReadRequest {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub mask_columns: Vec<String>,
}

#[derive(Debug, FromRow)]
struct GrantRecord {
    id: Uuid,
    owner_scope_type: String,
    owner_scope_id: Uuid,
    mode: String,
    mask_columns: Vec<String>,
}

/// Sisi pemilik data: peer tepercaya membaca dataset yang dihibahkan.
pub async fn read_for_peer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(dataset_id): Path<String>,
    request: Option<Json<PeerReadRequest>>,
) -> Result<Json<ApiResponse<RemoteDataset>>, AppError> {
    let unauthorized = || {
        AppError::unauthorized(
            "FEDERATION_UNAUTHORIZED",
            "Peer tidak dikenal atau kuncinya tidak berlaku.",
        )
    };
    let peer_id: Uuid = headers
        .get(PEER_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .ok_or_else(unauthorized)?;
    let key = headers
        .get(PEER_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or_else(unauthorized)?;
    let request = request.map(|Json(body)| body).unwrap_or_default();

    let modes = dataset_modes(&dataset_id).ok_or_else(|| {
        AppError::not_found(
            "FEDERATION_DATASET_UNKNOWN",
            "Dataset itu tidak dikenal gateway berbagi.",
        )
    })?;

    let mut tx = begin_system_tx(&state.pool).await?;
    let secret_hash: String = sqlx::query_scalar(
        "SELECT secret_hash FROM m_federation.fed_peers WHERE id = $1 AND status = 'ACTIVE'",
    )
    .bind(peer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(unauthorized)?;
    if hash_key(key) != secret_hash {
        return Err(unauthorized());
    }

    let grants = sqlx::query_as::<_, GrantRecord>(
        "SELECT id, owner_scope_type, owner_scope_id, mode, mask_columns
           FROM m_federation.fed_dataset_grants
          WHERE peer_id = $1 AND dataset_id = $2 AND status = 'ACTIVE'",
    )
    .bind(peer_id)
    .bind(&dataset_id)
    .fetch_all(&mut *tx)
    .await?;

    let not_granted = || {
        AppError::not_found(
            "FEDERATION_NOT_GRANTED",
            "Peer tidak memberi hibah untuk dataset itu.",
        )
    };
    let (grant, mode) = match request.mode.as_deref() {
        Some(requested) => {
            let grant = grants
                .iter()
                .filter(|grant| mode_rank(&grant.mode) >= mode_rank(requested))
                .min_by_key(|grant| mode_rank(&grant.mode))
                .ok_or_else(not_granted)?;
            (grant, requested.to_string())
        }
        None => {
            let grant = grants
                .iter()
                .max_by_key(|grant| mode_rank(&grant.mode))
                .ok_or_else(not_granted)?;
            (grant, grant.mode.clone())
        }
    };
    if !modes.contains(&mode.as_str()) {
        return Err(AppError::bad_request(
            "FEDERATION_MODE_INVALID",
            "Mode yang diminta tidak dilayani dataset tersebut.",
        ));
    }
    let mask_columns = if request.mask_columns.is_empty() {
        grant.mask_columns.clone()
    } else {
        request.mask_columns.clone()
    };

    let (masked_columns, rows) = read_owner_rows(
        &mut tx,
        &dataset_id,
        &grant.owner_scope_type,
        grant.owner_scope_id,
        &mode,
        mask_columns,
        None,
    )
    .await?;

    sqlx::query(
        "INSERT INTO m_federation.fed_access_log
             (id, peer_id, grant_id, dataset_id, owner_scope_type, owner_scope_id, mode,
              row_count, masked_columns)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(Uuid::now_v7())
    .bind(peer_id)
    .bind(grant.id)
    .bind(&dataset_id)
    .bind(&grant.owner_scope_type)
    .bind(grant.owner_scope_id)
    .bind(&mode)
    .bind(rows.len() as i32)
    .bind(&masked_columns)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE m_federation.fed_peers SET last_seen_at = NOW() WHERE id = $1")
        .bind(peer_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(RemoteDataset {
        dataset: dataset_id,
        mode,
        masked_columns,
        rows,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_hash_is_sha256_hex() {
        assert_eq!(hash_key("kunci").len(), 64);
        assert_ne!(hash_key("kunci"), hash_key("kunci lain"));
    }

    #[test]
    fn base_url_must_be_http() {
        assert!(validate_base_url("https://yayasan.example/").is_ok());
        assert!(validate_base_url("yayasan.example").is_err());
    }

    #[test]
    fn read_is_wider_than_aggregate() {
        assert!(mode_rank("READ") > mode_rank("AGGREGATE"));
    }
}

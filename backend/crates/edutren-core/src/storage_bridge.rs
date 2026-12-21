//! Instance-level S3-compatible object storage configuration & bridge client.
//!
//! Supported modes (`storage_backend`):
//! - `local`: filesystem `EDUTREN_PRIVATE_STORAGE_DIR` (default)
//! - `s3`: customer's own S3-compatible bucket (AWS S3, Cloudflare R2, MinIO, Wasabi, etc.)
//! - `edutren_bridge`: Edutren managed Object Storage hosted on `edutren-website` (default free quota 1 GB)
//!
//! Secrets are encrypted at rest with AES-256-GCM derived from `JWT_ACCESS_SECRET` and are never
//! returned in plaintext to clients.

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use base64::Engine;
use chrono::Utc;
use edutren_shared::{ApiResponse, AppError};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    digest, hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{license_console, middleware::AuthContext, state::AppState};

pub const CONFIG_KEY: &str = "storage";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/storage", get(get_config).put(put_config))
        .route("/storage/usage", get(get_usage))
        .route("/storage/test", post(test_storage))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePublicConfig {
    /// `local`, `s3`, or `edutren_bridge`.
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub bucket: String,
    #[serde(default)]
    pub access_key: String,
    /// `path` (MinIO / R2 default) or `virtual` (AWS S3).
    #[serde(default = "default_url_style")]
    pub url_style: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub has_secret_key: bool,
}

fn default_mode() -> String {
    "local".to_string()
}

fn default_url_style() -> String {
    "path".to_string()
}

impl Default for StoragePublicConfig {
    fn default() -> Self {
        Self {
            mode: default_mode(),
            endpoint: String::new(),
            region: "auto".to_string(),
            bucket: String::new(),
            access_key: String::new(),
            url_style: default_url_style(),
            prefix: "edutren".to_string(),
            has_secret_key: false,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateStorageRequest {
    pub mode: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub bucket: String,
    #[serde(default)]
    pub access_key: String,
    #[serde(default)]
    pub secret_key: Option<String>,
    #[serde(default)]
    pub url_style: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
}

pub(crate) fn derive_cipher_key(secret: &str, label: &[u8]) -> LessSafeKey {
    let mut ctx = digest::Context::new(&digest::SHA256);
    ctx.update(label);
    ctx.update(secret.as_bytes());
    let d = ctx.finish();
    let unbound = UnboundKey::new(&AES_256_GCM, d.as_ref()).expect("AES-256 key");
    LessSafeKey::new(unbound)
}

pub(crate) fn encrypt_secret(
    master: &str,
    label: &[u8],
    plaintext: &str,
) -> Result<String, AppError> {
    let key = derive_cipher_key(master, label);
    let mut nonce_bytes = [0u8; 12];
    SystemRandom::new()
        .fill(&mut nonce_bytes)
        .map_err(|_| AppError::Internal("Gagal membuat nonce enkripsi.".to_string()))?;
    let mut in_out = plaintext.as_bytes().to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::empty(),
        &mut in_out,
    )
    .map_err(|_| AppError::Internal("Gagal mengenkripsi rahasia.".to_string()))?;
    let mut packed = nonce_bytes.to_vec();
    packed.extend_from_slice(&in_out);
    Ok(base64::engine::general_purpose::STANDARD.encode(packed))
}

pub(crate) fn decrypt_secret(
    master: &str,
    label: &[u8],
    encoded: &str,
) -> Result<String, AppError> {
    let packed = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|_| AppError::Internal("Data rahasia terenkripsi tidak valid.".to_string()))?;
    if packed.len() < 13 {
        return Err(AppError::Internal(
            "Data rahasia terenkripsi terpotong.".to_string(),
        ));
    }
    let (nonce_bytes, ct) = packed.split_at(12);
    let mut nonce_arr = [0u8; 12];
    nonce_arr.copy_from_slice(nonce_bytes);
    let mut in_out = ct.to_vec();
    let key = derive_cipher_key(master, label);
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_arr),
            Aad::empty(),
            &mut in_out,
        )
        .map_err(|_| AppError::Internal("Gagal mendekripsi rahasia konfigurasi.".to_string()))?;
    String::from_utf8(plain.to_vec())
        .map_err(|_| AppError::Internal("Isi rahasia bukan UTF-8 valid.".to_string()))
}

pub async fn load_config(
    state: &AppState,
) -> Result<(StoragePublicConfig, Option<String>), AppError> {
    let row: Option<(Value, Option<String>)> =
        sqlx::query_as("SELECT value, secret_enc FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY)
            .fetch_optional(&state.pool)
            .await?;
    let Some((val, secret_enc)) = row else {
        return Ok((StoragePublicConfig::default(), None));
    };
    let mut cfg: StoragePublicConfig = serde_json::from_value(val).unwrap_or_default();
    let secret = secret_enc.as_deref().and_then(|enc| {
        decrypt_secret(
            &state.config.jwt_access_secret,
            b"edutren-storage-cfg:",
            enc,
        )
        .ok()
    });
    cfg.has_secret_key = secret.is_some();
    Ok((cfg, secret))
}

async fn get_config(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<StoragePublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let (cfg, _) = load_config(&state).await?;
    Ok(Json(ApiResponse::new(cfg)))
}

async fn put_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateStorageRequest>,
) -> Result<Json<ApiResponse<StoragePublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let mode = req.mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "local" | "s3" | "edutren_bridge") {
        return Err(AppError::bad_request(
            "STORAGE_MODE_INVALID",
            "Mode penyimpanan harus local, s3, atau edutren_bridge.",
        ));
    }
    let (_, old_secret) = load_config(&state).await?;
    let next_secret = match req
        .secret_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(s.to_string()),
        None => old_secret,
    };
    if mode == "s3"
        && (req.endpoint.trim().is_empty()
            || req.bucket.trim().is_empty()
            || req.access_key.trim().is_empty()
            || next_secret.is_none())
    {
        return Err(AppError::bad_request(
            "S3_CONFIG_INCOMPLETE",
            "Mode S3 membutuhkan endpoint, bucket, access key, dan secret key.",
        ));
    }
    let cfg = StoragePublicConfig {
        mode,
        endpoint: req.endpoint.trim().trim_end_matches('/').to_string(),
        region: if req.region.trim().is_empty() {
            "auto".to_string()
        } else {
            req.region.trim().to_string()
        },
        bucket: req.bucket.trim().to_string(),
        access_key: req.access_key.trim().to_string(),
        url_style: match req
            .url_style
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("virtual") => "virtual".to_string(),
            _ => "path".to_string(),
        },
        prefix: req
            .prefix
            .as_deref()
            .unwrap_or("edutren")
            .trim()
            .trim_matches('/')
            .to_string(),
        has_secret_key: next_secret.is_some(),
    };
    let secret_enc = match next_secret.as_deref() {
        Some(s) => Some(encrypt_secret(
            &state.config.jwt_access_secret,
            b"edutren-storage-cfg:",
            s,
        )?),
        None => None,
    };
    sqlx::query(
        "INSERT INTO core_platform_config (key, value, secret_enc, updated_at)
         VALUES ($1, $2, $3, NOW())
         ON CONFLICT (key) DO UPDATE SET
            value = EXCLUDED.value,
            secret_enc = EXCLUDED.secret_enc,
            updated_at = NOW()",
    )
    .bind(CONFIG_KEY)
    .bind(serde_json::to_value(&cfg).unwrap_or_else(|_| json!({})))
    .bind(secret_enc)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(cfg)))
}

/* ---------- Pure AWS SigV4 S3 Client (ring::hmac) ---------- */

fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let k = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&k, msg).as_ref().to_vec()
}

/// Derives a deterministic, unguessable verification token using HMAC-SHA256.
pub fn site_dns_token(secret: &str, website_id: uuid::Uuid) -> String {
    let tag = hmac_sha256(
        secret.as_bytes(),
        format!("edutren-site:{website_id}").as_bytes(),
    );
    format!("edutren-site-{}", hex::encode(&tag[..12]))
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(digest::digest(&digest::SHA256, bytes).as_ref())
}

fn s3_encode_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn s3_encode_path(path: &str) -> String {
    path.split('/')
        .map(s3_encode_segment)
        .collect::<Vec<_>>()
        .join("/")
}

fn validate_s3_endpoint(raw: &str) -> Result<reqwest::Url, AppError> {
    let parsed = reqwest::Url::parse(raw).map_err(|_| {
        AppError::bad_request("S3_ENDPOINT_INVALID", "Format endpoint S3 tidak valid.")
    })?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(AppError::bad_request(
            "S3_ENDPOINT_INVALID",
            "Endpoint S3 harus diawali http:// atau https://",
        ));
    }
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    if unbracketed.is_empty()
        || unbracketed == "metadata.google.internal"
        || unbracketed == "169.254.169.254"
    {
        return Err(AppError::bad_request(
            "S3_ENDPOINT_BLOCKED",
            "Host endpoint S3 tidak diizinkan.",
        ));
    }
    if let Ok(ip) = unbracketed.parse::<std::net::IpAddr>() {
        let blocked = match ip {
            std::net::IpAddr::V4(v4) => v4.is_link_local() || v4.is_unspecified(),
            std::net::IpAddr::V6(v6) => {
                if let Some(mapped) = v6.to_ipv4_mapped() {
                    mapped.is_link_local() || mapped.is_unspecified()
                } else {
                    v6.is_unspecified() || (v6.segments()[0] & 0xffc0) == 0xfe80
                }
            }
        };
        if blocked {
            return Err(AppError::bad_request(
                "S3_ENDPOINT_BLOCKED",
                "Alamat IP metadata/link-local tidak diizinkan untuk endpoint S3.",
            ));
        }
    }
    Ok(parsed)
}

fn s3_url_and_host(
    cfg: &StoragePublicConfig,
    key: &str,
) -> Result<(String, String, String), AppError> {
    let parsed = validate_s3_endpoint(cfg.endpoint.trim_end_matches('/'))?;
    let bucket = cfg.bucket.trim();
    if bucket.is_empty()
        || !bucket
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
    {
        return Err(AppError::bad_request(
            "S3_BUCKET_INVALID",
            "Nama bucket S3 tidak valid.",
        ));
    }
    if !cfg
        .region
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(AppError::bad_request(
            "S3_REGION_INVALID",
            "Region S3 tidak valid.",
        ));
    }
    let scheme = parsed.scheme();
    let host_only = parsed.host_str().unwrap_or("");
    let port_suffix = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
    let base_path = parsed.path().trim_end_matches('/');
    let encoded_key = s3_encode_path(key.trim_start_matches('/'));
    if cfg.url_style == "virtual" {
        let vhost = format!("{bucket}.{host_only}");
        let host_hdr = format!("{vhost}{port_suffix}");
        let uri = format!("{base_path}/{encoded_key}");
        Ok((format!("{scheme}://{host_hdr}{uri}"), host_hdr, uri))
    } else {
        let host_hdr = format!("{host_only}{port_suffix}");
        let uri = format!("{base_path}/{bucket}/{encoded_key}");
        Ok((format!("{scheme}://{host_hdr}{uri}"), host_hdr, uri))
    }
}

pub(crate) fn bridge_http_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("HTTP client bridge")
    })
}

async fn s3_signed_request(
    cfg: &StoragePublicConfig,
    secret_key: &str,
    method: reqwest::Method,
    key: &str,
    content_type: Option<&str>,
    body: Vec<u8>,
) -> Result<reqwest::Response, AppError> {
    let (url, host, canonical_uri) = s3_url_and_host(cfg, key)?;
    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = sha256_hex(&body);
    let canonical_headers =
        format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "{}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}",
        method.as_str()
    );
    let scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let k_date = hmac_sha256(
        format!("AWS4{secret_key}").as_bytes(),
        date_stamp.as_bytes(),
    );
    let k_region = hmac_sha256(&k_date, cfg.region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let sig = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));
    let auth = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={sig}",
        cfg.access_key
    );

    let client = bridge_http_client();
    let mut req = client
        .request(method, &url)
        .timeout(std::time::Duration::from_secs(30))
        .header("host", &host)
        .header("x-amz-date", &amz_date)
        .header("x-amz-content-sha256", &payload_hash)
        .header("authorization", auth);
    if let Some(ct) = content_type {
        req = req.header("content-type", ct);
    }
    if !body.is_empty() {
        req = req.body(body);
    }
    req.send()
        .await
        .map_err(|e| AppError::Internal(format!("Permintaan S3 gagal: {e}")))
}

/* ---------- License Token Helper for `edutren-website` Bridges ---------- */

pub(crate) async fn bridge_credentials_for(
    state: &AppState,
    scope_type: Option<&str>,
    scope_id: Option<uuid::Uuid>,
) -> Result<(String, String, String), AppError> {
    let activate_url = state
        .config
        .license_activate_url
        .as_deref()
        .ok_or_else(|| {
            AppError::service_unavailable(
                "BRIDGE_URL_MISSING",
                "URL layanan lisensi belum dikonfigurasi.",
            )
        })?;
    let origin = license_console::console_api_origin(activate_url).ok_or_else(|| {
        AppError::service_unavailable("BRIDGE_URL_INVALID", "URL layanan lisensi tidak valid.")
    })?;
    let installation_id = license_console::installation_id(
        &state.pool,
        state.config.license_installation_id.as_deref(),
    )
    .await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let mut token: Option<String> = None;

    if let (Some(st), Some(sid)) = (scope_type, scope_id) {
        if st == "FOUNDATION" {
            token = sqlx::query_scalar(
                "SELECT edutren_license_token FROM core_foundations
                 WHERE id = $1 AND deleted_at IS NULL AND edutren_license_token IS NOT NULL
                   AND length(edutren_license_token) >= 8",
            )
            .bind(sid)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
        } else {
            token = sqlx::query_scalar(
                "SELECT edutren_license_token FROM core_institutions
                 WHERE id = $1 AND deleted_at IS NULL AND edutren_license_token IS NOT NULL
                   AND length(edutren_license_token) >= 8",
            )
            .bind(sid)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
            if token.is_none() {
                token = sqlx::query_scalar(
                    "SELECT f.edutren_license_token
                     FROM core_institutions i
                     JOIN core_foundations f ON f.id = i.foundation_id
                     WHERE i.id = $1 AND i.deleted_at IS NULL AND f.deleted_at IS NULL
                       AND f.edutren_license_token IS NOT NULL
                       AND length(f.edutren_license_token) >= 8",
                )
                .bind(sid)
                .fetch_optional(&mut *tx)
                .await?
                .flatten();
            }
        }
    }

    if token.is_none() && scope_type.is_none() {
        token = sqlx::query_scalar(
            "SELECT edutren_license_token FROM core_foundations
             WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL AND length(edutren_license_token) >= 8
             ORDER BY created_at LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        if token.is_none() {
            token = sqlx::query_scalar(
                "SELECT edutren_license_token FROM core_institutions
                 WHERE deleted_at IS NULL AND edutren_license_token IS NOT NULL AND length(edutren_license_token) >= 8
                 ORDER BY created_at LIMIT 1",
            )
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
        }
    }
    tx.commit().await?;
    let token = token.ok_or_else(|| {
        AppError::service_unavailable(
            "BRIDGE_TOKEN_MISSING",
            "Belum ada token lisensi aktif pada ruang kerja ini.",
        )
    })?;
    Ok((origin, token, installation_id))
}

pub(crate) async fn bridge_credentials(
    state: &AppState,
) -> Result<(String, String, String), AppError> {
    bridge_credentials_for(state, None, None).await
}

/* ---------- Public Upload / Download / Delete Dispatch ---------- */

pub async fn put_object(
    state: &AppState,
    scope_type: &str,
    scope_id: &str,
    storage_key: &str,
    file_name: &str,
    mime_type: &str,
    bytes: &[u8],
) -> Result<(String, Option<String>), AppError> {
    let (cfg, secret) = load_config(state).await?;
    match cfg.mode.as_str() {
        "s3" => {
            let secret =
                secret.ok_or_else(|| AppError::Internal("Secret key S3 belum tersedia.".into()))?;
            let full_key = if cfg.prefix.is_empty() {
                storage_key.to_string()
            } else {
                format!("{}/{storage_key}", cfg.prefix)
            };
            let res = s3_signed_request(
                &cfg,
                &secret,
                reqwest::Method::PUT,
                &full_key,
                Some(mime_type),
                bytes.to_vec(),
            )
            .await?;
            if !res.status().is_success() {
                return Err(AppError::Internal(format!(
                    "Unggah S3 gagal (HTTP {}).",
                    res.status().as_u16()
                )));
            }
            Ok(("s3".to_string(), Some(full_key)))
        }
        "edutren_bridge" => {
            let sid = uuid::Uuid::parse_str(scope_id).ok();
            let (origin, token, inst_id) =
                bridge_credentials_for(state, Some(scope_type), sid).await?;
            let client = bridge_http_client();
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            let res = client
                .post(format!("{origin}/v1/bridge/storage/upload"))
                .timeout(std::time::Duration::from_secs(30))
                .header("x-edutren-license-token", token)
                .header("x-edutren-installation-id", inst_id)
                .json(&json!({
                    "scope_type": scope_type,
                    "scope_id": scope_id,
                    "file_name": file_name,
                    "mime_type": mime_type,
                    "content_base64": b64,
                }))
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("Layanan Object Storage gagal dihubungi: {e}"))
                })?;
            let status = res.status();
            let body: Value = res.json().await.unwrap_or_else(|_| json!({}));
            if !status.is_success() {
                return Err(AppError::Internal(
                    body["error"]["message"]
                        .as_str()
                        .or_else(|| body["message"].as_str())
                        .unwrap_or("Unggah ke Object Storage Edutren gagal.")
                        .to_string(),
                ));
            }
            let obj_id = body["id"].as_str().ok_or_else(|| {
                AppError::Internal("Respons Object Storage tidak memuat ID objek.".into())
            })?;
            Ok(("edutren_bridge".to_string(), Some(obj_id.to_string())))
        }
        _ => Ok(("local".to_string(), None)),
    }
}

pub async fn delete_object(
    state: &AppState,
    backend: &str,
    external_key: &str,
    scope_type: Option<&str>,
    scope_id: Option<uuid::Uuid>,
) -> Result<(), AppError> {
    match backend {
        "s3" => {
            let (cfg, secret) = load_config(state).await?;
            let Some(secret) = secret else {
                return Ok(());
            };
            let res = s3_signed_request(
                &cfg,
                &secret,
                reqwest::Method::DELETE,
                external_key,
                None,
                Vec::new(),
            )
            .await?;
            if !res.status().is_success() && res.status() != reqwest::StatusCode::NOT_FOUND {
                tracing::warn!(status = res.status().as_u16(), "S3 delete cleanup failed");
            }
            Ok(())
        }
        "edutren_bridge" => {
            let (origin, token, inst_id) =
                bridge_credentials_for(state, scope_type, scope_id).await?;
            let client = bridge_http_client();
            let res = client
                .delete(format!("{origin}/v1/bridge/storage/{external_key}"))
                .timeout(std::time::Duration::from_secs(15))
                .header("x-edutren-license-token", token)
                .header("x-edutren-installation-id", inst_id)
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("Gagal menghapus berkas Object Storage: {e}"))
                })?;
            if !res.status().is_success() && res.status() != reqwest::StatusCode::NOT_FOUND {
                tracing::warn!(
                    status = res.status().as_u16(),
                    "Object Storage bridge delete cleanup failed"
                );
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub async fn get_object(
    state: &AppState,
    backend: &str,
    external_key: &str,
) -> Result<Vec<u8>, AppError> {
    match backend {
        "s3" => {
            let (cfg, secret) = load_config(state).await?;
            let secret =
                secret.ok_or_else(|| AppError::Internal("Secret key S3 belum tersedia.".into()))?;
            let res = s3_signed_request(
                &cfg,
                &secret,
                reqwest::Method::GET,
                external_key,
                None,
                Vec::new(),
            )
            .await?;
            if !res.status().is_success() {
                return Err(AppError::not_found(
                    "FILE_NOT_FOUND",
                    "Berkas S3 tidak ditemukan.",
                ));
            }
            Ok(res
                .bytes()
                .await
                .map_err(|e| AppError::Internal(format!("Gagal membaca berkas S3: {e}")))?
                .to_vec())
        }
        "edutren_bridge" => {
            let (origin, token, inst_id) = bridge_credentials(state).await?;
            let client = bridge_http_client();
            let res = client
                .get(format!("{origin}/v1/bridge/storage/{external_key}"))
                .timeout(std::time::Duration::from_secs(30))
                .header("x-edutren-license-token", token)
                .header("x-edutren-installation-id", inst_id)
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("Gagal mengambil berkas Object Storage: {e}"))
                })?;
            if !res.status().is_success() {
                return Err(AppError::not_found(
                    "FILE_NOT_FOUND",
                    "Berkas di Object Storage tidak ditemukan.",
                ));
            }
            Ok(res
                .bytes()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("Gagal membaca respons Object Storage: {e}"))
                })?
                .to_vec())
        }
        _ => Err(AppError::not_found(
            "FILE_NOT_FOUND",
            "Backend berkas tidak dikenal.",
        )),
    }
}

async fn get_usage(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    auth.require_superadmin()?;
    let (cfg, _) = load_config(&state).await?;
    if cfg.mode == "edutren_bridge" {
        let (origin, token, inst_id) = bridge_credentials_for(&state, None, None).await?;
        let client = bridge_http_client();
        let res = client
            .get(format!("{origin}/v1/bridge/storage/usage"))
            .timeout(std::time::Duration::from_secs(12))
            .header("x-edutren-license-token", token)
            .header("x-edutren-installation-id", inst_id)
            .send()
            .await
            .map_err(|e| {
                AppError::service_unavailable(
                    "BRIDGE_UNREACHABLE",
                    format!("Layanan Object Storage tidak terjangkau: {e}"),
                )
            })?;
        let status = res.status();
        let body: Value = res.json().await.unwrap_or_else(|_| json!({}));
        if !status.is_success() {
            return Err(AppError::service_unavailable(
                "BRIDGE_USAGE_FAILED",
                body["error"]["message"]
                    .as_str()
                    .or_else(|| body["message"].as_str())
                    .unwrap_or("Gagal membaca kuota Object Storage."),
            ));
        }
        return Ok(Json(ApiResponse::new(body)));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let (used_bytes, file_count): (i64, i64) = sqlx::query_as(
        "SELECT coalesce(sum(size_bytes), 0)::bigint, count(*)::bigint FROM core_private_files",
    )
    .fetch_one(&mut *tx)
    .await?;
    let _ = tx.commit().await;
    Ok(Json(ApiResponse::new(json!({
        "backend": cfg.mode,
        "used_bytes": used_bytes,
        "quota_bytes": null,
        "file_count": file_count,
    }))))
}

async fn test_storage(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    auth.require_superadmin()?;
    let (cfg, secret) = load_config(&state).await?;
    match cfg.mode.as_str() {
        "local" => Ok(Json(ApiResponse::new(json!({
            "ok": true,
            "mode": "local",
            "message": format!("Penyimpanan lokal aktif di {}.", state.config.private_storage_dir.display()),
        })))),
        "s3" => {
            let secret = secret.ok_or_else(|| {
                AppError::bad_request("S3_SECRET_MISSING", "Secret key S3 belum disimpan.")
            })?;
            let probe_key = format!("{}/_edutren_probe.txt", cfg.prefix.trim_matches('/'));
            let put = s3_signed_request(
                &cfg,
                &secret,
                reqwest::Method::PUT,
                &probe_key,
                Some("text/plain"),
                b"ok".to_vec(),
            )
            .await?;
            if !put.status().is_success() {
                return Err(AppError::bad_request(
                    "S3_TEST_FAILED",
                    format!(
                        "Uji unggah S3 gagal (HTTP {}). Periksa endpoint, region, bucket, dan kunci.",
                        put.status().as_u16()
                    ),
                ));
            }
            let _ = s3_signed_request(
                &cfg,
                &secret,
                reqwest::Method::DELETE,
                &probe_key,
                None,
                Vec::new(),
            )
            .await;
            Ok(Json(ApiResponse::new(json!({
                "ok": true,
                "mode": "s3",
                "message": "Koneksi tulis & hapus ke bucket S3-compatible berhasil.",
            }))))
        }
        "edutren_bridge" => {
            let (origin, token, inst_id) = bridge_credentials(&state).await?;
            let client = bridge_http_client();
            let res = client
                .get(format!("{origin}/v1/bridge/storage/usage"))
                .timeout(std::time::Duration::from_secs(12))
                .header("x-edutren-license-token", token)
                .header("x-edutren-installation-id", inst_id)
                .send()
                .await
                .map_err(|e| {
                    AppError::service_unavailable(
                        "BRIDGE_UNREACHABLE",
                        format!("Layanan Object Storage tidak terjangkau: {e}"),
                    )
                })?;
            if !res.status().is_success() {
                return Err(AppError::bad_request(
                    "BRIDGE_TEST_FAILED",
                    format!(
                        "Layanan Object Storage membalas HTTP {}.",
                        res.status().as_u16()
                    ),
                ));
            }
            Ok(Json(ApiResponse::new(json!({
                "ok": true,
                "mode": "edutren_bridge",
                "message": "Object Storage Edutren terhubung.",
            }))))
        }
        _ => Ok(Json(ApiResponse::new(json!({ "ok": false })))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_s3_endpoint_blocks_metadata_and_link_local() {
        assert!(validate_s3_endpoint("https://s3.ap-southeast-1.amazonaws.com").is_ok());
        assert!(validate_s3_endpoint("https://account.r2.cloudflarestorage.com").is_ok());
        assert!(validate_s3_endpoint("http://169.254.169.254/latest/meta-data").is_err());
        assert!(
            validate_s3_endpoint("http://metadata.google.internal/computeMetadata/v1").is_err()
        );
        assert!(validate_s3_endpoint("http://[fe80::1]/bucket").is_err());
        assert!(validate_s3_endpoint("http://[::ffff:169.254.169.254]/bucket").is_err());
        assert!(validate_s3_endpoint("file:///etc/passwd").is_err());
    }

    #[test]
    fn site_dns_token_is_hmac_deterministic_and_unique_per_id() {
        let id1 = uuid::Uuid::nil();
        let id2 = uuid::Uuid::from_u128(1);
        let t1 = site_dns_token("super-secret-key", id1);
        let t2 = site_dns_token("super-secret-key", id1);
        let t3 = site_dns_token("super-secret-key", id2);
        let t4 = site_dns_token("other-secret-key", id1);
        assert_eq!(t1, t2);
        assert_ne!(t1, t3);
        assert_ne!(t1, t4);
        assert!(t1.starts_with("edutren-site-"));
    }
}

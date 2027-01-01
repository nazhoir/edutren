// Neo Feeder PDDIKTI / EMIS Pendis connector (FR-PT-01): encrypted config,
// local UUID <-> PDDIKTI mapping, per-row pre-flight, and a job queue.
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/configs", get(list_configs).post(create_config))
        .route("/mappings", get(list_mappings).post(create_mapping))
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/csv", post(create_job_csv))
        .route("/jobs/{id}/dispatch", post(dispatch_job))
        .route("/jobs/{id}", get(get_job))
}

const ENTITIES: &[&str] = &[
    "MAHASISWA",
    "DOSEN",
    "PRODI",
    "MATA_KULIAH",
    "KELAS",
    "NILAI",
    "AKTIVITAS",
    "EMIS_SISWA",
    "EMIS_PEGAWAI",
    "EMIS_ROMBEL",
];

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(value: &str) -> Option<Vec<u8>> {
    if !value.len().is_multiple_of(2) {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(value.get(i..i + 2)?, 16).ok())
        .collect()
}

fn cipher(secret: &str) -> Result<Aes256Gcm, AppError> {
    let key = Sha256::digest(secret.as_bytes());
    Aes256Gcm::new_from_slice(&key).map_err(|_| AppError::BadRequest {
        code: "PDDIKTI_CIPHER_FAILED",
        message: "Kunci enkripsi tidak valid.".to_string(),
    })
}

/// The 12-byte nonce is taken from a UUIDv7 so it is unique per token save.
pub fn encrypt_token(secret: &str, token: &str) -> Result<String, AppError> {
    let cipher = cipher(secret)?;
    let nonce_bytes = Uuid::now_v7().into_bytes();
    let nonce = Nonce::from_slice(&nonce_bytes[..12]);
    let sealed = cipher
        .encrypt(
            nonce,
            Payload {
                msg: token.as_bytes(),
                aad: b"pddikti-bridge-token",
            },
        )
        .map_err(|_| AppError::BadRequest {
            code: "PDDIKTI_CIPHER_FAILED",
            message: "Token gagal dienkripsi.".to_string(),
        })?;
    let mut packed = nonce_bytes[..12].to_vec();
    packed.extend_from_slice(&sealed);
    Ok(hex_encode(&packed))
}

pub fn decrypt_token(secret: &str, packed: &str) -> Result<String, AppError> {
    let bytes = hex_decode(packed).ok_or_else(|| AppError::BadRequest {
        code: "PDDIKTI_CIPHER_FAILED",
        message: "Ciphertext token rusak.".to_string(),
    })?;
    if bytes.len() < 13 {
        return Err(AppError::BadRequest {
            code: "PDDIKTI_CIPHER_FAILED",
            message: "Ciphertext token terlalu pendek.".to_string(),
        });
    }
    let cipher = cipher(secret)?;
    let (nonce, sealed) = bytes.split_at(12);
    let clear = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: sealed,
                aad: b"pddikti-bridge-token",
            },
        )
        .map_err(|_| AppError::BadRequest {
            code: "PDDIKTI_CIPHER_FAILED",
            message: "Token gagal didekripsi.".to_string(),
        })?;
    String::from_utf8(clear).map_err(|_| AppError::BadRequest {
        code: "PDDIKTI_CIPHER_FAILED",
        message: "Token bukan UTF-8.".to_string(),
    })
}

/// Pre-flight: every row must be a non-empty JSON object.
pub fn preflight_rows(rows: &[Value]) -> Vec<Value> {
    rows.iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let valid = row.as_object().is_some_and(|obj| !obj.is_empty());
            (!valid).then(|| json!({ "row": index + 1, "error": "Baris kosong atau bukan objek." }))
        })
        .collect()
}

/// Excel/CSV fallback: the first row is the header, the column count must be consistent.
pub fn parse_csv(text: &str) -> Result<Vec<Value>, Vec<Value>> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(header) = lines.next() else {
        return Err(vec![json!({ "row": 0, "error": "CSV kosong." })]);
    };
    let columns: Vec<&str> = header.split(',').map(str::trim).collect();
    if columns.iter().any(|column| column.is_empty()) {
        return Err(vec![
            json!({ "row": 1, "error": "Header memiliki kolom kosong." }),
        ]);
    }
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (index, line) in lines.enumerate() {
        let values: Vec<&str> = line.split(',').map(str::trim).collect();
        if values.len() != columns.len() {
            errors.push(json!({
                "row": index + 2,
                "error": format!("Jumlah kolom {} != header {}", values.len(), columns.len())
            }));
            continue;
        }
        let mut obj = serde_json::Map::new();
        for (column, value) in columns.iter().zip(values) {
            obj.insert((*column).to_string(), Value::String(value.to_string()));
        }
        rows.push(Value::Object(obj));
    }
    if errors.is_empty() {
        Ok(rows)
    } else {
        Err(errors)
    }
}

async fn config_in_scope(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM m_pddikti_connector.pddikti_sync_configs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(found.is_some())
}

#[derive(Debug, Deserialize)]
pub struct CreateConfigRequest {
    pub entity: String,
    pub endpoint_url: String,
    /// The form names it after its column; the token itself is stored encrypted.
    #[serde(alias = "bridge_token_ciphertext")]
    pub bridge_token: String,
    pub feeder_mode: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ConfigRow {
    pub id: Uuid,
    pub entity: String,
    pub endpoint_url: String,
    pub feeder_mode: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

const CONFIG_COLUMNS: &str = "id, entity, endpoint_url, feeder_mode, is_active, created_at";

pub async fn list_configs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ConfigRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {CONFIG_COLUMNS} FROM m_pddikti_connector.pddikti_sync_configs
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY entity"
    );
    let rows = sqlx::query_as::<_, ConfigRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateConfigRequest>,
) -> Result<Json<ApiResponse<ConfigRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let entity = allowed(
        &req.entity,
        ENTITIES,
        "entity",
        "PDDIKTI_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let endpoint_url = clean_text(&req.endpoint_url, 300).ok_or_else(|| {
        invalid(
            "endpoint_url",
            "PDDIKTI_URL_INVALID",
            Some("FR-PT-01"),
            "Endpoint wajib diisi, maksimal 300 karakter.",
            &req.endpoint_url,
        )
    })?;
    // SSRF guard (F1.10): HTTPS, no credentials, no internal IP literal; DNS is
    // re-checked and pinned on every dispatch.
    edutren_core::outbound::check_url_shape(&endpoint_url)?;
    let token = clean_text(&req.bridge_token, 400).ok_or_else(|| {
        invalid(
            "bridge_token",
            "PDDIKTI_TOKEN_INVALID",
            Some("FR-PT-01"),
            "Token bridge wajib diisi.",
            &req.bridge_token,
        )
    })?;
    let feeder_mode = match req.feeder_mode.as_deref() {
        Some(value) => allowed(
            value,
            &["NEO_FEEDER", "EMIS_PENDIS"],
            "feeder_mode",
            "PDDIKTI_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
        None => "NEO_FEEDER",
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sealed = encrypt_token(&state.config.jwt_access_secret, &token)?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_pddikti_connector.pddikti_sync_configs
            (id, scope_type, scope_id, entity, endpoint_url, bridge_token_ciphertext, feeder_mode, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, entity) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(entity)
    .bind(&endpoint_url)
    .bind(&sealed)
    .bind(feeder_mode)
    .bind(req.is_active.unwrap_or(true))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PDDIKTI_CONFIG_DUPLICATE",
            Some("FR-PT-01"),
            "Konfigurasi untuk entitas itu sudah ada.",
        ));
    }
    let sql = format!(
        "SELECT {CONFIG_COLUMNS} FROM m_pddikti_connector.pddikti_sync_configs WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ConfigRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateMappingRequest {
    pub entity: String,
    pub local_uuid: Uuid,
    pub pddikti_uuid: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MappingRow {
    pub id: Uuid,
    pub entity: String,
    pub local_uuid: Uuid,
    pub pddikti_uuid: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct EntityQuery {
    pub entity: Option<String>,
}

pub async fn list_mappings(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<EntityQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<MappingRow>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let entity = match query.entity.as_deref() {
        Some(value) => Some(allowed(
            value,
            ENTITIES,
            "entity",
            "PDDIKTI_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?),
        None => None,
    };
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, MappingRow>(
        r#"
        SELECT id, entity, local_uuid, pddikti_uuid, created_at
        FROM m_pddikti_connector.pddikti_entity_mappings
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::text IS NULL OR entity = $3)
        AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_pddikti_connector.pddikti_entity_mappings WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(entity)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_mapping(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateMappingRequest>,
) -> Result<Json<ApiResponse<MappingRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let entity = allowed(
        &req.entity,
        ENTITIES,
        "entity",
        "PDDIKTI_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let pddikti_uuid = clean_text(&req.pddikti_uuid, 64).ok_or_else(|| {
        invalid(
            "pddikti_uuid",
            "PDDIKTI_UUID_INVALID",
            Some("FR-PT-01"),
            "UUID PDDIKTI wajib diisi, maksimal 64 karakter.",
            &req.pddikti_uuid,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let source = match entity {
        "MAHASISWA" | "EMIS_SISWA" => Some("students"),
        "DOSEN" | "EMIS_PEGAWAI" => Some("employees"),
        "PRODI" => Some("study-programs"),
        "MATA_KULIAH" => Some("m_academic.pt_courses"),
        "KELAS" => Some("m_academic.pt_class_offerings"),
        "NILAI" => Some("m_academic.pt_grades"),
        "EMIS_ROMBEL" => Some("study-groups"),
        _ => None,
    };
    if let Some(source) = source {
        ensure_reference(
            &state.pool,
            source,
            "local_uuid",
            &auth,
            Some(req.local_uuid),
        )
        .await?;
    }
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_pddikti_connector.pddikti_entity_mappings
            (id, scope_type, scope_id, entity, local_uuid, pddikti_uuid)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(entity)
    .bind(req.local_uuid)
    .bind(&pddikti_uuid)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PDDIKTI_MAPPING_DUPLICATE",
            Some("FR-PT-01"),
            "Pemetaan lokal atau PDDIKTI itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, MappingRow>(
        r#"
        SELECT id, entity, local_uuid, pddikti_uuid, created_at
        FROM m_pddikti_connector.pddikti_entity_mappings WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateJobRequest {
    pub config_id: Uuid,
    pub direction: String,
    pub rows: Vec<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub config_id: Uuid,
    pub direction: String,
    pub status: String,
    pub preflight_passed: bool,
    pub total_rows: i32,
    pub error_rows: i32,
    pub errors: Value,
    pub transport_status: String,
    pub transport_attempts: i32,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

const JOB_COLUMNS: &str = "id, config_id, direction, status, preflight_passed, total_rows, error_rows, errors, transport_status, transport_attempts, last_error, created_at";

#[derive(Debug, Deserialize)]
pub struct JobQuery {
    pub config_id: Option<Uuid>,
}

pub async fn list_jobs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<JobQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<JobRow>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {JOB_COLUMNS} FROM m_pddikti_connector.pddikti_sync_jobs
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR config_id = $3)
         AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_pddikti_connector.pddikti_sync_jobs WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, JobRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.config_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn get_job(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<JobRow>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {JOB_COLUMNS} FROM m_pddikti_connector.pddikti_sync_jobs
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, JobRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "PDDIKTI_JOB_NOT_FOUND",
                "Job sinkronisasi tidak ditemukan pada ruang kerja ini.",
            )
        })?;
    Ok(Json(ApiResponse::new(row)))
}

const DISPATCH_ATTEMPTS: u32 = 3;

async fn push_rows(endpoint: &str, token: &str, body: &Value) -> (u32, Option<String>) {
    let target = match edutren_core::outbound::resolve_public_https(endpoint).await {
        Ok(target) => target,
        Err(err) => return (0, Some(err.to_string())),
    };
    let client = match target.client(std::time::Duration::from_secs(15)) {
        Ok(client) => client,
        Err(err) => return (0, Some(err.to_string())),
    };
    let endpoint = target.url.clone();
    let mut last = String::new();
    for attempt in 1..=DISPATCH_ATTEMPTS {
        match client
            .post(endpoint.clone())
            .bearer_auth(token)
            .json(body)
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => return (attempt, None),
            Ok(response) => last = format!("HTTP {}", response.status().as_u16()),
            Err(err) => last = err.to_string(),
        }
        if attempt < DISPATCH_ATTEMPTS {
            let backoff = 300u64 * 2u64.pow(attempt - 1);
            tokio::time::sleep(std::time::Duration::from_millis(backoff)).await;
        }
    }
    (DISPATCH_ATTEMPTS, Some(last))
}

pub async fn dispatch_job(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<JobRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let job: Option<(Uuid, String, bool, Value)> = sqlx::query_as(
        "SELECT config_id, direction, preflight_passed, payload FROM m_pddikti_connector.pddikti_sync_jobs
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (config_id, direction, preflight_passed, payload) = job.ok_or_else(|| {
        AppError::not_found(
            "PDDIKTI_JOB_NOT_FOUND",
            "Job sinkronisasi tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    if direction != "PUSH" {
        return Err(AppError::bad_request(
            "PDDIKTI_PUSH_ONLY",
            "Transport feeder hanya untuk job PUSH.",
        ));
    }
    if !preflight_passed {
        return Err(AppError::bad_request(
            "PDDIKTI_PREFLIGHT_FAILED",
            "Job gagal pre-flight sehingga tidak dikirim.",
        ));
    }
    if payload.as_array().is_none_or(|rows| rows.is_empty()) {
        return Err(AppError::bad_request(
            "PDDIKTI_PAYLOAD_EMPTY",
            "Job tidak menyimpan baris untuk dikirim.",
        ));
    }

    let config: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT entity, endpoint_url, bridge_token_ciphertext, is_active
         FROM m_pddikti_connector.pddikti_sync_configs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(config_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (entity, endpoint_url, ciphertext, is_active) = config.ok_or_else(|| {
        AppError::not_found(
            "PDDIKTI_CONFIG_NOT_FOUND",
            "Konfigurasi sinkronisasi tidak ditemukan.",
        )
    })?;
    if !is_active {
        return Err(AppError::conflict(
            "PDDIKTI_CONFIG_INACTIVE",
            None,
            "Konfigurasi sinkronisasi sedang nonaktif.",
        ));
    }
    let token = decrypt_token(&state.config.jwt_access_secret, &ciphertext)?;
    let body = json!({ "entity": entity, "direction": direction, "rows": payload });
    let (attempts, error) = push_rows(&endpoint_url, &token, &body).await;
    let transport_status = if error.is_none() { "SENT" } else { "FAILED" };
    sqlx::query(
        "UPDATE m_pddikti_connector.pddikti_sync_jobs
         SET transport_status = $1, transport_attempts = $2, last_error = $3
         WHERE id = $4 AND scope_type = $5 AND scope_id = $6",
    )
    .bind(transport_status)
    .bind(attempts as i32)
    .bind(error.as_deref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;

    let sql = format!(
        "SELECT {JOB_COLUMNS} FROM m_pddikti_connector.pddikti_sync_jobs
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, JobRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn insert_job(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    config_id: Uuid,
    direction: &str,
    rows: Vec<Value>,
    errors: Vec<Value>,
) -> Result<JobRow, AppError> {
    let total = rows.len() as i32;
    let error_rows = errors.len() as i32;
    let passed = error_rows == 0 && total > 0;
    let status = if passed { "SUCCESS" } else { "FAILED" };
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_pddikti_connector.pddikti_sync_jobs
            (id, scope_type, scope_id, config_id, direction, status,
             preflight_passed, total_rows, error_rows, errors, payload, started_at, finished_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(config_id)
    .bind(direction)
    .bind(status)
    .bind(passed)
    .bind(total)
    .bind(error_rows)
    .bind(Value::Array(errors))
    .bind(Value::Array(rows))
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {JOB_COLUMNS} FROM m_pddikti_connector.pddikti_sync_jobs WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    Ok(sqlx::query_as::<_, JobRow>(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?)
}

async fn validate_job_scope(
    state: &AppState,
    auth: &AuthContext,
    config_id: Uuid,
) -> Result<(String, Uuid), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !config_in_scope(state, config_id, scope_type.as_str(), scope_id).await? {
        return Err(AppError::not_found(
            "PDDIKTI_CONFIG_NOT_FOUND",
            "Konfigurasi sinkronisasi tidak ditemukan pada ruang kerja ini.",
        ));
    }
    Ok((scope_type.as_str().to_string(), scope_id))
}

pub async fn create_job(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateJobRequest>,
) -> Result<Json<ApiResponse<JobRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let direction = allowed(
        &req.direction,
        &["PUSH", "PULL"],
        "direction",
        "PDDIKTI_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    if req.rows.is_empty() {
        return Err(invalid(
            "rows",
            "PDDIKTI_ROWS_EMPTY",
            Some("FR-PT-01"),
            "Minimal satu baris data diperlukan.",
            "[]",
        ));
    }
    let (scope_type, scope_id) = validate_job_scope(&state, &auth, req.config_id).await?;
    let errors = preflight_rows(&req.rows);
    let row = insert_job(
        &state,
        &scope_type,
        scope_id,
        req.config_id,
        direction,
        req.rows,
        errors,
    )
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CsvJobRequest {
    pub config_id: Uuid,
    pub direction: String,
    pub csv: String,
}

pub async fn create_job_csv(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CsvJobRequest>,
) -> Result<Json<ApiResponse<JobRow>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let direction = allowed(
        &req.direction,
        &["PUSH", "PULL"],
        "direction",
        "PDDIKTI_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = validate_job_scope(&state, &auth, req.config_id).await?;
    let (rows, errors) = match parse_csv(&req.csv) {
        Ok(rows) => {
            let errors = preflight_rows(&rows);
            (rows, errors)
        }
        Err(errors) => (Vec::new(), errors),
    };
    let row = insert_job(
        &state,
        &scope_type,
        scope_id,
        req.config_id,
        direction,
        rows,
        errors,
    )
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dispatch_never_reaches_internal_addresses() {
        for endpoint in [
            "https://127.0.0.1/feeder",
            "https://169.254.169.254/latest/meta-data",
            "https://[::1]/feeder",
            "http://feeder.example.ac.id/",
        ] {
            let (attempts, error) = push_rows(endpoint, "token", &json!({})).await;
            assert_eq!(attempts, 0, "{endpoint}");
            assert!(error.is_some(), "{endpoint}");
        }
    }

    #[test]
    fn encrypts_and_decrypts_tokens() {
        let sealed = encrypt_token("secret-key", "TOKEN-ABC").unwrap();
        assert_ne!(sealed, "TOKEN-ABC");
        assert_eq!(decrypt_token("secret-key", &sealed).unwrap(), "TOKEN-ABC");
        assert!(decrypt_token("other-key", &sealed).is_err());
        assert!(decrypt_token("secret-key", "zz").is_err());
    }

    #[test]
    fn preflight_flags_empty_rows() {
        let rows = vec![json!({ "nim": "1" }), json!({}), json!("text")];
        let errors = preflight_rows(&rows);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0]["row"], 2);
    }

    #[test]
    fn parses_csv_with_consistent_columns() {
        let rows = parse_csv("nim,nama\n1,Amin\n2,Budi").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["nama"], "Budi");
        let errors = parse_csv("nim,nama\n1").unwrap_err();
        assert_eq!(errors[0]["row"], 2);
        assert!(parse_csv("").is_err());
    }
}

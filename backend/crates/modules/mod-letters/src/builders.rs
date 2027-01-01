//! Letter Builder sub-resources: reusable letterheads, signer profiles, assets,
//! and template management (update, delete, duplicate).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use base64::Engine;
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission},
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, DocumentPdfQrEngine, validate_image_bytes,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Row};
use uuid::Uuid;

const ASSET_KINDS: &[&str] = &[
    "LETTERHEAD",
    "LOGO",
    "SIGNATURE",
    "STAMP",
    "QR_LOGO",
    "BODY_IMAGE",
];
const TEMPLATE_CATEGORIES: &[&str] = &[
    "KETERANGAN",
    "REKOMENDASI",
    "TUGAS",
    "UNDANGAN",
    "KEPUTUSAN",
    "PANGGILAN",
    "PEMBERITAHUAN",
    "IZIN",
    "MUTASI",
    "EDARAN",
    "PERMOHONAN",
    "BERITA_ACARA",
];
const MAX_SMALL_ASSET_BYTES: usize = 256 * 1024;
const MAX_LARGE_ASSET_BYTES: usize = 512 * 1024;
const MAX_JSON_BYTES: usize = 512 * 1024;

#[derive(Debug, Serialize, FromRow)]
pub struct LetterheadRow {
    pub id: Uuid,
    pub name: String,
    pub mode: String,
    pub config_json: Value,
    pub is_default: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct LetterheadRequest {
    pub name: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub config_json: Option<Value>,
    #[serde(default)]
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct LetterheadUpdateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub config_json: Option<Value>,
    #[serde(default)]
    pub is_default: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SignerProfileRow {
    pub id: Uuid,
    pub label: String,
    pub opening_phrase: Option<String>,
    pub role_title: String,
    pub full_name: String,
    pub identity_label: Option<String>,
    pub identity_number: Option<String>,
    pub rank_title: Option<String>,
    pub signature_asset_id: Option<Uuid>,
    pub stamp_asset_id: Option<Uuid>,
    pub extra_info: Option<String>,
    pub is_default: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct SignerProfileRequest {
    pub label: String,
    #[serde(default)]
    pub opening_phrase: Option<String>,
    pub role_title: String,
    pub full_name: String,
    #[serde(default)]
    pub identity_label: Option<String>,
    #[serde(default)]
    pub identity_number: Option<String>,
    #[serde(default)]
    pub rank_title: Option<String>,
    #[serde(default)]
    pub signature_asset_id: Option<Uuid>,
    #[serde(default)]
    pub stamp_asset_id: Option<Uuid>,
    #[serde(default)]
    pub extra_info: Option<String>,
    #[serde(default)]
    pub is_default: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AssetMetaRow {
    pub id: Uuid,
    pub kind: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i32,
    pub sha256_hex: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_ref: Option<String>,
    pub data_url: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, FromRow)]
struct AssetDbRow {
    id: Uuid,
    kind: String,
    name: String,
    mime_type: String,
    size_bytes: i32,
    sha256_hex: String,
    storage_ref: Option<String>,
    data_base64: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

fn asset_row_to_dto(
    state: &AppState,
    actor_id: Uuid,
    r: AssetDbRow,
    signed_url_only: bool,
) -> AssetMetaRow {
    let data_url = if let Some(ref sref) = r.storage_ref
        && signed_url_only
        && let Some(fid) = edutren_core::files::parse_file_ref(sref)
    {
        let exp = (chrono::Utc::now()
            + chrono::Duration::seconds(edutren_core::files::LINK_TTL_SECS))
        .timestamp();
        let tok =
            edutren_core::files::sign_link(&state.config.jwt_access_secret, fid, actor_id, exp);
        format!("/api/v1/files/download/{tok}")
    } else if !r.data_base64.is_empty() {
        format!("data:{};base64,{}", r.mime_type, r.data_base64)
    } else {
        String::new()
    };
    AssetMetaRow {
        id: r.id,
        kind: r.kind,
        name: r.name,
        mime_type: r.mime_type,
        size_bytes: r.size_bytes,
        sha256_hex: r.sha256_hex,
        storage_ref: r.storage_ref,
        data_url,
        created_at: r.created_at,
    }
}

#[derive(Debug, Deserialize)]
pub struct AssetListQuery {
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UploadAssetRequest {
    pub kind: String,
    pub name: String,
    pub mime_type: String,
    /// Raw base64 or `data:<mime>;base64,<payload>`.
    pub data_base64: String,
}

#[derive(Debug, Deserialize)]
pub struct TemplateUpdateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub classification_code: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub signer_role: Option<String>,
    #[serde(default)]
    pub requestable: Option<bool>,
    #[serde(default)]
    pub requires_approval: Option<bool>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub is_favorite: Option<bool>,
    #[serde(default)]
    pub is_default: Option<bool>,
    #[serde(default)]
    pub access_role: Option<String>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub letterhead_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub number_kind: Option<String>,
    #[serde(default)]
    pub design_json: Option<Value>,
    #[serde(default)]
    pub signers_json: Option<Value>,
    #[serde(default)]
    pub qr_config_json: Option<Value>,
    #[serde(default)]
    pub header_text: Option<String>,
    #[serde(default)]
    pub footer_text: Option<String>,
}

pub fn check_json_size(value: &Value, label: &str) -> Result<(), AppError> {
    if serde_json::to_vec(value).map_or(usize::MAX, |b| b.len()) > MAX_JSON_BYTES {
        return Err(AppError::bad_request(
            "CONFIG_TOO_LARGE",
            format!("Ukuran konfigurasi {label} terlalu besar (maksimal 512 KB)."),
        ));
    }
    Ok(())
}

pub fn validate_category(raw: &str) -> Result<String, AppError> {
    let cat = raw.trim().to_ascii_uppercase();
    if !TEMPLATE_CATEGORIES.contains(&cat.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_CATEGORY",
            "Kategori templat surat tidak dikenal.",
        ));
    }
    Ok(cat)
}

fn validate_data_url_in_config(value: &Value) -> Result<(), AppError> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    for key in ["logo", "logo_right", "header_image"] {
        if let Some(raw) = obj.get(key).and_then(Value::as_str)
            && !raw.trim().is_empty()
        {
            let max_bytes = if key == "header_image" {
                MAX_LARGE_ASSET_BYTES
            } else {
                MAX_SMALL_ASSET_BYTES
            };
            let (mime, payload) = split_data_url(raw)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(payload)
                .map_err(|_| AppError::bad_request("ASSET_INVALID", "Gambar kop rusak."))?;
            validate_image_bytes(mime, &bytes, max_bytes)?;
        }
    }
    Ok(())
}

pub fn split_data_url(raw: &str) -> Result<(&str, &str), AppError> {
    let Some((head, data)) = raw.trim().split_once(";base64,") else {
        return Err(AppError::bad_request(
            "ASSET_INVALID_MIME",
            "Format berkas gambar harus PNG, JPG, WebP, atau SVG.",
        ));
    };
    let mime = head.strip_prefix("data:").unwrap_or("");
    Ok((mime, data))
}

fn clean_opt(value: Option<&str>, max: usize, field: &str) -> Result<Option<String>, AppError> {
    let Some(v) = value.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if v.chars().count() > max {
        return Err(AppError::bad_request(
            "FIELD_TOO_LONG",
            format!("Kolom {field} maksimal {max} karakter."),
        ));
    }
    Ok(Some(v.to_string()))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/letterheads",
            get(list_letterheads).post(create_letterhead),
        )
        .route(
            "/letterheads/{id}",
            patch(update_letterhead).delete(delete_letterhead),
        )
        .route(
            "/signer-profiles",
            get(list_signer_profiles).post(create_signer_profile),
        )
        .route(
            "/signer-profiles/{id}",
            patch(update_signer_profile).delete(delete_signer_profile),
        )
        .route("/assets", get(list_assets).post(upload_asset))
        .route("/assets/{id}", get(get_asset).delete(delete_asset))
        .route(
            "/templates/{id}",
            patch(update_template).delete(delete_template),
        )
        .route("/templates/{id}/duplicate", post(duplicate_template))
}

// ---------- Letterheads ----------

async fn list_letterheads(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<LetterheadRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, LetterheadRow>(
        "SELECT id, name, mode, config_json, is_default, created_at, updated_at
         FROM m_letters.ltr_letterheads
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY is_default DESC, name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_letterhead(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<LetterheadRequest>,
) -> Result<Json<ApiResponse<LetterheadRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama kop surat wajib diisi (maksimal 160 karakter).",
        ));
    }
    let mode = req
        .mode
        .as_deref()
        .unwrap_or("MANUAL")
        .trim()
        .to_ascii_uppercase();
    if !matches!(mode.as_str(), "MANUAL" | "IMAGE") {
        return Err(AppError::bad_request(
            "INVALID_MODE",
            "Mode kop harus MANUAL atau IMAGE.",
        ));
    }
    let config = req.config_json.unwrap_or_else(|| serde_json::json!({}));
    check_json_size(&config, "kop surat")?;
    validate_data_url_in_config(&config)?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let is_default = req.is_default.unwrap_or(false);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if is_default {
        sqlx::query(
            "UPDATE m_letters.ltr_letterheads SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as::<_, LetterheadRow>(
        "INSERT INTO m_letters.ltr_letterheads
            (id, scope_type, scope_id, name, mode, config_json, is_default, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, name, mode, config_json, is_default, created_at, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(&mode)
    .bind(&config)
    .bind(is_default)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            AppError::conflict("LETTERHEAD_EXISTS", None, "Nama kop surat sudah digunakan.")
        }
        _ => AppError::from(err),
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_letterheads",
            entity_id: id,
            action: "LETTERHEAD_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "name": name, "mode": mode })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_letterhead(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LetterheadUpdateRequest>,
) -> Result<Json<ApiResponse<LetterheadRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let name = match req.name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 160 {
                return Err(AppError::bad_request(
                    "NAME_REQUIRED",
                    "Nama kop surat wajib diisi (maksimal 160 karakter).",
                ));
            }
            Some(trimmed.to_string())
        }
        None => None,
    };
    let mode = match req.mode.as_deref() {
        Some(raw) => {
            let m = raw.trim().to_ascii_uppercase();
            if !matches!(m.as_str(), "MANUAL" | "IMAGE") {
                return Err(AppError::bad_request(
                    "INVALID_MODE",
                    "Mode kop harus MANUAL atau IMAGE.",
                ));
            }
            Some(m)
        }
        None => None,
    };
    if let Some(cfg) = &req.config_json {
        check_json_size(cfg, "kop surat")?;
        validate_data_url_in_config(cfg)?;
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if req.is_default == Some(true) {
        sqlx::query(
            "UPDATE m_letters.ltr_letterheads SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND id <> $3 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as::<_, LetterheadRow>(
        "UPDATE m_letters.ltr_letterheads SET
            name = COALESCE($1, name),
            mode = COALESCE($2, mode),
            config_json = COALESCE($3, config_json),
            is_default = COALESCE($4, is_default),
            updated_at = NOW()
         WHERE id = $5 AND scope_type = $6 AND scope_id = $7
         RETURNING id, name, mode, config_json, is_default, created_at, updated_at",
    )
    .bind(name.as_deref())
    .bind(mode.as_deref())
    .bind(req.config_json.as_ref())
    .bind(req.is_default)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            AppError::conflict("LETTERHEAD_EXISTS", None, "Nama kop surat sudah digunakan.")
        }
        _ => AppError::from(err),
    })?
    .ok_or_else(|| AppError::not_found("LETTERHEAD_NOT_FOUND", "Kop surat tidak ditemukan."))?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_letterheads",
            entity_id: id,
            action: "LETTERHEAD_UPDATED",
            before_state: None,
            after_state: Some(
                serde_json::json!({ "name": row.name, "is_default": row.is_default }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_letterhead(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_letters.ltr_letterheads WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "LETTERHEAD_NOT_FOUND",
            "Kop surat tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_letterheads",
            entity_id: id,
            action: "LETTERHEAD_DELETED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}

// ---------- Signer Profiles ----------

async fn list_signer_profiles(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SignerProfileRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, SignerProfileRow>(
        "SELECT id, label, opening_phrase, role_title, full_name, identity_label,
                identity_number, rank_title, signature_asset_id, stamp_asset_id,
                extra_info, is_default, created_at, updated_at
         FROM m_letters.ltr_signer_profiles
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY is_default DESC, label",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_signer_profile(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SignerProfileRequest>,
) -> Result<Json<ApiResponse<SignerProfileRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let label = req.label.trim();
    let role_title = req.role_title.trim();
    let full_name = req.full_name.trim();
    if label.is_empty() || role_title.is_empty() || full_name.is_empty() {
        return Err(AppError::bad_request(
            "SIGNER_INCOMPLETE",
            "Label, jabatan, dan nama lengkap penandatangan wajib diisi.",
        ));
    }
    let opening_phrase = clean_opt(req.opening_phrase.as_deref(), 120, "kalimat pembuka")?;
    let identity_label = clean_opt(req.identity_label.as_deref(), 40, "label identitas")?;
    let identity_number = clean_opt(req.identity_number.as_deref(), 80, "nomor identitas")?;
    let rank_title = clean_opt(req.rank_title.as_deref(), 120, "pangkat/golongan")?;
    let extra_info = clean_opt(req.extra_info.as_deref(), 240, "keterangan tambahan")?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let is_default = req.is_default.unwrap_or(false);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_assets",
        "signature_asset_id",
        &auth,
        req.signature_asset_id,
    )
    .await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_assets",
        "stamp_asset_id",
        &auth,
        req.stamp_asset_id,
    )
    .await?;
    if is_default {
        sqlx::query(
            "UPDATE m_letters.ltr_signer_profiles SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as::<_, SignerProfileRow>(
        "INSERT INTO m_letters.ltr_signer_profiles
            (id, scope_type, scope_id, label, opening_phrase, role_title, full_name,
             identity_label, identity_number, rank_title, signature_asset_id, stamp_asset_id,
             extra_info, is_default, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
         RETURNING id, label, opening_phrase, role_title, full_name, identity_label,
                   identity_number, rank_title, signature_asset_id, stamp_asset_id,
                   extra_info, is_default, created_at, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(label)
    .bind(opening_phrase)
    .bind(role_title)
    .bind(full_name)
    .bind(identity_label.unwrap_or_else(|| "NIP".into()))
    .bind(identity_number)
    .bind(rank_title)
    .bind(req.signature_asset_id)
    .bind(req.stamp_asset_id)
    .bind(extra_info)
    .bind(is_default)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "SIGNER_EXISTS",
            None,
            "Label profil penandatangan sudah digunakan.",
        ),
        _ => AppError::from(err),
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_signer_profiles",
            entity_id: id,
            action: "SIGNER_PROFILE_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "label": label, "role_title": role_title })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_signer_profile(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SignerProfileRequest>,
) -> Result<Json<ApiResponse<SignerProfileRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let label = req.label.trim();
    let role_title = req.role_title.trim();
    let full_name = req.full_name.trim();
    if label.is_empty() || role_title.is_empty() || full_name.is_empty() {
        return Err(AppError::bad_request(
            "SIGNER_INCOMPLETE",
            "Label, jabatan, dan nama lengkap penandatangan wajib diisi.",
        ));
    }
    let opening_phrase = clean_opt(req.opening_phrase.as_deref(), 120, "kalimat pembuka")?;
    let identity_label = clean_opt(req.identity_label.as_deref(), 40, "label identitas")?;
    let identity_number = clean_opt(req.identity_number.as_deref(), 80, "nomor identitas")?;
    let rank_title = clean_opt(req.rank_title.as_deref(), 120, "pangkat/golongan")?;
    let extra_info = clean_opt(req.extra_info.as_deref(), 240, "keterangan tambahan")?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_assets",
        "signature_asset_id",
        &auth,
        req.signature_asset_id,
    )
    .await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_assets",
        "stamp_asset_id",
        &auth,
        req.stamp_asset_id,
    )
    .await?;
    if req.is_default == Some(true) {
        sqlx::query(
            "UPDATE m_letters.ltr_signer_profiles SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND id <> $3 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as::<_, SignerProfileRow>(
        "UPDATE m_letters.ltr_signer_profiles SET
            label = $1,
            opening_phrase = $2,
            role_title = $3,
            full_name = $4,
            identity_label = COALESCE($5, identity_label),
            identity_number = $6,
            rank_title = $7,
            signature_asset_id = $8,
            stamp_asset_id = $9,
            extra_info = $10,
            is_default = COALESCE($11, is_default),
            updated_at = NOW()
         WHERE id = $12 AND scope_type = $13 AND scope_id = $14
         RETURNING id, label, opening_phrase, role_title, full_name, identity_label,
                   identity_number, rank_title, signature_asset_id, stamp_asset_id,
                   extra_info, is_default, created_at, updated_at",
    )
    .bind(label)
    .bind(opening_phrase)
    .bind(role_title)
    .bind(full_name)
    .bind(identity_label)
    .bind(identity_number)
    .bind(rank_title)
    .bind(req.signature_asset_id)
    .bind(req.stamp_asset_id)
    .bind(extra_info)
    .bind(req.is_default)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found("SIGNER_NOT_FOUND", "Profil penandatangan tidak ditemukan.")
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_signer_profiles",
            entity_id: id,
            action: "SIGNER_PROFILE_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "label": label })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_signer_profile(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_letters.ltr_signer_profiles WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "SIGNER_NOT_FOUND",
            "Profil penandatangan tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_signer_profiles",
            entity_id: id,
            action: "SIGNER_PROFILE_DELETED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}

// ---------- Assets ----------

async fn list_assets(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(q): Query<AssetListQuery>,
) -> Result<Json<ApiResponse<Vec<AssetMetaRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let kind_filter = q
        .kind
        .as_deref()
        .map(|k| k.trim().to_ascii_uppercase())
        .filter(|k| ASSET_KINDS.contains(&k.as_str()));
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, AssetDbRow>(
        "SELECT id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_at
         FROM m_letters.ltr_assets
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR kind = $3)
         ORDER BY created_at DESC
         LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(kind_filter)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let out = rows
        .into_iter()
        .map(|r| asset_row_to_dto(&state, auth.user_id, r, true))
        .collect();
    Ok(Json(ApiResponse::new(out)))
}

async fn get_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AssetMetaRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, AssetDbRow>(
        "SELECT id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_at
         FROM m_letters.ltr_assets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("ASSET_NOT_FOUND", "Aset surat tidak ditemukan."))?;
    tx.commit().await?;
    let mut dto = asset_row_to_dto(&state, auth.user_id, row, false);
    if dto.data_url.is_empty()
        && let Some(ref sref) = dto.storage_ref
        && let Some(fid) = edutren_core::files::parse_file_ref(sref)
    {
        let (bytes, mime, _) = edutren_core::files::read_private_file_bytes(&state, fid).await?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        dto.data_url = format!("data:{mime};base64,{b64}");
    }
    Ok(Json(ApiResponse::new(dto)))
}

async fn upload_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UploadAssetRequest>,
) -> Result<Json<ApiResponse<AssetMetaRow>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let kind = req.kind.trim().to_ascii_uppercase();
    if !ASSET_KINDS.contains(&kind.as_str()) {
        return Err(AppError::bad_request(
            "ASSET_INVALID_KIND",
            "Jenis aset surat tidak dikenali.",
        ));
    }
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama aset wajib diisi (maksimal 160 karakter).",
        ));
    }
    let mime = req.mime_type.trim().to_ascii_lowercase();
    let raw_b64 = req
        .data_base64
        .split_once(";base64,")
        .map_or(req.data_base64.as_str(), |(_, data)| data)
        .trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw_b64)
        .map_err(|_| AppError::bad_request("ASSET_INVALID", "Isi berkas base64 tidak valid."))?;
    let max_bytes = if matches!(kind.as_str(), "LETTERHEAD" | "BODY_IMAGE") {
        MAX_LARGE_ASSET_BYTES
    } else {
        MAX_SMALL_ASSET_BYTES
    };
    validate_image_bytes(&mime, &bytes, max_bytes)?;
    let normalized_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let sha256_hex = DocumentPdfQrEngine::sha256_hex(&bytes);
    // Raster images go through core_private_files (S3/R2 or private disk); SVG stays sanitized inline.
    let (storage_ref, stored_b64) =
        if matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
            let saved = edutren_core::files::store_private(
                &state,
                &auth,
                edutren_core::files::FilePurpose::BuilderAsset,
                name,
                &mime,
                &normalized_b64,
            )
            .await?;
            (Some(format!("file:{}", saved.id)), String::new())
        } else {
            (None, normalized_b64.clone())
        };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, AssetDbRow>(
        "INSERT INTO m_letters.ltr_assets
            (id, scope_type, scope_id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&kind)
    .bind(name)
    .bind(&mime)
    .bind(bytes.len() as i32)
    .bind(&sha256_hex)
    .bind(storage_ref.as_deref())
    .bind(&stored_b64)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_assets",
            entity_id: id,
            action: "LETTER_ASSET_UPLOADED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "kind": kind,
                "name": name,
                "mime_type": mime,
                "size_bytes": bytes.len(),
                "storage_ref": row.storage_ref,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let mut dto = asset_row_to_dto(&state, auth.user_id, row, false);
    if dto.data_url.is_empty() {
        dto.data_url = format!("data:{mime};base64,{normalized_b64}");
    }
    Ok(Json(ApiResponse::new(dto)))
}

async fn delete_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_letters.ltr_assets WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ASSET_NOT_FOUND",
            "Aset surat tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_assets",
            entity_id: id,
            action: "LETTER_ASSET_DELETED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}

// ---------- Templates: Update / Delete / Duplicate ----------

async fn update_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TemplateUpdateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let category = match req.category.as_deref() {
        Some(raw) => Some(validate_category(raw)?),
        None => None,
    };
    if let Some(dj) = &req.design_json {
        check_json_size(dj, "desain templat")?;
    }
    if let Some(sj) = &req.signers_json {
        check_json_size(sj, "penandatangan templat")?;
    }
    if let Some(qj) = &req.qr_config_json {
        check_json_size(qj, "QR templat")?;
    }
    let status = match req.status.as_deref() {
        Some(raw) => {
            let s = raw.trim().to_ascii_uppercase();
            if !matches!(s.as_str(), "ACTIVE" | "INACTIVE" | "ARCHIVED") {
                return Err(AppError::bad_request(
                    "INVALID_STATUS",
                    "Status templat tidak dikenal.",
                ));
            }
            Some(s)
        }
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_letters.ltr_letterheads",
        "letterhead_id",
        &auth,
        req.letterhead_id.flatten(),
    )
    .await?;
    if req.is_default == Some(true) {
        sqlx::query(
            "UPDATE m_letters.ltr_templates SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND id <> $3 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let row: Option<Value> = sqlx::query_scalar(
        "UPDATE m_letters.ltr_templates t SET
            name = COALESCE($1, t.name),
            category = COALESCE($2, t.category),
            description = COALESCE($3, t.description),
            classification_code = COALESCE($4, t.classification_code),
            body = COALESCE($5, t.body),
            signer_role = COALESCE($6, t.signer_role),
            requestable = COALESCE($7, t.requestable),
            requires_approval = COALESCE($8, t.requires_approval),
            status = COALESCE($9, t.status),
            is_favorite = COALESCE($10, t.is_favorite),
            is_default = COALESCE($11, t.is_default),
            access_role = COALESCE($12, t.access_role),
            letterhead_id = CASE WHEN $23 THEN $13 ELSE t.letterhead_id END,
            number_kind = COALESCE($14, t.number_kind),
            design_json = COALESCE($15, t.design_json),
            signers_json = COALESCE($16, t.signers_json),
            qr_config_json = COALESCE($17, t.qr_config_json),
            header_text = COALESCE($18, t.header_text),
            footer_text = COALESCE($19, t.footer_text)
         WHERE t.id = $20 AND t.scope_type = $21 AND t.scope_id = $22
         RETURNING to_jsonb(t)",
    )
    .bind(req.name.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(category.as_deref())
    .bind(req.description.as_deref())
    .bind(req.classification_code.as_deref().map(str::trim))
    .bind(req.body.as_deref())
    .bind(req.signer_role.as_deref().map(str::trim))
    .bind(req.requestable)
    .bind(req.requires_approval)
    .bind(status.as_deref())
    .bind(req.is_favorite)
    .bind(req.is_default)
    .bind(req.access_role.as_deref())
    .bind(req.letterhead_id.flatten())
    .bind(
        req.number_kind
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase()),
    )
    .bind(req.design_json.as_ref())
    .bind(req.signers_json.as_ref())
    .bind(req.qr_config_json.as_ref())
    .bind(req.header_text.as_deref())
    .bind(req.footer_text.as_deref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.letterhead_id.is_some())
    .fetch_optional(&mut *tx)
    .await?;
    let row = row.ok_or_else(|| {
        AppError::not_found(
            "LETTER_TEMPLATE_NOT_FOUND",
            "Templat surat tidak ditemukan.",
        )
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_templates",
            entity_id: id,
            action: "LETTER_TEMPLATE_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "name": row.get("name") })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_letters.ltr_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "LETTER_TEMPLATE_NOT_FOUND",
            "Templat surat tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_templates",
            entity_id: id,
            action: "LETTER_TEMPLATE_DELETED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "deleted": true }),
    )))
}

async fn duplicate_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let new_id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        "INSERT INTO m_letters.ltr_templates
            (id, scope_type, scope_id, name, category, description, classification_code, body,
             signer_role, requestable, requires_approval, status, is_favorite, is_default,
             access_role, letterhead_id, number_kind, design_json, signers_json, qr_config_json,
             header_text, footer_text)
         SELECT $1, scope_type, scope_id,
                LEFT(name, 145) || ' (Salinan)',
                category, description, classification_code, body,
                signer_role, requestable, requires_approval, 'ACTIVE', FALSE, FALSE,
                access_role, letterhead_id, number_kind, design_json, signers_json, qr_config_json,
                header_text, footer_text
         FROM m_letters.ltr_templates
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING to_jsonb(ltr_templates)",
    )
    .bind(new_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|err| match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "TEMPLATE_EXISTS",
            None,
            "Salinan dengan nama tersebut sudah ada. Ubah nama templat terlebih dahulu.",
        ),
        _ => AppError::from(err),
    })?
    .ok_or_else(|| {
        AppError::not_found(
            "LETTER_TEMPLATE_NOT_FOUND",
            "Templat surat tidak ditemukan.",
        )
    })?;
    let out: Value = row.get(0);
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "ltr_templates",
            entity_id: new_id,
            action: "LETTER_TEMPLATE_DUPLICATED",
            before_state: Some(serde_json::json!({ "source_id": id })),
            after_state: Some(serde_json::json!({ "name": out.get("name") })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(out)))
}

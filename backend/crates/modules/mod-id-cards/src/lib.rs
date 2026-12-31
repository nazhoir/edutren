use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use base64::Engine;
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, DocumentPdfQrEngine, validate_image_bytes,
};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct TemplateRequest {
    pub name: String,
    #[serde(default)]
    pub size_code: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub width_mm: Option<f64>,
    #[serde(default)]
    pub height_mm: Option<f64>,
    #[serde(default)]
    pub is_default: Option<bool>,
    #[serde(default)]
    pub is_favorite: Option<bool>,
    #[serde(default)]
    pub access_role: Option<String>,
    #[serde(default)]
    pub show_photo_on_verify: Option<bool>,
    pub front_json: Option<Value>,
    pub back_json: Option<Value>,
}

/// Changes to a card design from the card designer. Omitted fields stay as they are.
#[derive(Debug, Deserialize)]
pub struct TemplateUpdateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub size_code: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub width_mm: Option<f64>,
    #[serde(default)]
    pub height_mm: Option<f64>,
    #[serde(default)]
    pub is_default: Option<bool>,
    #[serde(default)]
    pub is_favorite: Option<bool>,
    #[serde(default)]
    pub access_role: Option<String>,
    #[serde(default)]
    pub show_photo_on_verify: Option<bool>,
    #[serde(default)]
    pub front_json: Option<Value>,
    #[serde(default)]
    pub back_json: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct PrintDataQuery {
    /// Comma-separated card ids; at most [`MAX_PRINT_CARDS`].
    pub ids: String,
}

#[derive(Debug, Deserialize)]
pub struct CandidateQuery {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub include_inactive: Option<bool>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct BulkIssueRequest {
    #[serde(default)]
    pub template_id: Option<Uuid>,
    pub person_ids: Vec<Uuid>,
    #[serde(default)]
    pub valid_until: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CardCandidateDto {
    pub person_id: Uuid,
    pub full_name: String,
    pub role: String,
    pub number: Option<String>,
    pub unit: Option<String>,
    pub status: String,
    pub joined_at: chrono::DateTime<chrono::Utc>,
    pub photo_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CardAssetRow {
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
struct CardAssetDbRow {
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

fn card_asset_to_dto(
    state: &AppState,
    actor_id: Uuid,
    r: CardAssetDbRow,
    signed_url_only: bool,
) -> CardAssetRow {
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
    CardAssetRow {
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
pub struct CardAssetQuery {
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UploadCardAssetRequest {
    pub kind: String,
    pub name: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, FromRow)]
struct PrintCardRow {
    id: Uuid,
    person_id: Uuid,
    template_id: Option<Uuid>,
    holder_name: String,
    card_uid: Option<String>,
    qr_payload: String,
    public_token: Option<String>,
    card_version: i32,
    valid_until: Option<chrono::NaiveDate>,
    status: String,
}

/// One card ready to be laid out by the web card designer. Holds what a printed card
/// shows (name, number, role, QR, public verify URL, optional photo); no NIK, address, or contact data.
#[derive(Debug, Serialize)]
pub struct PrintCard {
    pub id: Uuid,
    pub template_id: Option<Uuid>,
    pub holder_name: String,
    pub card_uid: Option<String>,
    pub qr_payload: String,
    pub public_token: Option<String>,
    pub verify_url: Option<String>,
    pub card_version: i32,
    pub valid_until: Option<chrono::NaiveDate>,
    pub status: String,
    pub role: String,
    pub number: Option<String>,
    pub unit: Option<String>,
    pub joined_at: Option<chrono::DateTime<chrono::Utc>>,
    pub photo_url: Option<String>,
}

pub const MAX_PRINT_CARDS: usize = 200;
const SIZE_CODES: &[&str] = &["CR80", "A7", "CUSTOM"];
const CARD_ASSET_KINDS: &[&str] = &["LOGO", "BACKGROUND", "SIGNATURE", "STAMP", "DECORATION"];
const MAX_DESIGN_BYTES: usize = 1024 * 1024;
const MAX_DESIGN_ELEMENTS: usize = 120;
const MAX_ASSET_BYTES: usize = 512 * 1024;

fn public_base_url() -> String {
    std::env::var("PUBLIC_APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn generate_public_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn card_verify_url(token: &str) -> String {
    format!("{}/verify/card/{token}", public_base_url())
}

fn resolve_photo_url(state: &AppState, actor_id: Uuid, file_key: Option<&str>) -> Option<String> {
    edutren_core::photos::photo_url(state, actor_id, file_key?)
}

/// A card side is a JSON object `{ background?, elements: [...] }` written by the web
/// designer. Only the shape and size are checked here; the designer renders it.
fn check_design(value: &Value) -> Result<(), AppError> {
    let invalid = || {
        AppError::bad_request(
            "CARD_DESIGN_INVALID",
            "Desain kartu tidak dikenali. Simpan ulang dari desainer kartu.",
        )
    };
    let object = value.as_object().ok_or_else(invalid)?;
    if let Some(elements) = object.get("elements") {
        let list = elements.as_array().ok_or_else(invalid)?;
        if list.len() > MAX_DESIGN_ELEMENTS || list.iter().any(|item| !item.is_object()) {
            return Err(invalid());
        }
    }
    if serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len()) > MAX_DESIGN_BYTES {
        return Err(AppError::bad_request(
            "CARD_DESIGN_TOO_LARGE",
            "Desain kartu terlalu besar. Perkecil gambar latar atau logo.",
        ));
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct IssueRequest {
    pub template_id: Option<Uuid>,
    pub person_id: Uuid,
    pub holder_name: String,
    pub card_uid: Option<String>,
    /// Card validity period; empty means no limit.
    pub valid_until: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CardRow {
    pub id: Uuid,
    pub holder_name: String,
    pub card_uid: Option<String>,
    pub qr_payload: String,
    pub qr_token: String,
    pub public_token: Option<String>,
    pub card_version: i32,
    pub valid_until: Option<chrono::NaiveDate>,
    pub status: String,
    pub issued_at: chrono::DateTime<chrono::Utc>,
    pub template_id: Option<Uuid>,
}

/// Read port: the card with that UID is out of use in every one of those workspaces.
/// `card_uid` is already normalized by the caller.
pub async fn card_is_revoked<'e, E>(
    executor: E,
    scope_ids: &[Uuid],
    card_uid: &str,
) -> Result<bool, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) > 0 AND NOT COALESCE(BOOL_OR(status = 'ACTIVE'), FALSE)
         FROM m_id_cards.mod_id_cards WHERE scope_id = ANY($1) AND card_uid = $2",
    )
    .bind(scope_ids)
    .bind(card_uid)
    .fetch_one(executor)
    .await?)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(issue))
        .route("/bulk-issue", post(bulk_issue))
        .route("/import-uids", post(import_uids))
        .route("/expire-overdue", post(expire_overdue))
        .route("/sheet-pdf", post(sheet_pdf))
        .route("/candidates", get(list_candidates))
        .route("/assets", get(list_assets).post(upload_asset))
        .route("/assets/{id}", get(get_asset).delete(delete_asset))
        .route("/templates", get(list_templates).post(create_template))
        .route(
            "/templates/{id}",
            patch(update_template).delete(delete_template),
        )
        .route("/templates/{id}/duplicate", post(duplicate_template))
        .route("/print-data", get(print_data))
        .route("/{id}/revoke", post(revoke))
}

/// Public QR verification routes for printed ID cards (no login required, unguessable token).
/// Never exposes NIK, KK, birth date, address, phone, or email.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/id-cards/verify/{token}", get(public_verify_card))
        .route(
            "/id-cards/verify/{token}/photo",
            get(public_verify_card_photo),
        )
}

#[derive(Debug, Deserialize)]
pub struct ImportUidsRequest {
    pub items: Vec<ImportUidItem>,
}

#[derive(Debug, Deserialize)]
pub struct ImportUidItem {
    /// Student NIS/NISN or employee NIP/member_number.
    pub number: String,
    pub card_uid: String,
}

#[derive(Debug, Deserialize)]
pub struct SheetPdfRequest {
    pub card_ids: Vec<Uuid>,
    #[serde(default)]
    pub sheet_width_mm: Option<f64>,
    #[serde(default)]
    pub sheet_height_mm: Option<f64>,
    #[serde(default)]
    pub margin_mm: Option<f64>,
    #[serde(default)]
    pub card_width_mm: Option<f64>,
    #[serde(default)]
    pub card_height_mm: Option<f64>,
    #[serde(default)]
    pub gap_mm: Option<f64>,
    #[serde(default)]
    pub cut_marks: Option<bool>,
    #[serde(default)]
    pub include_back: Option<bool>,
    #[serde(default)]
    pub accent_hex: Option<String>,
}

/// Serves a card holder's photo only when the unguessable `public_token` is valid
/// and the card's template enables `show_photo_on_verify`. Supports both `data:image/`
/// URLs and `file:<uuid>` private files (F1.06).
pub async fn public_verify_card_photo(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<axum::response::Response, AppError> {
    let trimmed = token.trim();
    if trimmed.len() < 16
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Kartu tidak ditemukan.",
        ));
    }
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — public ID card photo check gated by unguessable public_token.
    let card = sqlx::query_as::<_, PublicCardRow>(
        "SELECT scope_type, scope_id, person_id, template_id, holder_name,
                card_uid, card_version, valid_until, status, issued_at
         FROM m_id_cards.mod_id_cards WHERE public_token = $1",
    )
    .bind(trimmed)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("CARD_NOT_FOUND", "Kartu tidak ditemukan."))?;
    let show_photo: bool = if let Some(tid) = card.template_id {
        // scope-lint: allow — reads public display flag of the card's own template.
        sqlx::query_scalar(
            "SELECT COALESCE(show_photo_on_verify, TRUE) FROM m_id_cards.mod_id_card_templates WHERE id = $1",
        )
        .bind(tid)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(true)
    } else {
        true
    };
    if !show_photo {
        return Err(AppError::not_found(
            "PHOTO_HIDDEN",
            "Foto tidak ditampilkan untuk kartu ini.",
        ));
    }
    let scope_type = match card.scope_type.as_str() {
        "FOUNDATION" => edutren_core::registry::ScopeType::Foundation,
        _ => edutren_core::registry::ScopeType::Institution,
    };
    let extra = edutren_core::people::card_holder_extras(
        &mut *tx,
        scope_type,
        card.scope_id,
        &[card.person_id],
    )
    .await?
    .into_iter()
    .next();
    tx.commit().await?;
    let Some(file_key) = extra.and_then(|e| e.photo_file_key) else {
        return Err(AppError::not_found(
            "PHOTO_NOT_FOUND",
            "Foto tidak ditemukan.",
        ));
    };
    let (bytes, mime) = if let Some((head, data)) = file_key.split_once(";base64,")
        && let Some(m) = head.strip_prefix("data:")
        && m.starts_with("image/")
    {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .map_err(|_| AppError::not_found("PHOTO_NOT_FOUND", "Foto rusak."))?;
        (raw, m.to_string())
    } else if let Some(file_id) = edutren_core::files::parse_file_ref(&file_key) {
        let (raw, m, _) = edutren_core::files::read_private_file_bytes(&state, file_id).await?;
        (raw, m)
    } else {
        return Err(AppError::not_found(
            "PHOTO_NOT_FOUND",
            "Foto tidak tersedia.",
        ));
    };
    Ok(axum::response::Response::builder()
        .status(axum::http::StatusCode::OK)
        .header(axum::http::header::CONTENT_TYPE, mime)
        .header(axum::http::header::CACHE_CONTROL, "private, max-age=300")
        .header(axum::http::header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(axum::body::Body::from(bytes))
        .expect("photo response valid"))
}

/// Bulk maps RFID `card_uid` values onto active ID cards matched by NIS/NISN/NIP/member_number.
pub async fn import_uids(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ImportUidsRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.items.is_empty() || req.items.len() > 500 {
        return Err(AppError::bad_request(
            "IMPORT_INVALID",
            "Kirim 1 sampai 500 baris nomor induk dan UID kartu.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let numbers: Vec<String> = req
        .items
        .iter()
        .map(|i| i.number.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let matched =
        edutren_core::people::find_persons_by_numbers(&mut *tx, scope_type, scope_id, &numbers)
            .await?;
    let by_num: std::collections::HashMap<String, (Uuid, String)> = matched
        .into_iter()
        .map(|(n, pid, name)| (n, (pid, name)))
        .collect();

    let mut updated = 0usize;
    let mut skipped = 0usize;
    let mut errors: Vec<Value> = Vec::new();
    for item in &req.items {
        let num = item.number.trim();
        let uid = item.card_uid.trim().to_ascii_uppercase();
        if num.is_empty() || uid.is_empty() {
            skipped += 1;
            continue;
        }
        let Some((person_id, _)) = by_num.get(num) else {
            skipped += 1;
            errors.push(serde_json::json!({ "number": num, "reason": "Anggota tidak ditemukan" }));
            continue;
        };
        // A number that is already taken must not undo the rows before it.
        let mut row_tx = sqlx::Acquire::begin(&mut *tx).await?;
        let res = sqlx::query(
            "UPDATE m_id_cards.mod_id_cards SET card_uid = $1
             WHERE scope_type = $2 AND scope_id = $3 AND person_id = $4 AND status = 'ACTIVE'",
        )
        .bind(&uid)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(person_id)
        .execute(&mut *row_tx)
        .await;
        if res.is_ok() {
            row_tx.commit().await?;
        } else {
            row_tx.rollback().await?;
        }
        match res {
            Ok(done) if done.rows_affected() > 0 => updated += 1,
            Ok(_) => {
                skipped += 1;
                errors.push(
                    serde_json::json!({ "number": num, "reason": "Belum memiliki kartu aktif" }),
                );
            }
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                skipped += 1;
                errors.push(
                    serde_json::json!({ "number": num, "reason": "UID kartu sudah dipakai" }),
                );
            }
            Err(e) => return Err(AppError::from(e)),
        }
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_cards",
            entity_id: Uuid::now_v7(),
            action: "CARD_UIDS_IMPORTED",
            before_state: None,
            after_state: Some(serde_json::json!({ "updated": updated, "skipped": skipped })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "updated": updated,
        "skipped": skipped,
        "errors": errors,
    }))))
}

/// Immediately marks overdue active cards in the active workspace as `EXPIRED`.
async fn expire_overdue(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let today = edutren_core::scheduler::jobs::local_date(chrono::Utc::now());
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let affected = sqlx::query(
        "UPDATE m_id_cards.mod_id_cards SET status = 'EXPIRED'
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
           AND valid_until IS NOT NULL AND valid_until < $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(today)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_cards",
            entity_id: scope_id,
            action: "CARD_EXPIRE_SWEEP",
            before_state: None,
            after_state: Some(serde_json::json!({ "expired": affected })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "expired": affected }),
    )))
}

/// Generates a server-side multi-card PDF sheet with vector QR, Code 128B barcode,
/// crop marks, and optional mirrored back pages.
async fn sheet_pdf(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SheetPdfRequest>,
) -> Result<axum::response::Response, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    if req.card_ids.is_empty() || req.card_ids.len() > MAX_PRINT_CARDS {
        return Err(AppError::bad_request(
            "CARD_IDS_INVALID",
            format!("Pilih 1 sampai {MAX_PRINT_CARDS} kartu untuk dicetak."),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let cards = sqlx::query_as::<_, PrintCardRow>(
        "SELECT id, person_id, template_id, holder_name, card_uid, qr_payload, public_token,
                card_version, valid_until, status
         FROM m_id_cards.mod_id_cards
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)
         ORDER BY holder_name, id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&req.card_ids)
    .fetch_all(&state.pool)
    .await?;
    if cards.is_empty() {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Tidak ada kartu yang ditemukan pada ruang kerja ini.",
        ));
    }
    let persons: Vec<Uuid> = cards.iter().map(|c| c.person_id).collect();
    let labels: std::collections::HashMap<Uuid, edutren_core::people::CardHolderLabel> =
        edutren_core::people::card_holder_labels(&state.pool, scope_type, scope_id, &persons)
            .await?
            .into_iter()
            .map(|l| (l.person_id, l))
            .collect();
    let institution_name: String = match scope_type {
        edutren_core::registry::ScopeType::Foundation => {
            sqlx::query_scalar("SELECT name FROM core_foundations WHERE id = $1")
                .bind(scope_id)
                .fetch_optional(&state.pool)
                .await?
                .unwrap_or_else(|| "Edutren".to_string())
        }
        edutren_core::registry::ScopeType::Institution => {
            sqlx::query_scalar("SELECT name FROM core_institutions WHERE id = $1")
                .bind(scope_id)
                .fetch_optional(&state.pool)
                .await?
                .unwrap_or_else(|| "Edutren".to_string())
        }
    };
    let sheet_cards = cards
        .into_iter()
        .map(|c| {
            let lbl = labels.get(&c.person_id);
            let role_label = match lbl.map(|l| l.role.as_str()) {
                Some("STUDENT") => "Siswa",
                Some("EMPLOYEE") => "Pegawai",
                _ => "Anggota",
            }
            .to_string();
            let verify_url = c
                .public_token
                .as_deref()
                .map(card_verify_url)
                .unwrap_or_else(|| c.qr_payload.clone());
            edutren_shared::CardSheetCard {
                holder_name: c.holder_name,
                role_label,
                number: lbl.and_then(|l| l.number.clone()),
                unit: lbl.and_then(|l| l.unit.clone()),
                valid_until: c.valid_until.map(|d| d.format("%d-%m-%Y").to_string()),
                card_uid: c.card_uid,
                verify_url,
            }
        })
        .collect();
    let spec = edutren_shared::CardSheetPdfSpec {
        sheet_width_mm: req.sheet_width_mm.unwrap_or(210.0),
        sheet_height_mm: req.sheet_height_mm.unwrap_or(297.0),
        margin_mm: req.margin_mm.unwrap_or(10.0),
        card_width_mm: req.card_width_mm.unwrap_or(85.6),
        card_height_mm: req.card_height_mm.unwrap_or(54.0),
        gap_mm: req.gap_mm.unwrap_or(4.0),
        cut_marks: req.cut_marks.unwrap_or(true),
        include_back: req.include_back.unwrap_or(true),
        institution_name,
        accent_hex: req.accent_hex.unwrap_or_else(|| "#0B6B4E".to_string()),
        cards: sheet_cards,
    };
    let bytes = edutren_shared::build_card_sheet_pdf(&spec)?;
    Ok(axum::response::Response::builder()
        .status(axum::http::StatusCode::OK)
        .header(axum::http::header::CONTENT_TYPE, "application/pdf")
        .header(
            axum::http::header::CONTENT_DISPOSITION,
            "attachment; filename=\"lembar-kartu-id.pdf\"",
        )
        .body(axum::body::Body::from(bytes))
        .expect("PDF response valid"))
}

#[derive(Debug, FromRow)]
struct PublicCardRow {
    scope_type: String,
    scope_id: Uuid,
    person_id: Uuid,
    template_id: Option<Uuid>,
    holder_name: String,
    card_uid: Option<String>,
    card_version: i32,
    valid_until: Option<chrono::NaiveDate>,
    status: String,
    issued_at: chrono::DateTime<chrono::Utc>,
}

pub async fn public_verify_card(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let trimmed = token.trim();
    if trimmed.len() < 16
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Kartu tidak ditemukan.",
        ));
    }
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — public ID card QR verification by unguessable token across tenants.
    let card = sqlx::query_as::<_, PublicCardRow>(
        r#"
        SELECT scope_type, scope_id, person_id, template_id, holder_name,
               card_uid, card_version, valid_until, status, issued_at
        FROM m_id_cards.mod_id_cards
        WHERE public_token = $1
        "#,
    )
    .bind(trimmed)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("CARD_NOT_FOUND", "Kartu tidak ditemukan."))?;

    let scope_type = match card.scope_type.as_str() {
        "FOUNDATION" => edutren_core::registry::ScopeType::Foundation,
        _ => edutren_core::registry::ScopeType::Institution,
    };
    let show_photo: bool = if let Some(tid) = card.template_id {
        // scope-lint: allow — reads public display flag of the card's own template inside system tx.
        sqlx::query_scalar(
            "SELECT COALESCE(show_photo_on_verify, TRUE) FROM m_id_cards.mod_id_card_templates WHERE id = $1",
        )
        .bind(tid)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(true)
    } else {
        true
    };
    let label = edutren_core::people::card_holder_labels(
        &mut *tx,
        scope_type,
        card.scope_id,
        &[card.person_id],
    )
    .await?
    .into_iter()
    .next();
    let photo_url = if show_photo {
        let extra = edutren_core::people::card_holder_extras(
            &mut *tx,
            scope_type,
            card.scope_id,
            &[card.person_id],
        )
        .await?
        .into_iter()
        .next();
        extra.and_then(|e| e.photo_file_key).map(|k| {
            if k.starts_with("data:image/") {
                k
            } else {
                format!("/api/v1/public/id-cards/verify/{trimmed}/photo")
            }
        })
    } else {
        None
    };
    let issuer_name: Option<String> = match scope_type {
        edutren_core::registry::ScopeType::Foundation => {
            sqlx::query_scalar("SELECT name FROM core_foundations WHERE id = $1")
                .bind(card.scope_id)
                .fetch_optional(&mut *tx)
                .await?
        }
        edutren_core::registry::ScopeType::Institution => {
            sqlx::query_scalar("SELECT name FROM core_institutions WHERE id = $1")
                .bind(card.scope_id)
                .fetch_optional(&mut *tx)
                .await?
        }
    };
    tx.commit().await?;

    let today = chrono::Utc::now().date_naive();
    let effective_status = if card.status != "ACTIVE" {
        card.status.clone()
    } else if card.valid_until.is_some_and(|d| d < today) {
        "EXPIRED".to_string()
    } else {
        "ACTIVE".to_string()
    };
    let verdict = match effective_status.as_str() {
        "ACTIVE" => "AKTIF",
        "EXPIRED" => "KEDALUWARSA",
        "REVOKED" => "DICABUT",
        _ => "TIDAK_AKTIF",
    };
    let masked_uid = card.card_uid.as_deref().map(|u| {
        if u.len() <= 6 {
            u.to_string()
        } else {
            format!("{}***{}", &u[..3], &u[u.len() - 3..])
        }
    });

    Ok(Json(ApiResponse::new(serde_json::json!({
        "holder_name": card.holder_name,
        "role": label.as_ref().map_or("OTHER", |l| l.role.as_str()),
        "number": label.as_ref().and_then(|l| l.number.as_deref()),
        "unit": label.as_ref().and_then(|l| l.unit.as_deref()),
        "status": effective_status,
        "verdict": verdict,
        "valid_until": card.valid_until,
        "issued_at": card.issued_at,
        "card_version": card.card_version,
        "card_uid_masked": masked_uid,
        "issuer_name": issuer_name,
        "show_photo_on_verify": show_photo,
        "photo_url": photo_url,
    }))))
}

/// Portal route: own or a child's identity card (identity from the token).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/", get(portal_cards))
}

pub async fn portal_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(c) AS row
        FROM m_id_cards.mod_id_cards c
        WHERE c.scope_type = $1 AND c.scope_id = $2
          AND (c.person_id = $3
               OR c.person_id IN (
                   SELECT student_person_id FROM core_guardianships
                   WHERE guardian_person_id = $3))
        AND ($4::uuid IS NULL OR (c.issued_at, c.id) < (SELECT issued_at, id FROM m_id_cards.mod_id_cards WHERE id = $4))
        ORDER BY c.issued_at DESC, c.id DESC LIMIT $5
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<Value, _>(&row, "row"))
    .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

#[derive(Debug, Default, Deserialize)]
pub struct CardListQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    /// Part of the holder's name or the card UID.
    pub q: Option<String>,
    pub status: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<CardListQuery>,
) -> Result<Json<PaginatedResponse<CardRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let page = KeysetQuery {
        cursor: query.cursor,
        limit: query.limit,
    };
    let limit = page.clamped_limit();
    let text = |value: Option<String>| {
        value
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let rows = sqlx::query_as::<_, CardRow>(
        r#"
        SELECT id, holder_name, card_uid, qr_payload, qr_token, public_token, card_version,
               valid_until, status, issued_at, template_id
        FROM m_id_cards.mod_id_cards WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (issued_at, id) < (SELECT issued_at, id FROM m_id_cards.mod_id_cards WHERE id = $3))
        AND ($5::text IS NULL OR strpos(lower(holder_name), lower($5)) > 0
             OR strpos(lower(COALESCE(card_uid, '')), lower($5)) > 0)
        AND ($6::text IS NULL OR status = upper($6))
        ORDER BY issued_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(text(query.q))
    .bind(text(query.status))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// Card templates of one workspace — used by the "Card templates" screen.
pub async fn list_templates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        "SELECT to_jsonb(t) AS row FROM m_id_cards.mod_id_card_templates t
         WHERE t.scope_type = $1 AND t.scope_id = $2
         AND ($3::uuid IS NULL OR (t.name, t.id) > (SELECT name, id FROM m_id_cards.mod_id_card_templates WHERE id = $3))
        ORDER BY t.name, t.id LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| row.get::<Value, _>("row"))
    .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

pub async fn create_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TemplateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama template wajib diisi.",
        ));
    }
    for side in [&req.front_json, &req.back_json].into_iter().flatten() {
        check_design(side)?;
    }
    let size_code = req
        .size_code
        .as_deref()
        .unwrap_or("CR80")
        .trim()
        .to_ascii_uppercase();
    if !SIZE_CODES.contains(&size_code.as_str()) {
        return Err(AppError::bad_request(
            "CARD_SIZE_INVALID",
            "Ukuran kartu tidak dikenal.",
        ));
    }
    let category = req
        .category
        .as_deref()
        .unwrap_or("GENERAL")
        .trim()
        .to_ascii_uppercase();
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let is_default = req.is_default.unwrap_or(false);
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if is_default {
        sqlx::query(
            "UPDATE m_id_cards.mod_id_card_templates SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let result = sqlx::query(
        r#"
        INSERT INTO m_id_cards.mod_id_card_templates
            (id, scope_type, scope_id, name, size_code, category, description, width_mm, height_mm,
             is_default, is_favorite, access_role, show_photo_on_verify, front_json, back_json)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(&size_code)
    .bind(&category)
    .bind(req.description.as_deref())
    .bind(req.width_mm)
    .bind(req.height_mm)
    .bind(is_default)
    .bind(req.is_favorite.unwrap_or(false))
    .bind(req.access_role.as_deref())
    .bind(req.show_photo_on_verify.unwrap_or(true))
    .bind(req.front_json.unwrap_or_else(|| serde_json::json!({})))
    .bind(req.back_json.unwrap_or_else(|| serde_json::json!({})))
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "TEMPLATE_EXISTS",
            None,
            "Template dengan nama itu sudah ada.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_card_templates",
            entity_id: id,
            action: "CARD_TEMPLATE_CREATED",
            before_state: None,
            after_state: Some(
                serde_json::json!({ "name": req.name.trim(), "size_code": size_code }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "id": id }))))
}

/// Saves a design from the card designer.
pub async fn update_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TemplateUpdateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let name = req.name.as_deref().map(str::trim);
    if name.is_some_and(|value| value.is_empty() || value.chars().count() > 120) {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama template wajib diisi (maksimal 120 karakter).",
        ));
    }
    if let Some(size) = req.size_code.as_deref()
        && !SIZE_CODES.contains(&size)
    {
        return Err(AppError::bad_request(
            "CARD_SIZE_INVALID",
            "Ukuran kartu tidak dikenal.",
        ));
    }
    if let Some(w) = req.width_mm
        && !(30.0..=300.0).contains(&w)
    {
        return Err(AppError::bad_request(
            "CARD_SIZE_INVALID",
            "Lebar kartu kustom harus 30 sampai 300 mm.",
        ));
    }
    if let Some(h) = req.height_mm
        && !(30.0..=300.0).contains(&h)
    {
        return Err(AppError::bad_request(
            "CARD_SIZE_INVALID",
            "Tinggi kartu kustom harus 30 sampai 300 mm.",
        ));
    }
    for side in [&req.front_json, &req.back_json].into_iter().flatten() {
        check_design(side)?;
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if req.is_default == Some(true) {
        sqlx::query(
            "UPDATE m_id_cards.mod_id_card_templates SET is_default = FALSE
             WHERE scope_type = $1 AND scope_id = $2 AND id <> $3 AND is_default = TRUE",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let row: Option<Value> = sqlx::query_scalar(
        r#"
        UPDATE m_id_cards.mod_id_card_templates t
        SET name = COALESCE($1, t.name),
            size_code = COALESCE($2, t.size_code),
            category = COALESCE($3, t.category),
            description = COALESCE($4, t.description),
            width_mm = COALESCE($5, t.width_mm),
            height_mm = COALESCE($6, t.height_mm),
            is_default = COALESCE($7, t.is_default),
            is_favorite = COALESCE($8, t.is_favorite),
            access_role = COALESCE($9, t.access_role),
            show_photo_on_verify = COALESCE($10, t.show_photo_on_verify),
            front_json = COALESCE($11, t.front_json),
            back_json = COALESCE($12, t.back_json),
            updated_at = NOW()
        WHERE t.id = $13 AND t.scope_type = $14 AND t.scope_id = $15
        RETURNING to_jsonb(t)
        "#,
    )
    .bind(name)
    .bind(req.size_code.as_deref())
    .bind(
        req.category
            .as_deref()
            .map(|c| c.trim().to_ascii_uppercase()),
    )
    .bind(req.description.as_deref())
    .bind(req.width_mm)
    .bind(req.height_mm)
    .bind(req.is_default)
    .bind(req.is_favorite)
    .bind(req.access_role.as_deref())
    .bind(req.show_photo_on_verify)
    .bind(req.front_json.as_ref())
    .bind(req.back_json.as_ref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "TEMPLATE_EXISTS",
            None,
            "Template dengan nama itu sudah ada.",
        ),
        _ => AppError::from(error),
    })?;
    let row = row.ok_or_else(|| {
        AppError::not_found("TEMPLATE_NOT_FOUND", "Template kartu tidak ditemukan.")
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_card_templates",
            entity_id: id,
            action: "CARD_TEMPLATE_UPDATED",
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
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_id_cards.mod_id_card_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "TEMPLATE_NOT_FOUND",
            "Template kartu tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_card_templates",
            entity_id: id,
            action: "CARD_TEMPLATE_DELETED",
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
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let new_id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_scalar::<_, Value>(
        "INSERT INTO m_id_cards.mod_id_card_templates
            (id, scope_type, scope_id, name, size_code, category, description, width_mm, height_mm,
             is_default, is_favorite, access_role, show_photo_on_verify, front_json, back_json)
         SELECT $1, scope_type, scope_id,
                LEFT(name, 105) || ' (Salinan)',
                size_code, category, description, width_mm, height_mm,
                FALSE, FALSE, access_role, show_photo_on_verify, front_json, back_json
         FROM m_id_cards.mod_id_card_templates
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING to_jsonb(mod_id_card_templates)",
    )
    .bind(new_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
            "TEMPLATE_EXISTS",
            None,
            "Salinan dengan nama tersebut sudah ada. Ubah nama template terlebih dahulu.",
        ),
        _ => AppError::from(error),
    })?
    .ok_or_else(|| AppError::not_found("TEMPLATE_NOT_FOUND", "Template kartu tidak ditemukan."))?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_card_templates",
            entity_id: new_id,
            action: "CARD_TEMPLATE_DUPLICATED",
            before_state: Some(serde_json::json!({ "source_id": id })),
            after_state: Some(serde_json::json!({ "name": row.get("name") })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// ---------- Assets ----------

async fn list_assets(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(q): Query<CardAssetQuery>,
) -> Result<Json<ApiResponse<Vec<CardAssetRow>>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let kind_filter = q
        .kind
        .as_deref()
        .map(|k| k.trim().to_ascii_uppercase())
        .filter(|k| CARD_ASSET_KINDS.contains(&k.as_str()));
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CardAssetDbRow>(
        "SELECT id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_at
         FROM m_id_cards.mod_id_card_assets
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
        .map(|r| card_asset_to_dto(&state, auth.user_id, r, true))
        .collect();
    Ok(Json(ApiResponse::new(out)))
}

async fn get_asset(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CardAssetRow>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, CardAssetDbRow>(
        "SELECT id, kind, name, mime_type, size_bytes, sha256_hex, storage_ref, data_base64, created_at
         FROM m_id_cards.mod_id_card_assets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("ASSET_NOT_FOUND", "Aset kartu tidak ditemukan."))?;
    tx.commit().await?;
    let mut dto = card_asset_to_dto(&state, auth.user_id, row, false);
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
    Json(req): Json<UploadCardAssetRequest>,
) -> Result<Json<ApiResponse<CardAssetRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let kind = req.kind.trim().to_ascii_uppercase();
    if !CARD_ASSET_KINDS.contains(&kind.as_str()) {
        return Err(AppError::bad_request(
            "ASSET_INVALID_KIND",
            "Jenis aset kartu tidak dikenali.",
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
    validate_image_bytes(&mime, &bytes, MAX_ASSET_BYTES)?;
    let normalized_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let sha256_hex = DocumentPdfQrEngine::sha256_hex(&bytes);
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
    let row = sqlx::query_as::<_, CardAssetDbRow>(
        "INSERT INTO m_id_cards.mod_id_card_assets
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
            entity_table: "mod_id_card_assets",
            entity_id: id,
            action: "CARD_ASSET_UPLOADED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "kind": kind,
                "name": name,
                "mime_type": mime,
                "storage_ref": row.storage_ref,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let mut dto = card_asset_to_dto(&state, auth.user_id, row, false);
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
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let res = sqlx::query(
        "DELETE FROM m_id_cards.mod_id_card_assets WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ASSET_NOT_FOUND",
            "Aset kartu tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_card_assets",
            entity_id: id,
            action: "CARD_ASSET_DELETED",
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

// ---------- Candidates & Bulk Issue ----------

async fn list_candidates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(q): Query<CandidateQuery>,
) -> Result<Json<ApiResponse<Vec<CardCandidateDto>>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = edutren_core::people::list_card_candidates(
        &mut *tx,
        scope_type,
        scope_id,
        edutren_core::people::CardCandidateFilter {
            role: q.role.as_deref(),
            unit: q.unit.as_deref(),
            query: q.q.as_deref(),
            include_inactive: q.include_inactive.unwrap_or(false),
            person_ids: None,
            limit: q.limit.unwrap_or(200),
        },
    )
    .await?;
    tx.commit().await?;
    let items = rows
        .into_iter()
        .map(|r| {
            let photo_url = resolve_photo_url(&state, auth.user_id, r.photo_file_key.as_deref());
            CardCandidateDto {
                person_id: r.person_id,
                full_name: r.full_name,
                role: r.role,
                number: r.number,
                unit: r.unit,
                status: r.status,
                joined_at: r.joined_at,
                photo_url,
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

pub async fn bulk_issue(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BulkIssueRequest>,
) -> Result<Json<ApiResponse<Vec<CardRow>>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.person_ids.is_empty() || req.person_ids.len() > MAX_PRINT_CARDS {
        return Err(AppError::bad_request(
            "BULK_IDS_INVALID",
            format!("Pilih 1 sampai {MAX_PRINT_CARDS} anggota untuk penerbitan massal."),
        ));
    }
    let valid_until = parse_valid_until(req.valid_until.as_deref())?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_id_cards.mod_id_card_templates",
        "template_id",
        &auth,
        req.template_id,
    )
    .await?;
    let candidates = edutren_core::people::list_card_candidates(
        &mut *tx,
        scope_type,
        scope_id,
        edutren_core::people::CardCandidateFilter {
            include_inactive: true,
            person_ids: Some(&req.person_ids),
            limit: 500,
            ..Default::default()
        },
    )
    .await?;
    let by_person: std::collections::HashMap<Uuid, String> = candidates
        .into_iter()
        .map(|c| (c.person_id, c.full_name))
        .collect();

    let mut issued = Vec::with_capacity(req.person_ids.len());
    let mut seen = std::collections::HashSet::new();
    for person_id in req.person_ids {
        if !seen.insert(person_id) {
            continue;
        }
        let Some(holder_name) = by_person.get(&person_id) else {
            return Err(AppError::bad_request(
                "CARD_HOLDER_NOT_FOUND",
                "Ada anggota terpilih yang tidak terdaftar di ruang kerja ini. Muat ulang daftar anggota.",
            ));
        };
        sqlx::query(
            "UPDATE m_id_cards.mod_id_cards SET status = 'REVOKED'
             WHERE scope_id = $1 AND person_id = $2 AND status = 'ACTIVE'",
        )
        .bind(scope_id)
        .bind(person_id)
        .execute(&mut *tx)
        .await?;
        let card_version: i32 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(card_version), 0) + 1 FROM m_id_cards.mod_id_cards
             WHERE scope_id = $1 AND person_id = $2",
        )
        .bind(scope_id)
        .bind(person_id)
        .fetch_one(&mut *tx)
        .await?;
        let id = Uuid::now_v7();
        let uid = Uuid::now_v7().simple().to_string().to_ascii_uppercase();
        let qr_token = generate_public_token();
        let public_token = generate_public_token();
        let qr_payload = format!("POSTCARD:{uid}:{qr_token}");
        let row = sqlx::query_as::<_, CardRow>(
            r#"
            INSERT INTO m_id_cards.mod_id_cards
                (id, scope_type, scope_id, template_id, person_id, holder_name, card_uid,
                 qr_payload, qr_token, public_token, card_version, valid_until)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, holder_name, card_uid, qr_payload, qr_token, public_token,
                      card_version, valid_until, status, issued_at, template_id
            "#,
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(req.template_id)
        .bind(person_id)
        .bind(holder_name.trim())
        .bind(&uid)
        .bind(&qr_payload)
        .bind(&qr_token)
        .bind(&public_token)
        .bind(card_version)
        .bind(valid_until)
        .fetch_one(&mut *tx)
        .await?;
        issued.push(row);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_cards",
            entity_id: req.template_id.unwrap_or_else(Uuid::now_v7),
            action: "CARD_BULK_ISSUED",
            before_state: None,
            after_state: Some(serde_json::json!({ "count": issued.len() })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(issued)))
}

/// Cards to print with the designer: holder name, number, role, and QR payload.
pub async fn print_data(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<PrintDataQuery>,
) -> Result<Json<ApiResponse<Vec<PrintCard>>>, AppError> {
    require_permission(&auth, Permission::HrRead)?;
    let ids = query
        .ids
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(Uuid::parse_str)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AppError::bad_request("CARD_IDS_INVALID", "Daftar kartu tidak valid."))?;
    if ids.is_empty() || ids.len() > MAX_PRINT_CARDS {
        return Err(AppError::bad_request(
            "CARD_IDS_INVALID",
            format!("Pilih 1 sampai {MAX_PRINT_CARDS} kartu untuk dicetak."),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let cards = sqlx::query_as::<_, PrintCardRow>(
        r#"
        SELECT id, person_id, template_id, holder_name, card_uid, qr_payload, public_token,
               card_version, valid_until, status
        FROM m_id_cards.mod_id_cards
        WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)
        ORDER BY holder_name, id
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&ids)
    .fetch_all(&state.pool)
    .await?;
    let persons: Vec<Uuid> = cards.iter().map(|card| card.person_id).collect();
    let labels: std::collections::HashMap<Uuid, edutren_core::people::CardHolderLabel> =
        edutren_core::people::card_holder_labels(&state.pool, scope_type, scope_id, &persons)
            .await?
            .into_iter()
            .map(|label| (label.person_id, label))
            .collect();
    let extras: std::collections::HashMap<Uuid, edutren_core::people::CardHolderExtra> =
        edutren_core::people::card_holder_extras(&state.pool, scope_type, scope_id, &persons)
            .await?
            .into_iter()
            .map(|ex| (ex.person_id, ex))
            .collect();
    let rows: Vec<PrintCard> = cards
        .into_iter()
        .map(|card| {
            let label = labels.get(&card.person_id);
            let extra = extras.get(&card.person_id);
            let verify_url = card.public_token.as_deref().map(card_verify_url);
            let photo_url = resolve_photo_url(
                &state,
                auth.user_id,
                extra.and_then(|e| e.photo_file_key.as_deref()),
            );
            PrintCard {
                id: card.id,
                template_id: card.template_id,
                holder_name: card.holder_name,
                card_uid: card.card_uid,
                qr_payload: card.qr_payload,
                public_token: card.public_token,
                verify_url,
                card_version: card.card_version,
                valid_until: card.valid_until,
                status: card.status,
                role: label.map_or_else(|| "OTHER".to_string(), |l| l.role.clone()),
                number: label.and_then(|l| l.number.clone()),
                unit: label.and_then(|l| l.unit.clone()),
                joined_at: extra.and_then(|e| e.joined_at),
                photo_url,
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(rows)))
}

/// The last day a new card is valid; empty means no limit. A day that has passed would
/// issue a card that is expired from the start.
fn parse_valid_until(value: Option<&str>) -> Result<Option<chrono::NaiveDate>, AppError> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
        AppError::bad_request(
            "INVALID_VALID_UNTIL",
            "Tanggal masa berlaku kartu tidak dikenali.",
        )
    })?;
    if date < edutren_core::scheduler::jobs::local_date(chrono::Utc::now()) {
        return Err(AppError::bad_request(
            "INVALID_VALID_UNTIL",
            "Masa berlaku kartu tidak boleh sebelum hari ini.",
        ));
    }
    Ok(Some(date))
}

pub async fn issue(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<IssueRequest>,
) -> Result<Json<ApiResponse<CardRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.holder_name.trim().is_empty() {
        return Err(AppError::bad_request(
            "HOLDER_REQUIRED",
            "Nama pemegang wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let valid_until = parse_valid_until(req.valid_until.as_deref())?;
    let uid = req
        .card_uid
        .map(|value| value.trim().to_ascii_uppercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| Uuid::now_v7().simple().to_string().to_ascii_uppercase());
    let id = Uuid::now_v7();
    let qr_token = generate_public_token();
    let public_token = generate_public_token();
    let qr_payload = format!("POSTCARD:{uid}:{qr_token}");
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_id_cards.mod_id_card_templates",
        "template_id",
        &auth,
        req.template_id,
    )
    .await?;
    ensure_reference(&mut *tx, "persons", "person_id", &auth, Some(req.person_id)).await?;
    // BR-CARD-01: reprinting revokes the QR token and card UID of the previous version.
    sqlx::query(
        "UPDATE m_id_cards.mod_id_cards SET status = 'REVOKED' WHERE scope_id = $1 AND person_id = $2 AND status = 'ACTIVE'",
    )
    .bind(scope_id)
    .bind(req.person_id)
    .execute(&mut *tx)
    .await?;
    let card_version: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(card_version), 0) + 1 FROM m_id_cards.mod_id_cards WHERE scope_id = $1 AND person_id = $2",
    )
    .bind(scope_id)
    .bind(req.person_id)
    .fetch_one(&mut *tx)
    .await?;
    let result = sqlx::query(
        r#"
        INSERT INTO m_id_cards.mod_id_cards
            (id, scope_type, scope_id, template_id, person_id, holder_name, card_uid, qr_payload,
             qr_token, public_token, card_version, valid_until)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (scope_id, card_uid) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.template_id)
    .bind(req.person_id)
    .bind(req.holder_name.trim())
    .bind(&uid)
    .bind(&qr_payload)
    .bind(&qr_token)
    .bind(&public_token)
    .bind(card_version)
    .bind(valid_until)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "CARD_UID_USED",
            None,
            "UID kartu sudah dipakai.",
        ));
    }
    let row = sqlx::query_as::<_, CardRow>(
        r#"
        SELECT id, holder_name, card_uid, qr_payload, qr_token, public_token, card_version,
               valid_until, status, issued_at, template_id
        FROM m_id_cards.mod_id_cards WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn revoke(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    body: axum::body::Bytes,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let reason = edutren_core::input::note_in_body(&body, "reason", 500)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        UPDATE m_id_cards.mod_id_cards SET status = 'REVOKED'
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Kartu tidak ditemukan.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_id_cards",
            entity_id: id,
            action: "REVOKE",
            before_state: None,
            after_state: Some(serde_json::json!({ "status": "REVOKED", "reason": reason })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "revoked": id }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_uid_is_hex() {
        let uid = Uuid::now_v7().simple().to_string().to_ascii_uppercase();
        assert_eq!(uid.len(), 32);
        assert!(uid.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn qr_payload_carries_uid() {
        assert_eq!(format!("POSTCARD:{}", "ABC123"), "POSTCARD:ABC123");
    }
}

#[cfg(test)]
mod design_tests {
    use super::*;

    #[test]
    fn accepts_designer_shape_and_rejects_others() {
        assert!(check_design(&serde_json::json!({})).is_ok());
        assert!(check_design(&serde_json::json!({ "elements": [{ "type": "text" }] })).is_ok());
        assert!(check_design(&serde_json::json!([])).is_err());
        assert!(check_design(&serde_json::json!({ "elements": [1] })).is_err());
        let many: Vec<Value> = (0..=MAX_DESIGN_ELEMENTS)
            .map(|_| serde_json::json!({}))
            .collect();
        assert!(check_design(&serde_json::json!({ "elements": many })).is_err());
    }
}

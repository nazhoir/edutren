use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    files,
    middleware::{ADMIN_ROLES, AuthContext, HR_ROLES, require_roles},
    ports::SignedDocumentOutcome,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, DocumentPdfQrEngine};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub title: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct RevokeRequest {
    pub reason: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct DocumentRow {
    pub id: Uuid,
    pub title: String,
    pub sha256_hex: String,
    pub verification_url: String,
    pub status: String,
    pub signed_at: chrono::DateTime<chrono::Utc>,
    pub document_meta_json: serde_json::Value,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/upload-pdf", post(upload_external_pdf))
        .route("/{id}/pdf", get(pdf))
        .route("/{id}/pdf-link", post(pdf_link))
        .route("/{id}/revoke", post(revoke))
        .route("/{id}/signers", get(list_signers).post(add_signer))
        .route("/{id}/sign", post(co_sign))
}

#[derive(Debug, Serialize, FromRow)]
pub struct SignerRow {
    pub id: Uuid,
    pub document_id: Uuid,
    pub signer_user_id: Option<Uuid>,
    pub signer_name: String,
    pub signer_role: Option<String>,
    pub step_order: i32,
    pub status: String,
    pub signed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddSignerRequest {
    #[serde(default)]
    pub signer_user_id: Option<Uuid>,
    pub signer_name: String,
    #[serde(default)]
    pub signer_role: Option<String>,
    #[serde(default)]
    pub step_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CoSignRequest {
    #[serde(default)]
    pub signer_id: Option<Uuid>,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SignerBlockPlacement {
    #[serde(default = "default_page")]
    pub page: usize,
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default = "default_sig_width_mm")]
    pub width_mm: f64,
    #[serde(default = "default_sig_height_mm")]
    pub height_mm: f64,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ExternalSignerSpec {
    pub signer_user_id: Uuid,
    pub signer_name: String,
    #[serde(default)]
    pub signer_role: Option<String>,
    #[serde(default)]
    pub step_order: Option<i32>,
    #[serde(default)]
    pub placement: Option<SignerBlockPlacement>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct QrPlacement {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_page")]
    pub page: usize,
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default = "default_size_mm")]
    pub size_mm: f64,
    #[serde(default)]
    pub paper: Option<String>,
    #[serde(default)]
    pub orientation: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_page() -> usize {
    1
}

fn default_size_mm() -> f64 {
    24.0
}

fn default_sig_width_mm() -> f64 {
    52.0
}

fn default_sig_height_mm() -> f64 {
    24.0
}

#[derive(Debug, Deserialize)]
pub struct UploadExternalPdfRequest {
    pub title: String,
    /// Base64 PDF payload (with or without `data:application/pdf;base64,` prefix).
    pub pdf_base64: String,
    #[serde(default)]
    pub signers: Option<Vec<ExternalSignerSpec>>,
    #[serde(default)]
    pub qr_placement: Option<QrPlacement>,
    #[serde(default)]
    pub paper: Option<String>,
    #[serde(default)]
    pub orientation: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub document_meta_json: Option<serde_json::Value>,
}

fn normalize_paper(raw: Option<&str>) -> String {
    raw.map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| matches!(s.as_str(), "A4" | "F4" | "LETTER" | "LEGAL" | "A5"))
        .unwrap_or_else(|| "A4".to_string())
}

fn normalize_orientation(raw: Option<&str>) -> &'static str {
    match raw {
        Some("landscape") => "landscape",
        _ => "portrait",
    }
}

fn normalize_qr_placement(
    raw: Option<QrPlacement>,
    fallback_paper: &str,
    fallback_orientation: &str,
) -> Option<serde_json::Value> {
    let p = raw?;
    if !p.enabled {
        return None;
    }
    let page = p.page.clamp(1, 500);
    let size_mm = p.size_mm.clamp(14.0, 55.0);
    let x_mm = p.x_mm.clamp(0.0, 550.0);
    let y_mm = p.y_mm.clamp(0.0, 550.0);
    let paper = p
        .paper
        .as_deref()
        .map(|s| normalize_paper(Some(s)))
        .unwrap_or_else(|| fallback_paper.to_string());
    let orientation = p
        .orientation
        .as_deref()
        .map(|s| normalize_orientation(Some(s)))
        .unwrap_or(fallback_orientation);
    let label = p
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>());
    Some(serde_json::json!({
        "page": page,
        "x_mm": (x_mm * 2.0).round() / 2.0,
        "y_mm": (y_mm * 2.0).round() / 2.0,
        "size_mm": (size_mm * 2.0).round() / 2.0,
        "paper": paper,
        "orientation": orientation,
        "label": label,
    }))
}

fn normalize_signer_placement(raw: Option<&SignerBlockPlacement>) -> Option<serde_json::Value> {
    let p = raw?;
    Some(serde_json::json!({
        "page": p.page.clamp(1, 500),
        "x_mm": (p.x_mm.clamp(0.0, 550.0) * 2.0).round() / 2.0,
        "y_mm": (p.y_mm.clamp(0.0, 550.0) * 2.0).round() / 2.0,
        "width_mm": (p.width_mm.clamp(25.0, 120.0) * 2.0).round() / 2.0,
        "height_mm": (p.height_mm.clamp(12.0, 60.0) * 2.0).round() / 2.0,
    }))
}

const MAX_EXTERNAL_PDF_BYTES: usize = 5 * 1024 * 1024;

/// Port helper for `mod-letters`: fetches exact sealed PDF bytes so signed letters
/// always serve the immutable document that matches the public QR hash.
pub async fn sealed_pdf_bytes(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    doc_id: Uuid,
) -> Result<Vec<u8>, AppError> {
    sqlx::query_scalar(
        "SELECT pdf_bytes FROM m_sign.mod_sign_documents
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(doc_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tersegel tidak ditemukan."))
}

/// Seals an externally uploaded PDF (validates `%PDF-` magic bytes and max size 5 MB),
/// records requested sequential signer slots, and stores signature/QR placement metadata.
pub async fn upload_external_pdf(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UploadExternalPdfRequest>,
) -> Result<Json<ApiResponse<DocumentRow>>, AppError> {
    require_roles(&auth, HR_ROLES)?;
    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::bad_request(
            "DOCUMENT_INCOMPLETE",
            "Judul dokumen wajib diisi (maksimal 200 karakter).",
        ));
    }
    let raw_b64 = req
        .pdf_base64
        .split_once(";base64,")
        .map_or(req.pdf_base64.as_str(), |(_, data)| data)
        .trim();
    let pdf_bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, raw_b64)
        .map_err(|_| AppError::bad_request("PDF_INVALID", "Isi PDF base64 tidak valid."))?;
    if pdf_bytes.is_empty() || pdf_bytes.len() > MAX_EXTERNAL_PDF_BYTES {
        return Err(AppError::bad_request(
            "PDF_INVALID_SIZE",
            "Ukuran PDF harus antara 1 byte sampai 5 MB.",
        ));
    }
    if !pdf_bytes.starts_with(b"%PDF-") {
        return Err(AppError::bad_request(
            "PDF_INVALID_MAGIC",
            "Berkas yang diunggah bukan dokumen PDF yang valid.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let ref_paper = normalize_paper(req.paper.as_deref());
    let ref_orientation = normalize_orientation(req.orientation.as_deref());
    let mut signature_blocks: Vec<serde_json::Value> = Vec::new();
    let signer_specs: Vec<NewSignerSpec> = match req.signers {
        Some(list) if !list.is_empty() => {
            if list.len() > 12 {
                return Err(AppError::bad_request(
                    "SIGNER_LIMIT_EXCEEDED",
                    "Maksimal 12 penanda tangan per dokumen.",
                ));
            }
            let mut out = Vec::with_capacity(list.len());
            for (idx, item) in list.into_iter().enumerate() {
                let name = item.signer_name.trim().to_string();
                if name.is_empty() || name.chars().count() > 160 {
                    return Err(AppError::bad_request(
                        "SIGNER_NAME_INVALID",
                        "Nama penanda tangan wajib diisi (maksimal 160 karakter).",
                    ));
                }
                let valid_user: bool = sqlx::query_scalar(
                    "SELECT EXISTS (
                        SELECT 1 FROM core_context_memberships m
                        JOIN core_users u ON u.id = m.user_id
                        WHERE m.user_id = $1 AND m.is_active = TRUE AND u.is_active = TRUE
                          AND m.scope_type = $2
                          AND (($2 = 'FOUNDATION' AND m.foundation_id = $3)
                               OR ($2 = 'INSTITUTION' AND m.institution_id = $3))
                    )",
                )
                .bind(item.signer_user_id)
                .bind(scope_type.as_str())
                .bind(scope_id)
                .fetch_one(&state.pool)
                .await?;
                if !valid_user {
                    return Err(AppError::bad_request(
                        "SIGNER_USER_INVALID",
                        format!(
                            "Akun penanda tangan untuk '{name}' tidak aktif atau bukan anggota ruang kerja ini."
                        ),
                    ));
                }
                let step_order = item.step_order.unwrap_or((idx + 1) as i32).max(1);
                let role_clean = item
                    .signer_role
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                if let Some(placed) = normalize_signer_placement(item.placement.as_ref()) {
                    signature_blocks.push(serde_json::json!({
                        "step_order": step_order,
                        "signer_name": name,
                        "signer_role": role_clean,
                        "page": placed["page"],
                        "x_mm": placed["x_mm"],
                        "y_mm": placed["y_mm"],
                        "width_mm": placed["width_mm"],
                        "height_mm": placed["height_mm"],
                    }));
                }
                out.push(NewSignerSpec {
                    signer_user_id: Some(item.signer_user_id),
                    signer_name: name,
                    signer_role: role_clean,
                    step_order,
                    initial_status: "PENDING",
                });
            }
            out
        }
        _ => Vec::new(),
    };

    let mut meta = match req.document_meta_json {
        Some(serde_json::Value::Object(map)) => serde_json::Value::Object(map),
        _ => serde_json::json!({}),
    };
    if let Some(obj) = meta.as_object_mut() {
        obj.insert("paper".into(), serde_json::Value::String(ref_paper.clone()));
        obj.insert(
            "orientation".into(),
            serde_json::Value::String(ref_orientation.to_string()),
        );
        if let Some(qr) = normalize_qr_placement(req.qr_placement, &ref_paper, ref_orientation) {
            obj.insert("qr_placement".into(), qr);
        }
        if !signature_blocks.is_empty() {
            obj.insert(
                "signature_blocks".into(),
                serde_json::Value::Array(signature_blocks),
            );
        }
        if let Some(note) = req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            obj.insert(
                "note".into(),
                serde_json::Value::String(note.chars().take(500).collect()),
            );
        }
        if !signer_specs.is_empty() {
            let names: Vec<String> = signer_specs.iter().map(|s| s.signer_name.clone()).collect();
            obj.insert("signer_names".into(), serde_json::json!(names));
        }
    }

    let token = generate_verification_token();
    let verify_url = token_verification_url(&public_base_url_for(&state), &token);
    let id = issue_document_with_options(
        &state,
        &auth,
        title,
        &format!("PDF:{title}"),
        SignDocumentOptions {
            verification_token: Some(token),
            verification_url: Some(verify_url),
            pdf_bytes: Some(pdf_bytes),
            document_meta_json: Some(meta),
        },
    )
    .await?;
    if !signer_specs.is_empty() {
        let _ = create_signers_for_document(&state, &auth, id, signer_specs).await?;
    }
    let row = sqlx::query_as::<_, DocumentRow>(
        r#"
        SELECT id, title, sha256_hex, verification_url, status, signed_at,
               COALESCE(document_meta_json, '{}'::jsonb) AS document_meta_json
        FROM m_sign.mod_sign_documents WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Routes that need no login: anyone holding a printed QR can check a document
/// (BR-GOV-02, TC-GOV-02). Mounted outside the module guard.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/verify/{id}", get(public_verify))
        .route("/verify/{id}/check-file", post(public_check_file))
        .route("/verify/token/{token}", get(public_verify_by_token))
        .route(
            "/verify/token/{token}/check-file",
            post(public_check_file_by_token),
        )
        .route("/verify/pdf/{token}", get(pdf_by_link))
}

/// Options passed when sealing a letter or structured document with custom PDF bytes,
/// an unguessable verification token, and non-sensitive public metadata.
#[derive(Debug, Default, Clone)]
pub struct SignDocumentOptions {
    pub verification_token: Option<String>,
    pub verification_url: Option<String>,
    pub pdf_bytes: Option<Vec<u8>>,
    pub document_meta_json: Option<serde_json::Value>,
}

/// Issues a fresh unguessable 64-hex verification token (244 random bits via two UUIDv4s).
pub fn generate_verification_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn token_verification_url(base_url: &str, token: &str) -> String {
    format!("{}/verify/token/{token}", base_url.trim_end_matches('/'))
}

fn public_base_url_for(state: &AppState) -> String {
    state
        .config
        .public_app_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(public_base_url)
}

fn public_base_url() -> String {
    std::env::var("PUBLIC_APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Masks the last octet or group of an address so the public page proves who signed
/// without publishing a full IP.
fn mask_ip(ip: &str) -> String {
    if let Some((head, _)) = ip.rsplit_once('.') {
        return format!("{head}.***");
    }
    if let Some((head, _)) = ip.rsplit_once(':') {
        return format!("{}:****", head.trim_end_matches(':'));
    }
    "***".to_string()
}

/// Issues a signed PDF and returns its id. Reused by mod-letters for 1-click signing.
pub async fn issue_document(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    content: &str,
) -> Result<Uuid, AppError> {
    issue_document_with_options(state, auth, title, content, SignDocumentOptions::default()).await
}

/// Issues a signed PDF with optional custom PDF bytes, unguessable verification token,
/// and non-sensitive public metadata shown on the verification page.
pub async fn issue_document_with_options(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    content: &str,
    opts: SignDocumentOptions,
) -> Result<Uuid, AppError> {
    if title.trim().is_empty() || content.trim().is_empty() {
        return Err(AppError::bad_request(
            "DOCUMENT_INCOMPLETE",
            "Judul dan isi dokumen wajib diisi.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let hash = DocumentPdfQrEngine::sha256_hex(content.as_bytes());
    let id = Uuid::now_v7();
    let verification_token = opts
        .verification_token
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(generate_verification_token);
    let verification_url = opts.verification_url.unwrap_or_else(|| {
        DocumentPdfQrEngine::verification_url(&public_base_url_for(state), id, &hash)
    });
    let pdf_bytes = match opts.pdf_bytes {
        Some(bytes) => bytes,
        None => {
            // The letter editor stores sanitized HTML; the minimal PDF only draws plain text lines
            // above the QR, so the body is flattened and capped to what fits on the page.
            let lines = edutren_shared::pdf_qr::body_text_lines(content, 90, 20);
            let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            DocumentPdfQrEngine::build_pdf(title.trim(), &line_refs, &hash, &verification_url)?
        }
    };
    let pdf_sha256 = DocumentPdfQrEngine::sha256_hex(&pdf_bytes);
    let meta = opts
        .document_meta_json
        .unwrap_or_else(|| serde_json::json!({}));

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_sign.mod_sign_documents
            (id, scope_type, scope_id, title, sha256_hex, pdf_sha256, verification_url,
             verification_token, document_meta_json, pdf_bytes, signed_by, ip_address, user_agent)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(title.trim())
    .bind(&hash)
    .bind(&pdf_sha256)
    .bind(&verification_url)
    .bind(&verification_token)
    .bind(&meta)
    .bind(&pdf_bytes)
    .bind(auth.user_id)
    .bind(auth.client_ip.as_deref())
    .bind(auth.user_agent.as_deref())
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_sign_documents",
            entity_id: id,
            action: "SIGN",
            before_state: None,
            after_state: Some(serde_json::json!({ "sha256_hex": hash, "pdf_sha256": pdf_sha256 })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<DocumentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, DocumentRow>(
        r#"
        SELECT id, title, sha256_hex, verification_url, status, signed_at,
               COALESCE(document_meta_json, '{}'::jsonb) AS document_meta_json
        FROM m_sign.mod_sign_documents
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (signed_at, id) < (SELECT signed_at, id FROM m_sign.mod_sign_documents WHERE id = $3))
        ORDER BY signed_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<DocumentRow>>, AppError> {
    require_roles(&auth, HR_ROLES)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = issue_document(&state, &auth, &req.title, &req.content).await?;
    let row = sqlx::query_as::<_, DocumentRow>(
        r#"
        SELECT id, title, sha256_hex, verification_url, status, signed_at,
               COALESCE(document_meta_json, '{}'::jsonb) AS document_meta_json
        FROM m_sign.mod_sign_documents WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn pdf(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let bytes: Vec<u8> = sqlx::query_scalar(
        "SELECT pdf_bytes FROM m_sign.mod_sign_documents WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan."))?;

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/pdf")
        .body(Body::from(bytes))
        .expect("PDF response is valid"))
}

/// Key of PDF links, apart from the links of private files.
fn pdf_link_secret(state: &AppState) -> String {
    format!("sign-pdf:{}", state.config.jwt_access_secret)
}

/// A link of at most 10 minutes that opens the PDF without a session header, so the phone can
/// hand it to the system browser.
pub async fn pdf_link(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_sign.mod_sign_documents
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(AppError::not_found(
            "DOCUMENT_NOT_FOUND",
            "Dokumen tidak ditemukan.",
        ));
    }
    let expires_at = chrono::Utc::now() + chrono::Duration::seconds(files::LINK_TTL_SECS);
    let token = files::sign_link(
        &pdf_link_secret(&state),
        id,
        auth.user_id,
        expires_at.timestamp(),
    );
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_sign_documents",
            entity_id: id,
            action: "PDF_LINK_ISSUED",
            before_state: None,
            after_state: Some(serde_json::json!({ "expires_at": expires_at })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "url": format!("/api/v1/public/verify/pdf/{token}"),
        "expires_at": expires_at,
    }))))
}

pub async fn pdf_by_link(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let files::LinkCheck::Valid { file_id, .. } = files::verify_link(
        &pdf_link_secret(&state),
        &token,
        chrono::Utc::now().timestamp(),
    ) else {
        return Err(AppError::forbidden(
            "FILE_LINK_EXPIRED",
            None,
            "Tautan dokumen sudah kedaluwarsa. Buka lagi dari aplikasi.",
        ));
    };
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — the signed link was issued after the workspace check in `pdf_link`.
    let bytes: Vec<u8> =
        sqlx::query_scalar("SELECT pdf_bytes FROM m_sign.mod_sign_documents WHERE id = $1")
            .bind(file_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan."))?;
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/pdf")
        .header("content-disposition", "inline; filename=\"dokumen.pdf\"")
        .header("cache-control", "no-store")
        .body(Body::from(bytes))
        .expect("PDF response is valid"))
}

/// Revokes a sealed document. The file and hash stay untouched; the revocation is a
/// status change plus a Berita Acara entry in the audit trail (BR-GOV-02).
pub async fn revoke(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RevokeRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    if req.reason.trim().is_empty() {
        return Err(AppError::bad_request(
            "REVOCATION_REASON_REQUIRED",
            "Alasan pencabutan wajib diisi untuk Berita Acara.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        UPDATE m_sign.mod_sign_documents
        SET status = 'REVOKED', revoked_at = NOW(), revoked_by = $1, revocation_note = $2
        WHERE id = $3 AND scope_type = $4 AND scope_id = $5 AND status = 'SEALED'
        "#,
    )
    .bind(auth.user_id)
    .bind(req.reason.trim())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "DOCUMENT_NOT_REVOCABLE",
            "Dokumen tidak ditemukan atau sudah dicabut.",
        ));
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_sign_documents",
            entity_id: id,
            action: "REVOKE",
            before_state: Some(serde_json::json!({ "status": "SEALED" })),
            after_state: Some(serde_json::json!({
                "status": "REVOKED",
                "berita_acara": req.reason.trim()
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "revoked": id,
        "status": "REVOKED"
    }))))
}

#[derive(Debug, Serialize, FromRow)]
struct PublicDocument {
    id: Uuid,
    title: String,
    sha256_hex: String,
    pdf_sha256: Option<String>,
    status: String,
    signed_at: chrono::DateTime<chrono::Utc>,
    ip_address: Option<String>,
    revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    document_meta_json: serde_json::Value,
}

async fn load_public(state: &AppState, id: Uuid) -> Result<PublicDocument, AppError> {
    // The public verification page has no tenant; read with an intentional RLS
    // bypass and only return non-secret columns.
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — public QR verification of documents across tenants (system transaction).
    sqlx::query_as::<_, PublicDocument>(
        r#"
        SELECT id, title, sha256_hex, pdf_sha256, status, signed_at, ip_address,
               revoked_at, COALESCE(document_meta_json, '{}'::jsonb) AS document_meta_json
        FROM m_sign.mod_sign_documents WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan."))
}

async fn load_public_by_token(state: &AppState, token: &str) -> Result<PublicDocument, AppError> {
    let trimmed = token.trim();
    if trimmed.len() < 16
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::not_found(
            "DOCUMENT_NOT_FOUND",
            "Dokumen tidak ditemukan.",
        ));
    }
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — public QR verification by unguessable token across tenants (system transaction).
    sqlx::query_as::<_, PublicDocument>(
        r#"
        SELECT id, title, sha256_hex, pdf_sha256, status, signed_at, ip_address,
               revoked_at, COALESCE(document_meta_json, '{}'::jsonb) AS document_meta_json
        FROM m_sign.mod_sign_documents WHERE verification_token = $1
        "#,
    )
    .bind(trimmed)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan."))
}

async fn load_public_signers(state: &AppState, doc_id: Uuid) -> Vec<SignerRow> {
    let Ok(mut tx) = edutren_core::db::begin_system_tx(&state.pool).await else {
        return Vec::new();
    };
    // scope-lint: allow — public verification shows signer names/status without contact/IP.
    let rows = sqlx::query_as::<_, SignerRow>(
        "SELECT id, document_id, NULL::uuid AS signer_user_id, signer_name, signer_role,
                step_order, status, signed_at, note
         FROM m_sign.mod_sign_signers
         WHERE document_id = $1
         ORDER BY step_order, created_at",
    )
    .bind(doc_id)
    .fetch_all(&mut *tx)
    .await
    .unwrap_or_default();
    let _ = tx.commit().await;
    rows
}

pub async fn list_signers(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<SignerRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, SignerRow>(
        "SELECT id, document_id, signer_user_id, signer_name, signer_role,
                step_order, status, signed_at, note
         FROM m_sign.mod_sign_signers
         WHERE document_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY step_order, created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn add_signer(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AddSignerRequest>,
) -> Result<Json<ApiResponse<SignerRow>>, AppError> {
    require_roles(&auth, HR_ROLES)?;
    let name = req.signer_name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return Err(AppError::bad_request(
            "SIGNER_NAME_INVALID",
            "Nama penanda tangan wajib diisi (maksimal 160 karakter).",
        ));
    }
    let step_order = req.step_order.unwrap_or(1).max(1);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let exists: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_sign.mod_sign_documents
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    match exists.as_deref() {
        Some("SEALED") => {}
        Some(_) => {
            return Err(AppError::conflict(
                "DOCUMENT_NOT_SIGNABLE",
                None,
                "Dokumen sudah dicabut sehingga penanda tangan baru tidak dapat ditambahkan.",
            ));
        }
        None => {
            return Err(AppError::not_found(
                "DOCUMENT_NOT_FOUND",
                "Dokumen tidak ditemukan.",
            ));
        }
    }
    let signer_id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "users",
        "signer_user_id",
        &auth,
        req.signer_user_id,
    )
    .await?;
    let row = sqlx::query_as::<_, SignerRow>(
        "INSERT INTO m_sign.mod_sign_signers
            (id, scope_type, scope_id, document_id, signer_user_id, signer_name, signer_role, step_order)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, document_id, signer_user_id, signer_name, signer_role,
                   step_order, status, signed_at, note",
    )
    .bind(signer_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(req.signer_user_id)
    .bind(name)
    .bind(req.signer_role.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(step_order)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_sign_signers",
            entity_id: signer_id,
            action: "SIGNER_ADDED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "document_id": id,
                "signer_name": name,
                "step_order": step_order
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Clone)]
pub struct NewSignerSpec {
    pub signer_user_id: Option<Uuid>,
    pub signer_name: String,
    pub signer_role: Option<String>,
    pub step_order: i32,
    pub initial_status: &'static str,
}

/// Inserts co-signer slots for a newly sealed document (reused by `mod-letters`).
pub async fn create_signers_for_document(
    state: &AppState,
    auth: &AuthContext,
    document_id: Uuid,
    specs: Vec<NewSignerSpec>,
) -> Result<Vec<SignerRow>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut out = Vec::with_capacity(specs.len());
    for spec in specs {
        let signer_id = Uuid::now_v7();
        let signed_at = if spec.initial_status == "SIGNED" {
            Some(chrono::Utc::now())
        } else {
            None
        };
        let row = sqlx::query_as::<_, SignerRow>(
            "INSERT INTO m_sign.mod_sign_signers
                (id, scope_type, scope_id, document_id, signer_user_id, signer_name,
                 signer_role, step_order, status, signed_at, ip_address, user_agent)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             RETURNING id, document_id, signer_user_id, signer_name, signer_role,
                       step_order, status, signed_at, note",
        )
        .bind(signer_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(document_id)
        .bind(spec.signer_user_id)
        .bind(spec.signer_name.trim())
        .bind(
            spec.signer_role
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(spec.step_order.max(1))
        .bind(spec.initial_status)
        .bind(signed_at)
        .bind(
            (spec.initial_status == "SIGNED")
                .then_some(auth.client_ip.as_deref())
                .flatten(),
        )
        .bind(
            (spec.initial_status == "SIGNED")
                .then_some(auth.user_agent.as_deref())
                .flatten(),
        )
        .fetch_one(&mut *tx)
        .await?;
        out.push(row);
    }
    tx.commit().await?;
    Ok(out)
}

/// Fetches ordered signer slots for a document within the caller's workspace.
pub async fn list_signers_for_document(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    document_id: Uuid,
) -> Result<Vec<SignerRow>, AppError> {
    let rows = sqlx::query_as::<_, SignerRow>(
        "SELECT id, document_id, signer_user_id, signer_name, signer_role,
                step_order, status, signed_at, note
         FROM m_sign.mod_sign_signers
         WHERE document_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY step_order, created_at",
    )
    .bind(document_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

/// Executes a signer's own decision (`SIGNED` or `DECLINED`) in strict `step_order`.
pub async fn execute_co_sign(
    state: &AppState,
    auth: &AuthContext,
    document_id: Uuid,
    signer_id: Option<Uuid>,
    decision: &str,
    note: Option<&str>,
) -> Result<serde_json::Value, AppError> {
    let decision = decision.trim().to_ascii_uppercase();
    if decision != "SIGNED" && decision != "DECLINED" {
        return Err(AppError::bad_request(
            "INVALID_SIGN_DECISION",
            "Keputusan tanda tangan harus SIGNED atau DECLINED.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let signers = sqlx::query_as::<_, SignerRow>(
        "SELECT id, document_id, signer_user_id, signer_name, signer_role,
                step_order, status, signed_at, note
         FROM m_sign.mod_sign_signers
         WHERE document_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY step_order, created_at
         FOR UPDATE",
    )
    .bind(document_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    if signers.is_empty() {
        return Err(AppError::not_found(
            "SIGNER_NOT_FOUND",
            "Daftar penanda tangan belum diatur untuk dokumen ini.",
        ));
    }
    if signers.iter().any(|s| s.status == "DECLINED") {
        return Err(AppError::conflict(
            "DOCUMENT_SIGN_DECLINED",
            None,
            "Dokumen ini sudah ditolak oleh salah satu penanda tangan.",
        ));
    }
    let target = signers
        .iter()
        .find(|s| {
            s.status == "PENDING"
                && match signer_id {
                    Some(sid) => s.id == sid,
                    None => s.signer_user_id == Some(auth.user_id),
                }
        })
        .ok_or_else(|| {
            AppError::forbidden(
                "SIGNER_NOT_AUTHORIZED",
                None,
                "Anda tidak memiliki slot tanda tangan tertunda pada dokumen ini.",
            )
        })?;
    if target.signer_user_id.is_some() && target.signer_user_id != Some(auth.user_id) {
        return Err(AppError::forbidden(
            "SIGNER_NOT_AUTHORIZED",
            None,
            "Slot tanda tangan ini hanya dapat diproses oleh penanda tangan yang bersangkutan.",
        ));
    }
    if target.signer_user_id.is_none() {
        require_roles(auth, HR_ROLES)?;
    }
    let has_earlier_pending = signers
        .iter()
        .any(|s| s.step_order < target.step_order && s.status == "PENDING");
    if has_earlier_pending {
        return Err(AppError::conflict(
            "SIGNER_OUT_OF_ORDER",
            None,
            "Penanda tangan tahap sebelumnya belum menyelesaikan tanda tangan.",
        ));
    }
    let target_id = target.id;
    let clean_note = note.map(str::trim).filter(|s| !s.is_empty());
    sqlx::query(
        "UPDATE m_sign.mod_sign_signers
         SET status = $1, signed_at = NOW(), signer_user_id = COALESCE(signer_user_id, $2),
             ip_address = $3, user_agent = $4, note = $5, updated_at = NOW()
         WHERE id = $6 AND scope_type = $7 AND scope_id = $8",
    )
    .bind(&decision)
    .bind(auth.user_id)
    .bind(auth.client_ip.as_deref())
    .bind(auth.user_agent.as_deref())
    .bind(clean_note)
    .bind(target_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_sign.mod_sign_signers
         WHERE document_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING'",
    )
    .bind(document_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let all_signed = remaining == 0 && decision == "SIGNED";
    if let Some(port) = edutren_core::ports::signed_document_port() {
        let outcome = if all_signed {
            Some(SignedDocumentOutcome::Completed)
        } else if decision == "DECLINED" {
            Some(SignedDocumentOutcome::Declined {
                reason: clean_note.unwrap_or("Ditolak oleh penanda tangan"),
                actor: auth.user_id,
            })
        } else {
            None
        };
        if let Some(outcome) = outcome {
            port.document_settled(&mut tx, scope_type.as_str(), scope_id, document_id, outcome)
                .await?;
        }
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_sign_signers",
            entity_id: target_id,
            action: if decision == "SIGNED" {
                "DOCUMENT_CO_SIGNED"
            } else {
                "DOCUMENT_SIGN_DECLINED"
            },
            before_state: Some(serde_json::json!({ "status": "PENDING" })),
            after_state: Some(serde_json::json!({
                "document_id": document_id,
                "status": decision,
                "remaining_pending": remaining
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(serde_json::json!({
        "document_id": document_id,
        "signer_id": target_id,
        "status": decision,
        "all_signed": all_signed,
        "remaining_pending": remaining,
    }))
}

pub async fn co_sign(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CoSignRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let result = execute_co_sign(
        &state,
        &auth,
        id,
        req.signer_id,
        req.decision.as_deref().unwrap_or("SIGNED"),
        req.note.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse::new(result)))
}

fn public_view(doc: &PublicDocument, signers: &[SignerRow]) -> serde_json::Value {
    let meta = &doc.document_meta_json;
    let has_declined = signers.iter().any(|s| s.status == "DECLINED");
    let pending_count = signers.iter().filter(|s| s.status == "PENDING").count();
    let verdict = if doc.status != "SEALED" {
        "DICABUT"
    } else if has_declined {
        "DITOLAK_PENANDA_TANGAN"
    } else if pending_count > 0 {
        "MENUNGGU_TANDA_TANGAN"
    } else {
        "SAH_DAN_TERSEGEL"
    };
    serde_json::json!({
        "id": doc.id,
        "title": doc.title,
        "verdict": verdict,
        "status": doc.status,
        "sha256_hex": doc.sha256_hex,
        "pdf_sha256": doc.pdf_sha256,
        "signed_at": doc.signed_at,
        "signer_ip": doc.ip_address.as_deref().map(mask_ip),
        "revoked_at": doc.revoked_at,
        "letter_number": meta.get("letter_number"),
        "category": meta.get("category"),
        "letter_date": meta.get("letter_date"),
        "subject": meta.get("subject"),
        "signer_names": meta.get("signer_names"),
        "issuer_name": meta.get("issuer_name"),
        "pending_signers": pending_count,
        "signers": signers.iter().map(|s| serde_json::json!({
            "name": s.signer_name,
            "role": s.signer_role,
            "step_order": s.step_order,
            "status": s.status,
            "signed_at": s.signed_at,
        })).collect::<Vec<_>>(),
    })
}

pub async fn public_verify(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public(&state, id).await?;
    let signers = load_public_signers(&state, doc.id).await;
    Ok(Json(ApiResponse::new(public_view(&doc, &signers))))
}

pub async fn public_verify_by_token(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public_by_token(&state, &token).await?;
    let signers = load_public_signers(&state, doc.id).await;
    Ok(Json(ApiResponse::new(public_view(&doc, &signers))))
}

fn check_file_response(
    doc: &PublicDocument,
    signers: &[SignerRow],
    body: &Bytes,
) -> Json<ApiResponse<serde_json::Value>> {
    let uploaded = DocumentPdfQrEngine::sha256_hex(body);
    let matches = doc.pdf_sha256.as_deref() == Some(uploaded.as_str());
    let mut view = public_view(doc, signers);
    if let Some(map) = view.as_object_mut() {
        map.insert("uploaded_sha256".into(), serde_json::json!(uploaded));
        map.insert("file_matches_seal".into(), serde_json::json!(matches));
        if !matches {
            map.insert("verdict".into(), serde_json::json!("BERKAS_TIDAK_COCOK"));
        }
    }
    Json(ApiResponse::new(view))
}

/// Accepts the raw bytes of a downloaded PDF and reports whether it still matches the
/// sealed original. Changing one byte flips the verdict (TC-GOV-02).
pub async fn public_check_file(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public(&state, id).await?;
    let signers = load_public_signers(&state, doc.id).await;
    Ok(check_file_response(&doc, &signers, &body))
}

pub async fn public_check_file_by_token(
    State(state): State<AppState>,
    Path(token): Path<String>,
    body: Bytes,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public_by_token(&state, &token).await?;
    let signers = load_public_signers(&state, doc.id).await;
    Ok(check_file_response(&doc, &signers, &body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_hash_is_fixed_length() {
        assert_eq!(DocumentPdfQrEngine::sha256_hex(b"isi dokumen").len(), 64);
    }

    #[test]
    fn ip_is_masked_for_public_view() {
        assert_eq!(mask_ip("203.0.113.42"), "203.0.113.***");
        assert_eq!(mask_ip("2001:db8::1"), "2001:db8:****");
    }

    #[test]
    fn one_byte_change_changes_pdf_hash() {
        let a = DocumentPdfQrEngine::sha256_hex(b"%PDF-1.4 sealed");
        let b = DocumentPdfQrEngine::sha256_hex(b"%PDF-1.4 sealed.");
        assert_ne!(a, b);
    }

    #[test]
    fn normalizes_qr_and_signer_placements_separately() {
        let qr = normalize_qr_placement(
            Some(QrPlacement {
                enabled: true,
                page: 0,
                x_mm: -5.0,
                y_mm: 245.2,
                size_mm: 10.0,
                paper: Some("f4".into()),
                orientation: Some("portrait".into()),
                label: Some("  Pindai verifikasi  ".into()),
            }),
            "A4",
            "portrait",
        )
        .expect("qr placement");
        assert_eq!(qr["page"], 1);
        assert_eq!(qr["x_mm"], 0.0);
        assert_eq!(qr["y_mm"], 245.0);
        assert_eq!(qr["size_mm"], 14.0);
        assert_eq!(qr["paper"], "F4");
        assert_eq!(qr["label"], "Pindai verifikasi");

        assert!(
            normalize_qr_placement(
                Some(QrPlacement {
                    enabled: false,
                    page: 1,
                    x_mm: 10.0,
                    y_mm: 10.0,
                    size_mm: 24.0,
                    paper: None,
                    orientation: None,
                    label: None,
                }),
                "A4",
                "portrait",
            )
            .is_none()
        );

        let sig = normalize_signer_placement(Some(&SignerBlockPlacement {
            page: 2,
            x_mm: 135.3,
            y_mm: 220.7,
            width_mm: 10.0,
            height_mm: 99.0,
        }))
        .expect("signer placement");
        assert_eq!(sig["page"], 2);
        assert_eq!(sig["x_mm"], 135.5);
        assert_eq!(sig["y_mm"], 220.5);
        assert_eq!(sig["width_mm"], 25.0);
        assert_eq!(sig["height_mm"], 60.0);
    }
}

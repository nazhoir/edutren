use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_read_permission};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::{ADMIN_ROLES, AuthContext, HR_ROLES, require_roles},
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
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/pdf", get(pdf))
        .route("/{id}/revoke", post(revoke))
}

/// Routes that need no login: anyone holding a printed QR can check a document
/// (BR-GOV-02, TC-GOV-02). Mounted outside the module guard.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/verify/{id}", get(public_verify))
        .route("/verify/{id}/check-file", post(public_check_file))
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
    if title.trim().is_empty() || content.trim().is_empty() {
        return Err(AppError::bad_request(
            "DOCUMENT_INCOMPLETE",
            "Judul dan isi dokumen wajib diisi.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let hash = DocumentPdfQrEngine::sha256_hex(content.as_bytes());
    let id = Uuid::now_v7();
    let verification_url = DocumentPdfQrEngine::verification_url(&public_base_url(), id, &hash);
    // The letter editor stores sanitized HTML; the minimal PDF only draws plain text lines
    // above the QR, so the body is flattened and capped to what fits on the page.
    let lines = edutren_shared::pdf_qr::body_text_lines(content, 90, 20);
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let pdf_bytes =
        DocumentPdfQrEngine::build_pdf(title.trim(), &line_refs, &hash, &verification_url)?;
    let pdf_sha256 = DocumentPdfQrEngine::sha256_hex(&pdf_bytes);

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_sign.mod_sign_documents
            (id, scope_type, scope_id, title, sha256_hex, pdf_sha256, verification_url, pdf_bytes,
             signed_by, ip_address, user_agent)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(title.trim())
    .bind(&hash)
    .bind(&pdf_sha256)
    .bind(&verification_url)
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
        SELECT id, title, sha256_hex, verification_url, status, signed_at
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
        SELECT id, title, sha256_hex, verification_url, status, signed_at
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
}

async fn load_public(state: &AppState, id: Uuid) -> Result<PublicDocument, AppError> {
    // Halaman verifikasi publik tidak punya tenant; baca dengan bypass RLS yang
    // disengaja dan hanya mengembalikan kolom non-rahasia.
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — verifikasi publik QR dokumen lintas tenant (transaksi sistem).
    sqlx::query_as::<_, PublicDocument>(
        r#"
        SELECT id, title, sha256_hex, pdf_sha256, status, signed_at, ip_address, revoked_at
        FROM m_sign.mod_sign_documents WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("DOCUMENT_NOT_FOUND", "Dokumen tidak ditemukan."))
}

fn public_view(doc: &PublicDocument) -> serde_json::Value {
    serde_json::json!({
        "id": doc.id,
        "title": doc.title,
        "verdict": if doc.status == "SEALED" { "SAH_DAN_TERSEGEL" } else { "DICABUT" },
        "status": doc.status,
        "sha256_hex": doc.sha256_hex,
        "pdf_sha256": doc.pdf_sha256,
        "signed_at": doc.signed_at,
        "signer_ip": doc.ip_address.as_deref().map(mask_ip),
        "revoked_at": doc.revoked_at,
    })
}

pub async fn public_verify(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public(&state, id).await?;
    Ok(Json(ApiResponse::new(public_view(&doc))))
}

/// Accepts the raw bytes of a downloaded PDF and reports whether it still matches the
/// sealed original. Changing one byte flips the verdict (TC-GOV-02).
pub async fn public_check_file(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let doc = load_public(&state, id).await?;
    let uploaded = DocumentPdfQrEngine::sha256_hex(&body);
    let matches = doc.pdf_sha256.as_deref() == Some(uploaded.as_str());
    let mut view = public_view(&doc);
    if let Some(map) = view.as_object_mut() {
        map.insert("uploaded_sha256".into(), serde_json::json!(uploaded));
        map.insert("file_matches_seal".into(), serde_json::json!(matches));
        if !matches {
            map.insert("verdict".into(), serde_json::json!("BERKAS_TIDAK_COCOK"));
        }
    }
    Ok(Json(ApiResponse::new(view)))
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
}

//! F1.06 / NFR-SEC-04: private file storage.
//!
//! Personal data files (KTP, KK, diplomas, appointment letters, expense receipts, applicant attachments)
//! are stored in `EDUTREN_PRIVATE_STORAGE_DIR`, separate from public website/blog assets
//! and from the database. The `core_private_files` table (RLS, migration 097) only holds
//! metadata. Downloads use HMAC-SHA256 signed links valid for at most
//! [`LINK_TTL_SECS`] seconds; issuing a link checks the permission for the file's purpose and
//! is recorded in the audit log (`PRIVATE_FILE_LINK_ISSUED`).
//!
//! - `POST /api/v1/files` — upload (base64), write permission per purpose.
//! - `POST /api/v1/files/{id}/link` — issue a temporary download link.
//! - `GET  /api/v1/files/download/{token}` — download; no session, the token proves permission.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine;
use chrono::Utc;
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission},
    state::AppState,
};

/// Umur maksimum tautan unduh (NFR-SEC-04: ≤ 10 menit).
pub const LINK_TTL_SECS: i64 = 600;
/// Maximum file size (after base64 decoding).
pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
/// Body limit of the upload route: base64 adds ±34% plus JSON metadata.
pub const UPLOAD_BODY_LIMIT: usize = MAX_FILE_BYTES / 3 * 4 + 64 * 1024;
const ALLOWED_MIME: &[&str] = &["application/pdf", "image/jpeg", "image/png", "image/webp"];
/// Only for [`FilePurpose::AcademicAttachment`]: e-books and listening questions.
const TEACHING_MIME: &[&str] = &["application/epub+zip", "audio/mpeg"];

/// The declared MIME must match the file signature (F1.10), so a HTML/SVG/script
/// payload cannot be stored under an allowed type.
fn content_matches_mime(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "application/pdf" => bytes.starts_with(b"%PDF-"),
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        // An EPUB is a zip whose first entry is the uncompressed `mimetype` file.
        "application/epub+zip" => {
            bytes.starts_with(b"PK\x03\x04")
                && bytes
                    .get(30..58)
                    .is_some_and(|entry| entry == b"mimetypeapplication/epub+zip")
        }
        // An ID3 tag, or the sync word of an MPEG layer III frame.
        "audio/mpeg" => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE6 == 0xE2)
        }
        _ => false,
    }
}

/// The file purpose decides the upload permission and the download link permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePurpose {
    PersonDocument,
    EmployeeDocument,
    ExpenseReceipt,
    ApplicantAttachment,
    BuilderAsset,
    /// Evidence, reports, e-books, and media attached to academic records.
    AcademicAttachment,
    /// Scans of incoming letters.
    LetterAttachment,
    /// Work a student hands in for an e-learning assignment.
    StudentWork,
    /// Picture or receipt of a bank transfer.
    PaymentProof,
}

impl FilePurpose {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_uppercase().as_str() {
            "PERSON_DOCUMENT" => Some(Self::PersonDocument),
            "EMPLOYEE_DOCUMENT" => Some(Self::EmployeeDocument),
            "EXPENSE_RECEIPT" => Some(Self::ExpenseReceipt),
            "APPLICANT_ATTACHMENT" => Some(Self::ApplicantAttachment),
            "BUILDER_ASSET" => Some(Self::BuilderAsset),
            "ACADEMIC_ATTACHMENT" => Some(Self::AcademicAttachment),
            "LETTER_ATTACHMENT" => Some(Self::LetterAttachment),
            "STUDENT_WORK" => Some(Self::StudentWork),
            "PAYMENT_PROOF" => Some(Self::PaymentProof),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PersonDocument => "PERSON_DOCUMENT",
            Self::EmployeeDocument => "EMPLOYEE_DOCUMENT",
            Self::ExpenseReceipt => "EXPENSE_RECEIPT",
            Self::ApplicantAttachment => "APPLICANT_ATTACHMENT",
            Self::BuilderAsset => "BUILDER_ASSET",
            Self::AcademicAttachment => "ACADEMIC_ATTACHMENT",
            Self::LetterAttachment => "LETTER_ATTACHMENT",
            Self::StudentWork => "STUDENT_WORK",
            Self::PaymentProof => "PAYMENT_PROOF",
        }
    }

    fn allows_mime(self, mime: &str) -> bool {
        ALLOWED_MIME.contains(&mime)
            || (self == Self::AcademicAttachment && TEACHING_MIME.contains(&mime))
    }

    /// Upload permission.
    pub fn write_permissions(self) -> &'static [Permission] {
        match self {
            Self::PersonDocument => &[
                Permission::Manage,
                Permission::HrWrite,
                Permission::AcademicWrite,
            ],
            Self::EmployeeDocument | Self::ApplicantAttachment => {
                &[Permission::Manage, Permission::HrWrite]
            }
            Self::BuilderAsset => &[
                Permission::Manage,
                Permission::HrWrite,
                Permission::LetterProcess,
            ],
            Self::AcademicAttachment => &[Permission::Manage, Permission::AcademicWrite],
            Self::LetterAttachment => &[Permission::Manage, Permission::LetterProcess],
            // Students upload through the portal route of the assignment.
            Self::StudentWork => &[Permission::Manage, Permission::TeachingWrite],
            // Families upload through the portal route of the bill, applicants through theirs; the
            // admission committee records form fees.
            Self::PaymentProof => &[
                Permission::Manage,
                Permission::FinanceWrite,
                Permission::AcademicWrite,
            ],
            // Employees upload their own claim receipts through self-service.
            Self::ExpenseReceipt => &[
                Permission::Manage,
                Permission::FinanceWrite,
                Permission::SelfService,
            ],
        }
    }

    /// Permission to create a download link (full file access).
    pub fn read_permissions(self) -> &'static [Permission] {
        match self {
            Self::PersonDocument => &[
                Permission::Manage,
                Permission::HrRead,
                Permission::AcademicRead,
                Permission::Approve,
            ],
            // Appointment letters could already be downloaded by `HR_READ` holders.
            Self::EmployeeDocument => {
                &[Permission::Manage, Permission::HrRead, Permission::HrWrite]
            }
            Self::ApplicantAttachment => &[Permission::Manage, Permission::HrWrite],
            Self::BuilderAsset => &[
                Permission::Manage,
                Permission::HrRead,
                Permission::HrWrite,
                Permission::LetterProcess,
            ],
            Self::AcademicAttachment => &[
                Permission::Manage,
                Permission::AcademicRead,
                Permission::AcademicWrite,
                Permission::Approve,
            ],
            Self::LetterAttachment => &[
                Permission::Manage,
                Permission::LetterProcess,
                Permission::Approve,
            ],
            Self::ExpenseReceipt => &[
                Permission::Manage,
                Permission::FinanceRead,
                Permission::Approve,
            ],
            Self::StudentWork => &[Permission::Manage, Permission::TeachingRead],
            Self::PaymentProof => &[Permission::Manage, Permission::FinanceRead],
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/",
            post(upload).layer(DefaultBodyLimit::max(UPLOAD_BODY_LIMIT)),
        )
        .route("/{id}/link", post(issue_link))
        .route("/download/{token}", get(download))
}

#[derive(Debug, Deserialize)]
pub struct UploadRequest {
    pub purpose: String,
    pub file_name: String,
    pub mime_type: String,
    /// File content in standard base64 (may start with `data:<mime>;base64,`).
    pub content_base64: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PrivateFileDto {
    pub id: Uuid,
    pub purpose: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub created_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct FileLinkDto {
    pub url: String,
    pub expires_at: chrono::DateTime<Utc>,
}

/// Private file reference in `*_file_key` columns: `file:<uuid>`.
pub fn file_ref(id: Uuid) -> String {
    format!("file:{id}")
}

pub fn parse_file_ref(value: &str) -> Option<Uuid> {
    value
        .trim()
        .strip_prefix("file:")
        .and_then(|id| Uuid::parse_str(id).ok())
}

/// Validates file key columns in modules (e.g. `receipt_key`, `diploma_key`).
///
/// - `file:<uuid>` must point to a private file in this workspace with the matching
///   purpose (`PRIVATE_FILE_NOT_FOUND`).
/// - Raw file content (`data:...`) is rejected (`PRIVATE_FILE_REQUIRED`): personal documents
///   must not be stored in the database.
/// - Old text keys (receipt names/numbers) are still accepted because they hold no file content.
pub async fn ensure_private_ref(
    pool: &sqlx::PgPool,
    scope_type: &str,
    scope_id: Uuid,
    value: &str,
    purpose: FilePurpose,
) -> Result<(), AppError> {
    let value = value.trim();
    if let Some(file_id) = parse_file_ref(value) {
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM core_private_files
              WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND purpose = $4",
        )
        .bind(file_id)
        .bind(scope_type)
        .bind(scope_id)
        .bind(purpose.as_str())
        .fetch_optional(pool)
        .await?;
        if found.is_none() {
            return Err(AppError::bad_request(
                "PRIVATE_FILE_NOT_FOUND",
                "Berkas privat tidak ditemukan pada ruang kerja ini.",
            ));
        }
        return Ok(());
    }
    if value.starts_with("data:") {
        return Err(AppError::bad_request(
            "PRIVATE_FILE_REQUIRED",
            "Berkas wajib diunggah sebagai berkas privat (POST /api/v1/files).",
        ));
    }
    Ok(())
}

/// SHA-256 of the stored file a reference points to; `None` for old text keys.
pub async fn stored_digest(
    pool: &sqlx::PgPool,
    scope_type: &str,
    scope_id: Uuid,
    value: &str,
) -> Result<Option<String>, AppError> {
    let Some(file_id) = parse_file_ref(value) else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar(
        "SELECT sha256 FROM core_private_files
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(file_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(pool)
    .await?)
}

fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | '"'))
        .take(200)
        .collect();
    if cleaned.is_empty() {
        "berkas".to_string()
    } else {
        cleaned
    }
}

/// Link signature: the key is derived from `JWT_ACCESS_SECRET` with a purpose label
/// so an access token is never valid as a file link and vice versa.
fn link_key(secret: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"edutren-private-file-link:v1:");
    hasher.update(secret.as_bytes());
    hasher.finalize().into()
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    inner.update(message);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner);
    outer.finalize().into()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Token `<file_id>.<user_id>.<exp_unix>.<sig>`; `sig` = base64url(HMAC(file.user.exp)).
pub fn sign_link(secret: &str, file_id: Uuid, user_id: Uuid, expires_unix: i64) -> String {
    let payload = format!("{}.{}.{expires_unix}", file_id.simple(), user_id.simple());
    let sig = hmac_sha256(&link_key(secret), payload.as_bytes());
    let sig = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig);
    format!("{payload}.{sig}")
}

/// Hasil verifikasi token tautan.
#[derive(Debug, PartialEq, Eq)]
pub enum LinkCheck {
    Valid { file_id: Uuid, user_id: Uuid },
    Expired,
    Invalid,
}

pub fn verify_link(secret: &str, token: &str, now_unix: i64) -> LinkCheck {
    let parts: Vec<&str> = token.split('.').collect();
    let [file, user, exp, sig] = parts.as_slice() else {
        return LinkCheck::Invalid;
    };
    let (Ok(file_id), Ok(user_id), Ok(expires)) = (
        Uuid::parse_str(file),
        Uuid::parse_str(user),
        exp.parse::<i64>(),
    ) else {
        return LinkCheck::Invalid;
    };
    let Ok(sig) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(sig) else {
        return LinkCheck::Invalid;
    };
    let payload = format!("{file}.{user}.{exp}");
    let expected = hmac_sha256(&link_key(secret), payload.as_bytes());
    if !constant_time_eq(&sig, &expected) {
        return LinkCheck::Invalid;
    }
    // A token older than the limit (e.g. signed by an old key with a different
    // TTL) is still rejected even if its signature is valid.
    if expires <= now_unix || expires > now_unix + LINK_TTL_SECS {
        return LinkCheck::Expired;
    }
    LinkCheck::Valid { file_id, user_id }
}

pub(crate) fn storage_path(state: &AppState, storage_key: &str) -> std::path::PathBuf {
    state.config.private_storage_dir.join(storage_key)
}

async fn upload(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UploadRequest>,
) -> Result<Json<ApiResponse<PrivateFileDto>>, AppError> {
    let purpose = FilePurpose::parse(&req.purpose).ok_or_else(|| {
        AppError::bad_request("FILE_PURPOSE_INVALID", "Tujuan berkas tidak dikenal.")
    })?;
    require_any_permission(&auth, purpose.write_permissions())?;
    let saved = store_private(
        &state,
        &auth,
        purpose,
        &req.file_name,
        &req.mime_type,
        &req.content_base64,
    )
    .await?;
    Ok(Json(ApiResponse::new(saved)))
}

/// Store file content (base64, may start with `data:<mime>;base64,`) as a private
/// file in the active workspace, record metadata and the `PRIVATE_FILE_UPLOADED` audit.
/// The caller has already checked permission; also used by modules that receive old data URLs
/// (e.g. employee appointment letters) so their content is no longer stored in the database.
pub async fn store_private(
    state: &AppState,
    auth: &AuthContext,
    purpose: FilePurpose,
    file_name: &str,
    mime_type: &str,
    content_base64: &str,
) -> Result<PrivateFileDto, AppError> {
    let mime = mime_type.trim().to_ascii_lowercase();
    if !purpose.allows_mime(&mime) {
        return Err(AppError::bad_request(
            "FILE_TYPE_NOT_ALLOWED",
            if purpose == FilePurpose::AcademicAttachment {
                "Jenis berkas harus PDF, EPUB, MP3, JPEG, PNG, atau WebP."
            } else {
                "Jenis berkas harus PDF, JPEG, PNG, atau WebP."
            },
        ));
    }
    let encoded = content_base64
        .split_once(";base64,")
        .map_or(content_base64, |(_, data)| data)
        .trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| {
            AppError::bad_request("FILE_CONTENT_INVALID", "Isi berkas bukan base64 sah.")
        })?;
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::bad_request(
            "INVALID_FILE_SIZE",
            "Ukuran berkas harus antara 1 byte dan 5 MiB.",
        ));
    }
    if !content_matches_mime(&mime, &bytes) {
        return Err(AppError::bad_request(
            "FILE_CONTENT_MISMATCH",
            "Isi berkas tidak sesuai dengan jenisnya.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let sha256 = hex::encode(Sha256::digest(&bytes));
    // The storage key does not hold the original file name (it may contain personal data).
    let storage_key = format!("{}/{}", scope_id.simple(), id.simple());
    let (storage_backend, external_key) = crate::storage_bridge::put_object(
        state,
        scope_type.as_str(),
        &scope_id.to_string(),
        &storage_key,
        &sanitize_file_name(file_name),
        &mime,
        &bytes,
    )
    .await?;
    let path = storage_path(state, &storage_key);
    if storage_backend == "local" {
        if let Some(dir) = path.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(|error| {
                AppError::Internal(format!(
                    "Direktori berkas privat tidak dapat dibuat: {error}"
                ))
            })?;
            // Only the service user may read private files (Linux, 0700).
            use std::os::unix::fs::PermissionsExt;
            for restricted in [state.config.private_storage_dir.as_path(), dir] {
                let _ =
                    tokio::fs::set_permissions(restricted, std::fs::Permissions::from_mode(0o700))
                        .await;
            }
        }
        tokio::fs::write(&path, &bytes).await.map_err(|error| {
            AppError::Internal(format!("Berkas privat tidak dapat disimpan: {error}"))
        })?;
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let saved = sqlx::query_as::<_, PrivateFileDto>(
        "INSERT INTO core_private_files
             (id, scope_type, scope_id, purpose, file_name, mime_type, size_bytes, sha256,
              storage_key, storage_backend, external_key, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING id, purpose, file_name, mime_type, size_bytes, sha256, created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(purpose.as_str())
    .bind(sanitize_file_name(file_name))
    .bind(&mime)
    .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
    .bind(&sha256)
    .bind(&storage_key)
    .bind(&storage_backend)
    .bind(&external_key)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await;
    let saved = match saved {
        Ok(row) => row,
        Err(error) => {
            if storage_backend == "local" {
                let _ = tokio::fs::remove_file(&path).await;
            } else if let Some(ext_key) = external_key.as_deref() {
                let _ = crate::storage_bridge::delete_object(
                    state,
                    &storage_backend,
                    ext_key,
                    Some(scope_type.as_str()),
                    Some(scope_id),
                )
                .await;
            }
            return Err(error.into());
        }
    };
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_private_files",
            entity_id: id,
            action: "PRIVATE_FILE_UPLOADED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "purpose": purpose.as_str(),
                "mime_type": mime,
                "size_bytes": saved.size_bytes,
                "sha256": sha256,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(saved)
}

/// Remove the file of a photo or identity document that no document refers to any more: its row,
/// then its content. The caller has already checked permission. A missing file is fine.
pub(crate) async fn remove_private(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let removed: Option<(String, String, Option<String>)> = sqlx::query_as(
        "DELETE FROM core_private_files f
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND purpose = 'PERSON_DOCUMENT'
            AND NOT EXISTS (SELECT 1 FROM core_person_documents d
                             WHERE d.scope_type = f.scope_type AND d.scope_id = f.scope_id
                               AND d.file_key = 'file:' || f.id::text)
         RETURNING storage_key, storage_backend, external_key",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((storage_key, backend, external_key)) = removed else {
        return Ok(());
    };
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_private_files",
            entity_id: id,
            action: "PRIVATE_FILE_REMOVED",
            before_state: None,
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    discard_content(
        state,
        id,
        &storage_key,
        &backend,
        external_key.as_deref(),
        (scope_type.as_str(), scope_id),
    )
    .await;
    Ok(())
}

/// Delete the stored content of a file whose row is gone.
pub(crate) async fn discard_content(
    state: &AppState,
    id: Uuid,
    storage_key: &str,
    backend: &str,
    external_key: Option<&str>,
    (scope_type, scope_id): (&str, Uuid),
) {
    let gone = if backend == "local" {
        tokio::fs::remove_file(storage_path(state, storage_key))
            .await
            .map_err(|error| error.to_string())
    } else {
        crate::storage_bridge::delete_object(
            state,
            backend,
            external_key.unwrap_or_default(),
            Some(scope_type),
            Some(scope_id),
        )
        .await
        .map_err(|error| error.to_string())
    };
    if let Err(error) = gone {
        tracing::warn!(%error, file_id = %id, "content of a removed private file is still stored");
    }
}

async fn issue_link(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<FileLinkDto>>, AppError> {
    Ok(Json(ApiResponse::new(
        issue_link_for(&state, &auth, id).await?,
    )))
}

/// Issue a download link of ≤ 10 minutes for a file in the active workspace after
/// checking the read permission of the file's purpose; recorded as `PRIVATE_FILE_LINK_ISSUED`.
pub async fn issue_link_for(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<FileLinkDto, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT purpose, created_by FROM core_private_files
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (purpose, created_by) = found
        .and_then(|(purpose, by)| Some((FilePurpose::parse(&purpose)?, by)))
        .ok_or_else(|| AppError::not_found("FILE_NOT_FOUND", "Berkas tidak ditemukan."))?;
    // Employees may look at the receipts they sent in themselves.
    let own_receipt = purpose == FilePurpose::ExpenseReceipt && created_by == Some(auth.user_id);
    if !own_receipt {
        require_any_permission(auth, purpose.read_permissions())?;
    }

    let link = sign_and_record(&mut tx, state, auth, id, purpose).await?;
    tx.commit().await?;
    Ok(link)
}

/// A link to a private file, with the type so the page knows how to show it.
#[derive(Debug, Serialize)]
pub struct MediaLinkDto {
    pub url: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub mime_type: String,
}

/// A link to teaching media for someone without staff permissions, e.g. a student in an exam.
/// The caller has already checked that this person may see this file; files kept for any other
/// purpose are refused.
pub async fn link_teaching_media(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<MediaLinkDto, AppError> {
    link_checked(state, auth, id, FilePurpose::AcademicAttachment).await
}

/// A link to a file kept for `purpose`, for a caller that already checked who may see it.
pub async fn link_checked(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    purpose: FilePurpose,
) -> Result<MediaLinkDto, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mime_type: String = sqlx::query_scalar(
        "SELECT mime_type FROM core_private_files
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND purpose = $4",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(purpose.as_str())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("FILE_NOT_FOUND", "Berkas tidak ditemukan."))?;
    let link = sign_and_record(&mut tx, state, auth, id, purpose).await?;
    tx.commit().await?;
    Ok(MediaLinkDto {
        url: link.url,
        expires_at: link.expires_at,
        mime_type,
    })
}

/// Copy a picture or sound of a question into the active workspace; returns the new reference. The
/// caller has already checked that this workspace may use the content.
pub async fn copy_teaching_media(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<String, AppError> {
    let purpose = FilePurpose::AcademicAttachment;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_private_files WHERE id = $1 AND purpose = $2)",
    )
    .bind(id)
    .bind(purpose.as_str())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if !known {
        return Err(AppError::not_found(
            "FILE_NOT_FOUND",
            "Berkas tidak ditemukan.",
        ));
    }
    let (bytes, mime, name) = read_private_file_bytes(state, id).await?;
    let content = base64::engine::general_purpose::STANDARD.encode(bytes);
    let copy = store_private(state, auth, purpose, &name, &mime, &content).await?;
    Ok(file_ref(copy.id))
}

/// A link to work the caller handed in, for students, who have no staff permission.
pub async fn link_own_work(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<FileLinkDto, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let purpose = FilePurpose::StudentWork;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let own: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_private_files
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND purpose = $4 AND created_by = $5)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(purpose.as_str())
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    if !own {
        return Err(AppError::not_found(
            "FILE_NOT_FOUND",
            "Berkas tidak ditemukan.",
        ));
    }
    let link = sign_and_record(&mut tx, state, auth, id, purpose).await?;
    tx.commit().await?;
    Ok(link)
}

async fn sign_and_record(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    purpose: FilePurpose,
) -> Result<FileLinkDto, AppError> {
    let expires_at = Utc::now() + chrono::Duration::seconds(LINK_TTL_SECS);
    let token = sign_link(
        &state.config.jwt_access_secret,
        id,
        auth.user_id,
        expires_at.timestamp(),
    );
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_private_files",
            entity_id: id,
            action: "PRIVATE_FILE_LINK_ISSUED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "purpose": purpose.as_str(),
                "expires_at": expires_at,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(FileLinkDto {
        url: format!("/api/v1/files/download/{token}"),
        expires_at,
    })
}

/// Reads raw bytes, MIME type, and file name for a private file by id (caller must have
/// already authorized access via token, permission, or public verification token).
pub async fn read_private_file_bytes(
    state: &AppState,
    file_id: Uuid,
) -> Result<(Vec<u8>, String, String), AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let row: Option<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT storage_key, file_name, mime_type, storage_backend, external_key
         FROM core_private_files WHERE id = $1",
    )
    .bind(file_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let (storage_key, file_name, mime, storage_backend, external_key) =
        row.ok_or_else(|| AppError::not_found("FILE_NOT_FOUND", "Berkas tidak ditemukan."))?;
    let bytes = if storage_backend == "local" {
        tokio::fs::read(storage_path(state, &storage_key))
            .await
            .map_err(|_| AppError::not_found("FILE_NOT_FOUND", "Isi berkas tidak ditemukan."))?
    } else {
        let key = external_key.as_deref().ok_or_else(|| {
            AppError::not_found(
                "FILE_NOT_FOUND",
                "Kunci penyimpanan eksternal tidak ditemukan.",
            )
        })?;
        crate::storage_bridge::get_object(state, &storage_backend, key).await?
    };
    Ok((bytes, mime, file_name))
}

async fn download(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let file_id = match verify_link(
        &state.config.jwt_access_secret,
        &token,
        Utc::now().timestamp(),
    ) {
        LinkCheck::Valid { file_id, .. } => file_id,
        LinkCheck::Expired => {
            return Err(AppError::forbidden(
                "FILE_LINK_EXPIRED",
                Some("NFR-SEC-04"),
                "Tautan unduh sudah kedaluwarsa. Minta tautan baru.",
            ));
        }
        LinkCheck::Invalid => {
            return Err(AppError::forbidden(
                "FILE_LINK_INVALID",
                Some("NFR-SEC-04"),
                "Tautan unduh tidak sah.",
            ));
        }
    };
    let (bytes, mime, file_name) = read_private_file_bytes(&state, file_id).await?;
    let disposition = format!(
        "attachment; filename=\"{}\"",
        file_name.replace(|c: char| !c.is_ascii() || c == '"', "_")
    );
    let mut response = bytes.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "rahasia-uji-yang-cukup-panjang-0123456789";

    #[test]
    fn content_signature_must_match_declared_type() {
        assert!(content_matches_mime("application/pdf", b"%PDF-1.7 ..."));
        assert!(content_matches_mime("image/png", b"\x89PNG\r\n\x1a\nIHDR"));
        assert!(content_matches_mime("image/jpeg", b"\xFF\xD8\xFF\xE0"));
        assert!(content_matches_mime("image/webp", b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!content_matches_mime("application/pdf", b"<html><script>"));
        assert!(!content_matches_mime("image/png", b"<svg onload=alert(1)>"));
        assert!(!content_matches_mime("image/webp", b"RIFF"));
        let epub = [
            &b"PK\x03\x04"[..],
            &[0; 26],
            b"mimetypeapplication/epub+zip",
        ]
        .concat();
        assert!(content_matches_mime("application/epub+zip", &epub));
        assert!(!content_matches_mime(
            "application/epub+zip",
            b"PK\x03\x04 any zip"
        ));
        assert!(content_matches_mime("audio/mpeg", b"ID3\x04"));
        assert!(content_matches_mime("audio/mpeg", b"\xFF\xFB\x90"));
        assert!(!content_matches_mime("audio/mpeg", b"\xFF\xD8\xFF"));
    }

    #[test]
    fn books_and_audio_only_go_with_academic_records() {
        for mime in TEACHING_MIME {
            assert!(FilePurpose::AcademicAttachment.allows_mime(mime));
            assert!(!FilePurpose::PersonDocument.allows_mime(mime));
        }
        for purpose in ["ACADEMIC_ATTACHMENT", "LETTER_ATTACHMENT"] {
            assert_eq!(FilePurpose::parse(purpose).unwrap().as_str(), purpose);
        }
    }

    #[test]
    fn hmac_cocok_vektor_rfc4231() {
        // RFC 4231 kasus 2.
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex::encode(mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn tautan_sah_kedaluwarsa_dan_dirusak() {
        let file = Uuid::now_v7();
        let user = Uuid::now_v7();
        let now = 1_800_000_000;
        let token = sign_link(SECRET, file, user, now + LINK_TTL_SECS);
        assert_eq!(
            verify_link(SECRET, &token, now),
            LinkCheck::Valid {
                file_id: file,
                user_id: user
            }
        );
        // Exactly 10 minutes + 1 second later: expired.
        assert_eq!(
            verify_link(SECRET, &token, now + LINK_TTL_SECS + 1),
            LinkCheck::Expired
        );
        // A lifetime over 10 minutes is rejected even with a valid signature.
        let long = sign_link(SECRET, file, user, now + LINK_TTL_SECS + 60);
        assert_eq!(verify_link(SECRET, &long, now), LinkCheck::Expired);
        // A different key or a different file: invalid.
        assert_eq!(
            verify_link("kunci-lain-yang-juga-panjang-0123456789", &token, now),
            LinkCheck::Invalid
        );
        let other = Uuid::now_v7().simple().to_string();
        let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
        parts[0] = other;
        assert_eq!(
            verify_link(SECRET, &parts.join("."), now),
            LinkCheck::Invalid
        );
        assert_eq!(verify_link(SECRET, "bukan-token", now), LinkCheck::Invalid);
    }

    #[test]
    fn rujukan_berkas_dan_nama() {
        let id = Uuid::now_v7();
        assert_eq!(parse_file_ref(&file_ref(id)), Some(id));
        assert_eq!(parse_file_ref("data:image/png;base64,xx"), None);
        assert_eq!(sanitize_file_name("../KTP \"budi\".pdf"), "..KTP budi.pdf");
        assert_eq!(sanitize_file_name("   "), "berkas");
    }
}

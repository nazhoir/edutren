//! ACT-07: personal files per person (Photo, KTP, KK, birth certificate, diploma).
//! Profile photos also have their own routes in `photos.rs`.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, patch},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_any_permission, require_permission},
    state::AppState,
};

const VALID_KINDS: [&str; 5] = ["PHOTO", "KTP", "KK", "AKTA_LAHIR", "IJAZAH"];

#[derive(Debug, Serialize)]
pub struct PersonDocumentDto {
    pub id: Uuid,
    pub person_id: Uuid,
    pub kind: String,
    pub file_key: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub status: String,
    pub verified_by: Option<Uuid>,
    pub verified_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertDocumentRequest {
    pub kind: String,
    pub file_key: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
}

#[derive(Debug, Deserialize)]
pub struct VerifyDocumentRequest {
    pub status: String,
    pub note: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/{person_id}/documents",
            get(list_documents).post(upsert_document),
        )
        .route(
            "/{person_id}/documents/{doc_id}/verify",
            patch(verify_document),
        )
        .route("/{person_id}/documents/{doc_id}", delete(delete_document))
}

/// The person is on record in this workspace, or has an account in it.
pub(crate) async fn ensure_known_person(
    state: &AppState,
    auth: &AuthContext,
    person_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Asks the roles, not `core_persons`: row security hides a person whose record another
    // institution created, although they also study or work here.
    let known: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM core_persons
                             WHERE id = $1 AND deleted_at IS NOT NULL)
            AND (EXISTS (SELECT 1 FROM core_person_roles
                          WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3)
              OR EXISTS (SELECT 1 FROM core_guardianships g
                         JOIN core_person_roles r ON r.person_id = g.student_person_id
                         WHERE g.guardian_person_id = $1 AND r.role = 'STUDENT'
                           AND r.scope_type = $2 AND r.scope_id = $3)
              OR EXISTS (SELECT 1 FROM core_users u
                         JOIN core_context_memberships m ON m.user_id = u.id AND m.is_active
                         WHERE u.person_id = $1
                           AND $3 = CASE $2 WHEN 'INSTITUTION' THEN m.institution_id
                                            ELSE m.foundation_id END))",
    )
    .bind(person_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if known {
        Ok(())
    } else {
        Err(AppError::not_found(
            "PERSON_NOT_FOUND",
            "Orang ini tidak tercatat di ruang kerja aktif.",
        ))
    }
}

async fn record_audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    action: &str,
    detail: Value,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_person_documents",
            entity_id: id,
            action,
            before_state: None,
            after_state: Some(detail),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

async fn list_documents(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(person_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<PersonDocumentDto>>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::Manage,
            Permission::HrRead,
            Permission::AcademicRead,
            Permission::Approve,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, person_id, kind, file_key, file_name, mime_type, size_bytes,
                status, verified_by, verified_at, note, created_at
         FROM core_person_documents
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3
         ORDER BY kind",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|r| PersonDocumentDto {
                id: r.get("id"),
                person_id: r.get("person_id"),
                kind: r.get("kind"),
                file_key: r.get("file_key"),
                file_name: r.get("file_name"),
                mime_type: r.get("mime_type"),
                size_bytes: r.get("size_bytes"),
                status: r.get("status"),
                verified_by: r.get("verified_by"),
                verified_at: r.get("verified_at"),
                note: r.get("note"),
                created_at: r.get("created_at"),
            })
            .collect(),
    )))
}

async fn upsert_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(person_id): Path<Uuid>,
    Json(req): Json<UpsertDocumentRequest>,
) -> Result<Json<ApiResponse<PersonDocumentDto>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::Manage,
            Permission::HrWrite,
            Permission::AcademicWrite,
        ],
    )?;
    let kind = req.kind.trim().to_ascii_uppercase();
    if !VALID_KINDS.contains(&kind.as_str()) {
        return Err(AppError::bad_request(
            "INVALID_DOCUMENT_KIND",
            "Jenis berkas harus PHOTO, KTP, KK, AKTA_LAHIR, atau IJAZAH.",
        ));
    }
    let max_bytes: i64 = if kind == "PHOTO" {
        2 * 1024 * 1024
    } else {
        5 * 1024 * 1024
    };
    if req.size_bytes <= 0 || req.size_bytes > max_bytes {
        return Err(AppError::bad_request(
            "INVALID_FILE_SIZE",
            "Ukuran berkas melebihi batas yang diizinkan (Foto ≤ 2 MiB, Dokumen ≤ 5 MiB).",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    ensure_known_person(&state, &auth, person_id).await?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // F1.06: identity documents (KTP, KK, birth certificate, diploma) must be stored as private
    // files (`file:<uuid>`, see `files.rs`); only profile photos may be data URLs.
    let file_key = req.file_key.trim();
    match crate::files::parse_file_ref(file_key) {
        Some(file_id) => {
            let owned: Option<i32> = sqlx::query_scalar(
                "SELECT 1 FROM core_private_files
                  WHERE id = $1 AND scope_type = $2 AND scope_id = $3
                    AND purpose = 'PERSON_DOCUMENT'",
            )
            .bind(file_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_optional(&mut *tx)
            .await?;
            if owned.is_none() {
                return Err(AppError::bad_request(
                    "PRIVATE_FILE_NOT_FOUND",
                    "Berkas privat tidak ditemukan pada ruang kerja ini.",
                ));
            }
        }
        None if kind != "PHOTO" => {
            return Err(AppError::bad_request(
                "PRIVATE_FILE_REQUIRED",
                "Dokumen identitas wajib diunggah sebagai berkas privat (POST /api/v1/files).",
            ));
        }
        None => {}
    }
    let before: Option<String> = sqlx::query_scalar(
        "SELECT file_key FROM core_person_documents
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3 AND kind = $4
         FOR UPDATE",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .bind(&kind)
    .fetch_optional(&mut *tx)
    .await?;
    let r = sqlx::query(
        "INSERT INTO core_person_documents
            (id, scope_type, scope_id, person_id, kind, file_key, file_name, mime_type, size_bytes, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'PENDING')
         ON CONFLICT (scope_type, scope_id, person_id, kind) DO UPDATE SET
            file_key = EXCLUDED.file_key,
            file_name = EXCLUDED.file_name,
            mime_type = EXCLUDED.mime_type,
            size_bytes = EXCLUDED.size_bytes,
            status = 'PENDING',
            verified_by = NULL,
            verified_at = NULL,
            note = NULL,
            updated_at = NOW()
         RETURNING id, person_id, kind, file_key, file_name, mime_type, size_bytes,
                   status, verified_by, verified_at, note, created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .bind(&kind)
    .bind(file_key)
    .bind(req.file_name.trim())
    .bind(req.mime_type.trim())
    .bind(req.size_bytes)
    .fetch_one(&mut *tx)
    .await?;
    record_audit(
        &mut tx,
        &auth,
        r.get("id"),
        "PERSON_DOCUMENT_SAVED",
        serde_json::json!({ "person_id": person_id, "kind": kind }),
    )
    .await?;
    tx.commit().await?;
    if let Some(old) = before.as_deref().and_then(crate::files::parse_file_ref) {
        crate::files::remove_private(&state, &auth, old).await?;
    }

    Ok(Json(ApiResponse::new(PersonDocumentDto {
        id: r.get("id"),
        person_id: r.get("person_id"),
        kind: r.get("kind"),
        file_key: r.get("file_key"),
        file_name: r.get("file_name"),
        mime_type: r.get("mime_type"),
        size_bytes: r.get("size_bytes"),
        status: r.get("status"),
        verified_by: r.get("verified_by"),
        verified_at: r.get("verified_at"),
        note: r.get("note"),
        created_at: r.get("created_at"),
    })))
}

async fn verify_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((person_id, doc_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<VerifyDocumentRequest>,
) -> Result<Json<ApiResponse<PersonDocumentDto>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let status = req.status.trim().to_ascii_uppercase();
    if status != "VERIFIED" && status != "REJECTED" {
        return Err(AppError::bad_request(
            "INVALID_STATUS",
            "Status verifikasi harus VERIFIED atau REJECTED.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "UPDATE core_person_documents SET
            status = $1,
            note = $2,
            verified_by = $3,
            verified_at = NOW(),
            updated_at = NOW()
         WHERE id = $4 AND person_id = $5 AND scope_type = $6 AND scope_id = $7
         RETURNING id, person_id, kind, file_key, file_name, mime_type, size_bytes,
                   status, verified_by, verified_at, note, created_at",
    )
    .bind(&status)
    .bind(req.note.as_deref())
    .bind(auth.user_id)
    .bind(doc_id)
    .bind(person_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Berkas pribadi tidak ditemukan."))?;
    record_audit(
        &mut tx,
        &auth,
        doc_id,
        "PERSON_DOCUMENT_REVIEWED",
        serde_json::json!({ "person_id": person_id, "status": status }),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(PersonDocumentDto {
        id: r.get("id"),
        person_id: r.get("person_id"),
        kind: r.get("kind"),
        file_key: r.get("file_key"),
        file_name: r.get("file_name"),
        mime_type: r.get("mime_type"),
        size_bytes: r.get("size_bytes"),
        status: r.get("status"),
        verified_by: r.get("verified_by"),
        verified_at: r.get("verified_at"),
        note: r.get("note"),
        created_at: r.get("created_at"),
    })))
}

async fn delete_document(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((person_id, doc_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(
        &auth,
        &[
            Permission::Manage,
            Permission::HrWrite,
            Permission::AcademicWrite,
        ],
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let removed: Option<String> = sqlx::query_scalar(
        "DELETE FROM core_person_documents
         WHERE id = $1 AND person_id = $2 AND scope_type = $3 AND scope_id = $4
         RETURNING file_key",
    )
    .bind(doc_id)
    .bind(person_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(file_key) = removed else {
        return Err(AppError::not_found(
            "NOT_FOUND",
            "Berkas pribadi tidak ditemukan.",
        ));
    };
    record_audit(
        &mut tx,
        &auth,
        doc_id,
        "PERSON_DOCUMENT_REMOVED",
        serde_json::json!({ "person_id": person_id }),
    )
    .await?;
    tx.commit().await?;
    if let Some(old) = crate::files::parse_file_ref(&file_key) {
        crate::files::remove_private(&state, &auth, old).await?;
    }
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

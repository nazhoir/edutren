//! Profile photos. Everyone may set their own; staff may set those of the people they manage.
//!
//! - `PUT /api/v1/persons/{id}/photo` — store or replace a photo (JPEG, PNG, WebP; ≤ 2 MiB).
//! - `DELETE /api/v1/persons/{id}/photo` — remove it, file included.
//! - `GET /api/v1/persons/photos?ids=a,b` — links that are valid for a few minutes.
//!
//! The photo is a private file, kept as the `PHOTO` row in `core_person_documents` that identity
//! cards and partner apps already read.

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    routing::{get, put},
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    files::{self, FilePurpose},
    middleware::AuthContext,
    permissions::require_any_permission,
    state::AppState,
};

const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;
const PHOTO_BODY_LIMIT: usize = MAX_PHOTO_BYTES / 3 * 4 + 64 * 1024;
/// More than the rows of one page of a list.
const MAX_IDS: usize = 200;

pub fn router() -> Router<AppState> {
    Router::new().route("/photos", get(list_photos)).route(
        "/{person_id}/photo",
        put(put_photo)
            .delete(delete_photo)
            .layer(DefaultBodyLimit::max(PHOTO_BODY_LIMIT)),
    )
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PhotoRequest {
    pub mime_type: String,
    /// Image content in base64, with or without `data:<mime>;base64,` in front.
    pub content_base64: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoDto {
    pub person_id: Uuid,
    pub url: String,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct PhotosQuery {
    /// Ids of persons, separated by commas.
    pub ids: String,
}

/// A source for `<img>`: a signed link, or the image itself for photos stored the old way.
pub fn photo_url(state: &AppState, viewer: Uuid, file_key: &str) -> Option<String> {
    let key = file_key.trim();
    if key.starts_with("data:image/") {
        return Some(key.to_string());
    }
    let file_id = files::parse_file_ref(key)?;
    let expires = chrono::Utc::now().timestamp() + files::LINK_TTL_SECS;
    let token = files::sign_link(&state.config.jwt_access_secret, file_id, viewer, expires);
    Some(format!("/api/v1/files/download/{token}"))
}

/// The caller may change this photo: it is their own, or they manage people here and this
/// person is known in the workspace.
async fn authorize(state: &AppState, auth: &AuthContext, person_id: Uuid) -> Result<(), AppError> {
    if auth.linked_person(&state.pool).await? == Some(person_id) {
        return Ok(());
    }
    require_any_permission(auth, FilePurpose::PersonDocument.write_permissions())?;
    crate::documents::ensure_known_person(state, auth, person_id).await
}

#[utoipa::path(
    put,
    path = "/api/v1/persons/{person_id}/photo",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("person_id" = Uuid, Path, description = "Person")),
    request_body = PhotoRequest,
    responses((status = 200, body = ApiResponse<PhotoDto>))
)]
pub async fn put_photo(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(person_id): Path<Uuid>,
    Json(req): Json<PhotoRequest>,
) -> Result<Json<ApiResponse<PhotoDto>>, AppError> {
    authorize(&state, &auth, person_id).await?;
    let extension = match req.mime_type.trim().to_ascii_lowercase().as_str() {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        _ => {
            return Err(AppError::bad_request(
                "PHOTO_TYPE_NOT_ALLOWED",
                "Foto harus berupa gambar JPEG, PNG, atau WebP.",
            ));
        }
    };
    if req.content_base64.len() > MAX_PHOTO_BYTES / 3 * 4 + 64 {
        return Err(AppError::bad_request(
            "INVALID_FILE_SIZE",
            "Ukuran foto paling besar 2 MB.",
        ));
    }
    let saved = files::store_private(
        &state,
        &auth,
        FilePurpose::PersonDocument,
        &format!("foto-profil.{extension}"),
        &req.mime_type,
        &req.content_base64,
    )
    .await?;
    let file_key = files::file_ref(saved.id);
    let replaced = match record(&state, &auth, person_id, &file_key, &saved).await {
        Ok(replaced) => replaced,
        Err(error) => {
            files::remove_private(&state, &auth, saved.id).await?;
            return Err(error);
        }
    };
    if let Some(old) = replaced.as_deref().and_then(files::parse_file_ref) {
        files::remove_private(&state, &auth, old).await?;
    }
    let url = photo_url(&state, auth.user_id, &file_key).unwrap_or_default();
    Ok(Json(ApiResponse::new(PhotoDto { person_id, url })))
}

/// Points the person's `PHOTO` row at the new file and returns the key it had before.
async fn record(
    state: &AppState,
    auth: &AuthContext,
    person_id: Uuid,
    file_key: &str,
    saved: &files::PrivateFileDto,
) -> Result<Option<String>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before: Option<String> = sqlx::query_scalar(
        "SELECT file_key FROM core_person_documents
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3 AND kind = 'PHOTO'
         FOR UPDATE",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .fetch_optional(&mut *tx)
    .await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO core_person_documents
             (id, scope_type, scope_id, person_id, kind, file_key, file_name, mime_type,
              size_bytes, status)
         VALUES ($1, $2, $3, $4, 'PHOTO', $5, $6, $7, $8, 'PENDING')
         ON CONFLICT (scope_type, scope_id, person_id, kind) DO UPDATE SET
             file_key = EXCLUDED.file_key, file_name = EXCLUDED.file_name,
             mime_type = EXCLUDED.mime_type, size_bytes = EXCLUDED.size_bytes,
             status = 'PENDING', verified_by = NULL, verified_at = NULL, note = NULL,
             updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .bind(file_key)
    .bind(&saved.file_name)
    .bind(&saved.mime_type)
    .bind(saved.size_bytes)
    .fetch_one(&mut *tx)
    .await?;
    let action = if before.is_some() {
        "PHOTO_REPLACED"
    } else {
        "PHOTO_ADDED"
    };
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_person_documents",
            entity_id: id,
            action,
            before_state: None,
            after_state: Some(serde_json::json!({ "person_id": person_id })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(before)
}

#[utoipa::path(
    delete,
    path = "/api/v1/persons/{person_id}/photo",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("person_id" = Uuid, Path, description = "Person")),
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn delete_photo(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(person_id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    authorize(&state, &auth, person_id).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let removed: Option<(Uuid, String)> = sqlx::query_as(
        "DELETE FROM core_person_documents
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3 AND kind = 'PHOTO'
         RETURNING id, file_key",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, file_key)) = removed else {
        return Err(AppError::not_found(
            "PHOTO_NOT_FOUND",
            "Belum ada foto profil di ruang kerja ini.",
        ));
    };
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_person_documents",
            entity_id: id,
            action: "PHOTO_REMOVED",
            before_state: Some(serde_json::json!({ "person_id": person_id })),
            after_state: None,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    if let Some(file_id) = files::parse_file_ref(&file_key) {
        files::remove_private(&state, &auth, file_id).await?;
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "removed": true }),
    )))
}

/// Photos by person id; people without one, or whom the caller may not see, are left out.
#[utoipa::path(
    get,
    path = "/api/v1/persons/photos",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(PhotosQuery),
    responses((status = 200, body = ApiResponse<HashMap<Uuid, String>>))
)]
pub async fn list_photos(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<PhotosQuery>,
) -> Result<Json<ApiResponse<HashMap<Uuid, String>>>, AppError> {
    let mut ids: Vec<Uuid> = query
        .ids
        .split(',')
        .filter_map(|id| id.trim().parse().ok())
        .take(MAX_IDS)
        .collect();
    let (_, scope_id) = auth.active_module_scope()?;
    let staff = require_any_permission(&auth, FilePurpose::PersonDocument.read_permissions());
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if staff.is_err() {
        // Without a staff permission: yourself and the children you are a guardian of.
        let own = auth.linked_person(&state.pool).await?;
        ids = sqlx::query_scalar(
            "SELECT id FROM unnest($1::uuid[]) AS asked(id)
             WHERE id = $2 OR id IN (SELECT student_person_id FROM core_guardianships
                                     WHERE guardian_person_id = $2)",
        )
        .bind(&ids)
        .bind(own)
        .fetch_all(&mut *tx)
        .await?;
    }
    // Row security limits this to the workspace and its foundation; the workspace's own first.
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (person_id) person_id, file_key FROM core_person_documents
         WHERE person_id = ANY($1) AND kind = 'PHOTO' AND status <> 'REJECTED'
         ORDER BY person_id, (scope_id = $2) DESC, updated_at DESC",
    )
    .bind(&ids)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .filter_map(|(person, key)| Some((person, photo_url(&state, auth.user_id, &key)?)))
            .collect(),
    )))
}

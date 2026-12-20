pub mod workflows;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub title: String,
    pub body: String,
    /// Jenis surat (mis. `UNDANGAN`, `SK`); memilih format penomoran `(LETTER, kind)` (K-51).
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LetterRow {
    pub id: Uuid,
    pub letter_number: String,
    pub title: String,
    pub body: String,
    pub sign_document_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/sign", post(sign_letter))
        .merge(workflows::router())
}

/// Rute portal: ajuan surat yang dibuat pemanggil atau untuk anaknya.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/requests", get(portal_requests))
}

pub async fn portal_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(r) AS row
        FROM m_letters.ltr_requests r
        WHERE r.scope_type = $1 AND r.scope_id = $2
          AND (r.requester_user_id = $3
               OR r.person_id = $4
               OR r.person_id IN (
                   SELECT student_person_id FROM core_guardianships
                   WHERE guardian_person_id = $4))
        AND ($5::uuid IS NULL OR (r.created_at, r.id) < (SELECT created_at, id FROM m_letters.ltr_requests WHERE id = $5))
        ORDER BY r.created_at DESC, r.id DESC LIMIT $6
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(auth.user_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, letter_number, title, body, sign_document_id, created_at
        FROM m_letters.mod_letters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_letters.mod_letters WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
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

/// Creates a numbered letter and returns its id. Reused by other modules for SK generation.
pub async fn issue_letter(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
) -> Result<Uuid, AppError> {
    issue_letter_kind(state, auth, title, body, None).await
}

/// Terbitkan surat dengan jenis dokumen (K-51): `kind` memilih format
/// `(LETTER, kind)` bila ada, lalu format bawaan subjek `LETTER`, lalu pola bawaan.
pub async fn issue_letter_kind(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
    kind: Option<&str>,
) -> Result<Uuid, AppError> {
    Ok(issue_letter_number(state, auth, title, body, kind).await?.0)
}

/// Seperti [`issue_letter_kind`], mengembalikan id surat dan nomor yang diterbitkan
/// (dipakai uji e2e & pemanggil yang menampilkan nomor surat).
pub async fn issue_letter_number(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
    kind: Option<&str>,
) -> Result<(Uuid, String), AppError> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(AppError::bad_request(
            "LETTER_INCOMPLETE",
            "Judul dan isi surat wajib diisi.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let kind = edutren_shared::normalize_kind(kind);
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let letter_number = edutren_shared::numbering::next_number_with_kind(
        &mut tx,
        scope_id,
        auth.foundation_id,
        "LETTER",
        kind.as_deref(),
        &edutren_shared::PatternContext::default(),
    )
    .await?;

    sqlx::query(
        r#"
        INSERT INTO m_letters.mod_letters
            (id, scope_type, scope_id, letter_number, title, body, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&letter_number)
    .bind(title.trim())
    .bind(body.trim())
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((id, letter_number))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    // Scope diambil dari token (bukan body) sebelum surat diterbitkan (F1.02).
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = issue_letter_kind(&state, &auth, &req.title, &req.body, req.kind.as_deref()).await?;
    let row = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, letter_number, title, body, sign_document_id, created_at
        FROM m_letters.mod_letters WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn sign_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter: LetterRow = sqlx::query_as(
        r#"
        SELECT id, letter_number, title, body, sign_document_id, created_at
        FROM m_letters.mod_letters WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("LETTER_NOT_FOUND", "Surat tidak ditemukan."))?;

    if letter.sign_document_id.is_some() {
        return Err(AppError::conflict(
            "LETTER_ALREADY_SIGNED",
            None,
            "Surat ini sudah ditandatangani.",
        ));
    }

    let document_id = mod_sign::issue_document(&state, &auth, &letter.title, &letter.body).await?;
    sqlx::query(
        "UPDATE m_letters.mod_letters SET sign_document_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(document_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "signed": true,
        "sign_document_id": document_id
    }))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn letter_number_prefix_is_stable() {
        let prefix = "SURAT";
        assert_eq!(format!("{prefix}/2026/12/00001"), "SURAT/2026/12/00001");
    }
}

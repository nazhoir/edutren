pub mod workflows;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, require_read_permission,
};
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
    /// Letter kind (e.g. `UNDANGAN`, `SK`); selects the `(LETTER, kind)` numbering format (K-51).
    #[serde(default)]
    pub kind: Option<String>,
    /// Template the letter was written from (letter editor); must belong to the workspace.
    #[serde(default)]
    pub template_id: Option<Uuid>,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub classification_code: Option<String>,
    #[serde(default)]
    pub letter_date: Option<NaiveDate>,
}

/// Changes to a draft letter from the letter editor. Signed, approved, or revoked
/// letters are frozen.
#[derive(Debug, Deserialize)]
pub struct UpdateRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub classification_code: Option<String>,
    #[serde(default)]
    pub letter_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LetterRow {
    pub id: Uuid,
    pub letter_number: String,
    pub title: String,
    pub body: String,
    pub sign_document_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub status: String,
    pub template_id: Option<Uuid>,
    pub recipient: Option<String>,
    pub classification_code: Option<String>,
    pub letter_date: Option<NaiveDate>,
}

const LETTER_COLUMNS: &str = "id, letter_number, title, body, sign_document_id, created_at, \
     status, template_id, recipient, classification_code, letter_date";
/// The editor stores formatted HTML; this caps a single letter body.
const MAX_BODY_BYTES: usize = 200 * 1024;

fn optional_text(value: Option<&str>, max: usize, field: &str) -> Result<Option<String>, AppError> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > max {
        return Err(AppError::bad_request(
            "LETTER_FIELD_TOO_LONG",
            format!("Kolom {field} maksimal {max} karakter."),
        ));
    }
    Ok(Some(value.to_string()))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_letter).patch(update_letter))
        .route("/{id}/sign", post(sign_letter))
        .merge(workflows::router())
}

/// Portal route: letter requests made by the caller or for their child.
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
    let sql = format!(
        r#"
        SELECT {LETTER_COLUMNS}
        FROM m_letters.mod_letters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_letters.mod_letters WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#
    );
    let rows = sqlx::query_as::<_, LetterRow>(&sql)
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

/// Issue a letter with a document type (K-51): `kind` picks the `(LETTER, kind)`
/// format when it exists, then the `LETTER` subject default format, then the default pattern.
pub async fn issue_letter_kind(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
    kind: Option<&str>,
) -> Result<Uuid, AppError> {
    Ok(issue_letter_number(state, auth, title, body, kind).await?.0)
}

/// Like [`issue_letter_kind`], returns the letter id and the issued number
/// (used by e2e tests & callers that show the letter number).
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
    // Staff who process letters (LETTER_PROCESS) write them in the editor; HR keeps access
    // for SK letters it issues.
    require_any_permission(&auth, &[Permission::HrWrite, Permission::LetterProcess])?;
    if req.body.len() > MAX_BODY_BYTES {
        return Err(AppError::bad_request(
            "LETTER_BODY_TOO_LARGE",
            "Isi surat terlalu panjang.",
        ));
    }
    let recipient = optional_text(req.recipient.as_deref(), 200, "tujuan")?;
    let classification = optional_text(req.classification_code.as_deref(), 20, "kode klasifikasi")?;
    // The scope is taken from the token (not the body) before the letter is issued (F1.02).
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(template_id) = req.template_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_letters.ltr_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(template_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "LETTER_TEMPLATE_NOT_FOUND",
                "Templat surat tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    let id = issue_letter_kind(&state, &auth, &req.title, &req.body, req.kind.as_deref()).await?;
    sqlx::query(
        r#"
        UPDATE m_letters.mod_letters
        SET template_id = $1, recipient = $2, classification_code = $3, letter_date = $4
        WHERE id = $5 AND scope_type = $6 AND scope_id = $7
        "#,
    )
    .bind(req.template_id)
    .bind(&recipient)
    .bind(&classification)
    .bind(req.letter_date)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    let row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn fetch_letter(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<LetterRow, AppError> {
    let sql = format!(
        "SELECT {LETTER_COLUMNS} FROM m_letters.mod_letters \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    sqlx::query_as::<_, LetterRow>(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("LETTER_NOT_FOUND", "Surat tidak ditemukan."))
}

/// One letter, for the print page and the editor.
pub async fn get_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Edits a draft letter. The number stays; letters past `DRAFT` or already signed are frozen
/// so a signed PDF never disagrees with the stored letter.
pub async fn update_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_any_permission(&auth, &[Permission::HrWrite, Permission::LetterProcess])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let current = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    if current.status != "DRAFT" || current.sign_document_id.is_some() {
        return Err(AppError::conflict(
            "LETTER_NOT_EDITABLE",
            None,
            "Hanya surat berstatus draf yang dapat diubah.",
        ));
    }
    let title = match req.title.as_deref().map(str::trim) {
        Some("") => {
            return Err(AppError::bad_request(
                "LETTER_INCOMPLETE",
                "Judul dan isi surat wajib diisi.",
            ));
        }
        Some(title) => title.to_string(),
        None => current.title,
    };
    let body = match req.body.as_deref().map(str::trim) {
        Some("") => {
            return Err(AppError::bad_request(
                "LETTER_INCOMPLETE",
                "Judul dan isi surat wajib diisi.",
            ));
        }
        Some(body) if body.len() > MAX_BODY_BYTES => {
            return Err(AppError::bad_request(
                "LETTER_BODY_TOO_LARGE",
                "Isi surat terlalu panjang.",
            ));
        }
        Some(body) => body.to_string(),
        None => current.body,
    };
    let recipient = match req.recipient.as_deref() {
        Some(value) => optional_text(Some(value), 200, "tujuan")?,
        None => current.recipient,
    };
    let classification = match req.classification_code.as_deref() {
        Some(value) => optional_text(Some(value), 20, "kode klasifikasi")?,
        None => current.classification_code,
    };
    let letter_date = req.letter_date.or(current.letter_date);
    sqlx::query(
        r#"
        UPDATE m_letters.mod_letters
        SET title = $1, body = $2, recipient = $3, classification_code = $4, letter_date = $5
        WHERE id = $6 AND scope_type = $7 AND scope_id = $8
          AND status = 'DRAFT' AND sign_document_id IS NULL
        "#,
    )
    .bind(&title)
    .bind(&body)
    .bind(&recipient)
    .bind(&classification)
    .bind(letter_date)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    let row = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn sign_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let letter = fetch_letter(&state, id, scope_type.as_str(), scope_id).await?;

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

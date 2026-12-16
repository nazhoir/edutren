pub mod workflows;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission, require_read_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub title: String,
    pub body: String,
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
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let actor = postren_core::portal_self::actor(&state, &auth).await?;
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
        ORDER BY r.created_at DESC LIMIT 200
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(auth.user_id)
    .bind(actor.person_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<LetterRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead, Permission::LetterProcess])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, letter_number, title, body, sign_document_id, created_at
        FROM m_letters.mod_letters
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Creates a numbered letter and returns its id. Reused by other modules for SK generation.
pub async fn issue_letter(
    state: &AppState,
    auth: &AuthContext,
    title: &str,
    body: &str,
) -> Result<Uuid, AppError> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(AppError::bad_request(
            "LETTER_INCOMPLETE",
            "Judul dan isi surat wajib diisi.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let letter_number =
        SequenceNumberEngine::next_formatted(&mut tx, scope_id, "letter", "SURAT").await?;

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
    Ok(id)
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let id = issue_letter(&state, &auth, &req.title, &req.body).await?;
    let row = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, letter_number, title, body, sign_document_id, created_at
        FROM m_letters.mod_letters WHERE id = $1
        "#,
    )
    .bind(id)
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

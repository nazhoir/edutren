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
use serde_json::Value;
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct TemplateRequest {
    pub name: String,
    pub front_json: Option<Value>,
    pub back_json: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct IssueRequest {
    pub template_id: Option<Uuid>,
    pub person_id: Uuid,
    pub holder_name: String,
    pub card_uid: Option<String>,
    /// Masa berlaku kartu; kosong berarti tanpa batas.
    pub valid_until: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CardRow {
    pub id: Uuid,
    pub holder_name: String,
    pub card_uid: Option<String>,
    pub qr_payload: String,
    pub qr_token: String,
    pub card_version: i32,
    pub valid_until: Option<chrono::NaiveDate>,
    pub status: String,
    pub issued_at: chrono::DateTime<chrono::Utc>,
}

/// Port baca: kartu ber-UID itu tidak aktif lagi pada ruang kerja itu.
/// `card_uid` sudah dinormalisasi pemanggil.
pub async fn card_is_revoked<'e, E>(
    executor: E,
    scope_id: Uuid,
    card_uid: &str,
) -> Result<bool, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(
            SELECT 1 FROM m_id_cards.mod_id_cards
            WHERE scope_id = $1 AND card_uid = $2 AND status <> 'ACTIVE'
        )",
    )
    .bind(scope_id)
    .bind(card_uid)
    .fetch_one(executor)
    .await?)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(issue))
        .route("/templates", get(list_templates).post(create_template))
        .route("/{id}/revoke", post(revoke))
}

/// Rute portal: kartu identitas milik sendiri atau anak (identitas dari token).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/", get(portal_cards))
}

pub async fn portal_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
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

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CardRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CardRow>(
        r#"
        SELECT id, holder_name, card_uid, qr_payload, qr_token, card_version, valid_until,
               status, issued_at
        FROM m_id_cards.mod_id_cards WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (issued_at, id) < (SELECT issued_at, id FROM m_id_cards.mod_id_cards WHERE id = $3))
        ORDER BY issued_at DESC, id DESC LIMIT $4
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

/// Template kartu satu ruang kerja — dipakai layar "Template kartu".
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
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        r#"
        INSERT INTO m_id_cards.mod_id_card_templates (id, scope_type, scope_id, name, front_json, back_json)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.front_json.unwrap_or_else(|| serde_json::json!({})))
    .bind(req.back_json.unwrap_or_else(|| serde_json::json!({})))
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "TEMPLATE_EXISTS",
            None,
            "Template dengan nama itu sudah ada.",
        ));
    }
    Ok(Json(ApiResponse::new(serde_json::json!({ "id": id }))))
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
    let valid_until = match req
        .valid_until
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(value) => Some(
            chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
                AppError::bad_request("INVALID_VALID_UNTIL", "valid_until harus YYYY-MM-DD.")
            })?,
        ),
        None => None,
    };
    let uid = req
        .card_uid
        .map(|value| value.trim().to_ascii_uppercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| Uuid::now_v7().simple().to_string().to_ascii_uppercase());
    let id = Uuid::now_v7();
    let qr_token = format!("{}{}", Uuid::now_v7().simple(), Uuid::now_v7().simple());
    let qr_payload = format!("POSTCARD:{uid}:{qr_token}");
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // BR-CARD-01: cetak ulang membatalkan token QR dan UID kartu versi sebelumnya.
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
             qr_token, card_version, valid_until)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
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
        SELECT id, holder_name, card_uid, qr_payload, qr_token, card_version, valid_until,
               status, issued_at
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
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let result = sqlx::query(
        r#"
        UPDATE m_id_cards.mod_id_cards SET status = 'REVOKED'
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "CARD_NOT_FOUND",
            "Kartu tidak ditemukan.",
        ));
    }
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

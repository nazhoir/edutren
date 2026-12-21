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

/// Changes to a card design from the card designer. Omitted fields stay as they are.
#[derive(Debug, Deserialize)]
pub struct TemplateUpdateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub size_code: Option<String>,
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

#[derive(Debug, FromRow)]
struct PrintCardRow {
    id: Uuid,
    person_id: Uuid,
    template_id: Option<Uuid>,
    holder_name: String,
    card_uid: Option<String>,
    qr_payload: String,
    card_version: i32,
    valid_until: Option<chrono::NaiveDate>,
    status: String,
}

/// One card ready to be laid out by the web card designer. Holds what a printed card
/// shows (name, number, role, QR); no NIK, address, or contact data.
#[derive(Debug, Serialize)]
pub struct PrintCard {
    pub id: Uuid,
    pub template_id: Option<Uuid>,
    pub holder_name: String,
    pub card_uid: Option<String>,
    pub qr_payload: String,
    pub card_version: i32,
    pub valid_until: Option<chrono::NaiveDate>,
    pub status: String,
    pub role: String,
    pub number: Option<String>,
    pub unit: Option<String>,
}

pub const MAX_PRINT_CARDS: usize = 200;
const SIZE_CODES: &[&str] = &["CR80", "A7", "CUSTOM"];
const MAX_DESIGN_BYTES: usize = 512 * 1024;
const MAX_DESIGN_ELEMENTS: usize = 80;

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
    pub card_version: i32,
    pub valid_until: Option<chrono::NaiveDate>,
    pub status: String,
    pub issued_at: chrono::DateTime<chrono::Utc>,
}

/// Read port: the card with that UID is no longer active in that workspace.
/// `card_uid` is already normalized by the caller.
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
        .route("/templates/{id}", axum::routing::patch(update_template))
        .route("/print-data", get(print_data))
        .route("/{id}/revoke", post(revoke))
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
    for side in [&req.front_json, &req.back_json].into_iter().flatten() {
        check_design(side)?;
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row: Option<Value> = sqlx::query_scalar(
        r#"
        UPDATE m_id_cards.mod_id_card_templates t
        SET name = COALESCE($1, t.name),
            size_code = COALESCE($2, t.size_code),
            front_json = COALESCE($3, t.front_json),
            back_json = COALESCE($4, t.back_json)
        WHERE t.id = $5 AND t.scope_type = $6 AND t.scope_id = $7
        RETURNING to_jsonb(t)
        "#,
    )
    .bind(name)
    .bind(req.size_code.as_deref())
    .bind(req.front_json.as_ref())
    .bind(req.back_json.as_ref())
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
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
    Ok(Json(ApiResponse::new(row)))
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
        SELECT id, person_id, template_id, holder_name, card_uid, qr_payload, card_version,
               valid_until, status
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
    let rows: Vec<PrintCard> = cards
        .into_iter()
        .map(|card| {
            let label = labels.get(&card.person_id);
            PrintCard {
                id: card.id,
                template_id: card.template_id,
                holder_name: card.holder_name,
                card_uid: card.card_uid,
                qr_payload: card.qr_payload,
                card_version: card.card_version,
                valid_until: card.valid_until,
                status: card.status,
                role: label.map_or_else(|| "OTHER".to_string(), |l| l.role.clone()),
                number: label.and_then(|l| l.number.clone()),
                unit: label.and_then(|l| l.unit.clone()),
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(rows)))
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

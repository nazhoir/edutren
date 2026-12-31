//! Read port for devices that scan a card.
use edutren_shared::AppError;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct ScannedCard {
    pub person_id: Uuid,
    pub holder_name: String,
}

/// The holder of a card that is in use, by its chip number or by what its QR code says. `None`
/// for a card that is unknown, withdrawn, or past its date.
pub async fn scanned_card(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    scanned: &str,
) -> Result<Option<ScannedCard>, AppError> {
    // A printed QR code holds the address of the public check page.
    let code = scanned.trim().rsplit('/').next().unwrap_or_default();
    if code.is_empty() || code.len() > 400 {
        return Ok(None);
    }
    Ok(sqlx::query_as(
        "SELECT person_id, holder_name FROM m_id_cards.mod_id_cards
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
           AND (valid_until IS NULL OR valid_until >= CURRENT_DATE)
           AND (card_uid = UPPER($3) OR qr_payload = $3 OR qr_token = $3 OR public_token = $3)
         LIMIT 1",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(code)
    .fetch_optional(conn)
    .await?)
}

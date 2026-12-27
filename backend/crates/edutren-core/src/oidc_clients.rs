//! OIDC client rows (`core_sso_clients`) that other parts of the core create, such as the
//! client of a newly bound domain. The provider itself lives in `edutren-identity` (`sso`).

use edutren_shared::AppError;
use uuid::Uuid;

pub fn client_id_for(target_type: &str, id: Uuid) -> String {
    format!(
        "edutren-{}-{}",
        target_type.to_ascii_lowercase(),
        id.simple()
    )
}

/// Every verified domain binding automatically becomes an OIDC client.
/// Called inside the `domains` tenant transaction so a new domain
/// can use SSO right away without manual registration.
pub async fn ensure_client_for_binding(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    target_type: &str,
    target_code: Option<&str>,
    hostname: &str,
) -> Result<Uuid, AppError> {
    let redirect = format!("https://{hostname}/auth/callback");
    let existing: Option<(Uuid, Vec<String>)> = sqlx::query_as(
        "SELECT id, redirect_uris FROM core_sso_clients
         WHERE scope_type = $1 AND scope_id = $2
           AND target_type = $3 AND target_code IS NOT DISTINCT FROM $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(target_type)
    .bind(target_code)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((id, uris)) = existing {
        if !uris.iter().any(|item| item == &redirect) {
            let mut updated = uris;
            updated.push(redirect);
            sqlx::query(
                "UPDATE core_sso_clients SET redirect_uris = $2, updated_at = NOW() WHERE id = $1",
            )
            .bind(id)
            .bind(&updated)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(id);
    }
    let id = Uuid::new_v4();
    let client_id = client_id_for(target_type, id);
    sqlx::query(
        "INSERT INTO core_sso_clients
         (id, scope_type, scope_id, client_id, name, target_type, target_code,
          redirect_uris, audience)
         VALUES ($1, $2, $3, $4, $5, $6, $7, ARRAY[$8], $4)",
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(&client_id)
    .bind(hostname)
    .bind(target_type)
    .bind(target_code)
    .bind(&redirect)
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

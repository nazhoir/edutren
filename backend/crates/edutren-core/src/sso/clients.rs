//! OIDC client registry: list, create, and binding-linked clients.

use super::*;

pub(super) fn ensure_admin(auth: &AuthContext) -> Result<(), AppError> {
    let allowed = auth.is_superadmin
        || auth
            .role_code
            .as_deref()
            .is_some_and(|role| role.contains("ADMIN"));
    if allowed {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            None,
            "Hanya Admin ruang kerja atau Superadmin yang dapat mengelola klien SSO.",
        ))
    }
}

pub(super) const CLIENT_COLUMNS: &str =
    "id, scope_type, scope_id, client_id, client_secret_hash, name,
     target_type, target_code, redirect_uris, post_logout_redirect_uris, audience, is_active";

#[utoipa::path(
    get,
    path = "/api/v1/sso/clients",
    tag = "SSO",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<SsoClientDto>>))
)]
pub async fn list_clients(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SsoClientDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<ClientRow> = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY target_type, target_code NULLS FIRST"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter().map(SsoClientDto::from).collect(),
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/sso/clients",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = CreateClientRequest,
    responses((status = 200, body = ApiResponse<CreatedClientDto>))
)]
pub async fn create_client(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<CreateClientRequest>,
) -> Result<Json<ApiResponse<CreatedClientDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !scope_target_allowed(&payload.target_type, payload.target_code.as_deref()) {
        return Err(AppError::bad_request(
            "SSO_TARGET_INVALID",
            "target_type harus WORKSPACE (tanpa kode), GROUP, atau MODULE (dengan kode).",
        ));
    }
    if payload.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "SSO_CLIENT_NAME_REQUIRED",
            "Nama klien wajib diisi.",
        ));
    }
    if payload.redirect_uris.is_empty() {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_REQUIRED",
            "Minimal satu redirect URI terdaftar.",
        ));
    }
    let public_client = payload.public_client.unwrap_or(false);
    for uri in payload
        .redirect_uris
        .iter()
        .chain(payload.post_logout_redirect_uris.iter())
    {
        if !redirect_allowed(uri, std::slice::from_ref(uri)) {
            return Err(AppError::bad_request(
                "SSO_REDIRECT_INVALID",
                format!("Redirect URI {uri} harus https:// atau skema aplikasi edutren."),
            ));
        }
        if native_redirect(uri) && !public_client {
            return Err(AppError::bad_request(
                "SSO_REDIRECT_INVALID",
                "Skema edutren:// hanya untuk klien publik (aplikasi mobile).",
            ));
        }
    }

    let id = Uuid::new_v4();
    let client_id = client_id_for(&payload.target_type, id);
    // Public clients do not store a secret; PKCE S256 is the only proof.
    let secret = (!public_client).then(|| format!("psso_{}", Uuid::new_v4().simple()));
    let secret_hash = match secret.as_deref() {
        Some(secret) => Some(crate::auth::hash_password(secret)?),
        None => None,
    };

    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_sso_clients
                       WHERE scope_type = $1 AND scope_id = $2
                         AND target_type = $3 AND target_code IS NOT DISTINCT FROM $4)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&payload.target_type)
    .bind(&payload.target_code)
    .fetch_one(&mut *tx)
    .await?;
    if existing {
        return Err(AppError::conflict(
            "SSO_CLIENT_EXISTS",
            None,
            "Target tersebut sudah punya klien SSO.",
        ));
    }
    sqlx::query(
        "INSERT INTO core_sso_clients
         (id, scope_type, scope_id, client_id, client_secret_hash, name, target_type,
          target_code, redirect_uris, post_logout_redirect_uris, audience)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $4)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&client_id)
    .bind(&secret_hash)
    .bind(payload.name.trim())
    .bind(&payload.target_type)
    .bind(&payload.target_code)
    .bind(&payload.redirect_uris)
    .bind(&payload.post_logout_redirect_uris)
    .execute(&mut *tx)
    .await?;
    let row: ClientRow = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients WHERE id = $1"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sso_clients",
            entity_id: id,
            action: "SSO_CLIENT_CREATED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client_id,
                "target_type": payload.target_type,
                "redirect_uris": payload.redirect_uris,
                "public_client": public_client,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(CreatedClientDto {
        client: SsoClientDto::from(row),
        client_secret: secret,
    })))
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

// ------------------------------------------------------- authorization flow

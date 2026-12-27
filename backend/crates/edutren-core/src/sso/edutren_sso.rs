//! Central Edutren SSO: stored config, id_token exchange, member sync.

use super::*;

pub(super) const CONFIG_KEY_EDUTREN_SSO: &str = "sso_edutren";
pub(super) const EDUTREN_SSO_SECRET_LABEL: &[u8] = b"edutren-sso-cfg:";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct StoredEdutrenSso {
    #[serde(default)]
    pub(super) issuer: String,
    #[serde(default)]
    pub(super) client_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EdutrenSsoPublicConfig {
    pub issuer: String,
    pub issuer_override: String,
    pub default_issuer: String,
    pub client_id: String,
    pub has_client_secret: bool,
    /// `database`, `env`, or `none`.
    pub source: String,
    pub callback_url: String,
    pub configured: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEdutrenSsoRequest {
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub clear: bool,
}

pub(super) struct ResolvedEdutrenSso {
    pub(super) issuer: String,
    pub(super) issuer_override: String,
    pub(super) credentials: Option<UpstreamCredentials>,
    pub(super) source: &'static str,
}

pub(super) fn default_edutren_sso_issuer(config: &crate::config::AppConfig) -> String {
    config
        .license_activate_url
        .as_deref()
        .and_then(crate::license_console::console_api_origin)
        .unwrap_or_else(|| "https://api.edutren.com".to_string())
}

pub(super) fn validate_sso_issuer(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().any(char::is_whitespace) || trimmed.contains('?') || trimmed.contains('#') {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO tidak boleh mengandung spasi, query, atau fragmen.",
        ));
    }
    let is_https = trimmed.starts_with("https://");
    let is_local_http = trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://[::1]");
    if !is_https && !is_local_http {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO wajib menggunakan https:// (http:// hanya untuk localhost).",
        ));
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or("");
    if rest.is_empty() {
        return Err(AppError::bad_request(
            "SSO_ISSUER_INVALID",
            "Alamat SSO harus mencantumkan nama host yang valid.",
        ));
    }
    Ok(trimmed.to_string())
}

pub(super) async fn load_edutren_sso_db(
    state: &AppState,
) -> Result<Option<(StoredEdutrenSso, Option<String>)>, AppError> {
    let row: Option<(Value, Option<String>)> =
        sqlx::query_as("SELECT value, secret_enc FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY_EDUTREN_SSO)
            .fetch_optional(&state.pool)
            .await?;
    let Some((val, secret_enc)) = row else {
        return Ok(None);
    };
    let stored: StoredEdutrenSso = serde_json::from_value(val).unwrap_or_default();
    let secret = secret_enc.as_deref().and_then(|enc| {
        crate::storage_bridge::decrypt_secret(
            &state.config.jwt_access_secret,
            EDUTREN_SSO_SECRET_LABEL,
            enc,
        )
        .ok()
    });
    Ok(Some((stored, secret)))
}

pub(super) async fn resolve_edutren_sso(state: &AppState) -> ResolvedEdutrenSso {
    let default_issuer = default_edutren_sso_issuer(&state.config);
    let db = load_edutren_sso_db(state).await.ok().flatten();
    let issuer_override = db
        .as_ref()
        .map(|(s, _)| s.issuer.trim().trim_end_matches('/').to_string())
        .unwrap_or_default();
    let issuer = if issuer_override.is_empty() {
        default_issuer
    } else {
        issuer_override.clone()
    };

    if let Some((stored, Some(secret))) = db {
        let client_id = stored.client_id.trim();
        if !client_id.is_empty() && !secret.trim().is_empty() {
            return ResolvedEdutrenSso {
                issuer,
                issuer_override,
                credentials: Some(UpstreamCredentials {
                    client_id: client_id.to_string(),
                    client_secret: secret,
                }),
                source: "database",
            };
        }
    }

    let env_creds = upstream_credentials(&state.config, Upstream::Edutren);
    let source = if env_creds.is_some() { "env" } else { "none" };
    ResolvedEdutrenSso {
        issuer,
        issuer_override,
        credentials: env_creds,
        source,
    }
}

/// Name and password page of the provider an account signs in with.
pub(crate) async fn password_page(
    state: &AppState,
    provider: &str,
) -> Option<(&'static str, String)> {
    let provider = Upstream::parse(provider)?;
    let issuer = resolve_edutren_sso(state).await.issuer;
    Some((provider.label(), provider.password_url(&issuer)))
}

pub(super) fn public_edutren_sso_dto(
    config: &crate::config::AppConfig,
    resolved: ResolvedEdutrenSso,
) -> EdutrenSsoPublicConfig {
    let configured = resolved.credentials.is_some();
    let client_id = resolved
        .credentials
        .as_ref()
        .map(|c| c.client_id.clone())
        .unwrap_or_default();
    EdutrenSsoPublicConfig {
        issuer: resolved.issuer,
        issuer_override: resolved.issuer_override,
        default_issuer: default_edutren_sso_issuer(config),
        client_id,
        has_client_secret: configured,
        source: resolved.source.to_string(),
        callback_url: upstream_redirect_uri(config, Upstream::Edutren),
        configured,
    }
}

pub(super) async fn get_edutren_sso_config(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<EdutrenSsoPublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let resolved = resolve_edutren_sso(&state).await;
    Ok(Json(ApiResponse::new(public_edutren_sso_dto(
        &state.config,
        resolved,
    ))))
}

pub(super) async fn put_edutren_sso_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateEdutrenSsoRequest>,
) -> Result<Json<ApiResponse<EdutrenSsoPublicConfig>>, AppError> {
    auth.require_superadmin()?;
    let existing = load_edutren_sso_db(&state).await?;

    if req.clear {
        let mut tx = crate::db::begin_system_tx(&state.pool).await?;
        sqlx::query("DELETE FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY_EDUTREN_SSO)
            .execute(&mut *tx)
            .await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "core_platform_config",
                entity_id: Uuid::nil(),
                action: "SSO_EDUTREN_CONFIG_CLEARED",
                before_state: existing.as_ref().map(|(s, secret)| {
                    json!({
                        "issuer": s.issuer,
                        "client_id": s.client_id,
                        "has_client_secret": secret.is_some(),
                    })
                }),
                after_state: None,
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        tx.commit().await?;
        let resolved = resolve_edutren_sso(&state).await;
        return Ok(Json(ApiResponse::new(public_edutren_sso_dto(
            &state.config,
            resolved,
        ))));
    }

    let issuer_override = validate_sso_issuer(req.issuer.as_deref().unwrap_or(""))?;
    let client_id = req
        .client_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if client_id.is_empty() || client_id.len() > 200 || client_id.chars().any(char::is_whitespace) {
        return Err(AppError::bad_request(
            "SSO_CLIENT_ID_INVALID",
            "Client ID SSO Edutren wajib diisi (tanpa spasi, maksimal 200 karakter).",
        ));
    }

    let old_secret = existing.as_ref().and_then(|(_, s)| s.clone());
    let env_fallback = match (
        state.config.sso_edutren_client_id.as_deref().map(str::trim),
        state.config.sso_edutren_client_secret.as_deref(),
    ) {
        (Some(env_id), Some(env_secret))
            if env_id == client_id && !env_secret.trim().is_empty() =>
        {
            Some(env_secret.to_string())
        }
        _ => None,
    };
    let next_secret = match req
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(s.to_string()),
        None => old_secret.or(env_fallback),
    };
    let Some(plain_secret) = next_secret else {
        return Err(AppError::bad_request(
            "SSO_CLIENT_SECRET_REQUIRED",
            "Client secret SSO Edutren wajib diisi.",
        ));
    };

    let secret_enc = crate::storage_bridge::encrypt_secret(
        &state.config.jwt_access_secret,
        EDUTREN_SSO_SECRET_LABEL,
        &plain_secret,
    )?;
    let stored = StoredEdutrenSso {
        issuer: issuer_override.clone(),
        client_id: client_id.clone(),
    };
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_platform_config (key, value, secret_enc, updated_at)
         VALUES ($1, $2, $3, NOW())
         ON CONFLICT (key) DO UPDATE SET
            value = EXCLUDED.value,
            secret_enc = EXCLUDED.secret_enc,
            updated_at = NOW()",
    )
    .bind(CONFIG_KEY_EDUTREN_SSO)
    .bind(serde_json::to_value(&stored).unwrap_or_else(|_| json!({})))
    .bind(secret_enc)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_platform_config",
            entity_id: Uuid::nil(),
            action: "SSO_EDUTREN_CONFIG_UPDATED",
            before_state: existing.as_ref().map(|(s, secret)| {
                json!({
                    "issuer": s.issuer,
                    "client_id": s.client_id,
                    "has_client_secret": secret.is_some(),
                })
            }),
            after_state: Some(json!({
                "issuer": stored.issuer,
                "client_id": stored.client_id,
                "has_client_secret": true,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let resolved = resolve_edutren_sso(&state).await;
    Ok(Json(ApiResponse::new(public_edutren_sso_dto(
        &state.config,
        resolved,
    ))))
}

/// Exchanges a verified central Edutren SSO `id_token` (signed with EdDSA by `api.edutren.com`
/// for the public mobile client `edutren-mobile`) into a local institution session
/// (`access_token` + 30-day `refresh_token`).
#[utoipa::path(
    post,
    path = "/api/v1/public/sso/edutren/exchange",
    tag = "SSO",
    request_body = EdutrenSsoExchangeRequest,
    responses((status = 200, body = ApiResponse<crate::auth::AuthTokenResponse>))
)]
pub async fn exchange_edutren_sso(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<EdutrenSsoExchangeRequest>,
) -> Result<Json<ApiResponse<crate::auth::AuthTokenResponse>>, AppError> {
    let raw_token = payload.id_token.trim();
    if raw_token.is_empty() {
        return Err(AppError::bad_request(
            "SSO_ID_TOKEN_REQUIRED",
            "id_token SSO Edutren wajib diisi.",
        ));
    }
    let edutren_sso = resolve_edutren_sso(&state).await;
    let auds = accepted_edutren_audiences_with(
        &state.config,
        edutren_sso
            .credentials
            .as_ref()
            .map(|c| c.client_id.as_str()),
    );
    let aud_refs: Vec<&str> = auds.iter().map(String::as_str).collect();
    let claims = verify_upstream_id_token_audiences(
        &state.config,
        Upstream::Edutren,
        &aud_refs,
        raw_token,
        Some(edutren_sso.issuer.as_str()),
    )
    .await?;
    let email = claims
        .email
        .or(claims.preferred_username)
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| value.contains('@'))
        .ok_or_else(|| {
            AppError::unauthorized(
                "SSO_UPSTREAM_EMAIL_MISSING",
                "Token SSO Edutren tidak menyertakan alamat email.",
            )
        })?;
    if !claim_true(claims.email_verified.as_ref()) {
        return Err(AppError::unauthorized(
            "SSO_UPSTREAM_EMAIL_UNVERIFIED",
            "Email akun SSO Edutren belum terverifikasi.",
        ));
    }

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    // Enforce EDUTREN upstream policy if explicitly configured for any workspace on this server.
    let policies: Vec<(Vec<String>, bool)> = sqlx::query_as(
        "SELECT allowed_domains, is_enabled FROM core_sso_upstream_policies WHERE provider = 'EDUTREN'",
    )
    .fetch_all(&mut *tx)
    .await?;
    if !policies.is_empty() {
        let enabled: Vec<&Vec<String>> = policies
            .iter()
            .filter(|(_, is_enabled)| *is_enabled)
            .map(|(domains, _)| domains)
            .collect();
        if enabled.is_empty() {
            return Err(AppError::forbidden(
                "SSO_PROVIDER_DISABLED",
                None,
                "Masuk melalui SSO Edutren sedang dinonaktifkan oleh admin lembaga.",
            ));
        }
        if !enabled
            .iter()
            .any(|allowed| email_domain_allowed(&email, allowed))
        {
            return Err(AppError::forbidden(
                "SSO_UPSTREAM_DOMAIN_DENIED",
                None,
                "Domain email ini tidak diizinkan masuk ke lembaga ini.",
            ));
        }
    }

    let user_id: Uuid =
        sqlx::query_scalar("SELECT id FROM core_users WHERE lower(email) = $1 AND is_active")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| {
                AppError::forbidden(
                    "SSO_UPSTREAM_ACCOUNT_UNKNOWN",
                    None,
                    "Akun dengan email ini belum terdaftar atau nonaktif di lembaga ini. Hubungi admin sekolah.",
                )
            })?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_users",
            entity_id: user_id,
            action: "SSO_MOBILE_EXCHANGE",
            before_state: None,
            after_state: Some(json!({ "provider": "EDUTREN", "email": email })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    let session = crate::auth::issue_session(&state, &headers, user_id).await?;
    Ok(Json(ApiResponse::new(session)))
}

/// Syncs active local users with valid email addresses to Edutren central SSO
/// (`POST /v1/bridge/sso/members/sync`, free unlimited SSO).
/// Optionally sends 1-click activation invitations billed to the institution's Layanan Email quota.
#[utoipa::path(
    post,
    path = "/api/v1/sso/sync-edutren",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = SyncEdutrenSsoRequest,
    responses((status = 200, body = ApiResponse<SyncEdutrenSsoResponse>))
)]
pub async fn sync_edutren_sso_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<SyncEdutrenSsoRequest>,
) -> Result<Json<ApiResponse<SyncEdutrenSsoResponse>>, AppError> {
    if !auth.is_superadmin {
        crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    }

    let (scope_opt, sid) = auth
        .active_module_scope()
        .map(|(st, id)| (Some(st.as_str().to_string()), Some(id)))
        .unwrap_or((None, None));
    let (origin, token, inst_id) =
        crate::storage_bridge::bridge_credentials_for(&state, scope_opt.as_deref(), sid).await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows: Vec<(String, String, Option<String>)> = match (scope_opt.as_deref(), sid) {
        (Some("FOUNDATION"), Some(fid)) => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, m.role_code
                 FROM core_users u
                 JOIN core_context_memberships m ON m.user_id = u.id AND m.is_active
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1
                   AND m.foundation_id = $1",
            )
            .bind(fid)
            .fetch_all(&mut *tx)
            .await?
        }
        (Some("INSTITUTION"), Some(iid)) => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, m.role_code
                 FROM core_users u
                 JOIN core_context_memberships m ON m.user_id = u.id AND m.is_active
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1
                   AND m.institution_id = $1",
            )
            .bind(iid)
            .fetch_all(&mut *tx)
            .await?
        }
        _ => {
            sqlx::query_as(
                "SELECT u.email::text, u.full_name, NULL::text
                 FROM core_users u
                 WHERE u.is_active
                   AND u.email IS NOT NULL
                   AND position('@' in u.email::text) > 1",
            )
            .fetch_all(&mut *tx)
            .await?
        }
    };
    tx.commit().await?;

    let mut dedup: std::collections::BTreeMap<String, (String, &'static str)> =
        std::collections::BTreeMap::new();
    for (raw_email, full_name, role_code) in rows {
        let email = raw_email.trim().to_ascii_lowercase();
        if email.is_empty() || !email.contains('@') {
            continue;
        }
        let mapped = map_edutren_sso_role(role_code.as_deref());
        dedup
            .entry(email)
            .and_modify(|existing| {
                if mapped == "admin" {
                    existing.1 = "admin";
                }
                if existing.0.trim().is_empty() && !full_name.trim().is_empty() {
                    existing.0 = full_name.trim().to_string();
                }
            })
            .or_insert_with(|| (full_name.trim().to_string(), mapped));
    }

    let members: Vec<Value> = dedup
        .into_iter()
        .map(|(email, (name, role))| {
            json!({
                "email": email,
                "name": if name.is_empty() { Value::Null } else { Value::String(name) },
                "role": role,
            })
        })
        .collect();

    if members.is_empty() {
        return Ok(Json(ApiResponse::new(SyncEdutrenSsoResponse {
            total_users: 0,
            batches: 0,
            synced: 0,
            invited: 0,
            skipped: Vec::new(),
            invite_errors: Vec::new(),
        })));
    }

    let client = crate::storage_bridge::bridge_http_client();
    let mut batches = 0usize;
    let mut synced = 0usize;
    let mut invited = 0usize;
    let mut skipped = Vec::new();
    let mut invite_errors = Vec::new();

    for chunk in members.chunks(500) {
        batches += 1;
        let res = client
            .post(format!("{origin}/v1/bridge/sso/members/sync"))
            .timeout(std::time::Duration::from_secs(60))
            .header("x-edutren-license-token", &token)
            .header("x-edutren-installation-id", &inst_id)
            .json(&json!({
                "members": chunk,
                "send_invite": payload.send_invite,
            }))
            .send()
            .await
            .map_err(|e| {
                AppError::service_unavailable(
                    "SSO_SYNC_UNREACHABLE",
                    format!("Layanan SSO Edutren tidak terjangkau: {e}"),
                )
            })?;
        let status = res.status();
        let body: Value = res.json().await.unwrap_or_else(|_| json!({}));
        if !status.is_success() {
            let err_msg = body["error"]["message"]
                .as_str()
                .or_else(|| body["message"].as_str())
                .unwrap_or("Sinkronisasi anggota SSO gagal.")
                .to_string();
            return Err(AppError::service_unavailable("SSO_SYNC_FAILED", err_msg));
        }
        synced += body["synced"].as_u64().unwrap_or(0) as usize;
        invited += body["invited"].as_u64().unwrap_or(0) as usize;
        if let Some(arr) = body["skipped"].as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    skipped.push(s.to_string());
                }
            }
        }
        if let Some(arr) = body["invite_errors"].as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    invite_errors.push(s.to_string());
                }
            }
        }
    }

    let mut audit_tx = crate::db::begin_system_tx(&state.pool).await?;
    AuditRecorder::record(
        &mut audit_tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: (scope_opt.as_deref() == Some("FOUNDATION"))
                .then_some(sid)
                .flatten(),
            institution_id: (scope_opt.as_deref() == Some("INSTITUTION"))
                .then_some(sid)
                .flatten(),
            entity_table: "core_users",
            entity_id: sid.unwrap_or(auth.user_id),
            action: "SSO_MEMBERS_SYNCED",
            before_state: None,
            after_state: Some(json!({
                "total_users": members.len(),
                "synced": synced,
                "invited": invited,
                "send_invite": payload.send_invite,
            })),
            ip_address: None,
        },
    )
    .await?;
    audit_tx.commit().await?;

    Ok(Json(ApiResponse::new(SyncEdutrenSsoResponse {
        total_users: members.len(),
        batches,
        synced,
        invited,
        skipped,
        invite_errors,
    })))
}

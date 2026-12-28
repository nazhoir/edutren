//! Authorization code flow: authorize, token, session exchange, userinfo, logout.

use super::*;

pub(super) async fn load_client(pool: &PgPool, client_id: &str) -> Result<ClientRow, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let row: Option<ClientRow> = sqlx::query_as(&format!(
        "SELECT {CLIENT_COLUMNS} FROM core_sso_clients WHERE client_id = $1"
    ))
    .bind(client_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    row.ok_or_else(|| AppError::unauthorized("SSO_CLIENT_UNKNOWN", "client_id tidak terdaftar."))
}

#[utoipa::path(
    get,
    path = "/api/v1/sso/authorize",
    tag = "SSO",
    security(("bearer_auth" = [])),
    params(
        ("client_id" = String, Query),
        ("redirect_uri" = String, Query),
        ("response_type" = String, Query),
        ("code_challenge" = String, Query),
        ("code_challenge_method" = Option<String>, Query),
        ("scope" = Option<String>, Query),
        ("state" = Option<String>, Query),
        ("nonce" = Option<String>, Query),
        ("response_mode" = Option<String>, Query),
    ),
    responses((status = 200, body = ApiResponse<AuthorizeDto>))
)]
pub async fn authorize(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<AuthorizeQuery>,
) -> Result<Response, AppError> {
    let redirect_response = match query.response_mode.as_deref() {
        None => false,
        Some("query") => true,
        Some(_) => {
            return Err(AppError::bad_request(
                "SSO_RESPONSE_MODE_UNSUPPORTED",
                "response_mode yang didukung: query.",
            ));
        }
    };
    if query.response_type != "code" {
        return Err(AppError::bad_request(
            "SSO_RESPONSE_TYPE_UNSUPPORTED",
            "response_type harus code.",
        ));
    }
    let method = query
        .code_challenge_method
        .as_deref()
        .unwrap_or("S256")
        .to_ascii_uppercase();
    if method != "S256" && method != "PLAIN" {
        return Err(AppError::bad_request(
            "SSO_PKCE_METHOD_INVALID",
            "code_challenge_method harus S256 atau plain.",
        ));
    }
    // Panjang minimum RFC 7636 untuk challenge (43 karakter base64url).
    if query.code_challenge.len() < 43 {
        return Err(AppError::bad_request(
            "SSO_PKCE_CHALLENGE_INVALID",
            "code_challenge terlalu pendek (minimal 43 karakter).",
        ));
    }
    let scope = require_scope_name(query.scope.as_deref().unwrap_or("openid profile"))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let client = load_client(&state.pool, &query.client_id).await?;
    if !client.is_active {
        return Err(AppError::forbidden(
            "SSO_CLIENT_INACTIVE",
            None,
            "Klien SSO tidak aktif.",
        ));
    }
    if client.scope_type != scope_type.as_str() || client.scope_id != scope_id {
        return Err(AppError::forbidden(
            "SSO_CLIENT_SCOPE_MISMATCH",
            None,
            "Klien SSO milik ruang kerja lain.",
        ));
    }
    if !redirect_allowed(&query.redirect_uri, &client.redirect_uris) {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_NOT_REGISTERED",
            "redirect_uri tidak terdaftar pada klien ini.",
        ));
    }

    let now = Utc::now();
    let code = format!("psso_code_{}", Uuid::new_v4().simple());
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // One active session per (user, workspace) is reused across domains,
    // so logging out on one domain kills the other domains' tokens.
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_sso_sessions
         WHERE user_id = $1 AND scope_type = $2 AND scope_id = $3
           AND revoked_at IS NULL AND expires_at > NOW()
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(auth.user_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let session_id = match existing {
        Some(id) => {
            sqlx::query(
                "UPDATE core_sso_sessions
                 SET last_seen_at = NOW(), expires_at = $2, token_version = $3
                 WHERE id = $1",
            )
            .bind(id)
            .bind(now + Duration::days(SESSION_TTL_DAYS))
            .bind(auth.token_version)
            .execute(&mut *tx)
            .await?;
            id
        }
        None => {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO core_sso_sessions
                 (id, scope_type, scope_id, user_id, session_hash, token_version, user_agent,
                  ip_address, expires_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(auth.user_id)
            .bind(sha256_hex(&format!(
                "{}|{}|{}",
                auth.user_id,
                scope_id,
                Uuid::new_v4()
            )))
            .bind(auth.token_version)
            .bind(auth.user_agent.as_deref())
            .bind(auth.client_ip.as_deref())
            .bind(now + Duration::days(SESSION_TTL_DAYS))
            .execute(&mut *tx)
            .await?;
            id
        }
    };
    sqlx::query(
        "INSERT INTO core_sso_auth_codes
         (id, scope_type, scope_id, client_id, session_id, user_id, code_hash, redirect_uri,
          code_challenge, code_challenge_method, scope, nonce, authenticated_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW(), $13)",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&client.client_id)
    .bind(session_id)
    .bind(auth.user_id)
    .bind(sha256_hex(&code))
    .bind(&query.redirect_uri)
    .bind(&query.code_challenge)
    .bind(&method)
    .bind(&scope)
    .bind(query.nonce.as_deref())
    .bind(now + Duration::seconds(AUTH_CODE_TTL_SECS))
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_sso_sessions",
            entity_id: session_id,
            action: "SSO_AUTHORIZATION_ISSUED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client.client_id,
                "scope": scope,
                "session_id": session_id,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    let dto = AuthorizeDto {
        code,
        state: query.state,
        redirect_uri: query.redirect_uri,
        expires_in: AUTH_CODE_TTL_SECS,
    };
    if redirect_response {
        // May only point to a registered URI (already checked above).
        let mut location = dto.redirect_uri.clone();
        location.push(if location.contains('?') { '&' } else { '?' });
        location.push_str("code=");
        location.push_str(&urlencode(&dto.code));
        if let Some(state) = dto.state.as_deref() {
            location.push_str("&state=");
            location.push_str(&urlencode(state));
        }
        return Ok((StatusCode::FOUND, [(header::LOCATION, location)]).into_response());
    }
    Ok(Json(ApiResponse::new(dto)).into_response())
}

/// Minimal percent-encoding for query values in `Location` (RFC 3986 unreserved).
pub(crate) fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub(super) fn basic_credentials(headers: &HeaderMap) -> Option<(String, String)> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())?;
    let encoded = value
        .strip_prefix("Basic ")
        .or_else(|| value.strip_prefix("basic "))?;
    let decoded = URL_SAFE_NO_PAD.decode(encoded.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (client_id, secret) = text.split_once(':')?;
    Some((client_id.to_string(), secret.to_string()))
}

pub(super) async fn authenticate_client(
    pool: &PgPool,
    client_id: &str,
    secret: &str,
) -> Result<ClientRow, AppError> {
    let client = load_client(pool, client_id).await?;
    match client.client_secret_hash.as_deref() {
        Some(hash) => {
            if secret.is_empty() {
                return Err(AppError::unauthorized(
                    "SSO_CLIENT_AUTH_REQUIRED",
                    "Klien rahasia wajib mengirim client_secret.",
                ));
            }
            if !crate::auth::verify_password(secret, hash) {
                return Err(AppError::unauthorized(
                    "SSO_CLIENT_SECRET_INVALID",
                    "client_secret tidak sah.",
                ));
            }
        }
        // Public client (mobile app): PKCE S256 is the only proof.
        None if secret.is_empty() => {}
        None => {
            return Err(AppError::unauthorized(
                "SSO_CLIENT_SECRET_UNEXPECTED",
                "Klien publik tidak memakai client_secret.",
            ));
        }
    }
    Ok(client)
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct CodeRow {
    pub(super) id: Uuid,
    pub(super) scope_type: String,
    pub(super) scope_id: Uuid,
    pub(super) session_id: Uuid,
    pub(super) user_id: Uuid,
    pub(super) redirect_uri: String,
    pub(super) code_challenge: String,
    pub(super) code_challenge_method: String,
    pub(super) scope: String,
    pub(super) nonce: Option<String>,
    pub(super) authenticated_at: DateTime<Utc>,
    pub(super) expires_at: DateTime<Utc>,
    pub(super) consumed_at: Option<DateTime<Utc>>,
}

/// Validate the authorization code (client, redirect, PKCE) and then mark it used.
/// The conditional consumption marker `consumed_at IS NULL` keeps two parallel
/// requests from both succeeding.
pub(super) async fn consume_code(
    tx: &mut sqlx::PgTransaction<'_>,
    client: &ClientRow,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<CodeRow, AppError> {
    let row: Option<CodeRow> = sqlx::query_as(
        "SELECT c.id, c.scope_type, c.scope_id, c.session_id, c.user_id, c.redirect_uri,
                c.code_challenge, c.code_challenge_method, c.scope, c.nonce,
                c.authenticated_at, c.expires_at, c.consumed_at
         FROM core_sso_auth_codes c
         WHERE c.code_hash = $1 AND c.client_id = $2",
    )
    .bind(sha256_hex(code))
    .bind(&client.client_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return Err(AppError::unauthorized(
            "SSO_CODE_INVALID",
            "Kode otorisasi tidak sah.",
        ));
    };
    if row.consumed_at.is_some() || row.expires_at <= Utc::now() {
        return Err(AppError::unauthorized(
            "SSO_CODE_EXPIRED",
            "Kode otorisasi sudah dipakai atau kedaluwarsa.",
        ));
    }
    if row.redirect_uri != redirect_uri {
        return Err(AppError::bad_request(
            "SSO_REDIRECT_MISMATCH",
            "redirect_uri tidak sama dengan saat otorisasi.",
        ));
    }
    if client.client_secret_hash.is_none() && row.code_challenge_method != "S256" {
        return Err(AppError::bad_request(
            "SSO_PKCE_METHOD_INVALID",
            "Klien publik wajib memakai PKCE S256.",
        ));
    }
    if !pkce_matches(
        code_verifier,
        &row.code_challenge,
        &row.code_challenge_method,
    ) {
        return Err(AppError::unauthorized(
            "SSO_PKCE_INVALID",
            "code_verifier tidak cocok dengan code_challenge.",
        ));
    }
    let consumed = sqlx::query(
        "UPDATE core_sso_auth_codes SET consumed_at = NOW()
         WHERE id = $1 AND consumed_at IS NULL",
    )
    .bind(row.id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if consumed != 1 {
        return Err(AppError::unauthorized(
            "SSO_CODE_EXPIRED",
            "Kode otorisasi sudah dipakai.",
        ));
    }
    Ok(row)
}

#[utoipa::path(
    post,
    path = "/api/v1/public/sso/token",
    tag = "SSO",
    request_body = TokenRequest,
    responses((status = 200, body = ApiResponse<TokenResponseDto>))
)]
pub async fn token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(payload): Form<TokenRequest>,
) -> Result<Json<ApiResponse<TokenResponseDto>>, AppError> {
    if payload.grant_type != "authorization_code" {
        // shortcut: only Authorization Code is supported; add refresh_token
        // when mobile clients need long sessions without logging in again.
        return Err(AppError::bad_request(
            "SSO_GRANT_UNSUPPORTED",
            "grant_type yang didukung: authorization_code.",
        ));
    }
    let (client_id, secret) = match basic_credentials(&headers) {
        Some(credentials) => credentials,
        None => (
            payload.client_id.clone().unwrap_or_default(),
            payload.client_secret.clone().unwrap_or_default(),
        ),
    };
    if client_id.is_empty() {
        return Err(AppError::unauthorized(
            "SSO_CLIENT_AUTH_REQUIRED",
            "Klien wajib mengirim client_id.",
        ));
    }
    let client = authenticate_client(&state.pool, &client_id, &secret).await?;

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let row = consume_code(
        &mut tx,
        &client,
        &payload.code,
        &payload.redirect_uri,
        &payload.code_verifier,
    )
    .await?;

    let material = signing_material(&state.config)?;
    let now = Utc::now();
    let issuer = issuer(&state.config);
    let user_name: Option<String> =
        sqlx::query_scalar("SELECT full_name FROM core_users WHERE id = $1")
            .bind(row.user_id)
            .fetch_optional(&mut *tx)
            .await?;

    let id_claims = json!({
        "iss": issuer,
        "sub": row.user_id,
        "aud": client.audience,
        "exp": (now + Duration::seconds(TOKEN_TTL_SECS)).timestamp(),
        "iat": now.timestamp(),
        "auth_time": row.authenticated_at.timestamp(),
        "nonce": row.nonce,
        "sid": row.session_id,
        "name": user_name,
        "scope": row.scope,
    });
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(material.kid.clone());
    let id_token = encode(&header, &id_claims, &material.encoding)
        .map_err(|e| AppError::Internal(format!("gagal menandatangani id_token: {e}")))?;
    let access_claims = json!({
        "iss": issuer,
        "sub": row.user_id,
        "aud": client.audience,
        "exp": (now + Duration::seconds(TOKEN_TTL_SECS)).timestamp(),
        "iat": now.timestamp(),
        "auth_time": row.authenticated_at.timestamp(),
        "sid": row.session_id,
        "scope": row.scope,
        "token_type": "access",
    });
    let access_token = encode(&header, &access_claims, &material.encoding)
        .map_err(|e| AppError::Internal(format!("gagal menandatangani access token: {e}")))?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(row.user_id),
            foundation_id: (row.scope_type == "FOUNDATION").then_some(row.scope_id),
            institution_id: (row.scope_type == "INSTITUTION").then_some(row.scope_id),
            entity_table: "core_sso_sessions",
            entity_id: row.session_id,
            action: "SSO_TOKEN_ISSUED",
            before_state: None,
            after_state: Some(json!({
                "client_id": client.client_id,
                "scope": row.scope,
                "aud": client.audience,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(TokenResponseDto {
        access_token,
        id_token,
        token_type: "Bearer".to_string(),
        expires_in: TOKEN_TTL_SECS,
        scope: row.scope,
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SessionExchangeRequest {
    pub client_id: String,
    pub code: String,
    pub redirect_uri: String,
    pub code_verifier: String,
}

/// The mobile app exchanges an SSO code (PKCE S256) for a regular platform
/// session — a 15-minute access token + a 30-day refresh token — so module APIs
/// keep using platform tokens, not module `aud` tokens.
#[utoipa::path(
    post,
    path = "/api/v1/public/sso/session",
    tag = "SSO",
    request_body = SessionExchangeRequest,
    responses((status = 200, body = ApiResponse<crate::auth::AuthTokenResponse>))
)]
pub async fn exchange_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<SessionExchangeRequest>,
) -> Result<Json<ApiResponse<crate::auth::AuthTokenResponse>>, AppError> {
    let client = load_client(&state.pool, &payload.client_id).await?;
    if !client.is_active {
        return Err(AppError::forbidden(
            "SSO_CLIENT_INACTIVE",
            None,
            "Klien SSO tidak aktif.",
        ));
    }
    if client.client_secret_hash.is_some() {
        return Err(AppError::forbidden(
            "SSO_CLIENT_NOT_PUBLIC",
            None,
            "Penukaran sesi hanya untuk klien publik (aplikasi mobile).",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let row = consume_code(
        &mut tx,
        &client,
        &payload.code,
        &payload.redirect_uri,
        &payload.code_verifier,
    )
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(row.user_id),
            foundation_id: (row.scope_type == "FOUNDATION").then_some(row.scope_id),
            institution_id: (row.scope_type == "INSTITUTION").then_some(row.scope_id),
            entity_table: "core_sso_sessions",
            entity_id: row.session_id,
            action: "SSO_SESSION_EXCHANGED",
            before_state: None,
            after_state: Some(json!({ "client_id": client.client_id })),
            ip_address: headers
                .get("x-forwarded-for")
                .and_then(|value| value.to_str().ok()),
        },
    )
    .await?;
    tx.commit().await?;

    let session = crate::auth::issue_session(&state, &headers, row.user_id).await?;
    Ok(Json(ApiResponse::new(session)))
}

/// Verified access token claims.
#[derive(Debug, Serialize)]
pub struct AccessClaims {
    pub sub: Uuid,
    pub aud: String,
    pub sid: Uuid,
    pub scope: String,
    pub auth_time: i64,
}

/// Verify the signature + `aud`. A module calls this with its own `client_id`
/// so module A's tokens are not valid in module B.
pub fn verify_access_token(
    config: &crate::config::AppConfig,
    token: &str,
    expected_audience: Option<&str>,
) -> Result<AccessClaims, AppError> {
    let material = signing_material(config)?;
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[issuer(config)]);
    match expected_audience {
        Some(audience) => validation.set_audience(&[audience]),
        // Userinfo does not know the calling client; `aud` is returned as is.
        None => validation.validate_aud = false,
    }
    let data =
        decode::<Value>(token, &decoding_key(&material.public_raw), &validation).map_err(|_| {
            AppError::unauthorized(
                "SSO_TOKEN_INVALID",
                "Access token tidak sah atau kedaluwarsa.",
            )
        })?;
    let claims = data.claims;
    Ok(AccessClaims {
        sub: claims
            .get("sub")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_INVALID", "sub tidak sah."))?,
        aud: claims
            .get("aud")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        sid: claims
            .get("sid")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_INVALID", "sid tidak sah."))?,
        scope: claims
            .get("scope")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        auth_time: claims
            .get("auth_time")
            .and_then(Value::as_i64)
            .unwrap_or_default(),
    })
}

pub(super) async fn session_revoked(pool: &PgPool, session_id: Uuid) -> Result<bool, AppError> {
    let mut tx = crate::db::begin_system_tx(pool).await?;
    let revoked: Option<Option<DateTime<Utc>>> =
        sqlx::query_scalar("SELECT revoked_at FROM core_sso_sessions WHERE id = $1")
            .bind(session_id)
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(matches!(revoked, None | Some(Some(_))))
}

pub(super) fn bearer(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            value
                .strip_prefix("Bearer ")
                .or_else(|| value.strip_prefix("bearer "))
        })
        .ok_or_else(|| AppError::unauthorized("SSO_TOKEN_REQUIRED", "Access token wajib dikirim."))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/sso/userinfo",
    tag = "SSO",
    params(("authorization" = String, Header, description = "Bearer access token")),
    responses((status = 200, body = ApiResponse<UserInfoDto>))
)]
pub async fn userinfo(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiResponse<UserInfoDto>>, AppError> {
    let claims = verify_access_token(&state.config, bearer(&headers)?, None)?;
    if session_revoked(&state.pool, claims.sid).await? {
        return Err(AppError::unauthorized(
            "SSO_SESSION_REVOKED",
            "Sesi sudah berakhir; login ulang.",
        ));
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    #[derive(sqlx::FromRow)]
    struct UserInfoRow {
        full_name: String,
        institution_id: Option<Uuid>,
        foundation_id: Option<Uuid>,
        parent_foundation: Option<Uuid>,
        role_code: Option<String>,
    }
    let row: Option<UserInfoRow> = sqlx::query_as(
        "SELECT u.full_name,
                    CASE WHEN s.scope_type = 'INSTITUTION' THEN s.scope_id END AS institution_id,
                    CASE WHEN s.scope_type = 'FOUNDATION' THEN s.scope_id END AS foundation_id,
                    (SELECT i.foundation_id FROM core_institutions i
                      WHERE i.id = s.scope_id AND s.scope_type = 'INSTITUTION') AS parent_foundation,
                    (SELECT m.role_code FROM core_context_memberships m
                      WHERE m.user_id = u.id AND m.is_active
                        AND ((m.foundation_id = s.scope_id AND s.scope_type = 'FOUNDATION')
                          OR (m.institution_id = s.scope_id AND s.scope_type = 'INSTITUTION'))
                      ORDER BY m.created_at
                      LIMIT 1) AS role_code
             FROM core_users u
             JOIN core_sso_sessions s ON s.id = $2 AND s.user_id = u.id
             WHERE u.id = $1",
    )
    .bind(claims.sub)
    .bind(claims.sid)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(row) = row else {
        return Err(AppError::unauthorized(
            "SSO_USER_UNKNOWN",
            "Pengguna tidak ditemukan.",
        ));
    };
    Ok(Json(ApiResponse::new(UserInfoDto {
        sub: claims.sub.to_string(),
        aud: claims.aud,
        name: Some(row.full_name),
        role_code: row.role_code,
        foundation_id: row.foundation_id.or(row.parent_foundation),
        institution_id: row.institution_id,
        scope: claims.scope,
        auth_time: claims.auth_time,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/sso/logout",
    tag = "SSO",
    security(("bearer_auth" = [])),
    request_body = LogoutRequest,
    responses((status = 200, body = ApiResponse<LogoutDto>))
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LogoutRequest>,
) -> Result<Json<ApiResponse<LogoutDto>>, AppError> {
    let claims = verify_access_token(&state.config, &payload.id_token_hint, None)?;
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let revoked = sqlx::query(
        "UPDATE core_sso_sessions SET revoked_at = NOW()
         WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(claims.sid)
    .bind(claims.sub)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(claims.sub),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_sso_sessions",
            entity_id: claims.sid,
            action: "SSO_SESSION_REVOKED",
            before_state: None,
            after_state: Some(json!({ "aud": claims.aud, "revoked": revoked == 1 })),
            ip_address: headers
                .get("x-forwarded-for")
                .and_then(|value| value.to_str().ok()),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(LogoutDto {
        revoked: revoked == 1,
    })))
}

// ------------------------------------------------ IdP eksternal

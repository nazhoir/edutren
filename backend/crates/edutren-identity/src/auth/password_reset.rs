//! "Lupa kata sandi": a one-time link sent to the registered email, or handed over by an admin
//! when the owner cannot open that email. The public answer never tells whether the account
//! exists, has an email, or signs in through another provider.

use super::*;
use crate::{
    mailer::{self, MailScope},
    notifications::{NotifyEvent, publish},
};

const LINK_HOURS: i64 = 2;
/// An admin hands the link over in person or by chat, so it lives longer than an emailed one.
const ADMIN_LINK_HOURS: i64 = 24;
const WINDOW_MINUTES: i64 = 15;
const MAX_PER_ACCOUNT: i64 = 3;
const MAX_PER_NETWORK: i64 = 5;
const KEEP_DAYS: i64 = 30;

pub const SENT_MESSAGE: &str = "Bila akun ini punya email terdaftar, link sudah dikirim. \
     Bila tidak menerima, hubungi admin.";

#[derive(Debug, Deserialize, ToSchema)]
pub struct ForgotPasswordRequest {
    /// Email or phone number, the same as on the sign-in page.
    pub identifier: String,
    /// Host of the page, so the link opens on the domain the user knows. Ignored unless it is a
    /// verified domain of this installation.
    #[serde(default)]
    pub host: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ForgotPasswordResponse {
    pub message: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResetTokenRequest {
    pub token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResetTokenResponse {
    pub valid: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminResetResponse {
    pub reset_token: String,
    pub expires_at: chrono::DateTime<Utc>,
}

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/password/forgot", post(forgot_password))
        .route("/password/reset", post(reset_password))
        .route("/password/reset/check", post(check_reset_token))
        .route("/users/{user_id}/password-reset", post(admin_reset))
}

fn new_token() -> String {
    format!("rst_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn invalid_link() -> AppError {
    AppError::bad_request(
        "RESET_LINK_INVALID",
        "Link ini sudah dipakai atau kedaluwarsa. Minta link baru dari halaman Lupa kata sandi.",
    )
}

struct Account {
    id: Uuid,
    name: String,
    email: String,
    sso_provider: Option<String>,
}

/// Ask for a reset link. The email leaves after the answer, so neither the text nor the response
/// time shows whether the account exists.
#[utoipa::path(
    post,
    path = "/api/v1/auth/password/forgot",
    tag = "Auth",
    request_body = ForgotPasswordRequest,
    responses((status = 200, body = ApiResponse<ForgotPasswordResponse>))
)]
pub async fn forgot_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    Json(req): Json<ForgotPasswordRequest>,
) -> Result<Json<ApiResponse<ForgotPasswordResponse>>, AppError> {
    let identifier = req.identifier.trim().to_lowercase();
    if identifier.is_empty() || identifier.len() > 254 {
        return Err(AppError::bad_request(
            "IDENTIFIER_REQUIRED",
            "Isi email atau nomor HP akun Anda.",
        ));
    }
    let ip =
        crate::middleware::client_ip(&state.config, &headers, peer.map(|Extension(info)| info.0));

    let mut tx = begin_system_tx(&state.pool).await?;
    if let Some(ip) = ip.as_deref() {
        // Requests from one network are counted one at a time, or a burst would pass the limit.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('password-reset:' || $1, 0))")
            .bind(ip)
            .execute(&mut *tx)
            .await?;
        let recent: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core_password_resets
             WHERE client_ip = $1 AND created_by_user_id IS NULL
               AND created_at > NOW() - make_interval(mins => $2::int)",
        )
        .bind(ip)
        .bind(WINDOW_MINUTES as i32)
        .fetch_one(&mut *tx)
        .await?;
        if recent >= MAX_PER_NETWORK {
            return Err(AppError::too_many_requests(
                "RESET_RATE_LIMITED",
                format!(
                    "Terlalu banyak permintaan dari jaringan ini. Coba lagi dalam {WINDOW_MINUTES} menit."
                ),
            ));
        }
    }
    sqlx::query(
        "DELETE FROM core_password_resets WHERE created_at < NOW() - make_interval(days => $1::int)",
    )
    .bind(KEEP_DAYS as i32)
    .execute(&mut *tx)
    .await?;

    let account: Option<Account> = sqlx::query_as::<_, (Uuid, String, String, Option<String>)>(
        "SELECT id, full_name, email::text, sso_provider FROM core_users
         WHERE (email = $1 OR phone = $1) AND is_active AND email IS NOT NULL
         ORDER BY (email = $1) DESC NULLS LAST LIMIT 1
         FOR UPDATE",
    )
    .bind(&identifier)
    .fetch_optional(&mut *tx)
    .await?
    .map(|(id, name, email, sso_provider)| Account {
        id,
        name,
        email,
        sso_provider,
    });
    let account = match account {
        Some(account) => {
            let recent: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM core_password_resets
                 WHERE user_id = $1 AND created_by_user_id IS NULL
                   AND created_at > NOW() - make_interval(mins => $2::int)",
            )
            .bind(account.id)
            .bind(WINDOW_MINUTES as i32)
            .fetch_one(&mut *tx)
            .await?;
            (recent < MAX_PER_ACCOUNT).then_some(account)
        }
        None => None,
    };
    // An account made by another provider gets that provider's address instead of a link.
    let token = account
        .as_ref()
        .filter(|account| account.sso_provider.is_none())
        .map(|_| new_token());
    sqlx::query(
        "INSERT INTO core_password_resets (id, user_id, token_hash, client_ip, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(account.as_ref().map(|account| account.id))
    .bind(token.as_deref().map(hash_token))
    .bind(ip.as_deref())
    .bind(Utc::now() + Duration::hours(LINK_HOURS))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    if let Some(account) = account {
        let state = state.clone();
        tokio::spawn(crate::tenant::scope(
            crate::tenant::TenantContext::default(),
            async move {
                if let Err(error) = send_link(&state, &account, token, req.host).await {
                    tracing::warn!(%error, user_id = %account.id, "lupa kata sandi: email gagal");
                }
            },
        ));
    }
    Ok(Json(ApiResponse::new(ForgotPasswordResponse {
        message: SENT_MESSAGE.into(),
    })))
}

/// The page address for links in emails: the verified domain the request came from, else
/// `PUBLIC_APP_URL`. A host that is not ours is never used, or a forged request could put
/// someone else's site in the email.
async fn page_origin(state: &AppState, host: Option<String>) -> Result<Option<String>, AppError> {
    if let Some(host) = host.as_deref().map(str::trim).filter(|h| !h.is_empty())
        && let Some(binding) = crate::domains::resolve(state, host, "/").await?
    {
        return Ok(Some(format!("https://{}", binding.hostname)));
    }
    Ok(state
        .config
        .public_app_url
        .as_deref()
        .map(|url| url.trim_end_matches('/').to_string())
        .filter(|url| !url.is_empty()))
}

async fn send_link(
    state: &AppState,
    account: &Account,
    token: Option<String>,
    host: Option<String>,
) -> Result<(), AppError> {
    let scope = mail_scope(state, account.id).await?;
    let action = match (token, account.sso_provider.as_deref()) {
        (Some(token), _) => {
            let Some(origin) = page_origin(state, host).await? else {
                report_failure(state, account, scope, "Alamat aplikasi belum diatur.").await?;
                return Err(AppError::Internal("PUBLIC_APP_URL kosong".into()));
            };
            format!(
                "Buka link ini untuk membuat kata sandi baru:\n{origin}/reset-password/{token}\n\n\
                 Link berlaku {LINK_HOURS} jam dan hanya bisa dipakai sekali."
            )
        }
        (None, Some(provider)) => {
            let Some((label, url)) = crate::sso::password_page(state, provider).await else {
                return Ok(());
            };
            format!("Akun Anda masuk lewat {label}, jadi kata sandinya diatur di sana:\n{url}")
        }
        (None, None) => return Ok(()),
    };
    let body = format!(
        "Halo {},\n\nKami menerima permintaan lupa kata sandi untuk akun Edutren Anda.\n\n{action}\n\n\
         Tidak merasa meminta? Abaikan email ini; kata sandi Anda tidak berubah.",
        account.name
    );
    match mailer::send(
        state,
        scope,
        &account.email,
        "Atur ulang kata sandi Edutren",
        &body,
    )
    .await
    {
        Ok(true) => Ok(()),
        Ok(false) => report_failure(state, account, scope, "Layanan Email belum diatur.").await,
        Err(error) => {
            let reason = match &error {
                AppError::BadRequest {
                    code: "MAIL_QUOTA_EXCEEDED",
                    ..
                } => "Kuota Layanan Email sedang habis.",
                AppError::ServiceUnavailable {
                    code: "BRIDGE_TOKEN_MISSING",
                    ..
                } => "Ruang kerja ini belum punya lisensi aktif.",
                _ => "Layanan Email sedang tidak bisa dihubungi.",
            };
            report_failure(state, account, scope, reason).await?;
            Err(error)
        }
    }
}

/// The workspace that pays for the email: the user's school first, then the foundation.
async fn mail_scope(state: &AppState, user_id: Uuid) -> Result<Option<MailScope>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let row: Option<(Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT m.institution_id, COALESCE(m.foundation_id, i.foundation_id)
         FROM core_context_memberships m
         LEFT JOIN core_institutions i ON i.id = m.institution_id
         WHERE m.user_id = $1 AND m.is_active
         ORDER BY (m.institution_id IS NULL), m.created_at, m.id
         LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.and_then(|(institution, foundation_id)| {
        let (scope_type, scope_id) = match institution {
            Some(id) => (ScopeType::Institution, id),
            None => (ScopeType::Foundation, foundation_id?),
        };
        Some(MailScope {
            scope_type,
            scope_id,
            foundation_id,
        })
    }))
}

/// Tell the workspace admins once a day per account, so they can hand over a link themselves.
async fn report_failure(
    state: &AppState,
    account: &Account,
    scope: Option<MailScope>,
    reason: &str,
) -> Result<(), AppError> {
    let Some(scope) = scope else {
        return Ok(());
    };
    let role = match scope.scope_type {
        ScopeType::Foundation => "FOUNDATION_ADMIN",
        ScopeType::Institution => "INSTITUTION_ADMIN",
    };
    let vars = serde_json::json!({ "name": account.name, "reason": reason });
    let mut tx = begin_system_tx(&state.pool).await?;
    publish(
        state,
        &mut tx,
        NotifyEvent {
            scope_type: scope.scope_type,
            scope_id: scope.scope_id,
            user_id: None,
            role_code: Some(role),
            audience: "admin",
            kind: "ACTION",
            event_code: "auth.reset_email.failed",
            link: Some(&format!("/users/{}", account.id)),
            dedupe_key: Some(&format!(
                "reset-email:{}:{}",
                account.id,
                edutren_core::input::today()
            )),
            vars: vars.as_object().cloned().unwrap_or_default(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Lets the page say a link is dead before the user types a new password. The token travels in
/// the body, not the address, so it stays out of access logs.
#[utoipa::path(
    post,
    path = "/api/v1/auth/password/reset/check",
    tag = "Auth",
    request_body = ResetTokenRequest,
    responses((status = 200, body = ApiResponse<ResetTokenResponse>))
)]
pub async fn check_reset_token(
    State(state): State<AppState>,
    Json(req): Json<ResetTokenRequest>,
) -> Result<Json<ApiResponse<ResetTokenResponse>>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let valid: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM core_password_resets r JOIN core_users u ON u.id = r.user_id
             WHERE r.token_hash = $1 AND r.used_at IS NULL AND r.expires_at > NOW() AND u.is_active)",
    )
    .bind(hash_token(req.token.trim()))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(ResetTokenResponse { valid })))
}

/// Set a new password with a link. Every session of the account ends, and the user signs in again
/// so two-step verification still applies.
#[utoipa::path(
    post,
    path = "/api/v1/auth/password/reset",
    tag = "Auth",
    request_body = ResetPasswordRequest,
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    Json(req): Json<ResetPasswordRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let ip =
        crate::middleware::client_ip(&state.config, &headers, peer.map(|Extension(info)| info.0));
    let policy = crate::security::load(&state.pool).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query(
        "SELECT r.id, r.user_id, r.created_by_user_id, u.email::text AS email, u.phone, u.nik
         FROM core_password_resets r JOIN core_users u ON u.id = r.user_id
         WHERE r.token_hash = $1 AND r.used_at IS NULL AND r.expires_at > NOW() AND u.is_active
         FOR UPDATE",
    )
    .bind(hash_token(req.token.trim()))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid_link)?;
    let user_id: Uuid = row.get("user_id");
    let email: Option<String> = row.get("email");
    let phone: Option<String> = row.get("phone");
    let nik: Option<String> = row.get("nik");
    crate::security::validate_password(
        &policy,
        &req.password,
        &crate::security::identities(email.as_deref(), nik.as_deref()),
    )?;
    sqlx::query(
        "UPDATE core_users SET password_hash = $1, sso_provider = NULL, updated_at = NOW()
         WHERE id = $2",
    )
    .bind(hash_password(&req.password)?)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE core_password_resets SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    let revoked = end_sessions(&mut tx, user_id).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_users",
            entity_id: user_id,
            action: "PASSWORD_RESET",
            before_state: None,
            after_state: Some(serde_json::json!({
                "sessions_revoked": revoked,
                "link_from_admin": row.get::<Option<Uuid>, _>("created_by_user_id"),
            })),
            ip_address: ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    let scope = fetch_user_contexts(&state, user_id)
        .await?
        .first()
        .and_then(default_scope_from_ctx);
    devices::tell(&state, user_id, scope, "security.password_changed", None).await;
    // Too many wrong guesses is often why the password was reset; the new one must work at once.
    for identifier in [email, phone].into_iter().flatten() {
        clear_login_failures(&state, &identifier.to_lowercase()).await;
    }
    Ok(Json(ApiResponse::new(serde_json::json!({
        "changed": true,
        "sessions_revoked": revoked,
    }))))
}

/// An admin makes a one-time link for someone who cannot open their email. The admin never learns
/// the password.
#[utoipa::path(
    post,
    path = "/api/v1/auth/users/{user_id}/password-reset",
    tag = "Auth",
    params(("user_id" = Uuid, Path)),
    responses((status = 200, body = ApiResponse<AdminResetResponse>))
)]
pub async fn admin_reset(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(user_id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<AdminResetResponse>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    ensure_admin_may_reset(&mut tx, &auth, user_id).await?;
    let token = new_token();
    let expires_at = Utc::now() + Duration::hours(ADMIN_LINK_HOURS);
    // One live link per account: whatever was sent before stops working.
    sqlx::query(
        "UPDATE core_password_resets SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_password_resets
             (id, user_id, token_hash, client_ip, created_by_user_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(hash_token(&token))
    .bind(auth.client_ip.as_deref())
    .bind(auth.user_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_users",
            entity_id: user_id,
            action: "PASSWORD_RESET_LINK_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "expires_at": expires_at })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(AdminResetResponse {
        reset_token: token,
        expires_at,
    })))
}

/// An admin may take over the sign-in of people in the active workspace only, and never of
/// someone who holds more power elsewhere: that would lend the admin a role they do not have.
pub async fn ensure_admin_may_reset(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    user_id: Uuid,
) -> Result<(), AppError> {
    let (_, foundation_id, institution_id) = active_scope(auth)?;
    let target: Option<(bool, bool)> = sqlx::query_as(
        "SELECT u.is_active, u.is_superadmin FROM core_users u
         WHERE u.id = $1 AND EXISTS (
             SELECT 1 FROM core_context_memberships m
             WHERE m.user_id = u.id AND m.is_active
               AND (m.institution_id = $3 OR ($3::uuid IS NULL AND m.foundation_id = $2)))",
    )
    .bind(user_id)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((is_active, is_superadmin)) = target else {
        return Err(AppError::not_found(
            "MEMBERSHIP_NOT_FOUND",
            "Anggota tidak ada pada ruang kerja ini.",
        ));
    };
    if user_id == auth.user_id {
        return Err(AppError::bad_request(
            "PASSWORD_RESET_SELF",
            "Untuk akun Anda sendiri, pakai Ganti kata sandi di halaman Profil.",
        ));
    }
    if !is_active {
        return Err(AppError::conflict(
            "ACCOUNT_NOT_ACTIVATED",
            None,
            "Akun ini belum diaktifkan. Kirim ulang undangannya.",
        ));
    }
    let admin_elsewhere: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM core_context_memberships m
             LEFT JOIN core_institutions i ON i.id = m.institution_id
             WHERE m.user_id = $1 AND m.is_active AND m.role_code LIKE '%ADMIN'
               AND CASE WHEN $3::uuid IS NOT NULL
                        THEN m.institution_id IS DISTINCT FROM $3
                        ELSE COALESCE(m.foundation_id, i.foundation_id) IS DISTINCT FROM $2 END)",
    )
    .bind(user_id)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_one(&mut *conn)
    .await?;
    if (is_superadmin || admin_elsewhere) && !auth.is_superadmin {
        return Err(AppError::forbidden(
            "PASSWORD_RESET_HIGHER_ROLE",
            None,
            "Akun ini juga admin di luar ruang kerja ini. Minta admin yayasan atau admin server mengatur ulang kata sandinya.",
        ));
    }
    Ok(())
}

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordVerifier},
};
use axum::{
    Extension, Json, Router,
    extract::{ConnectInfo, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{Duration, Utc};
use edutren_shared::{ApiResponse, AppError, FieldError, ModuleCode, all_manifests};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_system_tx,
    middleware::{
        ADMIN_ROLES, AccessToken, AuthContext, ClientPlatform, ContextScopeType, JwtClaims,
        load_brand_slug, require_roles,
    },
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{AuditEntry, AuditRecorder};

pub use edutren_auth::password::{hash_password, verify_password};

mod devices;
pub mod impersonate;
pub mod password_reset;
pub mod person_link;

#[derive(Debug, Serialize, ToSchema)]
pub struct SetupStatusResponse {
    /// True when the installation has no active admin yet (fresh install).
    pub needs_setup: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetupRequest {
    pub full_name: String,
    /// 16-digit NIK; the key that links a person across modules.
    pub nik: String,
    pub email: String,
    pub password: String,
}

/// Change the password of one's own account (F1.07).
#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ActivateRequest {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

/// Seconds during which a just-rotated refresh token may be presented again
/// (parallel requests from several tabs) without being treated as reuse.
const REFRESH_REUSE_GRACE_SECS: i64 = 30;

async fn revoke_all_after_reuse(
    state: &AppState,
    user_id: Uuid,
    token_id: Uuid,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let revoked = sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_refresh_tokens",
            entity_id: token_id,
            action: "REFRESH_TOKEN_REUSE",
            before_state: None,
            after_state: Some(serde_json::json!({ "revoked_sessions": revoked })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    tracing::warn!(%user_id, revoked, "refresh token reuse detected; sessions revoked");
    Ok(())
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: String,
    /// Workspace the session was in. Without it, or when the membership is gone, the first
    /// workspace of the account is opened.
    #[serde(default)]
    pub membership_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SwitchContextRequest {
    pub membership_id: Uuid,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ContextMembershipDto {
    pub id: Uuid,
    pub scope_type: String,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub workspace_name: String,
    pub institution_category: Option<String>,
    pub governance_mode: Option<String>,
    pub role_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthTokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_secs: i64,
    pub active_context: Option<ContextMembershipDto>,
    pub available_contexts: Vec<ContextMembershipDto>,
    /// Set when login still needs an MFA step; exchange it through
    /// `/auth/mfa/verify`. `access_token` is empty while the challenge is pending.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_challenge: Option<String>,
    /// The user is required to use MFA by the role policy but has not enrolled yet.
    #[serde(skip_serializing_if = "crate::mfa::is_false")]
    pub mfa_enrollment_required: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub user_id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub active_context: Option<ContextMembershipDto>,
    pub available_contexts: Vec<ContextMembershipDto>,
    pub enabled_modules: Vec<ModuleCode>,
    /// All active module IDs including platform modules (`files`, `notifications`,
    /// `payments_gateway`, `webhooks`) and external `.pmod` packages.
    pub enabled_module_ids: Vec<String>,
    pub is_superadmin: bool,
    pub terminology: serde_json::Value,
    /// Effective role permissions in the active workspace; used by the UI to hide actions
    /// the server would certainly reject (`ROLE_GRANTS` is the same source of truth).
    pub permissions: Vec<String>,
    /// Per-screen feature access overrides for the active role (`module/table`). Empty means
    /// fall back to the role's default permissions.
    pub feature_grants: Vec<crate::rbac::FeatureGrantDto>,
    /// Minutes without activity after which the web signs an administrator out; `None` = no limit.
    pub idle_limit_minutes: Option<i64>,
    /// Set while an administrator works in this account.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impersonation: Option<impersonate::VisitDto>,
}

/// Roles that can be granted in the active workspace: core roles matching the workspace
/// type. Module roles (Teacher, Staff, Finance, …) are assigned from their module's
/// screen, not from the users page.
pub fn roles_router() -> Router<AppState> {
    Router::new().route("/", get(list_roles))
}

#[utoipa::path(
    get,
    path = "/api/v1/roles",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<edutren_shared::roles::RoleSpec>>))
)]
pub async fn list_roles(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<edutren_shared::roles::RoleSpec>>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut roles = edutren_shared::roles::core_roles_for_scope(scope_type.as_str());
    // Inside an institution the role means supervision (`foundation_policy`), so it only makes
    // sense when a Foundation owns the institution.
    if roles
        .iter()
        .any(|role| role.code == crate::foundation_policy::FOUNDATION_ADMIN)
        && scope_type == crate::registry::ScopeType::Institution
    {
        let managed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM core_institutions WHERE id = $1 AND foundation_id IS NOT NULL)",
        )
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
        if !managed {
            roles.retain(|role| role.code != crate::foundation_policy::FOUNDATION_ADMIN);
        }
    }
    Ok(Json(ApiResponse::new(roles)))
}

/// Validates the role of an invitation/role change.
///
/// A built-in role needs its module to be active; a custom role is accepted when it is registered
/// as active in this workspace (`/roles` → Custom roles).
pub async fn ensure_role_available(
    state: &AppState,
    auth: &AuthContext,
    role_code: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let active = state
        .modules
        .get_enabled_modules(scope_type, scope_id)
        .await?;
    if edutren_shared::roles::role_is_available(role_code, &active) {
        return Ok(());
    }
    let mut tx =
        crate::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let is_custom: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM core_custom_roles
             WHERE scope_type = $1 AND scope_id = $2 AND code = $3 AND is_active = TRUE
         )",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(role_code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if is_custom {
        return Ok(());
    }
    Err(AppError::bad_request(
        "ROLE_UNAVAILABLE",
        format!(
            "Peran {role_code} tidak tersedia; aktifkan modulnya atau buat peran kustom di halaman Peran & izin."
        ),
    ))
}

/// Role codes are normalized to uppercase and limited to letters, digits, and underscores.
fn normalize_role_code(raw: &str) -> Result<String, AppError> {
    let code = raw.trim().to_ascii_uppercase();
    let valid = !code.is_empty()
        && code.len() <= 50
        && code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if valid {
        Ok(code)
    } else {
        Err(AppError::bad_request(
            "ROLE_INVALID",
            "Kode peran tidak valid.",
        ))
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/refresh", post(refresh_token))
        .route("/switch-context", post(switch_context))
        .route("/activate", post(activate))
        .route("/password", post(change_password))
        .route("/ppdb-register", post(ppdb_register))
        .route("/users", get(list_users).post(invite_user))
        .route("/users/{user_id}/memberships", post(add_membership_role))
        .route("/users/{user_id}/activation", post(reissue_activation))
        .route(
            "/users/{user_id}/person",
            axum::routing::put(person_link::link_person),
        )
        .route(
            "/memberships/{membership_id}",
            axum::routing::patch(update_membership_role).delete(remove_membership),
        )
        .route("/me", get(me))
        .merge(impersonate::router())
        .merge(password_reset::router())
        .merge(crate::mfa::router())
}

pub fn setup_router() -> Router<AppState> {
    Router::new().route("/", get(setup_status).post(setup))
}

/// NIK must be 16 digits and is the person key across modules.
fn validate_nik(nik: &str) -> Result<(), AppError> {
    let nik = nik.trim();
    if nik.len() == 16 && nik.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(AppError::validation(
        "INVALID_NIK",
        None,
        "NIK harus 16 digit angka.",
        vec![FieldError {
            field: "nik".to_string(),
            issue: "Gunakan 16 digit angka sesuai NIK KTP.".to_string(),
        }],
    ))
}

/// The installation is not set up as long as there is no active admin anywhere.
const ADMIN_EXISTS_SQL: &str = r#"
    SELECT EXISTS (
        SELECT 1
        FROM core_users u
        WHERE u.is_active
          AND (
              u.is_superadmin
              OR EXISTS (
                  SELECT 1 FROM core_context_memberships m
                  WHERE m.user_id = u.id AND m.is_active AND m.role_code LIKE '%ADMIN%'
              )
          )
    )
"#;

#[utoipa::path(
    get,
    path = "/api/v1/setup",
    tag = "Auth",
    responses((status = 200, body = ApiResponse<SetupStatusResponse>))
)]
pub async fn setup_status(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<SetupStatusResponse>>, AppError> {
    // Public endpoint without context: admin memberships are only visible through a system transaction.
    let mut sys_tx = begin_system_tx(&state.pool).await?;
    let admin_exists: bool = sqlx::query_scalar(ADMIN_EXISTS_SQL)
        .fetch_one(&mut *sys_tx)
        .await?;
    sys_tx.commit().await?;
    Ok(Json(ApiResponse::new(SetupStatusResponse {
        needs_setup: !admin_exists,
    })))
}

/// Creates the first global admin. Only once, while the installation has no admin.
#[utoipa::path(
    post,
    path = "/api/v1/setup",
    tag = "Auth",
    request_body = SetupRequest,
    responses((status = 201, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn setup(
    State(state): State<AppState>,
    Json(req): Json<SetupRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<AuthTokenResponse>>), AppError> {
    let email = req.email.trim().to_lowercase();
    if email.is_empty() || !email.contains('@') {
        return Err(AppError::bad_request(
            "EMAIL_INVALID",
            "Email admin tidak valid.",
        ));
    }
    if req.full_name.trim().len() < 2 {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama lengkap minimal 2 karakter.",
        ));
    }
    validate_nik(&req.nik)?;
    let policy = crate::security::load(&state.pool).await?;
    crate::security::validate_password(
        &policy,
        &req.password,
        &crate::security::identities(Some(req.email.trim()), Some(req.nik.trim())),
    )?;

    let password_hash = hash_password(&req.password)?;
    let user_id = Uuid::now_v7();
    let mut tx = begin_system_tx(&state.pool).await?;

    // Two concurrent setup requests must not produce two global admins.
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(901_240_001_i64)
        .execute(&mut *tx)
        .await?;
    let admin_exists: bool = sqlx::query_scalar(ADMIN_EXISTS_SQL)
        .fetch_one(&mut *tx)
        .await?;
    if admin_exists {
        return Err(AppError::conflict(
            "INSTANCE_ALREADY_SETUP",
            None,
            "Instalasi sudah dikonfigurasi. Silakan masuk.",
        ));
    }

    sqlx::query(
        r#"
        INSERT INTO core_users (id, email, nik, full_name, password_hash, is_superadmin)
        VALUES ($1, $2, $3, $4, $5, TRUE)
        "#,
    )
    .bind(user_id)
    .bind(&email)
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return AppError::conflict(
                "ACCOUNT_ALREADY_EXISTS",
                None,
                "Email atau NIK sudah terdaftar.",
            );
        }
        AppError::Database(err)
    })?;

    // Write endpoints must be audited (GUIDELINE §5); this is the only record of who
    // set up the instance and when. There is no foundation yet at this stage.
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(user_id),
            foundation_id: None,
            institution_id: None,
            entity_table: "core_users",
            entity_id: user_id,
            action: "SETUP",
            before_state: None,
            after_state: Some(serde_json::json!({ "email": email, "is_superadmin": true })),
            ip_address: None,
        },
    )
    .await?;

    let (refresh_raw, refresh_hash) = generate_refresh_token();
    let refresh_expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days);
    sqlx::query(
        r#"
        INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(&refresh_hash)
    .bind(refresh_expires)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let access_token = sign_access_token(&state, user_id, None, true, 0).await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(AuthTokenResponse {
            access_token,
            refresh_token: refresh_raw,
            expires_in_secs: state.config.jwt_access_ttl_secs,
            active_context: None,
            available_contexts: Vec::new(),
            mfa_challenge: None,
            mfa_enrollment_required: false,
        })),
    ))
}

/// Activation of an admin-created account: set the password through a one-time token.
#[utoipa::path(
    post,
    path = "/api/v1/auth/activate",
    tag = "Auth",
    request_body = ActivateRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn activate(
    State(state): State<AppState>,
    Json(req): Json<ActivateRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    let policy = crate::security::load(&state.pool).await?;
    crate::security::validate_password(&policy, &req.password, &[])?;
    let token_hash = hash_token(req.token.trim());
    let password_hash = hash_password(&req.password)?;

    let invalid = || {
        AppError::bad_request(
            "ACTIVATION_INVALID",
            "Tautan aktivasi tidak berlaku atau sudah kedaluwarsa. Minta admin mengirim ulang.",
        )
    };

    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query(
        r#"
        SELECT t.id AS token_id, t.user_id, t.expires_at, t.used_at, u.is_superadmin,
               u.email, u.nik, u.token_version
        FROM core_activation_tokens t
        JOIN core_users u ON u.id = t.user_id
        WHERE t.token_hash = $1
        FOR UPDATE OF t
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid)?;

    let used_at: Option<chrono::DateTime<Utc>> = row.get("used_at");
    let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
    if used_at.is_some() || expires_at < Utc::now() {
        return Err(invalid());
    }

    let user_id: Uuid = row.get("user_id");
    let is_superadmin: bool = row.get("is_superadmin");
    // The token version may already have been bumped if the role changed before activation (F1.08).
    let token_version: i64 = row.get("token_version");
    let email: Option<String> = row.get("email");
    let nik: Option<String> = row.get("nik");
    crate::security::validate_password(
        &policy,
        &req.password,
        &crate::security::identities(email.as_deref(), nik.as_deref()),
    )?;

    sqlx::query(
        r#"
        UPDATE core_users
        SET password_hash = $1, is_active = TRUE, updated_at = NOW()
        WHERE id = $2
        "#,
    )
    .bind(&password_hash)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    // One active link per account: any other remaining invitations expire immediately.
    sqlx::query(
        "UPDATE core_activation_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    let (refresh_raw, refresh_hash) = generate_refresh_token();
    let refresh_expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days);
    sqlx::query(
        r#"
        INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(&refresh_hash)
    .bind(refresh_expires)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let contexts = fetch_user_contexts(&state, user_id).await?;
    let active = contexts.first().cloned();
    let access_token = sign_access_token(
        &state,
        user_id,
        active.as_ref(),
        is_superadmin,
        token_version,
    )
    .await?;

    Ok(Json(ApiResponse::new(AuthTokenResponse {
        access_token,
        refresh_token: refresh_raw,
        expires_in_secs: state.config.jwt_access_ttl_secs,
        active_context: active,
        available_contexts: contexts,
        mfa_challenge: None,
        mfa_enrollment_required: false,
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InviteUserRequest {
    pub full_name: String,
    /// 16-digit NIK; the key that links a person across modules.
    pub nik: String,
    pub email: String,
    /// INSTITUTION_ADMIN, FOUNDATION_ADMIN, STAFF, TEACHER, FINANCE, PPDB_APPLICANT, ...
    pub role_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InviteUserResponse {
    pub user_id: Uuid,
    pub membership_id: Uuid,
    pub activation_token: String,
    pub expires_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ManagedUserDto {
    pub user_id: Uuid,
    pub membership_id: Uuid,
    pub full_name: String,
    pub nik: Option<String>,
    pub email: Option<String>,
    pub role_code: String,
    pub is_active: bool,
    pub has_pending_activation: bool,
    /// True for a parent or student account; its role is managed from the student's own page.
    pub is_portal: bool,
    /// Provider the account signs in with when it has no password here.
    pub sso_provider: Option<String>,
    /// The person whose records the account sees as its own; `null` until linked.
    pub person_id: Option<Uuid>,
    pub person_name: Option<String>,
}

/// Name of the person an account `u` is linked to.
const LINKED_PERSON: &str =
    "u.person_id, (SELECT p.full_name FROM core_persons p WHERE p.id = u.person_id) AS person_name";

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[serde(default)]
pub struct ListUsersQuery {
    /// Also list parent and student accounts of the institution.
    pub portal: bool,
    /// Only the accounts of this person and, for a student, of their guardians.
    pub person_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRoleRequest {
    pub role_code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PpdbRegisterRequest {
    pub full_name: String,
    /// 16-digit NIK; the key that links a person across modules.
    pub nik: String,
    pub email: String,
    pub password: String,
    pub institution_id: Uuid,
}

/// Scope of the caller's active workspace; user management happens inside it.
fn active_scope(auth: &AuthContext) -> Result<(String, Option<Uuid>, Option<Uuid>), AppError> {
    match (auth.ctx_type, auth.ctx_id) {
        (Some(ContextScopeType::Foundation), Some(_)) => {
            Ok(("FOUNDATION".to_string(), auth.foundation_id, None))
        }
        (Some(ContextScopeType::Institution), Some(_)) => {
            Ok(("INSTITUTION".to_string(), None, auth.institution_id))
        }
        _ => Err(AppError::bad_request(
            "CONTEXT_REQUIRED",
            "Pilih ruang kerja yayasan/lembaga terlebih dahulu.",
        )),
    }
}

async fn issue_activation_token(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    created_by: Uuid,
) -> Result<(String, chrono::DateTime<Utc>), AppError> {
    let raw = format!(
        "act_{}_{}",
        Uuid::now_v7().simple(),
        Uuid::new_v4().simple()
    );
    let expires_at = Utc::now() + Duration::days(7);
    // One active link per account: old invitations expire immediately.
    sqlx::query(
        "UPDATE core_activation_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO core_activation_tokens (id, user_id, token_hash, expires_at, created_by_user_id)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(hash_token(&raw))
    .bind(expires_at)
    .bind(created_by)
    .execute(&mut **tx)
    .await?;
    Ok((raw, expires_at))
}

/// An admin creates a staff account; the account owner activates it through a token link.
#[utoipa::path(
    post,
    path = "/api/v1/auth/users",
    tag = "Auth",
    request_body = InviteUserRequest,
    responses((status = 201, body = ApiResponse<InviteUserResponse>))
)]
pub async fn invite_user(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<InviteUserRequest>,
) -> Result<
    (
        axum::http::StatusCode,
        Json<ApiResponse<InviteUserResponse>>,
    ),
    AppError,
> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;

    let email = req.email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(AppError::bad_request(
            "EMAIL_INVALID",
            "Email pengguna tidak valid.",
        ));
    }
    if req.full_name.trim().len() < 2 {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama lengkap minimal 2 karakter.",
        ));
    }
    validate_nik(&req.nik)?;
    let role_code = req.role_code.trim().to_ascii_uppercase();
    let role_ok = !role_code.is_empty()
        && role_code.len() <= 50
        && role_code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if !role_ok {
        return Err(AppError::bad_request(
            "ROLE_INVALID",
            "Kode peran tidak valid (huruf kapital, angka, garis bawah).",
        ));
    }
    ensure_role_available(&state, &auth, &role_code).await?;

    let user_id = Uuid::now_v7();
    let membership_id = Uuid::now_v7();
    // Random hash nobody knows: the account can only be used after activation.
    let placeholder = hash_password(&Uuid::new_v4().to_string())?;

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        r#"
        INSERT INTO core_users (id, email, nik, full_name, password_hash, is_active)
        VALUES ($1, $2, $3, $4, $5, FALSE)
        "#,
    )
    .bind(user_id)
    .bind(&email)
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(&placeholder)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return AppError::conflict(
                "ACCOUNT_ALREADY_EXISTS",
                None,
                "Email atau NIK sudah terdaftar.",
            );
        }
        AppError::Database(err)
    })?;

    sqlx::query(
        r#"
        INSERT INTO core_context_memberships
            (id, user_id, scope_type, foundation_id, institution_id, role_code)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(membership_id)
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(&role_code)
    .execute(&mut *tx)
    .await?;

    let (activation_token, expires_at) =
        issue_activation_token(&mut tx, user_id, auth.user_id).await?;
    tx.commit().await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(InviteUserResponse {
            user_id,
            membership_id,
            activation_token,
            expires_at,
        })),
    ))
}

/// Accounts in the active workspace, including activation status.
#[utoipa::path(
    get,
    path = "/api/v1/auth/users",
    tag = "Auth",
    params(ListUsersQuery),
    responses((status = 200, body = ApiResponse<Vec<ManagedUserDto>>))
)]
pub async fn list_users(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(query): axum::extract::Query<ListUsersQuery>,
) -> Result<Json<ApiResponse<Vec<ManagedUserDto>>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;

    let rows = sqlx::query(&format!(
        r#"
        SELECT
            u.id AS user_id, m.id AS membership_id, u.full_name, u.nik, u.email,
            m.role_code, u.is_active, u.sso_provider, {LINKED_PERSON},
            m.scope_type IN ('GUARDIAN', 'STUDENT') AS is_portal,
            EXISTS (
                SELECT 1 FROM core_activation_tokens t
                WHERE t.user_id = u.id AND t.used_at IS NULL AND t.expires_at > NOW()
            ) AS has_pending_activation
        FROM core_context_memberships m
        JOIN core_users u ON u.id = m.user_id
        WHERE m.is_active = TRUE
          AND (m.scope_type = $1
               OR ($4 AND $3::uuid IS NOT NULL AND m.scope_type IN ('GUARDIAN', 'STUDENT')))
          AND ($2::uuid IS NULL OR m.foundation_id = $2)
          AND ($3::uuid IS NULL OR m.institution_id = $3)
          AND ($5::uuid IS NULL OR u.person_id = $5
               OR (m.scope_type = 'GUARDIAN' AND u.person_id IN (
                   SELECT guardian_person_id FROM core_guardianships WHERE student_person_id = $5)))
        ORDER BY u.full_name ASC, m.created_at ASC, m.id ASC
        "#
    ))
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(query.portal)
    .bind(query.person_id)
    .fetch_all(&state.pool)
    .await?;

    let users = rows
        .into_iter()
        .map(|r| ManagedUserDto {
            user_id: r.get("user_id"),
            membership_id: r.get("membership_id"),
            full_name: r.get("full_name"),
            nik: r.get("nik"),
            email: r.get("email"),
            role_code: r.get("role_code"),
            is_active: r.get("is_active"),
            has_pending_activation: r.get("has_pending_activation"),
            is_portal: r.get("is_portal"),
            sso_provider: r.get("sso_provider"),
            person_id: r.get("person_id"),
            person_name: r.get("person_name"),
        })
        .collect();

    Ok(Json(ApiResponse::new(users)))
}

/// Change your own password. The old password must be correct; the new password follows the
/// `core_security_settings` policy. All sessions (refresh tokens and access tokens) are revoked,
/// so other devices must sign in again (F1.07).
#[utoipa::path(
    post,
    path = "/api/v1/auth/password",
    tag = "Auth",
    request_body = ChangePasswordRequest,
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn change_password(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query(
        "SELECT password_hash, email, nik FROM core_users WHERE id = $1 AND is_active FOR UPDATE",
    )
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::unauthorized("USER_NOT_FOUND", "Pengguna tidak ditemukan."))?;
    let stored: String = row.get("password_hash");
    if !verify_password(&req.current_password, &stored) {
        return Err(AppError::bad_request(
            "CURRENT_PASSWORD_INVALID",
            "Kata sandi saat ini salah.",
        ));
    }
    if req.new_password == req.current_password {
        return Err(AppError::bad_request(
            "PASSWORD_UNCHANGED",
            "Kata sandi baru harus berbeda dari kata sandi saat ini.",
        ));
    }
    let email: Option<String> = row.get("email");
    let nik: Option<String> = row.get("nik");
    let policy = crate::security::load(&state.pool).await?;
    crate::security::validate_password(
        &policy,
        &req.new_password,
        &crate::security::identities(email.as_deref(), nik.as_deref()),
    )?;
    let password_hash = hash_password(&req.new_password)?;
    sqlx::query(
        "UPDATE core_users SET password_hash = $1, sso_provider = NULL, updated_at = NOW()
         WHERE id = $2",
    )
    .bind(&password_hash)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    let revoked = end_sessions(&mut tx, auth.user_id).await?;
    let changed_scope = auth.active_module_scope().ok();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_users",
            entity_id: auth.user_id,
            action: "PASSWORD_CHANGED",
            before_state: None,
            after_state: Some(serde_json::json!({ "sessions_revoked": revoked })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    devices::tell(
        &state,
        auth.user_id,
        changed_scope,
        "security.password_changed",
        &[],
    )
    .await;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "changed": true,
        "sessions_revoked": revoked,
    }))))
}

/// Ends every session of an account, including those of apps signed in through this server's SSO.
/// Returns how many sign-ins were revoked.
async fn end_sessions(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
) -> Result<u64, AppError> {
    let revoked = sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    sqlx::query(
        "UPDATE core_sso_sessions SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    revoke_access_tokens(tx, user_id).await?;
    Ok(revoked)
}

/// Role and context are carried by the access token (15 minutes). When a member's role changes or is
/// revoked, that user's token version is bumped so old tokens are rejected immediately
/// (`TOKEN_REVOKED`); the client refreshes once and receives the latest role from the DB (F1.08).
async fn revoke_access_tokens(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query("UPDATE core_users SET token_version = token_version + 1 WHERE id = $1")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Promotes/changes a member's role in the active workspace.
#[utoipa::path(
    patch,
    path = "/api/v1/auth/memberships/{membership_id}",
    tag = "Auth",
    request_body = UpdateRoleRequest,
    responses((status = 200, body = ApiResponse<ManagedUserDto>))
)]
pub async fn update_membership_role(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(membership_id): axum::extract::Path<Uuid>,
    Json(req): Json<UpdateRoleRequest>,
) -> Result<Json<ApiResponse<ManagedUserDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;
    let role_code = normalize_role_code(&req.role_code)?;
    ensure_role_available(&state, &auth, &role_code).await?;

    let mut tx = begin_system_tx(&state.pool).await?;
    let current = sqlx::query(
        r#"
        SELECT user_id, role_code
        FROM core_context_memberships
        WHERE id = $1 AND scope_type = $2 AND is_active = TRUE
          AND ($3::uuid IS NULL OR foundation_id = $3)
          AND ($4::uuid IS NULL OR institution_id = $4)
        FOR UPDATE
        "#,
    )
    .bind(membership_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MEMBERSHIP_NOT_FOUND",
            "Anggota tidak ada pada ruang kerja ini.",
        )
    })?;
    let before_role: String = current.get("role_code");

    // Changing the role to one the user already holds in the same workspace
    // would duplicate the assignment; point the admin to "Add role".
    let user_id: Uuid = current.get("user_id");
    let would_duplicate: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM core_context_memberships other
            WHERE other.user_id = $1 AND other.scope_type = $2 AND other.is_active = TRUE
              AND ($3::uuid IS NULL OR other.foundation_id = $3)
              AND ($4::uuid IS NULL OR other.institution_id = $4)
              AND other.role_code = $5
              AND other.id <> $6
        )
        "#,
    )
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(&role_code)
    .bind(membership_id)
    .fetch_one(&mut *tx)
    .await?;
    if would_duplicate {
        return Err(AppError::conflict(
            "ROLE_ALREADY_ASSIGNED",
            None,
            "Pengguna sudah memiliki peran ini pada ruang kerja aktif.",
        ));
    }

    sqlx::query(
        "UPDATE core_context_memberships SET role_code = $1, updated_at = NOW() WHERE id = $2",
    )
    .bind(&role_code)
    .bind(membership_id)
    .execute(&mut *tx)
    .await?;
    revoke_access_tokens(&mut tx, user_id).await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id,
            institution_id,
            entity_table: "core_context_memberships",
            entity_id: membership_id,
            action: "MEMBERSHIP_ROLE_CHANGED",
            before_state: Some(serde_json::json!({
                "user_id": user_id,
                "role_code": before_role,
            })),
            after_state: Some(serde_json::json!({
                "user_id": user_id,
                "role_code": &role_code,
            })),
            ip_address: None,
        },
    )
    .await?;

    let user = sqlx::query(&format!(
        "SELECT u.full_name, u.nik, u.email, u.is_active, u.sso_provider, {LINKED_PERSON}
         FROM core_users u WHERE u.id = $1"
    ))
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(ManagedUserDto {
        user_id,
        membership_id,
        full_name: user.get("full_name"),
        nik: user.get("nik"),
        email: user.get("email"),
        role_code,
        is_active: user.get("is_active"),
        has_pending_activation: false,
        is_portal: false,
        sso_provider: user.get("sso_provider"),
        person_id: user.get("person_id"),
        person_name: user.get("person_name"),
    })))
}

/// Add a role to a member who already exists in the active workspace.
///
/// Unlike `PATCH /memberships/{id}`, which replaces the role on one
/// assignment, this endpoint adds a new assignment so the old role stays
/// in effect. One account may hold several roles at once.
#[utoipa::path(
    post,
    path = "/api/v1/auth/users/{user_id}/memberships",
    tag = "Auth",
    request_body = UpdateRoleRequest,
    responses((status = 201, body = ApiResponse<ManagedUserDto>))
)]
pub async fn add_membership_role(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(user_id): axum::extract::Path<Uuid>,
    Json(req): Json<UpdateRoleRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<ManagedUserDto>>), AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;
    let role_code = normalize_role_code(&req.role_code)?;
    ensure_role_available(&state, &auth, &role_code).await?;

    let mut tx = begin_system_tx(&state.pool).await?;
    // Only members already assigned in this workspace may be given another role.
    // This stops an admin of one foundation from attaching roles to another tenant's users
    // with just a user id.
    let member = sqlx::query(&format!(
        r#"
        SELECT u.full_name, u.nik, u.email, u.is_active, u.sso_provider, {LINKED_PERSON}
        FROM core_users u
        WHERE u.id = $1
          AND EXISTS (
              SELECT 1 FROM core_context_memberships m
              WHERE m.user_id = u.id AND m.is_active = TRUE AND m.scope_type = $2
                AND ($3::uuid IS NULL OR m.foundation_id = $3)
                AND ($4::uuid IS NULL OR m.institution_id = $4)
          )
        "#
    ))
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "USER_NOT_IN_WORKSPACE",
            "Pengguna tidak memiliki penugasan pada ruang kerja ini; undang lewat e-mail.",
        )
    })?;

    let existing = sqlx::query(
        r#"
        SELECT id, is_active FROM core_context_memberships
        WHERE user_id = $1 AND scope_type = $2
          AND ($3::uuid IS NULL OR foundation_id = $3)
          AND ($4::uuid IS NULL OR institution_id = $4)
          AND role_code = $5
        ORDER BY is_active DESC, created_at ASC
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(&role_code)
    .fetch_optional(&mut *tx)
    .await?;

    let membership_id = match existing {
        Some(row) if row.get::<bool, _>("is_active") => {
            return Err(AppError::conflict(
                "ROLE_ALREADY_ASSIGNED",
                None,
                "Pengguna sudah memiliki peran ini pada ruang kerja aktif.",
            ));
        }
        Some(row) => {
            // An old assignment that was ended is reactivated, not duplicated.
            let id: Uuid = row.get("id");
            sqlx::query(
                "UPDATE core_context_memberships
                 SET is_active = TRUE, ends_on = NULL, updated_at = NOW()
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
            id
        }
        None => {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, foundation_id, institution_id, role_code)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(user_id)
            .bind(&scope_type)
            .bind(foundation_id)
            .bind(institution_id)
            .bind(&role_code)
            .execute(&mut *tx)
            .await?;
            id
        }
    };

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id,
            institution_id,
            entity_table: "core_context_memberships",
            entity_id: membership_id,
            action: "MEMBERSHIP_CREATED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "user_id": user_id,
                "role_code": role_code,
            })),
            ip_address: None,
        },
    )
    .await?;

    let has_pending_activation: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM core_activation_tokens t
             WHERE t.user_id = $1 AND t.used_at IS NULL AND t.expires_at > NOW()
         )",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(ManagedUserDto {
            user_id,
            membership_id,
            full_name: member.get("full_name"),
            nik: member.get("nik"),
            email: member.get("email"),
            role_code,
            is_active: member.get("is_active"),
            has_pending_activation,
            is_portal: false,
            sso_provider: member.get("sso_provider"),
            person_id: member.get("person_id"),
            person_name: member.get("person_name"),
        })),
    ))
}

/// End one role assignment in the active workspace without deleting its history.
///
/// The row stays (`is_active = FALSE`, `ends_on` set), so the user's other roles
/// in this workspace are not touched.
#[utoipa::path(
    delete,
    path = "/api/v1/auth/memberships/{membership_id}",
    tag = "Auth",
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn remove_membership(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(membership_id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query(
        r#"
        SELECT user_id, role_code
        FROM core_context_memberships m
        WHERE m.id = $1 AND m.is_active = TRUE AND m.scope_type = $2
          AND ($3::uuid IS NULL OR m.foundation_id = $3)
          AND ($4::uuid IS NULL OR m.institution_id = $4)
        FOR UPDATE
        "#,
    )
    .bind(membership_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MEMBERSHIP_NOT_FOUND",
            "Penugasan tidak ada pada ruang kerja ini.",
        )
    })?;
    let member_user_id: Uuid = row.get("user_id");
    if member_user_id == auth.user_id {
        return Err(AppError::bad_request(
            "CANNOT_REMOVE_SELF",
            "Anda tidak dapat melepas peran Anda sendiri; minta admin lain mengubahnya.",
        ));
    }

    sqlx::query(
        "UPDATE core_context_memberships
         SET is_active = FALSE, ends_on = COALESCE(ends_on, CURRENT_DATE), updated_at = NOW()
         WHERE id = $1",
    )
    .bind(membership_id)
    .execute(&mut *tx)
    .await?;
    revoke_access_tokens(&mut tx, member_user_id).await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id,
            institution_id,
            entity_table: "core_context_memberships",
            entity_id: membership_id,
            action: "MEMBERSHIP_ENDED",
            before_state: Some(serde_json::json!({
                "user_id": member_user_id,
                "role_code": row.get::<String, _>("role_code"),
            })),
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "deleted": true,
        "membership_id": membership_id,
        "role_code": row.get::<String, _>("role_code"),
    }))))
}

/// Resend the activation link (the old link expires immediately).
#[utoipa::path(
    post,
    path = "/api/v1/auth/users/{user_id}/activation",
    tag = "Auth",
    responses((status = 200, body = ApiResponse<InviteUserResponse>))
)]
pub async fn reissue_activation(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(user_id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<InviteUserResponse>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;

    let membership = sqlx::query(
        r#"
        SELECT m.id, u.is_active
        FROM core_context_memberships m
        JOIN core_users u ON u.id = m.user_id
        WHERE m.user_id = $1 AND m.is_active = TRUE AND m.scope_type = $2
          AND ($3::uuid IS NULL OR m.foundation_id = $3)
          AND ($4::uuid IS NULL OR m.institution_id = $4)
        "#,
    )
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MEMBERSHIP_NOT_FOUND",
            "Anggota tidak ada pada ruang kerja ini.",
        )
    })?;

    let is_active: bool = membership.get("is_active");
    if is_active {
        return Err(AppError::conflict(
            "ACCOUNT_ALREADY_ACTIVE",
            None,
            "Akun ini sudah aktif. Pakai Atur ulang kata sandi di halaman pengguna.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let (activation_token, expires_at) =
        issue_activation_token(&mut tx, user_id, auth.user_id).await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(InviteUserResponse {
        user_id,
        membership_id: membership.get("id"),
        activation_token,
        expires_at,
    })))
}

/// Self-registration for the PPDB/PSB channel: the account is locked to the PPDB_APPLICANT role
/// until an admin promotes it. Only available when the Students module is active.
#[utoipa::path(
    post,
    path = "/api/v1/auth/ppdb-register",
    tag = "Auth",
    request_body = PpdbRegisterRequest,
    responses((status = 201, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn ppdb_register(
    State(state): State<AppState>,
    Json(req): Json<PpdbRegisterRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<AuthTokenResponse>>), AppError> {
    let email = req.email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(AppError::bad_request(
            "EMAIL_INVALID",
            "Email pendaftar tidak valid.",
        ));
    }
    if req.full_name.trim().len() < 2 {
        return Err(AppError::bad_request(
            "NAME_REQUIRED",
            "Nama lengkap minimal 2 karakter.",
        ));
    }
    validate_nik(&req.nik)?;
    let policy = crate::security::load(&state.pool).await?;
    crate::security::validate_password(
        &policy,
        &req.password,
        &crate::security::identities(Some(&email), Some(req.nik.trim())),
    )?;

    let institution = sqlx::query("SELECT name FROM core_institutions WHERE id = $1")
        .bind(req.institution_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("INSTITUTION_NOT_FOUND", "Lembaga tidak ditemukan."))?;

    let enabled = state
        .modules
        .get_enabled_modules(ScopeType::Institution, req.institution_id)
        .await?;
    if !enabled.contains(&ModuleCode::Students) {
        return Err(AppError::forbidden(
            "PPDB_NOT_OPEN",
            None,
            "Pendaftaran mandiri hanya dibuka saat modul PPDB (Students) aktif.",
        ));
    }

    let user_id = Uuid::now_v7();
    let membership_id = Uuid::now_v7();
    let password_hash = hash_password(&req.password)?;

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        r#"
        INSERT INTO core_users (id, email, nik, full_name, password_hash)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(user_id)
    .bind(&email)
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return AppError::conflict(
                "ACCOUNT_ALREADY_EXISTS",
                None,
                "Email atau NIK sudah terdaftar.",
            );
        }
        AppError::Database(err)
    })?;

    sqlx::query(
        r#"
        INSERT INTO core_context_memberships
            (id, user_id, scope_type, institution_id, role_code)
        VALUES ($1, $2, 'INSTITUTION', $3, 'PPDB_APPLICANT')
        "#,
    )
    .bind(membership_id)
    .bind(user_id)
    .bind(req.institution_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let (refresh_raw, refresh_hash) = generate_refresh_token();
    let refresh_expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days);
    sqlx::query(
        r#"
        INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(&refresh_hash)
    .bind(refresh_expires)
    .execute(&state.pool)
    .await?;

    let context = ContextMembershipDto {
        id: membership_id,
        scope_type: "INSTITUTION".to_string(),
        foundation_id: None,
        institution_id: Some(req.institution_id),
        workspace_name: institution.get("name"),
        institution_category: None,
        governance_mode: None,
        role_code: "PPDB_APPLICANT".to_string(),
    };
    let access_token = sign_access_token(&state, user_id, Some(&context), false, 0).await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(AuthTokenResponse {
            access_token,
            refresh_token: refresh_raw,
            expires_in_secs: state.config.jwt_access_ttl_secs,
            active_context: Some(context.clone()),
            available_contexts: vec![context],
            mfa_challenge: None,
            mfa_enrollment_required: false,
        })),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    let identifier = req.identifier.trim().to_lowercase();
    let ip =
        crate::middleware::client_ip(&state.config, &headers, peer.map(|Extension(info)| info.0));
    ensure_login_allowed(&state, &identifier, ip.as_deref()).await?;
    let row = sqlx::query(
        r#"
        SELECT id, password_hash, is_active, is_superadmin, token_version
        FROM core_users
        WHERE email = $1 OR phone = $1
        "#,
    )
    .bind(&identifier)
    .fetch_optional(&state.pool)
    .await?;
    let Some(row) = row else {
        record_login_failure(&state, &identifier, ip.as_deref()).await;
        return Err(AppError::unauthorized(
            "INVALID_CREDENTIALS",
            "Email/No HP atau kata sandi salah.",
        ));
    };

    let is_active: bool = row.get("is_active");
    if !is_active {
        return Err(AppError::forbidden(
            "ACCOUNT_DISABLED",
            None,
            "Akun Anda sedang dinonaktifkan.",
        ));
    }

    let password_hash: String = row.get("password_hash");
    let parsed_hash = PasswordHash::new(&password_hash)
        .map_err(|e| AppError::Internal(format!("Invalid stored password hash: {e}")))?;
    if Argon2::default()
        .verify_password(req.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        record_login_failure(&state, &identifier, ip.as_deref()).await;
        return Err(AppError::unauthorized(
            "INVALID_CREDENTIALS",
            "Email/No HP atau kata sandi salah.",
        ));
    }
    clear_login_failures(&state, &identifier).await;

    let user_id: Uuid = row.get("id");
    // The password is correct, but MFA still has to be completed.
    if let Some(challenge) = crate::mfa::challenge_if_required(&state, user_id).await? {
        let enrollment_required = crate::mfa::enrollment_pending(&state, user_id).await?;
        return Ok(Json(ApiResponse::new(AuthTokenResponse {
            access_token: String::new(),
            refresh_token: String::new(),
            expires_in_secs: 0,
            active_context: None,
            available_contexts: Vec::new(),
            mfa_challenge: Some(challenge),
            mfa_enrollment_required: enrollment_required,
        })));
    }
    let token = issue_session(&state, &headers, user_id).await?;
    Ok(Json(ApiResponse::new(token)))
}

/// Issue a platform session (access + refresh) for an already authenticated
/// user: branded mobile workspace selection (BR-MOD-04/05),
/// 30-day refresh token, and 15-minute access token. Used by password login
/// and the SSO code exchange.
pub async fn issue_session(
    state: &AppState,
    headers: &HeaderMap,
    user_id: Uuid,
) -> Result<AuthTokenResponse, AppError> {
    let row =
        sqlx::query("SELECT is_active, is_superadmin, token_version FROM core_users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::unauthorized("USER_NOT_FOUND", "Pengguna tidak ditemukan."))?;
    let is_active: bool = row.get("is_active");
    if !is_active {
        return Err(AppError::forbidden(
            "ACCOUNT_DISABLED",
            None,
            "Akun Anda sedang dinonaktifkan.",
        ));
    }
    let is_superadmin: bool = row.get("is_superadmin");
    let token_version: i64 = row.get("token_version");
    let contexts = fetch_user_contexts(state, user_id).await?;
    let mut active = contexts.first().cloned();

    // A white-label app opens the first workspace whose brand matches
    // (BR-MOD-05); the official unbranded app is not restricted.
    if ClientPlatform::from_headers(headers).is_mobile()
        && let Some(requested_brand) = headers
            .get("x-tenant-brand-id")
            .or_else(|| headers.get("x-brand-app-id"))
            .and_then(|value| value.to_str().ok())
    {
        let mut chosen = None;
        for ctx in &contexts {
            let Some((scope_type, scope_id)) = default_scope_from_ctx(ctx) else {
                continue;
            };
            let brand = load_brand_slug(state, scope_type, scope_id).await?;
            if brand.as_deref() == Some(requested_brand) {
                chosen = Some(ctx.clone());
                break;
            }
        }
        match chosen {
            Some(ctx) => active = Some(ctx),
            None => {
                return Err(AppError::forbidden(
                    "BRAND_TENANT_MISMATCH",
                    Some("BR-MOD-05"),
                    "Aplikasi bermerek ini terkunci untuk ruang kerja pemiliknya.",
                ));
            }
        }
    }

    let (refresh_raw, refresh_hash) = generate_refresh_token();
    let refresh_expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days);
    sqlx::query(
        r#"
        INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(&refresh_hash)
    .bind(refresh_expires)
    .execute(&state.pool)
    .await?;

    sqlx::query("UPDATE core_users SET last_login_at = NOW() WHERE id = $1")
        .bind(user_id)
        .execute(&state.pool)
        .await?;
    if let Some(device) = devices::remember(state, headers, user_id).await? {
        let scope = active.as_ref().and_then(default_scope_from_ctx);
        devices::tell(
            state,
            user_id,
            scope,
            "security.new_device",
            &[("device", &device)],
        )
        .await;
    }

    let access_token = sign_access_token(
        state,
        user_id,
        active.as_ref(),
        is_superadmin,
        token_version,
    )
    .await?;
    Ok(AuthTokenResponse {
        access_token,
        refresh_token: refresh_raw,
        expires_in_secs: state.config.jwt_access_ttl_secs,
        active_context: active,
        available_contexts: contexts,
        mfa_challenge: None,
        mfa_enrollment_required: false,
    })
}

/// Whether an administrator left the session alone for longer than the workspace allows
/// (`session_timeout_minutes`). The refresh token is renewed while the session is in use, at the
/// latest when the access token runs out, so its age tells how long nothing happened.
async fn idle_too_long(
    state: &AppState,
    token: &sqlx::postgres::PgRow,
    membership_id: Option<Uuid>,
) -> Result<bool, AppError> {
    // Time spent in someone else's account renews nothing here, yet the administrator was at work.
    let issued = token
        .get::<chrono::DateTime<Utc>, _>("created_at")
        .max(token.get::<Option<_>, _>("last_visit").unwrap_or_default());
    let quiet = Utc::now() - issued - Duration::seconds(state.config.jwt_access_ttl_secs);
    // No workspace allows less than the smallest limit, so most renewals stop here.
    if quiet < Duration::minutes(5) {
        return Ok(false);
    }
    let contexts = fetch_user_contexts(state, token.get("user_id")).await?;
    let Some(active) = contexts
        .iter()
        .find(|context| Some(context.id) == membership_id)
        .or_else(|| contexts.first())
    else {
        return Ok(false);
    };
    let Some((scope_type, scope_id)) = default_scope_from_ctx(active) else {
        return Ok(false);
    };
    let limit = edutren_core::settings::idle_limit_minutes(
        state,
        scope_type,
        scope_id,
        Some(&active.role_code),
    )
    .await?;
    Ok(limit.is_some_and(|minutes| quiet >= Duration::minutes(minutes)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "Auth",
    request_body = RefreshRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    let token_hash = hash_token(&req.refresh_token);
    let row = sqlx::query(
        r#"
        SELECT t.id, t.user_id, t.expires_at, t.revoked_at, t.created_at,
               u.is_superadmin, u.is_active, u.token_version,
               (SELECT MAX(LEAST(i.ended_at, i.expires_at, NOW())) FROM core_impersonations i
                WHERE i.admin_user_id = t.user_id) AS last_visit
        FROM core_refresh_tokens t
        JOIN core_users u ON u.id = t.user_id
        WHERE t.token_hash = $1
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("INVALID_REFRESH_TOKEN", "Refresh token tidak sah."))?;

    let revoked_at: Option<chrono::DateTime<Utc>> = row.get("revoked_at");
    let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
    let token_id: Uuid = row.get("id");
    let user_id: Uuid = row.get("user_id");
    let expired = || {
        AppError::unauthorized(
            "EXPIRED_REFRESH_TOKEN",
            "Sesi telah berakhir, silakan login ulang.",
        )
    };
    if expires_at < Utc::now() {
        return Err(expired());
    }
    if revoked_at.is_none() && idle_too_long(&state, &row, req.membership_id).await? {
        sqlx::query("UPDATE core_refresh_tokens SET revoked_at = NOW() WHERE id = $1")
            .bind(token_id)
            .execute(&state.pool)
            .await?;
        return Err(AppError::unauthorized(
            "SESSION_IDLE",
            "Sesi berakhir karena tidak ada kegiatan. Silakan masuk lagi.",
        ));
    }
    if let Some(revoked_at) = revoked_at {
        // A rotated token presented again outside the short grace window used by
        // parallel tabs is treated as stolen: every session of the user ends (F1.10).
        if Utc::now() - revoked_at > Duration::seconds(REFRESH_REUSE_GRACE_SECS) {
            revoke_all_after_reuse(&state, user_id, token_id).await?;
        }
        return Err(expired());
    }

    // Rotation is atomic: of two concurrent refreshes with one token, only one wins.
    let claimed = sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW() WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(token_id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if claimed == 0 {
        return Err(expired());
    }

    let is_superadmin: bool = row.get("is_superadmin");
    let token_version: i64 = row.get("token_version");
    if !row.get::<bool, _>("is_active") {
        return Err(AppError::forbidden(
            "ACCOUNT_DISABLED",
            None,
            "Akun Anda sedang dinonaktifkan.",
        ));
    }

    // Old token already revoked above (NFR-SEC-03 rotation).

    let (new_raw, new_hash) = generate_refresh_token();
    let new_expires = Utc::now() + Duration::days(state.config.jwt_refresh_ttl_days);
    sqlx::query(
        r#"
        INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(&new_hash)
    .bind(new_expires)
    .execute(&state.pool)
    .await?;

    let contexts = fetch_user_contexts(&state, user_id).await?;
    let active = contexts
        .iter()
        .find(|context| Some(context.id) == req.membership_id)
        .or_else(|| contexts.first())
        .cloned();
    let access_token = sign_access_token(
        &state,
        user_id,
        active.as_ref(),
        is_superadmin,
        token_version,
    )
    .await?;

    Ok(Json(ApiResponse::new(AuthTokenResponse {
        access_token,
        refresh_token: new_raw,
        expires_in_secs: state.config.jwt_access_ttl_secs,
        active_context: active,
        available_contexts: contexts,
        mfa_challenge: None,
        mfa_enrollment_required: false,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/switch-context",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = SwitchContextRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn switch_context(
    State(state): State<AppState>,
    auth: AuthContext,
    headers: HeaderMap,
    Json(req): Json<SwitchContextRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    let contexts = impersonate::visible_contexts(&state, &auth).await?;
    let target = contexts
        .iter()
        .find(|c| c.id == req.membership_id)
        .cloned()
        .ok_or_else(|| {
            AppError::forbidden(
                "CONTEXT_NOT_ACCESSIBLE",
                Some("BR-IDN-03"),
                "Anda tidak memiliki akses ke ruang kerja yang dipilih.",
            )
        })?;

    if auth.client_platform.is_mobile()
        && let Some(requested) = headers
            .get("x-tenant-brand-id")
            .or_else(|| headers.get("x-brand-app-id"))
            .and_then(|value| value.to_str().ok())
    {
        let scope = default_scope_from_ctx(&target).ok_or_else(|| {
            AppError::forbidden(
                "CONTEXT_NOT_ACCESSIBLE",
                Some("BR-IDN-03"),
                "Ruang kerja tujuan tidak memiliki Yayasan atau Lembaga aktif.",
            )
        })?;
        let brand = load_brand_slug(&state, scope.0, scope.1).await?;
        if brand.as_deref() != Some(requested) {
            return Err(AppError::forbidden(
                "BRAND_TENANT_MISMATCH",
                Some("BR-MOD-05"),
                "Aplikasi bermerek ini tidak dapat membuka ruang kerja tersebut.",
            ));
        }
    }

    let access_token = sign_access_token(
        &state,
        auth.user_id,
        Some(&target),
        auth.is_superadmin,
        auth.token_version,
    )
    .await?;
    Ok(Json(ApiResponse::new(AuthTokenResponse {
        access_token,
        refresh_token: String::new(),
        expires_in_secs: state.config.jwt_access_ttl_secs,
        active_context: Some(target),
        available_contexts: contexts,
        mfa_challenge: None,
        mfa_enrollment_required: false,
    })))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<MeResponse>))
)]
pub async fn me(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<MeResponse>>, AppError> {
    let user_row = sqlx::query("SELECT full_name, email, phone FROM core_users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("USER_NOT_FOUND", "Pengguna tidak ditemukan."))?;

    let contexts = impersonate::visible_contexts(&state, &auth).await?;
    let active_context = auth
        .ctx_id
        .and_then(|cid| contexts.iter().find(|c| c.id == cid).cloned())
        .or_else(|| contexts.first().cloned());

    let (enabled_modules, enabled_module_ids) =
        if let Ok((scope_type, scope_id)) = auth.active_module_scope() {
            let ids = state.modules.enabled_ids(scope_type, scope_id).await?;
            let codes: Vec<ModuleCode> = all_manifests()
                .into_iter()
                .map(|m| m.code)
                .filter(|c| ids.contains(c.as_str()))
                .collect();
            let mut sorted_ids: Vec<String> = ids.iter().cloned().collect();
            sorted_ids.sort();
            (codes, sorted_ids)
        } else {
            (Vec::new(), Vec::new())
        };

    let terminology = if let Some(institution_id) = auth.institution_id {
        let row = sqlx::query(
            "SELECT category, terminology_overrides FROM core_institutions WHERE id = $1",
        )
        .bind(institution_id)
        .fetch_optional(&state.pool)
        .await?;
        match row {
            Some(r) => terminology_for(
                r.get::<Option<String>, _>("category").as_deref(),
                &r.get::<serde_json::Value, _>("terminology_overrides"),
            ),
            None => terminology_for(None, &serde_json::Value::Null),
        }
    } else {
        terminology_for(None, &serde_json::Value::Null)
    };

    let impersonation = impersonate::visit_of_request(&state).await?;
    let idle_limit_minutes = match auth.active_module_scope() {
        Ok((scope_type, scope_id)) => {
            edutren_core::settings::idle_limit_minutes(
                &state,
                scope_type,
                scope_id,
                // Whoever the account belongs to, an administrator is at the keyboard.
                match impersonation {
                    Some(_) => Some("ADMIN"),
                    None => auth.role_code.as_deref(),
                },
            )
            .await?
        }
        Err(_) => None,
    };
    Ok(Json(ApiResponse::new(MeResponse {
        idle_limit_minutes,
        impersonation,
        user_id: auth.user_id,
        full_name: user_row.get("full_name"),
        email: user_row.get("email"),
        phone: user_row.get("phone"),
        active_context,
        available_contexts: contexts,
        enabled_modules,
        enabled_module_ids,
        is_superadmin: auth.is_superadmin,
        terminology,
        permissions: if auth.is_superadmin {
            crate::permissions::Permission::ALL
                .iter()
                .map(|permission| permission.as_str().to_string())
                .collect()
        } else {
            match auth.permissions.clone() {
                Some(permissions) => permissions,
                None => crate::permissions::static_role_permissions(
                    auth.role_code.as_deref().unwrap_or_default(),
                ),
            }
        },
        feature_grants: match auth.role_code.as_deref() {
            Some(role_code) if auth.ctx_id.is_some() => {
                crate::rbac::load_feature_grants(&state, &auth, role_code)
                    .await
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        },
    })))
}

/// Four-category vocabulary (FR-CORE-02). Institution overrides win over the preset.
pub fn terminology_for(category: Option<&str>, overrides: &serde_json::Value) -> serde_json::Value {
    let (student, teacher, group, level, period, headmaster, id_number) = match category {
        Some("PESANTREN") => (
            "Santri",
            "Ustadz / Muhaffizh",
            "Halaqah & Kamar",
            "Marhalah",
            "Tahun Ajaran",
            "Mudir / Pimpinan Pondok",
            "NIS Pondok",
        ),
        Some("NON_FORMAL") => (
            "Peserta",
            "Instruktur / Tutor",
            "Batch / Gelombang",
            "Level Program",
            "Periode Batch",
            "Direktur Lembaga",
            "No. Registrasi",
        ),
        Some("HIGHER_ED") => (
            "Mahasiswa",
            "Dosen",
            "Kelas Mata Kuliah",
            "Semester / Angkatan",
            "Semester Akademik",
            "Rektor / Ketua / Mudir Ma'had",
            "NIM",
        ),
        _ => (
            "Siswa",
            "Guru",
            "Rombel",
            "Tingkat / Kelas",
            "Tahun Ajaran",
            "Kepala Sekolah",
            "NISN / NIPD",
        ),
    };
    let mut terms = serde_json::json!({
        "student": student,
        "teacher": teacher,
        "group": group,
        "level": level,
        "period": period,
        "headmaster": headmaster,
        "idNumber": id_number,
    });
    if let (Some(base), Some(extra)) = (terms.as_object_mut(), overrides.as_object()) {
        for (key, value) in extra {
            if value.is_string() {
                base.insert(key.clone(), value.clone());
            }
        }
    }
    terms
}

pub async fn fetch_user_contexts(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<ContextMembershipDto>, AppError> {
    // The user's own memberships across all workspaces (login, context picker):
    // system transaction, limited by `user_id` (decision F1.04).
    let mut sys_tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows = sqlx::query(
        r#"
        SELECT
            m.id,
            m.scope_type,
            m.foundation_id,
            m.institution_id,
            m.role_code,
            COALESCE(i.name, f.name, 'Ruang Kerja') AS workspace_name,
            i.category AS institution_category,
            i.governance_mode
        FROM core_context_memberships m
        LEFT JOIN core_institutions i ON i.id = m.institution_id
        LEFT JOIN core_foundations f ON f.id = m.foundation_id
        WHERE m.user_id = $1 AND m.is_active = TRUE
        ORDER BY m.created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(&mut *sys_tx)
    .await?;
    sys_tx.commit().await?;

    Ok(rows
        .into_iter()
        .map(|r| ContextMembershipDto {
            id: r.get("id"),
            scope_type: r.get("scope_type"),
            foundation_id: r.get("foundation_id"),
            institution_id: r.get("institution_id"),
            workspace_name: r.get("workspace_name"),
            institution_category: r.get("institution_category"),
            governance_mode: r.get("governance_mode"),
            role_code: r.get("role_code"),
        })
        .collect())
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<bool>))
)]
pub async fn logout(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<bool>>, AppError> {
    // An administrator who signs out leaves the account; its owner stays signed in.
    if let Some(visit) = edutren_core::impersonation::current() {
        impersonate::end(&state, &auth, visit).await?;
        return Ok(Json(ApiResponse::new(true)));
    }
    sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;
    // Bump the token version: every access token in circulation dies immediately.
    sqlx::query("UPDATE core_users SET token_version = token_version + 1 WHERE id = $1")
        .bind(auth.user_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(true)))
}

/// Login lockout: failure thresholds per account and per IP and the freeze duration are taken
/// from `core_security_settings` (defaults 5 / 20 / 15 minutes, F1.07). Counts are stored
/// in `core_login_attempts` so they survive a restart.
pub(crate) async fn ensure_login_allowed(
    state: &AppState,
    identifier: &str,
    client_ip: Option<&str>,
) -> Result<(), AppError> {
    let locked: Option<(String,)> = sqlx::query_as(
        "SELECT key_kind FROM core_login_attempts
         WHERE locked_until > NOW()
           AND ((key_kind = 'ACCOUNT' AND key_value = $1)
                OR (key_kind = 'IP' AND key_value = $2))
         LIMIT 1",
    )
    .bind(identifier)
    .bind(client_ip.unwrap_or_default())
    .fetch_optional(&state.pool)
    .await?;
    if locked.is_some() {
        let minutes = crate::security::load(&state.pool)
            .await
            .map(|policy| policy.lockout_minutes)
            .unwrap_or(15);
        return Err(AppError::too_many_requests(
            "LOGIN_LOCKED",
            format!("Terlalu banyak percobaan gagal. Coba lagi dalam {minutes} menit."),
        ));
    }
    Ok(())
}

pub(crate) async fn record_login_failure(
    state: &AppState,
    identifier: &str,
    client_ip: Option<&str>,
) {
    let policy = crate::security::load(&state.pool).await.unwrap_or_default();
    let keys: [(&str, &str, i32); 2] = [
        ("ACCOUNT", identifier, policy.login_max_failures_account),
        (
            "IP",
            client_ip.unwrap_or_default(),
            policy.login_max_failures_ip,
        ),
    ];
    for (kind, value, max) in keys {
        if value.is_empty() {
            continue;
        }
        // Failures outside the lock window are counted again from zero.
        let _ = sqlx::query(
            "INSERT INTO core_login_attempts (key_kind, key_value, failed_count, updated_at)
             VALUES ($1, $2, 1, NOW())
             ON CONFLICT (key_kind, key_value) DO UPDATE SET
                 failed_count = CASE
                     WHEN core_login_attempts.locked_until IS NOT NULL
                          AND core_login_attempts.locked_until <= NOW() THEN 1
                     ELSE core_login_attempts.failed_count + 1
                 END,
                 locked_until = CASE
                     WHEN core_login_attempts.locked_until IS NOT NULL
                          AND core_login_attempts.locked_until <= NOW() THEN NULL
                     WHEN core_login_attempts.failed_count + 1 >= $3
                         THEN NOW() + make_interval(mins => $4::int)
                     ELSE core_login_attempts.locked_until
                 END,
                 updated_at = NOW()",
        )
        .bind(kind)
        .bind(value)
        .bind(max)
        .bind(policy.lockout_minutes)
        .execute(&state.pool)
        .await;
    }
}

pub(crate) async fn clear_login_failures(state: &AppState, identifier: &str) {
    let _ = sqlx::query(
        "DELETE FROM core_login_attempts WHERE key_kind = 'ACCOUNT' AND key_value = $1",
    )
    .bind(identifier)
    .execute(&state.pool)
    .await;
}

/// Asks the signed-in person for their Edutren password again before something sensitive. Wrong
/// answers count toward the same lockout as sign-ins, so a borrowed session cannot guess.
pub async fn confirm_password(
    state: &AppState,
    auth: &AuthContext,
    password: &str,
) -> Result<(), AppError> {
    let attempt_key = format!("confirm:{}", auth.user_id);
    ensure_login_allowed(state, &attempt_key, auth.client_ip.as_deref()).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let (stored, sso_provider): (String, Option<String>) = sqlx::query_as(
        "SELECT password_hash, sso_provider FROM core_users WHERE id = $1 AND is_active",
    )
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::unauthorized("USER_NOT_FOUND", "Pengguna tidak ditemukan."))?;
    tx.commit().await?;
    if sso_provider.is_some() {
        return Err(AppError::conflict(
            "PASSWORD_NOT_SET",
            None,
            "Anda masuk lewat SSO, jadi belum punya kata sandi Edutren. Minta admin lembaga membuatkan link kata sandi Edutren, atau minta admin mengatur ulangnya untuk Anda.",
        ));
    }
    if !verify_password(password, &stored) {
        record_login_failure(state, &attempt_key, auth.client_ip.as_deref()).await;
        return Err(AppError::bad_request(
            "CURRENT_PASSWORD_INVALID",
            "Kata sandi Edutren salah.",
        ));
    }
    clear_login_failures(state, &attempt_key).await;
    Ok(())
}

/// Effective permissions of a role in the active workspace.
///
/// A custom role wins when its code is registered as active in that scope; otherwise
/// the static `ROLE_GRANTS` catalog is used so built-in roles behave the same as
/// before. The result is also embedded in the token so permission checks on every
/// request (including in module processes) do not need a database query.
pub async fn resolve_role_permissions(
    state: &AppState,
    ctx: &ContextMembershipDto,
) -> Result<Vec<String>, AppError> {
    let scope = match ctx.scope_type.as_str() {
        "FOUNDATION" => ctx.foundation_id.map(|id| ("FOUNDATION".to_string(), id)),
        "INSTITUTION" => ctx.institution_id.map(|id| ("INSTITUTION".to_string(), id)),
        _ => None,
    };
    if let Some((scope_type, scope_id)) = scope {
        let mut tx =
            crate::db::begin_tenant_tx(&state.pool, ctx.foundation_id, ctx.institution_id).await?;
        let custom: Vec<String> = sqlx::query_scalar(
            "SELECT p.permission
             FROM core_custom_role_permissions p
             JOIN core_custom_roles r ON r.id = p.role_id
             WHERE r.scope_type = $1 AND r.scope_id = $2
               AND r.code = $3 AND r.is_active = TRUE
             ORDER BY p.permission",
        )
        .bind(&scope_type)
        .bind(scope_id)
        .bind(&ctx.role_code)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        if !custom.is_empty() {
            return Ok(custom);
        }
    }
    Ok(crate::permissions::static_role_permissions(&ctx.role_code))
}

pub async fn sign_access_token(
    state: &AppState,
    user_id: Uuid,
    ctx: Option<&ContextMembershipDto>,
    is_superadmin: bool,
    token_version: i64,
) -> Result<String, AppError> {
    let exp = Utc::now().timestamp() + state.config.jwt_access_ttl_secs;
    // A visit keeps its own end when the administrator changes role or workspace.
    let (acting, exp) = match edutren_core::impersonation::current() {
        Some(visit) => (Some(visit), impersonate::expires_at(state, visit).await?),
        None => (None, exp),
    };
    encode_access_token(
        state,
        user_id,
        ctx,
        is_superadmin,
        token_version,
        acting,
        exp,
    )
    .await
}

async fn encode_access_token(
    state: &AppState,
    user_id: Uuid,
    ctx: Option<&ContextMembershipDto>,
    is_superadmin: bool,
    token_version: i64,
    acting: Option<edutren_core::impersonation::Impersonation>,
    exp: i64,
) -> Result<String, AppError> {
    let ctx_type = ctx.and_then(|c| match c.scope_type.as_str() {
        "FOUNDATION" => Some(ContextScopeType::Foundation),
        "INSTITUTION" => Some(ContextScopeType::Institution),
        "GUARDIAN" => Some(ContextScopeType::Guardian),
        "STUDENT" => Some(ContextScopeType::Student),
        _ => None,
    });

    let permissions = match ctx {
        Some(context) => Some(resolve_role_permissions(state, context).await?),
        None => None,
    };

    let claims = JwtClaims {
        sub: user_id,
        ctx_type,
        ctx_id: ctx.map(|c| c.id),
        foundation_id: ctx.and_then(|c| c.foundation_id),
        institution_id: ctx.and_then(|c| c.institution_id),
        role_code: ctx.map(|c| c.role_code.clone()),
        permissions,
        is_superadmin,
        token_version,
        exp: exp as usize,
        iat: Utc::now().timestamp() as usize,
    };

    encode(
        &Header::default(),
        &AccessToken { claims, acting },
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("JWT encode failed: {e}")))
}

fn generate_refresh_token() -> (String, String) {
    let raw = format!(
        "prt_{}_{}",
        Uuid::now_v7().simple(),
        Uuid::new_v4().simple()
    );
    let hash = hash_token(&raw);
    (raw, hash)
}

fn hash_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn default_scope_from_ctx(ctx: &ContextMembershipDto) -> Option<(ScopeType, Uuid)> {
    if let Some(iid) = ctx.institution_id {
        Some((ScopeType::Institution, iid))
    } else {
        ctx.foundation_id.map(|fid| (ScopeType::Foundation, fid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tokens signed before the is_superadmin column existed can still be used.
    #[test]
    fn legacy_token_without_superadmin_claim_decodes_as_false() {
        let legacy = r#"{"sub":"01a25872-2a79-735e-a579-bda63f72a714","ctx_type":null,"ctx_id":null,"foundation_id":null,"institution_id":null,"role_code":null,"exp":1,"iat":0}"#;
        let claims: JwtClaims = serde_json::from_str(legacy).expect("legacy claims");
        assert!(!claims.is_superadmin);
    }

    #[test]
    fn nik_must_be_exactly_16_digits() {
        assert!(validate_nik("3174012308900001").is_ok());
        assert!(validate_nik(" 3174012308900001 ").is_ok());
        assert!(validate_nik("317401230890000").is_err());
        assert!(validate_nik("317401230890000a").is_err());
        assert!(validate_nik("").is_err());
    }
}

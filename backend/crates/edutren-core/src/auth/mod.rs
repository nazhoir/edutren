use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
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
        ADMIN_ROLES, AuthContext, ClientPlatform, ContextScopeType, JwtClaims, load_entitlement,
        require_roles,
    },
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct SetupStatusResponse {
    /// True bila instalasi belum punya satu pun admin aktif (fresh install).
    pub needs_setup: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetupRequest {
    pub full_name: String,
    /// NIK 16 digit; kunci penghubung orang lintas modul.
    pub nik: String,
    pub email: String,
    pub password: String,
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

#[derive(Debug, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: String,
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
    /// T-246: terisi bila login masih butuh langkah MFA; tukar lewat
    /// `/auth/mfa/verify`. `access_token` kosong selama tantangan berlangsung.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_challenge: Option<String>,
    /// T-246: pengguna diwajibkan MFA oleh kebijakan peran tetapi belum mendaftar.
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
    pub mobile_app_enabled: bool,
    pub is_superadmin: bool,
    pub terminology: serde_json::Value,
    /// Izin efektif peran pada ruang kerja aktif; dipakai UI untuk menyembunyikan aksi
    /// yang pasti ditolak server (`ROLE_GRANTS` adalah sumber kebenaran yang sama).
    pub permissions: Vec<String>,
}

/// Peran yang bisa diberikan di ruang kerja aktif: hanya yang modulnya aktif.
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
    let active = state
        .modules
        .get_enabled_modules(scope_type, scope_id)
        .await?;
    Ok(Json(ApiResponse::new(
        edutren_shared::roles::available_roles(&active),
    )))
}

/// Validasi peran undangan/perubahan peran: harus ada di katalog dan modulnya aktif.
async fn ensure_role_available(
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
    Err(AppError::bad_request(
        "ROLE_UNAVAILABLE",
        format!("Peran {role_code} tidak tersedia; aktifkan modulnya terlebih dahulu."),
    ))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/refresh", post(refresh_token))
        .route("/switch-context", post(switch_context))
        .route("/activate", post(activate))
        .route("/ppdb-register", post(ppdb_register))
        .route("/users", get(list_users).post(invite_user))
        .route("/users/{user_id}/activation", post(reissue_activation))
        .route(
            "/memberships/{membership_id}",
            axum::routing::patch(update_membership_role),
        )
        .route("/me", get(me))
        .merge(crate::mfa::router())
}

pub fn setup_router() -> Router<AppState> {
    Router::new().route("/", get(setup_status).post(setup))
}

/// NIK wajib 16 digit angka dan menjadi kunci orang lintas modul.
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

/// Instalasi belum disiapkan selama belum ada admin aktif di mana pun.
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
    let admin_exists: bool = sqlx::query_scalar(ADMIN_EXISTS_SQL)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(SetupStatusResponse {
        needs_setup: !admin_exists,
    })))
}

/// Membuat admin global pertama. Hanya sekali, selama instalasi belum punya admin.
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
    if req.password.len() < 8 {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_SHORT",
            "Kata sandi minimal 8 karakter.",
        ));
    }

    let password_hash = hash_password(&req.password)?;
    let user_id = Uuid::now_v7();
    let mut tx = begin_system_tx(&state.pool).await?;

    // Dua permintaan setup bersamaan tidak boleh menghasilkan dua admin global.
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

    let access_token = sign_access_token(&state, user_id, None, true, 0)?;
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

/// Aktivasi akun yang dibuat admin: pasang kata sandi lewat token sekali pakai.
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
    if req.password.len() < 8 {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_SHORT",
            "Kata sandi minimal 8 karakter.",
        ));
    }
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
        SELECT t.id AS token_id, t.user_id, t.expires_at, t.used_at, u.is_superadmin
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

    // Satu tautan aktif per akun: sisa undangan lain langsung hangus.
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
    let access_token = sign_access_token(&state, user_id, active.as_ref(), is_superadmin, 0)?;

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
    /// NIK 16 digit; kunci penghubung orang lintas modul.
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
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRoleRequest {
    pub role_code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PpdbRegisterRequest {
    pub full_name: String,
    /// NIK 16 digit; kunci penghubung orang lintas modul.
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
    // Satu tautan aktif per akun: undangan lama langsung hangus.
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

/// Admin membuat akun staf; pemilik akun mengaktifkannya lewat tautan bertoken.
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
    // Hash acak yang tak diketahui siapa pun: akun hanya bisa dipakai setelah aktivasi.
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

/// Daftar akun pada ruang kerja aktif, termasuk status aktivasi.
#[utoipa::path(
    get,
    path = "/api/v1/auth/users",
    tag = "Auth",
    responses((status = 200, body = ApiResponse<Vec<ManagedUserDto>>))
)]
pub async fn list_users(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ManagedUserDto>>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;

    let rows = sqlx::query(
        r#"
        SELECT
            u.id AS user_id, m.id AS membership_id, u.full_name, u.nik, u.email,
            m.role_code, u.is_active,
            EXISTS (
                SELECT 1 FROM core_activation_tokens t
                WHERE t.user_id = u.id AND t.used_at IS NULL AND t.expires_at > NOW()
            ) AS has_pending_activation
        FROM core_context_memberships m
        JOIN core_users u ON u.id = m.user_id
        WHERE m.is_active = TRUE
          AND m.scope_type = $1
          AND ($2::uuid IS NULL OR m.foundation_id = $2)
          AND ($3::uuid IS NULL OR m.institution_id = $3)
        ORDER BY u.full_name ASC
        "#,
    )
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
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
        })
        .collect();

    Ok(Json(ApiResponse::new(users)))
}

/// Menaikkan/mengubah peran anggota pada ruang kerja aktif.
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
    let role_code = req.role_code.trim().to_ascii_uppercase();
    if role_code.is_empty() || role_code.len() > 50 {
        return Err(AppError::bad_request(
            "ROLE_INVALID",
            "Kode peran tidak valid.",
        ));
    }
    ensure_role_available(&state, &auth, &role_code).await?;

    let row = sqlx::query(
        r#"
        UPDATE core_context_memberships m
        SET role_code = $1, updated_at = NOW()
        WHERE m.id = $2 AND m.scope_type = $3
          AND ($4::uuid IS NULL OR m.foundation_id = $4)
          AND ($5::uuid IS NULL OR m.institution_id = $5)
        RETURNING m.id AS membership_id, m.user_id, m.role_code
        "#,
    )
    .bind(&role_code)
    .bind(membership_id)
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

    let user_id: Uuid = row.get("user_id");
    let user = sqlx::query("SELECT full_name, nik, email, is_active FROM core_users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.pool)
        .await?;

    Ok(Json(ApiResponse::new(ManagedUserDto {
        user_id,
        membership_id: row.get("membership_id"),
        full_name: user.get("full_name"),
        nik: user.get("nik"),
        email: user.get("email"),
        role_code: row.get("role_code"),
        is_active: user.get("is_active"),
        has_pending_activation: false,
    })))
}

/// Kirim ulang tautan aktivasi (tautan lama langsung hangus).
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
            "Akun ini sudah aktif. Gunakan menu atur ulang kata sandi.",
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

/// Pendaftaran mandiri kanal PPDB/PSB: akun dikunci ke peran PPDB_APPLICANT
/// sampai admin menaikkan perannya. Hanya tersedia bila modul Students aktif.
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
    if req.password.len() < 8 {
        return Err(AppError::bad_request(
            "PASSWORD_TOO_SHORT",
            "Kata sandi minimal 8 karakter.",
        ));
    }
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
    let access_token = sign_access_token(&state, user_id, Some(&context), false, 0)?;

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
    // T-246: kata sandi benar, tetapi MFA masih harus diselesaikan.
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

/// Terbitkan sesi platform (access + refresh) untuk pengguna yang sudah
/// terautentikasi: pemilihan ruang kerja mobile ber-merek (BR-MOD-04/05),
/// refresh token 30 hari, dan token akses 15 menit. Dipakai login password
/// maupun penukaran kode SSO (T-243).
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

    if ClientPlatform::from_headers(headers).is_mobile() {
        let requested_brand = headers
            .get("x-tenant-brand-id")
            .or_else(|| headers.get("x-brand-app-id"))
            .and_then(|value| value.to_str().ok());
        // Pick the first workspace this app may open: subscribed to Mobile App and, for
        // a white-label build, locked to its own tenant (BR-MOD-04, BR-MOD-05).
        let mut subscribed = false;
        let mut chosen = None;
        for ctx in &contexts {
            let Some((scope_type, scope_id)) = default_scope_from_ctx(ctx) else {
                continue;
            };
            let entitlement = load_entitlement(state, scope_type, scope_id).await?;
            if !entitlement.mobile_app_enabled {
                continue;
            }
            subscribed = true;
            if requested_brand.is_none() || entitlement.brand_slug.as_deref() == requested_brand {
                chosen = Some(ctx.clone());
                break;
            }
        }
        match chosen {
            Some(ctx) => active = Some(ctx),
            None if subscribed => {
                return Err(AppError::forbidden(
                    "BRAND_TENANT_MISMATCH",
                    Some("BR-MOD-05"),
                    "Aplikasi Custom Branding ini terkunci untuk institusi pemiliknya.",
                ));
            }
            None => {
                return Err(AppError::forbidden(
                    "MOBILE_SUBSCRIPTION_REQUIRED",
                    Some("BR-MOD-04"),
                    "Organisasi ini belum mengaktifkan langganan Mobile App. Gunakan Desktop Web Browser.",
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

    let access_token = sign_access_token(
        state,
        user_id,
        active.as_ref(),
        is_superadmin,
        token_version,
    )?;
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
        SELECT t.id, t.user_id, t.expires_at, t.revoked_at,
               u.is_superadmin, u.is_active, u.token_version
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
    if revoked_at.is_some() || expires_at < Utc::now() {
        return Err(AppError::unauthorized(
            "EXPIRED_REFRESH_TOKEN",
            "Sesi telah berakhir, silakan login ulang.",
        ));
    }

    let token_id: Uuid = row.get("id");
    let user_id: Uuid = row.get("user_id");
    let is_superadmin: bool = row.get("is_superadmin");
    let token_version: i64 = row.get("token_version");
    if !row.get::<bool, _>("is_active") {
        return Err(AppError::forbidden(
            "ACCOUNT_DISABLED",
            None,
            "Akun Anda sedang dinonaktifkan.",
        ));
    }

    // Rotate refresh token (NFR-SEC-03)
    sqlx::query("UPDATE core_refresh_tokens SET revoked_at = NOW() WHERE id = $1")
        .bind(token_id)
        .execute(&state.pool)
        .await?;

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
    let active = contexts.first().cloned();
    let access_token = sign_access_token(
        &state,
        user_id,
        active.as_ref(),
        is_superadmin,
        token_version,
    )?;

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
    let contexts = fetch_user_contexts(&state, auth.user_id).await?;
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

    if auth.client_platform.is_mobile() {
        let scope = default_scope_from_ctx(&target).ok_or_else(|| {
            AppError::forbidden(
                "CONTEXT_NOT_ACCESSIBLE",
                Some("BR-IDN-03"),
                "Ruang kerja tujuan tidak memiliki Yayasan atau Lembaga aktif.",
            )
        })?;
        let entitlement = load_entitlement(&state, scope.0, scope.1).await?;
        if !entitlement.mobile_app_enabled {
            return Err(AppError::forbidden(
                "MOBILE_SUBSCRIPTION_REQUIRED",
                Some("BR-MOD-04"),
                "Ruang kerja tujuan belum mengaktifkan Mobile App.",
            ));
        }
        if let Some(requested) = headers
            .get("x-tenant-brand-id")
            .or_else(|| headers.get("x-brand-app-id"))
            .and_then(|value| value.to_str().ok())
            && entitlement.brand_slug.as_deref() != Some(requested)
        {
            return Err(AppError::forbidden(
                "BRAND_TENANT_MISMATCH",
                Some("BR-MOD-05"),
                "Aplikasi Custom Branding tidak dapat mengakses ruang kerja ini.",
            ));
        }
    }

    let access_token = sign_access_token(
        &state,
        auth.user_id,
        Some(&target),
        auth.is_superadmin,
        auth.token_version,
    )?;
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

    let contexts = fetch_user_contexts(&state, auth.user_id).await?;
    let active_context = auth
        .ctx_id
        .and_then(|cid| contexts.iter().find(|c| c.id == cid).cloned())
        .or_else(|| contexts.first().cloned());

    let enabled_modules = if let Ok((scope_type, scope_id)) = auth.active_module_scope() {
        let set = state
            .modules
            .get_enabled_modules(scope_type, scope_id)
            .await?;
        all_manifests()
            .into_iter()
            .map(|m| m.code)
            .filter(|c| set.contains(c))
            .collect()
    } else {
        Vec::new()
    };

    let mobile_app_enabled = if let Ok((scope_type, scope_id)) = auth.active_module_scope() {
        load_entitlement(&state, scope_type, scope_id)
            .await?
            .mobile_app_enabled
    } else {
        false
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

    Ok(Json(ApiResponse::new(MeResponse {
        user_id: auth.user_id,
        full_name: user_row.get("full_name"),
        email: user_row.get("email"),
        phone: user_row.get("phone"),
        active_context,
        available_contexts: contexts,
        enabled_modules,
        mobile_app_enabled,
        is_superadmin: auth.is_superadmin,
        terminology,
        permissions: crate::permissions::Permission::ALL
            .iter()
            .filter(|permission| {
                auth.is_superadmin
                    || crate::permissions::role_grants(auth.role_code.as_deref(), **permission)
            })
            .map(|permission| permission.as_str().to_string())
            .collect(),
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
    .fetch_all(&state.pool)
    .await?;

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
    sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;
    // Naikkan versi token: seluruh access token yang beredar langsung mati (T-061).
    sqlx::query("UPDATE core_users SET token_version = token_version + 1 WHERE id = $1")
        .bind(auth.user_id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(true)))
}

/// Lockout login (T-062): 5 kegagalan per akun atau 20 per IP membekukan login
/// 15 menit. Hitungan disimpan di `core_login_attempts` agar bertahan saat restart.
const LOGIN_MAX_FAILURES: i32 = 5;
const LOGIN_IP_MAX_FAILURES: i32 = 20;
const LOGIN_LOCK_MINUTES: i64 = 15;

async fn ensure_login_allowed(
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
        return Err(AppError::too_many_requests(
            "LOGIN_LOCKED",
            "Terlalu banyak percobaan gagal. Coba lagi dalam 15 menit.",
        ));
    }
    Ok(())
}

async fn record_login_failure(state: &AppState, identifier: &str, client_ip: Option<&str>) {
    let keys: [(&str, &str, i32); 2] = [
        ("ACCOUNT", identifier, LOGIN_MAX_FAILURES),
        ("IP", client_ip.unwrap_or_default(), LOGIN_IP_MAX_FAILURES),
    ];
    for (kind, value, max) in keys {
        if value.is_empty() {
            continue;
        }
        // Kegagalan di luar jendela lock dihitung ulang dari nol.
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
        .bind(LOGIN_LOCK_MINUTES)
        .execute(&state.pool)
        .await;
    }
}

async fn clear_login_failures(state: &AppState, identifier: &str) {
    let _ = sqlx::query(
        "DELETE FROM core_login_attempts WHERE key_kind = 'ACCOUNT' AND key_value = $1",
    )
    .bind(identifier)
    .execute(&state.pool)
    .await;
}

pub fn sign_access_token(
    state: &AppState,
    user_id: Uuid,
    ctx: Option<&ContextMembershipDto>,
    is_superadmin: bool,
    token_version: i64,
) -> Result<String, AppError> {
    let now = Utc::now().timestamp() as usize;
    let exp = now + state.config.jwt_access_ttl_secs as usize;

    let ctx_type = ctx.and_then(|c| match c.scope_type.as_str() {
        "FOUNDATION" => Some(ContextScopeType::Foundation),
        "INSTITUTION" => Some(ContextScopeType::Institution),
        "GUARDIAN" => Some(ContextScopeType::Guardian),
        "STUDENT" => Some(ContextScopeType::Student),
        _ => None,
    });

    let claims = JwtClaims {
        sub: user_id,
        ctx_type,
        ctx_id: ctx.map(|c| c.id),
        foundation_id: ctx.and_then(|c| c.foundation_id),
        institution_id: ctx.and_then(|c| c.institution_id),
        role_code: ctx.map(|c| c.role_code.clone()),
        is_superadmin,
        token_version,
        exp,
        iat: now,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("JWT encode failed: {e}")))
}

pub fn hash_password(plain: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(format!("Argon2 hash failed: {e}")))?
        .to_string())
}

/// Verifikasi kata sandi/rahasia terhadap hash Argon2id tersimpan. Hash rusak
/// diperlakukan sebagai tidak cocok (bukan galat internal).
pub fn verify_password(plain: &str, stored_hash: &str) -> bool {
    PasswordHash::new(stored_hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(plain.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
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

    // Token yang ditandatangani sebelum kolom is_superadmin ada tetap bisa dipakai.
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

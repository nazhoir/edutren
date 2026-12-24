use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    permissions::{Permission, auth_grants},
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFoundationRequest {
    pub code: String,
    pub name: String,
    pub legal_deed_no: Option<String>,
    pub npwp: Option<String>,
    pub address: Option<String>,
    /// License token from Edutren; required when creating a Foundation.
    pub edutren_token: Option<String>,
    /// Populate sample data automatically when the license is in development mode.
    #[serde(default)]
    pub use_dummy_data: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundationDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateInstitutionRequest {
    /// Unique code. Under a Foundation it must match an institution on the Edutren dashboard.
    pub code: String,
    /// Read from the Edutren dashboard for an institution under a Foundation.
    #[serde(default)]
    pub name: String,
    /// FORMAL | PESANTREN | DINIYAH | NON_FORMAL | HIGHER_ED. Derived from the dashboard's
    /// level when empty.
    #[serde(default)]
    pub category: String,
    pub sub_type: Option<String>,
    pub reg_number: Option<String>,
    pub npsn: Option<String>,
    pub nsm: Option<String>,
    pub nspp: Option<String>,
    pub nsmd: Option<String>,
    pub diniyah_type: Option<String>,
    pub parent_institution_id: Option<Uuid>,
    pub calendar: Option<String>,
    pub timezone: Option<String>,
    /// Edutren license token; required for a standalone institution (institution install).
    pub edutren_token: Option<String>,
    /// Kapabilitas operasional awal (`boarding`, `vocational`, ...).
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Populate sample data automatically when the license is in development mode.
    #[serde(default)]
    pub use_dummy_data: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstitutionDto {
    pub id: Uuid,
    pub foundation_id: Option<Uuid>,
    pub governance_mode: String,
    pub category: String,
    pub sub_type: Option<String>,
    pub npsn: Option<String>,
    pub nsm: Option<String>,
    pub nspp: Option<String>,
    pub nsmd: Option<String>,
    pub diniyah_type: Option<String>,
    pub parent_institution_id: Option<Uuid>,
    pub calendar: String,
    pub code: String,
    pub name: String,
    pub timezone: String,
}

#[derive(Debug, Deserialize)]
pub struct LookupNikQuery {
    pub nik: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PersonLookupDto {
    pub id: Uuid,
    pub nik: String,
    pub full_name: String,
    pub birth_place: Option<String>,
    pub birth_date: chrono::NaiveDate,
    pub gender: Option<String>,
}

/// Advisory lock that serializes installation-level workspace creation.
const WORKSPACE_CREATION_LOCK: i64 = 901_240_002;

/// One installation only takes one of these shapes:
/// - **Foundation**: exactly one foundation; unlimited institutions under it (rule 4).
/// - **Standalone institution**: exactly one institution without a foundation (rule 3).
///
/// Once one shape exists, the other may not be created (rules 1 and 2).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WorkspaceOptionsDto {
    pub can_create_foundation: bool,
    pub can_create_standalone_institution: bool,
    /// Institutions under a Foundation are always allowed while the foundation exists and the Foundation context is active.
    pub can_create_institution_under_foundation: bool,
    pub foundation_exists: bool,
    pub standalone_institutions: i64,
    /// The license token signature is verified (`EDUTREN_LICENSE_PUBLIC_KEY`
    /// is set): the client checks the `v4.public.…` shape before sending.
    #[serde(default)]
    pub license_signed: bool,
    /// Edutren dashboard origin (from `dashboard_url`) for the "get a token" link;
    /// null when not configured yet.
    #[serde(default)]
    pub license_console_url: Option<String>,
    /// The dashboard can be asked for institutions, so a unique code is enough to add one.
    /// False without an activation URL or a Foundation token: the full form is used.
    #[serde(default)]
    pub institution_by_code: bool,
}

/// `https://dash.edutren.com/tokens` → `https://dash.edutren.com`.
fn console_origin(raw: &str) -> Option<String> {
    let url = raw.trim();
    let (scheme, rest) = url
        .strip_prefix("https://")
        .map(|rest| ("https", rest))
        .or_else(|| url.strip_prefix("http://").map(|rest| ("http", rest)))?;
    let host = rest.split('/').next().filter(|host| !host.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

async fn workspace_counts<'e, E>(exec: E) -> Result<(i64, i64), AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    let row = sqlx::query(
        "SELECT (SELECT count(*) FROM core_foundations) AS foundations,
                (SELECT count(*) FROM core_institutions WHERE foundation_id IS NULL) AS standalone",
    )
    .fetch_one(exec)
    .await?;
    Ok((row.get("foundations"), row.get("standalone")))
}

fn foundation_creation_error(foundations: i64, standalone: i64) -> Option<AppError> {
    if foundations > 0 {
        return Some(AppError::conflict(
            "FOUNDATION_ALREADY_EXISTS",
            None,
            "Yayasan sudah dibuat. Satu instalasi hanya boleh memiliki satu Yayasan.",
        ));
    }
    if standalone > 0 {
        return Some(AppError::conflict(
            "FOUNDATION_NOT_ALLOWED",
            None,
            "Instalasi ini sudah berbentuk Lembaga mandiri; Yayasan tidak dapat dibuat.",
        ));
    }
    None
}

fn standalone_institution_error(foundations: i64, standalone: i64) -> Option<AppError> {
    if foundations > 0 {
        return Some(AppError::conflict(
            "STANDALONE_NOT_ALLOWED",
            None,
            "Instalasi ini sudah berbentuk Yayasan; lembaga dibuat di bawah Yayasan.",
        ));
    }
    if standalone > 0 {
        return Some(AppError::conflict(
            "STANDALONE_INSTITUTION_EXISTS",
            None,
            "Lembaga mandiri hanya boleh satu per instalasi.",
        ));
    }
    None
}

#[utoipa::path(
    get,
    path = "/api/v1/workspace-options",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<WorkspaceOptionsDto>))
)]
pub async fn workspace_options(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<WorkspaceOptionsDto>>, AppError> {
    let (foundations, standalone) = workspace_counts(&state.pool).await?;
    Ok(Json(ApiResponse::new(WorkspaceOptionsDto {
        can_create_foundation: foundation_creation_error(foundations, standalone).is_none(),
        can_create_standalone_institution: standalone_institution_error(foundations, standalone)
            .is_none(),
        can_create_institution_under_foundation: foundations > 0,
        foundation_exists: foundations > 0,
        standalone_institutions: standalone,
        license_signed: crate::license::enforced(&state.config),
        license_console_url: state
            .config
            .license_dashboard_url
            .as_deref()
            .and_then(console_origin),
        institution_by_code: console_configured(&state) && foundation_has_token(&state).await?,
    })))
}

/// Signed licenses are on and the license service address is known.
fn console_configured(state: &AppState) -> bool {
    crate::license::enforced(&state.config)
        && crate::license::activation_url(&state.config).is_some()
}

/// One installation holds one Foundation (K-67).
async fn foundation_has_token(state: &AppState) -> Result<bool, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let found = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_foundations
         WHERE deleted_at IS NULL AND btrim(coalesce(edutren_license_token, '')) <> '')",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(found)
}

/// License state for admins: status of each workspace token, development mode, report
/// deadlines, and update notices from the Edutren console. Holds no token.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LicenseStatusDto {
    /// Token signatures are verified (`EDUTREN_LICENSE_PUBLIC_KEY` set).
    pub enforced: bool,
    pub licenses: Vec<crate::license::LicenseStatusItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReplaceLicenseTokenRequest {
    /// New token from the Edutren dashboard (`v4.public.…`).
    pub token: String,
}

/// `POST /api/v1/license-status/token`: replace the workspace's license token.
///
/// For a renewed or re-issued token, e.g. after revocation locked the installation.
/// The token is verified and activated like at creation and must belong to the same
/// kind of workspace (foundation or standalone institution). Allowed while locked.
#[utoipa::path(
    post,
    path = "/api/v1/license-status/token",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = ReplaceLicenseTokenRequest,
    responses((status = 200, body = ApiResponse<LicenseStatusDto>))
)]
pub async fn replace_license_token(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ReplaceLicenseTokenRequest>,
) -> Result<Json<ApiResponse<LicenseStatusDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let token = req.token.trim();
    if token.len() < 8 {
        return Err(AppError::bad_request(
            "EDUTREN_TOKEN_REQUIRED",
            "Token lisensi dari Edutren wajib diisi.",
        ));
    }
    // One installation is one workspace (K-67): the foundation, or else the
    // standalone institution.
    let workspace: Option<(Uuid, &'static str, String)> = {
        let mut tx = begin_system_tx(&state.pool).await?;
        let foundation: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT id, name FROM core_foundations WHERE deleted_at IS NULL ORDER BY created_at LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await?;
        let found = match foundation {
            Some((id, name)) => Some((id, "FOUNDATION", name)),
            None => sqlx::query_as::<_, (Uuid, String)>(
                "SELECT id, name FROM core_institutions
                 WHERE deleted_at IS NULL AND governance_mode = 'STANDALONE'
                 ORDER BY created_at LIMIT 1",
            )
            .fetch_optional(&mut *tx)
            .await?
            .map(|(id, name)| (id, "INSTITUTION", name)),
        };
        tx.commit().await?;
        found
    };
    let Some((workspace_id, kind, name)) = workspace else {
        return Err(AppError::not_found(
            "WORKSPACE_NOT_FOUND",
            "Ruang kerja belum dibuat di instalasi ini.",
        ));
    };
    let own_workspace = match kind {
        "FOUNDATION" => auth.foundation_id == Some(workspace_id),
        _ => auth.institution_id == Some(workspace_id),
    };
    if !auth.is_superadmin && !own_workspace {
        return Err(AppError::forbidden(
            "LICENSE_ADMIN_REQUIRED",
            None,
            "Hanya admin ruang kerja ini yang dapat mengganti token lisensi.",
        ));
    }

    let mut claims = crate::license::verify_for_creation(&state.config, token, chrono::Utc::now())?;
    let mut console_report = None;
    if let Some(claims) = claims.as_mut() {
        let client = crate::license::activation_client()?;
        let activation = crate::license::claim_activation_for(&state, &client, token).await?;
        crate::license::apply_activation(claims, &activation, kind, &name)?;
        console_report = activation.console;
    }

    let table = if kind == "FOUNDATION" {
        "core_foundations"
    } else {
        "core_institutions"
    };
    let mut tx = begin_system_tx(&state.pool).await?;
    // Table name is one of two constants above, never user input.
    sqlx::query(&format!(
        "UPDATE {table} SET edutren_license_token = $2, updated_at = NOW() WHERE id = $1"
    ))
    .bind(workspace_id)
    .bind(token)
    .execute(&mut *tx)
    .await?;
    crate::license::record_token(&mut tx, token, claims.as_ref(), &name).await?;
    if let Some(report) = console_report.as_ref() {
        crate::license::record_console_report(&mut tx, token, report, chrono::Utc::now()).await?;
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: (kind == "FOUNDATION").then_some(workspace_id),
            institution_id: (kind == "INSTITUTION").then_some(workspace_id),
            entity_table: table,
            entity_id: workspace_id,
            action: "LICENSE_TOKEN_REPLACED",
            before_state: None,
            // Only the hash: the token itself never goes into the audit log.
            after_state: Some(
                serde_json::json!({ "token_hash": crate::license::token_hash(token) }),
            ),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    crate::license_lock::invalidate();
    crate::branding::sync_in_background(&state);

    Ok(Json(ApiResponse::new(LicenseStatusDto {
        enforced: crate::license::enforced(&state.config),
        licenses: crate::license::status_items(&state.pool, chrono::Utc::now()).await?,
    })))
}

#[utoipa::path(
    get,
    path = "/api/v1/license-status",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<LicenseStatusDto>))
)]
pub async fn license_status(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<LicenseStatusDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    Ok(Json(ApiResponse::new(LicenseStatusDto {
        enforced: crate::license::enforced(&state.config),
        licenses: crate::license::status_items(&state.pool, chrono::Utc::now()).await?,
    })))
}

/// Valid operational capabilities follow the `capability` column pattern in the DB.
fn valid_capability(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_lowercase())
        && (2..=40).contains(&value.len())
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

fn normalize_capabilities(values: &[String]) -> Result<Vec<String>, AppError> {
    let mut capabilities: Vec<String> = values
        .iter()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .collect();
    capabilities.sort();
    capabilities.dedup();
    if let Some(invalid) = capabilities.iter().find(|value| !valid_capability(value)) {
        return Err(AppError::bad_request(
            "INVALID_CAPABILITY",
            format!("Kapabilitas lembaga tidak valid: {invalid}."),
        ));
    }
    Ok(capabilities)
}

/// The institution's own admin, the admin of its owning foundation, or a superadmin.
pub(super) async fn ensure_institution_admin(
    state: &AppState,
    auth: &AuthContext,
    institution_id: Uuid,
) -> Result<(), AppError> {
    require_roles(auth, ADMIN_ROLES)?;
    if auth.is_superadmin || auth.institution_id == Some(institution_id) {
        return Ok(());
    }
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_institutions
         WHERE id = $1 AND foundation_id = $2 AND deleted_at IS NULL)",
    )
    .bind(institution_id)
    .bind(auth.foundation_id)
    .fetch_one(&state.pool)
    .await?;
    if owned {
        return Ok(());
    }
    Err(AppError::forbidden(
        "INSTITUTION_ACCESS_DENIED",
        None,
        "Hanya admin lembaga ini atau admin yayasan pemiliknya yang dapat mengubah kapabilitas.",
    ))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/workspace-options", get(workspace_options))
        .route("/license-status", get(license_status))
        .route("/license-status/token", post(replace_license_token))
        .route("/license/inspect", post(inspect_license))
        .route(
            "/foundation/license-institutions",
            get(foundation_license_institutions),
        )
        .route("/institution-types", get(list_institution_types))
        .route(
            "/institutions/{institution_id}/capabilities",
            get(get_institution_capabilities).put(update_institution_capabilities),
        )
        .route("/foundations", post(create_foundation))
        .route(
            "/foundations/{foundation_id}/institutions",
            get(list_foundation_institutions),
        )
        .route("/institutions", post(create_institution))
        .route("/persons/lookup-nik", get(lookup_nik))
        .route("/persons/me", get(own_person))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InspectLicenseRequest {
    pub token: String,
}

/// Calls `edutren-website` `POST /v1/licenses/inspect` without binding an installation_id.
async fn fetch_console_inspection(
    state: &AppState,
    token: &str,
) -> Result<crate::license_console::ConsoleReport, AppError> {
    let activate_url = crate::license::activation_url(&state.config).ok_or_else(|| {
        AppError::service_unavailable(
            "LICENSE_SERVICE_UNAVAILABLE",
            "URL layanan lisensi Edutren belum dikonfigurasi.",
        )
    })?;
    let url = crate::license_console::inspect_url(&activate_url).ok_or_else(|| {
        AppError::service_unavailable(
            "LICENSE_SERVICE_UNAVAILABLE",
            "URL layanan lisensi Edutren tidak valid.",
        )
    })?;
    let client = crate::license::activation_client()?;
    let response = client
        .post(&url)
        .json(&serde_json::json!({ "token": token.trim() }))
        .send()
        .await
        .map_err(|err| {
            AppError::service_unavailable(
                "LICENSE_ACTIVATION_UNAVAILABLE",
                format!(
                    "Edutren tidak dapat dihubungi untuk memeriksa token lisensi ({}).",
                    err.without_url()
                ),
            )
        })?;
    let status = response.status();
    let body: serde_json::Value = response.json().await.map_err(|_| {
        AppError::service_unavailable(
            "LICENSE_ACTIVATION_BAD_RESPONSE",
            "Respons pemeriksaan lisensi dari Edutren tidak dapat dibaca.",
        )
    })?;
    if !status.is_success() {
        if let Some(code) = body
            .pointer("/error/code")
            .and_then(serde_json::Value::as_str)
        {
            return Err(crate::license_console::console_error(status, code));
        }
        return Err(AppError::forbidden(
            "LICENSE_ACTIVATION_REJECTED",
            None,
            "Token lisensi ditolak oleh Edutren.",
        ));
    }
    crate::license_console::parse_report(&body).ok_or_else(|| {
        AppError::service_unavailable(
            "LICENSE_ACTIVATION_BAD_RESPONSE",
            "Respons pemeriksaan lisensi dari Edutren tidak lengkap.",
        )
    })
}

#[derive(Debug, Serialize)]
pub struct InspectLicenseResponse {
    #[serde(flatten)]
    pub entity: crate::license_console::ConsoleEntity,
    pub development: bool,
}

/// `POST /api/v1/license/inspect`: prefill workspace setup data from a license token.
pub async fn inspect_license(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<InspectLicenseRequest>,
) -> Result<Json<ApiResponse<InspectLicenseResponse>>, AppError> {
    if !auth.is_superadmin && auth.ctx_type.is_some() {
        crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    }
    let token = req.token.trim();
    if token.len() < 8 {
        return Err(AppError::bad_request(
            "EDUTREN_TOKEN_REQUIRED",
            "Token lisensi dari Edutren wajib diisi.",
        ));
    }
    let _ = crate::license::verify_for_creation(&state.config, token, chrono::Utc::now())?;
    let report = fetch_console_inspection(&state, token).await?;
    let development = report.is_development();
    let entity = report.entity.ok_or_else(|| {
        AppError::service_unavailable(
            "LICENSE_ACTIVATION_BAD_RESPONSE",
            "Data yayasan/lembaga tidak ditemukan pada respons lisensi Edutren.",
        )
    })?;
    Ok(Json(ApiResponse::new(InspectLicenseResponse {
        entity,
        development,
    })))
}

/// Institution registered on the Edutren dashboard, with the values this installation would use.
#[derive(Debug, Serialize)]
pub struct LicenseInstitutionDto {
    #[serde(flatten)]
    pub institution: crate::license_console::ConsoleChildInstitution,
    #[serde(flatten)]
    pub kind: crate::license_console::InstitutionKind,
    /// The code already exists as an institution in this installation.
    pub added: bool,
}

/// `GET /api/v1/foundation/license-institutions`: list institutions registered under
/// the active foundation on `edutren-website`.
pub async fn foundation_license_institutions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<LicenseInstitutionDto>>>, AppError> {
    if auth.ctx_type != Some(crate::middleware::ContextScopeType::Foundation) {
        return Err(AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            None,
            "Fitur ini hanya tersedia dalam konteks yayasan.",
        ));
    }
    if !auth.is_superadmin {
        crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
    }
    let Some(foundation_id) = auth.foundation_id else {
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let mut tx = begin_system_tx(&state.pool).await?;
    let token: Option<String> = sqlx::query_scalar(
        "SELECT edutren_license_token FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let used_codes: Vec<String> = sqlx::query_scalar(
        "SELECT upper(code) FROM core_institutions WHERE foundation_id = $1 AND deleted_at IS NULL",
    )
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(token) = token.filter(|t| !t.trim().is_empty()) else {
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let report = fetch_console_inspection(&state, &token).await?;
    let list = report
        .entity
        .map(|entity| entity.institutions)
        .unwrap_or_default()
        .into_iter()
        .map(|institution| LicenseInstitutionDto {
            kind: institution.platform_kind(),
            added: institution
                .code
                .as_deref()
                .is_some_and(|code| used_codes.contains(&code.trim().to_uppercase())),
            institution,
        })
        .collect();
    Ok(Json(ApiResponse::new(list)))
}

/// Records the creating admin user in `m_employees.mod_employees` so the first
/// admin is tracked as an employee from the start (idempotent by `(scope_id, nik)`).
pub(crate) async fn ensure_admin_employee(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    user_id: Uuid,
    position: &str,
    workspace_name: &str,
) -> Result<(), AppError> {
    let employees_enabled: bool = sqlx::query_scalar(
        "SELECT to_regclass('m_employees.mod_employees') IS NOT NULL
            AND EXISTS (
                SELECT 1 FROM core_workspace_modules
                WHERE scope_type = $1 AND scope_id = $2
                  AND module_code = 'employees' AND is_enabled = TRUE
            )",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    if !employees_enabled {
        return Ok(());
    }
    type AdminUserRow = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<Uuid>,
    );
    let row: Option<AdminUserRow> = sqlx::query_as(
        "SELECT full_name, nik, email::text, phone, person_id FROM core_users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((full_name, nik, email, phone, person_id)) = row else {
        return Ok(());
    };
    let Some(nik) = nik.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) else {
        return Ok(());
    };
    let email = email.map(|e| e.chars().take(160).collect::<String>());
    let birth_date = if let Some(pid) = person_id {
        sqlx::query_scalar::<_, chrono::NaiveDate>(
            "SELECT birth_date FROM core_persons WHERE id = $1",
        )
        .bind(pid)
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(1990, 1, 1).expect("valid date"))
    } else {
        chrono::NaiveDate::from_ymd_opt(1990, 1, 1).expect("valid date")
    };
    let employee_class = if scope_type == "FOUNDATION" {
        "YAYASAN"
    } else {
        "SATUAN_PENDIDIKAN"
    };
    sqlx::query(
        r#"
        INSERT INTO m_employees.mod_employees (
            id, scope_type, scope_id, nik, full_name, birth_date, position,
            email, phone, status, person_id, gtk_type, workforce_category, employee_class,
            satminkal_type, satminkal_id, satminkal_name
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'ACTIVE', $10, 'TENDIK', 'TENAGA_KEPENDIDIKAN', $11, $2, $3, $12)
        ON CONFLICT (scope_id, nik) DO NOTHING
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type)
    .bind(scope_id)
    .bind(&nik)
    .bind(&full_name)
    .bind(birth_date)
    .bind(position)
    .bind(email)
    .bind(phone)
    .bind(person_id)
    .bind(employee_class)
    .bind(workspace_name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Ensures every active `FOUNDATION_ADMIN` / `INSTITUTION_ADMIN` user in a workspace
/// has a matching `m_employees.mod_employees` row once the `employees` module is enabled.
/// Runs inside a system transaction (`begin_system_tx`) because it reads memberships and users.
pub(crate) async fn ensure_workspace_admin_employees(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(), AppError> {
    let (workspace_name, role_code, position): (Option<String>, &str, &str) = match scope_type {
        "FOUNDATION" => (
            sqlx::query_scalar(
                "SELECT name FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&mut **tx)
            .await?,
            "FOUNDATION_ADMIN",
            "Admin Yayasan",
        ),
        "INSTITUTION" => (
            sqlx::query_scalar(
                "SELECT name FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&mut **tx)
            .await?,
            "INSTITUTION_ADMIN",
            "Admin Lembaga",
        ),
        _ => return Ok(()),
    };
    let Some(workspace_name) = workspace_name else {
        return Ok(());
    };
    let admin_user_ids: Vec<Uuid> = if scope_type == "FOUNDATION" {
        sqlx::query_scalar(
            "SELECT DISTINCT m.user_id
             FROM core_context_memberships m
             JOIN core_users u ON u.id = m.user_id
             WHERE m.scope_type = 'FOUNDATION'
               AND m.foundation_id = $1
               AND m.role_code = $2
               AND m.is_active = TRUE
               AND u.is_active = TRUE
               AND u.nik IS NOT NULL AND btrim(u.nik) <> ''",
        )
        .bind(scope_id)
        .bind(role_code)
        .fetch_all(&mut **tx)
        .await?
    } else {
        sqlx::query_scalar(
            "SELECT DISTINCT m.user_id
             FROM core_context_memberships m
             JOIN core_users u ON u.id = m.user_id
             WHERE m.scope_type = 'INSTITUTION'
               AND m.institution_id = $1
               AND m.role_code = $2
               AND m.is_active = TRUE
               AND u.is_active = TRUE
               AND u.nik IS NOT NULL AND btrim(u.nik) <> ''",
        )
        .bind(scope_id)
        .bind(role_code)
        .fetch_all(&mut **tx)
        .await?
    };
    for user_id in admin_user_ids {
        ensure_admin_employee(tx, scope_type, scope_id, user_id, position, &workspace_name).await?;
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/foundations",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = CreateFoundationRequest,
    responses((status = 201, body = ApiResponse<FoundationDto>))
)]
pub async fn create_foundation(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateFoundationRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<FoundationDto>>), AppError> {
    let foundation_id = Uuid::now_v7();
    let code = req.code.trim().to_uppercase();
    let edutren_token = req.edutren_token.as_deref().map(str::trim).unwrap_or("");
    if edutren_token.len() < 8 {
        return Err(AppError::bad_request(
            "EDUTREN_TOKEN_REQUIRED",
            "Token dari Edutren wajib diisi untuk membuat Yayasan.",
        ));
    }
    // Offline verification of the license signature when the public key is set.
    let mut license_claims =
        crate::license::verify_for_creation(&state.config, edutren_token, chrono::Utc::now())?;
    // Bind the token to this server's IP before the workspace is created. A token
    // already used on another IP is rejected here, not after data comes in.
    let mut console_report = None;
    if let Some(claims) = license_claims.as_mut() {
        let client = crate::license::activation_client()?;
        let activation =
            crate::license::claim_activation_for(&state, &client, edutren_token).await?;
        // Console token: the organization name and type come from the activation response;
        // an institution token may not be used to create a Foundation.
        crate::license::apply_activation(claims, &activation, "FOUNDATION", req.name.trim())?;
        console_report = activation.console;
    }
    let is_dev = console_report.as_ref().is_some_and(|r| r.is_development());
    if req.use_dummy_data == Some(true) && !is_dev {
        return Err(crate::dev_seed::dev_license_required_error());
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(WORKSPACE_CREATION_LOCK)
        .execute(&mut *tx)
        .await?;
    let (foundations, standalone) = workspace_counts(&mut *tx).await?;
    if let Some(err) = foundation_creation_error(foundations, standalone) {
        return Err(err);
    }
    sqlx::query(
        r#"
        INSERT INTO core_foundations (
            id, code, name, legal_deed_no, npwp, address, edutren_license_token
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(foundation_id)
    .bind(&code)
    .bind(req.name.trim())
    .bind(&req.legal_deed_no)
    .bind(&req.npwp)
    .bind(&req.address)
    .bind(edutren_token)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return AppError::conflict(
                "FOUNDATION_CODE_EXISTS",
                None,
                "Kode Yayasan sudah digunakan.",
            );
        }
        AppError::Database(err)
    })?;
    crate::license::record_token(
        &mut tx,
        edutren_token,
        license_claims.as_ref(),
        req.name.trim(),
    )
    .await?;
    if let Some(report) = console_report.as_ref() {
        crate::license::record_console_report(&mut tx, edutren_token, report, chrono::Utc::now())
            .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO core_context_memberships (id, user_id, scope_type, foundation_id, role_code)
        VALUES ($1, $2, 'FOUNDATION', $3, 'FOUNDATION_ADMIN')
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(foundation_id)
    .execute(&mut *tx)
    .await?;

    ensure_admin_employee(
        &mut tx,
        "FOUNDATION",
        foundation_id,
        auth.user_id,
        "Admin Yayasan",
        req.name.trim(),
    )
    .await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(foundation_id),
            institution_id: None,
            entity_table: "core_foundations",
            entity_id: foundation_id,
            action: "CREATE",
            before_state: None,
            after_state: None,
            ip_address: None,
        },
    )
    .await?;

    tx.commit().await?;
    crate::branding::sync_in_background(&state);

    if req.use_dummy_data == Some(true) && is_dev {
        crate::dev_seed::seed_workspace(
            &state,
            crate::registry::ScopeType::Foundation,
            foundation_id,
            None,
            auth.user_id,
        )
        .await?;
    }

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(FoundationDto {
            id: foundation_id,
            code,
            name: req.name.trim().to_string(),
        })),
    ))
}

/// Finds the institution with this unique code under the Foundation on the Edutren dashboard.
///
/// `None` when the installation runs without signed licenses, so there is no dashboard to ask.
/// An unknown code is an error: institutions are registered on the dashboard first.
async fn registered_institution(
    state: &AppState,
    foundation_id: Uuid,
    code: &str,
) -> Result<Option<crate::license_console::ConsoleChildInstitution>, AppError> {
    if !console_configured(state) {
        return Ok(None);
    }
    let mut tx = begin_system_tx(&state.pool).await?;
    let token: Option<String> = sqlx::query_scalar(
        "SELECT edutren_license_token FROM core_foundations WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    tx.commit().await?;
    let Some(token) = token.filter(|t| !t.trim().is_empty()) else {
        return Ok(None);
    };
    let report = fetch_console_inspection(state, &token).await?;
    report
        .entity
        .map(|entity| entity.institutions)
        .unwrap_or_default()
        .into_iter()
        .find(|item| {
            item.code
                .as_deref()
                .is_some_and(|c| c.trim().eq_ignore_ascii_case(code.trim()))
        })
        .map(Some)
        .ok_or_else(|| {
            AppError::forbidden(
                "INSTITUTION_NOT_REGISTERED_ON_CONSOLE",
                None,
                "Kode unik ini tidak ditemukan di bawah Yayasan Anda pada dashboard Edutren. Periksa kodenya, atau daftarkan lembaga itu di dashboard terlebih dahulu.",
            )
        })
}

/// The dashboard decides the official name. The type and registration numbers are taken from
/// it unless the request sets them.
fn apply_registered_institution(
    req: &mut CreateInstitutionRequest,
    registered: crate::license_console::ConsoleChildInstitution,
) {
    let kind = registered.platform_kind();
    if req.category.trim().is_empty() {
        req.category = kind.category.to_string();
    }
    if req.sub_type.is_none() && req.category.trim().eq_ignore_ascii_case(kind.category) {
        req.sub_type = kind.sub_type.map(str::to_string);
    }
    for (field, number_kind) in [
        (&mut req.npsn, "npsn"),
        (&mut req.nsm, "nsm"),
        (&mut req.nspp, "nspp"),
        (&mut req.nsmd, "nsmd"),
        (&mut req.reg_number, "pt_code"),
    ] {
        if field.as_deref().is_none_or(|v| v.trim().is_empty()) {
            *field = registered.number_of(number_kind);
        }
    }
    req.name = registered.name;
}

#[utoipa::path(
    post,
    path = "/api/v1/institutions",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = CreateInstitutionRequest,
    responses((status = 201, body = ApiResponse<InstitutionDto>))
)]
pub async fn create_institution(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(mut req): Json<CreateInstitutionRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<InstitutionDto>>), AppError> {
    if let Some(foundation_id) = auth.foundation_id {
        if !auth.is_superadmin {
            if auth.ctx_type != Some(crate::middleware::ContextScopeType::Foundation) {
                return Err(AppError::forbidden(
                    "FOUNDATION_CONTEXT_REQUIRED",
                    None,
                    "Lembaga hanya dapat ditambahkan dari ruang kerja yayasan.",
                ));
            }
            crate::permissions::require_permission(&auth, crate::permissions::Permission::Manage)?;
        }
        if let Some(registered) = registered_institution(&state, foundation_id, &req.code).await? {
            apply_registered_institution(&mut req, registered);
        }
    }
    if req.name.trim().is_empty() {
        return Err(AppError::bad_request(
            "INSTITUTION_NAME_REQUIRED",
            "Nama lembaga wajib diisi.",
        ));
    }
    let category = req.category.trim().to_uppercase();
    if !matches!(
        category.as_str(),
        "FORMAL" | "PESANTREN" | "DINIYAH" | "NON_FORMAL" | "HIGHER_ED"
    ) {
        return Err(AppError::bad_request(
            "INVALID_INSTITUTION_CATEGORY",
            "Kategori lembaga harus salah satu: FORMAL, PESANTREN, DINIYAH, NON_FORMAL, HIGHER_ED.",
        ));
    }

    // Controlled institution type, must belong to the chosen category.
    let sub_type = req
        .sub_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_uppercase);
    if let Some(value) = sub_type.as_deref() {
        let known_category: Option<String> =
            sqlx::query_scalar("SELECT category FROM core_institution_types WHERE code = $1")
                .bind(value)
                .fetch_optional(&state.pool)
                .await?;
        if known_category.as_deref() != Some(category.as_str()) {
            return Err(AppError::bad_request(
                "INVALID_INSTITUTION_TYPE",
                "Jenis lembaga tidak dikenal untuk kategori yang dipilih.",
            ));
        }
    }

    // Operational capabilities (feature flags, not institution types).
    let capabilities = normalize_capabilities(&req.capabilities)?;

    let diniyah_type = if category == "DINIYAH" {
        let dt = req
            .diniyah_type
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_uppercase();
        if !matches!(dt.as_str(), "PDF" | "MDT" | "SPM") {
            return Err(AppError::bad_request(
                "INVALID_DINIYAH_TYPE",
                "Jenis diniyah wajib dipilih: PDF, MDT, atau SPM.",
            ));
        }
        Some(dt)
    } else {
        None
    };

    let calendar = req
        .calendar
        .as_deref()
        .map(|c| c.trim().to_uppercase())
        .unwrap_or_else(|| {
            if matches!(category.as_str(), "PESANTREN" | "DINIYAH") {
                "HIJRI".to_string()
            } else {
                "MASEHI".to_string()
            }
        });
    if !matches!(calendar.as_str(), "MASEHI" | "HIJRI") {
        return Err(AppError::bad_request(
            "INVALID_CALENDAR",
            "Kalender lembaga harus MASEHI atau HIJRI.",
        ));
    }

    if auth.foundation_id.is_none() {
        let (foundations, standalone) = workspace_counts(&state.pool).await?;
        if let Some(err) = standalone_institution_error(foundations, standalone) {
            return Err(err);
        }
    }

    // One installation = one workspace (K-67): institutions in a Foundation installation are always
    // MANAGED (their data is bound to the Foundation); an institution installation holds one
    // STANDALONE institution that must carry an Edutren license token.
    let (foundation_id, governance_mode) = match auth.foundation_id {
        Some(fid) => (Some(fid), "MANAGED".to_string()),
        None => (None, "STANDALONE".to_string()),
    };
    let standalone = foundation_id.is_none();
    let mut console_report = None;
    let edutren_token = req
        .edutren_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let (edutren_token, license_claims) = if standalone {
        let Some(token) = edutren_token else {
            return Err(AppError::bad_request(
                "WORKSPACE_TOKEN_REQUIRED",
                "Lembaga mandiri wajib mengisi token lisensi dari Edutren.",
            ));
        };
        if token.len() < 8 {
            return Err(AppError::bad_request(
                "EDUTREN_TOKEN_INVALID",
                "Token dari Edutren tidak valid.",
            ));
        }
        let mut claims =
            crate::license::verify_for_creation(&state.config, token, chrono::Utc::now())?;
        if let Some(claims) = claims.as_mut() {
            let client = crate::license::activation_client()?;
            let activation = crate::license::claim_activation_for(&state, &client, token).await?;
            // Console token: a foundation token may not be used to create a standalone institution.
            crate::license::apply_activation(claims, &activation, "INSTITUTION", req.name.trim())?;
            console_report = activation.console;
        }
        (Some(token), claims)
    } else {
        (None, None)
    };

    let institution_id = Uuid::now_v7();
    let is_dev = if standalone {
        console_report.as_ref().is_some_and(|r| r.is_development())
    } else if let Some(fid) = foundation_id {
        crate::dev_seed::is_workspace_development(
            &state,
            crate::registry::ScopeType::Foundation,
            fid,
        )
        .await?
    } else {
        false
    };
    if req.use_dummy_data == Some(true) && !is_dev {
        return Err(crate::dev_seed::dev_license_required_error());
    }
    let code = req.code.trim().to_uppercase();
    let timezone = req.timezone.unwrap_or_else(|| "Asia/Jakarta".to_string());

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(WORKSPACE_CREATION_LOCK)
        .execute(&mut *tx)
        .await?;
    if standalone {
        let (foundations, standalone_count) = workspace_counts(&mut *tx).await?;
        if let Some(err) = standalone_institution_error(foundations, standalone_count) {
            return Err(err);
        }
    }
    let parent_institution_id = if category == "DINIYAH" {
        if matches!(diniyah_type.as_deref(), Some("PDF" | "SPM")) {
            let pid = req.parent_institution_id.ok_or_else(|| {
                AppError::bad_request(
                    "PESANTREN_PARENT_REQUIRED",
                    "PDF dan SPM wajib berada di bawah pondok pesantren.",
                )
            })?;
            let is_pesantren: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM core_institutions WHERE id = $1 AND category = 'PESANTREN' AND deleted_at IS NULL)",
            )
            .bind(pid)
            .fetch_one(&mut *tx)
            .await?;
            if !is_pesantren {
                return Err(AppError::bad_request(
                    "PESANTREN_PARENT_REQUIRED",
                    "Lembaga induk PDF/SPM harus berkategori PESANTREN.",
                ));
            }
            Some(pid)
        } else {
            req.parent_institution_id
        }
    } else {
        None
    };

    let clean_ident = |val: &Option<String>| {
        val.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_uppercase)
    };
    let npsn = clean_ident(&req.npsn);
    let nsm = clean_ident(&req.nsm);
    let nspp = clean_ident(&req.nspp);
    let nsmd = clean_ident(&req.nsmd);

    sqlx::query(
        r#"
        INSERT INTO core_institutions (
            id, foundation_id, governance_mode, category, sub_type, reg_number, code, name,
            timezone, edutren_license_token,
            npsn, nsm, nspp, nsmd, diniyah_type, parent_institution_id, calendar
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
        "#,
    )
    .bind(institution_id)
    .bind(foundation_id)
    .bind(&governance_mode)
    .bind(&category)
    .bind(&sub_type)
    .bind(&req.reg_number)
    .bind(&code)
    .bind(req.name.trim())
    .bind(&timezone)
    .bind(edutren_token)
    .bind(&npsn)
    .bind(&nsm)
    .bind(&nspp)
    .bind(&nsmd)
    .bind(&diniyah_type)
    .bind(parent_institution_id)
    .bind(&calendar)
    .execute(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.is_unique_violation()
        {
            return AppError::conflict(
                "INSTITUTION_CODE_EXISTS",
                None,
                "Kode Lembaga sudah digunakan.",
            );
        }
        AppError::Database(err)
    })?;
    if let Some(token) = edutren_token {
        crate::license::record_token(&mut tx, token, license_claims.as_ref(), req.name.trim())
            .await?;
        if let Some(report) = console_report.as_ref() {
            crate::license::record_console_report(&mut tx, token, report, chrono::Utc::now())
                .await?;
        }
    }

    sqlx::query(
        r#"
        INSERT INTO core_context_memberships (
            id, user_id, scope_type, foundation_id, institution_id, role_code
        )
        VALUES ($1, $2, 'INSTITUTION', $3, $4, 'INSTITUTION_ADMIN')
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(foundation_id)
    .bind(institution_id)
    .execute(&mut *tx)
    .await?;

    for capability in &capabilities {
        sqlx::query(
            "INSERT INTO core_institution_capabilities (id, scope_type, scope_id, capability)
             VALUES ($1, 'INSTITUTION', $2, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(institution_id)
        .bind(capability)
        .execute(&mut *tx)
        .await?;
    }

    // K-56: a new institution's modules follow the Foundation's modules, filtered by the
    // institution type fit rules (category, form, capabilities).
    if let Some(fid) = foundation_id {
        let facts = edutren_shared::WorkspaceFacts {
            scope: "institution".to_string(),
            category: Some(category.clone()),
            institution_type: sub_type.clone(),
            capabilities: capabilities.clone(),
        };
        state
            .modules
            .inherit_from_foundation(&mut tx, institution_id, fid, &facts, auth.user_id)
            .await?;
    }

    ensure_admin_employee(
        &mut tx,
        "INSTITUTION",
        institution_id,
        auth.user_id,
        "Admin Lembaga",
        req.name.trim(),
    )
    .await?;

    tx.commit().await?;
    crate::branding::sync_in_background(&state);

    if req.use_dummy_data == Some(true) && is_dev {
        crate::dev_seed::seed_workspace(
            &state,
            crate::registry::ScopeType::Institution,
            institution_id,
            Some(&category),
            auth.user_id,
        )
        .await?;
    }

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(InstitutionDto {
            id: institution_id,
            foundation_id,
            governance_mode,
            category,
            sub_type,
            npsn,
            nsm,
            nspp,
            nsmd,
            diniyah_type,
            parent_institution_id,
            calendar,
            code,
            name: req.name.trim().to_string(),
            timezone,
        })),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/foundations/{foundation_id}/institutions",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<InstitutionDto>>))
)]
pub async fn list_foundation_institutions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(foundation_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<InstitutionDto>>>, AppError> {
    if auth.foundation_id != Some(foundation_id) {
        return Err(AppError::forbidden(
            "FOUNDATION_ACCESS_DENIED",
            Some("NFR-SEC-01"),
            "Anda tidak berhak melihat daftar unit Yayasan ini.",
        ));
    }

    let rows = sqlx::query(
        r#"
        SELECT id, foundation_id, governance_mode, category, sub_type,
               npsn, nsm, nspp, nsmd, diniyah_type, parent_institution_id, calendar,
               code, name, timezone
        FROM core_institutions
        WHERE foundation_id = $1 AND deleted_at IS NULL
        ORDER BY id ASC
        "#,
    )
    .bind(foundation_id)
    .fetch_all(&state.pool)
    .await?;

    let list = rows
        .into_iter()
        .map(|r| InstitutionDto {
            id: r.get("id"),
            foundation_id: r.get("foundation_id"),
            governance_mode: r.get("governance_mode"),
            category: r.get("category"),
            sub_type: r.get("sub_type"),
            npsn: r.get("npsn"),
            nsm: r.get("nsm"),
            nspp: r.get("nspp"),
            nsmd: r.get("nsmd"),
            diniyah_type: r.get("diniyah_type"),
            parent_institution_id: r.get("parent_institution_id"),
            calendar: r.get("calendar"),
            code: r.get("code"),
            name: r.get("name"),
            timezone: r.get("timezone"),
        })
        .collect();

    Ok(Json(ApiResponse::new(list)))
}

#[utoipa::path(
    get,
    path = "/api/v1/persons/lookup-nik",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Option<PersonLookupDto>>))
)]
pub async fn lookup_nik(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<LookupNikQuery>,
) -> Result<Json<ApiResponse<Option<PersonLookupDto>>>, AppError> {
    // Whoever enters people may look anyone up; others only find themselves.
    let enters_people = auth.is_superadmin
        || [
            Permission::Manage,
            Permission::HrWrite,
            Permission::AcademicWrite,
        ]
        .into_iter()
        .any(|permission| auth_grants(&auth, permission));
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        r#"
        SELECT id, nik, full_name, birth_place, birth_date, gender
        FROM core_persons p
        WHERE nik = $1 AND deleted_at IS NULL
          AND ($2 OR EXISTS (SELECT 1 FROM core_users u WHERE u.id = $3 AND u.person_id = p.id))
        LIMIT 1
        "#,
    )
    .bind(query.nik.trim())
    .bind(enters_people)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(row.map(person_dto))))
}

/// The person this account belongs to; `null` when the admin has not linked one yet.
#[utoipa::path(
    get,
    path = "/api/v1/persons/me",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Option<PersonLookupDto>>))
)]
pub async fn own_person(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Option<PersonLookupDto>>>, AppError> {
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        "SELECT p.id, p.nik, p.full_name, p.birth_place, p.birth_date, p.gender
         FROM core_users u JOIN core_persons p ON p.id = u.person_id AND p.deleted_at IS NULL
         WHERE u.id = $1",
    )
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row.map(person_dto))))
}

fn person_dto(r: sqlx::postgres::PgRow) -> PersonLookupDto {
    PersonLookupDto {
        id: r.get("id"),
        nik: r.get("nik"),
        full_name: r.get("full_name"),
        birth_place: r.get("birth_place"),
        birth_date: r.get("birth_date"),
        gender: r.get("gender"),
    }
}

#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
pub struct InstitutionTypeDto {
    /// Kode terkontrol (`SD`, `SMA`, `PONDOK_MODERN`, `UNIVERSITAS`, ...).
    pub code: String,
    pub category: String,
    pub label: String,
}

/// Institution type vocabulary for onboarding (not hard-coded in the UI).
#[utoipa::path(
    get,
    path = "/api/v1/institution-types",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<InstitutionTypeDto>>))
)]
pub async fn list_institution_types(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<InstitutionTypeDto>>>, AppError> {
    let rows = sqlx::query_as::<_, InstitutionTypeDto>(
        "SELECT code, category, label FROM core_institution_types ORDER BY sort, code",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstitutionCapabilitiesDto {
    /// Jenis lembaga terkontrol (`core_institutions.sub_type`).
    pub institution_type: Option<String>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateCapabilitiesRequest {
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/institutions/{institution_id}/capabilities",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<InstitutionCapabilitiesDto>))
)]
pub async fn get_institution_capabilities(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(institution_id): Path<Uuid>,
) -> Result<Json<ApiResponse<InstitutionCapabilitiesDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, Some(institution_id)).await?;
    let institution_type: Option<String> = sqlx::query_scalar(
        "SELECT sub_type FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let capabilities: Vec<String> = sqlx::query_scalar(
        "SELECT capability FROM core_institution_capabilities
         WHERE scope_type = 'INSTITUTION' AND scope_id = $1
         ORDER BY capability",
    )
    .bind(institution_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(InstitutionCapabilitiesDto {
        institution_type,
        capabilities,
    })))
}

#[utoipa::path(
    put,
    path = "/api/v1/institutions/{institution_id}/capabilities",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = UpdateCapabilitiesRequest,
    responses((status = 200, body = ApiResponse<InstitutionCapabilitiesDto>))
)]
pub async fn update_institution_capabilities(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(institution_id): Path<Uuid>,
    Json(req): Json<UpdateCapabilitiesRequest>,
) -> Result<Json<ApiResponse<InstitutionCapabilitiesDto>>, AppError> {
    ensure_institution_admin(&state, &auth, institution_id).await?;
    let capabilities = normalize_capabilities(&req.capabilities)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, Some(institution_id)).await?;

    sqlx::query(
        "DELETE FROM core_institution_capabilities
         WHERE scope_type = 'INSTITUTION' AND scope_id = $1",
    )
    .bind(institution_id)
    .execute(&mut *tx)
    .await?;
    for capability in &capabilities {
        sqlx::query(
            "INSERT INTO core_institution_capabilities (id, scope_type, scope_id, capability)
             VALUES ($1, 'INSTITUTION', $2, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(institution_id)
        .bind(capability)
        .execute(&mut *tx)
        .await?;
    }

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: Some(institution_id),
            entity_table: "core_institution_capabilities",
            entity_id: institution_id,
            action: "CAPABILITIES_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "capabilities": capabilities })),
            ip_address: None,
        },
    )
    .await?;

    let institution_type: Option<String> = sqlx::query_scalar(
        "SELECT sub_type FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    tx.commit().await?;

    Ok(Json(ApiResponse::new(InstitutionCapabilitiesDto {
        institution_type,
        capabilities,
    })))
}

#[cfg(test)]
mod tests {
    use super::console_origin;

    #[test]
    fn origin_console_dari_url_verify() {
        assert_eq!(
            console_origin("https://console.contoh.id/api/v1/licenses/verify").as_deref(),
            Some("https://console.contoh.id")
        );
        assert_eq!(
            console_origin("http://127.0.0.1:4100/api/v1/licenses/verify/").as_deref(),
            Some("http://127.0.0.1:4100")
        );
        assert_eq!(console_origin("bukan-url"), None);
        assert_eq!(console_origin(""), None);
    }
}

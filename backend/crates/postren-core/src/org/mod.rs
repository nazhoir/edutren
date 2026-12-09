use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use postren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFoundationRequest {
    pub code: String,
    pub name: String,
    pub legal_deed_no: Option<String>,
    pub npwp: Option<String>,
    pub address: Option<String>,
    /// Token lisensi dari Postren; wajib saat membuat Yayasan.
    pub postren_token: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoundationDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub subscription_tier: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateInstitutionRequest {
    pub code: String,
    pub name: String,
    /// FORMAL | PESANTREN | NON_FORMAL | HIGHER_ED
    pub category: String,
    pub sub_type: Option<String>,
    pub reg_number: Option<String>,
    /// Optional: if created under an active Foundation, specify MANAGED or AFFILIATED
    pub governance_mode: Option<String>,
    pub timezone: Option<String>,
    /// Lembaga mandiri: isi salah satu dari token Postren atau token integrasi Yayasan.
    pub postren_token: Option<String>,
    pub yayasan_token: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstitutionDto {
    pub id: Uuid,
    pub foundation_id: Option<Uuid>,
    pub governance_mode: String,
    pub category: String,
    pub sub_type: Option<String>,
    pub code: String,
    pub name: String,
    pub timezone: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct IntegrationTokenRequest {
    /// Alamat publik instance Yayasan ini (mis. `https://yayasan.example`).
    pub public_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IntegrationTokenResponse {
    pub foundation_code: String,
    /// Satu kesatuan: `pyr_<alamat-yayasan>|<rahasia>`.
    pub token: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyIntegrationRequest {
    pub token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VerifiedFoundationDto {
    pub foundation_code: String,
    pub foundation_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InviteOrgLinkRequest {
    pub institution_code: String,
    /// MANAGED | AFFILIATED
    pub proposed_mode: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RespondOrgLinkRequest {
    pub accept: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OrgLinkDto {
    pub id: Uuid,
    pub foundation_id: Uuid,
    pub institution_id: Uuid,
    pub proposed_mode: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct OrgPolicyRequest {
    pub sharing_policy: serde_json::Value,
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
    pub birth_place: String,
    pub birth_date: chrono::NaiveDate,
    pub gender: String,
}

const INTEGRATION_TOKEN_PREFIX: &str = "pyr_";

fn hash_secret(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn normalize_public_url(candidate: &str) -> Result<String, AppError> {
    let url = candidate.trim().trim_end_matches('/');
    let valid = (url.starts_with("http://") || url.starts_with("https://"))
        && url.len() <= 300
        && !url.chars().any(char::is_whitespace);
    if !valid {
        return Err(AppError::bad_request(
            "PUBLIC_URL_INVALID",
            "Alamat publik instance harus diawali http:// atau https:// tanpa spasi.",
        ));
    }
    Ok(url.to_string())
}

fn base_url_from_headers(headers: &HeaderMap) -> Option<String> {
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())?;
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("http");
    Some(format!("{proto}://{host}"))
}

struct YayasanLink {
    base_url: String,
    code: String,
    name: String,
}

/// Verifikasi token integrasi ke instance Yayasan pemiliknya (online).
/// shortcut: alamat diambil dari token yang diisi admin, jadi admin tepercaya bisa
/// mengarahkannya ke host internal (SSRF); tambahkan allowlist host bila alur ini
/// dibuka untuk pengguna non-admin.
async fn verify_yayasan_token(raw: &str) -> Result<YayasanLink, AppError> {
    let rest = raw
        .trim()
        .strip_prefix(INTEGRATION_TOKEN_PREFIX)
        .ok_or_else(|| {
            AppError::bad_request(
                "YAYASAN_TOKEN_INVALID",
                "Format token integrasi Yayasan tidak dikenali.",
            )
        })?;
    let (url_part, secret) = rest.split_once('|').ok_or_else(|| {
        AppError::bad_request(
            "YAYASAN_TOKEN_INVALID",
            "Token integrasi Yayasan harus berformat pyr_<alamat-yayasan>|<rahasia>.",
        )
    })?;
    let secret = secret.trim();
    if secret.len() < 32 {
        return Err(AppError::bad_request(
            "YAYASAN_TOKEN_INVALID",
            "Rahasia token integrasi Yayasan tidak valid.",
        ));
    }
    let base_url = normalize_public_url(url_part)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|err| AppError::Internal(format!("HTTP client failed: {err}")))?;
    let response = client
        .post(format!(
            "{base_url}/api/v1/public/foundation-integration/verify"
        ))
        .json(&serde_json::json!({ "token": secret }))
        .send()
        .await
        .map_err(|_| {
            AppError::bad_request(
                "YAYASAN_UNREACHABLE",
                "Instance Yayasan tidak dapat dihubungi. Periksa alamat pada token integrasi.",
            )
        })?;
    if !response.status().is_success() {
        return Err(AppError::bad_request(
            "YAYASAN_TOKEN_INVALID",
            "Token integrasi Yayasan ditolak oleh instance Yayasan.",
        ));
    }
    let body: serde_json::Value = response.json().await.map_err(|_| {
        AppError::bad_request(
            "YAYASAN_RESPONSE_INVALID",
            "Balasan instance Yayasan tidak dikenali.",
        )
    })?;
    let data = body.get("data");
    let code = data
        .and_then(|d| d.get("foundation_code"))
        .and_then(|v| v.as_str());
    let name = data
        .and_then(|d| d.get("foundation_name"))
        .and_then(|v| v.as_str());
    match (code, name) {
        (Some(code), Some(name)) => Ok(YayasanLink {
            base_url,
            code: code.to_string(),
            name: name.to_string(),
        }),
        _ => Err(AppError::bad_request(
            "YAYASAN_RESPONSE_INVALID",
            "Balasan instance Yayasan tidak memuat identitas yayasan.",
        )),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/foundations", post(create_foundation))
        .route(
            "/foundations/{foundation_id}/institutions",
            get(list_foundation_institutions),
        )
        .route(
            "/foundations/{foundation_id}/integration-token",
            post(create_integration_token),
        )
        .route("/institutions", post(create_institution))
        .route("/organization-links/invite", post(invite_link))
        .route("/organization-links/{link_id}/respond", post(respond_link))
        .route(
            "/organization-links/{link_id}/policy",
            axum::routing::patch(update_policy),
        )
        .route("/organization-links/{link_id}/detach", post(detach_link))
        .route("/persons/lookup-nik", get(lookup_nik))
}

/// Dipasang tanpa `module_guard`: dipanggil instance lembaga lain saat onboarding.
pub fn public_router() -> Router<AppState> {
    Router::new().route("/foundation-integration/verify", post(verify_integration))
}

#[utoipa::path(
    post,
    path = "/api/v1/foundations/{foundation_id}/integration-token",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = IntegrationTokenRequest,
    responses((status = 200, body = ApiResponse<IntegrationTokenResponse>))
)]
pub async fn create_integration_token(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(foundation_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<IntegrationTokenRequest>,
) -> Result<Json<ApiResponse<IntegrationTokenResponse>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    if !auth.is_superadmin && auth.foundation_id != Some(foundation_id) {
        return Err(AppError::forbidden(
            "FOUNDATION_ACCESS_DENIED",
            Some("NFR-SEC-01"),
            "Anda tidak berhak membuat token integrasi Yayasan ini.",
        ));
    }

    let base_url = match req
        .public_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        Some(url) => normalize_public_url(url)?,
        None => normalize_public_url(&base_url_from_headers(&headers).ok_or_else(|| {
            AppError::bad_request(
                "PUBLIC_URL_REQUIRED",
                "Alamat publik instance tidak diketahui. Isi alamatnya manual.",
            )
        })?)?,
    };

    let row = sqlx::query("SELECT code FROM core_foundations WHERE id = $1 AND deleted_at IS NULL")
        .bind(foundation_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("FOUNDATION_NOT_FOUND", "Yayasan tidak ditemukan."))?;

    // Token integrasi adalah rahasia; hanya hash-nya yang disimpan. Membuat ulang
    // token langsung membatalkan token sebelumnya.
    let secret = format!("fnd_{}{}", Uuid::now_v7().simple(), Uuid::new_v4().simple());
    sqlx::query(
        "UPDATE core_foundations SET integration_secret_hash = $1, updated_at = NOW() WHERE id = $2",
    )
    .bind(hash_secret(&secret))
    .bind(foundation_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(IntegrationTokenResponse {
        foundation_code: row.get("code"),
        token: format!("{INTEGRATION_TOKEN_PREFIX}{base_url}|{secret}"),
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/public/foundation-integration/verify",
    tag = "Organizations",
    request_body = VerifyIntegrationRequest,
    responses((status = 200, body = ApiResponse<VerifiedFoundationDto>))
)]
pub async fn verify_integration(
    State(state): State<AppState>,
    Json(req): Json<VerifyIntegrationRequest>,
) -> Result<Json<ApiResponse<VerifiedFoundationDto>>, AppError> {
    let secret = req.token.trim();
    let invalid = || {
        AppError::not_found(
            "INTEGRATION_TOKEN_INVALID",
            "Token integrasi tidak berlaku.",
        )
    };
    if secret.len() < 32 {
        return Err(invalid());
    }

    let row = sqlx::query(
        "SELECT code, name FROM core_foundations WHERE integration_secret_hash = $1 AND deleted_at IS NULL",
    )
    .bind(hash_secret(secret))
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(invalid)?;

    Ok(Json(ApiResponse::new(VerifiedFoundationDto {
        foundation_code: row.get("code"),
        foundation_name: row.get("name"),
    })))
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
    let postren_token = req.postren_token.as_deref().map(str::trim).unwrap_or("");
    if postren_token.len() < 8 {
        return Err(AppError::bad_request(
            "POSTREN_TOKEN_REQUIRED",
            "Token dari Postren wajib diisi untuk membuat Yayasan.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        r#"
        INSERT INTO core_foundations (
            id, code, name, legal_deed_no, npwp, address, postren_license_token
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
    .bind(postren_token)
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

    sqlx::query(
        r#"
        INSERT INTO core_workspace_entitlements (id, scope_type, scope_id)
        VALUES ($1, 'FOUNDATION', $2)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(foundation_id)
    .execute(&mut *tx)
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

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(FoundationDto {
            id: foundation_id,
            code,
            name: req.name.trim().to_string(),
            subscription_tier: "ONE_APP_FREE".to_string(),
        })),
    ))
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
    Json(req): Json<CreateInstitutionRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<InstitutionDto>>), AppError> {
    let category = req.category.trim().to_uppercase();
    if !matches!(
        category.as_str(),
        "FORMAL" | "PESANTREN" | "NON_FORMAL" | "HIGHER_ED"
    ) {
        return Err(AppError::bad_request(
            "INVALID_INSTITUTION_CATEGORY",
            "Kategori lembaga harus salah satu: FORMAL, PESANTREN, NON_FORMAL, HIGHER_ED.",
        ));
    }

    let (foundation_id, governance_mode) = match auth.foundation_id {
        Some(fid) => {
            let mode = req
                .governance_mode
                .as_deref()
                .unwrap_or("MANAGED")
                .to_uppercase();
            if !matches!(mode.as_str(), "MANAGED" | "AFFILIATED") {
                return Err(AppError::bad_request(
                    "INVALID_GOVERNANCE_MODE",
                    "Mode lembaga di bawah Yayasan harus MANAGED atau AFFILIATED.",
                ));
            }
            (Some(fid), mode)
        }
        None => (None, "STANDALONE".to_string()),
    };

    // Lembaga di bawah Yayasan aktif mewarisi token Yayasannya. Lembaga mandiri wajib
    // membawa token dari Postren atau token integrasi dari Yayasan.
    let standalone = foundation_id.is_none();
    let postren_token = req
        .postren_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let yayasan_token = req
        .yayasan_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let (postren_token, yayasan_link) = if standalone {
        if postren_token.is_none() && yayasan_token.is_none() {
            return Err(AppError::bad_request(
                "WORKSPACE_TOKEN_REQUIRED",
                "Lembaga mandiri wajib mengisi token dari Postren atau token integrasi dari Yayasan.",
            ));
        }
        if let Some(token) = postren_token
            && token.len() < 8
        {
            return Err(AppError::bad_request(
                "POSTREN_TOKEN_INVALID",
                "Token dari Postren tidak valid.",
            ));
        }
        let link = match yayasan_token {
            Some(token) => Some(verify_yayasan_token(token).await?),
            None => None,
        };
        (postren_token, link)
    } else {
        (None, None)
    };

    let institution_id = Uuid::now_v7();
    let code = req.code.trim().to_uppercase();
    let timezone = req.timezone.unwrap_or_else(|| "Asia/Jakarta".to_string());

    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        r#"
        INSERT INTO core_institutions (
            id, foundation_id, governance_mode, category, sub_type, reg_number, code, name,
            timezone, postren_license_token, linked_foundation_code, linked_foundation_name,
            linked_foundation_url, linked_foundation_verified_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(institution_id)
    .bind(foundation_id)
    .bind(&governance_mode)
    .bind(&category)
    .bind(&req.sub_type)
    .bind(&req.reg_number)
    .bind(&code)
    .bind(req.name.trim())
    .bind(&timezone)
    .bind(postren_token)
    .bind(yayasan_link.as_ref().map(|link| link.code.as_str()))
    .bind(yayasan_link.as_ref().map(|link| link.name.as_str()))
    .bind(yayasan_link.as_ref().map(|link| link.base_url.as_str()))
    .bind(yayasan_link.as_ref().map(|_| chrono::Utc::now()))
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

    sqlx::query(
        r#"
        INSERT INTO core_workspace_entitlements (id, scope_type, scope_id)
        VALUES ($1, 'INSTITUTION', $2)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(institution_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(InstitutionDto {
            id: institution_id,
            foundation_id,
            governance_mode,
            category,
            sub_type: req.sub_type,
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
        SELECT id, foundation_id, governance_mode, category, sub_type, code, name, timezone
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
            code: r.get("code"),
            name: r.get("name"),
            timezone: r.get("timezone"),
        })
        .collect();

    Ok(Json(ApiResponse::new(list)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organization-links/invite",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = InviteOrgLinkRequest,
    responses((status = 201, body = ApiResponse<OrgLinkDto>))
)]
pub async fn invite_link(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<InviteOrgLinkRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<OrgLinkDto>>), AppError> {
    let foundation_id = auth.foundation_id.ok_or_else(|| {
        AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            Some("BR-ORG-03"),
            "Undangan koneksi hanya dapat dikirim dari konteks Admin Yayasan.",
        )
    })?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin Yayasan yang dapat mengundang Lembaga.",
        ));
    }

    let mode = req.proposed_mode.to_uppercase();
    if !matches!(mode.as_str(), "MANAGED" | "AFFILIATED") {
        return Err(AppError::bad_request(
            "INVALID_GOVERNANCE_MODE",
            "Mode usulan harus MANAGED atau AFFILIATED.",
        ));
    }

    let inst_row = sqlx::query(
        "SELECT id, governance_mode FROM core_institutions WHERE code = $1 AND deleted_at IS NULL",
    )
    .bind(req.institution_code.trim().to_uppercase())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("INSTITUTION_NOT_FOUND", "Kode lembaga tidak ditemukan."))?;

    let inst_mode: String = inst_row.get("governance_mode");
    if inst_mode != "STANDALONE" {
        return Err(AppError::conflict(
            "INSTITUTION_ALREADY_LINKED",
            Some("BR-ORG-03"),
            "Lembaga tersebut sudah terhubung ke sebuah Yayasan.",
        ));
    }

    let institution_id: Uuid = inst_row.get("id");
    let link_id = Uuid::now_v7();

    sqlx::query(
        r#"
        INSERT INTO core_foundation_institution_links (
            id, foundation_id, institution_id, proposed_mode, status, initiated_by_user_id
        )
        VALUES ($1, $2, $3, $4, 'PENDING_INSTITUTION', $5)
        "#,
    )
    .bind(link_id)
    .bind(foundation_id)
    .bind(institution_id)
    .bind(&mode)
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ApiResponse::new(OrgLinkDto {
            id: link_id,
            foundation_id,
            institution_id,
            proposed_mode: mode,
            status: "PENDING_INSTITUTION".to_string(),
        })),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/organization-links/{link_id}/respond",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = RespondOrgLinkRequest,
    responses((status = 200, body = ApiResponse<OrgLinkDto>))
)]
pub async fn respond_link(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(link_id): Path<Uuid>,
    Json(req): Json<RespondOrgLinkRequest>,
) -> Result<Json<ApiResponse<OrgLinkDto>>, AppError> {
    let inst_id = auth.institution_id.ok_or_else(|| {
        AppError::forbidden(
            "INSTITUTION_CONTEXT_REQUIRED",
            Some("BR-ORG-03"),
            "Persetujuan koneksi harus dilakukan dari konteks Admin Lembaga.",
        )
    })?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin Lembaga yang dapat menyetujui koneksi.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query(
        r#"
        SELECT foundation_id, institution_id, proposed_mode, status
        FROM core_foundation_institution_links
        WHERE id = $1 AND institution_id = $2
        FOR UPDATE
        "#,
    )
    .bind(link_id)
    .bind(inst_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("LINK_NOT_FOUND", "Undangan koneksi tidak ditemukan."))?;

    let status: String = row.get("status");
    if status != "PENDING_INSTITUTION" {
        return Err(AppError::conflict(
            "LINK_NOT_PENDING",
            None,
            "Undangan koneksi sudah diproses sebelumnya.",
        ));
    }

    let foundation_id: Uuid = row.get("foundation_id");
    let proposed_mode: String = row.get("proposed_mode");
    let new_status = if req.accept { "ACTIVE" } else { "DETACHED" };

    sqlx::query(
        r#"
        UPDATE core_foundation_institution_links
        SET status = $1, approved_by_user_id = $2,
            linked_at = CASE WHEN $1 = 'ACTIVE' THEN NOW() ELSE NULL END,
            updated_at = NOW()
        WHERE id = $3
        "#,
    )
    .bind(new_status)
    .bind(auth.user_id)
    .bind(link_id)
    .execute(&mut *tx)
    .await?;

    if req.accept {
        sqlx::query(
            r#"
            UPDATE core_institutions
            SET foundation_id = $1, governance_mode = $2, updated_at = NOW()
            WHERE id = $3
            "#,
        )
        .bind(foundation_id)
        .bind(&proposed_mode)
        .bind(inst_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(Json(ApiResponse::new(OrgLinkDto {
        id: link_id,
        foundation_id,
        institution_id: inst_id,
        proposed_mode,
        status: new_status.to_string(),
    })))
}

pub async fn update_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(link_id): Path<Uuid>,
    Json(req): Json<OrgPolicyRequest>,
) -> Result<Json<ApiResponse<OrgLinkDto>>, AppError> {
    let foundation_id = auth.foundation_id.ok_or_else(|| {
        AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            Some("BR-ORG-04"),
            "Kebijakan hanya diatur Admin Yayasan.",
        )
    })?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin yang dapat mengubah kebijakan.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        r#"
        SELECT foundation_id, institution_id, proposed_mode, status
        FROM core_foundation_institution_links
        WHERE id = $1 AND foundation_id = $2 AND status = 'ACTIVE'
        FOR UPDATE
        "#,
    )
    .bind(link_id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("LINK_NOT_ACTIVE", "Relasi aktif tidak ditemukan."))?;
    let institution_id: Uuid = row.get("institution_id");
    let proposed_mode: String = row.get("proposed_mode");

    sqlx::query("UPDATE core_foundation_institution_links SET sharing_policy = $1, updated_at = NOW() WHERE id = $2")
        .bind(req.sharing_policy)
        .bind(link_id)
        .execute(&mut *tx)
        .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(foundation_id),
            institution_id: Some(institution_id),
            entity_table: "core_foundation_institution_links",
            entity_id: link_id,
            action: "POLICY_UPDATED",
            before_state: None,
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(OrgLinkDto {
        id: link_id,
        foundation_id,
        institution_id,
        proposed_mode,
        status: "ACTIVE".to_string(),
    })))
}

pub async fn detach_link(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(link_id): Path<Uuid>,
) -> Result<Json<ApiResponse<OrgLinkDto>>, AppError> {
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin yang dapat melepas Lembaga.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        r#"
        SELECT foundation_id, institution_id, proposed_mode
        FROM core_foundation_institution_links
        WHERE id = $1 AND status = 'ACTIVE'
          AND (foundation_id = $2 OR institution_id = $3)
        FOR UPDATE
        "#,
    )
    .bind(link_id)
    .bind(auth.foundation_id.unwrap_or_default())
    .bind(auth.institution_id.unwrap_or_default())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("LINK_NOT_ACTIVE", "Relasi aktif tidak ditemukan."))?;
    let foundation_id: Uuid = row.get("foundation_id");
    let institution_id: Uuid = row.get("institution_id");
    let proposed_mode: String = row.get("proposed_mode");

    sqlx::query(
        "UPDATE core_foundation_institution_links SET status = 'DETACHED', detached_at = NOW(), updated_at = NOW() WHERE id = $1",
    )
    .bind(link_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE core_institutions SET foundation_id = NULL, governance_mode = 'STANDALONE', updated_at = NOW() WHERE id = $1",
    )
    .bind(institution_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: Some(foundation_id),
            institution_id: Some(institution_id),
            entity_table: "core_foundation_institution_links",
            entity_id: link_id,
            action: "DETACHED",
            before_state: None,
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(OrgLinkDto {
        id: link_id,
        foundation_id,
        institution_id,
        proposed_mode,
        status: "DETACHED".to_string(),
    })))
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
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        r#"
        SELECT id, nik, full_name, birth_place, birth_date, gender
        FROM core_persons
        WHERE nik = $1 AND deleted_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(query.nik.trim())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let result = row.map(|r| PersonLookupDto {
        id: r.get("id"),
        nik: r.get("nik"),
        full_name: r.get("full_name"),
        birth_place: r.get("birth_place"),
        birth_date: r.get("birth_date"),
        gender: r.get("gender"),
    });

    Ok(Json(ApiResponse::new(result)))
}

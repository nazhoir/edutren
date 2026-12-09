use std::collections::HashSet;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use postren_shared::{
    ApiResponse, AppError, ModuleAudience, ModuleCategory, ModuleCode, all_manifests,
    resolve_install_order,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    config::ModulesMode,
    middleware::{AuthContext, load_entitlement},
    module_artifacts::{ensure_binary, services_for_module},
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct AppCatalogItemDto {
    pub code: ModuleCode,
    pub name: String,
    pub summary: String,
    pub category: ModuleCategory,
    pub depends_on: Vec<ModuleCode>,
    pub is_enabled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstallModuleResponse {
    pub installed_modules: Vec<ModuleCode>,
    /// Mode sidecar: binary modul diunduh sekarang dan baru aktif setelah restart.
    pub restart_required: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub binary_errors: Vec<String>,
}

fn root_modules(active: &HashSet<ModuleCode>) -> HashSet<ModuleCode> {
    active
        .iter()
        .copied()
        .filter(|module| {
            !active
                .iter()
                .any(|other| other != module && other.depends_on().contains(module))
        })
        .collect()
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_apps))
        .route("/{code}/install", post(install_app))
        .route("/{code}/disable", post(disable_app))
}

/// FR-MOD-04: tenant brand profile read by the white-label app login screen and
/// written by the org admin.
pub fn branding_router() -> Router<AppState> {
    Router::new()
        .route(
            "/public/mobile-brand/{brand_slug}",
            get(public_mobile_brand),
        )
        .route("/settings/mobile-branding", put(update_mobile_branding))
}

#[utoipa::path(
    get,
    path = "/api/v1/apps",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<Vec<AppCatalogItemDto>>))
)]
pub async fn list_apps(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AppCatalogItemDto>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let active = state
        .modules
        .get_enabled_modules(scope_type, scope_id)
        .await?;

    // Katalog mengikuti ruang kerja: Yayasan hanya melihat modul lintas unit,
    // lembaga non-PT tidak melihat modul khusus perguruan tinggi.
    let institution_category = if scope_type == ScopeType::Institution {
        sqlx::query_scalar::<_, String>(
            "SELECT category FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
    } else {
        None
    };

    let items = all_manifests()
        .into_iter()
        .filter(|m| {
            // Modul yang sudah terpasang tetap tampil agar bisa dinonaktifkan.
            let audience_ok =
                scope_type == ScopeType::Institution || m.code.audience() == ModuleAudience::Both;
            let category_ok = m.category != ModuleCategory::HigherEducation
                || institution_category.as_deref() == Some("HIGHER_ED");
            active.contains(&m.code) || (audience_ok && category_ok)
        })
        .map(|m| AppCatalogItemDto {
            code: m.code,
            name: m.name.to_string(),
            summary: m.summary.to_string(),
            category: m.category,
            depends_on: m.depends_on.to_vec(),
            is_enabled: active.contains(&m.code),
        })
        .collect();

    Ok(Json(ApiResponse::new(items)))
}

#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/install",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<InstallModuleResponse>))
)]
pub async fn install_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code_str): Path<String>,
) -> Result<Json<ApiResponse<InstallModuleResponse>>, AppError> {
    let module = ModuleCode::parse(&code_str).ok_or_else(|| {
        AppError::not_found(
            "MODULE_NOT_FOUND",
            format!("Modul '{code_str}' tidak dikenali."),
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin Yayasan atau Admin Lembaga yang dapat mengelola modul.",
        ));
    }
    let entitlement = load_entitlement(&state, scope_type, scope_id).await?;
    let active = state
        .modules
        .get_enabled_modules(scope_type, scope_id)
        .await?;
    let mut prospective = active.clone();
    for code in resolve_install_order(module) {
        prospective.insert(code);
    }
    let roots = root_modules(&prospective).len();
    let limit = match entitlement.plan_type.as_str() {
        "ONE_APP_FREE" => 1,
        // Self-hosted and enterprise deployments are not metered (BR-MOD-03).
        "SELF_HOSTED_CE" | "ENTERPRISE" => 0,
        _ => entitlement.max_paid_modules.max(0) as usize,
    };
    if limit > 0 && roots > limit {
        return Err(AppError::payment_required(
            "MODULE_QUOTA_EXCEEDED",
            Some("BR-MOD-03"),
            format!(
                "Paket {} mengizinkan {limit} aplikasi utama. Aktifkan Cloud Modular untuk menambah modul.",
                entitlement.plan_type
            ),
        ));
    }

    let installed = state
        .modules
        .install_module(scope_type, scope_id, module, auth.user_id)
        .await?;

    // Mode sidecar: unduh binary modul yang baru diaktifkan supaya restart
    // layanan langsung menyalakan prosesnya. Kegagalan unduh tidak membatalkan
    // aktivasi; admin melihat pesan dan bisa mencoba lagi.
    let sidecar = state.config.modules_mode == ModulesMode::Sidecar;
    let mut binary_errors = Vec::new();
    if sidecar {
        let mut services: Vec<&'static str> = Vec::new();
        for code in prospective.difference(&active) {
            for service in services_for_module(*code) {
                if !services.contains(&service) {
                    services.push(service);
                }
            }
        }
        for service in services {
            if let Err(err) = ensure_binary(&state, service).await {
                binary_errors.push(format!("{service}: {err}"));
            }
        }
    }

    Ok(Json(ApiResponse::new(InstallModuleResponse {
        installed_modules: installed,
        restart_required: sidecar,
        binary_errors,
    })))
}

#[utoipa::path(
    post,
    path = "/api/v1/apps/{code}/disable",
    tag = "Apps Manager",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn disable_app(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code_str): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let module = ModuleCode::parse(&code_str).ok_or_else(|| {
        AppError::not_found(
            "MODULE_NOT_FOUND",
            format!("Modul '{code_str}' tidak dikenali."),
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-CORE-01"),
            "Hanya Admin yang dapat menonaktifkan modul.",
        ));
    }

    state
        .modules
        .disable_module(scope_type, scope_id, module)
        .await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "disabled": module.as_str()
    }))))
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MobileBrandDto {
    pub brand_slug: String,
    pub app_display_name: String,
    pub primary_color_hex: String,
    pub icon_asset_key: Option<String>,
    pub splash_asset_key: Option<String>,
    pub android_package_name: Option<String>,
    pub ios_bundle_id: Option<String>,
    pub latest_android_version: Option<String>,
    pub latest_ios_version: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateMobileBrandingRequest {
    pub brand_slug: String,
    pub app_display_name: String,
    #[serde(default)]
    pub primary_color_hex: Option<String>,
    #[serde(default)]
    pub icon_asset_key: Option<String>,
    #[serde(default)]
    pub splash_asset_key: Option<String>,
    #[serde(default)]
    pub android_package_name: Option<String>,
    #[serde(default)]
    pub ios_bundle_id: Option<String>,
    #[serde(default)]
    pub latest_android_version: Option<String>,
    #[serde(default)]
    pub latest_ios_version: Option<String>,
}

const BRAND_COLUMNS: &str = "brand_slug, app_display_name, primary_color_hex, icon_asset_key, \
     splash_asset_key, android_package_name, ios_bundle_id, latest_android_version, latest_ios_version";

fn clean_brand_text(value: Option<String>, max: usize) -> Result<Option<String>, AppError> {
    match value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        Some(v) if v.len() > max => Err(AppError::bad_request(
            "BRAND_FIELD_TOO_LONG",
            format!("Nilai branding maksimal {max} karakter."),
        )),
        other => Ok(other),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/public/mobile-brand/{brand_slug}",
    tag = "Branding Mobile",
    params(("brand_slug" = String, Path, description = "Slug merek aplikasi")),
    responses((status = 200, body = ApiResponse<MobileBrandDto>))
)]
pub async fn public_mobile_brand(
    State(state): State<AppState>,
    Path(brand_slug): Path<String>,
) -> Result<Json<ApiResponse<MobileBrandDto>>, AppError> {
    let row = sqlx::query_as::<_, MobileBrandDto>(&format!(
        "SELECT {BRAND_COLUMNS} FROM core_mobile_brand_configs WHERE lower(brand_slug) = lower($1)"
    ))
    .bind(brand_slug.trim())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "BRAND_NOT_FOUND",
            "Konfigurasi merek aplikasi tidak ditemukan.",
        )
    })?;
    Ok(Json(ApiResponse::new(row)))
}

#[utoipa::path(
    put,
    path = "/api/v1/settings/mobile-branding",
    tag = "Branding Mobile",
    security(("bearer_auth" = [])),
    request_body = UpdateMobileBrandingRequest,
    responses((status = 200, body = ApiResponse<MobileBrandDto>))
)]
/// BR-MOD-05: the brand profile is owned by exactly one workspace, and its slug is
/// unique because the white-label login resolves tenant by slug.
pub async fn update_mobile_branding(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateMobileBrandingRequest>,
) -> Result<Json<ApiResponse<MobileBrandDto>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"))
    {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("FR-MOD-04"),
            "Hanya Admin Yayasan atau Admin Lembaga yang dapat mengubah branding.",
        ));
    }

    let brand_slug = req.brand_slug.trim().to_ascii_lowercase();
    if brand_slug.is_empty()
        || brand_slug.len() > 60
        || !brand_slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::bad_request(
            "BRAND_SLUG_INVALID",
            "Slug merek hanya boleh huruf kecil, angka, dan tanda hubung (maksimal 60).",
        ));
    }
    let app_display_name = req.app_display_name.trim();
    if app_display_name.is_empty() || app_display_name.len() > 60 {
        return Err(AppError::bad_request(
            "BRAND_NAME_INVALID",
            "Nama aplikasi wajib diisi, maksimal 60 karakter.",
        ));
    }
    let primary_color_hex = req
        .primary_color_hex
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("#0F766E")
        .to_string();
    if primary_color_hex.len() != 7
        || !primary_color_hex.starts_with('#')
        || !primary_color_hex[1..]
            .chars()
            .all(|c| c.is_ascii_hexdigit())
    {
        return Err(AppError::bad_request(
            "BRAND_COLOR_INVALID",
            "Warna primer harus berformat #RRGGBB.",
        ));
    }

    let icon_asset_key = clean_brand_text(req.icon_asset_key, 512)?;
    let splash_asset_key = clean_brand_text(req.splash_asset_key, 512)?;
    let android_package_name = clean_brand_text(req.android_package_name, 120)?;
    let ios_bundle_id = clean_brand_text(req.ios_bundle_id, 120)?;
    let latest_android_version = clean_brand_text(req.latest_android_version, 20)?;
    let latest_ios_version = clean_brand_text(req.latest_ios_version, 20)?;

    let taken: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM core_mobile_brand_configs
        WHERE brand_slug = $1 AND NOT (scope_type = $2 AND scope_id = $3)
        "#,
    )
    .bind(&brand_slug)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if taken.is_some() {
        return Err(AppError::conflict(
            "BRAND_SLUG_TAKEN",
            Some("BR-MOD-05"),
            "Slug merek sudah dipakai ruang kerja lain.",
        ));
    }

    let row = sqlx::query_as::<_, MobileBrandDto>(&format!(
        r#"
        INSERT INTO core_mobile_brand_configs
            (id, scope_type, scope_id, brand_slug, app_display_name, android_package_name,
             ios_bundle_id, primary_color_hex, icon_asset_key, splash_asset_key,
             latest_android_version, latest_ios_version)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (scope_type, scope_id) DO UPDATE SET
            brand_slug = EXCLUDED.brand_slug,
            app_display_name = EXCLUDED.app_display_name,
            android_package_name = EXCLUDED.android_package_name,
            ios_bundle_id = EXCLUDED.ios_bundle_id,
            primary_color_hex = EXCLUDED.primary_color_hex,
            icon_asset_key = EXCLUDED.icon_asset_key,
            splash_asset_key = EXCLUDED.splash_asset_key,
            latest_android_version = COALESCE(EXCLUDED.latest_android_version, core_mobile_brand_configs.latest_android_version),
            latest_ios_version = COALESCE(EXCLUDED.latest_ios_version, core_mobile_brand_configs.latest_ios_version),
            updated_at = NOW()
        RETURNING {BRAND_COLUMNS}
        "#
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&brand_slug)
    .bind(app_display_name)
    .bind(android_package_name)
    .bind(ios_bundle_id)
    .bind(&primary_color_hex)
    .bind(icon_asset_key)
    .bind(splash_asset_key)
    .bind(latest_android_version)
    .bind(latest_ios_version)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(row)))
}

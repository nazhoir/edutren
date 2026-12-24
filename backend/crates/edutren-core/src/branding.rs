//! App brand of a workspace: name, color, logo, and icon.
//!
//! The brand is set and paid for on the Edutren dashboard. It arrives in `entity.brand` of the
//! license report (contract: `edutren-website/docs/LICENSE-API.md`) and is only read here, so a
//! paid feature cannot be switched on from the installation. Three levels:
//!
//! - every brand is shown inside the official app and on the web sign-in page;
//! - `pwa`: the web app installs under the institution's name and icon;
//! - `store_app`: the workspace has its own Play Store app, which opens only that workspace
//!   (BR-MOD-05).
//!
//! A MANAGED institution without its own brand uses its Foundation's brand.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::begin_system_tx,
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    registry::ScopeType,
    state::AppState,
};

const MAX_IMAGE_BYTES: usize = 1024 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/public/mobile-brand/{brand_slug}",
            get(public_mobile_brand),
        )
        .route("/public/brand-assets/{sha256}", get(brand_asset))
        .route("/settings/branding", get(get_branding))
        .route("/settings/branding/refresh", post(refresh_branding))
}

// ---------------------------------------------------------------------------
// Brand in the license report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct LicensedBrand {
    slug: String,
    app_name: String,
    primary_color: String,
    #[serde(default)]
    logo: Option<LicensedImage>,
    #[serde(default)]
    icon: Option<LicensedImage>,
    #[serde(default)]
    pwa: bool,
    #[serde(default)]
    store_app: Option<LicensedStoreApp>,
}

#[derive(Debug, Clone, Deserialize)]
struct LicensedImage {
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct LicensedStoreApp {
    #[serde(default)]
    android_package: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn fits(value: &Option<String>, max: usize) -> bool {
    value.as_deref().is_none_or(|v| v.chars().count() <= max)
}

impl LicensedBrand {
    /// `None` when a value would not be safe to store or render.
    fn parse(value: &Value) -> Option<Self> {
        let brand: Self = serde_json::from_value(value.clone()).ok()?;
        let slug_ok = !brand.slug.is_empty()
            && brand.slug.len() <= 60
            && brand
                .slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        let name_ok = !brand.app_name.trim().is_empty() && brand.app_name.chars().count() <= 60;
        let images_ok = [&brand.logo, &brand.icon]
            .into_iter()
            .flatten()
            .all(|image| is_sha256(&image.sha256));
        let store_ok = brand.store_app.as_ref().is_none_or(|app| {
            fits(&app.android_package, 120)
                && fits(&app.version, 20)
                && fits(&app.url, 300)
                && app
                    .url
                    .as_deref()
                    .is_none_or(|url| url.starts_with("https://"))
        });
        (slug_ok && name_ok && is_color(&brand.primary_color) && images_ok && store_ok)
            .then_some(brand)
    }
}

/// Copies the brands of the last license reports to the workspaces, then downloads the images
/// that are not stored yet. Returns the number of workspaces whose brand was written.
///
/// A failed download is only logged: the next report tries it again.
pub async fn sync(state: &AppState) -> Result<usize, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let licensed: Vec<(String, Uuid, String)> = sqlx::query_as(
        "SELECT 'FOUNDATION', id, edutren_license_token FROM core_foundations
         WHERE deleted_at IS NULL AND length(edutren_license_token) >= 8
         UNION ALL
         SELECT 'INSTITUTION', id, edutren_license_token FROM core_institutions
         WHERE deleted_at IS NULL AND length(edutren_license_token) >= 8",
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut targets: Vec<(ScopeType, Uuid, Value)> = Vec::new();
    for (kind, id, token) in licensed {
        let entity: Option<Value> =
            sqlx::query_scalar("SELECT entity FROM core_license_status WHERE token_hash = $1")
                .bind(crate::license::token_hash(&token))
                .fetch_optional(&mut *tx)
                .await?
                .flatten();
        let Some(entity) = entity else { continue };
        if kind == "INSTITUTION" {
            targets.extend(
                entity
                    .get("brand")
                    .map(|brand| (ScopeType::Institution, id, brand.clone())),
            );
            continue;
        }
        targets.extend(
            entity
                .get("brand")
                .map(|brand| (ScopeType::Foundation, id, brand.clone())),
        );
        let children = entity
            .get("institutions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for child in children {
            let (Some(code), Some(brand)) = (
                child.get("code").and_then(Value::as_str),
                child.get("brand"),
            ) else {
                continue;
            };
            let institution: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM core_institutions
                 WHERE foundation_id = $1 AND lower(code) = lower($2) AND deleted_at IS NULL",
            )
            .bind(id)
            .bind(code.trim())
            .fetch_optional(&mut *tx)
            .await?;
            targets.extend(institution.map(|id| (ScopeType::Institution, id, brand.clone())));
        }
    }
    tx.commit().await?;

    let mut written = 0usize;
    for (scope_type, scope_id, brand) in targets {
        // One transaction per workspace: a slug clash in one must not undo the others.
        match apply(state, scope_type, scope_id, &brand).await {
            Ok(true) => written += 1,
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%scope_id, %error, "merek dari lisensi gagal disimpan");
            }
        }
    }
    // An institution's slug may come from its Foundation, so the whole cache is dropped.
    state.brand_slugs.invalidate_all();
    fetch_missing_images(state).await?;
    Ok(written)
}

/// Runs [`sync`] without holding up the request that stored the license report.
pub fn sync_in_background(state: &AppState) {
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = sync(&state).await {
            tracing::warn!(%error, "sinkronisasi merek setelah aktivasi gagal");
        }
    });
}

async fn apply(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    value: &Value,
) -> Result<bool, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    if value.is_null() {
        sqlx::query(
            "DELETE FROM core_mobile_brand_configs
             WHERE scope_type = $1 AND scope_id = $2 AND from_license",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(false);
    }
    let Some(brand) = LicensedBrand::parse(value) else {
        tracing::warn!(%scope_id, "merek dari lisensi tidak sah; diabaikan");
        return Ok(false);
    };
    let store = brand.store_app.as_ref();
    sqlx::query(
        r#"
        INSERT INTO core_mobile_brand_configs
            (id, scope_type, scope_id, brand_slug, app_display_name, primary_color_hex,
             logo_sha256, icon_sha256, pwa_enabled, store_app, android_package_name,
             latest_android_version, store_url, from_license)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, TRUE)
        ON CONFLICT (scope_type, scope_id) DO UPDATE SET
            brand_slug = EXCLUDED.brand_slug,
            app_display_name = EXCLUDED.app_display_name,
            primary_color_hex = EXCLUDED.primary_color_hex,
            logo_sha256 = EXCLUDED.logo_sha256,
            icon_sha256 = EXCLUDED.icon_sha256,
            pwa_enabled = EXCLUDED.pwa_enabled,
            store_app = EXCLUDED.store_app,
            android_package_name = EXCLUDED.android_package_name,
            latest_android_version = EXCLUDED.latest_android_version,
            store_url = EXCLUDED.store_url,
            from_license = TRUE,
            updated_at = NOW()
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&brand.slug)
    .bind(brand.app_name.trim())
    .bind(&brand.primary_color)
    .bind(brand.logo.as_ref().map(|image| image.sha256.as_str()))
    .bind(brand.icon.as_ref().map(|image| image.sha256.as_str()))
    .bind(brand.pwa)
    .bind(store.is_some())
    .bind(store.and_then(|app| app.android_package.as_deref()))
    .bind(store.and_then(|app| app.version.as_deref()))
    .bind(store.and_then(|app| app.url.as_deref()))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

async fn fetch_missing_images(state: &AppState) -> Result<(), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let missing: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT sha.value::text
         FROM core_mobile_brand_configs b
         CROSS JOIN LATERAL (VALUES (b.logo_sha256), (b.icon_sha256)) AS sha(value)
         WHERE b.from_license AND sha.value IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM core_brand_assets a WHERE a.sha256 = sha.value)",
    )
    .fetch_all(&mut *tx)
    .await?;
    // Replaced images stay for a day because pages already open may still point to them.
    sqlx::query(
        "DELETE FROM core_brand_assets a
         WHERE a.created_at < NOW() - INTERVAL '1 day'
           AND NOT EXISTS (SELECT 1 FROM core_mobile_brand_configs b
                           WHERE a.sha256 IN (b.logo_sha256, b.icon_sha256))",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    if missing.is_empty() {
        return Ok(());
    }
    let Some(origin) = crate::license::activation_url(&state.config)
        .as_deref()
        .and_then(crate::license_console::console_api_origin)
    else {
        return Ok(());
    };
    let client = crate::license::activation_client()?;
    for sha256 in missing {
        match download(
            &client,
            &format!("{origin}/v1/brand-images/{sha256}"),
            &sha256,
        )
        .await
        {
            Ok((mime_type, content)) => {
                let mut tx = begin_system_tx(&state.pool).await?;
                sqlx::query(
                    "INSERT INTO core_brand_assets (sha256, mime_type, content)
                     VALUES ($1, $2, $3) ON CONFLICT (sha256) DO NOTHING",
                )
                .bind(&sha256)
                .bind(mime_type)
                .bind(content)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            Err(reason) => tracing::warn!(%sha256, reason, "gambar merek gagal diunduh"),
        }
    }
    Ok(())
}

/// The type is read from the content, not from the response header.
fn image_type(content: &[u8]) -> Option<&'static str> {
    if content.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if content.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if content.len() > 12 && &content[..4] == b"RIFF" && &content[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

async fn download(
    client: &reqwest::Client,
    url: &str,
    sha256: &str,
) -> Result<(&'static str, Vec<u8>), &'static str> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "dashboard tidak terjangkau")?;
    if !response.status().is_success() {
        return Err("dashboard menolak permintaan");
    }
    let mut content = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "unduhan terputus")? {
        if content.len() + chunk.len() > MAX_IMAGE_BYTES {
            return Err("gambar melebihi 1 MB");
        }
        content.extend_from_slice(&chunk);
    }
    if hex::encode(Sha256::digest(&content)) != sha256 {
        return Err("isi gambar tidak cocok dengan SHA-256");
    }
    let mime_type = image_type(&content).ok_or("jenis gambar tidak didukung")?;
    Ok((mime_type, content))
}

// ---------------------------------------------------------------------------
// Reading the brand
// ---------------------------------------------------------------------------

/// Brand that applies to a workspace, its own or its Foundation's.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct WorkspaceBrand {
    #[serde(skip)]
    pub slug: String,
    pub display_name: String,
    pub primary_color: String,
    /// Path under the API base, set only when the image is stored on this server.
    pub logo_path: Option<String>,
    pub icon_path: Option<String>,
    /// The web app may be installed under this name and icon.
    pub pwa: bool,
    /// The workspace has its own Play Store app.
    pub store_app: bool,
    pub store_url: Option<String>,
    /// The brand belongs to the Foundation of this institution.
    pub inherited: bool,
    #[serde(skip)]
    pub latest_android_version: Option<String>,
    #[serde(skip)]
    pub latest_ios_version: Option<String>,
}

/// Brand of a workspace. `slug` narrows it to one app, for a request that names its brand.
///
/// `tx` must be a system transaction: an institution reads its Foundation's row, and public
/// pages read without a session.
pub async fn workspace_brand(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    slug: Option<&str>,
) -> Result<Option<WorkspaceBrand>, sqlx::Error> {
    sqlx::query_as(
        r#"
        WITH scopes AS (
            SELECT $1::text AS scope_type, $2::uuid AS scope_id, 0 AS distance
            UNION ALL
            SELECT 'FOUNDATION', foundation_id, 1 FROM core_institutions
            WHERE $1 = 'INSTITUTION' AND id = $2 AND governance_mode = 'MANAGED'
              AND foundation_id IS NOT NULL
        ), brands AS (
            SELECT b.*, s.distance, bool_or(b.pwa_enabled) OVER () AS pwa
            FROM core_mobile_brand_configs b
            JOIN scopes s ON s.scope_type = b.scope_type AND s.scope_id = b.scope_id
        )
        SELECT b.brand_slug AS slug, b.app_display_name AS display_name,
               b.primary_color_hex AS primary_color,
               '/public/brand-assets/' || logo.sha256 AS logo_path,
               '/public/brand-assets/' || icon.sha256 AS icon_path,
               b.pwa, b.store_app, b.store_url, b.distance = 1 AS inherited,
               b.latest_android_version, b.latest_ios_version
        FROM brands b
        LEFT JOIN core_brand_assets logo ON logo.sha256 = b.logo_sha256
        LEFT JOIN core_brand_assets icon ON icon.sha256 = b.icon_sha256
        WHERE $3::text IS NULL OR lower(b.brand_slug) = lower($3)
        ORDER BY b.distance
        LIMIT 1
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(slug)
    .fetch_optional(tx)
    .await
}

/// Brand of the only organization on this installation, for a host without its own domain
/// binding. `None` when several organizations share the installation.
pub async fn sole_workspace_brand(
    tx: &mut PgConnection,
) -> Result<Option<WorkspaceBrand>, sqlx::Error> {
    match sole_workspace(tx).await? {
        Some((scope_type, id)) => workspace_brand(tx, scope_type, id, None).await,
        None => Ok(None),
    }
}

/// The workspace of an installation that holds only one (K-67): the foundation, or else its
/// only institution. `None` on a demo server, where an address says nothing about it.
pub async fn sole_workspace(
    tx: &mut PgConnection,
) -> Result<Option<(ScopeType, Uuid)>, sqlx::Error> {
    let roots: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT 'FOUNDATION', id FROM core_foundations WHERE deleted_at IS NULL
         UNION ALL
         SELECT 'INSTITUTION', id FROM core_institutions
         WHERE deleted_at IS NULL AND foundation_id IS NULL
         LIMIT 2",
    )
    .fetch_all(&mut *tx)
    .await?;
    let [(kind, id)] = roots.as_slice() else {
        return Ok(None);
    };
    let scope_type = if kind == "FOUNDATION" {
        ScopeType::Foundation
    } else {
        ScopeType::Institution
    };
    Ok(Some((scope_type, *id)))
}

/// Slug of the Play Store app that may open the workspace, its own or its Foundation's.
///
/// A brand without `store_app` is only a look, so it must not lock out the Foundation's app.
pub async fn store_app_slug(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        SELECT brand_slug FROM core_mobile_brand_configs b
        WHERE b.store_app
          AND ((b.scope_type = $1 AND b.scope_id = $2)
               OR ($1 = 'INSTITUTION' AND b.scope_type = 'FOUNDATION'
                   AND b.scope_id = (SELECT foundation_id FROM core_institutions
                                     WHERE id = $2 AND governance_mode = 'MANAGED')))
        ORDER BY b.scope_type = $1 DESC
        LIMIT 1
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BrandingDto {
    /// Null while no brand is set on the dashboard.
    pub brand: Option<WorkspaceBrand>,
    /// Last successful license report; null when the installation has none.
    pub checked_at: Option<DateTime<Utc>>,
    /// Dashboard page where the brand is edited.
    pub dashboard_url: String,
}

async fn branding(state: &AppState, auth: &AuthContext) -> Result<BrandingDto, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let brand = workspace_brand(&mut tx, scope_type, scope_id, None).await?;
    let checked_at = sqlx::query_scalar("SELECT max(checked_at) FROM core_license_status")
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let dashboard = state
        .config
        .license_dashboard_url
        .as_deref()
        .unwrap_or("https://dash.edutren.com");
    Ok(BrandingDto {
        brand,
        checked_at,
        dashboard_url: format!("{}/brand", dashboard.trim_end_matches('/')),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/settings/branding",
    tag = "Branding Mobile",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<BrandingDto>))
)]
pub async fn get_branding(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<BrandingDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    Ok(Json(ApiResponse::new(branding(&state, &auth).await?)))
}

/// Sends the license report now instead of waiting for the daily one.
#[utoipa::path(
    post,
    path = "/api/v1/settings/branding/refresh",
    tag = "Branding Mobile",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<BrandingDto>))
)]
pub async fn refresh_branding(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<BrandingDto>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    if crate::license::console_heartbeat(&state, Utc::now()).await? == 0 {
        return Err(AppError::service_unavailable(
            "BRANDING_REFRESH_FAILED",
            "Dashboard Edutren tidak memberi jawaban. Pastikan token lisensi terpasang dan server ini terhubung ke internet, lalu coba lagi.",
        ));
    }
    Ok(Json(ApiResponse::new(branding(&state, &auth).await?)))
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct MobileBrandDto {
    pub brand_slug: String,
    pub app_display_name: String,
    pub primary_color_hex: String,
    pub logo_path: Option<String>,
    pub icon_path: Option<String>,
    pub android_package_name: Option<String>,
    pub ios_bundle_id: Option<String>,
    pub latest_android_version: Option<String>,
    pub latest_ios_version: Option<String>,
}

/// Sign-in screen of a Play Store app that belongs to one workspace (FR-MOD-04).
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
    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query_as::<_, MobileBrandDto>(
        "SELECT b.brand_slug, b.app_display_name, b.primary_color_hex,
                '/public/brand-assets/' || logo.sha256 AS logo_path,
                '/public/brand-assets/' || icon.sha256 AS icon_path,
                b.android_package_name, b.ios_bundle_id,
                b.latest_android_version, b.latest_ios_version
         FROM core_mobile_brand_configs b
         LEFT JOIN core_brand_assets logo ON logo.sha256 = b.logo_sha256
         LEFT JOIN core_brand_assets icon ON icon.sha256 = b.icon_sha256
         WHERE lower(b.brand_slug) = lower($1)",
    )
    .bind(brand_slug.trim())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let row = row.ok_or_else(|| {
        AppError::not_found(
            "BRAND_NOT_FOUND",
            "Konfigurasi merek aplikasi tidak ditemukan.",
        )
    })?;
    Ok(Json(ApiResponse::new(row)))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/brand-assets/{sha256}",
    tag = "Branding Mobile",
    params(("sha256" = String, Path, description = "SHA-256 isi gambar")),
    responses((status = 200, description = "Gambar PNG, JPG, atau WebP"))
)]
pub async fn brand_asset(
    State(state): State<AppState>,
    Path(sha256): Path<String>,
) -> Result<Response, AppError> {
    let row: Option<(String, Vec<u8>)> = if is_sha256(&sha256) {
        sqlx::query_as("SELECT mime_type, content FROM core_brand_assets WHERE sha256 = $1")
            .bind(&sha256)
            .fetch_optional(&state.pool)
            .await?
    } else {
        None
    };
    let (mime_type, content) = row.ok_or_else(|| {
        AppError::not_found("BRAND_ASSET_NOT_FOUND", "Gambar merek tidak ditemukan.")
    })?;
    let mime_type = HeaderValue::from_str(&mime_type)
        .map_err(|_| AppError::Internal("jenis gambar merek tidak sah.".to_string()))?;
    Ok((
        [
            (header::CONTENT_TYPE, mime_type),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        content,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn brand() -> Value {
        json!({
            "slug": "smp-contoh", "app_name": "SMP Contoh", "primary_color": "#0B6B4E",
            "logo": { "sha256": "a".repeat(64), "mime_type": "image/png" }, "icon": null,
            "pwa": true,
            "store_app": { "android_package": null, "version": null, "url": null }
        })
    }

    #[test]
    fn a_licensed_brand_is_read() {
        let parsed = LicensedBrand::parse(&brand()).expect("valid brand");
        assert!(parsed.pwa && parsed.store_app.is_some() && parsed.icon.is_none());
    }

    #[test]
    fn unsafe_values_are_rejected() {
        for (key, value) in [
            ("slug", json!("SMP Contoh")),
            ("app_name", json!(" ")),
            ("primary_color", json!("red; background:url(x)")),
            ("primary_color", json!("#12é456")),
            ("logo", json!({ "sha256": "../../etc/passwd" })),
            ("store_app", json!({ "url": "javascript:alert(1)" })),
        ] {
            let mut changed = brand();
            changed[key] = value;
            assert!(LicensedBrand::parse(&changed).is_none(), "{key}");
        }
    }

    #[test]
    fn image_type_comes_from_the_content() {
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(image_type(b"RIFF....WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<svg xmlns="), None);
    }
}

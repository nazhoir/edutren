//! T-270/T-272/T-273: bootstrap aplikasi mobile.
//!
//! Satu endpoint baca memberi aplikasi daftar fitur/layar yang berlaku untuk
//! merek, peran, versi aplikasi, kanal, dan kapabilitas native perangkatnya;
//! manifest layar ditandatangani (JWS Ed25519) bila kunci penanda tangan SSO
//! dikonfigurasi. Kebijakan fitur dan kanal OTA diatur superadmin dan berlaku
//! pada sinkron berikutnya tanpa rilis toko.
use std::collections::HashSet;
use std::sync::OnceLock;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get},
};
use chrono::Utc;
use postren_shared::{
    ApiResponse, AppError,
    audit::{AuditEntry, AuditRecorder},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::terminology_for,
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};

/// Versi renderer SDUI yang dikenal server (T-271). Klien mengirim
/// `renderer_version` dan menolak manifest dengan versi yang tidak dikenal.
pub const RENDERER_VERSION: u32 = 1;
/// T-275: TTL cache manifest/ETag di klien (detik).
pub const MANIFEST_TTL_SECONDS: u64 = 300;

/// Manifest layar server-driven (T-271/T-274). Satu berkas JSON berisi seluruh
/// layar yang dapat ditambah tanpa rilis toko; bootstrap memfilter berdasarkan
/// fitur yang diizinkan lalu menandatanganinya sebagai JWS.
const SCREEN_MANIFEST: &str = include_str!("mobile_manifest.json");

fn all_screens() -> &'static Vec<Value> {
    static SCREENS: OnceLock<Vec<Value>> = OnceLock::new();
    SCREENS.get_or_init(|| {
        let document: Value =
            serde_json::from_str(SCREEN_MANIFEST).expect("mobile_manifest.json harus valid");
        document["screens"]
            .as_array()
            .cloned()
            .expect("mobile_manifest.json wajib punya daftar screens")
    })
}

fn screen_str<'a>(screen: &'a Value, field: &str) -> &'a str {
    screen.get(field).and_then(Value::as_str).unwrap_or("")
}

fn screen_feature(screen: &Value) -> &str {
    screen_str(screen, "feature")
}

fn visible_screens(allowed: &HashSet<&str>) -> Vec<Value> {
    all_screens()
        .iter()
        .filter(|screen| allowed.contains(screen_feature(screen)))
        .cloned()
        .collect()
}

pub struct FeatureSpec {
    key: &'static str,
    label: &'static str,
    modules: &'static [&'static str],
    capabilities: &'static [&'static str],
}

const FEATURES: &[FeatureSpec] = &[
    FeatureSpec {
        key: "absen",
        label: "Presensi GPS",
        modules: &["attendance"],
        capabilities: &["location", "camera"],
    },
    FeatureSpec {
        key: "expenses",
        label: "Klaim nota",
        modules: &["expenses"],
        capabilities: &["camera"],
    },
    FeatureSpec {
        key: "approvals",
        label: "Persetujuan",
        modules: &["approvals"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "sign",
        label: "Tanda tangan dokumen",
        modules: &["sign"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "ecard",
        label: "Kartu digital",
        modules: &["id_cards"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "ecard.tap",
        label: "Tap kartu (NFC)",
        modules: &["id_cards"],
        capabilities: &["nfc"],
    },
    FeatureSpec {
        key: "wallet",
        label: "Dompet",
        modules: &["wallet"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "my_invoices",
        label: "Tagihan Anak",
        modules: &["invoicing"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "operasional",
        label: "Operasional batch",
        modules: &["payroll", "accounting", "pddikti_connector"],
        capabilities: &[],
    },
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/bootstrap", get(bootstrap))
        .route("/feature-policies", get(list_policies).put(put_policy))
        .route("/feature-policies/{id}", delete(remove_policy))
        .route("/ota-channels", get(list_channels).put(put_channel))
        .route("/ota-channels/{id}", delete(remove_channel))
}

// ---------------------------------------------------------------------------
// Keputusan fitur (fungsi murni, dipakai bootstrap dan uji)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PolicyRow {
    pub brand_slug: Option<String>,
    pub module_code: Option<String>,
    pub feature_code: String,
    pub role_code: Option<String>,
    pub enabled: bool,
    pub min_app_version: Option<String>,
    pub rollout_percent: i16,
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub key: &'static str,
    pub modules: &'static [&'static str],
    pub allowed: bool,
    pub reason: Option<&'static str>,
    pub message: Option<String>,
}

/// `1.2.10` > `1.2.9`; segmen non-angka dianggap 0.
pub fn version_lt(left: &str, right: &str) -> bool {
    fn parts(value: &str) -> Vec<u64> {
        value
            .trim()
            .trim_start_matches('v')
            .split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (a, b) = (parts(left), parts(right));
    for index in 0..a.len().max(b.len()) {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        if left != right {
            return left < right;
        }
    }
    false
}

/// Persentase rollout deterministik per perangkat: 0–99.
pub fn rollout_bucket(install_id: &str) -> i16 {
    let digest = Sha256::digest(install_id.as_bytes());
    let value = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    (value % 100) as i16
}

fn capability_present(required: &str, reported: &[String]) -> bool {
    reported
        .iter()
        .any(|capability| capability.eq_ignore_ascii_case(required))
}

/// Kebijakan paling spesifik menang: baris dengan lebih banyak kolom terisi.
fn applicable<'a>(policies: &'a [PolicyRow], feature: &FeatureSpec) -> Option<&'a PolicyRow> {
    policies
        .iter()
        .filter(|policy| policy.feature_code == feature.key)
        .filter(|policy| {
            policy
                .module_code
                .as_deref()
                .is_none_or(|module| feature.modules.contains(&module))
        })
        .max_by_key(|policy| {
            usize::from(policy.module_code.is_some())
                + usize::from(policy.role_code.is_some())
                + usize::from(policy.brand_slug.is_some())
        })
}

pub fn decide_feature(
    feature: &FeatureSpec,
    installed: &HashSet<String>,
    policies: &[PolicyRow],
    app_version: &str,
    capabilities: &[String],
    install_id: &str,
) -> Decision {
    let mut decision = Decision {
        key: feature.key,
        modules: feature.modules,
        allowed: true,
        reason: None,
        message: None,
    };
    if !feature
        .modules
        .iter()
        .any(|module| installed.contains(*module))
    {
        decision.allowed = false;
        decision.reason = Some("MODULE_NOT_INSTALLED");
        return decision;
    }
    let missing: Vec<&str> = feature
        .capabilities
        .iter()
        .copied()
        .filter(|capability| !capability_present(capability, capabilities))
        .collect();
    if !missing.is_empty() {
        decision.allowed = false;
        decision.reason = Some("CAPABILITY_MISSING");
        decision.message = Some(format!("Perangkat tidak mendukung {}.", missing.join(", ")));
        return decision;
    }
    let Some(policy) = applicable(policies, feature) else {
        return decision;
    };
    if !policy.enabled {
        decision.allowed = false;
        decision.reason = Some("FEATURE_DISABLED");
        decision.message = Some("Fitur dinonaktifkan pengelola.".to_string());
        return decision;
    }
    if let Some(minimum) = policy.min_app_version.as_deref()
        && version_lt(app_version, minimum)
    {
        decision.allowed = false;
        decision.reason = Some("MIN_APP_VERSION");
        decision.message = Some(format!("Perlu aplikasi versi {minimum} atau lebih baru."));
        return decision;
    }
    if rollout_bucket(install_id) >= policy.rollout_percent {
        decision.allowed = false;
        decision.reason = Some("ROLLOUT");
        decision.message =
            Some("Fitur belum dibuka untuk sebagian perangkat pada tahap ini.".to_string());
    }
    decision
}

/// Kanal OTA yang berlaku untuk perangkat ini; `None` = tidak ada pembaruan.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OtaRow {
    pub brand_slug: String,
    pub platform: String,
    pub channel: String,
    pub runtime_version: String,
    pub min_app_version: Option<String>,
    pub rollout_percent: i16,
    pub is_active: bool,
    pub release_notes: Option<String>,
}

pub fn rollout_includes(install_id: &str, percent: i16) -> bool {
    rollout_bucket(install_id) < percent
}

// ---------------------------------------------------------------------------
// DTO
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct BootstrapQuery {
    pub app_version: String,
    #[serde(default)]
    pub runtime_version: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
    /// Daftar kapabilitas native dipisah koma: `location,camera,nfc`.
    #[serde(default)]
    pub capabilities: Option<String>,
    #[serde(default)]
    pub install_id: Option<String>,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub locale: Option<String>,
    /// Versi renderer SDUI klien (default 1).
    #[serde(default)]
    pub renderer_version: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BrandDto {
    pub slug: String,
    pub display_name: String,
    pub primary_color: String,
    pub latest_android_version: Option<String>,
    pub latest_ios_version: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ThemeDto {
    pub primary_color: String,
    pub background_color: String,
    pub surface_color: String,
    pub text_color: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeatureDto {
    pub key: String,
    pub label: String,
    pub modules: Vec<String>,
    pub enabled: bool,
    pub reason: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ScreenDto {
    pub key: String,
    pub kind: String,
    pub title: String,
    pub renderer: String,
    pub feature: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HiddenScreenDto {
    pub key: String,
    pub title: String,
    pub reason: String,
    pub message: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ManifestDto {
    /// JSON kanonik yang ditandatangani (layar SDUI + fitur).
    pub payload: String,
    pub alg: String,
    pub kid: Option<String>,
    /// JWS compact `header.payload.signature`; kosong bila kunci belum diatur.
    pub signature: Option<String>,
    pub renderer_version: u32,
    pub ttl_seconds: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateDto {
    pub channel: String,
    pub available: bool,
    pub required: bool,
    pub runtime_version: Option<String>,
    pub min_app_version: Option<String>,
    pub latest_version: Option<String>,
    pub rollout_percent: Option<i16>,
    pub release_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BootstrapDto {
    pub server_time: String,
    pub app_version: String,
    pub runtime_version: Option<String>,
    pub platform: String,
    pub channel: String,
    pub locale: Option<String>,
    pub brand: Option<BrandDto>,
    pub theme: ThemeDto,
    pub terminology: Value,
    pub features: Vec<FeatureDto>,
    pub screens: Vec<ScreenDto>,
    pub hidden_screens: Vec<HiddenScreenDto>,
    pub manifest: ManifestDto,
    pub update: UpdateDto,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PolicyDto {
    pub id: Uuid,
    pub brand_slug: Option<String>,
    pub module_code: Option<String>,
    pub feature_code: String,
    pub role_code: Option<String>,
    pub enabled: bool,
    pub min_app_version: Option<String>,
    pub rollout_percent: i16,
    pub channel: String,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PolicyRequest {
    #[serde(default)]
    pub brand_slug: Option<String>,
    #[serde(default)]
    pub module_code: Option<String>,
    pub feature_code: String,
    #[serde(default)]
    pub role_code: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub min_app_version: Option<String>,
    #[serde(default)]
    pub rollout_percent: Option<i16>,
    #[serde(default)]
    pub channel: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OtaChannelDto {
    pub id: Uuid,
    pub brand_slug: String,
    pub platform: String,
    pub channel: String,
    pub runtime_version: String,
    pub min_app_version: Option<String>,
    pub rollout_percent: i16,
    pub is_active: bool,
    pub release_notes: Option<String>,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OtaChannelRequest {
    pub brand_slug: String,
    pub platform: String,
    #[serde(default)]
    pub channel: Option<String>,
    pub runtime_version: String,
    #[serde(default)]
    pub min_app_version: Option<String>,
    #[serde(default)]
    pub rollout_percent: Option<i16>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub release_notes: Option<String>,
}

// ---------------------------------------------------------------------------
// Bootstrap
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/api/v1/mobile/bootstrap",
    tag = "Mobile",
    params(
        ("app_version" = String, Query, description = "Versi aplikasi yang berjalan"),
        ("runtime_version" = Option<String>, Query, description = "runtimeVersion Expo"),
        ("platform" = Option<String>, Query, description = "android atau ios"),
        ("channel" = Option<String>, Query, description = "development/preview/production"),
        ("capabilities" = Option<String>, Query, description = "Kapabilitas native dipisah koma"),
        ("install_id" = Option<String>, Query, description = "ID pemasangan untuk rollout"),
        ("brand" = Option<String>, Query, description = "Slug merek aplikasi"),
        ("locale" = Option<String>, Query, description = "Locale perangkat")
    ),
    responses((status = 200, body = ApiResponse<BootstrapDto>))
)]
pub async fn bootstrap(
    State(state): State<AppState>,
    auth: AuthContext,
    headers: HeaderMap,
    Query(query): Query<BootstrapQuery>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let renderer_version = query.renderer_version.unwrap_or(RENDERER_VERSION);
    if renderer_version != RENDERER_VERSION {
        return Err(AppError::bad_request(
            "RENDERER_UNSUPPORTED",
            format!(
                "Renderer versi {renderer_version} tidak didukung; gunakan versi {RENDERER_VERSION}."
            ),
        ));
    }
    let app_version = query.app_version.trim().to_string();
    if app_version.is_empty() || app_version.len() > 20 {
        return Err(AppError::bad_request(
            "APP_VERSION_INVALID",
            "app_version wajib diisi (maks 20 karakter).",
        ));
    }
    let platform = normalize_platform(query.platform.as_deref())?;
    let channel = normalize_channel(query.channel.as_deref())?;
    let capabilities: Vec<String> = query
        .capabilities
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect();
    let install_id = query
        .install_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&auth.user_id.to_string())
        .to_string();

    let installed: HashSet<String> = state
        .modules
        .get_enabled_modules(scope_type, scope_id)
        .await?
        .into_iter()
        .map(|module| module.as_str().to_string())
        .collect();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let brand = load_brand(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        query.brand.as_deref(),
    )
    .await?;
    let brand_slug = query
        .brand
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| brand.as_ref().map(|brand| brand.slug.clone()));

    let policies: Vec<PolicyRow> = sqlx::query_as(
        "SELECT brand_slug, module_code, feature_code, role_code, enabled,
                min_app_version, rollout_percent
         FROM core_mobile_feature_policies
         WHERE scope_type = $1 AND scope_id = $2 AND channel = $3
           AND (brand_slug IS NULL OR lower(brand_slug) = lower($4))
           AND (role_code IS NULL OR role_code = $5)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&channel)
    .bind(brand_slug.as_deref().unwrap_or(""))
    .bind(auth.role_code.as_deref().unwrap_or(""))
    .fetch_all(&mut *tx)
    .await?;

    let ota: Option<OtaRow> = if let Some(slug) = brand_slug.as_deref() {
        sqlx::query_as(
            "SELECT brand_slug, platform, channel, runtime_version, min_app_version,
                    rollout_percent, is_active, release_notes
             FROM core_mobile_ota_channels
             WHERE scope_type = $1 AND scope_id = $2 AND lower(brand_slug) = lower($3)
               AND platform = $4 AND channel = $5",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(slug)
        .bind(&platform)
        .bind(&channel)
        .fetch_optional(&mut *tx)
        .await?
    } else {
        None
    };

    let terminology = match auth.institution_id {
        Some(institution_id) => {
            let row = sqlx::query(
                "SELECT category, terminology_overrides FROM core_institutions WHERE id = $1",
            )
            .bind(institution_id)
            .fetch_optional(&mut *tx)
            .await?;
            match row {
                Some(row) => terminology_for(
                    row.get::<Option<String>, _>("category").as_deref(),
                    &row.get::<Value, _>("terminology_overrides"),
                ),
                None => terminology_for(None, &Value::Null),
            }
        }
        None => terminology_for(None, &Value::Null),
    };
    tx.commit().await?;

    let decisions: Vec<Decision> = FEATURES
        .iter()
        .map(|feature| {
            decide_feature(
                feature,
                &installed,
                &policies,
                &app_version,
                &capabilities,
                &install_id,
            )
        })
        .collect();
    let allowed: HashSet<&str> = decisions
        .iter()
        .filter(|decision| decision.allowed)
        .map(|decision| decision.key)
        .collect();

    let manifest_screens: Vec<Value> = visible_screens(&allowed);
    let screens: Vec<ScreenDto> = manifest_screens
        .iter()
        .map(|screen| ScreenDto {
            key: screen_str(screen, "key").to_string(),
            kind: screen_str(screen, "type").to_string(),
            title: screen_str(screen, "title").to_string(),
            renderer: screen_str(screen, "renderer").to_string(),
            feature: screen_feature(screen).to_string(),
            note: screen
                .get("note")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
        .collect();
    let hidden_screens: Vec<HiddenScreenDto> = all_screens()
        .iter()
        .filter(|screen| !allowed.contains(screen_feature(screen)))
        .filter_map(|screen| {
            let feature = screen_feature(screen);
            let decision = decisions.iter().find(|decision| decision.key == feature)?;
            Some(HiddenScreenDto {
                key: screen_str(screen, "key").to_string(),
                title: screen_str(screen, "title").to_string(),
                reason: decision.reason.unwrap_or("UNAVAILABLE").to_string(),
                message: decision.message.clone(),
            })
        })
        .collect();

    let manifest_payload = json!({
        "v": 1,
        "renderer_version": renderer_version,
        "ttl_seconds": MANIFEST_TTL_SECONDS,
        "channel": channel,
        "brand": brand_slug,
        "features": decisions
            .iter()
            .filter(|decision| decision.allowed)
            .map(|decision| decision.key)
            .collect::<Vec<_>>(),
        "screens": manifest_screens,
    })
    .to_string();
    let signed = crate::sso::sign_jws(&state.config, &manifest_payload)?;

    let latest_version = brand.as_ref().map(|brand| {
        if platform == "ios" {
            brand.latest_ios_version.clone()
        } else {
            brand.latest_android_version.clone()
        }
    });
    let latest_version = latest_version.flatten();
    let update = match ota {
        Some(row) => {
            let required = row
                .min_app_version
                .as_deref()
                .is_some_and(|minimum| version_lt(&app_version, minimum));
            UpdateDto {
                channel: row.channel,
                available: row.is_active && rollout_includes(&install_id, row.rollout_percent),
                required,
                runtime_version: Some(row.runtime_version),
                min_app_version: row.min_app_version,
                latest_version,
                rollout_percent: Some(row.rollout_percent),
                release_notes: row.release_notes,
            }
        }
        None => UpdateDto {
            channel: channel.clone(),
            available: false,
            required: false,
            runtime_version: None,
            min_app_version: None,
            latest_version,
            rollout_percent: None,
            release_notes: None,
        },
    };

    let primary_color = brand
        .as_ref()
        .map(|brand| brand.primary_color.clone())
        .unwrap_or_else(|| "#0F766E".to_string());
    let mut dto = BootstrapDto {
        server_time: String::new(),
        app_version,
        runtime_version: query.runtime_version,
        platform,
        channel,
        locale: query.locale,
        brand,
        theme: ThemeDto {
            primary_color,
            background_color: "#F8FAFC".to_string(),
            surface_color: "#FFFFFF".to_string(),
            text_color: "#0F172A".to_string(),
        },
        terminology,
        features: decisions
            .iter()
            .map(|decision| FeatureDto {
                key: decision.key.to_string(),
                label: FEATURES
                    .iter()
                    .find(|feature| feature.key == decision.key)
                    .map(|feature| feature.label.to_string())
                    .unwrap_or_else(|| decision.key.to_string()),
                modules: decision.modules.iter().map(|m| m.to_string()).collect(),
                enabled: decision.allowed,
                reason: decision.reason.map(str::to_string),
                message: decision.message.clone(),
            })
            .collect(),
        screens,
        hidden_screens,
        manifest: ManifestDto {
            payload: manifest_payload,
            alg: "EdDSA".to_string(),
            kid: signed.as_ref().map(|(kid, _)| kid.clone()),
            signature: signed.map(|(_, jws)| jws),
            renderer_version,
            ttl_seconds: MANIFEST_TTL_SECONDS,
        },
        update,
    };
    // ETag menutup seluruh isi kecuali server_time; 304 menghindari kirim ulang
    // manifest/kebijakan yang tidak berubah (T-275).
    let digest = Sha256::digest(
        serde_json::to_vec(&dto)
            .map_err(|_| AppError::Internal("gagal menyusun ETag bootstrap.".to_string()))?,
    );
    let etag = format!("\"{}\"", hex::encode(digest));
    let etag_value = HeaderValue::from_str(&etag)
        .map_err(|_| AppError::Internal("ETag bootstrap tidak sah.".to_string()))?;
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    if if_none_match.is_some_and(|value| {
        value
            .split(',')
            .any(|candidate| candidate.trim() == etag.as_str())
    }) {
        let mut response = StatusCode::NOT_MODIFIED.into_response();
        response.headers_mut().insert(header::ETAG, etag_value);
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=300"),
        );
        return Ok(response);
    }
    dto.server_time = Utc::now().to_rfc3339();
    let mut response = Json(ApiResponse::new(dto)).into_response();
    response.headers_mut().insert(header::ETAG, etag_value);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(response)
}

async fn load_brand(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    slug: Option<&str>,
) -> Result<Option<BrandDto>, AppError> {
    let slug = slug.map(str::trim).filter(|value| !value.is_empty());
    let row = sqlx::query(
        "SELECT brand_slug, app_display_name, primary_color_hex,
                latest_android_version, latest_ios_version
         FROM core_mobile_brand_configs
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR lower(brand_slug) = lower($3))
         ORDER BY brand_slug
         LIMIT 1",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(slug)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|row| BrandDto {
        slug: row.get("brand_slug"),
        display_name: row.get("app_display_name"),
        primary_color: row.get("primary_color_hex"),
        latest_android_version: row.get("latest_android_version"),
        latest_ios_version: row.get("latest_ios_version"),
    }))
}

// ---------------------------------------------------------------------------
// Kebijakan fitur (superadmin)
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/api/v1/mobile/feature-policies",
    tag = "Mobile",
    responses((status = 200, body = ApiResponse<Vec<PolicyDto>>))
)]
pub async fn list_policies(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PolicyDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, brand_slug, module_code, feature_code, role_code, enabled,
                min_app_version, rollout_percent, channel, updated_at
         FROM core_mobile_feature_policies
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY feature_code, channel, module_code NULLS FIRST",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|row| PolicyDto {
                id: row.get("id"),
                brand_slug: row.get("brand_slug"),
                module_code: row.get("module_code"),
                feature_code: row.get("feature_code"),
                role_code: row.get("role_code"),
                enabled: row.get("enabled"),
                min_app_version: row.get("min_app_version"),
                rollout_percent: row.get("rollout_percent"),
                channel: row.get("channel"),
                updated_at: row.get("updated_at"),
            })
            .collect(),
    )))
}

#[utoipa::path(
    put,
    path = "/api/v1/mobile/feature-policies",
    tag = "Mobile",
    request_body = PolicyRequest,
    responses((status = 200, body = ApiResponse<PolicyDto>))
)]
pub async fn put_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<PolicyRequest>,
) -> Result<Json<ApiResponse<PolicyDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let feature_code = clean_code(&payload.feature_code, 80, "feature_code")?;
    let brand_slug = payload
        .brand_slug
        .as_deref()
        .map(|value| clean_code(&value.to_ascii_lowercase(), 60, "brand_slug"))
        .transpose()?;
    let role_code = payload
        .role_code
        .as_deref()
        .map(|value| clean_code(&value.to_ascii_uppercase(), 60, "role_code"))
        .transpose()?;
    let module_code = match payload.module_code.as_deref() {
        Some(value) => {
            let code = clean_code(value, 60, "module_code")?;
            if !crate::module_catalog::builtin()
                .iter()
                .any(|module| module.id == code)
            {
                return Err(AppError::bad_request(
                    "MODULE_NOT_FOUND",
                    format!("Modul '{code}' tidak dikenali."),
                ));
            }
            Some(code)
        }
        None => None,
    };
    let channel = normalize_channel(payload.channel.as_deref())?;
    let rollout_percent = payload.rollout_percent.unwrap_or(100);
    if !(0..=100).contains(&rollout_percent) {
        return Err(AppError::bad_request(
            "ROLLOUT_INVALID",
            "rollout_percent harus 0–100.",
        ));
    }
    let min_app_version = payload
        .min_app_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| clean_code(value, 20, "min_app_version"))
        .transpose()?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Satu kombinasi = satu baris; NULL setara '' pada indeks unik.
    sqlx::query(
        "DELETE FROM core_mobile_feature_policies
         WHERE scope_type = $1 AND scope_id = $2
           AND COALESCE(brand_slug, '') = $3
           AND COALESCE(module_code, '') = $4
           AND feature_code = $5
           AND COALESCE(role_code, '') = $6
           AND channel = $7",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(brand_slug.as_deref().unwrap_or(""))
    .bind(module_code.as_deref().unwrap_or(""))
    .bind(&feature_code)
    .bind(role_code.as_deref().unwrap_or(""))
    .bind(&channel)
    .execute(&mut *tx)
    .await?;
    let id = Uuid::now_v7();
    let row = sqlx::query(
        "INSERT INTO core_mobile_feature_policies
            (id, scope_type, scope_id, brand_slug, module_code, feature_code, role_code,
             enabled, min_app_version, rollout_percent, channel, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         RETURNING id, brand_slug, module_code, feature_code, role_code, enabled,
                   min_app_version, rollout_percent, channel, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&brand_slug)
    .bind(&module_code)
    .bind(&feature_code)
    .bind(&role_code)
    .bind(payload.enabled)
    .bind(&min_app_version)
    .bind(rollout_percent)
    .bind(&channel)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_mobile_feature_policies",
            entity_id: id,
            action: "MOBILE_FEATURE_POLICY_SET",
            before_state: None,
            after_state: Some(json!({
                "feature_code": feature_code,
                "module_code": module_code,
                "brand_slug": brand_slug,
                "role_code": role_code,
                "enabled": payload.enabled,
                "min_app_version": min_app_version,
                "rollout_percent": rollout_percent,
                "channel": channel,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(PolicyDto {
        id,
        brand_slug: row.get("brand_slug"),
        module_code: row.get("module_code"),
        feature_code: row.get("feature_code"),
        role_code: row.get("role_code"),
        enabled: row.get("enabled"),
        min_app_version: row.get("min_app_version"),
        rollout_percent: row.get("rollout_percent"),
        channel: row.get("channel"),
        updated_at: row.get("updated_at"),
    })))
}

#[utoipa::path(
    delete,
    path = "/api/v1/mobile/feature-policies/{id}",
    tag = "Mobile",
    params(("id" = Uuid, Path, description = "ID kebijakan fitur")),
    responses((status = 200, body = ApiResponse<PolicyDto>))
)]
pub async fn remove_policy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PolicyDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        "DELETE FROM core_mobile_feature_policies
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING id, brand_slug, module_code, feature_code, role_code, enabled,
                   min_app_version, rollout_percent, channel, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MOBILE_POLICY_NOT_FOUND",
            "Kebijakan fitur tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_mobile_feature_policies",
            entity_id: id,
            action: "MOBILE_FEATURE_POLICY_REMOVED",
            before_state: Some(json!({
                "feature_code": row.get::<String, _>("feature_code"),
                "module_code": row.get::<Option<String>, _>("module_code"),
                "brand_slug": row.get::<Option<String>, _>("brand_slug"),
                "enabled": row.get::<bool, _>("enabled"),
            })),
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(PolicyDto {
        id,
        brand_slug: row.get("brand_slug"),
        module_code: row.get("module_code"),
        feature_code: row.get("feature_code"),
        role_code: row.get("role_code"),
        enabled: row.get("enabled"),
        min_app_version: row.get("min_app_version"),
        rollout_percent: row.get("rollout_percent"),
        channel: row.get("channel"),
        updated_at: row.get("updated_at"),
    })))
}

// ---------------------------------------------------------------------------
// Kanal OTA (superadmin)
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/api/v1/mobile/ota-channels",
    tag = "Mobile",
    responses((status = 200, body = ApiResponse<Vec<OtaChannelDto>>))
)]
pub async fn list_channels(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OtaChannelDto>>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, brand_slug, platform, channel, runtime_version, min_app_version,
                rollout_percent, is_active, release_notes, updated_at
         FROM core_mobile_ota_channels
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY brand_slug, platform, channel",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|row| OtaChannelDto {
                id: row.get("id"),
                brand_slug: row.get("brand_slug"),
                platform: row.get("platform"),
                channel: row.get("channel"),
                runtime_version: row.get("runtime_version"),
                min_app_version: row.get("min_app_version"),
                rollout_percent: row.get("rollout_percent"),
                is_active: row.get("is_active"),
                release_notes: row.get("release_notes"),
                updated_at: row.get("updated_at"),
            })
            .collect(),
    )))
}

#[utoipa::path(
    put,
    path = "/api/v1/mobile/ota-channels",
    tag = "Mobile",
    request_body = OtaChannelRequest,
    responses((status = 200, body = ApiResponse<OtaChannelDto>))
)]
pub async fn put_channel(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(payload): Json<OtaChannelRequest>,
) -> Result<Json<ApiResponse<OtaChannelDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let brand_slug = clean_code(&payload.brand_slug.to_ascii_lowercase(), 60, "brand_slug")?;
    let platform = normalize_platform(Some(&payload.platform))?;
    let channel = normalize_channel(payload.channel.as_deref())?;
    let runtime_version = clean_code(&payload.runtime_version, 40, "runtime_version")?;
    let min_app_version = payload
        .min_app_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| clean_code(value, 20, "min_app_version"))
        .transpose()?;
    let rollout_percent = payload.rollout_percent.unwrap_or(100);
    if !(0..=100).contains(&rollout_percent) {
        return Err(AppError::bad_request(
            "ROLLOUT_INVALID",
            "rollout_percent harus 0–100.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO core_mobile_ota_channels
            (id, scope_type, scope_id, brand_slug, platform, channel, runtime_version,
             min_app_version, rollout_percent, is_active, release_notes, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (scope_type, scope_id, brand_slug, platform, channel) DO UPDATE
         SET runtime_version = EXCLUDED.runtime_version,
             min_app_version = EXCLUDED.min_app_version,
             rollout_percent = EXCLUDED.rollout_percent,
             is_active = EXCLUDED.is_active,
             release_notes = EXCLUDED.release_notes,
             updated_by = EXCLUDED.updated_by,
             updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&brand_slug)
    .bind(&platform)
    .bind(&channel)
    .bind(&runtime_version)
    .bind(&min_app_version)
    .bind(rollout_percent)
    .bind(payload.is_active)
    .bind(&payload.release_notes)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_mobile_ota_channels",
            entity_id: id,
            action: "MOBILE_OTA_CHANNEL_SET",
            before_state: None,
            after_state: Some(json!({
                "brand_slug": brand_slug,
                "platform": platform,
                "channel": channel,
                "runtime_version": runtime_version,
                "min_app_version": min_app_version,
                "rollout_percent": rollout_percent,
                "is_active": payload.is_active,
            })),
            ip_address: None,
        },
    )
    .await?;
    let row = sqlx::query(
        "SELECT id, brand_slug, platform, channel, runtime_version, min_app_version,
                rollout_percent, is_active, release_notes, updated_at
         FROM core_mobile_ota_channels WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(OtaChannelDto {
        id,
        brand_slug: row.get("brand_slug"),
        platform: row.get("platform"),
        channel: row.get("channel"),
        runtime_version: row.get("runtime_version"),
        min_app_version: row.get("min_app_version"),
        rollout_percent: row.get("rollout_percent"),
        is_active: row.get("is_active"),
        release_notes: row.get("release_notes"),
        updated_at: row.get("updated_at"),
    })))
}

#[utoipa::path(
    delete,
    path = "/api/v1/mobile/ota-channels/{id}",
    tag = "Mobile",
    params(("id" = Uuid, Path, description = "ID kanal OTA")),
    responses((status = 200, body = ApiResponse<OtaChannelDto>))
)]
pub async fn remove_channel(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<OtaChannelDto>>, AppError> {
    ensure_admin(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query(
        "DELETE FROM core_mobile_ota_channels
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING id, brand_slug, platform, channel, runtime_version, min_app_version,
                   rollout_percent, is_active, release_notes, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MOBILE_OTA_NOT_FOUND",
            "Kanal OTA tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_mobile_ota_channels",
            entity_id: id,
            action: "MOBILE_OTA_CHANNEL_REMOVED",
            before_state: Some(json!({
                "brand_slug": row.get::<String, _>("brand_slug"),
                "platform": row.get::<String, _>("platform"),
                "channel": row.get::<String, _>("channel"),
                "runtime_version": row.get::<String, _>("runtime_version"),
            })),
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(OtaChannelDto {
        id,
        brand_slug: row.get("brand_slug"),
        platform: row.get("platform"),
        channel: row.get("channel"),
        runtime_version: row.get("runtime_version"),
        min_app_version: row.get("min_app_version"),
        rollout_percent: row.get("rollout_percent"),
        is_active: row.get("is_active"),
        release_notes: row.get("release_notes"),
        updated_at: row.get("updated_at"),
    })))
}

// ---------------------------------------------------------------------------
// Validasi
// ---------------------------------------------------------------------------

fn normalize_platform(value: Option<&str>) -> Result<String, AppError> {
    let value = value.unwrap_or("android").trim().to_ascii_lowercase();
    match value.as_str() {
        "android" | "ios" => Ok(value),
        _ => Err(AppError::bad_request(
            "PLATFORM_INVALID",
            "platform harus android atau ios.",
        )),
    }
}

fn normalize_channel(value: Option<&str>) -> Result<String, AppError> {
    let value = value.unwrap_or("production").trim().to_ascii_lowercase();
    match value.as_str() {
        "development" | "preview" | "production" => Ok(value),
        _ => Err(AppError::bad_request(
            "CHANNEL_INVALID",
            "channel harus development, preview, atau production.",
        )),
    }
}

fn clean_code(value: &str, max: usize, field: &str) -> Result<String, AppError> {
    let value = value.trim().to_string();
    if value.is_empty() || value.len() > max {
        return Err(AppError::bad_request(
            "MOBILE_FIELD_INVALID",
            format!("{field} wajib diisi (maks {max} karakter)."),
        ));
    }
    Ok(value)
}

fn ensure_admin(auth: &AuthContext) -> Result<(), AppError> {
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
            "Hanya Admin ruang kerja atau Superadmin yang dapat mengatur kebijakan aplikasi.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(codes: &[&str]) -> HashSet<String> {
        codes.iter().map(|code| code.to_string()).collect()
    }

    fn feature(key: &'static str) -> &'static FeatureSpec {
        FEATURES
            .iter()
            .find(|feature| feature.key == key)
            .expect("fitur uji")
    }

    fn policy(feature_code: &str, enabled: bool) -> PolicyRow {
        PolicyRow {
            brand_slug: None,
            module_code: None,
            feature_code: feature_code.to_string(),
            role_code: None,
            enabled,
            min_app_version: None,
            rollout_percent: 100,
        }
    }

    #[test]
    fn versi_dibandingkan_per_segmen() {
        assert!(version_lt("1.2.9", "1.2.10"));
        assert!(version_lt("1.2", "1.3.0"));
        assert!(!version_lt("1.3.0", "1.3"));
        assert!(!version_lt("v2.0.0", "1.9.9"));
    }

    #[test]
    fn rollout_deterministik_dan_dalam_rentang() {
        let bucket = rollout_bucket("perangkat-uji");
        assert_eq!(bucket, rollout_bucket("perangkat-uji"));
        assert!((0..100).contains(&bucket));
        assert!(!rollout_includes("perangkat-uji", 0));
        assert!(rollout_includes("perangkat-uji", 100));
    }

    #[test]
    fn modul_tidak_terpasang_menyembunyikan_fitur() {
        let decision = decide_feature(
            feature("absen"),
            &installed(&["academic"]),
            &[],
            "1.0.0",
            &["location".into(), "camera".into()],
            "uji",
        );
        assert!(!decision.allowed);
        assert_eq!(decision.reason, Some("MODULE_NOT_INSTALLED"));
    }

    #[test]
    fn kapabilitas_native_wajib_ada() {
        let decision = decide_feature(
            feature("ecard.tap"),
            &installed(&["id_cards"]),
            &[],
            "1.0.0",
            &[],
            "uji",
        );
        assert!(!decision.allowed);
        assert_eq!(decision.reason, Some("CAPABILITY_MISSING"));

        let supported = decide_feature(
            feature("ecard.tap"),
            &installed(&["id_cards"]),
            &[],
            "1.0.0",
            &["nfc".into()],
            "uji",
        );
        assert!(supported.allowed);
    }

    #[test]
    fn kebijakan_menonaktifkan_fitur_dan_versi_minimum() {
        let disabled = decide_feature(
            feature("wallet"),
            &installed(&["wallet"]),
            &[policy("wallet", false)],
            "1.0.0",
            &[],
            "uji",
        );
        assert_eq!(disabled.reason, Some("FEATURE_DISABLED"));

        let mut minimum = policy("wallet", true);
        minimum.min_app_version = Some("2.0.0".to_string());
        let older = decide_feature(
            feature("wallet"),
            &installed(&["wallet"]),
            &[minimum],
            "1.5.0",
            &[],
            "uji",
        );
        assert_eq!(older.reason, Some("MIN_APP_VERSION"));
    }

    #[test]
    fn manifest_layar_valid_dan_kompatibel() {
        let screens = all_screens();
        let keys: HashSet<&str> = screens
            .iter()
            .map(|screen| screen_str(screen, "key"))
            .collect();
        assert_eq!(keys.len(), screens.len(), "kunci layar unik");
        assert!(keys.contains("my_invoices"));
        for screen in screens {
            let feature = screen_feature(screen);
            assert!(
                FEATURES.iter().any(|item| item.key == feature),
                "fitur {feature} tidak dikenal"
            );
            assert!(
                ["list", "detail", "form", "dashboard", "approval", "scan"]
                    .contains(&screen_str(screen, "type")),
                "tipe layar tidak dikenal"
            );
            let renderer = screen_str(screen, "renderer");
            assert!(["sdui", "native"].contains(&renderer));
            assert!(screen["capabilities"].is_array());
            if renderer == "sdui" {
                let allowlist = screen["allowlist"]
                    .as_array()
                    .expect("allowlist layar SDUI");
                assert!(!allowlist.is_empty());
                for rule in allowlist {
                    let rule = rule.as_str().expect("aturan allowlist string");
                    assert!(
                        ["GET ", "POST ", "PUT ", "PATCH ", "DELETE "]
                            .iter()
                            .any(|method| rule.starts_with(method)),
                        "aturan allowlist tidak sah: {rule}"
                    );
                }
            }
        }
        let native: Vec<&str> = screens
            .iter()
            .filter(|screen| screen_str(screen, "renderer") == "native")
            .map(|screen| screen_str(screen, "key"))
            .collect();
        assert!(native.contains(&"absen"));
        assert!(native.contains(&"ecard"));
        assert!(
            !native.contains(&"approvals")
                && !native.contains(&"expenses")
                && !native.contains(&"wallet")
                && !native.contains(&"operasional")
        );
    }

    #[test]
    fn manifest_memfilter_layar_berdasarkan_fitur() {
        let allowed: HashSet<&str> = ["my_invoices"].into_iter().collect();
        let screens = visible_screens(&allowed);
        let keys: Vec<&str> = screens
            .iter()
            .map(|screen| screen_str(screen, "key"))
            .collect();
        assert_eq!(keys, vec!["my_invoices"]);
        assert!(visible_screens(&HashSet::new()).is_empty());
    }

    #[test]
    fn kebijakan_paling_spesifik_menang() {
        let mut specific = policy("wallet", false);
        specific.module_code = Some("wallet".to_string());
        specific.role_code = Some("TEACHER".to_string());
        let decision = decide_feature(
            feature("wallet"),
            &installed(&["wallet"]),
            &[policy("wallet", true), specific],
            "1.0.0",
            &[],
            "uji",
        );
        assert_eq!(decision.reason, Some("FEATURE_DISABLED"));
    }
}

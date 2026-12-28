//! Mobile app bootstrap.
//!
//! One read endpoint gives the app the list of features/screens that apply to its
//! brand, role, app version, channel, and the device's native capabilities;
//! the screen manifest is signed (Ed25519 JWS) when the SSO signing key
//! is configured. Feature and OTA channel policies are set by the superadmin and apply
//! on the next sync without a store release.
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
use edutren_shared::{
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
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, auth_grants, is_portal_context, require_permission},
    state::AppState,
};

/// SDUI renderer versions known to the server. The client sends
/// `renderer_version` and rejects manifests with an unknown version.
pub const RENDERER_VERSION: u32 = 1;
/// TTL cache manifest/ETag di klien (detik).
pub const MANIFEST_TTL_SECONDS: u64 = 300;

/// Server-driven screen manifest. One JSON file holding all
/// screens that can be added without a store release; bootstrap filters them by
/// the allowed features and then signs them as a JWS.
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

/// What the signed-in role may open. The routes still check it; this only keeps the app from
/// offering screens and buttons that would be refused.
struct Viewer<'a> {
    portal: bool,
    /// At the foundation there are no pupils and no school gate.
    institution: bool,
    grants: &'a dyn Fn(Permission) -> bool,
}

impl Viewer<'_> {
    /// `needs` of a screen, form, or button: any one permission is enough, none means everyone.
    fn may(&self, part: &Value) -> bool {
        let Some(needs) = part.get("needs").and_then(Value::as_array) else {
            return true;
        };
        needs
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|code| code.parse::<Permission>().ok())
            .any(|permission| (self.grants)(permission))
    }

    fn sees(&self, screen: &Value) -> bool {
        let audience = match screen_str(screen, "audience") {
            "PORTAL" => self.portal,
            "STAFF" => !self.portal,
            "INSTITUTION_STAFF" => !self.portal && self.institution,
            _ => true,
        };
        audience && self.may(screen)
    }

    fn keep(&self, parts: &mut Value) {
        if let Some(parts) = parts.as_array_mut() {
            parts.retain(|part| self.may(part));
        }
    }

    /// The screen without the forms and row buttons this role may not use.
    fn trim(&self, screen: &Value) -> Value {
        let mut screen = screen.clone();
        if let Some(forms) = screen.get_mut("forms") {
            self.keep(forms);
        }
        for load in screen
            .get_mut("loads")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(actions) = load.get_mut("row_actions") {
                self.keep(actions);
            }
        }
        screen
    }
}

fn visible_screens(allowed: &HashSet<&str>, viewer: &Viewer) -> Vec<Value> {
    all_screens()
        .iter()
        .filter(|screen| allowed.contains(screen_feature(screen)) && viewer.sees(screen))
        .map(|screen| viewer.trim(screen))
        .collect()
}

pub struct FeatureSpec {
    key: &'static str,
    label: &'static str,
    /// Any one of these must be installed; empty means the feature belongs to the core.
    modules: &'static [&'static str],
    capabilities: &'static [&'static str],
}

const FEATURES: &[FeatureSpec] = &[
    FeatureSpec {
        key: "absen",
        label: "Presensi",
        modules: &["attendance"],
        capabilities: &["location"],
    },
    FeatureSpec {
        key: "my_attendance",
        label: "Kehadiran",
        modules: &["attendance"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "my_invoices",
        label: "Tagihan",
        modules: &["invoicing"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "schedules",
        label: "Jadwal pelajaran",
        modules: &["academic"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "grades",
        label: "Nilai",
        modules: &["academic"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "discipline",
        label: "Poin pelanggaran",
        modules: &["discipline"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "wallet",
        label: "Dompet",
        modules: &["wallet"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "ecard",
        label: "Kartu identitas",
        modules: &["id_cards"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "approvals",
        label: "Persetujuan",
        modules: &["approvals"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "expenses",
        label: "Klaim nota",
        modules: &["expenses"],
        capabilities: &["camera"],
    },
    FeatureSpec {
        key: "time_off",
        label: "Cuti dan izin",
        modules: &["time_off"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "payslips",
        label: "Slip gaji",
        modules: &["payroll"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "sign",
        label: "Dokumen resmi",
        modules: &["sign"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "operasional",
        label: "Penggajian",
        modules: &["payroll"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "journals",
        label: "Jurnal",
        modules: &["accounting"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "feeder",
        label: "Antrean feeder",
        modules: &["pddikti_connector"],
        capabilities: &[],
    },
    FeatureSpec {
        key: "notifications",
        label: "Pemberitahuan",
        modules: &[],
        capabilities: &[],
    },
    FeatureSpec {
        key: "ecard.tap",
        label: "Tap kartu (NFC)",
        modules: &["id_cards"],
        capabilities: &["nfc"],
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
// Feature decisions (pure functions, used by bootstrap and tests)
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

/// `1.2.10` > `1.2.9`; non-numeric segments count as 0.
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

/// Deterministic per-device rollout percentage: 0–99.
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

/// The most specific policy wins: the row with more filled columns.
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
    if !feature.modules.is_empty()
        && !feature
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

/// OTA channel that applies to this device; `None` = no update.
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
    /// Client SDUI renderer version (default 1).
    #[serde(default)]
    pub renderer_version: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BrandDto {
    pub slug: String,
    pub display_name: String,
    pub primary_color: String,
    /// Path under the API base (`/public/brand-assets/…`); null without a logo.
    pub logo_path: Option<String>,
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
    /// Signed canonical JSON (SDUI screens + features).
    pub payload: String,
    pub alg: String,
    pub kid: Option<String>,
    /// Compact JWS `header.payload.signature`; empty when the key is not set yet.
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

    let requested_brand = query
        .brand
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut sys_tx = begin_system_tx(&state.pool).await?;
    let brand =
        crate::branding::workspace_brand(&mut sys_tx, scope_type, scope_id, requested_brand)
            .await?;
    sys_tx.commit().await?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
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

    let viewer = Viewer {
        portal: is_portal_context(&auth),
        institution: auth.institution_id.is_some(),
        grants: &|permission| auth.is_superadmin || auth_grants(&auth, permission),
    };
    let manifest_screens: Vec<Value> = visible_screens(&allowed, &viewer);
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
        .filter(|screen| !allowed.contains(screen_feature(screen)) && viewer.sees(screen))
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

    // Store versions belong to the institution's own app, not to the official app.
    let latest_version = brand
        .as_ref()
        .filter(|_| requested_brand.is_some())
        .map(|brand| {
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
        brand: brand.map(|brand| BrandDto {
            slug: brand.slug,
            display_name: brand.display_name,
            primary_color: brand.primary_color,
            logo_path: brand.logo_path,
            latest_android_version: brand.latest_android_version,
            latest_ios_version: brand.latest_ios_version,
        }),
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
    // The ETag covers all content except server_time; 304 avoids resending an
    // unchanged manifest/policy.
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

// ---------------------------------------------------------------------------
// Feature policy (superadmin)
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
    // One combination = one row; NULL equals '' in the unique index.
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
        let known = |part: &Value| {
            part.get("needs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .all(|code| {
                    code.as_str()
                        .is_some_and(|c| c.parse::<Permission>().is_ok())
                })
        };
        for screen in screens {
            assert!(
                ["ALL", "STAFF", "INSTITUTION_STAFF", "PORTAL"]
                    .contains(&screen_str(screen, "audience")),
                "audience {}",
                screen["key"]
            );
            assert!(known(screen), "izin layar {}", screen["key"]);
            for form in screen["forms"].as_array().into_iter().flatten() {
                assert!(known(form), "izin formulir {}", form["id"]);
            }
            for load in screen["loads"].as_array().into_iter().flatten() {
                for action in load["row_actions"].as_array().into_iter().flatten() {
                    assert!(known(action), "izin tombol {}", action["label"]);
                }
            }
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

    fn screens_of(role: &str, portal: bool) -> Vec<Value> {
        let allowed: HashSet<&str> = FEATURES.iter().map(|feature| feature.key).collect();
        let grants = |permission| crate::permissions::role_grants(Some(role), permission);
        visible_screens(
            &allowed,
            &Viewer {
                portal,
                institution: role != "FOUNDATION_ADMIN",
                grants: &grants,
            },
        )
    }

    fn keys(screens: &[Value]) -> Vec<&str> {
        screens
            .iter()
            .map(|screen| screen_str(screen, "key"))
            .collect()
    }

    #[test]
    fn manifest_memfilter_layar_berdasarkan_fitur() {
        let everyone = Viewer {
            portal: true,
            institution: true,
            grants: &|_| true,
        };
        let allowed: HashSet<&str> = ["my_invoices"].into_iter().collect();
        assert_eq!(
            keys(&visible_screens(&allowed, &everyone)),
            vec!["my_invoices"]
        );
        assert!(visible_screens(&HashSet::new(), &everyone).is_empty());
    }

    #[test]
    fn each_role_only_gets_screens_it_can_open() {
        let guardian = screens_of("GUARDIAN", true);
        assert!(keys(&guardian).contains(&"my_invoices"));
        assert!(keys(&guardian).contains(&"wallet"));
        for staff_only in ["absen", "approvals", "expenses", "sign", "wallet_topup"] {
            assert!(!keys(&guardian).contains(&staff_only), "{staff_only}");
        }

        let teacher = screens_of("TEACHER", false);
        assert!(keys(&teacher).contains(&"absen"));
        assert!(keys(&teacher).contains(&"expenses"));
        for other in ["wallet", "sign", "wallet_topup", "operasional", "feeder"] {
            assert!(!keys(&teacher).contains(&other), "{other}");
        }

        assert!(!keys(&screens_of("FOUNDATION_ADMIN", false)).contains(&"absen"));

        // A head reads payroll but may not open a new period.
        let form_count = |screens: &[Value]| {
            screens
                .iter()
                .find(|screen| screen["key"] == "operasional")
                .expect("layar penggajian")["forms"]
                .as_array()
                .map_or(0, Vec::len)
        };
        assert_eq!(form_count(&screens_of("PRINCIPAL", false)), 0);
        assert_eq!(form_count(&screens_of("TREASURER", false)), 1);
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

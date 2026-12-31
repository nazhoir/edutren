//! `/api/v1/settings`: workspace settings that have real consumers (K-51).
//!
//! Key allowlist — every key below is read by product code:
//! - `notification_digest`: daily notification digest preference. Read by
//!   `notifications::digest_enabled` and used by the notification delivery worker.
//! - `session_timeout_minutes`: admin session idle limit (5–480). Enforced when a session is
//!   renewed (`POST /auth/refresh`) through `settings::idle_limit_minutes`, and by the web.
//! - `maintenance_banner`: maintenance banner text (max 500 characters)
//!   returned by `GET /api/v1/system/status` to show to all users.
//! - `print_profile`: letterhead, paper size, margins, and font for all
//!   administrative printouts. Validated by `print_profile::validate`, read by all
//!   workspace members through `GET /api/v1/print-profile`.
//!
//! Other keys (e.g. `identitas`, `penomoran`, `mobile`, `pembayaran`, `keamanan`)
//! were removed: identity information lives in `/onboarding`, numbering in `/numbering`,
//! app branding in `/mobile`, payments in the invoicing module, MFA in `/auth/mfa/*`.
//! Writing an unregistered key is rejected with `SETTING_KEY_NOT_ALLOWED` so there are
//! no more settings that are "saved but have no effect".
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission, role_grants},
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize)]
pub struct SettingDto {
    pub setting_key: String,
    pub value: Value,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertSettingRequest {
    pub value: Value,
}

pub fn settings_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_settings))
        .route(
            "/attendance-location",
            get(get_attendance_location).put(put_attendance_location),
        )
        .route(
            "/{key}",
            get(get_setting).put(put_setting).delete(delete_setting),
        )
}

/// Point and radius that phone attendance is measured against (`mod-attendance`).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct AttendanceLocation {
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub radius_m: i32,
}

impl AttendanceLocation {
    fn validate(&self) -> Result<(), AppError> {
        let in_range = |value: Option<f64>, limit: f64| {
            value.is_none_or(|value| (-limit..=limit).contains(&value))
        };
        if self.latitude.is_some() != self.longitude.is_some()
            || !in_range(self.latitude, 90.0)
            || !in_range(self.longitude, 180.0)
        {
            return Err(AppError::bad_request(
                "LOCATION_INVALID",
                "Isi garis lintang (-90 sampai 90) dan garis bujur (-180 sampai 180), atau kosongkan keduanya.",
            ));
        }
        if !(20..=5000).contains(&self.radius_m) {
            return Err(AppError::bad_request(
                "LOCATION_RADIUS_INVALID",
                "Jarak harus antara 20 dan 5000 meter.",
            ));
        }
        Ok(())
    }
}

fn location_institution(auth: &AuthContext) -> Result<Uuid, AppError> {
    require_permission(auth, Permission::Manage)?;
    auth.institution_id.ok_or_else(|| {
        AppError::bad_request(
            "INSTITUTION_REQUIRED",
            "Lokasi presensi diatur per lembaga. Pilih ruang kerja lembaga dulu.",
        )
    })
}

const LOCATION_SQL: &str = "SELECT latitude::float8 AS latitude, longitude::float8 AS longitude,
        geofence_radius_m AS radius_m FROM core_institutions WHERE id = $1";

async fn get_attendance_location(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<AttendanceLocation>>, AppError> {
    let institution_id = location_institution(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as(LOCATION_SQL)
        .bind(institution_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn put_attendance_location(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AttendanceLocation>,
) -> Result<Json<ApiResponse<AttendanceLocation>>, AppError> {
    let institution_id = location_institution(&auth)?;
    req.validate()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before: AttendanceLocation = sqlx::query_as(LOCATION_SQL)
        .bind(institution_id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE core_institutions
         SET latitude = $2::float8, longitude = $3::float8, geofence_radius_m = $4
         WHERE id = $1",
    )
    .bind(institution_id)
    .bind(req.latitude)
    .bind(req.longitude)
    .bind(req.radius_m)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_institutions",
            entity_id: institution_id,
            action: "ATTENDANCE_LOCATION_UPDATED",
            before_state: AuditRecorder::to_json_opt(Some(&before)),
            after_state: AuditRecorder::to_json_opt(Some(&req)),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(req)))
}

/// Metadata of one allowed setting key.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SettingKeySpec {
    pub key: &'static str,
    pub kind: SettingKind,
    pub reader: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SettingKind {
    Boolean,
    Integer {
        min: i64,
        max: i64,
    },
    Text {
        max_len: usize,
    },
    /// Print profile object, checked by `print_profile::validate`.
    PrintProfile,
}

/// Allowlist of `core_settings` keys with their readers (K-51).
pub const SETTING_KEYS: &[SettingKeySpec] = &[
    SettingKeySpec {
        key: "notification_digest",
        kind: SettingKind::Boolean,
        reader: "notifications::digest_enabled (email ditahan untuk job core.notification_digest)",
    },
    SettingKeySpec {
        key: "session_timeout_minutes",
        kind: SettingKind::Integer { min: 5, max: 480 },
        reader: "POST /auth/refresh: settings::idle_limit_minutes",
    },
    SettingKeySpec {
        key: "maintenance_banner",
        kind: SettingKind::Text { max_len: 500 },
        reader: "GET /api/v1/system/status (spanduk untuk semua pengguna)",
    },
    SettingKeySpec {
        key: crate::print_profile::SETTING_KEY,
        kind: SettingKind::PrintProfile,
        reader: "GET /api/v1/print-profile (kop dan pengaturan cetak di web)",
    },
];

pub fn setting_spec(key: &str) -> Option<&'static SettingKeySpec> {
    SETTING_KEYS.iter().find(|spec| spec.key == key)
}

/// Validates a value against the type of its allowlisted key.
pub fn validate_setting_value(spec: &SettingKeySpec, value: &Value) -> Result<(), AppError> {
    match spec.kind {
        SettingKind::PrintProfile => crate::print_profile::validate(value)?,
        SettingKind::Boolean => {
            if !value.is_boolean() {
                return Err(AppError::bad_request(
                    "SETTING_INVALID_VALUE",
                    format!("Nilai `{}` harus true atau false.", spec.key),
                ));
            }
        }
        SettingKind::Integer { min, max } => {
            let Some(number) = value.as_i64() else {
                return Err(AppError::bad_request(
                    "SETTING_INVALID_VALUE",
                    format!("Nilai `{}` harus bilangan bulat.", spec.key),
                ));
            };
            if number < min || number > max {
                return Err(AppError::bad_request(
                    "SETTING_INVALID_VALUE",
                    format!("Nilai `{}` harus antara {min} dan {max}.", spec.key),
                ));
            }
        }
        SettingKind::Text { max_len } => {
            let Some(text) = value.as_str() else {
                return Err(AppError::bad_request(
                    "SETTING_INVALID_VALUE",
                    format!("Nilai `{}` harus teks.", spec.key),
                ));
            };
            if text.chars().count() > max_len {
                return Err(AppError::bad_request(
                    "SETTING_INVALID_VALUE",
                    format!("Nilai `{}` maksimal {max_len} karakter.", spec.key),
                ));
            }
        }
    }
    Ok(())
}

/// Read the active workspace's settings.
pub async fn read_value(
    state: &AppState,
    auth: &AuthContext,
    key: &str,
) -> Result<Option<Value>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let value: Option<Value> = sqlx::query_scalar(
        "SELECT value FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(key)
    .fetch_optional(&state.pool)
    .await?;
    Ok(value)
}

/// Is the daily notification digest on? Default `false` (event notifications only).
/// Reader of the `notification_digest` key; returns `true` when the workspace admin
/// has enabled the digest preference.
pub async fn digest_enabled(state: &AppState, scope_type: &str, scope_id: Uuid) -> bool {
    let stored: Option<Value> = sqlx::query_scalar(
        "SELECT value FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = 'notification_digest'",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await
    .ok()
    .flatten();
    stored.and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Minutes an administrator's session may lie unused in this workspace; `None` = no limit, or a
/// role the limit does not apply to. Reader of the `session_timeout_minutes` key: the token
/// renewal refuses an older session, and the web signs out on its own at that moment.
pub async fn idle_limit_minutes(
    state: &AppState,
    scope_type: ScopeType,
    scope_id: Uuid,
    role_code: Option<&str>,
) -> Result<Option<i64>, AppError> {
    if !role_grants(role_code, Permission::Manage) {
        return Ok(None);
    }
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let value: Option<Value> = sqlx::query_scalar(
        "SELECT value FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = 'session_timeout_minutes'",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(value.and_then(|value| value.as_i64()))
}

async fn list_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SettingDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT setting_key, value, updated_at FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY setting_key",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|r| SettingDto {
                setting_key: r.get("setting_key"),
                value: r.get("value"),
                updated_at: r.get("updated_at"),
            })
            .collect(),
    )))
}

async fn get_setting(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(key): Path<String>,
) -> Result<Json<ApiResponse<SettingDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "SELECT setting_key, value, updated_at FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&key)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Setelan tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SettingDto {
        setting_key: r.get("setting_key"),
        value: r.get("value"),
        updated_at: r.get("updated_at"),
    })))
}

async fn put_setting(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(key): Path<String>,
    Json(req): Json<UpsertSettingRequest>,
) -> Result<Json<ApiResponse<SettingDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let Some(spec) = setting_spec(&key) else {
        return Err(AppError::bad_request(
            "SETTING_KEY_NOT_ALLOWED",
            "Kunci setelan tidak dikenali atau sudah dihapus. Pengaturan identitas ada di Profil & lembaga, penomoran di Nomor induk, merek aplikasi di Aplikasi mobile, pembayaran di modul tagihan, dan MFA di tab Keamanan.",
        ));
    };
    validate_setting_value(spec, &req.value)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO core_settings (id, scope_type, scope_id, setting_key, value, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope_id, setting_key) DO UPDATE SET
            value = EXCLUDED.value,
            updated_by = EXCLUDED.updated_by,
            updated_at = NOW()
         RETURNING setting_key, value, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&key)
    .bind(&req.value)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_settings",
            entity_id: id,
            action: "SETTING_UPDATED",
            before_state: None,
            after_state: Some(serde_json::json!({ "setting_key": key, "value": req.value })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SettingDto {
        setting_key: r.get("setting_key"),
        value: r.get("value"),
        updated_at: r.get("updated_at"),
    })))
}

async fn delete_setting(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(key): Path<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    if setting_spec(&key).is_none() {
        return Err(AppError::bad_request(
            "SETTING_KEY_NOT_ALLOWED",
            "Kunci setelan tidak dikenali atau sudah dihapus.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let removed = sqlx::query(
        "DELETE FROM core_settings WHERE scope_type = $1 AND scope_id = $2 AND setting_key = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&key)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "deleted": removed > 0,
        "setting_key": key,
    }))))
}

/// `GET /api/v1/system/status` — public status (no authentication) read by
/// clients when a page loads: the maintenance banner from the `maintenance_banner` key
/// (the newest entry with a non-empty text value; this key is instance-level).
#[derive(Debug, Serialize)]
pub struct SystemStatusDto {
    pub maintenance_banner: Option<String>,
}

pub async fn system_status(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<SystemStatusDto>>, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let banner: Option<String> = sqlx::query_scalar(
        "SELECT value #>> '{}' FROM core_settings
         WHERE setting_key = 'maintenance_banner'
           AND jsonb_typeof(value) = 'string'
           AND value #>> '{}' <> ''
         ORDER BY updated_at DESC
         LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SystemStatusDto {
        maintenance_banner: banner,
    })))
}

pub fn status_router() -> Router<AppState> {
    Router::new().route("/status", get(system_status))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn whitelist_has_reader_and_rejects_removed_keys() {
        for spec in SETTING_KEYS {
            assert!(!spec.reader.is_empty(), "kunci {} tanpa pembaca", spec.key);
        }
        assert!(setting_spec("notification_digest").is_some());
        assert!(setting_spec("session_timeout_minutes").is_some());
        assert!(setting_spec("maintenance_banner").is_some());
        for removed in ["identitas", "penomoran", "mobile", "pembayaran", "keamanan"] {
            assert!(
                setting_spec(removed).is_none(),
                "kunci mati {removed} masih diizinkan"
            );
        }
    }

    #[test]
    fn attendance_location_needs_both_coordinates() {
        let at = |latitude, longitude, radius_m| AttendanceLocation {
            latitude,
            longitude,
            radius_m,
        };
        assert!(at(Some(-6.2), Some(106.8), 100).validate().is_ok());
        assert!(at(None, None, 100).validate().is_ok());
        assert!(at(Some(-6.2), None, 100).validate().is_err());
        assert!(at(Some(-96.2), Some(106.8), 100).validate().is_err());
        assert!(at(Some(-6.2), Some(106.8), 5).validate().is_err());
    }

    #[test]
    fn validates_values_by_kind() {
        let digest = setting_spec("notification_digest").unwrap();
        assert!(validate_setting_value(digest, &json!(true)).is_ok());
        assert!(validate_setting_value(digest, &json!("ya")).is_err());

        let timeout = setting_spec("session_timeout_minutes").unwrap();
        assert!(validate_setting_value(timeout, &json!(30)).is_ok());
        assert!(validate_setting_value(timeout, &json!(1)).is_err());
        assert!(validate_setting_value(timeout, &json!(1000)).is_err());
        assert!(validate_setting_value(timeout, &json!(1.5)).is_err());

        let banner = setting_spec("maintenance_banner").unwrap();
        assert!(validate_setting_value(banner, &json!("")).is_ok());
        assert!(validate_setting_value(banner, &json!("x".repeat(501))).is_err());
        assert!(validate_setting_value(banner, &json!(12)).is_err());
    }
}

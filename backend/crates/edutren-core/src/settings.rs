//! `/api/v1/settings`: setelan ruang kerja yang punya konsumen nyata (K-51).
//!
//! Daftar putih kunci — setiap kunci di bawah ini dibaca oleh kode produk:
//! - `notification_digest`: preferensi ringkasan harian notifikasi. Dibaca
//!   `notifications::digest_enabled` dan dipakai worker pengirim notifikasi.
//! - `session_timeout_minutes`: batas diam sesi admin (1–480). Dibaca middleware
//!   sesi melalui `settings::session_timeout_minutes` sebagai nilai bawaan.
//! - `maintenance_banner`: teks spanduk pemeliharaan (maks 500 karakter) yang
//!   dikembalikan `GET /api/v1/system/status` untuk ditampilkan ke semua pengguna.
//! - `print_profile`: kop surat, ukuran kertas, margin, dan huruf untuk semua
//!   cetakan administrasi. Divalidasi `print_profile::validate`, dibaca semua
//!   anggota ruang kerja lewat `GET /api/v1/print-profile`.
//!
//! Kunci lain (mis. `identitas`, `penomoran`, `mobile`, `pembayaran`, `keamanan`)
//! dihapus: Informasi identitas ada di `/onboarding`, penomoran di `/numbering`,
//! merek aplikasi di `/mobile`, pembayaran di modul invoicing, MFA di `/auth/mfa/*`.
//! Menulis kunci yang tidak terdaftar ditolak `SETTING_KEY_NOT_ALLOWED` agar tidak
//! ada lagi setelan yang "tersimpan tetapi tidak berlaku".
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
    permissions::{Permission, require_permission},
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
    Router::new().route("/", get(list_settings)).route(
        "/{key}",
        get(get_setting).put(put_setting).delete(delete_setting),
    )
}

/// Metadata satu kunci setelan yang diizinkan.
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

/// Daftar putih kunci `core_settings` beserta pembacanya (K-51).
pub const SETTING_KEYS: &[SettingKeySpec] = &[
    SettingKeySpec {
        key: "notification_digest",
        kind: SettingKind::Boolean,
        reader: "notifications::digest_enabled (worker email/push notifikasi)",
    },
    SettingKeySpec {
        key: "session_timeout_minutes",
        kind: SettingKind::Integer { min: 5, max: 480 },
        reader: "middleware sesi: settings::session_timeout_minutes",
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

/// Validasi nilai sesuai jenis kunci daftar putih.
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

/// Baca setelan ruang kerja aktif.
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

/// Ringkasan harian notifikasi aktif? Bawaan `false` (hanya notifikasi peristiwa).
/// Pembaca kunci `notification_digest`; mengembalikan `true` bila preferensi
/// ringkasan diaktifkan admin ruang kerja.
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

/// Batas diam sesi admin (menit) untuk ruang kerja aktif; `None` = pakai TTL
/// bawaan token. Pembaca kunci `session_timeout_minutes` (dipakai `/system/status`
/// dan dapat dipakai middleware untuk menolak token yang lebih tua).
pub async fn session_timeout_minutes(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Option<i64>, AppError> {
    let value = read_value(state, auth, "session_timeout_minutes").await?;
    Ok(value.and_then(|v| v.as_i64()))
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

/// `GET /api/v1/system/status` — status publik (tanpa autentikasi) yang dibaca
/// klien saat halaman dimuat: spanduk pemeliharaan dari kunci `maintenance_banner`
/// (entri paling baru yang bernilai teks tak kosong; kunci ini tingkat instans).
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

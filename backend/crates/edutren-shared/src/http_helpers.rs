//! Helper validasi permintaan bersama untuk crate modul (`mod-*`).
//!
//! Sebelumnya setiap modul menyalin `invalid`, `clean_text`, `allowed`,
//! `parse_date`, dan `in_scope` dengan ejaan sedikit berbeda (K-53 P2-1).
//! Kumpulan ini adalah satu sumber perilaku; modul hanya menyuplai kode galat
//! dan rujukan aturan (`FR-*`) yang memang milik modulnya.

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{AppError, FieldError};

/// Galat validasi 422 dengan satu `field_errors` (`field` → `issue` = nilai mentah).
pub fn invalid(
    field: &str,
    code: &'static str,
    rule_ref: Option<&'static str>,
    message: impl Into<String>,
    raw: &str,
) -> AppError {
    AppError::validation(
        code,
        rule_ref,
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: raw.to_string(),
        }],
    )
}

/// Teks yang sudah dirapikan; `None` bila kosong atau melebihi `max` karakter.
pub fn clean_text(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return None;
    }
    Some(trimmed.to_string())
}

/// Nilai yang diizinkan (`list`, huruf besar semua); pencocokan uppercase tanpa
/// spasi ujung. Galat memakai `code` dan `message` milik modul.
pub fn allowed<'a>(
    value: &str,
    list: &[&'a str],
    field: &str,
    code: &'static str,
    rule_ref: Option<&'static str>,
    message: &'static str,
) -> Result<&'a str, AppError> {
    let normalized = value.trim().to_ascii_uppercase();
    list.iter()
        .copied()
        .find(|item| *item == normalized)
        .ok_or_else(|| invalid(field, code, rule_ref, message, value))
}

/// Tanggal `YYYY-MM-DD` (spasi ujung diabaikan). Galat memakai `code` milik modul.
pub fn parse_date(
    value: &str,
    field: &str,
    code: &'static str,
    rule_ref: Option<&'static str>,
) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        invalid(
            field,
            code,
            rule_ref,
            "Tanggal harus berformat YYYY-MM-DD.",
            value,
        )
    })
}

/// Benar bila baris `id` pada tabel `table` (nama konstanta internal, bukan
/// masukan pengguna) ada di ruang lingkup `(scope_type, scope_id)`.
pub async fn in_scope(
    pool: &PgPool,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = $1 AND scope_type = $2 AND scope_id = $3");
    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(pool)
        .await?;
    Ok(found.is_some())
}

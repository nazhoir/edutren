//! Shared request validation helpers for module crates (`mod-*`).
//!
//! Previously every module copied `invalid`, `clean_text`, `allowed`,
//! `parse_date`, and `in_scope` with slightly different spellings (K-53 P2-1).
//! This set is the single source of behavior; modules only supply the error codes
//! and rule references (`FR-*`) that really belong to them.

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{AppError, FieldError};

/// 422 validation error with one `field_errors` entry (`field` → `issue` = raw value).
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

/// Trimmed text; `None` when empty or longer than `max` characters.
pub fn clean_text(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return None;
    }
    Some(trimmed.to_string())
}

/// Allowed values (`list`, all uppercase); matched in uppercase without
/// surrounding spaces. Errors use the module's `code` and `message`.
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

/// A `YYYY-MM-DD` date (surrounding spaces ignored). Errors use the module's `code`.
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

/// True when row `id` in table `table` (an internal constant name, not
/// user input) exists in scope `(scope_type, scope_id)`.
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

/// For a text with `#[serde(default)]` that may be left empty: a form sends an empty field as
/// `null`, which means the same as not sending it.
pub fn text_or_empty<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(<Option<String> as serde::Deserialize>::deserialize(deserializer)?.unwrap_or_default())
}

/// For `Option<Option<T>>` in a PATCH body with `#[serde(default)]`: a field that is not sent stays
/// `None` (leave it), and `null` becomes `Some(None)` (clear it).
pub fn some_or_null<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Ok(Some(serde::Deserialize::deserialize(deserializer)?))
}

//! Shared helpers for the small modules in this crate: tenant transactions, JSON
//! keyset pages, and input validation.

use edutren_core::{
    db::begin_tenant_tx, middleware::AuthContext, registry::ScopeType, state::AppState,
};
use edutren_shared::{AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

/// List query: keyset (`cursor`, `limit`) + text search + status filter
/// + parent filter (e.g. `plan_id`).
#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    pub q: Option<String>,
    pub status: Option<String>,
    pub parent_id: Option<Uuid>,
}

impl ListQuery {
    pub fn clamped_limit(&self) -> i64 {
        self.limit.unwrap_or(25).clamp(1, 100)
    }
}

/// Status change payload: `POST .../{id}/status`.
#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

/// Tables read by [`page`]: schema-qualified name + search/status/parent columns.
pub struct Listing {
    pub table: &'static str,
    pub search: Option<&'static str>,
    pub has_status: bool,
    pub parent: Option<&'static str>,
}

pub async fn tenant_tx<'a>(
    state: &'a AppState,
    auth: &AuthContext,
) -> Result<Transaction<'a, Postgres>, AppError> {
    begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await
}

pub fn scope(auth: &AuthContext) -> Result<(ScopeType, Uuid), AppError> {
    auth.active_module_scope()
}

fn id_of(row: &Value) -> Uuid {
    row.get("id")
        .and_then(Value::as_str)
        .and_then(|id| Uuid::parse_str(id).ok())
        .unwrap_or_default()
}

/// One page of rows of the active workspace, newest first.
pub async fn page(
    state: &AppState,
    auth: &AuthContext,
    listing: &Listing,
    query: &ListQuery,
) -> Result<PaginatedResponse<Value>, AppError> {
    let (scope_type, scope_id) = scope(auth)?;
    let limit = query.clamped_limit();
    let table = listing.table;
    let search = listing
        .search
        .map(|column| format!("AND ($4::text IS NULL OR t.{column} ILIKE '%' || $4 || '%')"))
        .unwrap_or_else(|| "AND ($4::text IS NULL OR TRUE)".to_string());
    let status = if listing.has_status {
        "AND ($5::text IS NULL OR t.status = $5)"
    } else {
        "AND ($5::text IS NULL OR TRUE)"
    };
    let parent = listing
        .parent
        .map(|column| format!("AND ($6::uuid IS NULL OR t.{column} = $6)"))
        .unwrap_or_else(|| "AND ($6::uuid IS NULL OR TRUE)".to_string());
    let sql = format!(
        "SELECT to_jsonb(t) FROM {table} t \
         WHERE t.scope_type = $1 AND t.scope_id = $2 \
         AND ($3::uuid IS NULL OR (t.created_at, t.id) < ( \
             SELECT c.created_at, c.id FROM {table} c \
             WHERE c.id = $3 AND c.scope_type = $1 AND c.scope_id = $2)) \
         {search} {status} {parent} \
         ORDER BY t.created_at DESC, t.id DESC LIMIT $7"
    );
    let q = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let mut tx = tenant_tx(state, auth).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.cursor)
        .bind(q)
        .bind(status_filter)
        .bind(query.parent_id)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(PaginatedResponse::from_keyset(rows, limit, id_of))
}

/// One row of the active workspace as JSON.
pub async fn one(
    tx: &mut Transaction<'_, Postgres>,
    table: &'static str,
    id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Value, AppError> {
    let sql = format!(
        "SELECT to_jsonb(t) FROM {table} t WHERE t.id = $1 AND t.scope_type = $2 AND t.scope_id = $3"
    );
    sqlx::query_scalar::<_, Value>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::not_found("ROW_NOT_FOUND", "Data tidak ditemukan."))
}

/// Change the status of one row when the new status is in the allowed list.
pub async fn set_status(
    tx: &mut Transaction<'_, Postgres>,
    table: &'static str,
    id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
    status: &str,
    allowed: &[&str],
) -> Result<Value, AppError> {
    if !allowed.contains(&status) {
        return Err(AppError::bad_request(
            "INVALID_STATUS",
            format!("Status tidak dikenal. Pilihan: {}.", allowed.join(", ")),
        ));
    }
    let sql = format!(
        "UPDATE {table} SET status = $1, updated_at = NOW() \
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4"
    );
    let result = sqlx::query(&sql)
        .bind(status)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut **tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ROW_NOT_FOUND",
            "Data tidak ditemukan.",
        ));
    }
    one(tx, table, id, scope_type, scope_id).await
}

/// Required text: trimmed, must not be empty.
pub fn required<'a>(
    value: &'a str,
    code: &'static str,
    message: &'static str,
) -> Result<&'a str, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(code, message));
    }
    Ok(trimmed)
}

/// The name that was typed, or else the name of the person that was picked.
pub async fn person_name(
    tx: &mut Transaction<'_, Postgres>,
    typed: &Option<String>,
    person_id: Option<Uuid>,
    code: &'static str,
    message: &'static str,
) -> Result<String, AppError> {
    if let Some(name) = optional(typed) {
        return Ok(name.to_string());
    }
    let person = match person_id {
        Some(id) => edutren_core::people::lookup(&mut **tx, id).await?,
        None => None,
    };
    person
        .map(|person| person.full_name)
        .ok_or_else(|| AppError::bad_request(code, message))
}

/// Optional text: trimmed, empty becomes `None`.
pub fn optional(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// Money amount (smallest unit) must be positive.
pub fn positive_amount(amount: i64, code: &'static str) -> Result<i64, AppError> {
    if amount <= 0 {
        return Err(AppError::bad_request(code, "Nominal harus lebih dari nol."));
    }
    Ok(amount)
}

/// Split a total into `count` installments of whole rupiah; the remainder goes to the last one.
pub fn split_amount(total: i64, count: i64) -> Vec<i64> {
    if count <= 0 {
        return Vec::new();
    }
    let base = total / count / 100 * 100;
    let mut parts = vec![base; count as usize];
    if let Some(last) = parts.last_mut() {
        *last += total - base * count;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_keeps_the_total() {
        assert_eq!(split_amount(1_000_000, 3), vec![333_300, 333_300, 333_400]);
        assert_eq!(split_amount(900, 3).iter().sum::<i64>(), 900);
        assert!(split_amount(100, 0).is_empty());
    }

    #[test]
    fn text_helpers_trim() {
        assert_eq!(optional(&Some("  a ".into())), Some("a"));
        assert_eq!(optional(&Some("   ".into())), None);
        assert!(required("  ", "X_REQUIRED", "wajib").is_err());
    }
}

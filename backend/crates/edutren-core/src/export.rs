//! CSV export for master data lists.
//!
//! One place to: fetch rows in the token's scope, turn them into CSV, and
//! send them as a download. Modules only build a scoped `SELECT`; sensitive
//! columns (NIK, money, secrets) are **not** included because modules choose their own columns.
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use edutren_shared::{AppError, KeysetQuery};
use sqlx::{Column, Row};

use crate::{middleware::AuthContext, state::AppState};

/// Escape one CSV value (RFC 4180) and neutralize spreadsheet formula injection.
pub fn escape_field(value: &str) -> String {
    let safe = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// Build CSV from a header + rows (columns serialized as text).
pub fn to_csv(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str(
        &header
            .iter()
            .map(|h| escape_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|cell| escape_field(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

/// Run a scoped `SELECT` and return the content as CSV.
///
/// The query must use `$1` = `scope_type` and `$2` = `scope_id`; `header` must be as
/// long as the selected columns. All columns are sent as text so mixed types
/// (dates, numbers, enums) are safe.
pub async fn export_csv(
    state: &AppState,
    auth: &AuthContext,
    filename: &str,
    header: &[&str],
    sql: &str,
) -> Result<Response, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query(sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;

    let columns: Vec<String> = rows
        .first()
        .map(|row| {
            row.columns()
                .iter()
                .map(|column| column.name().to_string())
                .collect()
        })
        .unwrap_or_else(|| header.iter().map(|h| (*h).to_string()).collect());

    let mut body_rows = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut cells = Vec::with_capacity(columns.len());
        for name in &columns {
            let value: Option<String> = row.try_get_unchecked(name.as_str())?;
            cells.push(value.unwrap_or_default());
        }
        body_rows.push(cells);
    }
    let csv = to_csv(header, &body_rows);
    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

/// Paginated version of [`export_csv`]. `sql` must include the `id` column first
/// (used as the cursor, not included in the CSV), and use `$3` (UUID cursor) and `$4` (limit + 1).
/// The next page cursor is sent in the `X-Next-Cursor` header when rows remain.
pub async fn export_csv_page(
    state: &AppState,
    auth: &AuthContext,
    filename: &str,
    header: &[&str],
    sql: &str,
    page: &KeysetQuery,
) -> Result<Response, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    export_csv_scoped(
        state,
        (scope_type.as_str(), scope_id),
        filename,
        header,
        sql,
        page,
    )
    .await
}

/// [`export_csv_page`] for rows that belong to another scope than the active workspace, such as
/// wallets of the Foundation.
pub async fn export_csv_scoped(
    state: &AppState,
    (scope_type, scope_id): (&str, uuid::Uuid),
    filename: &str,
    header: &[&str],
    sql: &str,
    page: &KeysetQuery,
) -> Result<Response, AppError> {
    let limit = page.clamped_limit();
    let mut rows = sqlx::query(sql)
        .bind(scope_type)
        .bind(scope_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    let has_more = rows.len() as i64 > limit;
    if has_more {
        rows.truncate(limit as usize);
    }
    let next_cursor: Option<uuid::Uuid> = if has_more {
        match rows.last() {
            Some(row) => Some(row.try_get::<uuid::Uuid, _>("id")?),
            None => None,
        }
    } else {
        None
    };

    let columns: Vec<String> = rows
        .first()
        .map(|row| {
            row.columns()
                .iter()
                .map(|column| column.name().to_string())
                .filter(|name| name != "id")
                .collect()
        })
        .unwrap_or_else(|| header.iter().map(|h| (*h).to_string()).collect());

    let mut body_rows = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut cells = Vec::with_capacity(columns.len());
        for name in &columns {
            let value: Option<String> = row.try_get_unchecked(name.as_str())?;
            cells.push(value.unwrap_or_default());
        }
        body_rows.push(cells);
    }
    let csv = to_csv(header, &body_rows);
    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    if let Some(cursor) = next_cursor
        && let Ok(value) = HeaderValue::from_str(&cursor.to_string())
    {
        response.headers_mut().insert("x-next-cursor", value);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_commas_quotes_and_newlines() {
        assert_eq!(escape_field("biasa"), "biasa");
        assert_eq!(escape_field("A, B"), "\"A, B\"");
        assert_eq!(escape_field("kata \"kutip\""), "\"kata \"\"kutip\"\"\"");
        assert_eq!(
            escape_field(
                "baris
baru"
            ),
            "\"baris
baru\""
        );
    }

    #[test]
    fn csv_has_header_then_rows() {
        let csv = to_csv(
            &["nama", "status"],
            &[vec!["Ahmad, S.Pd".to_string(), "ACTIVE".to_string()]],
        );
        assert_eq!(
            csv,
            "nama,status
\"Ahmad, S.Pd\",ACTIVE
"
        );
    }

    #[test]
    fn header_only_when_no_rows() {
        assert_eq!(
            to_csv(&["a", "b"], &[]),
            "a,b
"
        );
    }

    #[test]
    fn neutralizes_formula_injection() {
        assert_eq!(escape_field("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(escape_field("+123"), "'+123");
        assert_eq!(escape_field("-5"), "'-5");
        assert_eq!(escape_field("@cmd"), "'@cmd");
        assert_eq!(escape_field("\t=1"), "'\t=1");
        assert_eq!(escape_field("\r=1"), "\"'\r=1\"");
    }
}

//! Shared contract of the bulk import endpoints (`POST /{module}/import?dry_run=`).
//!
//! A row that cannot be stored becomes an [`ImportIssue`] instead of failing the request,
//! so the caller can show every problem of a spreadsheet at once. Handlers write each row
//! in a savepoint: a dry run therefore meets the same database constraints as the real one.

use edutren_shared::AppError;
use serde::Serialize;

/// Longest batch accepted in one request; clients split bigger files.
pub const MAX_IMPORT_ROWS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportIssue {
    /// Row number: position in `rows` (from 1), or the line of a CSV text.
    pub line: usize,
    /// API field name; empty when the problem concerns the whole row.
    pub field: String,
    pub message: String,
}

impl ImportIssue {
    pub fn new(line: usize, field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            line,
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ImportReport {
    pub dry_run: bool,
    pub total_rows: usize,
    pub valid_rows: usize,
    pub inserted_rows: usize,
    pub issues: Vec<ImportIssue>,
}

impl ImportReport {
    pub fn new(
        dry_run: bool,
        total_rows: usize,
        inserted_rows: usize,
        issues: Vec<ImportIssue>,
    ) -> Self {
        let failed: std::collections::HashSet<usize> =
            issues.iter().map(|issue| issue.line).collect();
        Self {
            dry_run,
            total_rows,
            valid_rows: total_rows.saturating_sub(failed.len()),
            inserted_rows,
            issues,
        }
    }
}

/// Reject an empty batch and one above [`MAX_IMPORT_ROWS`].
pub fn check_batch_size(rows: usize) -> Result<(), AppError> {
    if rows == 0 {
        return Err(AppError::bad_request(
            "EMPTY_IMPORT",
            "Tidak ada baris untuk diimpor.",
        ));
    }
    if rows > MAX_IMPORT_ROWS {
        return Err(AppError::bad_request(
            "IMPORT_TOO_LARGE",
            format!("Satu permintaan impor maksimal {MAX_IMPORT_ROWS} baris."),
        ));
    }
    Ok(())
}

/// Turn a rejection of one row into issues. Errors that say nothing about the row
/// (lost connection, internal errors) are returned so the whole request fails.
pub fn row_issues(line: usize, error: AppError) -> Result<Vec<ImportIssue>, AppError> {
    match error {
        AppError::Unprocessable {
            message,
            field_errors,
            ..
        } => Ok(if field_errors.is_empty() {
            vec![ImportIssue::new(line, "", message)]
        } else {
            field_errors
                .into_iter()
                .map(|error| ImportIssue::new(line, error.field, error.issue))
                .collect()
        }),
        AppError::BadRequest { message, .. } | AppError::Conflict { message, .. } => {
            Ok(vec![ImportIssue::new(line, "", message)])
        }
        AppError::Database(sqlx::Error::Database(db)) => {
            let message = match db.code().as_deref() {
                Some("22001") => "Ada isian yang terlalu panjang.",
                Some("23505") => "Data yang sama sudah terdaftar.",
                Some("23503") => "Data rujukan tidak ditemukan.",
                Some("23502") => "Ada isian wajib yang kosong.",
                Some(code) if code.starts_with("22") || code.starts_with("23") => {
                    "Ada isian yang tidak sah."
                }
                _ => return Err(AppError::Database(sqlx::Error::Database(db))),
            };
            Ok(vec![ImportIssue::new(line, "", message)])
        }
        other => Err(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use edutren_shared::FieldError;

    #[test]
    fn field_errors_keep_their_field() {
        let error = AppError::validation(
            "INVALID_NIK",
            None,
            "NIK harus 16 digit angka.",
            vec![FieldError {
                field: "nik".into(),
                issue: "NIK tidak valid.".into(),
            }],
        );
        assert_eq!(
            row_issues(3, error).unwrap(),
            vec![ImportIssue::new(3, "nik", "NIK tidak valid.")]
        );
    }

    #[test]
    fn infrastructure_errors_fail_the_request() {
        assert!(row_issues(1, AppError::Database(sqlx::Error::PoolTimedOut)).is_err());
        assert!(row_issues(1, AppError::Internal("x".into())).is_err());
    }

    #[test]
    fn valid_rows_counts_rows_not_issues() {
        let issues = vec![
            ImportIssue::new(2, "nik", "a"),
            ImportIssue::new(2, "gender", "b"),
        ];
        let report = ImportReport::new(true, 5, 0, issues);
        assert_eq!(report.valid_rows, 4);
    }

    #[test]
    fn batch_size_is_bounded() {
        assert!(check_batch_size(0).is_err());
        assert!(check_batch_size(MAX_IMPORT_ROWS).is_ok());
        assert!(check_batch_size(MAX_IMPORT_ROWS + 1).is_err());
    }
}

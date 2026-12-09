use chrono::Datelike;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::AppError;

/// Shared auto-numbering engine used by Letters, Sign, Invoicing, POS, Certificates, and SIAKAD.
pub struct SequenceNumberEngine;

impl SequenceNumberEngine {
    /// Atomically increments sequence counter for `(scope_id, sequence_key, period_key)` inside a DB transaction.
    pub async fn next_formatted(
        conn: &mut PgConnection,
        scope_id: Uuid,
        sequence_key: &str,
        prefix: &str,
    ) -> Result<String, AppError> {
        let now = chrono::Utc::now();
        let period_key = format!("{:04}-{:02}", now.year(), now.month());

        let row = sqlx::query(
            r#"
            INSERT INTO core_sequences (id, scope_id, sequence_key, period_key, current_value)
            VALUES ($1, $2, $3, $4, 1)
            ON CONFLICT (scope_id, sequence_key, period_key)
            DO UPDATE SET current_value = core_sequences.current_value + 1,
                          updated_at = NOW()
            RETURNING current_value
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_id)
        .bind(sequence_key)
        .bind(&period_key)
        .fetch_one(conn)
        .await?;

        let seq: i64 = row.get("current_value");
        Ok(format!(
            "{}/{:04}/{:02}/{:05}",
            prefix,
            now.year(),
            now.month(),
            seq
        ))
    }
}

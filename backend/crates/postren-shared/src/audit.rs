use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::AppError;

pub struct AuditEntry<'a> {
    pub actor_user_id: Option<Uuid>,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub entity_table: &'a str,
    pub entity_id: Uuid,
    pub action: &'a str,
    pub before_state: Option<Value>,
    pub after_state: Option<Value>,
    pub ip_address: Option<&'a str>,
}

/// Append-only audit logger shared across all 34 modules (NFR-INT-04).
pub struct AuditRecorder;

impl AuditRecorder {
    pub async fn record(conn: &mut PgConnection, entry: AuditEntry<'_>) -> Result<(), AppError> {
        sqlx::query(
            r#"
            INSERT INTO core_audit_logs (
                id, actor_user_id, foundation_id, institution_id,
                entity_table, entity_id, action, before_state, after_state, ip_address
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(entry.actor_user_id)
        .bind(entry.foundation_id)
        .bind(entry.institution_id)
        .bind(entry.entity_table)
        .bind(entry.entity_id)
        .bind(entry.action)
        .bind(entry.before_state)
        .bind(entry.after_state)
        .bind(entry.ip_address)
        .execute(conn)
        .await?;

        Ok(())
    }

    pub fn to_json_opt<T: Serialize>(val: Option<&T>) -> Option<Value> {
        val.and_then(|v| serde_json::to_value(v).ok())
    }
}

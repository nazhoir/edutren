//! Audit entries for handlers that write with their own SQL; `records::Records` writes its own.
//!
//! The gateway already logs each request, after the commit and without what was there before. These
//! entries are written inside the change's own transaction, so a change and its record stand or
//! fall together.
use edutren_shared::{AppError, AuditEntry, AuditRecorder};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::middleware::AuthContext;

pub struct Change {
    pub action: &'static str,
    pub table: &'static str,
    /// The row, or for a change to many rows what they belong to: a class, semester, or workspace.
    pub id: Uuid,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

pub async fn record_change(
    tx: &mut PgConnection,
    auth: &AuthContext,
    change: Change,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: change.table,
            entity_id: change.id,
            action: change.action,
            before_state: change.before,
            after_state: change.after,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

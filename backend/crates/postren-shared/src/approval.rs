use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{AppError, DocumentPdfQrEngine};

/// Payload handed from a source module to mod-approvals.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalEnvelope {
    pub module: String,
    pub entity_id: Uuid,
    pub requester_id: Uuid,
    pub stage: String,
    pub decision: Option<String>,
    pub note: Option<String>,
    /// Ruang kerja sumber event; worker memakainya sebagai konteks tenant (T-030).
    #[serde(default)]
    pub foundation_id: Option<Uuid>,
    #[serde(default)]
    pub institution_id: Option<Uuid>,
}

impl ApprovalEnvelope {
    pub fn idempotency_key(&self) -> String {
        let payload = serde_json::to_value(self).expect("approval envelope must serialize");
        DocumentPdfQrEngine::sha256_hex(payload.to_string().as_bytes())
    }
}

/// Writes approval handoffs to a durable outbox so mod-approvals can consume them later.
pub struct ApprovalBridge;

impl ApprovalBridge {
    /// Returns true when a new request was queued, false when the key was already present.
    pub async fn enqueue(
        conn: &mut PgConnection,
        envelope: &ApprovalEnvelope,
    ) -> Result<bool, AppError> {
        let payload = serde_json::to_value(envelope)
            .map_err(|e| AppError::Internal(format!("Approval payload error: {e}")))?;

        let result = sqlx::query(
            r#"
            INSERT INTO core_integration_outbox (id, idempotency_key, target, payload)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (idempotency_key) DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(envelope.idempotency_key())
        .bind("approvals")
        .bind(payload)
        .execute(conn)
        .await?;

        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(stage: &str) -> ApprovalEnvelope {
        ApprovalEnvelope {
            module: "expenses".to_string(),
            entity_id: Uuid::now_v7(),
            requester_id: Uuid::now_v7(),
            stage: stage.to_string(),
            decision: None,
            note: Some("Nota transport".to_string()),
            foundation_id: None,
            institution_id: None,
        }
    }

    #[test]
    fn idempotency_key_is_stable_for_same_envelope() {
        let request = envelope("REVIEW");
        assert_eq!(request.idempotency_key(), request.idempotency_key());
        assert_eq!(request.idempotency_key().len(), 64);
    }

    #[test]
    fn idempotency_key_changes_with_stage() {
        let mut request = envelope("REVIEW");
        let review_key = request.idempotency_key();
        request.stage = "APPROVED".to_string();
        assert_ne!(review_key, request.idempotency_key());
    }

    #[test]
    fn payload_keeps_source_module() {
        let request = envelope("REVIEW");
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["module"], "expenses");
        assert_eq!(value["stage"], "REVIEW");
    }
}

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
    /// Event source workspace; the worker uses it as the tenant context.
    #[serde(default)]
    pub foundation_id: Option<Uuid>,
    #[serde(default)]
    pub institution_id: Option<Uuid>,
    /// Tells one decision from the next. A record can be sent back, repaired and decided again
    /// with the very same words; without this the second decision would count as a repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<Uuid>,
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
            event_id: None,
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
    fn a_second_decision_with_the_same_words_is_not_a_repeat() {
        let mut request = envelope("REVIEW");
        request.event_id = Some(Uuid::now_v7());
        let first = request.idempotency_key();
        request.event_id = Some(Uuid::now_v7());
        assert_ne!(first, request.idempotency_key());
    }

    #[test]
    fn payload_keeps_source_module() {
        let request = envelope("REVIEW");
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["module"], "expenses");
        assert_eq!(value["stage"], "REVIEW");
    }

    /// Event contract: the sample payload in the module package must be readable by
    /// this struct, and new fields in the next version must not be rejected.
    #[test]
    fn contract_example_matches_struct_and_tolerates_new_fields() {
        let example =
            include_str!("../../modules/mod-approvals/contracts/approval-envelope.v1.example.json");
        let parsed: ApprovalEnvelope = serde_json::from_str(example).expect("contoh payload");
        assert_eq!(parsed.module, "expenses");
        assert_eq!(parsed.decision.as_deref(), Some("APPROVED"));

        let mut extended: serde_json::Value = serde_json::from_str(example).expect("objek JSON");
        extended["new_optional_field"] = serde_json::json!("v2");
        let tolerant: ApprovalEnvelope =
            serde_json::from_value(extended).expect("konsumen toleran versi tambahan");
        assert_eq!(tolerant.idempotency_key(), parsed.idempotency_key());
    }
}

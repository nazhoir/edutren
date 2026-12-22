//! Cross-module port implementations of `mod-letters`.

use std::sync::Arc;

use edutren_core::ports::{PortFuture, SignedDocumentOutcome, SignedDocumentPort};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

struct LetterDocuments;

impl SignedDocumentPort for LetterDocuments {
    fn document_settled<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        scope_type: &'a str,
        scope_id: Uuid,
        document_id: Uuid,
        outcome: SignedDocumentOutcome<'a>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            // The `sign` sidecar's database role has no access to the letters schema (F3.05).
            // A failing statement would abort the signer's transaction, so check first.
            let accessible: bool = sqlx::query_scalar(
                "SELECT COALESCE(
                    (SELECT has_schema_privilege(oid, 'USAGE') FROM pg_namespace
                      WHERE nspname = 'm_letters'), FALSE)",
            )
            .fetch_one(&mut **tx)
            .await?;
            if !accessible {
                tracing::warn!(%document_id, "letters: status surat tidak disinkronkan, skema m_letters tidak dapat diakses");
                return Ok(());
            }
            let (status, reason, actor) = match outcome {
                SignedDocumentOutcome::Completed => ("SIGNED", None, None),
                SignedDocumentOutcome::Declined { reason, actor } => {
                    ("CANCELLED", Some(reason), Some(actor))
                }
            };
            sqlx::query(
                "UPDATE m_letters.mod_letters
                 SET status = $4,
                     cancellation_reason = COALESCE($5, cancellation_reason),
                     cancelled_at = CASE WHEN $4 = 'CANCELLED' THEN NOW() ELSE cancelled_at END,
                     cancelled_by = COALESCE($6, cancelled_by),
                     updated_at = NOW()
                 WHERE sign_document_id = $1 AND scope_type = $2 AND scope_id = $3
                   AND status = 'PENDING'",
            )
            .bind(document_id)
            .bind(scope_type)
            .bind(scope_id)
            .bind(status)
            .bind(reason)
            .bind(actor)
            .execute(&mut **tx)
            .await?;
            Ok(())
        })
    }
}

/// Registers this module's ports; called once at process startup.
pub fn register_ports() {
    edutren_core::ports::register_signed_document_port(Arc::new(LetterDocuments));
}

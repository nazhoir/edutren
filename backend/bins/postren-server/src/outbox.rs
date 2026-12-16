//! Worker outbox gateway (T-030/T-031).
//!
//! Klaim/backoff/dead-letter ada di `postren_core::outbox`; berkas ini hanya
//! merutekan event keputusan approval ke handler modul sumber. Handler dijalankan
//! dengan konteks tenant dari payload agar RLS tetap berlaku.

use std::time::Duration;

use postren_core::outbox::{self, OutboxJob};
use postren_core::tenant::{self, TenantContext};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{AppError, ApprovalEnvelope};

const POLL_INTERVAL: Duration = Duration::from_secs(5);

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        loop {
            match outbox::process_one(&state.pool, |job| dispatch(&state, job)).await {
                Ok(Some(_)) => continue,
                Ok(None) => tokio::time::sleep(POLL_INTERVAL).await,
                Err(error) => {
                    tracing::error!(%error, "outbox: siklus worker gagal");
                    tokio::time::sleep(POLL_INTERVAL).await;
                }
            }
        }
    });
}

async fn dispatch(state: &AppState, job: OutboxJob) -> Result<(), AppError> {
    if job.target == "notifications" {
        return crate::notifications::deliver(state, job.payload).await;
    }
    if job.target != "approvals" {
        tracing::warn!(target = %job.target, "outbox: target tanpa handler");
        return Ok(());
    }
    let envelope: ApprovalEnvelope = serde_json::from_value(job.payload)
        .map_err(|error| AppError::Internal(format!("payload outbox tidak valid: {error}")))?;
    let Some(decision) = envelope.decision.clone() else {
        // Event pembuatan permintaan: belum ada efek pada modul sumber.
        return Ok(());
    };
    let auth = AuthContext::system(
        envelope.requester_id,
        envelope.foundation_id,
        envelope.institution_id,
    );
    let context = TenantContext {
        foundation_id: envelope.foundation_id,
        institution_id: envelope.institution_id,
        bypass: false,
    };
    let applied = tenant::scope(context, async {
        match envelope.module.as_str() {
            "expenses" => {
                mod_expenses::apply_approval_decision(state, &auth, envelope.entity_id, &decision)
                    .await
            }
            "employees" => {
                mod_employees::apply_sk_decision(state, &auth, envelope.entity_id, &decision).await
            }
            "time_off" => {
                mod_time_off::apply_decision(state, &auth, envelope.entity_id, &decision).await
            }
            "invoicing" => {
                mod_invoicing::apply_adjustment_decision(
                    state,
                    &auth,
                    envelope.entity_id,
                    &decision,
                )
                .await
            }
            "pos" => {
                mod_pos::apply_void_decision(state, &auth, envelope.entity_id, &decision).await
            }
            other => {
                tracing::warn!(module = other, "outbox: modul tanpa handler keputusan");
                Ok(false)
            }
        }
    })
    .await?;
    if applied {
        tracing::info!(module = %envelope.module, "outbox: keputusan diterapkan");
    }
    Ok(())
}

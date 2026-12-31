//! Gateway outbox worker.
//!
//! Claim/backoff/dead-letter lives in `edutren_core::outbox`; this file only
//! routes events to module handlers: approval decisions to the source module, Violation
//! Point referrals to BK (counseling), and notices for guardians to their notifications.
//! Handlers run with the tenant context from the payload so RLS still applies.

use std::time::Duration;

use edutren_core::notifications::{GUARDIAN_NOTICE_TARGET, GuardianNotice, tell_guardians};
use edutren_core::outbox::{self, OutboxJob};
use edutren_core::tenant::{self, TenantContext};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{AppError, ApprovalEnvelope, DISCIPLINE_REFERRAL_TARGET, DisciplineReferral};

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

/// Webhooks have their own queue: a slow or broken receiver must not hold up emails and
/// approvals.
pub fn spawn_webhooks(state: AppState) {
    tokio::spawn(async move {
        loop {
            match mod_services::open_api::deliver_due(&state).await {
                Ok(tried) if tried > 0 => continue,
                Ok(_) => {}
                Err(error) => tracing::error!(%error, "webhook: siklus pengiriman gagal"),
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

async fn dispatch(state: &AppState, job: OutboxJob) -> Result<(), AppError> {
    if job.target == "notifications" {
        return crate::notifications::deliver(state, job.payload).await;
    }
    if job.target == DISCIPLINE_REFERRAL_TARGET {
        return deliver_discipline_referral(state, job.payload).await;
    }
    if job.target == GUARDIAN_NOTICE_TARGET {
        let notice: GuardianNotice = serde_json::from_value(job.payload).map_err(|error| {
            AppError::Internal(format!("payload kabar wali tidak valid: {error}"))
        })?;
        return tell_guardians(state, &notice).await.map(|_| ());
    }
    if job.target != "approvals" {
        tracing::warn!(target = %job.target, "outbox: target tanpa handler");
        return Ok(());
    }
    let envelope: ApprovalEnvelope = serde_json::from_value(job.payload)
        .map_err(|error| AppError::Internal(format!("payload outbox tidak valid: {error}")))?;
    let Some(decision) = envelope.decision.clone() else {
        // Request creation event: no effect on the source module yet.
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
            "letters" => {
                mod_letters::apply_approval_decision(state, &auth, envelope.entity_id, &decision)
                    .await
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

/// `discipline.point.referred.v1` → sesi BK bersumber `DISCIPLINE_ALERT`.
async fn deliver_discipline_referral(
    state: &AppState,
    payload: serde_json::Value,
) -> Result<(), AppError> {
    let referral: DisciplineReferral = serde_json::from_value(payload)
        .map_err(|error| AppError::Internal(format!("payload rujukan tidak valid: {error}")))?;
    let auth = AuthContext::system(
        referral.referred_by,
        referral.foundation_id,
        referral.institution_id,
    );
    let context = TenantContext {
        foundation_id: referral.foundation_id,
        institution_id: referral.institution_id,
        bypass: false,
    };
    let created = tenant::scope(context, async {
        mod_counseling::apply_discipline_referral(state, &auth, &referral).await
    })
    .await?;
    if created {
        tracing::info!("outbox: rujukan poin pelanggaran menjadi sesi BK");
    }
    Ok(())
}

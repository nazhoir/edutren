//! Outgoing email through the channel the installation chose: the Edutren email service
//! (default) or its own SMTP server.

use edutren_shared::AppError;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    transport::smtp::authentication::Credentials,
};
use uuid::Uuid;

use crate::{
    email_bridge::{BridgeEmailMessage, load_email_config, send_email_via_bridge},
    registry::ScopeType,
    state::AppState,
};

/// The workspace whose email quota and sender domain are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailScope {
    pub scope_type: ScopeType,
    pub scope_id: Uuid,
    pub foundation_id: Option<Uuid>,
}

/// Sends one plain-text email. `Ok(false)` means no email channel is configured, so nothing was
/// sent. Without a scope the first licensed workspace of the installation pays for it.
pub async fn send(
    state: &AppState,
    scope: Option<MailScope>,
    to: &str,
    subject: &str,
    body: &str,
) -> Result<bool, AppError> {
    if load_email_config(state).await.mode == "edutren_bridge" {
        let scope_id = scope.map(|s| s.scope_id.to_string()).unwrap_or_default();
        let foundation = scope.and_then(|s| s.foundation_id).map(|id| id.to_string());
        return match send_email_via_bridge(
            state,
            BridgeEmailMessage {
                scope_type: scope.map_or("INSTITUTION", |s| s.scope_type.as_str()),
                scope_id: &scope_id,
                parent_foundation_id: foundation.as_deref(),
                to,
                subject,
                body,
                html: None,
            },
        )
        .await
        {
            Ok(_) => Ok(true),
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    to = %edutren_shared::pii::mask_email(to),
                    "mailer: bridge email gagal, periksa lisensi atau kuota harian/bulanan"
                );
                Err(err)
            }
        };
    }
    send_smtp(state, to, subject, body).await
}

async fn send_smtp(
    state: &AppState,
    to: &str,
    subject: &str,
    body: &str,
) -> Result<bool, AppError> {
    let Some(host) = state.config.smtp_host.as_deref() else {
        tracing::debug!(
            to = %edutren_shared::pii::mask_email(to),
            "mailer: SMTP belum dikonfigurasi, email dilewati"
        );
        return Ok(false);
    };
    let from: Mailbox = state.config.smtp_from.parse().map_err(|error| {
        AppError::Internal(format!("SMTP_FROM bukan alamat email yang valid: {error}"))
    })?;
    let recipient: Mailbox = to.parse().map_err(|error| {
        AppError::Internal(format!("alamat email penerima tidak valid: {error}"))
    })?;
    let message = Message::builder()
        .from(from)
        .to(recipient)
        .subject(subject)
        .body(body.to_string())
        .map_err(|error| AppError::Internal(format!("pesan email tidak valid: {error}")))?;

    let builder = if state.config.smtp_port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
    }
    .map_err(|error| AppError::Internal(format!("transport SMTP gagal: {error}")))?
    .port(state.config.smtp_port);
    let builder = match (
        state.config.smtp_username.as_deref(),
        state.config.smtp_password.as_deref(),
    ) {
        (Some(username), Some(password)) => {
            builder.credentials(Credentials::new(username.to_string(), password.to_string()))
        }
        _ => builder,
    };
    builder
        .build()
        .send(message)
        .await
        .map_err(|error| AppError::Internal(format!("pengiriman email gagal: {error}")))?;
    Ok(true)
}

//! Email (SMTP) and push (FCM HTTP) channel adapters for notifications.
//!
//! The outbox worker calls [`deliver`]; transport failures are returned as
//! `AppError` so the retry/dead-letter mechanism applies. When a channel
//! is not configured yet (SMTP/FCM empty), delivery is skipped without an error so
//! installations without email/push keep running.

use edutren_core::state::AppState;
use edutren_shared::AppError;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    transport::smtp::authentication::Credentials,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct DeliveryJob {
    notification_id: uuid::Uuid,
    channel: String,
    to: String,
    title: String,
    body: String,
    #[serde(default)]
    link: Option<String>,
}

pub async fn deliver(state: &AppState, payload: serde_json::Value) -> Result<(), AppError> {
    let job: DeliveryJob = serde_json::from_value(payload)
        .map_err(|error| AppError::Internal(format!("payload notifikasi tidak valid: {error}")))?;
    match job.channel.as_str() {
        "EMAIL" => send_email(state, &job.to, &job.title, &job.body).await,
        "PUSH" => send_push(state, &job.to, &job.title, &job.body, job.link.as_deref()).await,
        other => {
            tracing::warn!(
                notification = %job.notification_id,
                channel = other,
                "notifications: kanal tanpa adapter"
            );
            Ok(())
        }
    }
}

async fn send_email(state: &AppState, to: &str, title: &str, body: &str) -> Result<(), AppError> {
    let email_cfg = edutren_core::email_bridge::load_email_config(state).await;
    if email_cfg.mode == "edutren_bridge" {
        if let Err(err) = edutren_core::email_bridge::send_email_via_bridge(
            state,
            edutren_core::email_bridge::BridgeEmailMessage {
                scope_type: "INSTITUTION",
                scope_id: "",
                parent_foundation_id: None,
                to,
                subject: title,
                body,
                html: None,
            },
        )
        .await
        {
            tracing::warn!(
                error = %err,
                to = %edutren_shared::pii::mask_email(to),
                "notifications: bridge email gagal, periksa lisensi atau kuota harian/bulanan"
            );
            return Err(err);
        }
        return Ok(());
    }
    let Some(host) = state.config.smtp_host.as_deref() else {
        tracing::debug!(
            to = %edutren_shared::pii::mask_email(to),
            "notifications: SMTP belum dikonfigurasi, email dilewati"
        );
        return Ok(());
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
        .subject(title)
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
    Ok(())
}

async fn send_push(
    state: &AppState,
    token: &str,
    title: &str,
    body: &str,
    link: Option<&str>,
) -> Result<(), AppError> {
    let Some(key) = state.config.fcm_server_key.as_deref() else {
        tracing::debug!("notifications: FCM belum dikonfigurasi, push dilewati");
        return Ok(());
    };
    let response = reqwest::Client::new()
        .post("https://fcm.googleapis.com/fcm/send")
        .header("Authorization", format!("key {key}"))
        .json(&serde_json::json!({
            "to": token,
            "notification": { "title": title, "body": body },
            "data": { "link": link },
        }))
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("pengiriman push gagal: {error}")))?;
    if !response.status().is_success() {
        return Err(AppError::Internal(format!(
            "FCM menolak push: HTTP {}",
            response.status().as_u16()
        )));
    }
    Ok(())
}

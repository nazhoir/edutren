//! Email (`edutren_core::mailer`) and push (FCM HTTP) channel adapters for notifications.
//!
//! The outbox worker calls [`deliver`]; transport failures are returned as
//! `AppError` so the retry/dead-letter mechanism applies. When a channel
//! is not configured yet (SMTP/FCM empty), delivery is skipped without an error so
//! installations without email/push keep running.

use edutren_core::{mailer, state::AppState};
use edutren_shared::AppError;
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
        "EMAIL" => mailer::send(state, None, &job.to, &job.title, &job.body)
            .await
            .map(|_| ()),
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

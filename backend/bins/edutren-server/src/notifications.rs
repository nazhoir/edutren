//! Email (`edutren_core::mailer`) and push (Expo push service) channel adapters for
//! notifications.
//!
//! The outbox worker calls [`deliver`]; transport failures are returned as
//! `AppError` so the retry/dead-letter mechanism applies. When email
//! is not configured yet (SMTP empty), delivery is skipped without an error. Push needs no
//! key on the installation: it only runs for phones that registered a token.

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

/// Expo tokens look like `ExponentPushToken[xxx]`; anything else cannot be delivered.
fn is_expo_token(token: &str) -> bool {
    (token.starts_with("ExponentPushToken[") || token.starts_with("ExpoPushToken["))
        && token.ends_with(']')
}

#[derive(Debug, PartialEq, Eq)]
enum PushOutcome {
    Sent,
    /// The app was removed from the phone or notifications were turned off there.
    TokenGone,
    Refused(String),
}

/// Expo answers HTTP 200 even when it refuses a message, so the ticket must be read.
fn push_outcome(answer: &serde_json::Value) -> PushOutcome {
    let ticket = answer["data"].get(0).unwrap_or(&answer["data"]);
    if ticket["status"] == "ok" {
        return PushOutcome::Sent;
    }
    if ticket["details"]["error"] == "DeviceNotRegistered" {
        return PushOutcome::TokenGone;
    }
    PushOutcome::Refused(
        ticket["message"]
            .as_str()
            .or_else(|| answer["errors"][0]["message"].as_str())
            .unwrap_or("jawaban tidak dikenal")
            .to_string(),
    )
}

async fn send_push(
    state: &AppState,
    token: &str,
    title: &str,
    body: &str,
    link: Option<&str>,
) -> Result<(), AppError> {
    if !is_expo_token(token) {
        return forget_token(state, token).await;
    }
    let mut request = reqwest::Client::new()
        .post(&state.config.push_url)
        .timeout(std::time::Duration::from_secs(15))
        .json(&serde_json::json!([{
            "to": token,
            "title": title,
            "body": body,
            "sound": "default",
            "channelId": "default",
            "data": { "link": link },
        }]));
    if let Some(access_token) = state.config.expo_access_token.as_deref() {
        request = request.bearer_auth(access_token);
    }
    let response = request
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("pengiriman push gagal: {error}")))?;
    let status = response.status();
    let answer: serde_json::Value = response.json().await.unwrap_or_default();
    if !status.is_success() {
        return Err(AppError::Internal(format!(
            "layanan push menolak: HTTP {}",
            status.as_u16()
        )));
    }
    match push_outcome(&answer) {
        PushOutcome::Sent => Ok(()),
        PushOutcome::TokenGone => forget_token(state, token).await,
        PushOutcome::Refused(message) => Err(AppError::Internal(format!(
            "layanan push menolak pesan: {message}"
        ))),
    }
}

async fn forget_token(state: &AppState, token: &str) -> Result<(), AppError> {
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    // scope-lint: allow — a push token is unique per phone, whatever the workspace.
    sqlx::query("DELETE FROM core_push_tokens WHERE token = $1")
        .bind(token)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_expo_tokens_are_sent() {
        assert!(is_expo_token("ExponentPushToken[abc123]"));
        assert!(!is_expo_token("fcm-token-lama"));
    }

    #[test]
    fn refusals_inside_an_ok_answer_are_seen() {
        assert_eq!(
            push_outcome(&json!({"data": [{"status": "ok", "id": "1"}]})),
            PushOutcome::Sent
        );
        assert_eq!(
            push_outcome(&json!({"data": [{"status": "error", "message": "gone",
                "details": {"error": "DeviceNotRegistered"}}]})),
            PushOutcome::TokenGone
        );
        assert_eq!(
            push_outcome(&json!({"data": [{"status": "error", "message": "MessageTooBig"}]})),
            PushOutcome::Refused("MessageTooBig".to_string())
        );
    }
}

//! Devices an account signed in from, and the messages about the safety of an account.

use axum::http::{HeaderMap, header};
use edutren_core::{notifications, registry::ScopeType, state::AppState};
use edutren_shared::AppError;
use serde_json::{Map, Value};
use uuid::Uuid;

use super::hash_token;

/// What a person calls the device, e.g. "Chrome di Windows".
fn label(user_agent: &str, mobile_app: bool) -> String {
    let has = |word: &str| user_agent.contains(word);
    let system = if has("Android") {
        "Android"
    } else if has("iPhone") || has("iPad") {
        "iOS"
    } else if has("Windows") {
        "Windows"
    } else if has("Mac OS") {
        "macOS"
    } else if has("CrOS") {
        "ChromeOS"
    } else if has("Linux") {
        "Linux"
    } else {
        "perangkat tidak dikenal"
    };
    let program = if mobile_app {
        "Aplikasi mobile"
    } else if has("Edg/") {
        "Edge"
    } else if has("OPR/") {
        "Opera"
    } else if has("Firefox/") {
        "Firefox"
    } else if has("Chrome/") {
        "Chrome"
    } else if has("Safari/") {
        "Safari"
    } else {
        "Aplikasi"
    };
    format!("{program} di {system}")
}

/// Remember the device of this sign-in. Returns its label when the account already used other
/// devices and this one is new; the very first device is no news.
pub(super) async fn remember(
    state: &AppState,
    headers: &HeaderMap,
    user_id: Uuid,
) -> Result<Option<String>, AppError> {
    let text = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    let user_agent = text(header::USER_AGENT.as_str()).unwrap_or_default();
    let mobile = edutren_core::middleware::ClientPlatform::from_headers(headers).is_mobile();
    let label = label(user_agent, mobile);
    // The web gives each browser its own id; without one the program and system are the device.
    let hash = hash_token(text("x-device-id").unwrap_or(&label));
    let mut tx = edutren_core::db::begin_system_tx(&state.pool).await?;
    let known: Option<bool> = sqlx::query_scalar(
        "SELECT bool_or(device_hash = $2) FROM core_user_devices WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(&hash)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_user_devices (user_id, device_hash, label) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, device_hash)
         DO UPDATE SET label = EXCLUDED.label, last_seen_at = NOW()",
    )
    .bind(user_id)
    .bind(&hash)
    .bind(&label)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((known == Some(false)).then_some(label))
}

/// Send a safety message. The sign-in or change itself already happened, so a failure here is
/// logged and not returned.
pub(super) async fn tell(
    state: &AppState,
    user_id: Uuid,
    scope: Option<(ScopeType, Uuid)>,
    event_code: &str,
    details: &[(&str, &str)],
) {
    let at = (chrono::Utc::now() + chrono::Duration::hours(7)).format("%d-%m-%Y %H.%M WIB");
    let mut vars = Map::from_iter([("at".to_string(), Value::from(at.to_string()))]);
    for (name, value) in details {
        vars.insert((*name).to_string(), Value::from(*value));
    }
    if let Err(error) =
        notifications::security_notice(state, user_id, scope, event_code, vars).await
    {
        tracing::error!(%error, event_code, "notifikasi keamanan gagal dibuat");
    }
}

#[cfg(test)]
mod tests {
    use super::label;

    #[test]
    fn a_device_is_named_like_people_name_it() {
        let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0 Safari/537.36";
        assert_eq!(label(chrome, false), "Chrome di Windows");
        let safari = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605 Version/18.0 Mobile Safari/604.1";
        assert_eq!(label(safari, false), "Safari di iOS");
        assert_eq!(
            label("okhttp/4.12 Android", true),
            "Aplikasi mobile di Android"
        );
    }
}

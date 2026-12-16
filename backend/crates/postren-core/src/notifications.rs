//! ACT-08: notifikasi per peran/pengguna, pengumuman per lembaga, dan setelan operasional.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post},
};
use chrono::{DateTime, Utc};
use postren_shared::{
    ApiResponse, AppError,
    audit::{AuditEntry, AuditRecorder},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize)]
pub struct NotificationDto {
    pub id: Uuid,
    pub audience: String,
    pub role_code: Option<String>,
    pub kind: String,
    pub title: String,
    pub body: Option<String>,
    pub link: Option<String>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AnnouncementDto {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub audience: String,
    pub pinned: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAnnouncementRequest {
    pub title: String,
    pub body: String,
    pub audience: Option<String>,
    pub pinned: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct SettingDto {
    pub setting_key: String,
    pub value: Value,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertSettingRequest {
    pub value: Value,
}

pub fn notifications_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_notifications))
        .route("/read-all", post(mark_all_read))
        .route("/{id}/read", post(mark_read))
        .route("/preferences", get(list_preferences).put(put_preference))
        .route("/push-tokens", post(register_push_token))
}

pub fn announcements_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_announcements).post(create_announcement))
        .route("/{id}", delete(delete_announcement))
}

pub fn settings_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_settings))
        .route("/{key}", get(get_setting).put(put_setting))
}

async fn list_notifications(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<NotificationDto>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, audience, role_code, kind, title, body, link, read_at, created_at
         FROM core_notifications
         WHERE scope_type = $1 AND scope_id = $2
           AND (user_id = $3 OR (user_id IS NULL AND (role_code IS NULL OR role_code = $4)))
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.user_id)
    .bind(auth.role_code.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| NotificationDto {
            id: r.get("id"),
            audience: r.get("audience"),
            role_code: r.get("role_code"),
            kind: r.get("kind"),
            title: r.get("title"),
            body: r.get("body"),
            link: r.get("link"),
            read_at: r.get("read_at"),
            created_at: r.get("created_at"),
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

async fn mark_read(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE core_notifications SET read_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND read_at IS NULL",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

async fn mark_all_read(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE core_notifications SET read_at = NOW()
         WHERE scope_type = $1 AND scope_id = $2
           AND (user_id = $3 OR (user_id IS NULL AND (role_code IS NULL OR role_code = $4)))
           AND read_at IS NULL",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.user_id)
    .bind(auth.role_code.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

async fn list_announcements(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AnnouncementDto>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT id, title, body, audience, pinned, published_at, created_at
         FROM core_announcements
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY pinned DESC, COALESCE(published_at, created_at) DESC
         LIMIT 50",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| AnnouncementDto {
            id: r.get("id"),
            title: r.get("title"),
            body: r.get("body"),
            audience: r.get("audience"),
            pinned: r.get("pinned"),
            published_at: r.get("published_at"),
            created_at: r.get("created_at"),
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

async fn create_announcement(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateAnnouncementRequest>,
) -> Result<Json<ApiResponse<AnnouncementDto>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let audience = req
        .audience
        .unwrap_or_else(|| "SEMUA".into())
        .to_ascii_uppercase();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO core_announcements
            (id, scope_type, scope_id, title, body, audience, pinned, published_at, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), $8)
         RETURNING id, title, body, audience, pinned, published_at, created_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.title.trim())
    .bind(req.body.trim())
    .bind(&audience)
    .bind(req.pinned.unwrap_or(false))
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(AnnouncementDto {
        id: r.get("id"),
        title: r.get("title"),
        body: r.get("body"),
        audience: r.get("audience"),
        pinned: r.get("pinned"),
        published_at: r.get("published_at"),
        created_at: r.get("created_at"),
    })))
}

async fn delete_announcement(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "DELETE FROM core_announcements WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

async fn list_settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SettingDto>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query(
        "SELECT setting_key, value, updated_at FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY setting_key",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        rows.into_iter()
            .map(|r| SettingDto {
                setting_key: r.get("setting_key"),
                value: r.get("value"),
                updated_at: r.get("updated_at"),
            })
            .collect(),
    )))
}

async fn get_setting(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(key): Path<String>,
) -> Result<Json<ApiResponse<SettingDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "SELECT setting_key, value, updated_at FROM core_settings
         WHERE scope_type = $1 AND scope_id = $2 AND setting_key = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&key)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Setelan tidak ditemukan."))?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SettingDto {
        setting_key: r.get("setting_key"),
        value: r.get("value"),
        updated_at: r.get("updated_at"),
    })))
}

async fn put_setting(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(key): Path<String>,
    Json(req): Json<UpsertSettingRequest>,
) -> Result<Json<ApiResponse<SettingDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let r = sqlx::query(
        "INSERT INTO core_settings (id, scope_type, scope_id, setting_key, value, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope_id, setting_key) DO UPDATE SET
            value = EXCLUDED.value,
            updated_by = EXCLUDED.updated_by,
            updated_at = NOW()
         RETURNING setting_key, value, updated_at",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&key)
    .bind(&req.value)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SettingDto {
        setting_key: r.get("setting_key"),
        value: r.get("value"),
        updated_at: r.get("updated_at"),
    })))
}

// ---------------------------------------------------------------------------
// T-081: layanan notifikasi (kanal, preferensi, template, token push).
// ---------------------------------------------------------------------------

/// Kanal pengiriman. `IN_APP` selalu tersedia; `EMAIL`/`PUSH` hanya bila
/// penerima punya alamat/token dan preferensinya aktif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    InApp,
    Email,
    Push,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InApp => "IN_APP",
            Self::Email => "EMAIL",
            Self::Push => "PUSH",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_uppercase().as_str() {
            "IN_APP" => Some(Self::InApp),
            "EMAIL" => Some(Self::Email),
            "PUSH" => Some(Self::Push),
            _ => None,
        }
    }
}

/// Satu notifikasi yang akan diterbitkan. Judul/isi berasal dari template
/// `event_code`; `vars` mengisi placeholder `{{kunci}}`.
pub struct NotifyEvent<'a> {
    pub scope_type: ScopeType,
    pub scope_id: Uuid,
    pub user_id: Option<Uuid>,
    pub role_code: Option<&'a str>,
    pub audience: &'a str,
    pub kind: &'a str,
    pub event_code: &'a str,
    pub link: Option<&'a str>,
    pub dedupe_key: Option<&'a str>,
    pub vars: serde_json::Map<String, Value>,
}

/// Mengisi `{{kunci}}` dari `vars`; placeholder tanpa nilai dibiarkan agar
/// template yang salah ketik terlihat saat ditinjau.
pub fn render_template(template: &str, vars: &serde_json::Map<String, Value>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("}}") else {
            break;
        };
        let key = rest[start + 2..start + end].trim();
        match vars.get(key) {
            Some(Value::String(value)) => out.push_str(value),
            Some(value) => out.push_str(&value.to_string()),
            None => out.push_str(&rest[start..start + end + 2]),
        }
        rest = &rest[start + end + 2..];
    }
    out.push_str(rest);
    out
}

async fn enabled_channels(
    conn: &mut PgConnection,
    user_id: Option<Uuid>,
    scope_id: Uuid,
) -> Result<Vec<Channel>, AppError> {
    let Some(user_id) = user_id else {
        // Notifikasi peran tidak punya penerima tunggal; hanya in-app.
        return Ok(vec![Channel::InApp]);
    };
    let rows: Vec<(String, bool)> = sqlx::query_as(
        "SELECT channel, enabled FROM core_notification_preferences
         WHERE user_id = $1 AND scope_id = $2",
    )
    .bind(user_id)
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok([Channel::InApp, Channel::Email, Channel::Push]
        .into_iter()
        .filter(|channel| {
            rows.iter()
                .find(|(code, _)| code == channel.as_str())
                .is_none_or(|(_, enabled)| *enabled)
        })
        .collect())
}

/// Menerbitkan notifikasi: satu baris in-app (dengan `dedupe_key`), lalu antrean
/// outbox untuk email/push sehingga kegagalan kirim dicoba ulang worker T-030.
/// `Ok(None)` berarti duplikat (dedupe) atau semua kanal dimatikan.
pub async fn publish(
    conn: &mut PgConnection,
    event: NotifyEvent<'_>,
) -> Result<Option<Uuid>, AppError> {
    let template: Option<(String, String)> = sqlx::query_as(
        "SELECT title_template, body_template FROM core_notification_templates WHERE code = $1",
    )
    .bind(event.event_code)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((title_template, body_template)) = template else {
        // Notifikasi tidak boleh menggagalkan alur bisnis (mis. approval); template
        // hilang dicatat agar terlihat dan diperbaiki.
        tracing::warn!(
            event_code = event.event_code,
            "notifications: template tidak ditemukan, notifikasi dilewati"
        );
        return Ok(None);
    };
    let title = render_template(&title_template, &event.vars);
    let body = render_template(&body_template, &event.vars);

    let channels = enabled_channels(&mut *conn, event.user_id, event.scope_id).await?;
    if channels.is_empty() {
        return Ok(None);
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        "INSERT INTO core_notifications
            (id, scope_type, scope_id, user_id, audience, role_code, kind, title, body, link,
             event_code, dedupe_key, payload)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(event.scope_type.as_str())
    .bind(event.scope_id)
    .bind(event.user_id)
    .bind(event.audience)
    .bind(event.role_code)
    .bind(event.kind)
    .bind(&title)
    .bind(&body)
    .bind(event.link)
    .bind(event.event_code)
    .bind(event.dedupe_key)
    .bind(Value::Object(event.vars.clone()))
    .execute(&mut *conn)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(None);
    }

    if let Some(user_id) = event.user_id {
        if channels.contains(&Channel::Email) {
            let email: Option<Option<String>> =
                sqlx::query_scalar("SELECT email FROM core_users WHERE id = $1")
                    .bind(user_id)
                    .fetch_optional(&mut *conn)
                    .await?;
            if let Some(to) = email.flatten().filter(|value| !value.trim().is_empty()) {
                enqueue_channel(
                    conn,
                    id,
                    Channel::Email,
                    &to,
                    &title,
                    &body,
                    event.link,
                    event.event_code,
                )
                .await?;
            }
        }
        if channels.contains(&Channel::Push) {
            let tokens: Vec<String> = sqlx::query_scalar(
                "SELECT token FROM core_push_tokens WHERE user_id = $1 AND scope_id = $2",
            )
            .bind(user_id)
            .bind(event.scope_id)
            .fetch_all(&mut *conn)
            .await?;
            for token in tokens {
                enqueue_channel(
                    conn,
                    id,
                    Channel::Push,
                    &token,
                    &title,
                    &body,
                    event.link,
                    event.event_code,
                )
                .await?;
            }
        }
    }
    Ok(Some(id))
}

#[allow(clippy::too_many_arguments)]
async fn enqueue_channel(
    conn: &mut PgConnection,
    notification_id: Uuid,
    channel: Channel,
    to: &str,
    title: &str,
    body: &str,
    link: Option<&str>,
    event_code: &str,
) -> Result<(), AppError> {
    let payload = serde_json::json!({
        "notification_id": notification_id,
        "channel": channel.as_str(),
        "to": to,
        "title": title,
        "body": body,
        "link": link,
        "event_code": event_code,
    });
    sqlx::query(
        "INSERT INTO core_integration_outbox (id, idempotency_key, target, payload)
         VALUES ($1, $2, 'notifications', $3)
         ON CONFLICT (idempotency_key) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(format!(
        "notification:{}:{}:{}",
        notification_id,
        channel.as_str(),
        to
    ))
    .bind(payload)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct PreferenceDto {
    pub channel: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePreferenceRequest {
    pub channel: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct RegisterPushTokenRequest {
    pub token: String,
    pub platform: String,
}

async fn list_preferences(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PreferenceDto>>>, AppError> {
    let (_, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows: Vec<(String, bool)> = sqlx::query_as(
        "SELECT channel, enabled FROM core_notification_preferences
         WHERE user_id = $1 AND scope_id = $2",
    )
    .bind(auth.user_id)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let items = [Channel::InApp, Channel::Email, Channel::Push]
        .into_iter()
        .map(|channel| PreferenceDto {
            channel: channel.as_str().to_string(),
            enabled: rows
                .iter()
                .find(|(code, _)| code == channel.as_str())
                .is_none_or(|(_, enabled)| *enabled),
        })
        .collect();
    Ok(Json(ApiResponse::new(items)))
}

async fn put_preference(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdatePreferenceRequest>,
) -> Result<Json<ApiResponse<PreferenceDto>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let Some(channel) = Channel::parse(&req.channel) else {
        return Err(AppError::bad_request(
            "NOTIFICATION_CHANNEL_INVALID",
            "Kanal notifikasi harus IN_APP, EMAIL, atau PUSH.",
        ));
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_notification_preferences
            (id, user_id, scope_type, scope_id, channel, enabled)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (user_id, scope_id, channel) DO UPDATE
         SET enabled = EXCLUDED.enabled, updated_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(channel.as_str())
    .bind(req.enabled)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_notification_preferences",
            entity_id: auth.user_id,
            action: "UPDATE_PREFERENCE",
            before_state: None,
            after_state: Some(serde_json::json!({
                "channel": channel.as_str(),
                "enabled": req.enabled,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(PreferenceDto {
        channel: channel.as_str().to_string(),
        enabled: req.enabled,
    })))
}

async fn register_push_token(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RegisterPushTokenRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let token = req.token.trim();
    if token.len() < 8 || token.len() > 300 {
        return Err(AppError::bad_request(
            "PUSH_TOKEN_INVALID",
            "Token push harus 8-300 karakter.",
        ));
    }
    let platform = req.platform.trim().to_ascii_uppercase();
    if !matches!(platform.as_str(), "ANDROID" | "IOS" | "WEB") {
        return Err(AppError::bad_request(
            "PUSH_PLATFORM_INVALID",
            "Platform push harus ANDROID, IOS, atau WEB.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "INSERT INTO core_push_tokens (id, user_id, scope_type, scope_id, platform, token)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (token) DO UPDATE
         SET user_id = EXCLUDED.user_id, scope_type = EXCLUDED.scope_type,
             scope_id = EXCLUDED.scope_id, platform = EXCLUDED.platform,
             last_seen_at = NOW()",
    )
    .bind(Uuid::now_v7())
    .bind(auth.user_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&platform)
    .bind(token)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_push_tokens",
            entity_id: auth.user_id,
            action: "REGISTER_PUSH_TOKEN",
            before_state: None,
            after_state: Some(serde_json::json!({ "platform": platform })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn template_placeholders_are_filled() {
        let mut vars = serde_json::Map::new();
        vars.insert("module".into(), json!("expenses"));
        vars.insert("count".into(), json!(3));
        assert_eq!(
            render_template("Modul {{module}} punya {{ count }} baris", &vars),
            "Modul expenses punya 3 baris"
        );
    }

    #[test]
    fn missing_placeholder_is_left_visible() {
        let vars = serde_json::Map::new();
        assert_eq!(render_template("Halo {{nama}}", &vars), "Halo {{nama}}");
    }

    #[test]
    fn channel_parse_is_strict() {
        assert_eq!(Channel::parse("email"), Some(Channel::Email));
        assert_eq!(Channel::parse(" PUSH "), Some(Channel::Push));
        assert_eq!(Channel::parse("sms"), None);
    }
}

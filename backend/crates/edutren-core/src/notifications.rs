//! ACT-08: notifications per role/user, announcements per institution, and operational settings.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post},
};
use chrono::{DateTime, Utc};
use edutren_shared::{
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

pub fn notifications_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_notifications))
        .route("/read-all", post(mark_all_read))
        .route("/{id}/read", post(mark_read))
        .route("/preferences", get(list_preferences).put(put_preference))
        .route(
            "/push-tokens",
            post(register_push_token).delete(remove_push_token),
        )
}

pub fn announcements_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_announcements).post(create_announcement))
        .route("/{id}", delete(delete_announcement))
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

/// Daily notification digest for the workspace (reader of the `notification_digest` key).
pub async fn digest_enabled(state: &AppState, scope_type: &str, scope_id: Uuid) -> bool {
    crate::settings::digest_enabled(state, scope_type, scope_id).await
}

// ---------------------------------------------------------------------------
// Layanan notifikasi (kanal, preferensi, template, token push).
// ---------------------------------------------------------------------------

/// Delivery channel. `IN_APP` is always available; `EMAIL`/`PUSH` only when
/// the recipient has an address/token and their preference is on.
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

/// One notification to be published. The title/body come from the
/// `event_code` template; `vars` fills the `{{key}}` placeholders.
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

/// Indonesian labels for approval stage codes in notifications, so users
/// do not read raw codes such as `SK_REVIEW` or `edit`.
pub fn stage_label(stage: &str) -> String {
    match stage.trim().to_uppercase().as_str() {
        "SK_REVIEW" => "SK pegawai".to_string(),
        "EXPENSE_CLAIM" | "REVIEW" => "klaim biaya".to_string(),
        "LEAVE" => "cuti".to_string(),
        "INVOICE_ADJUSTMENT" | "ADJUSTMENT" => "penyesuaian tagihan".to_string(),
        "POS_VOID" | "VOID" => "pembatalan penjualan".to_string(),
        "CREATE" => "penambahan data".to_string(),
        "EDIT" => "perubahan data".to_string(),
        "DELETE" => "penghapusan data".to_string(),
        other => other.to_lowercase().replace('_', " "),
    }
}

/// Module labels for approval notification messages.
pub fn module_label(module: &str) -> &'static str {
    match module.trim().to_lowercase().as_str() {
        "academic" => "Akademik",
        "employees" => "Pegawai",
        "students" => "Peserta Didik",
        "expenses" => "Klaim Biaya",
        "time_off" => "Cuti",
        "invoicing" => "Tagihan",
        "pos" => "POS",
        "payroll" => "Gaji",
        "assets" => "Aset",
        "inventory" => "Inventori",
        "library" => "Perpustakaan",
        "website" => "Situs",
        "blog" => "Blog",
        "boarding" => "Asrama",
        _ => "modul terkait",
    }
}

/// Fills `{{key}}` from `vars`; placeholders without a value are left as is so
/// mistyped templates are visible during review.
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
        // Role notifications have no single recipient; in-app only.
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

/// Publishes a notification: one in-app row (with `dedupe_key`), then an outbox
/// queue entry for email/push so delivery failures are retried by the worker.
/// `Ok(None)` means a duplicate (dedupe) or all channels are turned off.
pub async fn publish(
    state: &AppState,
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
        // A notification must not fail a business flow (e.g. approval); a missing
        // template is logged so it is visible and gets fixed.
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
        // `notification_digest` (K-51): when the daily digest is on for the workspace,
        // event notifications stay in-app but email is held (sent in the digest).
        let digest = if channels.contains(&Channel::Email) {
            digest_enabled(state, event.scope_type.as_str(), event.scope_id).await
        } else {
            false
        };
        if channels.contains(&Channel::Email) && !digest {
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
    }
    for token in push_tokens(&mut *conn, &event).await? {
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
    Ok(Some(id))
}

/// Outbox target of [`GuardianNotice`].
pub const GUARDIAN_NOTICE_TARGET: &str = "guardian_notices";

/// A message for the guardians of one student.
///
/// Modules only queue it: a module that runs on its own has no access to accounts and phones,
/// so the gateway worker looks up the guardians in [`tell_guardians`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardianNotice {
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub student_id: Uuid,
    pub event_code: String,
    pub link: String,
    /// Names what happened, so each guardian is told once.
    pub dedupe_key: String,
    /// Values for the template; `student` is filled in with the student's name.
    pub vars: serde_json::Map<String, Value>,
}

impl GuardianNotice {
    /// Queue it in the transaction that writes what the message is about.
    pub async fn enqueue(&self, conn: &mut PgConnection) -> Result<(), AppError> {
        let payload = serde_json::to_value(self)
            .map_err(|e| AppError::Internal(format!("guardian notice payload: {e}")))?;
        sqlx::query(
            "INSERT INTO core_integration_outbox (id, idempotency_key, target, payload)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (idempotency_key) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(format!("{GUARDIAN_NOTICE_TARGET}:{}", self.dedupe_key))
        .bind(GUARDIAN_NOTICE_TARGET)
        .bind(payload)
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Publish a notice to every guardian who has an active account in the student's workspace.
/// Returns how many were told now; a repeated call tells nobody twice.
pub async fn tell_guardians(state: &AppState, notice: &GuardianNotice) -> Result<usize, AppError> {
    let (scope_type, scope_id) = match (notice.institution_id, notice.foundation_id) {
        (Some(id), _) => (ScopeType::Institution, id),
        (None, Some(id)) => (ScopeType::Foundation, id),
        (None, None) => return Err(AppError::Internal("guardian notice without scope".into())),
    };
    let context = crate::tenant::TenantContext {
        foundation_id: notice.foundation_id,
        institution_id: notice.institution_id,
        bypass: false,
    };
    crate::tenant::scope(context, async {
        let mut tx =
            begin_tenant_tx(&state.pool, notice.foundation_id, notice.institution_id).await?;
        let Some(student) =
            crate::people::student_name(&mut *tx, scope_type, scope_id, notice.student_id).await?
        else {
            // The student was removed while the notice waited.
            return Ok(0);
        };
        let guardians: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT u.id
             FROM m_students.mod_students s
             JOIN core_guardianships g ON g.student_person_id = s.person_id
             JOIN core_users u ON u.person_id = g.guardian_person_id AND u.is_active
             WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3
               AND EXISTS (
                    SELECT 1 FROM core_context_memberships m
                    WHERE m.user_id = u.id AND m.is_active AND m.role_code = 'GUARDIAN'
                      AND COALESCE(m.institution_id, m.foundation_id) = $3)",
        )
        .bind(notice.student_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut vars = notice.vars.clone();
        vars.insert("student".into(), Value::String(student));
        let mut told = 0;
        for user_id in guardians {
            let dedupe_key = format!("{}:{user_id}", notice.dedupe_key);
            let published = publish(
                state,
                &mut tx,
                NotifyEvent {
                    scope_type,
                    scope_id,
                    user_id: Some(user_id),
                    role_code: None,
                    audience: "wali",
                    kind: "INFO",
                    event_code: &notice.event_code,
                    link: Some(&notice.link),
                    dedupe_key: Some(&dedupe_key),
                    vars: vars.clone(),
                },
            )
            .await?;
            told += usize::from(published.is_some());
        }
        tx.commit().await?;
        Ok(told)
    })
    .await
}

/// Phones of the recipient, or of everyone who holds the role a message is meant for.
/// People who turned push off are left out.
async fn push_tokens(
    conn: &mut PgConnection,
    event: &NotifyEvent<'_>,
) -> Result<Vec<String>, AppError> {
    if event.user_id.is_none() && event.role_code.is_none() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_scalar(
        "SELECT t.token FROM core_push_tokens t
         WHERE t.scope_type = $1 AND t.scope_id = $2
           AND CASE WHEN $3::uuid IS NOT NULL THEN t.user_id = $3
                    ELSE EXISTS (
                        SELECT 1 FROM core_context_memberships m
                        WHERE m.user_id = t.user_id AND m.is_active AND m.role_code = $4
                          AND COALESCE(m.institution_id, m.foundation_id) = $2)
               END
           AND NOT EXISTS (
                SELECT 1 FROM core_notification_preferences p
                WHERE p.user_id = t.user_id AND p.scope_id = $2
                  AND p.channel = 'PUSH' AND NOT p.enabled)",
    )
    .bind(event.scope_type.as_str())
    .bind(event.scope_id)
    .bind(event.user_id)
    .bind(event.role_code)
    .fetch_all(conn)
    .await?)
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
    // The phone may have been registered by another person or workspace before, a row the
    // tenant transaction cannot see.
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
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

#[derive(Debug, Deserialize)]
pub struct RemovePushTokenRequest {
    pub token: String,
}

/// Signing out on a phone: the next person on that phone must not get these messages.
async fn remove_push_token(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RemovePushTokenRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    auth.active_module_scope()?;
    // The phone may have been registered by another person or workspace before, a row the
    // tenant transaction cannot see.
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let removed = sqlx::query("DELETE FROM core_push_tokens WHERE token = $1 AND user_id = $2")
        .bind(req.token.trim())
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "core_push_tokens",
            entity_id: auth.user_id,
            action: "REMOVE_PUSH_TOKEN",
            before_state: None,
            after_state: Some(serde_json::json!({ "removed": removed })),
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

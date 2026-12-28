//! Email delivery configuration & bridge client (default: `edutren-website` email bridge
//! with free quota 100/day and 500/month, or 3,000/month on Paid), per-Foundation & per-Institution
//! custom sender domains, and Option B live demo sandbox provisioning endpoint (HMAC-guarded).

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    routing::{delete, get, post},
};
use chrono::Utc;
use edutren_shared::{ApiResponse, AppError};
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
    storage_bridge::bridge_credentials_for,
};

pub const CONFIG_KEY: &str = "email";

pub fn system_router() -> Router<AppState> {
    Router::new()
        .route("/email", get(get_email_config).put(put_email_config))
        .route("/email/usage", get(get_email_usage))
        .route("/email/test", post(send_test_email))
        .route("/demo-provision", post(demo_provision))
        .route("/demo-provision/{workspace_id}", delete(demo_cleanup))
}

pub fn domain_router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_email_domains).post(create_email_domain))
        .route("/{id}/verify", post(verify_email_domain))
        .route("/{id}", delete(delete_email_domain))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailConfig {
    /// `edutren_bridge` (default, uses edutren-website AWS SES) or `smtp` (custom SMTP env).
    #[serde(default = "default_email_mode")]
    pub mode: String,
    #[serde(default)]
    pub from_name: String,
    #[serde(default)]
    pub reply_to: String,
}

fn default_email_mode() -> String {
    "edutren_bridge".to_string()
}

impl Default for EmailConfig {
    fn default() -> Self {
        Self {
            mode: default_email_mode(),
            from_name: String::new(),
            reply_to: String::new(),
        }
    }
}

pub async fn load_email_config(state: &AppState) -> EmailConfig {
    let val: Option<Value> =
        sqlx::query_scalar("SELECT value FROM core_platform_config WHERE key = $1")
            .bind(CONFIG_KEY)
            .fetch_optional(&state.pool)
            .await
            .ok()
            .flatten();
    val.and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

async fn get_email_config(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    auth.require_superadmin()?;
    let cfg = load_email_config(&state).await;
    Ok(Json(ApiResponse::new(json!({
        "mode": cfg.mode,
        "from_name": cfg.from_name,
        "reply_to": cfg.reply_to,
        "smtp_env_configured": state.config.smtp_host.is_some(),
        "smtp_from": state.config.smtp_from,
    }))))
}

async fn put_email_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<EmailConfig>,
) -> Result<Json<ApiResponse<EmailConfig>>, AppError> {
    auth.require_superadmin()?;
    let mode = req.mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "edutren_bridge" | "smtp") {
        return Err(AppError::bad_request(
            "EMAIL_MODE_INVALID",
            "Mode email harus edutren_bridge atau smtp.",
        ));
    }
    let reply_to = req.reply_to.trim().to_string();
    if !reply_to.is_empty() && (!reply_to.contains('@') || reply_to.contains(['\r', '\n'])) {
        return Err(AppError::bad_request(
            "EMAIL_REPLY_TO_INVALID",
            "Alamat reply-to tidak valid.",
        ));
    }
    let cfg = EmailConfig {
        mode,
        from_name: req
            .from_name
            .trim()
            .chars()
            .filter(|c| !matches!(c, '\r' | '\n'))
            .take(80)
            .collect(),
        reply_to,
    };
    sqlx::query(
        "INSERT INTO core_platform_config (key, value, updated_at)
         VALUES ($1, $2, NOW())
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()",
    )
    .bind(CONFIG_KEY)
    .bind(serde_json::to_value(&cfg).unwrap_or_else(|_| json!({})))
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(cfg)))
}

pub struct BridgeEmailMessage<'a> {
    pub scope_type: &'a str,
    pub scope_id: &'a str,
    pub parent_foundation_id: Option<&'a str>,
    pub to: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    pub html: Option<&'a str>,
}

/// Sends an email via the `edutren-website` email bridge (quota follows active registrant plan).
pub async fn send_email_via_bridge(
    state: &AppState,
    msg: BridgeEmailMessage<'_>,
) -> Result<Value, AppError> {
    let cfg = load_email_config(state).await;
    let sid = Uuid::parse_str(msg.scope_id).ok();
    let scope_opt = if sid.is_some() {
        Some(msg.scope_type)
    } else {
        None
    };
    let (origin, token, inst_id) = bridge_credentials_for(state, scope_opt, sid).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .post(format!("{origin}/v1/bridge/email/send"))
        .timeout(std::time::Duration::from_secs(20))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .json(&json!({
            "scope_type": msg.scope_type,
            "scope_id": msg.scope_id,
            "parent_foundation_id": msg.parent_foundation_id,
            "to": msg.to,
            "subject": msg.subject,
            "body": msg.body,
            "html": msg.html,
            "from_name": if cfg.from_name.is_empty() { None } else { Some(cfg.from_name) },
            "reply_to": if cfg.reply_to.is_empty() { None } else { Some(cfg.reply_to) },
        }))
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let err_msg = payload["error"]["message"]
            .as_str()
            .or_else(|| payload["message"].as_str())
            .unwrap_or("Pengiriman email melalui layanan Edutren gagal.")
            .to_string();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::bad_request("MAIL_QUOTA_EXCEEDED", err_msg));
        }
        return Err(AppError::Internal(err_msg));
    }
    Ok(payload)
}

async fn get_email_usage(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    if !auth.is_superadmin {
        require_permission(&auth, Permission::Manage)?;
    }
    let (scope_opt, sid) = auth
        .active_module_scope()
        .map(|(st, id)| (Some(st.as_str().to_string()), Some(id)))
        .unwrap_or((None, None));
    let (origin, token, inst_id) =
        bridge_credentials_for(&state, scope_opt.as_deref(), sid).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .get(format!("{origin}/v1/bridge/email/usage"))
        .timeout(std::time::Duration::from_secs(12))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let mut payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        return Err(AppError::service_unavailable(
            "EMAIL_BRIDGE_USAGE_FAILED",
            payload["error"]["message"]
                .as_str()
                .or_else(|| payload["message"].as_str())
                .unwrap_or("Gagal membaca kuota email."),
        ));
    }
    if let Some(obj) = payload.as_object_mut() {
        obj.remove("owner_key");
    }
    Ok(Json(ApiResponse::new(payload)))
}

#[derive(Debug, Deserialize)]
struct TestEmailRequest {
    to: String,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

async fn send_test_email(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TestEmailRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    if !auth.is_superadmin {
        require_permission(&auth, Permission::Manage)?;
    }
    let to = req.to.trim();
    if to.is_empty() || !to.contains('@') || to.contains(['\r', '\n']) {
        return Err(AppError::bad_request(
            "EMAIL_INVALID",
            "Alamat email tujuan uji tidak valid.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let subject = req
        .subject
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Uji pengiriman email Edutren");
    let body = req
        .body
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Ini adalah email uji coba dari server Edutren Anda.");
    let fid = auth.foundation_id.map(|id| id.to_string());
    let out = send_email_via_bridge(
        &state,
        BridgeEmailMessage {
            scope_type: scope_type.as_str(),
            scope_id: &scope_id.to_string(),
            parent_foundation_id: fid.as_deref(),
            to,
            subject,
            body,
            html: None,
        },
    )
    .await?;
    Ok(Json(ApiResponse::new(out)))
}

/* ---------- Custom Sender Email Domains (per Foundation & per Institution) ---------- */

async fn list_email_domains(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (origin, token, inst_id) =
        bridge_credentials_for(&state, Some(scope_type.as_str()), Some(scope_id)).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .get(format!(
            "{origin}/v1/bridge/email/domains?scope_type={}&scope_id={scope_id}",
            scope_type.as_str()
        ))
        .timeout(std::time::Duration::from_secs(12))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge domain email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!([]));
    if !status.is_success() {
        return Err(AppError::service_unavailable(
            "EMAIL_DOMAIN_LIST_FAILED",
            payload["error"]["message"]
                .as_str()
                .or_else(|| payload["message"].as_str())
                .unwrap_or("Gagal memuat daftar domain email."),
        ));
    }
    Ok(Json(ApiResponse::new(payload)))
}

#[derive(Debug, Deserialize)]
struct CreateDomainRequest {
    domain: String,
    from_address: String,
    #[serde(default)]
    from_name: String,
}

async fn create_email_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateDomainRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (origin, token, inst_id) =
        bridge_credentials_for(&state, Some(scope_type.as_str()), Some(scope_id)).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .post(format!("{origin}/v1/bridge/email/domains"))
        .timeout(std::time::Duration::from_secs(20))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .json(&json!({
            "scope_type": scope_type.as_str(),
            "scope_id": scope_id.to_string(),
            "domain": req.domain.trim(),
            "from_address": req.from_address.trim(),
            "from_name": req.from_name.trim(),
        }))
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge domain email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        return Err(AppError::bad_request(
            "EMAIL_DOMAIN_FAILED",
            payload["error"]["message"]
                .as_str()
                .or_else(|| payload["message"].as_str())
                .unwrap_or("Gagal mendaftarkan domain email."),
        ));
    }
    Ok(Json(ApiResponse::new(payload)))
}

async fn verify_email_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (origin, token, inst_id) =
        bridge_credentials_for(&state, Some(scope_type.as_str()), Some(scope_id)).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .post(format!(
            "{origin}/v1/bridge/email/domains/{id}/verify?scope_type={}&scope_id={scope_id}",
            scope_type.as_str()
        ))
        .timeout(std::time::Duration::from_secs(20))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge domain email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        return Err(AppError::bad_request(
            "EMAIL_DOMAIN_VERIFY_FAILED",
            payload["error"]["message"]
                .as_str()
                .or_else(|| payload["message"].as_str())
                .unwrap_or("Gagal memverifikasi domain email."),
        ));
    }
    Ok(Json(ApiResponse::new(payload)))
}

async fn delete_email_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (origin, token, inst_id) =
        bridge_credentials_for(&state, Some(scope_type.as_str()), Some(scope_id)).await?;
    let client = crate::storage_bridge::bridge_http_client();
    let res = client
        .delete(format!(
            "{origin}/v1/bridge/email/domains/{id}?scope_type={}&scope_id={scope_id}",
            scope_type.as_str()
        ))
        .timeout(std::time::Duration::from_secs(12))
        .header("x-edutren-license-token", token)
        .header("x-edutren-installation-id", inst_id)
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "EMAIL_BRIDGE_UNREACHABLE",
                format!("Bridge domain email tidak terjangkau: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        return Err(AppError::bad_request(
            "EMAIL_DOMAIN_DELETE_FAILED",
            payload["error"]["message"]
                .as_str()
                .or_else(|| payload["message"].as_str())
                .unwrap_or("Gagal menghapus domain email."),
        ));
    }
    Ok(Json(ApiResponse::new(payload)))
}

/* ---------- Option B: Live Demo Sandbox Provisioning ---------- */

fn verify_demo_hmac(headers: &HeaderMap, message: &[u8]) -> Result<(), AppError> {
    let secret = std::env::var("EDUTREN_DEMO_SANDBOX_SECRET")
        .ok()
        .filter(|s| s.len() >= 16)
        .ok_or_else(|| {
            AppError::not_found(
                "DEMO_SANDBOX_DISABLED",
                "Server ini bukan host sandbox demo.",
            )
        })?;
    let ts_raw = headers
        .get("x-edutren-demo-timestamp")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or_else(|| {
            AppError::forbidden(
                "DEMO_TIMESTAMP_MISSING",
                None,
                "Header timestamp demo wajib diisi.",
            )
        })?;
    let ts_val: i64 = ts_raw.parse().map_err(|_| {
        AppError::forbidden(
            "DEMO_TIMESTAMP_INVALID",
            None,
            "Format timestamp demo tidak sah.",
        )
    })?;
    if (Utc::now().timestamp() - ts_val).abs() > 300 {
        return Err(AppError::forbidden(
            "DEMO_TIMESTAMP_EXPIRED",
            None,
            "Permintaan demo sudah kedaluwarsa.",
        ));
    }
    let sig_hex = headers
        .get("x-edutren-demo-signature")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or_else(|| {
            AppError::forbidden(
                "DEMO_SIGNATURE_MISSING",
                None,
                "Tanda tangan demo wajib diisi.",
            )
        })?;
    let sig_bytes = hex::decode(sig_hex).map_err(|_| {
        AppError::forbidden(
            "DEMO_SIGNATURE_INVALID",
            None,
            "Format tanda tangan demo tidak sah.",
        )
    })?;
    let mut signed_msg = Vec::with_capacity(ts_raw.len() + 1 + message.len());
    signed_msg.extend_from_slice(ts_raw.as_bytes());
    signed_msg.push(b'.');
    signed_msg.extend_from_slice(message);
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    hmac::verify(&key, &signed_msg, &sig_bytes).map_err(|_| {
        AppError::forbidden(
            "DEMO_SIGNATURE_INVALID",
            None,
            "Tanda tangan demo tidak cocok.",
        )
    })
}

#[derive(Debug, Deserialize)]
struct DemoProvisionRequest {
    code: String,
    institution_name: String,
    #[serde(default)]
    category: Option<String>,
    admin_name: String,
}

async fn demo_provision(
    State(state): State<AppState>,
    headers: HeaderMap,
    raw: Bytes,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    verify_demo_hmac(&headers, &raw)?;
    let req: DemoProvisionRequest = serde_json::from_slice(&raw)
        .map_err(|_| AppError::bad_request("DEMO_PAYLOAD_INVALID", "Payload demo tidak valid."))?;
    let category = match req
        .category
        .as_deref()
        .unwrap_or("FORMAL")
        .trim()
        .to_ascii_uppercase()
        .as_str()
    {
        "FORMAL" | "PESANTREN" | "DINIYAH" | "NON_FORMAL" | "HIGHER_ED" => req
            .category
            .as_deref()
            .unwrap_or("FORMAL")
            .trim()
            .to_ascii_uppercase(),
        _ => "FORMAL".to_string(),
    };
    let clean_code: String = req
        .code
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(24)
        .collect();
    if clean_code.is_empty() {
        return Err(AppError::bad_request(
            "DEMO_CODE_INVALID",
            "Kode demo tidak sah.",
        ));
    }
    let inst_id = Uuid::now_v7();
    let user_id = Uuid::now_v7();
    let membership_id = Uuid::now_v7();
    let email = format!("demo-{clean_code}@sandbox.edutren.local");
    let mut pw_rand = [0u8; 12];
    SystemRandom::new()
        .fill(&mut pw_rand)
        .map_err(|_| AppError::Internal("Gagal membuat kata sandi demo.".to_string()))?;
    let raw_pw = format!("Edutren!{}", hex::encode(pw_rand));
    let pw_hash = edutren_auth::password::hash_password(&raw_pw)?;
    let inst_code = format!("DEMO-{}", clean_code.to_ascii_uppercase());

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_institutions (id, governance_mode, code, name, category)
         VALUES ($1, 'STANDALONE', $2, $3, $4)",
    )
    .bind(inst_id)
    .bind(&inst_code)
    .bind(req.institution_name.trim())
    .bind(&category)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_users (id, full_name, email, password_hash, is_active)
         VALUES ($1, $2, $3, $4, TRUE)",
    )
    .bind(user_id)
    .bind(req.admin_name.trim())
    .bind(&email)
    .bind(&pw_hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code, is_active)
         VALUES ($1, $2, 'INSTITUTION', $3, 'INSTITUTION_ADMIN', TRUE)",
    )
    .bind(membership_id)
    .bind(user_id)
    .bind(inst_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    // A demo without modules or sample data is not what the visitor was promised, so a failed one
    // is taken away again and reported instead of handed out.
    let seeded = crate::dev_seed::seed_workspace(
        &state,
        crate::registry::ScopeType::Institution,
        inst_id,
        Some(&category),
        user_id,
    )
    .await;
    let problem = match seeded {
        Ok(summary) if summary.modules_enabled > 0 && summary.students > 0 => None,
        Ok(summary) => Some(format!("{summary:?}")),
        Err(error) => Some(error.to_string()),
    };
    if let Some(problem) = problem {
        remove_demo(&state, inst_id).await?;
        return Err(AppError::Internal(format!(
            "data contoh demo tidak dapat disiapkan: {problem}"
        )));
    }

    let base_url = state
        .config
        .public_app_url
        .as_deref()
        .unwrap_or("https://demo.edutren.id")
        .trim_end_matches('/');
    Ok(Json(ApiResponse::new(json!({
        "workspace_id": inst_id.to_string(),
        "scope_type": "INSTITUTION",
        "url": format!("{base_url}/login"),
        "email": email,
        "password": raw_pw,
        "created_at": Utc::now(),
    }))))
}

async fn demo_cleanup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    verify_demo_hmac(&headers, workspace_id.to_string().as_bytes())?;
    let deleted = remove_demo(&state, workspace_id).await?;
    Ok(Json(ApiResponse::new(
        json!({ "deleted": deleted, "workspace_id": workspace_id }),
    )))
}

/// Close a demo workspace and its account; `false` when it was closed before.
async fn remove_demo(state: &AppState, workspace_id: Uuid) -> Result<bool, AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let deleted = sqlx::query(
        "UPDATE core_institutions SET deleted_at = NOW()
         WHERE id = $1 AND code LIKE 'DEMO-%' AND deleted_at IS NULL",
    )
    .bind(workspace_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query("UPDATE core_context_memberships SET is_active = FALSE WHERE institution_id = $1")
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE core_users
         SET is_active = FALSE, token_version = token_version + 1
         WHERE email LIKE 'demo-%@sandbox.edutren.local'
           AND id IN (SELECT user_id FROM core_context_memberships WHERE institution_id = $1)",
    )
    .bind(workspace_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE core_refresh_tokens SET revoked_at = NOW()
         WHERE revoked_at IS NULL
           AND user_id IN (
               SELECT u.id FROM core_users u
               JOIN core_context_memberships m ON m.user_id = u.id
               WHERE m.institution_id = $1 AND u.email LIKE 'demo-%@sandbox.edutren.local'
           )",
    )
    .bind(workspace_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(deleted > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(secret: &str, ts: &str, body: &[u8]) -> String {
        let mut msg = Vec::with_capacity(ts.len() + 1 + body.len());
        msg.extend_from_slice(ts.as_bytes());
        msg.push(b'.');
        msg.extend_from_slice(body);
        let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
        hex::encode(hmac::sign(&key, &msg).as_ref())
    }

    #[test]
    fn demo_hmac_verifies_valid_and_rejects_expired_or_tampered() {
        let secret = "0123456789abcdef0123456789abcdef";
        // SAFETY: unit test runs single-process check on dedicated env key.
        unsafe {
            std::env::set_var("EDUTREN_DEMO_SANDBOX_SECRET", secret);
        }
        let body = br#"{"code":"abc123"}"#;
        let now_ts = Utc::now().timestamp().to_string();
        let mut headers = HeaderMap::new();
        headers.insert("x-edutren-demo-timestamp", now_ts.parse().unwrap());
        headers.insert(
            "x-edutren-demo-signature",
            sign(secret, &now_ts, body).parse().unwrap(),
        );
        assert!(verify_demo_hmac(&headers, body).is_ok());

        // Tampered body rejected.
        assert!(verify_demo_hmac(&headers, br#"{"code":"evil"}"#).is_err());

        // Expired timestamp rejected (> 300s).
        let old_ts = (Utc::now().timestamp() - 400).to_string();
        let mut old_headers = HeaderMap::new();
        old_headers.insert("x-edutren-demo-timestamp", old_ts.parse().unwrap());
        old_headers.insert(
            "x-edutren-demo-signature",
            sign(secret, &old_ts, body).parse().unwrap(),
        );
        assert!(verify_demo_hmac(&old_headers, body).is_err());
    }
}

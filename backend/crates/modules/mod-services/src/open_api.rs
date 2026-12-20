//! API & Webhook: langganan webhook untuk aplikasi lain milik lembaga dan
//! antrean pengirimannya. Rahasia penanda tangan dibuat server, ditampilkan
//! sekali saat dibuat, dan hanya disimpan hash-nya.
//!
//! Pengiriman ke URL luar (HTTP POST bertanda tangan) dijalankan pekerja
//! terpisah pada tahap berikutnya; saat ini kiriman masuk antrean `QUEUED`.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const WEBHOOKS: Listing = Listing {
    table: "m_open_api.oapi_webhooks",
    search: Some("name"),
    has_status: true,
    parent: None,
};
const DELIVERIES: Listing = Listing {
    table: "m_open_api.oapi_deliveries",
    search: Some("event"),
    has_status: true,
    parent: Some("webhook_id"),
};

/// Peristiwa yang bisa dilanggan.
pub const EVENTS: &[&str] = &[
    "student.created",
    "student.updated",
    "invoice.created",
    "invoice.paid",
    "attendance.recorded",
    "permit.approved",
];

#[derive(Debug, Deserialize)]
pub struct WebhookRequest {
    pub name: String,
    pub target_url: String,
    pub events: Vec<String>,
}

/// URL tujuan wajib https dan bukan alamat lokal/jaringan internal.
pub fn target_url_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default();
    let host = host
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') {
        return false;
    }
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return false;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified())
            }
            std::net::IpAddr::V6(v6) => !(v6.is_loopback() || v6.is_unspecified()),
        };
    }
    true
}

fn new_secret() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("whsec_{}", hex::encode(bytes))
}

fn secret_hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

/// Baris webhook tanpa hash rahasia.
fn public_row(mut row: Value) -> Value {
    if let Some(object) = row.as_object_mut() {
        object.remove("secret_hash");
    }
    row
}

pub async fn list_webhooks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let mut page = common::page(&state, &auth, &WEBHOOKS, &query).await?;
    page.data = page.data.into_iter().map(public_row).collect();
    Ok(Json(page))
}

pub async fn create_webhook(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<WebhookRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let name = common::required(
        &req.name,
        "WEBHOOK_NAME_REQUIRED",
        "Nama webhook wajib diisi.",
    )?;
    let url = req.target_url.trim();
    if url.len() > 500 || !target_url_allowed(url) {
        return Err(AppError::bad_request(
            "INVALID_TARGET_URL",
            "URL tujuan harus https dan bukan alamat lokal.",
        ));
    }
    let events: Vec<String> = req
        .events
        .iter()
        .map(|event| event.trim().to_string())
        .collect();
    if events.is_empty() || events.iter().any(|event| !EVENTS.contains(&event.as_str())) {
        return Err(AppError::bad_request(
            "INVALID_EVENTS",
            format!("Pilih peristiwa dari: {}.", EVENTS.join(", ")),
        ));
    }
    let secret = new_secret();
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        r#"
        INSERT INTO m_open_api.oapi_webhooks (id, scope_type, scope_id, name, target_url, events, secret_hash)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(url)
    .bind(&events)
    .bind(secret_hash(&secret))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, WEBHOOKS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({
        "webhook": public_row(row),
        // Hanya ditampilkan sekali; simpan di aplikasi penerima untuk memeriksa tanda tangan.
        "signing_secret": secret,
    }))))
}

pub async fn set_webhook_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let row = common::set_status(
        &mut tx,
        WEBHOOKS.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["ACTIVE", "PAUSED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(public_row(row))))
}

/// Antrekan kiriman uji ke webhook aktif.
pub async fn test_webhook(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let webhook = common::one(&mut tx, WEBHOOKS.table, id, scope_type, scope_id).await?;
    if webhook.get("status").and_then(Value::as_str) != Some("ACTIVE") {
        return Err(AppError::conflict(
            "WEBHOOK_PAUSED",
            None,
            "Aktifkan webhook sebelum mengirim uji.",
        ));
    }
    let delivery_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_open_api.oapi_deliveries (id, scope_type, scope_id, webhook_id, event, payload)
        VALUES ($1, $2, $3, $4, 'webhook.test', $5)
        "#,
    )
    .bind(delivery_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(json!({ "event": "webhook.test", "webhook_id": id }))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, DELIVERIES.table, delivery_id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_webhook_deliveries(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    Ok(Json(
        common::page(&state, &auth, &DELIVERIES, &query).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_https_targets() {
        assert!(target_url_allowed("https://hooks.example.com/edutren"));
        assert!(!target_url_allowed("http://hooks.example.com"));
        assert!(!target_url_allowed("https://localhost/x"));
        assert!(!target_url_allowed("https://127.0.0.1/x"));
        assert!(!target_url_allowed("https://10.0.0.5/x"));
        assert!(!target_url_allowed("https://192.168.1.2:8443/x"));
        assert!(!target_url_allowed("https://user@169.254.169.254/latest"));
        assert!(!target_url_allowed("https://intranet/x"));
    }

    #[test]
    fn secrets_are_hashed() {
        let secret = new_secret();
        assert!(secret.starts_with("whsec_"));
        assert_eq!(secret_hash(&secret).len(), 64);
        assert_ne!(secret_hash(&secret), secret);
    }

    #[test]
    fn public_row_drops_secret_hash() {
        let row = public_row(json!({ "id": "x", "secret_hash": "abc" }));
        assert!(row.get("secret_hash").is_none());
    }
}

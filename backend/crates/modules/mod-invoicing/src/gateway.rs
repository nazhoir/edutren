//! Neutral payment provider port + sandbox HMAC adapter.
//!
//! The module calls [`PaymentGateway`] to create VA/QRIS charges and
//! verify callbacks. Charges are stored in `mod_invoice_payment_charges`;
//! public callbacks have their signature verified and are then recorded through
//! `record_payment_in_tx` with idempotency per provider transaction.

use axum::{Json, Router, body::Bytes, extract::State, http::HeaderMap, routing::post};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
    tenant::{self, TenantContext},
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use ring::hmac;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GatewayCharge {
    pub provider: String,
    pub provider_ref: String,
    pub instructions: String,
}

/// Payment provider port (K-10). A real implementation (Midtrans/Xendit/DOKU)
/// replaces the sandbox adapter without changing the invoicing module.
pub trait PaymentGateway: Send + Sync {
    fn provider(&self) -> &str;
    fn create_charge(
        &self,
        invoice_id: Uuid,
        channel: &str,
        amount_minor: i64,
    ) -> Result<GatewayCharge, AppError>;
    fn verify_callback(&self, signature: &str, body: &[u8]) -> bool;
}

/// Sandbox adapter: local reference numbers, callbacks signed with
/// HMAC-SHA256 over the raw body using `EDUTREN_PAYMENT_GATEWAY_SECRET`.
pub struct HmacSandboxGateway {
    provider: String,
    secret: Vec<u8>,
}

impl HmacSandboxGateway {
    #[cfg(test)]
    fn sign(&self, body: &[u8]) -> String {
        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.secret);
        let tag = hmac::sign(&key, body);
        hex::encode(tag.as_ref())
    }
}

impl PaymentGateway for HmacSandboxGateway {
    fn provider(&self) -> &str {
        &self.provider
    }

    fn create_charge(
        &self,
        invoice_id: Uuid,
        channel: &str,
        amount_minor: i64,
    ) -> Result<GatewayCharge, AppError> {
        let provider_ref = format!("{}-{}", self.provider, Uuid::now_v7().simple());
        let instructions = format!(
            "{} {} untuk tagihan {} sebesar {} (sandbox)",
            self.provider, channel, invoice_id, amount_minor
        );
        Ok(GatewayCharge {
            provider: self.provider.clone(),
            provider_ref,
            instructions,
        })
    }

    fn verify_callback(&self, signature: &str, body: &[u8]) -> bool {
        if self.secret.is_empty() {
            return false;
        }
        let Ok(sig) = hex::decode(signature.trim()) else {
            return false;
        };
        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.secret);
        hmac::verify(&key, body, &sig).is_ok()
    }
}

pub fn gateway_from_env() -> Box<dyn PaymentGateway> {
    let provider = std::env::var("EDUTREN_PAYMENT_GATEWAY_PROVIDER")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "sandbox".to_string());
    let secret = std::env::var("EDUTREN_PAYMENT_GATEWAY_SECRET").unwrap_or_default();
    Box::new(HmacSandboxGateway {
        provider,
        secret: secret.into_bytes(),
    })
}

#[derive(Debug, Deserialize)]
pub struct ChargeRequest {
    pub channel: String,
    #[serde(default)]
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ChargeRow {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub provider: String,
    pub provider_ref: String,
    pub channel: String,
    pub amount_minor: i64,
    pub status: String,
    pub instructions: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub paid_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Public webhook and receipt verification routes (mounted at `/api/v1/public`).
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/payments/webhook", post(payment_webhook))
        .route(
            "/payments/receipts/{id}",
            axum::routing::get(super::receipts::public_receipt),
        )
}

/// Creates a VA/QRIS invoice; requires the `payments.gateway` capability.
pub async fn create_gateway_charge(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    Json(req): Json<ChargeRequest>,
) -> Result<Json<ApiResponse<ChargeRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let enabled = state.modules.enabled_ids(scope_type, scope_id).await?;
    if !edutren_core::module_catalog::has_capability(&enabled, "payments.gateway") {
        return Err(AppError::conflict(
            "GATEWAY_UNAVAILABLE",
            None,
            "Penyedia pembayaran belum aktif untuk ruang kerja ini.",
        ));
    }
    let channel = req.channel.trim().to_uppercase();
    if !matches!(channel.as_str(), "VA" | "QRIS") {
        return Err(AppError::bad_request(
            "INVALID_CHANNEL",
            "Kanal tagihan penyedia harus VA atau QRIS.",
        ));
    }
    let invoice = super::get_invoice(&state, &auth, id).await?;
    if matches!(invoice.status.as_str(), "VOID" | "CREDITED") {
        return Err(AppError::conflict(
            "INVOICE_NOT_PAYABLE",
            None,
            "Tagihan yang dibatalkan atau dikreditkan tidak dapat ditagihkan.",
        ));
    }
    let remaining = invoice.total_minor - invoice.paid_minor;
    if remaining <= 0 {
        return Err(AppError::conflict(
            "ALREADY_PAID",
            None,
            "Tagihan sudah lunas.",
        ));
    }
    let amount_minor = req.amount_minor.unwrap_or(remaining);
    if amount_minor <= 0 || amount_minor > remaining {
        return Err(AppError::bad_request(
            "INVALID_CHARGE_AMOUNT",
            "Nominal tagihan penyedia harus positif dan tidak melebihi sisa tagihan.",
        ));
    }
    let gateway = gateway_from_env();
    let charge = gateway.create_charge(id, &channel, amount_minor)?;
    let charge_id = Uuid::now_v7();
    let idempotency_key = Uuid::now_v7().to_string();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_invoicing.mod_invoice_payment_charges
            (id, scope_type, scope_id, invoice_id, provider, provider_ref, channel,
             amount_minor, idempotency_key, created_by_user_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(charge_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(&charge.provider)
    .bind(&charge.provider_ref)
    .bind(&channel)
    .bind(amount_minor)
    .bind(&idempotency_key)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row = sqlx::query_as::<_, ChargeRow>(
        r#"
        SELECT id, invoice_id, provider, provider_ref, channel, amount_minor, status,
               NULL::text AS instructions, created_at, paid_at
        FROM m_invoicing.mod_invoice_payment_charges
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(charge_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(ChargeRow {
        instructions: Some(charge.instructions),
        ..row
    })))
}

#[derive(Debug, Deserialize)]
pub struct WebhookPayload {
    pub provider_ref: String,
    pub status: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub amount_minor: Option<i64>,
}

/// Provider public callback: the signature is verified over the raw body,
/// the payment is recorded idempotently per provider transaction.
pub async fn payment_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let gateway = gateway_from_env();
    let signature = headers
        .get("x-payment-signature")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !gateway.verify_callback(signature, &body) {
        return Err(AppError::unauthorized(
            "INVALID_SIGNATURE",
            "Tanda tangan callback tidak valid.",
        ));
    }
    let payload: WebhookPayload = serde_json::from_slice(&body)
        .map_err(|_| AppError::bad_request("INVALID_PAYLOAD", "Payload callback tidak valid."))?;
    let provider = payload
        .provider
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| gateway.provider().to_string());
    let status = payload.status.trim().to_uppercase();
    if !matches!(status.as_str(), "PAID" | "EXPIRED" | "FAILED") {
        return Err(AppError::bad_request(
            "INVALID_STATUS",
            "Status callback tidak dikenal.",
        ));
    }

    tenant::scope(
        TenantContext {
            bypass: true,
            ..TenantContext::default()
        },
        async {
            let charge =
                sqlx::query_as::<_, (String, Uuid, Uuid, String, String, i64, String, Uuid)>(
                    r#"
                SELECT scope_type, scope_id, invoice_id, provider, channel, amount_minor,
                       status, created_by_user_id
                FROM m_invoicing.mod_invoice_payment_charges
                WHERE provider = $1 AND provider_ref = $2
                "#,
                )
                .bind(&provider)
                .bind(&payload.provider_ref)
                .fetch_optional(&state.pool)
                .await?
                .ok_or_else(|| {
                    AppError::not_found("CHARGE_NOT_FOUND", "Tagihan penyedia tidak ditemukan.")
                })?;
            let (
                scope_type,
                scope_id,
                invoice_id,
                provider,
                channel,
                amount_minor,
                status_now,
                created_by_user_id,
            ) = charge;
            if payload
                .amount_minor
                .is_some_and(|amount| amount != amount_minor)
            {
                return Err(AppError::bad_request(
                    "AMOUNT_MISMATCH",
                    "Nominal callback tidak cocok dengan tagihan.",
                ));
            }
            if status == "PAID" && status_now != "PENDING" {
                return Ok(Json(ApiResponse::new(serde_json::json!({
                    "status": status_now,
                    "duplicate": true,
                }))));
            }

            let foundation_id = if scope_type == "FOUNDATION" {
                Some(scope_id)
            } else {
                sqlx::query_scalar::<_, Option<Uuid>>(
                    "SELECT foundation_id FROM core_institutions WHERE id = $1",
                )
                .bind(scope_id)
                .fetch_optional(&state.pool)
                .await?
                .flatten()
            };
            let institution_id = (scope_type == "INSTITUTION").then_some(scope_id);
            let auth = AuthContext::system(created_by_user_id, foundation_id, institution_id);
            let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
            // The charge lookup uses a bypass; the write transaction is still subject to tenant RLS.
            sqlx::query("SELECT set_config('app.bypass_rls', 'off', true)")
                .execute(&mut *tx)
                .await?;
            let locked: Option<String> = sqlx::query_scalar(
                "SELECT status FROM m_invoicing.mod_invoice_payment_charges
                 WHERE provider = $1 AND provider_ref = $2 FOR UPDATE",
            )
            .bind(&provider)
            .bind(&payload.provider_ref)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(locked_status) = locked else {
                return Err(AppError::not_found(
                    "CHARGE_NOT_FOUND",
                    "Tagihan penyedia tidak ditemukan.",
                ));
            };
            if locked_status != "PENDING" {
                tx.commit().await?;
                return Ok(Json(ApiResponse::new(serde_json::json!({
                    "status": locked_status,
                    "duplicate": true,
                }))));
            }
            if status == "PAID" {
                let idempotency_key = format!("GW:{provider}:{}", payload.provider_ref);
                let idempotency_key: String = idempotency_key.chars().take(120).collect();
                super::record_payment_in_tx(
                    &mut tx,
                    &auth,
                    invoice_id,
                    &channel,
                    amount_minor,
                    &idempotency_key,
                    Some(&payload.provider_ref),
                )
                .await?;
                sqlx::query(
                    "UPDATE m_invoicing.mod_invoice_payment_charges
                     SET status = 'PAID', paid_at = NOW()
                     WHERE provider = $1 AND provider_ref = $2 AND status = 'PENDING'",
                )
                .bind(&provider)
                .bind(&payload.provider_ref)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    "UPDATE m_invoicing.mod_invoice_payment_charges SET status = $3
                     WHERE provider = $1 AND provider_ref = $2 AND status = 'PENDING'",
                )
                .bind(&provider)
                .bind(&payload.provider_ref)
                .bind(&status)
                .execute(&mut *tx)
                .await?;
            }
            AuditRecorder::record(
                &mut tx,
                AuditEntry {
                    actor_user_id: None,
                    foundation_id,
                    institution_id,
                    entity_table: "mod_invoices",
                    entity_id: invoice_id,
                    action: "PAYMENT_WEBHOOK_RECORDED",
                    before_state: Some(serde_json::json!({ "charge_status": locked_status })),
                    after_state: Some(serde_json::json!({
                        "provider": provider,
                        "provider_ref": payload.provider_ref,
                        "status": status,
                        "amount_minor": amount_minor,
                    })),
                    ip_address: None,
                },
            )
            .await?;
            tx.commit().await?;
            Ok(Json(ApiResponse::new(serde_json::json!({
                "status": status,
                "duplicate": false,
            }))))
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> HmacSandboxGateway {
        HmacSandboxGateway {
            provider: "sandbox".into(),
            secret: b"rahasia-uji".to_vec(),
        }
    }

    #[test]
    fn callback_signature_is_verified_over_raw_body() {
        let gateway = sandbox();
        let body = br#"{"provider_ref":"sandbox-1","status":"PAID"}"#;
        let signature = gateway.sign(body);
        assert!(gateway.verify_callback(&signature, body));
        assert!(!gateway.verify_callback("deadbeef", body));
        assert!(!gateway.verify_callback(&signature, br#"{"provider_ref":"x"}"#));
    }

    #[test]
    fn empty_secret_rejects_every_callback() {
        let gateway = HmacSandboxGateway {
            provider: "sandbox".into(),
            secret: Vec::new(),
        };
        assert!(!gateway.verify_callback("", b"{}"));
    }
}

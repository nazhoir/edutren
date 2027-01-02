//! Connecting a provider, and choosing which ways to pay go through it.
//!
//! A workspace may connect all three at once and spread the ways to pay over them. An institution
//! that connects none uses what its Foundation set up, like the accounts for transfers.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    config::AppConfig,
    db::{begin_system_tx, begin_tenant_tx},
    input::field_error,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    registry::ScopeType,
    secret_box,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::{
    channels::{self, METHODS, Method},
    provider::{Account, GatewayError, Keys, Provider},
};

/// Names the key that seals the credentials of this module.
const SERVICE: &str = "mod-invoicing";
pub const NOTIFICATIONS: &str = "/api/v1/public/payments/notifications";

#[derive(Debug, FromRow)]
pub(super) struct Gateway {
    pub id: Uuid,
    pub scope_id: Uuid,
    provider: String,
    mode: String,
    credentials_ciphertext: String,
    key_hint: String,
    pub hook_token: String,
    status: String,
    last_error: Option<String>,
    checked_at: DateTime<Utc>,
    notified_at: Option<DateTime<Utc>>,
}

const COLUMNS: &str = "id, scope_id, provider, mode, credentials_ciphertext, key_hint, \
                       hook_token, status, last_error, checked_at, notified_at";

impl Gateway {
    pub fn provider(&self) -> Result<Provider, AppError> {
        Provider::parse(&self.provider)
            .ok_or_else(|| AppError::Internal(format!("penyedia tak dikenal: {}", self.provider)))
    }

    pub fn account(&self, config: &AppConfig) -> Result<Account, AppError> {
        let opened =
            secret_box::open(config, SERVICE, self.scope_id, &self.credentials_ciphertext)?;
        let keys: Keys = serde_json::from_str(&opened)
            .map_err(|_| AppError::Internal("kunci payment gateway rusak".into()))?;
        Ok(Account::new(
            config,
            self.provider()?,
            self.mode == "LIVE",
            keys,
        ))
    }
}

/// The address of this server as the provider sees it, when it can be reached from outside.
fn public_address(config: &AppConfig) -> Option<&str> {
    config
        .public_app_url
        .as_deref()
        .map(|url| url.trim_end_matches('/'))
        .filter(|url| {
            url.starts_with("https://") && !url.contains("://localhost") && !url.contains("://127.")
        })
}

pub(super) fn notify_url(config: &AppConfig, token: &str) -> Option<String> {
    public_address(config).map(|base| format!("{base}{NOTIFICATIONS}/{token}"))
}

pub(super) fn page_url(config: &AppConfig, page: &str) -> Option<String> {
    public_address(config).map(|base| format!("{base}{page}"))
}

/// The path DOKU signs: that of the address it was given.
pub(super) fn notify_path(config: &AppConfig, token: &str) -> String {
    let prefix = public_address(config)
        .and_then(|base| base.strip_prefix("https://"))
        .and_then(|rest| rest.split_once('/'))
        .map(|(_, path)| format!("/{path}"))
        .unwrap_or_default();
    format!("{prefix}{NOTIFICATIONS}/{token}")
}

/// Any connection by its own id or token. The caller has already established why it may use it.
pub(super) async fn load(
    state: &AppState,
    key: GatewayKey<'_>,
) -> Result<Option<Gateway>, AppError> {
    let (id, token) = match key {
        GatewayKey::Id(id) => (Some(id), None),
        GatewayKey::Token(token) => (None, Some(token)),
    };
    let mut tx = begin_system_tx(&state.pool).await?;
    // scope-lint: allow — an institution may use the connection of its Foundation.
    let found = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_payment_gateways WHERE id = $1 OR hook_token = $2"
    ))
    .bind(id)
    .bind(token)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(found)
}

pub(super) enum GatewayKey<'a> {
    Id(Uuid),
    Token(&'a str),
}

/// Remembers how the last call went, so the settings page can say what is wrong.
pub(super) async fn note_health(
    state: &AppState,
    gateway: &Gateway,
    provider: Provider,
    denied: bool,
) -> Result<(), AppError> {
    if !denied && gateway.status == "ACTIVE" {
        return Ok(());
    }
    let error = denied.then(|| GatewayError::Denied.into_app(provider).to_string());
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "UPDATE m_invoicing.mod_payment_gateways
         SET status = $3, last_error = $4, checked_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND scope_id = $2",
    )
    .bind(gateway.id)
    .bind(gateway.scope_id)
    .bind(if denied { "ERROR" } else { "ACTIVE" })
    .bind(error)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Shows the school that the provider really reaches this server.
pub(super) async fn note_notified(state: &AppState, gateway: &Gateway) -> Result<(), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "UPDATE m_invoicing.mod_payment_gateways SET notified_at = NOW()
         WHERE id = $1 AND scope_id = $2",
    )
    .bind(gateway.id)
    .bind(gateway.scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) struct Offer {
    pub method: &'static Method,
    pub gateway_id: Uuid,
    pub provider: Provider,
    pub live: bool,
}

/// What can be paid with here: the workspace's own choice, or its Foundation's when it has
/// connected no provider itself. The connection must be allowed to see both.
async fn offers(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
) -> Result<Vec<Offer>, AppError> {
    let rows: Vec<(String, Uuid, String, String)> = sqlx::query_as(
        "WITH own AS (
             SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_payment_gateways
                            WHERE scope_type = $1 AND scope_id = $2) AS yes)
         SELECT c.method, g.id, g.provider, g.mode
         FROM own, m_invoicing.mod_payment_channels c
         JOIN m_invoicing.mod_payment_gateways g ON g.id = c.gateway_id
         WHERE g.status = 'ACTIVE'
           AND ((own.yes AND c.scope_type = $1 AND c.scope_id = $2)
                OR (NOT own.yes AND c.scope_type = 'FOUNDATION' AND c.scope_id = $3))",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(conn)
    .await?;
    Ok(METHODS
        .iter()
        .filter_map(|method| {
            let (_, gateway_id, provider, mode) = rows.iter().find(|row| row.0 == method.code)?;
            let provider = Provider::parse(provider)?;
            method.at(provider)?;
            Some(Offer {
                method,
                gateway_id: *gateway_id,
                provider,
                live: mode == "LIVE",
            })
        })
        .collect())
}

pub(super) async fn offers_here(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Vec<Offer>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let offers = offers(&mut tx, scope_type, scope_id, auth.foundation_id).await?;
    tx.commit().await?;
    Ok(offers)
}

/// Whether families can pay online here at all.
pub async fn offered_to_families(state: &AppState, auth: &AuthContext) -> Result<bool, AppError> {
    Ok(offers_here(state, auth)
        .await?
        .iter()
        .any(|offer| offer.live))
}

/// One way to pay online, as a payer picks it.
#[derive(Debug, Serialize)]
pub struct OnlineChannel {
    pub method: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub provider: &'static str,
    /// Goes to the provider's sandbox; families never see these.
    pub test: bool,
}

impl From<&Offer> for OnlineChannel {
    fn from(offer: &Offer) -> Self {
        Self {
            method: offer.method.code,
            label: offer.method.label,
            group: offer.method.channel,
            provider: offer.provider.label(),
            test: !offer.live,
        }
    }
}

/// `GET /invoicing/online-channels`: what staff can make a payment link for.
pub async fn list_offered(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OnlineChannel>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let offers = offers_here(&state, &auth).await?;
    Ok(Json(ApiResponse::new(
        offers.iter().map(OnlineChannel::from).collect(),
    )))
}

#[derive(Debug, Serialize)]
pub struct Connection {
    pub mode: String,
    pub key_hint: String,
    pub status: String,
    pub last_error: Option<String>,
    pub checked_at: DateTime<Utc>,
    /// When the provider last reported a payment here; empty until it first did.
    pub notified_at: Option<DateTime<Utc>>,
    /// Empty when this server has no public address the provider could reach.
    pub notify_url: Option<String>,
    pub open_payments: i64,
}

#[derive(Debug, Serialize)]
pub struct ProviderStatus {
    pub provider: Provider,
    pub label: &'static str,
    pub connection: Option<Connection>,
}

#[derive(Debug, Serialize)]
pub struct ChannelSetting {
    pub method: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// Who can offer it, connected or not.
    pub providers: Vec<Provider>,
    /// Who it goes through now; empty while it is off.
    pub provider: Option<Provider>,
}

#[derive(Debug, Serialize)]
pub struct GatewaySettings {
    pub providers: Vec<ProviderStatus>,
    pub channels: Vec<ChannelSetting>,
    /// Ways to pay of the Foundation that stand in while nothing is connected here.
    pub from_foundation: Vec<OnlineChannel>,
}

/// `GET /invoicing/gateways`: everything the settings page shows. It never holds a key.
pub async fn settings(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<GatewaySettings>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(ApiResponse::new(read_settings(&state, &auth).await?)))
}

async fn read_settings(state: &AppState, auth: &AuthContext) -> Result<GatewaySettings, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let gateways: Vec<Gateway> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_payment_gateways
         WHERE scope_type = $1 AND scope_id = $2"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let chosen: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT method, gateway_id FROM m_invoicing.mod_payment_channels
         WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let from_foundation = if gateways.is_empty() && scope_type == ScopeType::Institution {
        offers(&mut tx, scope_type, scope_id, auth.foundation_id).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;

    let mut providers = Vec::new();
    for provider in Provider::ALL {
        let found = gateways
            .iter()
            .find(|gateway| gateway.provider == provider.code());
        let connection = match found {
            Some(gateway) => Some(Connection {
                mode: gateway.mode.clone(),
                key_hint: gateway.key_hint.clone(),
                status: gateway.status.clone(),
                last_error: gateway.last_error.clone(),
                checked_at: gateway.checked_at,
                notified_at: gateway.notified_at,
                notify_url: notify_url(&state.config, &gateway.hook_token),
                open_payments: open_payments(state, gateway.id).await?,
            }),
            None => None,
        };
        providers.push(ProviderStatus {
            provider,
            label: provider.label(),
            connection,
        });
    }
    let channels = METHODS
        .iter()
        .map(|method| ChannelSetting {
            method: method.code,
            label: method.label,
            group: method.channel,
            providers: Provider::ALL
                .into_iter()
                .filter(|provider| method.at(*provider).is_some())
                .collect(),
            provider: chosen
                .iter()
                .find(|(code, _)| code == method.code)
                .and_then(|(_, id)| gateways.iter().find(|gateway| gateway.id == *id))
                .and_then(|gateway| Provider::parse(&gateway.provider)),
        })
        .collect();
    Ok(GatewaySettings {
        providers,
        channels,
        from_foundation: from_foundation.iter().map(OnlineChannel::from).collect(),
    })
}

/// Payments still running on a connection, also those of institutions that borrow it.
async fn open_payments(state: &AppState, gateway_id: Uuid) -> Result<i64, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let open = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_invoicing.mod_invoice_payment_charges
         WHERE gateway_id = $1 AND status = 'PENDING'",
    )
    .bind(gateway_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(open)
}

#[derive(Deserialize)]
pub struct ConnectRequest {
    /// `TEST` or `LIVE`.
    pub mode: String,
    /// DOKU only.
    pub client_id: Option<String>,
    pub secret: String,
    /// Xendit only.
    pub callback_token: Option<String>,
    /// Go on although payments still run on the old key.
    pub force: Option<bool>,
}

fn key(value: &str, field: &'static str, name: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(field_error(field, "KEY_REQUIRED", format!("Isi {name}.")));
    }
    if value.len() > 300 || !value.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(field_error(
            field,
            "KEY_INVALID",
            format!("{name} tidak boleh berisi spasi atau baris baru. Salin ulang dari dashboard."),
        ));
    }
    Ok(value.to_string())
}

/// Checks what can be seen without asking the provider: a swapped field or the wrong environment.
fn read_keys(provider: Provider, req: &ConnectRequest) -> Result<(bool, Keys), AppError> {
    let live = match req.mode.trim().to_uppercase().as_str() {
        "LIVE" => true,
        "TEST" => false,
        _ => {
            return Err(field_error(
                "mode",
                "INVALID_MODE",
                "Pilih uji coba atau sungguhan.",
            ));
        }
    };
    let optional = |value: &Option<String>| value.clone().unwrap_or_default();
    let mut keys = Keys::default();
    let wrong =
        |field: &'static str, message: &str| Err(field_error(field, "KEY_INVALID", message));
    match provider {
        Provider::Midtrans => {
            keys.secret = key(&req.secret, "secret", "Server Key")?;
            if keys.secret.contains("-client-") {
                return wrong(
                    "secret",
                    "Ini Client Key. Yang dibutuhkan Server Key, di halaman yang sama.",
                );
            }
            if live && keys.secret.starts_with("SB-") {
                return wrong(
                    "secret",
                    "Ini kunci sandbox. Pilih uji coba, atau salin Server Key dari mode Production.",
                );
            }
        }
        Provider::Xendit => {
            keys.secret = key(&req.secret, "secret", "Secret Key")?;
            if keys.secret.starts_with("xnd_public_") {
                return wrong("secret", "Ini Public Key. Yang dibutuhkan Secret Key.");
            }
            if live && keys.secret.starts_with("xnd_development_") {
                return wrong(
                    "secret",
                    "Ini kunci uji. Pilih uji coba, atau salin Secret Key dari mode Live.",
                );
            }
            if !live && keys.secret.starts_with("xnd_production_") {
                return wrong(
                    "secret",
                    "Ini kunci sungguhan. Pilih sungguhan, atau salin Secret Key dari mode Test.",
                );
            }
            keys.callback_token = key(
                &optional(&req.callback_token),
                "callback_token",
                "Webhook Verification Token",
            )?;
        }
        Provider::Doku => {
            keys.client_id = key(&optional(&req.client_id), "client_id", "Client ID")?;
            keys.secret = key(&req.secret, "secret", "Secret Key")?;
            if keys.secret.starts_with("BRN-") {
                return wrong("secret", "Ini Client ID. Secret Key ada tepat di bawahnya.");
            }
        }
    }
    Ok((live, keys))
}

fn hint(secret: &str) -> String {
    let tail: Vec<char> = secret.chars().rev().take(4).collect();
    if secret.len() < 12 {
        return "••••".into();
    }
    format!("••••{}", tail.into_iter().rev().collect::<String>())
}

fn new_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 24];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AppError::Internal("pembangkit acak gagal".into()))?;
    Ok(hex::encode(bytes))
}

fn known(provider: &str) -> Result<Provider, AppError> {
    Provider::parse(provider).ok_or_else(|| {
        AppError::not_found(
            "GATEWAY_UNKNOWN",
            "Penyedia ini tidak dikenal. Pilih Midtrans, Xendit, atau DOKU.",
        )
    })
}

async fn own(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    provider: Provider,
) -> Result<Option<Gateway>, AppError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_payment_gateways
         WHERE scope_type = $1 AND scope_id = $2 AND provider = $3 FOR UPDATE"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(provider.code())
    .fetch_optional(conn)
    .await?)
}

fn not_connected(provider: Provider) -> AppError {
    AppError::not_found(
        "GATEWAY_NOT_CONNECTED",
        format!("{} belum terhubung di sini.", provider.label()),
    )
}

/// Payments on the old key can no longer be followed once it is gone.
async fn ensure_idle(
    state: &AppState,
    gateway: &Gateway,
    provider: Provider,
    force: bool,
) -> Result<(), AppError> {
    let open = open_payments(state, gateway.id).await?;
    if open == 0 || force {
        return Ok(());
    }
    Err(AppError::conflict(
        "GATEWAY_PAYMENTS_OPEN",
        None,
        format!(
            "{open} pembayaran lewat {} masih berjalan. Bila dilanjutkan, pembayaran itu mungkin tidak tercatat otomatis dan harus dicocokkan manual. Aman dilakukan setelah semuanya selesai atau kedaluwarsa, paling lama sehari.",
            provider.label()
        ),
    ))
}

/// `PUT /invoicing/gateways/{provider}`: connects it or replaces its key. The key is tried first,
/// so a connection that is stored has worked.
pub async fn connect(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(provider): Path<String>,
    Json(req): Json<ConnectRequest>,
) -> Result<Json<ApiResponse<GatewaySettings>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let provider = known(&provider)?;
    let (live, keys) = read_keys(provider, &req)?;
    let key_hint = hint(&keys.secret);
    let sealed = secret_box::seal(
        &state.config,
        SERVICE,
        scope_id,
        &serde_json::to_string(&keys)
            .map_err(|error| AppError::Internal(format!("kunci payment gateway: {error}")))?,
    )?;
    Account::new(&state.config, provider, live, keys)
        .check()
        .await
        .map_err(|error| error.into_app(provider))?;

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = own(&mut tx, scope_type, scope_id, provider).await?;
    if let Some(before) = &before {
        ensure_idle(&state, before, provider, req.force == Some(true)).await?;
    }
    let mode = if live { "LIVE" } else { "TEST" };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO m_invoicing.mod_payment_gateways
             (id, scope_type, scope_id, provider, mode, credentials_ciphertext, key_hint, hook_token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (scope_type, scope_id, provider) DO UPDATE
         SET mode = EXCLUDED.mode, credentials_ciphertext = EXCLUDED.credentials_ciphertext,
             key_hint = EXCLUDED.key_hint, status = 'ACTIVE', last_error = NULL,
             checked_at = NOW(), updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(provider.code())
    .bind(mode)
    .bind(&sealed)
    .bind(&key_hint)
    .bind(new_token()?)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "mod_payment_gateways",
        id,
        if before.is_some() {
            "PAYMENT_GATEWAY_KEY_REPLACED"
        } else {
            "PAYMENT_GATEWAY_CONNECTED"
        },
        before.map(|old| json!({ "mode": old.mode, "key_hint": old.key_hint })),
        json!({ "provider": provider.code(), "mode": mode, "key_hint": key_hint }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(read_settings(&state, &auth).await?)))
}

/// `POST /invoicing/gateways/{provider}/check`: whether the stored key still works.
pub async fn check(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(provider): Path<String>,
) -> Result<Json<ApiResponse<GatewaySettings>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let provider = known(&provider)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let gateway = own(&mut tx, scope_type, scope_id, provider).await?;
    tx.commit().await?;
    let gateway = gateway.ok_or_else(|| not_connected(provider))?;
    let outcome = gateway.account(&state.config)?.check().await;
    let denied = matches!(outcome, Err(GatewayError::Denied));
    if outcome.is_ok() || denied {
        let error = denied.then(|| GatewayError::Denied.into_app(provider).to_string());
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        sqlx::query(
            "UPDATE m_invoicing.mod_payment_gateways
             SET status = $4, last_error = $5, checked_at = NOW(), updated_at = NOW()
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(gateway.id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(if denied { "ERROR" } else { "ACTIVE" })
        .bind(error)
        .execute(&mut *tx)
        .await?;
        audit(
            &mut tx,
            &auth,
            "mod_payment_gateways",
            gateway.id,
            "PAYMENT_GATEWAY_CHECKED",
            None,
            json!({ "provider": provider.code(), "ok": !denied }),
        )
        .await?;
        tx.commit().await?;
    }
    outcome.map_err(|error| error.into_app(provider))?;
    Ok(Json(ApiResponse::new(read_settings(&state, &auth).await?)))
}

#[derive(Debug, Deserialize)]
pub struct DisconnectRequest {
    pub force: Option<bool>,
}

/// `POST /invoicing/gateways/{provider}/disconnect`: forgets the key and switches off the ways to
/// pay that went through it.
pub async fn disconnect(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(provider): Path<String>,
    Json(req): Json<DisconnectRequest>,
) -> Result<Json<ApiResponse<GatewaySettings>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let provider = known(&provider)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let gateway = own(&mut tx, scope_type, scope_id, provider)
        .await?
        .ok_or_else(|| not_connected(provider))?;
    ensure_idle(&state, &gateway, provider, req.force == Some(true)).await?;
    sqlx::query(
        "DELETE FROM m_invoicing.mod_payment_gateways
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(gateway.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        "mod_payment_gateways",
        gateway.id,
        "PAYMENT_GATEWAY_DISCONNECTED",
        Some(json!({ "provider": provider.code(), "mode": gateway.mode })),
        Value::Null,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(read_settings(&state, &auth).await?)))
}

#[derive(Debug, Deserialize)]
pub struct ChannelChoice {
    pub method: String,
    pub provider: String,
}

#[derive(Debug, Deserialize)]
pub struct ChannelsRequest {
    /// Every way to pay that is on; anything left out is switched off.
    pub channels: Vec<ChannelChoice>,
}

/// `PUT /invoicing/online-channels`: which ways to pay are on, and who handles each.
pub async fn save_channels(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ChannelsRequest>,
) -> Result<Json<ApiResponse<GatewaySettings>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let gateways: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, provider FROM m_invoicing.mod_payment_gateways
         WHERE scope_type = $1 AND scope_id = $2 FOR UPDATE",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut chosen: Vec<(&'static Method, Uuid, Provider)> = Vec::new();
    for choice in &req.channels {
        let refuse = |message: String| Err(field_error("channels", "INVALID_CHANNEL", message));
        let Some(method) = channels::find(choice.method.trim()) else {
            return refuse(format!("Kanal {} tidak dikenal.", choice.method));
        };
        let provider = known(&choice.provider)?;
        if method.at(provider).is_none() {
            return refuse(format!(
                "{} tidak menyediakan {}.",
                provider.label(),
                method.spoken()
            ));
        }
        let Some((id, _)) = gateways.iter().find(|(_, code)| code == provider.code()) else {
            return refuse(format!("Hubungkan {} dulu.", provider.label()));
        };
        if chosen.iter().any(|(known, ..)| known.code == method.code) {
            return refuse(format!("{} dipilih dua kali.", method.label));
        }
        chosen.push((method, *id, provider));
    }
    let before: Vec<String> = sqlx::query_scalar(
        "DELETE FROM m_invoicing.mod_payment_channels
         WHERE scope_type = $1 AND scope_id = $2 RETURNING method",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    for (method, gateway_id, _) in &chosen {
        sqlx::query(
            "INSERT INTO m_invoicing.mod_payment_channels
                 (id, scope_type, scope_id, method, gateway_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(method.code)
        .bind(gateway_id)
        .execute(&mut *tx)
        .await?;
    }
    let after: serde_json::Map<String, Value> = chosen
        .iter()
        .map(|(method, _, provider)| (method.code.to_string(), json!(provider.code())))
        .collect();
    audit(
        &mut tx,
        &auth,
        "mod_payment_channels",
        scope_id,
        "PAYMENT_CHANNELS_CHANGED",
        Some(json!(before)),
        Value::Object(after),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(read_settings(&state, &auth).await?)))
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    entity_table: &'static str,
    entity_id: Uuid,
    action: &'static str,
    before: Option<Value>,
    after: Value,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table,
            entity_id,
            action,
            before_state: before,
            after_state: Some(after),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(mode: &str, secret: &str) -> ConnectRequest {
        ConnectRequest {
            mode: mode.into(),
            client_id: Some("BRN-0001".into()),
            secret: secret.into(),
            callback_token: Some("token".into()),
            force: None,
        }
    }

    #[test]
    fn a_key_of_the_other_environment_is_refused_before_it_is_tried() {
        use Provider::{Doku, Midtrans, Xendit};
        for (provider, mode, secret, good) in [
            (Midtrans, "TEST", "SB-Mid-server-abc", true),
            (Midtrans, "LIVE", "SB-Mid-server-abc", false),
            (Midtrans, "LIVE", "Mid-client-abc", false),
            (Midtrans, "LIVE", "Mid-server-abc", true),
            (Xendit, "TEST", "xnd_development_abc", true),
            (Xendit, "LIVE", "xnd_development_abc", false),
            (Xendit, "TEST", "xnd_production_abc", false),
            (Xendit, "TEST", "xnd_public_development_abc", false),
            (Doku, "TEST", "SK-abc", true),
            (Doku, "TEST", "BRN-0001", false),
            (Doku, "", "SK-abc", false),
            (Midtrans, "TEST", "dua kata", false),
            (Midtrans, "TEST", "", false),
        ] {
            assert_eq!(
                read_keys(provider, &request(mode, secret)).is_ok(),
                good,
                "{provider:?} {mode} {secret}"
            );
        }
    }

    #[test]
    fn the_hint_never_shows_a_short_key() {
        assert_eq!(hint("SB-Mid-server-abcdWXYZ"), "••••WXYZ");
        assert_eq!(hint("pendek"), "••••");
    }
}

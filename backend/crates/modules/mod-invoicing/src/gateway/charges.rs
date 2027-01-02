//! Online payments of one bill: asking a provider for its payment page, and recording the money
//! once the provider confirms it came in.
//!
//! A notification alone never pays a bill: either its signature covers the outcome, or the
//! provider is asked. The same outcome may arrive more than once, from a notification, the
//! payer's page, and the scheduled check; only the first one is recorded.

use std::time::Duration;

use axum::{
    Json,
    body::Bytes,
    extract::{Path, State as AppData},
    http::HeaderMap,
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    input::field_error,
    middleware::AuthContext,
    notifications::{self, NotifyEvent},
    permissions::{Permission, require_permission},
    portal_self,
    scheduler::{JobDefinition, JobFuture},
    state::AppState,
    tenant::{self, TenantContext},
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, money::rupiah};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use super::{
    channels,
    connections::{
        self, Gateway, GatewayKey, Offer, OnlineChannel, load, note_health, notify_path,
        notify_url, offers_here, page_url,
    },
    provider::{Account, GatewayError, Order, Remote, State},
};
use crate::{lock_invoice, record_payment_in_tx, transfers};

/// How long a payer has to finish on the provider's page.
const LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);
/// A page this close to its end is replaced instead of shown again.
const TOO_LATE: chrono::Duration = chrono::Duration::minutes(10);
/// Providers report a payment made in the last minute of a page a little later.
const GRACE: chrono::Duration = chrono::Duration::minutes(30);
const CHECKED_PER_RUN: i64 = 200;

#[derive(Debug, Deserialize)]
pub struct ChargeRequest {
    /// A code from the offered ways to pay, e.g. `VA_BCA`.
    pub method: String,
    /// The whole remainder when left out.
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ChargeRow {
    pub id: Uuid,
    pub invoice_id: Uuid,
    pub provider: String,
    pub provider_ref: String,
    pub channel: String,
    pub method: Option<String>,
    pub amount_minor: i64,
    pub status: String,
    pub payment_url: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    scope_type: String,
    #[serde(skip)]
    scope_id: Uuid,
    #[serde(skip)]
    gateway_id: Option<Uuid>,
    #[serde(skip)]
    external_id: Option<String>,
    #[serde(skip)]
    created_by_user_id: Uuid,
}

const COLUMNS: &str = "id, invoice_id, provider, provider_ref, channel, method, amount_minor, \
                       status, payment_url, expires_at, note, created_at, paid_at, scope_type, \
                       scope_id, gateway_id, external_id, created_by_user_id";

impl ChargeRow {
    /// How it was paid, for a message.
    fn way(&self) -> String {
        self.method
            .as_deref()
            .and_then(channels::find)
            .map_or_else(|| self.channel.clone(), channels::Method::spoken)
    }

    fn reusable(&self, method: &str, amount_minor: i64) -> bool {
        self.payment_url.is_some()
            && self.method.as_deref() == Some(method)
            && self.amount_minor == amount_minor
            && self
                .expires_at
                .is_some_and(|end| end > Utc::now() + TOO_LATE)
    }
}

/// Short enough for every provider (DOKU takes 30 characters for cards) and never used twice.
fn new_reference() -> String {
    let id = Uuid::now_v7().simple().to_string();
    format!("EDU{}{}", &id[..12], &id[20..]).to_uppercase()
}

/// `POST /invoicing/{id}/gateway-charge`: staff make a payment page and hand its link over.
pub async fn create_for_staff(
    AppData(state): AppData<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ChargeRequest>,
) -> Result<Json<ApiResponse<ChargeRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    crate::get_invoice(&state, &auth, id).await?;
    Ok(Json(ApiResponse::new(
        create(&state, &auth, id, &req, None).await?,
    )))
}

/// `GET /portal/invoicing/online-channels`: what families can pick. Sandboxes are left out, or
/// play money would settle a real bill.
pub async fn portal_channels(
    AppData(state): AppData<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<OnlineChannel>>>, AppError> {
    portal_self::actor(&state, &auth).await?;
    let offers = offers_here(&state, &auth).await?;
    Ok(Json(ApiResponse::new(
        offers
            .iter()
            .filter(|offer| offer.live)
            .map(OnlineChannel::from)
            .collect(),
    )))
}

/// `POST /portal/invoicing/{id}/gateway-charge`: a family opens the payment page of their bill.
pub async fn create_for_portal(
    AppData(state): AppData<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ChargeRequest>,
) -> Result<Json<ApiResponse<ChargeRow>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    transfers::ensure_own_open_bill(&state, &auth, id).await?;
    let student = auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.eq_ignore_ascii_case("STUDENT"));
    let page = if student {
        "/student/invoices"
    } else {
        "/guardian/invoices"
    };
    Ok(Json(ApiResponse::new(
        create(&state, &auth, id, &req, Some(page)).await?,
    )))
}

async fn create(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
    req: &ChargeRequest,
    portal_page: Option<&str>,
) -> Result<ChargeRow, AppError> {
    let offers = offers_here(state, auth).await?;
    let offer = offers
        .iter()
        .find(|offer| {
            offer.method.code == req.method.trim() && (offer.live || portal_page.is_none())
        })
        .ok_or_else(|| {
            field_error(
                "method",
                "CHANNEL_UNAVAILABLE",
                "Cara bayar ini sedang tidak tersedia. Pilih yang lain.",
            )
        })?;
    let gateway = load(state, GatewayKey::Id(offer.gateway_id))
        .await?
        .ok_or_else(|| AppError::Internal("koneksi payment gateway hilang".into()))?;
    let account = gateway.account(&state.config)?;

    let (charge, title, earlier) = match reserve(state, auth, invoice_id, req, offer).await? {
        Reserved::Again(charge) => return Ok(*charge),
        Reserved::New {
            charge,
            title,
            earlier,
        } => (charge, title, earlier),
    };
    // An earlier page is closed first, so the family does not pay twice. It may also turn out to
    // be paid already.
    for old in earlier {
        if let Some(paid) = supersede(state, &old).await? {
            drop_reservation(state, auth, &charge, "Pembayaran sebelumnya sudah masuk.").await?;
            return Ok(paid);
        }
    }

    let (payer_name, payer_email): (String, Option<String>) =
        sqlx::query_as("SELECT full_name, email FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_one(&state.pool)
            .await?;
    let return_url = portal_page.and_then(|page| page_url(&state.config, page));
    let notify_url = notify_url(&state.config, &gateway.hook_token);
    let asked = account
        .create(&Order {
            reference: &charge.provider_ref,
            amount: charge.amount_minor / 100,
            title: &title,
            method: offer.method.at(offer.provider).unwrap_or_default(),
            payer_id: auth.user_id,
            payer_name: &payer_name,
            payer_email: payer_email.as_deref(),
            lifetime: LIFETIME,
            return_url: return_url.as_deref(),
            notify_url: notify_url.as_deref(),
        })
        .await;
    let checkout = match asked {
        Ok(checkout) => checkout,
        Err(error) => {
            let denied = matches!(error, GatewayError::Denied);
            note_health(state, &gateway, offer.provider, denied).await?;
            // The reason of a wrong key helps the school, not a parent.
            let shown = if denied && portal_page.is_some() {
                AppError::service_unavailable(
                    "GATEWAY_UNREACHABLE",
                    "Pembayaran online sedang tidak bisa dipakai. Pilih cara lain atau hubungi bagian keuangan.",
                )
            } else {
                error.into_app(offer.provider)
            };
            drop_reservation(state, auth, &charge, &shown.to_string()).await?;
            return Err(shown);
        }
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row: ChargeRow = sqlx::query_as(&format!(
        "UPDATE m_invoicing.mod_invoice_payment_charges SET payment_url = $4, external_id = $5
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING {COLUMNS}"
    ))
    .bind(charge.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&checkout.url)
    .bind(&checkout.external_id)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_invoice_payment_charges",
            entity_id: row.id,
            action: "ONLINE_PAYMENT_REQUESTED",
            before_state: None,
            after_state: Some(json!({
                "invoice_id": invoice_id, "provider": row.provider,
                "provider_ref": row.provider_ref, "method": row.method,
                "amount_minor": row.amount_minor,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(row)
}

enum Reserved {
    /// The same page still stands open.
    Again(Box<ChargeRow>),
    New {
        charge: Box<ChargeRow>,
        title: String,
        earlier: Vec<ChargeRow>,
    },
}

/// Writes the payment down before the provider is asked, so a notification that overtakes the
/// answer finds it.
async fn reserve(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
    req: &ChargeRequest,
    offer: &Offer,
) -> Result<Reserved, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (invoice, _) = lock_invoice(&mut tx, auth, invoice_id, "").await?;
    let open = invoice.total_minor - invoice.paid_minor;
    if open <= 0 || matches!(invoice.status.as_str(), "VOID" | "CREDITED") {
        return Err(AppError::conflict(
            "INVOICE_NOT_PAYABLE",
            None,
            "Tagihan ini sudah lunas atau dibatalkan.",
        ));
    }
    let amount = req.amount_minor.unwrap_or(open);
    if amount <= 0 || amount > open {
        return Err(field_error(
            "amount_minor",
            "INVALID_PAYMENT",
            format!("Isi nominal sampai {}, yaitu sisa tagihan.", rupiah(open)),
        ));
    }
    if amount % 100 != 0 {
        return Err(field_error(
            "amount_minor",
            "AMOUNT_NOT_WHOLE",
            "Pembayaran online hanya menerima rupiah bulat, tanpa sen.",
        ));
    }
    let earlier: Vec<ChargeRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_invoice_payment_charges
         WHERE invoice_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING'
           AND gateway_id IS NOT NULL ORDER BY created_at DESC"
    ))
    .bind(invoice_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    if let Some(last) = earlier.first() {
        if last.gateway_id == Some(offer.gateway_id) && last.reusable(offer.method.code, amount) {
            tx.commit().await?;
            return Ok(Reserved::Again(Box::new(last.clone())));
        }
        if last.payment_url.is_none() && last.created_at > Utc::now() - chrono::Duration::minutes(1)
        {
            return Err(AppError::conflict(
                "PAYMENT_STARTING",
                None,
                "Halaman pembayaran tagihan ini sedang dibuat. Coba lagi sebentar lagi.",
            ));
        }
    }
    let charge: ChargeRow = sqlx::query_as(&format!(
        "INSERT INTO m_invoicing.mod_invoice_payment_charges
             (id, scope_type, scope_id, invoice_id, provider, provider_ref, channel, method,
              amount_minor, idempotency_key, created_by_user_id, gateway_id, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $6, $10, $11, $12) RETURNING {COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(invoice_id)
    .bind(offer.provider.code())
    .bind(new_reference())
    .bind(offer.method.channel)
    .bind(offer.method.code)
    .bind(amount)
    .bind(auth.user_id)
    .bind(offer.gateway_id)
    .bind(Utc::now() + LIFETIME)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let title = match &invoice.title {
        Some(title) => format!("{title} ({})", invoice.invoice_number),
        None => invoice.invoice_number.clone(),
    };
    Ok(Reserved::New {
        charge: Box::new(charge),
        title,
        earlier,
    })
}

async fn drop_reservation(
    state: &AppState,
    auth: &AuthContext,
    charge: &ChargeRow,
    reason: &str,
) -> Result<(), AppError> {
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_invoicing.mod_invoice_payment_charges SET status = 'FAILED', note = $4
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING'",
    )
    .bind(charge.id)
    .bind(&charge.scope_type)
    .bind(charge.scope_id)
    .bind(reason.chars().take(300).collect::<String>())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Closes an earlier payment page, or returns it when its money already came in. A page that
/// cannot be closed stays `PENDING` and is followed until it ends by itself.
async fn supersede(state: &AppState, old: &ChargeRow) -> Result<Option<ChargeRow>, AppError> {
    let Some((_, account)) = connection_of(state, old).await? else {
        return Ok(None);
    };
    let external = old.external_id.as_deref();
    let remote = match account.status(&old.provider_ref, external).await {
        Ok(remote) => remote,
        Err(error) => {
            tracing::warn!(?error, charge = %old.id, "status pembayaran lama tidak terbaca");
            return Ok(None);
        }
    };
    if remote.state != State::Pending {
        let settled = settle(state, old, &remote).await?;
        return Ok((settled.status == "PAID").then_some(settled));
    }
    if matches!(account.close(&old.provider_ref, external).await, Ok(true)) {
        settle(
            state,
            old,
            &Remote {
                state: State::Expired,
                amount: None,
            },
        )
        .await?;
    }
    Ok(None)
}

async fn connection_of(
    state: &AppState,
    charge: &ChargeRow,
) -> Result<Option<(Gateway, Account)>, AppError> {
    let Some(id) = charge.gateway_id else {
        return Ok(None);
    };
    let Some(gateway) = load(state, GatewayKey::Id(id)).await? else {
        return Ok(None);
    };
    let account = gateway.account(&state.config)?;
    Ok(Some((gateway, account)))
}

/// `POST /invoicing/online-payments/{id}/check`: asks the provider instead of waiting.
pub async fn check_for_staff(
    AppData(state): AppData<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ChargeRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let charge: ChargeRow = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_invoice_payment_charges
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(not_found)?;
    Ok(Json(ApiResponse::new(refresh(&state, &charge).await?)))
}

/// `POST /portal/invoicing/{id}/gateway-charge/check`: the newest online payment of the bill,
/// as the provider sees it now. Empty when there is none.
pub async fn check_for_portal(
    AppData(state): AppData<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Option<ChargeRow>>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = portal_self::actor(&state, &auth).await?;
    let charge: Option<ChargeRow> = sqlx::query_as(&format!(
        "SELECT {} FROM m_invoicing.mod_invoice_payment_charges c
         JOIN m_invoicing.mod_invoices i ON i.id = c.invoice_id
         WHERE i.scope_type = $1 AND i.scope_id = $2 AND {} AND i.id = $4
         ORDER BY c.created_at DESC, c.id DESC LIMIT 1",
        COLUMNS
            .split(", ")
            .map(|name| format!("c.{}", name.trim()))
            .collect::<Vec<_>>()
            .join(", "),
        portal_self::owned_person("i")
    ))
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;
    let current = match charge {
        Some(charge) => Some(refresh(&state, &charge).await?),
        None => None,
    };
    Ok(Json(ApiResponse::new(current)))
}

fn not_found() -> AppError {
    AppError::not_found("CHARGE_NOT_FOUND", "Pembayaran online tidak ditemukan.")
}

/// Brings one payment up to date with the provider.
async fn refresh(state: &AppState, charge: &ChargeRow) -> Result<ChargeRow, AppError> {
    if matches!(charge.status.as_str(), "PAID" | "UNAPPLIED") {
        return Ok(charge.clone());
    }
    let Some((gateway, account)) = connection_of(state, charge).await? else {
        return Ok(charge.clone());
    };
    let asked = account
        .status(&charge.provider_ref, charge.external_id.as_deref())
        .await;
    let denied = matches!(asked, Err(GatewayError::Denied));
    if asked.is_ok() || denied {
        note_health(state, &gateway, account.provider, denied).await?;
    }
    let mut remote = asked.map_err(|error| error.into_app(account.provider))?;
    let over = charge
        .expires_at
        .is_some_and(|end| end + GRACE < Utc::now());
    if remote.state == State::Pending && over {
        remote.state = State::Expired;
    }
    settle(state, charge, &remote).await
}

/// Writes down what the provider says. Money counts even after the page was given up here, and a
/// payment is recorded once however often it is reported.
async fn settle(
    state: &AppState,
    charge: &ChargeRow,
    remote: &Remote,
) -> Result<ChargeRow, AppError> {
    tenant::scope(
        TenantContext {
            bypass: true,
            ..TenantContext::default()
        },
        settle_in_scope(state, charge, remote),
    )
    .await
}

async fn settle_in_scope(
    state: &AppState,
    charge: &ChargeRow,
    remote: &Remote,
) -> Result<ChargeRow, AppError> {
    let institution_id = (charge.scope_type == "INSTITUTION").then_some(charge.scope_id);
    let foundation_id = match institution_id {
        None => Some(charge.scope_id),
        Some(id) => sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT foundation_id FROM core_institutions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .flatten(),
    };
    let auth = AuthContext::system(charge.created_by_user_id, foundation_id, institution_id);
    let mut tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    // Looking the payment up uses a bypass; writing it is subject to the tenant's RLS again.
    sqlx::query("SELECT set_config('app.bypass_rls', 'off', true)")
        .execute(&mut *tx)
        .await?;
    // The bill first, in the order every other payment locks them.
    let (invoice, _) = lock_invoice(&mut tx, &auth, charge.invoice_id, "").await?;
    let now: ChargeRow = sqlx::query_as(&format!(
        "UPDATE m_invoicing.mod_invoice_payment_charges SET checked_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING {COLUMNS}"
    ))
    .bind(charge.id)
    .bind(&charge.scope_type)
    .bind(charge.scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let settled = matches!(now.status.as_str(), "PAID" | "UNAPPLIED");
    let status = match remote.state {
        State::Pending => None,
        _ if settled => None,
        State::Paid => Some("PAID"),
        State::Expired => Some("EXPIRED"),
        State::Failed => Some("FAILED"),
    }
    .filter(|status| *status != now.status);
    let Some(status) = status else {
        tx.commit().await?;
        return Ok(now);
    };

    let open = if matches!(invoice.status.as_str(), "VOID" | "CREDITED") {
        0
    } else {
        invoice.total_minor - invoice.paid_minor
    };
    let unapplied = if status != "PAID" {
        None
    } else if let Some(amount) = remote
        .amount
        .map(|rupiah| rupiah.saturating_mul(100))
        .filter(|amount| *amount != now.amount_minor)
    {
        Some(format!(
            "Nominal yang masuk {}, berbeda dari yang diminta.",
            rupiah(amount)
        ))
    } else if open <= 0 {
        Some("Tagihannya sudah lunas atau dibatalkan.".to_string())
    } else if open < now.amount_minor {
        Some(format!("Sisa tagihannya tinggal {}.", rupiah(open)))
    } else {
        None
    };
    let (status, note) = match unapplied {
        Some(why) => (
            "UNAPPLIED",
            Some(format!(
                "{why} Kembalikan uangnya, atau cocokkan secara manual."
            )),
        ),
        None => (status, None),
    };
    if status == "PAID" {
        record_payment_in_tx(
            &mut tx,
            &auth,
            now.invoice_id,
            &now.channel,
            now.amount_minor,
            &format!("GW:{}", now.provider_ref),
            Some(&now.provider_ref),
        )
        .await?;
    }
    let row: ChargeRow = sqlx::query_as(&format!(
        "UPDATE m_invoicing.mod_invoice_payment_charges
         SET status = $4, note = $5,
             paid_at = CASE WHEN $4 IN ('PAID', 'UNAPPLIED') THEN NOW() ELSE paid_at END
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING {COLUMNS}"
    ))
    .bind(now.id)
    .bind(&now.scope_type)
    .bind(now.scope_id)
    .bind(status)
    .bind(&note)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: None,
            foundation_id,
            institution_id,
            entity_table: "mod_invoice_payment_charges",
            entity_id: row.id,
            action: "ONLINE_PAYMENT_SETTLED",
            before_state: Some(json!({ "status": now.status })),
            after_state: Some(json!({
                "invoice_id": row.invoice_id, "provider": row.provider,
                "provider_ref": row.provider_ref, "status": row.status,
                "amount_minor": row.amount_minor, "received": remote.amount, "note": row.note,
            })),
            ip_address: None,
        },
    )
    .await?;
    if matches!(status, "PAID" | "UNAPPLIED") {
        tell(state, &mut tx, &auth, &row).await?;
    }
    tx.commit().await?;
    Ok(row)
}

/// Tells the payer their money is on the bill, or the treasurer that it is not.
async fn tell(
    state: &AppState,
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    charge: &ChargeRow,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (title, student, person) = transfers::names_of(state, tx, auth, charge.invoice_id).await?;
    let vars = transfers::vars([
        ("title", title),
        ("student", student),
        ("amount", rupiah(charge.amount_minor)),
        ("method", charge.way()),
        ("reason", charge.note.clone().unwrap_or_default()),
    ]);
    if charge.status == "UNAPPLIED" {
        return notifications::tell_role(
            state,
            tx,
            scope_type,
            scope_id,
            "TREASURER",
            "invoicing.online.unapplied",
            "/modules/payments/online-payments",
            vars,
        )
        .await;
    }
    // The pupil, a guardian of the pupil, or staff who made the link.
    let payer: Option<(bool, bool)> = sqlx::query_as(
        "SELECT u.person_id IS NOT DISTINCT FROM $2,
                EXISTS (SELECT 1 FROM core_guardianships g
                        WHERE g.guardian_person_id = u.person_id AND g.student_person_id = $2)
         FROM core_users u WHERE u.id = $1 AND u.person_id IS NOT NULL",
    )
    .bind(charge.created_by_user_id)
    .bind(person)
    .fetch_optional(&mut **tx)
    .await?;
    let (audience, link) = match payer {
        Some((true, _)) => ("siswa", "/student/invoices"),
        Some((_, true)) => ("wali", "/guardian/invoices"),
        _ => ("admin", "/modules/payments/online-payments"),
    };
    notifications::publish(
        state,
        tx,
        NotifyEvent {
            scope_type,
            scope_id,
            user_id: Some(charge.created_by_user_id),
            role_code: None,
            audience,
            kind: "INFO",
            event_code: "invoicing.online.paid",
            link: Some(link),
            dedupe_key: None,
            vars,
        },
    )
    .await?;
    Ok(())
}

/// `POST /public/payments/notifications/{token}`: the provider reports a payment.
///
/// Unknown payments are answered with success: dashboards send a made-up one to test the address,
/// and one merchant account may also serve other systems.
pub async fn notification(
    AppData(state): AppData<AppState>,
    Path(token): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let gateway = load(&state, GatewayKey::Token(&token))
        .await?
        .ok_or_else(|| {
            AppError::not_found("GATEWAY_NOT_CONNECTED", "Alamat notifikasi tidak dikenal.")
        })?;
    let account = gateway.account(&state.config)?;
    let notice = account
        .read_notice(
            |name| headers.get(name).and_then(|value| value.to_str().ok()),
            &notify_path(&state.config, &token),
            &body,
        )
        .ok_or_else(|| {
            AppError::unauthorized("INVALID_SIGNATURE", "Tanda tangan notifikasi tidak valid.")
        })?;
    connections::note_notified(&state, &gateway).await?;

    let mut tx = begin_system_tx(&state.pool).await?;
    // A signed notification names one payment of this connection, whichever workspace it is in.
    let charge: Option<ChargeRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_invoice_payment_charges
         WHERE provider = $1 AND provider_ref = $2 AND gateway_id = $3"
    ))
    .bind(account.provider.code())
    .bind(&notice.reference)
    .bind(gateway.id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(mut charge) = charge else {
        return Ok(Json(ApiResponse::new(json!({ "status": "IGNORED" }))));
    };
    // Lost when the answer to our request never arrived.
    charge.external_id = charge.external_id.or(notice.external_id);
    let row = match &notice.proven {
        Some(remote) => settle(&state, &charge, remote).await?,
        // An answer other than 200 makes the provider send it again later.
        None => refresh(&state, &charge).await?,
    };
    Ok(Json(ApiResponse::new(json!({ "status": row.status }))))
}

/// Follows payments whose notification did not arrive, and closes the ones nobody finished.
pub fn job() -> JobDefinition {
    JobDefinition {
        code: "invoicing.online_payments",
        name: "Periksa status pembayaran online",
        module_code: Some("invoicing"),
        cron: "*/10 * * * *",
        handler: std::sync::Arc::new(|state: AppState| {
            Box::pin(async move { follow_up(&state).await }) as JobFuture
        }),
    }
}

/// Each open payment is asked about every half hour, and once more after its page has ended.
pub async fn follow_up(state: &AppState) -> Result<usize, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let waiting: Vec<ChargeRow> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_invoice_payment_charges
         WHERE status = 'PENDING' AND gateway_id IS NOT NULL
           AND created_at < NOW() - INTERVAL '5 minutes'
           AND (checked_at IS NULL OR checked_at < NOW() - INTERVAL '30 minutes')
         ORDER BY checked_at NULLS FIRST, id LIMIT $1"
    ))
    .bind(CHECKED_PER_RUN)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut changed = 0;
    for charge in waiting {
        match refresh(state, &charge).await {
            Ok(row) if row.status != "PENDING" => changed += 1,
            Ok(_) => {}
            // One unreachable provider does not hold up the payments of the others.
            Err(error) => {
                tracing::warn!(%error, charge = %charge.id, "status pembayaran online gagal dibaca");
            }
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn references_fit_every_provider_and_differ() {
        let made: HashSet<String> = (0..500).map(|_| new_reference()).collect();
        assert_eq!(made.len(), 500);
        for reference in made {
            assert!(reference.len() <= 30, "{reference}");
            assert!(reference.bytes().all(|b| b.is_ascii_alphanumeric()));
        }
    }
}

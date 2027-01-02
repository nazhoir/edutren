//! Talking to Midtrans (Snap), Xendit (Invoice), and DOKU (Checkout).
//!
//! All three host the page on which the payer finishes, so no card number or OTP passes through
//! Edutren. They differ in the request, the way a call is signed, and the notification they send.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, FixedOffset, Utc};
use edutren_core::{config::AppConfig, storage_bridge::bridge_http_client};
use edutren_shared::AppError;
use reqwest::{Method as Verb, StatusCode};
use ring::{digest, hmac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Provider {
    Midtrans,
    Xendit,
    Doku,
}

impl Provider {
    pub const ALL: [Self; 3] = [Self::Midtrans, Self::Xendit, Self::Doku];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.code().eq_ignore_ascii_case(value.trim()))
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Midtrans => "MIDTRANS",
            Self::Xendit => "XENDIT",
            Self::Doku => "DOKU",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Midtrans => "Midtrans",
            Self::Xendit => "Xendit",
            Self::Doku => "DOKU",
        }
    }
}

/// What the school copies from the provider's dashboard. Stored sealed.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Keys {
    /// DOKU: the Client ID.
    #[serde(default)]
    pub client_id: String,
    /// Midtrans: server key. Xendit and DOKU: secret key.
    pub secret: String,
    /// Xendit: the webhook verification token.
    #[serde(default)]
    pub callback_token: String,
}

#[derive(Debug)]
pub enum GatewayError {
    /// The key is wrong, revoked, or lacks a permission.
    Denied,
    /// The provider understood the request and refused it.
    Rejected(String),
    /// Not reachable, too busy, or an answer we cannot read.
    Unreachable,
}

impl GatewayError {
    pub fn into_app(self, provider: Provider) -> AppError {
        let name = provider.label();
        match self {
            Self::Denied => AppError::conflict(
                "GATEWAY_KEY_REFUSED",
                None,
                format!(
                    "{name} menolak kuncinya. Salin ulang dari dashboard {name}, dan pastikan pilihan uji coba atau sungguhan sesuai dengan kuncinya."
                ),
            ),
            Self::Rejected(reason) => AppError::conflict(
                "GATEWAY_REJECTED",
                None,
                format!("{name} menolak: {reason}"),
            ),
            Self::Unreachable => AppError::service_unavailable(
                "GATEWAY_UNREACHABLE",
                format!("{name} sedang tidak bisa dihubungi. Coba lagi sebentar lagi."),
            ),
        }
    }
}

/// One payment to ask for. Amounts are whole rupiah: no provider takes sen.
pub struct Order<'a> {
    pub reference: &'a str,
    pub amount: i64,
    pub title: &'a str,
    pub method: &'static str,
    pub payer_id: Uuid,
    pub payer_name: &'a str,
    pub payer_email: Option<&'a str>,
    pub lifetime: Duration,
    /// Where the payer goes afterwards, and where the provider reports; both only when this
    /// server has a public address.
    pub return_url: Option<&'a str>,
    pub notify_url: Option<&'a str>,
}

pub struct Checkout {
    pub url: String,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Pending,
    Paid,
    Expired,
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Remote {
    pub state: State,
    /// Whole rupiah, when the provider says.
    pub amount: Option<i64>,
}

pub struct Notice {
    pub reference: String,
    /// The provider's own number, when it has one.
    pub external_id: Option<String>,
    /// Set when the signature covers the outcome itself; otherwise the provider is asked.
    pub proven: Option<Remote>,
}

pub struct Account {
    pub provider: Provider,
    pub live: bool,
    pub keys: Keys,
    /// Replaces the provider's address in tests.
    base: Option<String>,
}

impl Account {
    pub fn new(config: &AppConfig, provider: Provider, live: bool, keys: Keys) -> Self {
        Self {
            provider,
            live,
            keys,
            base: config.payment_api_base_url.clone(),
        }
    }

    fn url(&self, sandbox: &str, live: &str, path: &str) -> String {
        match &self.base {
            Some(base) => format!("{}{path}", base.trim_end_matches('/')),
            None if self.live => format!("{live}{path}"),
            None => format!("{sandbox}{path}"),
        }
    }

    fn snap(&self, path: &str) -> String {
        self.url(
            "https://app.sandbox.midtrans.com",
            "https://app.midtrans.com",
            path,
        )
    }

    fn midtrans(&self, path: &str) -> String {
        self.url(
            "https://api.sandbox.midtrans.com",
            "https://api.midtrans.com",
            path,
        )
    }

    fn xendit(&self, path: &str) -> String {
        self.url("https://api.xendit.co", "https://api.xendit.co", path)
    }

    /// Midtrans and Xendit take the key as the user name of Basic auth.
    async fn basic(
        &self,
        verb: Verb,
        url: String,
        body: Option<&Value>,
        notify_url: Option<&str>,
    ) -> Result<(StatusCode, Value), GatewayError> {
        let mut request = bridge_http_client()
            .request(verb, url)
            .basic_auth(&self.keys.secret, Some(""));
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(url) = notify_url {
            request = request.header("X-Override-Notification", url);
        }
        answer(request).await
    }

    async fn doku(
        &self,
        verb: Verb,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(StatusCode, Value), GatewayError> {
        let url = self.url("https://api-sandbox.doku.com", "https://api.doku.com", path);
        let raw = body.map(Value::to_string);
        let signed = DokuSignature {
            client_id: &self.keys.client_id,
            request_id: &Uuid::now_v7().to_string(),
            timestamp: &Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            target: path,
            body: raw.as_deref().map(str::as_bytes),
        };
        let mut request = bridge_http_client()
            .request(verb, url)
            .header("Client-Id", signed.client_id)
            .header("Request-Id", signed.request_id)
            .header("Request-Timestamp", signed.timestamp)
            .header("Signature", signed.sign(&self.keys.secret));
        if let Some(raw) = raw {
            request = request.header("Content-Type", "application/json").body(raw);
        }
        answer(request).await
    }

    /// Proves the key with a call that changes nothing.
    pub async fn check(&self) -> Result<(), GatewayError> {
        let probe = "EDUTREN-KEY-CHECK";
        let (status, body) = match self.provider {
            // An unknown order answers 404 to a good key and 401 to a wrong one.
            Provider::Midtrans => {
                let url = self.midtrans(&format!("/v2/{probe}/status"));
                self.basic(Verb::GET, url, None, None).await?
            }
            Provider::Xendit => {
                let url = self.xendit("/v2/invoices?limit=1");
                let (status, body) = self.basic(Verb::GET, url, None, None).await?;
                if !status.is_success() {
                    return Err(refusal(status, &body));
                }
                (status, body)
            }
            Provider::Doku => {
                self.doku(Verb::GET, &format!("/orders/v1/status/{probe}"), None)
                    .await?
            }
        };
        if is_denied(status, &body) {
            return Err(GatewayError::Denied);
        }
        Ok(())
    }

    pub async fn create(&self, order: &Order<'_>) -> Result<Checkout, GatewayError> {
        let minutes = order.lifetime.as_secs() / 60;
        let (status, body) = match self.provider {
            Provider::Midtrans => {
                let mut body = json!({
                    "transaction_details": {
                        "order_id": order.reference, "gross_amount": order.amount,
                    },
                    "item_details": [{
                        "id": order.reference, "price": order.amount, "quantity": 1,
                        "name": clipped(order.title, 50),
                    }],
                    "customer_details": { "first_name": clipped(order.payer_name, 100) },
                    "enabled_payments": [order.method],
                    "expiry": {
                        "start_time": jakarta(Utc::now()).format("%Y-%m-%d %H:%M:%S %z").to_string(),
                        "unit": "minute", "duration": minutes,
                    },
                });
                if let Some(url) = order.return_url {
                    body["callbacks"] = json!({ "finish": url });
                }
                let url = self.snap("/snap/v1/transactions");
                self.basic(Verb::POST, url, Some(&body), order.notify_url)
                    .await?
            }
            Provider::Xendit => {
                let mut body = json!({
                    "external_id": order.reference, "amount": order.amount, "currency": "IDR",
                    "description": clipped(order.title, 200),
                    "invoice_duration": order.lifetime.as_secs(),
                    "customer": { "given_names": clipped(order.payer_name, 100) },
                    "payment_methods": [order.method],
                });
                if let Some(url) = order.return_url {
                    body["success_redirect_url"] = json!(url);
                    body["failure_redirect_url"] = json!(url);
                }
                let url = self.xendit("/v2/invoices/");
                self.basic(Verb::POST, url, Some(&body), None).await?
            }
            Provider::Doku => {
                let mut body = json!({
                    "order": {
                        "amount": order.amount, "invoice_number": order.reference,
                        "currency": "IDR",
                    },
                    "payment": {
                        "payment_due_date": minutes, "payment_method_types": [order.method],
                    },
                    "customer": {
                        "id": order.payer_id.simple().to_string(),
                        "name": clipped(order.payer_name, 100),
                    },
                });
                if let Some(email) = order.payer_email {
                    body["customer"]["email"] = json!(email);
                }
                if let Some(url) = order.return_url {
                    body["order"]["callback_url"] = json!(url);
                    body["order"]["auto_redirect"] = json!(true);
                }
                if let Some(url) = order.notify_url {
                    body["additional_info"] = json!({ "override_notification_url": url });
                }
                self.doku(Verb::POST, "/checkout/v1/payment", Some(&body))
                    .await?
            }
        };
        if !status.is_success() {
            return Err(refusal(status, &body));
        }
        let (url, external_id) = match self.provider {
            Provider::Midtrans => (&body["redirect_url"], &Value::Null),
            Provider::Xendit => (&body["invoice_url"], &body["id"]),
            Provider::Doku => (&body["response"]["payment"]["url"], &Value::Null),
        };
        match url.as_str() {
            Some(url) if url.starts_with("https://") || self.base.is_some() => Ok(Checkout {
                url: url.to_string(),
                external_id: external_id.as_str().map(str::to_string),
            }),
            _ => Err(GatewayError::Unreachable),
        }
    }

    pub async fn status(
        &self,
        reference: &str,
        external_id: Option<&str>,
    ) -> Result<Remote, GatewayError> {
        let (status, body) = match self.provider {
            Provider::Midtrans => {
                let url = self.midtrans(&format!("/v2/{reference}/status"));
                self.basic(Verb::GET, url, None, None).await?
            }
            Provider::Xendit => {
                // Without its number the payment was never made there.
                let Some(id) = external_id else {
                    return Ok(PENDING);
                };
                let url = self.xendit(&format!("/v2/invoices/{id}"));
                self.basic(Verb::GET, url, None, None).await?
            }
            Provider::Doku => {
                self.doku(Verb::GET, &format!("/orders/v1/status/{reference}"), None)
                    .await?
            }
        };
        if is_denied(status, &body) {
            return Err(GatewayError::Denied);
        }
        // Midtrans and DOKU know an order only once the payer has picked how to pay. Midtrans also
        // says so with HTTP 200 and `status_code` 404.
        if status == StatusCode::NOT_FOUND || body["status_code"] == "404" {
            return Ok(PENDING);
        }
        if !status.is_success() {
            return Err(refusal(status, &body));
        }
        Ok(match self.provider {
            Provider::Midtrans => read_midtrans(&body),
            Provider::Xendit => read_xendit(&body),
            Provider::Doku => read_doku(&body),
        })
    }

    /// Closes an unpaid payment. `false` when it can still be paid: DOKU has no such call, and
    /// Midtrans knows nothing to close until a way to pay is picked.
    pub async fn close(
        &self,
        reference: &str,
        external_id: Option<&str>,
    ) -> Result<bool, GatewayError> {
        let url = match (self.provider, external_id) {
            (Provider::Midtrans, _) => self.midtrans(&format!("/v2/{reference}/expire")),
            (Provider::Xendit, Some(id)) => self.xendit(&format!("/invoices/{id}/expire!")),
            _ => return Ok(false),
        };
        let (status, body) = self.basic(Verb::POST, url, None, None).await?;
        let code = body["status_code"].as_str().unwrap_or("200");
        Ok(status.is_success() && matches!(code, "200" | "407"))
    }

    /// Reads a notification, or `None` when it was not signed with this school's key.
    /// `header` looks a request header up; `target` is the path the provider was given.
    pub fn read_notice<'h>(
        &self,
        header: impl Fn(&str) -> Option<&'h str>,
        target: &str,
        raw: &[u8],
    ) -> Option<Notice> {
        let body: Value = serde_json::from_slice(raw).ok()?;
        let text = |value: &Value| value.as_str().map(str::to_string);
        match self.provider {
            Provider::Midtrans => {
                let reference = text(&body["order_id"])?;
                let expected = hex::encode(digest::digest(
                    &digest::SHA512,
                    format!(
                        "{reference}{}{}{}",
                        body["status_code"].as_str()?,
                        body["gross_amount"].as_str()?,
                        self.keys.secret
                    )
                    .as_bytes(),
                ));
                same(&expected, body["signature_key"].as_str()?).then_some(Notice {
                    reference,
                    external_id: None,
                    proven: None,
                })
            }
            Provider::Xendit => {
                let token = self.keys.callback_token.as_str();
                (!token.is_empty() && same(token, header("x-callback-token")?)).then_some(Notice {
                    reference: text(&body["external_id"]).unwrap_or_default(),
                    external_id: text(&body["id"]),
                    proven: None,
                })
            }
            Provider::Doku => {
                let signed = DokuSignature {
                    client_id: &self.keys.client_id,
                    request_id: header("request-id")?,
                    timestamp: header("request-timestamp")?,
                    target,
                    body: Some(raw),
                };
                let ours = header("client-id")? == self.keys.client_id;
                (ours && same(&signed.sign(&self.keys.secret), header("signature")?)).then(|| {
                    Notice {
                        reference: text(&body["order"]["invoice_number"]).unwrap_or_default(),
                        external_id: None,
                        proven: Some(read_doku(&body)),
                    }
                })
            }
        }
    }
}

const PENDING: Remote = Remote {
    state: State::Pending,
    amount: None,
};

struct DokuSignature<'a> {
    client_id: &'a str,
    request_id: &'a str,
    timestamp: &'a str,
    target: &'a str,
    body: Option<&'a [u8]>,
}

impl DokuSignature<'_> {
    fn sign(&self, secret: &str) -> String {
        let mut text = format!(
            "Client-Id:{}\nRequest-Id:{}\nRequest-Timestamp:{}\nRequest-Target:{}",
            self.client_id, self.request_id, self.timestamp, self.target
        );
        if let Some(body) = self.body {
            text.push_str("\nDigest:");
            text.push_str(&BASE64.encode(digest::digest(&digest::SHA256, body)));
        }
        let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
        format!(
            "HMACSHA256={}",
            BASE64.encode(hmac::sign(&key, text.as_bytes()))
        )
    }
}

/// Compares without telling through its timing how much of a guess was right.
fn same(expected: &str, given: &str) -> bool {
    let key = hmac::Key::new(hmac::HMAC_SHA256, b"edutren-compare");
    let tag = hmac::sign(&key, expected.as_bytes());
    hmac::verify(&key, given.trim().as_bytes(), tag.as_ref()).is_ok()
}

async fn answer(request: reqwest::RequestBuilder) -> Result<(StatusCode, Value), GatewayError> {
    let response = request
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|error| {
            tracing::warn!(error = %error.without_url(), "payment gateway tidak terjangkau");
            GatewayError::Unreachable
        })?;
    let status = response.status();
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        tracing::warn!(%status, "payment gateway menjawab dengan galat");
        return Err(GatewayError::Unreachable);
    }
    Ok((status, response.json().await.unwrap_or(Value::Null)))
}

fn is_denied(status: StatusCode, body: &Value) -> bool {
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
        || body["status_code"] == "401"
    {
        return true;
    }
    // DOKU reports a wrong Client ID or signature as an ordinary bad request.
    status == StatusCode::BAD_REQUEST && {
        let text = reason(body).to_lowercase();
        ["signature", "client id", "client-id", "client_id"]
            .iter()
            .any(|word| text.contains(word))
    }
}

fn refusal(status: StatusCode, body: &Value) -> GatewayError {
    if is_denied(status, body) {
        return GatewayError::Denied;
    }
    let reason = reason(body);
    GatewayError::Rejected(if reason.is_empty() {
        format!("permintaan ditolak (HTTP {})", status.as_u16())
    } else {
        reason
    })
}

/// The provider's own words, wherever it puts them.
fn reason(body: &Value) -> String {
    let parts: Vec<&str> = [
        &body["error_messages"],
        &body["message"],
        &body["error"]["message"],
        &body["error"]["code"],
    ]
    .into_iter()
    .flat_map(|value| match value {
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
        Value::String(text) => vec![text.as_str()],
        _ => Vec::new(),
    })
    .collect();
    clipped(&parts.join("; "), 300)
}

fn clipped(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

fn jakarta(time: DateTime<Utc>) -> DateTime<FixedOffset> {
    time.with_timezone(&FixedOffset::east_opt(7 * 3600).expect("WIB"))
}

/// Whole rupiah from `150000`, `150000.0`, or `"150000.00"`. Anything with sen is not ours.
fn whole(value: &Value) -> Option<i64> {
    let text = match value {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.trim().to_string(),
        _ => return None,
    };
    let (rupiah, sen) = text.split_once('.').unwrap_or((&text, ""));
    sen.bytes()
        .all(|digit| digit == b'0')
        .then(|| rupiah.parse().ok())
        .flatten()
}

fn read_midtrans(body: &Value) -> Remote {
    let state = match body["transaction_status"].as_str().unwrap_or_default() {
        "settlement" => State::Paid,
        // A card that still waits for a fraud review is not money yet.
        "capture" if body["fraud_status"] == "accept" => State::Paid,
        "expire" => State::Expired,
        "cancel" | "failure" => State::Failed,
        // A denied card can be tried again on the same page.
        _ => State::Pending,
    };
    Remote {
        state,
        amount: whole(&body["gross_amount"]),
    }
}

fn read_xendit(body: &Value) -> Remote {
    let state = match body["status"].as_str().unwrap_or_default() {
        "PAID" | "SETTLED" => State::Paid,
        "EXPIRED" => State::Expired,
        _ => State::Pending,
    };
    Remote {
        state,
        amount: whole(&body["paid_amount"]).or_else(|| whole(&body["amount"])),
    }
}

fn read_doku(body: &Value) -> Remote {
    let state = match body["transaction"]["status"].as_str().unwrap_or_default() {
        "SUCCESS" => State::Paid,
        // The payer may try again on the same page until it expires.
        "FAILED" => State::Pending,
        "EXPIRED" => State::Expired,
        _ => State::Pending,
    };
    Remote {
        state,
        amount: whole(&body["order"]["amount"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(provider: Provider) -> Account {
        Account {
            provider,
            live: false,
            keys: Keys {
                client_id: "BRN-1".into(),
                secret: "rahasia".into(),
                callback_token: "token-uji".into(),
            },
            base: None,
        }
    }

    #[test]
    fn midtrans_signs_the_amount_and_not_the_outcome() {
        let account = account(Provider::Midtrans);
        let signature = hex::encode(digest::digest(
            &digest::SHA512,
            b"EDU120050000.00rahasia".as_slice(),
        ));
        let notice = |signature: &str, amount: &str| {
            let raw = json!({ "order_id": "EDU1", "status_code": "200", "gross_amount": amount,
                              "signature_key": signature, "transaction_status": "settlement" })
            .to_string();
            account.read_notice(|_| None, "", raw.as_bytes())
        };
        let read = notice(&signature, "50000.00").expect("sah");
        assert_eq!(read.reference, "EDU1");
        assert!(read.proven.is_none(), "status harus ditanya ulang");
        assert!(notice(&signature, "1.00").is_none());
        assert!(notice("00", "50000.00").is_none());
    }

    #[test]
    fn xendit_needs_the_token_of_the_account() {
        let mut account = account(Provider::Xendit);
        let raw = br#"{"external_id":"EDU1","status":"PAID"}"#;
        let given =
            |token: &'static str| move |name: &str| (name == "x-callback-token").then_some(token);
        assert!(account.read_notice(given("token-uji"), "", raw).is_some());
        assert!(account.read_notice(given("lain"), "", raw).is_none());
        assert!(account.read_notice(|_| None, "", raw).is_none());
        account.keys.callback_token.clear();
        assert!(account.read_notice(given(""), "", raw).is_none());
    }

    #[test]
    fn doku_signs_the_path_and_the_raw_body() {
        let account = account(Provider::Doku);
        let raw = br#"{"order":{"invoice_number":"EDU1","amount":50000},"transaction":{"status":"SUCCESS"}}"#;
        let signature = DokuSignature {
            client_id: "BRN-1",
            request_id: "r1",
            timestamp: "2027-01-02T00:00:00Z",
            target: "/hook",
            body: Some(raw),
        }
        .sign("rahasia");
        let header = |name: &str| match name {
            "client-id" => Some("BRN-1"),
            "request-id" => Some("r1"),
            "request-timestamp" => Some("2027-01-02T00:00:00Z"),
            "signature" => Some(signature.as_str()),
            _ => None,
        };
        let read = account.read_notice(header, "/hook", raw).expect("sah");
        assert_eq!(
            read.proven,
            Some(Remote {
                state: State::Paid,
                amount: Some(50_000)
            })
        );
        assert!(account.read_notice(header, "/lain", raw).is_none());
        let changed = raw.to_vec();
        let changed = String::from_utf8(changed).unwrap().replace("50000", "1");
        assert!(
            account
                .read_notice(header, "/hook", changed.as_bytes())
                .is_none()
        );
    }

    #[test]
    fn a_get_to_doku_has_no_digest() {
        let signed = |body: Option<&'static [u8]>| {
            DokuSignature {
                client_id: "a",
                request_id: "b",
                timestamp: "c",
                target: "/d",
                body,
            }
            .sign("k")
        };
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"k");
        let text = b"Client-Id:a\nRequest-Id:b\nRequest-Timestamp:c\nRequest-Target:/d";
        assert_eq!(
            signed(None),
            format!("HMACSHA256={}", BASE64.encode(hmac::sign(&key, text)))
        );
        assert_ne!(signed(None), signed(Some(b"")));
    }

    #[test]
    fn outcomes_are_read_the_same_way_everywhere() {
        let paid = |amount| Remote {
            state: State::Paid,
            amount: Some(amount),
        };
        assert_eq!(
            read_midtrans(
                &json!({ "transaction_status": "settlement", "gross_amount": "50000.00" })
            ),
            paid(50_000)
        );
        let card = |fraud: &str| {
            read_midtrans(
                &json!({ "transaction_status": "capture", "fraud_status": fraud,
                                   "gross_amount": "1.00" }),
            )
            .state
        };
        assert_eq!(card("accept"), State::Paid);
        assert_eq!(card("challenge"), State::Pending);
        assert_eq!(
            read_xendit(&json!({ "status": "SETTLED", "amount": 7, "paid_amount": 50_000 })),
            paid(50_000)
        );
        assert_eq!(
            read_xendit(&json!({ "status": "EXPIRED" })).state,
            State::Expired
        );
        assert_eq!(
            read_doku(&json!({ "transaction": { "status": "FAILED" } })).state,
            State::Pending
        );
        assert_eq!(whole(&json!("50000.50")), None);
        assert_eq!(whole(&json!(50_000.0)), Some(50_000));
    }

    #[test]
    fn a_wrong_key_is_told_apart_from_a_refused_payment() {
        let denied =
            |status: u16, body: Value| is_denied(StatusCode::from_u16(status).unwrap(), &body);
        assert!(denied(401, Value::Null));
        assert!(denied(200, json!({ "status_code": "401" })));
        assert!(denied(
            400,
            json!({ "error": { "code": "invalid_signature", "message": "Invalid Header Signature" } })
        ));
        assert!(!denied(
            400,
            json!({ "error_messages": ["transaction_details.gross_amount is not valid"] })
        ));
        assert!(!denied(404, Value::Null));
    }
}

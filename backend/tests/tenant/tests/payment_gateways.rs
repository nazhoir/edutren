//! Midtrans, Xendit, and DOKU against a fake of all three on localhost: connecting them, choosing
//! the ways to pay, and what reaches the bill. Real database; skipped without `DATABASE_URL`.
mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, Method, Request, StatusCode, Uri},
    middleware::from_fn_with_state,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{ContextScopeType, JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use ring::{digest, hmac};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// One order at a provider: what was asked, and what became of it.
#[derive(Clone)]
struct Order {
    amount: i64,
    status: &'static str,
    asked: Value,
    notify_url: Option<String>,
}

type Fake = Arc<Mutex<HashMap<String, Order>>>;

const DOKU_SECRET: &str = "SK-good-secret";

fn doku_signature(client: &str, id: &str, time: &str, target: &str, body: &[u8]) -> String {
    let mut text = format!(
        "Client-Id:{client}\nRequest-Id:{id}\nRequest-Timestamp:{time}\nRequest-Target:{target}"
    );
    if !body.is_empty() {
        text += &format!(
            "\nDigest:{}",
            BASE64.encode(digest::digest(&digest::SHA256, body))
        );
    }
    let key = hmac::Key::new(hmac::HMAC_SHA256, DOKU_SECRET.as_bytes());
    format!(
        "HMACSHA256={}",
        BASE64.encode(hmac::sign(&key, text.as_bytes()))
    )
}

async fn provider(
    State(fake): State<Fake>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    let path = uri.path().to_string();
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let is_doku = matches!(parts.first(), Some(&"checkout" | &"orders"));
    let allowed = if is_doku {
        header("signature")
            == doku_signature(
                &header("client-id"),
                &header("request-id"),
                &header("request-timestamp"),
                &path,
                &body,
            )
    } else {
        let user = header("authorization")
            .strip_prefix("Basic ")
            .and_then(|text| BASE64.decode(text).ok())
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default();
        user.contains("good") && user.ends_with(':')
    };
    if !allowed {
        let status = if is_doku { 400 } else { 401 };
        return (
            StatusCode::from_u16(status).unwrap(),
            Json(json!({ "error": { "message": "Invalid Header Signature" } })),
        )
            .into_response();
    }
    let asked: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let mut orders = fake.lock().unwrap();
    let mut open = |reference: &Value, amount: &Value, notify_url: Option<String>| {
        orders.insert(
            reference.as_str().unwrap().to_string(),
            Order {
                amount: amount.as_i64().unwrap(),
                status: "PENDING",
                asked: asked.clone(),
                notify_url,
            },
        );
    };
    let missing = || StatusCode::NOT_FOUND.into_response();
    match (method.as_str(), parts.as_slice()) {
        ("POST", ["snap", "v1", "transactions"]) => {
            let order = &asked["transaction_details"];
            if order["gross_amount"].as_i64() < Some(1_000) {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error_messages": ["nominal terlalu kecil"] })),
                )
                    .into_response();
            }
            open(
                &order["order_id"],
                &order["gross_amount"],
                Some(header("x-override-notification")),
            );
            Json(json!({ "token": "t", "redirect_url": "https://midtrans.test/bayar" }))
                .into_response()
        }
        ("POST", ["v2", reference, "expire"]) => match orders.get_mut(*reference) {
            Some(order) => {
                order.status = "EXPIRED";
                Json(json!({ "status_code": "407" })).into_response()
            }
            None => missing(),
        },
        ("GET", ["v2", "invoices"]) => Json(json!([])).into_response(),
        ("POST", ["v2", "invoices"]) => {
            open(&asked["external_id"], &asked["amount"], None);
            let id = format!("x-{}", asked["external_id"].as_str().unwrap());
            Json(json!({ "id": id, "invoice_url": "https://xendit.test/bayar" })).into_response()
        }
        ("GET", ["v2", "invoices", id]) => match orders.get(id.trim_start_matches("x-")) {
            Some(order) => {
                Json(json!({ "status": order.status, "amount": order.amount })).into_response()
            }
            None => missing(),
        },
        ("POST", ["invoices", id, "expire!"]) => {
            let reference = id.trim_start_matches("x-");
            orders.get_mut(reference).expect("invoice").status = "EXPIRED";
            Json(json!({ "status": "EXPIRED" })).into_response()
        }
        ("GET", ["v2", reference, "status"]) => match orders.get(*reference) {
            Some(order) => Json(json!({
                "status_code": "200", "order_id": reference,
                "gross_amount": format!("{}.00", order.amount),
                "transaction_status": match order.status {
                    "PAID" => "settlement", "EXPIRED" => "expire", _ => "pending",
                },
            }))
            .into_response(),
            None => missing(),
        },
        ("POST", ["checkout", "v1", "payment"]) => {
            open(
                &asked["order"]["invoice_number"],
                &asked["order"]["amount"],
                asked["additional_info"]["override_notification_url"]
                    .as_str()
                    .map(str::to_string),
            );
            Json(json!({ "response": { "payment": { "url": "https://doku.test/bayar" } } }))
                .into_response()
        }
        ("GET", ["orders", "v1", "status", reference]) => match orders.get(*reference) {
            Some(order) => Json(json!({
                "order": { "invoice_number": reference, "amount": order.amount },
                "transaction": { "status": if order.status == "PAID" { "SUCCESS" } else { "PENDING" } },
            }))
            .into_response(),
            None => missing(),
        },
        _ => missing(),
    }
}

struct World {
    app: Router,
    state: AppState,
    fake: Fake,
    foundation: Uuid,
    schools: [Uuid; 2],
    pupil: Uuid,
    student: Uuid,
    treasurer: Uuid,
    guardian: Uuid,
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

impl World {
    /// A Foundation with two schools. The first has one pupil, whose guardian has an account.
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("uji payment gateway dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let fake = Fake::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = Router::new().fallback(provider).with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });

        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.revalidate_sessions = false;
        config.payment_api_base_url = Some(format!("http://{address}"));
        config.public_app_url = Some("https://sekolah.test".into());
        let state = AppState::new(pool, config);
        let app = Router::new()
            .nest("/invoicing", mod_invoicing::router())
            .nest("/portal/invoicing", mod_invoicing::portal_router())
            .nest("/api/v1/public", mod_invoicing::public_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let [foundation, pupil, student, treasurer, guardian, parent] =
            [(); 6].map(|()| Uuid::now_v7());
        let schools = [(); 2].map(|()| Uuid::now_v7());
        let tail = format!("{:010}", foundation.as_u128() % 10_000_000_000);
        let world = World {
            app,
            state,
            fake,
            foundation,
            schools,
            pupil,
            student,
            treasurer,
            guardian,
        };
        let school = schools[0];
        world
            .run(&format!(
                "INSERT INTO core_foundations (id, code, name) VALUES ('{foundation}', 'G{tail}', 'Yayasan')"
            ))
            .await;
        for (index, id) in schools.iter().enumerate() {
            world
                .run(&format!(
                    "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                     VALUES ('{id}', '{foundation}', 'MANAGED', 'FORMAL', 'G{index}{tail}', 'Sekolah {index}')"
                ))
                .await;
        }
        for (person, nik, name) in [(pupil, 1, "Siti"), (parent, 2, "Ibu Siti")] {
            world
                .run(&format!(
                    "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date)
                     VALUES ('{person}', '{school}', '{nik}00000{tail}', '{name}', '2012-01-01')"
                ))
                .await;
        }
        for sql in [
            format!(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                 VALUES ('{student}', 'INSTITUTION', '{school}', '100000{tail}', 'Siti', '2012-01-01', '{pupil}')"
            ),
            format!(
                "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
                 VALUES ('{parent}', '{pupil}')"
            ),
            format!(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ('{treasurer}', '{treasurer}@uji.test', 'Bendahara', 'x')"
            ),
            format!(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ('{guardian}', '{guardian}@uji.test', 'Ibu Siti', 'x', '{parent}')"
            ),
            format!(
                "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
                 VALUES (gen_random_uuid(), '{treasurer}', 'INSTITUTION', '{school}', 'TREASURER'),
                        (gen_random_uuid(), '{guardian}', 'INSTITUTION', '{school}', 'GUARDIAN')"
            ),
        ] {
            world.run(&sql).await;
        }
        Some(world)
    }

    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::query(sql)
                .execute(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn text(&self, sql: &str) -> Option<String> {
        tenant::scope(bypass(), async {
            sqlx::query_scalar::<_, Option<String>>(sql)
                .fetch_optional(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
                .flatten()
        })
        .await
    }

    /// `school`: `None` for the Foundation itself.
    fn token(&self, user: Uuid, school: Option<usize>, role: &str) -> String {
        let claims = JwtClaims {
            sub: user,
            ctx_type: Some(match school {
                Some(_) => ContextScopeType::Institution,
                None => ContextScopeType::Foundation,
            }),
            ctx_id: Some(school.map_or(self.foundation, |index| self.schools[index])),
            foundation_id: Some(self.foundation),
            institution_id: school.map(|index| self.schools[index]),
            role_code: Some(role.into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        let key = EncodingKey::from_secret(self.state.config.jwt_access_secret.as_bytes());
        encode(&Header::default(), &claims, &key).unwrap()
    }

    fn cashier(&self) -> String {
        self.token(self.treasurer, Some(0), "TREASURER")
    }

    fn family(&self) -> String {
        self.token(self.guardian, Some(0), "GUARDIAN")
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned())),
        )
    }

    async fn call(&self, token: &str, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        self.send(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {token}"))
                .body(body)
                .unwrap(),
        )
        .await
    }

    async fn ok(&self, token: &str, method: &str, uri: &str, body: Value) -> Value {
        let (status, reply) = self.call(token, method, uri, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, token: &str, method: &str, uri: &str, body: Value) -> String {
        let (status, reply) = self.call(token, method, uri, body).await;
        assert!(status.is_client_error(), "{method} {uri}: {status} {reply}");
        reply["error"]["code"].as_str().unwrap_or_default().into()
    }

    /// All three providers, one way to pay through each.
    async fn connect_all(&self, token: &str, mode: &str) {
        for (provider, body) in [
            ("midtrans", json!({ "secret": "Mid-server-good-1234" })),
            (
                "xendit",
                json!({ "secret": if mode == "LIVE" { "xnd_production_good" } else { "xnd_development_good" },
                        "callback_token": "token-xendit" }),
            ),
            (
                "doku",
                json!({ "secret": DOKU_SECRET, "client_id": "BRN-1" }),
            ),
        ] {
            let mut body = body;
            body["mode"] = json!(mode);
            self.ok(
                token,
                "PUT",
                &format!("/invoicing/gateways/{provider}"),
                body,
            )
            .await;
        }
        self.ok(
            token,
            "PUT",
            "/invoicing/online-channels",
            json!({ "channels": [
                { "method": "QRIS", "provider": "MIDTRANS" },
                { "method": "VA_BCA", "provider": "XENDIT" },
                { "method": "DANA", "provider": "DOKU" },
            ] }),
        )
        .await;
    }

    async fn bill(&self, total: i64) -> Uuid {
        let id = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO m_invoicing.mod_invoices
                 (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor, status, title)
             VALUES ('{id}', 'INSTITUTION', '{}', 'INV-{}', '{}', '{}', {total}, 'UNPAID', 'SPP Januari')",
            self.schools[0],
            &id.simple().to_string()[12..],
            self.student,
            self.pupil
        ))
        .await;
        id
    }

    async fn paid(&self, bill: Uuid) -> (i64, String) {
        let row = self
            .text(&format!(
                "SELECT paid_minor || ' ' || status FROM m_invoicing.mod_invoices WHERE id = '{bill}'"
            ))
            .await
            .unwrap();
        let (paid, status) = row.split_once(' ').unwrap();
        (paid.parse().unwrap(), status.into())
    }

    fn order(&self, charge: &Value) -> Order {
        self.fake.lock().unwrap()[charge["provider_ref"].as_str().unwrap()].clone()
    }

    fn set(&self, charge: &Value, status: &'static str) {
        self.fake
            .lock()
            .unwrap()
            .get_mut(charge["provider_ref"].as_str().unwrap())
            .unwrap()
            .status = status;
    }

    async fn hook(&self, provider: &str) -> String {
        let token = self
            .text(&format!(
                "SELECT hook_token FROM m_invoicing.mod_payment_gateways
                 WHERE scope_id IN ('{}', '{}') AND provider = '{provider}'",
                self.schools[0], self.foundation
            ))
            .await
            .unwrap();
        format!("/api/v1/public/payments/notifications/{token}")
    }

    /// What each provider sends, signed the way it signs.
    async fn notify(&self, provider: &str, charge: &Value, good: bool) -> (StatusCode, Value) {
        let uri = self.hook(provider).await;
        let reference = charge["provider_ref"].as_str().unwrap();
        let amount = charge["amount_minor"].as_i64().unwrap() / 100;
        let mut request = Request::builder()
            .method("POST")
            .uri(&uri)
            .header("content-type", "application/json");
        let body = match provider {
            "MIDTRANS" => {
                let gross = format!("{amount}.00");
                let key = if good { "Mid-server-good-1234" } else { "lain" };
                let signature = hex::encode(digest::digest(
                    &digest::SHA512,
                    format!("{reference}200{gross}{key}").as_bytes(),
                ));
                json!({ "order_id": reference, "status_code": "200", "gross_amount": gross,
                        "signature_key": signature, "transaction_status": "settlement" })
            }
            "XENDIT" => {
                let token = if good { "token-xendit" } else { "lain" };
                request = request.header("x-callback-token", token);
                json!({ "id": format!("x-{reference}"), "external_id": reference, "status": "PAID" })
            }
            _ => json!({ "order": { "invoice_number": reference, "amount": amount },
                         "transaction": { "status": "SUCCESS" } }),
        }
        .to_string();
        if provider == "DOKU" {
            let time = "2027-01-02T00:00:00Z";
            let target = if good { uri.as_str() } else { "/lain" };
            request = request
                .header("client-id", "BRN-1")
                .header("request-id", "r-1")
                .header("request-timestamp", time)
                .header(
                    "signature",
                    doku_signature("BRN-1", "r-1", time, target, body.as_bytes()),
                );
        }
        self.send(request.body(Body::from(body)).unwrap()).await
    }
}

#[tokio::test]
async fn a_school_connects_providers_and_picks_the_ways_to_pay() {
    let Some(w) = World::new().await else { return };
    let cashier = w.cashier();
    let family = w.family();
    let midtrans = "/invoicing/gateways/midtrans";
    let channels = "/invoicing/online-channels";
    let offered = "/portal/invoicing/online-channels";

    assert_eq!(w.ok(&family, "GET", offered, Value::Null).await, json!([]));
    let key = |secret: &str| json!({ "mode": "LIVE", "secret": secret });
    // Nothing is stored before the provider accepted the key.
    assert_eq!(
        w.refused(&cashier, "PUT", midtrans, key("Mid-server-wrong"))
            .await,
        "GATEWAY_KEY_REFUSED"
    );
    assert_eq!(
        w.refused(&cashier, "PUT", midtrans, key("SB-Mid-server-good"))
            .await,
        "KEY_INVALID"
    );
    assert_eq!(
        w.refused(&family, "PUT", midtrans, key("Mid-server-good-1234"))
            .await,
        "PERMISSION_DENIED"
    );
    let pick = |method: &str, provider: &str| json!({ "channels": [{ "method": method, "provider": provider }] });
    assert_eq!(
        w.refused(&cashier, "PUT", channels, pick("QRIS", "MIDTRANS"))
            .await,
        "INVALID_CHANNEL"
    );
    w.connect_all(&cashier, "LIVE").await;
    // OVO is not something Midtrans has.
    assert_eq!(
        w.refused(&cashier, "PUT", channels, pick("OVO", "MIDTRANS"))
            .await,
        "INVALID_CHANNEL"
    );

    let (_, reply) = w
        .call(&cashier, "GET", "/invoicing/gateways", Value::Null)
        .await;
    let text = reply.to_string();
    for secret in [
        "server-good",
        "production_good",
        DOKU_SECRET,
        "token-xendit",
    ] {
        assert!(!text.contains(secret), "kunci tidak boleh tampil: {text}");
    }
    let settings = &reply["data"];
    assert_eq!(
        settings["providers"][0]["connection"]["key_hint"],
        "••••1234"
    );
    assert_eq!(settings["channels"][0]["provider"], "MIDTRANS");
    let sealed = w
        .text(&format!(
            "SELECT string_agg(credentials_ciphertext, '') FROM m_invoicing.mod_payment_gateways
             WHERE scope_id = '{}'",
            w.schools[0]
        ))
        .await
        .unwrap();
    assert!(!sealed.contains("good"));

    let seen = w.ok(&family, "GET", offered, Value::Null).await;
    let methods: Vec<&str> = seen
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["method"].as_str().unwrap())
        .collect();
    assert_eq!(methods, ["QRIS", "VA_BCA", "DANA"]);

    // Switched off means gone for families, and refused when asked for anyway.
    w.ok(&cashier, "PUT", channels, pick("QRIS", "MIDTRANS"))
        .await;
    let bill = w.bill(5_000_000).await;
    let charge = format!("/portal/invoicing/{bill}/gateway-charge");
    assert_eq!(
        w.refused(&family, "POST", &charge, json!({ "method": "DANA" }))
            .await,
        "CHANNEL_UNAVAILABLE"
    );
    // A connection with a payment on it is not dropped by accident.
    w.ok(&family, "POST", &charge, json!({ "method": "QRIS" }))
        .await;
    let gone = "/invoicing/gateways/midtrans/disconnect";
    assert_eq!(
        w.refused(&cashier, "POST", gone, json!({})).await,
        "GATEWAY_PAYMENTS_OPEN"
    );
    w.ok(&cashier, "POST", gone, json!({ "force": true })).await;
    assert_eq!(w.ok(&family, "GET", offered, Value::Null).await, json!([]));
}

#[tokio::test]
async fn a_school_without_a_provider_uses_its_foundation() {
    let Some(w) = World::new().await else { return };
    let office = w.token(w.treasurer, None, "TREASURER");
    w.connect_all(&office, "LIVE").await;
    let family = w.family();
    let offered = "/portal/invoicing/online-channels";
    let seen = w.ok(&family, "GET", offered, Value::Null).await;
    assert_eq!(seen.as_array().map(Vec::len), Some(3));
    let settings = w
        .ok(&w.cashier(), "GET", "/invoicing/gateways", Value::Null)
        .await;
    assert_eq!(
        settings["from_foundation"].as_array().map(Vec::len),
        Some(3)
    );
    assert!(settings["providers"][0]["connection"].is_null());

    let bill = w.bill(5_000_000).await;
    let charge = w
        .ok(
            &family,
            "POST",
            &format!("/portal/invoicing/{bill}/gateway-charge"),
            json!({ "method": "DANA" }),
        )
        .await;
    let (status, reply) = w.notify("DOKU", &charge, true).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(w.paid(bill).await, (5_000_000, "PAID".into()));

    // Its own provider replaces all of them, and a sister school notices nothing.
    w.ok(
        &w.cashier(),
        "PUT",
        "/invoicing/gateways/midtrans",
        json!({ "mode": "LIVE", "secret": "Mid-server-good-1234" }),
    )
    .await;
    assert_eq!(w.ok(&family, "GET", offered, Value::Null).await, json!([]));
    let sister = w.token(w.treasurer, Some(1), "TREASURER");
    let seen = w
        .ok(&sister, "GET", "/invoicing/online-channels", Value::Null)
        .await;
    assert_eq!(seen.as_array().map(Vec::len), Some(3));
}

#[tokio::test]
async fn money_reaches_the_bill_once_and_only_when_it_is_real() {
    let Some(w) = World::new().await else { return };
    w.connect_all(&w.cashier(), "LIVE").await;
    let family = w.family();
    for (provider, method, channel) in [
        ("MIDTRANS", "QRIS", "QRIS"),
        ("XENDIT", "VA_BCA", "VA"),
        ("DOKU", "DANA", "EWALLET"),
    ] {
        let bill = w.bill(5_000_000).await;
        let charge = w
            .ok(
                &family,
                "POST",
                &format!("/portal/invoicing/{bill}/gateway-charge"),
                json!({ "method": method }),
            )
            .await;
        assert!(charge["payment_url"].as_str().unwrap().starts_with("https"));
        let order = w.order(&charge);
        assert_eq!(order.amount, 50_000, "{provider} menagih rupiah, bukan sen");
        let text = order.asked.to_string();
        assert!(
            text.contains("https://sekolah.test/guardian/invoices"),
            "{text}"
        );
        if provider != "XENDIT" {
            let hook = w.hook(provider).await;
            assert_eq!(
                order.notify_url,
                Some(format!("https://sekolah.test{hook}"))
            );
        }

        let (status, reply) = w.notify(provider, &charge, false).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{provider}: {reply}");
        if provider != "DOKU" {
            // These two sign less than the outcome, so the provider has the last word.
            let (status, _) = w.notify(provider, &charge, true).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(w.paid(bill).await.0, 0, "{provider} belum menerima uangnya");
        }
        w.set(&charge, "PAID");
        for _ in 0..2 {
            let (status, reply) = w.notify(provider, &charge, true).await;
            assert_eq!(status, StatusCode::OK, "{provider}: {reply}");
            assert_eq!(reply["data"]["status"], "PAID");
        }
        assert_eq!(w.paid(bill).await, (5_000_000, "PAID".into()));
        let payments = w
            .text(&format!(
                "SELECT string_agg(channel || (receipt_number IS NOT NULL), ',')
                 FROM m_invoicing.mod_invoice_payments WHERE invoice_id = '{bill}'"
            ))
            .await;
        assert_eq!(payments, Some(format!("{channel}true")));
    }
    let told = w
        .text(&format!(
            "SELECT COUNT(*)::text FROM core_notifications
             WHERE user_id = '{}' AND title LIKE 'Pembayaran % diterima'",
            w.guardian
        ))
        .await;
    assert_eq!(told.as_deref(), Some("3"));

    // The test button of a dashboard sends a payment nobody asked for.
    let strange = json!({ "provider_ref": "invoice_123", "amount_minor": 100 });
    let (status, reply) = w.notify("XENDIT", &strange, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reply["data"]["status"], "IGNORED");
}

#[tokio::test]
async fn another_way_to_pay_replaces_the_page_and_extra_money_is_reported() {
    let Some(w) = World::new().await else { return };
    let cashier = w.cashier();
    let family = w.family();
    w.connect_all(&cashier, "LIVE").await;
    let bill = w.bill(5_000_000).await;
    let uri = format!("/portal/invoicing/{bill}/gateway-charge");
    let ask = |method: &str| json!({ "method": method });

    let first = w.ok(&family, "POST", &uri, ask("VA_BCA")).await;
    let again = w.ok(&family, "POST", &uri, ask("VA_BCA")).await;
    assert_eq!(first["id"], again["id"], "halaman yang sama dibuka lagi");
    let second = w.ok(&family, "POST", &uri, ask("DANA")).await;
    assert_ne!(first["id"], second["id"]);
    assert_eq!(w.order(&first).status, "EXPIRED", "halaman lama ditutup");

    for (body, code) in [
        (
            json!({ "method": "QRIS", "amount_minor": 5_000_100 }),
            "INVALID_PAYMENT",
        ),
        (
            json!({ "method": "QRIS", "amount_minor": 1_000_050 }),
            "AMOUNT_NOT_WHOLE",
        ),
        // The provider's own refusal reaches the payer.
        (
            json!({ "method": "QRIS", "amount_minor": 10_000 }),
            "GATEWAY_REJECTED",
        ),
    ] {
        assert_eq!(w.refused(&family, "POST", &uri, body).await, code);
    }

    // DOKU cannot close its page, so both may be paid. The second one is not put on the bill.
    let third = w.ok(&family, "POST", &uri, ask("QRIS")).await;
    w.set(&third, "PAID");
    let check = format!("{uri}/check");
    let seen = w.ok(&family, "POST", &check, Value::Null).await;
    assert_eq!(seen["status"], "PAID", "{seen}");
    w.set(&second, "PAID");
    let one = format!(
        "/invoicing/online-payments/{}/check",
        second["id"].as_str().unwrap()
    );
    let extra = w.ok(&cashier, "POST", &one, Value::Null).await;
    assert_eq!(extra["status"], "UNAPPLIED");
    assert!(extra["note"].as_str().unwrap().contains("sudah lunas"));
    assert_eq!(w.paid(bill).await.0, 5_000_000);
    let told = w
        .text(&format!(
            "SELECT title FROM core_notifications
             WHERE scope_id = '{}' AND role_code = 'TREASURER' LIMIT 1",
            w.schools[0]
        ))
        .await;
    assert_eq!(told.as_deref(), Some("Uang masuk perlu diperiksa: Siti"));
    assert_eq!(
        w.refused(&family, "POST", &uri, ask("QRIS")).await,
        "INVOICE_NOT_PAYABLE"
    );
}

#[tokio::test]
async fn the_scheduled_check_finds_what_no_notification_told() {
    let Some(w) = World::new().await else { return };
    w.connect_all(&w.cashier(), "LIVE").await;
    let family = w.family();
    let mut charges = Vec::new();
    for method in ["QRIS", "VA_BCA", "DANA"] {
        let bill = w.bill(5_000_000).await;
        let uri = format!("/portal/invoicing/{bill}/gateway-charge");
        let charge = w
            .ok(&family, "POST", &uri, json!({ "method": method }))
            .await;
        charges.push((bill, charge));
    }
    let [(paid, first), (open, second), (over, third)] = &charges[..] else {
        unreachable!()
    };
    w.set(first, "PAID");
    for (charge, set) in [
        (first, "created_at = NOW() - INTERVAL '10 minutes'"),
        (second, "created_at = NOW() - INTERVAL '10 minutes'"),
        (
            third,
            "created_at = NOW() - INTERVAL '25 hours', expires_at = NOW() - INTERVAL '1 hour'",
        ),
    ] {
        w.run(&format!(
            "UPDATE m_invoicing.mod_invoice_payment_charges SET {set} WHERE id = {}",
            charge["id"].to_string().replace('"', "'")
        ))
        .await;
    }
    mod_invoicing::gateway::charges::follow_up(&w.state)
        .await
        .expect("pemeriksaan terjadwal");
    let status = async |bill: &Uuid| {
        w.text(&format!(
            "SELECT status FROM m_invoicing.mod_invoice_payment_charges WHERE invoice_id = '{bill}'"
        ))
        .await
        .unwrap()
    };
    assert_eq!(status(paid).await, "PAID");
    assert_eq!(w.paid(*paid).await.0, 5_000_000);
    assert_eq!(status(open).await, "PENDING");
    assert_eq!(status(over).await, "EXPIRED");
    // Money that comes in after all still counts.
    w.set(third, "PAID");
    let (code, _) = w.notify("DOKU", third, true).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(w.paid(*over).await.0, 5_000_000);
}

#[tokio::test]
async fn play_money_is_for_staff_only() {
    let Some(w) = World::new().await else { return };
    let cashier = w.cashier();
    w.connect_all(&cashier, "TEST").await;
    let family = w.family();
    let offered = "/portal/invoicing/online-channels";
    assert_eq!(w.ok(&family, "GET", offered, Value::Null).await, json!([]));
    let bill = w.bill(5_000_000).await;
    let ask = json!({ "method": "QRIS" });
    assert_eq!(
        w.refused(
            &family,
            "POST",
            &format!("/portal/invoicing/{bill}/gateway-charge"),
            ask.clone()
        )
        .await,
        "CHANNEL_UNAVAILABLE"
    );
    let uri = format!("/invoicing/{bill}/gateway-charge");
    let charge = w.ok(&cashier, "POST", &uri, ask).await;
    assert_eq!(charge["status"], "PENDING");
    assert_eq!(
        w.refused(
            &cashier,
            "POST",
            &format!("/invoicing/{bill}/pay"),
            json!({ "channel": "QRIS", "amount_minor": 5_000_000 })
        )
        .await,
        "CHANNEL_UNAVAILABLE",
        "pembayaran online tidak dicatat manual"
    );
    let strangers = w.token(w.treasurer, Some(1), "TREASURER");
    let check = format!(
        "/invoicing/online-payments/{}/check",
        charge["id"].as_str().unwrap()
    );
    assert_eq!(
        w.refused(&strangers, "POST", &check, Value::Null).await,
        "CHARGE_NOT_FOUND"
    );
}

//! "Lupa kata sandi" against a fake Edutren email service: the answer is always the same, the
//! link works once, the limits hold, SSO accounts are sent to their provider, and admins only
//! reset people they have authority over. Real database; skipped without `DATABASE_URL`.
mod common;

use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::from_fn_with_state,
    routing::post,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{ContextScopeType, JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Clone, Default)]
struct Mailbox {
    sent: Arc<Mutex<Vec<Value>>>,
    out_of_quota: Arc<Mutex<bool>>,
}

async fn receive(
    State(mailbox): State<Mailbox>,
    Json(mail): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if *mailbox.out_of_quota.lock().unwrap() {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "message": "Kuota habis." })),
        );
    }
    mailbox.sent.lock().unwrap().push(mail);
    (StatusCode::OK, Json(json!({ "ok": true })))
}

struct World {
    app: Router,
    pool: PgPool,
    state: AppState,
    mailbox: Mailbox,
    foundation: Uuid,
    school: Uuid,
    host: String,
    tag: String,
    /// Network of this test, so parallel tests do not share a limit.
    net: String,
}

impl World {
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("uji lupa kata sandi dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 8).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let mailbox = Mailbox::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let service = Router::new()
            .route("/v1/bridge/email/send", post(receive))
            .with_state(mailbox.clone());
        tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });

        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.public_app_url = Some("https://edutren.test/".into());
        config.license_activate_url = Some(format!("http://{addr}/v1/licenses/activate"));
        config.license_installation_id = Some("instalasi-uji".into());
        let state = AppState::new(pool.clone(), config);
        let app = Router::new()
            .nest("/api/v1/auth", edutren_identity::auth::router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let [foundation, school] = [(); 2].map(|()| Uuid::now_v7());
        let tag = school.simple().to_string()[20..].to_string();
        let world = Self {
            app,
            pool,
            state,
            mailbox,
            foundation,
            school,
            host: format!("{tag}.uji.test"),
            net: format!("10.{}.{}.", rand_byte(school, 14), rand_byte(school, 15)),
            tag: tag.clone(),
        };
        for sql in [
            format!(
                "INSERT INTO core_foundations (id, code, name, edutren_license_token)
                 VALUES ('{foundation}', 'R{tag}', 'Yayasan Reset', 'token-{tag}')"
            ),
            format!(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
                 VALUES ('{school}', '{foundation}', 'MANAGED', 'FORMAL', 'R{tag}', 'SMA Reset')"
            ),
            format!(
                "INSERT INTO core_domain_bindings
                     (id, scope_type, scope_id, target_type, hostname, verification_status)
                 VALUES ('{}', 'INSTITUTION', '{school}', 'WORKSPACE', '{tag}.uji.test', 'VERIFIED')",
                Uuid::now_v7()
            ),
        ] {
            world.run(&sql).await;
        }
        Some(world)
    }

    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::raw_sql(sql)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn one<T>(&self, sql: &str) -> T
    where
        T: Send + Unpin + for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
    {
        tenant::scope(bypass(), async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    fn email(&self, name: &str) -> String {
        format!("{name}-{}@uji.test", self.tag)
    }

    /// An account with one membership in the school (or the foundation).
    async fn account(&self, name: &str, scope: &str, role: &str) -> Uuid {
        let user = Uuid::now_v7();
        let hash = edutren_identity::auth::hash_password("Sandi-Lama-2026").unwrap();
        self.run(&format!(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ('{user}', '{}', '{name}', '{hash}')",
            self.email(name)
        ))
        .await;
        self.member(user, scope, role).await;
        user
    }

    async fn member(&self, user: Uuid, scope: &str, role: &str) {
        let (foundation, school) = if scope == "FOUNDATION" {
            (format!("'{}'", self.foundation), "NULL".to_string())
        } else {
            ("NULL".to_string(), format!("'{}'", self.school))
        };
        self.run(&format!(
            "INSERT INTO core_context_memberships
                 (id, user_id, scope_type, foundation_id, institution_id, role_code)
             VALUES ('{}', '{user}', '{scope}', {foundation}, {school}, '{role}')",
            Uuid::now_v7()
        ))
        .await;
    }

    async fn admin_token(&self, user: Uuid) -> String {
        let ctx: Uuid = self
            .one(&format!(
                "SELECT id FROM core_context_memberships WHERE user_id = '{user}'"
            ))
            .await;
        let claims = JwtClaims {
            sub: user,
            ctx_type: Some(ContextScopeType::Institution),
            ctx_id: Some(ctx),
            foundation_id: None,
            institution_id: Some(self.school),
            role_code: Some("INSTITUTION_ADMIN".into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.state.config.jwt_access_secret.as_bytes()),
        )
        .unwrap()
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Value,
        device: u8,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method(method)
            .uri(format!("/api/v1/auth{path}"))
            .header("content-type", "application/json");
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        let mut request = builder.body(Body::from(body.to_string())).unwrap();
        request.extensions_mut().insert(ConnectInfo(
            format!("{}{device}:40000", self.net)
                .parse::<std::net::SocketAddr>()
                .unwrap(),
        ));
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn forgot(&self, identifier: &str, device: u8) -> (StatusCode, Value) {
        self.call(
            "POST",
            "/password/forgot",
            None,
            json!({ "identifier": identifier, "host": self.host }),
            device,
        )
        .await
    }

    /// The emails to `to`; the service is called after the answer, so wait a little for it.
    async fn mails(&self, to: &str, expected: usize) -> Vec<Value> {
        let mut found = Vec::new();
        for _ in 0..40 {
            found = self
                .mailbox
                .sent
                .lock()
                .unwrap()
                .iter()
                .filter(|mail| mail["to"] == to)
                .cloned()
                .collect();
            if expected > 0 && found.len() >= expected {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert_eq!(found.len(), expected, "email ke {to}: {found:?}");
        found
    }

    async fn login(&self, email: &str, password: &str) -> StatusCode {
        self.call(
            "POST",
            "/login",
            None,
            json!({ "identifier": email, "password": password }),
            200,
        )
        .await
        .0
    }
}

fn rand_byte(id: Uuid, at: usize) -> u8 {
    id.as_bytes()[at]
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

/// The token in the link of an email, and the origin in front of it.
fn link(mail: &Value) -> (String, String) {
    let body = mail["body"].as_str().unwrap();
    let line = body
        .lines()
        .find(|line| line.contains("/reset-password/"))
        .unwrap_or_else(|| panic!("tanpa link: {body}"));
    let (origin, token) = line.split_once("/reset-password/").unwrap();
    (origin.to_string(), token.to_string())
}

#[tokio::test]
async fn the_link_works_once_and_ends_every_session() {
    let Some(w) = World::new().await else { return };
    let user = w.account("guru", "INSTITUTION", "TEACHER").await;
    let email = w.email("guru");
    assert_eq!(w.login(&email, "Sandi-Lama-2026").await, StatusCode::OK);

    let (status, known) = w.forgot(&email.to_uppercase(), 1).await;
    assert_eq!(status, StatusCode::OK);
    let (status, unknown) = w.forgot("tidak-ada@uji.test", 1).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(known["data"], unknown["data"], "jawaban harus sama");

    let mail = w.mails(&email, 1).await.remove(0);
    let (origin, token) = link(&mail);
    assert_eq!(origin, format!("https://{}", w.host));
    assert_eq!(mail["scope_id"], w.school.to_string());
    let stored: i64 = w
        .one(&format!(
            "SELECT count(*) FROM core_password_resets WHERE token_hash = '{token}'"
        ))
        .await;
    assert_eq!(stored, 0, "token hanya disimpan sebagai hash");

    let check = |token: String| {
        w.call(
            "POST",
            "/password/reset/check",
            None,
            json!({ "token": token }),
            1,
        )
    };
    assert_eq!(check(token.clone()).await.1["data"]["valid"], true);
    let reset = |password: &'static str| {
        w.call(
            "POST",
            "/password/reset",
            None,
            json!({ "token": token, "password": password }),
            1,
        )
    };
    // A refused password keeps the link usable.
    assert_eq!(reset("pendek").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(reset("Sandi-Baru-2026").await.0, StatusCode::OK);
    let (status, body) = reset("Sandi-Lain-2026").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "RESET_LINK_INVALID");
    assert_eq!(check(token.clone()).await.1["data"]["valid"], false);

    let open: i64 = w
        .one(&format!(
            "SELECT count(*) FROM core_refresh_tokens WHERE user_id = '{user}' AND revoked_at IS NULL"
        ))
        .await;
    assert_eq!(open, 0);
    assert_eq!(
        w.login(&email, "Sandi-Lama-2026").await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(w.login(&email, "Sandi-Baru-2026").await, StatusCode::OK);
    let audited: i64 = w
        .one(&format!(
            "SELECT count(*) FROM core_audit_logs WHERE entity_id = '{user}' AND action = 'PASSWORD_RESET'"
        ))
        .await;
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn an_expired_link_and_a_foreign_host_are_refused() {
    let Some(w) = World::new().await else { return };
    w.account("staf", "INSTITUTION", "STAFF").await;
    let email = w.email("staf");
    let (status, _) = w
        .call(
            "POST",
            "/password/forgot",
            None,
            json!({ "identifier": email, "host": "situs-palsu.test" }),
            1,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (origin, token) = link(&w.mails(&email, 1).await[0]);
    assert_eq!(origin, "https://edutren.test", "host asing tidak dipakai");
    w.run(&format!(
        "UPDATE core_password_resets SET expires_at = NOW() - INTERVAL '1 minute'
         WHERE user_id = (SELECT id FROM core_users WHERE email = '{email}')"
    ))
    .await;
    let (status, body) = w
        .call(
            "POST",
            "/password/reset",
            None,
            json!({ "token": token, "password": "Sandi-Baru-2026" }),
            1,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "RESET_LINK_INVALID");
}

#[tokio::test]
async fn three_links_per_account_and_five_requests_per_network() {
    let Some(w) = World::new().await else { return };
    w.account("wali", "GUARDIAN", "GUARDIAN").await;
    let email = w.email("wali");
    // Five requests from different networks: the answer stays the same, only three emails leave.
    for device in 1..=5 {
        assert_eq!(w.forgot(&email, device).await.0, StatusCode::OK);
    }
    w.mails(&email, 3).await;
    // Unknown accounts count against the network too.
    for _ in 0..5 {
        assert_eq!(w.forgot("siapa@uji.test", 9).await.0, StatusCode::OK);
    }
    let (status, body) = w.forgot("siapa@uji.test", 9).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "RESET_RATE_LIMITED");
    w.mails(&email, 3).await;
}

#[tokio::test]
async fn sso_accounts_are_sent_to_their_provider() {
    let Some(w) = World::new().await else { return };
    let user = w.account("sso", "INSTITUTION", "TEACHER").await;
    w.run(&format!(
        "UPDATE core_users SET sso_provider = 'GOOGLE' WHERE id = '{user}'"
    ))
    .await;
    let email = w.email("sso");
    assert_eq!(w.forgot(&email, 1).await.0, StatusCode::OK);
    let mail = w.mails(&email, 1).await.remove(0);
    let body = mail["body"].as_str().unwrap();
    assert!(body.contains("https://accounts.google.com/"), "{body}");
    assert!(!body.contains("/reset-password/"), "{body}");
}

#[tokio::test]
async fn admins_hear_about_an_email_that_did_not_leave() {
    let Some(w) = World::new().await else { return };
    let user = w.account("kuota", "INSTITUTION", "TEACHER").await;
    *w.mailbox.out_of_quota.lock().unwrap() = true;
    let (status, body) = w.forgot(&w.email("kuota"), 1).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.to_string().contains("uota"), "{body}");
    let sql = format!(
        "SELECT COALESCE(string_agg(role_code || '|' || link || '|' || body, ''), '')
         FROM core_notifications WHERE scope_id = '{}'",
        w.school
    );
    let mut note = String::new();
    for _ in 0..40 {
        note = w.one(&sql).await;
        if !note.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(
        note.starts_with(&format!("INSTITUTION_ADMIN|/users/{user}|kuota meminta")),
        "{note}"
    );
    assert!(note.contains("Kuota Layanan Email sedang habis."), "{note}");
}

#[tokio::test]
async fn an_admin_resets_people_of_the_school_but_not_above_it() {
    let Some(w) = World::new().await else { return };
    let admin = w.account("admin", "INSTITUTION", "INSTITUTION_ADMIN").await;
    let token = w.admin_token(admin).await;
    let parent = w.account("ortu", "GUARDIAN", "GUARDIAN").await;
    let head = w.account("ketua", "INSTITUTION", "TEACHER").await;
    w.member(head, "FOUNDATION", "FOUNDATION_ADMIN").await;

    let ask = |user: Uuid| {
        let (w, token) = (&w, token.clone());
        async move {
            w.call(
                "POST",
                &format!("/users/{user}/password-reset"),
                Some(&token),
                json!({}),
                1,
            )
            .await
        }
    };
    let (status, first) = ask(parent).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (_, second) = ask(parent).await;
    for (answer, expected) in [(&first, StatusCode::BAD_REQUEST), (&second, StatusCode::OK)] {
        let (status, _) = w
            .call(
                "POST",
                "/password/reset",
                None,
                json!({
                    "token": answer["data"]["reset_token"],
                    "password": "Sandi-Baru-2026",
                }),
                2,
            )
            .await;
        assert_eq!(status, expected, "hanya link terakhir yang berlaku");
    }
    assert_eq!(
        w.login(&w.email("ortu"), "Sandi-Baru-2026").await,
        StatusCode::OK
    );

    for (user, code) in [
        (head, "PASSWORD_RESET_HIGHER_ROLE"),
        (admin, "PASSWORD_RESET_SELF"),
        (Uuid::now_v7(), "MEMBERSHIP_NOT_FOUND"),
    ] {
        let (_, body) = ask(user).await;
        assert_eq!(body["error"]["code"], code, "{body}");
    }

    // Parents and students are listed only when asked for.
    for (query, listed) in [("", false), ("?portal=true", true)] {
        let (_, body) = w
            .call(
                "GET",
                &format!("/users{query}"),
                Some(&token),
                Value::Null,
                1,
            )
            .await;
        let row = body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["user_id"] == parent.to_string());
        assert_eq!(row.is_some(), listed);
        assert!(row.is_none_or(|row| row["is_portal"] == true));
    }
}

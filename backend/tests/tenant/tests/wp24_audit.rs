//! Every module write request that passes through `module_guard` is recorded in
//! `core_audit_logs` with the actor, IP, redacted payload, and after data.
//!
//! The full path: a real JWT → `tenant_scope` → the `AuthContext` extractor (account check in the
//! DB) → `module_guard` → the `mod-wallet` handler. The tests use a real database;
//! skipped when `DATABASE_URL` is unavailable.

mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::{Next, from_fn_with_state},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, JwtClaims, RouteAudience, module_guard, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::ModuleCode;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// (actor, entity_table, entity_id, action, after_state, ip_address)
type AuditTuple = (
    Option<Uuid>,
    String,
    Uuid,
    String,
    Option<Value>,
    Option<String>,
);

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji audit dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    // The test token is HMAC-signed; the sidecar public key path is not used here.
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    Some((state, pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest(
            "/wallet",
            mod_wallet::router().layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Wallet,
                        req,
                        next,
                    )
                },
            )),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, scope: Uuid) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope),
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
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji")
}

async fn post(app: &Router, token: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.7:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn setiap_tulis_modul_tercatat_audit_dengan_pelaku_ip_dan_sesudah() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (user, person) = tenant::scope(bypass(), async {
        common::insert_school(&pool, scope).await;
        let user = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Bendahara Uji', 'x')",
        )
        .bind(user)
        .bind(format!("audit-{}@example.test", user.simple()))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        // `cashless_card`: facet dompet pemilik rute `/wallet/{id}/pin`.
        for code in ["wallet", "cashless_card", "id_cards"] {
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                 VALUES ($1, 'INSTITUTION', $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(code)
            .execute(&pool)
            .await
            .expect("modul aktif");
        }
        let person = Uuid::now_v7();
        let nik = person.simple().to_string()[16..].to_string();
        for sql in [
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             SELECT $1, $2, 'Siswa Uji', '2010-01-01' WHERE $3::uuid IS NOT NULL",
            "INSERT INTO mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES (gen_random_uuid(), 'INSTITUTION', $3, $2, 'Siswa Uji', '2010-01-01', $1)",
        ] {
            sqlx::query(sql)
                .bind(person)
                .bind(&nik)
                .bind(scope)
                .execute(&pool)
                .await
                .expect("siswa uji");
        }
        (user, person)
    })
    .await;
    let app = app(&state);
    let token = token(&state, user, scope);

    let (status, created) = post(
        &app,
        &token,
        "/wallet",
        json!({ "person_id": person, "person_type": "STUDENT" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let wallet: Uuid = created["data"]["id"].as_str().unwrap().parse().unwrap();

    let (status, body) = post(
        &app,
        &token,
        &format!("/wallet/{wallet}/topup"),
        json!({ "amount_minor": 25_000 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = post(
        &app,
        &token,
        &format!("/wallet/{wallet}/pin"),
        json!({ "pin": "246810" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // A failed request (negative amount) produces no audit row.
    let (status, _) = post(
        &app,
        &token,
        &format!("/wallet/{wallet}/topup"),
        json!({ "amount_minor": -1 }),
    )
    .await;
    assert_ne!(status, StatusCode::OK);

    let rows: Vec<AuditTuple> = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT actor_user_id, entity_table, entity_id, action, after_state, ip_address
                 FROM core_audit_logs
                 WHERE institution_id = $1 AND entity_table = 'api:wallet'
                 ORDER BY id",
        )
        .bind(scope)
        .fetch_all(&pool),
    )
    .await
    .unwrap();
    assert_eq!(
        rows.len(),
        3,
        "create + topup + pin; yang gagal tidak dicatat"
    );
    for (actor, _, entity, action, after, ip) in &rows {
        assert_eq!(*actor, Some(user));
        assert_eq!(*entity, wallet);
        assert_eq!(action, "API_POST");
        assert_eq!(ip.as_deref(), Some("203.0.113.7"));
        assert!(after.is_some());
    }
    let topup = rows[1].4.as_ref().unwrap();
    assert_eq!(topup["path"], format!("/wallet/{wallet}/topup"));
    assert_eq!(topup["request"]["amount_minor"], 25_000);
    assert_eq!(topup["response"]["balance_minor"], 25_000);
    let pin = rows[2].4.as_ref().unwrap();
    assert_eq!(pin["request"]["pin"], "[REDACTED]");
    assert!(!pin.to_string().contains("246810"));

    // Pelaku mutasi saldo tercatat di transaksi dompet.
    let actors: Vec<Option<Uuid>> = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT actor_user_id FROM mod_wallet_transactions WHERE wallet_id = $1",
        )
        .bind(wallet)
        .fetch_all(&pool),
    )
    .await
    .unwrap();
    assert_eq!(actors, vec![Some(user)]);

    // Audit read endpoint: ADMIN sees their workspace's trail, keyset pagination.
    let auth = AuthContext::system(user, None, Some(scope));
    let mut admin = auth.clone();
    admin.role_code = Some("INSTITUTION_ADMIN".into());
    let page = tenant::scope(
        bypass(),
        edutren_core::write_audit::list_audit_logs(
            State(state.clone()),
            admin.clone(),
            axum::extract::Query(
                serde_json::from_value(json!({ "entity_table": "api:wallet", "limit": 2 }))
                    .unwrap(),
            ),
        ),
    )
    .await
    .expect("halaman audit pertama");
    assert_eq!(page.0.data.len(), 2);
    assert!(page.0.meta.has_more);
    let next = page.0.meta.next_cursor.unwrap();
    let page2 = tenant::scope(
        bypass(),
        edutren_core::write_audit::list_audit_logs(
            State(state.clone()),
            admin.clone(),
            axum::extract::Query(
                serde_json::from_value(
                    json!({ "entity_table": "api:wallet", "limit": 2, "cursor": next }),
                )
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("halaman audit kedua");
    assert_eq!(page2.0.data.len(), 1);
    assert!(!page2.0.meta.has_more);
    let mut teller = auth;
    teller.role_code = Some("CASHIER".into());
    let denied = tenant::scope(
        bypass(),
        edutren_core::write_audit::list_audit_logs(
            State(state.clone()),
            teller,
            axum::extract::Query(serde_json::from_value(json!({})).unwrap()),
        ),
    )
    .await;
    assert!(denied.is_err(), "kasir tidak membaca audit");

    // Monthly partitions exist for the following months.
    let partitions: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM pg_inherits
             WHERE inhparent = 'core_audit_logs'::regclass
               AND inhrelid::regclass::text LIKE 'core_audit_logs_2%'",
        )
        .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert!(partitions >= 3, "partisi bulanan: {partitions}");
}

//! Mobile bootstrap, per-brand feature policies, and OTA
//! channels. The tests use a real database; skipped without `DATABASE_URL`.
mod common;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
    routing::put,
};
use base64::Engine as _;
use edutren_core::apps;
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, load_brand_slug};
use edutren_core::mobile;
use edutren_core::registry::ScopeType;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn suffix() -> String {
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

struct Fixture {
    pool: PgPool,
    state: AppState,
    institution: Uuid,
    admin_token: String,
    teacher_token: String,
    brand: String,
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji mobile dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let institution = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Mobile')",
        )
        .bind(institution)
        .bind(format!("LMB-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");

    let brand = format!("merek-{}", suffix());
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_mobile_brand_configs
                 (id, scope_type, scope_id, brand_slug, app_display_name, primary_color_hex)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Edutren Uji', '#123456')",
        )
        .bind(Uuid::now_v7())
        .bind(institution)
        .bind(&brand)
        .execute(&pool),
    )
    .await
    .expect("merek uji");

    for module in ["wallet", "attendance", "id_cards", "invoicing"] {
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_workspace_modules
                     (id, scope_type, scope_id, module_code, is_enabled)
                 VALUES ($1, 'INSTITUTION', $2, $3, TRUE)",
            )
            .bind(Uuid::now_v7())
            .bind(institution)
            .bind(module)
            .execute(&pool),
        )
        .await
        .expect("modul uji");
    }

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);

    let mut tokens = Vec::new();
    for (index, role) in ["INSTITUTION_ADMIN", "TEACHER"].iter().enumerate() {
        let user = Uuid::now_v7();
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, $3, 'tidak-dipakai')",
            )
            .bind(user)
            .bind(format!("mobile{index}-{}@uji.local", suffix()))
            .bind(format!("Aktor Mobile {index}"))
            .execute(&pool),
        )
        .await
        .expect("pengguna uji");
        tokens.push(token(&state, user, institution, role));
    }

    Some(Fixture {
        pool,
        state,
        institution,
        admin_token: tokens.remove(0),
        teacher_token: tokens.remove(0),
        brand,
    })
}

fn token(state: &AppState, user: Uuid, institution: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution),
        role_code: Some(role.to_string()),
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

fn api(state: &AppState) -> Router {
    Router::new()
        .nest("/mobile", mobile::router())
        .with_state(state.clone())
}

async fn call_with(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
    extra: Option<(&str, &str)>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"));
    if let Some((name, value)) = extra {
        builder = builder.header(name, value);
    }
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body uji");
    (
        status,
        headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn call(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (status, _, body) = call_with(app, token, method, uri, body, None).await;
    (status, body)
}

fn feature<'a>(body: &'a Value, key: &str) -> &'a Value {
    body["data"]["features"]
        .as_array()
        .expect("daftar fitur")
        .iter()
        .find(|item| item["key"] == key)
        .unwrap_or_else(|| panic!("fitur {key} tidak ada: {body}"))
}

fn hidden<'a>(body: &'a Value, key: &str) -> Option<&'a Value> {
    body["data"]["hidden_screens"]
        .as_array()?
        .iter()
        .find(|item| item["key"] == key)
}

fn bootstrap_uri(brand: &str, app_version: &str) -> String {
    format!(
        "/mobile/bootstrap?app_version={app_version}&platform=android&brand={brand}&capabilities=location,camera&install_id=perangkat-uji"
    )
}

#[tokio::test]
async fn bootstrap_memfilter_fitur_dan_kebijakan_merek() {
    let Some(fixture) = fixture().await else {
        return;
    };
    let app = api(&fixture.state);
    let other_brand = format!("lain-{}", suffix());

    // Baseline: installed module → screen shown; missing capabilities and modules
    // are reported with a reason that can be shown to the user.
    let (status, body) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "bootstrap: {body}");
    assert!(
        feature(&body, "wallet")["enabled"]
            .as_bool()
            .unwrap_or(false)
    );
    assert!(
        feature(&body, "absen")["enabled"]
            .as_bool()
            .unwrap_or(false)
    );
    assert!(
        !feature(&body, "ecard.tap")["enabled"]
            .as_bool()
            .unwrap_or(true),
        "kapabilitas NFC tidak dilaporkan"
    );
    assert_eq!(feature(&body, "ecard.tap")["reason"], "CAPABILITY_MISSING");
    assert_eq!(
        hidden(&body, "operasional").unwrap()["reason"],
        "MODULE_NOT_INSTALLED"
    );
    assert_eq!(body["data"]["brand"]["primary_color"], "#123456");
    assert!(body["data"]["manifest"]["payload"].is_string());

    // The superadmin/admin turns off a feature for just one brand.
    let (status, policy) = call(
        &app,
        &fixture.admin_token,
        "PUT",
        "/mobile/feature-policies",
        Some(serde_json::json!({
            "brand_slug": fixture.brand,
            "feature_code": "wallet",
            "enabled": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "simpan kebijakan: {policy}");

    let (_, disabled) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
    )
    .await;
    assert!(!feature(&disabled, "wallet")["enabled"].as_bool().unwrap());
    assert_eq!(feature(&disabled, "wallet")["reason"], "FEATURE_DISABLED");
    assert!(hidden(&disabled, "wallet").is_some());

    // Other brands in the same institution are not affected.
    let (_, other) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&other_brand, "1.0.0"),
        None,
    )
    .await;
    assert!(feature(&other, "wallet")["enabled"].as_bool().unwrap());

    // A 0% rollout hides the feature for all devices, then it is pulled back.
    let (status, replaced) = call(
        &app,
        &fixture.admin_token,
        "PUT",
        "/mobile/feature-policies",
        Some(serde_json::json!({
            "brand_slug": fixture.brand,
            "feature_code": "wallet",
            "enabled": true,
            "rollout_percent": 0,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let policy_id = replaced["data"]["id"].as_str().expect("id kebijakan baru");
    let (_, rollout) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
    )
    .await;
    assert_eq!(feature(&rollout, "wallet")["reason"], "ROLLOUT");

    let (status, _) = call(
        &app,
        &fixture.admin_token,
        "DELETE",
        &format!("/mobile/feature-policies/{policy_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "kebijakan ditarik");
    let (_, restored) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
    )
    .await;
    assert!(feature(&restored, "wallet")["enabled"].as_bool().unwrap());

    // Teachers may not change the app policy.
    let (status, _) = call(
        &app,
        &fixture.teacher_token,
        "PUT",
        "/mobile/feature-policies",
        Some(serde_json::json!({
            "feature_code": "wallet",
            "enabled": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // An audit trail is stored for every policy change.
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_audit_logs
         WHERE institution_id = $1 AND entity_table = 'core_mobile_feature_policies'",
    )
    .bind(fixture.institution)
    .fetch_one(&fixture.pool)
    .await
    .expect("audit kebijakan");
    assert_eq!(audited, 3, "dua simpan + satu tarik");
}

#[tokio::test]
async fn kanal_ota_rollout_dan_versi_minimum() {
    let Some(fixture) = fixture().await else {
        return;
    };
    let app = api(&fixture.state);

    let (status, channel) = call(
        &app,
        &fixture.admin_token,
        "PUT",
        "/mobile/ota-channels",
        Some(serde_json::json!({
            "brand_slug": fixture.brand,
            "platform": "android",
            "channel": "production",
            "runtime_version": "1.0.0",
            "min_app_version": "2.0.0",
            "rollout_percent": 100,
            "is_active": true,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "kanal OTA: {channel}");

    // Old apps must update.
    let (_, old) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.5.0"),
        None,
    )
    .await;
    assert_eq!(old["data"]["update"]["required"], true);
    assert_eq!(old["data"]["update"]["available"], true);
    assert_eq!(old["data"]["update"]["runtime_version"], "1.0.0");

    let (_, fresh) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "3.0.0"),
        None,
    )
    .await;
    assert_eq!(fresh["data"]["update"]["required"], false);

    // A 10% rollout and pulling it back.
    let (status, _) = call(
        &app,
        &fixture.admin_token,
        "PUT",
        "/mobile/ota-channels",
        Some(serde_json::json!({
            "brand_slug": fixture.brand,
            "platform": "android",
            "channel": "production",
            "runtime_version": "1.0.1",
            "rollout_percent": 10,
            "is_active": true,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, pulled) = call(
        &app,
        &fixture.admin_token,
        "PUT",
        "/mobile/ota-channels",
        Some(serde_json::json!({
            "brand_slug": fixture.brand,
            "platform": "android",
            "channel": "production",
            "runtime_version": "1.0.1",
            "rollout_percent": 10,
            "is_active": false,
        })),
    )
    .await;
    assert_eq!(pulled["data"]["is_active"], false);
    let (_, rolled_back) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "3.0.0"),
        None,
    )
    .await;
    assert_eq!(rolled_back["data"]["update"]["available"], false);

    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_audit_logs
         WHERE institution_id = $1 AND entity_table = 'core_mobile_ota_channels'",
    )
    .bind(fixture.institution)
    .fetch_one(&fixture.pool)
    .await
    .expect("audit OTA");
    assert_eq!(audited, 3, "tiga simpan kanal");
}

#[tokio::test]
async fn manifest_ditandatangani_bila_kunci_tersedia() {
    let Some(fixture) = fixture().await else {
        return;
    };
    let (key, kid) = edutren_core::sso::generate_signing_key().expect("kunci uji");
    let mut config = fixture.state.config.clone();
    config.sso_signing_key = Some(key);
    config.sso_key_id = Some(kid.clone());
    let state = AppState::new(fixture.pool.clone(), config);
    let app = api(&state);

    let (status, body) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "bootstrap bertanda tangan: {body}");
    assert_eq!(body["data"]["manifest"]["alg"], "EdDSA");
    assert_eq!(body["data"]["manifest"]["kid"], kid);
    let jws = body["data"]["manifest"]["signature"]
        .as_str()
        .expect("tanda tangan JWS");
    assert_eq!(jws.split('.').count(), 3, "JWS compact tiga bagian");
    let payload = body["data"]["manifest"]["payload"]
        .as_str()
        .expect("payload");
    let expected = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload);
    assert_eq!(jws.split('.').nth(1), Some(expected.as_str()));

    // The manifest holds SDUI screen definitions, including the new
    // `my_invoices` screen that only appears because it was added to the server manifest.
    let parsed: Value = serde_json::from_str(payload).expect("payload manifest JSON");
    assert_eq!(parsed["renderer_version"], 1);
    assert_eq!(parsed["ttl_seconds"], 300);
    let screens = parsed["screens"].as_array().expect("layar manifest");
    let invoices = screens
        .iter()
        .find(|screen| screen["key"] == "my_invoices")
        .expect("layar my_invoices");
    assert_eq!(invoices["renderer"], "sdui");
    assert_eq!(invoices["loads"][0]["path"], "/portal/invoicing");
    assert!(
        screens
            .iter()
            .any(|screen| screen["key"] == "wallet" && screen["renderer"] == "sdui")
    );
    assert!(
        screens
            .iter()
            .any(|screen| screen["key"] == "ecard" && screen["renderer"] == "native")
    );

    // ETag + 304 for an unchanged manifest.
    let (status, headers, first) = call_with(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "bootstrap ber-ETag: {first}");
    let etag = headers
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .expect("ETag bootstrap");
    assert!(etag.starts_with('"') && etag.ends_with('"'));
    assert!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("max-age=300"))
    );
    let (status, _, body) = call_with(
        &app,
        &fixture.admin_token,
        "GET",
        &bootstrap_uri(&fixture.brand, "1.0.0"),
        None,
        Some(("if-none-match", etag)),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_MODIFIED,
        "manifest tidak berubah: {body}"
    );

    // Renderer version negotiation: unknown versions are rejected.
    let (status, body) = call(
        &app,
        &fixture.admin_token,
        "GET",
        &format!(
            "{}&renderer_version=2",
            bootstrap_uri(&fixture.brand, "1.0.0")
        ),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "renderer tak dikenal: {body}"
    );
    assert_eq!(body["error"]["code"], "RENDERER_UNSUPPORTED");
}

/// F1.08: a brand changed through the endpoint takes effect on the next read
/// immediately, without waiting for the cache TTL.
#[tokio::test]
async fn merek_baru_berlaku_tanpa_menunggu_ttl() {
    let Some(fixture) = fixture().await else {
        return;
    };
    let before = load_brand_slug(&fixture.state, ScopeType::Institution, fixture.institution)
        .await
        .expect("baca merek awal");
    assert_eq!(before.as_deref(), Some(fixture.brand.as_str()));

    let app = Router::new()
        .route(
            "/api/v1/settings/mobile-branding",
            put(apps::update_mobile_branding),
        )
        .with_state(fixture.state.clone());
    let new_brand = format!("baru-{}", suffix());
    let (status, _, body) = call_with(
        &app,
        &fixture.admin_token,
        "PUT",
        "/api/v1/settings/mobile-branding",
        Some(json!({
            "brand_slug": new_brand,
            "app_display_name": "Edutren Baru"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ubah merek: {body}");

    let after = load_brand_slug(&fixture.state, ScopeType::Institution, fixture.institution)
        .await
        .expect("baca merek setelah ubah");
    assert_eq!(after.as_deref(), Some(new_brand.as_str()));
}

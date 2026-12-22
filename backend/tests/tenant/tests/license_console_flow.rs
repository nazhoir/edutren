//! Tests the Edutren console license flow (`api.edutren.com`) against a local fake console.
//!
//! Contract: `edutren-website/docs/LICENSE-API.md`. What is tested:
//! - a `v4.public` token is verified offline, then activation sends an `installation_id`
//!   that is created once and stored; the organization name and type are taken from `entity`;
//! - an institution token is rejected when creating a Foundation (`LICENSE_ORG_TYPE_MISMATCH`);
//! - an institution under a Foundation needs only its unique code: the rest comes from the
//!   dashboard, and an unknown code or a non-admin caller is rejected;
//! - the heartbeat stores the status, `lock_after`, development mode, and package entitlements, then
//!   replaces the extended token (`new_token`) in the workspace.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    extract::{Path, State, State as AxumState},
    http::StatusCode,
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::org::{
    CreateInstitutionRequest, create_institution, foundation_license_institutions,
    workspace_options,
};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// A heartbeat reports every token in the shared database, so two tests must not send one
/// at the same time: each would store the answer of the other's fake console.
static HEARTBEAT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const IMPLICIT: &[u8] = b"edutren-license-v1";

fn keypair() -> Ed25519KeyPair {
    // Fixed test seed; never a production key.
    Ed25519KeyPair::from_seed_unchecked(&[21u8; 32]).unwrap()
}

fn pae(pieces: &[&[u8]]) -> Vec<u8> {
    let mut out = (pieces.len() as u64).to_le_bytes().to_vec();
    for piece in pieces {
        out.extend_from_slice(&(piece.len() as u64).to_le_bytes());
        out.extend_from_slice(piece);
    }
    out
}

fn console_token(jti: &str, env: Option<&str>) -> String {
    let mut claims = json!({
        "iss": "https://api.edutren.com",
        "sub": format!("tok-{jti}"),
        "aud": "edutren-license",
        "jti": jti,
        "iat": "2026-01-01T00:00:00Z",
        "nbf": "2026-01-01T00:00:00Z",
        "exp": "2099-01-01T00:00:00Z",
        "ent": "ent-uji",
        "ver": 1
    });
    if let Some(env) = env {
        claims["env"] = json!(env);
    }
    let payload = serde_json::to_vec(&claims).unwrap();
    let footer = br#"{"kid":"k4.pid.uji"}"#;
    let signature = keypair().sign(&pae(&[b"v4.public.", &payload, footer, IMPLICIT]));
    let mut body = payload;
    body.extend_from_slice(signature.as_ref());
    format!(
        "v4.public.{}.{}",
        URL_SAFE_NO_PAD.encode(body),
        URL_SAFE_NO_PAD.encode(footer)
    )
}

#[derive(Clone, Default)]
struct FakeConsole {
    /// `(path, body)` of each request.
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    /// `entity.kind` the fake console answers with.
    kind: Arc<Mutex<String>>,
    /// Token the heartbeat answers as `new_token`.
    renewed: Arc<Mutex<Option<String>>>,
    /// Institutions registered under the Foundation.
    institutions: Arc<Mutex<Vec<Value>>>,
    /// Token and its `entity.brand`; other tokens are answered without a brand.
    brand: Arc<Mutex<Option<(String, Value)>>>,
    /// Images served at `/v1/brand-images/{sha256}`.
    images: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

fn answer(console: &FakeConsole) -> Value {
    let kind = console.kind.lock().unwrap().clone();
    json!({
        "status": "active",
        "token_id": "tok-uji",
        "environment": "development",
        "development": { "label": "Laptop uji", "local_only": true },
        "entity": { "id": "ent-uji", "kind": kind, "name": "Lembaga Uji Coba Edutren", "parent": null },
        "account_owner": { "name": "Uji", "email": "uji@edutren.test" },
        "entitlements": { "managed": { "active": true, "quota": 400 }, "addon_modules": [] },
        "sso": { "issuer": "https://api.edutren.com", "client_id": null, "available": false },
        "license": { "valid_until": "2099-01-01T00:00:00Z", "heartbeat_interval_seconds": 86400,
                     "warn_after_hours": 72, "lock_after_hours": 168 },
        "lock_after": "2099-01-08T00:00:00Z",
        "server_time": "2026-12-21T00:00:00Z"
    })
}

async fn activate(
    AxumState(console): AxumState<FakeConsole>,
    Json(body): Json<Value>,
) -> Json<Value> {
    console
        .calls
        .lock()
        .unwrap()
        .push(("activate".to_string(), body));
    Json(answer(&console))
}

async fn heartbeat(
    AxumState(console): AxumState<FakeConsole>,
    Json(body): Json<Value>,
) -> Json<Value> {
    console
        .calls
        .lock()
        .unwrap()
        .push(("heartbeat".to_string(), body.clone()));
    let token = body["token"].as_str().unwrap_or_default();
    let mut value = answer(&console);
    value["entity"]["institutions"] = json!(*console.institutions.lock().unwrap());
    if let Some((_, brand)) = console
        .brand
        .lock()
        .unwrap()
        .as_ref()
        .filter(|b| b.0 == token)
    {
        value["entity"]["brand"] = brand.clone();
    }
    value["changed_ip"] = json!(false);
    if let Some(token) = console.renewed.lock().unwrap().clone() {
        value["new_token"] = json!(token);
    }
    value["update"] = json!({ "latest_version": "9.0.0", "outdated": true, "required": false });
    Json(value)
}

/// `POST /v1/licenses/inspect`: the Foundation with its registered institutions.
async fn inspect(
    AxumState(console): AxumState<FakeConsole>,
    Json(body): Json<Value>,
) -> Json<Value> {
    console
        .calls
        .lock()
        .unwrap()
        .push(("inspect".to_string(), body));
    let mut value = answer(&console);
    value["entity"]["institutions"] = json!(*console.institutions.lock().unwrap());
    Json(value)
}

async fn brand_image(
    AxumState(console): AxumState<FakeConsole>,
    Path(sha256): Path<String>,
) -> Result<Vec<u8>, StatusCode> {
    let images = console.images.lock().unwrap();
    images.get(&sha256).cloned().ok_or(StatusCode::NOT_FOUND)
}

async fn start_console() -> (FakeConsole, String) {
    let console = FakeConsole::default();
    *console.kind.lock().unwrap() = "foundation".to_string();
    let app = Router::new()
        .route("/v1/licenses/activate", post(activate))
        .route("/v1/licenses/heartbeat", post(heartbeat))
        .route("/v1/licenses/inspect", post(inspect))
        .route("/v1/brand-images/{sha256}", get(brand_image))
        .with_state(console.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (console, format!("http://{addr}/v1/licenses/activate"))
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup(activate_url: &str) -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji lisensi console dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.license_public_key = Some(format!(
        "k4.public.{}",
        URL_SAFE_NO_PAD.encode(keypair().public_key().as_ref())
    ));
    config.license_activate_url = Some(activate_url.to_string());
    config.license_installation_id = None;
    config.public_app_url = Some("http://localhost:3096".to_string());
    Some((AppState::new(pool.clone(), config), pool))
}

#[tokio::test]
async fn aktivasi_console_mengisi_organisasi_dan_menolak_jenis_salah() {
    let (console, activate_url) = start_console().await;
    let Some((state, _pool)) = setup(&activate_url).await else {
        return;
    };
    let token = console_token(&Uuid::now_v7().to_string(), Some("development"));
    let now = chrono::Utc::now();

    let mut claims = edutren_core::license::verify_for_creation(&state.config, &token, now)
        .expect("token console sah")
        .expect("klaim ada saat kunci diisi");
    assert!(
        claims.org_name.is_empty(),
        "nama organisasi tidak ada di token"
    );

    let client = edutren_core::license::activation_client().unwrap();
    let activation = edutren_core::license::claim_activation_for(&state, &client, &token)
        .await
        .expect("aktivasi berhasil");
    edutren_core::license::apply_activation(&mut claims, &activation, "FOUNDATION", "Nama Isian")
        .expect("token yayasan cocok untuk membuat Yayasan");
    assert_eq!(claims.org_type, "FOUNDATION");
    assert_eq!(claims.org_name, "Lembaga Uji Coba Edutren");
    let report = activation
        .console
        .as_ref()
        .expect("jawaban console tersimpan");
    assert!(report.is_development());

    // installation_id is created once and then reused.
    let first_id = {
        let calls = console.calls.lock().unwrap();
        let (path, body) = calls.last().unwrap();
        assert_eq!(path, "activate");
        assert_eq!(body["domain"], "localhost:3096");
        assert!(body["app_version"].is_string());
        body["installation_id"].as_str().unwrap().to_string()
    };
    assert!(first_id.len() >= 8);
    edutren_core::license::claim_activation_for(&state, &client, &token)
        .await
        .unwrap();
    let second_id = console.calls.lock().unwrap().last().unwrap().1["installation_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(first_id, second_id, "installation_id stabil");

    // An institution token may not create a Foundation.
    *console.kind.lock().unwrap() = "institution".to_string();
    let activation = edutren_core::license::claim_activation_for(&state, &client, &token)
        .await
        .unwrap();
    let mut claims = edutren_core::license::verify_for_creation(&state.config, &token, now)
        .unwrap()
        .unwrap();
    let err = edutren_core::license::apply_activation(&mut claims, &activation, "FOUNDATION", "x")
        .expect_err("jenis salah ditolak");
    assert!(
        format!("{err:?}").contains("LICENSE_ORG_TYPE_MISMATCH"),
        "{err:?}"
    );
    edutren_core::license::apply_activation(&mut claims, &activation, "INSTITUTION", "x")
        .expect("token lembaga cocok untuk lembaga mandiri");
}

/// Token, status, environment, lock_after, entitlements present, update notice.
type StoredRow = (
    String,
    String,
    Option<String>,
    Option<chrono::DateTime<chrono::Utc>>,
    bool,
    Option<Value>,
);

#[tokio::test]
async fn heartbeat_menyimpan_status_dan_mengganti_token_perpanjangan() {
    let _guard = HEARTBEAT.lock().await;
    let (console, activate_url) = start_console().await;
    let Some((state, pool)) = setup(&activate_url).await else {
        return;
    };
    let token = console_token(&Uuid::now_v7().to_string(), None);
    let renewed = console_token(&Uuid::now_v7().to_string(), None);
    *console.renewed.lock().unwrap() = Some(renewed.clone());
    let foundation = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name, edutren_license_token)
             VALUES ($1, $2, 'Yayasan Uji Heartbeat', $3)",
        )
        .bind(foundation)
        .bind(format!("HB{}", &foundation.simple().to_string()[..10]))
        .bind(&token)
        .execute(&pool)
        .await
        .unwrap();
    })
    .await;

    let updated = edutren_core::license::console_heartbeat(&state, chrono::Utc::now())
        .await
        .expect("heartbeat berjalan");
    assert!(updated >= 1);
    {
        let calls = console.calls.lock().unwrap();
        let (path, body) = calls
            .iter()
            .find(|(_, body)| body["token"] == json!(token))
            .expect("heartbeat untuk token uji");
        assert_eq!(path, "heartbeat");
        assert!(
            body["stats"]["total_users"].is_i64(),
            "stats dikirim: {body}"
        );
    }

    let (stored_token, status, environment, lock_after, has_entitlements, update): StoredRow =
        tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT f.edutren_license_token, s.status, s.environment, s.lock_after,
                    s.entitlements IS NOT NULL, s.update_info
             FROM core_foundations f
             JOIN core_license_status s ON s.token_hash = encode(sha256(convert_to(f.edutren_license_token, 'UTF8')), 'hex')
             WHERE f.id = $1",
        )
        .bind(foundation)
        .fetch_one(&pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!(
        stored_token, renewed,
        "token perpanjangan menggantikan token lama"
    );
    assert_eq!(status, "VALID");
    assert_eq!(environment.as_deref(), Some("development"));
    assert!(lock_after.is_some());
    assert!(has_entitlements);
    assert_eq!(update.unwrap()["latest_version"], "9.0.0");

    // Summary for the admin: development mode, update available, not locked yet.
    let items = edutren_core::license::status_items(&pool, chrono::Utc::now())
        .await
        .unwrap();
    let item = items
        .iter()
        .find(|item| item.org_name.as_deref() == Some("Lembaga Uji Coba Edutren"))
        .expect("status token uji tampil");
    assert!(item.development);
    assert!(!item.locked && !item.report_overdue && !item.last_report_failed);
    assert_eq!(item.latest_version.as_deref(), Some("9.0.0"));
    assert!(item.update_outdated && !item.update_required);

    tenant::scope(bypass(), async {
        let _ = sqlx::query("DELETE FROM core_foundations WHERE id = $1")
            .bind(foundation)
            .execute(&pool)
            .await;
        for value in [&token, &renewed] {
            let _ = sqlx::query("DELETE FROM core_license_status WHERE token_hash = $1")
                .bind(edutren_core::license::token_hash(value))
                .execute(&pool)
                .await;
        }
    })
    .await;
}

/// Concurrent first activations must get the same `installation_id`.
#[tokio::test]
async fn installation_id_sama_saat_aktivasi_bersamaan() {
    let Some((_, pool)) = setup("http://127.0.0.1:9/activate").await else {
        return;
    };
    let mut handles = Vec::new();
    for _ in 0..8 {
        let pool = pool.clone();
        handles.push(tokio::spawn(async move {
            edutren_core::license_console::installation_id(&pool, None).await
        }));
    }
    let mut ids = Vec::new();
    for handle in handles {
        ids.push(handle.await.expect("tugas uji").expect("installation_id"));
    }
    ids.dedup();
    assert_eq!(ids.len(), 1, "installation_id berbeda: {ids:?}");
}

fn foundation_auth(user: Uuid, foundation: Uuid, ctx: ContextScopeType) -> AuthContext {
    AuthContext {
        user_id: user,
        ctx_type: Some(ctx),
        ctx_id: Some(foundation),
        foundation_id: Some(foundation),
        institution_id: None,
        role_code: Some("FOUNDATION_ADMIN".into()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn code_only(code: &str) -> Json<CreateInstitutionRequest> {
    Json(serde_json::from_value(json!({ "code": code })).expect("kode saja sudah cukup"))
}

#[tokio::test]
async fn lembaga_yayasan_dibuat_cukup_dengan_kode_unik() {
    let (console, activate_url) = start_console().await;
    let Some((state, pool)) = setup(&activate_url).await else {
        return;
    };
    let foundation = Uuid::now_v7();
    let user = Uuid::now_v7();
    let suffix = foundation.simple().to_string()[20..].to_uppercase();
    let code = format!("MTS-{suffix}");
    *console.institutions.lock().unwrap() = vec![json!({
        "id": "lembaga-uji", "code": code, "name": "MTs Uji Kode Unik", "level": "mts",
        "number_kind": "nsm", "registration_number": "121235090001"
    })];
    let token = console_token(&Uuid::now_v7().to_string(), None);
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name, edutren_license_token)
             VALUES ($1, $2, 'Yayasan Uji Kode', $3)",
        )
        .bind(foundation)
        .bind(format!("KU{suffix}"))
        .bind(&token)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'uji')",
        )
        .bind(user)
        .bind(format!("kode-{user}@example.test"))
        .execute(&pool)
        .await
        .unwrap();
    })
    .await;
    let admin = foundation_auth(user, foundation, ContextScopeType::Foundation);

    let listed = foundation_license_institutions(State(state.clone()), admin.clone())
        .await
        .expect("daftar lembaga dari dashboard");
    let listed = serde_json::to_value(&listed.0).unwrap();
    assert_eq!(listed["data"][0]["category"], "FORMAL");
    assert_eq!(listed["data"][0]["sub_type"], "MTS");
    assert_eq!(listed["data"][0]["added"], false);

    let options = workspace_options(State(state.clone()), admin.clone())
        .await
        .unwrap();
    assert!(options.0.data.institution_by_code);
    // Without the license service the client must offer the full form.
    let mut config = state.config.clone();
    config.license_activate_url = None;
    let offline = AppState::new(pool.clone(), config);
    let options = workspace_options(State(offline), admin.clone())
        .await
        .unwrap();
    assert!(!options.0.data.institution_by_code);

    let err = create_institution(State(state.clone()), admin.clone(), code_only("TIDAK-ADA"))
        .await
        .expect_err("kode yang tidak terdaftar ditolak");
    assert!(
        format!("{err:?}").contains("INSTITUTION_NOT_REGISTERED_ON_CONSOLE"),
        "{err:?}"
    );

    let mut teacher = admin.clone();
    teacher.role_code = Some("TEACHER".into());
    create_institution(State(state.clone()), teacher, code_only(&code))
        .await
        .expect_err("guru tidak boleh membuat lembaga");
    let err = create_institution(
        State(state.clone()),
        foundation_auth(user, foundation, ContextScopeType::Institution),
        code_only(&code),
    )
    .await
    .expect_err("hanya dari ruang kerja yayasan");
    assert!(format!("{err:?}").contains("FOUNDATION_CONTEXT_REQUIRED"));

    // Lower case is accepted: the code is compared without regard to case.
    let created = create_institution(
        State(state.clone()),
        admin.clone(),
        code_only(&code.to_lowercase()),
    )
    .await
    .expect("lembaga dibuat dari kode unik");
    let created = serde_json::to_value(&created.1.0).unwrap();
    let institution: Uuid = created["data"]["id"].as_str().unwrap().parse().unwrap();

    let row: (String, String, String, Option<String>, Option<String>) =
        tenant::scope(bypass(), async {
            sqlx::query_as(
                "SELECT code, name, category, sub_type, nsm FROM core_institutions WHERE id = $1",
            )
            .bind(institution)
            .fetch_one(&pool)
            .await
            .unwrap()
        })
        .await;
    assert_eq!(
        row,
        (
            code.clone(),
            "MTs Uji Kode Unik".to_string(),
            "FORMAL".to_string(),
            Some("MTS".to_string()),
            Some("121235090001".to_string())
        )
    );

    let listed = foundation_license_institutions(State(state.clone()), admin.clone())
        .await
        .unwrap();
    let listed = serde_json::to_value(&listed.0).unwrap();
    assert_eq!(listed["data"][0]["added"], true);
    create_institution(State(state.clone()), admin, code_only(&code))
        .await
        .expect_err("kode yang sama tidak bisa dipakai dua kali");

    // Soft delete: other tests in this file count active foundations.
    tenant::scope(bypass(), async {
        for sql in [
            "UPDATE core_institutions SET deleted_at = NOW() WHERE foundation_id = $1",
            "UPDATE core_foundations SET deleted_at = NOW() WHERE id = $1",
        ] {
            sqlx::query(sql)
                .bind(foundation)
                .execute(&pool)
                .await
                .unwrap();
        }
    })
    .await;
}

/// The dashboard decides the brand: a Foundation's brand is used by its institutions, the paid
/// features follow the order, and a wrong image is not stored.
#[tokio::test]
async fn brand_follows_the_license_report() {
    use edutren_core::branding::{brand_asset, workspace_brand};
    use edutren_core::db::begin_system_tx;
    use edutren_core::middleware::load_brand_slug;
    use edutren_core::registry::ScopeType;

    let _guard = HEARTBEAT.lock().await;
    let (console, activate_url) = start_console().await;
    let Some((state, pool)) = setup(&activate_url).await else {
        return;
    };
    let suffix = Uuid::new_v4().simple().to_string()[..10].to_string();
    let logo = [b"\x89PNG\r\n\x1a\n".as_slice(), suffix.as_bytes()].concat();
    let sha = |content: &[u8]| {
        ring::digest::digest(&ring::digest::SHA256, content)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let logo_sha = sha(&logo);
    // The answer for this address has other content, as if it was changed on the way.
    let icon_sha = sha(suffix.as_bytes());
    console.images.lock().unwrap().extend([
        (logo_sha.clone(), logo.clone()),
        (icon_sha.clone(), logo.clone()),
    ]);

    let (foundation, with_brand, without_brand) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let token = console_token(&Uuid::now_v7().to_string(), None);
    let mut tx = begin_system_tx(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO core_foundations (id, code, name, edutren_license_token)
         VALUES ($1, $2, 'Yayasan Uji Merek', $3)",
    )
    .bind(foundation)
    .bind(format!("YM{suffix}"))
    .bind(&token)
    .execute(&mut *tx)
    .await
    .unwrap();
    for (id, code) in [(with_brand, "LA"), (without_brand, "LB")] {
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji Merek')",
        )
        .bind(id)
        .bind(foundation)
        .bind(format!("{code}{suffix}"))
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();

    let foundation_slug = format!("yayasan-{suffix}");
    *console.brand.lock().unwrap() = Some((
        token.clone(),
        json!({
            "slug": foundation_slug, "app_name": "Yayasan Uji", "primary_color": "#0B6B4E",
            "logo": { "sha256": logo_sha, "mime_type": "image/png" },
            "icon": { "sha256": icon_sha, "mime_type": "image/png" },
            "pwa": true,
            "store_app": { "android_package": "id.uji.app", "version": "1.2.0", "url": null }
        }),
    ));
    *console.institutions.lock().unwrap() = vec![
        json!({ "id": "a", "code": format!("la{suffix}"), "name": "A", "brand": {
            "slug": format!("lembaga-{suffix}"), "app_name": "Lembaga Uji",
            "primary_color": "#123456", "logo": null, "icon": null, "pwa": false,
            "store_app": null } }),
        json!({ "id": "b", "code": format!("LB{suffix}"), "name": "B", "brand": null }),
    ];
    let heartbeat = || edutren_core::license::console_heartbeat(&state, chrono::Utc::now());
    let brand_of = async |id: Uuid| {
        let mut tx = begin_system_tx(&pool).await.unwrap();
        workspace_brand(&mut tx, ScopeType::Institution, id, None)
            .await
            .unwrap()
    };
    assert!(heartbeat().await.unwrap() >= 1);

    let own = brand_of(with_brand).await.expect("own brand");
    assert_eq!(own.display_name, "Lembaga Uji");
    assert!(!own.inherited && !own.store_app);
    assert!(
        own.pwa,
        "the Foundation's PWA order covers its institutions"
    );
    let inherited = brand_of(without_brand).await.expect("inherited brand");
    assert!(inherited.inherited);
    assert_eq!(
        inherited.logo_path,
        Some(format!("/public/brand-assets/{logo_sha}"))
    );
    assert_eq!(
        inherited.icon_path, None,
        "content that does not match its hash"
    );
    for id in [with_brand, without_brand] {
        assert_eq!(
            load_brand_slug(&state, ScopeType::Institution, id)
                .await
                .unwrap(),
            Some(foundation_slug.clone()),
            "the Foundation's app opens every institution under it"
        );
    }
    let response = brand_asset(State(state.clone()), Path(logo_sha.clone()))
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "image/png");

    // The order ends, then the brand is removed: both take effect without waiting for the cache.
    {
        let mut brand = console.brand.lock().unwrap();
        let (_, brand) = brand.as_mut().unwrap();
        brand["store_app"] = Value::Null;
        brand["pwa"] = json!(false);
    }
    heartbeat().await.unwrap();
    assert_eq!(
        load_brand_slug(&state, ScopeType::Institution, without_brand)
            .await
            .unwrap(),
        None
    );
    assert!(!brand_of(with_brand).await.unwrap().pwa);
    *console.brand.lock().unwrap() = Some((token.clone(), Value::Null));
    heartbeat().await.unwrap();
    assert!(brand_of(without_brand).await.is_none());

    // Later heartbeats in this database must not report the test token again.
    let mut tx = begin_system_tx(&pool).await.unwrap();
    sqlx::query("UPDATE core_foundations SET edutren_license_token = NULL WHERE id = $1")
        .bind(foundation)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

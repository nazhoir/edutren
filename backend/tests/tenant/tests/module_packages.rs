//! T-217: pasang/copot paket modul `.pmod` bertanda tangan Ed25519, rute
//! dinamis hasil manifest di registri, guard, idempotensi, audit, dan
//! pencopotan tanpa restart gerbang. Dilewati bila `DATABASE_URL` tidak di-set.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{ConnectInfo, OriginalUri, Request, State},
    http::{HeaderMap, Method, StatusCode},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use jsonwebtoken::{EncodingKey, Header, encode};
use postren_core::config::{AppConfig, ModulesMode};
use postren_core::db::create_pg_pool;
use postren_core::middleware::{ContextScopeType, JwtClaims};
use postren_core::state::AppState;
use ring::signature::KeyPair as _;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn test_app(state: &AppState) -> Router {
    let public = Router::new()
        .fallback(postren_core::module_host::public_fallback)
        .layer(from_fn(postren_core::middleware::public_scope));
    let api = postren_core::api_v1_router()
        .nest("/public", public)
        .fallback(postren_core::module_host::staff_fallback);
    Router::new()
        .nest("/api/v1", api)
        .layer(from_fn_with_state(
            state.clone(),
            postren_core::middleware::tenant_scope,
        ))
        .with_state(state.clone())
}

fn token(
    state: &AppState,
    user: Uuid,
    is_superadmin: bool,
    institution: Option<Uuid>,
    role: &str,
) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: institution.map(|_| ContextScopeType::Institution),
        ctx_id: institution,
        foundation_id: None,
        institution_id: institution,
        role_code: Some(role.into()),
        is_superadmin,
        token_version: 0,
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

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

async fn send(
    app: &Router,
    token: Option<&str>,
    method: Method,
    uri: &str,
    headers: &[(&str, String)],
    body: Vec<u8>,
) -> Reply {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    for (name, value) in headers {
        builder = builder.header(*name, value);
    }
    let mut request = builder.body(Body::from(body)).expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:40000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.expect("router uji");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("baca respons");
    Reply {
        status,
        headers,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

fn manifest(id: &str, prefix: &str, service: &str) -> String {
    let public_prefix = format!("{prefix}_publik");
    format!(
        r#"{{
            "id": "{id}",
            "version": "0.1.0",
            "kind": "domain",
            "publisher": "uji",
            "trust_tier": 0,
            "category": "operations",
            "name": {{ "id": "Paket Uji" }},
            "summary": {{ "id": "Ringkasan paket uji" }},
            "runtime": {{
                "model": "sidecar",
                "isolation": "os_sandbox",
                "data_access": "db_role",
                "resources": {{ "memory_mb": 64 }},
                "api_prefix": "/api/v1/{prefix}",
                "service": "{service}",
                "routes": [
                    {{ "prefix": "{prefix}", "guard": "{id}", "idempotent": true }},
                    {{ "prefix": "{public_prefix}", "public": true }}
                ]
            }},
            "data": {{ "schema": "m_{id}" }}
        }}"#
    )
}

fn package_zip(manifest_json: &str) -> Vec<u8> {
    use std::io::{Cursor, Write};
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer
            .start_file("module.json", options)
            .expect("entri manifest");
        writer
            .write_all(manifest_json.as_bytes())
            .expect("tulis manifest");
        writer.finish().expect("selesai zip");
    }
    cursor.into_inner()
}

struct Package {
    bytes: Vec<u8>,
    signature: String,
}

fn signed_package(keypair: &ring::signature::Ed25519KeyPair, manifest_json: &str) -> Package {
    let bytes = package_zip(manifest_json);
    let digest = Sha256::digest(&bytes);
    let signature = hex::encode(keypair.sign(&digest));
    Package { bytes, signature }
}

#[derive(Clone, Default)]
struct Upstream {
    hits: Arc<AtomicUsize>,
}

async fn echo(
    State(upstream): State<Upstream>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Json<Value> {
    let hits = upstream.hits.fetch_add(1, Ordering::SeqCst) + 1;
    Json(json!({
        "data": {
            "id": Value::Null,
            "method": method.as_str(),
            "path": uri.path(),
            "query": uri.query(),
            "hits": hits,
            "has_auth": headers.contains_key("authorization"),
            "body_len": body.len(),
        }
    }))
}

async fn spawn_upstream() -> (String, Upstream) {
    let upstream = Upstream::default();
    let app = Router::new()
        .route("/{*path}", get(echo).post(echo))
        .with_state(upstream.clone());
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("port upstream");
    let addr = listener.local_addr().expect("alamat upstream");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), upstream)
}

async fn setup() -> Option<(AppState, PgPool, Uuid, ring::signature::Ed25519KeyPair)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji paket modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");

    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci publisher uji");
    let keypair =
        ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji valid");
    let public_key = hex::encode(keypair.public_key().as_ref());

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.modules_mode = ModulesMode::Sidecar;
    config.agent_socket = None;
    config.module_socket_dir = None;
    config.modules_dir = std::env::temp_dir().join(format!("postren-uji-{}", Uuid::now_v7()));
    config.module_identity_public_key = None;
    config.module_identity_private_key = None;
    config.module_artifact_public_key = Some(public_key);
    config.revalidate_sessions = false;

    let state = AppState::new(pool.clone(), config);
    state
        .modules
        .sync_catalog()
        .await
        .expect("sinkron katalog builtin");
    state.invalidate_runtime().await;

    let actor = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Admin Global Uji Paket', 'x')",
    )
    .bind(actor)
    .bind(format!("paket-{actor}@uji.local"))
    .execute(&pool)
    .await
    .expect("pengguna uji");
    Some((state, pool, actor, keypair))
}

async fn audit_count(pool: &PgPool, action: &str, module_id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs
         WHERE action = $1
           AND (after_state->>'module_id' = $2 OR before_state->>'module_id' = $2)",
    )
    .bind(action)
    .bind(module_id)
    .fetch_one(pool)
    .await
    .expect("hitung audit")
}

#[tokio::test]
async fn pasang_paket_dilayani_tanpa_restart_lalu_copot_404() {
    let Some((state, pool, actor, keypair)) = setup().await else {
        return;
    };
    let app = test_app(&state);
    let superadmin = token(&state, actor, true, None, "SUPERADMIN");

    let suffix = Uuid::now_v7().simple().to_string();
    let module_id = format!("uji_{}", &suffix[..10]);
    let prefix = format!("r{}", &suffix[..12]);
    let service = format!("pkt-{}", &suffix[..8]);
    let manifest_json = manifest(&module_id, &prefix, &service);
    let package = signed_package(&keypair, &manifest_json);

    // Hanya admin global yang boleh memasang paket.
    let institution = Uuid::now_v7();
    let admin = token(&state, Uuid::now_v7(), false, Some(institution), "ADMIN");
    let reply = send(
        &app,
        Some(&admin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", package.signature.clone()),
        ],
        package.bytes.clone(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "SUPERADMIN_ONLY");

    // Tanpa tanda tangan / tanda tangan salah / modul bawaan ditolak.
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[("content-type", "application/octet-stream".into())],
        package.bytes.clone(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.body);
    assert_eq!(
        reply.body["error"]["code"],
        "MODULE_PACKAGE_SIGNATURE_MISSING"
    );

    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", "00".repeat(64)),
        ],
        package.bytes.clone(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.body);
    assert_eq!(
        reply.body["error"]["code"],
        "MODULE_PACKAGE_SIGNATURE_INVALID"
    );

    let builtin = signed_package(&keypair, &manifest("students", "siswa_uji", "pkt-bawaan"));
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", builtin.signature),
        ],
        builtin.bytes,
    )
    .await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "MODULE_BUILTIN_CONFLICT");

    // T-297: manifest tingkat 2 tanpa isolasi container/image digest ditolak preflight.
    let tier2_id = format!("uji_{}", &suffix[20..30]);
    let tier2_prefix = format!("t2{}", &suffix[..10]);
    let tier2 = signed_package(
        &keypair,
        &manifest(&tier2_id, &tier2_prefix, "pkt-tier2")
            .replace("\"trust_tier\": 0", "\"trust_tier\": 2"),
    );
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", tier2.signature),
        ],
        tier2.bytes,
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "MODULE_MANIFEST_INVALID");

    // Paket sah terpasang dan terdaftar di katalog/versi/instance/port.
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", package.signature.clone()),
        ],
        package.bytes.clone(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["module_id"], module_id.as_str());
    assert_eq!(reply.body["data"]["services"], json!([service]));
    assert_eq!(
        reply.body["data"]["routes"],
        json!([
            format!("/api/v1/{prefix}"),
            format!("/api/v1/public/{}_publik", prefix)
        ])
    );

    let digest_hex = format!("{:x}", Sha256::digest(&package.bytes));
    let stored: (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT package_sha256, signature FROM core_module_versions
         WHERE module_id = $1 AND version = '0.1.0'",
    )
    .bind(&module_id)
    .fetch_one(&pool)
    .await
    .expect("versi paket tersimpan");
    assert_eq!(stored.0.as_deref(), Some(digest_hex.as_str()));
    assert_eq!(stored.1.as_deref(), Some(package.signature.as_str()));
    let port_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM core_module_ports WHERE service = $1)")
            .bind(&service)
            .fetch_one(&pool)
            .await
            .expect("port layanan paket");
    assert!(port_exists, "port layanan paket harus dialokasikan");
    assert_eq!(
        audit_count(&pool, "MODULE_PACKAGE_INSTALL", &module_id).await,
        1
    );

    // Paket kedua dengan prefiks rute sama ditolak.
    let other_id = format!("uji_{}", &suffix[10..20]);
    let conflict = signed_package(&keypair, &manifest(&other_id, &prefix, "pkt-lain"));
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/install",
        &[
            ("content-type", "application/octet-stream".into()),
            ("x-module-signature", conflict.signature),
        ],
        conflict.bytes,
    )
    .await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "MODULE_ROUTE_CONFLICT");

    // Modul diaktifkan pada satu lembaga, layanan diarahkan ke upstream uji.
    let enabled_scope = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
         VALUES ($1, 'INSTITUTION', $2, $3)",
    )
    .bind(Uuid::now_v7())
    .bind(enabled_scope)
    .bind(&module_id)
    .execute(&pool)
    .await
    .expect("modul aktif uji");
    let (upstream_url, upstream) = spawn_upstream().await;
    let reply = send(
        &app,
        Some(&superadmin),
        Method::PUT,
        "/api/v1/system/placements",
        &[("content-type", "application/json".into())],
        json!({
            "placements": [{
                "service": service,
                "base_url": upstream_url,
                "runner": "REMOTE"
            }]
        })
        .to_string()
        .into_bytes(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);

    // Guard: lembaga tanpa modul aktif ditolak 403.
    let disabled_user = token(&state, Uuid::now_v7(), false, Some(institution), "ADMIN");
    let reply = send(
        &app,
        Some(&disabled_user),
        Method::GET,
        &format!("/api/v1/{prefix}/items"),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "MODULE_NOT_ENABLED");

    let member = token(&state, Uuid::now_v7(), false, Some(enabled_scope), "ADMIN");
    let reply = send(
        &app,
        Some(&member),
        Method::GET,
        &format!("/api/v1/{prefix}/items?x=1"),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["method"], "GET");
    assert_eq!(
        reply.body["data"]["path"],
        format!("/api/v1/{prefix}/items").as_str()
    );
    assert_eq!(reply.body["data"]["query"], "x=1");
    assert_eq!(reply.body["data"]["has_auth"], true);
    assert_eq!(upstream.hits.load(Ordering::SeqCst), 1);

    // Rute publik dilayani tanpa token.
    let reply = send(
        &app,
        None,
        Method::GET,
        &format!("/api/v1/public/{}_publik/data", prefix),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(
        reply.body["data"]["path"],
        format!("/api/v1/public/{prefix}_publik/data").as_str()
    );
    assert_eq!(upstream.hits.load(Ordering::SeqCst), 2);

    // Idempotensi rute dinamis: kunci sama memutar ulang respons pertama.
    let reply = send(
        &app,
        Some(&member),
        Method::POST,
        &format!("/api/v1/{prefix}/items"),
        &[
            ("content-type", "application/json".into()),
            ("idempotency-key", format!("idem-{suffix}")),
        ],
        br#"{"name":"A"}"#.to_vec(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["hits"], 3);
    let reply = send(
        &app,
        Some(&member),
        Method::POST,
        &format!("/api/v1/{prefix}/items"),
        &[
            ("content-type", "application/json".into()),
            ("idempotency-key", format!("idem-{suffix}")),
        ],
        br#"{"name":"A"}"#.to_vec(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["hits"], 3);
    assert_eq!(
        reply
            .headers
            .get("idempotent-replayed")
            .and_then(|value| value.to_str().ok()),
        Some("true")
    );
    assert_eq!(upstream.hits.load(Ordering::SeqCst), 3);

    // Tulisan lewat rute dinamis tercatat pengawas tulis gateway.
    let audit_action: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core_audit_logs
         WHERE entity_table = $1 AND action = 'API_POST'",
    )
    .bind(format!("api:{module_id}"))
    .fetch_one(&pool)
    .await
    .expect("audit tulis rute dinamis");
    assert!(audit_action >= 1);

    // Copot paket: modul bawaan ditolak, modul paket dilepas 404 tanpa restart.
    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        "/api/v1/system/modules/packages/students/uninstall",
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "MODULE_BUILTIN_CONFLICT");

    let reply = send(
        &app,
        Some(&superadmin),
        Method::POST,
        &format!("/api/v1/system/modules/packages/{module_id}/uninstall"),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["module_id"], module_id.as_str());
    assert_eq!(
        audit_count(&pool, "MODULE_PACKAGE_UNINSTALL", &module_id).await,
        1
    );

    let reply = send(
        &app,
        Some(&member),
        Method::GET,
        &format!("/api/v1/{prefix}/items"),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
    assert_eq!(reply.body["error"]["code"], "ROUTE_NOT_FOUND");
    let reply = send(
        &app,
        None,
        Method::GET,
        &format!("/api/v1/public/{}_publik/data", prefix),
        &[],
        Vec::new(),
    )
    .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);

    let leftovers: (i64, i64, i64) = (
        sqlx::query_scalar("SELECT COUNT(*) FROM core_module_catalog WHERE module_id = $1")
            .bind(&module_id)
            .fetch_one(&pool)
            .await
            .expect("katalog bersih"),
        sqlx::query_scalar("SELECT COUNT(*) FROM core_module_placements WHERE service = $1")
            .bind(&service)
            .fetch_one(&pool)
            .await
            .expect("penempatan bersih"),
        sqlx::query_scalar("SELECT COUNT(*) FROM core_module_ports WHERE service = $1")
            .bind(&service)
            .fetch_one(&pool)
            .await
            .expect("port bersih"),
    );
    assert_eq!(leftovers, (0, 0, 0));

    let _ = sqlx::query("DELETE FROM core_audit_logs WHERE entity_table = $1")
        .bind(format!("api:{module_id}"))
        .execute(&pool)
        .await;
    let _ = sqlx::query(
        "DELETE FROM core_audit_logs
         WHERE after_state->>'module_id' = $1 OR before_state->>'module_id' = $1",
    )
    .bind(&module_id)
    .execute(&pool)
    .await;
    let _ = sqlx::query("DELETE FROM core_workspace_modules WHERE module_code = $1")
        .bind(&module_id)
        .execute(&pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
        .bind(actor)
        .execute(&pool)
        .await;
}

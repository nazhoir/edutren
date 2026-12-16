//! T-253: federasi lintas instance — peer, hibah dataset, baca lintas instance,
//! dan pencabutan yang berlaku seketika. Dilewati tanpa `DATABASE_URL`.
use axum::{
    Json, Router,
    body::Body,
    extract::Path,
    http::{HeaderMap, Request, StatusCode},
    response::IntoResponse,
    routing::post,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::JwtClaims;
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

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji federasi dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    Some(pool)
}

struct Fixture {
    pool: PgPool,
    state: AppState,
    institution: Uuid,
    foundation_token: String,
    institution_token: String,
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let foundation = Uuid::now_v7();
    let institution = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Federasi')",
        )
        .bind(foundation)
        .bind(format!("YYS-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("yayasan uji");
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Federasi')",
        )
        .bind(institution)
        .bind(foundation)
        .bind(format!("LMB-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");
    for full_name in ["Siswa Federasi Satu", "Siswa Federasi Dua"] {
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO mod_students
                     (id, scope_type, scope_id, nik, full_name, birth_date, grade, status)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '2010-01-01', 'X', 'ACTIVE')",
            )
            .bind(Uuid::now_v7())
            .bind(institution)
            .bind(format!("NIK{}", &suffix()[..9]))
            .bind(full_name)
            .execute(&pool),
        )
        .await
        .expect("siswa uji");
    }

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);

    let mut users = Vec::new();
    for index in 0..2 {
        let user = Uuid::now_v7();
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, $3, 'tidak-dipakai')",
            )
            .bind(user)
            .bind(format!("federasi{index}-{}@uji.local", suffix()))
            .bind(format!("Aktor Federasi {index}"))
            .execute(&pool),
        )
        .await
        .expect("pengguna uji");
        users.push(user);
    }
    let foundation_token = token(&state, users[0], Some(foundation), None, "FOUNDATION_ADMIN");
    let institution_token = token(
        &state,
        users[1],
        Some(foundation),
        Some(institution),
        "INSTITUTION_ADMIN",
    );

    Some(Fixture {
        pool,
        state,
        institution,
        foundation_token,
        institution_token,
    })
}

fn token(
    state: &AppState,
    user: Uuid,
    foundation: Option<Uuid>,
    institution: Option<Uuid>,
    role: &str,
) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: foundation,
        institution_id: institution,
        role_code: Some(role.to_string()),
        is_superadmin: false,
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

fn api(state: &AppState) -> Router {
    Router::new()
        .nest("/federation", mod_federation::router())
        .nest("/public", mod_federation::public_router())
        .with_state(state.clone())
}

async fn call(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"));
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    finish(response).await
}

async fn finish(response: axum::response::Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body uji");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Panggilan dari instance peer: tanpa JWT, memakai header peer + kunci.
async fn peer_call(
    app: &Router,
    peer_id: &str,
    key: &str,
    dataset: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder()
        .method("POST")
        .uri(format!("/public/federation/{dataset}"))
        .header("x-federation-peer", peer_id)
        .header("x-federation-key", key);
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    finish(response).await
}

async fn register_peer(app: &Router, token: &str, base_url: &str, secret: &str) -> String {
    let (status, created) = call(
        app,
        token,
        "POST",
        "/federation/peers",
        Some(json!({
            "name": "Instance Yayasan B",
            "base_url": base_url,
            "secret": secret,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "daftar peer: {created}");
    created["data"]["id"].as_str().expect("id peer").to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn peer_terdaftar_membaca_dataset_yang_dihibahkan() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let peer_id = register_peer(
        &app,
        &fx.foundation_token,
        &format!("https://yayasan-b-{}.uji/", suffix()),
        "kunci-uji",
    )
    .await;

    // Hibah diberikan lembaga pemilik data (scope dari token, bukan badan permintaan).
    let (status, grant) = call(
        &app,
        &fx.institution_token,
        "POST",
        "/federation/grants",
        Some(json!({
            "peer_id": peer_id,
            "dataset_id": "students.directory",
            "mode": "READ",
            "mask_columns": ["full_name"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "hibah dataset: {grant}");
    assert_eq!(
        grant["data"]["owner_scope_id"],
        fx.institution.to_string(),
        "pemilik hibah harus lembaga token: {grant}"
    );

    // Kunci salah ditolak.
    let (status, denied) =
        peer_call(&app, &peer_id, "kunci-salah", "students.directory", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "kunci salah: {denied}");
    assert_eq!(denied["error"]["code"], "FEDERATION_UNAUTHORIZED");

    let (status, read) = peer_call(&app, &peer_id, "kunci-uji", "students.directory", None).await;
    assert_eq!(status, StatusCode::OK, "baca lintas instance: {read}");
    assert_eq!(read["data"]["mode"], "READ");
    assert_eq!(read["data"]["masked_columns"], json!(["full_name"]));
    let rows = read["data"]["rows"].as_array().expect("baris");
    assert_eq!(rows.len(), 2, "hanya siswa lembaga pemilik: {read}");
    assert!(
        rows.iter().all(|row| row["full_name"] == "***"),
        "kolom nama harus termasker: {read}"
    );

    // Akses tercatat di sisi pemilik data.
    let (logged, counted): (i64, Option<i32>) = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT COUNT(*)::int8, MAX(row_count) FROM fed_access_log
              WHERE dataset_id = 'students.directory' AND peer_id = $1",
        )
        .bind(Uuid::parse_str(&peer_id).expect("uuid"))
        .fetch_one(&fx.pool),
    )
    .await
    .expect("log akses federasi");
    assert_eq!(logged, 1, "satu akses tercatat");
    assert_eq!(counted, Some(2), "jumlah baris tercatat");

    // Pencabutan hibah berlaku pada permintaan berikutnya.
    let grant_id = grant["data"]["id"].as_str().expect("id hibah");
    let (status, revoked) = call(
        &app,
        &fx.institution_token,
        "POST",
        &format!("/federation/grants/{grant_id}/revoke"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "cabut hibah: {revoked}");

    let (status, after) = peer_call(&app, &peer_id, "kunci-uji", "students.directory", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "setelah dicabut: {after}");
    assert_eq!(after["error"]["code"], "FEDERATION_NOT_GRANTED");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mode_hibah_membatasi_dan_peer_dicabut_ditolak() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let peer_id = register_peer(
        &app,
        &fx.foundation_token,
        &format!("https://yayasan-c-{}.uji", suffix()),
        "kunci-c",
    )
    .await;

    let (status, grant) = call(
        &app,
        &fx.institution_token,
        "POST",
        "/federation/grants",
        Some(json!({
            "peer_id": peer_id,
            "dataset_id": "students.directory",
            "mode": "AGGREGATE",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "hibah agregat: {grant}");

    // Tanpa mode: memakai mode hibah (agregat).
    let (status, aggregate) =
        peer_call(&app, &peer_id, "kunci-c", "students.directory", None).await;
    assert_eq!(status, StatusCode::OK, "agregat: {aggregate}");
    assert_eq!(aggregate["data"]["mode"], "AGGREGATE");
    assert!(
        aggregate["data"]["rows"][0]["total"].is_number(),
        "baris agregat: {aggregate}"
    );

    // Meminta READ melebihi hibah → tidak ditemukan.
    let (status, wide) = peer_call(
        &app,
        &peer_id,
        "kunci-c",
        "students.directory",
        Some(json!({ "mode": "READ" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "mode lebih lebar: {wide}");

    // Dataset tanpa hibah tidak bocor.
    let (status, other) = peer_call(&app, &peer_id, "kunci-c", "employees.directory", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "dataset lain: {other}");

    // Cabut peer: kunci yang sama tidak lagi diterima.
    let (status, revoked) = call(
        &app,
        &fx.foundation_token,
        "POST",
        &format!("/federation/peers/{peer_id}/revoke"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "cabut peer: {revoked}");
    let (status, denied) = peer_call(&app, &peer_id, "kunci-c", "students.directory", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "peer dicabut: {denied}");
}

async fn stub_peer(headers: HeaderMap, Path(dataset): Path<String>) -> impl IntoResponse {
    if headers
        .get("x-federation-key")
        .and_then(|value| value.to_str().ok())
        != Some("kunci-keluar")
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": { "code": "FEDERATION_UNAUTHORIZED" } })),
        );
    }
    (
        StatusCode::OK,
        Json(json!({
            "data": {
                "dataset": dataset,
                "mode": "AGGREGATE",
                "masked_columns": [],
                "rows": [{ "grade": "X", "total": 7 }],
            }
        })),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tarik_dari_peer_memakai_kunci_keluar() {
    let Some(fx) = fixture().await else {
        return;
    };

    // Peer seberang disimulasikan sebagai server HTTP sungguhan.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port uji");
    let addr = listener.local_addr().expect("alamat uji");
    let stub = Router::new().route("/api/v1/public/federation/{dataset}", post(stub_peer));
    tokio::spawn(async move {
        axum::serve(listener, stub).await.expect("stub peer");
    });

    let app = api(&fx.state);
    let peer_id = register_peer(
        &app,
        &fx.foundation_token,
        &format!("http://{addr}"),
        "kunci-masuk",
    )
    .await;

    // Identitas keluar instance ini; di produksi berasal dari env, bukan dari basis data.
    // Uji berjalan serial (`--test-threads=1`), jadi variabel proses aman diubah di sini.
    unsafe {
        std::env::set_var("EDUTREN_FEDERATION_PEER_ID", Uuid::now_v7().to_string());
        std::env::set_var("EDUTREN_FEDERATION_KEY", "kunci-keluar");
    }

    let (status, pulled) = call(
        &app,
        &fx.institution_token,
        "POST",
        "/federation/pull",
        Some(json!({
            "peer_id": peer_id,
            "dataset_id": "students.directory",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "tarik dataset: {pulled}");
    assert_eq!(pulled["data"]["mode"], "AGGREGATE");
    assert_eq!(pulled["data"]["rows"][0]["total"], 7);

    let audit: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT COUNT(*)::int8 FROM core_audit_logs
              WHERE action = 'FEDERATION_PULL' AND entity_id = $1",
        )
        .bind(Uuid::parse_str(&peer_id).expect("uuid"))
        .fetch_one(&fx.pool),
    )
    .await
    .expect("audit tarik");
    assert_eq!(audit, 1, "penarikan lintas instance tercatat di audit");
}

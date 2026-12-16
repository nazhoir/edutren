//! T-250/T-251/T-252: kebijakan berbagi dua sisi dan Sharing Gateway.
//! Dilewati tanpa `DATABASE_URL`.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use postren_core::config::AppConfig;
use postren_core::db::create_pg_pool;
use postren_core::middleware::JwtClaims;
use postren_core::sharing;
use postren_core::state::AppState;
use postren_core::tenant::{self, TenantContext};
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
        eprintln!("uji sharing dilewati: DATABASE_URL tidak di-set");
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
    foundation: Uuid,
    institution_a: Uuid,
    institution_b: Uuid,
    foundation_token: String,
    a_token: String,
    b_token: String,
}

async fn new_foundation(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Berbagi')",
        )
        .bind(id)
        .bind(format!("YYS-{}", suffix()))
        .execute(pool),
    )
    .await
    .expect("yayasan uji");
    id
}

async fn new_institution(pool: &PgPool, foundation: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Berbagi')",
        )
        .bind(id)
        .bind(foundation)
        .bind(format!("LMB-{}", suffix()))
        .execute(pool),
    )
    .await
    .expect("lembaga uji");
    id
}

async fn link(pool: &PgPool, foundation: Uuid, institution: Uuid) {
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundation_institution_links
                 (id, foundation_id, institution_id, proposed_mode, status,
                  sharing_policy, initiated_by_user_id, approved_by_user_id, linked_at)
             VALUES ($1, $2, $3, 'MANAGED', 'ACTIVE',
                     '{\"share_person_directory\": false, \"share_finance_reports\": false}'::jsonb,
                     $4, $4, NOW())",
        )
        .bind(Uuid::now_v7())
        .bind(foundation)
        .bind(institution)
        .bind(Uuid::now_v7())
        .execute(pool),
    )
    .await
    .expect("relasi yayasan–lembaga");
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

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let foundation = new_foundation(&pool).await;
    let institution_a = new_institution(&pool, foundation).await;
    let institution_b = new_institution(&pool, foundation).await;
    link(&pool, foundation, institution_a).await;
    link(&pool, foundation, institution_b).await;

    for (institution, full_name) in [
        (institution_a, "Siswa Satu A"),
        (institution_a, "Siswa Dua A"),
        (institution_b, "Siswa Satu B"),
    ] {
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

    // Aktor harus pengguna nyata: `owner_approved_by`/`created_by` ber-FK.
    let mut users = Vec::new();
    for index in 0..3 {
        let user = Uuid::now_v7();
        tenant::scope(
            bypass(),
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, $3, 'tidak-dipakai')",
            )
            .bind(user)
            .bind(format!("sharing{index}-{}@uji.local", suffix()))
            .bind(format!("Aktor {index}"))
            .execute(&pool),
        )
        .await
        .expect("pengguna uji");
        users.push(user);
    }
    let foundation_token = token(&state, users[0], Some(foundation), None, "FOUNDATION_ADMIN");
    let a_token = token(
        &state,
        users[1],
        Some(foundation),
        Some(institution_a),
        "INSTITUTION_ADMIN",
    );
    let b_token = token(
        &state,
        users[2],
        Some(foundation),
        Some(institution_b),
        "INSTITUTION_ADMIN",
    );

    Some(Fixture {
        pool,
        state,
        foundation,
        institution_a,
        institution_b,
        foundation_token,
        a_token,
        b_token,
    })
}

fn api(state: &AppState) -> Router {
    Router::new()
        .nest("/sharing", sharing::router())
        .nest("/shared", sharing::gateway_router())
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
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body uji");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dataset_tampil_dan_tanpa_kebijakan_tidak_bocor() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    let (status, datasets) = call(&app, &fx.a_token, "GET", "/sharing/datasets", None).await;
    assert_eq!(status, StatusCode::OK, "katalog dataset: {datasets}");
    let ids: Vec<&str> = datasets["data"]
        .as_array()
        .expect("daftar")
        .iter()
        .map(|item| item["id"].as_str().expect("id"))
        .collect();
    for expected in [
        "students.directory",
        "employees.directory",
        "invoicing.receivable_summary",
        "academic.enrollment_stats",
    ] {
        assert!(
            ids.contains(&expected),
            "dataset {expected} hilang: {ids:?}"
        );
    }
    assert!(
        datasets["data"]
            .as_array()
            .expect("daftar")
            .iter()
            .all(|item| item["supported"] == true),
        "semua dataset manifest harus punya read model: {datasets}"
    );

    // Tanpa kebijakan: 404 tanpa menyebut pemilik data.
    let (status, denied) = call(
        &app,
        &fx.foundation_token,
        "GET",
        "/shared/students.directory",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "akses tanpa izin: {denied}");
    assert_eq!(denied["error"]["code"], "SHARING_POLICY_NOT_FOUND");
    assert_eq!(
        denied["error"]["message"],
        "Tidak ada kebijakan berbagi aktif untuk dataset ini."
    );

    // Lembaga B juga tidak boleh membaca data lembaga A.
    let (status, denied) = call(&app, &fx.b_token, "GET", "/shared/students.directory", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "lembaga asing: {denied}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kebijakan_dua_sisi_masker_dan_pencabutan() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    let (status, created) = call(
        &app,
        &fx.a_token,
        "POST",
        "/sharing/policies",
        Some(json!({
            "dataset_id": "students.directory",
            "mode": "READ",
            "mask_columns": ["full_name"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ajukan kebijakan: {created}");
    let policy_id = created["data"]["id"].as_str().expect("id").to_string();
    assert_eq!(
        created["data"]["owner_scope_id"],
        fx.institution_a.to_string()
    );
    assert_eq!(
        created["data"]["grantee_scope_id"],
        fx.foundation.to_string()
    );
    assert!(created["data"]["owner_approved_at"].is_string());
    // Satu sisi belum cukup.
    assert!(created["data"]["grantee_approved_at"].is_null());

    let (status, blocked) = call(
        &app,
        &fx.foundation_token,
        "GET",
        "/shared/students.directory",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "belum dua sisi: {blocked}");

    let (status, approved) = call(
        &app,
        &fx.foundation_token,
        "POST",
        &format!("/sharing/policies/{policy_id}/approve"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "setujui: {approved}");
    assert!(approved["data"]["grantee_approved_at"].is_string());

    let (status, read) = call(
        &app,
        &fx.foundation_token,
        "GET",
        "/shared/students.directory",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "baca setelah dua sisi: {read}");
    assert_eq!(read["data"]["mode"], "READ");
    assert_eq!(
        read["data"]["owner"]["scope_id"],
        fx.institution_a.to_string()
    );
    assert_eq!(read["data"]["masked_columns"], json!(["full_name"]));
    let rows = read["data"]["rows"].as_array().expect("baris");
    assert_eq!(rows.len(), 2, "hanya siswa lembaga A: {read}");
    assert!(
        rows.iter().all(|row| row["full_name"] == "***"),
        "kolom penuh nama harus termasker: {read}"
    );
    assert!(rows.iter().all(|row| row["grade"] == "X"));

    // Setiap baca tercatat, termasuk jumlah baris.
    let (logged, rows_logged): (i64, Option<i32>) = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT COUNT(*)::int8, MAX(row_count)
               FROM core_sharing_access_log
              WHERE dataset_id = 'students.directory'",
        )
        .fetch_one(&fx.pool),
    )
    .await
    .expect("log akses");
    assert!(logged >= 1, "akses harus tercatat");
    assert_eq!(rows_logged, Some(2), "baris tercatat di log");

    let (status, revoked) = call(
        &app,
        &fx.a_token,
        "POST",
        &format!("/sharing/policies/{policy_id}/revoke"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "cabut: {revoked}");
    assert!(revoked["data"]["revoked_at"].is_string());

    // Pencabutan berlaku seketika.
    let (status, after) = call(
        &app,
        &fx.foundation_token,
        "GET",
        "/shared/students.directory",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "setelah dicabut: {after}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lembaga_ke_lembaga_lewat_dua_rantai_yayasan() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);

    // Rantai 1: lembaga A → yayasan (agregat saja).
    let (status, first) = call(
        &app,
        &fx.a_token,
        "POST",
        "/sharing/policies",
        Some(json!({
            "dataset_id": "academic.enrollment_stats",
            "mode": "AGGREGATE",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "rantai 1: {first}");
    let first_id = first["data"]["id"].as_str().expect("id").to_string();
    let (status, _) = call(
        &app,
        &fx.foundation_token,
        "POST",
        &format!("/sharing/policies/{first_id}/approve"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Rantai 2: yayasan → lembaga B (mitra dipilih eksplisit).
    let (status, second) = call(
        &app,
        &fx.foundation_token,
        "POST",
        "/sharing/policies",
        Some(json!({
            "dataset_id": "academic.enrollment_stats",
            "mode": "AGGREGATE",
            "grantee_scope_id": fx.institution_b,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "rantai 2: {second}");
    let second_id = second["data"]["id"].as_str().expect("id").to_string();
    assert_eq!(second["data"]["owner_scope_id"], fx.foundation.to_string());
    assert_eq!(
        second["data"]["grantee_scope_id"],
        fx.institution_b.to_string()
    );
    let (status, _) = call(
        &app,
        &fx.b_token,
        "POST",
        &format!("/sharing/policies/{second_id}/approve"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Lembaga B kini membaca statistik milik lembaga A lewat yayasan.
    let (status, read) = call(
        &app,
        &fx.b_token,
        "GET",
        "/shared/academic.enrollment_stats",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "dua rantai: {read}");
    assert_eq!(read["data"]["mode"], "AGGREGATE");
    assert_eq!(
        read["data"]["owner"]["scope_id"],
        fx.institution_a.to_string()
    );
    let rows = read["data"]["rows"].as_array().expect("baris agregat");
    assert!(!rows.is_empty(), "agregat harus berisi: {read}");
    let total: i64 = rows
        .iter()
        .map(|row| row["students"].as_i64().unwrap_or_default())
        .sum();
    assert_eq!(total, 2, "hanya siswa lembaga A: {read}");

    // Mode di luar deklarasi dataset ditolak.
    let (status, rejected) = call(
        &app,
        &fx.a_token,
        "POST",
        "/sharing/policies",
        Some(json!({
            "dataset_id": "academic.enrollment_stats",
            "mode": "READ",
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "mode terlarang: {rejected}"
    );
    assert_eq!(rejected["error"]["code"], "SHARING_MODE_UNSUPPORTED");
}

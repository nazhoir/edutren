//! T-255: pra-pemeriksaan bergabung dan rekonsiliasi identitas (tanpa
//! memindahkan kepemilikan data). Dilewati tanpa `DATABASE_URL`.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use postren_core::config::AppConfig;
use postren_core::db::create_pg_pool;
use postren_core::middleware::JwtClaims;
use postren_core::org;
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
        eprintln!("uji rekonsiliasi dilewati: DATABASE_URL tidak di-set");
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
    state: AppState,
    foundation: Uuid,
    institution: Uuid,
    link_id: Uuid,
    foundation_token: String,
    institution_token: String,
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

async fn user(pool: &PgPool, label: &str) -> Uuid {
    let id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, $3, 'tidak-dipakai')",
        )
        .bind(id)
        .bind(format!("{label}-{}@uji.local", suffix()))
        .bind(format!("Aktor {label}"))
        .execute(pool),
    )
    .await
    .expect("pengguna uji");
    id
}

async fn person(
    pool: &PgPool,
    foundation: Option<Uuid>,
    institution: Option<Uuid>,
    nik: &str,
    name: &str,
    birth: &str,
) -> Uuid {
    let id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_persons
                 (id, owner_foundation_id, owner_institution_id, nik, full_name, birth_date)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(foundation)
        .bind(institution)
        .bind(nik)
        .bind(name)
        .bind(birth.parse::<chrono::NaiveDate>().expect("tanggal uji"))
        .execute(pool),
    )
    .await
    .expect("profil orang uji");
    id
}

async fn install(pool: &PgPool, scope_type: &str, scope_id: Uuid, code: &str) {
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
             VALUES ($1, $2, $3, $4, true)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type)
        .bind(scope_id)
        .bind(code)
        .execute(pool),
    )
    .await
    .expect("modul uji");
}

async fn fixture() -> Option<Fixture> {
    let pool = setup().await?;
    let foundation = Uuid::now_v7();
    let institution = Uuid::now_v7();
    let link_id = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Rekonsiliasi')",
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
                 (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Rekonsiliasi')",
        )
        .bind(institution)
        .bind(format!("LMB-{}", suffix()))
        .execute(&pool),
    )
    .await
    .expect("lembaga uji");
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_foundation_institution_links
                 (id, foundation_id, institution_id, proposed_mode, status,
                  sharing_policy, initiated_by_user_id)
             VALUES ($1, $2, $3, 'MANAGED', 'PENDING_INSTITUTION', '{}'::jsonb, $4)",
        )
        .bind(link_id)
        .bind(foundation)
        .bind(institution)
        .bind(Uuid::now_v7())
        .execute(&pool),
    )
    .await
    .expect("relasi uji");

    // Yayasan menyediakan `approvals` (inheritable untuk expenses); lembaga
    // memasang `students` + `expenses`, sehingga `employees` menjadi konflik.
    install(&pool, "FOUNDATION", foundation, "approvals").await;
    install(&pool, "INSTITUTION", institution, "students").await;
    install(&pool, "INSTITUTION", institution, "expenses").await;
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_workspace_domains (id, scope_type, scope_id, hostname)
             VALUES ($1, 'INSTITUTION', $2, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(institution)
        .bind(format!("lembaga-{}.uji.local", suffix()))
        .execute(&pool),
    )
    .await
    .expect("domain uji");

    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    config.revalidate_sessions = false;
    let state = AppState::new(pool.clone(), config);
    let foundation_user = user(&pool, "yayasan").await;
    let institution_user = user(&pool, "lembaga").await;
    let foundation_token = token(
        &state,
        foundation_user,
        Some(foundation),
        None,
        "FOUNDATION_ADMIN",
    );
    let institution_token = token(
        &state,
        institution_user,
        Some(foundation),
        Some(institution),
        "INSTITUTION_ADMIN",
    );

    Some(Fixture {
        state,
        foundation,
        institution,
        link_id,
        foundation_token,
        institution_token,
    })
}

fn api(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1", org::router())
        .with_state(state.clone())
}

async fn call(app: &Router, token: &str, method: &str, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::empty())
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
async fn preflight_menampilkan_warisan_dan_konflik() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let (status, body) = call(
        &app,
        &fx.foundation_token,
        "GET",
        &format!("/api/v1/organization-links/{}/preflight", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "pra-pemeriksaan: {body}");
    let data = &body["data"];
    assert_eq!(data["status"], "PENDING_INSTITUTION");
    assert_eq!(data["institution_governance_mode"], "STANDALONE");
    assert_eq!(data["sharing_policy_default"], "OFF");
    assert_eq!(data["proposed_mode"], "MANAGED");
    assert_eq!(data["foundation_modules"], json!(["approvals"]));
    assert_eq!(data["institution_modules"], json!(["expenses", "students"]));
    assert_eq!(data["inherited_modules"], json!(["approvals"]));
    let conflicts = data["dependency_conflicts"].as_array().expect("konflik");
    assert_eq!(
        conflicts.len(),
        1,
        "hanya employees yang tidak dapat diwarisi: {body}"
    );
    assert_eq!(conflicts[0]["module"], "expenses");
    assert_eq!(conflicts[0]["requires"], "employees");
    assert_eq!(conflicts[0]["inheritable"], false);
    assert_eq!(
        data["institution_domains"].as_array().map(|d| d.len()),
        Some(1)
    );

    // Lembaga lain tidak boleh membuka pra-pemeriksaan.
    let outsider = token(
        &fx.state,
        Uuid::now_v7(),
        None,
        Some(Uuid::now_v7()),
        "INSTITUTION_ADMIN",
    );
    let (status, denied) = call(
        &app,
        &outsider,
        "GET",
        &format!("/api/v1/organization-links/{}/preflight", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "lembaga asing: {denied}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rekonsiliasi_menautkan_tanpa_memindahkan_data() {
    let Some(fx) = fixture().await else {
        return;
    };
    let app = api(&fx.state);
    let pool = &fx.state.pool;

    // Rekonsiliasi sebelum relasi aktif ditolak.
    let (status, rejected) = call(
        &app,
        &fx.foundation_token,
        "POST",
        &format!("/api/v1/organization-links/{}/reconcile", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "belum aktif: {rejected}");
    assert_eq!(rejected["error"]["code"], "LINK_NOT_ACTIVE");

    // Lembaga menyetujui undangan.
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/organization-links/{}/respond", fx.link_id))
        .header("authorization", format!("Bearer {}", fx.institution_token))
        .header("content-type", "application/json")
        .body(Body::from(json!({ "accept": true }).to_string()))
        .expect("request uji");
    let response = app.clone().oneshot(request).await.expect("router uji");
    assert_eq!(response.status(), StatusCode::OK);

    let base = format!("NIK{}", &suffix()[..8]);
    let same = person(
        pool,
        None,
        Some(fx.institution),
        &format!("{base}1"),
        "Ani Lestari",
        "2010-01-01",
    )
    .await;
    let different = person(
        pool,
        None,
        Some(fx.institution),
        &format!("{base}2"),
        "Budi",
        "2010-02-02",
    )
    .await;
    let foundation_same = person(
        pool,
        Some(fx.foundation),
        None,
        &format!("{base}1"),
        "Ani Lestari",
        "2010-01-01",
    )
    .await;
    let foundation_diff = person(
        pool,
        Some(fx.foundation),
        None,
        &format!("{base}2"),
        "Budi Santoso",
        "2010-03-03",
    )
    .await;
    let (status, body) = call(
        &app,
        &fx.foundation_token,
        "POST",
        &format!("/api/v1/organization-links/{}/reconcile", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "rekonsiliasi: {body}");
    let report = &body["data"];
    assert_eq!(report["confirmed"], 1, "satu tautan pasti: {body}");
    assert_eq!(report["proposed"], 1, "satu butuh keputusan: {body}");
    assert_eq!(report["already_linked"], 0);
    let kinds: Vec<&str> = report["anomalies"]
        .as_array()
        .expect("anomali")
        .iter()
        .map(|item| item["kind"].as_str().expect("jenis"))
        .collect();
    assert!(kinds.contains(&"BIRTH_DATE_MISMATCH"), "anomali: {kinds:?}");
    assert!(kinds.contains(&"NAME_MISMATCH"), "anomali: {kinds:?}");

    // Tautan tidak memindahkan kepemilikan profil.
    let owners: (Option<Uuid>, Option<Uuid>) = sqlx::query_as(
        "SELECT owner_foundation_id, owner_institution_id FROM core_persons WHERE id = $1",
    )
    .bind(same)
    .fetch_one(pool)
    .await
    .expect("pemilik profil");
    assert_eq!(owners, (None, Some(fx.institution)));

    let links: Vec<(Uuid, String)> = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT right_person_id, status FROM core_person_links
              WHERE left_person_id = $1 ORDER BY right_person_id",
        )
        .bind(same)
        .fetch_all(pool),
    )
    .await
    .expect("tautan identitas");
    assert_eq!(links, vec![(foundation_same, "CONFIRMED".to_string())]);

    let proposed: (Uuid, String) = tenant::scope(
        bypass(),
        sqlx::query_as(
            "SELECT right_person_id, status FROM core_person_links
              WHERE left_person_id = $1",
        )
        .bind(different)
        .fetch_one(pool),
    )
    .await
    .expect("tautan usulan");
    assert_eq!(proposed, (foundation_diff, "PROPOSED".to_string()));

    // Rekonsiliasi ulang idempoten.
    let (status, again) = call(
        &app,
        &fx.institution_token,
        "POST",
        &format!("/api/v1/organization-links/{}/reconcile", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ulang: {again}");
    assert_eq!(again["data"]["confirmed"], 0);
    assert_eq!(again["data"]["proposed"], 0);
    assert_eq!(again["data"]["already_linked"], 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lepas_mencabut_kebijakan_tanpa_menghapus_data() {
    let Some(fx) = fixture().await else {
        return;
    };
    let pool = &fx.state.pool;
    let student = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, grade, status)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Lepas', '2010-01-01', 'X', 'ACTIVE')",
        )
        .bind(student)
        .bind(fx.institution)
        .bind(format!("NIK{}", &suffix()[..9]))
        .execute(pool),
    )
    .await
    .expect("siswa uji");
    let policy = Uuid::now_v7();
    let approver = user(pool, "kebijakan").await;
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_sharing_policies
                 (id, dataset_id, owner_scope_type, owner_scope_id, grantee_scope_type,
                  grantee_scope_id, mode, mask_columns, owner_approved_at,
                  owner_approved_by, grantee_approved_at, grantee_approved_by, created_by)
             VALUES ($1, 'students.directory', 'INSTITUTION', $2, 'FOUNDATION', $3,
                     'READ', '{}', NOW(), $4, NOW(), $4, $4)",
        )
        .bind(policy)
        .bind(fx.institution)
        .bind(fx.foundation)
        .bind(approver)
        .execute(pool),
    )
    .await
    .expect("kebijakan uji");

    let app = api(&fx.state);
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/organization-links/{}/respond", fx.link_id))
        .header("authorization", format!("Bearer {}", fx.institution_token))
        .header("content-type", "application/json")
        .body(Body::from(json!({ "accept": true }).to_string()))
        .expect("request uji");
    assert_eq!(
        app.clone().oneshot(request).await.expect("router").status(),
        StatusCode::OK
    );

    let (status, body) = call(
        &app,
        &fx.institution_token,
        "POST",
        &format!("/api/v1/organization-links/{}/detach", fx.link_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "lepas: {body}");
    assert_eq!(body["data"]["status"], "DETACHED");

    let revoked: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT revoked_at FROM core_sharing_policies WHERE id = $1")
            .bind(policy)
            .fetch_one(pool)
            .await
            .expect("status kebijakan");
    assert!(revoked.is_some(), "kebijakan harus dicabut saat lepas");

    let students: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mod_students WHERE scope_id = $1")
        .bind(fx.institution)
        .fetch_one(pool)
        .await
        .expect("hitung siswa");
    assert!(students >= 1, "data lembaga tetap utuh setelah lepas");
    let governance: String =
        sqlx::query_scalar("SELECT governance_mode FROM core_institutions WHERE id = $1")
            .bind(fx.institution)
            .fetch_one(pool)
            .await
            .expect("mode lembaga");
    assert_eq!(governance, "STANDALONE");
}

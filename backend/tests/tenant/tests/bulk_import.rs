//! Bulk import over HTTP: dry run, issues per row, workspace-scoped references, and the
//! reference lists that fill the Excel template. Real database; skipped without `DATABASE_URL`.
mod common;

use std::net::SocketAddr;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request},
    http::StatusCode,
    middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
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

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji impor dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    Some((AppState::new(pool.clone(), config), pool))
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/refs", edutren_core::refs::router())
        .nest("/api/v1/students", mod_students::router())
        .nest("/api/v1/employees", mod_employees::router())
        .nest("/api/v1/academic", mod_academic::router())
        .nest("/api/v1/pos", mod_pos::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

struct Workspace {
    token: String,
    institution: Uuid,
    foundation: Uuid,
}

/// An institution under its own foundation, plus an admin token for it.
async fn workspace(state: &AppState, pool: &PgPool) -> Workspace {
    let institution = Uuid::now_v7();
    let foundation = Uuid::now_v7();
    let user = Uuid::now_v7();
    let tail = institution.simple().to_string()[20..].to_string();
    tenant::scope(bypass(), async {
        sqlx::query("INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji')")
            .bind(foundation)
            .bind(format!("Y{tail}"))
            .execute(pool)
            .await
            .expect("yayasan uji");
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Uji Impor')",
        )
        .bind(institution)
        .bind(foundation)
        .bind(format!("I{tail}"))
        .execute(pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji Impor', 'x')",
        )
        .bind(user)
        .bind(format!("impor-{tail}@uji.test"))
        .execute(pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    let claims = JwtClaims {
        sub: user,
        ctx_type: None,
        ctx_id: None,
        foundation_id: Some(foundation),
        institution_id: Some(institution),
        role_code: Some("INSTITUTION_ADMIN".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji");
    Workspace {
        token,
        institution,
        foundation,
    }
}

/// A unique 16-digit NIK.
fn nik() -> String {
    format!("{:016}", Uuid::new_v4().as_u128() % 10_000_000_000_000_000)
}

async fn call(
    app: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        })
        .expect("request uji");
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.8:40000".parse::<SocketAddr>().unwrap(),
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

async fn count(pool: &PgPool, table: &str, scope: Uuid) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE scope_id = $1"))
            .bind(scope)
            .fetch_one(pool)
            .await
            .expect("jumlah baris")
    })
    .await
}

async fn subject(pool: &PgPool, scope_type: &str, scope: Uuid, name: &str) {
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO m_academic.edu_subjects (id, scope_type, scope_id, code, name, category)
             VALUES ($1, $2, $3, $4, $4, 'UMUM')",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type)
        .bind(scope)
        .bind(name)
        .execute(pool)
        .await
        .expect("mapel uji");
    })
    .await;
}

#[tokio::test]
async fn reference_lists_page_through_every_row() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let app = app(&state);
    for index in 0..5 {
        subject(&pool, "INSTITUTION", ws.institution, &format!("MP{index}")).await;
    }
    // Basic data set by the Foundation is usable in its institutions; another
    // workspace's data is not.
    subject(&pool, "FOUNDATION", ws.foundation, "MP5").await;
    subject(&pool, "INSTITUTION", Uuid::now_v7(), "MP6").await;

    let mut labels = Vec::new();
    let mut cursor = String::new();
    for _ in 0..10 {
        let uri = format!("/api/v1/refs/subjects?limit=2{cursor}");
        let (status, body) = call(&app, &ws.token, "GET", &uri, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        for row in body["data"].as_array().unwrap() {
            assert!(row["id"].is_string());
            labels.push(row["label"].as_str().unwrap().to_string());
        }
        match body["meta"]["next_cursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => break,
        }
    }
    assert_eq!(labels, ["MP0", "MP1", "MP2", "MP3", "MP4", "MP5"]);
}

#[tokio::test]
async fn every_reference_list_answers() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let app = app(&state);
    for name in edutren_core::refs::names().chain(["users"]) {
        let (status, body) = call(
            &app,
            &ws.token,
            "GET",
            &format!("/api/v1/refs/{name}?q=a"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: {body}");
        let uri = format!("/api/v1/refs/{name}/{}", Uuid::now_v7());
        let (status, _) = call(&app, &ws.token, "GET", &uri, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{name}");
    }
}

fn student(nik: &str) -> Value {
    json!({ "nik": nik, "full_name": "Siti Contoh", "birth_date": "2012-05-01", "gender": "P" })
}

#[tokio::test]
async fn student_import_reports_rows_and_stores_only_clean_batches() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let other = workspace(&state, &pool).await;
    let app = app(&state);
    let dry = "/api/v1/students/import?dry_run=true";
    let save = "/api/v1/students/import";

    // An advisor of another institution must not be usable, although the foreign key holds.
    let (_, body) = call(
        &app,
        &other.token,
        "POST",
        "/api/v1/employees/import?dry_run=false",
        json!({ "rows": [{ "nik": nik(), "full_name": "Guru Lain", "birth_date": "1990-01-02", "gender": "L" }] }),
    )
    .await;
    assert_eq!(body["data"]["inserted_rows"], 1, "{body}");
    let (_, body) = call(
        &app,
        &other.token,
        "GET",
        "/api/v1/refs/employees",
        Value::Null,
    )
    .await;
    let foreign_employee = body["data"][0]["id"].clone();
    assert!(foreign_employee.is_string(), "{body}");

    let good = nik();
    let mut foreign = student(&nik());
    foreign["advisor_employee_id"] = foreign_employee.clone();
    let mut too_long = student(&nik());
    too_long["nis"] = json!("9".repeat(80));
    let rows = json!({ "rows": [
        student(&good),
        student("123"),
        student(&good),
        foreign,
        too_long,
    ]});
    for uri in [dry, save] {
        let (status, body) = call(&app, &ws.token, "POST", uri, rows.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let data = &body["data"];
        let issues: Vec<(i64, &str)> = data["issues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|issue| {
                (
                    issue["line"].as_i64().unwrap(),
                    issue["field"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            issues,
            [(2, "nik"), (3, "nik"), (4, "advisor_employee_id"), (5, "")]
        );
        assert_eq!(data["valid_rows"], 1);
        assert_eq!(data["inserted_rows"], 0);
        assert_eq!(
            count(&pool, "m_students.mod_students", ws.institution).await,
            0
        );
    }

    // The single-create route refuses the same foreign relation.
    let mut single = student(&nik());
    single["advisor_employee_id"] = foreign_employee;
    let (status, body) = call(&app, &ws.token, "POST", "/api/v1/students", single).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "STUDENT_REFERENCE_UNKNOWN");

    let clean = json!({ "rows": [student(&good), student(&nik())] });
    let (_, body) = call(&app, &ws.token, "POST", dry, clean.clone()).await;
    assert_eq!(body["data"]["valid_rows"], 2, "{body}");
    assert_eq!(
        count(&pool, "m_students.mod_students", ws.institution).await,
        0
    );
    let (_, body) = call(&app, &ws.token, "POST", save, clean.clone()).await;
    assert_eq!(body["data"]["inserted_rows"], 2, "{body}");
    assert_eq!(
        count(&pool, "m_students.mod_students", ws.institution).await,
        2
    );
    let linked: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_students.mod_students WHERE scope_id = $1 AND person_id IS NOT NULL",
        )
        .bind(ws.institution)
        .fetch_one(&pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!(linked, 2);

    // Sending the same file again stores nothing twice.
    let (_, body) = call(&app, &ws.token, "POST", save, clean).await;
    assert_eq!(body["data"]["inserted_rows"], 0);
    assert_eq!(body["data"]["issues"].as_array().unwrap().len(), 2);

    let (status, body) = call(&app, &ws.token, "POST", save, json!({ "rows": [] })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "EMPTY_IMPORT");
}

#[tokio::test]
async fn employee_import_accepts_rows_and_csv() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let app = app(&state);
    let save = "/api/v1/employees/import?dry_run=false";
    let row = json!({
        "nik": nik(), "full_name": "Budi Contoh", "birth_date": "1990-01-02", "gender": "L",
        "gtk_type": "GURU", "marital_status": "KAWIN", "email": ""
    });
    let mut bad = row.clone();
    bad["nik"] = json!(nik());
    bad["gtk_type"] = json!("LAIN");
    let (status, body) = call(&app, &ws.token, "POST", save, json!({ "rows": [row, bad] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["issues"][0]["line"], 2, "{body}");
    assert_eq!(body["data"]["issues"][0]["field"], "gtk_type");
    assert_eq!(
        count(&pool, "m_employees.mod_employees", ws.institution).await,
        0
    );

    // Without `dry_run` the endpoint only checks.
    let rows = json!({ "rows": [row] });
    let (_, body) = call(
        &app,
        &ws.token,
        "POST",
        "/api/v1/employees/import",
        rows.clone(),
    )
    .await;
    assert_eq!(body["data"]["valid_rows"], 1, "{body}");
    assert_eq!(
        count(&pool, "m_employees.mod_employees", ws.institution).await,
        0
    );

    let (_, body) = call(&app, &ws.token, "POST", save, rows).await;
    assert_eq!(body["data"]["inserted_rows"], 1, "{body}");
    let (gtk_type, status): (Option<String>, String) = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT gtk_type, data_verification_status FROM m_employees.mod_employees WHERE scope_id = $1",
        )
        .bind(ws.institution)
        .fetch_one(&pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!(
        (gtk_type.as_deref(), status.as_str()),
        (Some("GURU"), "NEEDS_REVIEW")
    );

    let csv = format!(
        "nik,full_name,birth_date,gender\n{},Ani,1991-02-03,P\n",
        nik()
    );
    let (_, body) = call(&app, &ws.token, "POST", save, json!({ "csv": csv })).await;
    assert_eq!(body["data"]["inserted_rows"], 1, "{body}");

    // Reference lists never carry the NIK.
    let (_, body) = call(
        &app,
        &ws.token,
        "GET",
        "/api/v1/refs/employees",
        Value::Null,
    )
    .await;
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    let text = body.to_string();
    let has_nik = text
        .as_bytes()
        .windows(18)
        .any(|w| w[0] == b'"' && w[17] == b'"' && w[1..17].iter().all(u8::is_ascii_digit));
    assert!(!has_nik, "{text}");
}

#[tokio::test]
async fn new_guardian_is_registered_with_a_birth_date() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let app = app(&state);
    let rows = json!({ "rows": [student(&nik()), student(&nik())] });
    let (_, body) = call(&app, &ws.token, "POST", "/api/v1/students/import", rows).await;
    assert_eq!(body["data"]["inserted_rows"], 2, "{body}");
    let (_, body) = call(&app, &ws.token, "GET", "/api/v1/refs/students", Value::Null).await;
    let links: Vec<String> = (0..2)
        .map(|i| {
            let id = body["data"][i]["id"].as_str().expect("student id");
            format!("/api/v1/students/{id}/guardians")
        })
        .collect();

    let guardian = nik();
    let bare = json!({ "nik": guardian, "full_name": "Wali Uji" });
    let (status, body) = call(&app, &ws.token, "POST", &links[0], bare.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body.to_string().contains("birth_date"), "{body}");

    let full = json!({ "nik": guardian, "full_name": "Wali Uji", "birth_date": "1980-12-31", "gender": "L" });
    let (status, body) = call(&app, &ws.token, "POST", &links[0], full.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = call(&app, &ws.token, "POST", &links[0], full).await;
    assert_eq!(status, StatusCode::CONFLICT);
    // The second child reuses the registered person.
    let (status, body) = call(&app, &ws.token, "POST", &links[1], bare).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn single_row_imports_keep_what_the_file_says() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let ws = workspace(&state, &pool).await;
    let app = app(&state);
    let (period, level, subject) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let (outlet, wave) = (Uuid::now_v7(), Uuid::now_v7());
    tenant::scope(bypass(), async {
        // Basic academic data belongs to the foundation; the institution uses it (K-60).
        for (id, sql) in [
            (period, "INSERT INTO m_academic.edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on) VALUES ($1, 'FOUNDATION', $2, 'Ganjil', '2026-07-01', '2026-12-31')"),
            (level, "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'FOUNDATION', $2, 'Kelas X')"),
            (subject, "INSERT INTO m_academic.edu_subjects (id, scope_type, scope_id, code, name, category) VALUES ($1, 'FOUNDATION', $2, 'MTK', 'Matematika', 'UMUM')"),
        ] {
            sqlx::query(sql).bind(id).bind(ws.foundation).execute(&pool).await.expect("basic data");
        }
        for (id, sql) in [
            (outlet, "INSERT INTO m_pos.pos_outlets (id, scope_type, scope_id, name, kind) VALUES ($1, 'INSTITUTION', $2, 'Kantin', 'KANTIN')"),
            (wave, "INSERT INTO m_students.ppdb_waves (id, scope_type, scope_id, name, track, opens_on, closes_on, quota) VALUES ($1, 'INSTITUTION', $2, 'Gelombang 1', 'REGULER', '2026-01-01', '2026-12-31', 10)"),
        ] {
            sqlx::query(sql).bind(id).bind(ws.institution).execute(&pool).await.expect("workspace data");
        }
    })
    .await;

    let (status, group) = call(
        &app,
        &ws.token,
        "POST",
        "/api/v1/academic/study-groups",
        json!({ "period_id": period, "grade_level_id": level, "name": "X-A", "group_type": "PRIMARY_HOMEROOM" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{group}");
    let teacher = json!({ "rows": [{ "nik": nik(), "full_name": "Guru", "birth_date": "1990-01-02", "gender": "L" }] });
    call(
        &app,
        &ws.token,
        "POST",
        "/api/v1/employees/import?dry_run=false",
        teacher,
    )
    .await;
    let (_, body) = call(
        &app,
        &ws.token,
        "GET",
        "/api/v1/refs/employees",
        Value::Null,
    )
    .await;
    let (status, body) = call(
        &app,
        &ws.token,
        "POST",
        "/api/v1/academic/teaching-assignments",
        json!({ "period_id": period, "subject_id": subject, "employee_id": body["data"][0]["id"], "study_group_id": group["data"]["id"], "weekly_hours": 4 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let product = json!({ "outlet_id": outlet, "sku": "a1", "name": "Buku", "price_minor": 500_000, "barcode": "8991234567890", "min_stock": 2, "unit": "PAK" });
    let (status, body) = call(
        &app,
        &ws.token,
        "POST",
        "/api/v1/pos/products",
        product.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let stored: (Option<String>, i32, String) = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT barcode, min_stock, unit FROM m_pos.pos_products WHERE scope_id = $1",
        )
        .bind(ws.institution)
        .fetch_one(&pool)
        .await
        .expect("product")
    })
    .await;
    assert_eq!(stored, (Some("8991234567890".into()), 2, "PAK".into()));
    // An outlet of another workspace is refused.
    let other = workspace(&state, &pool).await;
    let (status, body) = call(&app, &other.token, "POST", "/api/v1/pos/products", product).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "REFERENCE_NOT_FOUND");

    let applicant =
        json!({ "wave_id": wave, "nik": nik(), "full_name": "Calon", "birth_date": "2012-01-02" });
    let uri = "/api/v1/students/ppdb-applications";
    let (status, body) = call(&app, &ws.token, "POST", uri, applicant.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["data"]["registration_number"]
            .as_str()
            .is_some_and(|number| number.starts_with("REG/")),
        "{body}"
    );
    let (status, _) = call(&app, &other.token, "POST", uri, applicant).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

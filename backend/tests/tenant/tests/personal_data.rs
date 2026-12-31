//! F1.06: personal data protection. Per-module masking (students, employees, applicants),
//! audited full views, private files with ≤ 10-minute download links, and
//! audit retention/anonymization. Real database; skipped without `DATABASE_URL`.
mod common;

/// The retention job cleans the whole installation, so the tests that run it take turns.
static RETENTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

use axum::{
    Router,
    body::Body,
    extract::{Path, Request, State},
    http::{Method, StatusCode},
    middleware::from_fn_with_state,
};
use base64::Engine;
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, JwtClaims, tenant_scope};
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

fn tenant_for(scope: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope),
        bypass: false,
    }
}

async fn setup() -> Option<(AppState, PgPool, tempdir::Dir)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji data pribadi dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let dir = tempdir::Dir::new();
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.revalidate_sessions = false;
    config.private_storage_dir = dir.path.clone();
    Some((AppState::new(pool.clone(), config), pool, dir))
}

/// A temporary directory deleted when the test finishes.
mod tempdir {
    pub struct Dir {
        pub path: std::path::PathBuf,
    }
    impl Dir {
        pub fn new() -> Self {
            let path = std::env::temp_dir().join(format!("edutren-uji-{}", uuid::Uuid::now_v7()));
            std::fs::create_dir_all(&path).expect("direktori uji");
            Self { path }
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

fn auth_with(scope: Uuid, user: Uuid, permissions: &[&str]) -> AuthContext {
    let mut auth = AuthContext::system(user, None, Some(scope));
    auth.role_code = Some("STAFF".into());
    auth.permissions = Some(permissions.iter().map(|p| p.to_string()).collect());
    auth
}

async fn audit_count(pool: &PgPool, entity: Uuid, action: &str) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM core_audit_logs WHERE entity_id = $1 AND action = $2",
        )
        .bind(entity)
        .bind(action)
        .fetch_one(pool)
        .await
        .expect("hitung audit")
    })
    .await
}

#[tokio::test]
async fn daftar_dimasker_untuk_peran_baca_dan_tampilan_penuh_teraudit() {
    let Some((state, pool, _dir)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let student = Uuid::now_v7();
    let employee = Uuid::now_v7();
    let applicant = Uuid::now_v7();
    let nik = format!("32{}", &Uuid::now_v7().simple().to_string()[18..]);
    let nik: String = nik
        .chars()
        .map(|c| {
            c.to_digit(16)
                .map_or('0', |d| char::from(b'0' + (d % 10) as u8))
        })
        .take(16)
        .collect();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, birth_place, address)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2012-01-01', 'Bandung', 'Jl. Mawar 1')",
        )
        .bind(student)
        .bind(scope)
        .bind(&nik)
        .execute(&pool)
        .await
        .expect("siswa uji");
        sqlx::query(
            "INSERT INTO m_employees.mod_employees
                 (id, scope_type, scope_id, nik, full_name, birth_date, phone, email)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Pegawai Uji', '1990-01-01', '081234567890', 'guru@uji.test')",
        )
        .bind(employee)
        .bind(scope)
        .bind(&nik)
        .execute(&pool)
        .await
        .expect("pegawai uji");
        sqlx::query(
            "INSERT INTO m_recruitment.mod_applicants
                 (id, scope_type, scope_id, full_name, email, phone, position)
             VALUES ($1, 'INSTITUTION', $2, 'Pelamar Uji', 'pelamar@uji.test', '089876543210', 'Guru')",
        )
        .bind(applicant)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("pelamar uji");
    })
    .await;

    let tail = &nik[nik.len() - 4..];
    let reader = auth_with(scope, user, &["ACADEMIC_READ", "HR_READ"]);
    let writer = auth_with(
        scope,
        user,
        &["ACADEMIC_READ", "ACADEMIC_WRITE", "HR_READ", "HR_WRITE"],
    );

    // Students: list.
    let rows = tenant::scope(
        tenant_for(scope),
        mod_students::list(
            State(state.clone()),
            reader.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar siswa (baca)");
    let row = rows.0.data.iter().find(|r| r.id == student).expect("baris");
    assert_eq!(row.nik, format!("****{tail}"));
    let rows = tenant::scope(
        tenant_for(scope),
        mod_students::list(
            State(state.clone()),
            writer.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar siswa (tulis)");
    let row = rows.0.data.iter().find(|r| r.id == student).expect("baris");
    assert_eq!(row.nik, nik);

    // Students: detail. Read-only is masked without audit; write is full + PII_VIEWED.
    let detail = tenant::scope(
        tenant_for(scope),
        mod_students::get_one(State(state.clone()), reader.clone(), Path(student)),
    )
    .await
    .expect("detail siswa (baca)");
    assert_eq!(detail.0.data.nik, format!("****{tail}"));
    assert_eq!(detail.0.data.address.as_deref(), Some("••••"));
    assert_eq!(detail.0.data.birth_place.as_deref(), Some("••••"));
    assert_eq!(audit_count(&pool, student, "PII_VIEWED").await, 0);
    let detail = tenant::scope(
        tenant_for(scope),
        mod_students::get_one(State(state.clone()), writer.clone(), Path(student)),
    )
    .await
    .expect("detail siswa (tulis)");
    assert_eq!(detail.0.data.nik, nik);
    assert_eq!(detail.0.data.address.as_deref(), Some("Jl. Mawar 1"));
    assert_eq!(audit_count(&pool, student, "PII_VIEWED").await, 1);

    // Pegawai: detail penuh teraudit; baca-saja dimasker.
    let detail = tenant::scope(
        tenant_for(scope),
        mod_employees::get_one(State(state.clone()), reader.clone(), Path(employee)),
    )
    .await
    .expect("detail pegawai (baca)");
    assert_eq!(detail.0.data.nik, format!("****{tail}"));
    assert_eq!(detail.0.data.phone.as_deref(), Some("****7890"));
    assert_eq!(audit_count(&pool, employee, "PII_VIEWED").await, 0);
    let detail = tenant::scope(
        tenant_for(scope),
        mod_employees::get_one(State(state.clone()), writer.clone(), Path(employee)),
    )
    .await
    .expect("detail pegawai (tulis)");
    assert_eq!(detail.0.data.nik, nik);
    assert_eq!(audit_count(&pool, employee, "PII_VIEWED").await, 1);

    // Applicants: contact masked for HR_READ, full for HR_WRITE.
    let rows = tenant::scope(
        tenant_for(scope),
        mod_recruitment::list(
            State(state.clone()),
            reader.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar pelamar (baca)");
    let row = rows
        .0
        .data
        .iter()
        .find(|r| r.id == applicant)
        .expect("pelamar");
    assert_eq!(row.email.as_deref(), Some("p***@uji.test"));
    assert_eq!(row.phone.as_deref(), Some("****3210"));
    let rows = tenant::scope(
        tenant_for(scope),
        mod_recruitment::list(
            State(state.clone()),
            writer.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar pelamar (tulis)");
    let row = rows
        .0
        .data
        .iter()
        .find(|r| r.id == applicant)
        .expect("pelamar");
    assert_eq!(row.email.as_deref(), Some("pelamar@uji.test"));

    tenant::scope(bypass(), async {
        for sql in [
            "DELETE FROM m_students.mod_students WHERE id = $1",
            "DELETE FROM m_employees.mod_employees WHERE id = $1",
            "DELETE FROM m_recruitment.mod_applicants WHERE id = $1",
        ] {
            for id in [student, employee, applicant] {
                let _ = sqlx::query(sql).bind(id).execute(&pool).await;
            }
        }
    })
    .await;
}

fn app(state: &AppState) -> Router {
    Router::new()
        .nest("/api/v1/files", edutren_core::files::router())
        .nest(
            "/api/v1/persons",
            edutren_core::documents::router().merge(edutren_core::photos::router()),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone())
}

fn token(state: &AppState, user: Uuid, scope: Uuid, permissions: &[&str]) -> String {
    let claims = JwtClaims {
        sub: user,
        ctx_type: Some(edutren_core::middleware::ContextScopeType::Institution),
        ctx_id: Some(scope),
        foundation_id: None,
        institution_id: Some(scope),
        role_code: Some("STAFF".into()),
        is_superadmin: false,
        token_version: 0,
        permissions: Some(permissions.iter().map(|p| p.to_string()).collect()),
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

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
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
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    (status, headers, bytes)
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn berkas_privat_tautan_sepuluh_menit_dan_izin() {
    let Some((state, pool, dir)) = setup().await else {
        return;
    };
    let app = app(&state);
    let scope = Uuid::now_v7();
    let other_scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pengunggah Uji', 'x')",
        )
        .bind(user)
        .bind(format!("berkas-{}@uji.test", user.simple()))
        .execute(&pool)
        .await
        .expect("pengguna uji");
    })
    .await;
    let writer = token(&state, user, scope, &["MANAGE"]);
    let reader = token(&state, user, scope, &["HR_READ"]);
    let finance = token(&state, user, scope, &["FINANCE_READ"]);
    let stranger = token(&state, user, other_scope, &["MANAGE"]);
    let content = b"%PDF-1.4 KTP uji".to_vec();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&content);
    let upload_body = |purpose: &str| {
        json!({
            "purpose": purpose,
            "file_name": "KTP Budi.pdf",
            "mime_type": "application/pdf",
            "content_base64": format!("data:application/pdf;base64,{encoded}"),
        })
    };

    // Upload needs write permission for the file's purpose.
    let (status, _, body) = call(
        &app,
        Method::POST,
        "/api/v1/files",
        Some(&reader),
        Some(upload_body("PERSON_DOCUMENT")),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", json_of(&body));
    let (status, _, body) = call(
        &app,
        Method::POST,
        "/api/v1/files",
        Some(&writer),
        Some(json!({
            "purpose": "PERSON_DOCUMENT",
            "file_name": "x.exe",
            "mime_type": "application/x-msdownload",
            "content_base64": encoded,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", json_of(&body));
    assert_eq!(json_of(&body)["error"]["code"], "FILE_TYPE_NOT_ALLOWED");
    // HTML/SVG claiming to be PNG is rejected based on its content signature (F1.10).
    let (status, _, body) = call(
        &app,
        Method::POST,
        "/api/v1/files",
        Some(&writer),
        Some(json!({
            "purpose": "PERSON_DOCUMENT",
            "file_name": "foto.png",
            "mime_type": "image/png",
            "content_base64": base64::engine::general_purpose::STANDARD
                .encode(b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'/>"),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", json_of(&body));
    assert_eq!(json_of(&body)["error"]["code"], "FILE_CONTENT_MISMATCH");
    let (status, _, body) = call(
        &app,
        Method::POST,
        "/api/v1/files",
        Some(&writer),
        Some(upload_body("PERSON_DOCUMENT")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    let file_id: Uuid = json_of(&body)["data"]["id"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .expect("id berkas");
    assert_eq!(
        audit_count(&pool, file_id, "PRIVATE_FILE_UPLOADED").await,
        1
    );
    // Stored in the private directory, not the database, without the original name.
    let stored: Vec<_> = walk(&dir.path);
    assert_eq!(stored.len(), 1);
    assert!(!stored[0].to_string_lossy().contains("Budi"));
    assert_eq!(std::fs::read(&stored[0]).unwrap(), content);
    {
        use std::os::unix::fs::PermissionsExt;
        let parent = stored[0].parent().expect("direktori");
        for path in [parent, dir.path.as_path()] {
            let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{}", path.display());
        }
    }

    // Link: the purpose's read permission; other workspaces do not see the file.
    let (status, _, _) = call(
        &app,
        Method::POST,
        &format!("/api/v1/files/{file_id}/link"),
        Some(&finance),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = call(
        &app,
        Method::POST,
        &format!("/api/v1/files/{file_id}/link"),
        Some(&stranger),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/files/{file_id}/link"),
        Some(&reader),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    let link = json_of(&body);
    let url = link["data"]["url"].as_str().expect("url").to_string();
    let expires: chrono::DateTime<chrono::Utc> = link["data"]["expires_at"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .expect("expires_at");
    let ttl = (expires - chrono::Utc::now()).num_seconds();
    assert!((590..=600).contains(&ttl), "umur tautan {ttl} detik");
    assert_eq!(
        audit_count(&pool, file_id, "PRIVATE_FILE_LINK_ISSUED").await,
        1
    );

    // Download without a session: the token proves permission.
    let (status, headers, bytes) = call(&app, Method::GET, &url, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, content);
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(headers["content-type"], "application/pdf");
    assert!(
        headers["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );

    // A tampered, expired (>10 minutes), or too long-lived token: rejected.
    let mut tampered = url.clone();
    tampered.pop();
    tampered.push(if url.ends_with('A') { 'B' } else { 'A' });
    let (status, _, body) = call(&app, Method::GET, &tampered, None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json_of(&body)["error"]["code"], "FILE_LINK_INVALID");
    let now = chrono::Utc::now().timestamp();
    let expired =
        edutren_core::files::sign_link(&state.config.jwt_access_secret, file_id, user, now - 1);
    let (status, _, body) = call(
        &app,
        Method::GET,
        &format!("/api/v1/files/download/{expired}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json_of(&body)["error"]["code"], "FILE_LINK_EXPIRED");
    let too_long =
        edutren_core::files::sign_link(&state.config.jwt_access_secret, file_id, user, now + 3600);
    let (status, _, _) = call(
        &app,
        Method::GET,
        &format!("/api/v1/files/download/{too_long}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Identity documents must reference a private file with the matching purpose.
    let person = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             VALUES ($1, $2, 'Orang Uji', '1990-01-01')",
        )
        .bind(person)
        .bind(format!("99{:014}", person.as_u128() % 100_000_000_000_000))
        .execute(&pool)
        .await
        .expect("orang uji");
        sqlx::query(
            "INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id)
             VALUES ($1, $2, 'EMPLOYEE', 'INSTITUTION', $3)",
        )
        .bind(Uuid::now_v7())
        .bind(person)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("peran uji");
    })
    .await;
    let doc = |file_key: String| {
        json!({
            "kind": "KTP",
            "file_key": file_key,
            "file_name": "KTP.pdf",
            "mime_type": "application/pdf",
            "size_bytes": 16,
        })
    };
    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/persons/{person}/documents"),
        Some(&writer),
        Some(doc(format!("data:application/pdf;base64,{encoded}"))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", json_of(&body));
    assert_eq!(json_of(&body)["error"]["code"], "PRIVATE_FILE_REQUIRED");
    let (status, _, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/persons/{person}/documents"),
        Some(&writer),
        Some(doc(format!("file:{}", Uuid::now_v7()))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", json_of(&body));
    assert_eq!(json_of(&body)["error"]["code"], "PRIVATE_FILE_NOT_FOUND");

    tenant::scope(bypass(), async {
        let _ = sqlx::query("DELETE FROM core_persons WHERE id = $1")
            .bind(person)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM core_private_files WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
            .bind(user)
            .execute(&pool)
            .await;
    })
    .await;
}

/// (id, nik, name, phone, address) for the anonymization test.
type PersonRow = (Uuid, String, String, Option<String>, Option<String>);

/// Forms of academic records and letters store their files here too; a receipt can be opened
/// again by the employee who sent it in, and by nobody else without a finance role.
#[tokio::test]
async fn lampiran_catatan_dan_nota_sendiri() {
    let Some((state, pool, _dir)) = setup().await else {
        return;
    };
    let app = app(&state);
    let scope = Uuid::now_v7();
    let [user, colleague] = [(); 2].map(|()| Uuid::now_v7());
    tenant::scope(bypass(), async {
        for id in [user, colleague] {
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ($1, $2, 'Pengunggah Uji', 'x')",
            )
            .bind(id)
            .bind(format!("lampiran-{}@uji.test", id.simple()))
            .execute(&pool)
            .await
            .expect("pengguna uji");
        }
    })
    .await;
    let as_role = |id: Uuid, permission: &str| token(&state, id, scope, &[permission]);
    let post = async |who: &str, path: String, body: Option<Value>| {
        let (status, _, bytes) = call(&app, Method::POST, &path, Some(who), body).await;
        (status, json_of(&bytes))
    };
    let file = |purpose: &str, mime: &str, content: &[u8]| {
        Some(json!({
            "purpose": purpose, "file_name": "berkas", "mime_type": mime,
            "content_base64": base64::engine::general_purpose::STANDARD.encode(content),
        }))
    };
    let files = || "/api/v1/files".to_string();
    let link = |answer: &Value| {
        let id = answer["data"]["id"].as_str().expect("id berkas");
        format!("/api/v1/files/{id}/link")
    };

    let teacher = as_role(user, "ACADEMIC_WRITE");
    let epub = [
        &b"PK\x03\x04"[..],
        &[0; 26],
        b"mimetypeapplication/epub+zip",
    ]
    .concat();
    let (status, book) = post(
        &teacher,
        files(),
        file("ACADEMIC_ATTACHMENT", "application/epub+zip", &epub),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{book}");
    let (status, _) = post(&as_role(colleague, "ACADEMIC_READ"), link(&book), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post(&as_role(colleague, "FINANCE_READ"), link(&book), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let clerk = as_role(user, "LETTER_PROCESS");
    let pdf = b"%PDF-1.4 surat";
    let (status, scan) = post(
        &clerk,
        files(),
        file("LETTER_ATTACHMENT", "application/pdf", pdf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{scan}");
    // The uploader is the same person, but a role in teaching does not open letters.
    let (status, _) = post(&teacher, link(&scan), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, refused) = post(
        &clerk,
        files(),
        file("LETTER_ATTACHMENT", "application/epub+zip", &epub),
    )
    .await;
    assert_eq!(
        refused["error"]["code"], "FILE_TYPE_NOT_ALLOWED",
        "{status}"
    );

    let employee = as_role(user, "SELF_SERVICE");
    let (status, receipt) = post(
        &employee,
        files(),
        file("EXPENSE_RECEIPT", "application/pdf", pdf),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    let (status, _) = post(&employee, link(&receipt), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post(&as_role(colleague, "SELF_SERVICE"), link(&receipt), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let reference = format!("file:{}", receipt["data"]["id"].as_str().unwrap());
    let digest = tenant::scope(
        tenant_for(scope),
        edutren_core::files::stored_digest(&pool, "INSTITUTION", scope, &reference),
    )
    .await
    .unwrap();
    assert_eq!(digest.as_deref(), receipt["data"]["sha256"].as_str());
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("baca direktori").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

#[tokio::test]
async fn retensi_audit_dan_anonimisasi_data_terhapus() {
    let _turn = RETENTION.lock().await;
    let _guard = common::lock_security_settings().await;
    let Some((state, pool, _dir)) = setup().await else {
        return;
    };
    let old_audit = Uuid::now_v7();
    let recent_audit = Uuid::now_v7();
    let old_person = Uuid::now_v7();
    let fresh_person = Uuid::now_v7();
    let user = Uuid::now_v7();
    let before: (i32, i32) = tenant::scope(bypass(), async {
        let before = sqlx::query_as(
            "SELECT audit_retention_days, deleted_person_retention_days
               FROM core_security_settings WHERE id = 1",
        )
        .fetch_one(&pool)
        .await
        .expect("setelan");
        sqlx::query(
            "UPDATE core_security_settings
                SET audit_retention_days = 365, deleted_person_retention_days = 30
              WHERE id = 1",
        )
        .execute(&pool)
        .await
        .expect("setelan uji");
        for (id, age) in [(old_audit, "500 days"), (recent_audit, "1 day")] {
            sqlx::query(&format!(
                "INSERT INTO core_audit_logs (id, entity_table, entity_id, action, created_at)
                 VALUES ($1, 'uji_retensi', $1, 'UJI', NOW() - INTERVAL '{age}')"
            ))
            .bind(id)
            .execute(&pool)
            .await
            .expect("audit uji");
        }
        for (id, age) in [(old_person, "60 days"), (fresh_person, "1 day")] {
            sqlx::query(&format!(
                "INSERT INTO core_persons
                     (id, nik, full_name, birth_place, birth_date, gender, phone, address_line, deleted_at)
                 VALUES ($1, $2, 'Orang Terhapus', 'Garut', '2000-02-02', 'L', '0811', 'Jl. A',
                         NOW() - INTERVAL '{age}')"
            ))
            .bind(id)
            .bind(&id.simple().to_string()[..16])
            .execute(&pool)
            .await
            .expect("orang uji");
        }
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pengguna Retensi', 'x')",
        )
        .bind(user)
        .bind(format!("retensi-{}@uji.test", user.simple()))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO core_refresh_tokens (id, user_id, token_hash, expires_at)
             VALUES ($1, $2, $3, NOW() - INTERVAL '40 days')",
        )
        .bind(Uuid::now_v7())
        .bind(user)
        .bind(format!("retensi-{}", user.simple()))
        .execute(&pool)
        .await
        .expect("refresh token uji");
        before
    })
    .await;

    // Without the purge marker, audit logs stay append-only even when old.
    let direct = tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_audit_logs WHERE id = $1")
            .bind(old_audit)
            .execute(&pool)
            .await
    })
    .await;
    assert!(direct.is_err(), "hapus langsung harus ditolak trigger");
    // With the marker but rows < 365 days old: still rejected (hard lower bound).
    let guarded = tenant::scope(bypass(), async {
        let mut tx = pool.begin().await.expect("tx");
        sqlx::query("SELECT set_config('edutren.audit_purge', 'on', true)")
            .execute(&mut *tx)
            .await
            .expect("penanda");
        sqlx::query("DELETE FROM core_audit_logs WHERE id = $1")
            .bind(recent_audit)
            .execute(&mut *tx)
            .await
    })
    .await;
    assert!(guarded.is_err(), "audit muda tidak boleh dihapus");

    let report = edutren_core::scheduler::jobs::data_retention(&state, chrono::Utc::now())
        .await
        .expect("retensi");
    assert!(report.audit_logs >= 1);
    assert!(report.refresh_tokens >= 1);
    assert!(report.persons_anonymized >= 1);

    let (old_left, recent_left, tokens_left): (i64, i64, i64) = tenant::scope(bypass(), async {
        let count = |sql: &'static str, id: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_scalar::<_, i64>(sql)
                    .bind(id)
                    .fetch_one(&pool)
                    .await
                    .expect("hitung")
            }
        };
        (
            count(
                "SELECT COUNT(*) FROM core_audit_logs WHERE id = $1",
                old_audit,
            )
            .await,
            count(
                "SELECT COUNT(*) FROM core_audit_logs WHERE id = $1",
                recent_audit,
            )
            .await,
            count(
                "SELECT COUNT(*) FROM core_refresh_tokens WHERE user_id = $1",
                user,
            )
            .await,
        )
    })
    .await;
    assert_eq!(old_left, 0, "audit > retensi dihapus");
    assert_eq!(recent_left, 1, "audit dalam retensi tetap");
    assert_eq!(tokens_left, 0, "refresh token usang dihapus");

    let persons: Vec<PersonRow> = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT id, nik, full_name, phone, address_line FROM core_persons
                  WHERE id = ANY($1)",
        )
        .bind(vec![old_person, fresh_person])
        .fetch_all(&pool)
        .await
        .expect("orang")
    })
    .await;
    for (id, nik, name, phone, address) in persons {
        if id == old_person {
            assert_eq!(name, edutren_core::scheduler::jobs::ANONYMIZED_NAME);
            assert!(nik.starts_with('X'));
            assert!(phone.is_none() && address.is_none());
        } else {
            assert_eq!(name, "Orang Terhapus", "masa tunggu belum lewat");
            assert_eq!(phone.as_deref(), Some("0811"));
        }
    }

    tenant::scope(bypass(), async {
        let _ = sqlx::query(
            "UPDATE core_security_settings
                SET audit_retention_days = $1, deleted_person_retention_days = $2 WHERE id = 1",
        )
        .bind(before.0)
        .bind(before.1)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM core_persons WHERE id = ANY($1)")
            .bind(vec![old_person, fresh_person])
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
            .bind(user)
            .execute(&pool)
            .await;
    })
    .await;
}

#[tokio::test]
async fn kolom_berkas_modul_menolak_isi_mentah_dan_rujukan_asing() {
    let Some((state, _pool, _dir)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let hr = auth_with(scope, Uuid::now_v7(), &["HR_READ", "HR_WRITE"]);
    let applicant = |key: String| {
        axum::Json(
            serde_json::from_value(json!({
                "full_name": "Pelamar Berkas",
                "position": "Guru",
                "diploma_key": key,
            }))
            .expect("permintaan pelamar"),
        )
    };
    let raw = tenant::scope(
        tenant_for(scope),
        mod_recruitment::create(
            State(state.clone()),
            hr.clone(),
            applicant("data:application/pdf;base64,JVBERi0=".into()),
        ),
    )
    .await
    .expect_err("isi mentah ditolak");
    assert!(
        format!("{raw:?}").contains("PRIVATE_FILE_REQUIRED"),
        "{raw:?}"
    );
    let foreign = tenant::scope(
        tenant_for(scope),
        mod_recruitment::create(
            State(state.clone()),
            hr.clone(),
            applicant(format!("file:{}", Uuid::now_v7())),
        ),
    )
    .await
    .expect_err("rujukan asing ditolak");
    assert!(
        format!("{foreign:?}").contains("PRIVATE_FILE_NOT_FOUND"),
        "{foreign:?}"
    );
}

#[tokio::test]
async fn sk_pegawai_disimpan_privat_dan_diunduh_lewat_tautan() {
    let Some((state, pool, dir)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = Uuid::now_v7();
    let employee = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, NULL, 'STANDALONE', 'FORMAL', $2, 'Lembaga SK Privat')",
        )
        .bind(scope)
        .bind(format!("SKP-{}", &scope.simple().to_string()[20..]))
        .execute(&pool)
        .await
        .expect("lembaga uji");
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin SDM', 'x')",
        )
        .bind(user)
        .bind(format!("sdm-{}@uji.test", user.simple()))
        .execute(&pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO m_employees.mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Guru SK', '1990-01-01')",
        )
        .bind(employee)
        .bind(scope)
        .bind(format!("E{}", &employee.simple().to_string()[17..]))
        .execute(&pool)
        .await
        .expect("pegawai uji");
    })
    .await;
    let hr = auth_with(scope, user, &["HR_READ", "HR_WRITE"]);
    let content = b"%PDF-1.4 SK uji".to_vec();
    let data_url = format!(
        "data:application/pdf;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&content)
    );
    let request = serde_json::from_value(json!({
        "purpose": "OTHER",
        "decree_kind": "LAINNYA",
        "issuer_type": "EXTERNAL",
        "issuer_name": "Dinas Uji",
        "title": "SK Uji Privat",
        "file_key": data_url,
        "file_name": "sk.pdf",
        "mime_type": "application/pdf",
        "size_bytes": content.len(),
    }))
    .expect("permintaan SK");
    tenant::scope(
        tenant_for(scope),
        mod_employees::hr_admin::create_sk_document(
            State(state.clone()),
            hr.clone(),
            Path(employee),
            axum::Json(request),
        ),
    )
    .await
    .expect("SK dibuat");

    let (sk_id, file_key): (Uuid, String) = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT id, file_key FROM m_employees.hr_sk_documents WHERE employee_id = $1",
        )
        .bind(employee)
        .fetch_one(&pool)
        .await
        .expect("baris SK")
    })
    .await;
    assert!(
        file_key.starts_with("file:"),
        "isi SK tidak boleh di basis data"
    );
    assert_eq!(walk(&dir.path).len(), 1);

    let file = tenant::scope(
        tenant_for(scope),
        mod_employees::hr_admin::get_sk_file(
            State(state.clone()),
            hr.clone(),
            Path((employee, sk_id)),
        ),
    )
    .await
    .expect("tautan SK");
    assert!(file.0.data.data_url.is_none());
    let url = file.0.data.download_url.clone().expect("download_url");
    let (status, _, bytes) = call(&app(&state), Method::GET, &url, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, content);

    tenant::scope(bypass(), async {
        for sql in [
            "DELETE FROM m_employees.hr_sk_documents WHERE employee_id = $1",
            "DELETE FROM m_employees.mod_employees WHERE id = $1",
        ] {
            let _ = sqlx::query(sql).bind(employee).execute(&pool).await;
        }
        let _ = sqlx::query("DELETE FROM core_private_files WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM core_users WHERE id = $1")
            .bind(user)
            .execute(&pool)
            .await;
    })
    .await;
}

/// The smallest JPEG the server accepts: only its signature is checked.
fn photo_body(mark: u8) -> Value {
    let bytes = [0xFF, 0xD8, 0xFF, 0xE0, mark];
    json!({
        "mime_type": "image/jpeg",
        "content_base64": base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

#[tokio::test]
async fn profile_photos_belong_to_their_person_and_workspace() {
    let _turn = RETENTION.lock().await;
    let Some((state, pool, dir)) = setup().await else {
        return;
    };
    let app = app(&state);
    let (school, other_school) = (Uuid::now_v7(), Uuid::now_v7());
    let (account, admin) = (Uuid::now_v7(), Uuid::now_v7());
    let (person, pupil) = (Uuid::now_v7(), Uuid::now_v7());
    tenant::scope(bypass(), async {
        for (id, name) in [(person, "Wali Foto"), (pupil, "Siswa Foto")] {
            sqlx::query(
                "INSERT INTO core_persons (id, nik, full_name, birth_date)
                 VALUES ($1, $2, $3, '2010-01-01')",
            )
            .bind(id)
            .bind(format!("99{:014}", id.as_u128() % 100_000_000_000_000))
            .bind(name)
            .execute(&pool)
            .await
            .expect("orang uji");
        }
        for (id, linked) in [(account, Some(person)), (admin, None)] {
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ($1, $2, 'Akun Foto', 'x', $3)",
            )
            .bind(id)
            .bind(format!("foto-{}@uji.test", id.simple()))
            .bind(linked)
            .execute(&pool)
            .await
            .expect("akun uji");
        }
        for scope in [school, other_school] {
            sqlx::query(
                "INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id)
                 VALUES ($1, $2, 'STUDENT', 'INSTITUTION', $3)",
            )
            .bind(Uuid::now_v7())
            .bind(pupil)
            .bind(scope)
            .execute(&pool)
            .await
            .expect("peran uji");
        }
    })
    .await;
    let own = token(&state, account, school, &["SELF_SERVICE"]);
    let staff = token(&state, admin, school, &["MANAGE"]);
    let staff_elsewhere = token(&state, admin, other_school, &["MANAGE"]);
    let mine = format!("/api/v1/persons/{person}/photo");
    let pupils = format!("/api/v1/persons/{pupil}/photo");
    let both = format!("/api/v1/persons/photos?ids={person},{pupil}");
    let put = |uri: &str, token: &str, mark: u8| {
        let (app, uri, token) = (app.clone(), uri.to_string(), token.to_string());
        async move {
            call(
                &app,
                Method::PUT,
                &uri,
                Some(&token),
                Some(photo_body(mark)),
            )
            .await
        }
    };
    let photos = |token: &str| {
        let (app, uri, token) = (app.clone(), both.clone(), token.to_string());
        async move {
            json_of(&call(&app, Method::GET, &uri, Some(&token), None).await.2)["data"].clone()
        }
    };

    // Your own photo needs no staff permission; someone else's does.
    let (status, _, body) = put(&mine, &own, 1).await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    let (status, _, _) = put(&pupils, &own, 1).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Staff reach people on record here, not any id.
    let (status, _, body) = put(&pupils, &staff, 2).await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    let (status, _, body) = put(&mine, &staff_elsewhere, 3).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{}", json_of(&body));
    // The same pupil at another school has a photo of their own there.
    let (status, _, body) = put(&pupils, &staff_elsewhere, 4).await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    // A PDF is a fine document but not a photo.
    let (status, _, body) = call(
        &app,
        Method::PUT,
        &mine,
        Some(&own),
        Some(json!({ "mime_type": "application/pdf", "content_base64": "JVBERi0=" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", json_of(&body));

    // The links work without a session, and only show people the caller may see.
    let seen = photos(&own).await;
    assert!(seen[pupil.to_string()].is_null(), "{seen}");
    let link = seen[person.to_string()]
        .as_str()
        .expect("tautan")
        .to_string();
    let (status, headers, bytes) = call(&app, Method::GET, &link, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "image/jpeg");
    assert_eq!(bytes.last(), Some(&1));
    assert_eq!(
        photos(&staff).await.as_object().map(|all| all.len()),
        Some(2)
    );

    // Replacing and removing leave no old file behind.
    assert_eq!(walk(&dir.path).len(), 3);
    let (status, _, _) = put(&mine, &own, 5).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(walk(&dir.path).len(), 3);
    let (status, _, _) = call(&app, Method::DELETE, &mine, Some(&own), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(walk(&dir.path).len(), 2);
    assert_eq!(photos(&own).await, json!({}));
    let (status, _, _) = call(&app, Method::DELETE, &mine, Some(&own), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A rejected photo is no longer shown.
    tenant::scope(bypass(), async {
        sqlx::query("UPDATE core_person_documents SET status = 'REJECTED' WHERE person_id = $1")
            .bind(pupil)
            .execute(&pool)
            .await
            .expect("tolak foto");
    })
    .await;
    assert_eq!(photos(&staff).await, json!({}));

    // Once the data of a deleted person is anonymized, their photos are gone everywhere.
    tenant::scope(bypass(), async {
        sqlx::query(
            "UPDATE core_persons SET deleted_at = NOW() - INTERVAL '30 years' WHERE id = $1",
        )
        .bind(pupil)
        .execute(&pool)
        .await
        .expect("hapus orang");
    })
    .await;
    edutren_core::scheduler::jobs::data_retention(&state, chrono::Utc::now())
        .await
        .expect("retensi");
    assert_eq!(walk(&dir.path).len(), 0);
    tenant::scope(bypass(), async {
        for sql in [
            "DELETE FROM core_users WHERE person_id = $1",
            "DELETE FROM core_persons WHERE id = $1",
        ] {
            for id in [person, pupil] {
                let _ = sqlx::query(sql).bind(id).execute(&pool).await;
            }
        }
    })
    .await;
}

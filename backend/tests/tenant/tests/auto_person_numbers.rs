//! NIS siswa dan nomor induk pegawai: kosong → diterbitkan dari format, diisi → dipakai apa
//! adanya dan tidak ditimpa. Basis data nyata; dilewati tanpa `DATABASE_URL`.
mod common;

use axum::{
    Router, body::Body, extract::Request, http::StatusCode, middleware::from_fn_with_state,
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{JwtClaims, tenant_scope};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    admin: String,
    /// Dipakai untuk membuat NIK yang unik per panggilan.
    nik_seed: String,
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji nomor otomatis dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/api/v1/employees", mod_employees::router())
        .nest("/api/v1/students", mod_students::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let [scope, user] = [(); 2].map(|()| Uuid::now_v7());
    let tail = scope.simple().to_string()[20..].to_string();
    let statements = [
        format!(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name) VALUES
                 ('{scope}', 'STANDALONE', 'FORMAL', 'N{tail}', 'Madrasah Uji Nomor')"
        ),
        format!(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ('{user}', 'nomor-{tail}@uji.test', 'Penguji', 'x')"
        ),
        format!(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             SELECT gen_random_uuid(), 'INSTITUTION', '{scope}', code
             FROM unnest(ARRAY['students', 'employees']) code"
        ),
    ];
    let bypass = TenantContext {
        bypass: true,
        ..TenantContext::default()
    };
    tenant::scope(bypass, async {
        for sql in statements {
            sqlx::query(&sql)
                .execute(&pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        }
    })
    .await;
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
    let admin = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
    )
    .expect("token uji");
    let nik_seed = scope
        .as_bytes()
        .iter()
        .map(|byte| char::from(b'0' + byte % 10))
        .collect();
    Some(World {
        app,
        admin,
        nik_seed,
    })
}

impl World {
    /// Unik per panggilan: 16 digit dari seed dan penghitung.
    fn nik(&self, index: usize) -> String {
        format!("{}{:04}", &self.nik_seed[..12], index)
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        let request = Request::builder()
            .method("POST")
            .uri(format!("/api/v1{path}"))
            .header("authorization", format!("Bearer {}", self.admin))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("request uji");
        let response = self.app.clone().oneshot(request).await.expect("router uji");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let answer: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        assert_eq!(status, StatusCode::OK, "POST {path}: {answer}");
        answer["data"].clone()
    }
}

fn student(nik: String) -> Value {
    json!({"nik": nik, "full_name": "Siswa Uji", "birth_date": "2008-03-02"})
}

fn employee(nik: String, member_number: Option<&str>) -> Value {
    let mut form = json!({
        "nik": nik,
        "full_name": "Pegawai Uji",
        "birth_date": "1990-08-23",
        "birth_place": "Bandung",
        "gender": "P",
        "marital_status": "BELUM KAWIN",
        "gtk_type": "GURU",
        "position": "Guru",
        "educations": [
            {"level": "SD/MI", "school_name": "SDN 1", "year_out": 2002, "diploma_key": "sd.pdf"},
            {"level": "S1", "school_name": "UPI", "year_in": 2008, "year_out": 2012,
             "diploma_number": "1234", "diploma_key": "s1.pdf"}
        ]
    });
    if let Some(number) = member_number {
        form["member_number"] = json!(number);
    }
    form
}

#[tokio::test]
async fn nis_kosong_diterbitkan_dan_berurutan_unik() {
    let Some(world) = world().await else {
        return;
    };
    let first = world.post("/students", student(world.nik(1))).await;
    let second = world.post("/students", student(world.nik(2))).await;
    let first_nis = first["nis"].as_str().expect("NIS terbit");
    let second_nis = second["nis"].as_str().expect("NIS terbit");
    assert!(!first_nis.is_empty());
    assert_ne!(first_nis, second_nis);
}

#[tokio::test]
async fn nis_yang_diisi_dipakai_apa_adanya() {
    let Some(world) = world().await else {
        return;
    };
    let mut form = student(world.nik(3));
    form["nis"] = json!("LAMA-2019-007");
    let row = world.post("/students", form).await;
    assert_eq!(row["nis"], "LAMA-2019-007");
}

#[tokio::test]
async fn nomor_induk_pegawai_diterbitkan_bila_kosong() {
    let Some(world) = world().await else {
        return;
    };
    let issued = world.post("/employees", employee(world.nik(4), None)).await;
    let other = world.post("/employees", employee(world.nik(5), None)).await;
    let issued_number = issued["member_number"].as_str().expect("nomor terbit");
    assert!(!issued_number.is_empty());
    assert_ne!(issued_number, other["member_number"].as_str().unwrap());
}

#[tokio::test]
async fn nomor_induk_pegawai_yang_diisi_tidak_ditimpa() {
    let Some(world) = world().await else {
        return;
    };
    let row = world
        .post("/employees", employee(world.nik(6), Some("PEG-77")))
        .await;
    assert_eq!(row["member_number"], "PEG-77");
}

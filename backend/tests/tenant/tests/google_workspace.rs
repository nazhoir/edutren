//! Google Workspace against a fake Google on localhost: who may connect and use which Workspace,
//! what an admin can do to an account, and what owners do for themselves. Real database; skipped
//! when `DATABASE_URL` is unset.

mod common;

use std::sync::{Arc, Mutex, OnceLock};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{Duration, Utc};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use edutren_identity::auth::hash_password;
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// Made at run time, so no private key sits in the repository.
fn service_key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| {
        let output = std::process::Command::new("openssl")
            .args([
                "genpkey",
                "-algorithm",
                "RSA",
                "-pkeyopt",
                "rsa_keygen_bits:2048",
            ])
            .output()
            .expect("openssl untuk kunci uji");
        assert!(output.status.success());
        String::from_utf8(output.stdout).expect("PEM")
    })
}

/// One fake Google Workspace. Its admin is `admin@<domain>`.
#[derive(Default)]
struct Google {
    users: Vec<Value>,
    passwords: Vec<(String, String)>,
    units: Vec<String>,
    members: Vec<(String, String)>,
    domain: String,
    refuse_token: bool,
}

type Fake = Arc<Mutex<Google>>;

fn google_error(status: StatusCode, reason: &str) -> Response {
    let body = json!({ "error": { "message": reason, "errors": [{ "reason": reason }] } });
    (status, Json(body)).into_response()
}

fn person(domain: &str, local: &str, name: &str, unit: &str) -> Value {
    json!({
        "id": format!("g-{local}-{domain}"),
        "primaryEmail": format!("{local}@{domain}"),
        "name": { "fullName": name },
        "orgUnitPath": unit,
        "suspended": false,
        "isAdmin": local == "admin",
        "customerId": format!("C-{domain}"),
    })
}

async fn fake_users(State(fake): State<Fake>, Query(q): Query<Value>) -> Json<Value> {
    let fake = fake.lock().unwrap();
    let query = q["query"].as_str().unwrap_or_default();
    let users: Vec<&Value> = fake
        .users
        .iter()
        .filter(|user| {
            query
                .strip_prefix("orgUnitPath='")
                .and_then(|rest| rest.split('\'').next())
                .is_none_or(|unit| user["orgUnitPath"].as_str().unwrap().starts_with(unit))
        })
        .collect();
    Json(json!({ "users": users }))
}

async fn fake_create(State(fake): State<Fake>, Json(body): Json<Value>) -> Response {
    let mut fake = fake.lock().unwrap();
    let email = body["primaryEmail"].as_str().unwrap().to_string();
    if fake
        .users
        .iter()
        .any(|user| user["primaryEmail"] == email.as_str())
    {
        return google_error(StatusCode::CONFLICT, "duplicate");
    }
    assert_eq!(body["changePasswordAtNextLogin"], true);
    let (local, domain) = email.split_once('@').unwrap();
    let name = format!(
        "{} {}",
        body["name"]["givenName"].as_str().unwrap(),
        body["name"]["familyName"].as_str().unwrap()
    );
    let user = person(domain, local, &name, body["orgUnitPath"].as_str().unwrap());
    fake.passwords
        .push((email.clone(), body["password"].as_str().unwrap().into()));
    fake.users.push(user.clone());
    Json(user).into_response()
}

fn position(fake: &Google, key: &str) -> Option<usize> {
    fake.users
        .iter()
        .position(|user| user["id"] == key || user["primaryEmail"] == key)
}

async fn fake_user(State(fake): State<Fake>, Path(key): Path<String>) -> Response {
    let fake = fake.lock().unwrap();
    match position(&fake, &key) {
        Some(at) => Json(fake.users[at].clone()).into_response(),
        None => google_error(StatusCode::NOT_FOUND, "notFound"),
    }
}

async fn fake_patch(
    State(fake): State<Fake>,
    Path(key): Path<String>,
    Json(change): Json<Value>,
) -> Response {
    let mut fake = fake.lock().unwrap();
    let Some(at) = position(&fake, &key) else {
        return google_error(StatusCode::NOT_FOUND, "notFound");
    };
    for field in ["suspended", "orgUnitPath"] {
        if !change[field].is_null() {
            fake.users[at][field] = change[field].clone();
        }
    }
    if let Some(password) = change["password"].as_str() {
        assert_eq!(change["changePasswordAtNextLogin"], true);
        let email = fake.users[at]["primaryEmail"].as_str().unwrap().to_string();
        fake.passwords.push((email, password.into()));
    }
    Json(fake.users[at].clone()).into_response()
}

async fn start_google(domain: &str) -> (String, Fake) {
    let fake: Fake = Arc::new(Mutex::new(Google {
        users: vec![person(domain, "admin", "Admin Workspace", "/")],
        units: vec!["/Siswa".into()],
        domain: domain.into(),
        ..Google::default()
    }));
    let directory = Router::new()
        .route("/users", get(fake_users).post(fake_create))
        .route("/users/{key}", get(fake_user).patch(fake_patch))
        .route(
            "/customer/my_customer/domains",
            get(|State(fake): State<Fake>| async move {
                let domain = fake.lock().unwrap().domain.clone();
                Json(json!({ "domains": [
                    { "domainName": domain, "isPrimary": true, "verified": true },
                    { "domainName": format!("belum.{domain}"), "verified": false },
                ] }))
            }),
        )
        .route(
            "/customer/my_customer/orgunits",
            get(|State(fake): State<Fake>| async move {
                let units: Vec<Value> = fake
                    .lock()
                    .unwrap()
                    .units
                    .iter()
                    .map(|path| json!({ "name": path.rsplit('/').next(), "orgUnitPath": path }))
                    .collect();
                Json(json!({ "organizationUnits": units }))
            })
            .post(
                |State(fake): State<Fake>, Json(body): Json<Value>| async move {
                    let path = format!(
                        "{}/{}",
                        body["parentOrgUnitPath"].as_str().unwrap().trim_end_matches('/'),
                        body["name"].as_str().unwrap()
                    );
                    fake.lock().unwrap().units.push(path.clone());
                    Json(json!({ "name": body["name"], "orgUnitPath": path }))
                },
            ),
        )
        .route(
            "/groups",
            post(|Json(body): Json<Value>| async move {
                let mut group = body.clone();
                group["id"] = json!(format!("grup-{}", body["email"].as_str().unwrap()));
                Json(group)
            }),
        )
        .route(
            "/groups/{key}/members",
            get(
                |State(fake): State<Fake>, Path(key): Path<String>| async move {
                    let members: Vec<Value> = fake
                        .lock()
                        .unwrap()
                        .members
                        .iter()
                        .filter(|(group, _)| *group == key)
                        .map(|(_, email)| json!({ "id": email, "email": email, "role": "MEMBER" }))
                        .collect();
                    Json(json!({ "members": members }))
                },
            )
            .post(
                |State(fake): State<Fake>, Path(key): Path<String>, Json(body): Json<Value>| async move {
                    let email = body["email"].as_str().unwrap().to_string();
                    fake.lock().unwrap().members.push((key, email));
                    Json(json!({}))
                },
            ),
        );
    let app = Router::new()
        .route(
            "/token",
            post(|State(fake): State<Fake>| async move {
                if fake.lock().unwrap().refuse_token {
                    let body = json!({ "error": "unauthorized_client" });
                    return (StatusCode::UNAUTHORIZED, Json(body)).into_response();
                }
                Json(json!({ "access_token": "uji", "expires_in": 3600 })).into_response()
            }),
        )
        .nest("/admin/directory/v1", directory)
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, fake)
}

/// A foundation with two schools. The first has a teacher and two students; the teacher and the
/// first student can sign in, as can an admin without a personal record.
struct World {
    app: Router,
    state: AppState,
    google: Fake,
    domain: String,
    foundation: Uuid,
    schools: [Uuid; 2],
    admin: Uuid,
    teacher: (Uuid, Uuid),
    student: (Uuid, Uuid),
    other_student: Uuid,
}

const PASSWORD: &str = "sandi-edutren-1";

impl World {
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("uji Google Workspace dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 8).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let [foundation, school, second] = [(); 3].map(|()| Uuid::now_v7());
        let tail = school.simple().to_string()[20..].to_string();
        let domain = format!("sekolah-{tail}.test");
        let (base, google) = start_google(&domain).await;
        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.google_api_base_url = Some(base);
        let state = AppState::new(pool, config);
        let app = Router::new()
            .nest("/gw", mod_google_workspace::router())
            .nest("/me", mod_google_workspace::portal_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let admin = Uuid::now_v7();
        let teacher = (Uuid::now_v7(), Uuid::now_v7());
        let student = (Uuid::now_v7(), Uuid::now_v7());
        let other_student = Uuid::now_v7();
        let world = World {
            app,
            state,
            google,
            domain,
            foundation,
            schools: [school, second],
            admin,
            teacher,
            student,
            other_student,
        };
        let hash = hash_password(PASSWORD).unwrap();
        let mut statements = vec![
            format!(
                "INSERT INTO core_foundations (id, code, name)
                 VALUES ('{foundation}', 'G{tail}', 'Yayasan Google')"
            ),
            format!(
                "INSERT INTO core_users (id, email, full_name, password_hash)
                 VALUES ('{admin}', 'admin-{tail}@uji.test', 'Admin Uji', '{hash}')"
            ),
        ];
        for (id, code) in [(school, "A"), (second, "B")] {
            statements.push(format!(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, code, name)
                 VALUES ('{id}', '{foundation}', 'MANAGED', 'FORMAL', '{code}{tail}', 'SMA {code}')"
            ));
        }
        for (i, (person, name)) in [
            (teacher.1, "Dewi Lestari, S.Pd."),
            (student.1, "Budi Santoso"),
            (other_student, "Citra Ayu"),
        ]
        .into_iter()
        .enumerate()
        {
            statements.push(format!(
                "INSERT INTO core_persons (id, nik, full_name, birth_date)
                 VALUES ('{person}', '{i}G{tail}', '{name}', '2000-01-01')"
            ));
            statements.push(if i == 0 {
                format!(
                    "INSERT INTO m_employees.mod_employees
                         (id, scope_type, scope_id, nik, full_name, birth_date, position, status,
                          person_id)
                     VALUES ('{}', 'INSTITUTION', '{school}', '{i}G{tail}', '{name}',
                             '1990-01-01', 'Guru', 'ACTIVE', '{person}')",
                    Uuid::now_v7()
                )
            } else {
                format!(
                    "INSERT INTO m_students.mod_students
                         (id, scope_type, scope_id, nik, nis, full_name, birth_date, grade, person_id)
                     VALUES ('{}', 'INSTITUTION', '{school}', '{i}G{tail}', '700{i}', '{name}',
                             '2010-01-01', 'VII A', '{person}')",
                    Uuid::now_v7()
                )
            });
        }
        for (user, person) in [teacher, student] {
            statements.push(format!(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ('{user}', 'g-{user}@uji.test', 'Pemilik', '{hash}', '{person}')"
            ));
        }
        for sql in statements {
            world.run(&sql).await;
        }
        Some(world)
    }

    async fn run(&self, sql: &str) {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query(sql)
                .execute(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn text(&self, sql: &str) -> String {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    fn token(&self, user: Uuid, role: &str, school: Option<Uuid>) -> String {
        let claims = JwtClaims {
            sub: user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: Some(self.foundation),
            institution_id: school,
            role_code: Some(role.into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
            iat: Utc::now().timestamp() as usize,
        };
        let key = EncodingKey::from_secret(self.state.config.jwt_access_secret.as_bytes());
        encode(&Header::default(), &claims, &key).expect("token uji")
    }

    fn school_admin(&self) -> String {
        self.token(self.admin, "INSTITUTION_ADMIN", Some(self.schools[0]))
    }

    fn foundation_admin(&self) -> String {
        self.token(self.admin, "FOUNDATION_ADMIN", None)
    }

    fn student_token(&self) -> String {
        self.token(self.student.0, "STUDENT", Some(self.schools[0]))
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        token: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> Value {
        let (status, value) = self.call(method, path, token, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {value}");
        value["data"].clone()
    }

    async fn refused(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> String {
        let (status, value) = self.call(method, path, token, body).await;
        assert!(!status.is_success(), "{method} {path} lolos: {value}");
        value["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    fn connection(&self, admin: &str) -> Value {
        json!({
            "admin_email": format!("{admin}@{}", self.domain),
            "private_key_json": json!({
                "type": "service_account",
                "client_email": "edutren@uji.iam.gserviceaccount.com",
                "private_key": service_key(),
                "token_uri": "http://127.0.0.1:1/jahat",
            })
            .to_string(),
        })
    }

    async fn connect(&self, token: &str) {
        self.ok(
            "PUT",
            "/gw/connection",
            token,
            Some(self.connection("admin")),
        )
        .await;
    }

    fn email(&self, local: &str) -> String {
        format!("{local}@{}", self.domain)
    }

    fn last_password(&self, local: &str) -> String {
        let email = self.email(local);
        let google = self.google.lock().unwrap();
        google
            .passwords
            .iter()
            .rev()
            .find(|(owner, _)| *owner == email)
            .map(|(_, password)| password.clone())
            .unwrap_or_default()
    }
}

#[tokio::test]
async fn the_key_stays_sealed_and_a_domain_has_one_owner() {
    let Some(world) = World::new().await else {
        return;
    };
    let school = world.school_admin();
    world
        .google
        .lock()
        .unwrap()
        .users
        .push(person(&world.domain, "guru", "Guru Biasa", "/"));
    assert_eq!(
        world
            .refused(
                "PUT",
                "/gw/connection",
                &school,
                Some(world.connection("guru"))
            )
            .await,
        "GWS_ADMIN_REQUIRED"
    );
    let teacher = world.token(world.teacher.0, "TEACHER", Some(world.schools[0]));
    world
        .refused(
            "PUT",
            "/gw/connection",
            &teacher,
            Some(world.connection("admin")),
        )
        .await;
    world.connect(&school).await;

    let overview = world.ok("GET", "/gw/overview", &school, None).await;
    assert_eq!(overview["connection"]["owner"], "OWN");
    assert_eq!(overview["connection"]["domains"], json!([world.domain]));
    let shown = overview.to_string();
    assert!(!shown.contains("PRIVATE KEY") && !shown.contains("ciphertext"));

    let stored = world
        .text(&format!(
            "SELECT credentials_ciphertext FROM m_google_workspace.gws_connections
             WHERE scope_id = '{}'",
            world.schools[0]
        ))
        .await;
    assert!(!stored.contains("PRIVATE") && !stored.contains("gserviceaccount"));
    // Copied to somebody else's row it does not open.
    let config = &world.state.config;
    let open =
        |owner| edutren_core::secret_box::open(config, "mod-google-workspace", owner, &stored);
    assert!(open(world.schools[0]).is_ok());
    assert!(open(world.foundation).is_err());

    // The foundation cannot take the same Workspace, and sees no more than numbers.
    let foundation = world.foundation_admin();
    assert_eq!(
        world
            .refused(
                "PUT",
                "/gw/connection",
                &foundation,
                Some(world.connection("admin"))
            )
            .await,
        "GWS_DOMAIN_TAKEN"
    );
    let rows = world.ok("GET", "/gw/institutions", &foundation, None).await;
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["has_own_workspace"], true);
    assert_eq!(rows[0]["details_visible"], false);

    world.ok("DELETE", "/gw/connection", &school, None).await;
    let left = world
        .text(&format!(
            "SELECT COUNT(*)::text FROM m_google_workspace.gws_connections WHERE scope_id = '{}'",
            world.schools[0]
        ))
        .await;
    assert_eq!(left, "0");
}

#[tokio::test]
async fn a_school_makes_and_manages_its_accounts() {
    let Some(world) = World::new().await else {
        return;
    };
    let admin = world.school_admin();
    assert_eq!(
        world
            .refused("GET", "/gw/candidates?role=STUDENT", &admin, None)
            .await,
        "GWS_NOT_CONNECTED"
    );
    world.connect(&admin).await;
    let list = world
        .ok(
            "GET",
            "/gw/candidates?role=STUDENT&unit=VII&pattern=%7Bdepan%7D.%7Bbelakang%7D",
            &admin,
            None,
        )
        .await;
    assert_eq!(list["items"][0]["email"], world.email("budi.santoso"));
    assert_eq!(list["items"][1]["email"], world.email("citra.ayu"));

    let made = world
        .ok(
            "POST",
            "/gw/accounts",
            &admin,
            Some(json!({
                "role": "STUDENT",
                "org_unit_path": "/Siswa",
                "items": [
                    { "person_id": world.student.1, "email": world.email("budi.santoso") },
                    { "person_id": world.other_student, "email": world.email("admin") },
                    { "person_id": world.other_student, "email": "citra@lain.test" },
                ],
            })),
        )
        .await;
    assert_eq!(made[0]["result"], "CREATED");
    assert_eq!(
        made[0]["temporary_password"],
        world.last_password("budi.santoso")
    );
    assert_eq!(made[1]["result"], "EXISTS");
    assert_eq!(made[2]["result"], "FAILED");

    let list = world.ok("GET", "/gw/accounts?q=budi", &admin, None).await;
    assert_eq!(list[0]["unit"], "VII A");
    assert_eq!(list[0]["org_unit_path"], "/Siswa");
    let id = list[0]["id"].as_str().unwrap().to_string();
    assert!(
        world
            .ok("GET", "/gw/candidates?role=STUDENT&q=budi", &admin, None)
            .await["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // The first password is gone after a reset, and no password is ever written down.
    let first = world.last_password("budi.santoso");
    let reset = world
        .ok("POST", &format!("/gw/accounts/{id}/reset"), &admin, None)
        .await;
    assert_ne!(reset["temporary_password"], first);
    assert_eq!(
        reset["temporary_password"],
        world.last_password("budi.santoso")
    );
    let audited = world
        .text(&format!(
            "SELECT string_agg(after_state::text, ' ') FROM core_audit_logs WHERE entity_id = '{id}'"
        ))
        .await;
    assert!(!audited.contains(&world.last_password("budi.santoso")));

    world
        .ok("POST", &format!("/gw/accounts/{id}/suspend"), &admin, None)
        .await;
    assert_eq!(
        world
            .refused("POST", &format!("/gw/accounts/{id}/reset"), &admin, None)
            .await,
        "GWS_ACCOUNT_SUSPENDED"
    );
    world
        .ok("POST", &format!("/gw/accounts/{id}/restore"), &admin, None)
        .await;

    // Old accounts are linked with the person of that name; the Google admin is never offered.
    world
        .google
        .lock()
        .unwrap()
        .users
        .push(person(&world.domain, "bu.dewi", "Dewi Lestari", "/"));
    let found = world.ok("GET", "/gw/directory", &admin, None).await;
    assert_eq!(found["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        found["items"][0]["suggested_person_id"],
        json!(world.teacher.1)
    );
    let admin_id = format!("g-admin-{}", world.domain);
    let linked = world
        .ok(
            "POST",
            "/gw/accounts/link",
            &admin,
            Some(json!({ "items": [
                { "google_user_id": found["items"][0]["google_user_id"],
                  "person_id": world.teacher.1, "role": "EMPLOYEE" },
                { "google_user_id": admin_id },
            ] })),
        )
        .await;
    assert_eq!(linked["linked"], 1);
    assert_eq!(linked["failed"][0]["google_user_id"], admin_id);

    // Groups take accounts of this school only.
    let group = world
        .ok(
            "POST",
            "/gw/groups",
            &admin,
            Some(json!({ "name": "Kelas VII A", "email": world.email("kelas-7a") })),
        )
        .await;
    let path = format!("/gw/groups/{}/members", group["id"].as_str().unwrap());
    let added = world
        .ok(
            "POST",
            &path,
            &admin,
            Some(json!({ "account_ids": [id, Uuid::now_v7()] })),
        )
        .await;
    assert_eq!(added["added"], 1);
    let members = world.ok("GET", &path, &admin, None).await;
    assert_eq!(members[0]["full_name"], "Budi Santoso");

    // Another school reaches none of it.
    let other = world.token(world.admin, "INSTITUTION_ADMIN", Some(world.schools[1]));
    assert_eq!(
        world
            .refused("POST", &format!("/gw/accounts/{id}/reset"), &other, None)
            .await,
        "GWS_ACCOUNT_NOT_FOUND"
    );
}

#[tokio::test]
async fn a_shared_workspace_is_fenced_in() {
    let Some(world) = World::new().await else {
        return;
    };
    let foundation = world.foundation_admin();
    let school = world.school_admin();
    world.connect(&foundation).await;
    assert!(
        world.ok("GET", "/gw/overview", &school, None).await["connection"].is_null(),
        "lembaga tidak memakai milik yayasan tanpa izin"
    );
    let share = |unit: &str| Some(json!({ "domain": world.domain, "org_unit_path": unit }));
    let path = |school: usize| format!("/gw/institutions/{}/share", world.schools[school]);
    assert_eq!(
        world
            .refused("PUT", &path(0), &foundation, share("/"))
            .await,
        "GWS_SHARE_NEEDS_UNIT"
    );
    world
        .ok("PUT", &path(0), &foundation, share("/SMA/Putra"))
        .await;
    assert!(
        world
            .google
            .lock()
            .unwrap()
            .units
            .contains(&"/SMA/Putra".to_string())
    );
    assert_eq!(
        world
            .refused("PUT", &path(1), &foundation, share("/SMA"))
            .await,
        "GWS_UNIT_IN_USE"
    );
    // Only a foundation hands out its Workspace.
    world.refused("PUT", &path(0), &school, share("/SMA")).await;

    let overview = world.ok("GET", "/gw/overview", &school, None).await;
    assert_eq!(overview["connection"]["owner"], "FOUNDATION");
    assert!(overview["connection"]["admin_email"].is_null());

    let create = |unit: &str| {
        Some(json!({
            "role": "STUDENT",
            "org_unit_path": unit,
            "items": [{ "person_id": world.student.1, "email": world.email("budi") }],
        }))
    };
    assert_eq!(
        world
            .refused("POST", "/gw/accounts", &school, create("/Siswa"))
            .await,
        "GWS_OUTSIDE_SHARE"
    );
    world
        .ok("POST", "/gw/accounts", &school, create("/SMA/Putra/VII"))
        .await;
    world.google.lock().unwrap().users.push(person(
        &world.domain,
        "ketua",
        "Ketua Yayasan",
        "/Yayasan",
    ));
    let outside = world
        .ok(
            "POST",
            "/gw/accounts/link",
            &school,
            Some(json!({ "items": [{ "google_user_id": format!("g-ketua-{}", world.domain) }] })),
        )
        .await;
    assert_eq!(outside["linked"], 0);
    assert_eq!(
        world
            .refused(
                "POST",
                "/gw/groups/link",
                &school,
                Some(json!({ "email": world.email("yayasan") }))
            )
            .await,
        "GWS_SHARED_GROUP_LINK"
    );

    // The foundation sees numbers until the school opens the details.
    let details = format!("/gw/institutions/{}/accounts", world.schools[0]);
    let visiting = world.token(world.admin, "FOUNDATION_ADMIN", Some(world.schools[0]));
    assert_eq!(
        world.refused("GET", &details, &foundation, None).await,
        "GWS_PRIVATE"
    );
    assert_eq!(
        world.refused("GET", "/gw/accounts", &visiting, None).await,
        "GWS_PRIVATE"
    );
    let summary = world.ok("GET", "/gw/institutions", &foundation, None).await;
    assert_eq!(summary[0]["accounts"], 1);
    world
        .ok("PUT", "/gw/settings", &school, Some(settings(false, true)))
        .await;
    let rows = world.ok("GET", &details, &foundation, None).await;
    assert_eq!(rows[0]["full_name"], "Budi Santoso");

    // Without the permission the accounts stay listed but cannot be changed.
    world.ok("DELETE", &path(0), &foundation, None).await;
    let list = world.ok("GET", "/gw/accounts", &school, None).await;
    let id = list[0]["id"].as_str().unwrap();
    assert_eq!(
        world
            .refused("POST", &format!("/gw/accounts/{id}/reset"), &school, None)
            .await,
        "GWS_SHARE_ENDED"
    );
}

fn settings(needs_approval: bool, foundation_can_view: bool) -> Value {
    json!({
        "reset_needs_approval": needs_approval,
        "foundation_can_view": foundation_can_view,
        "claims_enabled": true,
        "auto_suspend": true,
        "suspend_after_days": 7,
        "staff_pattern": "{depan}.{belakang}",
        "student_pattern": "{depan}",
    })
}

#[tokio::test]
async fn owners_claim_an_address_and_reset_their_own_password() {
    let Some(world) = World::new().await else {
        return;
    };
    let admin = world.school_admin();
    let student = world.student_token();
    world.connect(&admin).await;
    world
        .ok("PUT", "/gw/settings", &admin, Some(settings(false, false)))
        .await;
    let page = world.ok("GET", "/me/accounts", &student, None).await;
    assert_eq!(page["claim"]["suggestion"], world.email("budi"));

    assert_eq!(
        world
            .refused(
                "POST",
                "/me/claims",
                &student,
                Some(json!({ "email": "budi@gmail.com" }))
            )
            .await,
        "GWS_DOMAIN_NOT_ALLOWED"
    );
    let claim = Some(json!({ "email": world.email("budi") }));
    world
        .ok("POST", "/me/claims", &student, claim.clone())
        .await;
    assert_eq!(
        world.refused("POST", "/me/claims", &student, claim).await,
        "GWS_CLAIM_WAITING"
    );
    assert_eq!(
        world.google.lock().unwrap().users.len(),
        1,
        "belum ada akun"
    );

    let requests = world.ok("GET", "/gw/requests", &admin, None).await;
    let request = requests[0]["id"].as_str().unwrap();
    let approved = world
        .ok(
            "POST",
            &format!("/gw/requests/{request}/approve"),
            &admin,
            Some(json!({})),
        )
        .await;
    assert_eq!(approved["linked"], false);
    assert!(!approved.to_string().contains(&world.last_password("budi")));
    assert_eq!(
        world
            .refused(
                "POST",
                &format!("/gw/requests/{request}/approve"),
                &admin,
                Some(json!({}))
            )
            .await,
        "GWS_REQUEST_DECIDED"
    );

    // Even when resets need approval, the first password does not.
    world
        .ok("PUT", "/gw/settings", &admin, Some(settings(true, false)))
        .await;
    let account = approved["account_id"].as_str().unwrap();
    let reset = format!("/me/accounts/{account}/reset");
    let with = |password: &str| Some(json!({ "password": password }));
    assert_eq!(
        world.refused("POST", &reset, &student, with("salah")).await,
        "CURRENT_PASSWORD_INVALID"
    );
    let teacher = world.token(world.teacher.0, "TEACHER", Some(world.schools[0]));
    assert_eq!(
        world
            .refused("POST", &reset, &teacher, with(PASSWORD))
            .await,
        "GWS_ACCOUNT_NOT_FOUND"
    );
    let first = world.ok("POST", &reset, &student, with(PASSWORD)).await;
    assert_eq!(first["status"], "DONE");
    assert_eq!(first["temporary_password"], world.last_password("budi"));

    let age = format!(
        "UPDATE m_google_workspace.gws_accounts
         SET password_reset_at = NOW() - INTERVAL '1 hour' WHERE id = '{account}'"
    );
    world.run(&age).await;
    let waiting = world.ok("POST", &reset, &student, with(PASSWORD)).await;
    assert_eq!(waiting["status"], "WAITING");
    assert_eq!(world.last_password("budi"), first["temporary_password"]);
    let requests = world.ok("GET", "/gw/requests", &admin, None).await;
    assert_eq!(requests[0]["kind"], "RESET");
    let request = requests[0]["id"].as_str().unwrap();
    world
        .ok(
            "POST",
            &format!("/gw/requests/{request}/approve"),
            &admin,
            Some(json!({})),
        )
        .await;
    let done = world.ok("POST", &reset, &student, with(PASSWORD)).await;
    assert_eq!(done["temporary_password"], world.last_password("budi"));
    // One approval is good for one reset.
    world.run(&age).await;
    let again = world.ok("POST", &reset, &student, with(PASSWORD)).await;
    assert_eq!(again["status"], "WAITING");

    // Somebody who signs in through SSO has no Edutren password to confirm with.
    world
        .run(&format!(
            "UPDATE core_users SET sso_provider = 'GOOGLE' WHERE id = '{}'",
            world.student.0
        ))
        .await;
    assert_eq!(
        world
            .refused("POST", &reset, &student, with(PASSWORD))
            .await,
        "PASSWORD_NOT_SET"
    );
    let guardian = world.token(world.admin, "GUARDIAN", Some(world.schools[0]));
    let page = world.ok("GET", "/me/accounts", &guardian, None).await;
    assert_eq!(page["listed"], false);
}

#[tokio::test]
async fn accounts_of_people_who_left_are_suspended_after_a_while() {
    let Some(world) = World::new().await else {
        return;
    };
    let admin = world.school_admin();
    world.connect(&admin).await;
    world
        .ok(
            "POST",
            "/gw/accounts",
            &admin,
            Some(json!({
                "role": "STUDENT",
                "items": [
                    { "person_id": world.student.1, "email": world.email("budi") },
                    { "person_id": world.other_student, "email": world.email("citra") },
                ],
            })),
        )
        .await;
    world
        .run(&format!(
            "UPDATE m_students.mod_students SET status = 'GRADUATED' WHERE person_id = '{}'",
            world.student.1
        ))
        .await;
    let now = Utc::now();
    let run = |days: i64| {
        let state = world.state.clone();
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        async move {
            tenant::scope(bypass, async {
                mod_google_workspace::departures::run(&state, now + Duration::days(days))
                    .await
                    .unwrap()
            })
            .await
        }
    };
    let status = |local: &str| {
        let email = world.email(local);
        let google = world.google.lock().unwrap();
        google
            .users
            .iter()
            .find(|user| user["primaryEmail"] == email.as_str())
            .unwrap()["suspended"]
            .clone()
    };
    run(0).await;
    run(6).await;
    assert_eq!(status("budi"), false, "masih dalam jeda");
    run(8).await;
    assert_eq!(status("budi"), true);
    assert_eq!(status("citra"), false);

    // An admin who restores the account has decided; the job leaves it alone.
    let list = world.ok("GET", "/gw/accounts?q=budi", &admin, None).await;
    let id = list[0]["id"].as_str().unwrap();
    world
        .ok("POST", &format!("/gw/accounts/{id}/restore"), &admin, None)
        .await;
    run(9).await;
    assert_eq!(status("budi"), false);

    // A broken permission is reported on the connection, in words an admin can act on.
    world.google.lock().unwrap().refuse_token = true;
    let (_, answer) = world
        .call(
            "PUT",
            "/gw/connection",
            &admin,
            Some(world.connection("lain")),
        )
        .await;
    assert_eq!(answer["error"]["code"], "GWS_ACCESS_DENIED", "{answer}");
}

#[tokio::test]
async fn the_scheduled_backup_carries_the_records_but_never_the_key() {
    let Some(world) = World::new().await else {
        return;
    };
    let [school, second] = world.schools;
    world.connect(&world.school_admin()).await;
    for (scope, local) in [(school, "budi"), (second, "tetangga")] {
        world
            .run(&format!(
                "INSERT INTO m_google_workspace.gws_accounts
                     (id, scope_type, scope_id, connection_id, kind, google_user_id, email,
                      full_name, origin, password_issued)
                 SELECT gen_random_uuid(), 'INSTITUTION', '{scope}', id, 'OTHER', 'g-{local}',
                        '{}', 'Budi', 'CREATED', FALSE
                 FROM m_google_workspace.gws_connections WHERE scope_id = '{school}'",
                world.email(local)
            ))
            .await;
    }
    world
        .run(&format!(
            "INSERT INTO core_backup_configs (scope_type, scope_id, enabled, next_run_at, datasets)
             SELECT scope_type, scope_id, TRUE, NOW() - INTERVAL '1 minute',
                    '[\"org\", \"settings\", \"users\", \"people\", \"academic\", \"finance\",
                      \"hr\", \"correspondence\", \"audit\", \"private_files\"]'::jsonb
             FROM (VALUES ('INSTITUTION', '{school}'::uuid), ('FOUNDATION', '{}'::uuid))
                  AS due (scope_type, scope_id)",
            world.foundation
        ))
        .await;

    let mut state = world.state.clone();
    let dir = std::env::temp_dir().join(format!("edutren-uji-{}", Uuid::now_v7()));
    let mut config = AppConfig::clone(&state.config);
    config.private_storage_dir = dir.clone();
    state.config = config;
    edutren_core::backups::run_due_backups(&state, Utc::now())
        .await
        .unwrap();

    for scope in [world.foundation, school] {
        let status = world
            .text(&format!(
                "SELECT concat(last_status, last_error) FROM core_backup_configs
                 WHERE scope_id = '{scope}'"
            ))
            .await;
        assert_eq!(status, "SUCCEEDED");
    }
    let path = world
        .text(&format!(
            "SELECT local_path FROM core_backups WHERE scope_id = '{school}'"
        ))
        .await;
    let file = std::fs::File::open(dir.join(path)).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let manifest = std::io::read_to_string(archive.by_name("manifest.json").unwrap()).unwrap();
    let manifest: Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(manifest["skipped_tables"], json!([]));
    let mut read = |table: &str| -> (String, Value) {
        let entry = archive
            .by_name(&format!("data/m_google_workspace.{table}.json"))
            .unwrap();
        let text = std::io::read_to_string(entry).unwrap();
        let rows = serde_json::from_str(&text).unwrap();
        (text, rows)
    };
    let (_, accounts) = read("gws_accounts");
    assert_eq!(accounts.as_array().unwrap().len(), 1);
    assert_eq!(accounts[0]["email"], world.email("budi"));
    assert_eq!(accounts[0]["password_issued"], false);
    let (text, connections) = read("gws_connections");
    assert_eq!(connections[0]["admin_email"], world.email("admin"));
    assert!(!text.contains("credentials") && !text.contains("PRIVATE"));
    assert_eq!(read("gws_domains").1[0]["domain"], world.domain.as_str());
    let _ = std::fs::remove_dir_all(dir);
}

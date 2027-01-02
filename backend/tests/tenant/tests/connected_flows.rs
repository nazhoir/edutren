//! Flows that cross a boundary (phone, public site, dashboard, other apps) and once looked
//! finished in the code while the two sides did not meet. Real database; skipped when
//! `DATABASE_URL` is unset.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    state: AppState,
    foundation: Uuid,
    school: Uuid,
    /// Admin, teacher with an employee record, applicant, another teacher.
    users: [Uuid; 4],
    employee: Uuid,
    tail: String,
}

const ROLES: [&str; 4] = ["INSTITUTION_ADMIN", "TEACHER", "PPDB_APPLICANT", "TEACHER"];

impl World {
    async fn new() -> Option<Self> {
        let _ = dotenvy::from_filename("../../.env");
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("uji alur tersambung dilewati: DATABASE_URL tidak di-set");
            return None;
        };
        let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
        common::migrate(&url).await;
        mod_invoicing::register_ports();
        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.module_identity_public_key = None;
        config.revalidate_sessions = false;
        config.private_storage_dir = common::private_dir();
        let state = AppState::new(pool, config);
        let app = Router::new()
            .merge(edutren_api::api_v1_router())
            .nest("/students", mod_students::router())
            .nest("/portal/attendance", mod_attendance::portal_router())
            .nest("/approvals", mod_approvals::router())
            .nest("/expenses", mod_expenses::router())
            .nest("/open_api", mod_services::open_api_router())
            .nest("/installments", mod_services::installments_router())
            .nest("/invoicing", mod_invoicing::router())
            .nest("/public", mod_students::public_router())
            .layer(from_fn_with_state(state.clone(), tenant_scope))
            .with_state(state.clone());
        let [foundation, school, employee] = [(); 3].map(|()| Uuid::now_v7());
        let users = [(); 4].map(|()| Uuid::now_v7());
        let tail = school.simple().to_string()[20..].to_string();
        let world = World {
            app,
            state,
            foundation,
            school,
            users,
            employee,
            tail: tail.clone(),
        };
        let person = Uuid::now_v7();
        world
            .run(&format!(
                "INSERT INTO core_foundations (id, code, name, edutren_license_token)
                 VALUES ('{foundation}', 'Y{tail}', 'Yayasan Alur', 'token-{tail}')"
            ))
            .await;
        world
            .run(&format!(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, code, name)
                 VALUES ('{school}', '{foundation}', 'MANAGED', 'FORMAL', 'K{tail}', 'SMA Alur')"
            ))
            .await;
        for module in [
            "students",
            "admissions",
            "academic",
            "attendance",
            "employees",
            "invoicing",
        ] {
            world
                .run(&format!(
                    "INSERT INTO core_workspace_modules
                         (id, scope_type, scope_id, module_code, is_enabled)
                     VALUES (gen_random_uuid(), 'INSTITUTION', '{school}', '{module}', TRUE)"
                ))
                .await;
        }
        world
            .run(&format!(
                "INSERT INTO core_persons (id, owner_foundation_id, owner_institution_id, nik, full_name, birth_date)
                 VALUES ('{person}', '{foundation}', '{school}', 'G{tail}', 'Guru Alur', '1990-01-01')"
            ))
            .await;
        for (index, user) in users.iter().enumerate() {
            let linked = if index == 1 {
                format!("'{person}'")
            } else {
                "NULL".into()
            };
            world
                .run(&format!(
                    "INSERT INTO core_users (id, email, nik, full_name, password_hash, person_id)
                     VALUES ('{user}', 'a{index}-{tail}@uji.test', '{}',
                             'Akun {index}', 'x', {linked})",
                    digits(16)
                ))
                .await;
            world
                .run(&format!(
                    "INSERT INTO core_context_memberships
                         (id, user_id, scope_type, institution_id, role_code)
                     VALUES (gen_random_uuid(), '{user}', 'INSTITUTION', '{school}', '{}')",
                    ROLES[index]
                ))
                .await;
        }
        world
            .run(&format!(
                "INSERT INTO m_employees.mod_employees
                     (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                 VALUES ('{employee}', 'INSTITUTION', '{school}', 'G{tail}', 'Guru Alur',
                         '1990-01-01', '{person}')"
            ))
            .await;
        Some(world)
    }

    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::query(sql)
                .execute(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn one(&self, sql: &str) -> Option<String> {
        tenant::scope(bypass(), async {
            sqlx::query_scalar::<_, Option<String>>(sql)
                .fetch_optional(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
                .flatten()
        })
        .await
    }

    fn token(&self, user: usize) -> String {
        let claims = JwtClaims {
            sub: self.users[user],
            ctx_type: None,
            ctx_id: None,
            foundation_id: Some(self.foundation),
            institution_id: Some(self.school),
            role_code: Some(ROLES[user].into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.state.config.jwt_access_secret.as_bytes()),
        )
        .unwrap()
    }

    async fn call(&self, token: &str, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let response = self
            .app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn as_user(
        &self,
        user: usize,
        method: &str,
        uri: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        self.call(&self.token(user), method, uri, body).await
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

/// Random number of `length` digits that does not start with zero.
fn digits(length: usize) -> String {
    let number = Uuid::new_v4().as_u128().to_string();
    format!("3{}", &number[number.len() - length + 1..])
}

fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

#[tokio::test]
async fn employees_check_in_from_the_phone_near_the_school() {
    let Some(world) = World::new().await else {
        return;
    };
    let near = json!({ "latitude": -6.9001, "longitude": 107.6001 });
    let (status, body) = world
        .as_user(1, "POST", "/portal/attendance/check-in", near.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(code(&body), "LOCATION_NOT_SET");

    let place = json!({ "latitude": -6.9, "longitude": 107.6, "radius_m": 100 });
    let (status, _) = world
        .as_user(1, "PUT", "/settings/attendance-location", place.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "guru tidak mengatur lokasi");
    let (status, body) = world
        .as_user(0, "PUT", "/settings/attendance-location", place)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let far = json!({ "latitude": -6.95, "longitude": 107.6 });
    let (_, body) = world
        .as_user(1, "POST", "/portal/attendance/check-in", far)
        .await;
    assert_eq!(code(&body), "OUTSIDE_GEOFENCE");
    let (_, body) = world
        .as_user(1, "POST", "/portal/attendance/check-out", near.clone())
        .await;
    assert_eq!(code(&body), "CHECK_IN_FIRST");
    let (status, body) = world
        .as_user(1, "POST", "/portal/attendance/check-in", near.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = world
        .as_user(1, "POST", "/portal/attendance/check-in", near.clone())
        .await;
    assert_eq!(code(&body), "ALREADY_RECORDED");
    let (status, _) = world
        .as_user(1, "POST", "/portal/attendance/check-out", near.clone())
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, today) = world
        .as_user(1, "GET", "/portal/attendance/today", Value::Null)
        .await;
    assert_eq!(today["data"]["can_check_in"], false);
    assert_eq!(today["data"]["can_check_out"], false);
    // The record is of the caller's own employee row, whatever the phone sends.
    let owner = world
        .one(&format!(
            "SELECT person_id::text FROM m_attendance.mod_attendance WHERE scope_id = '{}'",
            world.school
        ))
        .await;
    assert_eq!(owner, Some(world.employee.to_string()));
    let (_, body) = world
        .as_user(3, "POST", "/portal/attendance/check-in", near)
        .await;
    assert_eq!(code(&body), "PERSON_NOT_LINKED");
}

#[tokio::test]
async fn an_online_applicant_becomes_a_student() {
    let Some(world) = World::new().await else {
        return;
    };
    let wave = json!({ "name": "Gelombang 1", "track": "REGULER", "opens_on": "2020-01-01",
                       "closes_on": "2099-12-31", "quota": 10 });
    let (_, body) = world.as_user(0, "POST", "/students/ppdb-waves", wave).await;
    let wave = body["data"]["id"].as_str().expect("gelombang").to_string();
    let open = format!("/public/ppdb/waves?institution_id={}", world.school);
    let (_, body) = world.call("", "GET", &open, Value::Null).await;
    assert_eq!(
        body["data"]["waves"],
        json!([]),
        "draf tidak terlihat publik"
    );
    let status_path = format!("/students/ppdb-waves/{wave}/status");
    let (status, body) = world
        .as_user(0, "POST", &status_path, json!({ "status": "OPEN" }))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(
        code(&body),
        "WAVE_YEAR_REQUIRED",
        "pendaftar harus tahu tahun ajarannya"
    );

    // A wave made while the school has years gets the one that starts after it opens.
    let [this_year, next_year] = [(); 2].map(|()| Uuid::now_v7());
    world
        .run(&format!(
            "INSERT INTO m_academic.edu_academic_years
                 (id, scope_type, scope_id, name, starts_on, ends_on) VALUES
             ('{this_year}', 'INSTITUTION', '{0}', '2097/2098', '2097-07-01', '2098-06-30'),
             ('{next_year}', 'INSTITUTION', '{0}', '2098/2099', '2098-07-01', '2099-06-30')",
            world.school
        ))
        .await;
    let automatic = json!({ "name": "Gelombang 2", "track": "REGULER", "opens_on": "2098-01-02",
                            "closes_on": "2098-05-31", "quota": 5 });
    let (_, body) = world
        .as_user(0, "POST", "/students/ppdb-waves", automatic)
        .await;
    assert_eq!(body["data"]["academic_year_id"], json!(next_year), "{body}");
    let (status, body) = world
        .as_user(
            0,
            "PATCH",
            &format!("/rows/students/ppdb_waves/{wave}"),
            json!({ "academic_year_id": next_year }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = world
        .as_user(0, "POST", &status_path, json!({ "status": "OPEN" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = world.call("", "GET", &open, Value::Null).await;
    assert_eq!(body["data"]["waves"][0]["id"], wave.as_str());
    assert_eq!(body["data"]["waves"][0]["academic_year"], "2098/2099");

    let form = json!({ "wave_id": wave, "birth_date": "2011-02-03", "gender": "P",
                       "guardian_name": "Ibu", "guardian_phone": "08123456789" });
    let (status, _) = world
        .as_user(1, "PUT", "/public/ppdb/application", form.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "hanya akun pendaftar");
    let (status, sent) = world
        .as_user(2, "PUT", "/public/ppdb/application", form.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["data"]["full_name"], "Akun 2");
    // Sending again corrects the same application.
    let (_, again) = world
        .as_user(2, "PUT", "/public/ppdb/application", form.clone())
        .await;
    assert_eq!(again["data"]["id"], sent["data"]["id"]);

    let (_, list) = world
        .as_user(0, "GET", "/students/ppdb-applications", Value::Null)
        .await;
    assert_eq!(list["data"].as_array().map(Vec::len), Some(1));
    let uri = format!(
        "/students/ppdb-applications/{}",
        sent["data"]["id"].as_str().unwrap()
    );
    let enroll = format!("{uri}/enroll");
    let (status, _) = world.as_user(0, "POST", &enroll, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "belum diterima");
    let (status, _) = world
        .as_user(0, "PATCH", &uri, json!({ "status": "ENROLLED" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, body) = world
        .as_user(0, "PATCH", &uri, json!({ "status": "ACCEPTED" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let told = world
        .one(&format!(
            "SELECT title FROM core_notifications WHERE user_id = '{}'",
            world.users[2]
        ))
        .await;
    assert_eq!(told.as_deref(), Some("Status pendaftaran: diterima"));
    let (_, body) = world
        .as_user(2, "PUT", "/public/ppdb/application", form)
        .await;
    assert_eq!(code(&body), "APPLICATION_LOCKED");

    let (status, body) = world.as_user(0, "POST", &enroll, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["status"], "ENROLLED");
    let role = world
        .one(&format!(
            "SELECT m.role_code FROM core_context_memberships m
             JOIN core_users u ON u.id = m.user_id
             JOIN m_students.mod_students s ON s.person_id = u.person_id
             WHERE u.id = '{}' AND s.id = '{}'",
            world.users[2],
            body["data"]["enrolled_student_id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(role.as_deref(), Some("STUDENT"));
    let (status, _) = world.as_user(0, "POST", &enroll, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "tidak dua kali");
}

#[tokio::test]
async fn an_applicant_pays_the_form_fee_with_a_proof() {
    let Some(world) = World::new().await else {
        return;
    };
    for module in ["payments", "accounting"] {
        world
            .run(&format!(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{}', '{module}', TRUE)",
                world.school
            ))
            .await;
    }
    let [year, wave] = [(); 2].map(|()| Uuid::now_v7());
    world
        .run(&format!(
            "INSERT INTO m_academic.edu_academic_years
                 (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ('{year}', 'INSTITUTION', '{}', '2098/2099', '2098-07-01', '2099-06-30')",
            world.school
        ))
        .await;
    world
        .run(&format!(
            "INSERT INTO m_students.ppdb_waves
                 (id, scope_type, scope_id, name, track, opens_on, closes_on, quota,
                  form_fee_minor, status, academic_year_id)
             VALUES ('{wave}', 'INSTITUTION', '{}', 'Gelombang 1', 'REGULER', '2020-01-01',
                     '2099-12-31', 10, 15000000, 'OPEN', '{year}')",
            world.school
        ))
        .await;
    for (key, kind) in [("CASH", "ASSET"), ("REVENUE", "REVENUE")] {
        let account = Uuid::now_v7();
        world
            .run(&format!(
                "INSERT INTO m_accounting.mod_accounts (id, scope_type, scope_id, code, name, category)
                 VALUES ('{account}', 'INSTITUTION', '{}', '{key}', '{key}', '{kind}')",
                world.school
            ))
            .await;
        world
            .run(&format!(
                "INSERT INTO m_accounting.mod_journal_account_mappings
                     (id, scope_type, scope_id, mapping_key, account_id)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{}', '{key}', '{account}')",
                world.school
            ))
            .await;
    }
    let own = "/public/ppdb/application";
    let upload = "/public/ppdb/application/fee-proof";
    let send = "/public/ppdb/application/fee";
    let (_, early) = world.as_user(2, "POST", upload, common::proof("")).await;
    assert_eq!(code(&early), "APPLICATION_NOT_SENT", "{early}");
    let form = json!({ "wave_id": wave, "birth_date": "2011-02-03", "gender": "P",
                       "guardian_name": "Ibu", "guardian_phone": "08123456789" });
    let (status, sent) = world.as_user(2, "PUT", own, form).await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["data"]["fee_status"], "UNPAID");
    assert_eq!(sent["data"]["pay_to"], json!([]));
    let (status, account) = world
        .as_user(
            0,
            "POST",
            "/invoicing/payment-accounts",
            json!({ "bank_name": "BRI", "account_number": "123456", "account_holder": "Panitia" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{account}");
    let (_, seen) = world.as_user(2, "GET", own, Value::Null).await;
    assert_eq!(seen["data"]["pay_to"][0]["account_number"], "123456");

    let (status, file) = world.as_user(2, "POST", upload, common::proof("")).await;
    assert_eq!(status, StatusCode::OK, "{file}");
    let mut transfer = json!({ "account_id": account["data"]["id"], "paid_on": "2026-01-02",
                               "sender_name": "Ibu", "proof_file_key": "" });
    let (_, bare) = world.as_user(2, "POST", send, transfer.clone()).await;
    assert_eq!(code(&bare), "TRANSFER_PROOF_REQUIRED");
    transfer["proof_file_key"] = json!(common::file_ref(&file["data"]));
    let (status, body) = world.as_user(2, "POST", send, transfer.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["fee_status"], "PENDING");
    let (_, twice) = world.as_user(2, "POST", send, transfer.clone()).await;
    assert_eq!(code(&twice), "TRANSFER_PENDING");

    let row = format!(
        "/students/ppdb-applications/{}",
        sent["data"]["id"].as_str().unwrap()
    );
    let settle = format!("{row}/fee");
    let (status, link) = world
        .as_user(0, "GET", &format!("{row}/fee-proof"), Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{link}");
    let (status, _) = world
        .as_user(2, "POST", &settle, json!({ "decision": "PAID" }))
        .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "pendaftar tidak memutuskan sendiri"
    );
    let no = json!({ "decision": "REJECTED", "reason": "Gambar buram" });
    let (status, body) = world.as_user(0, "POST", &settle, no).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, seen) = world.as_user(2, "GET", own, Value::Null).await;
    assert_eq!(seen["data"]["fee_status"], "REJECTED");
    assert_eq!(seen["data"]["fee_reason"], "Gambar buram");

    let (status, body) = world.as_user(2, "POST", send, transfer).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = world
        .as_user(0, "POST", &settle, json!({ "decision": "PAID" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["fee_status"], "PAID");
    assert_eq!(body["data"]["fee_channel"], "TRANSFER");
    let (_, again) = world
        .as_user(0, "POST", &settle, json!({ "decision": "PAID" }))
        .await;
    assert_eq!(code(&again), "FORM_FEE_SETTLED");
    let booked = world
        .one(&format!(
            "SELECT COUNT(*)::text FROM m_accounting.mod_journals
             WHERE scope_id = '{}' AND description LIKE 'Biaya formulir %'",
            world.school
        ))
        .await;
    assert_eq!(booked.as_deref(), Some("1"));
}

#[tokio::test]
async fn approvals_say_what_is_asked_only_to_who_may_know() {
    let Some(world) = World::new().await else {
        return;
    };
    let claim = json!({ "amount_minor": 15_000_000, "receipt_key": "NOTA-1", "note": "Kertas" });
    let (status, body) = world.as_user(1, "POST", "/expenses", claim).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, admin) = world
        .as_user(0, "GET", "/approvals?mine=true", Value::Null)
        .await;
    let row = &admin["data"][0];
    assert_eq!(row["title"], "Klaim nota Rp150.000: Kertas");
    assert_eq!(row["requester_name"], "Akun 1");
    assert_eq!(row["can_decide"], true);
    let (_, own) = world
        .as_user(1, "GET", "/approvals?mine=true", Value::Null)
        .await;
    assert_eq!(own["data"][0]["can_decide"], false);
    assert_eq!(own["data"][0]["title"], row["title"]);
    // A colleague is neither asked nor told the amount.
    let (_, mine) = world
        .as_user(3, "GET", "/approvals?mine=true", Value::Null)
        .await;
    assert_eq!(mine["data"], json!([]));
    let (_, all) = world.as_user(3, "GET", "/approvals", Value::Null).await;
    assert_eq!(all["data"][0]["title"], Value::Null);
    let detail = format!("/approvals/{}", row["id"].as_str().unwrap());
    let (_, detail) = world.as_user(3, "GET", &detail, Value::Null).await;
    assert_eq!(detail["data"]["title"], Value::Null);
}

#[tokio::test]
async fn approvals_and_plans_point_at_records_of_the_workspace() {
    let (Some(world), Some(other)) = (World::new().await, World::new().await) else {
        return;
    };
    let ask = |module: &str, id: Uuid| json!({ "module_code": module, "entity_id": id, "stage": "REVIEW" });
    let claim = Uuid::now_v7();
    world
        .run(&format!(
            "INSERT INTO m_expenses.mod_expense_claims
                 (id, scope_type, scope_id, employee_id, amount_minor, receipt_key)
             VALUES ('{claim}', 'INSTITUTION', '{}', '{}', 5000000, 'NOTA-2')",
            world.school, world.employee
        ))
        .await;
    let (_, unknown) = world
        .as_user(1, "POST", "/approvals", ask("expenses", Uuid::now_v7()))
        .await;
    assert_eq!(code(&unknown), "REFERENCE_NOT_FOUND", "{unknown}");
    let (_, foreign) = other
        .as_user(1, "POST", "/approvals", ask("expenses", claim))
        .await;
    assert_eq!(code(&foreign), "REFERENCE_NOT_FOUND", "{foreign}");
    let (_, unsupported) = world
        .as_user(1, "POST", "/approvals", ask("library", claim))
        .await;
    assert_eq!(code(&unsupported), "APPROVAL_NOT_SUPPORTED");
    let (status, body) = world
        .as_user(1, "POST", "/approvals", ask("expenses", claim))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, twice) = world
        .as_user(1, "POST", "/approvals", ask("expenses", claim))
        .await;
    assert_eq!(code(&twice), "APPROVAL_ALREADY_PENDING", "{twice}");

    // An instalment plan names a bill of the same workspace and stays within what is still open.
    let (student, invoice) = (Uuid::now_v7(), Uuid::now_v7());
    world
        .run(&format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ('{student}', 'INSTITUTION', '{}', '{}', 'Siswa Cicil', '2011-01-01')",
            world.school,
            digits(16)
        ))
        .await;
    world
        .run(&format!(
            "INSERT INTO m_invoicing.mod_invoices
                 (id, scope_type, scope_id, invoice_number, student_id, person_id,
                  total_minor, paid_minor)
             SELECT '{invoice}', 'INSTITUTION', '{}', 'C-1', id, person_id, 100000, 40000
             FROM m_students.mod_students WHERE id = '{student}'",
            world.school
        ))
        .await;
    let plan = |total: i64| {
        json!({ "title": "Cicil SPP", "total_minor": total, "installment_count": 3,
                "first_due_on": "2027-01-10", "invoice_ref": invoice })
    };
    let (_, foreign) = other
        .as_user(0, "POST", "/installments", plan(60_000))
        .await;
    assert_eq!(code(&foreign), "INVOICE_NOT_FOUND", "{foreign}");
    let (_, above) = world
        .as_user(0, "POST", "/installments", plan(60_001))
        .await;
    assert_eq!(code(&above), "PLAN_ABOVE_INVOICE", "{above}");
    let (status, made) = world
        .as_user(0, "POST", "/installments", plan(60_000))
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let payer = world
        .one(&format!(
            "SELECT person_id::text FROM m_students.mod_students WHERE id = '{student}'"
        ))
        .await;
    assert!(payer.is_some());
    assert_eq!(made["data"]["payer_person_id"].as_str(), payer.as_deref());
    let (_, second) = world.as_user(0, "POST", "/installments", plan(3_000)).await;
    assert_eq!(code(&second), "PLAN_EXISTS", "{second}");
}

/// What a plan says is still due always matches its bill, whichever of the two is paid.
#[tokio::test]
async fn an_instalment_plan_and_its_bill_stay_in_step() {
    let Some(world) = World::new().await else {
        return;
    };
    let (student, invoice) = (Uuid::now_v7(), Uuid::now_v7());
    world
        .run(&format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ('{student}', 'INSTITUTION', '{}', '{}', 'Siswa Angsur', '2011-01-01')",
            world.school,
            digits(16)
        ))
        .await;
    world
        .run(&format!(
            "INSERT INTO m_invoicing.mod_invoices
                 (id, scope_type, scope_id, invoice_number, student_id, person_id, total_minor)
             SELECT '{invoice}', 'INSTITUTION', '{}', 'C-2', id, person_id, 90000
             FROM m_students.mod_students WHERE id = '{student}'",
            world.school
        ))
        .await;
    let (status, made) = world
        .as_user(
            0,
            "POST",
            "/installments",
            json!({ "title": "Cicil", "total_minor": 90_000, "installment_count": 3,
                    "first_due_on": "2027-01-10", "invoice_ref": invoice }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let plan = made["data"]["id"].as_str().unwrap().to_string();
    let state = async || {
        world
            .one(&format!(
                "SELECT p.status || ' ' || string_agg(s.paid_minor::text, ',' ORDER BY s.seq)
                        || ' ' || i.status || ' ' || i.paid_minor
                 FROM m_installments.ins_plans p
                 JOIN m_installments.ins_schedules s ON s.plan_id = p.id
                 JOIN m_invoicing.mod_invoices i ON i.id = p.invoice_ref
                 WHERE p.id = '{plan}' GROUP BY p.status, i.status, i.paid_minor"
            ))
            .await
            .unwrap()
    };
    let schedule = |seq: i32| {
        format!(
            "SELECT id::text FROM m_installments.ins_schedules WHERE plan_id = '{plan}' AND seq = {seq}"
        )
    };
    let second = world.one(&schedule(2)).await.unwrap();
    let pay = format!("/installments/schedules/{second}/pay");
    let (_, wallet) = world
        .as_user(
            0,
            "POST",
            &pay,
            json!({ "amount_minor": 1_000, "channel": "WALLET" }),
        )
        .await;
    assert_eq!(code(&wallet), "INVALID_CHANNEL", "{wallet}");
    let mut transfer =
        json!({ "amount_minor": 30_000, "channel": "TRANSFER", "reference": "TRX-9" });
    let (_, bare) = world.as_user(0, "POST", &pay, transfer.clone()).await;
    assert_eq!(code(&bare), "TRANSFER_PROOF_REQUIRED", "{bare}");
    let (_, file) = world
        .as_user(0, "POST", "/files", common::proof("PAYMENT_PROOF"))
        .await;
    transfer["proof_file_key"] = json!(common::file_ref(&file["data"]));
    // The chosen instalment is paid, not the first one, and the bill gets a numbered receipt.
    let (status, body) = world.as_user(0, "POST", &pay, transfer).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(state().await, "ACTIVE 0,30000,0 PARTIAL 30000");
    let receipt = world
        .one(&format!(
            "SELECT channel || ' ' || reference || ' ' || (receipt_number IS NOT NULL)::text
             FROM m_invoicing.mod_invoice_payments WHERE invoice_id = '{invoice}'"
        ))
        .await;
    assert_eq!(receipt.as_deref(), Some("TRANSFER TRX-9 true"));

    // Paid at the counter: the earliest open instalments are settled.
    let counter = format!("/invoicing/{invoice}/pay");
    let (status, body) = world
        .as_user(
            0,
            "POST",
            &counter,
            json!({ "channel": "CASH", "amount_minor": 40_000 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(state().await, "ACTIVE 30000,30000,10000 PARTIAL 70000");
    let (_, above) = world
        .as_user(
            0,
            "POST",
            &counter,
            json!({ "channel": "CASH", "amount_minor": 20_000 }),
        )
        .await;
    assert!(above["error"].is_null(), "{above}");
    assert_eq!(state().await, "COMPLETED 30000,30000,30000 PAID 90000");

    // Money given back opens the last instalments again, and the nightly check keeps it so.
    world
        .run(&format!(
            "INSERT INTO m_invoicing.mod_invoice_adjustments
                 (id, invoice_id, kind, amount_minor, reason, requested_by_user_id, status)
             VALUES ('{}', '{invoice}', 'CREDIT_NOTE', 35000, 'Uji', '{}', 'APPLIED')",
            Uuid::now_v7(),
            world.users[0]
        ))
        .await;
    world
        .run(&format!(
            "UPDATE m_invoicing.mod_invoices SET paid_minor = 55000, status = 'PARTIAL'
             WHERE id = '{invoice}'"
        ))
        .await;
    assert_eq!(state().await, "ACTIVE 30000,25000,0 PARTIAL 55000");
    edutren_core::scheduler::jobs::invoicing_reconcile(&world.state, chrono::Utc::now())
        .await
        .unwrap();
    assert_eq!(state().await, "ACTIVE 30000,25000,0 PARTIAL 55000");

    // A cancelled bill ends its plan, and the plan cannot run again.
    world
        .run(&format!(
            "UPDATE m_invoicing.mod_invoices SET status = 'VOID' WHERE id = '{invoice}'"
        ))
        .await;
    assert_eq!(state().await, "CANCELLED 30000,25000,0 VOID 55000");
    let (_, again) = world
        .as_user(
            0,
            "POST",
            &format!("/installments/{plan}/status"),
            json!({ "status": "ACTIVE" }),
        )
        .await;
    assert_eq!(code(&again), "INVOICE_NOT_PAYABLE", "{again}");
}

#[tokio::test]
async fn a_renewed_session_stays_in_its_workspace() {
    let Some(world) = World::new().await else {
        return;
    };
    let second = Uuid::now_v7();
    let user = world.users[1];
    world
        .run(&format!(
            "INSERT INTO core_context_memberships
                 (id, user_id, scope_type, institution_id, role_code, created_at)
             VALUES ('{second}', '{user}', 'INSTITUTION', '{}', 'STAFF', NOW() + INTERVAL '1 hour')",
            world.school
        ))
        .await;
    let login = edutren_identity::auth::issue_session(&world.state, &Default::default(), user)
        .await
        .expect("sesi");
    let renew = |token: String, membership: Option<Uuid>| {
        let body = json!({ "refresh_token": token, "membership_id": membership });
        async { world.call("", "POST", "/auth/refresh", body).await.1 }
    };
    let kept = renew(login.refresh_token, Some(second)).await;
    assert_eq!(kept["data"]["active_context"]["id"], second.to_string());
    // A membership of somebody else opens nothing new.
    let next = kept["data"]["refresh_token"].as_str().unwrap().to_string();
    let other = renew(next, Some(Uuid::now_v7())).await;
    assert_ne!(other["data"]["active_context"]["id"], second.to_string());
    assert_eq!(other["data"]["active_context"]["role_code"], "TEACHER");
}

#[tokio::test]
async fn people_are_looked_up_by_nik_only_by_who_enters_them() {
    let Some(world) = World::new().await else {
        return;
    };
    let uri = format!("/persons/lookup-nik?nik=G{}", world.tail);
    let (_, admin) = world.as_user(0, "GET", &uri, Value::Null).await;
    assert_eq!(admin["data"]["full_name"], "Guru Alur");
    let (status, applicant) = world.as_user(2, "GET", &uri, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applicant["data"], Value::Null);
    let (_, me) = world.as_user(1, "GET", "/persons/me", Value::Null).await;
    assert_eq!(me["data"]["full_name"], "Guru Alur");
}

#[tokio::test]
async fn a_partner_key_opens_only_the_granted_data() {
    let Some(world) = World::new().await else {
        return;
    };
    let hash = edutren_core::license::token_hash(&format!("token-{}", world.tail));
    let key = format!("etm_{}", world.tail);
    let entitlements = json!({ "partner_permissions": [{
        "permission_id": "p1", "app": "Kantin", "scope": ["student_data"],
        "key_sha256": edutren_core::license::token_hash(&key),
        "institution_code": format!("K{}", world.tail),
    }]});
    world
        .run(&format!(
            "INSERT INTO core_license_status (id, token_hash, status, entitlements)
             VALUES (gen_random_uuid(), '{hash}', 'VALID', '{entitlements}')"
        ))
        .await;
    world
        .run(&format!(
            "INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'S{}', 'Siswa Mitra', '2011-01-01')",
            world.school, world.tail
        ))
        .await;
    let (status, body) = world
        .call(&key, "GET", "/partner/students", Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"][0]["full_name"], "Siswa Mitra");
    assert!(
        body["data"][0].get("nik").is_none(),
        "NIK tidak pernah keluar"
    );
    let (_, body) = world
        .call(&key, "GET", "/partner/employees", Value::Null)
        .await;
    assert_eq!(code(&body), "PARTNER_SCOPE_MISSING");
    let (status, _) = world
        .call("etm_salah", "GET", "/partner/students", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // A revoked license closes the door for its partners too.
    world
        .run(&format!(
            "UPDATE core_license_status SET status = 'REVOKED' WHERE token_hash = '{hash}'"
        ))
        .await;
    let (status, _) = world
        .call(&key, "GET", "/partner/students", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn data_changes_queue_the_subscribed_webhooks() {
    let Some(world) = World::new().await else {
        return;
    };
    let hook = json!({ "name": "Kantin", "target_url": "https://hook.invalid/edutren",
                       "events": ["student.created"] });
    let (status, body) = world.as_user(0, "POST", "/open_api/webhooks", hook).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["data"]["webhook"].get("secret_sealed").is_none());
    let id = body["data"]["webhook"]["id"].as_str().unwrap().to_string();
    let student =
        json!({ "nik": digits(16), "full_name": "Siswa Baru", "birth_date": "2011-01-01" });
    let (status, body) = world.as_user(0, "POST", "/students", student).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let queued = world
        .one(&format!(
            "SELECT payload #>> '{{data,full_name}}' FROM m_open_api.oapi_deliveries
             WHERE webhook_id = '{id}' AND event = 'student.created' AND status = 'QUEUED'"
        ))
        .await;
    assert_eq!(queued.as_deref(), Some("Siswa Baru"));

    // The receiver does not exist: the attempt is counted, explained, and tried again later.
    let mut state = None;
    for _ in 0..20 {
        mod_services::open_api::deliver_due(&world.state)
            .await
            .expect("pengiriman");
        state = world
            .one(&format!(
                "SELECT status || ':' || attempts || ':' || (last_error IS NOT NULL)
                        || ':' || (next_attempt_at > NOW())
                 FROM m_open_api.oapi_deliveries WHERE webhook_id = '{id}'"
            ))
            .await;
        if state.as_deref() != Some("QUEUED:0:false:false") {
            break;
        }
    }
    assert_eq!(state.as_deref(), Some("QUEUED:1:true:true"));
}

#[tokio::test]
async fn a_phone_that_changes_hands_only_gets_the_new_owners_messages() {
    let Some(world) = World::new().await else {
        return;
    };
    let token = format!("ExponentPushToken[{}]", world.tail);
    let body = json!({ "token": token, "platform": "ANDROID" });
    for user in [1, 3] {
        let (status, answer) = world
            .as_user(user, "POST", "/notifications/push-tokens", body.clone())
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    let owner = format!("SELECT user_id::text FROM core_push_tokens WHERE token = '{token}'");
    assert_eq!(world.one(&owner).await, Some(world.users[3].to_string()));
    let remove = json!({ "token": token });
    world
        .as_user(1, "DELETE", "/notifications/push-tokens", remove.clone())
        .await;
    assert!(world.one(&owner).await.is_some(), "bukan miliknya");
    world
        .as_user(3, "DELETE", "/notifications/push-tokens", remove)
        .await;
    assert!(world.one(&owner).await.is_none());
}

async fn seed(
    world: &World,
    kind: edutren_core::registry::ScopeType,
    id: Uuid,
    category: Option<&str>,
) -> edutren_core::dev_seed::DevSeedSummary {
    edutren_core::dev_seed::seed_workspace(&world.state, kind, id, category, world.users[0])
        .await
        .unwrap_or_else(|error| panic!("{category:?}: {error}"))
}

/// Rows of a workspace that contradict each other, as `count:what` lines.
async fn contradictions(world: &World, id: Uuid) -> String {
    world
        .one(&format!(
            r#"SELECT string_agg(n || ':' || what, ', ') FROM (
                SELECT 'wali kelas ganda jam' AS what, count(*) AS n
                FROM m_academic.edu_schedules a JOIN m_academic.edu_schedules b
                  ON a.id < b.id AND a.scope_id = b.scope_id AND a.day_of_week = b.day_of_week
                 AND (a.employee_id = b.employee_id OR a.study_group_id = b.study_group_id)
                 AND a.starts_minute < b.ends_minute AND b.starts_minute < a.ends_minute
                WHERE a.scope_id = '{id}'
                UNION ALL
                SELECT 'kelas kuliah bentrok', count(*)
                FROM m_academic.pt_class_offerings a JOIN m_academic.pt_class_offerings b
                  ON a.id < b.id AND a.scope_id = b.scope_id AND a.period_id = b.period_id
                 AND (a.lecturer_employee_id = b.lecturer_employee_id OR a.room = b.room)
                JOIN LATERAL m_academic.pt_meetings(a.day_of_week, a.starts_minute, a.ends_minute, a.room, a.more_meetings) x ON TRUE
                JOIN LATERAL m_academic.pt_meetings(b.day_of_week, b.starts_minute, b.ends_minute, b.room, b.more_meetings) y ON x.day_of_week = y.day_of_week
                 AND x.starts_minute < y.ends_minute AND y.starts_minute < x.ends_minute
                WHERE a.scope_id = '{id}'
                UNION ALL
                SELECT 'siswa tanpa kelas atau prodi', count(*) FROM m_students.mod_students
                WHERE scope_id = '{id}' AND study_group_id IS NULL AND study_program_id IS NULL
                UNION ALL
                SELECT 'siswa tanpa NIS', count(*) FROM m_students.mod_students
                WHERE scope_id = '{id}' AND nis IS NULL
                UNION ALL
                SELECT 'siswa tanpa wali utama', count(*) FROM m_students.mod_students s
                WHERE s.scope_id = '{id}' AND NOT EXISTS (
                    SELECT 1 FROM core_guardianships g
                    WHERE g.student_person_id = s.person_id AND g.is_primary)
                UNION ALL
                SELECT 'bayar tidak cocok', count(*) FROM m_invoicing.mod_invoices i
                WHERE i.scope_id = '{id}' AND i.paid_minor <> COALESCE((
                    SELECT sum(p.amount_minor) FROM m_invoicing.mod_invoice_payments p
                    WHERE p.invoice_id = i.id), 0)
                UNION ALL
                SELECT 'saldo tidak cocok', count(*) FROM m_wallet.mod_wallets w
                WHERE w.scope_id IN (SELECT '{id}' UNION SELECT foundation_id FROM core_institutions
                                     WHERE id = '{id}')
                  AND (w.balance_minor < 0 OR w.balance_minor <> (
                    SELECT sum(CASE t.tx_type WHEN 'TOPUP' THEN t.amount_minor
                                              ELSE -t.amount_minor END)
                    FROM m_wallet.mod_wallet_transactions t WHERE t.wallet_id = w.id))
                UNION ALL
                SELECT 'dompet di luar Yayasannya', count(*) FROM m_wallet.mod_wallets w
                JOIN core_institutions i ON i.id = w.scope_id
                WHERE i.id = '{id}' AND i.foundation_id IS NOT NULL
                UNION ALL
                SELECT 'asrama salah gender', count(*)
                FROM m_boarding.edu_dorm_placements p
                JOIN m_boarding.edu_dormitories d ON d.id = p.dormitory_id
                JOIN m_students.mod_students s ON s.id = p.student_id
                WHERE p.scope_id = '{id}'
                  AND (d.gender = 'PUTRA') <> (s.gender = 'L')
                UNION ALL
                SELECT 'pinjaman tidak cocok', count(*) FROM m_library.lib_book_copies c
                WHERE c.scope_id = '{id}' AND (c.status = 'LOANED') <> EXISTS (
                    SELECT 1 FROM m_library.lib_circulations l
                    WHERE l.copy_id = c.id AND l.returned_on IS NULL)
            ) checks WHERE n > 0"#
        ))
        .await
        .unwrap_or_default()
}

#[tokio::test]
async fn sample_data_fits_every_kind_of_institution() {
    let Some(world) = World::new().await else {
        return;
    };
    let institution = edutren_core::registry::ScopeType::Institution;
    // Category, kind, classes, and a table that this kind of institution must have rows in.
    let kinds = [
        ("FORMAL", "PAUD", 5, "m_attendance.mod_attendance"),
        ("FORMAL", "TK", 4, "m_academic.edu_calendar_events"),
        ("FORMAL", "SD", 6, "m_academic.grd_scores"),
        (
            "FORMAL",
            "MI",
            6,
            "m_student_affairs.saf_extracurricular_members",
        ),
        ("FORMAL", "SMP", 6, "m_counseling.bk_cases"),
        ("FORMAL", "MTS", 6, "m_discipline.saf_discipline_points"),
        ("FORMAL", "SMA", 6, "m_library.lib_circulations"),
        ("FORMAL", "MA", 6, "m_students.ppdb_applications"),
        ("FORMAL", "SMK", 6, "m_academic.edu_specializations"),
        (
            "PESANTREN",
            "PONDOK_SALAF",
            6,
            "m_boarding.edu_tahfidz_logs",
        ),
        ("PESANTREN", "PONDOK_MODERN", 6, "m_wallet.mod_wallets"),
        ("PESANTREN", "DINIYAH", 6, "m_academic.grd_components"),
        ("NON_FORMAL", "LKP_KURSUS", 3, "m_courses.crs_certificates"),
        ("NON_FORMAL", "PKBM", 3, "m_courses.crs_assessments"),
        (
            "NON_FORMAL",
            "BIMBEL",
            3,
            "m_courses.crs_session_attendance",
        ),
        ("HIGHER_ED", "UNIVERSITAS", 0, "m_academic.pt_grades"),
        ("HIGHER_ED", "POLITEKNIK", 0, "m_academic.pt_krs_items"),
        ("HIGHER_ED", "AKADEMI", 0, "m_academic.pt_student_semesters"),
        ("HIGHER_ED", "MAHAD_ALY", 0, "m_academic.pt_class_offerings"),
    ];
    for (category, sub_type, classes, table) in kinds {
        let id = Uuid::now_v7();
        world
            .run(&format!(
                "INSERT INTO core_institutions (id, governance_mode, category, sub_type, code, name)
                 VALUES ('{id}', 'STANDALONE', '{category}', '{sub_type}', 'D{}', 'Demo {sub_type}')",
                &id.simple().to_string()[20..]
            ))
            .await;
        let first = seed(&world, institution, id, Some(category)).await;
        assert_eq!(first.skipped, Vec::<&str>::new(), "{sub_type}: {first:?}");
        assert_eq!(first.students, 36, "{sub_type}: {first:?}");
        assert_eq!(first.classes, classes, "{sub_type}: {first:?}");
        assert!(first.employees >= 8, "{sub_type}: {first:?}");
        assert!(
            first.guardians >= 60 && first.invoices >= 72,
            "{sub_type}: {first:?}"
        );
        let rows = world
            .one(&format!(
                "SELECT count(*)::text FROM {table} WHERE scope_id = '{id}'"
            ))
            .await;
        assert_ne!(rows.as_deref(), Some("0"), "{sub_type}: {table}");
        assert_eq!(contradictions(&world, id).await, "", "{sub_type}");

        // A second run finds everything in place.
        let again = seed(&world, institution, id, Some(category)).await;
        let expected = edutren_core::dev_seed::DevSeedSummary {
            modules_enabled: first.modules_enabled,
            ..Default::default()
        };
        assert_eq!(again, expected, "{sub_type}");
    }
}

/// The start and end of a semester, holidays, and the even semester each make other rows.
#[tokio::test]
async fn sample_data_can_be_made_on_any_day_of_the_year() {
    let Some(world) = World::new().await else {
        return;
    };
    for day in [
        "2026-07-01",
        "2026-08-17",
        "2027-01-02",
        "2027-02-28",
        "2027-06-29",
    ] {
        for (category, sub_type) in [
            ("FORMAL", "SD"),
            ("PESANTREN", "PONDOK_SALAF"),
            ("NON_FORMAL", "LKP_KURSUS"),
            ("HIGHER_ED", "UNIVERSITAS"),
        ] {
            let id = Uuid::now_v7();
            world
                .run(&format!(
                    "INSERT INTO core_institutions
                         (id, governance_mode, category, sub_type, code, name)
                     VALUES ('{id}', 'STANDALONE', '{category}', '{sub_type}', 'D{}', 'Demo')",
                    &id.simple().to_string()[20..]
                ))
                .await;
            let summary = edutren_core::dev_seed::seed_workspace_on(
                &world.state,
                edutren_core::registry::ScopeType::Institution,
                id,
                Some(category),
                world.users[0],
                day.parse().unwrap(),
            )
            .await
            .unwrap_or_else(|error| panic!("{day} {sub_type}: {error}"));
            assert_eq!(
                summary.skipped,
                Vec::<&str>::new(),
                "{day} {sub_type}: {summary:?}"
            );
            assert_eq!(summary.students, 36, "{day} {sub_type}");
            assert_eq!(contradictions(&world, id).await, "", "{day} {sub_type}");
        }
    }
}

#[tokio::test]
async fn sample_institutions_of_a_foundation_share_its_school_year() {
    use edutren_core::registry::ScopeType;
    let Some(world) = World::new().await else {
        return;
    };
    let foundation = Uuid::now_v7();
    let code = &foundation.simple().to_string()[20..];
    world
        .run(&format!(
            "INSERT INTO core_foundations (id, code, name)
             VALUES ('{foundation}', 'Y{code}', 'Yayasan Demo')"
        ))
        .await;
    let summary = seed(&world, ScopeType::Foundation, foundation, None).await;
    assert_eq!(summary.skipped, Vec::<&str>::new());
    assert_eq!(
        (summary.employees, summary.academic_periods),
        (8, 1),
        "{summary:?}"
    );
    for (category, sub_type) in [
        ("FORMAL", "SMP"),
        ("PESANTREN", "PONDOK_SALAF"),
        ("HIGHER_ED", "UNIVERSITAS"),
    ] {
        let id = Uuid::now_v7();
        world
            .run(&format!(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, sub_type, code, name)
                 VALUES ('{id}', '{foundation}', 'MANAGED', '{category}', '{sub_type}', 'D{}',
                         'Demo {sub_type}')",
                &id.simple().to_string()[20..]
            ))
            .await;
        let summary = seed(&world, ScopeType::Institution, id, Some(category)).await;
        assert_eq!(
            summary.skipped,
            Vec::<&str>::new(),
            "{sub_type}: {summary:?}"
        );
        assert_eq!(summary.students, 36, "{sub_type}: {summary:?}");
        assert_eq!(contradictions(&world, id).await, "", "{sub_type}");
        let own_years = world
            .one(&format!(
                "SELECT count(*)::text FROM m_academic.edu_academic_years WHERE scope_id = '{id}'"
            ))
            .await;
        assert_eq!(own_years.as_deref(), Some("0"), "{sub_type}");
    }
}

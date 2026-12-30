//! One record of who is in which class, attendance that names the employee, and the portal rows
//! an account may read about itself.
//! Real database; skipped without `DATABASE_URL`.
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
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    pool: PgPool,
    scope: Uuid,
    admin: String,
    teacher: String,
    student: String,
    guardian: String,
    employee: Uuid,
    pupils: Vec<Uuid>,
    period: Uuid,
    grade: Uuid,
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji rombel dan data sendiri dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/academic", mod_academic::router())
        .nest("/approvals", mod_approvals::router())
        .nest("/attendance", mod_attendance::router())
        .nest("/payroll", mod_payroll::router())
        .nest("/students", mod_students::router())
        .nest("/time_off", mod_time_off::router())
        .nest("/portal/academic", mod_academic::portal_router())
        .nest("/portal/attendance", mod_attendance::portal_router())
        .nest("/portal/counseling", mod_counseling::portal_router())
        .nest("/portal/invoicing", mod_invoicing::portal_router())
        .nest("/portal/payroll", mod_payroll::portal_router())
        .nest("/portal/time_off", mod_time_off::portal_router())
        .nest("/portal/wallet", mod_wallet::portal_router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let scope = Uuid::now_v7();
    let tail = scope.simple().to_string()[20..].to_string();
    let [adult, child, parent, employee, period, grade] = [(); 6].map(|()| Uuid::now_v7());
    let users = [(); 4].map(|()| Uuid::now_v7());
    let pupils: Vec<Uuid> = (0..4).map(|_| Uuid::now_v7()).collect();
    let mut statements = vec![
        format!(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ('{scope}', 'STANDALONE', 'FORMAL', 'R{tail}', 'Sekolah Uji Rombel')"
        ),
        format!(
            "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date) VALUES
                 ('{adult}', '{scope}', 'A{tail}', 'Bu Sari', '1985-01-01'),
                 ('{child}', '{scope}', 'B{tail}', 'Nadia', '2010-01-01'),
                 ('{parent}', '{scope}', 'C{tail}', 'Pak Umar', '1980-01-01')"
        ),
        format!(
            "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
             VALUES ('{parent}', '{child}')"
        ),
        format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id) VALUES
                 ('{}', 'a-{tail}@uji.test', 'Admin', 'x', NULL),
                 ('{}', 'b-{tail}@uji.test', 'Bu Sari', 'x', '{adult}'),
                 ('{}', 'c-{tail}@uji.test', 'Nadia', 'x', '{child}'),
                 ('{}', 'd-{tail}@uji.test', 'Pak Umar', 'x', '{parent}')",
            users[0], users[1], users[2], users[3]
        ),
        format!(
            "INSERT INTO m_employees.mod_employees
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
             VALUES ('{employee}', 'INSTITUTION', '{scope}', 'A{tail}', 'Bu Sari', '1985-01-01',
                     '{adult}', 300000000)"
        ),
        format!(
            "INSERT INTO m_academic.edu_academic_periods
                 (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
             VALUES ('{period}', 'INSTITUTION', '{scope}', 'Ganjil', '2098-07-01', '2098-12-20', TRUE)"
        ),
        format!(
            "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
             VALUES ('{grade}', 'INSTITUTION', '{scope}', 'X')"
        ),
    ];
    for (i, id) in pupils.iter().enumerate() {
        let (name, person) = match i {
            0 => ("Nadia".to_string(), format!("'{child}'")),
            _ => (format!("Siswa {i}"), "NULL".to_string()),
        };
        statements.push(format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ('{id}', 'INSTITUTION', '{scope}', '{i}S{tail}', '{name}', '2010-01-01', {person})"
        ));
    }
    let world = World {
        app,
        pool,
        scope,
        admin: token(users[0], scope, "INSTITUTION_ADMIN"),
        teacher: token(users[1], scope, "TEACHER"),
        student: token(users[2], scope, "STUDENT"),
        guardian: token(users[3], scope, "GUARDIAN"),
        employee,
        pupils,
        period,
        grade,
    };
    for sql in statements {
        world.run(&sql).await;
    }
    Some(world)
}

fn token(sub: Uuid, institution: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution),
        role_code: Some(role.into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(std::env::var("JWT_ACCESS_SECRET").unwrap().as_bytes()),
    )
    .unwrap()
}

impl World {
    async fn run(&self, sql: &str) {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query(sql)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn scalar<T>(&self, sql: &str) -> T
    where
        T: Send + Unpin + sqlx::Type<sqlx::Postgres> + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
    {
        let bypass = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(bypass, async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self, token: &str, path: &str) -> Vec<Value> {
        let (status, body) = self.send(token, "GET", path, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body["data"].as_array().expect("daftar").clone()
    }

    async fn class(&self, name: &str, kind: &str, quota: i32) -> Uuid {
        let id = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO m_academic.edu_study_groups
                 (id, scope_type, scope_id, period_id, grade_level_id, name, group_type, quota)
             VALUES ('{id}', 'INSTITUTION', '{}', '{}', '{}', '{name}', '{kind}', {quota})",
            self.scope, self.period, self.grade
        ))
        .await;
        id
    }

    async fn change(&self, class: Uuid, body: Value) -> (StatusCode, Value) {
        let path = format!("/academic/study-groups/{class}/members");
        self.send(&self.admin, "PATCH", &path, body).await
    }

    /// Classes a student is in, and the one shown on the student's own record.
    async fn classes_of(&self, student: Uuid) -> (i64, Option<Uuid>) {
        let count = self
            .scalar(&format!(
                "SELECT COUNT(*) FROM m_academic.edu_study_group_memberships
                 WHERE student_id = '{student}'"
            ))
            .await;
        let shown = self
            .scalar(&format!(
                "SELECT study_group_id FROM m_students.mod_students WHERE id = '{student}'"
            ))
            .await;
        (count, shown)
    }
}

fn members(body: &Value) -> Vec<&str> {
    body["data"]["students"]
        .as_array()
        .expect("siswa")
        .iter()
        .filter(|student| student["member"] == true)
        .filter_map(|student| student["full_name"].as_str())
        .collect()
}

#[tokio::test]
async fn a_class_is_filled_in_one_save() {
    let Some(w) = world().await else { return };
    let [nadia, one, two, three] = w.pupils[..] else {
        unreachable!()
    };
    let a = w.class("X-A", "PRIMARY_HOMEROOM", 2).await;
    let b = w.class("X-B", "PRIMARY_HOMEROOM", 32).await;

    let (status, body) = w.change(a, json!({"add": [nadia, one]})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(members(&body), ["Nadia", "Siswa 1"]);
    assert_eq!(w.classes_of(nadia).await, (1, Some(a)));

    // The class is full, and a refused save changes nothing.
    let (status, body) = w.change(a, json!({"add": [two]})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "ACADEMIC_GROUP_QUOTA_FULL");
    // Seats are freed before new students take them.
    let (status, body) = w.change(a, json!({"add": [two], "remove": [one]})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(members(&body), ["Nadia", "Siswa 2"]);
    assert_eq!(w.classes_of(one).await, (0, None));

    // Someone placed in another class is named, and only moves when that is asked for.
    let (status, body) = w.change(b, json!({"add": [one, nadia]})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "ACADEMIC_HOMEROOM_TAKEN");
    let message = body["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("Nadia "), "{message}");
    assert_eq!(w.classes_of(one).await, (0, None), "batal seluruhnya");
    let (status, body) = w
        .change(b, json!({"add": [one], "transfer": [nadia]}))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(w.classes_of(nadia).await, (1, Some(b)));

    // The other class is shown next to the student.
    let path = format!("/academic/study-groups/{a}/roster");
    let (status, body) = w.send(&w.admin, "GET", &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let row = body["data"]["students"]
        .as_array()
        .unwrap()
        .iter()
        .find(|student| student["student_id"] == json!(nadia))
        .unwrap();
    assert_eq!(row["other_class"], "X-B");
    assert_eq!(body["data"]["quota"], 2);

    for (body, status) in [
        (json!({}), StatusCode::UNPROCESSABLE_ENTITY),
        (
            json!({"add": [three], "remove": [three]}),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (json!({"add": [Uuid::now_v7()]}), StatusCode::NOT_FOUND),
    ] {
        assert_eq!(w.change(b, body.clone()).await.0, status, "{body}");
    }

    // An elective class is joined next to the home class.
    let elective = w.class("Fisika 1", "ELECTIVE_MOVING_CLASS", 32).await;
    let (status, body) = w.change(elective, json!({"add": [nadia]})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(w.classes_of(nadia).await, (2, Some(b)));
}

#[tokio::test]
async fn the_student_form_writes_the_same_class_record() {
    let Some(w) = world().await else { return };
    let student = w.pupils[1];
    let a = w.class("X-A", "PRIMARY_HOMEROOM", 1).await;
    let b = w.class("X-B", "PRIMARY_HOMEROOM", 32).await;
    let elective = w.class("Fisika 1", "ELECTIVE_MOVING_CLASS", 32).await;
    let path = format!("/students/{student}");
    let choose = |class: Option<Uuid>| json!({"study_group_id": class});

    let (status, body) = w.send(&w.admin, "PATCH", &path, choose(Some(a))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(w.classes_of(student).await, (1, Some(a)));
    let (status, body) = w.send(&w.admin, "PATCH", &path, choose(Some(b))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(w.classes_of(student).await, (1, Some(b)));

    // The form follows the quota as well, and only offers home classes.
    assert_eq!(
        w.change(a, json!({"add": [w.pupils[2]]})).await.0,
        StatusCode::OK
    );
    let (status, body) = w.send(&w.admin, "PATCH", &path, choose(Some(a))).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (status, body) = w
        .send(&w.admin, "PATCH", &path, choose(Some(elective)))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "STUDENT_CLASS_NOT_HOMEROOM");
    assert_eq!(w.classes_of(student).await, (1, Some(b)));

    let digits: String = Uuid::now_v7()
        .as_bytes()
        .iter()
        .map(|byte| char::from(b'0' + byte % 10))
        .collect();
    let (status, body) = w
        .send(
            &w.admin,
            "POST",
            "/students",
            json!({"nik": digits, "full_name": "Baru", "birth_date": "2010-02-02",
                   "enrolled_on": "2098-07-15", "study_group_id": b}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let created: Uuid = body["data"]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(w.classes_of(created).await, (1, Some(b)));
}

#[tokio::test]
async fn leave_and_attendance_of_an_employee_reach_the_payslip() {
    let Some(w) = world().await else { return };
    let (status, body) = w
        .send(
            &w.teacher,
            "POST",
            "/time_off",
            json!({"leave_type": "SAKIT", "start_date": "2098-08-04", "end_date": "2098-08-05",
                   "reason": "Demam"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let leave = body["data"]["id"].as_str().unwrap().to_string();
    let (status, body) = w
        .send(
            &w.admin,
            "POST",
            &format!("/time_off/requests/{leave}/decide"),
            json!({"decision": "APPROVED"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = w
        .send(
            &w.admin,
            "POST",
            "/attendance",
            json!({"person_id": w.employee, "person_type": "GTK", "method": "MANUAL",
                   "attendance_date": "2098-08-06", "status": "ALPA"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let rows = w.get(&w.admin, "/attendance").await;
    assert_eq!(rows.len(), 3);
    for row in &rows {
        assert_eq!(row["person_id"], json!(w.employee), "{row}");
        assert_eq!(row["person_name"], "Bu Sari", "{row}");
    }
    assert_eq!(w.get(&w.teacher, "/portal/attendance").await.len(), 3);

    let (status, body) = w
        .send(
            &w.admin,
            "POST",
            "/payroll/rates",
            json!({
                "effective_from": "2098-01-01", "source": "uji",
                "teaching_rate_minor": 0, "substitute_rate_minor": 0,
                "bpjs_kesehatan_employee_bp": 100, "bpjs_kesehatan_employer_bp": 400,
                "bpjs_kesehatan_cap_minor": 1_200_000_000,
                "bpjs_jht_employee_bp": 200, "bpjs_jht_employer_bp": 370,
                "bpjs_jp_employee_bp": 100, "bpjs_jp_employer_bp": 200,
                "bpjs_jp_cap_minor": 1_000_000_000,
                "bpjs_jkk_employer_bp": 24, "bpjs_jkm_employer_bp": 30,
                "default_ter_category": "A"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let run = Uuid::now_v7();
    w.run(&format!(
        "INSERT INTO m_payroll.mod_payroll_runs (id, scope_type, scope_id, period)
         VALUES ('{run}', 'INSTITUTION', '{}', '2098-08')",
        w.scope
    ))
    .await;
    let (status, body) = w
        .send(
            &w.admin,
            "POST",
            &format!("/payroll/runs/{run}/calculate"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Leave is not absence; the one missed day comes from the attendance page.
    assert_eq!(body["data"][0]["alpha_days"], 1, "{body}");

    // Employees see a payslip once it is final.
    assert!(
        w.get(&w.teacher, "/portal/payroll/payslips")
            .await
            .is_empty()
    );
    w.run(&format!(
        "UPDATE m_payroll.mod_payroll_runs SET status = 'POSTED' WHERE id = '{run}'"
    ))
    .await;
    let slips = w.get(&w.teacher, "/portal/payroll/payslips").await;
    assert_eq!(slips.len(), 1);
    assert_eq!(slips[0]["period"], "2098-08");
}

#[tokio::test]
async fn portal_accounts_read_their_own_rows_by_name() {
    let Some(w) = world().await else { return };
    let nadia = w.pupils[0];
    let class = w.class("X-A", "PRIMARY_HOMEROOM", 32).await;
    assert_eq!(
        w.change(class, json!({"add": [nadia]})).await.0,
        StatusCode::OK
    );
    for (student, title) in [(nadia, "SPP Nadia"), (w.pupils[1], "SPP orang lain")] {
        w.run(&format!(
            "INSERT INTO m_invoicing.mod_invoices
                 (id, scope_type, scope_id, invoice_number, student_id, total_minor, title)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{}', '{}', '{student}', 25000000, '{title}')",
            w.scope,
            &student.simple().to_string()[20..]
        ))
        .await;
    }
    w.run(&format!(
        "INSERT INTO m_wallet.mod_wallets (id, scope_type, scope_id, person_id, person_type, pin_hash)
         SELECT gen_random_uuid(), 'INSTITUTION', '{}', person_id, 'STUDENT', 'rahasia'
         FROM m_students.mod_students WHERE id = '{nadia}'",
        w.scope
    ))
    .await;

    // A student sees their own bill; a guardian sees that of the child.
    for token in [&w.student, &w.guardian] {
        let bills = w.get(token, "/portal/invoicing").await;
        assert_eq!(bills.len(), 1, "{bills:?}");
        assert_eq!(bills[0]["title"], "SPP Nadia");
        assert_eq!(bills[0]["student_name"], "Nadia");
        let wallets = w.get(token, "/portal/wallet").await;
        assert_eq!(wallets[0]["person_name"], "Nadia");
        assert!(!wallets[0].to_string().contains("rahasia"));
    }

    let ask = |topic: &str| json!({"topic": topic, "description": "Butuh teman bicara"});
    let path = "/portal/counseling/requests";
    let (status, body) = w.send(&w.student, "POST", path, ask("PRIBADI")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = w.send(&w.student, "POST", path, ask("CUACA")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(w.get(&w.student, path).await.len(), 1);

    // Staff read their own rows on the same routes, and nobody else's.
    for path in ["/portal/time_off/requests", "/portal/payroll/payslips"] {
        assert!(w.get(&w.teacher, path).await.is_empty(), "{path}");
        assert!(w.get(&w.student, path).await.is_empty(), "{path}");
    }
}

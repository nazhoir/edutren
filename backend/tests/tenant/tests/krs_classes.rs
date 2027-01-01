//! Study plans: classes are picked within their limits, the advisor approves them, approval opens
//! the class to grades, and final grades give the semester results. Real database; skipped when `DATABASE_URL` is unset.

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
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// A campus with two students, a lecturer with an account who advises both, and an admin who
/// teaches nothing.
struct Campus {
    app: Router,
    pool: PgPool,
    admin: String,
    lecturer: String,
    /// The same lecturer signed in as a teacher, not as an administrator.
    teacher: String,
    students: [Uuid; 2],
    /// The two students, signed in to their portal.
    portal: [String; 2],
    employee: Uuid,
    program: Uuid,
    other_program: Uuid,
    /// Odd semester, then even semester.
    periods: [Uuid; 2],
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

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn campus() -> Option<Campus> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji KRS dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/academic", mod_academic::router())
        .nest("/higher-ed", mod_higher_ed::router())
        .nest("/portal/higher-ed", mod_higher_ed::portal_router())
        .nest("/students", mod_students::router())
        .nest("/rows", edutren_core::generic_crud::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);
    let [
        id,
        nadia,
        umar,
        employee,
        admin,
        lecturer,
        nadia_account,
        umar_account,
    ] = [(); 8].map(|()| Uuid::now_v7());
    let tail = id.simple().to_string()[20..].to_string();
    let mut statements = vec![
        format!(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ('{id}', 'STANDALONE', 'HIGHER_ED', 'K{tail}', 'Kampus Uji')"
        ),
        format!(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             SELECT gen_random_uuid(), 'INSTITUTION', '{id}', code
             FROM unnest(ARRAY['academic', 'course_registration']) code"
        ),
    ];
    for (person, mark, name) in [
        (nadia, "N", "Nadia"),
        (umar, "U", "Umar"),
        (employee, "D", "Bu Sari"),
    ] {
        statements.push(format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date, owner_institution_id)
             VALUES ('{person}', '{mark}{tail}', '{name}', '2000-01-01', '{id}')"
        ));
    }
    for (student, mark, name) in [(nadia, "N", "Nadia"), (umar, "U", "Umar")] {
        statements.push(format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ('{student}', 'INSTITUTION', '{id}', '{mark}{tail}', '{name}', '2000-01-01',
                     '{student}')"
        ));
    }
    statements.push(format!(
        "INSERT INTO m_employees.mod_employees
             (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
         VALUES ('{employee}', 'INSTITUTION', '{id}', 'D{tail}', 'Bu Sari', '2000-01-01',
                 '{employee}', 0)"
    ));
    for (account, person) in [
        (admin, "NULL".into()),
        (lecturer, format!("'{employee}'")),
        (nadia_account, format!("'{nadia}'")),
        (umar_account, format!("'{umar}'")),
    ] {
        statements.push(format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ('{account}', '{account}@uji.test', 'Akun', 'x', {person})"
        ));
    }
    tenant::scope(bypass(), async {
        for sql in statements {
            sqlx::query(&sql)
                .execute(&pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        }
    })
    .await;
    let mut campus = Campus {
        app,
        pool,
        admin: token(admin, id, "INSTITUTION_ADMIN"),
        lecturer: token(lecturer, id, "INSTITUTION_ADMIN"),
        teacher: token(lecturer, id, "TEACHER"),
        students: [nadia, umar],
        portal: [nadia_account, umar_account].map(|account| token(account, id, "STUDENT")),
        employee,
        program: Uuid::nil(),
        other_program: Uuid::nil(),
        periods: [Uuid::nil(); 2],
    };
    let faculty = campus
        .create(
            "/higher-ed/faculties",
            json!({"code": "FT", "name": "Tarbiyah"}),
        )
        .await;
    for (code, slot) in [("PAI", 0), ("PBA", 1)] {
        let program = campus
            .create(
                "/higher-ed/study-programs",
                json!({"faculty_id": faculty, "code": code, "name": code, "level": "S1"}),
            )
            .await;
        match slot {
            0 => campus.program = program,
            _ => campus.other_program = program,
        }
    }
    for (slot, name, from, to) in [
        (0, "Ganjil", "2098-07-01", "2098-12-20"),
        (1, "Genap", "2099-01-05", "2099-06-20"),
    ] {
        campus.periods[slot] = campus
            .create(
                "/academic/periods",
                json!({"name": name, "starts_on": from, "ends_on": to}),
            )
            .await;
    }
    campus
        .advise(&campus.admin, json!({"add": campus.students}))
        .await;
    Some(campus)
}

impl Campus {
    async fn send(&self, who: &str, path: &str, body: &Value) -> (StatusCode, Value) {
        let (method, path) = path.split_once(' ').unwrap_or(("POST", path));
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {who}"))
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

    async fn ok(&self, who: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(who, path, &body).await;
        assert_eq!(status, StatusCode::OK, "{path} {body}: {reply}");
        reply["data"].clone()
    }

    /// The error code of a request that must fail.
    async fn refused(&self, who: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(who, path, &body).await;
        assert!(status.is_client_error(), "{path} {body}: {status} {reply}");
        reply["error"]["code"].as_str().unwrap_or("").to_string()
    }

    async fn create(&self, path: &str, body: Value) -> Uuid {
        id_of(&self.ok(&self.admin, path, body).await)
    }

    /// Change the students the lecturer advises.
    async fn advise(&self, who: &str, body: Value) -> Value {
        let path = format!("PATCH /students/advisors/{}/students", self.employee);
        self.ok(who, &path, body).await
    }

    async fn course(&self, code: &str, credits: i64, extra: Value) -> Uuid {
        let mut body = json!({"study_program_id": self.program, "code": code, "name": code,
                              "credits": credits});
        merge(&mut body, extra);
        self.create("/higher-ed/courses", body).await
    }

    async fn class(&self, course: Uuid, code: &str, extra: Value) -> Uuid {
        let mut body = json!({"course_id": course, "period_id": self.periods[0],
                              "class_code": code, "capacity": 40,
                              "lecturer_employee_id": self.employee});
        merge(&mut body, extra);
        self.create("/higher-ed/class-offerings", body).await
    }

    async fn plan(&self, student: Uuid, term: usize) -> Uuid {
        self.create(
            "/higher-ed/krs",
            json!({"student_id": student, "study_program_id": self.program,
                   "period_id": self.periods[term], "semester": term + 1}),
        )
        .await
    }

    async fn pick(&self, plan: Uuid, classes: &[Uuid]) -> Value {
        self.ok(
            &self.admin,
            &format!("PUT /higher-ed/krs/{plan}/classes"),
            json!({"offering_ids": classes}),
        )
        .await
    }

    async fn pick_refused(&self, plan: Uuid, classes: &[Uuid]) -> String {
        self.refused(
            &self.admin,
            &format!("PUT /higher-ed/krs/{plan}/classes"),
            json!({"offering_ids": classes}),
        )
        .await
    }

    /// Moved by the advisor, who may take every step.
    async fn move_to(&self, plan: Uuid, status: &str) {
        self.ok(
            &self.lecturer,
            &format!("/higher-ed/krs/{plan}/status"),
            json!({"status": status}),
        )
        .await;
    }

    async fn move_refused(&self, who: &str, plan: Uuid, status: &str) -> String {
        self.refused(
            who,
            &format!("/higher-ed/krs/{plan}/status"),
            json!({"status": status}),
        )
        .await
    }

    /// A plan with these classes, approved.
    async fn approved(&self, student: Uuid, term: usize, classes: &[Uuid]) -> Uuid {
        let plan = self.plan(student, term).await;
        self.pick(plan, classes).await;
        self.move_to(plan, "SUBMITTED").await;
        self.move_to(plan, "APPROVED").await;
        plan
    }

    /// The class list as the lecturer sees it: item id by student name.
    async fn item(&self, class: Uuid, name: &str) -> Value {
        let sheet = self
            .ok(
                &self.lecturer,
                &format!("GET /higher-ed/class-offerings/{class}/grades"),
                Value::Null,
            )
            .await;
        sheet["students"]
            .as_array()
            .and_then(|students| students.iter().find(|one| one["full_name"] == name))
            .unwrap_or_else(|| panic!("{name} tidak ada di {sheet}"))["krs_item_id"]
            .clone()
    }

    /// (semester, IPS, IPK, credits of the semester, credits so far)
    async fn results(&self, student: Uuid) -> Vec<(i16, f64, f64, i16, i16)> {
        tenant::scope(bypass(), async {
            sqlx::query_as(
                "SELECT semester_no, ips::float8, ipk::float8, credits_taken, credits_total
                 FROM m_academic.pt_student_semesters WHERE student_id = $1 ORDER BY semester_no",
            )
            .bind(student)
            .fetch_all(&self.pool)
            .await
            .unwrap()
        })
        .await
    }
}

fn id_of(row: &Value) -> Uuid {
    row["id"].as_str().and_then(|id| id.parse().ok()).unwrap()
}

fn merge(body: &mut Value, extra: Value) {
    if let (Some(body), Value::Object(extra)) = (body.as_object_mut(), extra) {
        body.extend(extra);
    }
}

#[tokio::test]
async fn classes_are_picked_within_their_limits() {
    let Some(c) = campus().await else { return };
    let [nadia, umar] = c.students;
    let tafsir = c.course("MK1", 3, json!({})).await;
    let hadis = c
        .course("MK2", 12, json!({"prerequisite_course_id": tafsir}))
        .await;
    let fikih = c.course("MK3", 12, json!({})).await;
    let foreign = c
        .course("MK4", 3, json!({"study_program_id": c.other_program}))
        .await;
    let a = c.class(tafsir, "A", json!({"capacity": 1})).await;
    let b = c.class(tafsir, "B", json!({})).await;
    let hadis_a = c.class(hadis, "A", json!({})).await;
    let fikih_a = c.class(fikih, "A", json!({})).await;
    let foreign_a = c.class(foreign, "A", json!({})).await;
    let later = c
        .class(fikih, "Z", json!({"period_id": c.periods[1]}))
        .await;
    let plan = c.plan(nadia, 0).await;
    let path = format!("GET /higher-ed/krs/{plan}/classes");
    let offered = c.ok(&c.admin, &path, Value::Null).await;
    let ids: Vec<Uuid> = offered["classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(id_of)
        .collect();
    assert_eq!(ids, [a, b, hadis_a, fikih_a], "{offered}");
    assert_eq!(offered["max_sks"], 24);
    assert_eq!(offered["total_sks"], 0);
    assert_eq!(offered["classes"][0]["lecturer_name"], "Bu Sari");
    assert_eq!(offered["classes"][2]["missing_prerequisite"], "MK1");

    assert_eq!(
        c.move_refused(&c.lecturer, plan, "SUBMITTED").await,
        "PT_KRS_EMPTY"
    );
    for wrong in [foreign_a, later, Uuid::now_v7()] {
        assert_eq!(c.pick_refused(plan, &[wrong]).await, "PT_CLASS_NOT_OFFERED");
    }
    assert_eq!(c.pick_refused(plan, &[a, b]).await, "PT_COURSE_TWICE");
    // Taking the prerequisite in the same semester is not enough; it has to be passed before.
    assert_eq!(
        c.pick_refused(plan, &[a, hadis_a]).await,
        "PT_PREREQUISITE_MISSING"
    );
    let passed = json!({"student_id": nadia, "course_id": tafsir, "letter_grade": "C"});
    c.create("/higher-ed/prior-courses", passed).await;
    assert_eq!(
        c.pick_refused(plan, &[a, hadis_a, fikih_a]).await,
        "PT_SKS_LIMIT"
    );
    let picked = c.pick(plan, &[a, hadis_a]).await;
    assert_eq!(picked["total_sks"], 15);
    // Saving the same choice again changes nothing.
    assert_eq!(c.pick(plan, &[a, hadis_a]).await["total_sks"], 15);
    assert_eq!(c.pick(plan, &[a]).await["total_sks"], 3);

    let second = c.plan(umar, 0).await;
    assert_eq!(c.pick_refused(second, &[a]).await, "PT_CLASS_FULL");
    c.pick(plan, &[]).await;
    c.pick(second, &[a]).await;

    // The plan and the class keep pointing at the same semester while they are linked.
    let row = |table: &str, id: Uuid| format!("PATCH /rows/academic/{table}/{id}");
    for (path, body) in [
        (
            row("pt_krs_entries", second),
            json!({"period_id": c.periods[1]}),
        ),
        (
            row("pt_class_offerings", a),
            json!({"period_id": c.periods[1]}),
        ),
    ] {
        assert_eq!(c.refused(&c.admin, &path, body).await, "COLUMN_FINAL");
    }
    let remove = format!("DELETE /rows/academic/pt_krs_entries/{second}");
    assert_eq!(
        c.refused(&c.admin, &remove, Value::Null).await,
        "ROW_IN_USE"
    );
}

#[tokio::test]
async fn two_students_cannot_share_the_last_seat() {
    let Some(c) = campus().await else { return };
    let course = c.course("MK1", 3, json!({})).await;
    let class = c.class(course, "A", json!({"capacity": 1})).await;
    let plans = [
        c.plan(c.students[0], 0).await,
        c.plan(c.students[1], 0).await,
    ];
    let body = json!({"offering_ids": [class]});
    let paths = plans.map(|plan| format!("PUT /higher-ed/krs/{plan}/classes"));
    let (first, second) = tokio::join!(
        c.send(&c.admin, &paths[0], &body),
        c.send(&c.admin, &paths[1], &body)
    );
    let mut codes = [first.0, second.0];
    codes.sort();
    assert!(
        codes[0] == StatusCode::OK && codes[1].is_client_error(),
        "{first:?} {second:?}"
    );
}

#[tokio::test]
async fn a_plan_moves_in_order_and_locks_its_classes() {
    let Some(c) = campus().await else { return };
    let course = c.course("MK1", 3, json!({})).await;
    let class = c.class(course, "A", json!({})).await;
    let plan = c.plan(c.students[0], 0).await;
    c.pick(plan, &[class]).await;
    assert_eq!(
        c.move_refused(&c.lecturer, plan, "APPROVED").await,
        "PT_KRS_STATUS_ORDER"
    );
    c.move_to(plan, "SUBMITTED").await;
    assert_eq!(c.pick_refused(plan, &[]).await, "STATUS_FINAL");
    c.move_to(plan, "REJECTED").await;
    c.pick(plan, &[class]).await;
    c.move_to(plan, "SUBMITTED").await;
    c.move_to(plan, "APPROVED").await;

    let item = c.item(class, "Nadia").await;
    let path = format!("/higher-ed/class-offerings/{class}/grades");
    c.move_to(plan, "DRAFT").await;
    let score = json!({"scores": [{"krs_item_id": item, "numeric_score": 80}]});
    assert_eq!(
        c.refused(&c.lecturer, &path, score.clone()).await,
        "PT_NOT_IN_CLASS"
    );
    c.move_to(plan, "SUBMITTED").await;
    c.move_to(plan, "APPROVED").await;
    c.ok(&c.lecturer, &path, score).await;
    assert_eq!(
        c.move_refused(&c.lecturer, plan, "DRAFT").await,
        "PT_KRS_GRADED"
    );
}

#[tokio::test]
async fn the_lecturer_grades_the_class_and_the_results_follow() {
    let Some(c) = campus().await else { return };
    let [nadia, umar] = c.students;
    let tafsir = c.course("MK1", 3, json!({})).await;
    let hadis = c.course("MK2", 2, json!({})).await;
    let first = c.class(tafsir, "A", json!({})).await;
    let second = c.class(hadis, "A", json!({})).await;
    let again = c
        .class(tafsir, "A2", json!({"period_id": c.periods[1]}))
        .await;
    c.approved(nadia, 0, &[first, second]).await;
    c.approved(umar, 0, &[first]).await;

    let path = |class: Uuid| format!("/higher-ed/class-offerings/{class}/grades");
    let nadia_item = c.item(first, "Nadia").await;
    let umar_item = c.item(first, "Umar").await;
    let one = |item: &Value, score: f64| json!({"krs_item_id": item, "numeric_score": score});
    // An admin who does not teach the class cannot fill it in.
    assert_eq!(
        c.refused(
            &c.admin,
            &path(first),
            json!({"scores": [one(&nadia_item, 60.0)]})
        )
        .await,
        "NOT_CLASS_LECTURER"
    );
    assert_eq!(
        c.refused(
            &c.lecturer,
            &path(first),
            json!({"scores": [one(&nadia_item, 101.0)]})
        )
        .await,
        "PT_SCORE_INVALID"
    );
    // Not everyone has a score: nothing is locked, and nothing of this save is kept.
    assert_eq!(
        c.refused(
            &c.lecturer,
            &path(first),
            json!({"scores": [one(&nadia_item, 60.0)], "finalize": true})
        )
        .await,
        "PT_GRADES_INCOMPLETE"
    );
    assert!(c.results(nadia).await.is_empty());
    let saved = c
        .ok(
            &c.lecturer,
            &path(first),
            json!({"scores": [one(&nadia_item, 60.0), one(&umar_item, 90.0)], "finalize": true}),
        )
        .await;
    assert_eq!(saved["students"][0]["letter_grade"], "D");
    assert_eq!(saved["students"][0]["status"], "FINAL");
    assert_eq!(c.results(umar).await, [(1, 4.0, 4.0, 3, 3)]);
    assert_eq!(
        c.refused(
            &c.lecturer,
            &path(first),
            json!({"scores": [one(&nadia_item, 70.0)]})
        )
        .await,
        "STATUS_FINAL"
    );
    let item = c.item(second, "Nadia").await;
    c.ok(
        &c.lecturer,
        &path(second),
        json!({"scores": [one(&item, 86.0)], "finalize": true}),
    )
    .await;
    // (3 × 1 + 2 × 4) / 5
    assert_eq!(c.results(nadia).await, [(1, 2.2, 2.2, 5, 5)]);

    // A weak semester lowers the limit; the repeated course counts once, with its best grade.
    let next = c.approved(nadia, 1, &[again]).await;
    let offered = c
        .ok(
            &c.admin,
            &format!("GET /higher-ed/krs/{next}/classes"),
            Value::Null,
        )
        .await;
    assert_eq!(offered["max_sks"], 21);
    let item = c.item(again, "Nadia").await;
    c.ok(
        &c.lecturer,
        &path(again),
        json!({"scores": [one(&item, 88.0)], "finalize": true}),
    )
    .await;
    assert_eq!(
        c.results(nadia).await,
        [(1, 2.2, 2.2, 5, 5), (2, 4.0, 4.0, 3, 5)]
    );

    let grades = c
        .ok(&c.lecturer, "GET /higher-ed/grades", Value::Null)
        .await;
    let grade = grades
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["krs_item_id"] == nadia_item)
        .unwrap();
    assert_eq!(grade["taught_by_me"], true);
    let revise = format!("/higher-ed/grades/{}/revise", id_of(grade));
    let body = json!({"numeric_score": 78, "reason": "Salah hitung"});
    assert!(
        c.refused(
            &c.lecturer,
            &revise,
            json!({"numeric_score": 78, "reason": " "})
        )
        .await
        .contains("REQUIRED")
    );
    assert_eq!(
        c.refused(&c.admin, &revise, body.clone()).await,
        "NOT_CLASS_LECTURER"
    );
    let revised = c.ok(&c.lecturer, &revise, body).await;
    assert_eq!(revised["letter_grade"], "B");
    // (3 × 3 + 2 × 4) / 5 in the first semester; the second keeps the better A.
    assert_eq!(
        c.results(nadia).await,
        [(1, 3.4, 3.4, 5, 5), (2, 4.0, 4.0, 3, 5)]
    );
}

#[tokio::test]
async fn only_the_advisor_decides_on_a_plan() {
    let Some(c) = campus().await else { return };
    let [nadia, umar] = c.students;
    let course = c.course("MK1", 3, json!({})).await;
    let class = c.class(course, "A", json!({})).await;
    let plan = c.plan(nadia, 0).await;
    c.pick(plan, &[class]).await;

    // Nobody advises Nadia now, so there is nobody to submit the plan to.
    c.advise(&c.admin, json!({"remove": [nadia]})).await;
    assert_eq!(
        c.move_refused(&c.admin, plan, "SUBMITTED").await,
        "PT_ADVISOR_MISSING"
    );
    // A lecturer does not appoint themselves, not through the student either.
    let roster = format!("PATCH /students/advisors/{}/students", c.employee);
    let add = json!({"add": [nadia]});
    assert_eq!(
        c.refused(&c.teacher, &roster, add.clone()).await,
        "ACADEMIC_OFFICE_ONLY"
    );
    let student = format!("PATCH /students/{nadia}");
    for body in [
        json!({"advisor_employee_id": c.employee}),
        json!({"study_program_id": c.other_program}),
    ] {
        assert_eq!(
            c.refused(&c.teacher, &student, body).await,
            "ACADEMIC_OFFICE_ONLY"
        );
    }
    let advisees = c.advise(&c.admin, add.clone()).await;
    assert_eq!(advisees["class_name"], "Bu Sari");
    assert_eq!(advisees["students"][0]["member"], true, "{advisees}");
    // Someone else already did it.
    assert_eq!(c.refused(&c.admin, &roster, add).await, "ADVISEES_CHANGED");
    let list = c.ok(&c.admin, "GET /students/advisors", Value::Null).await;
    assert_eq!(list["unassigned"], 0);
    assert_eq!(list["advisors"][0]["students"], 2, "{list}");

    let submit = format!("/higher-ed/krs/{plan}/status");
    c.ok(&c.admin, &submit, json!({"status": "SUBMITTED"}))
        .await;
    for status in ["APPROVED", "REJECTED"] {
        assert_eq!(
            c.move_refused(&c.admin, plan, status).await,
            "NOT_THE_ADVISOR"
        );
    }
    // Whoever submitted it may take it back before the decision.
    c.ok(&c.admin, &submit, json!({"status": "DRAFT"})).await;
    c.ok(&c.admin, &submit, json!({"status": "SUBMITTED"}))
        .await;
    let approved = c
        .ok(&c.teacher, &submit, json!({"status": "APPROVED"}))
        .await;
    assert_eq!(approved["decided_by_me"], true);
    for (who, mine) in [(&c.teacher, true), (&c.admin, false)] {
        let one = c
            .ok(who, &format!("GET /higher-ed/krs/{plan}"), Value::Null)
            .await;
        assert_eq!(one["decided_by_me"], mine, "{one}");
    }
    assert_eq!(
        c.move_refused(&c.admin, plan, "DRAFT").await,
        "NOT_THE_ADVISOR"
    );

    // The advisor sees their own students only when asked for.
    c.advise(&c.admin, json!({"remove": [umar]})).await;
    c.plan(umar, 0).await;
    let mine = c
        .ok(&c.teacher, "GET /higher-ed/krs?mine=true", Value::Null)
        .await;
    assert_eq!(mine.as_array().unwrap().len(), 1, "{mine}");
    assert_eq!(mine[0]["advisor_employee_id"], c.employee.to_string());
    let all = c.ok(&c.teacher, "GET /higher-ed/krs", Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_head_of_the_program_stands_in_for_the_advisor() {
    let Some(c) = campus().await else { return };
    let [nadia, _] = c.students;
    let class = c
        .class(c.course("MK1", 3, json!({})).await, "A", json!({}))
        .await;
    let plan = c.plan(nadia, 0).await;
    c.pick(plan, &[class]).await;
    c.advise(&c.admin, json!({"remove": [nadia]})).await;
    let program = format!("PATCH /rows/academic/pt_study_programs/{}", c.program);
    c.ok(&c.admin, &program, json!({"head_employee_id": c.employee}))
        .await;
    c.move_to(plan, "SUBMITTED").await;
    assert_eq!(
        c.move_refused(&c.admin, plan, "APPROVED").await,
        "NOT_THE_ADVISOR"
    );
    // Students are placed by their own program, or by the one of the plan when they have none.
    for own in [json!(c.program), Value::Null, json!(c.other_program)] {
        let body = json!({"study_program_id": own});
        c.ok(&c.admin, &format!("PATCH /students/{nadia}"), body)
            .await;
        let mine = c
            .ok(&c.teacher, "GET /higher-ed/krs?mine=true", Value::Null)
            .await;
        let expected = usize::from(own != json!(c.other_program));
        assert_eq!(mine.as_array().unwrap().len(), expected, "{own}: {mine}");
    }
    let nobody = c
        .ok(&c.admin, "GET /higher-ed/krs?mine=true", Value::Null)
        .await;
    assert_eq!(nobody, json!([]));
    let back = json!({"study_program_id": c.program});
    c.ok(&c.admin, &format!("PATCH /students/{nadia}"), back)
        .await;
    c.move_to(plan, "APPROVED").await;
}

/// Monday from one hour to the next.
fn monday(from: i64, to: i64) -> Value {
    json!({"day_of_week": 1, "starts_minute": from * 60, "ends_minute": to * 60})
}

fn with(mut body: Value, extra: Value) -> Value {
    merge(&mut body, extra);
    body
}

#[tokio::test]
async fn a_lecturer_a_room_and_a_student_hold_one_class_at_a_time() {
    let Some(c) = campus().await else { return };
    let courses = [
        c.course("MK1", 3, json!({})).await,
        c.course("MK2", 3, json!({})).await,
        c.course("MK3", 3, json!({})).await,
    ];
    let nobody = json!({"lecturer_employee_id": null});
    let class_body = |course: Uuid, extra: Value| {
        with(
            json!({"course_id": course, "period_id": c.periods[0], "class_code": "A"}),
            extra,
        )
    };
    const PATH: &str = "/higher-ed/class-offerings";
    let first = c
        .class(courses[0], "A", with(monday(8, 10), json!({"room": "R 1"})))
        .await;

    let taught = with(monday(9, 11), json!({"lecturer_employee_id": c.employee}));
    let same_room = with(monday(9, 11), json!({"room": " r  1"}));
    for clash in [taught, same_room.clone()] {
        assert_eq!(
            c.refused(&c.admin, PATH, class_body(courses[1], clash))
                .await,
            "PT_CLASS_SCHEDULE_CLASH"
        );
    }
    for (wrong, code) in [
        (json!({"day_of_week": 1}), "PT_SCHEDULE_INVALID"),
        (monday(10, 9), "PT_SCHEDULE_INVALID"),
    ] {
        assert_eq!(
            c.refused(&c.admin, PATH, class_body(courses[1], wrong))
                .await,
            code
        );
    }
    // The hour after, another semester, and a room meant to be shared are free.
    c.class(
        courses[0],
        "B",
        with(monday(10, 12), json!({"room": "R 1"})),
    )
    .await;
    c.class(
        courses[0],
        "C",
        with(
            monday(8, 10),
            json!({"room": "R 1", "period_id": c.periods[1]}),
        ),
    )
    .await;
    let shared = with(same_room, json!({"room_shared": true}));
    let second = c.class(courses[1], "A", with(shared, nobody.clone())).await;
    let third = c
        .class(courses[2], "A", with(monday(13, 14), nobody.clone()))
        .await;

    let plan = c.plan(c.students[0], 0).await;
    assert_eq!(
        c.pick_refused(plan, &[first, second]).await,
        "PT_CLASS_CLASH"
    );
    c.pick(plan, &[first, third]).await;

    // The generic edit runs the same checks: the students of the class, its lecturer, its times.
    let row = |id: Uuid| format!("PATCH /rows/academic/pt_class_offerings/{id}");
    for (id, body) in [
        (third, monday(9, 10)),
        (second, json!({"lecturer_employee_id": c.employee})),
        (third, json!({"starts_minute": null})),
    ] {
        assert_eq!(
            c.refused(&c.admin, &row(id), body).await,
            "SCHEDULE_OR_GROUP_CONFLICT"
        );
    }
    // A form sends the course and semester along; unchanged they do not hold up a new hour.
    let form = with(
        monday(14, 15),
        json!({"course_id": courses[2], "period_id": c.periods[0]}),
    );
    c.ok(&c.admin, &row(third), form).await;
    let moved = json!({"course_id": courses[2], "period_id": c.periods[1]});
    assert_eq!(
        c.refused(&c.admin, &row(third), moved).await,
        "COLUMN_FINAL"
    );
    c.ok(&c.admin, &row(second), json!({"capacity": 30})).await;
}

#[tokio::test]
async fn a_class_meets_more_than_once_a_week() {
    let Some(c) = campus().await else { return };
    let courses = [
        c.course("MK1", 3, json!({})).await,
        c.course("MK2", 3, json!({})).await,
        c.course("MK3", 3, json!({})).await,
    ];
    let [nadia, _] = c.students;
    let nobody = json!({"lecturer_employee_id": null});
    let at = |day: i64, from: i64, to: i64| json!({"day_of_week": day, "starts_minute": from * 60, "ends_minute": to * 60});
    let also = |more: Value| with(monday(8, 10), json!({"room": "R 1", "more_meetings": more}));
    let thursday = with(at(4, 10, 12), json!({"room": " LAB "}));
    let first = c
        .class(courses[0], "A", also(json!([thursday, at(5, 8, 9)])))
        .await;

    const PATH: &str = "/higher-ed/class-offerings";
    let refuse = async |extra: Value| {
        let body = json!({"course_id": courses[1], "period_id": c.periods[0], "class_code": "A"});
        c.refused(&c.admin, PATH, with(body, extra)).await
    };
    // The lecturer, the room named for that meeting, and the room of the class are all taken.
    for taken in [
        with(at(4, 11, 12), json!({"lecturer_employee_id": c.employee})),
        with(at(4, 11, 12), json!({"room": "lab"})),
        with(at(5, 8, 10), json!({"room": "R 1"})),
        with(
            at(2, 8, 10),
            json!({"room": "R 1", "more_meetings": [at(5, 8, 10)]}),
        ),
        // Meetings of one class may not overlap, and each needs a day and a time.
        with(at(2, 8, 10), json!({"more_meetings": [at(2, 9, 11)]})),
        with(at(2, 8, 10), json!({"more_meetings": [at(3, 11, 9)]})),
        with(at(2, 8, 10), json!({"more_meetings": [at(8, 9, 11)]})),
    ] {
        assert_eq!(
            refuse(taken.clone()).await,
            "PT_CLASS_SCHEDULE_CLASH",
            "{taken}"
        );
    }
    assert_eq!(
        refuse(json!({"more_meetings": [at(3, 9, 11)]})).await,
        "PT_SCHEDULE_INVALID"
    );

    let second = c
        .class(courses[1], "A", with(at(4, 9, 11), nobody.clone()))
        .await;
    let third = c.class(courses[2], "A", with(at(2, 13, 15), nobody)).await;
    let plan = c.plan(nadia, 0).await;
    assert_eq!(
        c.pick_refused(plan, &[first, second]).await,
        "PT_CLASS_CLASH"
    );
    let picked = c.pick(plan, &[first, third]).await;
    let mine = picked["classes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == json!(first))
        .unwrap()["meetings"]
        .clone();
    assert_eq!(mine.as_array().unwrap().len(), 3, "{mine}");
    assert_eq!(
        [&mine[0]["room"], &mine[1]["room"], &mine[2]["room"]],
        ["R 1", "LAB", "R 1"]
    );

    // The generic edit checks the further meetings against the students of the class too.
    let row = format!("PATCH /rows/academic/pt_class_offerings/{third}");
    for body in [
        json!({"more_meetings": [at(5, 8, 10)]}),
        json!({"more_meetings": [{"day_of_week": 3}]}),
        json!({"day_of_week": null, "starts_minute": null, "ends_minute": null,
               "more_meetings": [at(3, 8, 10)]}),
    ] {
        assert_eq!(
            c.refused(&c.admin, &row, body.clone()).await,
            "SCHEDULE_OR_GROUP_CONFLICT",
            "{body}"
        );
    }
    c.ok(&c.admin, &row, json!({"more_meetings": [at(3, 8, 10)]}))
        .await;

    // Student and lecturer each see their own week; the plan counts once it is approved.
    let week = async |who: &str, path: &str| {
        let rows = c
            .ok(who, &format!("GET /portal/higher-ed/{path}"), Value::Null)
            .await;
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| {
                assert_eq!(row["period_name"], "Ganjil");
                format!(
                    "{} {} {}",
                    row["day_of_week"],
                    row["course_name"].as_str().unwrap(),
                    row["room"].as_str().unwrap_or("-")
                )
            })
            .collect::<Vec<_>>()
    };
    assert!(week(&c.portal[0], "schedule").await.is_empty());
    c.move_to(plan, "SUBMITTED").await;
    c.move_to(plan, "APPROVED").await;
    assert_eq!(
        week(&c.portal[0], "schedule").await,
        ["1 MK1 R 1", "2 MK3 -", "3 MK3 -", "4 MK1 LAB", "5 MK1 R 1"]
    );
    assert!(week(&c.portal[1], "schedule").await.is_empty());
    assert_eq!(
        week(&c.teacher, "teaching-schedule").await,
        ["1 MK1 R 1", "4 MK1 LAB", "5 MK1 R 1"]
    );
    let (status, _) = c
        .send(&c.teacher, "GET /portal/higher-ed/schedule", &Value::Null)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_class_timetable_and_the_lectures_share_their_teachers() {
    let Some(c) = campus().await else { return };
    let course = c.course("MK1", 3, json!({})).await;
    c.class(course, "A", monday(8, 10)).await;
    let [grade, group] = [(); 2].map(|()| Uuid::now_v7());
    let period = c.periods[0];
    tenant::scope(bypass(), async {
        for sql in [
            format!(
                "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
                 SELECT '{grade}', scope_type, scope_id, '1'
                 FROM m_academic.edu_academic_periods WHERE id = '{period}'"
            ),
            format!(
                "INSERT INTO m_academic.edu_study_groups
                     (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
                 SELECT '{group}', scope_type, scope_id, id, '{grade}', 'Bahasa 1', 'PRIMARY_HOMEROOM'
                 FROM m_academic.edu_academic_periods WHERE id = '{period}'"
            ),
        ] {
            sqlx::query(&sql).execute(&c.pool).await.expect(&sql);
        }
    })
    .await;
    let lesson = |from: i64, to: i64| {
        with(
            monday(from, to),
            json!({"period_id": c.periods[0], "study_group_id": group, "subject": "Bahasa Arab",
                   "employee_id": c.employee}),
        )
    };
    let (status, reply) = c
        .send(&c.admin, "/academic/schedules", &lesson(9, 10))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{reply}");
    assert!(reply.to_string().contains("kelas kuliah MK1 A"), "{reply}");
    c.create("/academic/schedules", lesson(13, 15)).await;
    let body = with(
        monday(14, 16),
        json!({"course_id": course, "period_id": c.periods[0], "class_code": "B",
               "lecturer_employee_id": c.employee}),
    );
    assert_eq!(
        c.refused(&c.admin, "/higher-ed/class-offerings", body)
            .await,
        "PT_CLASS_SCHEDULE_CLASH"
    );
}

#[tokio::test]
async fn courses_passed_before_count_in_the_ipk() {
    let Some(c) = campus().await else { return };
    let [nadia, _] = c.students;
    let old = c.course("MK1", 3, json!({})).await;
    let new = c.course("MK2", 3, json!({})).await;
    let class = c.class(new, "A", json!({})).await;
    c.approved(nadia, 0, &[class]).await;
    let item = c.item(class, "Nadia").await;
    c.ok(
        &c.lecturer,
        &format!("/higher-ed/class-offerings/{class}/grades"),
        json!({"scores": [{"krs_item_id": item, "numeric_score": 90}], "finalize": true}),
    )
    .await;
    assert_eq!(c.results(nadia).await, [(1, 4.0, 4.0, 3, 3)]);

    const PATH: &str = "/higher-ed/prior-courses";
    let record = |letter: &str| json!({"student_id": nadia, "course_id": old, "letter_grade": letter, "origin": "TRANSFER"});
    assert_eq!(
        c.refused(&c.admin, PATH, record("E")).await,
        "PT_GRADE_NOT_PASSED"
    );
    assert_eq!(
        c.refused(&c.teacher, PATH, record("A")).await,
        "ACADEMIC_OFFICE_ONLY"
    );
    let id = c.create(PATH, record("c")).await;
    assert_eq!(
        c.refused(&c.admin, PATH, record("A")).await,
        "PT_PRIOR_DUPLICATE"
    );
    // The semester itself stays as graded; the IPK holds both courses.
    assert_eq!(c.results(nadia).await, [(1, 4.0, 3.0, 3, 6)]);
    let one = format!("{PATH}/{id}");
    let changed = c
        .ok(
            &c.admin,
            &format!("PATCH {one}"),
            json!({"letter_grade": "B", "note": "Transkrip lama"}),
        )
        .await;
    assert_eq!(changed["note"], "Transkrip lama");
    assert_eq!(c.results(nadia).await, [(1, 4.0, 3.5, 3, 6)]);
    let listed = c
        .ok(
            &c.admin,
            &format!("GET {PATH}?student_id={nadia}"),
            Value::Null,
        )
        .await;
    assert_eq!(listed[0]["letter_grade"], "B");
    c.ok(&c.admin, &format!("DELETE {one}"), Value::Null).await;
    assert_eq!(c.results(nadia).await, [(1, 4.0, 4.0, 3, 3)]);
}

/// A student opens their own plan, picks the classes, and submits it; the advisor decides.
#[tokio::test]
async fn a_student_fills_in_their_own_plan() {
    let Some(c) = campus().await else { return };
    let [nadia, umar] = &c.portal;
    let own = "/portal/higher-ed/krs";
    let periods = format!("GET {own}/periods");
    let tafsir = c.course("MK1", 3, json!({})).await;
    let hadis = c
        .course("MK2", 3, json!({"prerequisite_course_id": tafsir}))
        .await;
    let small = c.class(tafsir, "A", json!({"capacity": 1})).await;
    let wide = c.class(tafsir, "B", json!({})).await;
    let later = c.class(hadis, "A", json!({})).await;

    // Without a study program there is nothing to choose from.
    let opening = c.ok(nadia, &periods, Value::Null).await;
    assert!(opening["blocked"].is_string(), "{opening}");
    let odd = json!({"period_id": c.periods[0]});
    assert_eq!(
        c.refused(nadia, own, odd.clone()).await,
        "PT_KRS_NOT_ALLOWED"
    );
    tenant::scope(bypass(), async {
        sqlx::query(
            "UPDATE m_students.mod_students SET study_program_id = $1, entry_year = 2097
             WHERE id = ANY($2)",
        )
        .bind(c.program)
        .bind(c.students)
        .execute(&c.pool)
        .await
        .unwrap();
    })
    .await;
    let opening = c.ok(nadia, &periods, Value::Null).await;
    assert_eq!(opening["blocked"], Value::Null);
    // Only the semester that offers classes, counted from the year of entry.
    assert_eq!(opening["periods"].as_array().map(Vec::len), Some(1));
    assert_eq!(opening["periods"][0]["semester"], 3);
    assert_eq!(
        c.refused(nadia, own, json!({"period_id": c.periods[1]}))
            .await,
        "PT_PERIOD_CLOSED"
    );
    let made = c.ok(nadia, own, odd.clone()).await;
    assert_eq!(made["student_id"], json!(c.students[0]));
    assert_eq!(made["study_program_id"], json!(c.program));
    assert_eq!(c.refused(nadia, own, odd.clone()).await, "PT_PERIOD_CLOSED");
    let plan = id_of(&made);

    let classes = format!("{own}/{plan}/classes");
    let pick = |ids: &[Uuid]| json!({"offering_ids": ids});
    let put = format!("PUT {classes}");
    let move_to = format!("{own}/{plan}/status");
    let to = |status: &str| json!({"status": status});
    assert_eq!(
        c.refused(nadia, &move_to, to("SUBMITTED")).await,
        "PT_KRS_EMPTY"
    );
    assert_eq!(
        c.refused(nadia, &put, pick(&[later])).await,
        "PT_PREREQUISITE_MISSING"
    );
    assert_eq!(
        c.refused(nadia, &put, pick(&[small, wide])).await,
        "PT_COURSE_TWICE"
    );
    assert_eq!(c.ok(nadia, &put, pick(&[small])).await["total_sks"], 3);

    // Someone else's plan does not exist for them, and a staff account is no student.
    for (path, body) in [
        (format!("GET {classes}"), Value::Null),
        (put.clone(), pick(&[])),
        (move_to.clone(), to("SUBMITTED")),
    ] {
        assert_eq!(
            c.refused(umar, &path, body.clone()).await,
            "PT_KRS_NOT_FOUND",
            "{path}"
        );
        assert_eq!(
            c.refused(&c.admin, &path, body).await,
            "PERMISSION_DENIED",
            "{path}"
        );
    }
    let staff = format!("PUT /higher-ed/krs/{plan}/classes");
    assert!(!c.refused(nadia, &staff, pick(&[])).await.is_empty());
    let others = id_of(&c.ok(umar, own, odd).await);
    assert_eq!(
        c.refused(umar, &format!("PUT {own}/{others}/classes"), pick(&[small]))
            .await,
        "PT_CLASS_FULL"
    );

    // Submitted, taken back, submitted again; deciding is not theirs.
    c.ok(nadia, &move_to, to("SUBMITTED")).await;
    assert_eq!(c.refused(nadia, &put, pick(&[wide])).await, "STATUS_FINAL");
    c.ok(nadia, &move_to, to("DRAFT")).await;
    c.ok(nadia, &put, pick(&[wide])).await;
    c.ok(nadia, &move_to, to("SUBMITTED")).await;
    for status in ["APPROVED", "REJECTED"] {
        let code = c.refused(nadia, &move_to, to(status)).await;
        assert_eq!(code, "VALUE_UNKNOWN", "{status}");
    }
    c.move_to(plan, "APPROVED").await;
    assert_eq!(
        c.refused(nadia, &move_to, to("DRAFT")).await,
        "NOT_THE_ADVISOR"
    );

    // Nobody advises Umar any more, so nobody could decide on it.
    c.ok(umar, &format!("PUT {own}/{others}/classes"), pick(&[wide]))
        .await;
    c.advise(&c.admin, json!({"remove": [c.students[1]]})).await;
    assert_eq!(
        c.refused(umar, &format!("{own}/{others}/status"), to("SUBMITTED"))
            .await,
        "PT_ADVISOR_MISSING"
    );

    // Once the semester is over, nothing moves.
    tenant::scope(bypass(), async {
        sqlx::query(
            "UPDATE m_academic.edu_academic_periods
             SET starts_on = '2020-07-01', ends_on = '2020-12-20' WHERE id = $1",
        )
        .bind(c.periods[0])
        .execute(&c.pool)
        .await
        .unwrap();
    })
    .await;
    assert_eq!(
        c.refused(umar, &format!("PUT {own}/{others}/classes"), pick(&[]))
            .await,
        "PT_PERIOD_ENDED"
    );
}

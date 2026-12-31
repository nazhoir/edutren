//! Study plans: classes are picked within their limits, approval opens the class to grades, and
//! final grades give the semester results. Real database; skipped when `DATABASE_URL` is unset.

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

/// A campus with two students, a lecturer with an account, and an admin who teaches nothing.
struct Campus {
    app: Router,
    pool: PgPool,
    admin: String,
    lecturer: String,
    students: [Uuid; 2],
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
        .nest("/rows", edutren_core::generic_crud::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);
    let [id, nadia, umar, employee, admin, lecturer] = [(); 6].map(|()| Uuid::now_v7());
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
    for (account, person) in [(admin, "NULL".into()), (lecturer, format!("'{employee}'"))] {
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
        students: [nadia, umar],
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

    async fn move_to(&self, plan: Uuid, status: &str) {
        self.ok(
            &self.admin,
            &format!("/higher-ed/krs/{plan}/status"),
            json!({"status": status}),
        )
        .await;
    }

    async fn move_refused(&self, plan: Uuid, status: &str) -> String {
        self.refused(
            &self.admin,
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

    assert_eq!(c.move_refused(plan, "SUBMITTED").await, "PT_KRS_EMPTY");
    for wrong in [foreign_a, later, Uuid::now_v7()] {
        assert_eq!(c.pick_refused(plan, &[wrong]).await, "PT_CLASS_NOT_OFFERED");
    }
    assert_eq!(c.pick_refused(plan, &[a, b]).await, "PT_COURSE_TWICE");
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
        c.move_refused(plan, "APPROVED").await,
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
    assert_eq!(c.move_refused(plan, "DRAFT").await, "PT_KRS_GRADED");
}

#[tokio::test]
async fn the_lecturer_grades_the_class_and_the_results_follow() {
    let Some(c) = campus().await else { return };
    let [nadia, umar] = c.students;
    let tafsir = c.course("MK1", 3, json!({})).await;
    let hadis = c
        .course("MK2", 2, json!({"prerequisite_course_id": tafsir}))
        .await;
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

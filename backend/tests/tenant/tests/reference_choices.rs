//! Choices a module form sends: a row of another school is refused, and so are two choices that
//! contradict each other. Real database; skipped when `DATABASE_URL` is unset.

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

/// Two schools of different owners, each with a boy, a girl, an employee, and an account.
struct World {
    app: Router,
    pool: PgPool,
    ours: School,
    theirs: School,
}

struct School {
    id: Uuid,
    admin: String,
    /// The account of `boy`.
    student: String,
    boy: Uuid,
    girl: Uuid,
    employee: Uuid,
    user: Uuid,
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

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji pilihan rujukan dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/boarding", mod_boarding::router())
        .nest("/courses", mod_courses::router())
        .nest("/elearning", mod_elearning::router())
        .nest("/employees", mod_employees::router())
        .nest("/higher-ed", mod_higher_ed::router())
        .nest("/journal", mod_journal::router())
        .nest("/letters", mod_letters::router())
        .nest("/time-off", mod_time_off::router())
        .nest("/alumni", mod_services::alumni_router())
        .nest("/cooperative", mod_services::cooperative_router())
        .nest("/front-office", mod_services::front_office_router())
        .nest("/installments", mod_services::installments_router())
        .nest("/rows", edutren_core::generic_crud::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);
    let ours = school(&pool).await;
    let theirs = school(&pool).await;
    Some(World {
        app,
        pool,
        ours,
        theirs,
    })
}

async fn run(pool: &PgPool, sql: &str) {
    let bypass = TenantContext {
        bypass: true,
        ..TenantContext::default()
    };
    tenant::scope(bypass, async {
        sqlx::query(sql)
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("{sql}: {error}"));
    })
    .await;
}

async fn school(pool: &PgPool) -> School {
    let [id, boy, girl, employee, user, pupil] = [(); 6].map(|()| Uuid::now_v7());
    let tail = id.simple().to_string()[20..].to_string();
    let mut statements = vec![format!(
        "INSERT INTO core_institutions (id, governance_mode, category, code, name)
         VALUES ('{id}', 'STANDALONE', 'FORMAL', 'R{tail}', 'Sekolah Uji')"
    )];
    // The generic path only opens modules that are switched on.
    for module in ["courses", "journal"] {
        statements.push(format!(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{id}', '{module}')"
        ));
    }
    for (person, mark) in [(boy, "L"), (girl, "P"), (employee, "E")] {
        statements.push(format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date, owner_institution_id)
             VALUES ('{person}', '{mark}{tail}', 'Orang {mark}', '2010-01-01', '{id}')"
        ));
    }
    for (student, gender) in [(boy, "L"), (girl, "P")] {
        statements.push(format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, gender, person_id)
             VALUES ('{student}', 'INSTITUTION', '{id}', '{gender}{tail}', 'Siswa {gender}',
                     '2010-01-01', '{gender}', '{student}')"
        ));
    }
    statements.push(format!(
        "INSERT INTO m_employees.mod_employees
             (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
         VALUES ('{employee}', 'INSTITUTION', '{id}', 'E{tail}', 'Pegawai', '2000-01-01',
                 '{employee}', 0)"
    ));
    for (account, person) in [(user, "NULL".into()), (pupil, format!("'{boy}'"))] {
        statements.push(format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ('{account}', '{account}@uji.test', 'Akun', 'x', {person})"
        ));
    }
    for sql in statements {
        run(pool, &sql).await;
    }
    School {
        id,
        admin: token(user, id, "INSTITUTION_ADMIN"),
        student: token(pupil, id, "STUDENT"),
        boy,
        girl,
        employee,
        user,
    }
}

impl World {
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
        assert_eq!(status, StatusCode::OK, "{path}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, who: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(who, path, &body).await;
        assert!(status.is_client_error(), "{path} {body}: {status} {reply}");
        reply["error"]["code"].as_str().unwrap_or("").to_string()
    }

    /// The form is saved with our row in `field`, and refused with the row of the other school.
    async fn only_own(&self, path: &str, mut form: Value, field: &str, own: Value, other: Value) {
        form[field] = other;
        let code = self.refused(&self.ours.admin, path, form.clone()).await;
        assert_eq!(code, "REFERENCE_NOT_FOUND", "{path} {field}");
        form[field] = own;
        self.ok(&self.ours.admin, path, form).await;
    }
}

#[tokio::test]
async fn people_of_another_school_are_refused() {
    let Some(w) = world().await else { return };
    let (ours, theirs) = (&w.ours, &w.theirs);
    let day = "2026-12-30";
    for (path, form, field, own, other) in [
        (
            "/alumni",
            json!({"full_name": "Alumni", "graduation_year": 2020}),
            "person_id",
            ours.boy,
            theirs.boy,
        ),
        (
            "/cooperative/members",
            json!({"member_no": "1", "full_name": "Anggota", "joined_on": day}),
            "person_id",
            ours.employee,
            theirs.employee,
        ),
        (
            "/front-office/visitors",
            json!({"visitor_name": "Tamu", "purpose": "Rapat"}),
            "host_person_id",
            ours.employee,
            theirs.employee,
        ),
        (
            "/installments",
            json!({"title": "SPP", "total_minor": 10_000, "installment_count": 2, "first_due_on": day}),
            "payer_person_id",
            ours.boy,
            theirs.boy,
        ),
        (
            "/boarding/halaqahs",
            json!({"name": "Halaqah"}),
            "teacher_employee_id",
            ours.employee,
            theirs.employee,
        ),
        (
            "/boarding/visits",
            json!({"visitor_name": "Ayah", "visit_date": day}),
            "student_id",
            ours.boy,
            theirs.boy,
        ),
        (
            "/time-off/balances",
            json!({"leave_type": "TAHUNAN", "period": "2026", "quota_days": 12}),
            "employee_id",
            ours.employee,
            theirs.employee,
        ),
    ] {
        w.only_own(path, form, field, json!(own), json!(other))
            .await;
    }
}

#[tokio::test]
async fn course_records_follow_their_batch_and_program() {
    let Some(w) = world().await else { return };
    let (ours, theirs) = (&w.ours, &w.theirs);
    let program = async |who: &str, code: &str| {
        w.ok(
            who,
            "/courses/programs",
            json!({"code": code, "name": code}),
        )
        .await["id"]
            .clone()
    };
    let own_program = program(&ours.admin, "A").await;
    let second_program = program(&ours.admin, "B").await;
    let foreign_program = program(&theirs.admin, "A").await;
    let batch =
        json!({"name": "Batch", "starts_on": "2026-12-01", "ends_on": "2026-12-31", "quota": 1});
    w.only_own(
        "/courses/batches",
        batch.clone(),
        "program_id",
        own_program.clone(),
        foreign_program.clone(),
    )
    .await;
    let mut form = batch;
    form["program_id"] = own_program.clone();
    let own_batch = w.ok(&ours.admin, "/courses/batches", form.clone()).await["id"].clone();
    form["program_id"] = foreign_program;
    let foreign_batch = w.ok(&theirs.admin, "/courses/batches", form).await["id"].clone();

    let path = "/courses/enrollments";
    // The generic path keeps the span in order too, also when only one end changes.
    let edit = format!(
        "PATCH /rows/courses/crs_batches/{}",
        own_batch.as_str().unwrap()
    );
    let code = w
        .refused(&ours.admin, &edit, json!({"ends_on": "1999-01-01"}))
        .await;
    assert_eq!(code, "ENDS_BEFORE_START");

    let join = |batch: &Value, student: Uuid| json!({"batch_id": batch, "student_id": student});
    assert_eq!(
        w.refused(&ours.admin, path, join(&own_batch, theirs.boy))
            .await,
        "REFERENCE_NOT_FOUND"
    );
    w.refused(&ours.admin, path, join(&foreign_batch, ours.boy))
        .await;
    let seat = w.ok(&ours.admin, path, join(&own_batch, ours.boy)).await["id"].clone();
    assert_eq!(
        w.refused(&ours.admin, path, join(&own_batch, ours.girl))
            .await,
        "BATCH_FULL"
    );

    let foreign_seat = w
        .ok(&theirs.admin, path, join(&foreign_batch, theirs.boy))
        .await["id"]
        .clone();
    w.only_own(
        "/courses/certificates",
        json!({"certificate_number": "S-1", "issued_on": "2026-12-31"}),
        "enrollment_id",
        seat.clone(),
        foreign_seat,
    )
    .await;

    let [unit, stray] = [(); 2].map(|()| Uuid::now_v7());
    for (id, program) in [(unit, &own_program), (stray, &second_program)] {
        run(
            &w.pool,
            &format!(
                "INSERT INTO m_courses.crs_competency_units
                     (id, scope_type, scope_id, program_id, code, title)
                 VALUES ('{id}', 'INSTITUTION', '{}', '{}', 'U1', 'Unit')",
                ours.id,
                program.as_str().unwrap()
            ),
        )
        .await;
    }
    let path = "/courses/assessments";
    let mark =
        |unit: Uuid, score: f64| json!({"enrollment_id": seat, "unit_id": unit, "score": score});
    assert_eq!(
        w.refused(&ours.admin, path, mark(stray, 80.0)).await,
        "REFERENCE_MISMATCH"
    );
    let first = w.ok(&ours.admin, path, mark(unit, 40.0)).await;
    let second = w.ok(&ours.admin, path, mark(unit, 90.0)).await;
    assert_eq!(first["id"], second["id"]);
}

#[tokio::test]
async fn a_dormitory_takes_only_its_own_gender() {
    let Some(w) = world().await else { return };
    let dorm = w
        .ok(
            &w.ours.admin,
            "/boarding/dormitories",
            json!({"name": "Asrama Putri", "gender": "PUTRI", "capacity": 4}),
        )
        .await["id"]
        .clone();
    let place = |student: Uuid| json!({"dormitory_id": dorm, "student_id": student});
    assert_eq!(
        w.refused(&w.ours.admin, "/boarding/placements", place(w.ours.boy))
            .await,
        "BOARDING_DORM_GENDER"
    );
    w.ok(&w.ours.admin, "/boarding/placements", place(w.ours.girl))
        .await;
}

#[tokio::test]
async fn a_pupil_hands_in_only_their_own_work() {
    let Some(w) = world().await else { return };
    let task = async |school: &School| {
        let [period, grade, group, course, task] = [(); 5].map(|()| Uuid::now_v7());
        let scope = format!("'INSTITUTION', '{}'", school.id);
        for sql in [
            format!(
                "INSERT INTO m_academic.edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on) VALUES ('{period}', {scope}, 'Ganjil', '2026-07-01', '2026-12-31')"
            ),
            format!(
                "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name, sequence) VALUES ('{grade}', {scope}, 'VII', 7)"
            ),
            format!(
                "INSERT INTO m_academic.edu_study_groups (id, scope_type, scope_id, period_id, grade_level_id, name, group_type) VALUES ('{group}', {scope}, '{period}', '{grade}', 'VII A', 'PRIMARY_HOMEROOM')"
            ),
            format!(
                "INSERT INTO m_elearning.lms_courses (id, scope_type, scope_id, study_group_id, subject, title) VALUES ('{course}', {scope}, '{group}', 'Fikih', 'Fikih VII')"
            ),
            format!(
                "INSERT INTO m_elearning.lms_assignments (id, scope_type, scope_id, course_id, title, max_score) VALUES ('{task}', {scope}, '{course}', 'Tugas', 50)"
            ),
        ] {
            run(&w.pool, &sql).await;
        }
        task
    };
    let (own, foreign) = (task(&w.ours).await, task(&w.theirs).await);
    let path = "/elearning/submissions";
    let form = |task: Uuid, student: Uuid| json!({"assignment_id": task, "student_id": student, "answer_text": "Jawaban"});
    let who = &w.ours.student;
    assert_eq!(
        w.refused(who, path, form(own, w.ours.girl)).await,
        "NOT_YOUR_RECORD"
    );
    assert_eq!(
        w.refused(who, path, form(foreign, w.ours.boy)).await,
        "REFERENCE_NOT_FOUND"
    );
    let row = w.ok(who, path, form(own, w.ours.boy)).await;
    // A teacher may record the work of any pupil of the school.
    w.ok(&w.ours.admin, path, form(own, w.ours.girl)).await;
    let grade = format!(
        "PATCH /elearning/submissions/{}/grade",
        row["id"].as_str().unwrap()
    );
    for score in [51.0, -1.0] {
        assert_eq!(
            w.refused(&w.ours.admin, &grade, json!({"score": score}))
                .await,
            "INVALID_SCORE"
        );
    }
    w.ok(&w.ours.admin, &grade, json!({"score": 50.0})).await;
}

#[tokio::test]
async fn letters_decrees_and_courses_point_at_own_rows() {
    let Some(w) = world().await else { return };
    let (ours, theirs) = (&w.ours, &w.theirs);
    let template = json!({"name": "Surat", "category": "KETERANGAN", "classification_code": "421",
        "body": "Isi", "signer_role": "Kepala"});
    let mut form = template.clone();
    form["letterhead_id"] = json!(Uuid::now_v7());
    assert_eq!(
        w.refused(&ours.admin, "/letters/templates", form).await,
        "REFERENCE_NOT_FOUND"
    );
    let foreign = w.ok(&theirs.admin, "/letters/templates", template).await["id"].clone();
    run(
        &w.pool,
        &format!(
            "INSERT INTO core_context_memberships (id, user_id, scope_type, institution_id, role_code)
             VALUES ('{}', '{}', 'INSTITUTION', '{}', 'INSTITUTION_ADMIN')",
            Uuid::now_v7(),
            ours.user,
            ours.id
        ),
    )
    .await;
    let request =
        json!({"template_id": foreign, "requester_kind": "STUDENT", "purpose": "Beasiswa"});
    assert_eq!(
        w.refused(&ours.admin, "/letters/requests", request).await,
        "REFERENCE_NOT_FOUND"
    );

    let decree = |extra: Value| {
        let mut form = json!({"purpose": "APPOINTMENT", "decree_kind": "SK_LEMBAGA",
            "issuer_type": "INSTITUTION", "title": "SK Guru"});
        for (key, value) in extra.as_object().unwrap() {
            form[key] = value.clone();
        }
        form
    };
    let path = format!("/employees/{}/sk", ours.employee);
    let first = w.ok(&ours.admin, &path, decree(json!({}))).await["id"].clone();
    let other = format!("/employees/{}/sk", theirs.employee);
    let foreign = w.ok(&theirs.admin, &other, decree(json!({}))).await["id"].clone();
    w.refused(&ours.admin, &path, decree(json!({"issuer_id": theirs.id})))
        .await;
    let edit = format!("PATCH {path}/{}", first.as_str().unwrap());
    for id in [&foreign, &first] {
        assert_eq!(
            w.refused(&ours.admin, &edit, json!({"supersedes_id": id}))
                .await,
            "DECREE_SUPERSEDES_NOT_FOUND"
        );
    }

    let course = json!({"code": "IF1", "name": "Algoritma", "credits": 3, "semester_no": 1});
    let foreign = w
        .ok(&theirs.admin, "/higher-ed/courses", course.clone())
        .await["id"]
        .clone();
    let mut form = course;
    form["study_program_id"] = json!(Uuid::now_v7());
    assert_eq!(
        w.refused(&ours.admin, "/higher-ed/courses", form).await,
        "REFERENCE_NOT_FOUND"
    );
    let period = Uuid::now_v7();
    run(
        &w.pool,
        &format!(
            "INSERT INTO m_academic.edu_academic_periods
                 (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ('{period}', 'INSTITUTION', '{}', 'Ganjil', '2026-07-01', '2026-12-31')",
            ours.id
        ),
    )
    .await;
    assert_eq!(
        w.refused(
            &ours.admin,
            "/higher-ed/class-offerings",
            json!({"period_id": period, "course_id": foreign, "class_code": "A"})
        )
        .await,
        "REFERENCE_NOT_FOUND"
    );
}

#[tokio::test]
async fn an_issue_belongs_to_the_chosen_journal() {
    let Some(w) = world().await else { return };
    let [first, second, issue] = [(); 3].map(|()| Uuid::now_v7());
    let scope = format!("'INSTITUTION', '{}'", w.ours.id);
    for (id, name) in [(first, "Jurnal A"), (second, "Jurnal B")] {
        run(
            &w.pool,
            &format!("INSERT INTO m_journal.jrn_journals (id, scope_type, scope_id, name) VALUES ('{id}', {scope}, '{name}')"),
        )
        .await;
    }
    run(
        &w.pool,
        &format!("INSERT INTO m_journal.jrn_issues (id, scope_type, scope_id, journal_id, volume, number, year) VALUES ('{issue}', {scope}, '{first}', 1, 1, 2026)"),
    )
    .await;
    let form = |journal: Uuid| {
        json!({"journal_id": journal, "issue_id": issue, "title": "Naskah", "abstract_text": "Abstrak",
            "author_name": "Penulis", "author_email": "penulis@uji.test"})
    };
    let path = "/journal/submissions";
    assert_eq!(
        w.refused(&w.ours.admin, path, form(second)).await,
        "REFERENCE_MISMATCH"
    );
    let row = w.ok(&w.ours.admin, path, form(first)).await;
    // The same rule holds when the saved row is corrected.
    let edit = format!(
        "PATCH /rows/journal/jrn_submissions/{}",
        row["id"].as_str().unwrap()
    );
    assert_eq!(
        w.refused(&w.ours.admin, &edit, json!({"journal_id": second}))
            .await,
        "REFERENCE_MISMATCH"
    );
}

/// The letter studio is the only editor of a template, so it must also be able to take the
/// letterhead off again, while the settings form leaves what it does not send alone.
#[tokio::test]
async fn a_template_keeps_or_drops_its_letterhead() {
    let Some(w) = world().await else { return };
    let admin = &w.ours.admin;
    let head = w
        .ok(admin, "/letters/letterheads", json!({"name": "Kop"}))
        .await["id"]
        .clone();
    let template = w
        .ok(
            admin,
            "/letters/templates",
            json!({"name": "Surat", "category": "KETERANGAN", "classification_code": "421",
                "body": "Isi", "signer_role": "Kepala", "letterhead_id": head}),
        )
        .await;
    let path = format!(
        "PATCH /letters/templates/{}",
        template["id"].as_str().unwrap()
    );
    let renamed = w.ok(admin, &path, json!({"name": "Surat baru"})).await;
    assert_eq!(renamed["letterhead_id"], head);
    assert_eq!(renamed["body"], "Isi");
    let cleared = w
        .ok(
            admin,
            &path,
            json!({"body": "Isi baru", "letterhead_id": null}),
        )
        .await;
    assert_eq!(cleared["letterhead_id"], Value::Null);
    assert_eq!(cleared["body"], "Isi baru");
}

//! Records that teachers, counselors, boarding staff, campus staff, course instructors, and shop
//! staff add, change, and delete themselves. Real database; skipped when `DATABASE_URL` is unset.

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

struct World {
    app: Router,
    pool: PgPool,
    scope: Uuid,
    head: String,
    office: String,
    teacher: String,
    counselor: String,
    shop: String,
    cashier: String,
    student: String,
    /// Admin of another school, who may not see or use rows of this one.
    stranger: String,
    employee: Uuid,
    /// Works here too, but coordinates no class and coaches no activity.
    colleague: Uuid,
    pupils: Vec<Uuid>,
    foreign_pupil: Uuid,
    period: Uuid,
    class: Uuid,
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
        eprintln!("uji data isian staf dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/academic", mod_academic::router())
        .nest("/boarding", mod_boarding::router())
        .nest("/counseling", mod_counseling::router())
        .nest("/courses", mod_courses::router())
        .nest("/industry", mod_industry::router())
        .nest("/higher_ed", mod_higher_ed::router())
        .nest("/pos", mod_pos::router())
        .nest("/student_affairs", mod_student_affairs::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);

    let [scope, other] = [(); 2].map(|()| Uuid::now_v7());
    let tail = scope.simple().to_string()[20..].to_string();
    let [
        adult,
        user,
        colleague,
        employee,
        period,
        grade,
        class,
        foreign_pupil,
    ] = [(); 8].map(|()| Uuid::now_v7());
    let pupils: Vec<Uuid> = (0..3).map(|_| Uuid::now_v7()).collect();
    let world = World {
        app,
        pool,
        scope,
        head: token(user, scope, "PRINCIPAL"),
        office: token(user, scope, "STAFF"),
        teacher: token(user, scope, "TEACHER"),
        counselor: token(user, scope, "COUNSELOR"),
        shop: token(user, scope, "STORE_MANAGER"),
        cashier: token(user, scope, "CASHIER"),
        student: token(user, scope, "STUDENT"),
        stranger: token(user, other, "INSTITUTION_ADMIN"),
        employee,
        colleague,
        pupils,
        foreign_pupil,
        period,
        class,
    };
    let mut statements = vec![
        format!(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name) VALUES
                 ('{scope}', 'STANDALONE', 'FORMAL', 'S{tail}', 'Sekolah Uji Isian'),
                 ('{other}', 'STANDALONE', 'FORMAL', 'T{tail}', 'Sekolah Lain')"
        ),
        format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             VALUES ('{adult}', 'P{tail}', 'Bu Rina', '1985-01-01')"
        ),
        format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ('{user}', 's-{tail}@uji.test', 'Bu Rina', 'x', '{adult}'),
                    ('{colleague}', 'r-{tail}@uji.test', 'Rekan', 'x', NULL)"
        ),
        format!(
            "INSERT INTO m_employees.mod_employees
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
             VALUES ('{employee}', 'INSTITUTION', '{scope}', 'P{tail}', 'Bu Rina', '1985-01-01',
                     '{adult}', 0)"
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
        format!(
            "INSERT INTO m_academic.edu_study_groups
                 (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ('{class}', 'INSTITUTION', '{scope}', '{period}', '{grade}', 'X A',
                     'PRIMARY_HOMEROOM')"
        ),
        format!(
            "INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ('{foreign_pupil}', 'INSTITUTION', '{other}', '9S{tail}', 'Orang Lain', '2010-01-01')"
        ),
    ];
    for (i, id) in world.pupils.iter().enumerate() {
        let name = ["Citra", "Andi", "Budi"][i];
        statements.push(format!(
            "INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ('{id}', 'INSTITUTION', '{scope}', '{i}S{tail}', '{name}', '2010-01-01')"
        ));
        if i < 2 {
            statements.push(format!(
                "INSERT INTO m_academic.edu_study_group_memberships
                     (id, scope_type, scope_id, study_group_id, student_id)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{scope}', '{class}', '{id}')"
            ));
        }
    }
    for sql in statements {
        world.run(&sql).await;
    }
    Some(world)
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

impl World {
    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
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
        tenant::scope(bypass(), async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    /// A row other modules own, put in the database directly.
    async fn seed(&self, table: &str, columns: &str, values: &str) -> Uuid {
        let id = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO {table} (id, scope_type, scope_id, {columns})
             VALUES ('{id}', 'INSTITUTION', '{}', {values})",
            self.scope
        ))
        .await;
        id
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
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        (status, body)
    }

    async fn ok(&self, token: &str, method: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert_eq!(status, StatusCode::OK, "{method} {path} {body}: {reply}");
        reply["data"].clone()
    }

    /// The code of a refusal.
    async fn refused(&self, token: &str, method: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert!(
            status.is_client_error(),
            "{method} {path} {body} harus ditolak: {status} {reply}"
        );
        let text = reply.to_string();
        reply["error"]["code"]
            .as_str()
            .or(reply["code"].as_str())
            .unwrap_or_else(|| panic!("tanpa kode: {text}"))
            .to_string()
    }

    /// Add, list, read, change, and delete one row, and check that nobody else can.
    /// Returns the row as it was after the change.
    async fn whole_life(
        &self,
        path: &str,
        writer: &str,
        without_permission: &str,
        new: Value,
        changed: Value,
    ) -> Value {
        for (token, code) in [
            (without_permission, "PERMISSION_DENIED"),
            (&self.student, "PERMISSION_DENIED"),
        ] {
            assert_eq!(self.refused(token, "POST", path, new.clone()).await, code);
        }
        let row = self.ok(writer, "POST", path, new.clone()).await;
        let one = format!("{path}/{}", row["id"].as_str().expect("id"));
        for (key, value) in new.as_object().unwrap() {
            assert_eq!(&row[key], value, "{path}: {key} tersimpan");
        }
        let list = self.ok(writer, "GET", path, Value::Null).await;
        assert_eq!(list[0]["id"], row["id"], "{path}: tampil di daftar");
        assert_eq!(
            self.ok(writer, "GET", &one, Value::Null).await["id"],
            row["id"]
        );

        for (method, body) in [
            ("GET", Value::Null),
            ("PATCH", changed.clone()),
            ("DELETE", Value::Null),
        ] {
            assert_eq!(
                self.refused(&self.stranger, method, &one, body).await,
                "ROW_NOT_FOUND",
                "{method} {one} dari sekolah lain"
            );
        }
        let strangers = self.ok(&self.stranger, "GET", path, Value::Null).await;
        assert_eq!(
            strangers,
            json!([]),
            "{path}: sekolah lain tidak melihat apa pun"
        );

        let after = self.ok(writer, "PATCH", &one, changed.clone()).await;
        for (key, value) in changed.as_object().unwrap() {
            assert_eq!(&after[key], value, "{path}: {key} berubah");
        }
        assert_eq!(
            self.refused(without_permission, "DELETE", &one, Value::Null)
                .await,
            "PERMISSION_DENIED"
        );
        let gone = self.ok(writer, "DELETE", &one, Value::Null).await;
        assert_eq!(gone["deleted"], true);
        assert_eq!(
            self.refused(writer, "GET", &one, Value::Null).await,
            "ROW_NOT_FOUND"
        );
        let actions: i64 = self
            .scalar(&format!(
                "SELECT COUNT(DISTINCT action) FROM core_audit_logs
                 WHERE entity_id = {} AND action IN ('CREATED', 'UPDATED', 'DELETED')",
                row["id"].to_string().replace('"', "'")
            ))
            .await;
        assert_eq!(actions, 3, "{path}: tambah, ubah, dan hapus tercatat");
        after
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn boarding_staff_keep_their_own_records() {
    let Some(w) = world().await else { return };
    let dorm = w
        .seed(
            "m_boarding.edu_dormitories",
            "name, gender, capacity",
            "'A', 'PUTRI', 20",
        )
        .await;
    let kitab = w
        .seed(
            "m_boarding.pst_kitabs",
            "title, total_pages",
            "'Jurumiyah', 40",
        )
        .await;
    let [first, second, third] = [w.pupils[0], w.pupils[1], w.pupils[2]];

    let path = "/boarding/room-inspections";
    w.whole_life(
        path,
        &w.teacher,
        &w.shop,
        json!({ "dormitory_id": dorm, "inspected_on": "2026-01-10", "score": 80 }),
        json!({ "dormitory_id": dorm, "inspected_on": "2026-01-11", "score": 95, "note": "Rapi" }),
    )
    .await;
    for wrong in [
        json!({ "dormitory_id": dorm, "score": 101 }),
        json!({ "dormitory_id": dorm, "score": 80, "inspected_on": "2099-01-01" }),
        json!({ "dormitory_id": Uuid::now_v7(), "score": 80 }),
    ] {
        w.refused(&w.teacher, "POST", path, wrong).await;
    }

    let path = "/boarding/kitab-progress";
    let after = w
        .whole_life(
            path,
            &w.teacher,
            &w.shop,
            json!({ "kitab_id": kitab, "student_id": first, "current_page": 10,
                    "recorded_on": "2026-01-10" }),
            json!({ "kitab_id": kitab, "student_id": first, "current_page": 40,
                    "recorded_on": "2026-02-10" }),
        )
        .await;
    assert_eq!(
        after["status"], "COMPLETED",
        "halaman terakhir menamatkan kitab"
    );
    let foreign = json!({ "kitab_id": kitab, "student_id": w.foreign_pupil, "current_page": 1 });
    assert_eq!(
        w.refused(&w.teacher, "POST", path, foreign).await,
        "REFERENCE_NOT_FOUND"
    );
    let too_far = json!({ "kitab_id": kitab, "student_id": first, "current_page": 41 });
    assert_eq!(
        w.refused(&w.teacher, "POST", path, too_far).await,
        "BOARDING_PAGE_INVALID"
    );

    let path = "/boarding/tahfidz-exams";
    let exam = json!({ "student_id": first, "juz": 30, "examined_on": "2026-01-10" });
    let passed = json!({ "student_id": first, "juz": 30, "examined_on": "2026-01-10",
        "fluency_score": 90.0, "tajwid_score": 80.0, "fashahah_score": 70.0,
        "result": "PASSED", "certificate_number": "SYH-1" });
    let after = w
        .whole_life(path, &w.teacher, &w.shop, exam.clone(), passed.clone())
        .await;
    assert_eq!(after["total_score"], 83.0);
    let unscored = json!({ "student_id": first, "juz": 30, "examined_on": "2026-01-10",
        "result": "PASSED" });
    assert_eq!(
        w.refused(&w.teacher, "POST", path, unscored).await,
        "BOARDING_EXAM_SCORES_MISSING"
    );
    w.ok(&w.teacher, "POST", path, passed.clone()).await;
    assert_eq!(
        w.refused(&w.teacher, "POST", path, passed).await,
        "DUPLICATE_VALUE",
        "nomor syahadah sekali pakai"
    );

    let halaqah = w
        .seed("m_boarding.pst_halaqahs", "name", "'Halaqah Abu Bakar'")
        .await;
    let path = "/boarding/halaqah-members";
    w.whole_life(
        path,
        &w.teacher,
        &w.shop,
        json!({ "halaqah_id": halaqah, "student_id": first, "joined_on": "2026-01-10" }),
        json!({ "halaqah_id": halaqah, "student_id": second, "joined_on": "2026-01-10" }),
    )
    .await;
    let members = format!("/boarding/halaqahs/{halaqah}/members");
    let add = json!({ "add": [first, second, third] });
    let roster = w.ok(&w.teacher, "PATCH", &members, add).await;
    assert_eq!(roster["name"], "Halaqah Abu Bakar");
    assert!(
        roster["students"]
            .as_array()
            .unwrap()
            .iter()
            .all(|student| student["member"] == true)
    );
    let swap = json!({ "remove": [third] });
    let roster = w.ok(&w.teacher, "PATCH", &members, swap).await;
    let left: Vec<&Value> = roster["students"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|student| student["member"] == false)
        .collect();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["student_id"], json!(third));
    for wrong in [json!({}), json!({ "add": [w.foreign_pupil] })] {
        w.refused(&w.teacher, "PATCH", &members, wrong).await;
    }
    let filtered = w
        .ok(
            &w.teacher,
            "GET",
            &format!("{path}?halaqah_id={}", Uuid::now_v7()),
            Value::Null,
        )
        .await;
    assert_eq!(filtered, json!([]), "daftar disaring menurut halaqah");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_is_graded_on_one_screen_for_the_report_card() {
    let Some(w) = world().await else { return };
    let club = w
        .seed(
            "m_student_affairs.saf_extracurriculars",
            "name",
            "'Pramuka'",
        )
        .await;
    let [first, second, outside] = [w.pupils[0], w.pupils[1], w.pupils[2]];

    let path = "/academic/cocurricular";
    let grade = |level: &str| {
        json!({ "student_id": first, "period_id": w.period, "theme": "Gaya Hidup Berkelanjutan",
                "dimension": "KOLABORASI", "level": level })
    };
    // The school names a coordinator first; an administrator does not fill it in for them.
    let classes = format!("{path}/classes");
    assert_eq!(
        w.ok(&w.teacher, "GET", &classes, Value::Null).await,
        json!([])
    );
    assert_eq!(
        w.refused(&w.teacher, "POST", path, grade("MB")).await,
        "COCURRICULAR_COORDINATOR_MISSING"
    );
    w.run(&format!(
        "UPDATE m_academic.edu_study_groups SET cocurricular_coordinator_id = '{}' WHERE id = '{}'",
        w.employee, w.class
    ))
    .await;
    let own = w.ok(&w.teacher, "GET", &classes, Value::Null).await;
    assert_eq!(own[0]["id"], json!(w.class), "{own}");
    for role in ["INSTITUTION_ADMIN", "TEACHER"] {
        let other = token(w.colleague, w.scope, role);
        assert_eq!(
            w.refused(&other, "POST", path, grade("MB")).await,
            "NOT_COCURRICULAR_COORDINATOR",
            "{role}"
        );
        assert_eq!(w.ok(&other, "GET", &classes, Value::Null).await, json!([]));
    }
    w.whole_life(path, &w.teacher, &w.shop, grade("MB"), grade("SB"))
        .await;
    w.ok(&w.teacher, "POST", path, grade("MB")).await;
    assert_eq!(
        w.refused(&w.teacher, "POST", path, grade("SB")).await,
        "DUPLICATE_VALUE"
    );

    // The sheet finds the grade above although the theme is typed in another case.
    let query = format!(
        "{path}/sheet?study_group_id={}&dimension=KOLABORASI&theme=gaya%20hidup%20berkelanjutan",
        w.class
    );
    let sheet = w.ok(&w.teacher, "GET", &query, Value::Null).await;
    let names: Vec<&Value> = sheet["students"]
        .as_array()
        .unwrap()
        .iter()
        .map(|student| &student["full_name"])
        .collect();
    assert_eq!(names, ["Andi", "Citra"], "anggota rombel saja, urut nama");
    assert_eq!(sheet["students"][1]["mark"], "MB");
    let save = |marks: Value| {
        json!({ "study_group_id": w.class, "theme": "Gaya Hidup Berkelanjutan",
                "dimension": "KOLABORASI", "marks": marks })
    };
    let sheet_path = format!("{path}/sheet");
    let marks = json!([
        { "student_id": first, "mark": "BSH", "note": "Aktif" },
        { "student_id": second, "mark": "SB" }
    ]);
    let sheet = w.ok(&w.teacher, "POST", &sheet_path, save(marks)).await;
    assert_eq!(sheet["students"][0]["mark"], "SB");
    assert_eq!(sheet["students"][1]["note"], "Aktif");
    let sheet = w
        .ok(
            &w.teacher,
            "POST",
            &sheet_path,
            save(json!([{ "student_id": first, "mark": null }])),
        )
        .await;
    assert_eq!(sheet["students"][1]["mark"], Value::Null, "nilai dihapus");
    assert_eq!(
        sheet["students"][0]["mark"], "SB",
        "yang tidak dikirim tetap"
    );
    assert_eq!(
        w.refused(
            &w.teacher,
            "POST",
            &sheet_path,
            save(json!([{ "student_id": outside, "mark": "SB" }]))
        )
        .await,
        "SHEET_STUDENT_UNKNOWN"
    );
    let themes = w
        .ok(&w.teacher, "GET", &format!("{path}/themes"), Value::Null)
        .await;
    assert_eq!(themes, json!(["Gaya Hidup Berkelanjutan"]));

    let path = "/academic/extracurricular-grades";
    let grade = |predicate: &str| {
        json!({ "student_id": first, "period_id": w.period, "extracurricular_id": club,
                "predicate": predicate })
    };
    let sheet_path = format!("{path}/sheet");
    let query = format!(
        "{sheet_path}?extracurricular_id={club}&period_id={}",
        w.period
    );
    let members = format!(
        "/student_affairs/extracurriculars/{club}/members?period_id={}",
        w.period
    );
    let mine = "/student_affairs/extracurriculars/mine";

    // Data, then a coach, then the members, then the grades: each step waits for the one before.
    assert_eq!(w.ok(&w.teacher, "GET", mine, Value::Null).await, json!([]));
    assert_eq!(
        w.refused(&w.teacher, "PATCH", &members, json!({ "add": [first] }))
            .await,
        "EXTRACURRICULAR_COACH_MISSING"
    );
    w.run(&format!(
        "UPDATE m_student_affairs.saf_extracurriculars SET coach_employee_id = '{}'
         WHERE id = '{club}'",
        w.employee
    ))
    .await;
    let own = w.ok(&w.teacher, "GET", mine, Value::Null).await;
    assert_eq!(own[0]["name"], "Pramuka");
    for role in ["INSTITUTION_ADMIN", "TEACHER"] {
        let other = token(w.colleague, w.scope, role);
        assert_eq!(
            w.refused(&other, "PATCH", &members, json!({ "add": [first] }))
                .await,
            "NOT_EXTRACURRICULAR_COACH",
            "{role}"
        );
        assert_eq!(
            w.refused(&other, "POST", path, grade("BAIK")).await,
            "NOT_EXTRACURRICULAR_COACH",
            "{role}"
        );
    }
    let list = "/student_affairs/extracurriculars";
    let rows = w.ok(&w.teacher, "GET", list, Value::Null).await;
    assert_eq!(rows[0]["coached_by_me"], true);
    let other = token(w.colleague, w.scope, "TEACHER");
    let rows = w.ok(&other, "GET", list, Value::Null).await;
    assert_eq!(rows[0]["coached_by_me"], false);
    assert_eq!(
        w.refused(&w.teacher, "POST", path, grade("BAIK")).await,
        "EXTRACURRICULAR_NOT_MEMBER"
    );
    assert_eq!(
        w.refused(
            &w.teacher,
            "PATCH",
            &members,
            json!({ "add": [w.foreign_pupil] })
        )
        .await,
        "REFERENCE_NOT_FOUND"
    );
    w.ok(
        &w.teacher,
        "PATCH",
        &members,
        json!({ "add": [first, outside] }),
    )
    .await;
    let roster = w.ok(&w.teacher, "GET", &members, Value::Null).await;
    let joined = roster["students"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|student| student["member"] == true)
        .count();
    assert_eq!(joined, 2, "peserta boleh dari rombel mana pun");

    w.whole_life(path, &w.teacher, &w.shop, grade("BAIK"), grade("CUKUP"))
        .await;
    let sheet = w.ok(&w.teacher, "GET", &query, Value::Null).await;
    assert_eq!(sheet["title"], "Pramuka · Ganjil");
    let names: Vec<&Value> = sheet["students"]
        .as_array()
        .unwrap()
        .iter()
        .map(|student| &student["full_name"])
        .collect();
    assert_eq!(names, ["Budi", "Citra"], "hanya peserta, urut nama");
    let save = |student: Uuid| {
        json!({ "extracurricular_id": club, "period_id": w.period,
                "marks": [{ "student_id": student, "mark": "SANGAT_BAIK" }] })
    };
    assert_eq!(
        w.refused(&w.teacher, "POST", &sheet_path, save(second))
            .await,
        "SHEET_STUDENT_UNKNOWN"
    );
    let sheet = w.ok(&w.teacher, "POST", &sheet_path, save(outside)).await;
    assert_eq!(sheet["students"][0]["mark"], "SANGAT_BAIK");
    assert_eq!(
        w.refused(
            &w.teacher,
            "PATCH",
            &members,
            json!({ "remove": [outside] })
        )
        .await,
        "EXTRACURRICULAR_MEMBER_GRADED",
        "nilai tidak boleh tertinggal tanpa peserta"
    );
    w.ok(&w.teacher, "PATCH", &members, json!({ "remove": [first] }))
        .await;
    assert_eq!(
        w.refused(&w.shop, "POST", &sheet_path, save(outside)).await,
        "PERMISSION_DENIED"
    );
    assert_eq!(
        w.refused(&w.stranger, "GET", &query, Value::Null).await,
        "REFERENCE_NOT_FOUND",
        "ekskul sekolah ini tidak terbuka untuk sekolah lain"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn counselors_follow_up_until_the_end() {
    let Some(w) = world().await else { return };
    let pupil = w.pupils[0];
    let path = "/counseling/referrals";
    let referral = |to: &str| {
        json!({ "student_id": pupil, "kind": "PSIKOLOG", "referred_to": to,
                "reason": "Sulit tidur", "referred_on": "2026-01-10" })
    };
    w.whole_life(
        path,
        &w.counselor,
        &w.teacher,
        referral("Bu Dewi"),
        referral("Bu Sinta"),
    )
    .await;
    assert_eq!(
        w.scalar::<i64>(&format!(
            "SELECT COUNT(*) FROM core_audit_logs WHERE entity_table = 'bk_referrals'
             AND institution_id = '{}' AND (before_state IS NOT NULL OR after_state IS NOT NULL)",
            w.scope
        ))
        .await,
        0,
        "isi catatan BK tidak disalin ke log audit"
    );
    let row = w.ok(&w.counselor, "POST", path, referral("Bu Dewi")).await;
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    let status = format!("{one}/status");
    let close = json!({ "status": "CLOSED" });
    assert_eq!(
        w.refused(&w.counselor, "POST", &status, close).await,
        "COUNSELING_OUTCOME_REQUIRED"
    );
    let close = json!({ "status": "CLOSED", "outcome": "Membaik" });
    let row = w.ok(&w.counselor, "POST", &status, close).await;
    assert_eq!(row["outcome"], "Membaik");
    for method in ["PATCH", "DELETE"] {
        assert_eq!(
            w.refused(&w.counselor, method, &one, referral("Bu Sinta"))
                .await,
            "STATUS_FINAL"
        );
    }
    let row = w
        .ok(&w.counselor, "POST", &status, json!({ "status": "OPEN" }))
        .await;
    assert_eq!(
        row["outcome"], "Membaik",
        "hasil sebelumnya tetap tersimpan"
    );
    w.ok(&w.counselor, "DELETE", &one, Value::Null).await;

    let path = "/counseling/behavior-contracts";
    let contract = |review: &str| {
        json!({ "student_id": pupil, "agreed_on": "2026-01-10", "commitments": "Datang tepat waktu",
                "review_on": review })
    };
    w.whole_life(
        path,
        &w.counselor,
        &w.teacher,
        contract("2026-02-10"),
        contract("2026-03-10"),
    )
    .await;
    assert_eq!(
        w.refused(&w.counselor, "POST", path, contract("2026-01-09"))
            .await,
        "COUNSELING_REVIEW_BEFORE_START"
    );
    let row = w
        .ok(&w.counselor, "POST", path, contract("2026-02-10"))
        .await;
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    let fulfilled = json!({ "status": "FULFILLED" });
    w.ok(&w.counselor, "POST", &format!("{one}/status"), fulfilled)
        .await;
    assert_eq!(
        w.refused(&w.counselor, "DELETE", &one, Value::Null).await,
        "STATUS_FINAL"
    );

    let path = "/counseling/classical-services";
    let service = |topic: &str, day: &str| json!({ "study_group_id": w.class, "held_on": day, "topic": topic, "method": "DISKUSI" });
    w.whole_life(
        path,
        &w.counselor,
        &w.teacher,
        service("Cara belajar", "2026-01-10"),
        service("Etika digital", "2026-01-11"),
    )
    .await;
    let row = w
        .ok(&w.counselor, "POST", path, service("Karier", "2026-01-10"))
        .await;
    assert_eq!(
        row["counselor_employee_id"],
        json!(w.employee),
        "konselor yang mencatat terisi sendiri"
    );
    let status = format!("{path}/{}/status", row["id"].as_str().unwrap());
    let done = json!({ "status": "DONE", "evaluation_result": "Kelas aktif" });
    let row = w.ok(&w.counselor, "POST", &status, done).await;
    assert_eq!(row["evaluation_result"], "Kelas aktif");
    let row = w
        .ok(&w.counselor, "POST", path, service("Nanti", "2098-01-10"))
        .await;
    let status = format!("{path}/{}/status", row["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.counselor, "POST", &status, json!({ "status": "DONE" }))
            .await,
        "DATE_IN_FUTURE"
    );

    let path = "/counseling/anecdotal-notes";
    let note = |behavior: &str| {
        json!({ "student_id": pupil, "observed_on": "2026-01-10", "situation": "Istirahat",
                "behavior": behavior })
    };
    let after = w
        .whole_life(
            path,
            &w.counselor,
            &w.teacher,
            note("Menyendiri"),
            note("Bermain"),
        )
        .await;
    assert_eq!(after["behavior"], "Bermain");
    assert_eq!(
        w.refused(&w.counselor, "POST", path, note("   ")).await,
        "VALUE_REQUIRED"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn campus_leave_is_decided_by_the_head_and_can_be_reopened() {
    let Some(w) = world().await else { return };
    let [first, second] = [w.pupils[0], w.pupils[1]];
    let path = "/higher_ed/academic-leaves";
    let leave =
        |reason: &str| json!({ "student_id": first, "period_id": w.period, "reason": reason });
    w.whole_life(path, &w.teacher, &w.shop, leave("Sakit"), leave("Bekerja"))
        .await;
    let row = w.ok(&w.teacher, "POST", path, leave("Sakit")).await;
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    let decide = format!("{one}/decide");
    assert_eq!(
        w.refused(&w.teacher, "POST", path, leave("Lagi")).await,
        "PT_LEAVE_DUPLICATE"
    );
    let semester = w
        .seed(
            "m_academic.pt_student_semesters",
            "student_id, period_id, semester_no",
            &format!("'{first}', '{}', 3", w.period),
        )
        .await;
    let semester_status =
        format!("SELECT status FROM m_academic.pt_student_semesters WHERE id = '{semester}'");
    let approve = json!({ "decision": "APPROVED" });
    assert_eq!(
        w.refused(&w.teacher, "POST", &decide, approve.clone())
            .await,
        "PERMISSION_DENIED"
    );
    let row = w.ok(&w.head, "POST", &decide, approve.clone()).await;
    assert_eq!(row["status"], "APPROVED");
    assert!(row["decided_by"].is_string());
    assert_eq!(w.scalar::<String>(&semester_status).await, "LEAVE");
    for (method, body) in [("PATCH", leave("Lain")), ("DELETE", Value::Null)] {
        assert_eq!(
            w.refused(&w.teacher, method, &one, body).await,
            "STATUS_FINAL"
        );
    }
    assert_eq!(
        w.refused(&w.head, "POST", &decide, json!({ "decision": "REJECTED" }))
            .await,
        "PT_LEAVE_DECIDED"
    );
    let row = w
        .ok(&w.head, "POST", &decide, json!({ "decision": "PENDING" }))
        .await;
    assert_eq!(row["decided_by"], Value::Null);
    assert_eq!(w.scalar::<String>(&semester_status).await, "ACTIVE");
    // A rejected request makes room for a new one, and then cannot be reopened beside it.
    w.ok(&w.head, "POST", &decide, json!({ "decision": "REJECTED" }))
        .await;
    w.ok(&w.teacher, "POST", path, leave("Pengajuan baru"))
        .await;
    assert_eq!(
        w.refused(&w.head, "POST", &decide, json!({ "decision": "PENDING" }))
            .await,
        "PT_LEAVE_DUPLICATE"
    );

    let path = "/higher_ed/tracer-studies";
    w.whole_life(
        path,
        &w.teacher,
        &w.shop,
        json!({ "student_id": second, "graduation_year": 2024, "employment_status": "SEEKING" }),
        json!({ "student_id": second, "graduation_year": 2024, "employment_status": "EMPLOYED",
                "company_name": "PT Maju", "months_to_job": 4 }),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_course_session_records_who_came() {
    let Some(w) = world().await else { return };
    let program = w
        .seed(
            "m_courses.crs_programs",
            "code, name",
            "'WEB', 'Desain Web'",
        )
        .await;
    let batch = w
        .seed(
            "m_courses.crs_batches",
            "program_id, name, starts_on, ends_on",
            &format!("'{program}', 'Angkatan 1', '2026-01-01', '2026-03-01'"),
        )
        .await;
    let [first, second, outside] = [w.pupils[0], w.pupils[1], w.pupils[2]];
    for pupil in [first, second] {
        w.seed(
            "m_courses.crs_enrollments",
            "batch_id, student_id",
            &format!("'{batch}', '{pupil}'"),
        )
        .await;
    }
    // A program with a fee bills whoever joins through the form.
    mod_invoicing::register_ports();
    w.run(&format!(
        "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
         VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'invoicing', TRUE)",
        w.scope
    ))
    .await;
    w.run(&format!(
        "UPDATE m_courses.crs_programs SET fee_minor = 750000 WHERE id = '{program}'"
    ))
    .await;
    let joined = json!({ "batch_id": batch, "student_id": outside });
    w.ok(&w.teacher, "POST", "/courses/enrollments", joined.clone())
        .await;
    let billed = {
        format!(
            "SELECT COUNT(*) FROM m_invoicing.mod_invoices
             WHERE student_id = '{}' AND total_minor = 750000
               AND title = 'Biaya kursus Desain Web (Angkatan 1)'",
            outside
        )
    };
    assert_eq!(w.scalar::<i64>(&billed).await, 1);
    w.run(&format!(
        "DELETE FROM m_courses.crs_enrollments WHERE student_id = '{}'",
        outside
    ))
    .await;
    let session =
        |topic: &str| json!({ "batch_id": batch, "held_on": "2026-01-10", "topic": topic });
    let path = "/courses/sessions";
    let after = w
        .whole_life(path, &w.teacher, &w.shop, session("HTML"), session("CSS"))
        .await;
    assert_eq!(after["session_no"], 2, "nomor lanjut saat dikosongkan");
    let row = w.ok(&w.teacher, "POST", path, session("HTML")).await;
    let id = row["id"].as_str().unwrap().to_string();

    let path = "/courses/session-attendance";
    let present = |status: &str| json!({ "session_id": id, "student_id": first, "status": status });
    w.whole_life(
        path,
        &w.teacher,
        &w.shop,
        present("PRESENT"),
        present("LATE"),
    )
    .await;
    let stranger = json!({ "session_id": id, "student_id": outside, "status": "PRESENT" });
    assert_eq!(
        w.refused(&w.teacher, "POST", path, stranger).await,
        "COURSES_NOT_ENROLLED"
    );

    let sheet_path = format!("/courses/sessions/{id}/attendance");
    let body = json!({ "marks": [
        { "student_id": first, "mark": "PRESENT" },
        { "student_id": second, "mark": "SICK" }
    ] });
    let sheet = w.ok(&w.teacher, "POST", &sheet_path, body).await;
    assert_eq!(sheet["title"], "Pertemuan 1: HTML");
    assert_eq!(sheet["students"][0]["mark"], "SICK");
    // Someone who left the course still shows where their attendance was recorded.
    w.run(&format!(
        "UPDATE m_courses.crs_enrollments SET status = 'DROPPED' WHERE student_id = '{second}'"
    ))
    .await;
    let sheet = w.ok(&w.teacher, "GET", &sheet_path, Value::Null).await;
    assert_eq!(sheet["students"].as_array().unwrap().len(), 2);
    assert_eq!(
        w.refused(&w.stranger, "GET", &sheet_path, Value::Null)
            .await,
        "COURSES_SESSION_NOT_FOUND"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn received_goods_enter_the_stock_once() {
    let Some(w) = world().await else { return };
    let outlet = w
        .seed("m_pos.pos_outlets", "name, kind", "'Koperasi', 'KOPERASI'")
        .await;
    let elsewhere = w
        .seed("m_pos.pos_outlets", "name, kind", "'Kantin', 'KANTIN'")
        .await;
    let product = async |outlet: Uuid, sku: &str| {
        w.seed(
            "m_pos.pos_products",
            "outlet_id, sku, name, cost_minor, price_minor, stock_qty",
            &format!("'{outlet}', '{sku}', 'Barang {sku}', 1000, 1500, 5"),
        )
        .await
    };
    let [book, pen, foreign] = [
        product(outlet, "BK").await,
        product(outlet, "PN").await,
        product(elsewhere, "XX").await,
    ];
    let stock = |id: Uuid| format!("SELECT stock_qty FROM m_pos.pos_products WHERE id = '{id}'");

    let path = "/pos/suppliers";
    let maker = |name: &str| json!({ "name": name, "kind": "DISTRIBUTOR" });
    w.whole_life(path, &w.shop, &w.cashier, maker("CV Satu"), maker("CV Dua"))
        .await;
    let supplier = w.ok(&w.shop, "POST", path, maker("CV Satu")).await["id"].clone();

    let path = "/pos/purchases";
    let header = |note: &str| {
        json!({ "outlet_id": outlet, "supplier_id": supplier, "ordered_on": "2026-01-10",
                "note": note })
    };
    w.whole_life(path, &w.shop, &w.cashier, header("a"), header("b"))
        .await;
    let mut body = header("Isi stok");
    body["items"] = json!([
        { "product_id": book, "quantity": 10, "cost_minor": 1200 },
        { "product_id": pen, "quantity": 3 }
    ]);
    let row = w.ok(&w.shop, "POST", path, body).await;
    assert_eq!(
        row["total_minor"], 15_000,
        "harga kosong memakai harga beli barang"
    );
    assert!(row["purchase_number"].as_str().unwrap().starts_with("PB/"));
    let id = row["id"].as_str().unwrap().to_string();
    let one = format!("{path}/{id}");
    let mut twin = header("nomor sama");
    twin["purchase_number"] = row["purchase_number"].clone();
    assert_eq!(
        w.refused(&w.shop, "POST", path, twin).await,
        "DUPLICATE_VALUE"
    );

    let items = "/pos/purchase-items";
    let item = |product: Uuid, quantity: i32| json!({ "purchase_id": id, "product_id": product, "quantity": quantity });
    for (body, code) in [
        (item(book, 1), "POS_PRODUCT_TWICE"),
        (item(foreign, 1), "POS_PRODUCT_NOT_IN_OUTLET"),
        (item(pen, 0), "POS_QUANTITY_INVALID"),
    ] {
        assert_eq!(w.refused(&w.shop, "POST", items, body).await, code);
    }
    let lines = w
        .ok(
            &w.shop,
            "GET",
            &format!("{items}?purchase_id={id}"),
            Value::Null,
        )
        .await;
    let pen_line = lines
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["product_id"] == json!(pen))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    w.ok(
        &w.shop,
        "PATCH",
        &format!("{items}/{pen_line}"),
        item(pen, 5),
    )
    .await;
    let total = async || w.ok(&w.shop, "GET", &one, Value::Null).await["total_minor"].clone();
    assert_eq!(total().await, 17_000);
    let mut moved = header("pindah gerai");
    moved["outlet_id"] = json!(elsewhere);
    assert_eq!(
        w.refused(&w.shop, "PATCH", &one, moved).await,
        "POS_PURCHASE_HAS_ITEMS"
    );
    w.ok(
        &w.shop,
        "DELETE",
        &format!("{items}/{pen_line}"),
        Value::Null,
    )
    .await;
    assert_eq!(total().await, 12_000);

    let status = format!("{one}/status");
    let to = |status: &str| json!({ "status": status });
    w.ok(&w.shop, "POST", &status, to("ORDERED")).await;
    assert_eq!(
        w.refused(&w.shop, "POST", items, item(pen, 1)).await,
        "STATUS_FINAL",
        "barang terkunci setelah dipesan"
    );
    let paid = w
        .ok(
            &w.shop,
            "POST",
            &format!("{one}/payment"),
            json!({ "payment_status": "PAID" }),
        )
        .await;
    assert_eq!(paid["payment_status"], "PAID");
    assert_eq!(
        w.refused(&w.shop, "POST", &status, to("CANCELLED")).await,
        "STATUS_FINAL",
        "yang sudah dibayar tidak dibatalkan begitu saja"
    );
    let early = json!({ "status": "RECEIVED", "received_on": "2026-01-09" });
    assert_eq!(
        w.refused(&w.shop, "POST", &status, early).await,
        "POS_RECEIVED_BEFORE_ORDER"
    );
    // Two people press "receive" at the same moment.
    let (one_reply, two_reply) = tokio::join!(
        w.send(&w.shop, "POST", &status, to("RECEIVED")),
        w.send(&w.shop, "POST", &status, to("RECEIVED"))
    );
    let received = [one_reply.0, two_reply.0]
        .iter()
        .filter(|code| code.is_success())
        .count();
    assert_eq!(received, 1, "{one_reply:?} {two_reply:?}");
    assert_eq!(w.scalar::<i32>(&stock(book)).await, 15);
    assert_eq!(w.scalar::<i32>(&stock(pen)).await, 5);
    assert_eq!(
        w.scalar::<i64>(&format!(
            "SELECT cost_minor FROM m_pos.pos_products WHERE id = '{book}'"
        ))
        .await,
        1200
    );
    assert_eq!(
        w.scalar::<i64>(&format!(
            "SELECT COUNT(*) FROM m_pos.pos_stock_moves
             WHERE product_id = '{book}' AND kind = 'PEMBELIAN' AND quantity = 10"
        ))
        .await,
        1
    );
    for (method, path, body) in [
        ("DELETE", one.clone(), Value::Null),
        ("POST", status.clone(), to("DRAFT")),
    ] {
        assert_eq!(
            w.refused(&w.shop, method, &path, body).await,
            "STATUS_FINAL"
        );
    }
    let empty = w.ok(&w.shop, "POST", path, header("kosong")).await;
    let status = format!("{path}/{}/status", empty["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.shop, "POST", &status, to("ORDERED")).await,
        "POS_PURCHASE_EMPTY"
    );
}

/// "Akses fitur" of a role holds on these endpoints as it does on the generic path.
#[tokio::test(flavor = "multi_thread")]
async fn feature_access_of_a_role_is_respected() {
    let Some(w) = world().await else { return };
    let dorm = w
        .seed(
            "m_boarding.edu_dormitories",
            "name, gender, capacity",
            "'A', 'PUTRI', 20",
        )
        .await;
    w.run(&format!(
        "INSERT INTO core_role_feature_grants
             (id, scope_type, scope_id, role_code, feature_key, can_view, can_create, can_edit, can_delete)
         VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'TEACHER', 'boarding/pst_room_inspections',
                 TRUE, TRUE, TRUE, FALSE)",
        w.scope
    ))
    .await;
    let path = "/boarding/room-inspections";
    let row = w
        .ok(
            &w.teacher,
            "POST",
            path,
            json!({ "dormitory_id": dorm, "score": 70 }),
        )
        .await;
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.teacher, "DELETE", &one, Value::Null).await,
        "FEATURE_FORBIDDEN"
    );
    w.ok(&w.head, "DELETE", &one, Value::Null).await;
}

/// Marks and teaching records are for teachers, heads, and admins (K-82). Office staff keep the
/// academic data they work with.
#[tokio::test(flavor = "multi_thread")]
async fn office_staff_neither_read_nor_write_marks() {
    let Some(w) = world().await else { return };
    let any = Uuid::now_v7();
    let paths = [
        "/academic/scores".to_string(),
        "/academic/grade-components".to_string(),
        format!("/academic/grade-components/{any}/scores"),
        "/academic/cocurricular".to_string(),
        "/academic/extracurricular-grades".to_string(),
        "/boarding/kitab-progress".to_string(),
        "/higher_ed/grades".to_string(),
        "/higher_ed/bap".to_string(),
    ];
    for path in &paths {
        assert_eq!(
            w.refused(&w.office, "GET", path, Value::Null).await,
            "PERMISSION_DENIED",
            "{path}"
        );
        for (who, name) in [(&w.teacher, "guru"), (&w.head, "kepala")] {
            let (status, reply) = w.send(who, "GET", path, Value::Null).await;
            assert_ne!(
                status,
                StatusCode::FORBIDDEN,
                "{name} membaca {path}: {reply}"
            );
        }
    }
    for path in [
        "/academic/cocurricular",
        "/academic/extracurricular-grades",
        "/boarding/kitab-progress",
    ] {
        let one = format!("{path}/{any}");
        assert_eq!(
            w.refused(&w.office, "DELETE", &one, Value::Null).await,
            "PERMISSION_DENIED",
            "{one}"
        );
    }
    w.ok(&w.office, "GET", "/academic/report-cards", Value::Null)
        .await;
}

#[tokio::test]
async fn the_supervisor_validates_an_internship_journal_once() {
    let Some(w) = world().await else { return };
    let partner = w
        .seed("m_industry.ind_partners_dudi", "name", "'PT Uji'")
        .await;
    let placement = w
        .seed(
            "m_industry.ind_pkl_placements",
            "partner_id, student_id, starts_on, ends_on, mentor_name",
            &format!(
                "'{partner}', '{}', '2026-01-01', '2026-03-01', 'Pak Uji'",
                w.pupils[0]
            ),
        )
        .await;
    let journal = w
        .ok(
            &w.office,
            "POST",
            &format!("/industry/placements/{placement}/journals"),
            json!({ "journal_date": "2026-01-05", "activity": "Merakit komputer" }),
        )
        .await;
    assert_eq!(journal["validated_at"], Value::Null);
    let id = journal["id"].as_str().unwrap();
    let path = format!("/industry/journals/{id}/validate");
    let seen = w.ok(&w.office, "POST", &path, Value::Null).await;
    assert!(seen["validated_at"].is_string());
    let status: String = w
        .scalar(&format!(
            "SELECT status FROM m_industry.ind_pkl_daily_journals WHERE id = '{id}'"
        ))
        .await;
    assert_eq!(status, "VALIDATED");
    for token in [&w.office, &w.stranger] {
        assert_eq!(
            w.refused(token, "POST", &path, Value::Null).await,
            "IND_JOURNAL_VALIDATION_REJECTED"
        );
    }
}

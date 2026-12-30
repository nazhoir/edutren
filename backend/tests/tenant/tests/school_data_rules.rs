//! Rules of employee, pupil, guardian, transfer, and assessment data (K-101 to K-105). Real
//! database; skipped when `DATABASE_URL` is unset.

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

/// One Foundation with two junior highs, a senior high, and a pesantren; another Foundation with
/// a junior high of its own.
struct World {
    app: Router,
    pool: PgPool,
    tail: String,
    smp: Uuid,
    mts: Uuid,
    sma: Uuid,
    pondok: Uuid,
    foreign_smp: Uuid,
    /// Admin of the Foundation, in the Foundation workspace.
    chair: String,
    /// Admin of the other Foundation.
    foreign_chair: String,
    /// Admin of the SMP; the account is not an employee.
    admin: String,
    /// Teaches Fikih in VII A of the SMP.
    teacher: String,
    employee: Uuid,
    pupil: Uuid,
    foreign_pupil: Uuid,
    foreign_employee: Uuid,
    class: Uuid,
    period: Uuid,
    assignment: Uuid,
}

fn token(sub: Uuid, foundation: Uuid, institution: Option<Uuid>, role: &str) -> String {
    let claims = JwtClaims {
        sub,
        ctx_type: None,
        ctx_id: None,
        foundation_id: Some(foundation),
        institution_id: institution,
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

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji aturan data sekolah dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest(
            "/api/v1",
            Router::new()
                .nest("/academic", mod_academic::router())
                .nest("/employees", mod_employees::router())
                .nest("/students", mod_students::router())
                .nest("/refs", edutren_core::refs::router()),
        )
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state);

    let [foundation, other, smp, mts, sma, pondok, foreign_smp] = [(); 7].map(|()| Uuid::now_v7());
    let [adult, user, clerk, employee, foreign_employee] = [(); 5].map(|()| Uuid::now_v7());
    let [
        period,
        grade,
        class,
        subject,
        assignment,
        pupil,
        foreign_pupil,
    ] = [(); 7].map(|()| Uuid::now_v7());
    let tail = foundation.simple().to_string()[22..].to_string();
    let w = World {
        app,
        pool,
        tail: tail.clone(),
        smp,
        mts,
        sma,
        pondok,
        foreign_smp,
        chair: token(clerk, foundation, None, "FOUNDATION_ADMIN"),
        foreign_chair: token(clerk, other, None, "FOUNDATION_ADMIN"),
        admin: token(clerk, foundation, Some(smp), "INSTITUTION_ADMIN"),
        teacher: token(user, foundation, Some(smp), "TEACHER"),
        employee,
        pupil,
        foreign_pupil,
        foreign_employee,
        class,
        period,
        assignment,
    };
    let mut statements = vec![
        format!(
            "INSERT INTO core_foundations (id, code, name) VALUES
                 ('{foundation}', 'Y{tail}', 'Yayasan Uji'), ('{other}', 'Z{tail}', 'Yayasan Lain')"
        ),
        format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date, owner_foundation_id)
             VALUES ('{adult}', 'P{tail}', 'Bu Rina', '1985-01-01', '{foundation}')"
        ),
        format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id) VALUES
                 ('{user}', 'g-{tail}@uji.test', 'Bu Rina', 'x', '{adult}'),
                 ('{clerk}', 'a-{tail}@uji.test', 'Admin', 'x', NULL)"
        ),
    ];
    for (id, owner, kind, name) in [
        (smp, foundation, "SMP", "SMP Uji"),
        (mts, foundation, "MTS", "MTs Uji"),
        (sma, foundation, "SMA", "SMA Uji"),
        (pondok, foundation, "PONDOK_SALAFIYAH", "Pondok Uji"),
        (foreign_smp, other, "SMP", "SMP Lain"),
    ] {
        let code = &id.simple().to_string()[20..];
        statements.push(format!(
            "INSERT INTO core_institutions
                 (id, foundation_id, governance_mode, category, sub_type, code, name)
             VALUES ('{id}', '{owner}', 'MANAGED', 'FORMAL', '{kind}', '{code}', '{name}')"
        ));
    }
    for (id, scope, nik, person) in [
        (employee, smp, "E", format!("'{adult}'")),
        (foreign_employee, foreign_smp, "F", "NULL".to_string()),
    ] {
        statements.push(format!(
            "INSERT INTO m_employees.mod_employees
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
             VALUES ('{id}', 'INSTITUTION', '{scope}', '{nik}{tail}12345', 'Pegawai {nik}',
                     '1985-01-01', {person}, 0)"
        ));
    }
    for (id, scope, nik) in [(pupil, smp, "S"), (foreign_pupil, foreign_smp, "T")] {
        statements.push(format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date, owner_foundation_id)
             VALUES ('{id}', '{nik}{tail}12345', 'Siswa {nik}', '2012-01-01',
                     (SELECT foundation_id FROM core_institutions WHERE id = '{scope}'))"
        ));
        statements.push(format!(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ('{id}', 'INSTITUTION', '{scope}', '{nik}{tail}12345', 'Siswa {nik}',
                     '2012-01-01', '{id}')"
        ));
    }
    statements.extend([
        format!(
            "INSERT INTO m_academic.edu_academic_periods
                 (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
             VALUES ('{period}', 'FOUNDATION', '{foundation}', 'Ganjil', CURRENT_DATE - 30,
                     CURRENT_DATE + 30, TRUE)"
        ),
        format!(
            "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name, sequence)
             VALUES ('{grade}', 'FOUNDATION', '{foundation}', 'Kelas IV', 4)"
        ),
        format!(
            "INSERT INTO m_academic.edu_study_groups
                 (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ('{class}', 'INSTITUTION', '{smp}', '{period}', '{grade}', 'IV A',
                     'PRIMARY_HOMEROOM')"
        ),
        format!(
            "INSERT INTO m_academic.edu_subjects
                 (id, scope_type, scope_id, code, name, category, kktp_default)
             VALUES ('{subject}', 'FOUNDATION', '{foundation}', 'FIK', 'Fikih', 'UMUM', 72)"
        ),
        format!(
            "INSERT INTO m_academic.edu_teaching_assignments
                 (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id, weekly_hours)
             VALUES ('{assignment}', 'INSTITUTION', '{smp}', '{period}', '{employee}', '{subject}',
                     '{class}', 2)"
        ),
    ]);
    for sql in statements {
        w.run(&sql).await;
    }
    Some(w)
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

    async fn text(&self, sql: &str) -> Option<String> {
        tenant::scope(bypass(), async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    async fn send(&self, who: &str, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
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

    async fn ok(&self, who: &str, method: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(who, method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, who: &str, method: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(who, method, path, body).await;
        assert!(
            status.is_client_error(),
            "{method} {path}: {status} {reply}"
        );
        reply["error"]["code"]
            .as_str()
            .unwrap_or_else(|| panic!("{method} {path}: tanpa kode galat {reply}"))
            .to_string()
    }

    fn nik(&self, seq: u32) -> String {
        let digits: u64 = self.tail.bytes().fold(0, |sum, b| sum * 31 + u64::from(b));
        format!("{:010}{seq:06}", digits % 10_000_000_000)
    }
}

fn ids(rows: &Value) -> Vec<String> {
    rows.as_array()
        .expect("daftar")
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn foundation_admin_reads_the_people_of_its_institutions_only() {
    let Some(w) = world().await else { return };
    for (path, own, foreign) in [
        ("/employees", w.employee, w.foreign_employee),
        ("/students", w.pupil, w.foreign_pupil),
    ] {
        let rows = w.ok(&w.chair, "GET", path, Value::Null).await;
        assert_eq!(ids(&rows), [own.to_string()], "{path}");
        assert_eq!(rows[0]["institution_name"], "SMP Uji");
        assert!(rows[0]["nik"].as_str().unwrap().contains('*'), "{rows}");
        let one = w
            .ok(&w.chair, "GET", &format!("{path}/{own}"), Value::Null)
            .await;
        assert_eq!(one["id"], own.to_string());
        assert!(one["nik"].as_str().unwrap().contains('*'), "{one}");

        // Another institution of the Foundation has none; one outside it cannot be asked for.
        let empty = format!("{path}?institution_id={}", w.sma);
        assert!(ids(&w.ok(&w.chair, "GET", &empty, Value::Null).await).is_empty());
        let outside = format!("{path}?institution_id={}", w.foreign_smp);
        assert_eq!(
            w.refused(&w.chair, "GET", &outside, Value::Null).await,
            "INSTITUTION_NOT_FOUND"
        );
        w.refused(&w.chair, "GET", &format!("{path}/{foreign}"), Value::Null)
            .await;
        w.refused(
            &w.foreign_chair,
            "GET",
            &format!("{path}/{own}"),
            Value::Null,
        )
        .await;
        // Reading does not become writing.
        w.refused(
            &w.chair,
            "PATCH",
            &format!("{path}/{own}"),
            json!({"full_name": "Diubah"}),
        )
        .await;
        // An institution still sees only its own rows, also when it asks for another one.
        let asked = format!("{path}?institution_id={}", w.mts);
        let rows = w.ok(&w.admin, "GET", &asked, Value::Null).await;
        assert_eq!(ids(&rows), [own.to_string()]);
    }
}

#[tokio::test]
async fn employee_profile_follows_from_other_data() {
    let Some(w) = world().await else { return };
    let mut form = json!({
        "nik": w.nik(1), "full_name": "Pegawai Baru", "birth_date": "1990-08-23",
        "birth_place": "Bandung", "gender": "P", "marital_status": "BELUM KAWIN",
        "gtk_type": "GURU", "position": "Guru",
        "educations": [
            {"level": "SD/MI", "year_out": 2002, "diploma_key": "sd.pdf"},
            {"level": "S1", "school_name": "UPI", "year_in": 2008, "year_out": 2012,
             "diploma_number": "1234", "diploma_key": "s1.pdf"}
        ]
    });
    let (status, reply) = w.send(&w.admin, "POST", "/employees", form.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert!(reply.to_string().contains("school_name"), "{reply}");

    form["educations"][0]["school_name"] = json!("SDN 1");
    let row = w.ok(&w.admin, "POST", "/employees", form.clone()).await;
    let one = w
        .ok(
            &w.admin,
            "GET",
            &format!("/employees/{}", row["id"].as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!(one["workforce_category"], "PENDIDIK");
    assert_eq!(one["education"], "S1");
    assert_eq!(one["satminkal_type"], "INSTITUTION");
    assert_eq!(one["satminkal_name"], "SMP Uji");
    // The history is kept from the detail page, and the last education follows it.
    let history = format!("/employees/{}/educations", row["id"].as_str().unwrap());
    let mut level = json!({"level": "S2", "year_in": 2013, "year_out": 2015,
        "diploma_number": "99", "diploma_key": "s2.pdf"});
    assert_eq!(
        w.refused(&w.admin, "POST", &history, level.clone()).await,
        "INVALID_EDUCATION"
    );
    level["school_name"] = json!("ITB");
    w.refused(&w.teacher, "POST", &history, level.clone()).await;
    let added = w.ok(&w.admin, "POST", &history, level.clone()).await;
    assert_eq!(
        w.refused(&w.admin, "POST", &history, level.clone()).await,
        "EDUCATION_LEVEL_TAKEN"
    );
    let profile = format!("/employees/{}", row["id"].as_str().unwrap());
    let read = async || w.ok(&w.admin, "GET", &profile, Value::Null).await["education"].clone();
    assert_eq!(read().await, "S2");
    let added = format!("{history}/{}", added["id"].as_str().unwrap());
    level["school_name"] = json!("UGM");
    level["diploma_key"] = Value::Null;
    let changed = w.ok(&w.admin, "PATCH", &added, level).await;
    assert_eq!(
        (&changed["school_name"], &changed["diploma_key"]),
        (&json!("UGM"), &json!("s2.pdf"))
    );
    w.ok(&w.admin, "DELETE", &added, Value::Null).await;
    assert_eq!(read().await, "S1");

    form["nik"] = json!(w.nik(2));
    form["satminkal_type"] = json!("FOUNDATION");
    assert_eq!(
        w.refused(&w.admin, "POST", "/employees", form.clone())
            .await,
        "INVALID_SATMINKAL_TYPE"
    );
    form["satminkal_type"] = json!("EXTERNAL");
    assert_eq!(
        w.refused(&w.admin, "POST", "/employees", form).await,
        "SATMINKAL_NAME_REQUIRED"
    );
}

#[tokio::test]
async fn guardians_can_be_added_changed_and_removed() {
    let Some(w) = world().await else { return };
    let path = "/students/guardians";
    let mut form = json!({
        "student_id": w.pupil, "relation": "AYAH", "nik": w.nik(3), "full_name": "Pak Hasan",
        "birth_date": "1980-02-03", "phone": "0812000111", "occupation": "Petani",
        "address_line": "Jl. Melati 1"
    });
    let father = w.ok(&w.admin, "POST", path, form.clone()).await;
    assert_eq!(father["gender"], "L");
    assert_eq!(father["is_primary"], true);
    assert_eq!(father["occupation"], "Petani");
    let one = format!("{path}/{}", father["id"].as_str().unwrap());

    form["nik"] = json!(w.nik(4));
    assert_eq!(
        w.refused(&w.admin, "POST", path, form.clone()).await,
        "GUARDIAN_RELATION_TAKEN"
    );
    form["relation"] = json!("WALI");
    form["is_primary"] = json!(true);
    let guardian = w.ok(&w.admin, "POST", path, form.clone()).await;
    assert_eq!(guardian["is_primary"], true);
    assert_eq!(
        w.ok(&w.admin, "GET", &one, Value::Null).await["is_primary"],
        false
    );

    let changed = w
        .ok(
            &w.admin,
            "PATCH",
            &one,
            json!({"phone": "0899", "occupation": null, "full_name": "Hasan Basri"}),
        )
        .await;
    assert_eq!(changed["phone"], "0899");
    assert_eq!(changed["occupation"], Value::Null);
    assert_eq!(changed["address_line"], "Jl. Melati 1");
    let name = format!(
        "SELECT father_name FROM core_persons WHERE id = '{}'",
        w.pupil
    );
    assert_eq!(w.text(&name).await.as_deref(), Some("Hasan Basri"));

    // The Foundation reads with a masked NIK; the pupil of another Foundation is out of reach.
    let seen = w.ok(&w.chair, "GET", path, Value::Null).await;
    assert_eq!(seen.as_array().unwrap().len(), 2);
    assert!(seen[0]["nik"].as_str().unwrap().contains('*'));
    form["student_id"] = json!(w.foreign_pupil);
    assert_eq!(
        w.refused(&w.admin, "POST", path, form.clone()).await,
        "STUDENT_NOT_FOUND"
    );
    form["student_id"] = json!(w.pupil);
    form["guardian_person_id"] = json!(w.foreign_pupil);
    assert_eq!(
        w.refused(&w.admin, "POST", path, form).await,
        "GUARDIAN_PERSON_NOT_FOUND"
    );

    let main = format!("{path}/{}", guardian["id"].as_str().unwrap());
    w.ok(&w.admin, "DELETE", &main, Value::Null).await;
    let left = w.ok(&w.admin, "GET", &one, Value::Null).await;
    assert_eq!(left["is_primary"], true, "kontak utama berpindah");
}

#[tokio::test]
async fn transfers_fill_their_own_side_and_keep_the_level() {
    let Some(w) = world().await else { return };
    let path = "/students/transfers";
    let targets = w
        .ok(&w.admin, "GET", "/students/transfers/targets", Value::Null)
        .await;
    assert_eq!(ids(&targets), [w.mts.to_string()], "{targets}");

    let form = |kind: &str, to: Option<Uuid>| json!({"student_id": w.pupil, "kind": kind, "to_unit_id": to, "reason": "Pindah rumah"});
    for target in [w.smp, w.sma, w.pondok, w.foreign_smp] {
        assert_eq!(
            w.refused(&w.admin, "POST", path, form("INTERNAL", Some(target)))
                .await,
            "TRANSFER_TARGET_INVALID"
        );
    }
    let mut incoming = form("IN", None);
    incoming["school_name"] = json!("SMP Lama");
    assert_eq!(
        w.refused(&w.admin, "POST", path, incoming).await,
        "TRANSFER_LETTER_REQUIRED"
    );

    // What the client claims about the own side is not used.
    let mut moving = form("INTERNAL", Some(w.mts));
    moving["from_unit_id"] = json!(w.sma);
    let row = w.ok(&w.admin, "POST", path, moving).await;
    assert_eq!(row["from_unit_id"], w.smp.to_string());
    assert_eq!(row["to_unit_name"], "MTs Uji");
    assert_eq!(row["period_id"], w.period.to_string());
    let number = row["transfer_number"].as_str().expect("nomor surat terbit");
    assert!(!number.is_empty());
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.admin, "POST", path, form("INTERNAL", Some(w.mts)))
            .await,
        "TRANSFER_ALREADY_OPEN"
    );
    let letter = w
        .ok(&w.admin, "GET", &format!("{one}/letter"), Value::Null)
        .await;
    assert_eq!(letter["number"], number);
    assert_eq!(letter["destination"], "MTs Uji");
    assert_eq!(letter["student_name"], "Siswa S");

    let edited = w
        .ok(&w.admin, "PATCH", &one, json!({"reason": "Ikut orang tua"}))
        .await;
    assert_eq!(edited["reason"], "Ikut orang tua");
    assert_eq!(edited["transfer_number"], number);

    let status = format!("{one}/status");
    assert_eq!(
        w.refused(&w.admin, "POST", &status, json!({"status": "DONE"}))
            .await,
        "INVALID_STATUS_TRANSITION"
    );
    w.refused(
        &w.foreign_chair,
        "POST",
        &status,
        json!({"status": "APPROVED"}),
    )
    .await;
    w.ok(&w.chair, "POST", &status, json!({"status": "APPROVED"}))
        .await;
    assert_eq!(
        w.refused(&w.admin, "PATCH", &one, json!({"reason": "x"}))
            .await,
        "TRANSFER_DECIDED"
    );
    w.ok(&w.admin, "POST", &status, json!({"status": "DONE"}))
        .await;
    // The pupil is no longer active, and a list of graduates never shows active pupils.
    let left = w
        .ok(
            &w.admin,
            "GET",
            "/students?status=TRANSFERRED_OUT",
            Value::Null,
        )
        .await;
    assert_eq!(ids(&left), [w.pupil.to_string()]);
    let graduates = w
        .ok(&w.admin, "GET", "/students?status=GRADUATED", Value::Null)
        .await;
    assert!(ids(&graduates).is_empty());
}

#[tokio::test]
async fn employee_transfers_leave_from_the_active_institution() {
    let Some(w) = world().await else { return };
    let path = "/employees/transfers";
    let form = |employee: Uuid, to: Option<Uuid>| {
        json!({"employee_id": employee, "kind": "MUTASI", "to_unit_id": to,
               "position_label": "Guru", "effective_on": "2026-12-30"})
    };
    assert_eq!(
        w.refused(&w.admin, "POST", path, form(w.employee, Some(w.smp)))
            .await,
        "TRANSFER_TARGET_INVALID"
    );
    for (employee, to) in [(w.employee, w.foreign_smp), (w.foreign_employee, w.mts)] {
        assert_eq!(
            w.refused(&w.admin, "POST", path, form(employee, Some(to)))
                .await,
            "REFERENCE_NOT_FOUND"
        );
    }
    let row = w
        .ok(&w.admin, "POST", path, form(w.employee, Some(w.sma)))
        .await;
    assert_eq!(row["from_unit_id"], w.smp.to_string());
    let status = format!("{path}/{}/status", row["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.admin, "POST", &status, json!({"status": "DONE"}))
            .await,
        "INVALID_STATUS_TRANSITION"
    );
}

#[tokio::test]
async fn only_the_subject_teacher_grades_under_the_rules_of_the_admin() {
    let Some(w) = world().await else { return };
    let mine = w
        .ok(
            &w.teacher,
            "GET",
            "/academic/teaching-assignments/mine",
            Value::Null,
        )
        .await;
    assert_eq!(ids(&mine), [w.assignment.to_string()]);
    assert_eq!(mine[0]["subject"], "Fikih");
    assert_eq!(mine[0]["current_period"], true);
    let none = w
        .ok(
            &w.admin,
            "GET",
            "/academic/teaching-assignments/mine",
            Value::Null,
        )
        .await;
    assert!(ids(&none).is_empty());

    let rules = json!({"rules": [
        {"kind": "SUMATIF_LM", "weight_pct": 70, "kktp": 78, "remedial_policy": "CAPPED_KKM"},
        {"kind": "SAS", "weight_pct": 30}
    ]});
    w.refused(&w.teacher, "PUT", "/academic/grade-rules", rules.clone())
        .await;
    w.ok(&w.admin, "PUT", "/academic/grade-rules", rules).await;

    let path = "/academic/grade-components";
    let form = json!({"assignment_id": w.assignment, "name": "UH 1", "kind": "SUMATIF_LM",
                      "weight_pct": 1, "kktp": 1});
    assert_eq!(
        w.refused(&w.admin, "POST", path, form.clone()).await,
        "NOT_SUBJECT_TEACHER"
    );
    let row = w.ok(&w.teacher, "POST", path, form).await;
    assert_eq!(row["subject"], "Fikih");
    assert_eq!(row["study_group_id"], w.class.to_string());
    assert_eq!(row["period_id"], w.period.to_string());
    assert_eq!((&row["weight_pct"], &row["kktp"]), (&json!(70), &json!(78)));
    assert_eq!(row["remedial_policy"], "CAPPED_KKM");
    // Without a KKTP of its own, a kind takes the one of the subject.
    let sas = json!({"assignment_id": w.assignment, "name": "SAS", "kind": "SAS"});
    let sas = w.ok(&w.teacher, "POST", path, sas).await;
    assert_eq!(sas["kktp"], 72);
    assert_eq!(
        w.refused(
            &w.teacher,
            "POST",
            path,
            json!({"study_group_id": w.class, "subject": "Matematika", "name": "UH"}),
        )
        .await,
        "NOT_SUBJECT_TEACHER"
    );

    let scores = format!("{path}/{}/scores", row["id"].as_str().unwrap());
    let score = json!({"student_id": w.pupil, "score": 80, "mark": "TERCAPAI"});
    assert_eq!(
        w.refused(&w.admin, "POST", &scores, score.clone()).await,
        "NOT_SUBJECT_TEACHER"
    );
    let saved = w.ok(&w.teacher, "POST", &scores, score).await;
    assert_eq!(saved["mark"], "TERCAPAI");
    let one = format!("{path}/{}", row["id"].as_str().unwrap());
    assert_eq!(
        w.refused(&w.teacher, "DELETE", &one, Value::Null).await,
        "ACADEMIC_COMPONENT_HAS_SCORES"
    );
    let renamed = w
        .ok(&w.teacher, "PATCH", &one, json!({"name": "UH Bab 1"}))
        .await;
    assert_eq!(renamed["name"], "UH Bab 1");
}

#[tokio::test]
async fn learning_objectives_belong_to_the_teachers_of_the_subject() {
    let Some(w) = world().await else { return };
    let path = "/academic/learning-objectives";
    let form = json!({"assignment_id": w.assignment, "description": "Menjelaskan wudu"});
    assert_eq!(
        w.refused(&w.admin, "POST", path, form.clone()).await,
        "NOT_SUBJECT_TEACHER"
    );
    let first = w.ok(&w.teacher, "POST", path, form.clone()).await;
    let second = w.ok(&w.teacher, "POST", path, form).await;
    // Grade IV is phase B, which the table refused before.
    assert_eq!(
        (&first["phase"], &first["code"]),
        (&json!("B"), &json!("TP-1"))
    );
    assert_eq!(second["code"], "TP-2");
    let one = format!("{path}/{}", first["id"].as_str().unwrap());
    let change = json!({"description": "Mempraktikkan wudu"});
    w.refused(&w.admin, "PATCH", &one, change.clone()).await;
    let row = w.ok(&w.teacher, "PATCH", &one, change).await;
    assert_eq!(row["description"], "Mempraktikkan wudu");
    w.ok(&w.teacher, "DELETE", &one, Value::Null).await;
    // The admin reads them all.
    assert_eq!(
        ids(&w.ok(&w.admin, "GET", path, Value::Null).await).len(),
        1
    );
}

#[tokio::test]
async fn position_assignments_carry_their_semester() {
    let Some(w) = world().await else { return };
    let position = w
        .ok(
            &w.admin,
            "POST",
            "/employees/positions",
            json!({"name": "Waka", "kind": "STRUKTURAL"}),
        )
        .await;
    let today = w.text("SELECT CURRENT_DATE::text").await.unwrap();
    let form = |employee: Uuid| json!({"employee_id": employee, "position_id": position["id"], "starts_on": today});
    let path = "/employees/position-assignments";
    let row = w.ok(&w.admin, "POST", path, form(w.employee)).await;
    assert_eq!(row["period_id"], w.period.to_string());
    assert_eq!(
        w.refused(&w.admin, "POST", path, form(w.foreign_employee))
            .await,
        "REFERENCE_NOT_FOUND"
    );
    let semesters = w.ok(&w.admin, "GET", "/refs/semesters", Value::Null).await;
    assert_eq!(ids(&semesters), [w.period.to_string()]);
    assert_eq!(semesters[0]["is_active"], true);
}

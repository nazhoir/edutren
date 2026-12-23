//! What a form sends to a module endpoint is stored and comes back in the list. Serde drops
//! unknown fields without an error, so each form is posted whole and compared field by field.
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
    admin: String,
    scope: Uuid,
    /// A row of another workspace, never a valid reference here.
    stranger: Uuid,
    employee: Uuid,
    student: Uuid,
    person: Uuid,
    user: Uuid,
    period: Uuid,
    class: Uuid,
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji isian form dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/api/v1/academic", mod_academic::router())
        .nest("/api/v1/accounting", mod_accounting::router())
        .nest("/api/v1/appraisals", mod_appraisals::router())
        .nest("/api/v1/approvals", mod_approvals::router())
        .nest("/api/v1/attendance", mod_attendance::router())
        .nest("/api/v1/boarding", mod_boarding::router())
        .nest("/api/v1/counseling", mod_counseling::router())
        .nest("/api/v1/discipline", mod_discipline::router())
        .nest("/api/v1/employees", mod_employees::router())
        .nest("/api/v1/higher_ed", mod_higher_ed::router())
        .nest("/api/v1/invoicing", mod_invoicing::router())
        .nest("/api/v1/journal", mod_journal::router())
        .nest("/api/v1/lppm", mod_qa::lppm_router())
        .nest("/api/v1/open_api", mod_services::open_api_router())
        .nest("/api/v1/pddikti", mod_pddikti::router())
        .nest("/api/v1/pos", mod_pos::router())
        .nest("/api/v1/qa", mod_qa::spmi_router())
        .nest("/api/v1/repository", mod_repository::router())
        .nest("/api/v1/students", mod_students::router())
        .nest("/api/v1/wallet", mod_wallet::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let [scope, stranger_scope, user, employee, stranger] = [(); 5].map(|()| Uuid::now_v7());
    let tail = scope.simple().to_string()[20..].to_string();
    let statements = [
        format!(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name) VALUES
                 ('{scope}', 'STANDALONE', 'HIGHER_ED', 'K{tail}', 'Kampus Uji Form'),
                 ('{stranger_scope}', 'STANDALONE', 'HIGHER_ED', 'L{tail}', 'Kampus Lain')"
        ),
        format!(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ('{user}', 'form-{tail}@uji.test', 'Penguji', 'x')"
        ),
        format!(
            "INSERT INTO m_employees.mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ('{employee}', 'INSTITUTION', '{scope}', 'P{tail}', 'Bu Sari', '1985-01-01'),
                    ('{stranger}', 'INSTITUTION', '{stranger_scope}', 'Q{tail}', 'Orang Lain', '1985-01-01')"
        ),
        format!(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
             SELECT gen_random_uuid(), 'INSTITUTION', '{scope}', code
             FROM unnest(ARRAY['wallet', 'pos', 'invoicing', 'accounting', 'approvals']) code"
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
    let mut world = World {
        app,
        pool,
        admin,
        scope,
        stranger,
        employee,
        student: Uuid::nil(),
        person: Uuid::nil(),
        user,
        period: Uuid::nil(),
        class: Uuid::nil(),
    };
    let nik: String = scope
        .as_bytes()
        .iter()
        .map(|byte| char::from(b'0' + byte % 10))
        .collect();
    world.student = world
        .create(
            "/students",
            json!({"nik": nik, "full_name": "Nadia", "birth_date": "2005-01-01",
                   "enrolled_on": "2098-07-15"}),
        )
        .await;
    world.person = world
        .one(&format!(
            "SELECT person_id FROM m_students.mod_students WHERE id = '{}'",
            world.student
        ))
        .await;
    world.period = world
        .create(
            "/academic/periods",
            json!({"name": "Ganjil", "starts_on": "2098-07-01",
                   "ends_on": "2098-12-20", "is_active": true}),
        )
        .await;
    let grade = world
        .create("/academic/grade-levels", json!({"name": "Semester 1"}))
        .await;
    world.class = world
        .create(
            "/academic/study-groups",
            json!({"period_id": world.period, "grade_level_id": grade, "name": "PAI-1",
                   "group_type": "PRIMARY_HOMEROOM"}),
        )
        .await;
    Some(world)
}

impl World {
    async fn one(&self, sql: &str) -> Uuid {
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

    async fn call(&self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("authorization", format!("Bearer {}", self.admin))
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("request uji");
        let response = self.app.clone().oneshot(request).await.expect("router uji");
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes).to_string();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::String(text)),
        )
    }

    async fn create(&self, path: &str, body: Value) -> Uuid {
        let (status, answer) = self.call("POST", path, body.clone()).await;
        assert!(status.is_success(), "POST {path} {body}: {status} {answer}");
        answer["data"]["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_else(|| panic!("POST {path} tidak mengembalikan id: {answer}"))
    }

    async fn listed(&self, path: &str, id: Uuid) -> Value {
        let (status, answer) = self.call("GET", path, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "GET {path}: {answer}");
        answer["data"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"] == json!(id)))
            .cloned()
            .unwrap_or_else(|| panic!("{path} tidak memuat baris {id}: {answer}"))
    }

    /// Posts the whole form and expects every value back from the list.
    async fn keeps(&self, path: &str, form: Value) -> Uuid {
        let id = self.create(path, form.clone()).await;
        self.shows(path, id, &form).await;
        id
    }

    async fn shows(&self, path: &str, id: Uuid, form: &Value) {
        let row = self.listed(path, id).await;
        let lost: Vec<String> = form
            .as_object()
            .expect("isian form")
            .iter()
            .filter(|(name, sent)| !same(sent, &row[name.as_str()]))
            .map(|(name, sent)| format!("{name}: dikirim {sent}, tampil {}", row[name.as_str()]))
            .collect();
        assert!(lost.is_empty(), "{path}: {}", lost.join("; "));
    }

    async fn refused(&self, method: &str, path: &str, body: Value, code: &str) {
        let (status, answer) = self.call(method, path, body).await;
        assert!(
            status.is_client_error() && answer["error"]["code"] == json!(code),
            "{method} {path}: {status} {answer}"
        );
    }
}

/// Numbers by value (`3.5` and `"3.50"`), moments by their minute.
fn same(sent: &Value, shown: &Value) -> bool {
    let number = |value: &Value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        _ => None,
    };
    match (sent, shown) {
        _ if sent == shown => true,
        (Value::Number(_), _) => number(sent) == number(shown),
        (Value::String(sent), Value::String(shown)) if sent.contains('T') => {
            sent.get(..16) == shown.get(..16)
        }
        _ => false,
    }
}

#[tokio::test]
async fn people_forms() {
    let Some(w) = world().await else { return };
    let position = w
        .keeps(
            "/employees/positions",
            json!({"name": "Dekan", "kind": "STRUKTURAL", "level": "LEMBAGA",
                   "equivalent_hours": 12, "description": "Memimpin fakultas"}),
        )
        .await;
    w.keeps(
        "/employees/position-assignments",
        json!({"employee_id": w.employee, "position_id": position, "sk_number": "SK/01",
               "starts_on": "2098-07-01", "ends_on": "2099-06-30",
               "assignment_kind": "UTAMA", "tmt": "2098-07-02", "notes": "Periode pertama"}),
    )
    .await;
    w.keeps(
        "/employees/transfers",
        json!({"employee_id": w.employee, "kind": "TUGAS_TAMBAHAN", "position_label": "Dosen",
               "effective_on": "2098-08-01", "reason": "Kebutuhan", "sk_number": "SK/02"}),
    )
    .await;
    w.shows(
        "/students",
        w.student,
        &json!({"full_name": "Nadia", "enrolled_on": "2098-07-15"}),
    )
    .await;
    w.keeps(
        "/students/transfers",
        json!({"student_id": w.student, "kind": "OUT", "school_name": "Kampus Lain",
               "reason": "Pindah kota", "effective_on": "2098-09-01",
               "document_key": "surat/pindah.pdf"}),
    )
    .await;
    w.refused(
        "POST",
        "/students/transfers",
        json!({"student_id": w.student, "kind": "INTERNAL", "reason": "x",
               "effective_on": "2098-09-01", "to_group_id": w.stranger}),
        "REFERENCE_NOT_FOUND",
    )
    .await;
}

#[tokio::test]
async fn an_applicant_can_be_corrected() {
    let Some(w) = world().await else { return };
    let faculty = w
        .create(
            "/higher_ed/faculties",
            json!({"code": "FT", "name": "Tarbiyah"}),
        )
        .await;
    let program = w
        .create(
            "/higher_ed/study-programs",
            json!({"faculty_id": faculty, "code": "PAI", "name": "PAI", "level": "S1"}),
        )
        .await;
    let wave = w
        .keeps(
            "/students/ppdb-waves",
            json!({"name": "Gelombang 1", "track": "REGULER", "opens_on": "2098-01-01",
                   "closes_on": "2098-03-01", "quota": 50, "form_fee_minor": 15_000_000}),
        )
        .await;
    let path = "/students/ppdb-applications";
    let applicant = w
        .keeps(
            path,
            json!({"wave_id": wave, "nik": "3201010101010001", "full_name": "Bagas",
                   "birth_date": "2005-02-03", "gender": "L", "origin_school": "MAN 1",
                   "guardian_name": "Pak Umar", "guardian_phone": "081200000001",
                   "study_program_id": program, "test_score": 81.5, "note": "Berkas lengkap"}),
        )
        .await;
    let row = format!("{path}/{applicant}");
    let change = json!({"full_name": "Bagas Pratama", "test_score": 90, "note": null,
                        "origin_school": "MAN 2"});
    let (status, answer) = w.call("PATCH", &row, change.clone()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    w.shows(path, applicant, &change).await;
    // What the form did not send stays.
    w.shows(
        path,
        applicant,
        &json!({"guardian_name": "Pak Umar", "study_program_id": program, "wave_id": wave,
                "status": "SUBMITTED"}),
    )
    .await;
    let (status, answer) = w.call("PATCH", &row, json!({"status": "VERIFIED"})).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    w.shows(
        path,
        applicant,
        &json!({"status": "VERIFIED", "test_score": 90}),
    )
    .await;
    for bad in [
        json!({"full_name": "  "}),
        json!({"study_program_id": w.stranger}),
        json!({"status": "LULUS"}),
    ] {
        let (status, answer) = w.call("PATCH", &row, bad.clone()).await;
        assert!(status.is_client_error(), "{bad}: {status} {answer}");
    }
    w.shows(path, applicant, &json!({"full_name": "Bagas Pratama"}))
        .await;
}

#[tokio::test]
async fn academic_forms() {
    let Some(w) = world().await else { return };
    w.keeps(
        "/academic/subjects",
        json!({"code": "PAI1", "name": "Fikih", "category": "UMUM", "weekly_hours": 2,
               "kktp_default": 75, "report_order": 4, "levels": "1, 2"}),
    )
    .await;
    w.keeps(
        "/academic/calendar-events",
        json!({"title": "UTS", "kind": "UJIAN", "audience": "SISWA", "starts_on": "2098-10-01",
               "ends_on": "2098-10-07", "is_effective_day": false, "note": "Dua sesi"}),
    )
    .await;
    w.keeps(
        "/academic/promotions",
        json!({"name": "Kelulusan 2099", "kind": "KELULUSAN", "period_from_id": w.period,
               "academic_year_to": "2099/2100", "meeting_on": "2099-06-10",
               "minutes_number": "BA/7", "note": "Rapat pleno"}),
    )
    .await;
    w.keeps(
        "/academic/grade-components",
        json!({"study_group_id": w.class, "subject": "Fikih", "name": "Tugas 1",
               "weight_pct": 20, "kktp": 70, "kind": "FORMATIF", "objective_code": "TP-1",
               "assessed_on": "2098-09-09"}),
    )
    .await;
}

#[tokio::test]
async fn campus_forms_up_to_the_diploma_supplement() {
    let Some(w) = world().await else { return };
    let faculty = w
        .keeps(
            "/higher_ed/faculties",
            json!({"code": "FT", "name": "Tarbiyah", "dean_employee_id": w.employee}),
        )
        .await;
    let program = w
        .keeps(
            "/higher_ed/study-programs",
            json!({"faculty_id": faculty, "code": "PAI", "name": "PAI", "level": "S1"}),
        )
        .await;
    let first = w
        .keeps(
            "/higher_ed/courses",
            json!({"study_program_id": program, "code": "MK1", "name": "Ulumul Quran",
                   "credits": 2, "semester_no": 1, "is_active": true}),
        )
        .await;
    let course = w
        .keeps(
            "/higher_ed/courses",
            json!({"study_program_id": program, "code": "MK2", "name": "Tafsir", "credits": 3,
                   "semester_no": 2, "prerequisite_course_id": first, "is_active": false}),
        )
        .await;
    w.keeps(
        "/higher_ed/class-offerings",
        json!({"course_id": course, "period_id": w.period, "class_code": "A", "room": "R1",
               "capacity": 40, "lecturer_employee_id": w.employee,
               "schedule_label": "Senin 08.00"}),
    )
    .await;
    let ceremony = w
        .keeps(
            "/higher_ed/ceremonies",
            json!({"name": "Wisuda I", "held_on": "2099-09-01", "location": "Aula",
                   "quota": 200}),
        )
        .await;
    let thesis = w
        .keeps(
            "/higher_ed/theses",
            json!({"student_id": w.student, "study_program_id": program,
                   "title": "Metode tahfidz", "advisor_employee_id": w.employee}),
        )
        .await;
    let form = json!({
        "student_id": w.student, "gpa": 3.72, "graduated_on": "2099-08-20",
        "ijazah_no": "IJ-001", "ceremony_id": ceremony, "predicate": "PUJIAN",
        "skpi": {"achievements": "Juara MTQ", "language": "TOEFL 520"}
    });
    w.refused(
        "POST",
        "/higher_ed/yudisium",
        form.clone(),
        "PT_THESIS_NOT_GRADUATED",
    )
    .await;
    for stage in ["SEMINAR", "DEFENSE", "REVISION", "GRADUATED"] {
        let (status, answer) = w
            .call(
                "POST",
                &format!("/higher_ed/theses/{thesis}/stage"),
                json!({"status": stage}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{stage}: {answer}");
    }
    let mut elsewhere = form.clone();
    elsewhere["ceremony_id"] = json!(w.stranger);
    w.refused(
        "POST",
        "/higher_ed/yudisium",
        elsewhere,
        "REFERENCE_NOT_FOUND",
    )
    .await;
    let id = w.create("/higher_ed/yudisium", form.clone()).await;
    w.shows("/higher_ed/yudisium", id, &form).await;
}

#[tokio::test]
async fn boarding_and_attendance_forms() {
    let Some(w) = world().await else { return };
    w.keeps(
        "/boarding/kitabs",
        json!({"title": "Taqrib", "author": "Abu Syuja", "fan": "Fikih", "total_pages": 80,
               "level_label": "Ula"}),
    )
    .await;
    let dormitory = w
        .keeps(
            "/boarding/dormitories",
            json!({"name": "Asrama A", "gender": "PUTRI", "capacity": 40}),
        )
        .await;
    w.keeps(
        "/boarding/placements",
        json!({"student_id": w.student, "dormitory_id": dormitory, "room": "A1",
               "starts_on": "2098-07-20"}),
    )
    .await;
    let halaqah = w
        .keeps(
            "/boarding/halaqahs",
            json!({"name": "Halaqah 1", "teacher_employee_id": w.employee,
                   "schedule_label": "Bakda Subuh"}),
        )
        .await;
    w.keeps(
        "/boarding/tahfidz",
        json!({"student_id": w.student, "surah": "Al-Mulk", "ayah_from": 1, "ayah_to": 10,
               "grade": "A", "note": "Tajwid baik", "recorded_on": "2098-08-01",
               "kind": "ZIYADAH", "juz": 29, "halaqah_id": halaqah}),
    )
    .await;
    w.keeps(
        "/boarding/leave-permits",
        json!({"student_id": w.student, "purpose": "Acara keluarga", "kind": "PULANG",
               "starts_at": "2098-08-05T01:00:00Z", "ends_at": "2098-08-07T10:00:00Z"}),
    )
    .await;
    w.keeps(
        "/boarding/health-visits",
        json!({"student_id": w.student, "complaint": "Demam", "treatment": "Paracetamol",
               "referred": true, "visited_at": "2026-08-03T02:30:00Z"}),
    )
    .await;
    w.keeps(
        "/attendance",
        json!({"person_id": w.student, "person_type": "STUDENT",
               "attendance_date": "2026-08-03", "method": "MANUAL", "status": "ALPA",
               "check_in": "2026-08-03T00:15:00Z", "note": "Tanpa kabar"}),
    )
    .await;
    for (day, count) in [("2026-08-03", 1), ("2026-08-04", 0)] {
        let (_, answer) = w
            .call("GET", &format!("/attendance?date={day}"), Value::Null)
            .await;
        assert_eq!(
            answer["data"].as_array().map(Vec::len),
            Some(count),
            "{day}: {answer}"
        );
    }
}

#[tokio::test]
async fn counseling_and_discipline_forms() {
    let Some(w) = world().await else { return };
    let case = w
        .keeps(
            "/counseling/cases",
            json!({"student_id": w.student, "summary": "Sering terlambat", "severity": "LOW"}),
        )
        .await;
    w.keeps(
        "/counseling/sessions",
        json!({"student_id": w.student, "counselor_employee_id": w.employee,
               "scheduled_at": "2098-08-05T03:00:00Z", "notes": "Pertemuan awal",
               "kind": "INDIVIDUAL", "field": "BELAJAR", "topic": "Manajemen waktu",
               "case_id": case, "follow_up": "Pantau dua pekan"}),
    )
    .await;
    w.keeps(
        "/counseling/interests",
        json!({"student_id": w.student, "instrument": "RIASEC", "assessed_on": "2098-08-06",
               "summary": "Sosial"}),
    )
    .await;
    w.keeps(
        "/counseling/programs",
        json!({"name": "Orientasi", "kind": "TAHUNAN", "component": "LAYANAN_DASAR",
               "field": "PRIBADI", "objective": "Mengenal kampus",
               "target_group": "Mahasiswa baru", "planned_hours": 12,
               "evaluation": "Angket"}),
    )
    .await;
    w.keeps(
        "/discipline/warning-letters",
        json!({"student_id": w.student, "level": "SP1", "reason": "Terlambat",
               "issued_on": "2098-08-10"}),
    )
    .await;
}

#[tokio::test]
async fn money_forms() {
    let Some(w) = world().await else { return };
    let outlet = w
        .keeps(
            "/pos/outlets",
            json!({"name": "Koperasi", "kind": "KOPERASI", "location": "Lantai 1",
                   "manager_employee_id": w.employee, "opening_hours": "07.00 sampai 15.00"}),
        )
        .await;
    w.keeps(
        "/pos/products",
        json!({"outlet_id": outlet, "sku": "BK-1", "name": "Buku", "cost_minor": 300_000,
               "price_minor": 500_000, "stock_qty": 12, "barcode": "899100", "unit": "PCS",
               "min_stock": 3, "is_consignment": true}),
    )
    .await;
    w.keeps(
        "/pos/shifts",
        json!({"outlet_id": outlet, "opening_cash_minor": 10_000_000}),
    )
    .await;
    w.refused(
        "POST",
        "/pos/outlets",
        json!({"name": "Kantin", "kind": "KANTIN", "manager_employee_id": w.stranger}),
        "REFERENCE_NOT_FOUND",
    )
    .await;
    w.keeps(
        "/wallet",
        json!({"person_id": w.person, "person_type": "STUDENT",
               "daily_limit_minor": 2_500_000}),
    )
    .await;

    let invoice = w
        .create(
            "/invoicing",
            json!({"student_id": w.student, "title": "SPP Juli", "due_on": "2098-07-25",
                   "items": [{"label": "SPP", "amount_minor": 20_000_000},
                             {"label": "Praktikum", "amount_minor": 5_000_000}]}),
        )
        .await;
    w.shows(
        "/invoicing",
        invoice,
        &json!({"title": "SPP Juli", "due_on": "2098-07-25", "total_minor": 25_000_000}),
    )
    .await;
    let due = |id: Uuid| {
        format!(
            "SELECT id FROM m_invoicing.mod_invoices WHERE id = '{id}'
             AND due_date = COALESCE(due_on, (NOW() AT TIME ZONE 'Asia/Jakarta')::date + 30)"
        )
    };
    assert_eq!(w.one(&due(invoice)).await, invoice);
    let plain = w
        .create(
            "/invoicing",
            json!({"student_id": w.student, "items": [{"label": "SPP", "amount_minor": 100}]}),
        )
        .await;
    assert_eq!(w.one(&due(plain)).await, plain);

    let mut accounts = Vec::new();
    for (code, name, category) in [
        ("1-100", "Kas", "ASSET"),
        ("4-100", "Pendapatan", "REVENUE"),
    ] {
        accounts.push(
            w.keeps(
                "/accounting/accounts",
                json!({"code": code, "name": name, "category": category}),
            )
            .await,
        );
    }
    // The form sends `null` for the side a line leaves empty.
    let journal = json!({
        "description": "Saldo awal", "journal_date": "2098-07-01",
        "lines": [{"account_id": accounts[0], "debit_minor": 5000, "credit_minor": null},
                  {"account_id": accounts[1], "debit_minor": null, "credit_minor": 5000}]
    });
    let id = w.create("/accounting/journals", journal.clone()).await;
    w.shows(
        "/accounting/journals",
        id,
        &json!({"description": "Saldo awal", "journal_date": "2098-07-01"}),
    )
    .await;
    let mut uneven = journal;
    uneven["lines"][1]["credit_minor"] = json!(4000);
    w.refused("POST", "/accounting/journals", uneven, "UNBALANCED_JOURNAL")
        .await;
}

#[tokio::test]
async fn office_forms() {
    let Some(w) = world().await else { return };
    let (status, answer) = w
        .call(
            "POST",
            "/approvals/categories",
            json!({"code": "BELANJA", "name": "Belanja", "min_amount_minor": 100_000,
                   "steps": [{"approver_role": "TREASURER"}, {"approver_role": "PRINCIPAL"}]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let steps: Vec<(&Value, &Value)> = answer["data"]["steps"]
        .as_array()
        .expect("langkah")
        .iter()
        .map(|step| (&step["step_order"], &step["approver_role"]))
        .collect();
    assert_eq!(
        steps,
        [
            (&json!(1), &json!("TREASURER")),
            (&json!(2), &json!("PRINCIPAL"))
        ]
    );
    let cycle = w
        .create(
            "/appraisals/cycles",
            json!({"name": "2098", "period": "2098"}),
        )
        .await;
    w.keeps(
        "/appraisals/records",
        json!({"cycle_id": cycle, "employee_id": w.employee, "kpi_score": 88,
               "supervision_note": "Baik"}),
    )
    .await;
    w.refused(
        "POST",
        "/appraisals/records",
        json!({"cycle_id": w.stranger, "employee_id": w.employee, "kpi_score": 80}),
        "REFERENCE_NOT_FOUND",
    )
    .await;
    let journal = w
        .create(
            "/journal/journals",
            json!({"name": "Jurnal Uji", "issn": "1234-5678"}),
        )
        .await;
    w.keeps(
        "/journal/submissions",
        json!({"journal_id": journal, "title": "Naskah", "author_name": "Sari",
               "author_email": "sari@uji.test", "abstract": "Ringkasan naskah."}),
    )
    .await;
    w.keeps(
        "/repository/items",
        json!({"title": "Skripsi", "item_type": "SKRIPSI", "authors": "Nadia",
               "abstract": "Ringkasan skripsi.", "keywords": "tahfidz"}),
    )
    .await;
    w.keeps(
        "/qa/accreditations",
        json!({"instrument": "LAMDIK", "score": 361}),
    )
    .await;
    w.keeps(
        "/lppm/grants",
        json!({"title": "Riset", "scheme": "PENELITIAN", "leader_employee_id": w.employee,
               "budget": 5000, "contract_file_key": "hibah/kontrak.pdf",
               "starts_on": "2098-01-01", "ends_on": "2098-12-01"}),
    )
    .await;
    w.keeps(
        "/lppm/activities",
        json!({"title": "Seminar", "activity_date": "2098-05-05", "budget": 750,
               "report_file_key": "kegiatan/laporan.pdf"}),
    )
    .await;
    let config = w
        .create(
            "/pddikti/configs",
            json!({"entity": "MAHASISWA", "endpoint_url": "https://feeder.uji.test/ws",
                   "bridge_token_ciphertext": "token-rahasia-uji", "feeder_mode": "NEO_FEEDER",
                   "is_active": false}),
        )
        .await;
    w.shows(
        "/pddikti/configs",
        config,
        &json!({"entity": "MAHASISWA", "is_active": false}),
    )
    .await;
    let (status, answer) = w
        .call(
            "POST",
            "/open_api/webhooks",
            json!({"name": "Aplikasi wali", "target_url": "https://wali.uji.test/kait",
                   "events": ["invoice.paid", "student.created"]}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(
        answer["data"]["signing_secret"]
            .as_str()
            .is_some_and(|secret| secret.starts_with("whsec_")),
        "{answer}"
    );
}

/// A note typed with a decision used to be dropped by these routes.
#[tokio::test]
async fn notes_of_row_actions_are_kept() {
    let Some(w) = world().await else { return };
    let grant = w
        .create(
            "/lppm/grants",
            json!({"title": "Riset", "scheme": "PKM", "leader_employee_id": w.employee}),
        )
        .await;
    let (status, answer) = w
        .call(
            "POST",
            &format!("/lppm/grants/{grant}/status"),
            json!({"status": "REVIEWED", "review_note": "Lengkapi anggaran"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["data"]["review_note"], "Lengkapi anggaran");

    let request = |status: &str| {
        format!(
            "INSERT INTO m_approvals.mod_approval_requests
                 (id, scope_type, scope_id, module_code, entity_id, stage, status, requester_id)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{}', 'employees', gen_random_uuid(),
                     'SK_REVIEW', '{status}', '{}')
             RETURNING id",
            w.scope, w.user
        )
    };
    for (from, action, body, note) in [
        (
            "PENDING",
            "cancel",
            json!({"reason": "Salah isi"}),
            json!("Salah isi"),
        ),
        ("PENDING", "cancel", Value::Null, Value::Null),
        (
            "REVISION_REQUESTED",
            "resubmit",
            json!({"note": "Nominal diperbaiki"}),
            json!("Perbaikan: Nominal diperbaiki"),
        ),
        ("REVISION_REQUESTED", "resubmit", Value::Null, Value::Null),
    ] {
        let id = w.one(&request(from)).await;
        let (status, answer) = w
            .call("POST", &format!("/approvals/{id}/{action}"), body)
            .await;
        assert_eq!(status, StatusCode::OK, "{action}: {answer}");
        assert_eq!(answer["data"]["decision_note"], note, "{action}: {answer}");
    }
}

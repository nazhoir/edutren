//! Rows that can be corrected after they were saved, and the point where they become final:
//! prices and plans on the generic path, exam questions, and teaching modules.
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
    other: String,
    scope: Uuid,
    class: Uuid,
    student: Uuid,
}

/// Runs seed statements; `{s}` is the scope and `$1` the row id.
async fn seed(pool: &PgPool, scope: Uuid, sql: &str) -> Uuid {
    let id = Uuid::now_v7();
    let bypass = TenantContext {
        bypass: true,
        ..TenantContext::default()
    };
    let sql = sql.replace("{s}", &format!("'INSTITUTION', '{scope}'"));
    tenant::scope(bypass, async {
        sqlx::query(&sql)
            .bind(id)
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("{sql}: {error}"))
    })
    .await;
    id
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji ubah data dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/api/v1/rows", edutren_core::generic_crud::router())
        .nest("/api/v1/cbt", mod_cbt::router())
        .nest("/api/v1/teaching_modules", mod_teaching_modules::router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let [scope, stranger] = [Uuid::now_v7(), Uuid::now_v7()];
    let tail = scope.simple().to_string()[20..].to_string();
    for (id, code) in [(scope, "U"), (stranger, "V")] {
        seed(
            &pool,
            scope,
            &format!(
                "INSERT INTO core_institutions (id, governance_mode, category, code, name)
                 SELECT '{id}', 'STANDALONE', 'FORMAL', '{code}{tail}', 'Sekolah Uji Ubah'
                 WHERE $1::uuid IS NOT NULL"
            ),
        )
        .await;
        for module in ["pos", "lppm_activities", "elearning", "assets", "academic"] {
            seed(
                &pool,
                id,
                &format!(
                    "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
                     VALUES ($1, {{s}}, '{module}')"
                ),
            )
            .await;
        }
    }
    let user = seed(
        &pool,
        scope,
        &format!(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, 'ubah-{tail}@uji.test', 'Penguji', 'x')"
        ),
    )
    .await;
    let period = seed(
        &pool,
        scope,
        "INSERT INTO m_academic.edu_academic_periods
             (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
         VALUES ($1, {s}, 'Ganjil', '2098-07-01', '2098-12-20', TRUE)",
    )
    .await;
    let grade = seed(
        &pool,
        scope,
        "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
         VALUES ($1, {s}, 'VII')",
    )
    .await;
    let class = seed(
        &pool,
        scope,
        &format!(
            "INSERT INTO m_academic.edu_study_groups
                 (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, {{s}}, '{period}', '{grade}', 'VII-A', 'PRIMARY_HOMEROOM')"
        ),
    )
    .await;
    let student = seed(
        &pool,
        scope,
        &format!(
            "INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, {{s}}, 'S{tail}', 'Ahmad', '2010-01-01')"
        ),
    )
    .await;
    let token = |institution: Uuid| {
        let claims = JwtClaims {
            sub: user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: None,
            institution_id: Some(institution),
            role_code: Some("INSTITUTION_ADMIN".into()),
            is_superadmin: false,
            token_version: 0,
            permissions: None,
            exp: 4_000_000_000,
            iat: 0,
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(state.config.jwt_access_secret.as_bytes()),
        )
        .expect("token uji")
    };
    Some(World {
        admin: token(scope),
        other: token(stranger),
        app,
        pool,
        scope,
        class,
        student,
    })
}

impl World {
    async fn seed(&self, sql: &str) -> Uuid {
        seed(&self.pool, self.scope, sql).await
    }

    async fn call(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header("authorization", format!("Bearer {token}"))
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
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, body) = self.call(&self.admin, method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {body}");
        body["data"].clone()
    }

    async fn refused(&self, method: &str, path: &str, body: Value, code: &str) {
        let (status, body) = self.call(&self.admin, method, path, body).await;
        assert!(status.is_client_error(), "{method} {path}: {status} {body}");
        assert_eq!(
            body["error"]["code"],
            json!(code),
            "{method} {path}: {body}"
        );
    }
}

#[tokio::test]
async fn prices_can_be_corrected_but_not_calculated_money() {
    let Some(w) = world().await else { return };
    let outlet = w
        .seed(
            "INSERT INTO m_pos.pos_outlets (id, scope_type, scope_id, name, kind)
             VALUES ($1, {s}, 'Koperasi', 'KOPERASI')",
        )
        .await;
    let product = w
        .seed(&format!(
            "INSERT INTO m_pos.pos_products (id, scope_type, scope_id, outlet_id, sku, name, price_minor)
             VALUES ($1, {{s}}, '{outlet}', 'BK-1', 'Buku tulis', 500000)"
        ))
        .await;
    let path = format!("/rows/pos/pos_products/{product}");
    let row = w
        .ok(
            "PATCH",
            &path,
            json!({"price_minor": 550000, "cost_minor": 400000}),
        )
        .await;
    assert_eq!(row["price_minor"], 550000);
    assert_eq!(row["cost_minor"], 400000);

    w.refused("PATCH", &path, json!({"price_minor": -1}), "CHECK_VIOLATED")
        .await;
    w.refused(
        "PATCH",
        &path,
        json!({"price_minor": null}),
        "VALUE_REQUIRED",
    )
    .await;
    w.refused(
        "PATCH",
        &path,
        json!({"price_minor": "lima ribu"}),
        "VALUE_FORMAT_INVALID",
    )
    .await;
    w.refused(
        "PATCH",
        &path,
        json!({"status": "INACTIVE"}),
        "COLUMN_NOT_WRITABLE",
    )
    .await;
    let (status, _) = w
        .call(&w.other, "PATCH", &path, json!({"price_minor": 1}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(w.ok("GET", &path, Value::Null).await["price_minor"], 550000);
}

#[tokio::test]
async fn a_plan_is_final_once_it_is_decided() {
    let Some(w) = world().await else { return };
    let leader = Uuid::now_v7();
    let grant = w
        .seed(&format!(
            "INSERT INTO m_lppm_activities.lppm_grants
                 (id, scope_type, scope_id, title, scheme, leader_employee_id, budget)
             VALUES ($1, {{s}}, 'Riset', 'PENELITIAN', '{leader}', 1000)"
        ))
        .await;
    let path = format!("/rows/lppm_activities/lppm_grants/{grant}");
    let row = w.ok("PATCH", &path, json!({"budget": 2500})).await;
    assert_eq!(row["budget"], 2500.0);
    w.seed(&format!(
        "UPDATE m_lppm_activities.lppm_grants SET status = 'APPROVED'
         WHERE id = '{grant}' AND $1::uuid IS NOT NULL"
    ))
    .await;
    w.refused("PATCH", &path, json!({"budget": 9999}), "COLUMN_FINAL")
        .await;
    // The rest of the row is still open.
    let row = w
        .ok("PATCH", &path, json!({"title": "Riset terapan"}))
        .await;
    assert_eq!(row["title"], "Riset terapan");
    assert_eq!(row["budget"], 2500.0);
}

#[tokio::test]
async fn the_maximum_score_is_final_once_work_was_graded() {
    let Some(w) = world().await else { return };
    let course = w
        .seed(&format!(
            "INSERT INTO m_elearning.lms_courses (id, scope_type, scope_id, study_group_id, subject, title)
             VALUES ($1, {{s}}, '{}', 'Matematika', 'Matematika VII')",
            w.class
        ))
        .await;
    let task = w
        .seed(&format!(
            "INSERT INTO m_elearning.lms_assignments (id, scope_type, scope_id, course_id, title)
             VALUES ($1, {{s}}, '{course}', 'Tugas 1')"
        ))
        .await;
    let path = format!("/rows/elearning/lms_assignments/{task}");
    w.ok(
        "PATCH",
        &path,
        json!({"max_score": 10, "due_at": "2098-08-01T00:00:00Z"}),
    )
    .await;
    w.seed(&format!(
        "INSERT INTO m_elearning.lms_submissions
             (id, scope_type, scope_id, assignment_id, student_id, status, score)
         VALUES ($1, {{s}}, '{task}', '{}', 'GRADED', 8)",
        w.student
    ))
    .await;
    w.refused("PATCH", &path, json!({"max_score": 100}), "COLUMN_FINAL")
        .await;
    w.ok("PATCH", &path, json!({"due_at": "2098-08-02T00:00:00Z"}))
        .await;
}

#[tokio::test]
async fn rows_with_their_own_action_are_not_added_directly() {
    let Some(w) = world().await else { return };
    let asset = w
        .seed(
            "INSERT INTO m_assets.mod_assets
                 (id, scope_type, scope_id, asset_code, name, acquired_at, purchase_minor, useful_life_months)
             VALUES ($1, {s}, 'A-1', 'Proyektor', '2098-01-01', 1000, 12)",
        )
        .await;
    let loan = json!({"asset_id": asset, "borrower": "Budi", "due_at": "2098-02-01"});
    w.refused(
        "POST",
        "/rows/assets/mod_asset_loans",
        loan,
        "TABLE_NOT_CREATABLE",
    )
    .await;
    let loan = w
        .seed(&format!(
            "INSERT INTO m_assets.mod_asset_loans (id, asset_id, borrower, due_at)
             VALUES ($1, '{asset}', 'Budi', '2098-02-01')"
        ))
        .await;
    let row = w
        .ok(
            "PATCH",
            &format!("/rows/assets/mod_asset_loans/{loan}"),
            json!({"due_at": "2098-02-15"}),
        )
        .await;
    assert_eq!(row["due_at"], "2098-02-15");
}

#[tokio::test]
async fn questions_change_until_students_answer_them() {
    let Some(w) = world().await else { return };
    let bank = w
        .seed(
            "INSERT INTO m_cbt.cbt_question_banks (id, scope_type, scope_id, name, subject)
             VALUES ($1, {s}, 'PTS', 'Matematika')",
        )
        .await;
    let question = |prompt: &str| {
        json!({"question_type": "SINGLE_CHOICE", "prompt": prompt,
               "options": ["3", "4"], "answer_key": {"correct": "B"}})
    };
    let questions = format!("/cbt/banks/{bank}/questions");
    let mut ids = Vec::new();
    for prompt in ["2 + 2 = ?", "1 + 3 = ?"] {
        let row = w.ok("POST", &questions, question(prompt)).await;
        ids.push(row["id"].as_str().unwrap().to_string());
    }
    let [first, second] = [
        format!("/cbt/questions/{}", ids[0]),
        format!("/cbt/questions/{}", ids[1]),
    ];
    let row = w
        .ok(
            "PATCH",
            &first,
            json!({"question_type": "SHORT_ANSWER", "prompt": "Ibu kota Jepang?",
                   "options": [], "answer_key": {"correct": ["Tokyo"]}, "media_key": " "}),
        )
        .await;
    assert_eq!(row["question_type"], "SHORT_ANSWER");
    assert_eq!(row["media_key"], Value::Null);
    w.refused("PATCH", &first, question("  "), "CBT_PROMPT_INVALID")
        .await;
    for method in ["PATCH", "DELETE"] {
        let (status, _) = w.call(&w.other, method, &first, question("x")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} lembaga lain");
    }

    let exam = w
        .seed(&format!(
            "INSERT INTO m_cbt.cbt_exams
                 (id, scope_type, scope_id, bank_id, title, starts_at, ends_at, duration_minutes, token)
             VALUES ($1, {{s}}, '{bank}', 'PTS', '2098-08-01', '2098-08-02', 60, 'ABC123')"
        ))
        .await;
    let session = w
        .seed(&format!(
            "INSERT INTO m_cbt.cbt_exam_sessions (id, scope_type, scope_id, exam_id, study_group_id, status)
             VALUES ($1, {{s}}, '{exam}', '{}', 'OPEN')",
            w.class
        ))
        .await;
    w.refused("PATCH", &first, question("x"), "CBT_QUESTION_IN_EXAM")
        .await;
    w.refused("DELETE", &first, Value::Null, "CBT_QUESTION_IN_EXAM")
        .await;

    let attempt = w
        .seed(&format!(
            "INSERT INTO m_cbt.cbt_student_attempts (id, scope_type, scope_id, session_id, student_id, status)
             VALUES ($1, {{s}}, '{session}', '{}', 'GRADED')",
            w.student
        ))
        .await;
    w.seed(&format!(
        "INSERT INTO m_cbt.cbt_attempt_answers (id, attempt_id, question_id, answer, is_correct)
         VALUES ($1, '{attempt}', '{}', '\"Tokyo\"', TRUE)",
        ids[0]
    ))
    .await;
    w.seed(&format!(
        "UPDATE m_cbt.cbt_exam_sessions SET status = 'CLOSED'
         WHERE id = '{session}' AND $1::uuid IS NOT NULL"
    ))
    .await;
    // Deleting it would also delete the student's answer.
    w.refused("PATCH", &first, question("x"), "CBT_QUESTION_ANSWERED")
        .await;
    w.refused("DELETE", &first, Value::Null, "CBT_QUESTION_ANSWERED")
        .await;
    w.ok("DELETE", &second, Value::Null).await;
    let left = w.ok("GET", &questions, Value::Null).await;
    assert_eq!(left.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_teaching_module_changes_only_as_a_draft() {
    let Some(w) = world().await else { return };
    let body = |title: &str| {
        json!({"study_group_id": w.class, "subject": "Matematika", "title": title,
               "content": {"tujuan": "Memahami pecahan"}})
    };
    let module = w.ok("POST", "/teaching_modules", body("Pecahan")).await;
    let path = format!("/teaching_modules/{}", module["id"].as_str().unwrap());
    let row = w.ok("PATCH", &path, body("Pecahan senilai")).await;
    assert_eq!(row["title"], "Pecahan senilai");
    assert_eq!(row["status"], "DRAFT");
    w.refused("PATCH", &path, body(" "), "TEACHING_MODULE_INVALID")
        .await;
    let (status, _) = w.call(&w.other, "PATCH", &path, body("x")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    w.ok("POST", &format!("{path}/submit"), json!({})).await;
    w.refused("PATCH", &path, body("x"), "TEACHING_MODULE_NOT_DRAFT")
        .await;
    w.ok("POST", &format!("{path}/approve"), json!({})).await;
    // Taking it back to draft drops the approval, so the change is reviewed again.
    let row = w.ok("POST", &format!("{path}/revise"), json!({})).await;
    assert_eq!(row["status"], "DRAFT");
    w.ok("PATCH", &path, body("Pecahan campuran")).await;
    w.refused(
        "POST",
        &format!("{path}/revise"),
        json!({}),
        "TEACHING_MODULE_TRANSITION_INVALID",
    )
    .await;
}

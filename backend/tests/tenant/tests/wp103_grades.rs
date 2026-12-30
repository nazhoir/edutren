//! (BR-GRD-01): remedial policies (HIGHEST/CAPPED_KKM/AVERAGE),
//! the original score trail in `grd_remedial_logs`, and CBT/LMS score sync to the gradebook.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::KeysetQuery;
use mod_academic::{
    CreateComponentRequest, GradeRuleInput, RemedialFilter, RemedialRow, SaveGradeRulesRequest,
    ScoreRequest,
};
use mod_elearning::submissions::{GradeSubmissionRequest, grade_submission};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, user_id: Uuid, role: &str, ctx: Option<ContextScopeType>) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: ctx,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some(role.to_string()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn tenant_for(scope_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope_id),
        bypass: false,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn exec(pool: &PgPool, sql: &str, binds: &[Uuid]) {
    let mut q = sqlx::query(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn person(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_persons (id, nik, full_name, birth_date)
         VALUES ($1, $2, 'Orang Uji', '2010-01-01')",
    )
    .bind(id)
    .bind(format!("P{}", &id.simple().to_string()[16..]))
    .execute(pool)
    .await
    .expect("orang uji");
    id
}

async fn user(pool: &PgPool, person_id: Option<Uuid>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
         VALUES ($1, $2, 'Penguji', 'x', $3)",
    )
    .bind(id)
    .bind(format!("wp103-{}@example.test", id.simple()))
    .bind(person_id)
    .execute(pool)
    .await
    .expect("pengguna uji");
    id
}

async fn student(pool: &PgPool, scope: Uuid, person_id: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
         VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2010-01-01', $4)",
    )
    .bind(id)
    .bind(scope)
    .bind(format!("N{}", &id.simple().to_string()[14..]))
    .bind(person_id)
    .execute(pool)
    .await
    .expect("siswa uji");
    id
}

struct World {
    scope: Uuid,
    group: Uuid,
    student: Uuid,
    student_user: Uuid,
    /// Account of the teacher who grades.
    admin: Uuid,
    teacher: Uuid,
    period: Uuid,
}

async fn world(pool: &PgPool) -> World {
    tenant::scope(bypass(), async {
        let scope = Uuid::now_v7();
        let person_a = person(pool).await;
        let student_id = student(pool, scope, person_a).await;
        let student_user = user(pool, Some(person_a)).await;
        let teacher_person = person(pool).await;
        let admin = user(pool, Some(teacher_person)).await;
        let teacher = Uuid::now_v7();
        exec(
            pool,
            "INSERT INTO m_employees.mod_employees
                 (id, scope_type, scope_id, nik, full_name, birth_date, person_id, base_salary_minor)
             VALUES ($1, 'INSTITUTION', $2, left($1::text, 16), 'Guru Uji', '1985-01-01', $3, 0)",
            &[teacher, scope, teacher_person],
        )
        .await;
        let period = Uuid::now_v7();
        let grade = Uuid::now_v7();
        let group = Uuid::now_v7();
        exec(
            pool,
            "INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ($1, 'INSTITUTION', $2, 'Uji', '2026-07-01', '2027-06-30')",
            &[period, scope],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'X')",
            &[grade, scope],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_study_groups
                (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'X-1', 'PRIMARY_HOMEROOM')",
            &[group, scope, period, grade],
        )
        .await;
        exec(
            pool,
            "INSERT INTO edu_study_group_memberships
                (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)",
            &[Uuid::now_v7(), scope, group, student_id, period],
        )
        .await;
        World {
            scope,
            group,
            student: student_id,
            student_user,
            admin,
            teacher,
            period,
        }
    })
    .await
}

/// The admin sets the rule, and the teacher of the subject adds an assessment under it.
async fn create_component(
    state: &AppState,
    w: &World,
    subject: &str,
    policy: &str,
    kktp: i16,
) -> Uuid {
    tenant::scope(bypass(), async {
        let subject_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO m_academic.edu_subjects (id, scope_type, scope_id, code, name, category)
             VALUES ($1, 'INSTITUTION', $2, $3, $3, 'UMUM')",
        )
        .bind(subject_id)
        .bind(w.scope)
        .bind(subject)
        .execute(&state.pool)
        .await
        .expect("mapel uji");
        exec(
            &state.pool,
            "INSERT INTO m_academic.edu_teaching_assignments
                 (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id, weekly_hours)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, 2)",
            &[Uuid::now_v7(), w.scope, w.period, w.teacher, subject_id, w.group],
        )
        .await;
    })
    .await;
    let _ = tenant::scope(
        tenant_for(w.scope),
        mod_academic::save_grade_rules(
            State(state.clone()),
            auth(w.scope, w.admin, "INSTITUTION_ADMIN", None),
            Json(SaveGradeRulesRequest {
                rules: vec![GradeRuleInput {
                    kind: "SUMATIF_LM".to_string(),
                    weight_pct: 60,
                    kktp: Some(kktp),
                    remedial_policy: Some(policy.to_string()),
                }],
            }),
        ),
    )
    .await
    .expect("aturan penilaian");
    let response = tenant::scope(
        tenant_for(w.scope),
        mod_academic::create_component(
            State(state.clone()),
            auth(w.scope, w.admin, "TEACHER", None),
            Json(CreateComponentRequest {
                assignment_id: None,
                study_group_id: Some(w.group),
                subject: Some(subject.to_string()),
                name: "UH".to_string(),
                kind: Some("SUMATIF_LM".to_string()),
                objective_code: None,
                assessed_on: None,
            }),
        ),
    )
    .await
    .expect("komponen nilai");
    response.0.data.id
}

async fn upsert_score(state: &AppState, w: &World, component: Uuid, score: f64) -> f64 {
    let admin = auth(w.scope, w.admin, "TEACHER", None);
    let response = tenant::scope(
        tenant_for(w.scope),
        mod_academic::upsert_score(
            State(state.clone()),
            admin,
            Path(component),
            Json(ScoreRequest {
                student_id: w.student,
                score,
                letter: None,
                narrative: None,
                status: None,
                mark: None,
            }),
        ),
    )
    .await
    .expect("upsert nilai");
    response.0.data.score
}

type LogRow = (f64, f64, f64, String, Option<Uuid>);

async fn score_logs(pool: &PgPool, score_id: Uuid) -> Vec<LogRow> {
    tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT raw_score::float8, previous_score::float8, new_score::float8,
                    source_type, source_id
             FROM grd_remedial_logs
             WHERE score_id = $1
             ORDER BY created_at, id",
        )
        .bind(score_id)
        .fetch_all(pool)
        .await
    })
    .await
    .expect("log remedial")
}

async fn score_id_for(pool: &PgPool, component: Uuid, student_id: Uuid) -> Uuid {
    tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT id FROM grd_scores WHERE component_id = $1 AND student_id = $2")
            .bind(component)
            .bind(student_id)
            .fetch_one(pool)
            .await
    })
    .await
    .expect("baris nilai")
}

async fn component_policy(pool: &PgPool, component: Uuid) -> String {
    tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT remedial_policy FROM grd_components WHERE id = $1")
            .bind(component)
            .fetch_one(pool)
            .await
    })
    .await
    .expect("kebijakan komponen")
}

async fn stored_score(pool: &PgPool, score_id: Uuid) -> f64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT score::float8 FROM grd_scores WHERE id = $1")
            .bind(score_id)
            .fetch_one(pool)
            .await
    })
    .await
    .expect("nilai tersimpan")
}

/// The three remedial policies produce the correct final score and the original scores
/// of all attempts stay stored in `grd_remedial_logs`.
#[tokio::test]
async fn kebijakan_remedial_dan_jejak_nilai_asli() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;

    let highest = create_component(&state, &w, "MTK", "HIGHEST_SCORE", 75).await;
    assert_eq!(upsert_score(&state, &w, highest, 60.0).await, 60.0);
    assert_eq!(upsert_score(&state, &w, highest, 80.0).await, 80.0);
    assert_eq!(upsert_score(&state, &w, highest, 70.0).await, 80.0);
    // Resending the same score is not a new attempt.
    assert_eq!(upsert_score(&state, &w, highest, 70.0).await, 80.0);
    let stored_policy = component_policy(&pool, highest).await;
    assert_eq!(stored_policy, "HIGHEST");
    let logs = score_logs(&pool, score_id_for(&pool, highest, w.student).await).await;
    let raw: Vec<f64> = logs.iter().map(|row| row.0).collect();
    assert_eq!(raw, vec![60.0, 80.0, 70.0]);
    assert!(logs.iter().all(|row| row.3 == "MANUAL"));

    let capped = create_component(&state, &w, "IPA", "CAPPED_AT_KKM", 75).await;
    assert_eq!(upsert_score(&state, &w, capped, 60.0).await, 60.0);
    assert_eq!(upsert_score(&state, &w, capped, 90.0).await, 75.0);
    assert_eq!(upsert_score(&state, &w, capped, 70.0).await, 75.0);
    let stored_policy = component_policy(&pool, capped).await;
    assert_eq!(stored_policy, "CAPPED_KKM");
    let logs = score_logs(&pool, score_id_for(&pool, capped, w.student).await).await;
    let raw: Vec<f64> = logs.iter().map(|row| row.0).collect();
    assert_eq!(raw, vec![60.0, 90.0, 70.0]);
    assert_eq!(logs.last().unwrap().2, 75.0);

    let average = create_component(&state, &w, "BING", "AVERAGE", 75).await;
    assert_eq!(upsert_score(&state, &w, average, 60.0).await, 60.0);
    assert_eq!(upsert_score(&state, &w, average, 80.0).await, 70.0);
    assert_eq!(upsert_score(&state, &w, average, 70.0).await, 70.0);
    let logs = score_logs(&pool, score_id_for(&pool, average, w.student).await).await;
    let raw: Vec<f64> = logs.iter().map(|row| row.0).collect();
    assert_eq!(raw, vec![60.0, 80.0, 70.0]);
}

/// Teachers read the remedial history; the first mark is not a remedial. Marks are not for the
/// office (K-82).
#[tokio::test]
async fn teachers_read_the_remedial_history() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let component = create_component(&state, &w, "MTK", "CAPPED_KKM", 75).await;
    let once = create_component(&state, &w, "IPS", "HIGHEST", 75).await;
    upsert_score(&state, &w, once, 90.0).await;
    for score in [60.0, 70.0, 90.0] {
        upsert_score(&state, &w, component, score).await;
    }
    let read = async |role: &str, score_id: Option<Uuid>, cursor: Option<Uuid>| {
        let page = KeysetQuery {
            cursor,
            limit: Some(1),
        };
        let filter = RemedialFilter {
            score_id,
            student_id: Some(w.student),
        };
        let caller = auth(w.scope, w.admin, role, None);
        let rows = mod_academic::list_remedial_logs(
            State(state.clone()),
            caller,
            Query(filter),
            Query(page),
        );
        tenant::scope(tenant_for(w.scope), rows)
            .await
            .map(|reply| reply.0.data)
    };
    let seen = |rows: &[RemedialRow]| -> Vec<(f64, f64, f64)> {
        rows.iter()
            .map(|row| (row.previous_score, row.raw_score, row.new_score))
            .collect()
    };
    let last = read("TEACHER", None, None).await.expect("guru membaca");
    assert_eq!(seen(&last), [(70.0, 90.0, 75.0)]);
    assert_eq!(
        (last[0].component_id, last[0].student_id),
        (component, w.student)
    );
    let before = read("TEACHER", None, Some(last[0].id)).await.unwrap();
    assert_eq!(seen(&before), [(60.0, 70.0, 70.0)]);
    let first = read("TEACHER", None, Some(before[0].id)).await.unwrap();
    assert!(first.is_empty(), "nilai pertama bukan remedial");
    let other = score_id_for(&pool, once, w.student).await;
    let other = read("TEACHER", Some(other), None).await.unwrap();
    assert!(other.is_empty());
    assert!(read("STAFF", None, None).await.is_err());
}

/// CBT results already graded automatically flow into the subject+class gradebook;
/// later manual remedials are still computed with the component policy.
#[tokio::test]
async fn nilai_cbt_mengalir_ke_buku_nilai() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let component = create_component(&state, &w, "FISIKA", "CAPPED_AT_KKM", 75).await;

    let bank = Uuid::now_v7();
    let q1 = Uuid::now_v7();
    let q2 = Uuid::now_v7();
    let exam = Uuid::now_v7();
    let session = Uuid::now_v7();
    tenant::scope(bypass(), async {
        exec(
            &pool,
            "INSERT INTO cbt_question_banks (id, scope_type, scope_id, name, subject)
             VALUES ($1, 'INSTITUTION', $2, 'Bank Fisika', 'FISIKA')",
            &[bank, w.scope],
        )
        .await;
        sqlx::query(
            "INSERT INTO cbt_questions (id, scope_type, scope_id, bank_id, question_type, prompt, options, answer_key)
             VALUES ($1, 'INSTITUTION', $3, $4, 'SINGLE_CHOICE', 'Satu?', '[\"A\",\"B\"]', '{\"correct\":\"B\"}'),
                    ($2, 'INSTITUTION', $3, $4, 'MULTIPLE_CHOICE', 'Banyak?', '[\"A\",\"B\",\"C\"]', '{\"correct\":[\"A\",\"C\"]}')",
        )
        .bind(q1)
        .bind(q2)
        .bind(w.scope)
        .bind(bank)
        .execute(&pool)
        .await
        .expect("soal uji");
        exec(
            &pool,
            "INSERT INTO cbt_exams (id, scope_type, scope_id, bank_id, title, starts_at, ends_at, duration_minutes, token)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Ujian Fisika', NOW(), NOW() + interval '2 hour', 60, 'TKN')",
            &[exam, w.scope, bank],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO cbt_exam_sessions (id, scope_type, scope_id, exam_id, study_group_id, status)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'OPEN')",
            &[session, w.scope, exam, w.group],
        )
        .await;
    })
    .await;

    let student = auth(
        w.scope,
        w.student_user,
        "STUDENT",
        Some(ContextScopeType::Student),
    );
    let started = tenant::scope(
        tenant_for(w.scope),
        mod_cbt::start_attempt(
            State(state.clone()),
            student.clone(),
            Path(session),
            Json(serde_json::from_value(serde_json::json!({ "token": "tkn" })).unwrap()),
        ),
    )
    .await
    .expect("mulai CBT");
    let attempt = started.0.data.id;
    let submitted = tenant::scope(
        tenant_for(w.scope),
        mod_cbt::submit_attempt(
            State(state.clone()),
            student,
            Path(attempt),
            Json(
                serde_json::from_value(json!({
                    "answers": [
                        { "question_id": q1, "answer": "B" },
                        { "question_id": q2, "answer": ["A"] }
                    ]
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("kirim CBT");
    assert_eq!(submitted.0.data.score, Some(50.0));

    let score_id = score_id_for(&pool, component, w.student).await;
    let stored = stored_score(&pool, score_id).await;
    assert_eq!(stored, 50.0);
    let logs = score_logs(&pool, score_id).await;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].0, 50.0);
    assert_eq!(logs[0].3, "CBT");
    assert_eq!(logs[0].4, Some(attempt));

    // A manual remedial of 90 with the CAPPED_AT_KKM policy ends at 75.
    assert_eq!(upsert_score(&state, &w, component, 90.0).await, 75.0);
    let logs = score_logs(&pool, score_id).await;
    let raw: Vec<f64> = logs.iter().map(|row| row.0).collect();
    assert_eq!(raw, vec![50.0, 90.0]);
    assert_eq!(logs[1].3, "MANUAL");
}

/// LMS assignment scores are normalized to 0-100 and flow into the score component;
/// regrading the same source does not duplicate attempts.
#[tokio::test]
async fn nilai_lms_mengalir_ke_buku_nilai() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let component = create_component(&state, &w, "SEJARAH", "AVERAGE", 75).await;

    let course = Uuid::now_v7();
    let assignment = Uuid::now_v7();
    let submission = Uuid::now_v7();
    tenant::scope(bypass(), async {
        exec(
            &pool,
            "INSERT INTO lms_courses (id, scope_type, scope_id, study_group_id, subject, title)
             VALUES ($1, 'INSTITUTION', $2, $3, 'SEJARAH', 'Sejarah')",
            &[course, w.scope, w.group],
        )
        .await;
        sqlx::query(
            "INSERT INTO lms_assignments (id, scope_type, scope_id, course_id, title, max_score)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Tugas 1', 50)",
        )
        .bind(assignment)
        .bind(w.scope)
        .bind(course)
        .execute(&pool)
        .await
        .expect("tugas uji");
        sqlx::query(
            "INSERT INTO lms_submissions
                (id, scope_type, scope_id, assignment_id, student_id, status, submitted_at)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'SUBMITTED', NOW())",
        )
        .bind(submission)
        .bind(w.scope)
        .bind(assignment)
        .bind(w.student)
        .execute(&pool)
        .await
        .expect("pengumpulan uji");
    })
    .await;

    let admin = auth(w.scope, w.admin, "INSTITUTION_ADMIN", None);
    let graded = tenant::scope(
        tenant_for(w.scope),
        grade_submission(
            State(state.clone()),
            admin.clone(),
            Path(submission),
            Json(GradeSubmissionRequest {
                score: 40.0,
                feedback: Some("Bagus".to_string()),
            }),
        ),
    )
    .await
    .expect("nilai tugas LMS");
    assert_eq!(graded.0.data.score, Some(40.0));

    let score_id = score_id_for(&pool, component, w.student).await;
    let stored = stored_score(&pool, score_id).await;
    assert_eq!(stored, 80.0);
    let logs = score_logs(&pool, score_id).await;
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].0, 80.0);
    assert_eq!(logs[0].3, "LMS");
    assert_eq!(logs[0].4, Some(submission));

    // Regrading with the same score is idempotent.
    let _ = tenant::scope(
        tenant_for(w.scope),
        grade_submission(
            State(state.clone()),
            admin,
            Path(submission),
            Json(GradeSubmissionRequest {
                score: 40.0,
                feedback: Some("Bagus".to_string()),
            }),
        ),
    )
    .await
    .expect("nilai ulang tugas LMS");
    assert_eq!(score_logs(&pool, score_id).await.len(), 1);
}

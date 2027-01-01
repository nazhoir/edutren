//! Server-graded CBT, identity-bound E-Vote, and
//! BK case confidentiality (K-19) tested through the real handlers.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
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

fn err_code<T>(result: &Result<T, AppError>) -> String {
    match result {
        Ok(_) => "OK".to_string(),
        Err(err) => format!("{err:?}"),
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
    .bind(format!("uji-{}@example.test", id.simple()))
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
    student_a: Uuid,
    student_b: Uuid,
    user_a: Uuid,
    user_b: Uuid,
    guardian_a: Uuid,
    teacher: Uuid,
    group: Uuid,
}

/// Two students in one home class; the guardian is only linked to student A; the homeroom teacher is an employee.
async fn world(pool: &PgPool) -> World {
    tenant::scope(bypass(), async {
        let scope = Uuid::now_v7();
        let person_a = person(pool).await;
        let person_b = person(pool).await;
        let person_g = person(pool).await;
        let person_t = person(pool).await;
        let student_a = student(pool, scope, person_a).await;
        let student_b = student(pool, scope, person_b).await;
        let user_a = user(pool, Some(person_a)).await;
        let user_b = user(pool, Some(person_b)).await;
        let guardian_a = user(pool, Some(person_g)).await;
        let teacher = user(pool, Some(person_t)).await;
        exec(
            pool,
            "INSERT INTO core_guardianships (guardian_person_id, student_person_id) VALUES ($1, $2)",
            &[person_g, person_a],
        )
        .await;
        let employee = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Wali Kelas', '1990-01-01', $4)",
        )
        .bind(employee)
        .bind(scope)
        .bind(format!("E{}", &employee.simple().to_string()[14..]))
        .bind(person_t)
        .execute(pool)
        .await
        .expect("pegawai uji");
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
                (id, scope_type, scope_id, period_id, grade_level_id, name, group_type, homeroom_employee_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'X-1', 'PRIMARY_HOMEROOM', $5)",
            &[group, scope, period, grade, employee],
        )
        .await;
        for s in [student_a, student_b] {
            exec(
                pool,
                "INSERT INTO edu_study_group_memberships
                    (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)",
                &[Uuid::now_v7(), scope, group, s, period],
            )
            .await;
        }
        World {
            scope,
            student_a,
            student_b,
            user_a,
            user_b,
            guardian_a,
            teacher,
            group,
        }
    })
    .await
}

/// The answer key never reaches the student, client scores are ignored, and
/// a student cannot act on another student's attempt.
#[tokio::test]
async fn cbt_dinilai_server_dan_terikat_identitas() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let (bank, q1, q2, session) = tenant::scope(bypass(), async {
        let bank = Uuid::now_v7();
        let q1 = Uuid::now_v7();
        let q2 = Uuid::now_v7();
        let exam = Uuid::now_v7();
        let session = Uuid::now_v7();
        exec(
            &pool,
            "INSERT INTO cbt_question_banks (id, scope_type, scope_id, name, subject)
             VALUES ($1, 'INSTITUTION', $2, 'Bank Uji', 'IPA')",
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
             VALUES ($1, 'INSTITUTION', $2, $3, 'Ujian', NOW(), NOW() + interval '2 hour', 60, 'TKN')",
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
        (bank, q1, q2, session)
    })
    .await;

    let student_a = auth(
        w.scope,
        w.user_a,
        "STUDENT",
        Some(ContextScopeType::Student),
    );
    let student_b = auth(
        w.scope,
        w.user_b,
        "STUDENT",
        Some(ContextScopeType::Student),
    );
    let t = tenant_for(w.scope);

    // The author endpoint (with answer_key) rejects a student token.
    let staff_list = tenant::scope(
        t,
        mod_cbt::list_questions(
            State(state.clone()),
            student_a.clone(),
            Path(bank),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await;
    assert!(
        err_code(&staff_list).contains("ROLE_NOT_ALLOWED"),
        "{}",
        err_code(&staff_list)
    );

    // Student A starts; identity from the token.
    let started = tenant::scope(
        t,
        mod_cbt::start_attempt(
            State(state.clone()),
            student_a.clone(),
            Path(session),
            Json(serde_json::from_value(serde_json::json!({ "token": "tkn" })).unwrap()),
        ),
    )
    .await
    .expect("mulai percobaan A");
    let attempt = started.0.data.id;
    assert_eq!(started.0.data.student_id, w.student_a);

    // Participant questions without answer_key.
    let questions = tenant::scope(
        t,
        mod_cbt::participant_questions(
            State(state.clone()),
            student_a.clone(),
            Path(session),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("soal peserta");
    let body = serde_json::to_string(&questions.0.data).unwrap();
    assert_eq!(questions.0.data.len(), 2);
    assert!(
        !body.contains("answer_key") && !body.contains("correct"),
        "{body}"
    );

    // Student B (not started) may not submit/mark A's attempt.
    let foreign_submit = tenant::scope(
        t,
        mod_cbt::submit_attempt(
            State(state.clone()),
            student_b.clone(),
            Path(attempt),
            Json(serde_json::from_value(json!({ "answers": [] })).unwrap()),
        ),
    )
    .await;
    assert!(
        err_code(&foreign_submit).contains("CBT_ATTEMPT_NOT_FOUND"),
        "{}",
        err_code(&foreign_submit)
    );
    let foreign_event = tenant::scope(
        t,
        mod_cbt::log_anti_cheat(
            State(state.clone()),
            student_b.clone(),
            Path(attempt),
            Json(serde_json::from_value(json!({ "event_type": "TAB_SWITCH" })).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&foreign_event).contains("CBT_ATTEMPT_NOT_FOUND"));
    // Student B does not see questions without an attempt of their own.
    let b_questions = tenant::scope(
        t,
        mod_cbt::participant_questions(
            State(state.clone()),
            student_b.clone(),
            Path(session),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&b_questions).contains("CBT_ATTEMPT_NOT_OPEN"));

    // A score of 100 from the client is ignored: one right, one wrong = 50.
    let submitted = tenant::scope(
        t,
        mod_cbt::submit_attempt(
            State(state.clone()),
            student_a.clone(),
            Path(attempt),
            Json(
                serde_json::from_value(json!({
                    "score": 100,
                    "answers": [
                        { "question_id": q1, "answer": "b" },
                        { "question_id": q2, "answer": ["A"] }
                    ]
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("kirim jawaban A");
    assert_eq!(submitted.0.data.score, Some(50.0));
    assert_eq!(submitted.0.data.status, "GRADED");

    let stored: i64 = tenant::scope(
        t,
        sqlx::query_scalar("SELECT count(*) FROM cbt_attempt_answers WHERE attempt_id = $1")
            .bind(attempt)
            .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(stored, 2);

    let again = tenant::scope(
        t,
        mod_cbt::submit_attempt(
            State(state.clone()),
            student_a.clone(),
            Path(attempt),
            Json(serde_json::from_value(json!({ "answers": [] })).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&again).contains("CBT_ATTEMPT_NOT_OPEN"));
}

/// Student A cannot vote on B's behalf; results are sealed while OPEN.
#[tokio::test]
async fn evote_terikat_token_dan_hasil_tersegel() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let (election, candidate) = (Uuid::now_v7(), Uuid::now_v7());
    tenant::scope(bypass(), async {
        exec(
            &pool,
            "INSERT INTO saf_evote_elections (id, scope_type, scope_id, title, starts_at, ends_at, status)
             VALUES ($1, 'INSTITUTION', $2, 'OSIS', NOW(), NOW() + interval '1 day', 'OPEN')",
            &[election, w.scope],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO m_evote.saf_evote_candidates (id, scope_type, scope_id, election_id, position, name)
             VALUES ($1, 'INSTITUTION', $2, $3, 1, 'Dewi')",
            &[candidate, w.scope, election],
        )
        .await;
        for s in [w.student_a, w.student_b] {
            exec(
                &pool,
                "INSERT INTO saf_evote_voter_roll (id, scope_type, scope_id, election_id, student_id)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4)",
                &[Uuid::now_v7(), w.scope, election, s],
            )
            .await;
        }
    })
    .await;
    let t = tenant_for(w.scope);
    let admin = auth(w.scope, w.teacher, "INSTITUTION_ADMIN", None);
    let student_a = auth(
        w.scope,
        w.user_a,
        "STUDENT",
        Some(ContextScopeType::Student),
    );

    let sealed = tenant::scope(
        t,
        mod_evote::results(State(state.clone()), admin.clone(), Path(election)),
    )
    .await;
    assert!(
        err_code(&sealed).contains("EVT_RESULTS_SEALED"),
        "{}",
        err_code(&sealed)
    );

    // A staff context cannot vote.
    let staff_vote = tenant::scope(
        t,
        mod_evote::cast_ballot(
            State(state.clone()),
            admin.clone(),
            Path(election),
            Json(serde_json::from_value(json!({ "candidate_ref": candidate })).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&staff_vote).contains("STUDENT_CONTEXT_REQUIRED"));

    // A names B's student_id in the body: still recorded as A.
    let _ = tenant::scope(
        t,
        mod_evote::cast_ballot(
            State(state.clone()),
            student_a.clone(),
            Path(election),
            Json(
                serde_json::from_value(
                    json!({ "student_id": w.student_b, "candidate_ref": candidate }),
                )
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("suara A");
    let voted: Vec<(Uuid, bool)> = tenant::scope(
        t,
        sqlx::query_as(
            "SELECT student_id, has_voted FROM saf_evote_voter_roll WHERE election_id = $1",
        )
        .bind(election)
        .fetch_all(&pool),
    )
    .await
    .unwrap();
    for (sid, has_voted) in voted {
        assert_eq!(has_voted, sid == w.student_a, "hanya A yang tertandai");
    }
    let twice = tenant::scope(
        t,
        mod_evote::cast_ballot(
            State(state.clone()),
            student_a.clone(),
            Path(election),
            Json(serde_json::from_value(json!({ "candidate_ref": candidate })).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&twice).contains("EVT_ALREADY_VOTED"));

    // Ballots carry no precise time: UUIDv4 and cast_at at midnight.
    let (ballot_id, midnight): (Uuid, bool) = tenant::scope(
        t,
        sqlx::query_as(
            "SELECT id, cast_at = date_trunc('day', cast_at) FROM saf_evote_ballots WHERE election_id = $1",
        )
        .bind(election)
        .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(ballot_id.get_version_num(), 4);
    assert!(midnight);

    tenant::scope(
        bypass(),
        sqlx::query("UPDATE saf_evote_elections SET status = 'CLOSED' WHERE id = $1")
            .bind(election)
            .execute(&pool),
    )
    .await
    .unwrap();
    let opened = tenant::scope(
        t,
        mod_evote::results(State(state.clone()), admin.clone(), Path(election)),
    )
    .await
    .expect("hasil setelah tutup");
    assert_eq!(opened.0.data.len(), 1);
    assert_eq!(opened.0.data[0].votes, 1);
}

/// K-19: subject teachers are rejected, counselors only see their cases, guardians only the notes
/// shared for their child, homeroom teachers only the status, and reads are audited.
#[tokio::test]
async fn kasus_bk_hanya_untuk_yang_berhak() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let w = world(&pool).await;
    let (counselor_a, counselor_b, coordinator) = tenant::scope(bypass(), async {
        (
            user(&pool, None).await,
            user(&pool, None).await,
            user(&pool, None).await,
        )
    })
    .await;
    let t = tenant_for(w.scope);
    let bk_a = auth(w.scope, counselor_a, "GURU_BK", None);
    let bk_b = auth(w.scope, counselor_b, "GURU_BK", None);
    let coord = auth(w.scope, coordinator, "KOORDINATOR_BK", None);
    let teacher = auth(w.scope, w.teacher, "TEACHER", None);
    let guardian = auth(
        w.scope,
        w.guardian_a,
        "GUARDIAN",
        Some(ContextScopeType::Guardian),
    );

    let mut cases = Vec::new();
    for (sid, shared) in [
        (w.student_a, true),
        (w.student_a, false),
        (w.student_b, true),
    ] {
        let created = tenant::scope(
            t,
            mod_counseling::create_case(
                State(state.clone()),
                bk_a.clone(),
                Json(
                    serde_json::from_value(json!({
                        "student_id": sid,
                        "summary": "Ringkasan rahasia",
                        "share_with_guardian": shared
                    }))
                    .unwrap(),
                ),
            ),
        )
        .await
        .expect("buat kasus");
        assert_eq!(created.0.data.counselor_user_id, Some(counselor_a));
        cases.push(created.0.data.id);
    }

    // Subject teacher rejected.
    let denied = tenant::scope(
        t,
        mod_counseling::list_cases(
            State(state.clone()),
            teacher.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await;
    assert!(
        err_code(&denied).contains("PERMISSION_DENIED"),
        "{}",
        err_code(&denied)
    );

    // Another counselor does not see cases that are not theirs.
    let other = tenant::scope(
        t,
        mod_counseling::list_cases(
            State(state.clone()),
            bk_b.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar konselor B");
    assert!(other.0.data.is_empty());
    let other_detail = tenant::scope(
        t,
        mod_counseling::get_case(State(state.clone()), bk_b.clone(), Path(cases[0])),
    )
    .await;
    assert!(err_code(&other_detail).contains("BK_CASE_NOT_FOUND"));
    // Counselor B cannot grant themselves access.
    let self_grant = tenant::scope(
        t,
        mod_counseling::grant_case_access(
            State(state.clone()),
            bk_b.clone(),
            Path(cases[0]),
            Json(serde_json::from_value(json!({ "user_id": counselor_b })).unwrap()),
        ),
    )
    .await;
    assert!(err_code(&self_grant).contains("BK_NOT_CASE_COUNSELOR"));
    // After the responsible counselor grants access, the case is readable.
    let _ = tenant::scope(
        t,
        mod_counseling::grant_case_access(
            State(state.clone()),
            bk_a.clone(),
            Path(cases[0]),
            Json(serde_json::from_value(json!({ "user_id": counselor_b })).unwrap()),
        ),
    )
    .await
    .expect("beri akses");
    let granted = tenant::scope(
        t,
        mod_counseling::get_case(State(state.clone()), bk_b.clone(), Path(cases[0])),
    )
    .await
    .expect("detail setelah akses");
    assert_eq!(granted.0.data.id, cases[0]);

    // The coordinator sees all cases.
    let all = tenant::scope(
        t,
        mod_counseling::list_cases(
            State(state.clone()),
            coord.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("daftar koordinator");
    assert_eq!(all.0.data.len(), 3);

    // Guardian: only cases shared for their child (A), not B's.
    let shared = tenant::scope(
        t,
        mod_counseling::portal_cases(
            State(state.clone()),
            guardian.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("portal wali");
    let ids: Vec<Uuid> = shared.0.data.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![cases[0]]);

    // Homeroom teacher: referral status of their class's students without summaries.
    let homeroom = tenant::scope(
        t,
        mod_counseling::homeroom_cases(
            State(state.clone()),
            teacher.clone(),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        ),
    )
    .await
    .expect("wali kelas");
    assert_eq!(homeroom.0.data.len(), 3);
    let body = serde_json::to_string(&homeroom.0.data).unwrap();
    assert!(!body.contains("Ringkasan rahasia") && !body.contains("summary"));

    // Every detail read is recorded in the audit log.
    let audited: i64 = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM core_audit_logs
             WHERE action = 'BK_CASE_READ' AND actor_user_id = $1 AND entity_id = $2",
        )
        .bind(counselor_b)
        .bind(cases[0])
        .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

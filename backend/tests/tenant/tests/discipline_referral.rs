//! Violation Points (`discipline`) are linked to BK (`counseling`) through the outbox:
//! referral only when BK is active, one record is referred once, and a worker that
//! receives the event twice still creates one BK session.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::{AppError, DISCIPLINE_REFERRAL_TARGET, DisciplineReferral};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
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

fn err_text<T>(result: &Result<T, AppError>) -> String {
    match result {
        Ok(_) => "OK".to_string(),
        Err(err) => format!("{err:?}"),
    }
}

/// A new `AppState`: the module registry cache is empty, so changes to active modules
/// are read immediately.
fn fresh_state(pool: &PgPool) -> AppState {
    AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    )
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

async fn enable(pool: &PgPool, scope: Uuid, module: &str) {
    sqlx::query(
        "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code)
         VALUES ($1, 'INSTITUTION', $2, $3)",
    )
    .bind(Uuid::now_v7())
    .bind(scope)
    .bind(module)
    .execute(pool)
    .await
    .expect("modul aktif");
}

/// Test institution with one student and one admin user.
async fn world(pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    tenant::scope(bypass(), async {
        let scope = Uuid::now_v7();
        let person = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             VALUES ($1, $2, 'Siswa Rujukan', '2010-01-01')",
        )
        .bind(person)
        .bind(format!("P{}", &person.simple().to_string()[16..]))
        .execute(pool)
        .await
        .expect("orang uji");
        let student = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Rujukan', '2010-01-01', $4)",
        )
        .bind(student)
        .bind(scope)
        .bind(format!("N{}", &student.simple().to_string()[14..]))
        .bind(person)
        .execute(pool)
        .await
        .expect("siswa uji");
        let user = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Kesiswaan', 'x')",
        )
        .bind(user)
        .bind(format!("uji-{}@example.test", user.simple()))
        .execute(pool)
        .await
        .expect("pengguna uji");
        enable(pool, scope, "students").await;
        enable(pool, scope, "discipline").await;
        (scope, student, user)
    })
    .await
}

#[tokio::test]
async fn poin_dirujuk_ke_bk_sekali_dan_menjadi_satu_sesi() {
    let Some(pool) = setup().await else {
        return;
    };
    let (scope, student, user) = world(&pool).await;
    let t = tenant_for(scope);
    let admin = auth(scope, user);
    let state = fresh_state(&pool);

    let created = tenant::scope(
        t,
        mod_discipline::create_points(
            State(state.clone()),
            admin.clone(),
            Json(
                serde_json::from_value(json!({
                    "student_id": student,
                    "points": 25,
                    "category": "Terlambat",
                    "note": "Terlambat tiga kali sepekan",
                    "recorded_on": "2026-12-14"
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("catat poin")
    .0
    .data;
    assert_eq!(created.status, "OPEN");
    assert!(created.referred_at.is_none());

    // BK not active yet: the referral is rejected and the record does not change.
    let refused = tenant::scope(
        t,
        mod_discipline::refer_point(State(state.clone()), admin.clone(), Path(created.id)),
    )
    .await;
    assert!(
        err_text(&refused).contains("SAF_COUNSELING_DISABLED"),
        "{}",
        err_text(&refused)
    );

    tenant::scope(bypass(), enable(&pool, scope, "counseling")).await;
    let state = fresh_state(&pool);

    let referred = tenant::scope(
        t,
        mod_discipline::refer_point(State(state.clone()), admin.clone(), Path(created.id)),
    )
    .await
    .expect("rujuk ke BK")
    .0
    .data;
    assert_eq!(referred.status, "PROCESSED");
    assert!(referred.referred_at.is_some());

    let again = tenant::scope(
        t,
        mod_discipline::refer_point(State(state.clone()), admin.clone(), Path(created.id)),
    )
    .await;
    assert!(
        err_text(&again).contains("SAF_POINT_ALREADY_REFERRED"),
        "{}",
        err_text(&again)
    );

    // Another institution cannot refer this record.
    let other = auth(Uuid::now_v7(), user);
    let foreign = tenant::scope(
        tenant_for(other.institution_id.unwrap()),
        mod_discipline::refer_point(State(state.clone()), other, Path(created.id)),
    )
    .await;
    assert!(foreign.is_err(), "catatan lembaga lain tidak boleh dirujuk");

    // The event waits in the outbox for BK; the worker receives it twice.
    let payload: serde_json::Value = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT payload FROM core_integration_outbox
             WHERE target = $1 AND idempotency_key = $2",
        )
        .bind(DISCIPLINE_REFERRAL_TARGET)
        .bind(format!("discipline.point.referred.v1:{}", created.id))
        .fetch_one(&pool)
        .await
        .expect("event rujukan di outbox")
    })
    .await;
    let referral: DisciplineReferral = serde_json::from_value(payload).expect("amplop rujukan");
    assert_eq!(referral.student_id, student);
    assert_eq!(referral.points, 25);

    let worker = AuthContext::system(referral.referred_by, None, Some(scope));
    for expected in [true, false] {
        let created_session = tenant::scope(
            t,
            mod_counseling::apply_discipline_referral(&state, &worker, &referral),
        )
        .await
        .expect("konsumen BK");
        assert_eq!(created_session, expected);
    }

    let sessions: Vec<(String, Option<Uuid>, Option<String>)> = tenant::scope(bypass(), async {
        sqlx::query_as(
            "SELECT trigger_source, source_ref, notes FROM m_counseling.bk_sessions
                 WHERE scope_id = $1 AND student_id = $2",
        )
        .bind(scope)
        .bind(student)
        .fetch_all(&pool)
        .await
        .expect("sesi BK")
    })
    .await;
    assert_eq!(sessions.len(), 1, "satu rujukan menjadi satu sesi");
    assert_eq!(sessions[0].0, "DISCIPLINE_ALERT");
    assert_eq!(sessions[0].1, Some(created.id));
    assert!(sessions[0].2.as_deref().unwrap_or("").contains("Terlambat"));

    // BK is disabled after the referral is queued: the worker rejects it so the outbox
    // retries, instead of marking the event done without a session.
    tenant::scope(bypass(), async {
        sqlx::query(
            "UPDATE core_workspace_modules SET is_enabled = FALSE
             WHERE scope_id = $1 AND module_code = 'counseling'",
        )
        .bind(scope)
        .execute(&pool)
        .await
        .expect("nonaktifkan BK");
    })
    .await;
    let state = fresh_state(&pool);
    let pending = tenant::scope(
        t,
        mod_counseling::apply_discipline_referral(&state, &worker, &referral),
    )
    .await;
    assert!(
        err_text(&pending).contains("BK_MODULE_DISABLED"),
        "{}",
        err_text(&pending)
    );
}

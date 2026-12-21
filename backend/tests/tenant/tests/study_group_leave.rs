//! Test: removing a student from a class (`DELETE /academic/study-groups/{id}/members/{student_id}`)
//! requires the academic write permission and runs in a tenant transaction.
//!
//! Previously the `leave_group` handler did not check permissions, so any user
//! signed in to the workspace could remove students from classes.
//!
//! The tests use a real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use axum::extract::{Path, State};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::permissions::Permission;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, permissions: Option<Vec<String>>) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope_id),
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("ADMIN".to_string()),
        permissions,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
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
        eprintln!("uji keluar rombel dilewati: DATABASE_URL tidak di-set");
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

/// Period, grade level, class, one student, and that student's class membership.
async fn seed(pool: &PgPool, scope: Uuid) -> (Uuid, Uuid) {
    tenant::scope(bypass(), async {
        let period = Uuid::now_v7();
        let grade = Uuid::now_v7();
        let group = Uuid::now_v7();
        let student = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ($1, 'INSTITUTION', $2, $3, '2026-07-13', '2026-12-31')",
        )
        .bind(period)
        .bind(scope)
        .bind(format!("Periode Uji {scope}"))
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'X')",
        )
        .bind(grade)
        .bind(scope)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO edu_study_groups (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'X-1', 'ELECTIVE_MOVING_CLASS')",
        )
        .bind(group)
        .bind(scope)
        .bind(period)
        .bind(grade)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, nis, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'Siswa Uji', '2010-01-01')",
        )
        .bind(student)
        .bind(scope)
        .bind(format!("NIK-{}", &scope.to_string()[..8]))
        .bind(format!("NIS-{}", &scope.to_string()[..8]))
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO edu_study_group_memberships (id, scope_type, scope_id, study_group_id, student_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(group)
        .bind(student)
        .execute(pool)
        .await
        .unwrap();
        (group, student)
    })
    .await
}

async fn membership_count(pool: &PgPool, group: Uuid) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT count(*) FROM edu_study_group_memberships WHERE study_group_id = $1",
        )
        .bind(group)
        .fetch_one(pool)
        .await
        .unwrap()
    })
    .await
}

async fn cleanup(pool: &PgPool, scope: Uuid) {
    tenant::scope(bypass(), async {
        for table in [
            "edu_study_group_memberships",
            "mod_students",
            "edu_study_groups",
            "edu_grade_levels",
            "edu_academic_periods",
        ] {
            let sql = format!("DELETE FROM {table} WHERE scope_id = $1");
            let _ = sqlx::query(&sql).bind(scope).execute(pool).await;
        }
    })
    .await;
}

#[tokio::test]
async fn keluar_rombel_butuh_izin_tulis_akademik() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (group, student) = seed(&pool, scope).await;

    // Only the academic read permission: rejected and the membership stays.
    let read_only = auth(
        scope,
        Some(vec![Permission::AcademicRead.as_str().to_string()]),
    );
    let denied =
        mod_academic::leave_group(State(state.clone()), read_only, Path((group, student))).await;
    let err = denied.expect_err("tanpa izin tulis harus ditolak");
    assert!(
        format!("{err:?}").contains("PERMISSION_DENIED"),
        "galat tak terduga: {err:?}"
    );
    assert_eq!(membership_count(&pool, group).await, 1);

    // With the academic write permission: the student leaves the class.
    let writer = auth(
        scope,
        Some(vec![Permission::AcademicWrite.as_str().to_string()]),
    );
    let _removed = mod_academic::leave_group(State(state.clone()), writer, Path((group, student)))
        .await
        .expect("izin tulis akademik boleh mengeluarkan siswa");
    assert_eq!(membership_count(&pool, group).await, 0);

    cleanup(&pool, scope).await;
}

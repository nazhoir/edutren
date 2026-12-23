//! Tests Case 1 (1 subject, 2 teachers with the students split within 1 class) &
//! Case 2 (alternating schedules / flexible cycles).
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
use mod_academic::{
    CreateScheduleRequest, CreateTeachingAssignmentRequest, ScheduleFilter,
    SetTeachingGroupMembersRequest,
};
use sqlx::PgPool;
use sqlx::types::chrono::NaiveDate;
use uuid::Uuid;

fn auth(scope_id: Uuid) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope_id),
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("ADMIN".to_string()),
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
        eprintln!("uji jadwal fleksibel dilewati: DATABASE_URL tidak di-set");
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

async fn seed_academic(pool: &PgPool, scope: Uuid) -> (Uuid, Uuid, Uuid, [Uuid; 2], [Uuid; 4]) {
    tenant::scope(bypass(), async {
        let period = Uuid::now_v7();
        let grade = Uuid::now_v7();
        let group = Uuid::now_v7();
        let subject = Uuid::now_v7();
        let emp1 = Uuid::now_v7();
        let emp2 = Uuid::now_v7();
        let st = [
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        ];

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
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'X-1', 'PRIMARY_HOMEROOM')",
        )
        .bind(group)
        .bind(scope)
        .bind(period)
        .bind(grade)
        .execute(pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO edu_subjects (id, scope_type, scope_id, code, name, category)
             VALUES ($1, 'INSTITUTION', $2, 'ARB01', 'Bahasa Arab', 'UMUM')",
        )
        .bind(subject)
        .bind(scope)
        .execute(pool)
        .await
        .unwrap();

        for (i, emp) in [emp1, emp2].into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, position)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '1990-01-01', 'Guru')",
            )
            .bind(emp)
            .bind(scope)
            .bind(format!("EMP-{}-{i}", &scope.to_string()[..8]))
            .bind(format!("Guru {i}"))
            .execute(pool)
            .await
            .unwrap();
        }

        for (i, sid) in st.into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO mod_students (id, scope_type, scope_id, nik, nis, full_name, birth_date, study_group_id)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, '2010-01-01', $6)",
            )
            .bind(sid)
            .bind(scope)
            .bind(format!("NIK-{}-{i}", &scope.to_string()[..8]))
            .bind(format!("NIS-{}-{i}", &scope.to_string()[..8]))
            .bind(format!("Siswa {i}"))
            .bind(group)
            .execute(pool)
            .await
            .unwrap();
        }

        (period, group, subject, [emp1, emp2], st)
    })
    .await
}

async fn cleanup(pool: &PgPool, scope: Uuid) {
    tenant::scope(bypass(), async {
        for table in [
            "edu_schedules",
            "edu_teaching_group_members",
            "edu_teaching_assignments",
            "edu_subjects",
            "mod_students",
            "edu_study_groups",
            "edu_grade_levels",
            "edu_academic_periods",
            "mod_employees",
        ] {
            let sql = format!("DELETE FROM {table} WHERE scope_id = $1");
            let _ = sqlx::query(&sql).bind(scope).execute(pool).await;
        }
    })
    .await;
}

#[tokio::test]
async fn split_subject_groups_allow_parallel_schedules_and_block_overlap() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let caller = auth(scope);
    let (period, group, subject, [emp1, emp2], [s1, s2, s3, s4]) =
        seed_academic(&pool, scope).await;

    let res: Result<(), String> = tenant::scope(tenant_for(scope), async {
        let a1 = mod_academic::create_teaching_assignment(
            State(state.clone()),
            caller.clone(),
            Json(CreateTeachingAssignmentRequest {
                period_id: period,
                employee_id: emp1,
                subject_id: subject,
                study_group_id: group,
                weekly_hours: 2,
                sk_number: None,
                group_label: Some("Kelompok A".to_string()),
                student_ids: Some(vec![s1, s2]),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;
        assert_eq!(a1.member_count, 2);

        let a2 = mod_academic::create_teaching_assignment(
            State(state.clone()),
            caller.clone(),
            Json(CreateTeachingAssignmentRequest {
                period_id: period,
                employee_id: emp2,
                subject_id: subject,
                study_group_id: group,
                weekly_hours: 2,
                sk_number: None,
                group_label: Some("Kelompok B".to_string()),
                student_ids: Some(vec![s3, s4]),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;

        // A student already in Group A may not be put into Group B.
        let overlap_member = mod_academic::set_teaching_group_members(
            State(state.clone()),
            caller.clone(),
            Path(a2.id),
            Json(SetTeachingGroupMembersRequest {
                student_ids: vec![s1, s3],
            }),
        )
        .await;
        assert!(
            format!("{overlap_member:?}").contains("ACADEMIC_GROUP_MEMBER_CONFLICT"),
            "seharusnya menolak irisan anggota: {overlap_member:?}"
        );

        // Both groups may be scheduled in the same class, day, and hour.
        let sc1 = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Bahasa Arab".to_string(),
                employee_id: Some(emp1),
                assignment_id: Some(a1.id),
                day_of_week: 2,
                starts_at: Some("08:00".to_string()),
                ends_at: Some("09:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: Some("R. A".to_string()),
                room_shared: false,
                schedule_mode: None,
                cycle_length: None,
                active_weeks: None,
                cycle_anchor_date: None,
                specific_dates: None,
                week_label: None,
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;
        assert_eq!(sc1.group_label.as_deref(), Some("Kelompok A"));

        let sc2 = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Bahasa Arab".to_string(),
                employee_id: Some(emp2),
                assignment_id: Some(a2.id),
                day_of_week: 2,
                starts_at: Some("08:00".to_string()),
                ends_at: Some("09:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: Some("R. B".to_string()),
                room_shared: false,
                schedule_mode: None,
                cycle_length: None,
                active_weeks: None,
                cycle_anchor_date: None,
                specific_dates: None,
                week_label: None,
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;
        assert_eq!(sc2.group_label.as_deref(), Some("Kelompok B"));

        // A full-class schedule at the same hour is still rejected because it overlaps all students.
        let clash_full = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Matematika".to_string(),
                employee_id: None,
                assignment_id: None,
                day_of_week: 2,
                starts_at: Some("08:30".to_string()),
                ends_at: Some("09:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: Some("R. Utama".to_string()),
                room_shared: false,
                schedule_mode: None,
                cycle_length: None,
                active_weeks: None,
                cycle_anchor_date: None,
                specific_dates: None,
                week_label: None,
            }),
        )
        .await;
        assert!(
            format!("{clash_full:?}").contains("ACADEMIC_SCHEDULE_CONFLICT"),
            "jadwal kelas penuh harus bentrok: {clash_full:?}"
        );

        Ok(())
    })
    .await;

    cleanup(&pool, scope).await;
    res.unwrap();
}

#[tokio::test]
async fn flexible_alternating_and_custom_date_schedules() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let caller = auth(scope);
    let (period, group, _, [emp1, emp2], _) = seed_academic(&pool, scope).await;
    let anchor = NaiveDate::from_ymd_opt(2026, 7, 13).unwrap();

    let res: Result<(), String> = tenant::scope(tenant_for(scope), async {
        // Pekan 1 (ganjil siklus 2): Translation
        let _ = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Translation".to_string(),
                employee_id: Some(emp1),
                assignment_id: None,
                day_of_week: 5,
                starts_at: Some("09:00".to_string()),
                ends_at: Some("10:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: Some("R. Bahasa".to_string()),
                room_shared: false,
                schedule_mode: Some("CYCLE".to_string()),
                cycle_length: Some(2),
                active_weeks: Some(vec![1]),
                cycle_anchor_date: Some(anchor),
                specific_dates: None,
                week_label: Some("Minggu Translation".to_string()),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;

        // Week 2 (even in cycle 2): Tarjamah in the same class, day, and hour -> allowed!
        let _ = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Tarjamah".to_string(),
                employee_id: Some(emp2),
                assignment_id: None,
                day_of_week: 5,
                starts_at: Some("09:00".to_string()),
                ends_at: Some("10:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: Some("R. Bahasa".to_string()),
                room_shared: false,
                schedule_mode: Some("CYCLE".to_string()),
                cycle_length: Some(2),
                active_weeks: Some(vec![2]),
                cycle_anchor_date: Some(anchor),
                specific_dates: None,
                week_label: Some("Minggu Tarjamah".to_string()),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;

        // Week 1 clashes with Translation -> rejected!
        let clash = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Muhadatsah".to_string(),
                employee_id: None,
                assignment_id: None,
                day_of_week: 5,
                starts_at: Some("09:00".to_string()),
                ends_at: Some("10:30".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: None,
                room_shared: false,
                schedule_mode: Some("CYCLE".to_string()),
                cycle_length: Some(2),
                active_weeks: Some(vec![1]),
                cycle_anchor_date: Some(anchor),
                specific_dates: None,
                week_label: None,
            }),
        )
        .await;
        assert!(format!("{clash:?}").contains("ACADEMIC_SCHEDULE_CONFLICT"));

        // Effective date filter: Friday 2026-07-17 = week 1 -> only Translation.
        let week1 = mod_academic::list_schedules(
            State(state.clone()),
            caller.clone(),
            Query(ScheduleFilter {
                period_id: Some(period),
                study_group_id: Some(group),
                employee_id: None,
                date: Some(NaiveDate::from_ymd_opt(2026, 7, 17).unwrap()),
            }),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;
        assert_eq!(week1.len(), 1);
        assert_eq!(week1[0].subject, "Translation");

        // Friday 2026-07-24 = week 2 -> only Tarjamah.
        let week2 = mod_academic::list_schedules(
            State(state.clone()),
            caller.clone(),
            Query(ScheduleFilter {
                period_id: Some(period),
                study_group_id: Some(group),
                employee_id: None,
                date: Some(NaiveDate::from_ymd_opt(2026, 7, 24).unwrap()),
            }),
            axum::extract::Query(serde_json::from_value(serde_json::json!({})).unwrap()),
        )
        .await
        .map_err(|e| format!("{e:?}"))?
        .0
        .data;
        assert_eq!(week2.len(), 1);
        assert_eq!(week2[0].subject, "Tarjamah");

        // Non-overlapping custom date patterns (CUSTOM_DATES) are allowed in separate slots.
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        let _ = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Khitobah".to_string(),
                employee_id: Some(emp1),
                assignment_id: None,
                day_of_week: 5,
                starts_at: Some("13:00".to_string()),
                ends_at: Some("14:00".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: None,
                room_shared: false,
                schedule_mode: Some("CUSTOM_DATES".to_string()),
                cycle_length: None,
                active_weeks: None,
                cycle_anchor_date: None,
                specific_dates: Some(vec![d1]),
                week_label: Some("Tgl 11 Des".to_string()),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;

        let _ = mod_academic::create_schedule(
            State(state.clone()),
            caller.clone(),
            Json(CreateScheduleRequest {
                period_id: period,
                study_group_id: group,
                subject: "Munadzarah".to_string(),
                employee_id: Some(emp1),
                assignment_id: None,
                day_of_week: 5,
                starts_at: Some("13:00".to_string()),
                ends_at: Some("14:00".to_string()),
                starts_minute: None,
                ends_minute: None,
                room: None,
                room_shared: false,
                schedule_mode: Some("CUSTOM_DATES".to_string()),
                cycle_length: None,
                active_weeks: None,
                cycle_anchor_date: None,
                specific_dates: Some(vec![d2]),
                week_label: Some("Tgl 18 Des".to_string()),
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;

        Ok(())
    })
    .await;

    cleanup(&pool, scope).await;
    res.unwrap();
}

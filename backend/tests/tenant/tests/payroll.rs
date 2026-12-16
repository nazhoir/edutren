//! T-090/T-091: posting payroll mengunci periode, dan perhitungan jam/tarif
//! mengambil jadwal, guru pengganti, presensi (LEAVE bukan alpa), serta tarif
//! berlaku-tanggal.
//!
//! Uji memakai database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

fn auth_for(scope_id: Uuid, user_id: Uuid) -> AuthContext {
    AuthContext {
        user_id,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some("INSTITUTION_ADMIN".to_string()),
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
        eprintln!("uji payroll dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn insert_user(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ($1, $2, 'Penguji', 'x')",
    )
    .bind(id)
    .bind(format!("gaji-{}@example.test", id.simple()))
    .execute(pool)
    .await
    .expect("pengguna uji");
    id
}

#[tokio::test]
async fn payroll_hitung_jam_presensi_lalu_posting_mengunci() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user = insert_user(&pool).await;
    let auth = auth_for(scope, user);

    let (orig, sub, run, schedule) = tenant::scope(bypass(), async {
        let orig = Uuid::now_v7();
        let sub = Uuid::now_v7();
        for (id, name, salary) in [
            (orig, "Guru Asal", 4_000_000_i64),
            (sub, "Guru Pengganti", 4_000_000_i64),
        ] {
            sqlx::query(
                "INSERT INTO mod_employees
                    (id, scope_type, scope_id, nik, full_name, birth_date,
                     base_salary_minor, ter_category)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '1990-01-01', $5, 'A')",
            )
            .bind(id)
            .bind(scope)
            .bind(format!("E{}", &id.simple().to_string()[16..]))
            .bind(name)
            .bind(salary)
            .execute(&pool)
            .await
            .expect("pegawai uji");
        }

        let period = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_academic_periods
                (id, scope_type, scope_id, name, starts_on, ends_on)
             VALUES ($1, 'INSTITUTION', $2, '2026/2027 Ganjil', '2026-12-01', '2026-12-31')",
        )
        .bind(period)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("periode akademik");
        let grade = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name)
             VALUES ($1, 'INSTITUTION', $2, 'VII')",
        )
        .bind(grade)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("jenjang");
        let group = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_study_groups
                (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'VII-A', 'PRIMARY_HOMEROOM')",
        )
        .bind(group)
        .bind(scope)
        .bind(period)
        .bind(grade)
        .execute(&pool)
        .await
        .expect("rombel");

        let schedule = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_schedules
                (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
                 day_of_week, starts_minute, ends_minute)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'Matematika', $5, 1, 480, 540)",
        )
        .bind(schedule)
        .bind(scope)
        .bind(period)
        .bind(group)
        .bind(orig)
        .execute(&pool)
        .await
        .expect("jadwal");
        sqlx::query(
            "INSERT INTO edu_schedule_substitutions
                (id, scope_type, scope_id, schedule_id, substitute_employee_id, substitute_date)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, '2026-12-14')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(schedule)
        .bind(sub)
        .execute(&pool)
        .await
        .expect("guru pengganti");

        for (date, method, status) in [
            ("2026-12-07", "MANUAL", "PRESENT"),
            ("2026-12-08", "LEAVE", "PRESENT"),
            ("2026-12-09", "MANUAL", "ALPA"),
        ] {
            sqlx::query(
                "INSERT INTO mod_attendance
                    (id, scope_type, scope_id, person_id, person_type, attendance_date, method, status)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'GTK', $4::date, $5, $6)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(orig)
            .bind(date)
            .bind(method)
            .bind(status)
            .execute(&pool)
            .await
            .expect("presensi");
        }

        let run = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_payroll_runs (id, scope_type, scope_id, period, cutoff_date)
             VALUES ($1, 'INSTITUTION', $2, '2026-12', '2026-12-16')",
        )
        .bind(run)
        .bind(scope)
        .execute(&pool)
        .await
        .expect("periode gaji");
        (orig, sub, run, schedule)
    })
    .await;

    // H-04: tarif berlaku-tanggal diatur admin lewat endpoint.
    let rate = tenant::scope(
        tenant_for(scope),
        mod_payroll::create_rate(
            State(state.clone()),
            auth.clone(),
            Json(mod_payroll::RateConfigRequest {
                effective_from: "2026-01-01".to_string(),
                effective_to: None,
                source: "uji: PP 58/2023 & BPJS".to_string(),
                teaching_rate_minor: 50_000,
                substitute_rate_minor: 75_000,
                bpjs_kesehatan_employee_bp: 100,
                bpjs_kesehatan_employer_bp: 400,
                bpjs_kesehatan_cap_minor: 12_000_000,
                bpjs_jht_employee_bp: 200,
                bpjs_jht_employer_bp: 370,
                bpjs_jp_employee_bp: 100,
                bpjs_jp_employer_bp: 200,
                bpjs_jp_cap_minor: 10_000_000,
                bpjs_jkk_employer_bp: 24,
                bpjs_jkm_employer_bp: 30,
                default_ter_category: Some("A".to_string()),
                ter_brackets: vec![
                    mod_payroll::TerBracketRequest {
                        category: "A".to_string(),
                        lower_minor: 0,
                        upper_minor: Some(5_400_000),
                        rate_bp: 0,
                    },
                    mod_payroll::TerBracketRequest {
                        category: "A".to_string(),
                        lower_minor: 5_400_001,
                        upper_minor: None,
                        rate_bp: 50,
                    },
                ],
            }),
        ),
    )
    .await
    .expect("tarif payroll");

    let slips = tenant::scope(
        tenant_for(scope),
        mod_payroll::calculate_run(State(state.clone()), auth.clone(), Path(run)),
    )
    .await
    .expect("hitung slip")
    .0
    .data;
    assert_eq!(slips.len(), 2, "hanya pegawai aktif yang dibuatkan slip");

    let original = slips
        .iter()
        .find(|s| s.employee_id == orig)
        .expect("slip guru asal");
    assert_eq!(
        original.teaching_hours, 1,
        "sesi 14 Des dialihkan ke pengganti"
    );
    assert_eq!(original.substitute_hours, 0);
    assert_eq!(original.alpha_days, 1, "hari LEAVE tidak dihitung alpa");
    assert_eq!(original.gross_minor, 4_050_000);
    assert_eq!(original.employee_bpjs_minor, 162_000);
    assert_eq!(original.employer_bpjs_minor, 414_720);
    assert_eq!(original.pph21_minor, 0);
    assert_eq!(original.net_minor, 3_888_000);

    let substitute = slips
        .iter()
        .find(|s| s.employee_id == sub)
        .expect("slip guru pengganti");
    assert_eq!(substitute.teaching_hours, 0);
    assert_eq!(
        substitute.substitute_hours, 1,
        "BR-SCH-02: jam pindah ke pengganti"
    );
    assert_eq!(substitute.gross_minor, 4_075_000);
    assert_eq!(substitute.employee_bpjs_minor, 163_000);
    assert_eq!(substitute.employer_bpjs_minor, 417_280);
    assert_eq!(substitute.net_minor, 3_912_000);

    // T-090: posting mengunci periode dan menolak posting kedua.
    let posted = tenant::scope(
        tenant_for(scope),
        mod_payroll::post_run(State(state.clone()), auth.clone(), Path(run)),
    )
    .await
    .expect("posting periode")
    .0
    .data;
    assert_eq!(posted.status, "POSTED");
    assert_eq!(
        posted.cutoff_date,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 16)
    );

    let double = tenant::scope(
        tenant_for(scope),
        mod_payroll::post_run(State(state.clone()), auth.clone(), Path(run)),
    )
    .await;
    assert!(
        matches!(&double, Err(AppError::Conflict { code, .. }) if *code == "RUN_ALREADY_POSTED"),
        "posting dua kali harus ditolak, dapat {double:?}"
    );

    let extra = tenant::scope(
        tenant_for(scope),
        mod_payroll::create_payslip(
            State(state.clone()),
            auth.clone(),
            Path(run),
            Json(mod_payroll::PayslipRequest {
                employee_id: orig,
                base_minor: 1,
                teaching_hours: 0,
                substitute_hours: 0,
            }),
        ),
    )
    .await;
    assert!(
        matches!(&extra, Err(AppError::Conflict { code, .. }) if *code == "RUN_POSTED"),
        "tambah slip setelah POSTED harus ditolak, dapat {extra:?}"
    );

    let edit = tenant::scope(
        tenant_for(scope),
        mod_payroll::update_payslip(
            State(state.clone()),
            auth.clone(),
            Path(original.id),
            Json(mod_payroll::PayslipUpdateRequest {
                base_minor: 9_999_999,
                teaching_hours: 0,
                substitute_hours: 0,
            }),
        ),
    )
    .await;
    assert!(
        matches!(&edit, Err(AppError::Conflict { code, .. }) if *code == "RUN_POSTED"),
        "ubah slip setelah POSTED harus ditolak, dapat {edit:?}"
    );

    // Posting periode tanpa cutoff mencatat akhir bulan periode.
    let run_no_cutoff = tenant::scope(
        tenant_for(scope),
        mod_payroll::create_run(
            State(state.clone()),
            auth.clone(),
            Json(mod_payroll::RunRequest {
                period: "2027-01".to_string(),
                cutoff_date: None,
            }),
        ),
    )
    .await
    .expect("periode tanpa cutoff")
    .0
    .data;
    let posted_no_cutoff = tenant::scope(
        tenant_for(scope),
        mod_payroll::post_run(State(state.clone()), auth.clone(), Path(run_no_cutoff.id)),
    )
    .await
    .expect("posting tanpa cutoff")
    .0
    .data;
    assert_eq!(
        posted_no_cutoff.cutoff_date,
        chrono::NaiveDate::from_ymd_opt(2027, 1, 31)
    );

    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM mod_payslips WHERE run_id = ANY($1)")
            .bind(vec![run, run_no_cutoff.id])
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_payroll_runs WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_payroll_rate_configs WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_attendance WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM edu_schedule_substitutions WHERE schedule_id = $1")
            .bind(schedule)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM edu_schedules WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM edu_study_groups WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM edu_grade_levels WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM edu_academic_periods WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM mod_employees WHERE scope_id = $1")
            .bind(scope)
            .execute(&pool)
            .await
            .ok();
        sqlx::query("DELETE FROM core_users WHERE id = $1")
            .bind(user)
            .execute(&pool)
            .await
            .ok();
    })
    .await;

    let _ = (rate, schedule);
}

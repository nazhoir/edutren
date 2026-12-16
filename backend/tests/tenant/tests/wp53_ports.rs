//! T-222(c)/WP-5.3: port baca lintas modul menggantikan pembacaan tabel modul
//! lain langsung. Uji memakai database sungguhan; dilewati bila `DATABASE_URL`
//! tidak tersedia.

use postren_core::db::create_pg_pool;
use postren_core::people;
use postren_core::registry::ScopeType;
use postren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji port lintas modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    Some(pool)
}

async fn institution(pool: &PgPool, scope: Uuid) {
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Port')",
        )
        .bind(scope)
        .bind(format!("PORT-{}", &scope.simple().to_string()[16..]))
        .execute(pool),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn port_baca_lintas_modul_menghormati_ruang_kerja() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    institution(&pool, scope).await;

    let (student_id, employee_id, group_id, schedule_id, approval_id) =
        tenant::scope(bypass(), async {
            let student_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Port', '2010-01-02')",
            )
            .bind(student_id)
            .bind(scope)
            .bind(format!("S{}", &student_id.simple().to_string()[16..]))
            .execute(&pool)
            .await
            .unwrap();

            let employee_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Pegawai Port', '1990-01-02')",
            )
            .bind(employee_id)
            .bind(scope)
            .bind(format!("E{}", &employee_id.simple().to_string()[16..]))
            .execute(&pool)
            .await
            .unwrap();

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
            .unwrap();
            let grade = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name)
             VALUES ($1, 'INSTITUTION', $2, 'VII')",
            )
            .bind(grade)
            .bind(scope)
            .execute(&pool)
            .await
            .unwrap();
            let group_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO edu_study_groups
                (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'VII-PORT', 'PRIMARY_HOMEROOM')",
            )
            .bind(group_id)
            .bind(scope)
            .bind(period)
            .bind(grade)
            .execute(&pool)
            .await
            .unwrap();
            let schedule_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO edu_schedules
                (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
                 day_of_week, starts_minute, ends_minute)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, 'Matematika', $5, 1, 480, 540)",
            )
            .bind(schedule_id)
            .bind(scope)
            .bind(period)
            .bind(group_id)
            .bind(employee_id)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO edu_study_group_memberships
                (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(group_id)
            .bind(student_id)
            .bind(period)
            .execute(&pool)
            .await
            .unwrap();

            let requester = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Pemohon Port', 'x')",
            )
            .bind(requester)
            .bind(format!("port-{requester}@uji.local"))
            .execute(&pool)
            .await
            .unwrap();
            let approval_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO mod_approval_requests
                (id, scope_type, scope_id, module_code, entity_id, stage, requester_id)
             VALUES ($1, 'INSTITUTION', $2, 'expenses', $3, 'REVIEW', $4)",
            )
            .bind(approval_id)
            .bind(scope)
            .bind(Uuid::now_v7())
            .bind(requester)
            .execute(&pool)
            .await
            .unwrap();

            (student_id, employee_id, group_id, schedule_id, approval_id)
        })
        .await;

    let other = Uuid::now_v7();
    let mut tx = postren_core::db::begin_tenant_tx(&pool, None, Some(scope))
        .await
        .unwrap();
    assert!(
        people::employee_in_scope(&mut *tx, ScopeType::Institution, scope, employee_id)
            .await
            .unwrap()
    );
    assert_eq!(
        people::student_name(&mut *tx, ScopeType::Institution, scope, student_id)
            .await
            .unwrap()
            .as_deref(),
        Some("Siswa Port")
    );
    assert_eq!(
        mod_approvals::request_status(
            &mut *tx,
            approval_id,
            ScopeType::Institution.as_str(),
            scope
        )
        .await
        .unwrap()
        .as_deref(),
        Some("PENDING")
    );
    assert!(
        mod_academic::study_group_in_scope(
            &mut tx,
            ScopeType::Institution.as_str(),
            scope,
            group_id
        )
        .await
        .unwrap()
    );
    assert!(
        mod_academic::schedule_in_scope(
            &mut tx,
            ScopeType::Institution.as_str(),
            scope,
            schedule_id
        )
        .await
        .unwrap()
    );
    assert!(
        mod_academic::is_group_member(&mut tx, group_id, student_id)
            .await
            .unwrap()
    );
    assert!(
        people::student_in_scope(&mut *tx, ScopeType::Institution, scope, student_id)
            .await
            .unwrap()
    );
    assert!(
        people::employee_person(&mut *tx, ScopeType::Institution, scope, employee_id)
            .await
            .unwrap()
            .is_some()
    );
    let labels = people::student_labels(&mut *tx, ScopeType::Institution, scope, &[student_id])
        .await
        .unwrap();
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].1, "Siswa Port");
    tx.rollback().await.unwrap();

    // Ruang kerja lain tidak melihat baris itu lewat port mana pun.
    let mut tx = postren_core::db::begin_tenant_tx(&pool, None, Some(other))
        .await
        .unwrap();
    assert!(
        !people::employee_in_scope(&mut *tx, ScopeType::Institution, other, employee_id)
            .await
            .unwrap()
    );
    assert_eq!(
        people::student_name(&mut *tx, ScopeType::Institution, other, student_id)
            .await
            .unwrap(),
        None
    );
    assert!(
        !people::student_in_scope(&mut *tx, ScopeType::Institution, other, student_id)
            .await
            .unwrap()
    );
    assert!(
        people::student_labels(&mut *tx, ScopeType::Institution, other, &[student_id])
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        mod_approvals::request_status(
            &mut *tx,
            approval_id,
            ScopeType::Institution.as_str(),
            other
        )
        .await
        .unwrap(),
        None
    );
    assert!(
        !mod_academic::study_group_in_scope(
            &mut tx,
            ScopeType::Institution.as_str(),
            other,
            group_id
        )
        .await
        .unwrap()
    );
    assert!(
        !mod_academic::schedule_in_scope(
            &mut tx,
            ScopeType::Institution.as_str(),
            other,
            schedule_id
        )
        .await
        .unwrap()
    );
    // `is_group_member` hanya menyaring lewat RLS; koneksi uji `postren`
    // superuser melewati RLS, jadi isolasi lintas ruang kerja dijaga
    // `cross_tenant.rs` (role non-pemilik), bukan di sini.
    tx.rollback().await.unwrap();
}

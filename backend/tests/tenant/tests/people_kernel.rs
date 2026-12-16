//! T-223/T-102/T-101: kernel orang (peran, `person_id` wajib, aliran identitas)
//! dan kelas siswa dari rombel induk. Uji memakai database sungguhan; dilewati
//! bila `DATABASE_URL` tidak tersedia.

use axum::{Json, extract::State};
use postren_core::config::AppConfig;
use postren_core::db::create_pg_pool;
use postren_core::middleware::AuthContext;
use postren_core::people::{self, PersonRole};
use postren_core::registry::ScopeType;
use postren_core::state::AppState;
use postren_core::tenant::{self, TenantContext};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji kernel orang dilewati: DATABASE_URL tidak di-set");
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

/// NIK 16 digit unik per pemanggilan (scope uji selalu baru, jadi tabrakan
/// antar-jalankan tidak menjadi masalah).
fn nik() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("9{:015}", n)
}

/// Ruang kerja lembaga sungguhan; trigger kernel hanya membuat profil untuk
/// ruang kerja yang benar-benar ada (FK `core_persons`).
async fn institution(pool: &PgPool, scope: Uuid) {
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji')",
        )
        .bind(scope)
        .bind(format!("UJI-{}", &scope.simple().to_string()[16..]))
        .execute(pool),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn semua_baris_ber_ruang_kerja_sah_punya_person_id() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let (students, employees): (i64, i64) = tenant::scope(bypass(), async {
        // Baris dengan ruang kerja yang sudah tidak ada (sisa uji/impor sebelum
        // validasi scope) tidak dapat diberi profil ber-RLS; lihat komentar
        // migrasi.
        let students: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM mod_students s
             WHERE s.person_id IS NULL
               AND (EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = s.scope_id)
                    OR EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = s.scope_id))",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let employees: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM mod_employees e
             WHERE e.person_id IS NULL
               AND (EXISTS (SELECT 1 FROM core_institutions i WHERE i.id = e.scope_id)
                    OR EXISTS (SELECT 1 FROM core_foundations f WHERE f.id = e.scope_id))",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        (students, employees)
    })
    .await;
    assert_eq!(students, 0, "backfill person_id siswa belum tuntas");
    assert_eq!(employees, 0, "backfill person_id pegawai belum tuntas");
}

#[tokio::test]
async fn penulisan_tanpa_person_id_mengisi_profil_dan_peran() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    institution(&pool, scope).await;
    let student_nik = nik();

    let student_id = tenant::scope(bypass(), async {
        // Penulisan gaya jalur generik `/rows`: tanpa person_id sama sekali.
        let student_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Kernel', '2011-03-04')",
        )
        .bind(student_id)
        .bind(scope)
        .bind(&student_nik)
        .execute(&pool)
        .await
        .unwrap();
        student_id
    })
    .await;

    let summary = tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope),
            bypass: false,
        },
        async {
            let person_id: Uuid =
                sqlx::query_scalar("SELECT person_id FROM mod_students WHERE id = $1")
                    .bind(student_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            let summary = people::lookup(&pool, person_id)
                .await
                .unwrap()
                .expect("profil orang terbaca");
            assert_eq!(summary.full_name, "Siswa Kernel");
            assert!(
                people::assert_role(
                    &pool,
                    person_id,
                    PersonRole::Student,
                    ScopeType::Institution,
                    scope
                )
                .await
                .is_ok(),
                "peran STUDENT tercatat oleh trigger"
            );
            let missing = people::assert_role(
                &pool,
                person_id,
                PersonRole::Employee,
                ScopeType::Institution,
                scope,
            )
            .await
            .expect_err("peran EMPLOYEE belum ada");
            assert!(matches!(
                missing,
                postren_shared::AppError::Forbidden { code, .. } if code == "PERSON_ROLE_MISSING"
            ));
            summary
        },
    )
    .await;
    assert_eq!(summary.institution_id, Some(scope));
}

#[tokio::test]
async fn satu_orang_bisa_punya_beberapa_peran() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    institution(&pool, scope).await;
    let shared_nik = nik();
    let person_id = tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Peran Ganda', '2010-01-02')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(&shared_nik)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO mod_employees (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Peran Ganda', '1990-01-02')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(&shared_nik)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query_scalar::<_, Uuid>(
            "SELECT person_id FROM mod_students WHERE scope_id = $1 AND nik = $2",
        )
        .bind(scope)
        .bind(&shared_nik)
        .fetch_one(&pool)
        .await
        .unwrap()
    })
    .await;

    let roles: Vec<String> = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT role FROM core_person_roles WHERE person_id = $1 ORDER BY role")
            .bind(person_id)
            .fetch_all(&pool),
    )
    .await
    .unwrap();
    assert_eq!(roles, vec!["EMPLOYEE".to_string(), "STUDENT".to_string()]);
}

#[tokio::test]
async fn pembaruan_identitas_mengalir_ke_core_persons() {
    let Some((_state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    institution(&pool, scope).await;
    let student_nik = nik();
    let person_id = tenant::scope(bypass(), async {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Nama Lama', '2012-05-06')",
        )
        .bind(id)
        .bind(scope)
        .bind(&student_nik)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE mod_students SET full_name = 'Nama Baru' WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query_scalar::<_, Uuid>("SELECT person_id FROM mod_students WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    })
    .await;

    let name: String = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT full_name FROM core_persons WHERE id = $1")
            .bind(person_id)
            .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(name, "Nama Baru");
}

/// T-101: kelas mengikuti rombel induk; teks bebas ditolak modul.
#[tokio::test]
async fn kelas_mengikuti_rombel_dan_teks_bebas_ditolak() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    institution(&pool, scope).await;
    let student_nik = nik();
    let student_id = tenant::scope(bypass(), async {
        let period_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_academic_periods
                    (id, scope_type, scope_id, name, starts_on, ends_on)
                 VALUES ($1, 'INSTITUTION', $2, $3, '2026-07-01', '2027-06-30')",
        )
        .bind(period_id)
        .bind(scope)
        .bind(format!("TP-{}", &period_id.simple().to_string()[16..]))
        .execute(&pool)
        .await
        .unwrap();
        let level_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name, sequence)
                 VALUES ($1, 'INSTITUTION', $2, 'KELAS-UJI', 1)",
        )
        .bind(level_id)
        .bind(scope)
        .execute(&pool)
        .await
        .unwrap();
        let group_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO edu_study_groups
                    (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, 'ROMBEL-UJI', 'PRIMARY_HOMEROOM')",
        )
        .bind(group_id)
        .bind(scope)
        .bind(period_id)
        .bind(level_id)
        .execute(&pool)
        .await
        .unwrap();
        let student_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Rombel', '2010-08-09')",
        )
        .bind(student_id)
        .bind(scope)
        .bind(&student_nik)
        .execute(&pool)
        .await
        .unwrap();
        // Keanggotaan rombel induk (primary_period_id terisi).
        sqlx::query(
            "INSERT INTO edu_study_group_memberships
                    (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(group_id)
        .bind(student_id)
        .bind(period_id)
        .execute(&pool)
        .await
        .unwrap();
        student_id
    })
    .await;

    let grade: Option<String> = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT grade FROM mod_students WHERE id = $1")
            .bind(student_id)
            .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(
        grade.as_deref(),
        Some("KELAS-UJI"),
        "kelas dari rombel induk"
    );

    // Lepas dari rombel: cache kelas dikosongkan.
    tenant::scope(
        bypass(),
        sqlx::query("DELETE FROM edu_study_group_memberships WHERE student_id = $1")
            .bind(student_id)
            .execute(&pool),
    )
    .await
    .unwrap();
    let grade: Option<String> = tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT grade FROM mod_students WHERE id = $1")
            .bind(student_id)
            .fetch_one(&pool),
    )
    .await
    .unwrap();
    assert_eq!(grade, None);

    // Modul menolak teks bebas; nama tingkat kelas terdaftar diterima.
    let user = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, 'Admin Uji', 'x')",
        )
        .bind(user)
        .bind(format!("grade-{}@example.test", user.simple()))
        .execute(&pool),
    )
    .await
    .unwrap();
    let mut auth = AuthContext::system(user, None, Some(scope));
    auth.role_code = Some("ADMIN".into());

    let rejected = tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope),
            bypass: false,
        },
        mod_students::create(
            State(state.clone()),
            auth.clone(),
            Json(
                serde_json::from_value(json!({
                    "nik": nik(),
                    "full_name": "Siswa Bebas",
                    "birth_date": "2010-01-01",
                    "grade": "VII A",
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect_err("teks kelas bebas harus ditolak");
    assert!(matches!(
        rejected,
        postren_shared::AppError::BadRequest { code, .. } if code == "GRADE_UNKNOWN"
    ));

    let _created = tenant::scope(
        TenantContext {
            foundation_id: None,
            institution_id: Some(scope),
            bypass: false,
        },
        mod_students::create(
            State(state),
            auth,
            Json(
                serde_json::from_value(json!({
                    "nik": nik(),
                    "full_name": "Siswa Terdaftar",
                    "birth_date": "2010-01-01",
                    "grade": "KELAS-UJI",
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("tingkat kelas terdaftar diterima");
}

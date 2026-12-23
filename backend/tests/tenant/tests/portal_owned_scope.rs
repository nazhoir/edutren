//! F5.03: cross-account portal tests. Every portal actor only sees their own students:
//! a guardian sees children linked through `core_guardianships`, a student sees
//! themselves, and an account without links sees nothing. The tests use the
//! `portal_self::owned_student_ids` helper (the same path as the portal endpoints) on a real
//! database; skipped when `DATABASE_URL` is unavailable.

mod common;

use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::portal_self::{PortalActor, owned_student_ids};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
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
        eprintln!("uji portal lintas akun dilewati: DATABASE_URL tidak di-set");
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

async fn insert_person(pool: &PgPool, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO core_persons (id, nik, full_name, birth_date) VALUES ($1, $2, $3, '1990-01-01')",
    )
    .bind(id)
    .bind(format!("Q{}", &id.simple().to_string()[..18]))
    .bind(name)
    .execute(pool)
    .await
    .expect("orang uji");
    id
}

async fn insert_student(pool: &PgPool, scope_id: Uuid, person: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
         VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Uji', '2010-01-01', $4)",
    )
    .bind(id)
    .bind(scope_id)
    .bind(format!("S{}", &id.simple().to_string()[..18]))
    .bind(person)
    .execute(pool)
    .await
    .expect("siswa uji");
    id
}

async fn link(pool: &PgPool, guardian: Uuid, student: Uuid) {
    sqlx::query(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id) VALUES ($1, $2)",
    )
    .bind(guardian)
    .bind(student)
    .execute(pool)
    .await
    .expect("tautan wali");
}

fn actor(scope_id: Uuid, person_id: Uuid) -> PortalActor {
    PortalActor {
        scope_type: "INSTITUTION".to_string(),
        scope_id,
        foundation_id: None,
        person_id,
    }
}

#[tokio::test]
async fn portal_hanya_menampilkan_siswa_milik_pelaku() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();

    tenant::scope(bypass(), async {
        // Guardian A and their child, guardian B and their child, a standalone student, and an unlinked account.
        let wali_a = insert_person(&pool, "Wali A").await;
        let anak_a_person = insert_person(&pool, "Anak A").await;
        let anak_a = insert_student(&pool, scope, anak_a_person).await;
        link(&pool, wali_a, anak_a_person).await;

        let wali_b = insert_person(&pool, "Wali B").await;
        let anak_b_person = insert_person(&pool, "Anak B").await;
        let anak_b = insert_student(&pool, scope, anak_b_person).await;
        link(&pool, wali_b, anak_b_person).await;

        let siswa_person = insert_person(&pool, "Siswa Mandiri").await;
        let siswa = insert_student(&pool, scope, siswa_person).await;

        let orang_lain = insert_person(&pool, "Tanpa Hubungan").await;

        let milik_a = owned_student_ids(&state, &actor(scope, wali_a))
            .await
            .unwrap();
        assert_eq!(milik_a, vec![anak_a], "wali A hanya melihat anaknya");

        let milik_b = owned_student_ids(&state, &actor(scope, wali_b))
            .await
            .unwrap();
        assert_eq!(milik_b, vec![anak_b], "wali B hanya melihat anaknya");

        let milik_siswa = owned_student_ids(&state, &actor(scope, siswa_person))
            .await
            .unwrap();
        assert_eq!(milik_siswa, vec![siswa], "siswa hanya melihat dirinya");

        let milik_lain = owned_student_ids(&state, &actor(scope, orang_lain))
            .await
            .unwrap();
        assert!(
            milik_lain.is_empty(),
            "akun tanpa hubungan tidak melihat siswa"
        );

        // Guardian A's child must not be visible to guardian B even in the same scope.
        assert!(
            !milik_b.contains(&anak_a),
            "wali B tidak melihat anak wali A"
        );
    })
    .await;
}

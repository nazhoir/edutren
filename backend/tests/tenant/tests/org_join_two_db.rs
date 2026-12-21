//! F2.11: a standalone institution joins a foundation through an archive import. A two-database test:
//! `DATABASE_URL` = the standalone installation (export source), `EDUTREN_TEST_JOIN_URL` = the
//! foundation installation (target). Skipped when either is unavailable.
//!
//! Prepare the second database: `EDUTREN_TEST_DB_NAME=edutren_test_join infra/dev-db-test.sh --reset`
//! then point `EDUTREN_TEST_JOIN_URL` at that database (the same role as `DATABASE_URL`).

mod common;

use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::org_archive;
use edutren_core::org_join::{self, JoinOverrides};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use ring::signature::{Ed25519KeyPair, KeyPair};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

/// Two installations: (standalone source, foundation target). `None` when either URL is not set.
async fn setup() -> Option<((AppState, PgPool), (AppState, PgPool))> {
    let _ = dotenvy::from_filename("../../.env");
    let (Ok(src), Ok(dst)) = (
        std::env::var("DATABASE_URL"),
        std::env::var("EDUTREN_TEST_JOIN_URL"),
    ) else {
        eprintln!(
            "uji gabung yayasan dilewati: DATABASE_URL atau EDUTREN_TEST_JOIN_URL tidak di-set"
        );
        return None;
    };
    // One key pair for both installations: an archive from the source must pass verification at the target.
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci uji");
    let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji valid");
    let mut pair = Vec::new();
    for url in [src, dst] {
        let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
        common::migrate(&url).await;
        let mut config = AppConfig::from_env().expect("konfigurasi uji");
        config.archive_signing_key = Some(hex::encode(pkcs8.as_ref()));
        config.archive_public_key = Some(hex::encode(key.public_key().as_ref()));
        pair.push((AppState::new(pool.clone(), config), pool));
    }
    let dst = pair.pop()?;
    let src = pair.pop()?;
    Some((src, dst))
}

/// A unique NIK per call (16 hexadecimal digits), so repeated tests on the same database
/// do not clash.
/// Uses UUIDv4 (random): the first part of a UUIDv7 is time and can collide within one millisecond.
fn nik() -> String {
    Uuid::new_v4().simple().to_string()[..16].to_string()
}

fn token() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_uppercase()
}

/// A standalone institution with one student and one person who also exists in the target foundation (NIK `shared`).
async fn standalone(pool: &PgPool, code: &str, name: &str, shared: &str) -> Uuid {
    let institution = Uuid::now_v7();
    let shared_person = Uuid::now_v7();
    let other_person = Uuid::now_v7();
    let other_nik = nik();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, $3)",
        )
        .bind(institution)
        .bind(code)
        .bind(name)
        .execute(pool)
        .await
        .expect("lembaga mandiri");
        sqlx::query(
            "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled, state)
             VALUES ($1, 'INSTITUTION', $2, 'students', TRUE, 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(institution)
        .execute(pool)
        .await
        .expect("modul lembaga");
        for (id, nik_value, label) in [
            (shared_person, shared, "Bersama"),
            (other_person, other_nik.as_str(), "Lain"),
        ] {
            sqlx::query(
                "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_place, birth_date, gender)
                 VALUES ($1, $2, $3, $4, 'Bogor', '2010-03-04', 'L')",
            )
            .bind(id)
            .bind(institution)
            .bind(nik_value)
            .bind(format!("Orang {label}"))
            .execute(pool)
            .await
            .expect("orang lembaga");
        }
        sqlx::query(
            "INSERT INTO core_person_roles (id, person_id, role, scope_type, scope_id)
             VALUES ($1, $2, 'STUDENT', 'INSTITUTION', $3)",
        )
        .bind(Uuid::now_v7())
        .bind(shared_person)
        .bind(institution)
        .execute(pool)
        .await
        .expect("peran orang");
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Mandiri', '2011-01-02')",
        )
        .bind(Uuid::now_v7())
        .bind(institution)
        .bind(nik())
        .execute(pool)
        .await
        .expect("siswa lembaga");
    })
    .await;
    institution
}

/// A target foundation that already has one person with NIK `shared`.
async fn foundation(pool: &PgPool, shared: &str) -> (Uuid, Uuid) {
    let foundation = Uuid::now_v7();
    let person = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query("INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Uji Gabung')")
            .bind(foundation)
            .bind(format!("YG-{}", token()))
            .execute(pool)
            .await
            .expect("yayasan tujuan");
        sqlx::query(
            "INSERT INTO core_persons (id, owner_foundation_id, nik, full_name, birth_place, birth_date, gender)
             VALUES ($1, $2, $3, 'Orang Yayasan', 'Bogor', '2010-03-04', 'L')",
        )
        .bind(person)
        .bind(foundation)
        .bind(shared)
        .execute(pool)
        .await
        .expect("orang yayasan");
    })
    .await;
    (foundation, person)
}

async fn count_persons_by_nik(pool: &PgPool, foundation: Uuid, nik: &str) -> i64 {
    tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT count(*) FROM core_persons WHERE owner_foundation_id = $1 AND nik = $2",
        )
        .bind(foundation)
        .bind(nik)
        .fetch_one(pool)
        .await
        .expect("hitung orang")
    })
    .await
}

/// Summary of the target foundation's state: counts of institutions, people, roles, students, and installed modules.
async fn snapshot(pool: &PgPool, foundation: Uuid) -> Vec<i64> {
    tenant::scope(bypass(), async {
        let mut out = Vec::new();
        for sql in [
            "SELECT count(*) FROM core_institutions WHERE foundation_id = $1",
            "SELECT count(*) FROM core_persons WHERE owner_foundation_id = $1",
            "SELECT count(*) FROM core_person_roles r JOIN core_persons p ON p.id = r.person_id WHERE p.owner_foundation_id = $1",
            "SELECT count(*) FROM mod_students s JOIN core_institutions i ON i.id = s.scope_id WHERE i.foundation_id = $1",
        ] {
            let value: i64 = sqlx::query_scalar(sql)
                .bind(foundation)
                .fetch_one(pool)
                .await
                .expect("hitung ringkasan yayasan");
            out.push(value);
        }
        out
    })
    .await
}

#[tokio::test]
async fn lembaga_mandiri_bergabung_dan_nik_dipadankan_tanpa_duplikasi() {
    let Some(((src, src_pool), (dst, dst_pool))) = setup().await else {
        return;
    };
    let shared = nik();
    let institution = standalone(
        &src_pool,
        &format!("SA-{}", token()),
        "Lembaga Mandiri Gabung",
        &shared,
    )
    .await;
    let (foundation, foundation_person) = foundation(&dst_pool, &shared).await;

    let signer = {
        let pkcs8 = hex::decode(src.config.archive_signing_key.as_deref().unwrap()).unwrap();
        Ed25519KeyPair::from_pkcs8(&pkcs8).unwrap()
    };
    let archive = org_archive::export_institution(&src, institution, &signer)
        .await
        .expect("ekspor lembaga mandiri");
    let public = hex::decode(dst.config.archive_public_key.as_deref().unwrap()).unwrap();

    let before = snapshot(&dst_pool, foundation).await;
    let preview = org_join::preview(
        &dst,
        foundation,
        &archive.ndjson,
        &public,
        &JoinOverrides::default(),
    )
    .await
    .expect("pratinjau");
    assert!(preview.conflicts.is_empty(), "{:?}", preview.conflicts);
    assert_eq!(preview.persons_matched, 1);
    assert_eq!(
        snapshot(&dst_pool, foundation).await,
        before,
        "pratinjau tidak boleh menulis"
    );

    let report = org_join::join_archive(
        &dst,
        foundation,
        &archive.ndjson,
        &public,
        &JoinOverrides::default(),
    )
    .await
    .expect("impor bergabung");
    assert_eq!(report.institution_id, institution);
    assert_eq!(report.persons_matched, 1);

    // The row count per section matches the archive; matched people are not inserted.
    for (name, inserted) in &report.sections {
        let (_, in_archive) = preview
            .sections
            .iter()
            .find(|(section, _)| section == name)
            .expect("bagian ada di arsip");
        let expected = if name == "core:core_persons" {
            in_archive - report.persons_matched
        } else {
            *in_archive
        };
        assert_eq!(*inserted as usize, expected, "bagian {name}");
    }

    // The institution becomes MANAGED under the foundation, with its ID kept.
    tenant::scope(bypass(), async {
        let (governance, owner): (String, Option<Uuid>) = sqlx::query_as(
            "SELECT governance_mode, foundation_id FROM core_institutions WHERE id = $1",
        )
        .bind(institution)
        .fetch_one(&dst_pool)
        .await
        .expect("lembaga setelah impor");
        assert_eq!(governance, "MANAGED");
        assert_eq!(owner, Some(foundation));
    })
    .await;

    // The same NIK is not duplicated; roles and students point to the foundation profile.
    assert_eq!(
        count_persons_by_nik(&dst_pool, foundation, &shared).await,
        1
    );
    let roles: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT count(*) FROM core_person_roles WHERE person_id = $1 AND scope_id = $2",
        )
        .bind(foundation_person)
        .bind(institution)
        .fetch_one(&dst_pool)
        .await
        .expect("peran terpadankan")
    })
    .await;
    assert_eq!(
        roles, 1,
        "peran orang yang dipadankan harus menunjuk profil yayasan"
    );

    // Other people from the institution come in as foundation profiles.
    let added = tenant::scope(bypass(), async {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core_persons WHERE owner_foundation_id = $1 AND full_name = 'Orang Lain'",
        )
        .bind(foundation)
        .fetch_one(&dst_pool)
        .await
        .expect("orang lain")
    })
    .await;
    assert_eq!(added, 1);
    assert!(
        report
            .sections
            .iter()
            .any(|(name, _)| name == "module:students")
    );
}

#[tokio::test]
async fn konflik_membatalkan_impor_tanpa_perubahan_lalu_dapat_diselesaikan() {
    let Some(((src, src_pool), (dst, dst_pool))) = setup().await else {
        return;
    };
    let code = format!("KF-{}", token());
    let shared = nik();
    let institution = standalone(&src_pool, &code, "Lembaga Konflik", &shared).await;
    let (foundation, _) = foundation(&dst_pool, &shared).await;
    // The same code is already used by another institution in the target installation.
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name)
             VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, 'Lembaga Pemilik Kode')",
        )
        .bind(Uuid::now_v7())
        .bind(foundation)
        .bind(&code)
        .execute(&dst_pool)
        .await
        .expect("lembaga penghalang");
    })
    .await;

    let signer = {
        let pkcs8 = hex::decode(src.config.archive_signing_key.as_deref().unwrap()).unwrap();
        Ed25519KeyPair::from_pkcs8(&pkcs8).unwrap()
    };
    let archive = org_archive::export_institution(&src, institution, &signer)
        .await
        .expect("ekspor");
    let public = hex::decode(dst.config.archive_public_key.as_deref().unwrap()).unwrap();

    let before = snapshot(&dst_pool, foundation).await;
    let err = org_join::join_archive(
        &dst,
        foundation,
        &archive.ndjson,
        &public,
        &JoinOverrides::default(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.status_and_code().1, "JOIN_CONFLICT", "{err:?}");
    assert_eq!(
        snapshot(&dst_pool, foundation).await,
        before,
        "impor berkonflik harus dibatalkan utuh"
    );

    // The operator resolves the code conflict with a new value; the import then succeeds.
    let overrides = JoinOverrides {
        code: Some(format!("KB-{}", token())),
        name: None,
    };
    let preview = org_join::preview(&dst, foundation, &archive.ndjson, &public, &overrides)
        .await
        .expect("pratinjau dengan kode baru");
    assert!(preview.conflicts.is_empty(), "{:?}", preview.conflicts);
    let report = org_join::join_archive(&dst, foundation, &archive.ndjson, &public, &overrides)
        .await
        .expect("impor dengan kode baru");
    assert_eq!(report.institution_id, institution);
    let after = snapshot(&dst_pool, foundation).await;
    assert_eq!(after[0], before[0] + 1, "satu lembaga baru ditambahkan");
}

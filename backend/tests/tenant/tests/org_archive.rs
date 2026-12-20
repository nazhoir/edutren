//! F2.03: arsip lembaga dari instalasi Yayasan. Uji memastikan arsip hanya memuat
//! data satu lembaga, tanpa rahasia, dan tanda tangan serta checksum diverifikasi.
//! Database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.

mod common;

use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::org_archive;
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use ring::signature::{Ed25519KeyPair, KeyPair};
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
        eprintln!("uji arsip lembaga dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    let config = AppConfig::from_env().expect("konfigurasi uji");
    Some((AppState::new(pool.clone(), config), pool))
}

fn nik() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("9{:015}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Yayasan dengan dua lembaga di bawahnya; masing-masing punya siswa dan pengaturan.
async fn foundation_with_two(pool: &PgPool) -> (Uuid, Uuid, Uuid) {
    let foundation = Uuid::now_v7();
    let a = Uuid::now_v7();
    let b = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Arsip')",
        )
        .bind(foundation)
        .bind(format!("YA-{}", &foundation.simple().to_string()[16..]))
        .execute(pool)
        .await
        .unwrap();
        for (id, label) in [(a, "A"), (b, "B")] {
            sqlx::query(
                "INSERT INTO core_institutions (id, foundation_id, governance_mode, category, code, name, edutren_license_token)
                 VALUES ($1, $2, 'MANAGED', 'FORMAL', $3, $4, 'EDT1.rahasia-lisensi')",
            )
            .bind(id)
            .bind(foundation)
            .bind(format!("ORG-{label}-{}", &id.simple().to_string()[16..]))
            .bind(format!("Lembaga {label}"))
            .execute(pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled, state)
                 VALUES ($1, 'INSTITUTION', $2, 'students', TRUE, 'ACTIVE')",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, $4, '2011-01-02')",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(nik())
            .bind(format!("Siswa {label}"))
            .execute(pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO core_settings (id, scope_type, scope_id, setting_key, value)
                 VALUES ($1, 'INSTITUTION', $2, 'zona_waktu', $3), ($4, 'INSTITUTION', $2, 'smtp_password', $5)",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(json!(format!("WIB-{label}")))
            .bind(Uuid::now_v7())
            .bind(json!("rahasia-smtp"))
            .execute(pool)
            .await
            .unwrap();
        }
    })
    .await;
    (foundation, a, b)
}

fn signer() -> Ed25519KeyPair {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci uji");
    Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji valid")
}

#[tokio::test]
async fn arsip_lembaga_hanya_memuat_satu_lembaga_tanpa_rahasia_dan_tertanda() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let (foundation, a, b) = foundation_with_two(&pool).await;
    let key = signer();

    let archive = org_archive::export_institution(&state, a, &key)
        .await
        .expect("ekspor lembaga A");

    // Tanda tangan dan checksum lulus untuk arsip asli.
    let public = key.public_key().as_ref();
    let (manifest, sections) =
        org_archive::verify_archive(&archive.ndjson, public).expect("arsip asli terverifikasi");
    assert_eq!(manifest.institution_id, a);
    assert_eq!(manifest.format, org_archive::FORMAT);
    assert_eq!(archive.checksum.len(), 64);

    // Bagian modul dan inti hadir; bagian modul berisi siswa A saja.
    let students = sections
        .iter()
        .find(|s| s.name == "module:students")
        .expect("bagian modul students");
    let student_text = serde_json::to_string(&students.rows).unwrap();
    assert!(student_text.contains("Siswa A"), "{student_text}");
    assert!(!student_text.contains("Siswa B"), "data lembaga lain bocor");
    assert!(sections.iter().any(|s| s.name == "core:core_institutions"));
    assert!(sections.iter().any(|s| s.name == "private_file_blobs"));

    // Tanpa data lembaga lain dan tanpa rahasia.
    assert!(
        !archive.ndjson.contains(&b.to_string()),
        "ID lembaga B bocor"
    );
    assert!(!archive.ndjson.contains("Siswa B"));
    assert!(
        !archive.ndjson.contains("EDT1.rahasia-lisensi"),
        "token lisensi bocor"
    );
    assert!(!archive.ndjson.contains("edutren_license_token"));
    assert!(
        !archive.ndjson.contains("rahasia-smtp"),
        "kunci pengaturan rahasia bocor"
    );
    assert!(
        archive.ndjson.contains("WIB-A"),
        "pengaturan lembaga A ikut"
    );
    assert!(!archive.ndjson.contains("WIB-B"));

    // Arsip yang diubah sedikit pun ditolak.
    let tampered = archive.ndjson.replace("Siswa A", "Siswa X");
    let err = org_archive::verify_archive(&tampered, public).unwrap_err();
    assert_eq!(err.status_and_code().1, "ARCHIVE_SIGNATURE_INVALID");

    // Kunci lain tidak dapat memverifikasi arsip ini.
    let other = signer();
    let err =
        org_archive::verify_archive(&archive.ndjson, other.public_key().as_ref()).unwrap_err();
    assert_eq!(err.status_and_code().1, "ARCHIVE_SIGNATURE_INVALID");

    // Hanya lembaga milik yayasan yang sama yang boleh diekspor.
    let other_foundation = Uuid::now_v7();
    let err = org_archive::institution_of_foundation(&state, a, other_foundation)
        .await
        .expect_err("yayasan lain tidak boleh");
    assert_eq!(err.status_and_code().1, "INSTITUTION_NOT_FOUND");
    org_archive::institution_of_foundation(&state, a, foundation)
        .await
        .expect("yayasan pemilik boleh");
}

/// Database target: `edutren_test_target` di server yang sama dengan `DATABASE_URL`.
fn target_url(source: &str) -> Option<String> {
    let (base, query) = match source.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (source, None),
    };
    let (prefix, _) = base.rsplit_once('/')?;
    let target = format!("{prefix}/edutren_test_target");
    Some(match query {
        Some(query) => format!("{target}?{query}"),
        None => target,
    })
}

/// F2.03 + F2.04: ekspor dari instalasi Yayasan, impor ke instalasi mandiri baru
/// (database terpisah), lalu jumlah baris per bagian dan digest modul harus sama.
#[tokio::test]
async fn arsip_diekspor_lalu_diimpor_ke_instalasi_mandiri_baru() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let Ok(source_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let Some(url) = target_url(&source_url) else {
        return;
    };
    let target_pool = match create_pg_pool(&url, 5).await {
        Ok(pool) => pool,
        Err(err) => {
            eprintln!("uji dua basis data dilewati: database target tidak tersedia ({err})");
            return;
        }
    };
    // Migrasi memakai peran pemilik bila tersedia (`EDUTREN_TEST_MIGRATE_URL`), dengan nama
    // database target.
    let migrate_url = std::env::var("EDUTREN_TEST_MIGRATE_URL")
        .ok()
        .and_then(|raw| target_url(&raw))
        .unwrap_or_else(|| url.clone());
    let migrate_pool = create_pg_pool(&migrate_url, 1)
        .await
        .expect("koneksi migrasi target");
    sqlx::migrate!("../../migrations")
        .run(&migrate_pool)
        .await
        .expect("migrasi database target");
    migrate_pool.close().await;
    let target_state = AppState::new(
        target_pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );

    let (foundation, a, b) = foundation_with_two(&pool).await;
    let key = signer();
    let public = key.public_key().as_ref().to_vec();
    let archive = org_archive::export_institution(&state, a, &key)
        .await
        .expect("ekspor dari instalasi yayasan");

    // Impor pertama.
    let report = org_archive::import_archive(&target_state, &archive.ndjson, &public)
        .await
        .expect("impor ke instalasi mandiri");
    assert_eq!(report.institution_id, a);

    // Lembaga kini mandiri dan tidak merujuk yayasan asal.
    let (governance, foundation_ref): (String, Option<Uuid>) = tenant::scope(bypass(), async {
        sqlx::query_as("SELECT governance_mode, foundation_id FROM core_institutions WHERE id = $1")
            .bind(a)
            .fetch_one(&target_pool)
            .await
            .expect("lembaga terimpor")
    })
    .await;
    assert_eq!(governance, "STANDALONE");
    assert_eq!(foundation_ref, None);
    let _ = foundation;

    // Jumlah baris per bagian di target sama dengan manifest arsip.
    let re_exported = tenant::scope(
        TenantContext {
            institution_id: Some(a),
            ..TenantContext::default()
        },
        org_archive::collect_sections(&target_state, a),
    )
    .await
    .expect("baca ulang target");
    for digest in &archive.manifest.sections {
        let target_rows = re_exported
            .iter()
            .find(|s| s.name == digest.name)
            .map(|s| s.rows.len())
            .unwrap_or(usize::MAX);
        assert_eq!(target_rows, digest.rows, "baris bagian {}", digest.name);
    }
    // Digest data modul identik: tidak ada kolom yang diubah impor.
    let students_digest = |sections: &[org_archive::Section]| {
        let rows = &sections
            .iter()
            .find(|s| s.name == "module:students")
            .unwrap()
            .rows;
        serde_json::to_string(rows).unwrap()
    };
    let source_students = tenant::scope(
        TenantContext {
            institution_id: Some(a),
            ..TenantContext::default()
        },
        org_archive::collect_sections(&state, a),
    )
    .await
    .expect("baca ulang sumber");
    assert_eq!(
        students_digest(&source_students),
        students_digest(&re_exported)
    );

    // Data lembaga lain tidak ikut.
    let stray: i64 = tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT count(*) FROM core_institutions WHERE id = $1")
            .bind(b)
            .fetch_one(&target_pool)
            .await
            .unwrap()
    })
    .await;
    assert_eq!(stray, 0, "lembaga B tidak boleh ikut impor");

    // Impor ulang tidak menggandakan data.
    let again = org_archive::import_archive(&target_state, &archive.ndjson, &public)
        .await
        .expect("impor ulang");
    assert!(
        again.sections.iter().all(|(_, n)| *n == 0),
        "{:?}",
        again.sections
    );

    // Target yang sudah berisi yayasan tidak menerima arsip lembaga.
    let foundation_target = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_foundations (id, code, name) VALUES ($1, $2, 'Yayasan Target')",
        )
        .bind(foundation_target)
        .bind(format!(
            "YT-{}",
            &foundation_target.simple().to_string()[16..]
        ))
        .execute(&target_pool)
        .await
        .unwrap();
    })
    .await;
    let refused = org_archive::import_archive(&target_state, &archive.ndjson, &public).await;
    // Bersihkan baris yayasan uji agar pengulangan uji tetap memulai dari target mandiri.
    tenant::scope(bypass(), async {
        sqlx::query("DELETE FROM core_foundations WHERE id = $1")
            .bind(foundation_target)
            .execute(&target_pool)
            .await
            .unwrap();
    })
    .await;
    let err = refused.expect_err("target bukan instalasi mandiri");
    assert_eq!(err.status_and_code().1, "IMPORT_TARGET_NOT_STANDALONE");
}

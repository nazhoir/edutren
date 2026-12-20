//! Runner migrasi per modul — pencatatan checksum, kunci per modul,
//! transaksi per berkas, pemetaan migrasi lama (`legacy`), dan folder modul
//! terpasang. Uji memakai database sungguhan; dilewati bila `DATABASE_URL`
//! tidak tersedia.

mod common;

use std::path::{Path, PathBuf};

use edutren_core::db::create_pg_pool;
use edutren_core::migrate;
use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji migrasi modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    // Runner migrasi modul berjalan sebagai peran migrasi (MIGRATION_DATABASE_URL di
    // produksi), bukan peran aplikasi: uji ini memakai URL yang sama dengan `common::migrate`.
    let migrate_url = std::env::var("EDUTREN_TEST_MIGRATE_URL").unwrap_or_else(|_| url.clone());
    let pool = create_pg_pool(&migrate_url, 5)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

/// Id modul dan tabel unik per uji (dibersihkan di akhir).
fn unique(name: &str) -> String {
    format!("{name}_{}", &Uuid::now_v7().simple().to_string()[16..])
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("edutren-{name}-{}", Uuid::now_v7().simple()));
    std::fs::create_dir_all(&dir).expect("folder migrasi uji");
    dir
}

fn write_migration(dir: &Path, file: &str, sql: &str) {
    std::fs::write(dir.join(file), sql).expect("berkas migrasi uji");
}

async fn cleanup(pool: &PgPool, module_id: &str, table: &str, dir: &Path) {
    let _ = sqlx::query(&format!("DROP TABLE IF EXISTS {table}"))
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM core_module_migrations WHERE module_id = $1")
        .bind(module_id)
        .execute(pool)
        .await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn runner_menerapkan_migrasi_dan_mencatat_checksum() {
    let Some(pool) = setup().await else {
        return;
    };
    let module_id = unique("uji_runner");
    let table = unique("zz_uji_runner");
    let dir = temp_dir("runner");
    write_migration(
        &dir,
        "0001_buat_tabel.sql",
        &format!("CREATE TABLE {table} (id UUID PRIMARY KEY);"),
    );

    let migrations = migrate::load_dir(&dir).expect("membaca migrasi");
    assert_eq!(migrations.len(), 1);
    assert_eq!(migrations[0].version, 1);
    assert_eq!(
        migrate::apply(&pool, &module_id, &migrations)
            .await
            .unwrap(),
        1
    );

    let recorded: (String, bool, Vec<u8>) = sqlx::query_as(
        "SELECT name, legacy, checksum FROM core_module_migrations
         WHERE module_id = $1 AND version = 1",
    )
    .bind(&module_id)
    .fetch_one(&pool)
    .await
    .expect("baris migrasi tercatat");
    assert_eq!(recorded.0, "0001_buat_tabel");
    assert!(!recorded.1);
    assert_eq!(recorded.2, migrations[0].checksum);
    assert_eq!(recorded.2.len(), 32, "sha256");

    let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(&table)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(exists, "tabel modul dibuat");

    // Penerapan ulang tidak menjalankan apa pun lagi.
    assert_eq!(
        migrate::apply(&pool, &module_id, &migrations)
            .await
            .unwrap(),
        0
    );

    cleanup(&pool, &module_id, &table, &dir).await;
}

#[tokio::test]
async fn checksum_berubah_ditolak() {
    let Some(pool) = setup().await else {
        return;
    };
    let module_id = unique("uji_checksum");
    let table = unique("zz_uji_checksum");
    let dir = temp_dir("checksum");
    write_migration(
        &dir,
        "0001_buat_tabel.sql",
        &format!("CREATE TABLE {table} (id UUID PRIMARY KEY);"),
    );
    let migrations = migrate::load_dir(&dir).expect("membaca migrasi");
    migrate::apply(&pool, &module_id, &migrations)
        .await
        .expect("penerapan pertama");

    write_migration(
        &dir,
        "0001_buat_tabel.sql",
        &format!("CREATE TABLE {table} (id UUID PRIMARY KEY, catatan TEXT);"),
    );
    let changed = migrate::load_dir(&dir).expect("membaca migrasi berubah");
    let error = migrate::apply(&pool, &module_id, &changed)
        .await
        .expect_err("checksum berubah harus ditolak");
    assert!(
        matches!(error, AppError::Conflict { code, .. } if code == "MODULE_MIGRATION_CHECKSUM"),
        "galat checksum: {error}"
    );

    cleanup(&pool, &module_id, &table, &dir).await;
}

#[tokio::test]
async fn migrasi_gagal_tidak_meninggalkan_catatan() {
    let Some(pool) = setup().await else {
        return;
    };
    let module_id = unique("uji_gagal");
    let table = unique("zz_uji_gagal");
    let dir = temp_dir("gagal");
    write_migration(&dir, "0001_rusak.sql", "CREATE TABLE rusak (");

    let migrations = migrate::load_dir(&dir).expect("membaca migrasi");
    let error = migrate::apply(&pool, &module_id, &migrations)
        .await
        .expect_err("SQL rusak harus gagal");
    assert!(
        matches!(error, AppError::BadRequest { code, .. } if code == "MODULE_MIGRATION_FAILED"),
        "galat penerapan: {error}"
    );

    let recorded: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core_module_migrations WHERE module_id = $1")
            .bind(&module_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(recorded, 0, "transaksi per berkas dibatalkan");

    cleanup(&pool, &module_id, &table, &dir).await;
}

#[tokio::test]
async fn migrasi_lama_dicatat_legacy_pada_modul_pemilik() {
    let Some(pool) = setup().await else {
        return;
    };
    let migrator = sqlx::migrate!("../../migrations");
    migrate::backfill_legacy(&pool, &migrator)
        .await
        .expect("backfill legacy");
    // Idempoten: pemanggilan berikutnya tidak menambah baris.
    assert_eq!(migrate::backfill_legacy(&pool, &migrator).await.unwrap(), 0);

    let academic_legacy: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_module_migrations WHERE module_id = 'academic' AND legacy",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(academic_legacy > 0, "migrasi tabel academic dipetakan");

    let core_legacy: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core_module_migrations WHERE module_id = 'core' AND legacy",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(core_legacy > 0, "migrasi inti ditandai core");

    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM core_module_migrations WHERE legacy")
        .fetch_one(&pool)
        .await
        .unwrap();
    let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, applied, "setiap migrasi inti punya catatan legacy");
}

#[tokio::test]
async fn folder_modul_terpasang_diterapkan() {
    let Some(pool) = setup().await else {
        return;
    };
    let module_id = unique("uji_terpasang");
    let table = unique("zz_uji_terpasang");
    let root = temp_dir("terpasang");
    let module_dir = root.join(&module_id);
    std::fs::create_dir_all(&module_dir).unwrap();
    write_migration(
        &module_dir,
        "0001_buat_tabel.sql",
        &format!("CREATE TABLE {table} (id UUID PRIMARY KEY);"),
    );

    assert_eq!(
        migrate::apply_installed(&pool, &root).await.unwrap(),
        1,
        "migrasi modul terpasang diterapkan"
    );
    assert_eq!(migrate::apply_installed(&pool, &root).await.unwrap(), 0);
    // Folder yang belum ada berarti tidak ada modul membawa migrasi.
    assert_eq!(
        migrate::apply_installed(&pool, &root.join("tidak-ada"))
            .await
            .unwrap(),
        0
    );

    cleanup(&pool, &module_id, &table, &root).await;
}

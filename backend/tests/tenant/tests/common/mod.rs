//! Pembantu bersama uji tenant.
//!
//! Migrasi dijalankan dengan `EDUTREN_TEST_MIGRATE_URL` (peran pemilik skema), bila di-set;
//! jika tidak, memakai `DATABASE_URL`. Dengan begitu koneksi uji dapat memakai peran
//! `edutren_app` (non-owner) tanpa gagal saat migrasi.
#![allow(dead_code)]

use edutren_core::db::create_pg_pool;

pub async fn migrate(app_url: &str) {
    let url = std::env::var("EDUTREN_TEST_MIGRATE_URL").unwrap_or_else(|_| app_url.to_string());
    let pool = create_pg_pool(&url, 1)
        .await
        .expect("koneksi migrasi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    pool.close().await;
}

/// Pool peran migrasi (pemilik skema) untuk fixture yang meniru langkah migrasi,
/// mis. membuat skema dan tabel paket. Memakai `EDUTREN_TEST_MIGRATE_URL`, lalu `DATABASE_URL`.
pub async fn owner_pool() -> sqlx::PgPool {
    let url = std::env::var("EDUTREN_TEST_MIGRATE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .expect("URL basis data uji");
    create_pg_pool(&url, 2)
        .await
        .expect("koneksi pemilik skema uji")
}

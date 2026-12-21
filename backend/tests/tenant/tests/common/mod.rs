//! Shared helpers for tenant tests.
//!
//! Migrations run with `EDUTREN_TEST_MIGRATE_URL` (the schema owner role) when it is set;
//! otherwise `DATABASE_URL` is used. That way test connections can use the
//! `edutren_app` (non-owner) role without failing during migration.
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

/// Migration role pool (schema owner) for fixtures that mimic migration steps,
/// e.g. creating package schemas and tables. Uses `EDUTREN_TEST_MIGRATE_URL`, then `DATABASE_URL`.
pub async fn owner_pool() -> sqlx::PgPool {
    let url = std::env::var("EDUTREN_TEST_MIGRATE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .expect("URL basis data uji");
    create_pg_pool(&url, 2)
        .await
        .expect("koneksi pemilik skema uji")
}

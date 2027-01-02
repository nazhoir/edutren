//! Shared helpers for tenant tests.
//!
//! Migrations run with `EDUTREN_TEST_MIGRATE_URL` (the schema owner role) when it is set;
//! otherwise `DATABASE_URL` is used. That way test connections can use the
//! `edutren_app` (non-owner) role without failing during migration.
#![allow(dead_code)]

use edutren_core::db::create_pg_pool;

pub async fn migrate(app_url: &str) {
    let url = std::env::var("EDUTREN_TEST_MIGRATE_URL").unwrap_or_else(|_| app_url.to_string());
    let pool = edutren_core::db::create_migration_pool(&url)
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

/// Security settings are one global row and test binaries run side by side. Whoever changes the
/// row, or counts on its values, holds this lock; it is released when the connection is dropped.
pub async fn lock_security_settings() -> Option<sqlx::PgConnection> {
    use sqlx::Connection;
    let _ = dotenvy::from_filename("../../.env");
    let url = std::env::var("DATABASE_URL").ok()?;
    let mut conn = sqlx::PgConnection::connect(&url)
        .await
        .expect("koneksi kunci setelan");
    sqlx::query("SELECT pg_advisory_lock(hashtext('edutren_test_security_settings'))")
        .execute(&mut conn)
        .await
        .expect("kunci setelan keamanan");
    Some(conn)
}

/// An institution without a Foundation, for tests whose rows refer to the institution itself.
#[allow(dead_code)]
pub async fn insert_school(pool: &sqlx::PgPool, id: uuid::Uuid) {
    sqlx::query(
        "INSERT INTO core_institutions (id, governance_mode, category, code, name)
         VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji')",
    )
    .bind(id)
    .bind(format!("U{}", &id.simple().to_string()[16..]))
    .execute(pool)
    .await
    .expect("lembaga uji");
}

/// A folder of its own for the private files of one test run.
#[allow(dead_code)]
pub fn private_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("edutren-uji-{}", uuid::Uuid::now_v7().simple()))
}

/// Upload body of the smallest picture that passes the content check.
#[allow(dead_code)]
pub fn proof(purpose: &str) -> serde_json::Value {
    serde_json::json!({
        "purpose": purpose, "file_name": "bukti.png", "mime_type": "image/png",
        "content_base64": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
    })
}

/// What a record keeps of an uploaded file.
#[allow(dead_code)]
pub fn file_ref(uploaded: &serde_json::Value) -> String {
    format!("file:{}", uploaded["id"].as_str().expect("id berkas"))
}

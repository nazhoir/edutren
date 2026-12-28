//! F3.05: per-module database roles. Tests: a module process cannot read other modules' schemas, and cannot
//! read the core credential tables.
//!
//! Needs module roles already created with `infra/postgres/module-db-roles.sh` in the test database, and
//! `EDUTREN_MODULE_DB_SECRET` (the same secret as the script). Without both, the test is skipped.

use edutren_core::module_db::module_database_url;
use sqlx::{Connection, PgConnection};

const SQLSTATE_INSUFFICIENT_PRIVILEGE: &str = "42501";

async fn peran_modul(modul: &str) -> Option<PgConnection> {
    let _ = dotenvy::from_filename("../../.env");
    let (Ok(url), Ok(secret)) = (
        std::env::var("DATABASE_URL"),
        std::env::var("EDUTREN_MODULE_DB_SECRET"),
    ) else {
        eprintln!(
            "uji isolasi modul dilewati: DATABASE_URL atau EDUTREN_MODULE_DB_SECRET tidak di-set"
        );
        return None;
    };
    let url = module_database_url(&url, modul, &secret).expect("URL peran modul");
    Some(
        PgConnection::connect(&url)
            .await
            .expect("koneksi peran modul"),
    )
}

fn sqlstate(err: &sqlx::Error) -> Option<String> {
    err.as_database_error()
        .and_then(|db| db.code().map(|code| code.to_string()))
}

#[tokio::test]
async fn peran_modul_tidak_bisa_membaca_skema_modul_lain() {
    let Some(mut conn) = peran_modul("academic").await else {
        return;
    };

    // Its own schema can be read.
    let own: i64 = sqlx::query_scalar("SELECT count(*) FROM m_academic.pt_tracer_studies")
        .fetch_one(&mut conn)
        .await
        .expect("skema sendiri harus dapat dibaca");
    assert!(own >= 0);

    // Other modules' schemas are rejected.
    let err =
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM m_discipline.saf_discipline_points")
            .fetch_one(&mut conn)
            .await
            .expect_err("skema modul lain harus ditolak");
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some(SQLSTATE_INSUFFICIENT_PRIVILEGE),
        "galat tak terduga: {err}"
    );
}

#[tokio::test]
async fn peran_modul_tidak_bisa_membaca_tabel_kredensial_inti() {
    let Some(mut conn) = peran_modul("academic").await else {
        return;
    };
    let err = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core_users")
        .fetch_one(&mut conn)
        .await
        .expect_err("tabel kredensial inti harus ditolak");
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some(SQLSTATE_INSUFFICIENT_PRIVILEGE),
        "galat tak terduga: {err}"
    );
}

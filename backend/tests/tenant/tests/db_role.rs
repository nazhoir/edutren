//! F1.01: `DATABASE_URL` role attribute check at production start.
//! Skipped without `DATABASE_URL`.
mod common;

use edutren_core::db::{app_role_privilege_issues, create_pg_pool};

#[tokio::test]
async fn atribut_peran_basis_data_dilaporkan_sesuai_pg_roles() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let pool = create_pg_pool(&url, 2).await.expect("koneksi database uji");
    common::migrate(&url).await;

    let (name, superuser, bypass): (String, bool, bool) = sqlx::query_as(
        "SELECT rolname::text, rolsuper, rolbypassrls FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&pool)
    .await
    .expect("atribut peran");
    let issues = app_role_privilege_issues(&pool).await.expect("pemeriksaan");

    assert_eq!(
        issues.iter().any(|m| m.contains("superuser")),
        superuser,
        "{issues:?}"
    );
    assert_eq!(
        issues.iter().any(|m| m.contains("BYPASSRLS")),
        bypass,
        "{issues:?}"
    );
    // A production-like application role (`--prod-roles`) must pass without notes.
    if name == "edutren_app" {
        assert!(issues.is_empty(), "edutren_app wajib lolos: {issues:?}");
    }
    // Messages never contain the role name.
    assert!(issues.iter().all(|m| !m.contains(&name)), "{issues:?}");
}

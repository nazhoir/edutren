//! NDJSON archive, permanent deletion, and restore of module data per
//! workspace. The tests use a real database; skipped when `DATABASE_URL`
//! is unavailable.

mod common;

use edutren_core::archive;
use edutren_core::db::create_pg_pool;
use edutren_core::registry::ScopeType;
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

/// Context of the data-owning institution: archive handlers run under the admin's `tenant_scope`.
fn inst(scope: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope),
        bypass: false,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji arsip dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

fn nik() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("7{:015}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// A new institution + `jumlah` students.
async fn workspace(pool: &PgPool, jumlah: usize) -> Uuid {
    let scope = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Arsip')",
        )
        .bind(scope)
        .bind(format!("ARS-{}", &scope.simple().to_string()[16..]))
        .execute(pool)
        .await
        .unwrap();
        for _ in 0..jumlah {
            sqlx::query(
                "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Arsip', '2011-01-02')",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .bind(nik())
            .execute(pool)
            .await
            .unwrap();
        }
    })
    .await;
    scope
}

async fn student_count(pool: &PgPool, scope: Uuid) -> i64 {
    tenant::scope(
        bypass(),
        sqlx::query_scalar("SELECT count(*) FROM mod_students WHERE scope_id = $1")
            .bind(scope)
            .fetch_one(pool),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn arsip_purge_impor_roundtrip_dan_idempoten() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = workspace(&pool, 2).await;
    let other = workspace(&pool, 1).await;

    let export = tenant::scope(
        inst(scope),
        archive::export(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("ekspor modul students");
    let students = export
        .manifest
        .tables
        .iter()
        .find(|table| table.name == "mod_students")
        .expect("mod_students tercatat di manifest");
    assert_eq!(students.rows, 2);
    assert_eq!(students.sha256.len(), 64);
    assert_eq!(export.checksum.len(), 64);
    assert!(
        export
            .ndjson
            .starts_with("{\"format\":\"edutren-archive/1\"")
    );

    let deleted = tenant::scope(
        inst(scope),
        archive::purge(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("hapus permanen");
    let removed: i64 = deleted
        .iter()
        .filter(|(table, _)| table == "mod_students")
        .map(|(_, rows)| *rows)
        .sum();
    assert_eq!(removed, 2);
    assert_eq!(student_count(&pool, scope).await, 0, "data modul terhapus");
    assert_eq!(
        student_count(&pool, other).await,
        1,
        "ruang kerja lain tidak tersentuh"
    );

    let report = tenant::scope(inst(scope), archive::import(&pool, &export.ndjson))
        .await
        .expect("impor arsip");
    assert_eq!(
        report
            .iter()
            .find(|(table, _)| table == "mod_students")
            .map(|(_, rows)| *rows),
        Some(2),
        "baris dipulihkan"
    );
    assert_eq!(student_count(&pool, scope).await, 2);

    // Table content is identical to the archive: per-table hashes are equal.
    let restored = tenant::scope(
        inst(scope),
        archive::export(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("ekspor ulang");
    for digest in &export.manifest.tables {
        let after = restored
            .manifest
            .tables
            .iter()
            .find(|table| table.name == digest.name)
            .expect("tabel tetap ada");
        assert_eq!(after.rows, digest.rows, "jumlah baris {}", digest.name);
        assert_eq!(after.sha256, digest.sha256, "hash tabel {}", digest.name);
    }

    // Importing again does not duplicate data.
    let again = tenant::scope(inst(scope), archive::import(&pool, &export.ndjson))
        .await
        .expect("impor ulang");
    assert!(
        again.iter().all(|(_, rows)| *rows == 0),
        "impor harus idempoten: {again:?}"
    );
    assert_eq!(student_count(&pool, scope).await, 2);
}

#[tokio::test]
async fn arsip_ruang_kerja_lain_dan_checksum_berubah_ditolak() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = workspace(&pool, 1).await;
    let other = workspace(&pool, 0).await;
    let export = tenant::scope(
        inst(scope),
        archive::export(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("ekspor");

    // The manifest is changed to another workspace: rows still belong to the original workspace.
    let mut lines = export.ndjson.lines();
    let manifest = lines
        .next()
        .expect("manifest")
        .replace(&scope.to_string(), &other.to_string());
    let forged = format!("{manifest}\n{}\n", lines.collect::<Vec<_>>().join("\n"));
    let error = tenant::scope(inst(scope), archive::import(&pool, &forged))
        .await
        .expect_err("ruang kerja lain harus ditolak");
    assert!(
        matches!(error, edutren_shared::AppError::BadRequest { code, .. }
            if code == "ARCHIVE_SCOPE_MISMATCH"),
        "galat ruang kerja: {error}"
    );

    // Table content is changed without updating the manifest.
    let ndjson = export.ndjson.replacen(
        "\"full_name\":\"Siswa Arsip\"",
        "\"full_name\":\"Diubah\"",
        1,
    );
    let error = tenant::scope(inst(scope), archive::import(&pool, &ndjson))
        .await
        .expect_err("checksum berubah harus ditolak");
    assert!(
        matches!(error, edutren_shared::AppError::Conflict { code, .. }
            if code == "ARCHIVE_CHECKSUM"),
        "galat checksum: {error}"
    );

    // A foreign format is rejected before writing.
    let manifest = export
        .ndjson
        .lines()
        .next()
        .expect("manifest")
        .replace("edutren-archive/1", "edutren-archive/2");
    let error = tenant::scope(
        inst(scope),
        archive::import(&pool, &format!("{manifest}\n")),
    )
    .await
    .expect_err("format asing ditolak");
    assert!(
        matches!(error, edutren_shared::AppError::BadRequest { code, .. }
        if code == "ARCHIVE_FORMAT_UNSUPPORTED"),
        "galat format: {error}"
    );

    // An unknown module is not exported and deletes nothing.
    let error = tenant::scope(
        inst(scope),
        archive::export(&pool, ScopeType::Institution, scope, "tidak_ada"),
    )
    .await
    .expect_err("modul asing ditolak");
    assert!(
        matches!(error, edutren_shared::AppError::NotFound { code, .. }
        if code == "MODULE_UNKNOWN")
    );
    assert_eq!(student_count(&pool, scope).await, 1);
}

//! F2.01: uninstall a module only when there is no data; disabling is always allowed; after a
//! purge, uninstalling succeeds. Real database; skipped when `DATABASE_URL` is
//! unavailable.

mod common;

use edutren_core::archive;
use edutren_core::db::create_pg_pool;
use edutren_core::registry::{ModuleRegistry, ScopeType};
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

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
        eprintln!("uji copot modul dilewati: DATABASE_URL tidak di-set");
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
    format!("8{:015}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// A new institution with the `students` module installed (a direct registry row).
async fn workspace(pool: &PgPool, siswa: usize) -> Uuid {
    let scope = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Copot')",
        )
        .bind(scope)
        .bind(format!("CPT-{}", &scope.simple().to_string()[16..]))
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO core_workspace_modules
                 (id, scope_type, scope_id, module_code, is_enabled, state)
             VALUES ($1, 'INSTITUTION', $2, 'students', TRUE, 'ACTIVE')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(pool)
        .await
        .unwrap();
        for _ in 0..siswa {
            sqlx::query(
                "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
                 VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Copot', '2011-01-02')",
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

async fn installed_row(pool: &PgPool, scope: Uuid) -> i64 {
    tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT count(*) FROM core_workspace_modules
             WHERE scope_id = $1 AND module_code = 'students'",
        )
        .bind(scope)
        .fetch_one(pool),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn copot_ditolak_saat_modul_berdata_lalu_berhasil_setelah_purge() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = workspace(&pool, 2).await;
    let other = workspace(&pool, 1).await;
    let registry = ModuleRegistry::new(pool.clone());

    // A module with data: the handler rejects with MODULE_HAS_DATA based on this count.
    let counts = tenant::scope(
        inst(scope),
        archive::data_counts(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("hitung data");
    assert_eq!(counts, vec![("mod_students".to_string(), 2)]);

    // Disabling is always allowed even with data; the row stays.
    tenant::scope(
        inst(scope),
        registry.disable_module(ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("nonaktif");
    assert_eq!(installed_row(&pool, scope).await, 1);

    // Setelah arsip dan hapus permanen, copot berhasil.
    let export = tenant::scope(
        inst(scope),
        archive::export(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("arsip");
    assert_eq!(
        export.manifest.tables.iter().map(|t| t.rows).sum::<i64>(),
        2
    );
    tenant::scope(
        inst(scope),
        archive::purge(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("hapus permanen");
    let counts = tenant::scope(
        inst(scope),
        archive::data_counts(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("hitung ulang");
    assert!(counts.is_empty(), "{counts:?}");

    tenant::scope(
        inst(scope),
        registry.uninstall_module(ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("copot setelah purge");
    assert_eq!(
        installed_row(&pool, scope).await,
        0,
        "baris registri dihapus"
    );

    // Uninstall again: the module is no longer installed.
    let again = tenant::scope(
        inst(scope),
        registry.uninstall_module(ScopeType::Institution, scope, "students"),
    )
    .await
    .expect_err("modul sudah dicopot");
    assert_eq!(again.status_and_code().1, "MODULE_NOT_INSTALLED");

    // Other workspaces are not touched.
    assert_eq!(installed_row(&pool, other).await, 1);
}

#[tokio::test]
async fn copot_modul_tanpa_data_langsung_berhasil() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = workspace(&pool, 0).await;
    let registry = ModuleRegistry::new(pool.clone());
    let counts = tenant::scope(
        inst(scope),
        archive::data_counts(&pool, ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("hitung data");
    assert!(counts.is_empty());
    tenant::scope(
        inst(scope),
        registry.uninstall_module(ScopeType::Institution, scope, "students"),
    )
    .await
    .expect("copot tanpa data");
    assert_eq!(installed_row(&pool, scope).await, 0);
}

/// Facets have no tables of their own, but the parent tables they own are still counted:
/// a facet with data (here `admissions` with SPMB waves) may not be uninstalled (K-67).
#[tokio::test]
async fn faset_berdata_dihitung_dari_tabel_induk_miliknya() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = workspace(&pool, 0).await;
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO m_students.ppdb_waves
                 (id, scope_type, scope_id, name, track, opens_on, closes_on, quota)
             VALUES ($1, 'INSTITUTION', $2, 'Gelombang 1', 'REGULER', '2027-01-01', '2027-02-01', 30)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .execute(&pool)
        .await
        .unwrap();
    })
    .await;

    let counts = tenant::scope(
        inst(scope),
        archive::data_counts(&pool, ScopeType::Institution, scope, "admissions"),
    )
    .await
    .expect("hitung data faset");
    assert_eq!(counts, vec![("ppdb_waves".to_string(), 1)]);

    // Other facets whose tables are empty can still be uninstalled.
    let empty = tenant::scope(
        inst(scope),
        archive::data_counts(&pool, ScopeType::Institution, scope, "timetable"),
    )
    .await
    .expect("hitung data faset kosong");
    assert!(empty.is_empty(), "{empty:?}");
}

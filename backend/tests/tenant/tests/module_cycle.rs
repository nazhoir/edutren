//! F3.09: per-module lifecycle on a clean database. For every built-in module that applies to
//! a standalone institution: install, disable, reinstall, then uninstall. Every step checks the module status
//! and that a module without data (empty `data_counts`) can be uninstalled. All failures are collected and then
//! reported together.
//! Real database; skipped when `DATABASE_URL` is unavailable.

mod common;

use edutren_core::archive;
use edutren_core::db::create_pg_pool;
use edutren_core::module_catalog;
use edutren_core::registry::{ModuleRegistry, ScopeType};
use edutren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn scoped(institution: Uuid) -> TenantContext {
    TenantContext {
        institution_id: Some(institution),
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji siklus modul dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    common::migrate(&url).await;
    Some(pool)
}

/// A new standalone institution and an installing user for one module.
async fn fresh_institution(pool: &PgPool) -> (Uuid, Uuid) {
    let scope = Uuid::now_v7();
    let actor = Uuid::now_v7();
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash, is_active, is_superadmin)
             VALUES ($1, $2, 'Pemasang Siklus', 'x', TRUE, FALSE)",
        )
        .bind(actor)
        .bind(format!("siklus-{}@uji.test", actor.simple()))
        .execute(pool)
        .await
        .expect("pengguna uji");
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Siklus Modul')",
        )
        .bind(scope)
        .bind(format!("SIK-{}", &scope.simple().to_string()[16..]))
        .execute(pool)
        .await
        .expect("lembaga uji");
    })
    .await;
    (scope, actor)
}

async fn cycle_one(pool: &PgPool, registry: &ModuleRegistry, module: &str) -> Result<(), String> {
    let (scope, actor) = fresh_institution(pool).await;
    let ctx = scoped(scope);
    let fail = |step: &str, err: &dyn std::fmt::Display| format!("{module}: {step}: {err}");

    // Install (pulling in required dependencies if any).
    tenant::scope(
        ctx,
        registry.install_many(ScopeType::Institution, scope, &[module], actor, None),
    )
    .await
    .map_err(|e| fail("pasang", &e.status_and_code().1))?;
    let enabled = registry
        .enabled_ids(ScopeType::Institution, scope)
        .await
        .map_err(|e| fail("baca aktif", &e.status_and_code().1))?;
    if !enabled.iter().any(|id| id == module) {
        return Err(fail("pasang", &"modul tidak aktif setelah pasang"));
    }

    // Disable: the status goes down, data is still counted (module without data).
    tenant::scope(
        ctx,
        registry.disable_module(ScopeType::Institution, scope, module),
    )
    .await
    .map_err(|e| fail("nonaktifkan", &e.status_and_code().1))?;
    let enabled = registry
        .enabled_ids(ScopeType::Institution, scope)
        .await
        .map_err(|e| fail("baca aktif", &e.status_and_code().1))?;
    if enabled.iter().any(|id| id == module) {
        return Err(fail("nonaktifkan", &"modul masih aktif"));
    }

    // Pasang ulang: instalasi bersih kedua tetap berhasil.
    tenant::scope(
        ctx,
        registry.install_many(ScopeType::Institution, scope, &[module], actor, None),
    )
    .await
    .map_err(|e| fail("pasang ulang", &e.status_and_code().1))?;

    // Uninstall: only when there is no data yet.
    let counts = archive::data_counts(pool, ScopeType::Institution, scope, module)
        .await
        .map_err(|e| fail("hitung data", &e.status_and_code().1))?;
    if !counts.is_empty() {
        return Err(fail("hitung data", &format!("{counts:?} (harus kosong)")));
    }
    tenant::scope(
        ctx,
        registry.uninstall_module(ScopeType::Institution, scope, module),
    )
    .await
    .map_err(|e| fail("copot", &e.status_and_code().1))?;
    let enabled = registry
        .enabled_ids(ScopeType::Institution, scope)
        .await
        .map_err(|e| fail("baca aktif", &e.status_and_code().1))?;
    if enabled.iter().any(|id| id == module) {
        return Err(fail("copot", &"modul masih aktif setelah copot"));
    }
    Ok(())
}

#[tokio::test]
async fn siklus_pasang_nonaktif_copot_per_modul_pada_basis_data_bersih() {
    let Some(pool) = setup().await else {
        return;
    };
    let registry = ModuleRegistry::new(pool.clone());

    let candidates: Vec<String> = module_catalog::builtin()
        .iter()
        .map(|manifest| manifest.id.clone())
        .collect();
    assert!(
        candidates.len() >= 30,
        "katalog bawaan {} modul",
        candidates.len()
    );

    // Modules that do not apply to a FORMAL standalone institution are skipped (category/capability), not failed.
    let mut tested = 0usize;
    let mut skipped = Vec::new();
    let mut failures = Vec::new();
    for module in &candidates {
        let (scope, _) = fresh_institution(&pool).await;
        let applicable = tenant::scope(
            scoped(scope),
            registry.plan_install(ScopeType::Institution, scope, &[module.as_str()], None),
        )
        .await;
        match applicable {
            Err(err) if err.status_and_code().1 == "MODULE_NOT_APPLICABLE" => {
                skipped.push(module.clone());
                continue;
            }
            Err(err) => {
                failures.push(format!(
                    "{module}: rencana pasang: {}",
                    err.status_and_code().1
                ));
                continue;
            }
            Ok(_) => {}
        }
        tested += 1;
        if let Err(message) = cycle_one(&pool, &registry, module).await {
            failures.push(message);
        }
    }

    eprintln!(
        "siklus modul: diuji {tested}, dilewati (tak berlaku) {}",
        skipped.len()
    );
    assert!(tested >= 20, "modul yang diuji: {tested}");
    assert!(
        failures.is_empty(),
        "siklus gagal untuk {} modul (dilewati tak berlaku: {}):\n{}",
        failures.len(),
        skipped.len(),
        failures.join("\n")
    );
}

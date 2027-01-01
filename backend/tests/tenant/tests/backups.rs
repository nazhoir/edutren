//! What a workspace backup holds: every table is either in it or left out on purpose, detail rows
//! come along with their parent, and neither secrets nor a neighbour's rows get in. Real database;
//! skipped when `DATABASE_URL` is unset.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use edutren_core::{
    backups::execute_backup,
    config::AppConfig,
    db::create_pg_pool,
    state::AppState,
    tenant::{self, TenantContext},
};
use serde_json::{Value, json};
use uuid::Uuid;

/// Core tables a workspace backup leaves out.
const LEFT_OUT: &[&str] = &[
    // Credentials, sessions, and one-time codes.
    "core_activation_tokens",
    "core_api_keys",
    "core_impersonations",
    "core_mfa_recovery_codes",
    "core_password_resets",
    "core_push_tokens",
    "core_refresh_tokens",
    "core_sso_auth_codes",
    "core_sso_login_tickets",
    "core_sso_sessions",
    "core_user_devices",
    "core_user_mfa",
    // Queues, logs of runs, and the archives themselves.
    "core_backups",
    "core_idempotency_keys",
    "core_integration_outbox",
    "core_job_runs",
    "core_login_attempts",
    "core_module_operations",
    "core_notification_reads",
    "core_notifications",
    "core_tenant_archives",
    // Belongs to the server, not to one workspace.
    "_sqlx_migrations",
    "core_institution_types",
    "core_instance_modules",
    "core_license_installation",
    "core_license_status",
    "core_module_catalog",
    "core_module_group_members",
    "core_module_groups",
    "core_module_migrations",
    "core_module_placements",
    "core_module_ports",
    "core_module_versions",
    "core_notification_templates",
    "core_platform_config",
    "core_scheduled_jobs",
    "core_security_settings",
    "core_update_runs",
    "core_version_state",
];

struct World {
    state: AppState,
    foundation: Uuid,
    schools: [Uuid; 2],
}

/// Two schools of one foundation, each with a pupil, a paid invoice, and accounts.
async fn setup() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji cadangan dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 4).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.private_storage_dir =
        std::env::temp_dir().join(format!("edutren-uji-{}", Uuid::now_v7()));
    let world = World {
        state: AppState::new(pool, config),
        foundation: Uuid::now_v7(),
        schools: [Uuid::now_v7(), Uuid::now_v7()],
    };
    let foundation = world.foundation;
    let tail = foundation.simple().to_string()[20..].to_string();
    world
        .run(&format!(
            "INSERT INTO core_foundations (id, code, name, edutren_license_token)
             VALUES ('{foundation}', 'C{tail}', 'Yayasan Cadangan', 'RAHASIA-lisensi')"
        ))
        .await;
    for (school, name) in world.schools.iter().zip(["Asal", "Tetangga"]) {
        let [pupil, parent, user, parent_user, invoice] = [(); 5].map(|()| Uuid::now_v7());
        for sql in [
            format!(
                "INSERT INTO core_institutions
                     (id, foundation_id, governance_mode, category, code, name, edutren_license_token)
                 VALUES ('{school}', '{foundation}', 'MANAGED', 'FORMAL', '{}{tail}', 'SMA {name}',
                         'RAHASIA-lisensi')",
                &name[..1]
            ),
            format!(
                "INSERT INTO core_persons (id, owner_institution_id, nik, full_name, birth_date)
                 VALUES ('{pupil}', '{school}', 'S{}{tail}', 'Siswa {name}', '2010-01-01'),
                        ('{parent}', '{school}', 'W{}{tail}', 'Wali {name}', '1980-01-01')",
                &name[..1],
                &name[..1]
            ),
            format!(
                "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
                 VALUES ('{user}', '{user}@uji.test', 'Admin {name}', 'RAHASIA-sandi', NULL),
                        ('{parent_user}', '{parent_user}@uji.test', 'Wali {name}',
                         'RAHASIA-sandi', '{parent}')"
            ),
            format!(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, foundation_id, institution_id, role_code)
                 VALUES (gen_random_uuid(), '{user}', 'INSTITUTION', '{foundation}', '{school}',
                         'INSTITUTION_ADMIN'),
                        (gen_random_uuid(), '{parent_user}', 'GUARDIAN', '{foundation}', '{school}',
                         'GUARDIAN')"
            ),
            format!(
                "INSERT INTO core_settings (id, scope_type, scope_id, setting_key, value)
                 VALUES (gen_random_uuid(), 'INSTITUTION', '{school}', 'uji_kop', '\"{name}\"'),
                        (gen_random_uuid(), 'INSTITUTION', '{school}', 'uji_api_token',
                         '\"RAHASIA-setelan\"')"
            ),
            format!(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, nis, full_name, birth_date, person_id)
                 VALUES ('{pupil}', 'INSTITUTION', '{school}', 'S{}{tail}', '7001', 'Siswa {name}',
                         '2010-01-01', '{pupil}')",
                &name[..1]
            ),
            format!(
                "INSERT INTO m_invoicing.mod_invoices
                     (id, scope_type, scope_id, invoice_number, student_id, total_minor)
                 VALUES ('{invoice}', 'INSTITUTION', '{school}', 'INV-{name}-{tail}', '{pupil}', 5000)"
            ),
            format!(
                "INSERT INTO m_invoicing.mod_invoice_payments
                     (id, invoice_id, amount_minor, channel, idempotency_key, paid_by_user_id,
                      receipt_number)
                 VALUES (gen_random_uuid(), '{invoice}', 5000, 'CASH', '{invoice}', '{parent_user}',
                         'KW-{name}')"
            ),
        ] {
            world.run(&sql).await;
        }
    }
    Some(world)
}

impl World {
    async fn bypass<T>(&self, work: impl Future<Output = T>) -> T {
        let context = TenantContext {
            bypass: true,
            ..TenantContext::default()
        };
        tenant::scope(context, work).await
    }

    async fn run(&self, sql: &str) {
        self.bypass(async {
            sqlx::query(sql)
                .execute(&self.state.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    /// Backs the workspace up and returns the text of every file in the ZIP.
    async fn backup(&self, scope_type: &str, scope: Uuid) -> BTreeMap<String, String> {
        let made = execute_backup(&self.state, scope_type, scope, "schedule", None)
            .await
            .unwrap();
        assert_eq!(made.status, "SUCCEEDED");
        let path = self
            .state
            .config
            .private_storage_dir
            .join("backups")
            .join(format!("{}_{scope}", scope_type.to_ascii_lowercase()))
            .join(format!("{}.zip", made.id));
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        (0..archive.len())
            .map(|at| {
                let file = archive.by_index(at).unwrap();
                let name = file.name().unwrap().into_owned();
                (name, std::io::read_to_string(file).unwrap())
            })
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.state.config.private_storage_dir);
    }
}

fn rows(files: &BTreeMap<String, String>, table: &str) -> Vec<Value> {
    files
        .get(&format!("data/{table}.json"))
        .map(|text| serde_json::from_str(text).unwrap())
        .unwrap_or_default()
}

fn column(rows: &[Value], name: &str) -> BTreeSet<String> {
    rows.iter()
        .map(|row| row[name].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn every_table_is_backed_up_or_left_out_on_purpose() {
    let Some(world) = setup().await else {
        return;
    };
    // Only modules of the catalog: other tests leave schemas of their own in this database.
    let known: Vec<String> = edutren_core::module_catalog::builtin()
        .iter()
        .map(|module| format!("m_{}", module.id))
        .chain(["public".to_string()])
        .collect();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT n.nspname || '.' || c.relname FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE c.relkind IN ('r', 'p') AND NOT c.relispartition AND n.nspname = ANY($1)",
    )
    .bind(&known)
    .fetch_all(&world.state.pool)
    .await
    .unwrap();
    assert!(tables.len() > 200, "hanya {} tabel", tables.len());

    let files = world.backup("INSTITUTION", world.schools[0]).await;
    let manifest: Value = serde_json::from_str(&files["manifest.json"]).unwrap();
    let missing: Vec<&String> = tables
        .iter()
        .filter(|table| manifest["table_counts"].get(table.as_str()).is_none())
        .filter(|table| {
            table
                .strip_prefix("public.")
                .is_none_or(|name| !LEFT_OUT.contains(&name))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "tidak ikut cadangan: {missing:?}. Tabel modul perlu scope_type dan scope_id, atau rujukan \
         wajib ke tabel modul yang memilikinya; tabel inti didaftarkan di CORE_TABLES atau LEFT_OUT."
    );
}

#[tokio::test]
async fn a_backup_holds_one_workspace_and_no_secret() {
    let Some(world) = setup().await else {
        return;
    };
    let files = world.backup("INSTITUTION", world.schools[0]).await;
    assert_eq!(
        column(&rows(&files, "public.core_institutions"), "name"),
        BTreeSet::from(["SMA Asal".to_string()])
    );
    assert_eq!(
        column(&rows(&files, "public.core_users"), "full_name"),
        BTreeSet::from(["Admin Asal".to_string(), "Wali Asal".to_string()])
    );
    assert_eq!(
        column(&rows(&files, "public.core_persons"), "full_name"),
        BTreeSet::from(["Siswa Asal".to_string(), "Wali Asal".to_string()])
    );
    assert_eq!(rows(&files, "public.core_context_memberships").len(), 2);
    assert_eq!(
        column(&rows(&files, "public.core_settings"), "setting_key"),
        BTreeSet::from(["uji_kop".to_string()])
    );
    // A payment has no scope of its own; it follows its invoice.
    let payments = rows(&files, "m_invoicing.mod_invoice_payments");
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0]["receipt_number"], "KW-Asal");
    assert_eq!(payments[0]["amount_minor"], 5000);

    let everything = files.values().cloned().collect::<String>();
    assert!(!everything.contains("RAHASIA"), "ada rahasia di cadangan");
    assert!(!everything.contains("Tetangga"), "ada data lembaga lain");
    let manifest: Value = serde_json::from_str(&files["manifest.json"]).unwrap();
    let redacted = manifest["redacted_columns"].as_array().unwrap();
    assert!(redacted.contains(&json!("public.core_users.password_hash")));

    // The foundation gets its own records, not those of its schools.
    let files = world.backup("FOUNDATION", world.foundation).await;
    assert_eq!(rows(&files, "public.core_foundations").len(), 1);
    let everything = files.values().cloned().collect::<String>();
    assert!(!everything.contains("Asal") && !everything.contains("RAHASIA"));
}

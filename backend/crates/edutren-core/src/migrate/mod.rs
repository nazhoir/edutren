//! Per-module migration runner.
//!
//! Core migrations are still run by `sqlx::migrate!` at start. Module
//! migrations are read from the `<modules_dir>/migrations/<module_id>/*.sql` folder at
//! runtime, applied one transaction per file under a per-module advisory lock,
//! and recorded in `core_module_migrations` with their checksums.
//! A changed checksum for an already applied version is rejected.
//!
//! Old migrations born in the global folder are recorded as `legacy` and
//! mapped to modules by the tables they create (manifest `data.tables`).

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use edutren_shared::AppError;
use sha2::{Digest, Sha256};
use sqlx::{Acquire, PgConnection, PgPool};

/// One module migration file already read from disk.
#[derive(Debug, Clone)]
pub struct ModuleMigration {
    pub version: i64,
    pub name: String,
    pub sql: String,
    pub checksum: Vec<u8>,
}

/// A `_sqlx_migrations` row read during backfill: version, description,
/// checksum, installed time, duration (nanoseconds).
type AppliedMigration = (i64, String, Vec<u8>, chrono::DateTime<chrono::Utc>, i64);

/// Read all `*.sql` files in one module migration folder; file names must be
/// `NNNN_name.sql` (positive number).
pub fn load_dir(dir: &Path) -> Result<Vec<ModuleMigration>, AppError> {
    let mut migrations = Vec::new();
    for entry in std::fs::read_dir(dir)
        .map_err(|err| AppError::Internal(format!("membaca folder migrasi modul: {err}")))?
    {
        let entry = entry
            .map_err(|err| AppError::Internal(format!("membaca folder migrasi modul: {err}")))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sql") || !path.is_file() {
            continue;
        }
        let (version, name) = parse_file_name(&path)?;
        let sql = std::fs::read_to_string(&path)
            .map_err(|err| AppError::Internal(format!("membaca {}: {err}", path.display())))?;
        migrations.push(ModuleMigration {
            version,
            name,
            checksum: Sha256::digest(sql.as_bytes()).to_vec(),
            sql,
        });
    }
    migrations.sort_by_key(|m| m.version);
    if let Some(pair) = migrations.windows(2).find(|w| w[0].version == w[1].version) {
        return Err(AppError::bad_request(
            "MODULE_MIGRATION_VERSION_DUPLICATE",
            format!(
                "Dua berkas migrasi memakai versi {} ({}, {}).",
                pair[0].version, pair[0].name, pair[1].name
            ),
        ));
    }
    Ok(migrations)
}

fn parse_file_name(path: &Path) -> Result<(i64, String), AppError> {
    let stem = path.file_stem().and_then(|s| s.to_str()).ok_or_else(|| {
        AppError::bad_request(
            "MODULE_MIGRATION_NAME_INVALID",
            "Nama berkas migrasi tidak valid.",
        )
    })?;
    let invalid = || {
        AppError::bad_request(
            "MODULE_MIGRATION_NAME_INVALID",
            format!("Nama berkas migrasi '{stem}' harus `NNNN_nama.sql`."),
        )
    };
    let (version, _) = stem.split_once('_').ok_or_else(invalid)?;
    let version: i64 = version.parse().map_err(|_| invalid())?;
    if version <= 0 {
        return Err(invalid());
    }
    Ok((version, stem.to_string()))
}

/// Apply module migrations. Safe to run from many instances: the session advisory
/// lock is held by one connection during application.
pub async fn apply(
    pool: &PgPool,
    module_id: &str,
    migrations: &[ModuleMigration],
) -> Result<usize, AppError> {
    if migrations.is_empty() {
        return Ok(0);
    }
    if module_id.is_empty()
        || !module_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(AppError::bad_request(
            "MODULE_ID_INVALID",
            format!("Id modul '{module_id}' tidak valid untuk nama folder migrasi."),
        ));
    }
    let mut conn = pool
        .acquire()
        .await
        .map_err(|err| AppError::Internal(format!("koneksi migrasi modul: {err}")))?;
    let lock_key = format!("edutren:module-migrations:{module_id}");
    sqlx::query("SELECT pg_advisory_lock(hashtext($1)::bigint)")
        .bind(&lock_key)
        .execute(&mut *conn)
        .await?;
    let mut result = apply_locked(&mut conn, module_id, migrations).await;
    if result.is_ok()
        && let Err(err) = grant_module_schema(&mut conn, module_id).await
    {
        result = Err(err);
    }
    // The application result is still returned even if unlock fails (the connection will be
    // released to the pool; the session lock is dropped when the connection closes).
    let _ = sqlx::query("SELECT pg_advisory_unlock(hashtext($1)::bigint)")
        .bind(&lock_key)
        .execute(&mut *conn)
        .await;
    result
}

/// Application role privileges on the `m_<module>` schema created by module migrations.
///
/// Module migrations run as the migration role (`MIGRATION_DATABASE_URL`), so package
/// tables installed at runtime are owned by that role. Without this step the
/// `edutren_app` role cannot read them. The privileges granted match the built-in schemas
/// (migration `20261210000080`). Idempotent; skipped when the schema or role does not exist.
/// `module_id` is already validated as `[a-z0-9_]` by `apply`.
pub async fn grant_module_schema(conn: &mut PgConnection, module_id: &str) -> Result<(), AppError> {
    let schema = format!("m_{module_id}");
    let ready: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = $1)
            AND EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'edutren_app')",
    )
    .bind(&schema)
    .fetch_one(&mut *conn)
    .await?;
    if !ready {
        return Ok(());
    }
    for statement in [
        format!("GRANT USAGE ON SCHEMA {schema} TO edutren_app"),
        format!(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA {schema} TO edutren_app"
        ),
        format!("GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA {schema} TO edutren_app"),
        format!(
            "ALTER DEFAULT PRIVILEGES IN SCHEMA {schema} \
             GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO edutren_app"
        ),
        format!(
            "ALTER DEFAULT PRIVILEGES IN SCHEMA {schema} \
             GRANT USAGE, SELECT ON SEQUENCES TO edutren_app"
        ),
    ] {
        sqlx::query(&statement).execute(&mut *conn).await?;
    }
    Ok(())
}

async fn apply_locked(
    conn: &mut PgConnection,
    module_id: &str,
    migrations: &[ModuleMigration],
) -> Result<usize, AppError> {
    let mut applied = 0;
    for migration in migrations {
        let existing: Option<(Vec<u8>, bool)> = sqlx::query_as(
            "SELECT checksum, legacy FROM core_module_migrations
             WHERE module_id = $1 AND version = $2",
        )
        .bind(module_id)
        .bind(migration.version)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some((checksum, legacy)) = existing {
            if legacy {
                // The same file was already run by the core runner before.
                continue;
            }
            if checksum != migration.checksum {
                return Err(AppError::conflict(
                    "MODULE_MIGRATION_CHECKSUM",
                    None,
                    format!(
                        "Migrasi modul '{module_id}' versi {} sudah diterapkan dengan isi berbeda; \
                         buat versi baru, jangan ubah berkas lama.",
                        migration.version
                    ),
                ));
            }
            continue;
        }
        let started = Instant::now();
        let mut tx = conn.begin().await?;
        // Data migrations are subject to FORCE RLS; there is no tenant context at start.
        sqlx::query("SET LOCAL app.bypass_rls = 'on'")
            .execute(&mut *tx)
            .await?;
        sqlx::raw_sql(&migration.sql)
            .execute(&mut *tx)
            .await
            .map_err(|err| {
                AppError::bad_request(
                    "MODULE_MIGRATION_FAILED",
                    format!(
                        "Migrasi modul '{module_id}' versi {} ({}) gagal: {err}",
                        migration.version, migration.name
                    ),
                )
            })?;
        sqlx::query(
            "INSERT INTO core_module_migrations
                (module_id, version, name, checksum, execution_ms)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(module_id)
        .bind(migration.version)
        .bind(&migration.name)
        .bind(&migration.checksum)
        .bind(started.elapsed().as_millis() as i32)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        applied += 1;
    }
    Ok(applied)
}

/// Record already applied global migrations as `legacy` on the module
/// that owns their tables. Run on every start; idempotent.
pub async fn backfill_legacy(
    pool: &PgPool,
    migrator: &sqlx::migrate::Migrator,
) -> Result<usize, AppError> {
    let sql_by_version: HashMap<i64, &str> = migrator
        .iter()
        .map(|m| (m.version, m.sql.as_ref()))
        .collect();
    let mut owners: HashMap<String, &'static str> = HashMap::new();
    for manifest in crate::module_catalog::builtin() {
        for table in &manifest.data.tables {
            owners
                .entry(table.name.clone())
                .or_insert(manifest.id.as_str());
        }
    }

    let applied: Vec<AppliedMigration> = sqlx::query_as(
        "SELECT version, description, checksum, installed_on, execution_time
         FROM _sqlx_migrations WHERE success ORDER BY version",
    )
    .fetch_all(pool)
    .await?;

    let mut inserted = 0;
    for (version, description, checksum, installed_on, execution_time) in applied {
        let module_id = sql_by_version
            .get(&version)
            .and_then(|sql| module_of_sql(sql, &owners))
            .unwrap_or("core");
        let result = sqlx::query(
            "INSERT INTO core_module_migrations
                (module_id, version, name, checksum, legacy, applied_at, execution_ms)
             VALUES ($1, $2, $3, $4, TRUE, $5, $6)
             ON CONFLICT (module_id, version) DO NOTHING",
        )
        .bind(module_id)
        .bind(version)
        .bind(&description)
        .bind(&checksum)
        .bind(installed_on)
        .bind((execution_time / 1_000_000) as i32)
        .execute(pool)
        .await?;
        inserted += result.rows_affected() as usize;
    }
    Ok(inserted)
}

/// The module that owns a migration: the one that creates the most tables according to the manifest.
fn module_of_sql(sql: &str, owners: &HashMap<String, &'static str>) -> Option<&'static str> {
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    for table in created_tables(sql) {
        if let Some(module) = owners.get(&table) {
            *counts.entry(module).or_default() += 1;
        }
    }
    let mut best: Option<(&'static str, usize)> = None;
    for (module, count) in counts {
        best = Some(match best {
            Some((current, current_count))
                if current_count > count || (current_count == count && current < module) =>
            {
                (current, current_count)
            }
            _ => (module, count),
        });
    }
    best.map(|(module, _)| module)
}

fn created_tables(sql: &str) -> Vec<String> {
    let mut tables = Vec::new();
    let mut rest = sql;
    while let Some(index) = rest.find("CREATE TABLE") {
        let after = rest[index + "CREATE TABLE".len()..].trim_start();
        let after = after
            .strip_prefix("IF NOT EXISTS")
            .map(str::trim_start)
            .unwrap_or(after);
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            tables.push(name);
        }
        rest = after;
    }
    tables
}

/// Apply all module migrations installed in `<root>/<module_id>/*.sql`.
/// A missing folder means no module has brought migrations yet.
pub async fn apply_installed(pool: &PgPool, root: &Path) -> Result<usize, AppError> {
    if !root.is_dir() {
        return Ok(0);
    }
    let mut dirs: Vec<_> = std::fs::read_dir(root)
        .map_err(|err| AppError::Internal(format!("membaca folder migrasi modul: {err}")))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .collect();
    dirs.sort_by_key(|entry| entry.file_name());
    let mut total = 0;
    for entry in dirs {
        let module_id = entry.file_name().to_string_lossy().to_string();
        let migrations = load_dir(&entry.path())?;
        total += apply(pool, &module_id, &migrations).await?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::{created_tables, module_of_sql, parse_file_name};
    use std::collections::HashMap;
    use std::path::Path;

    #[test]
    fn nama_berkas_migrasi_wajib_bernomor() {
        assert_eq!(
            parse_file_name(Path::new("0007_tambah_kolom.sql")).unwrap(),
            (7, "0007_tambah_kolom".to_string())
        );
        assert!(parse_file_name(Path::new("tanpa_nomor.sql")).is_err());
        assert!(parse_file_name(Path::new("0000_nol.sql")).is_err());
    }

    #[test]
    fn tabel_dibaca_dari_sql_migrasi() {
        let sql = "CREATE TABLE IF NOT EXISTS edu_rooms (id uuid);\nCREATE TABLE mod_x (id uuid);";
        assert_eq!(created_tables(sql), vec!["edu_rooms", "mod_x"]);
    }

    #[test]
    fn migrasi_dipetakan_ke_modul_pemilik_tabel() {
        let mut owners = HashMap::new();
        owners.insert("edu_rooms".to_string(), "academic");
        owners.insert("mod_students".to_string(), "students");
        let sql = "CREATE TABLE edu_rooms (id uuid); CREATE TABLE mod_students (id uuid);";
        // Tie: pick the smallest module id so the result is stable.
        assert_eq!(module_of_sql(sql, &owners), Some("academic"));
        assert_eq!(
            module_of_sql("CREATE TABLE core_users (id uuid);", &owners),
            None
        );
    }
}

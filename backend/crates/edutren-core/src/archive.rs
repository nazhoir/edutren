//! Archive, import, and permanent deletion of module data per workspace.
//!
//! The archive format follows document 09 §7: versioned NDJSON. The first manifest line
//! (`edutren-archive/1`) holds the list of tables, row counts, and the SHA-256 checksum
//! of each table's content; the following lines are `{"table": ..., "rows": [...]}`. Import
//! verifies the format, checksums, and workspace of every row before writing,
//! then uses `ON CONFLICT DO NOTHING` so it is safe to repeat.
use std::collections::{BTreeSet, VecDeque};

use chrono::{DateTime, Utc};
use edutren_shared::AppError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{db::begin_system_tx, module_catalog, registry::ScopeType};

/// Archive format marker; bump its version when the row structure changes.
pub const FORMAT: &str = "edutren-archive/1";

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TableDigest {
    pub name: String,
    pub rows: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub module: String,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub exported_at: DateTime<Utc>,
    pub tables: Vec<TableDigest>,
}

#[derive(Debug)]
pub struct Export {
    pub manifest: Manifest,
    pub ndjson: String,
    /// SHA-256 of the whole archive content, used as the storage row checksum.
    pub checksum: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 63
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Tables owned by the module according to the manifest that actually exist as tenant
/// tables (`scope_type` + `scope_id`) and are not protected.
async fn scoped_tables(pool: &PgPool, module: &str) -> Result<Vec<String>, AppError> {
    let catalog = module_catalog::builtin()
        .iter()
        .find(|m| m.id == module)
        .ok_or_else(|| {
            AppError::not_found(
                "MODULE_UNKNOWN",
                format!("Modul '{module}' tidak ada di katalog."),
            )
        })?;
    let declared: Vec<String> = catalog
        .data
        .tables
        .iter()
        .map(|t| t.name.clone())
        .filter(|name| identifier(name))
        .collect();
    if declared.is_empty() {
        return Ok(Vec::new());
    }
    let protected: BTreeSet<&str> = catalog
        .uninstall
        .as_ref()
        .map(|u| u.protected_tables.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name FROM information_schema.columns
         WHERE table_schema = ANY(current_schemas(false)) AND column_name IN ('scope_type', 'scope_id')
           AND table_name = ANY($1)
         GROUP BY table_name HAVING count(*) = 2
         ORDER BY table_name",
    )
    .bind(&declared)
    .fetch_all(pool)
    .await?;
    Ok(tables
        .into_iter()
        .filter(|name| !protected.contains(name.as_str()))
        .collect())
}

/// Sort tables so parents (referenced by FKs) always come first.
async fn parent_first(pool: &PgPool, tables: &[String]) -> Result<Vec<String>, AppError> {
    let edges: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.conrelid::regclass::text, c.confrelid::regclass::text
         FROM pg_constraint c
         WHERE c.contype = 'f'
           AND c.conrelid::regclass::text = ANY($1)
           AND c.confrelid::regclass::text = ANY($1)
           AND c.conrelid <> c.confrelid",
    )
    .bind(tables)
    .fetch_all(pool)
    .await?;
    Ok(topo_sort(tables, &edges))
}

fn topo_sort(tables: &[String], parent_child: &[(String, String)]) -> Vec<String> {
    let mut children: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    let mut pending: std::collections::BTreeMap<&str, usize> =
        tables.iter().map(|t| (t.as_str(), 0)).collect();
    for (parent, child) in parent_child {
        if pending.contains_key(parent.as_str()) && pending.contains_key(child.as_str()) {
            children.entry(parent).or_default().push(child);
            *pending.get_mut(child.as_str()).expect("tabel terdaftar") += 1;
        }
    }
    let mut ready: VecDeque<&str> = pending
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(name, _)| *name)
        .collect();
    let mut order = Vec::with_capacity(tables.len());
    while let Some(name) = ready.pop_front() {
        order.push(name.to_string());
        for child in children.get(name).cloned().unwrap_or_default() {
            let count = pending.get_mut(child).expect("tabel anak terdaftar");
            *count -= 1;
            if *count == 0 {
                ready.push_back(child);
            }
        }
    }
    // FK cycle: the rest are sorted by name so the result stays deterministic.
    let mut rest: Vec<&str> = pending
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, _)| name)
        .collect();
    rest.sort_unstable();
    order.extend(rest.into_iter().map(str::to_string));
    order
}

/// Export all module data in one workspace.
pub async fn export(
    pool: &PgPool,
    scope_type: ScopeType,
    scope_id: Uuid,
    module: &str,
) -> Result<Export, AppError> {
    let tables = parent_first(pool, &scoped_tables(pool, module).await?).await?;
    let mut digests = Vec::with_capacity(tables.len());
    let mut lines = String::new();
    let schema = format!("m_{module}");
    for table in &tables {
        // `ORDER BY to_jsonb` makes the order deterministic without assuming a PK.
        let rows: Vec<serde_json::Value> = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(x) FROM {schema}.{table} x
             WHERE x.scope_type = $1 AND x.scope_id = $2
             ORDER BY to_jsonb(x)::text"
        ))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(pool)
        .await?;
        let body = serde_json::to_string(&rows)
            .map_err(|err| AppError::Internal(format!("serialisasi arsip: {err}")))?;
        digests.push(TableDigest {
            name: table.clone(),
            rows: rows.len() as i64,
            sha256: sha256_hex(body.as_bytes()),
        });
        let line = serde_json::json!({ "table": table, "rows": rows });
        lines.push_str(&line.to_string());
        lines.push('\n');
    }
    let manifest = Manifest {
        format: FORMAT.to_string(),
        module: module.to_string(),
        scope_type: scope_type.as_str().to_string(),
        scope_id,
        exported_at: Utc::now(),
        tables: digests,
    };
    let head = serde_json::to_string(&manifest)
        .map_err(|err| AppError::Internal(format!("serialisasi manifest: {err}")))?;
    let ndjson = format!("{head}\n{lines}");
    let checksum = sha256_hex(ndjson.as_bytes());
    Ok(Export {
        manifest,
        ndjson,
        checksum,
    })
}

/// Import an archive: the format, checksums, and workspace are verified first, then
/// each table is written in one transaction with an RLS bypass.
pub async fn import(pool: &PgPool, ndjson: &str) -> Result<Vec<(String, i64)>, AppError> {
    let mut lines = ndjson.lines().filter(|line| !line.trim().is_empty());
    let head = lines.next().ok_or_else(|| {
        AppError::bad_request("ARCHIVE_EMPTY", "Arsip tidak berisi baris manifest.")
    })?;
    let manifest: Manifest = serde_json::from_str(head).map_err(|err| {
        AppError::bad_request(
            "ARCHIVE_FORMAT_INVALID",
            format!("Manifest arsip tidak terbaca: {err}"),
        )
    })?;
    if manifest.format != FORMAT {
        return Err(AppError::bad_request(
            "ARCHIVE_FORMAT_UNSUPPORTED",
            format!("Format '{}' tidak didukung.", manifest.format),
        ));
    }
    let scope_type = match manifest.scope_type.as_str() {
        "FOUNDATION" => ScopeType::Foundation,
        "INSTITUTION" => ScopeType::Institution,
        _ => {
            return Err(AppError::bad_request(
                "ARCHIVE_SCOPE_INVALID",
                "Tipe ruang kerja arsip tidak dikenal.",
            ));
        }
    };
    let expected_scope_id = manifest.scope_id.to_string();

    let mut bodies = Vec::new();
    for line in lines {
        let value: serde_json::Value = serde_json::from_str(line).map_err(|err| {
            AppError::bad_request(
                "ARCHIVE_FORMAT_INVALID",
                format!("Baris arsip tidak terbaca: {err}"),
            )
        })?;
        let table = value.get("table").and_then(|t| t.as_str()).ok_or_else(|| {
            AppError::bad_request("ARCHIVE_FORMAT_INVALID", "Baris arsip tanpa nama tabel.")
        })?;
        if !identifier(table) {
            return Err(AppError::bad_request(
                "ARCHIVE_FORMAT_INVALID",
                format!("Nama tabel '{}' tidak sah.", table),
            ));
        }
        let rows = value.get("rows").cloned().unwrap_or_default();
        let rows = rows.as_array().cloned().ok_or_else(|| {
            AppError::bad_request("ARCHIVE_FORMAT_INVALID", "Isi tabel arsip harus larik.")
        })?;
        let body = serde_json::to_string(&rows)
            .map_err(|err| AppError::Internal(format!("serialisasi arsip: {err}")))?;
        let digest = manifest
            .tables
            .iter()
            .find(|d| d.name == table)
            .ok_or_else(|| {
                AppError::bad_request(
                    "ARCHIVE_FORMAT_INVALID",
                    format!("Tabel '{table}' tidak tercatat di manifest."),
                )
            })?;
        if digest.sha256 != sha256_hex(body.as_bytes()) {
            return Err(AppError::conflict(
                "ARCHIVE_CHECKSUM",
                None,
                format!("Checksum tabel '{table}' tidak cocok dengan manifest."),
            ));
        }
        for row in &rows {
            let same_scope = row.get("scope_type").and_then(|v| v.as_str())
                == Some(scope_type.as_str())
                && row.get("scope_id").and_then(|v| v.as_str()) == Some(expected_scope_id.as_str());
            if !same_scope {
                return Err(AppError::bad_request(
                    "ARCHIVE_SCOPE_MISMATCH",
                    format!("Baris '{table}' berasal dari ruang kerja lain."),
                ));
            }
        }
        bodies.push((table.to_string(), serde_json::Value::Array(rows)));
    }

    let schema = module_catalog::builtin()
        .iter()
        .find(|m| m.id == manifest.module)
        .map(|m| format!("m_{}", m.id))
        .ok_or_else(|| {
            AppError::bad_request(
                "ARCHIVE_FORMAT_INVALID",
                format!("Modul '{}' tidak ada di katalog arsip.", manifest.module),
            )
        })?;
    let mut tx = begin_system_tx(pool).await?;
    let mut report = Vec::with_capacity(bodies.len());
    for (table, rows) in bodies {
        let qualified = format!("{schema}.{table}");
        let inserted = sqlx::query(&format!(
            "INSERT INTO {qualified} SELECT * FROM jsonb_populate_recordset(NULL::{qualified}, $1)
             ON CONFLICT DO NOTHING"
        ))
        .bind(&rows)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::bad_request(
                "ARCHIVE_IMPORT_FAILED",
                format!("Impor '{table}' gagal: {err}"),
            )
        })?;
        report.push((table, inserted.rows_affected() as i64));
    }
    tx.commit().await?;
    Ok(report)
}

/// Number of module data rows still present in one workspace (empty tables
/// are skipped). A module with data can only be disabled, not uninstalled (K-67).
pub async fn data_counts(
    pool: &PgPool,
    scope_type: ScopeType,
    scope_id: Uuid,
    module: &str,
) -> Result<Vec<(String, i64)>, AppError> {
    // Facets have no tables of their own: their data lives in the parent table they own
    // (`edutren_shared::facets`). A facet with data may only be disabled (K-67).
    let facet = edutren_shared::ModuleCode::parse(module).and_then(edutren_shared::facets::facet);
    let (schema, tables) = match facet {
        Some(facet) => (
            format!("m_{}", facet.host.as_str()),
            facet
                .tables
                .iter()
                .map(|table| (*table).to_string())
                .collect(),
        ),
        None => (format!("m_{module}"), scoped_tables(pool, module).await?),
    };
    let mut counts = Vec::new();
    for table in tables {
        let rows: i64 = sqlx::query_scalar(&format!(
            "SELECT count(*) FROM {schema}.{table} WHERE scope_type = $1 AND scope_id = $2"
        ))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(pool)
        .await?;
        if rows > 0 {
            counts.push((table, rows));
        }
    }
    Ok(counts)
}

/// Permanently delete module data in one workspace, children before parents.
/// `protected_tables` and other modules' tables are not touched.
pub async fn purge(
    pool: &PgPool,
    scope_type: ScopeType,
    scope_id: Uuid,
    module: &str,
) -> Result<Vec<(String, i64)>, AppError> {
    let order = parent_first(pool, &scoped_tables(pool, module).await?).await?;
    let schema = format!("m_{module}");
    let mut tx = begin_system_tx(pool).await?;
    let mut report = Vec::with_capacity(order.len());
    for table in order.iter().rev() {
        let deleted = sqlx::query(&format!(
            "DELETE FROM {schema}.{table} WHERE scope_type = $1 AND scope_id = $2"
        ))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::conflict(
                "PURGE_BLOCKED",
                None,
                format!("Tabel '{table}' masih dirujuk data lain: {err}"),
            )
        })?;
        report.push((table.clone(), deleted.rows_affected() as i64));
    }
    tx.commit().await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn topo_menaruh_induk_lebih_dulu() {
        let tables = names(&["anak", "induk", "cucu"]);
        let edges = vec![
            ("induk".to_string(), "anak".to_string()),
            ("anak".to_string(), "cucu".to_string()),
        ];
        assert_eq!(
            topo_sort(&tables, &edges),
            names(&["induk", "anak", "cucu"]),
            "purge memakai urutan terbalik"
        );
    }

    #[test]
    fn topo_aman_pada_siklus_dan_nama_tidak_sah_ditolak() {
        let tables = names(&["a", "b"]);
        let edges = vec![
            ("a".to_string(), "b".to_string()),
            ("b".to_string(), "a".to_string()),
        ];
        let order = topo_sort(&tables, &edges);
        assert_eq!(order.len(), 2);
        assert!(identifier("mod_students"));
        assert!(!identifier("mod_students; DROP TABLE x"));
        assert!(!identifier("Mod_Students"));
    }

    #[test]
    fn checksum_manifest_sama_untuk_isi_sama() {
        let rows = serde_json::json!([{ "id": "1" }, { "id": "2" }]).to_string();
        assert_eq!(sha256_hex(rows.as_bytes()), sha256_hex(rows.as_bytes()));
        assert_eq!(sha256_hex(b"").len(), 64);
    }
}

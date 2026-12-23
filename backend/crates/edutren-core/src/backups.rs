//! Per-Foundation & per-Institution scheduled backups.
//!
//! - Admins (`Permission::Manage`) configure cron schedule (5-field UTC), selectable datasets,
//!   and retention count per workspace via `/api/v1/backups`.
//! - When the workspace holds an active paid backup entitlement (`entitlements.backup.active = true`
//!   in `core_license_status`), the generated `.zip` archive is uploaded to the dedicated backup
//!   bucket hosted by `edutren-website` (`POST /v1/licenses/backups`).
//! - When no paid backup subscription is active, the archive is stored as a plain `.zip` file on
//!   the local server under `EDUTREN_PRIVATE_STORAGE_DIR/backups` and can be downloaded from the
//!   admin panel.

use std::{
    collections::BTreeMap,
    io::{self, Cursor, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path as AxumPath, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use chrono::{DateTime, Utc};
use edutren_shared::{ApiResponse, AppError};
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Acquire, PgConnection, Row};
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    db::{begin_system_tx, begin_tenant_tx},
    license_console,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    scheduler,
    state::AppState,
    storage_bridge::bridge_http_client,
};

pub const JOB_CODE: &str = "core.workspace_backups";
pub const DEFAULT_CRON: &str = "0 19 * * *"; // 02:00 WIB daily
/// Cap on the finished ZIP, which is kept in memory until it is stored or uploaded.
const MAX_ARCHIVE_BYTES: usize = 250 * 1024 * 1024;
const MAX_SINGLE_FILE_BYTES: u64 = 15 * 1024 * 1024;
const MAX_BUNDLED_FILES_BYTES: u64 = 100 * 1024 * 1024;
const LOCK_LEASE_SECS: i64 = 600;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DatasetSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default_enabled: bool,
}

pub const DATASET_CATALOG: &[DatasetSpec] = &[
    DatasetSpec {
        code: "org",
        label: "Identitas & unit organisasi",
        description: "Profil yayasan/lembaga, unit kerja, dan penomoran surat.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "settings",
        label: "Pengaturan ruang kerja",
        description: "Setelan aplikasi, profil cetak, tampilan, domain, SSO, dan daftar modul aktif (tanpa rahasia).",
        default_enabled: true,
    },
    DatasetSpec {
        code: "users",
        label: "Pengguna & peran",
        description: "Akun anggota, peran, dan keanggotaan ruang kerja (tanpa sandi/MFA/token).",
        default_enabled: true,
    },
    DatasetSpec {
        code: "people",
        label: "Data orang & metadata berkas",
        description: "Profil orang, hubungan wali, dokumen orang, dan daftar metadata lampiran.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "academic",
        label: "Akademik & pembelajaran",
        description: "Siswa, kelas, nilai, presensi, CBT, e-learning, BK, perpustakaan, pondok, penjaminan mutu, alumni, dll.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "finance",
        label: "Keuangan & aset",
        description: "Tagihan dan pembayarannya, cicilan, dompet, POS, beban, akuntansi, inventaris, aset, koperasi, dan ZISWAF.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "hr",
        label: "Kepegawaian & penggajian",
        description: "Pegawai, cuti, payroll dan slip gaji, rekrutmen, dan penilaian kinerja.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "correspondence",
        label: "Persuratan, TTE & modul lain",
        description: "Pengumuman, surat, tanda tangan, persetujuan, kartu identitas, e-vote, disiplin, website, transportasi, akun Google Workspace, dan modul selebihnya.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "audit",
        label: "Log audit",
        description: "Riwayat aktivitas perubahan dan audit ruang kerja.",
        default_enabled: true,
    },
    DatasetSpec {
        code: "private_files",
        label: "Lampiran berkas lokal",
        description: "Menyertakan file lampiran yang tersimpan di disk lokal server (maks. 100 MB).",
        default_enabled: false,
    },
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(get_overview))
        .route("/config", put(put_config))
        .route("/run", post(run_manual_backup))
        .route("/{id}/download", get(download_backup))
        .route("/{id}", delete(delete_backup))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupConfigDto {
    pub scope_type: String,
    pub scope_id: Uuid,
    pub enabled: bool,
    pub cron: String,
    pub timezone: String,
    pub datasets: Vec<String>,
    pub retention_count: i32,
    pub last_run_at: Option<DateTime<Utc>>,
    pub next_run_at: Option<DateTime<Utc>>,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PaidBackupStatus {
    pub active: bool,
    pub monthly_runs: Option<i64>,
    pub runs_used_this_month: Option<i64>,
    pub quota_gb: Option<i64>,
    pub valid_until: Option<String>,
    pub upload_url: Option<String>,
    pub bucket_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupRowDto {
    pub id: Uuid,
    pub trigger_kind: String,
    pub delivery_mode: String,
    pub file_name: String,
    pub has_local_file: bool,
    pub remote_backup_id: Option<Uuid>,
    pub remote_bucket_name: Option<String>,
    pub size_bytes: i64,
    pub sha256: String,
    pub datasets: Vec<String>,
    pub row_count: i64,
    pub status: String,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBackupConfigRequest {
    pub enabled: bool,
    pub cron: String,
    pub datasets: Vec<String>,
    pub retention_count: Option<i32>,
}

fn default_datasets() -> Vec<String> {
    DATASET_CATALOG
        .iter()
        .filter(|d| d.default_enabled)
        .map(|d| d.code.to_string())
        .collect()
}

fn normalize_datasets(input: &[String]) -> Result<Vec<String>, AppError> {
    let mut out = Vec::new();
    for raw in input {
        let code = raw.trim().to_ascii_lowercase();
        if DATASET_CATALOG.iter().any(|d| d.code == code) && !out.contains(&code) {
            out.push(code);
        }
    }
    if out.is_empty() {
        return Err(AppError::bad_request(
            "BACKUP_DATASETS_EMPTY",
            "Pilih minimal satu kelompok data untuk dibackup.",
        ));
    }
    Ok(out)
}

fn is_sensitive_column(col: &str) -> bool {
    let c = col.to_ascii_lowercase();
    // Status flags of Google accounts, not credentials.
    if matches!(c.as_str(), "password_issued" | "password_reset_at") {
        return false;
    }
    c.contains("password")
        || c.contains("secret")
        || c.contains("token")
        || c.contains("hash")
        || c.contains("salt")
        || c.contains("cipher")
        || c.contains("private_key")
        || c.starts_with("mfa_")
        || c.contains("recovery_")
        || c.ends_with("_enc")
}

fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

const SCOPED: &str = "x.scope_type = $1 AND x.scope_id = $2";

/// Core tables in the backup: table, dataset, and the rows `x` that belong to the workspace
/// (`$1` = scope type, `$2` = scope id). Tokens, sessions, queues, and server-wide tables are left
/// out on purpose; `every_table_is_backed_up_or_left_out_on_purpose` lists them.
const CORE_TABLES: &[(&str, &str, &str)] = &[
    ("core_foundations", "org", "$1 = 'FOUNDATION' AND x.id = $2"),
    (
        "core_institutions",
        "org",
        "$1 = 'INSTITUTION' AND x.id = $2",
    ),
    ("core_institution_capabilities", "org", SCOPED),
    (
        "core_org_units",
        "org",
        "CASE $1 WHEN 'INSTITUTION' THEN x.institution_id = $2
         ELSE x.foundation_id = $2 AND x.institution_id IS NULL END",
    ),
    ("core_number_formats", "org", SCOPED),
    ("core_sequences", "org", "$1 <> '' AND x.scope_id = $2"),
    (
        "core_settings",
        "settings",
        "x.scope_type = $1 AND x.scope_id = $2
         AND x.setting_key !~* '(secret|token|password|credential|key)'",
    ),
    ("core_domain_bindings", "settings", SCOPED),
    ("core_workspace_domains", "settings", SCOPED),
    ("core_workspace_modules", "settings", SCOPED),
    ("core_workspace_groups", "settings", SCOPED),
    ("core_backup_configs", "settings", SCOPED),
    ("core_mobile_brand_configs", "settings", SCOPED),
    ("core_mobile_feature_policies", "settings", SCOPED),
    ("core_mobile_ota_channels", "settings", SCOPED),
    (
        "core_brand_assets",
        "settings",
        "EXISTS (SELECT 1 FROM core_mobile_brand_configs b
                 WHERE b.scope_type = $1 AND b.scope_id = $2
                   AND x.sha256 IN (b.logo_sha256, b.icon_sha256))",
    ),
    ("core_sso_clients", "settings", SCOPED),
    ("core_sso_upstream_policies", "settings", SCOPED),
    ("core_service_accounts", "settings", SCOPED),
    ("core_notification_preferences", "settings", SCOPED),
    (
        "core_sharing_policies",
        "settings",
        "(x.owner_scope_type = $1 AND x.owner_scope_id = $2)
         OR (x.grantee_scope_type = $1 AND x.grantee_scope_id = $2)",
    ),
    (
        "core_context_memberships",
        "users",
        "CASE $1 WHEN 'INSTITUTION' THEN x.institution_id = $2
         ELSE x.foundation_id = $2 AND x.institution_id IS NULL END",
    ),
    (
        "core_users",
        "users",
        "x.id IN (SELECT m.user_id FROM core_context_memberships m
                  WHERE CASE $1 WHEN 'INSTITUTION' THEN m.institution_id = $2
                        ELSE m.foundation_id = $2 AND m.institution_id IS NULL END)",
    ),
    ("core_custom_roles", "users", SCOPED),
    ("core_custom_role_permissions", "users", SCOPED),
    ("core_role_feature_grants", "users", SCOPED),
    ("core_mfa_role_policies", "users", SCOPED),
    (
        "core_persons",
        "people",
        "CASE $1 WHEN 'INSTITUTION' THEN x.owner_institution_id ELSE x.owner_foundation_id END = $2
         OR x.id IN (SELECT r.person_id FROM core_person_roles r
                     WHERE r.scope_type = $1 AND r.scope_id = $2)
         OR x.id IN (SELECT g.guardian_person_id FROM core_guardianships g
                     JOIN core_person_roles r ON r.person_id = g.student_person_id
                     WHERE r.scope_type = $1 AND r.scope_id = $2)",
    ),
    ("core_person_roles", "people", SCOPED),
    (
        "core_guardianships",
        "people",
        "x.student_person_id IN (SELECT r.person_id FROM core_person_roles r
                                 WHERE r.scope_type = $1 AND r.scope_id = $2)",
    ),
    (
        "core_person_links",
        "people",
        "(x.left_scope_type = $1 AND x.left_scope_id = $2)
         OR (x.right_scope_type = $1 AND x.right_scope_id = $2)",
    ),
    ("core_person_documents", "people", SCOPED),
    ("core_private_files", "people", SCOPED),
    ("core_announcements", "correspondence", SCOPED),
    (
        "core_audit_logs",
        "audit",
        "CASE $1 WHEN 'INSTITUTION' THEN x.institution_id = $2
         ELSE x.foundation_id = $2 AND x.institution_id IS NULL END",
    ),
    (
        "core_sharing_access_log",
        "audit",
        "x.owner_scope_type = $1 AND x.owner_scope_id = $2",
    ),
];

/// Dataset of a module schema. A module without its own line still lands in the last group, so a
/// new module is never left out silently.
fn module_dataset(schema: &str) -> &'static str {
    match schema {
        "m_academic"
        | "m_students"
        | "m_attendance"
        | "m_cbt"
        | "m_elearning"
        | "m_teaching_modules"
        | "m_counseling"
        | "m_student_affairs"
        | "m_courses"
        | "m_repository"
        | "m_journal"
        | "m_library"
        | "m_boarding"
        | "m_industry"
        | "m_alumni"
        | "m_dapodik_emis"
        | "m_pddikti_connector"
        | "m_quality_assurance"
        | "m_lppm_activities"
        | "m_obe" => "academic",
        "m_invoicing" | "m_installments" | "m_wallet" | "m_pos" | "m_parent_shop"
        | "m_expenses" | "m_accounting" | "m_inventory" | "m_assets" | "m_cooperative"
        | "m_ziswaf" => "finance",
        "m_employees" | "m_time_off" | "m_payroll" | "m_recruitment" | "m_appraisals" => "hr",
        _ => "correspondence",
    }
}

/// One table to export and the rows of it that belong to the workspace.
struct ExportTable {
    schema: String,
    name: String,
    /// `None` when nothing ties the table to a workspace.
    predicate: Option<String>,
    redacted: Vec<String>,
}

/// Every module table and every table of `CORE_TABLES` in the chosen datasets.
async fn export_tables(
    tx: &mut PgConnection,
    datasets: &[String],
) -> Result<Vec<ExportTable>, AppError> {
    // Detail tables (payments, payslips, journal lines) have no scope of their own: they follow a
    // required reference to a scoped table of the same module.
    let rows = sqlx::query(
        "SELECT n.nspname::text AS schema, c.relname::text AS name,
                array_agg(a.attname::text ORDER BY a.attnum) AS columns,
                parent.name AS parent, parent.child_column, parent.parent_column
         FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
         LEFT JOIN LATERAL (
             SELECT p.relname::text AS name, ca.attname::text AS child_column,
                    pa.attname::text AS parent_column
             FROM pg_constraint k
             JOIN pg_class p ON p.oid = k.confrelid AND p.relnamespace = c.relnamespace
             JOIN pg_attribute ca ON ca.attrelid = k.conrelid AND ca.attnum = k.conkey[1]
             JOIN pg_attribute pa ON pa.attrelid = k.confrelid AND pa.attnum = k.confkey[1]
             WHERE k.contype = 'f' AND k.conrelid = c.oid AND cardinality(k.conkey) = 1
               AND ca.attnotnull
               AND (SELECT count(*) FROM pg_attribute s
                    WHERE s.attrelid = p.oid AND s.attname IN ('scope_type', 'scope_id')
                      AND NOT s.attisdropped) = 2
             ORDER BY k.conname
             LIMIT 1
         ) parent ON TRUE
         WHERE c.relkind IN ('r', 'p') AND NOT c.relispartition
           AND (n.nspname = 'public' OR n.nspname LIKE 'm\\_%')
         GROUP BY n.nspname, c.relname, parent.name, parent.child_column, parent.parent_column
         ORDER BY n.nspname, c.relname",
    )
    .fetch_all(tx)
    .await?;

    let chosen = |group: &str| datasets.iter().any(|d| d == group);
    let mut tables = Vec::new();
    for row in rows {
        let schema: String = row.get("schema");
        let name: String = row.get("name");
        let columns: Vec<String> = row.get("columns");
        let predicate = if schema == "public" {
            match CORE_TABLES.iter().find(|(table, _, _)| *table == name) {
                Some((_, group, predicate)) if chosen(group) => Some((*predicate).to_string()),
                _ => continue,
            }
        } else if !chosen(module_dataset(&schema)) {
            continue;
        } else if ["scope_type", "scope_id"]
            .iter()
            .all(|scope| columns.iter().any(|c| c == scope))
        {
            Some(SCOPED.to_string())
        } else {
            row.get::<Option<String>, _>("parent").map(|parent| {
                let child_column: String = row.get("child_column");
                let parent_column: String = row.get("parent_column");
                format!(
                    "x.{} IN (SELECT p.{} FROM {}.{} p WHERE p.scope_type = $1 AND p.scope_id = $2)",
                    quote_ident(&child_column),
                    quote_ident(&parent_column),
                    quote_ident(&schema),
                    quote_ident(&parent),
                )
            })
        };
        let redacted = columns
            .into_iter()
            .filter(|column| is_sensitive_column(column))
            .collect();
        tables.push(ExportTable {
            schema,
            name,
            predicate,
            redacted,
        });
    }
    Ok(tables)
}

/// In-memory ZIP target that refuses to grow past `MAX_ARCHIVE_BYTES`.
struct CappedBuffer(Cursor<Vec<u8>>);

impl Write for CappedBuffer {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.0.position() as usize + data.len() > MAX_ARCHIVE_BYTES {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.0.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for CappedBuffer {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

type BackupZip = ZipWriter<CappedBuffer>;

fn zip_error(error: impl Into<io::Error>) -> AppError {
    let error = error.into();
    if error.kind() == io::ErrorKind::FileTooLarge {
        return AppError::bad_request(
            "BACKUP_TOO_LARGE",
            "Ukuran cadangan melebihi batas 250 MB. Kurangi kelompok data yang dipilih.",
        );
    }
    AppError::Internal(format!("Gagal menulis arsip ZIP: {error}"))
}

fn zip_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn local_backup_dir(state: &AppState, scope_type: &str, scope_id: Uuid) -> PathBuf {
    state
        .config
        .private_storage_dir
        .join("backups")
        .join(format!("{}_{}", scope_type.to_ascii_lowercase(), scope_id))
}

fn safe_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(120)
        .collect();
    if clean.is_empty() {
        "file".to_string()
    } else {
        clean
    }
}

fn validate_cron_5(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.split_whitespace().count() != 5 {
        return Err(AppError::bad_request(
            "BACKUP_CRON_INVALID",
            "Format cron harus 5 kolom (menit jam tanggal bulan hari), dievaluasi dalam UTC.",
        ));
    }
    let _ = scheduler::next_after(&trimmed, Utc::now())?;
    Ok(trimmed)
}

async fn resolve_workspace_token(
    tx: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Option<String>, AppError> {
    if scope_type == "FOUNDATION" {
        Ok(sqlx::query_scalar(
            "SELECT edutren_license_token FROM core_foundations
             WHERE id = $1 AND deleted_at IS NULL AND edutren_license_token IS NOT NULL
               AND length(edutren_license_token) >= 8",
        )
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten())
    } else {
        let own: Option<String> = sqlx::query_scalar(
            "SELECT edutren_license_token FROM core_institutions
             WHERE id = $1 AND deleted_at IS NULL AND edutren_license_token IS NOT NULL
               AND length(edutren_license_token) >= 8",
        )
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        if own.is_some() {
            return Ok(own);
        }
        Ok(sqlx::query_scalar(
            "SELECT f.edutren_license_token
             FROM core_institutions i
             JOIN core_foundations f ON f.id = i.foundation_id
             WHERE i.id = $1 AND i.deleted_at IS NULL AND f.deleted_at IS NULL
               AND f.edutren_license_token IS NOT NULL
               AND length(f.edutren_license_token) >= 8",
        )
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten())
    }
}

async fn resolve_paid_backup_status(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(PaidBackupStatus, Option<(String, String, String)>), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let token = resolve_workspace_token(&mut tx, scope_type, scope_id).await?;
    let Some(token) = token else {
        tx.commit().await?;
        return Ok((
            PaidBackupStatus {
                active: false,
                monthly_runs: None,
                runs_used_this_month: None,
                quota_gb: None,
                valid_until: None,
                upload_url: None,
                bucket_name: None,
            },
            None,
        ));
    };
    let t_hash = sha256_hex(token.as_bytes());
    let row: Option<(String, Option<Value>)> = sqlx::query_as(
        "SELECT status, entitlements FROM core_license_status WHERE token_hash = $1",
    )
    .bind(&t_hash)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let Some((status, entitlements)) = row else {
        return Ok((
            PaidBackupStatus {
                active: false,
                monthly_runs: None,
                runs_used_this_month: None,
                quota_gb: None,
                valid_until: None,
                upload_url: None,
                bucket_name: None,
            },
            None,
        ));
    };
    let backup = entitlements
        .as_ref()
        .and_then(|e| e.get("backup"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let valid_until_str = backup["valid_until"].as_str().map(str::to_string);
    let not_expired = valid_until_str
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .is_none_or(|dt| dt.with_timezone(&Utc) > Utc::now());
    let active = status == "VALID" && backup["active"].as_bool() == Some(true) && not_expired;
    let monthly_runs = backup["monthly_runs"].as_i64();
    let runs_used_this_month = backup["runs_used_this_month"].as_i64();
    let quota_gb = backup["quota"].as_i64();
    let upload_url = backup["upload_url"].as_str().map(str::to_string);

    let creds = if active {
        let installation_id = license_console::installation_id(
            &state.pool,
            state.config.license_installation_id.as_deref(),
        )
        .await?;
        let target_url = match upload_url.clone() {
            Some(u) if !u.trim().is_empty() => u,
            _ => {
                let base = state
                    .config
                    .license_activate_url
                    .as_deref()
                    .and_then(license_console::console_api_origin)
                    .ok_or_else(|| {
                        AppError::service_unavailable(
                            "BACKUP_URL_MISSING",
                            "URL upload backup layanan Edutren belum tersedia.",
                        )
                    })?;
                format!("{base}/v1/licenses/backups")
            }
        };
        Some((target_url, token, installation_id))
    } else {
        None
    };

    Ok((
        PaidBackupStatus {
            active,
            monthly_runs,
            runs_used_this_month,
            quota_gb,
            valid_until: valid_until_str,
            upload_url,
            bucket_name: None,
        },
        creds,
    ))
}

async fn load_or_default_config(
    tx: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<BackupConfigDto, AppError> {
    let row = sqlx::query(
        "SELECT scope_type, scope_id, enabled, cron, timezone, datasets, retention_count,
                last_run_at, next_run_at, last_status, last_error
         FROM core_backup_configs
         WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(row) = row {
        let datasets_val: Value = row.get("datasets");
        let datasets: Vec<String> = serde_json::from_value(datasets_val).unwrap_or_default();
        return Ok(BackupConfigDto {
            scope_type: row.get("scope_type"),
            scope_id: row.get("scope_id"),
            enabled: row.get("enabled"),
            cron: row.get("cron"),
            timezone: row.get("timezone"),
            datasets: if datasets.is_empty() {
                default_datasets()
            } else {
                datasets
            },
            retention_count: row.get("retention_count"),
            last_run_at: row.get("last_run_at"),
            next_run_at: row.get("next_run_at"),
            last_status: row.get("last_status"),
            last_error: row.get("last_error"),
        });
    }
    Ok(BackupConfigDto {
        scope_type: scope_type.to_string(),
        scope_id,
        enabled: false,
        cron: DEFAULT_CRON.to_string(),
        timezone: "Asia/Jakarta".to_string(),
        datasets: default_datasets(),
        retention_count: 7,
        last_run_at: None,
        next_run_at: scheduler::next_after(DEFAULT_CRON, Utc::now()).ok(),
        last_status: None,
        last_error: None,
    })
}

async fn fetch_bridge_usage_summary(state: &AppState, scope_type: &str, scope_id: Uuid) -> Value {
    let Ok((origin, token, inst_id)) =
        crate::storage_bridge::bridge_credentials_for(state, Some(scope_type), Some(scope_id))
            .await
    else {
        return json!({ "available": false });
    };
    let client = bridge_http_client();
    let email_fut = client
        .get(format!("{origin}/v1/bridge/email/usage"))
        .timeout(Duration::from_secs(6))
        .header("x-edutren-license-token", &token)
        .header("x-edutren-installation-id", &inst_id)
        .send();
    let storage_fut = client
        .get(format!("{origin}/v1/bridge/storage/usage"))
        .timeout(Duration::from_secs(6))
        .header("x-edutren-license-token", &token)
        .header("x-edutren-installation-id", &inst_id)
        .send();
    let (email_res, storage_res) = tokio::join!(email_fut, storage_fut);
    let email = match email_res {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };
    let storage = match storage_res {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };
    json!({
        "available": email.is_some() || storage.is_some(),
        "email": email,
        "storage": storage,
    })
}

async fn open_scope_tx<'a>(
    state: &'a AppState,
    auth: &AuthContext,
) -> Result<
    (
        sqlx::Transaction<'a, sqlx::Postgres>,
        crate::registry::ScopeType,
        Uuid,
    ),
    AppError,
> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (foundation_id, institution_id) = if scope_type == crate::registry::ScopeType::Foundation {
        (Some(scope_id), None)
    } else {
        (None, Some(scope_id))
    };
    let tx = begin_tenant_tx(&state.pool, foundation_id, institution_id).await?;
    Ok((tx, scope_type, scope_id))
}

async fn get_overview(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (mut tx, scope_type, scope_id) = open_scope_tx(&state, &auth).await?;
    let config = load_or_default_config(&mut tx, scope_type.as_str(), scope_id).await?;
    let rows = sqlx::query(
        "SELECT id, trigger_kind, delivery_mode, file_name, local_path, remote_backup_id,
                remote_bucket_name, size_bytes, sha256, datasets, row_count, status, error, created_at
         FROM core_backups
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY created_at DESC
         LIMIT 50",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut backups = Vec::with_capacity(rows.len());
    let mut latest_remote_bucket: Option<String> = None;
    for row in rows {
        let local_path: Option<String> = row.get("local_path");
        let remote_bucket: Option<String> = row.get("remote_bucket_name");
        if latest_remote_bucket.is_none() {
            latest_remote_bucket = remote_bucket.clone();
        }
        let datasets_val: Value = row.get("datasets");
        let datasets: Vec<String> = serde_json::from_value(datasets_val).unwrap_or_default();
        backups.push(BackupRowDto {
            id: row.get("id"),
            trigger_kind: row.get("trigger_kind"),
            delivery_mode: row.get("delivery_mode"),
            file_name: row.get("file_name"),
            has_local_file: local_path.as_deref().is_some_and(|p| !p.is_empty()),
            remote_backup_id: row.get("remote_backup_id"),
            remote_bucket_name: remote_bucket,
            size_bytes: row.get("size_bytes"),
            sha256: row.get("sha256"),
            datasets,
            row_count: row.get("row_count"),
            status: row.get("status"),
            error: row.get("error"),
            created_at: row.get("created_at"),
        });
    }

    let (mut paid_backup, _) =
        resolve_paid_backup_status(&state, scope_type.as_str(), scope_id).await?;
    if paid_backup.bucket_name.is_none() {
        paid_backup.bucket_name = latest_remote_bucket;
    }
    let usage = fetch_bridge_usage_summary(&state, scope_type.as_str(), scope_id).await;

    Ok(Json(ApiResponse::new(json!({
        "config": config,
        "paid_backup": paid_backup,
        "datasets_catalog": DATASET_CATALOG,
        "backups": backups,
        "usage": usage,
    }))))
}

async fn put_config(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateBackupConfigRequest>,
) -> Result<Json<ApiResponse<BackupConfigDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let cron_expr = validate_cron_5(&req.cron)?;
    let datasets = normalize_datasets(&req.datasets)?;
    let retention = req.retention_count.unwrap_or(7).clamp(1, 60);
    let next_run = if req.enabled {
        Some(scheduler::next_after(&cron_expr, Utc::now())?)
    } else {
        None
    };
    let datasets_json = serde_json::to_value(&datasets).unwrap_or_else(|_| json!([]));

    let (mut tx, scope_type, scope_id) = open_scope_tx(&state, &auth).await?;
    sqlx::query(
        "INSERT INTO core_backup_configs
            (scope_type, scope_id, enabled, cron, timezone, datasets, retention_count, next_run_at, updated_at)
         VALUES ($1, $2, $3, $4, 'Asia/Jakarta', $5, $6, $7, NOW())
         ON CONFLICT (scope_type, scope_id) DO UPDATE SET
            enabled = EXCLUDED.enabled,
            cron = EXCLUDED.cron,
            datasets = EXCLUDED.datasets,
            retention_count = EXCLUDED.retention_count,
            next_run_at = EXCLUDED.next_run_at,
            locked_by = NULL,
            locked_until = NULL,
            updated_at = NOW()",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.enabled)
    .bind(&cron_expr)
    .bind(&datasets_json)
    .bind(retention)
    .bind(next_run)
    .execute(&mut *tx)
    .await?;
    let saved = load_or_default_config(&mut tx, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(saved)))
}

async fn run_manual_backup(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<BackupRowDto>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let created = execute_backup(
        &state,
        scope_type.as_str(),
        scope_id,
        "manual",
        Some(auth.user_id),
    )
    .await?;
    Ok(Json(ApiResponse::new(created)))
}

async fn download_backup(
    State(state): State<AppState>,
    auth: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (mut tx, scope_type, scope_id) = open_scope_tx(&state, &auth).await?;
    let row = sqlx::query(
        "SELECT file_name, local_path, delivery_mode, remote_bucket_name
         FROM core_backups
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(row) = row else {
        return Err(AppError::not_found(
            "BACKUP_NOT_FOUND",
            "Arsip backup tidak ditemukan.",
        ));
    };
    let file_name: String = row.get("file_name");
    let local_path: Option<String> = row.get("local_path");
    let delivery_mode: String = row.get("delivery_mode");
    let Some(rel_path) = local_path.filter(|p| !p.is_empty()) else {
        return Err(AppError::bad_request(
            "BACKUP_STORED_IN_CLOUD",
            if delivery_mode == "cloud_bucket" {
                "Arsip ini disimpan di bucket backup cloud Edutren. Unduh melalui dashboard Edutren (menu Cadangan)."
            } else {
                "Berkas ZIP lokal tidak tersedia pada server."
            },
        ));
    };
    if rel_path.contains("..") || rel_path.starts_with('/') {
        return Err(AppError::Internal("Path backup tidak valid.".to_string()));
    }
    let full = state.config.private_storage_dir.join(&rel_path);
    let bytes = tokio::fs::read(&full).await.map_err(|_| {
        AppError::not_found(
            "BACKUP_FILE_MISSING",
            "Berkas ZIP tidak ditemukan di disk server.",
        )
    })?;
    let safe_name = safe_file_name(&file_name);
    let mut res = (bytes).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{safe_name}\"")) {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    res.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(res)
}

async fn delete_backup(
    State(state): State<AppState>,
    auth: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (mut tx, scope_type, scope_id) = open_scope_tx(&state, &auth).await?;
    let row: Option<(Option<String>,)> = sqlx::query_as(
        "DELETE FROM core_backups WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING local_path",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((local_path,)) = row else {
        return Err(AppError::not_found(
            "BACKUP_NOT_FOUND",
            "Arsip backup tidak ditemukan.",
        ));
    };
    if let Some(rel) =
        local_path.filter(|p| !p.is_empty() && !p.contains("..") && !p.starts_with('/'))
    {
        let _ = tokio::fs::remove_file(state.config.private_storage_dir.join(rel)).await;
    }
    Ok(Json(ApiResponse::new(json!({ "deleted": true, "id": id }))))
}

/// Streams the workspace's rows of one table into the ZIP as a JSON array. Rows go straight to the
/// compressor, so a large table does not have to fit in memory. An empty table gets no file.
async fn export_table_rows(
    tx: &mut PgConnection,
    zip: &mut BackupZip,
    table: &ExportTable,
    predicate: &str,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<i64, AppError> {
    let sql = format!(
        "SELECT (to_jsonb(x) - $3::text[])::text FROM {}.{} x WHERE {predicate}",
        quote_ident(&table.schema),
        quote_ident(&table.name),
    );
    let mut rows = sqlx::query_scalar::<_, String>(&sql)
        .bind(scope_type)
        .bind(scope_id)
        .bind(&table.redacted)
        .fetch(tx);
    let mut count = 0i64;
    loop {
        let row = match rows.try_next().await {
            Ok(Some(row)) => row,
            Ok(None) => break,
            Err(err) => {
                // Without a started file this would drop the previous table instead.
                if count > 0 {
                    zip.abort_file().map_err(zip_error)?;
                }
                return Err(err.into());
            }
        };
        if count == 0 {
            let entry = format!("data/{}.{}.json", table.schema, table.name);
            zip.start_file(entry, zip_options()).map_err(zip_error)?;
        }
        zip.write_all(if count == 0 { b"[" } else { b",\n" })
            .map_err(zip_error)?;
        zip.write_all(row.as_bytes()).map_err(zip_error)?;
        count += 1;
    }
    if count > 0 {
        zip.write_all(b"]").map_err(zip_error)?;
    }
    Ok(count)
}

async fn build_zip_archive(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    datasets: &[String],
) -> Result<(Vec<u8>, i64, BTreeMap<String, i64>), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let mut table_counts = BTreeMap::new();
    let mut total_rows = 0i64;
    let mut writer = ZipWriter::new(CappedBuffer(Cursor::new(Vec::new())));

    let mut skipped_tables = Vec::new();
    let mut redacted_columns = Vec::new();
    for table in export_tables(&mut tx, datasets).await? {
        let label = format!("{}.{}", table.schema, table.name);
        let Some(predicate) = &table.predicate else {
            tracing::warn!(table = label, "backup: table has no link to a workspace");
            skipped_tables.push(label);
            continue;
        };
        // scope-lint: allow — tenant-filtered export strictly bound to (scope_type, scope_id).
        // A savepoint per table: one failing query would otherwise abort the whole export.
        let mut savepoint = tx.begin().await?;
        let exported = export_table_rows(
            &mut savepoint,
            &mut writer,
            &table,
            predicate,
            scope_type,
            scope_id,
        )
        .await;
        match exported {
            Ok(count) => {
                savepoint.commit().await?;
                redacted_columns.extend(table.redacted.iter().map(|c| format!("{label}.{c}")));
                table_counts.insert(label, count);
                total_rows += count;
            }
            Err(AppError::Database(err)) => {
                savepoint.rollback().await?;
                tracing::warn!(%err, table = label, "backup: skipping table due to export error");
                skipped_tables.push(label);
            }
            Err(err) => return Err(err),
        }
    }

    let mut bundled_files = 0usize;
    let mut skipped_files = 0usize;
    if datasets.iter().any(|d| d == "private_files") {
        let files: Vec<(Uuid, String, String, String, i64)> = sqlx::query_as(
            "SELECT id, storage_key, file_name, storage_backend, size_bytes
             FROM core_private_files
             WHERE scope_type = $1 AND scope_id = $2
             ORDER BY created_at DESC",
        )
        .bind(scope_type)
        .bind(scope_id)
        .fetch_all(&mut *tx)
        .await?;

        let mut total_file_bytes = 0u64;
        for (fid, key, fname, backend, size_bytes) in files {
            if backend != "local" || key.contains("..") || key.starts_with('/') {
                skipped_files += 1;
                continue;
            }
            let sz = u64::try_from(size_bytes.max(0)).unwrap_or(0);
            if sz > MAX_SINGLE_FILE_BYTES
                || total_file_bytes.saturating_add(sz) > MAX_BUNDLED_FILES_BYTES
            {
                skipped_files += 1;
                continue;
            }
            let path = state.config.private_storage_dir.join(&key);
            let Ok(bytes) = tokio::fs::read(&path).await else {
                skipped_files += 1;
                continue;
            };
            if bytes.len() as u64 > MAX_SINGLE_FILE_BYTES {
                skipped_files += 1;
                continue;
            }
            let entry = format!("files/{}_{}", fid, safe_file_name(&fname));
            writer
                .start_file(&entry, zip_options())
                .map_err(zip_error)?;
            writer.write_all(&bytes).map_err(zip_error)?;
            total_file_bytes = total_file_bytes.saturating_add(bytes.len() as u64);
            bundled_files += 1;
        }
    }
    tx.commit().await?;

    let manifest = json!({
        "format": "edutren-workspace-backup-v1",
        "scope_type": scope_type,
        "scope_id": scope_id,
        "created_at": Utc::now().to_rfc3339(),
        "datasets": datasets,
        "row_count": total_rows,
        "table_counts": table_counts,
        "skipped_tables": skipped_tables,
        "redacted_columns": redacted_columns,
        "bundled_files": bundled_files,
        "skipped_files": skipped_files,
        "note": "Kolom kredensial, password, hash, token, dan kunci enkripsi dikecualikan otomatis.",
    });
    writer
        .start_file("manifest.json", zip_options())
        .map_err(zip_error)?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap_or_else(|_| b"{}".to_vec());
    writer.write_all(&manifest_bytes).map_err(zip_error)?;
    let archive = writer.finish().map_err(zip_error)?.0.into_inner();

    Ok((archive, total_rows, table_counts))
}

fn build_multipart_backup(boundary: &str, file_name: &str, zip_bytes: &[u8]) -> Vec<u8> {
    let safe = safe_file_name(file_name);
    let mut body = Vec::with_capacity(zip_bytes.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{safe}\"\r\nContent-Type: application/zip\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(zip_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

async fn upload_to_paid_backup_bucket(
    upload_url: &str,
    license_token: &str,
    installation_id: &str,
    file_name: &str,
    zip_bytes: &[u8],
) -> Result<(Uuid, Option<String>), AppError> {
    let boundary = format!("edutrenbkp{}", Uuid::new_v4().simple());
    let body = build_multipart_backup(&boundary, file_name, zip_bytes);
    let client = bridge_http_client();
    let res = client
        .post(upload_url)
        .timeout(Duration::from_secs(120))
        .header("x-edutren-license-token", license_token)
        .header("x-edutren-installation-id", installation_id)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| {
            AppError::service_unavailable(
                "BACKUP_CLOUD_UNREACHABLE",
                format!("Gagal menghubungi bucket backup Edutren: {e}"),
            )
        })?;
    let status = res.status();
    let payload: Value = res.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = payload["error"]["message"]
            .as_str()
            .or_else(|| payload["message"].as_str())
            .unwrap_or("Unggah ke bucket backup cloud gagal.")
            .to_string();
        return Err(AppError::Internal(msg));
    }
    let id = payload["id"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| AppError::Internal("Respons upload backup tidak memuat id.".to_string()))?;
    let bucket_name = payload["bucket_name"].as_str().map(str::to_string);
    Ok((id, bucket_name))
}

async fn write_local_zip(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    backup_id: Uuid,
    zip_bytes: &[u8],
) -> Result<String, AppError> {
    let dir = local_backup_dir(state, scope_type, scope_id);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal membuat folder backup: {e}")))?;
    let full = dir.join(format!("{backup_id}.zip"));
    tokio::fs::write(&full, zip_bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menyimpan file backup ZIP: {e}")))?;
    let rel = Path::new("backups")
        .join(format!("{}_{}", scope_type.to_ascii_lowercase(), scope_id))
        .join(format!("{backup_id}.zip"));
    Ok(rel.to_string_lossy().into_owned())
}

async fn prune_local_retention(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    retention_count: i32,
) {
    let Ok(mut tx) = begin_system_tx(&state.pool).await else {
        return;
    };
    let rows: Vec<(Uuid, Option<String>)> = sqlx::query_as(
        "SELECT id, local_path FROM core_backups
         WHERE scope_type = $1 AND scope_id = $2 AND delivery_mode = 'local_zip'
         ORDER BY created_at DESC",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await
    .unwrap_or_default();
    let keep = usize::try_from(retention_count.max(1)).unwrap_or(1);
    if rows.len() <= keep {
        let _ = tx.commit().await;
        return;
    }
    let to_drop = &rows[keep..];
    let ids: Vec<Uuid> = to_drop.iter().map(|r| r.0).collect();
    let _ = sqlx::query("DELETE FROM core_backups WHERE id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await;
    let _ = tx.commit().await;
    for (_, path) in to_drop {
        if let Some(rel) = path
            .as_deref()
            .filter(|p| !p.contains("..") && !p.starts_with('/'))
        {
            let _ = tokio::fs::remove_file(state.config.private_storage_dir.join(rel)).await;
        }
    }
}

pub async fn execute_backup(
    state: &AppState,
    scope_type: &str,
    scope_id: Uuid,
    trigger_kind: &str,
    created_by: Option<Uuid>,
) -> Result<BackupRowDto, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let cfg = load_or_default_config(&mut tx, scope_type, scope_id).await?;
    tx.commit().await?;

    let backup_id = Uuid::now_v7();
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let file_name = format!("edutren-{}-{stamp}.zip", scope_type.to_ascii_lowercase());
    let (zip_bytes, row_count, _) =
        build_zip_archive(state, scope_type, scope_id, &cfg.datasets).await?;
    let sha = sha256_hex(&zip_bytes);
    let size_bytes = i64::try_from(zip_bytes.len()).unwrap_or(i64::MAX);
    let datasets_json = serde_json::to_value(&cfg.datasets).unwrap_or_else(|_| json!([]));

    let (_, paid_creds) = resolve_paid_backup_status(state, scope_type, scope_id).await?;
    let (delivery_mode, local_path, remote_backup_id, remote_bucket_name, status, error) =
        if let Some((upload_url, token, inst_id)) = paid_creds {
            match upload_to_paid_backup_bucket(
                &upload_url,
                &token,
                &inst_id,
                &file_name,
                &zip_bytes,
            )
            .await
            {
                Ok((rid, bucket)) => (
                    "cloud_bucket".to_string(),
                    None,
                    Some(rid),
                    bucket,
                    "SUCCEEDED".to_string(),
                    None,
                ),
                Err(err) => {
                    // Save local fallback archive so data is not lost if cloud upload fails temporarily.
                    let saved = write_local_zip(state, scope_type, scope_id, backup_id, &zip_bytes)
                        .await
                        .ok();
                    (
                        "cloud_bucket".to_string(),
                        saved,
                        None,
                        None,
                        "FAILED".to_string(),
                        Some(err.to_string()),
                    )
                }
            }
        } else {
            let rel = write_local_zip(state, scope_type, scope_id, backup_id, &zip_bytes).await?;
            (
                "local_zip".to_string(),
                Some(rel),
                None,
                None,
                "SUCCEEDED".to_string(),
                None,
            )
        };

    let created_at = Utc::now();
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO core_backups
            (id, scope_type, scope_id, trigger_kind, delivery_mode, file_name, local_path,
             remote_backup_id, remote_bucket_name, size_bytes, sha256, datasets, row_count, status, error, created_by, created_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)",
    )
    .bind(backup_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(trigger_kind)
    .bind(&delivery_mode)
    .bind(&file_name)
    .bind(&local_path)
    .bind(remote_backup_id)
    .bind(&remote_bucket_name)
    .bind(size_bytes)
    .bind(&sha)
    .bind(&datasets_json)
    .bind(row_count)
    .bind(&status)
    .bind(&error)
    .bind(created_by)
    .bind(created_at)
    .execute(&mut *tx)
    .await?;

    let next_run = if cfg.enabled {
        scheduler::next_after(&cfg.cron, created_at).ok()
    } else {
        None
    };
    sqlx::query(
        "INSERT INTO core_backup_configs (scope_type, scope_id, last_run_at, next_run_at, last_status, last_error, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, NOW())
         ON CONFLICT (scope_type, scope_id) DO UPDATE SET
            last_run_at = EXCLUDED.last_run_at,
            next_run_at = COALESCE(EXCLUDED.next_run_at, core_backup_configs.next_run_at),
            last_status = EXCLUDED.last_status,
            last_error = EXCLUDED.last_error,
            locked_by = NULL,
            locked_until = NULL,
            updated_at = NOW()",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(created_at)
    .bind(next_run)
    .bind(&status)
    .bind(&error)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    if delivery_mode == "local_zip" {
        prune_local_retention(state, scope_type, scope_id, cfg.retention_count).await;
    }

    Ok(BackupRowDto {
        id: backup_id,
        trigger_kind: trigger_kind.to_string(),
        delivery_mode,
        file_name,
        has_local_file: local_path.is_some(),
        remote_backup_id,
        remote_bucket_name,
        size_bytes,
        sha256: sha,
        datasets: cfg.datasets,
        row_count,
        status,
        error,
        created_at,
    })
}

/// Scheduler entry point: claims and runs all due per-workspace backup cronjobs.
pub async fn run_due_backups(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let mut processed = 0usize;
    let lease_until = now + chrono::Duration::seconds(LOCK_LEASE_SECS);
    loop {
        let mut tx = begin_system_tx(&state.pool).await?;
        // scope-lint: allow — scheduled worker claiming due backup configs across workspaces.
        // Materialized: as a plain subquery the pick can run once per joined row, which locks
        // several workspaces while only the first one is returned and backed up.
        let claimed: Option<(String, Uuid)> = sqlx::query_as(
            "WITH pick AS MATERIALIZED (
                SELECT scope_type, scope_id FROM core_backup_configs
                WHERE enabled
                  AND next_run_at IS NOT NULL
                  AND next_run_at <= $3
                  AND (locked_until IS NULL OR locked_until < $3)
                ORDER BY next_run_at
                LIMIT 1
                FOR UPDATE SKIP LOCKED
             )
             UPDATE core_backup_configs c
             SET locked_by = $1, locked_until = $2, updated_at = NOW()
             FROM pick
             WHERE c.scope_type = pick.scope_type AND c.scope_id = pick.scope_id
             RETURNING c.scope_type, c.scope_id",
        )
        .bind(&state.instance_id)
        .bind(lease_until)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;

        let Some((scope_type, scope_id)) = claimed else {
            break;
        };
        if let Err(err) = execute_backup(state, &scope_type, scope_id, "schedule", None).await {
            tracing::warn!(%err, scope_type, %scope_id, "backup: scheduled run failed");
            if let Ok(mut tx) = begin_system_tx(&state.pool).await {
                let _ = sqlx::query(
                    "UPDATE core_backup_configs
                     SET last_run_at = $3, last_status = 'FAILED', last_error = $4,
                         next_run_at = $3 + interval '15 minutes',
                         locked_by = NULL, locked_until = NULL, updated_at = NOW()
                     WHERE scope_type = $1 AND scope_id = $2",
                )
                .bind(&scope_type)
                .bind(scope_id)
                .bind(now)
                .bind(err.to_string())
                .execute(&mut *tx)
                .await;
                let _ = tx.commit().await;
            }
        }
        processed += 1;
    }
    Ok(processed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_cron_and_datasets() {
        assert!(validate_cron_5("0 19 * * *").is_ok());
        assert!(validate_cron_5("0 19 * *").is_err());
        assert!(validate_cron_5("not a cron expr here").is_err());
        assert!(
            normalize_datasets(&["org".into(), "unknown".into(), "org".into()]).unwrap()
                == vec!["org"]
        );
        assert!(normalize_datasets(&["bad".into()]).is_err());
    }

    #[test]
    fn filters_sensitive_columns() {
        assert!(is_sensitive_column("password_hash"));
        assert!(is_sensitive_column("secret_enc"));
        assert!(is_sensitive_column("refresh_token"));
        assert!(is_sensitive_column("mfa_secret"));
        assert!(is_sensitive_column("credentials_ciphertext"));
        assert!(!is_sensitive_column("password_issued"));
        assert!(!is_sensitive_column("full_name"));
        assert!(!is_sensitive_column("scope_id"));
    }

    #[test]
    fn builds_valid_multipart_payload() {
        let body = build_multipart_backup("b123", "test/backup.zip", b"PK\x03\x04");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--b123\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"testbackup.zip\""));
        assert!(text.contains("Content-Type: application/zip"));
        assert!(text.ends_with("--b123--\r\n"));
    }
}

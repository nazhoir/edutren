//! F2.11: a standalone institution joins a Foundation through an archive import (K-67, BR-IDN-01).
//!
//! The reverse of F2.03–F2.04: a signed standalone institution archive (`edutren-org-archive/1`)
//! is imported into a Foundation installation. The institution becomes `MANAGED` under this foundation and its ID
//! is kept. People whose NIK already exists in the foundation are matched to the parent profile, not
//! duplicated. Conflicts are computed first (preview); when conflicts remain, the import is cancelled
//! as a whole without changing data. The operator can resolve institution code or name conflicts
//! with new values; modules missing from the catalog cannot be resolved from here.

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

use crate::middleware::AuthContext;
use crate::module_catalog;
use crate::org_archive::{CORE_SECTIONS, Section, verify_archive, write_private_blobs};
use crate::state::AppState;

/// Columns that point to the original foundation: replaced with the target foundation.
const FOUNDATION_COLUMNS: &[&str] = &["foundation_id", "owner_foundation_id"];

/// Columns that point to the original parent institution or user account: cleared.
const CLEARED_COLUMNS: &[&str] = &[
    "parent_institution_id",
    "installed_by_user_id",
    "created_by",
    "updated_by",
    "verified_by",
    "actor_user_id",
];

/// Replacement values from the operator to resolve institution code or name conflicts.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct JoinOverrides {
    pub code: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct JoinConflict {
    pub kind: &'static str,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct JoinPreview {
    pub institution_id: Uuid,
    pub code: String,
    pub name: String,
    /// Row count per archive section, before matching.
    pub sections: Vec<(String, usize)>,
    /// People matched to the foundation profile because of the same NIK (not duplicated).
    pub persons_matched: usize,
    pub conflicts: Vec<JoinConflict>,
}

#[derive(Debug, Serialize)]
pub struct JoinReport {
    pub institution_id: Uuid,
    pub foundation_id: Uuid,
    /// (section, rows actually inserted)
    pub sections: Vec<(String, u64)>,
    pub persons_matched: usize,
    pub private_files_written: usize,
}

/// Import plan already checked against the state of the target foundation.
struct JoinPlan {
    institution_id: Uuid,
    code: String,
    name: String,
    /// Person ID in the archive → foundation profile ID (same NIK).
    person_map: HashMap<Uuid, Uuid>,
    conflicts: Vec<JoinConflict>,
    counts: Vec<(String, usize)>,
}

fn parse_uuid(value: &Value) -> Option<Uuid> {
    value.as_str().and_then(|text| Uuid::parse_str(text).ok())
}

fn rows_of<'a>(sections: &'a [Section], name: &str) -> &'a [Value] {
    sections
        .iter()
        .find(|section| section.name == name)
        .map(|section| section.rows.as_slice())
        .unwrap_or(&[])
}

/// Row count of one section: core/blob rows, or the row count across all module tables.
fn section_count(section: &Section) -> usize {
    if section.name.starts_with("module:") {
        section
            .rows
            .iter()
            .map(|entry| entry["rows"].as_array().map_or(0, Vec::len))
            .sum()
    } else {
        section.rows.len()
    }
}

async fn plan(
    state: &AppState,
    foundation: Uuid,
    sections: &[Section],
    overrides: &JoinOverrides,
) -> Result<JoinPlan, AppError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_foundations WHERE id = $1 AND deleted_at IS NULL)",
    )
    .bind(foundation)
    .fetch_one(&state.pool)
    .await?;
    if !exists {
        return Err(AppError::not_found(
            "FOUNDATION_NOT_FOUND",
            "Yayasan tujuan tidak ditemukan.",
        ));
    }

    let [inst] = rows_of(sections, "core:core_institutions") else {
        return Err(AppError::bad_request(
            "ARCHIVE_FORMAT_INVALID",
            "arsip harus memuat tepat satu lembaga",
        ));
    };
    let institution_id = parse_uuid(&inst["id"]).ok_or_else(|| {
        AppError::bad_request("ARCHIVE_FORMAT_INVALID", "ID lembaga pada arsip tidak sah")
    })?;
    let code = overrides
        .code
        .clone()
        .or_else(|| inst["code"].as_str().map(str::to_string))
        .unwrap_or_default();
    let name = overrides
        .name
        .clone()
        .or_else(|| inst["name"].as_str().map(str::to_string))
        .unwrap_or_default();
    if code.is_empty() || name.is_empty() {
        return Err(AppError::bad_request(
            "ARCHIVE_FORMAT_INVALID",
            "kode dan nama lembaga wajib ada",
        ));
    }

    let mut conflicts = Vec::new();
    // Institution codes are globally unique (`core_institutions.code UNIQUE`), including deleted ones.
    let code_taken: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM core_institutions WHERE code = $1)")
            .bind(&code)
            .fetch_one(&state.pool)
            .await?;
    if code_taken {
        conflicts.push(JoinConflict {
            kind: "institution_code",
            detail: format!("kode lembaga '{code}' sudah dipakai"),
        });
    }
    // Institution names are unique within one foundation.
    let name_taken: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core_institutions
         WHERE foundation_id = $1 AND name = $2 AND deleted_at IS NULL)",
    )
    .bind(foundation)
    .bind(&name)
    .fetch_one(&state.pool)
    .await?;
    if name_taken {
        conflicts.push(JoinConflict {
            kind: "institution_name",
            detail: format!("nama lembaga '{name}' sudah dipakai di yayasan ini"),
        });
    }
    let id_taken: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM core_institutions WHERE id = $1)")
            .bind(institution_id)
            .fetch_one(&state.pool)
            .await?;
    if id_taken {
        conflicts.push(JoinConflict {
            kind: "institution_id",
            detail: format!("ID lembaga {institution_id} sudah ada di instalasi ini"),
        });
    }

    // Archive modules must be available in this installation's catalog.
    let known: HashSet<&str> = module_catalog::builtin()
        .iter()
        .map(|manifest| manifest.id.as_str())
        .collect();
    for row in rows_of(sections, "core:core_workspace_modules") {
        if let Some(module) = row["module_code"].as_str()
            && !known.contains(module)
        {
            conflicts.push(JoinConflict {
                kind: "module_unavailable",
                detail: format!("modul '{module}' belum tersedia di instalasi yayasan"),
            });
        }
    }

    // People: NIKs already in the foundation are matched; the rest keep their archive IDs.
    let target: Vec<(Uuid, String)> = sqlx::query(
        "SELECT id, nik FROM core_persons WHERE owner_foundation_id = $1 AND deleted_at IS NULL",
    )
    .bind(foundation)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| (row.get("id"), row.get("nik")))
    .collect();
    let by_nik: HashMap<String, Uuid> = target
        .into_iter()
        .map(|(id, nik): (Uuid, String)| (nik, id))
        .collect();

    let mut person_map = HashMap::new();
    let mut unmatched = Vec::new();
    for row in rows_of(sections, "core:core_persons") {
        let id = parse_uuid(&row["id"]).ok_or_else(|| {
            AppError::bad_request("ARCHIVE_FORMAT_INVALID", "ID orang pada arsip tidak sah")
        })?;
        let nik = row["nik"].as_str().ok_or_else(|| {
            AppError::bad_request("ARCHIVE_FORMAT_INVALID", "NIK orang pada arsip kosong")
        })?;
        match by_nik.get(nik) {
            Some(existing) => {
                person_map.insert(id, *existing);
            }
            None => unmatched.push(id),
        }
    }
    if !unmatched.is_empty() {
        let taken: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM core_persons WHERE id = ANY($1)")
            .bind(&unmatched)
            .fetch_all(&state.pool)
            .await?;
        for id in taken {
            conflicts.push(JoinConflict {
                kind: "person_id",
                detail: format!("ID orang {id} sudah dipakai oleh profil lain"),
            });
        }
    }

    Ok(JoinPlan {
        institution_id,
        code,
        name,
        person_map,
        conflicts,
        counts: sections
            .iter()
            .map(|section| (section.name.clone(), section_count(section)))
            .collect(),
    })
}

/// Preview: checks the archive against the target foundation without writing anything.
pub async fn preview(
    state: &AppState,
    foundation: Uuid,
    ndjson: &str,
    public_key: &[u8],
    overrides: &JoinOverrides,
) -> Result<JoinPreview, AppError> {
    let (_manifest, sections) = verify_archive(ndjson, public_key)?;
    let plan = plan(state, foundation, &sections, overrides).await?;
    Ok(JoinPreview {
        institution_id: plan.institution_id,
        code: plan.code,
        name: plan.name,
        sections: plan.counts,
        persons_matched: plan.person_map.len(),
        conflicts: plan.conflicts,
    })
}

/// Rewrites one archive row so it fits the target foundation.
fn rewrite_row(row: &Value, foundation: Uuid, plan: &JoinPlan, table: &str) -> Value {
    let mut row = row.clone();
    let Some(object) = row.as_object_mut() else {
        return row;
    };
    let foundation_value = Value::String(foundation.to_string());
    for column in FOUNDATION_COLUMNS {
        if object.contains_key(*column) {
            object.insert((*column).to_string(), foundation_value.clone());
        }
    }
    for column in CLEARED_COLUMNS {
        if object.contains_key(*column) {
            object.insert((*column).to_string(), Value::Null);
        }
    }
    // References to matched people are pointed to the foundation profile.
    for (column, value) in object.iter_mut() {
        if !column.ends_with("person_id") {
            continue;
        }
        if let Some(mapped) = parse_uuid(value).and_then(|id| plan.person_map.get(&id)) {
            *value = Value::String(mapped.to_string());
        }
    }
    match table {
        "core_institutions" => {
            object.insert("governance_mode".to_string(), json!("MANAGED"));
            object.insert("foundation_id".to_string(), foundation_value);
            object.insert("code".to_string(), json!(plan.code));
            object.insert("name".to_string(), json!(plan.name));
        }
        "core_persons" => {
            object.insert("owner_foundation_id".to_string(), foundation_value);
            object.insert("owner_institution_id".to_string(), Value::Null);
        }
        _ => {}
    }
    row
}

async fn insert_rows(
    tx: &mut Transaction<'_, Postgres>,
    qualified: &str,
    rows: Vec<Value>,
) -> Result<u64, AppError> {
    if rows.is_empty() {
        return Ok(0);
    }
    let sql = format!(
        "INSERT INTO {qualified} SELECT * FROM jsonb_populate_recordset(NULL::{qualified}, $1)
         ON CONFLICT DO NOTHING"
    );
    let result = sqlx::query(&sql)
        .bind(Value::Array(rows))
        .execute(&mut **tx)
        .await
        .map_err(|err| {
            AppError::bad_request("ARCHIVE_IMPORT_FAILED", format!("impor {qualified}: {err}"))
        })?;
    Ok(result.rows_affected())
}

/// Import a standalone institution archive into foundation `foundation`. Remaining conflicts cancel
/// the whole import before the first write. All database writes are in one transaction.
pub async fn join_archive(
    state: &AppState,
    foundation: Uuid,
    ndjson: &str,
    public_key: &[u8],
    overrides: &JoinOverrides,
) -> Result<JoinReport, AppError> {
    let (_manifest, sections) = verify_archive(ndjson, public_key)?;
    let plan = plan(state, foundation, &sections, overrides).await?;
    if !plan.conflicts.is_empty() {
        let list = plan
            .conflicts
            .iter()
            .map(|conflict| conflict.detail.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(AppError::conflict(
            "JOIN_CONFLICT",
            Some("K-67"),
            format!(
                "Impor dibatalkan: {} konflik belum diselesaikan ({list}).",
                plan.conflicts.len()
            ),
        ));
    }

    // Order: core first (parents before children following CORE_SECTIONS), then modules.
    let mut ordered: Vec<&Section> = sections
        .iter()
        .filter(|s| s.name.starts_with("core:"))
        .collect();
    ordered.extend(sections.iter().filter(|s| s.name.starts_with("module:")));

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let mut report = Vec::new();
    for section in ordered {
        let inserted = if let Some(table) = section.name.strip_prefix("core:") {
            if !CORE_SECTIONS.iter().any(|(known, _)| *known == table) {
                return Err(AppError::bad_request(
                    "ARCHIVE_FORMAT_INVALID",
                    "tabel inti tidak dikenal",
                ));
            }
            // People already matched are not inserted again.
            let rows: Vec<Value> = section
                .rows
                .iter()
                .filter(|row| {
                    table != "core_persons"
                        || parse_uuid(&row["id"])
                            .is_none_or(|id| !plan.person_map.contains_key(&id))
                })
                .map(|row| rewrite_row(row, foundation, &plan, table))
                .collect();
            insert_rows(&mut tx, table, rows).await?
        } else if let Some(module) = section.name.strip_prefix("module:") {
            if !module_catalog::builtin().iter().any(|m| m.id == module) {
                return Err(AppError::bad_request(
                    "ARCHIVE_FORMAT_INVALID",
                    "modul tidak dikenal",
                ));
            }
            let schema = format!("m_{module}");
            let mut total = 0;
            for entry in &section.rows {
                let table = entry["table"].as_str().unwrap_or_default();
                if !table
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                {
                    return Err(AppError::bad_request(
                        "ARCHIVE_FORMAT_INVALID",
                        "nama tabel modul tidak sah",
                    ));
                }
                let rows: Vec<Value> = entry["rows"]
                    .as_array()
                    .map(|rows| {
                        rows.iter()
                            .map(|row| rewrite_row(row, foundation, &plan, table))
                            .collect()
                    })
                    .unwrap_or_default();
                total += insert_rows(&mut tx, &format!("{schema}.{table}"), rows).await?;
            }
            total
        } else {
            continue;
        };
        report.push((section.name.clone(), inserted));
    }
    tx.commit().await?;

    let private_files_written = write_private_blobs(state, &sections)?;
    Ok(JoinReport {
        institution_id: plan.institution_id,
        foundation_id: foundation,
        sections: report,
        persons_matched: plan.person_map.len(),
        private_files_written,
    })
}

/// Only foundation admins in their foundation context may merge institutions.
fn foundation_admin(auth: &AuthContext) -> Result<Uuid, AppError> {
    let Some(foundation) = auth.foundation_id else {
        return Err(AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            Some("K-67"),
            "Penggabungan lembaga hanya dari konteks yayasan.",
        ));
    };
    let is_admin = auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"));
    if !is_admin {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("K-67"),
            "Hanya Admin Yayasan yang dapat menggabungkan lembaga mandiri.",
        ));
    }
    Ok(foundation)
}

fn archive_public_key(state: &AppState) -> Result<Vec<u8>, AppError> {
    let public = state.config.archive_public_key.as_deref().ok_or_else(|| {
        AppError::conflict(
            "ARCHIVE_KEY_MISSING",
            None,
            "Penggabungan arsip butuh EDUTREN_ARCHIVE_PUBLIC_KEY.",
        )
    })?;
    hex::decode(public).map_err(|_| AppError::Internal("kunci publik arsip bukan hex".into()))
}

#[derive(serde::Deserialize)]
pub struct JoinBody {
    pub ndjson: String,
    #[serde(flatten)]
    pub overrides: JoinOverrides,
}

/// `POST /api/v1/org-archive/join/preview`: conflict preview, without writing data.
pub async fn join_preview_handler(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(body): Json<JoinBody>,
) -> Result<Json<ApiResponse<JoinPreview>>, AppError> {
    let foundation = foundation_admin(&auth)?;
    let public = archive_public_key(&state)?;
    let preview = preview(&state, foundation, &body.ndjson, &public, &body.overrides).await?;
    Ok(Json(ApiResponse::new(preview)))
}

/// `POST /api/v1/org-archive/join`: import a standalone institution archive into this foundation.
pub async fn join_handler(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(body): Json<JoinBody>,
) -> Result<Json<ApiResponse<JoinReport>>, AppError> {
    let foundation = foundation_admin(&auth)?;
    let public = archive_public_key(&state)?;
    let report = join_archive(&state, foundation, &body.ndjson, &public, &body.overrides).await?;
    record_join(
        &state,
        auth.user_id,
        foundation,
        &report,
        auth.client_ip.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse::new(report)))
}

/// Merge audit: summary only (section count and matched people), without content.
async fn record_join(
    state: &AppState,
    actor: Uuid,
    foundation: Uuid,
    report: &JoinReport,
    ip: Option<&str>,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(actor),
            foundation_id: Some(foundation),
            institution_id: Some(report.institution_id),
            entity_table: "core_institutions",
            entity_id: report.institution_id,
            action: "ARCHIVE_JOIN",
            before_state: None,
            after_state: Some(json!({
                "sections": report.sections.len(),
                "persons_matched": report.persons_matched,
                "private_files_written": report.private_files_written,
            })),
            ip_address: ip,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

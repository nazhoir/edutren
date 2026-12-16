//! Daftar rujukan ringan untuk pemilih relasi (EntityPicker).
//!
//! Picker hanya butuh `id` + label singkat, tidak NIK, uang, atau rahasia. Endpoint ini
//! dipakai supaya peran yang tidak memegang izin baca domain (mis. guru memilih siswa,
//! bendahara memilih pegawai) tetap dapat memilih relasi tanpa membuka daftar penuh
//! yang memuat kolom sensibel. Daftar penuh tetap dijaga `*Read` masing-masing modul.
use axum::{Json, Router, extract::State, routing::get};
use postren_shared::{ApiResponse, AppError};
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;

use crate::{middleware::AuthContext, state::AppState};

#[derive(Debug, Serialize)]
pub struct ReferenceRow {
    pub id: Value,
    pub label: String,
    pub hint: Option<String>,
}

/// Tabel rujukan yang boleh dibaca semua peran staf.
///
/// (`nama publik`, `tabel`, `ekspresi label`, `ekspresi petunjuk`). Tabel ber-scope
/// disaring `scope_type`/`scope_id` dari token; tabel global (`core_persons`,
/// `core_institutions`) disaring ke lembaga pemanggil. Yang keluar hanya id, label,
/// dan petunjuk — NIK, uang, dan rahasia tidak pernah ikut.
const REFERENCES: &[(&str, &str, &str, &str)] = &[
    ("students", "m_students.mod_students", "full_name", "nis"),
    ("employees", "m_employees.mod_employees", "full_name", "nik"),
    (
        "study-groups",
        "m_academic.edu_study_groups",
        "name",
        "group_type",
    ),
    (
        "teaching-assignments",
        "m_academic.edu_teaching_assignments",
        "COALESCE(group_label, sk_number, id::text)",
        "weekly_hours",
    ),
    ("subjects", "m_academic.edu_subjects", "name", "code"),
    (
        "periods",
        "m_academic.edu_academic_periods",
        "name",
        "starts_on",
    ),
    ("rooms", "m_academic.edu_rooms", "name", "code"),
    ("journals", "m_journal.jrn_journals", "name", "code"),
    ("books", "m_library.lib_catalog_books", "title", "isbn"),
    (
        "warehouses",
        "m_inventory.mod_inventory_warehouses",
        "name",
        "code",
    ),
    ("institutions", "core_institutions", "name", "code"),
];

/// Tabel global tanpa `scope_type`/`scope_id`; disaring lewat pemilik lembaga.
const GLOBAL_TABLES: &[&str] = &["core_institutions"];

fn reference_table(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    REFERENCES
        .iter()
        .find(|(public, ..)| *public == name)
        .map(|(_, table, label, hint)| (*table, *label, *hint))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/{name}", get(list_references))
        .route("/{name}/{id}", get(get_reference))
}

/// `GET /api/v1/refs/{nama}?q=&limit=`: id + label pada ruang kerja pemanggil.
pub async fn list_references(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(name): axum::extract::Path<String>,
    axum::extract::Query(query): axum::extract::Query<postren_shared::ListQuery>,
) -> Result<Json<ApiResponse<Vec<ReferenceRow>>>, AppError> {
    let (table, label, hint) = reference_table(&name).ok_or_else(|| {
        AppError::not_found("REFERENCE_UNKNOWN", "Daftar rujukan ini tidak dikenal.")
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let needle = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let filter = if GLOBAL_TABLES.contains(&table) {
        "id = $2 OR foundation_id = $2"
    } else {
        "scope_type = $3 AND scope_id = $4"
    };
    let sql = format!(
        "SELECT id, {label}::text AS label, {hint}::text AS hint
         FROM {table}
         WHERE {filter}
           AND ($1::text IS NULL OR {label}::text ILIKE $1)
         ORDER BY label LIMIT $5"
    );
    let rows = sqlx::query(&sql)
        .bind(needle.map(|q| format!("%{q}%")))
        .bind(auth.institution_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.clamped_limit())
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| ReferenceRow {
            id: row.get::<Value, _>("id"),
            label: row.get::<Option<String>, _>("label").unwrap_or_default(),
            hint: row.get::<Option<String>, _>("hint"),
        })
        .collect();
    Ok(Json(ApiResponse::new(rows)))
}

/// `GET /api/v1/refs/{nama}/{id}`: satu label, mis. untuk menampilkan nilai terpilih.
pub async fn get_reference(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path((name, id)): axum::extract::Path<(String, uuid::Uuid)>,
) -> Result<Json<ApiResponse<ReferenceRow>>, AppError> {
    let (table, label, hint) = reference_table(&name).ok_or_else(|| {
        AppError::not_found("REFERENCE_UNKNOWN", "Daftar rujukan ini tidak dikenal.")
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let filter = if GLOBAL_TABLES.contains(&table) {
        "id = $2 OR foundation_id = $2"
    } else {
        "scope_type = $3 AND scope_id = $4"
    };
    let sql = format!(
        "SELECT id, {label}::text AS label, {hint}::text AS hint
         FROM {table} WHERE id = $1 AND ({filter})"
    );
    let row = sqlx::query(&sql)
        .bind(id)
        .bind(auth.institution_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("REFERENCE_NOT_FOUND", "Rujukan tidak ditemukan."))?;
    Ok(Json(ApiResponse::new(ReferenceRow {
        id: row.get::<Value, _>("id"),
        label: row.get::<Option<String>, _>("label").unwrap_or_default(),
        hint: row.get::<Option<String>, _>("hint"),
    })))
}

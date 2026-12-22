//! Lightweight reference lists for relation pickers (EntityPicker).
//!
//! A picker only needs `id` + a short label, not NIK, money, or secrets. This endpoint
//! exists so roles without a domain read permission (e.g. teachers picking students,
//! treasurers picking employees) can still pick relations without opening the full list
//! that holds sensitive columns. Full lists are still guarded by each module's `*Read`.
use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError};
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

/// Reference tables readable by all staff roles.
///
/// (`public name`, `table`, `label expression`, `hint expression`). Scoped tables
/// are filtered by `scope_type`/`scope_id` from the token; global tables (`core_persons`,
/// `core_institutions`) are filtered to the caller's institution. Only id, label,
/// and hint come out — NIK, money, and secrets are never included.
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

/// Global tables without `scope_type`/`scope_id`; filtered through the owning institution.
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

/// `GET /api/v1/refs/{name}?q=&limit=`: id + label in the caller's workspace.
pub async fn list_references(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(name): axum::extract::Path<String>,
    axum::extract::Query(query): axum::extract::Query<edutren_shared::ListQuery>,
) -> Result<Json<ApiResponse<Vec<ReferenceRow>>>, AppError> {
    if name == "users" {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let needle = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
        let rows = sqlx::query(
            "SELECT DISTINCT ON (u.full_name, u.id) u.id, u.full_name AS label, m.role_code AS hint
             FROM core_context_memberships m
             JOIN core_users u ON u.id = m.user_id
             WHERE m.is_active = TRUE
               AND u.is_active = TRUE
               AND m.scope_type = $1
               AND (($1 = 'FOUNDATION' AND m.foundation_id = $2)
                    OR ($1 = 'INSTITUTION' AND m.institution_id = $2))
               AND ($3::text IS NULL OR u.full_name ILIKE $3)
             ORDER BY u.full_name ASC, u.id ASC
             LIMIT $4",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(needle.map(|q| format!("%{q}%")))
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
        return Ok(Json(ApiResponse::new(rows)));
    }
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

/// `GET /api/v1/refs/{name}/{id}`: one label, e.g. to show a selected value.
pub async fn get_reference(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path((name, id)): axum::extract::Path<(String, uuid::Uuid)>,
) -> Result<Json<ApiResponse<ReferenceRow>>, AppError> {
    if name == "users" {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        let row = sqlx::query(
            "SELECT u.id, u.full_name AS label, m.role_code AS hint
             FROM core_context_memberships m
             JOIN core_users u ON u.id = m.user_id
             WHERE u.id = $1
               AND m.is_active = TRUE
               AND u.is_active = TRUE
               AND m.scope_type = $2
               AND (($2 = 'FOUNDATION' AND m.foundation_id = $3)
                    OR ($2 = 'INSTITUTION' AND m.institution_id = $3))
             LIMIT 1",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("REFERENCE_NOT_FOUND", "Rujukan tidak ditemukan."))?;
        return Ok(Json(ApiResponse::new(ReferenceRow {
            id: row.get::<Value, _>("id"),
            label: row.get::<Option<String>, _>("label").unwrap_or_default(),
            hint: row.get::<Option<String>, _>("hint"),
        })));
    }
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

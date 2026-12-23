//! Lightweight reference lists for relation pickers (EntityPicker).
//!
//! A picker only needs `id` + a short label, not NIK, money, or secrets. This endpoint
//! exists so roles without a domain read permission (e.g. teachers picking students,
//! treasurers picking employees) can still pick relations without opening the full list
//! that holds sensitive columns. Full lists are still guarded by each module's `*Read`.
use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::Serialize;
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

use crate::{
    foundation_basic::{FOUNDATION_BASIC_TABLES, VISIBLE_SUBJECT_FILTER},
    middleware::AuthContext,
    registry::ScopeType,
    state::AppState,
};

#[derive(Debug, Serialize, FromRow)]
pub struct ReferenceRow {
    pub id: Uuid,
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
    (
        "employees",
        "m_employees.mod_employees",
        "full_name",
        "COALESCE(member_number, position)",
    ),
    (
        "study-groups",
        "m_academic.edu_study_groups",
        "name",
        // The same class name returns every semester; the semester tells them apart.
        "(SELECT p.name FROM m_academic.edu_academic_periods p WHERE p.id = period_id)",
    ),
    (
        "teaching-assignments",
        "m_academic.edu_teaching_assignments",
        "COALESCE(group_label, sk_number, id::text)",
        "weekly_hours",
    ),
    ("subjects", "m_academic.edu_subjects", "name", "code"),
    (
        "study-programs",
        "m_academic.pt_study_programs",
        "name",
        "code",
    ),
    (
        "periods",
        "m_academic.edu_academic_periods",
        "name",
        "starts_on",
    ),
    ("rooms", "m_academic.edu_rooms", "name", "code"),
    ("journals", "m_journal.jrn_journals", "name", "issn"),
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

/// Public names of the reference lists.
pub fn names() -> impl Iterator<Item = &'static str> {
    REFERENCES.iter().map(|(name, ..)| *name)
}

/// Row filter of a reference table. `$1`/`$2` = active scope, `$3` = the caller's foundation.
fn scope_filter(table: &str) -> &'static str {
    if GLOBAL_TABLES.contains(&table) {
        return "(($1 = 'INSTITUTION' AND id = $2) OR ($1 = 'FOUNDATION' AND foundation_id = $2))";
    }
    if table == "m_academic.edu_subjects" {
        return VISIBLE_SUBJECT_FILTER;
    }
    // Basic academic data set by the Foundation is used by its institutions (K-61).
    let inherited = FOUNDATION_BASIC_TABLES
        .iter()
        .any(|(_, name)| table.ends_with(&format!(".{name}")));
    if inherited {
        "((scope_type = $1 AND scope_id = $2) OR (scope_type = 'FOUNDATION' AND scope_id = $3))"
    } else {
        "scope_type = $1 AND scope_id = $2"
    }
}

/// Is `id` a row of reference list `name` that this workspace may use?
///
/// Foreign keys ignore the workspace, so writes that take a reference from the
/// client check it here.
pub async fn reference_in_scope<'e, E>(
    executor: E,
    name: &str,
    scope_type: ScopeType,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    id: Uuid,
) -> Result<bool, AppError>
where
    E: PgExecutor<'e>,
{
    let (table, ..) = known_reference(name)?;
    let filter = scope_filter(table);
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = $4 AND ({filter}))");
    Ok(sqlx::query_scalar(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .bind(id)
        .fetch_one(executor)
        .await?)
}

fn known_reference(name: &str) -> Result<(&'static str, &'static str, &'static str), AppError> {
    reference_table(name).ok_or_else(|| {
        AppError::not_found("REFERENCE_UNKNOWN", "Daftar rujukan ini tidak dikenal.")
    })
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/{name}", get(list_references))
        .route("/{name}/{id}", get(get_reference))
}

/// Staff accounts with an active membership in the workspace.
const USERS_SQL: &str = "
    SELECT DISTINCT ON (u.id) u.id, u.full_name AS label, m.role_code AS hint
    FROM core_context_memberships m
    JOIN core_users u ON u.id = m.user_id
    WHERE m.is_active = TRUE
      AND u.is_active = TRUE
      AND m.scope_type = $1
      AND (($1 = 'FOUNDATION' AND m.foundation_id = $2)
           OR ($1 = 'INSTITUTION' AND m.institution_id = $2))

    ORDER BY u.id, m.role_code";

fn source_sql(name: &str) -> Result<String, AppError> {
    if name == "users" {
        return Ok(USERS_SQL.to_string());
    }
    let (table, label, hint) = known_reference(name)?;
    let filter = scope_filter(table);
    Ok(format!(
        "SELECT id, COALESCE({label}::text, '') AS label, {hint}::text AS hint
         FROM {table} WHERE {filter}"
    ))
}

/// `GET /api/v1/refs/{name}?q=&limit=&cursor=`: id + label in the caller's workspace.
pub async fn list_references(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(name): axum::extract::Path<String>,
    axum::extract::Query(query): axum::extract::Query<ListQuery>,
) -> Result<Json<PaginatedResponse<ReferenceRow>>, AppError> {
    let source = source_sql(&name)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let needle = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let limit = query.clamped_limit();
    let sql = format!(
        "WITH source AS ({source})
         SELECT id, label, hint FROM source
         WHERE ($4::text IS NULL OR label ILIKE $4)
           AND ($5::uuid IS NULL
                OR (label, id) > (SELECT c.label, c.id FROM source c WHERE c.id = $5))
         ORDER BY label, id
         LIMIT $6"
    );
    let rows = sqlx::query_as::<_, ReferenceRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(auth.foundation_id)
        .bind(needle.map(|q| format!("%{q}%")))
        .bind(query.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// `GET /api/v1/refs/{name}/{id}`: one label, e.g. to show a selected value.
pub async fn get_reference(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path((name, id)): axum::extract::Path<(String, Uuid)>,
) -> Result<Json<ApiResponse<ReferenceRow>>, AppError> {
    let source = source_sql(&name)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!("WITH source AS ({source}) SELECT id, label, hint FROM source WHERE id = $4");
    let row = sqlx::query_as::<_, ReferenceRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(auth.foundation_id)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("REFERENCE_NOT_FOUND", "Rujukan tidak ditemukan."))?;
    Ok(Json(ApiResponse::new(row)))
}

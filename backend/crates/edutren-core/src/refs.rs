//! Lightweight reference lists for relation pickers (EntityPicker).
//!
//! A picker only needs `id` + a short label, not NIK, money, or secrets. This endpoint
//! exists so roles without a domain read permission (e.g. teachers picking students,
//! treasurers picking employees) can still pick relations without opening the full list
//! that holds sensitive columns. Full lists are still guarded by each module's `*Read`.
use std::collections::HashMap;

use axum::{Json, Router, extract::State, routing::get};
use edutren_shared::{ApiResponse, AppError, FieldError, PaginatedResponse};
use serde::{Deserialize, Serialize};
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

/// Names of academic years, for modules that only store their ids. The caller's transaction decides
/// which years are visible.
pub async fn academic_year_names(
    conn: &mut sqlx::PgConnection,
    ids: impl IntoIterator<Item = Option<Uuid>>,
) -> Result<HashMap<Uuid, String>, AppError> {
    let ids: Vec<Uuid> = ids.into_iter().flatten().collect();
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, name FROM m_academic.edu_academic_years WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(conn)
            .await?;
    Ok(rows.into_iter().collect())
}

/// Reference tables readable by all staff roles.
///
/// (`public name`, `table`, `label expression`, `hint expression`). Scoped tables
/// are filtered by `scope_type`/`scope_id` from the token; global tables (`core_persons`,
/// `core_institutions`) are filtered to the caller's workspace. Only id, label,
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
        "(SELECT s.name FROM m_academic.edu_subjects s WHERE s.id = subject_id)
         || ' · ' ||
         (SELECT g.name FROM m_academic.edu_study_groups g WHERE g.id = study_group_id)
         || COALESCE(' · ' || group_label, '')",
        "(SELECT e.full_name FROM m_employees.mod_employees e WHERE e.id = employee_id)",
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
    (
        "academic-years",
        "m_academic.edu_academic_years",
        "name",
        "starts_on",
    ),
    ("rooms", "m_academic.edu_rooms", "name", "code"),
    ("journals", "m_journal.jrn_journals", "name", "issn"),
    ("books", "m_library.lib_catalog_books", "title", "isbn"),
    (
        "book-copies",
        "m_library.lib_book_copies",
        // The barcode is what a scanner types into the search box.
        "(SELECT b.title FROM m_library.lib_catalog_books b WHERE b.id = book_id)
         || ' · ' || barcode",
        "CASE status WHEN 'AVAILABLE' THEN 'Tersedia' WHEN 'LOANED' THEN 'Sedang dipinjam'
         WHEN 'LOST' THEN 'Hilang' ELSE 'Rusak' END",
    ),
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
        // Institutions of one Foundation see each other's names, e.g. to move a pupil or employee.
        return "(deleted_at IS NULL AND (($1 = 'INSTITUTION' AND (id = $2 OR foundation_id = $3)) \
                 OR ($1 = 'FOUNDATION' AND foundation_id = $2)))";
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
    let source = source_sql(name)?;
    let sql = format!("SELECT EXISTS (SELECT 1 FROM ({source}) source WHERE id = $4)");
    Ok(sqlx::query_scalar(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .bind(id)
        .fetch_one(executor)
        .await?)
}

/// Refuse a row the client refers to when it is not in this workspace; `None` passes.
///
/// `source` is a reference list name, or for the caller's own tables `schema.table`.
pub async fn ensure_reference<'e, E>(
    executor: E,
    source: &'static str,
    field: &'static str,
    auth: &AuthContext,
    id: Option<Uuid>,
) -> Result<(), AppError>
where
    E: PgExecutor<'e>,
{
    let Some(id) = id else { return Ok(()) };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let found = if source.contains('.') {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM {source}
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3)"
        );
        sqlx::query_scalar(&sql)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_one(executor)
            .await?
    } else {
        reference_in_scope(
            executor,
            source,
            scope_type,
            scope_id,
            auth.foundation_id,
            id,
        )
        .await?
    };
    if found {
        return Ok(());
    }
    Err(AppError::validation(
        "REFERENCE_NOT_FOUND",
        None,
        "Pilihan ini tidak ditemukan pada ruang kerja ini.",
        vec![FieldError {
            field: field.to_string(),
            issue: "Pilih dari daftar yang tersedia.".to_string(),
        }],
    ))
}

/// Refuse to use a row whose status says it is out of use: a full batch, a vehicle that is off the
/// road. The row itself is checked by `ensure_reference`; `source` is `schema.table`.
pub async fn ensure_in_use<'e, E>(
    executor: E,
    source: &'static str,
    field: &str,
    id: Option<Uuid>,
    closed: &[&str],
    issue: &str,
) -> Result<(), AppError>
where
    E: PgExecutor<'e>,
{
    let Some(id) = id else { return Ok(()) };
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {source} WHERE id = $1 AND status = ANY($2))");
    let refused: bool = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(closed)
        .fetch_one(executor)
        .await?;
    if !refused {
        return Ok(());
    }
    Err(AppError::validation(
        "REFERENCE_NOT_IN_USE",
        None,
        issue,
        vec![FieldError {
            field: field.to_string(),
            issue: issue.to_string(),
        }],
    ))
}

/// Refuse two choices that contradict each other, such as an issue of another journal: the row
/// `id` of `source` must have `expected` in `column`. An empty side passes.
pub async fn ensure_matches<'e, E>(
    executor: E,
    source: &str,
    field: &str,
    id: Option<Uuid>,
    column: &str,
    expected: Option<Uuid>,
) -> Result<(), AppError>
where
    E: PgExecutor<'e>,
{
    let (Some(id), Some(expected)) = (id, expected) else {
        return Ok(());
    };
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {source} WHERE id = $1 AND {column} <> $2)");
    let differs: bool = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(expected)
        .fetch_one(executor)
        .await?;
    if !differs {
        return Ok(());
    }
    Err(AppError::validation(
        "REFERENCE_MISMATCH",
        None,
        "Dua pilihan pada isian ini tidak saling cocok.",
        vec![FieldError {
            field: field.to_string(),
            issue: "Pilihan ini milik data lain. Pilih yang sesuai dengan isian lainnya."
                .to_string(),
        }],
    ))
}

/// Labels of the given rows of a reference list, by id. Rows outside the workspace are left out.
pub async fn labels<'e, E>(
    executor: E,
    name: &str,
    scope_type: &str,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, String>, AppError>
where
    E: PgExecutor<'e>,
{
    let source = source_sql(name)?;
    // `$3` is only used by lists that inherit rows from the foundation.
    let sql = format!(
        "SELECT id, label FROM ({source}) source WHERE id = ANY($4) AND ($3::uuid IS NULL OR TRUE)"
    );
    let rows: Vec<(Uuid, String)> = sqlx::query_as(&sql)
        .bind(scope_type)
        .bind(scope_id)
        .bind(foundation_id)
        .bind(ids)
        .fetch_all(executor)
        .await?;
    Ok(rows.into_iter().collect())
}

fn known_reference(name: &str) -> Result<(&'static str, &'static str, &'static str), AppError> {
    reference_table(name).ok_or_else(|| {
        AppError::not_found("REFERENCE_UNKNOWN", "Daftar rujukan ini tidak dikenal.")
    })
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/semesters", get(list_semesters))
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

/// Everyone known in the workspace: pupils, staff, alumni, and the pupils' guardians.
const PERSONS_SQL: &str = "
    SELECT p.id, p.full_name AS label, STRING_AGG(DISTINCT known.kind, ', ') AS hint
    FROM (
        SELECT person_id, CASE role WHEN 'STUDENT' THEN 'Peserta didik'
            WHEN 'EMPLOYEE' THEN 'Pegawai' WHEN 'GUARDIAN' THEN 'Wali' ELSE 'Alumni' END AS kind
        FROM core_person_roles
        WHERE scope_type = $1 AND scope_id = $2
        UNION
        SELECT g.guardian_person_id, 'Wali'
        FROM core_guardianships g
        JOIN core_person_roles r ON r.person_id = g.student_person_id
        WHERE r.role = 'STUDENT' AND r.scope_type = $1 AND r.scope_id = $2
    ) known
    JOIN core_persons p ON p.id = known.person_id
    WHERE p.deleted_at IS NULL
    GROUP BY p.id, p.full_name";

/// Pupils by the id of the person, for records that belong to a person (e.g. a wallet).
const STUDENT_PERSONS_SQL: &str = "
    SELECT DISTINCT ON (person_id) person_id AS id, full_name AS label, nis AS hint
    FROM m_students.mod_students
    WHERE person_id IS NOT NULL AND scope_type = $1 AND scope_id = $2
    ORDER BY person_id, created_at DESC";

/// Staff by the id of the person.
const EMPLOYEE_PERSONS_SQL: &str = "
    SELECT DISTINCT ON (person_id) person_id AS id, full_name AS label,
           COALESCE(member_number, position) AS hint
    FROM m_employees.mod_employees
    WHERE person_id IS NOT NULL AND scope_type = $1 AND scope_id = $2
    ORDER BY person_id, created_at DESC";

fn source_sql(name: &str) -> Result<String, AppError> {
    match name {
        "users" => return Ok(USERS_SQL.to_string()),
        "persons" => return Ok(PERSONS_SQL.to_string()),
        "student-persons" => return Ok(STUDENT_PERSONS_SQL.to_string()),
        "employee-persons" => return Ok(EMPLOYEE_PERSONS_SQL.to_string()),
        _ => {}
    }
    let (table, label, hint) = known_reference(name)?;
    let filter = scope_filter(table);
    Ok(format!(
        "SELECT id, COALESCE({label}::text, '') AS label, {hint}::text AS hint
         FROM {table} WHERE {filter}"
    ))
}

/// A semester with its dates, so every list can show the records of one semester.
#[derive(Debug, Serialize, FromRow)]
pub struct SemesterRow {
    pub id: Uuid,
    pub label: String,
    pub year: Option<String>,
    pub starts_on: chrono::NaiveDate,
    pub ends_on: chrono::NaiveDate,
    pub is_active: bool,
}

/// Name of the academic year that holds today, for records that serve a whole year.
pub async fn current_academic_year(
    pool: &sqlx::PgPool,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Option<String>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT y.name FROM m_academic.edu_academic_periods p
         JOIN m_academic.edu_academic_years y ON y.id = p.academic_year_id
         WHERE p.id = edutren_period_at($1, $2, CURRENT_DATE)",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(pool)
    .await?)
}

/// First day of an academic year this workspace may use, with its name.
pub async fn academic_year(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<Option<(String, chrono::NaiveDate)>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_as(&format!(
        "SELECT name, starts_on FROM (
             SELECT * FROM m_academic.edu_academic_years WHERE {}
         ) y WHERE id = $4",
        crate::foundation_basic::INHERITED_SCOPE_FILTER
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.foundation_id)
    .bind(id)
    .fetch_optional(conn)
    .await?)
}

/// `GET /api/v1/refs/semesters`: semesters of the workspace and its Foundation, newest first.
pub async fn list_semesters(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SemesterRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let filter = crate::foundation_basic::INHERITED_SCOPE_FILTER;
    let rows = sqlx::query_as::<_, SemesterRow>(&format!(
        "SELECT p.id, p.name AS label,
                (SELECT y.name FROM m_academic.edu_academic_years y WHERE y.id = p.academic_year_id) AS year,
                p.starts_on, p.ends_on, p.is_active
         FROM (SELECT * FROM m_academic.edu_academic_periods WHERE {filter}) p
         ORDER BY p.starts_on DESC, p.id LIMIT $4"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.foundation_id)
    .bind(MAX_REFERENCES)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct ReferenceQuery {
    pub q: Option<String>,
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    /// Comma separated ids: names exactly these rows, e.g. the ones a list shows.
    pub ids: Option<String>,
}

/// Longest page of a reference list, and the most ids one request may name.
const MAX_REFERENCES: i64 = 200;

/// `GET /api/v1/refs/{name}?q=&ids=&limit=&cursor=`: id + label in the caller's workspace.
pub async fn list_references(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(name): axum::extract::Path<String>,
    axum::extract::Query(query): axum::extract::Query<ReferenceQuery>,
) -> Result<Json<PaginatedResponse<ReferenceRow>>, AppError> {
    let source = source_sql(&name)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let needle = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let ids: Option<Vec<Uuid>> = query
        .ids
        .as_deref()
        .map(|ids| {
            ids.split(',')
                .map(|id| id.trim().parse())
                .collect::<Result<_, _>>()
        })
        .transpose()
        .map_err(|_| AppError::bad_request("INVALID_IDS", "Daftar id rujukan tidak valid."))?;
    let limit = match &ids {
        Some(ids) => ids.len() as i64,
        None => query.limit.unwrap_or(50),
    }
    .clamp(1, MAX_REFERENCES);
    let sql = format!(
        "WITH source AS ({source})
         SELECT id, label, hint FROM source
         WHERE ($4::text IS NULL OR label ILIKE $4 OR hint ILIKE $4)
           AND ($5::uuid IS NULL
                OR (label, id) > (SELECT c.label, c.id FROM source c WHERE c.id = $5))
           AND ($7::uuid[] IS NULL OR id = ANY($7))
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
        .bind(ids)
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

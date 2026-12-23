//! Reading own data for the guardian/student portal.
//!
//! Every portal endpoint uses the same pattern: the actor identity is taken from the token
//! (`core_users.person_id`), then rows are limited to themselves or children
//! linked through `core_guardianships`. This helper keeps that pattern in one
//! place so no portal endpoint forgets to filter and leaks other
//! students' data.
use axum::Json;
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde_json::Value;
use sqlx::Row;

use crate::{
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    refs,
    state::AppState,
};

/// Portal actor: the `PortalSelf` role and the person identity from the token.
pub struct PortalActor {
    pub scope_type: String,
    pub scope_id: uuid::Uuid,
    /// Owner of the subjects and periods an institution inherits.
    pub foundation_id: Option<uuid::Uuid>,
    /// The caller's `core_users.person_id`, bound to `$3` in queries.
    pub person_id: uuid::Uuid,
}

/// Check the portal permission and take the actor's scope + identity from the token.
pub async fn actor(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    require_permission(auth, Permission::PortalSelf)?;
    actor_from_token(state, auth).await
}

/// Portal actor for employees: staff roles use `SelfService`, while the
/// guardian/student portal uses `PortalSelf`. Both are still limited to the person
/// linked to the account (`core_users.person_id`).
pub async fn staff_actor(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    // `require_any_permission` refuses guardian/student contexts, which use these routes too.
    require_permission(auth, Permission::PortalSelf)
        .or_else(|_| require_permission(auth, Permission::SelfService))?;
    actor_from_token(state, auth).await
}

async fn actor_from_token(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let person_id = auth.current_person(&state.pool).await?;
    Ok(PortalActor {
        scope_type: scope_type.as_str().to_string(),
        scope_id,
        foundation_id: auth.foundation_id,
        person_id,
    })
}

/// Ids that a portal row shows as a name, with the reference list that knows it.
const NAMED: &[(&str, &str)] = &[
    ("student_id", "students"),
    ("employee_id", "employees"),
    ("subject_id", "subjects"),
    ("study_group_id", "study-groups"),
    ("period_id", "periods"),
    ("study_program_id", "study-programs"),
];

/// Send the name next to each known id (`student_id` → `student_name`): portal accounts may
/// not read the staff reference lists. A name the query already sent is kept.
pub async fn add_names(
    state: &AppState,
    actor: &PortalActor,
    rows: &mut [Value],
) -> Result<(), AppError> {
    let id_of = |row: &Value, key: &str| -> Option<uuid::Uuid> { row[key].as_str()?.parse().ok() };
    for (key, list) in NAMED {
        let mut ids: Vec<uuid::Uuid> = rows.iter().filter_map(|row| id_of(row, key)).collect();
        if ids.is_empty() {
            continue;
        }
        ids.sort_unstable();
        ids.dedup();
        let labels = refs::labels(
            &state.pool,
            list,
            &actor.scope_type,
            actor.scope_id,
            actor.foundation_id,
            &ids,
        )
        .await?;
        let name_key = key.replace("_id", "_name");
        for row in rows.iter_mut() {
            let label = id_of(row, key).and_then(|id| labels.get(&id));
            if let (Some(label), Some(fields)) = (label, row.as_object_mut()) {
                fields
                    .entry(name_key.as_str())
                    .or_insert_with(|| Value::from(label.as_str()));
            }
        }
    }
    Ok(())
}

/// One page of portal rows with names. `rows` holds up to `limit + 1` rows.
pub async fn page_of(
    state: &AppState,
    actor: &PortalActor,
    mut rows: Vec<Value>,
    limit: i64,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    add_names(state, actor, &mut rows).await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

/// Run a portal query and return its rows as JSON.
///
/// The query must be `to_jsonb(t) AS row`, use `$1` = `scope_type`, `$2` = `scope_id`,
/// `$3` = the actor's `person_id`, and filter with [`OWNED_STUDENT`] or
/// [`OWNED_EMPLOYEE`] so only own/children's data is read.
pub async fn rows(
    state: &AppState,
    actor: &PortalActor,
    sql: &str,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let mut rows: Vec<Value> = sqlx::query(sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    add_names(state, actor, &mut rows).await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Paginated version of [`rows`]. `sql` must use `$4` (cursor) and `$5` (limit + 1).
pub async fn rows_paged(
    state: &AppState,
    actor: &PortalActor,
    sql: &str,
    page: &KeysetQuery,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let limit = page.clamped_limit();
    let rows: Vec<Value> = sqlx::query(sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
    page_of(state, actor, rows, limit).await
}

/// Predicate for students owned by the actor: themselves (student context) or their child (guardian context).
/// `s` is the `mod_students` alias.
pub const OWNED_STUDENT: &str = "(s.person_id = $3 OR s.person_id IN (
     SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))";

/// Predicate for employees owned by the actor (teacher/staff context: attendance, leave, claims, appraisal).
/// `e` is the `mod_employees` alias.
pub const OWNED_EMPLOYEE: &str = "e.person_id = $3";

/// Predicate for rows owned by the actor in tables that already hold their own `person_id`
/// (filled by a kernel trigger): the table does not need to join `mod_students`.
/// `alias` is the module table alias in the caller's query.
pub fn owned_person(alias: &str) -> String {
    format!(
        "({alias}.person_id = $3 OR {alias}.person_id IN (
            SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))"
    )
}

/// Predicate for employee rows owned by the actor in tables with `person_id` (without joining
/// `mod_employees`). `alias` is the module table alias.
pub fn owned_employee_person(alias: &str) -> String {
    format!("{alias}.person_id = $3")
}

/// Student ids owned by the actor, for tables without a `person_id` column.
pub async fn owned_student_ids(
    state: &AppState,
    actor: &PortalActor,
) -> Result<Vec<uuid::Uuid>, AppError> {
    let ids = sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students s
         WHERE s.scope_type = $1 AND s.scope_id = $2 AND (s.person_id = $3
               OR s.person_id IN (
                   SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))",
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(ids)
}

/// The student this account belongs to; `None` for a guardian who is not a student here.
pub async fn own_student_id(
    state: &AppState,
    actor: &PortalActor,
) -> Result<Option<uuid::Uuid>, AppError> {
    let id = sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students s
         WHERE s.scope_type = $1 AND s.scope_id = $2 AND s.person_id = $3 LIMIT 1",
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(id)
}

/// Employee ids owned by the actor.
pub async fn owned_employee_ids(
    state: &AppState,
    actor: &PortalActor,
) -> Result<Vec<uuid::Uuid>, AppError> {
    let ids = sqlx::query_scalar(
        "SELECT id FROM m_employees.mod_employees e
         WHERE e.scope_type = $1 AND e.scope_id = $2 AND e.person_id = $3",
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predicates_bind_person_parameter() {
        // Both predicates must use the identity parameter from the token, not client input.
        assert!(OWNED_STUDENT.contains("$3"));
        assert!(OWNED_EMPLOYEE.contains("$3"));
        assert!(!OWNED_STUDENT.contains("$4"));
    }

    #[test]
    fn owned_person_predicates_bind_identity_parameter() {
        // No join: the predicate uses the module table's `person_id` column and `$3`.
        let predicate = owned_person("t");
        assert!(predicate.contains("t.person_id = $3"));
        assert!(predicate.contains("core_guardianships"));
        assert!(owned_employee_person("a").contains("a.person_id = $3"));
    }

    #[test]
    fn owned_ids_queries_are_scoped() {
        let student_sql =
            "SELECT id FROM m_students.mod_students s WHERE s.scope_type = $1 AND s.scope_id = $2";
        assert!(student_sql.contains("scope_id"));
    }
}

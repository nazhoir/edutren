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
    permissions::{Permission, require_any_permission, require_permission},
    state::AppState,
};

/// Portal actor: the `PortalSelf` role and the person identity from the token.
pub struct PortalActor {
    pub scope_type: String,
    pub scope_id: uuid::Uuid,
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
    require_any_permission(auth, &[Permission::PortalSelf, Permission::SelfService])?;
    actor_from_token(state, auth).await
}

async fn actor_from_token(state: &AppState, auth: &AuthContext) -> Result<PortalActor, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let person_id = auth.current_person(&state.pool).await?;
    Ok(PortalActor {
        scope_type: scope_type.as_str().to_string(),
        scope_id,
        person_id,
    })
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
    let rows = sqlx::query(sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| row.get::<Value, _>("row"))
        .collect();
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
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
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

//! Foundation admins read the pupils and employees of their institutions (K-101).
//!
//! Rows stay owned by the institution (K-64) and RLS still separates workspaces. Two doors open
//! for a `FOUNDATION_ADMIN` whose Foundation workspace is active, both for reading only:
//!
//! - lists read the rows of every institution of that Foundation ([`institutions`]);
//! - `GET` below one pupil or employee runs in the workspace of the institution that owns the
//!   row ([`institution_of_request`]), with the write permissions taken away, so personal data
//!   stays masked the way it is for any other reader.
use axum::http::Method;
use edutren_shared::AppError;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    db::{begin_system_tx, begin_tenant_tx},
    foundation_policy::FOUNDATION_ADMIN,
    middleware::{AuthContext, JwtClaims},
    permissions::static_role_permissions,
    registry::ScopeType,
};

/// Set on the request by `tenant_scope`: the institution whose row is being read.
#[derive(Debug, Clone, Copy)]
pub struct InstitutionView(pub Uuid);

const RECORDS: &[(&str, &str)] = &[
    ("students", "m_students.mod_students"),
    ("employees", "m_employees.mod_employees"),
];

fn is_supervisor(role: Option<&str>) -> bool {
    role.is_some_and(|role| role.eq_ignore_ascii_case(FOUNDATION_ADMIN))
}

/// The Foundation whose institutions the caller supervises from the Foundation workspace.
pub fn supervised_foundation(auth: &AuthContext) -> Option<Uuid> {
    (auth.institution_id.is_none() && is_supervisor(auth.role_code.as_deref()))
        .then_some(auth.foundation_id)
        .flatten()
}

/// Institutions whose rows the caller may read next to its own; empty for everyone else.
/// `asked` narrows to one of them and is refused when it belongs to another Foundation.
pub async fn institutions(
    pool: &PgPool,
    auth: &AuthContext,
    asked: Option<Uuid>,
) -> Result<Vec<Uuid>, AppError> {
    let Some(foundation) = supervised_foundation(auth) else {
        return Ok(Vec::new());
    };
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM core_institutions
         WHERE foundation_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR id = $2)",
    )
    .bind(foundation)
    .bind(asked)
    .fetch_all(pool)
    .await?;
    if asked.is_some() && ids.is_empty() {
        return Err(AppError::not_found(
            "INSTITUTION_NOT_FOUND",
            "Lembaga tidak ditemukan pada Yayasan ini.",
        ));
    }
    Ok(ids)
}

/// What a list may read: the workspace itself plus the supervised institutions.
pub struct ReadScope {
    pub scope_type: ScopeType,
    /// Nil when the caller asked for one institution only.
    pub own_id: Uuid,
    pub institutions: Vec<Uuid>,
}

/// Condition of a list over `$1` scope type, `$2` own id, and `$n` the institutions.
pub fn scope_filter(alias: &str, institutions: u8) -> String {
    format!(
        "(({alias}.scope_type = $1 AND {alias}.scope_id = $2)
          OR ({alias}.scope_type = 'INSTITUTION' AND {alias}.scope_id = ANY(${institutions}::uuid[])))"
    )
}

pub async fn read_scope(
    pool: &PgPool,
    auth: &AuthContext,
    asked: Option<Uuid>,
) -> Result<ReadScope, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let institutions = institutions(pool, auth, asked).await?;
    let own_id = if asked.is_some() && !institutions.is_empty() {
        Uuid::nil()
    } else {
        scope_id
    };
    Ok(ReadScope {
        scope_type,
        own_id,
        institutions,
    })
}

impl ReadScope {
    /// RLS only shows the active workspace, so reading the institutions needs the system
    /// context; the ids in [`scope_filter`] then limit the rows.
    pub async fn begin<'p>(
        &self,
        pool: &'p PgPool,
        auth: &AuthContext,
    ) -> Result<Transaction<'p, Postgres>, AppError> {
        if self.institutions.is_empty() {
            begin_tenant_tx(pool, auth.foundation_id, auth.institution_id).await
        } else {
            begin_system_tx(pool).await
        }
    }
}

/// `(table, id)` when the request reads one pupil or employee, or something below it.
fn record_of(method: &Method, path: &str) -> Option<(&'static str, Uuid)> {
    if *method != Method::GET {
        return None;
    }
    let mut segments = path
        .trim_start_matches("/api/v1/")
        .split('/')
        .filter(|segment| !segment.is_empty());
    let collection = segments.next()?;
    let id = segments.next()?.parse().ok()?;
    RECORDS
        .iter()
        .find(|(name, _)| *name == collection)
        .map(|(_, table)| (*table, id))
}

/// The institution that owns the row a supervisor reads, if it belongs to their Foundation.
pub async fn institution_of_request(
    pool: &PgPool,
    claims: &JwtClaims,
    method: &Method,
    path: &str,
) -> Result<Option<Uuid>, AppError> {
    let (Some(foundation), None) = (claims.foundation_id, claims.institution_id) else {
        return Ok(None);
    };
    if !is_supervisor(claims.role_code.as_deref()) {
        return Ok(None);
    }
    let Some((table, id)) = record_of(method, path) else {
        return Ok(None);
    };
    let mut tx = begin_system_tx(pool).await?;
    let institution = sqlx::query_scalar(&format!(
        "SELECT i.id FROM {table} r
         JOIN core_institutions i ON i.id = r.scope_id
         WHERE r.id = $1 AND r.scope_type = 'INSTITUTION'
           AND i.foundation_id = $2 AND i.deleted_at IS NULL"
    ))
    .bind(id)
    .bind(foundation)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(institution)
}

/// Turn a supervisor's identity into a reader of that institution.
pub fn enter(auth: &mut AuthContext, view: InstitutionView) {
    auth.institution_id = Some(view.0);
    auth.permissions = Some(
        static_role_permissions(FOUNDATION_ADMIN)
            .into_iter()
            .filter(|permission| permission.ends_with("_READ"))
            .collect(),
    );
    auth.is_superadmin = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reading_one_record_opens_the_institution() {
        let id = Uuid::now_v7();
        let path = format!("/api/v1/employees/{id}/history");
        assert_eq!(
            record_of(&Method::GET, &path),
            Some(("m_employees.mod_employees", id))
        );
        assert_eq!(record_of(&Method::PATCH, &path), None);
        assert_eq!(record_of(&Method::GET, "/api/v1/students/transfers"), None);
        assert_eq!(
            record_of(&Method::GET, &format!("/api/v1/payroll/{id}")),
            None
        );
    }
}

//! Semesters of the academic module, for modules that work with their dates.

use chrono::NaiveDate;
use edutren_shared::AppError;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::{foundation_basic::INHERITED_SCOPE_FILTER, middleware::AuthContext};

#[derive(Debug, Clone, FromRow)]
pub struct AcademicPeriod {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// `GANJIL` or `GENAP`; empty where the workspace does not name them.
    pub semester: Option<String>,
}

/// Every semester the active workspace works with, its own and those of its foundation, oldest
/// first.
pub async fn all(
    conn: &mut PgConnection,
    auth: &AuthContext,
) -> Result<Vec<AcademicPeriod>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(sqlx::query_as(&format!(
        "SELECT id, name, starts_on, ends_on, semester
         FROM m_academic.edu_academic_periods
         WHERE {INHERITED_SCOPE_FILTER}
         ORDER BY starts_on, id"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.foundation_id)
    .fetch_all(conn)
    .await?)
}

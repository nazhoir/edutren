//! `people.*` ports (K-23): other modules read minimal identity and
//! check a person's roles through the functions here, not by reading other modules'
//! tables. `lookup` intentionally does not return NIK, KK, phone, or address
//! (BR-CARD-02).
//!
//! Functions take an sqlx executor so they run inside a tenant transaction that
//! has already set up the RLS context (`begin_tenant_tx`).

use edutren_shared::AppError;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::registry::ScopeType;

/// Minimal person identity for display across modules.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct PersonSummary {
    pub person_id: Uuid,
    pub full_name: String,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonRole {
    Student,
    Employee,
    Guardian,
    Alumni,
}

impl PersonRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Student => "STUDENT",
            Self::Employee => "EMPLOYEE",
            Self::Guardian => "GUARDIAN",
            Self::Alumni => "ALUMNI",
        }
    }
}

/// The employee exists in that workspace. Replaces other modules reading
/// `mod_employees`; identity columns still go through `lookup`.
pub async fn employee_in_scope<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<bool, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_employees.mod_employees
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(executor)
    .await?)
}

/// The student exists in that workspace (replaces `scoped_exists("mod_students", …)`).
pub async fn student_in_scope<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<bool, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_students.mod_students
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(executor)
    .await?)
}

/// The employee's `person_id` (kernel link) in that workspace.
pub async fn employee_person<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Option<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(person_id, id) FROM m_employees.mod_employees
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// Student name in that workspace, for reference labels (not a full list).
pub async fn student_name<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<Option<String>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT full_name FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// `person_id` of the student row's owner in the active workspace. Other modules use
/// this port (not reading `mod_students`) because the person kernel is the
/// owner of identity (K-23). `None` = the student does not exist in that workspace.
pub async fn student_person<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<Option<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT person_id FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?
    .flatten())
}

/// The student belongs to one of the institutions under the foundation (for parent billing
/// across units). Returns `(person_id, institution_id)` when it matches.
pub async fn student_person_in_foundation<'e, E>(
    executor: E,
    foundation_id: Uuid,
    student_id: Uuid,
) -> Result<Option<(Uuid, Uuid)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT s.person_id, s.scope_id
         FROM m_students.mod_students s
         JOIN core_institutions i ON i.id = s.scope_id
         WHERE s.id = $1 AND s.scope_type = 'INSTITUTION'
           AND i.foundation_id = $2 AND s.person_id IS NOT NULL",
    )
    .bind(student_id)
    .bind(foundation_id)
    .fetch_optional(executor)
    .await?)
}

pub async fn lookup<'e, E>(executor: E, person_id: Uuid) -> Result<Option<PersonSummary>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        r#"
        SELECT id AS person_id, full_name,
               owner_foundation_id AS foundation_id,
               owner_institution_id AS institution_id
        FROM core_persons
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(person_id)
    .fetch_optional(executor)
    .await?)
}

/// `people.assert_role`: writes made on behalf of a person must check
/// their active role in the same workspace.
pub async fn assert_role<'e, E>(
    executor: E,
    person_id: Uuid,
    role: PersonRole,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<(), AppError>
where
    E: PgExecutor<'e>,
{
    let exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM core_person_roles
            WHERE person_id = $1 AND role = $2
              AND scope_type = $3 AND scope_id = $4
              AND valid_to IS NULL
        )
        "#,
    )
    .bind(person_id)
    .bind(role.as_str())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(executor)
    .await?;
    if exists {
        return Ok(());
    }
    Err(AppError::forbidden(
        "PERSON_ROLE_MISSING",
        None,
        format!(
            "Orang ini tidak memiliki peran {} yang aktif pada ruang kerja tersebut.",
            role.as_str()
        ),
    ))
}

/// Read port: students recorded in their home class (`mod_students.study_group_id`,
/// legacy data from before the membership table was used).
pub async fn student_homeroom_is<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    student_id: Uuid,
    group_id: Uuid,
) -> Result<bool, AppError>
where
    E: PgExecutor<'e>,
{
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students
         WHERE id = $1 AND study_group_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(student_id)
    .bind(group_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(executor)
    .await?;
    Ok(found.is_some())
}

/// Read port: student labels (`full_name`, `nis`) for a list of ids in that
/// workspace, so other modules do not need to join `mod_students` for names.
pub async fn student_labels<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_ids: &[Uuid],
) -> Result<Vec<(Uuid, String, Option<String>)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, full_name, nis FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_ids)
    .fetch_all(executor)
    .await?)
}

/// Identity printed on a report card: name, NIS, and NISN of one student.
pub async fn student_report_identity<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<Option<(String, Option<String>, Option<String>)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT full_name, nis, nisn FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND id = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_id)
    .fetch_optional(executor)
    .await?)
}

/// Name of one employee in the workspace (e.g. the homeroom teacher on a report card).
pub async fn employee_name<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Option<String>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT full_name FROM m_employees.mod_employees
         WHERE scope_type = $1 AND scope_id = $2 AND id = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .fetch_optional(executor)
    .await?)
}

/// What an ID card shows about its holder: role, number (NIS/NISN or NIP/member
/// number), and unit (grade or position). No NIK, address, or contact data.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct CardHolderLabel {
    pub person_id: Uuid,
    pub role: String,
    pub number: Option<String>,
    pub unit: Option<String>,
}

/// Card labels for a list of persons in the workspace; a student record wins over an
/// employee record for the same person.
pub async fn card_holder_labels<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    person_ids: &[Uuid],
) -> Result<Vec<CardHolderLabel>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        r#"
        SELECT p.person_id,
               CASE WHEN s.person_id IS NOT NULL THEN 'STUDENT'
                    WHEN e.person_id IS NOT NULL THEN 'EMPLOYEE'
                    ELSE 'OTHER' END AS role,
               COALESCE(s.nis, s.nisn, e.nip, e.member_number) AS number,
               COALESCE(s.grade, e.position) AS unit
        FROM unnest($3::uuid[]) AS p(person_id)
        LEFT JOIN LATERAL (
            SELECT st.person_id, st.nis, st.nisn, st.grade FROM m_students.mod_students st
            WHERE st.person_id = p.person_id AND st.scope_type = $1 AND st.scope_id = $2
            ORDER BY st.created_at DESC LIMIT 1
        ) s ON TRUE
        LEFT JOIN LATERAL (
            SELECT em.person_id, em.nip, em.member_number, em.position FROM m_employees.mod_employees em
            WHERE em.person_id = p.person_id AND em.scope_type = $1 AND em.scope_id = $2
            ORDER BY em.created_at DESC LIMIT 1
        ) e ON TRUE
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_ids)
    .fetch_all(executor)
    .await?)
}

/// Names of extracurricular activities (student affairs) for report cards.
pub async fn extracurricular_names<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, name FROM m_student_affairs.saf_extracurriculars
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(ids)
    .fetch_all(executor)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::PersonRole;

    #[test]
    fn peran_dipetakan_ke_nilai_database() {
        assert_eq!(PersonRole::Student.as_str(), "STUDENT");
        assert_eq!(PersonRole::Employee.as_str(), "EMPLOYEE");
        assert_eq!(PersonRole::Guardian.as_str(), "GUARDIAN");
        assert_eq!(PersonRole::Alumni.as_str(), "ALUMNI");
    }
}

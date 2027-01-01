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

/// The active student of the workspace who is this person.
pub async fn student_of_person<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    person_id: Uuid,
) -> Result<Option<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students
         WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(person_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// The active employee of the workspace who is this person.
pub async fn employee_of_person<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    person_id: Uuid,
) -> Result<Option<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT id FROM m_employees.mod_employees
         WHERE person_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(person_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// Leaves of a teacher that hold `date` and still wait for a substitute: id, first and last day.
pub async fn open_substitute_needs<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    employee_id: Uuid,
    date: chrono::NaiveDate,
) -> Result<Vec<(Uuid, chrono::NaiveDate, chrono::NaiveDate)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, start_date, end_date FROM m_time_off.mod_substitute_triggers
         WHERE scope_type = $1 AND scope_id = $2 AND employee_id = $3 AND status = 'OPEN'
           AND $4 BETWEEN start_date AND end_date",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .bind(date)
    .fetch_all(executor)
    .await?)
}

/// Every lesson of that leave now has a substitute.
pub async fn substitute_need_met<'e, E>(executor: E, id: Uuid) -> Result<(), AppError>
where
    E: PgExecutor<'e>,
{
    sqlx::query("UPDATE m_time_off.mod_substitute_triggers SET status = 'ASSIGNED' WHERE id = $1")
        .bind(id)
        .execute(executor)
        .await?;
    Ok(())
}

/// The active login of a person, when they have one.
pub async fn user_of_person<'e, E>(executor: E, person_id: Uuid) -> Result<Option<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT id FROM core_users WHERE person_id = $1 AND is_active ORDER BY id LIMIT 1",
    )
    .bind(person_id)
    .fetch_optional(executor)
    .await?)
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

/// `L` or `P` of a student, when it is filled in.
pub async fn student_gender<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<Option<String>, AppError>
where
    E: PgExecutor<'e>,
{
    let gender: Option<Option<String>> = sqlx::query_scalar(
        "SELECT gender::text FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(executor)
    .await?;
    Ok(gender.flatten())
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

/// Read port: active students whose home class (`mod_students.study_group_id`) is this one.
pub async fn homeroom_student_ids<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    group_id: Uuid,
) -> Result<Vec<Uuid>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT id FROM m_students.mod_students
         WHERE study_group_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'",
    )
    .bind(group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(executor)
    .await?)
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

/// Who a student answers to in their studies.
#[derive(Debug, Clone, Copy, Default, sqlx::FromRow)]
pub struct StudentAdvising {
    pub id: Uuid,
    /// Academic advisor (dosen PA).
    pub advisor_employee_id: Option<Uuid>,
    pub study_program_id: Option<Uuid>,
}

/// Read port: advisor and study program for a list of student ids in that workspace.
pub async fn student_advising<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_ids: &[Uuid],
) -> Result<Vec<StudentAdvising>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, advisor_employee_id, study_program_id FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_ids)
    .fetch_all(executor)
    .await?)
}

/// What a student is enrolled in, as their own study plan needs it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct StudentEnrollment {
    pub status: String,
    pub study_program_id: Option<Uuid>,
    pub entry_year: Option<i32>,
}

/// Read port: the enrollment of one student of that workspace.
pub async fn student_enrollment<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_id: Uuid,
) -> Result<Option<StudentEnrollment>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT status, study_program_id, entry_year FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND id = $3",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_id)
    .fetch_optional(executor)
    .await?)
}

/// Read port: students of this advisor or of these study programs, and students without a study
/// program, whom the caller places by the program of the document at hand.
pub async fn students_answering_to<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    advisor_id: Uuid,
    program_ids: &[Uuid],
) -> Result<Vec<StudentAdvising>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, advisor_employee_id, study_program_id FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2
           AND (advisor_employee_id = $3 OR study_program_id = ANY($4)
                OR (study_program_id IS NULL AND cardinality($4) > 0))",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(advisor_id)
    .bind(program_ids)
    .fetch_all(executor)
    .await?)
}

/// Read port: every active student of the workspace (`id`, `full_name`, `nis`), by name.
pub async fn active_students<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<Vec<(Uuid, String, Option<String>)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, full_name, nis FROM m_students.mod_students
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
         ORDER BY LOWER(full_name), id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(executor)
    .await?)
}

/// Close the enrolment of students who graduated; anyone no longer active stays as they are.
pub async fn graduate_students(
    tx: &mut sqlx::PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_ids: &[Uuid],
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE m_students.mod_students SET status = 'GRADUATED'
         WHERE id = ANY($3) AND scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_ids)
    .execute(tx)
    .await?
    .rows_affected())
}

/// Read port: share of recorded school days each student attended, in percent. Official leave does
/// not count against anyone; students without a record are left out.
pub async fn attendance_rates<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    student_ids: &[Uuid],
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Result<Vec<(Uuid, f64)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT person_id,
                ROUND(100.0 * COUNT(*) FILTER (WHERE status <> 'ALPA') / COUNT(*), 2)::float8
         FROM m_attendance.mod_attendance
         WHERE scope_type = $1 AND scope_id = $2 AND person_type = 'STUDENT'
           AND person_id = ANY($3) AND attendance_date BETWEEN $4 AND $5
           AND status <> 'CUTI_RESMI'
         GROUP BY person_id",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(student_ids)
    .bind(from)
    .bind(to)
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

/// Read port: employee names for a list of ids in that workspace.
pub async fn employee_labels<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    employee_ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, full_name FROM m_employees.mod_employees
         WHERE scope_type = $1 AND scope_id = $2 AND id = ANY($3)",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_ids)
    .fetch_all(executor)
    .await?)
}

/// Read port: names of everyone still working in that workspace, for a picker.
pub async fn active_employee_labels<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Vec<(Uuid, String)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, full_name FROM m_employees.mod_employees
         WHERE scope_type = $1 AND scope_id = $2
           AND status IN ('ACTIVE', 'PENDING_SK', 'LEAVE')
         ORDER BY full_name, id",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(executor)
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

/// Card candidate row for ID card bulk generation (no NIK, address, birth date, or contact).
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct CardCandidate {
    pub person_id: Uuid,
    pub full_name: String,
    pub role: String,
    pub number: Option<String>,
    pub unit: Option<String>,
    pub status: String,
    pub joined_at: chrono::DateTime<chrono::Utc>,
    pub photo_file_key: Option<String>,
}

/// Filter parameters for listing ID card candidates.
#[derive(Debug, Default, Clone, Copy)]
pub struct CardCandidateFilter<'a> {
    pub role: Option<&'a str>,
    pub unit: Option<&'a str>,
    pub query: Option<&'a str>,
    pub include_inactive: bool,
    /// Only these people; the workspace check stays the same.
    pub person_ids: Option<&'a [Uuid]>,
    pub limit: i64,
}

/// Lists students and/or employees in the active workspace as candidates for ID card
/// issuance. Intentionally excludes NIK, KK, birth_date, phone, email, and address.
pub async fn list_card_candidates<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    filter: CardCandidateFilter<'_>,
) -> Result<Vec<CardCandidate>, AppError>
where
    E: PgExecutor<'e>,
{
    let role = filter
        .role
        .map(|r| r.trim().to_ascii_uppercase())
        .filter(|r| matches!(r.as_str(), "STUDENT" | "EMPLOYEE"));
    let unit = filter
        .unit
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(|u| format!("%{}%", u.to_ascii_lowercase()));
    let q = filter
        .query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_ascii_lowercase()));
    let clamped = filter.limit.clamp(1, 500);
    let include_inactive = filter.include_inactive;

    Ok(sqlx::query_as(
        r#"
        WITH combined AS (
            SELECT COALESCE(s.person_id, s.id) AS person_id,
                   s.full_name,
                   'STUDENT'::text AS role,
                   COALESCE(s.nis, s.nisn) AS number,
                   s.grade AS unit,
                   s.status,
                   s.created_at AS joined_at
            FROM m_students.mod_students s
            WHERE s.scope_type = $1 AND s.scope_id = $2
              AND ($3::text IS NULL OR $3 = 'STUDENT')
              AND ($6::boolean OR UPPER(s.status) = 'ACTIVE')
            UNION ALL
            SELECT COALESCE(e.person_id, e.id) AS person_id,
                   e.full_name,
                   'EMPLOYEE'::text AS role,
                   COALESCE(e.nip, e.member_number) AS number,
                   e.position AS unit,
                   e.status,
                   e.created_at AS joined_at
            FROM m_employees.mod_employees e
            WHERE e.scope_type = $1 AND e.scope_id = $2
              AND ($3::text IS NULL OR $3 = 'EMPLOYEE')
              AND ($6::boolean OR UPPER(e.status) = 'ACTIVE')
        )
        SELECT c.person_id, c.full_name, c.role, c.number, c.unit, c.status, c.joined_at,
               pd.file_key AS photo_file_key
        FROM combined c
        LEFT JOIN LATERAL (
            SELECT d.file_key
            FROM core_person_documents d
            WHERE d.scope_type = $1 AND d.scope_id = $2
              AND d.person_id = c.person_id AND d.kind = 'PHOTO'
              AND d.status <> 'REJECTED'
            ORDER BY d.updated_at DESC LIMIT 1
        ) pd ON TRUE
        WHERE ($4::text IS NULL OR LOWER(COALESCE(c.unit, '')) LIKE $4)
          AND ($5::text IS NULL
               OR LOWER(c.full_name) LIKE $5
               OR LOWER(COALESCE(c.number, '')) LIKE $5
               OR LOWER(COALESCE(c.unit, '')) LIKE $5)
          AND ($8::uuid[] IS NULL OR c.person_id = ANY($8))
        ORDER BY c.role, c.unit NULLS LAST, c.full_name
        LIMIT $7
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(role)
    .bind(unit)
    .bind(q)
    .bind(include_inactive)
    .bind(clamped)
    .bind(filter.person_ids)
    .fetch_all(executor)
    .await?)
}

/// Optional photo & join-date enrichment for ID card print/preview payloads.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct CardHolderExtra {
    pub person_id: Uuid,
    pub joined_at: Option<chrono::DateTime<chrono::Utc>>,
    pub photo_file_key: Option<String>,
}

pub async fn card_holder_extras<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    person_ids: &[Uuid],
) -> Result<Vec<CardHolderExtra>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        r#"
        SELECT p.person_id,
               COALESCE(s.created_at, e.created_at) AS joined_at,
               pd.file_key AS photo_file_key
        FROM unnest($3::uuid[]) AS p(person_id)
        LEFT JOIN LATERAL (
            SELECT st.created_at FROM m_students.mod_students st
            WHERE (st.person_id = p.person_id OR st.id = p.person_id)
              AND st.scope_type = $1 AND st.scope_id = $2
            ORDER BY st.created_at DESC LIMIT 1
        ) s ON TRUE
        LEFT JOIN LATERAL (
            SELECT em.created_at FROM m_employees.mod_employees em
            WHERE (em.person_id = p.person_id OR em.id = p.person_id)
              AND em.scope_type = $1 AND em.scope_id = $2
            ORDER BY em.created_at DESC LIMIT 1
        ) e ON TRUE
        LEFT JOIN LATERAL (
            SELECT d.file_key FROM core_person_documents d
            WHERE d.scope_type = $1 AND d.scope_id = $2
              AND d.person_id = p.person_id AND d.kind = 'PHOTO'
              AND d.status <> 'REJECTED'
            ORDER BY d.updated_at DESC LIMIT 1
        ) pd ON TRUE
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(person_ids)
    .fetch_all(executor)
    .await?)
}

/// Resolves holder `number` values (NIS, NISN, NIP, or member_number) to `(number, person_id, full_name)`
/// inside the active workspace (used by ID Card RFID UID CSV import without cross-module SQL).
pub async fn find_persons_by_numbers<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    numbers: &[String],
) -> Result<Vec<(String, Uuid, String)>, AppError>
where
    E: PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        r#"
        SELECT n.num AS matched_number,
               COALESCE(s.person_id, s.id, e.person_id, e.id) AS person_id,
               COALESCE(s.full_name, e.full_name) AS full_name
        FROM unnest($3::text[]) AS n(num)
        LEFT JOIN LATERAL (
            SELECT st.id, st.person_id, st.full_name
            FROM m_students.mod_students st
            WHERE st.scope_type = $1 AND st.scope_id = $2
              AND (st.nis = n.num OR st.nisn = n.num)
            ORDER BY st.created_at DESC LIMIT 1
        ) s ON TRUE
        LEFT JOIN LATERAL (
            SELECT em.id, em.person_id, em.full_name
            FROM m_employees.mod_employees em
            WHERE em.scope_type = $1 AND em.scope_id = $2
              AND (em.nip = n.num OR em.member_number = n.num)
            ORDER BY em.created_at DESC LIMIT 1
        ) e ON TRUE
        WHERE COALESCE(s.id, e.id) IS NOT NULL
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(numbers)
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

/// A student or employee of one workspace, as other modules list them to hand something out.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct RosterPerson {
    pub person_id: Uuid,
    pub full_name: String,
    /// `STUDENT` or `EMPLOYEE`.
    pub role: String,
    pub number: Option<String>,
    /// Class or position.
    pub unit: Option<String>,
    /// Graduated, moved away, or no longer employed.
    pub departed: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RosterFilter<'a> {
    pub role: Option<PersonRole>,
    pub unit: Option<&'a str>,
    pub query: Option<&'a str>,
    /// Only these people.
    pub person_ids: Option<&'a [Uuid]>,
    /// People to leave out, for instance those already served.
    pub except: &'a [Uuid],
    pub include_departed: bool,
    pub limit: i64,
}

/// Lists the people of a workspace without identity numbers, contacts, or addresses. A person who
/// is both a student and an employee has two rows.
pub async fn roster<'e, E>(
    executor: E,
    scope_type: ScopeType,
    scope_id: Uuid,
    filter: RosterFilter<'_>,
) -> Result<Vec<RosterPerson>, AppError>
where
    E: PgExecutor<'e>,
{
    let like = |value: Option<&str>| {
        value
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(|text| format!("%{}%", text.to_lowercase()))
    };
    Ok(sqlx::query_as(
        r#"
        WITH people AS (
            SELECT COALESCE(s.person_id, s.id) AS person_id, s.full_name, 'STUDENT'::text AS role,
                   COALESCE(s.nis, s.nisn)::text AS number, s.grade::text AS unit,
                   UPPER(s.status) IN ('GRADUATED', 'TRANSFERRED_OUT', 'DROPPED_OUT') AS departed
            FROM m_students.mod_students s
            WHERE s.scope_type = $1 AND s.scope_id = $2
            UNION ALL
            SELECT COALESCE(e.person_id, e.id), e.full_name, 'EMPLOYEE'::text,
                   COALESCE(e.nip, e.member_number)::text, e.position::text,
                   UPPER(e.status) IN ('INACTIVE', 'RETIRED', 'TERMINATED', 'DECEASED', 'REJECTED_SK')
            FROM m_employees.mod_employees e
            WHERE e.scope_type = $1 AND e.scope_id = $2
        )
        SELECT person_id, full_name, role, number, unit, departed FROM people
        WHERE ($3::text IS NULL OR role = $3)
          AND ($4::text IS NULL OR LOWER(COALESCE(unit, '')) LIKE $4)
          AND ($5::text IS NULL OR LOWER(full_name) LIKE $5 OR LOWER(COALESCE(number, '')) LIKE $5)
          AND ($6::uuid[] IS NULL OR person_id = ANY($6))
          AND person_id <> ALL($7)
          AND ($8 OR NOT departed)
        ORDER BY role, unit NULLS LAST, LOWER(full_name), person_id
        LIMIT $9
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.role.map(PersonRole::as_str))
    .bind(like(filter.unit))
    .bind(like(filter.query))
    .bind(filter.person_ids)
    .bind(filter.except)
    .bind(filter.include_departed)
    .bind(filter.limit.clamp(1, 5000))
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

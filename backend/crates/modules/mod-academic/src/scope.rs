//! Scope helpers shared with other modules: homeroom, group membership, teaching hours.

use super::*;

/// Read port for other modules: students of the home class (`PRIMARY_HOMEROOM`) whose homeroom
/// teacher is `employee_id`. Calling modules do not touch `edu_*` tables directly.
pub async fn homeroom_student_ids(
    pool: &sqlx::PgPool,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        r#"
        SELECT DISTINCT m.student_id
        FROM m_academic.edu_study_group_memberships m
        JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
        WHERE g.group_type = 'PRIMARY_HOMEROOM'
          AND g.homeroom_employee_id = $3
          AND g.scope_type = $1 AND g.scope_id = $2
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .fetch_all(pool)
    .await?)
}

/// Read port: a class owned by this module exists in that workspace.
pub async fn study_group_in_scope(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    group_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_study_groups
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(group_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: a schedule owned by this module exists in that workspace.
pub async fn schedule_in_scope(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    schedule_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_schedules
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(schedule_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: the lesson hour belongs to the class.
pub async fn schedule_of_group(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    schedule_id: Uuid,
    study_group_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_schedules
            WHERE id = $1 AND study_group_id = $2 AND scope_type = $3 AND scope_id = $4
        )",
    )
    .bind(schedule_id)
    .bind(study_group_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: the student is a class member (RLS filters the workspace).
pub async fn is_group_member(
    conn: &mut sqlx::PgConnection,
    group_id: Uuid,
    student_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_study_group_memberships
            WHERE study_group_id = $1 AND student_id = $2
        )",
    )
    .bind(group_id)
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: every class the student is in (RLS filters the workspace).
pub async fn student_group_ids(
    conn: &mut sqlx::PgConnection,
    student_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT study_group_id FROM m_academic.edu_study_group_memberships WHERE student_id = $1",
    )
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Teaching hours & substitute hours of an employee in a date range (BR-SCH-02).
///
/// One schedule session matching `edu_schedule_matches_date` counts as 1 lesson
/// hour. Dates covered by another teacher are reassigned: the original teacher gets none,
/// the substitute teacher gets 1 hour.
#[derive(Debug, Default, Serialize)]
pub struct TeachingHourSummary {
    pub teaching_hours: i32,
    pub substitute_hours: i32,
}

pub async fn teaching_hours_for_period(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<TeachingHourSummary, AppError> {
    let teaching_hours: i32 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::int
        FROM generate_series($4::date, $5::date, interval '1 day') AS g(day)
        JOIN m_academic.edu_schedules s ON s.scope_type = $1 AND s.scope_id = $2
        JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
        LEFT JOIN m_academic.edu_schedule_substitutions sub
            ON sub.schedule_id = s.id AND sub.substitute_date = g.day::date
        WHERE s.employee_id = $3
          AND sub.id IS NULL
          AND edu_schedule_matches_date(
                g.day::date, s.day_of_week, s.schedule_mode, s.cycle_length,
                s.active_weeks, s.cycle_anchor_date, s.specific_dates, p.starts_on
              )
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    let substitute_hours: i32 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::int
        FROM m_academic.edu_schedule_substitutions sub
        WHERE sub.scope_type = $1 AND sub.scope_id = $2
          AND sub.substitute_employee_id = $3
          AND sub.substitute_date BETWEEN $4::date AND $5::date
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    Ok(TeachingHourSummary {
        teaching_hours,
        substitute_hours,
    })
}

//! Extracurricular activities as two modules use them: student affairs keeps the activity, its
//! coach, and its members per semester; the report card keeps the members' grades.
use edutren_shared::{AppError, FieldError};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::{middleware::AuthContext, refs, registry::ScopeType};

#[derive(Debug, Clone, FromRow)]
pub struct Activity {
    pub id: Uuid,
    pub name: String,
    pub coach_employee_id: Option<Uuid>,
}

impl Activity {
    /// Members and grades are the coach's work; whoever is not the coach only reads them,
    /// whatever the role allows.
    pub fn ensure_coach(&self, employee_id: Option<Uuid>) -> Result<(), AppError> {
        match self.coach_employee_id {
            None => Err(AppError::conflict(
                "EXTRACURRICULAR_COACH_MISSING",
                Some("FR-EDU-10"),
                format!(
                    "Ekskul {} belum punya pembina. Pilih pembinanya di Kesiswaan > Ekstrakurikuler.",
                    self.name
                ),
            )),
            Some(coach) if employee_id == Some(coach) => Ok(()),
            Some(_) => Err(AppError::forbidden(
                "NOT_EXTRACURRICULAR_COACH",
                Some("FR-EDU-10"),
                format!(
                    "Peserta dan nilai ekskul {} hanya diisi oleh pembinanya.",
                    self.name
                ),
            )),
        }
    }
}

/// The activity, held until the transaction ends when `held`.
pub async fn find(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    id: Uuid,
    held: bool,
) -> Result<Activity, AppError> {
    let lock = if held { "FOR UPDATE" } else { "" };
    sqlx::query_as(&format!(
        "SELECT id, name, coach_employee_id FROM m_student_affairs.saf_extracurriculars
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 {lock}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::validation(
            "REFERENCE_NOT_FOUND",
            None,
            "Ekskul ini tidak ditemukan pada ruang kerja ini.",
            vec![FieldError {
                field: "extracurricular_id".to_string(),
                issue: "Pilih dari daftar yang tersedia.".to_string(),
            }],
        )
    })
}

/// Id and name of the semester asked for, or of the one that holds today.
pub async fn semester(
    conn: &mut PgConnection,
    auth: &AuthContext,
    asked: Option<Uuid>,
) -> Result<(Uuid, String), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    refs::ensure_reference(&mut *conn, "periods", "period_id", auth, asked).await?;
    sqlx::query_as(
        "SELECT id, name FROM m_academic.edu_academic_periods
         WHERE id = COALESCE($1, edutren_period_at($2, $3, CURRENT_DATE))",
    )
    .bind(asked)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::conflict(
            "ACADEMIC_PERIOD_REQUIRED",
            None,
            "Belum ada semester. Buat tahun ajaran dan semester dulu di menu Akademik.",
        )
    })
}

/// Students who take part in the activity in one semester.
pub async fn member_ids(
    conn: &mut PgConnection,
    activity_id: Uuid,
    period_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT student_id FROM m_student_affairs.saf_extracurricular_members
         WHERE extracurricular_id = $1 AND period_id = $2",
    )
    .bind(activity_id)
    .bind(period_id)
    .fetch_all(conn)
    .await?)
}

/// Those of `student_ids` who already have a grade for the activity in that semester.
pub async fn graded_ids(
    conn: &mut PgConnection,
    activity_id: Uuid,
    period_id: Uuid,
    student_ids: &[Uuid],
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT student_id FROM m_academic.rpt_extracurricular_grades
         WHERE extracurricular_id = $1 AND period_id = $2 AND student_id = ANY($3)",
    )
    .bind(activity_id)
    .bind(period_id)
    .bind(student_ids)
    .fetch_all(conn)
    .await?)
}

/// The newest semester before `period_id` in which each student took part in the activity.
pub async fn earlier_members(
    conn: &mut PgConnection,
    activity_id: Uuid,
    period_id: Uuid,
) -> Result<Vec<(Uuid, String)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT ON (m.student_id) m.student_id, p.name
         FROM m_student_affairs.saf_extracurricular_members m
         JOIN m_academic.edu_academic_periods p ON p.id = m.period_id
         WHERE m.extracurricular_id = $1
           AND p.starts_on < (SELECT starts_on FROM m_academic.edu_academic_periods WHERE id = $2)
         ORDER BY m.student_id, p.starts_on DESC",
    )
    .bind(activity_id)
    .bind(period_id)
    .fetch_all(conn)
    .await?)
}

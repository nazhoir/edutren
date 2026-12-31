//! Port for e-learning: a quiz is an exam for one class that needs no proctor. Its session is open
//! from the start, so only the clock decides when students may work, and it has no token.
use chrono::{DateTime, Utc};
use edutren_core::middleware::AuthContext;
use edutren_shared::{AppError, http_helpers::invalid};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

pub struct QuizPlan<'a> {
    pub bank_id: Uuid,
    pub study_group_id: Uuid,
    pub title: &'a str,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub duration_minutes: i16,
}

/// What a quiz looks like now, read from its exam.
#[derive(Debug, FromRow)]
pub struct QuizSession {
    pub session_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub duration_minutes: i16,
    pub question_count: i64,
    pub status: String,
}

#[derive(Debug, serde::Serialize, FromRow)]
pub struct QuizResult {
    pub student_id: Uuid,
    pub submitted_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub status: String,
}

/// Open the quiz for its class. Returns the id of the session.
pub async fn schedule_quiz(
    conn: &mut PgConnection,
    auth: &AuthContext,
    plan: &QuizPlan<'_>,
) -> Result<Uuid, AppError> {
    if plan.ends_at <= plan.starts_at || plan.ends_at <= Utc::now() {
        return Err(invalid(
            "ends_at",
            "CBT_RANGE_INVALID",
            Some("FR-EDU-08"),
            "Kuis harus ditutup setelah waktu bukanya dan belum lewat.",
            &plan.ends_at.to_rfc3339(),
        ));
    }
    if !(1..=600).contains(&plan.duration_minutes) {
        return Err(invalid(
            "duration_minutes",
            "CBT_DURATION_INVALID",
            Some("FR-EDU-08"),
            "Lama pengerjaan harus 1 sampai 600 menit.",
            &plan.duration_minutes.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let questions: Option<i64> = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM m_cbt.cbt_questions q WHERE q.bank_id = b.id)
         FROM m_cbt.cbt_question_banks b
         WHERE b.id = $1 AND b.scope_type = $2 AND b.scope_id = $3",
    )
    .bind(plan.bank_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    match questions {
        None => {
            return Err(AppError::not_found(
                "CBT_BANK_NOT_FOUND",
                "Bank soal tidak ditemukan.",
            ));
        }
        Some(0) => {
            return Err(invalid(
                "bank_id",
                "CBT_BANK_EMPTY",
                Some("FR-EDU-08"),
                "Bank soal ini belum berisi soal. Tambahkan soal dulu di Ujian CBT.",
                &plan.bank_id.to_string(),
            ));
        }
        Some(_) => {}
    }
    let exam_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_cbt.cbt_exams
            (id, scope_type, scope_id, bank_id, title, starts_at, ends_at, duration_minutes, mode, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'ONLINE', '')",
    )
    .bind(exam_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(plan.bank_id)
    .bind(plan.title)
    .bind(plan.starts_at)
    .bind(plan.ends_at)
    .bind(plan.duration_minutes)
    .execute(&mut *conn)
    .await?;
    let session_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_cbt.cbt_exam_sessions
            (id, scope_type, scope_id, exam_id, study_group_id, mode, status)
         VALUES ($1, $2, $3, $4, $5, 'ONLINE', 'OPEN')",
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(exam_id)
    .bind(plan.study_group_id)
    .execute(&mut *conn)
    .await?;
    Ok(session_id)
}

pub async fn quiz_sessions(
    conn: &mut PgConnection,
    session_ids: &[Uuid],
) -> Result<Vec<QuizSession>, AppError> {
    Ok(sqlx::query_as(
        "SELECT s.id AS session_id, e.starts_at, e.ends_at, e.duration_minutes, s.status,
                (SELECT COUNT(*) FROM m_cbt.cbt_questions q WHERE q.bank_id = e.bank_id)
                    AS question_count
         FROM m_cbt.cbt_exam_sessions s JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         WHERE s.id = ANY($1)",
    )
    .bind(session_ids)
    .fetch_all(conn)
    .await?)
}

/// What each student, or only `student_id`, made of the quiz; work left open past the end is
/// closed first.
pub async fn quiz_results(
    conn: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    session_id: Uuid,
    student_id: Option<Uuid>,
) -> Result<Vec<QuizResult>, AppError> {
    crate::exam_room::finish_overdue(conn, auth, Some(session_id)).await?;
    Ok(sqlx::query_as(
        "SELECT student_id, submitted_at, score::float8 AS score, status
         FROM m_cbt.cbt_student_attempts WHERE session_id = $1 AND ($2::uuid IS NULL OR student_id = $2)",
    )
    .bind(session_id)
    .bind(student_id)
    .fetch_all(&mut **conn)
    .await?)
}

/// The exam behind a quiz that is taken away before anyone worked on it.
pub async fn cancel_quiz(
    conn: &mut PgConnection,
    auth: &AuthContext,
    session_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let started: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_cbt.cbt_student_attempts WHERE session_id = $1)",
    )
    .bind(session_id)
    .fetch_one(&mut *conn)
    .await?;
    if started {
        return Err(AppError::conflict(
            "LMS_QUIZ_STARTED",
            None,
            "Kuis ini sudah dikerjakan siswa, jadi tidak bisa dihapus.",
        ));
    }
    sqlx::query(
        "DELETE FROM m_cbt.cbt_exams
         WHERE id = (SELECT exam_id FROM m_cbt.cbt_exam_sessions WHERE id = $1)
           AND scope_type = $2 AND scope_id = $3",
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(conn)
    .await?;
    Ok(())
}

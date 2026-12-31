//! The exam room of a student: which exams there are, the answers kept while working, and the end
//! of an attempt. Time is measured by the server only.
use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, http_helpers::invalid};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::{AnswerInput, compute_score, grade_answer};

/// When an attempt ends: its own minutes, or the end of the exam when that comes first.
/// `a` is the attempt and `e` the exam.
pub(crate) const DEADLINE: &str =
    "LEAST(a.started_at + make_interval(mins => e.duration_minutes::int), e.ends_at)";

/// Answers typed in the last second still arrive this much later.
const GRACE_SECONDS: i64 = 20;
/// Longest stored answer, in bytes of JSON; an essay of about ten pages.
const MAX_ANSWER_BYTES: usize = 40_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/exams", get(my_exams))
        .route("/sessions/{id}/room", get(enter_room))
        .route("/sessions/{id}/questions/{question_id}/media", post(media))
        .route("/attempts/{id}/answers", put(save_answers))
}

#[derive(Debug, FromRow)]
struct ExamRow {
    session_id: Uuid,
    title: String,
    subject: String,
    room: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    duration_minutes: i16,
    question_count: i64,
    needs_token: bool,
    session_status: String,
    attempt_status: Option<String>,
    submitted_at: Option<DateTime<Utc>>,
    score: Option<f64>,
}

/// One exam of the student. `state` says what they can do with it now.
#[derive(Debug, Serialize)]
pub struct MyExam {
    pub session_id: Uuid,
    pub title: String,
    pub subject: String,
    pub room: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub duration_minutes: i16,
    pub question_count: i64,
    pub needs_token: bool,
    pub submitted_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub state: &'static str,
}

fn exam_state(row: &ExamRow, now: DateTime<Utc>) -> &'static str {
    match row.attempt_status.as_deref() {
        Some("IN_PROGRESS") => "RUNNING",
        Some("SUBMITTED") => "WAITING_GRADE",
        Some(_) => "GRADED",
        None if row.session_status == "CLOSED" || now >= row.ends_at => "MISSED",
        None if now < row.starts_at => "UPCOMING",
        None if row.session_status == "OPEN" => "READY",
        None => "WAITING_OPEN",
    }
}

/// Exams of the student's classes, the nearest first within what is still to come.
pub async fn my_exams(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<MyExam>>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    finish_overdue(&mut tx, &auth, None).await?;
    let groups = mod_academic::student_group_ids(&mut tx, student_id).await?;
    let rows: Vec<ExamRow> = sqlx::query_as(
        "SELECT s.id AS session_id, e.title, b.subject, s.room, e.starts_at, e.ends_at,
                e.duration_minutes, s.status AS session_status, e.token <> '' AS needs_token,
                (SELECT COUNT(*) FROM m_cbt.cbt_questions q WHERE q.bank_id = e.bank_id)
                    AS question_count,
                a.status AS attempt_status, a.submitted_at, a.score::float8 AS score
         FROM m_cbt.cbt_exam_sessions s
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_question_banks b ON b.id = e.bank_id
         LEFT JOIN m_cbt.cbt_student_attempts a ON a.session_id = s.id AND a.student_id = $4
         WHERE s.scope_type = $1 AND s.scope_id = $2
           AND (s.study_group_id = ANY($3) OR a.id IS NOT NULL)
         ORDER BY e.starts_at DESC, s.id LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&groups)
    .bind(student_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let now = Utc::now();
    let exams = rows
        .into_iter()
        .map(|row| MyExam {
            state: exam_state(&row, now),
            session_id: row.session_id,
            title: row.title,
            subject: row.subject,
            room: row.room,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
            duration_minutes: row.duration_minutes,
            question_count: row.question_count,
            needs_token: row.needs_token,
            submitted_at: row.submitted_at,
            score: row.score,
        })
        .collect();
    Ok(Json(ApiResponse::new(exams)))
}

/// An attempt that is still running, with the exam it belongs to.
#[derive(Debug, FromRow)]
pub(crate) struct Running {
    pub id: Uuid,
    pub session_id: Uuid,
    status: String,
    session_status: String,
    title: String,
    subject: String,
    started_at: DateTime<Utc>,
    pub deadline_at: DateTime<Utc>,
}

impl Running {
    pub(crate) fn in_time(&self) -> bool {
        Utc::now() <= self.deadline_at + chrono::Duration::seconds(GRACE_SECONDS)
    }

    /// The attempt is not handed in yet and its session is open.
    fn require_open(&self) -> Result<(), AppError> {
        if self.status != "IN_PROGRESS" {
            return Err(AppError::conflict(
                "CBT_ATTEMPT_NOT_OPEN",
                Some("FR-EDU-08"),
                "Ujian ini sudah dikumpulkan.",
            ));
        }
        if self.session_status != "OPEN" {
            return Err(AppError::conflict(
                "CBT_SESSION_NOT_OPEN",
                Some("FR-EDU-08"),
                "Sesi ujian sudah ditutup pengawas.",
            ));
        }
        Ok(())
    }
}

/// The caller's own attempt, by its id or by its session, held until the transaction ends.
async fn own_attempt(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    student_id: Uuid,
    attempt_or_session: Uuid,
) -> Result<Running, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as(&format!(
        "SELECT a.id, a.session_id, a.status, s.status AS session_status, e.title, b.subject,
                a.started_at, {DEADLINE} AS deadline_at
         FROM m_cbt.cbt_student_attempts a
         JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_question_banks b ON b.id = e.bank_id
         WHERE (a.id = $1 OR a.session_id = $1) AND a.student_id = $2
           AND a.scope_type = $3 AND a.scope_id = $4
         FOR UPDATE OF a"
    ))
    .bind(attempt_or_session)
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "CBT_ATTEMPT_NOT_FOUND",
            "Anda belum memulai ujian ini dengan akun ini.",
        )
    })
}

/// The caller's attempt while it may still be worked on. A refusal ends the transaction first:
/// dropping it would hold the row a moment longer, and [`finish_overdue`] passes over locked rows.
pub(crate) async fn open_attempt<'t>(
    mut tx: Transaction<'t, Postgres>,
    auth: &AuthContext,
    student_id: Uuid,
    attempt_or_session: Uuid,
) -> Result<(Transaction<'t, Postgres>, Running), AppError> {
    let attempt = own_attempt(&mut tx, auth, student_id, attempt_or_session).await?;
    if let Err(refusal) = attempt.require_open() {
        tx.rollback().await?;
        return Err(refusal);
    }
    Ok((tx, attempt))
}

/// What the exam room needs to start or to continue after a refresh.
#[derive(Debug, Serialize)]
pub struct ExamRoom {
    pub attempt_id: Uuid,
    pub title: String,
    pub subject: String,
    pub started_at: DateTime<Utc>,
    pub deadline_at: DateTime<Utc>,
    /// The server's clock, so a wrong clock on the device does not change the time left.
    pub now: DateTime<Utc>,
    pub answers: HashMap<Uuid, Value>,
}

pub async fn enter_room(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(session_id): Path<Uuid>,
) -> Result<Json<ApiResponse<ExamRoom>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let student_id = auth.current_student(&state.pool).await?;
    let tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (mut tx, attempt) = open_attempt(tx, &auth, student_id, session_id).await?;
    let answers: Vec<(Uuid, Value)> = sqlx::query_as(
        "SELECT question_id, answer FROM m_cbt.cbt_attempt_answers WHERE attempt_id = $1",
    )
    .bind(attempt.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(ExamRoom {
        attempt_id: attempt.id,
        title: attempt.title,
        subject: attempt.subject,
        started_at: attempt.started_at,
        deadline_at: attempt.deadline_at,
        now: Utc::now(),
        answers: answers.into_iter().collect(),
    })))
}

/// A short-lived link to the picture or sound of a question in an exam the student is taking.
pub async fn media(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((session_id, question_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<edutren_core::files::MediaLinkDto>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (mut tx, _) = open_attempt(tx, &auth, student_id, session_id).await?;
    let key: Option<Option<String>> = sqlx::query_scalar(
        "SELECT q.media_key
         FROM m_cbt.cbt_exam_sessions s
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_questions q ON q.bank_id = e.bank_id
         WHERE s.id = $1 AND q.id = $2 AND s.scope_type = $3 AND s.scope_id = $4",
    )
    .bind(session_id)
    .bind(question_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let file_id = key
        .flatten()
        .and_then(|key| edutren_core::files::parse_file_ref(&key))
        .ok_or_else(|| AppError::not_found("FILE_NOT_FOUND", "Soal ini tidak punya berkas."))?;
    Ok(Json(ApiResponse::new(
        edutren_core::files::link_teaching_media(&state, &auth, file_id).await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct SaveAnswersRequest {
    pub answers: Vec<AnswerInput>,
}

#[derive(Debug, Serialize)]
pub struct SavedAnswers {
    pub saved_at: DateTime<Utc>,
    pub deadline_at: DateTime<Utc>,
}

/// Keep answers while the student is still working. An empty answer clears the question.
pub async fn save_answers(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
    Json(req): Json<SaveAnswersRequest>,
) -> Result<Json<ApiResponse<SavedAnswers>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let student_id = auth.current_student(&state.pool).await?;
    let tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (mut tx, attempt) = open_attempt(tx, &auth, student_id, attempt_id).await?;
    if !attempt.in_time() {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "CBT_TIME_UP",
            Some("FR-EDU-08"),
            "Waktu ujian sudah habis.",
        ));
    }
    store_answers(&mut tx, &auth, &attempt, req.answers).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(SavedAnswers {
        saved_at: Utc::now(),
        deadline_at: attempt.deadline_at,
    })))
}

/// Nothing was filled in: no value, only spaces, no choice, or no pair.
fn is_blank(answer: &Value) -> bool {
    match answer {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.iter().all(is_blank),
        Value::Object(fields) => fields.values().all(is_blank),
        _ => false,
    }
}

pub(crate) async fn store_answers(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    attempt: &Running,
    answers: Vec<AnswerInput>,
) -> Result<(), AppError> {
    if answers.is_empty() {
        return Ok(());
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let known: Vec<Uuid> = sqlx::query_scalar(
        "SELECT q.id
         FROM m_cbt.cbt_exam_sessions s
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_questions q ON q.bank_id = e.bank_id
         WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3",
    )
    .bind(attempt.session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut seen = std::collections::HashSet::new();
    for item in answers {
        let refuse = |code: &'static str, message: &str| {
            Err(invalid(
                "answers",
                code,
                Some("FR-EDU-08"),
                message,
                &item.question_id.to_string(),
            ))
        };
        if !known.contains(&item.question_id) {
            return refuse(
                "CBT_QUESTION_UNKNOWN",
                "Jawaban menyebut soal yang bukan bagian ujian ini.",
            );
        }
        if !seen.insert(item.question_id) {
            return refuse(
                "CBT_ANSWER_DUPLICATE",
                "Satu soal hanya boleh dijawab sekali.",
            );
        }
        if is_blank(&item.answer) {
            sqlx::query(
                "DELETE FROM m_cbt.cbt_attempt_answers WHERE attempt_id = $1 AND question_id = $2",
            )
            .bind(attempt.id)
            .bind(item.question_id)
            .execute(&mut **tx)
            .await?;
            continue;
        }
        if item.answer.to_string().len() > MAX_ANSWER_BYTES {
            return refuse(
                "CBT_ANSWER_TOO_LONG",
                "Jawaban terlalu panjang. Persingkat lalu simpan lagi.",
            );
        }
        sqlx::query(
            "INSERT INTO m_cbt.cbt_attempt_answers (id, attempt_id, question_id, answer)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (attempt_id, question_id)
             DO UPDATE SET answer = EXCLUDED.answer, updated_at = NOW()",
        )
        .bind(Uuid::now_v7())
        .bind(attempt.id)
        .bind(item.question_id)
        .bind(&item.answer)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[derive(Debug, FromRow)]
struct Answered {
    question_id: Uuid,
    question_type: String,
    answer_key: Value,
    answer: Option<Value>,
    manual_score: Option<f64>,
}

/// Mark the stored answers, hand the attempt in, and pass a finished score to the gradebook.
/// Also used after a teacher gives points to an essay.
pub(crate) async fn finish(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    attempt_id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let questions: Vec<Answered> = sqlx::query_as(
        "SELECT q.id AS question_id, q.question_type, q.answer_key, w.answer,
                w.manual_score::float8 AS manual_score
         FROM m_cbt.cbt_student_attempts a
         JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_questions q ON q.bank_id = e.bank_id
         LEFT JOIN m_cbt.cbt_attempt_answers w ON w.attempt_id = a.id AND w.question_id = q.id
         WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3",
    )
    .bind(attempt_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut points = Vec::with_capacity(questions.len());
    for question in &questions {
        let verdict = grade_answer(
            &question.question_type,
            &question.answer_key,
            question.answer.as_ref(),
        );
        points.push(
            question
                .manual_score
                .or(verdict.map(|right| if right { 100.0 } else { 0.0 })),
        );
        if question.answer.is_some() {
            sqlx::query(
                "UPDATE m_cbt.cbt_attempt_answers SET is_correct = $1
                 WHERE attempt_id = $2 AND question_id = $3",
            )
            .bind(verdict)
            .bind(attempt_id)
            .bind(question.question_id)
            .execute(&mut **tx)
            .await?;
        }
    }
    let score = compute_score(&points);
    let (student_id, study_group_id, subject, title): (Uuid, Uuid, String, String) =
        sqlx::query_as(&format!(
            "UPDATE m_cbt.cbt_student_attempts a
             SET submitted_at = COALESCE(a.submitted_at, LEAST(NOW(), {DEADLINE})),
                 score = $1::numeric, status = $2
             FROM m_cbt.cbt_exam_sessions s
             JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
             JOIN m_cbt.cbt_question_banks b ON b.id = e.bank_id
             WHERE a.id = $3 AND a.scope_type = $4 AND a.scope_id = $5 AND s.id = a.session_id
             RETURNING a.student_id, s.study_group_id, b.subject, e.title"
        ))
        .bind(score.map(|value| format!("{value:.2}")))
        .bind(if score.is_some() {
            "GRADED"
        } else {
            "SUBMITTED"
        })
        .bind(attempt_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut **tx)
        .await?;
    if let Some(score) = score {
        mod_academic::sync_external_score_tx(
            tx,
            scope_type.as_str(),
            scope_id,
            &mod_academic::ExternalScore {
                study_group_id,
                subject: &subject,
                student_id,
                score,
                source_type: "CBT",
                source_id: attempt_id,
                note: Some(&format!("CBT: {title}")),
            },
        )
        .await?;
    }
    Ok(())
}

/// Hand in the attempts nobody can continue: the time ran out or the session was closed. Whatever
/// was saved counts. Called wherever attempts are read, so a closed laptop never blocks a grade.
pub(crate) async fn finish_overdue(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    session_id: Option<Uuid>,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let overdue: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT a.id
         FROM m_cbt.cbt_student_attempts a
         JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         WHERE a.scope_type = $1 AND a.scope_id = $2 AND a.status = 'IN_PROGRESS'
           AND ($3::uuid IS NULL OR a.session_id = $3)
           AND (s.status = 'CLOSED' OR {DEADLINE} + make_interval(secs => $4) < NOW())
         ORDER BY a.id LIMIT 500 FOR UPDATE OF a SKIP LOCKED"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(session_id)
    .bind(GRACE_SECONDS as f64)
    .fetch_all(&mut **tx)
    .await?;
    for attempt_id in overdue {
        finish(tx, auth, attempt_id).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_answers_are_recognised_in_every_shape() {
        for blank in [
            json!(null),
            json!("  "),
            json!([]),
            json!({}),
            json!({ "1": "" }),
        ] {
            assert!(is_blank(&blank), "{blank}");
        }
        for filled in [
            json!("A"),
            json!(["A"]),
            json!({ "1": "B", "2": "" }),
            json!(7),
        ] {
            assert!(!is_blank(&filled), "{filled}");
        }
    }

    #[test]
    fn the_state_follows_the_clock_and_the_proctor() {
        let now = Utc::now();
        let hour = chrono::Duration::hours(1);
        let row = |status: &str, from: i32, attempt: Option<&str>| ExamRow {
            session_id: Uuid::nil(),
            title: String::new(),
            subject: String::new(),
            room: None,
            starts_at: now + hour * from,
            ends_at: now + hour * (from + 2),
            duration_minutes: 60,
            question_count: 1,
            needs_token: true,
            session_status: status.into(),
            attempt_status: attempt.map(Into::into),
            submitted_at: None,
            score: None,
        };
        for (status, from, attempt, state) in [
            ("OPEN", 1, None, "UPCOMING"),
            ("OPEN", -1, None, "READY"),
            ("SCHEDULED", -1, None, "WAITING_OPEN"),
            ("CLOSED", -1, None, "MISSED"),
            ("OPEN", -3, None, "MISSED"),
            ("OPEN", -1, Some("IN_PROGRESS"), "RUNNING"),
            ("CLOSED", -3, Some("SUBMITTED"), "WAITING_GRADE"),
            ("CLOSED", -3, Some("GRADED"), "GRADED"),
        ] {
            assert_eq!(exam_state(&row(status, from, attempt), now), state);
        }
    }
}

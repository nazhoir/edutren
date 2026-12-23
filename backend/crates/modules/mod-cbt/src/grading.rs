//! What a teacher does after an exam: read the answers of one student and give points to essays.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::{
    db::begin_tenant_tx,
    input::field_error,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    records::Records,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, ListQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::exam_room::{finish, finish_overdue};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/attempts/{id}/answers", get(attempt_answers))
        .route("/attempts/{id}/grade", post(grade_attempt))
        .route("/anti-cheat-events", get(list_events))
}

const EVENTS: Records = Records {
    module: "cbt",
    table: "cbt_anti_cheat_events",
    stamped: false,
    duplicate: "",
};

#[derive(Debug, Deserialize)]
pub struct EventFilter {
    pub attempt_id: Option<Uuid>,
}

/// What the exam room noted, e.g. a student who left the page.
pub async fn list_events(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<EventFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    EVENTS
        .list(&state, &auth, &query, &[("attempt_id", only.attempt_id)])
        .await
}

#[derive(Debug, Serialize, FromRow)]
pub struct AnswerSheetItem {
    pub question_id: Uuid,
    pub question_type: String,
    pub prompt: String,
    pub options: Value,
    pub answer_key: Value,
    pub answer: Option<Value>,
    pub is_correct: Option<bool>,
    /// Points from 0 to 100 given by a teacher; they win over the automatic mark.
    pub manual_score: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct AnswerSheet {
    pub attempt_id: Uuid,
    pub status: String,
    pub score: Option<f64>,
    pub items: Vec<AnswerSheetItem>,
}

pub async fn attempt_answers(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
) -> Result<Json<ApiResponse<AnswerSheet>>, AppError> {
    // The sheet shows the answer key, so it needs the same permission as writing questions.
    require_permission(&auth, Permission::TeachingWrite)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    finish_overdue(&mut tx, &auth, None).await?;
    let sheet = read_sheet(&mut tx, &auth, attempt_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(sheet)))
}

async fn read_sheet(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    attempt_id: Uuid,
) -> Result<AnswerSheet, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let attempt: Option<(String, Option<f64>)> = sqlx::query_as(
        "SELECT status, score::float8 FROM m_cbt.cbt_student_attempts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(attempt_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    let (status, score) = attempt.ok_or_else(|| {
        AppError::not_found("CBT_ATTEMPT_NOT_FOUND", "Hasil ujian tidak ditemukan.")
    })?;
    let items = sqlx::query_as(
        "SELECT q.id AS question_id, q.question_type, q.prompt, q.options, q.answer_key, w.answer,
                w.is_correct, w.manual_score::float8 AS manual_score
         FROM m_cbt.cbt_student_attempts a
         JOIN m_cbt.cbt_exam_sessions s ON s.id = a.session_id
         JOIN m_cbt.cbt_exams e ON e.id = s.exam_id
         JOIN m_cbt.cbt_questions q ON q.bank_id = e.bank_id
         LEFT JOIN m_cbt.cbt_attempt_answers w ON w.attempt_id = a.id AND w.question_id = q.id
         WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3
         ORDER BY q.created_at, q.id",
    )
    .bind(attempt_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(AnswerSheet {
        attempt_id,
        status,
        score,
        items,
    })
}

#[derive(Debug, Deserialize)]
pub struct GivenPoints {
    pub question_id: Uuid,
    /// 0 to 100; `null` takes the points back.
    pub score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct GradeRequest {
    pub scores: Vec<GivenPoints>,
}

/// Give points to answers. The attempt gets its score once no answer waits for points anymore.
pub async fn grade_attempt(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(attempt_id): Path<Uuid>,
    Json(req): Json<GradeRequest>,
) -> Result<Json<ApiResponse<AnswerSheet>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = read_sheet(&mut tx, &auth, attempt_id).await?;
    if before.status == "IN_PROGRESS" {
        return Err(AppError::conflict(
            "CBT_ATTEMPT_NOT_SUBMITTED",
            None,
            "Siswa masih mengerjakan ujian ini. Nilai setelah dikumpulkan.",
        ));
    }
    for given in &req.scores {
        if given
            .score
            .is_some_and(|score| !(0.0..=100.0).contains(&score))
        {
            return Err(field_error(
                "scores",
                "CBT_POINTS_INVALID",
                "Poin harus 0 sampai 100.",
            ));
        }
        let changed = sqlx::query(
            "UPDATE m_cbt.cbt_attempt_answers
             SET manual_score = $1::numeric, updated_at = NOW()
             WHERE attempt_id = $2 AND question_id = $3",
        )
        .bind(given.score.map(|score| format!("{score:.2}")))
        .bind(attempt_id)
        .bind(given.question_id)
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(field_error(
                "scores",
                "CBT_QUESTION_NOT_ANSWERED",
                "Soal yang tidak dijawab siswa tidak dapat diberi poin.",
            ));
        }
    }
    finish(&mut tx, &auth, attempt_id).await?;
    let after = read_sheet(&mut tx, &auth, attempt_id).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "cbt_student_attempts",
            entity_id: attempt_id,
            action: "CBT_ANSWERS_GRADED",
            before_state: Some(
                serde_json::json!({ "status": before.status, "score": before.score }),
            ),
            after_state: Some(serde_json::json!({ "status": after.status, "score": after.score })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

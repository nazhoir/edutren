//! Question banks other institutions of the foundation share. A bank is used by copying it, so the
//! exams of one school never change because another school edits its questions.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::{
    change_log::{Change, record_change},
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::BankRow;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/shared-banks", get(list_shared_banks))
        .route("/shared-banks/{id}/copy", post(copy_shared_bank))
}

#[derive(Debug, Serialize, FromRow)]
pub struct SharedBankRow {
    pub id: Uuid,
    pub name: String,
    pub subject: String,
    pub institution_name: String,
    pub question_count: i64,
}

/// Banks of this foundation that are shared, seen from the active workspace. The read crosses
/// institutions, so the condition itself keeps it to the foundation in the token.
const SHARED: &str = "
    FROM m_cbt.cbt_question_banks b
    LEFT JOIN core_institutions i ON b.scope_type = 'INSTITUTION' AND i.id = b.scope_id
    WHERE b.shared_with_foundation AND b.scope_id <> $1
      AND (b.scope_id = $2 OR i.foundation_id = $2)";

async fn list_shared_banks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SharedBankRow>>, AppError> {
    // Questions are not shown here, but only people who may use them need the list.
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (_, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_system_tx(&state.pool).await?;
    // scope-lint: allow — SHARED holds the scope: shared banks of the foundation in the token.
    let rows: Vec<SharedBankRow> = sqlx::query_as(&format!(
        "SELECT b.id, b.name, b.subject, COALESCE(i.name, 'Yayasan') AS institution_name,
                (SELECT COUNT(*) FROM m_cbt.cbt_questions q WHERE q.bank_id = b.id)
                    AS question_count
         {SHARED}
           AND ($3::uuid IS NULL OR (b.name, b.id) > (
                SELECT name, id FROM m_cbt.cbt_question_banks WHERE id = $3))
         ORDER BY b.name, b.id LIMIT $4"
    ))
    .bind(scope_id)
    .bind(auth.foundation_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, FromRow)]
struct Question {
    question_type: String,
    prompt: String,
    options: Value,
    answer_key: Value,
    media_key: Option<String>,
}

/// Copy a shared bank with its questions and their pictures into the active workspace.
async fn copy_shared_bank(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<BankRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut read = begin_system_tx(&state.pool).await?;
    let source: Option<(String, String)> =
        sqlx::query_as(&format!("SELECT b.name, b.subject {SHARED} AND b.id = $3"))
            .bind(scope_id)
            .bind(auth.foundation_id)
            .bind(id)
            .fetch_optional(&mut *read)
            .await?;
    let (name, subject) = source.ok_or_else(|| {
        AppError::not_found(
            "CBT_BANK_NOT_FOUND",
            "Bank soal ini tidak ada atau tidak lagi dibagikan.",
        )
    })?;
    let questions: Vec<Question> = sqlx::query_as(
        "SELECT question_type, prompt, options, answer_key, media_key
         FROM m_cbt.cbt_questions WHERE bank_id = $1 ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(&mut *read)
    .await?;
    read.commit().await?;

    // Files are kept per workspace, so each picture or sound gets its own copy.
    let mut media = Vec::with_capacity(questions.len());
    for question in &questions {
        let file = question
            .media_key
            .as_deref()
            .and_then(edutren_core::files::parse_file_ref);
        media.push(match file {
            Some(file) => {
                Some(edutren_core::files::copy_teaching_media(&state, &auth, file).await?)
            }
            None => None,
        });
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let bank: Option<BankRow> = sqlx::query_as(
        "INSERT INTO m_cbt.cbt_question_banks (id, scope_type, scope_id, name, subject)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (scope_id, name) DO NOTHING
         RETURNING id, name, subject, shared_with_foundation, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(&subject)
    .fetch_optional(&mut *tx)
    .await?;
    let bank = bank.ok_or_else(|| {
        AppError::conflict(
            "CBT_BANK_DUPLICATE",
            Some("FR-EDU-08"),
            "Bank soal dengan nama ini sudah ada di lembaga Anda. Ubah dulu namanya bila ingin menyalin lagi.",
        )
    })?;
    for (question, media_key) in questions.iter().zip(&media) {
        sqlx::query(
            "INSERT INTO m_cbt.cbt_questions
                (id, scope_type, scope_id, bank_id, question_type, prompt, options, answer_key, media_key)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(bank.id)
        .bind(&question.question_type)
        .bind(&question.prompt)
        .bind(&question.options)
        .bind(&question.answer_key)
        .bind(media_key)
        .execute(&mut *tx)
        .await?;
    }
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "BANK_COPIED",
            table: "cbt_question_banks",
            id: bank.id,
            before: None,
            after: Some(json!({ "source_id": id, "name": name, "questions": questions.len() })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(bank)))
}

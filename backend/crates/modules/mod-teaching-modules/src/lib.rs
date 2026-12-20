use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{clean_text, invalid};
use edutren_shared::{ApiResponse, AppError, FieldError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/submit", post(submit))
        .route("/{id}/approve", post(approve))
        .route("/{id}/publish", post(publish))
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub study_group_id: Uuid,
    pub subject: String,
    pub title: String,
    pub schedule_id: Option<Uuid>,
    #[serde(default)]
    pub content: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TeachingModuleRow {
    pub id: Uuid,
    pub study_group_id: Uuid,
    pub schedule_id: Option<Uuid>,
    pub subject: String,
    pub title: String,
    pub content: Value,
    pub status: String,
    pub published_lesson_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TeachingModuleRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, TeachingModuleRow>(
        r#"
        SELECT id, study_group_id, schedule_id, subject, title, content, status,
               published_lesson_id, created_at, updated_at
        FROM m_teaching_modules.cur_teaching_modules
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_teaching_modules.cur_teaching_modules WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<TeachingModuleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        invalid(
            "subject",
            "TEACHING_MODULE_INVALID",
            Some("FR-EDU-07"),
            "Mapel wajib diisi, maksimal 80 karakter.",
            &req.subject,
        )
    })?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "TEACHING_MODULE_INVALID",
            Some("FR-EDU-07"),
            "Judul wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let content = req.content.unwrap_or_else(|| serde_json::json!({}));
    if !content.is_object() {
        return Err(invalid(
            "content",
            "TEACHING_MODULE_INVALID",
            Some("FR-EDU-07"),
            "Isi modul harus objek JSON.",
            &content.to_string(),
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let group = mod_academic::study_group_in_scope(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        req.study_group_id,
    )
    .await?;
    if !group {
        return Err(AppError::not_found(
            "TEACHING_MODULE_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(schedule_id) = req.schedule_id {
        let found =
            mod_academic::schedule_in_scope(&mut tx, scope_type.as_str(), scope_id, schedule_id)
                .await?;
        if !found {
            return Err(AppError::not_found(
                "TEACHING_MODULE_SCHEDULE_NOT_FOUND",
                "Jadwal tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_teaching_modules.cur_teaching_modules
            (id, scope_type, scope_id, schedule_id, study_group_id, subject, title, content)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.schedule_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(&title)
    .bind(&content)
    .execute(&mut *tx)
    .await?;

    let row = fetch(&mut tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn fetch(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<TeachingModuleRow, AppError> {
    Ok(sqlx::query_as::<_, TeachingModuleRow>(
        r#"
        SELECT id, study_group_id, schedule_id, subject, title, content, status,
               published_lesson_id, created_at, updated_at
        FROM m_teaching_modules.cur_teaching_modules WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?)
}

pub async fn submit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TeachingModuleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    transition(&state, &auth, id, "DRAFT", "SUBMITTED").await
}

pub async fn approve(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TeachingModuleRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    transition(&state, &auth, id, "SUBMITTED", "APPROVED").await
}

async fn transition(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    from: &str,
    to: &str,
) -> Result<Json<ApiResponse<TeachingModuleRow>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let updated = sqlx::query(
        r#"
        UPDATE m_teaching_modules.cur_teaching_modules
        SET status = $1, updated_at = NOW()
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = $5
        "#,
    )
    .bind(to)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(from)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "TEACHING_MODULE_TRANSITION_INVALID",
            Some("FR-EDU-07"),
            format!("Modul ajar harus berstatus {from} untuk diubah ke {to}."),
        ));
    }
    let row = fetch(&mut tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct PublishRequest {
    pub course_id: Uuid,
}

pub async fn publish(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PublishRequest>,
) -> Result<Json<ApiResponse<TeachingModuleRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let module: Option<(String, String, Value)> = sqlx::query_as(
        r#"
        SELECT title, subject, content FROM m_teaching_modules.cur_teaching_modules
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'APPROVED'
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((title, subject, content)) = module else {
        return Err(AppError::conflict(
            "TEACHING_MODULE_NOT_APPROVED",
            Some("FR-EDU-07"),
            "Modul ajar harus berstatus APPROVED sebelum diterbitkan.",
        ));
    };
    let course_subject =
        mod_elearning::course_subject(&mut *tx, scope_type.as_str(), scope_id, req.course_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(
                    "TEACHING_MODULE_COURSE_NOT_FOUND",
                    "Course LMS tidak ditemukan pada ruang kerja ini.",
                )
            })?;
    if !course_subject.eq_ignore_ascii_case(&subject) {
        return Err(AppError::validation(
            "TEACHING_MODULE_SUBJECT_MISMATCH",
            Some("FR-EDU-07"),
            "Mapel course LMS harus sama dengan mapel modul ajar.",
            vec![FieldError {
                field: "course_id".to_string(),
                issue: course_subject,
            }],
        ));
    }

    let lesson_id = mod_elearning::publish_lesson(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        req.course_id,
        id,
        &title,
        &content,
    )
    .await?;
    sqlx::query(
        r#"
        UPDATE m_teaching_modules.cur_teaching_modules
        SET status = 'PUBLISHED', published_lesson_id = $1, updated_at = NOW()
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4
        "#,
    )
    .bind(lesson_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    let row = fetch(&mut tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  Modul A  ", 120), Some("Modul A".to_string()));
        assert_eq!(clean_text("  ", 120), None);
        assert_eq!(clean_text(&"a".repeat(121), 120), None);
    }
}

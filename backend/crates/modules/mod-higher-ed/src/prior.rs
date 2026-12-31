//! Courses a student passed before Edutren recorded them: earlier semesters of a campus that just
//! started, another campus, or recognised experience (RPL).
//!
//! They open the courses that require them and count in the IPK, so only the academic office
//! writes them.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::{field_error, one_of, optional_text},
    middleware::AuthContext,
    permissions::{
        Permission, require_academic_office, require_permission, require_read_permission,
    },
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::marks::{GradeStep, hold_plans, passing, refresh_semesters};

const TABLE: &str = "pt_prior_courses";
const COLUMNS: &str = "id, student_id, course_id, letter_grade, grade_point::float8 AS grade_point,
    origin, note, created_at";
const ORIGINS: &[&str] = &["EARLIER", "TRANSFER", "RPL"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/prior-courses", get(list_prior).post(create_prior))
        .route(
            "/prior-courses/{id}",
            patch(update_prior).delete(delete_prior),
        )
}

#[derive(Debug, Serialize, FromRow)]
pub struct PriorCourse {
    pub id: Uuid,
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub letter_grade: String,
    pub grade_point: f64,
    pub origin: String,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct PriorQuery {
    pub student_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePriorRequest {
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub letter_grade: String,
    /// `EARLIER` when empty.
    pub origin: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePriorRequest {
    pub letter_grade: Option<String>,
    pub origin: Option<String>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub note: Option<Option<String>>,
}

/// Tells `null`, which empties the note, from a note that was not sent.
fn some_or_null<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

fn grade(letter: &str) -> Result<GradeStep, AppError> {
    passing(letter).ok_or_else(|| {
        field_error(
            "letter_grade",
            "PT_GRADE_NOT_PASSED",
            "Pilih nilai A, B, C, atau D. Mata kuliah yang belum lulus tidak dicatat di sini.",
        )
    })
}

async fn list_prior(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<PriorQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PriorCourse>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PriorCourse>(&format!(
        "SELECT {COLUMNS} FROM m_academic.pt_prior_courses
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR student_id = $3)
           AND ($4::uuid IS NULL OR (created_at, id) <
                (SELECT created_at, id FROM m_academic.pt_prior_courses WHERE id = $4))
         ORDER BY created_at DESC, id DESC LIMIT $5"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// Record the change and count the semesters of the student again.
async fn settle(
    conn: &mut PgConnection,
    auth: &AuthContext,
    student_id: Uuid,
    change: Change,
) -> Result<(), AppError> {
    hold_plans(&mut *conn, auth, &[student_id]).await?;
    refresh_semesters(&mut *conn, auth, &[student_id]).await?;
    record_change(conn, auth, change).await
}

async fn create_prior(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePriorRequest>,
) -> Result<Json<ApiResponse<PriorCourse>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_academic_office(&auth)?;
    let step = grade(&req.letter_grade)?;
    let origin = one_of(
        req.origin.as_deref().unwrap_or("EARLIER"),
        "origin",
        ORIGINS,
    )?;
    let note = optional_text(req.note.as_deref(), "note", 200)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (source, field, id) in [
        ("students", "student_id", req.student_id),
        ("m_academic.pt_courses", "course_id", req.course_id),
    ] {
        ensure_reference(&mut *tx, source, field, &auth, Some(id)).await?;
    }
    let row = sqlx::query_as::<_, PriorCourse>(&format!(
        "INSERT INTO m_academic.pt_prior_courses
             (id, scope_type, scope_id, student_id, course_id, letter_grade, grade_point, origin, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7::float8::numeric, $8, $9)
         ON CONFLICT (student_id, course_id) DO NOTHING RETURNING {COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.course_id)
    .bind(step.letter)
    .bind(step.point)
    .bind(origin)
    .bind(note)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::conflict(
            "PT_PRIOR_DUPLICATE",
            Some("FR-EDU-01"),
            "Mata kuliah ini sudah tercatat lulus untuk mahasiswa itu. Ubah catatan yang ada.",
        )
    })?;
    let change = Change {
        action: "CREATED",
        table: TABLE,
        id: row.id,
        before: None,
        after: Some(json!(row)),
    };
    settle(&mut tx, &auth, row.student_id, change).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn find(
    conn: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<PriorCourse, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_academic.pt_prior_courses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "PT_PRIOR_NOT_FOUND",
            "Catatan mata kuliah tidak ditemukan pada ruang kerja ini.",
        )
    })
}

/// `PATCH /prior-courses/{id}`: correct the grade, origin, or note. Another student or course is
/// another record.
async fn update_prior(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePriorRequest>,
) -> Result<Json<ApiResponse<PriorCourse>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_academic_office(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = find(&mut tx, &auth, id).await?;
    let step = grade(req.letter_grade.as_deref().unwrap_or(&before.letter_grade))?;
    let origin = one_of(
        req.origin.as_deref().unwrap_or(&before.origin),
        "origin",
        ORIGINS,
    )?;
    let note = match &req.note {
        Some(note) => optional_text(note.as_deref(), "note", 200)?,
        None => before.note.clone(),
    };
    let row = sqlx::query_as::<_, PriorCourse>(&format!(
        "UPDATE m_academic.pt_prior_courses
         SET letter_grade = $4, grade_point = $5::float8::numeric, origin = $6, note = $7,
             updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(step.letter)
    .bind(step.point)
    .bind(origin)
    .bind(note)
    .fetch_one(&mut *tx)
    .await?;
    let change = Change {
        action: "UPDATED",
        table: TABLE,
        id,
        before: Some(json!(before)),
        after: Some(json!(row)),
    };
    settle(&mut tx, &auth, row.student_id, change).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_prior(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PriorCourse>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    require_academic_office(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = find(&mut tx, &auth, id).await?;
    sqlx::query(
        "DELETE FROM m_academic.pt_prior_courses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let change = Change {
        action: "DELETED",
        table: TABLE,
        id,
        before: Some(json!(row)),
        after: None,
    };
    settle(&mut tx, &auth, row.student_id, change).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

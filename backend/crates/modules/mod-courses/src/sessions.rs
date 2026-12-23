//! Sessions of a course batch, and who attended them.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::{
    change_log::{Change, record_change},
    input::{field_error, one_of, optional_text, required_text},
    middleware::AuthContext,
    people,
    permissions::{Permission, require_permission, require_read_permission},
    rbac::FeatureAction,
    records::{Mark, MarkChanges, Marks, Records, Sheet, checked_marks, deleted, sheet_actions},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

const SESSIONS: Records = Records {
    module: "courses",
    table: "crs_sessions",
    stamped: false,
    duplicate: "",
};
const SESSION_ATTENDANCE: Records = Records {
    module: "courses",
    table: "crs_session_attendance",
    stamped: false,
    duplicate: "Presensi peserta ini sudah tercatat pada pertemuan tersebut.",
};

const ATTENDANCE: &[&str] = &["PRESENT", "LATE", "PERMIT", "SICK", "ABSENT"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/sessions",
            get(list_course_sessions).post(create_course_session),
        )
        .route(
            "/sessions/{id}",
            get(show_course_session)
                .patch(update_course_session)
                .delete(delete_course_session),
        )
        .route(
            "/sessions/{id}/attendance",
            get(show_attendance_sheet).post(save_attendance_sheet),
        )
        .route(
            "/session-attendance",
            get(list_session_attendances).post(create_session_attendance),
        )
        .route(
            "/session-attendance/{id}",
            get(show_session_attendance)
                .patch(update_session_attendance)
                .delete(delete_session_attendance),
        )
}

// Sessions

#[derive(Debug, Deserialize)]
pub struct CourseSessionRequest {
    pub batch_id: Uuid,
    /// Without one, the session follows the last one of the batch.
    pub session_no: Option<i32>,
    pub held_on: NaiveDate,
    pub topic: String,
    pub notes: Option<String>,
}

#[derive(Serialize)]
struct CourseSessionValues {
    batch_id: Uuid,
    session_no: i32,
    held_on: NaiveDate,
    topic: String,
    notes: Option<String>,
}

impl CourseSessionRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<CourseSessionValues, AppError> {
        ensure_reference(
            &mut **tx,
            "m_courses.crs_batches",
            "batch_id",
            auth,
            Some(self.batch_id),
        )
        .await?;
        let session_no = match self.session_no {
            Some(number) if (1..=1000).contains(&number) => number,
            Some(_) => {
                return Err(field_error(
                    "session_no",
                    "COURSES_SESSION_NO_INVALID",
                    "Pertemuan ke- harus 1 sampai 1000.",
                ));
            }
            None => {
                sqlx::query_scalar(
                    "SELECT COALESCE(MAX(session_no), 0) + 1 FROM m_courses.crs_sessions
                     WHERE batch_id = $1",
                )
                .bind(self.batch_id)
                .fetch_one(&mut **tx)
                .await?
            }
        };
        Ok(CourseSessionValues {
            batch_id: self.batch_id,
            session_no,
            held_on: self.held_on,
            topic: required_text(&self.topic, "topic", 200)?,
            notes: optional_text(self.notes.as_deref(), "notes", 2000)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct CourseSessionFilter {
    batch_id: Option<Uuid>,
}

async fn list_course_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<CourseSessionFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    SESSIONS
        .list(&state, &auth, &query, &[("batch_id", only.batch_id)])
        .await
}

async fn show_course_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    SESSIONS.show(&state, &auth, id).await
}

async fn create_course_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CourseSessionRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSIONS.begin(&state, &auth, FeatureAction::Create).await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = SESSIONS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_course_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CourseSessionRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSIONS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = SESSIONS.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = SESSIONS.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_course_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSIONS.begin(&state, &auth, FeatureAction::Delete).await?;
    let before = SESSIONS.lock(&mut tx, &auth, id).await?;

    SESSIONS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

// Attendance

#[derive(Debug, Deserialize)]
pub struct SessionAttendanceRequest {
    pub session_id: Uuid,
    pub student_id: Uuid,
    pub status: String,
}

#[derive(Serialize)]
struct SessionAttendanceValues {
    session_id: Uuid,
    student_id: Uuid,
    status: &'static str,
}

impl SessionAttendanceRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<SessionAttendanceValues, AppError> {
        ensure_reference(
            &mut **tx,
            "m_courses.crs_sessions",
            "session_id",
            auth,
            Some(self.session_id),
        )
        .await?;
        let enrolled: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_courses.crs_enrollments e
             JOIN m_courses.crs_sessions s
               ON s.batch_id = e.batch_id AND s.scope_id = e.scope_id
             WHERE s.id = $1 AND e.student_id = $2 AND e.status <> 'DROPPED')",
        )
        .bind(self.session_id)
        .bind(self.student_id)
        .fetch_one(&mut **tx)
        .await?;
        if !enrolled {
            return Err(field_error(
                "student_id",
                "COURSES_NOT_ENROLLED",
                "Orang ini bukan peserta angkatan dari pertemuan tersebut.",
            ));
        }
        Ok(SessionAttendanceValues {
            session_id: self.session_id,
            student_id: self.student_id,
            status: one_of(&self.status, "status", ATTENDANCE)?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct SessionAttendanceFilter {
    session_id: Option<Uuid>,
    student_id: Option<Uuid>,
}

async fn list_session_attendances(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<SessionAttendanceFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    SESSION_ATTENDANCE
        .list(
            &state,
            &auth,
            &query,
            &[
                ("session_id", only.session_id),
                ("student_id", only.student_id),
            ],
        )
        .await
}

async fn show_session_attendance(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    SESSION_ATTENDANCE.show(&state, &auth, id).await
}

async fn create_session_attendance(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SessionAttendanceRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSION_ATTENDANCE
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = SESSION_ATTENDANCE.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_session_attendance(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SessionAttendanceRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSION_ATTENDANCE
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = SESSION_ATTENDANCE.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = SESSION_ATTENDANCE
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_session_attendance(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = SESSION_ATTENDANCE
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = SESSION_ATTENDANCE.lock(&mut tx, &auth, id).await?;

    SESSION_ATTENDANCE.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

/// Only changed participants are sent; a line without `mark` removes the attendance.
#[derive(Debug, Deserialize)]
pub struct AttendanceSheetRequest {
    pub marks: Vec<Mark>,
}

async fn attendance_sheet(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    session_id: Uuid,
) -> Result<Sheet, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let session: Option<(Uuid, i32, String)> = sqlx::query_as(
        "SELECT batch_id, session_no, topic FROM m_courses.crs_sessions
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(session_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    let (batch_id, number, topic) = session.ok_or_else(|| {
        AppError::not_found(
            "COURSES_SESSION_NOT_FOUND",
            "Pertemuan tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let marks: Marks = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT student_id, status FROM m_courses.crs_session_attendance WHERE session_id = $1",
    )
    .bind(session_id)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|(student, status)| (student, (status, None)))
    .collect();
    // Who left the batch later still shows where their attendance was recorded.
    let recorded: Vec<Uuid> = marks.keys().copied().collect();
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT student_id FROM m_courses.crs_enrollments
         WHERE batch_id = $1 AND (status <> 'DROPPED' OR student_id = ANY($2))",
    )
    .bind(batch_id)
    .bind(&recorded)
    .fetch_all(&mut **tx)
    .await?;
    let people = people::student_labels(&mut **tx, scope_type, scope_id, &ids).await?;
    let title = format!("Pertemuan {number}: {topic}");
    Ok(Sheet::new(title, people, marks))
}

async fn show_attendance_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let mut tx = SESSION_ATTENDANCE
        .begin(&state, &auth, FeatureAction::View)
        .await?;
    let sheet = attendance_sheet(&mut tx, &auth, id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(sheet)))
}

async fn save_attendance_sheet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AttendanceSheetRequest>,
) -> Result<Json<ApiResponse<Sheet>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (sets, removes) = sheet_actions(&req.marks);
    let mut tx = SESSION_ATTENDANCE
        .begin_sheet(&state, &auth, sets, removes)
        .await?;
    let sheet = attendance_sheet(&mut tx, &auth, id).await?;
    let MarkChanges {
        ids,
        student_ids,
        marks,
        removed,
        ..
    } = checked_marks(&sheet, &req.marks, ATTENDANCE, 0)?;
    sqlx::query(
        "INSERT INTO m_courses.crs_session_attendance
            (id, scope_type, scope_id, session_id, student_id, status)
         SELECT new.id, $4, $5, $6, new.student_id, new.status
         FROM UNNEST($1::uuid[], $2::uuid[], $3::text[]) AS new(id, student_id, status)
         ON CONFLICT (session_id, student_id) DO UPDATE SET status = EXCLUDED.status",
    )
    .bind(&ids)
    .bind(&student_ids)
    .bind(&marks)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM m_courses.crs_session_attendance
         WHERE session_id = $1 AND student_id = ANY($2) AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id)
    .bind(&removed)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let saved = attendance_sheet(&mut tx, &auth, id).await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "SESSION_ATTENDANCE_SAVED",
            table: "crs_session_attendance",
            id,
            before: Some(json!(sheet)),
            after: Some(json!(saved)),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(saved)))
}

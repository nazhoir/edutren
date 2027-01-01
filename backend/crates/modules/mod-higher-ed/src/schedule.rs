//! The lecture timetable of the caller: classes of the approved study plan for a student (and their
//! guardian), and classes they teach for a lecturer. Who they are comes from the token.
use std::collections::HashMap;

use axum::{Json, extract::State};
use edutren_core::{
    db::begin_tenant_tx, input::today, middleware::AuthContext, periods, portal_self,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::krs::names;

/// One weekly meeting; a class without a day and time yet has one row without them.
#[derive(Debug, Serialize, FromRow)]
pub struct Lecture {
    /// The class and the number of its meeting, unique in the list.
    pub id: String,
    #[serde(skip)]
    pub period_id: Uuid,
    #[sqlx(skip)]
    pub period_name: String,
    pub day_of_week: Option<i32>,
    pub starts_minute: Option<i32>,
    pub ends_minute: Option<i32>,
    pub course_name: String,
    pub class_code: String,
    #[serde(skip)]
    pub lecturer_employee_id: Option<Uuid>,
    #[sqlx(skip)]
    pub lecturer_name: Option<String>,
    pub room: Option<String>,
    pub schedule_label: Option<String>,
}

/// `GET /portal/higher_ed/schedule`: classes of the own study plan, or of the children's, once
/// the plan is approved.
pub async fn own_lectures(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Lecture>>>, AppError> {
    let actor = portal_self::actor(&state, &auth).await?;
    let students = portal_self::owned_student_ids(&state, &actor).await?;
    lectures(
        &state,
        &auth,
        "o.id IN (SELECT i.offering_id FROM m_academic.pt_krs_items i
                  JOIN m_academic.pt_krs_entries k ON k.id = i.krs_id
                  WHERE k.student_id = ANY($4) AND k.status = 'APPROVED' AND i.status <> 'DROPPED'
                    AND k.scope_type = $1 AND k.scope_id = $2)",
        &students,
    )
    .await
}

/// `GET /portal/higher_ed/teaching-schedule`: classes the caller teaches.
pub async fn own_teaching(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Lecture>>>, AppError> {
    let actor = portal_self::staff_actor(&state, &auth).await?;
    let employees = portal_self::owned_employee_ids(&state, &actor).await?;
    lectures(
        &state,
        &auth,
        "o.lecturer_employee_id = ANY($4)",
        &employees,
    )
    .await
}

/// Meetings of the semesters that have not ended, `whose` limiting them to the ids in `$4`.
async fn lectures(
    state: &AppState,
    auth: &AuthContext,
    whose: &str,
    ids: &[Uuid],
) -> Result<Json<ApiResponse<Vec<Lecture>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // In the order they start; the list follows it.
    let semesters: Vec<(Uuid, String)> = periods::all(&mut tx, auth)
        .await?
        .into_iter()
        .filter(|period| period.ends_on >= today())
        .map(|period| (period.id, period.name))
        .collect();
    let period_ids: Vec<Uuid> = semesters.iter().map(|(id, _)| *id).collect();
    let mut rows: Vec<Lecture> = sqlx::query_as(&format!(
        "SELECT o.id::text || '-' || COALESCE(m.meeting_no, 1) AS id, o.period_id,
                m.day_of_week, m.starts_minute, m.ends_minute, c.name AS course_name,
                o.class_code, o.lecturer_employee_id, COALESCE(m.room, o.room) AS room,
                o.schedule_label
         FROM m_academic.pt_class_offerings o
         JOIN m_academic.pt_courses c ON c.id = o.course_id
         LEFT JOIN LATERAL m_academic.pt_meetings(o.day_of_week, o.starts_minute, o.ends_minute, o.room, o.more_meetings) m ON TRUE
         WHERE o.scope_type = $1 AND o.scope_id = $2 AND o.period_id = ANY($3) AND {whose}
         ORDER BY array_position($3, o.period_id), m.day_of_week NULLS LAST, m.starts_minute,
                  c.name, o.class_code, o.id"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&period_ids)
    .bind(ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut lecturers: Vec<Uuid> = rows.iter().filter_map(|r| r.lecturer_employee_id).collect();
    lecturers.sort_unstable();
    lecturers.dedup();
    let lecturers = names(&mut tx, auth, "employees", &lecturers).await?;
    tx.commit().await?;
    let semesters: HashMap<Uuid, String> = semesters.into_iter().collect();
    for row in &mut rows {
        row.period_name = semesters.get(&row.period_id).cloned().unwrap_or_default();
        row.lecturer_name = row
            .lecturer_employee_id
            .and_then(|id| lecturers.get(&id).cloned());
    }
    Ok(Json(ApiResponse::new(rows)))
}

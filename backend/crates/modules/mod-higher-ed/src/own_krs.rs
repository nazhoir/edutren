//! The student's own study plan, from their portal: open one for a semester, pick its classes, and
//! submit it or take it back. The rules are those of `krs`; approving stays with the advisor.
//! Who the student is comes from the token.
use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{Datelike, NaiveDate};
use edutren_core::{
    db::begin_tenant_tx,
    input::{field_error, one_of, today},
    middleware::AuthContext,
    people::{self, StudentEnrollment},
    periods::{self, AcademicPeriod},
    permissions::{Permission, require_permission},
    portal_self,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::schedule;

use crate::krs::{
    self, CreateKrsRequest, Editor, KrsClasses, KrsClassesRequest, KrsRow, KrsStatusRequest,
};

const LAST_SEMESTER: i32 = 14;

/// Mounted by the server at `/portal/higher_ed`.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/krs", post(open_own_krs))
        .route("/krs/periods", get(own_krs_periods))
        .route(
            "/krs/{id}/classes",
            get(list_own_krs_classes).put(set_own_krs_classes),
        )
        .route("/krs/{id}/status", post(set_own_krs_status))
        .route("/schedule", get(schedule::own_lectures))
        .route("/teaching-schedule", get(schedule::own_teaching))
}

/// A semester the student can still open a plan for.
#[derive(Debug, Serialize)]
pub struct OpenPeriod {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// Which semester of their study it would be.
    pub semester: i16,
}

#[derive(Debug, Serialize)]
pub struct KrsOpening {
    /// Why no plan can be opened at all, in words for the student.
    pub blocked: Option<String>,
    pub periods: Vec<OpenPeriod>,
}

#[derive(Debug, Deserialize)]
pub struct OpenKrsRequest {
    pub period_id: Uuid,
}

/// The year of entry counts the semesters; a student without one continues from the last plan.
fn semester_of(entry_year: Option<i32>, period: &AcademicPeriod, previous: Option<i16>) -> i16 {
    let odd = match period.semester.as_deref() {
        Some(term) => term == "GANJIL",
        None => period.starts_on.month() >= 7,
    };
    let counted = entry_year.map_or(1, |entry| {
        let years = period.starts_on.year() - entry;
        // The even semester starts in the calendar year after its odd one.
        if odd { years * 2 + 1 } else { years * 2 }
    });
    let next = previous.map_or(1, |semester| i32::from(semester) + 1);
    let semester = counted.max(next).clamp(1, LAST_SEMESTER);
    i16::try_from(semester).unwrap_or(1)
}

/// What keeps this student from having a plan; `Ok` holds their study program.
fn study_program(enrollment: &StudentEnrollment) -> Result<Uuid, &'static str> {
    if enrollment.status != "ACTIVE" {
        return Err("KRS hanya untuk mahasiswa aktif. Hubungi bagian akademik.");
    }
    enrollment
        .study_program_id
        .ok_or("Program studi Anda belum diisi. Hubungi bagian akademik.")
}

async fn own_student(state: &AppState, auth: &AuthContext) -> Result<Uuid, AppError> {
    require_permission(auth, Permission::PortalSelf)?;
    let actor = portal_self::actor(state, auth).await?;
    portal_self::own_student_id(state, &actor)
        .await?
        .ok_or_else(|| {
            AppError::forbidden(
                "NOT_A_STUDENT",
                Some("FR-EDU-01"),
                "KRS hanya diisi mahasiswa yang bersangkutan.",
            )
        })
}

/// Semesters that have not ended, offer classes to the study program, and have no plan yet.
async fn open_periods(
    state: &AppState,
    auth: &AuthContext,
    student: Uuid,
    program: Uuid,
    entry_year: Option<i32>,
) -> Result<Vec<OpenPeriod>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let periods = periods::all(&mut tx, auth).await?;
    let plans: HashMap<Uuid, i16> = sqlx::query_as::<_, (Uuid, i16)>(
        "SELECT period_id, semester FROM m_academic.pt_krs_entries
         WHERE student_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let offered: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT c.period_id FROM m_academic.pt_class_offerings c
         JOIN m_academic.pt_courses m ON m.id = c.course_id
         WHERE c.scope_type = $1 AND c.scope_id = $2 AND m.is_active
           AND (m.study_program_id IS NULL OR m.study_program_id = $3)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(program)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    tx.commit().await?;
    Ok(periods
        .iter()
        .filter(|period| {
            period.ends_on >= today()
                && offered.contains(&period.id)
                && !plans.contains_key(&period.id)
        })
        .map(|period| {
            // Semester of their latest plan before this one.
            let previous = periods
                .iter()
                .filter(|earlier| earlier.starts_on < period.starts_on)
                .filter_map(|earlier| plans.get(&earlier.id).copied())
                .max();
            OpenPeriod {
                id: period.id,
                name: period.name.clone(),
                starts_on: period.starts_on,
                ends_on: period.ends_on,
                semester: semester_of(entry_year, period, previous),
            }
        })
        .collect())
}

async fn enrollment(
    state: &AppState,
    auth: &AuthContext,
    student: Uuid,
) -> Result<StudentEnrollment, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    people::student_enrollment(&state.pool, scope_type, scope_id, student)
        .await?
        .ok_or_else(krs::krs_missing)
}

/// A plan stops changing once its semester is over.
async fn ensure_running(
    state: &AppState,
    auth: &AuthContext,
    student: Uuid,
    id: Uuid,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let period: Uuid = sqlx::query_scalar(
        "SELECT period_id FROM m_academic.pt_krs_entries
         WHERE id = $1 AND student_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id)
    .bind(student)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(krs::krs_missing)?;
    let running = periods::all(&mut tx, auth)
        .await?
        .iter()
        .any(|one| one.id == period && one.ends_on >= today());
    tx.commit().await?;
    if !running {
        return Err(AppError::conflict(
            "PT_PERIOD_ENDED",
            Some("FR-EDU-01"),
            "Semester KRS ini sudah berakhir, jadi tidak bisa diubah lagi.",
        ));
    }
    Ok(())
}

/// `GET /portal/higher_ed/krs/periods`: the semesters a plan can be opened for.
pub async fn own_krs_periods(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<KrsOpening>>, AppError> {
    let student = own_student(&state, &auth).await?;
    let enrollment = enrollment(&state, &auth, student).await?;
    let opening = match study_program(&enrollment) {
        Err(reason) => KrsOpening {
            blocked: Some(reason.into()),
            periods: Vec::new(),
        },
        Ok(program) => KrsOpening {
            blocked: None,
            periods: open_periods(&state, &auth, student, program, enrollment.entry_year).await?,
        },
    };
    Ok(Json(ApiResponse::new(opening)))
}

/// `POST /portal/higher_ed/krs`: the study program and the semester follow from their record.
pub async fn open_own_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OpenKrsRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    let student = own_student(&state, &auth).await?;
    let enrollment = enrollment(&state, &auth, student).await?;
    let program = study_program(&enrollment)
        .map_err(|reason| AppError::conflict("PT_KRS_NOT_ALLOWED", Some("FR-EDU-01"), reason))?;
    let period = open_periods(&state, &auth, student, program, enrollment.entry_year)
        .await?
        .into_iter()
        .find(|period| period.id == req.period_id)
        .ok_or_else(|| {
            field_error(
                "period_id",
                "PT_PERIOD_CLOSED",
                "KRS semester ini tidak bisa dibuat: sudah ada, sudah berakhir, atau belum ada kelas yang dibuka.",
            )
        })?;
    let plan = CreateKrsRequest {
        student_id: student,
        study_program_id: program,
        period_id: period.id,
        semester: period.semester,
    };
    Ok(Json(ApiResponse::new(
        krs::open_plan(&state, &auth, &plan).await?,
    )))
}

/// `GET /portal/higher_ed/krs/{id}/classes`
pub async fn list_own_krs_classes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<KrsClasses>>, AppError> {
    let student = own_student(&state, &auth).await?;
    Ok(Json(ApiResponse::new(
        krs::classes_of(&state, &auth, Editor::Student(student), id).await?,
    )))
}

/// `PUT /portal/higher_ed/krs/{id}/classes`
pub async fn set_own_krs_classes(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<KrsClassesRequest>,
) -> Result<Json<ApiResponse<KrsClasses>>, AppError> {
    let student = own_student(&state, &auth).await?;
    ensure_running(&state, &auth, student, id).await?;
    let editor = Editor::Student(student);
    Ok(Json(ApiResponse::new(
        krs::choose_classes(&state, &auth, editor, id, &req.offering_ids).await?,
    )))
}

/// `POST /portal/higher_ed/krs/{id}/status`: submit, or take back before it is decided.
pub async fn set_own_krs_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<KrsStatusRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    let student = own_student(&state, &auth).await?;
    let status = one_of(&req.status, "status", &["DRAFT", "SUBMITTED"])?;
    ensure_running(&state, &auth, student, id).await?;
    Ok(Json(ApiResponse::new(
        krs::move_plan(&state, &auth, Editor::Student(student), id, status).await?,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn period(starts_on: &str, term: Option<&str>) -> AcademicPeriod {
        let starts_on: NaiveDate = starts_on.parse().unwrap();
        AcademicPeriod {
            id: Uuid::nil(),
            name: String::new(),
            starts_on,
            ends_on: starts_on,
            semester: term.map(str::to_string),
        }
    }

    #[test]
    fn semesters_are_counted_from_the_year_of_entry() {
        let odd =
            |entry, date, previous| semester_of(entry, &period(date, Some("GANJIL")), previous);
        let even =
            |entry, date, previous| semester_of(entry, &period(date, Some("GENAP")), previous);
        assert_eq!(odd(Some(2026), "2026-08-01", None), 1);
        assert_eq!(even(Some(2026), "2027-02-01", Some(1)), 2);
        assert_eq!(odd(Some(2024), "2026-08-01", None), 5);
        // Without a named term, the month tells.
        assert_eq!(
            semester_of(Some(2025), &period("2026-02-01", None), None),
            2
        );
        // The number never repeats, and an unknown year continues from the last plan.
        assert_eq!(odd(Some(2026), "2026-08-01", Some(3)), 4);
        assert_eq!(odd(None, "2026-08-01", Some(3)), 4);
        assert_eq!(odd(None, "2026-08-01", None), 1);
        assert_eq!(odd(Some(2030), "2026-08-01", None), 1);
        assert_eq!(odd(Some(2000), "2026-08-01", None), 14);
    }
}

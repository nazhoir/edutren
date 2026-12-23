//! Academic leave of students, and what graduates do after they finish (tracer study).
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::Datelike;
use edutren_core::{
    input::{field_error, one_of, optional_text, required_text, today},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    rbac::FeatureAction,
    records::{Records, deleted, id_of, require_status, text_in, uuid_in},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

const ACADEMIC_LEAVES: Records = Records {
    module: "academic",
    table: "pt_academic_leaves",
    stamped: true,
    duplicate: "",
};
const TRACER_STUDIES: Records = Records {
    module: "academic",
    table: "pt_tracer_studies",
    stamped: true,
    duplicate: "",
};

/// Longest reason or note.
const NOTE: usize = 2000;
/// Longest believable wait for a first job, in months.
const MAX_MONTHS: i32 = 240;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/academic-leaves",
            get(list_academic_leaves).post(create_academic_leave),
        )
        .route(
            "/academic-leaves/{id}",
            get(show_academic_leave)
                .patch(update_academic_leave)
                .delete(delete_academic_leave),
        )
        .route("/academic-leaves/{id}/decide", post(decide_academic_leave))
        .route(
            "/tracer-studies",
            get(list_tracer_studies).post(create_tracer_study),
        )
        .route(
            "/tracer-studies/{id}",
            get(show_tracer_study)
                .patch(update_tracer_study)
                .delete(delete_tracer_study),
        )
}

/// The rows of one student.
#[derive(Debug, Deserialize)]
pub struct StudentFilter {
    student_id: Option<Uuid>,
}

// Academic leave

#[derive(Debug, Deserialize)]
pub struct AcademicLeaveRequest {
    pub student_id: Uuid,
    pub period_id: Uuid,
    pub reason: String,
}

#[derive(Serialize)]
struct AcademicLeaveValues {
    student_id: Uuid,
    period_id: Uuid,
    reason: String,
}

/// `PENDING` opens a decided request again.
#[derive(Debug, Deserialize)]
pub struct AcademicLeaveDecision {
    pub decision: String,
}

#[derive(Serialize)]
struct DecidedLeave {
    status: &'static str,
    decided_by: Option<Uuid>,
}

const LEAVE_DECIDED: &str = "Pengajuan yang sudah diputuskan tidak dapat diubah atau dihapus. \
                             Minta pimpinan membatalkan keputusannya dulu.";

/// A student has one request that waits or is approved per semester.
async fn only_leave_of_semester(
    tx: &mut Transaction<'_, Postgres>,
    student_id: Uuid,
    period_id: Uuid,
    except: Option<Uuid>,
) -> Result<(), AppError> {
    // Two people may file the same request at once; the second waits here and then sees the first.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("leave:{student_id}"))
        .execute(&mut **tx)
        .await?;
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_academic.pt_academic_leaves
         WHERE student_id = $1 AND period_id = $2 AND status <> 'REJECTED'
           AND id IS DISTINCT FROM $3)",
    )
    .bind(student_id)
    .bind(period_id)
    .bind(except)
    .fetch_one(&mut **tx)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "PT_LEAVE_DUPLICATE",
            None,
            "Mahasiswa ini sudah punya pengajuan cuti pada semester tersebut.",
        ));
    }
    Ok(())
}

impl AcademicLeaveRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        except: Option<Uuid>,
    ) -> Result<AcademicLeaveValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        ensure_reference(
            &mut **tx,
            "periods",
            "period_id",
            auth,
            Some(self.period_id),
        )
        .await?;
        let reason = required_text(&self.reason, "reason", NOTE)?;
        only_leave_of_semester(tx, self.student_id, self.period_id, except).await?;
        Ok(AcademicLeaveValues {
            student_id: self.student_id,
            period_id: self.period_id,
            reason,
        })
    }
}

async fn list_academic_leaves(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<StudentFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    ACADEMIC_LEAVES
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_academic_leave(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    ACADEMIC_LEAVES.show(&state, &auth, id).await
}

async fn create_academic_leave(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AcademicLeaveRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ACADEMIC_LEAVES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth, None).await?;
    let row = ACADEMIC_LEAVES.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_academic_leave(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AcademicLeaveRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ACADEMIC_LEAVES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = ACADEMIC_LEAVES.lock(&mut tx, &auth, id).await?;
    require_status(&before, &["PENDING"], LEAVE_DECIDED)?;
    let values = req.checked(&mut tx, &auth, Some(id_of(&before))).await?;
    let row = ACADEMIC_LEAVES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_academic_leave(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = ACADEMIC_LEAVES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = ACADEMIC_LEAVES.lock(&mut tx, &auth, id).await?;
    require_status(&before, &["PENDING"], LEAVE_DECIDED)?;
    ACADEMIC_LEAVES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

/// Approve, reject, or open again. The student's semester follows the decision.
async fn decide_academic_leave(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AcademicLeaveDecision>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let status = one_of(
        &req.decision,
        "decision",
        &["APPROVED", "REJECTED", "PENDING"],
    )?;
    let mut tx = ACADEMIC_LEAVES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = ACADEMIC_LEAVES.lock(&mut tx, &auth, id).await?;
    let was = text_in(&before, "status").to_string();
    let reopening = status == "PENDING";
    if reopening == (was == "PENDING") {
        return Err(AppError::conflict(
            "PT_LEAVE_DECIDED",
            None,
            if reopening {
                "Pengajuan ini memang masih menunggu keputusan."
            } else {
                "Pengajuan ini sudah diputuskan. Buka kembali dulu untuk mengubahnya."
            },
        ));
    }
    let student_id = uuid_in(&before, "student_id").unwrap_or_default();
    let period_id = uuid_in(&before, "period_id").unwrap_or_default();
    if reopening {
        only_leave_of_semester(&mut tx, student_id, period_id, Some(id)).await?;
    }
    let semester = match (was.as_str(), status) {
        ("PENDING", "APPROVED") => Some(("ACTIVE", "LEAVE")),
        ("APPROVED", "PENDING") => Some(("LEAVE", "ACTIVE")),
        _ => None,
    };
    if let Some((from, to)) = semester {
        let (scope_type, scope_id) = auth.active_module_scope()?;
        sqlx::query(
            "UPDATE m_academic.pt_student_semesters SET status = $1, updated_at = NOW()
             WHERE student_id = $2 AND period_id = $3 AND status = $4
               AND scope_type = $5 AND scope_id = $6",
        )
        .bind(to)
        .bind(student_id)
        .bind(period_id)
        .bind(from)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let values = DecidedLeave {
        status,
        decided_by: (!reopening).then_some(auth.user_id),
    };
    let row = ACADEMIC_LEAVES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// Tracer study

#[derive(Debug, Deserialize)]
pub struct TracerStudyRequest {
    pub student_id: Uuid,
    pub graduation_year: i32,
    pub employment_status: String,
    pub company_name: Option<String>,
    pub months_to_job: Option<i32>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
struct TracerStudyValues {
    student_id: Uuid,
    graduation_year: i32,
    employment_status: &'static str,
    company_name: Option<String>,
    months_to_job: Option<i32>,
    note: Option<String>,
}

impl TracerStudyRequest {
    fn values(&self) -> Result<TracerStudyValues, AppError> {
        let this_year = today().year();
        if !(1950..=this_year).contains(&self.graduation_year) {
            return Err(field_error(
                "graduation_year",
                "PT_GRADUATION_YEAR_INVALID",
                format!("Tahun lulus harus 1950 sampai {this_year}."),
            ));
        }
        let employment_status = one_of(
            &self.employment_status,
            "employment_status",
            &["EMPLOYED", "SELF_EMPLOYED", "STUDYING", "SEEKING"],
        )?;
        let company_name = optional_text(self.company_name.as_deref(), "company_name", 200)?;
        if employment_status == "SEEKING" && company_name.is_some() {
            return Err(field_error(
                "company_name",
                "PT_TRACER_STILL_SEEKING",
                "Kosongkan nama instansi bila lulusan masih mencari kerja.",
            ));
        }
        if employment_status == "SEEKING" && self.months_to_job.is_some() {
            return Err(field_error(
                "months_to_job",
                "PT_TRACER_STILL_SEEKING",
                "Kosongkan masa tunggu bila lulusan masih mencari kerja.",
            ));
        }
        if self
            .months_to_job
            .is_some_and(|months| !(0..=MAX_MONTHS).contains(&months))
        {
            return Err(field_error(
                "months_to_job",
                "PT_TRACER_MONTHS_INVALID",
                format!("Masa tunggu harus 0 sampai {MAX_MONTHS} bulan."),
            ));
        }
        Ok(TracerStudyValues {
            student_id: self.student_id,
            graduation_year: self.graduation_year,
            employment_status,
            company_name,
            months_to_job: self.months_to_job,
            note: optional_text(self.note.as_deref(), "note", NOTE)?,
        })
    }

    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<TracerStudyValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        self.values()
    }
}

async fn list_tracer_studies(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<StudentFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    TRACER_STUDIES
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_tracer_study(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    TRACER_STUDIES.show(&state, &auth, id).await
}

async fn create_tracer_study(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TracerStudyRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TRACER_STUDIES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = TRACER_STUDIES.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_tracer_study(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<TracerStudyRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TRACER_STUDIES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = TRACER_STUDIES.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth).await?;
    let row = TRACER_STUDIES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_tracer_study(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let mut tx = TRACER_STUDIES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = TRACER_STUDIES.lock(&mut tx, &auth, id).await?;

    TRACER_STUDIES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graduate(status: &str, company: Option<&str>, months: Option<i32>) -> TracerStudyRequest {
        TracerStudyRequest {
            student_id: Uuid::nil(),
            graduation_year: 2024,
            employment_status: status.to_string(),
            company_name: company.map(str::to_string),
            months_to_job: months,
            note: None,
        }
    }

    #[test]
    fn someone_still_looking_has_no_company_and_no_waiting_time() {
        assert!(graduate("SEEKING", None, None).values().is_ok());
        assert!(graduate("SEEKING", Some("PT Maju"), None).values().is_err());
        assert!(graduate("SEEKING", None, Some(3)).values().is_err());
        assert!(
            graduate("EMPLOYED", Some("PT Maju"), Some(3))
                .values()
                .is_ok()
        );
        assert!(graduate("EMPLOYED", None, Some(-1)).values().is_err());
    }

    #[test]
    fn a_graduate_has_already_graduated() {
        let mut later = graduate("EMPLOYED", None, None);
        later.graduation_year = today().year() + 1;
        assert!(later.values().is_err());
    }
}

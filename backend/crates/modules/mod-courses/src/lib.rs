//! ACT-23: Courses / LKP module (`mod-courses`).
//! Serves course programs, competency units, batches, participants, sessions,
//! K/BK assessments, certificates, job placement, and instructor evaluations.

pub mod sessions;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::NaiveDate;
use edutren_core::refs::{ensure_in_use, ensure_matches, ensure_reference};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    ports::{NewBill, bill_port},
    state::AppState,
};
use edutren_shared::numbering::{PatternContext, next_number};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct ProgramRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub duration_hours: i32,
    pub fee_minor: i64,
    pub description: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateProgramRequest {
    pub code: String,
    pub name: String,
    pub duration_hours: Option<i32>,
    pub fee_minor: Option<i64>,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BatchRow {
    pub id: Uuid,
    pub program_id: Uuid,
    pub name: String,
    pub instructor_employee_id: Option<Uuid>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub quota: i32,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateBatchRequest {
    pub program_id: Uuid,
    pub name: String,
    pub instructor_employee_id: Option<Uuid>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub quota: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EnrollmentRow {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub student_id: Uuid,
    pub enrolled_on: Option<NaiveDate>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateEnrollmentRequest {
    pub batch_id: Uuid,
    pub student_id: Uuid,
    pub enrolled_on: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CertificateRow {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub certificate_number: String,
    pub issued_on: NaiveDate,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct IssueCertificateRequest {
    pub enrollment_id: Uuid,
    /// Left empty, the next number in the certificate format of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
    pub certificate_number: String,
    pub issued_on: NaiveDate,
}

pub fn valid_competency_result(score: f64, min_score: f64) -> &'static str {
    if score >= min_score { "K" } else { "BK" }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(sessions::router())
        .route("/programs", get(list_programs).post(create_program))
        .route("/programs/{id}", axum::routing::delete(delete_program))
        .route("/batches", get(list_batches).post(create_batch))
        .route(
            "/enrollments",
            get(list_enrollments).post(create_enrollment),
        )
        .route(
            "/certificates",
            get(list_certificates).post(issue_certificate),
        )
        .route(
            "/assessments",
            get(list_assessments).post(record_assessment),
        )
}

/// Participant portal route: own/children's competency assessment results.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/assessments", get(portal_assessments))
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssessmentRow {
    pub id: Uuid,
    pub enrollment_id: Uuid,
    pub unit_id: Uuid,
    pub score: f64,
    pub result: String,
    pub assessed_on: Option<NaiveDate>,
}

const ASSESSMENT_SELECT: &str = "SELECT a.id, a.enrollment_id, a.unit_id, a.score::float8 AS score,
        a.result, a.assessed_on FROM m_courses.crs_assessments a";

async fn list_assessments(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<AssessmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // NULLS LAST in DESC order: the cursor accounts for rows with a NULL assessed_on.
    let sql = format!(
        "{ASSESSMENT_SELECT} WHERE a.scope_type = $1 AND a.scope_id = $2
           AND ($3::uuid IS NULL OR EXISTS (
                 SELECT 1 FROM m_courses.crs_assessments cur WHERE cur.id = $3 AND (
                   (cur.assessed_on IS NULL AND a.assessed_on IS NULL AND a.id < cur.id)
                   OR (cur.assessed_on IS NOT NULL AND (a.assessed_on IS NULL
                         OR a.assessed_on < cur.assessed_on
                         OR (a.assessed_on = cur.assessed_on AND a.id < cur.id))))))
         ORDER BY a.assessed_on DESC NULLS LAST, a.id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, AssessmentRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

async fn portal_assessments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    // NULLS LAST in DESC order: the cursor accounts for rows with a NULL assessed_on.
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            "SELECT jsonb_build_object(
                        'id', a.id, 'enrollment_id', a.enrollment_id, 'unit_id', a.unit_id,
                        'score', a.score::float8, 'result', a.result,
                        'assessed_on', a.assessed_on, 'student_id', e.student_id,
                        'unit_name', u.title, 'min_score', u.min_score) AS row
             FROM m_courses.crs_assessments a
             JOIN m_courses.crs_enrollments e ON e.id = a.enrollment_id
             JOIN m_courses.crs_competency_units u ON u.id = a.unit_id
             WHERE a.scope_type = $1 AND a.scope_id = $2
               AND {}
               AND ($4::uuid IS NULL OR EXISTS (
                     SELECT 1 FROM m_courses.crs_assessments cur WHERE cur.id = $4 AND (
                       (cur.assessed_on IS NULL AND a.assessed_on IS NULL AND a.id < cur.id)
                       OR (cur.assessed_on IS NOT NULL AND (a.assessed_on IS NULL
                             OR a.assessed_on < cur.assessed_on
                             OR (a.assessed_on = cur.assessed_on AND a.id < cur.id))))))
             ORDER BY a.assessed_on DESC NULLS LAST, a.id DESC LIMIT $5",
            edutren_core::portal_self::owned_person("e")
        ),
        &page,
    )
    .await
}

async fn list_programs(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ProgramRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, ProgramRow>(
        "SELECT id, code, name, duration_hours, fee_minor, description, status
         FROM m_courses.crs_programs
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_program(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateProgramRequest>,
) -> Result<Json<ApiResponse<ProgramRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let fee = req.fee_minor.unwrap_or(0);
    if fee < 0 {
        return Err(AppError::bad_request(
            "INVALID_FEE",
            "Biaya program tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ProgramRow>(
        "INSERT INTO m_courses.crs_programs
            (id, scope_type, scope_id, code, name, duration_hours, fee_minor, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, code, name, duration_hours, fee_minor, description, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.duration_hours.unwrap_or(0))
    .bind(fee)
    .bind(req.description.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_program(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Programs that still have batches are rejected with a business error, not an FK error (500).
    let batches: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM m_courses.crs_batches
         WHERE program_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if batches > 0 {
        return Err(AppError::conflict(
            "COURSE_PROGRAM_HAS_BATCHES",
            None,
            "Program masih memiliki batch. Hapus atau pindahkan batch terlebih dahulu.",
        ));
    }
    let deleted = sqlx::query(
        "DELETE FROM m_courses.crs_programs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if deleted == 0 {
        return Err(AppError::not_found(
            "COURSE_PROGRAM_NOT_FOUND",
            "Program tidak ditemukan pada ruang kerja ini.",
        ));
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "ok": true }))))
}

async fn list_batches(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<BatchRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, BatchRow>(
        "SELECT id, program_id, name, instructor_employee_id, starts_on, ends_on, quota, status
         FROM m_courses.crs_batches
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY starts_on DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_batch(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBatchRequest>,
) -> Result<Json<ApiResponse<BatchRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.ends_on < req.starts_on {
        return Err(AppError::bad_request(
            "INVALID_DATE_RANGE",
            "Tanggal selesai harus setelah atau sama dengan tanggal mulai.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_courses.crs_programs",
        "program_id",
        &auth,
        Some(req.program_id),
    )
    .await?;
    ensure_in_use(
        &mut *tx,
        "m_courses.crs_programs",
        "program_id",
        Some(req.program_id),
        &["INACTIVE"],
        "Program ini nonaktif. Aktifkan dulu programnya atau pilih program lain.",
    )
    .await?;
    ensure_reference(
        &mut *tx,
        "employees",
        "instructor_employee_id",
        &auth,
        req.instructor_employee_id,
    )
    .await?;
    let row = sqlx::query_as::<_, BatchRow>(
        "INSERT INTO m_courses.crs_batches
            (id, scope_type, scope_id, program_id, name, instructor_employee_id, starts_on, ends_on, quota)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id, program_id, name, instructor_employee_id, starts_on, ends_on, quota, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.program_id)
    .bind(req.name.trim())
    .bind(req.instructor_employee_id)
    .bind(req.starts_on)
    .bind(req.ends_on)
    .bind(req.quota.unwrap_or(20))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_enrollments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<EnrollmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, EnrollmentRow>(
        "SELECT id, batch_id, student_id, enrolled_on, status
         FROM m_courses.crs_enrollments
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_courses.crs_enrollments WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn create_enrollment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateEnrollmentRequest>,
) -> Result<Json<ApiResponse<EnrollmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "students",
        "student_id",
        &auth,
        Some(req.student_id),
    )
    .await?;
    // Lock the batch so two registrations cannot take the last seat together.
    let (quota, course, fee_minor): (i64, String, i64) = sqlx::query_as(
        "SELECT b.quota::bigint, p.name || ' (' || b.name || ')', p.fee_minor
         FROM m_courses.crs_batches b JOIN m_courses.crs_programs p ON p.id = b.program_id
         WHERE b.id = $1 AND b.scope_type = $2 AND b.scope_id = $3 FOR UPDATE OF b",
    )
    .bind(req.batch_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Batch kursus tidak ditemukan."))?;
    ensure_in_use(
        &mut *tx,
        "m_courses.crs_batches",
        "batch_id",
        Some(req.batch_id),
        &["DRAFT", "COMPLETED", "CANCELLED"],
        "Batch ini tidak sedang menerima peserta. Buka dulu lewat Ubah status.",
    )
    .await?;
    let taken: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_courses.crs_enrollments
         WHERE batch_id = $1 AND status <> 'DROPPED'",
    )
    .bind(req.batch_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken >= quota {
        return Err(AppError::conflict(
            "BATCH_FULL",
            None,
            format!("Batch ini hanya menerima {quota} peserta."),
        ));
    }
    let row = sqlx::query_as::<_, EnrollmentRow>(
        "INSERT INTO m_courses.crs_enrollments (id, scope_type, scope_id, batch_id, student_id, enrolled_on)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, batch_id, student_id, enrolled_on, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.batch_id)
    .bind(req.student_id)
    .bind(req.enrolled_on)
    .fetch_one(&mut *tx)
    .await?;
    // The fee of the program becomes a bill of the participant.
    if fee_minor > 0
        && state
            .modules
            .enabled_ids(scope_type, scope_id)
            .await?
            .contains("invoicing")
    {
        let title: String = format!("Biaya kursus {course}").chars().take(160).collect();
        bill_port()?
            .issue_bill(
                &mut tx,
                &auth,
                NewBill {
                    student_id: req.student_id,
                    title: &title,
                    amount_minor: fee_minor,
                },
            )
            .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct RecordAssessmentRequest {
    pub enrollment_id: Uuid,
    pub unit_id: Uuid,
    pub score: f64,
    pub assessed_on: Option<NaiveDate>,
}

async fn record_assessment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<RecordAssessmentRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_courses.crs_enrollments",
        "enrollment_id",
        &auth,
        Some(req.enrollment_id),
    )
    .await?;
    let program_id: Uuid = sqlx::query_scalar(
        "SELECT b.program_id FROM m_courses.crs_enrollments e
         JOIN m_courses.crs_batches b ON b.id = e.batch_id
         WHERE e.id = $1 AND e.scope_type = $2 AND e.scope_id = $3",
    )
    .bind(req.enrollment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    ensure_matches(
        &mut *tx,
        "m_courses.crs_competency_units",
        "unit_id",
        Some(req.unit_id),
        "program_id",
        Some(program_id),
    )
    .await?;
    let min_score: f64 = sqlx::query(
        "SELECT min_score::float8 AS min_score FROM m_courses.crs_competency_units
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.unit_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("NOT_FOUND", "Unit kompetensi tidak ditemukan."))?
    .get("min_score");
    let result = valid_competency_result(req.score, min_score);
    // An assessment of the same unit is replaced, and then keeps its own id.
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO m_courses.crs_assessments
            (id, scope_type, scope_id, enrollment_id, unit_id, score, result, assessed_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (enrollment_id, unit_id) DO UPDATE SET
            score = EXCLUDED.score,
            result = EXCLUDED.result,
            assessed_on = EXCLUDED.assessed_on,
            updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.enrollment_id)
    .bind(req.unit_id)
    .bind(req.score)
    .bind(result)
    .bind(req.assessed_on)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "id": id,
        "result": result,
        "score": req.score
    }))))
}

async fn list_certificates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CertificateRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CertificateRow>(
        "SELECT id, enrollment_id, certificate_number, issued_on, status
         FROM m_courses.crs_certificates
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (issued_on, id) < (SELECT issued_on, id FROM m_courses.crs_certificates WHERE id = $3))
        ORDER BY issued_on DESC, id DESC LIMIT $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// The next certificate number that nobody typed by hand before.
async fn free_certificate_number(
    tx: &mut Transaction<'_, Postgres>,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
) -> Result<String, AppError> {
    loop {
        let number = next_number(
            tx,
            scope_id,
            foundation_id,
            "CERTIFICATE",
            &PatternContext::default(),
        )
        .await?;
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_courses.crs_certificates
             WHERE scope_id = $1 AND certificate_number = $2)",
        )
        .bind(scope_id)
        .bind(&number)
        .fetch_one(&mut **tx)
        .await?;
        if !taken {
            return Ok(number);
        }
    }
}

async fn issue_certificate(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<IssueCertificateRequest>,
) -> Result<Json<ApiResponse<CertificateRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let qr_token = format!("CRS-{id}");
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "m_courses.crs_enrollments",
        "enrollment_id",
        &auth,
        Some(req.enrollment_id),
    )
    .await?;
    ensure_in_use(
        &mut *tx,
        "m_courses.crs_enrollments",
        "enrollment_id",
        Some(req.enrollment_id),
        &["DROPPED"],
        "Peserta ini sudah berhenti, jadi sertifikat tidak bisa diterbitkan.",
    )
    .await?;
    let certificate_number = match req.certificate_number.trim() {
        "" => free_certificate_number(&mut tx, scope_id, auth.foundation_id).await?,
        typed => typed.to_string(),
    };
    let row = sqlx::query_as::<_, CertificateRow>(
        "INSERT INTO m_courses.crs_certificates
            (id, scope_type, scope_id, enrollment_id, certificate_number, issued_on, qr_token)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, enrollment_id, certificate_number, issued_on, status",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.enrollment_id)
    .bind(&certificate_number)
    .bind(req.issued_on)
    .bind(&qr_token)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competency_result_respects_threshold() {
        assert_eq!(valid_competency_result(70.0, 70.0), "K");
        assert_eq!(valid_competency_result(69.9, 70.0), "BK");
    }
}

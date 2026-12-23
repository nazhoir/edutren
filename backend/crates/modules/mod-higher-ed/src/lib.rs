// Higher Education SIAKAD mode (FR-EDU-01 PT): faculties/study programs/specializations, KRS,
// BAP, MBKM/RPL conversion, final projects, yudisium, and KKN.
pub mod records;
pub mod siakad;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, in_scope, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

/// Read port: semester rows of a student/person in that workspace, so
/// `mod-academic` does not read `pt_student_semesters` directly.
pub async fn portal_semester_rows<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    person_id: Uuid,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Value>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT to_jsonb(t) AS row
         FROM m_academic.pt_student_semesters t
         WHERE t.scope_type = $1 AND t.scope_id = $2
           AND (t.person_id = $3
                OR t.person_id IN (
                    SELECT student_person_id FROM core_guardianships
                    WHERE guardian_person_id = $3))
           AND ($4::uuid IS NULL OR (t.semester_no, t.id) < (
                SELECT semester_no, id FROM m_academic.pt_student_semesters WHERE id = $4))
         ORDER BY t.semester_no DESC, t.id DESC LIMIT $5",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(person_id)
    .bind(cursor)
    .bind(limit + 1)
    .fetch_all(executor)
    .await?)
}

/// Read port: KRS rows of a list of students in that workspace, so
/// `mod-academic` does not read `pt_krs_entries` directly.
pub async fn portal_krs_rows<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    student_ids: &[Uuid],
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Value>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT to_jsonb(k) AS row
         FROM m_academic.pt_krs_entries k
         WHERE k.scope_type = $1 AND k.scope_id = $2
           AND k.student_id = ANY($3)
           AND ($4::uuid IS NULL OR (k.semester, k.id) < (
                SELECT semester, id FROM m_academic.pt_krs_entries WHERE id = $4))
         ORDER BY k.semester DESC, k.id DESC LIMIT $5",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(student_ids)
    .bind(cursor)
    .bind(limit + 1)
    .fetch_all(executor)
    .await?)
}

/// Read port: the title and owner (student_id) of a final project in that
/// workspace; `None` when it does not exist. Other modules do not read `pt_theses`.
pub async fn thesis_source<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    thesis_id: Uuid,
) -> Result<Option<(String, Uuid)>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT title, student_id FROM m_academic.pt_theses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(thesis_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(siakad::router())
        .merge(records::router())
        .route("/faculties", get(list_faculties).post(create_faculty))
        .route("/student-semesters", get(list_student_semesters))
        .route("/grades", get(list_grades))
        .route("/study-programs", get(list_programs).post(create_program))
        .route(
            "/concentrations",
            get(list_concentrations).post(create_concentration),
        )
        .route("/krs", get(list_krs).post(create_krs))
        .route("/krs/{id}/status", post(set_krs_status))
        .route("/bap", get(list_bap).post(create_bap))
        .route("/mbkm", get(list_mbkm).post(create_mbkm))
        .route("/mbkm/{id}/status", post(set_mbkm_status))
        .route("/theses", get(list_theses).post(create_thesis))
        .route("/theses/{id}/stage", post(set_thesis_stage))
        .route("/yudisium", get(list_yudisium).post(create_yudisium))
        .route("/kkn/batches", get(list_batches).post(create_batch))
        .route("/kkn/groups", get(list_groups).post(create_group))
        .route("/kkn/logs", get(list_kkn_logs).post(create_kkn_log))
}

fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

async fn require(
    state: &AppState,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
    code: &'static str,
    message: &'static str,
) -> Result<(), AppError> {
    if in_scope(&state.pool, table, id, scope_type, scope_id).await? {
        return Ok(());
    }
    Err(AppError::not_found(code, message))
}

#[derive(Debug, Deserialize)]
pub struct CreateFacultyRequest {
    pub name: String,
    pub code: String,
    pub dean_employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct FacultyRow {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub dean_employee_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_faculties(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<FacultyRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, FacultyRow>(
        r#"
        SELECT id, name, code, dean_employee_id, created_at
        FROM m_academic.pt_faculties
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_academic.pt_faculties WHERE id = $3))
        ORDER BY name, id LIMIT $4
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

pub async fn create_faculty(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateFacultyRequest>,
) -> Result<Json<ApiResponse<FacultyRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 160).ok_or_else(|| {
        invalid(
            "name",
            "PT_NAME_INVALID",
            Some("FR-EDU-01"),
            "Nama fakultas wajib diisi, maksimal 160 karakter.",
            &req.name,
        )
    })?;
    let code = clean_text(&req.code, 20)
        .map(|code| code.to_ascii_uppercase())
        .ok_or_else(|| {
            invalid(
                "code",
                "PT_CODE_INVALID",
                Some("FR-EDU-01"),
                "Kode fakultas wajib diisi, maksimal 20 karakter.",
                &req.code,
            )
        })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(dean) = req.dean_employee_id {
        require(
            &state,
            "m_employees.mod_employees",
            dean,
            scope_type.as_str(),
            scope_id,
            "PT_DEAN_NOT_FOUND",
            "Dekan tidak ditemukan pada ruang kerja ini.",
        )
        .await?;
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_faculties (id, scope_type, scope_id, name, code, dean_employee_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, code) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(&code)
    .bind(req.dean_employee_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_FACULTY_DUPLICATE",
            Some("FR-EDU-01"),
            "Kode fakultas sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, FacultyRow>(
        "SELECT id, name, code, dean_employee_id, created_at FROM m_academic.pt_faculties WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateProgramRequest {
    pub faculty_id: Uuid,
    pub name: String,
    pub code: String,
    pub level: String,
    pub accreditation: Option<String>,
    pub head_employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProgramRow {
    pub id: Uuid,
    pub faculty_id: Uuid,
    pub name: String,
    pub code: String,
    pub level: String,
    pub accreditation: Option<String>,
    pub head_employee_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct FacultyQuery {
    pub faculty_id: Option<Uuid>,
}

pub async fn list_programs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<FacultyQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ProgramRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ProgramRow>(
        r#"
        SELECT id, faculty_id, name, code, level, accreditation, head_employee_id, created_at
        FROM m_academic.pt_study_programs
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR faculty_id = $3)
        AND ($4::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_academic.pt_study_programs WHERE id = $4))
        ORDER BY name, id LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.faculty_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_program(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateProgramRequest>,
) -> Result<Json<ApiResponse<ProgramRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 160).ok_or_else(|| {
        invalid(
            "name",
            "PT_NAME_INVALID",
            Some("FR-EDU-01"),
            "Nama prodi wajib diisi, maksimal 160 karakter.",
            &req.name,
        )
    })?;
    let code = clean_text(&req.code, 20)
        .map(|code| code.to_ascii_uppercase())
        .ok_or_else(|| {
            invalid(
                "code",
                "PT_CODE_INVALID",
                Some("FR-EDU-01"),
                "Kode prodi wajib diisi, maksimal 20 karakter.",
                &req.code,
            )
        })?;
    let level = allowed(
        &req.level,
        &["D3", "D4", "S1", "PROFESI", "S2", "S3", "MAHAD_ALY"],
        "level",
        "PT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_academic.pt_faculties",
        req.faculty_id,
        scope_type.as_str(),
        scope_id,
        "PT_FACULTY_NOT_FOUND",
        "Fakultas tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    if let Some(head) = req.head_employee_id {
        require(
            &state,
            "m_employees.mod_employees",
            head,
            scope_type.as_str(),
            scope_id,
            "PT_HEAD_NOT_FOUND",
            "Ketua prodi tidak ditemukan pada ruang kerja ini.",
        )
        .await?;
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_study_programs
            (id, scope_type, scope_id, faculty_id, name, code, level, accreditation, head_employee_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (scope_id, code) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.faculty_id)
    .bind(&name)
    .bind(&code)
    .bind(level)
    .bind(optional_text(req.accreditation.as_deref()))
    .bind(req.head_employee_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_PROGRAM_DUPLICATE",
            Some("FR-EDU-01"),
            "Kode prodi sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, ProgramRow>(
        r#"
        SELECT id, faculty_id, name, code, level, accreditation, head_employee_id, created_at
        FROM m_academic.pt_study_programs WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateConcentrationRequest {
    pub study_program_id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ConcentrationRow {
    pub id: Uuid,
    pub study_program_id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ProgramQuery {
    pub study_program_id: Option<Uuid>,
}

pub async fn list_concentrations(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ProgramQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ConcentrationRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ConcentrationRow>(
        r#"
        SELECT id, study_program_id, name, created_at
        FROM m_academic.pt_concentrations
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR study_program_id = $3)
        AND ($4::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_academic.pt_concentrations WHERE id = $4))
        ORDER BY name, id LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.study_program_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_concentration(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateConcentrationRequest>,
) -> Result<Json<ApiResponse<ConcentrationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 160).ok_or_else(|| {
        invalid(
            "name",
            "PT_NAME_INVALID",
            Some("FR-EDU-01"),
            "Nama peminatan wajib diisi, maksimal 160 karakter.",
            &req.name,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_academic.pt_study_programs",
        req.study_program_id,
        scope_type.as_str(),
        scope_id,
        "PT_PROGRAM_NOT_FOUND",
        "Prodi tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_concentrations (id, scope_type, scope_id, study_program_id, name)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (study_program_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.study_program_id)
    .bind(&name)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_CONCENTRATION_DUPLICATE",
            Some("FR-EDU-01"),
            "Peminatan itu sudah ada pada prodi ini.",
        ));
    }
    let row = sqlx::query_as::<_, ConcentrationRow>(
        "SELECT id, study_program_id, name, created_at FROM m_academic.pt_concentrations WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateKrsRequest {
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub period_id: Uuid,
    pub semester: i16,
    pub total_sks: i16,
}

#[derive(Debug, Serialize, FromRow)]
pub struct KrsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub period_id: Uuid,
    pub semester: i16,
    pub total_sks: i16,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const KRS_COLUMNS: &str =
    "id, student_id, study_program_id, period_id, semester, total_sks, status, created_at";

#[derive(Debug, Serialize, FromRow)]
pub struct StudentSemesterRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub period_id: Uuid,
    pub semester_no: i16,
    pub ips: f64,
    pub ipk: f64,
    pub credits_taken: i16,
    pub credits_total: i16,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// Student KHS & semester status in the active workspace.
pub async fn list_student_semesters(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<StudentSemesterRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, StudentSemesterRow>(
        r#"
        SELECT id, student_id, period_id, semester_no, ips::float8 AS ips, ipk::float8 AS ipk,
               credits_taken, credits_total, status, created_at
        FROM m_academic.pt_student_semesters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (semester_no, id) < (SELECT semester_no, id FROM m_academic.pt_student_semesters WHERE id = $3))
        ORDER BY semester_no DESC, id DESC LIMIT $4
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

#[derive(Debug, Serialize, FromRow)]
pub struct GradeRow {
    pub id: Uuid,
    pub krs_item_id: Uuid,
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub numeric_score: Option<f64>,
    pub letter_grade: Option<String>,
    pub grade_point: Option<f64>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// Course grades in the active workspace.
pub async fn list_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GradeRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GradeRow>(
        r#"
        SELECT id, krs_item_id, student_id, course_id, numeric_score::float8 AS numeric_score,
               letter_grade, grade_point::float8 AS grade_point, status, created_at
        FROM m_academic.pt_grades
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.pt_grades WHERE id = $3))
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

#[derive(Debug, Deserialize)]
pub struct KrsQuery {
    pub student_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
}

pub async fn list_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<KrsQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<KrsRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {KRS_COLUMNS} FROM m_academic.pt_krs_entries
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR student_id = $3)
           AND ($4::uuid IS NULL OR period_id = $4)
         AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.pt_krs_entries WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6"
    );
    let rows = sqlx::query_as::<_, KrsRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.student_id)
        .bind(query.period_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateKrsRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1..=14).contains(&req.semester) || !(1..=30).contains(&req.total_sks) {
        return Err(invalid(
            "semester",
            "PT_KRS_INVALID",
            Some("FR-EDU-01"),
            "Semester 1-14 dan total SKS 1-30.",
            "krs",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_students.mod_students",
        req.student_id,
        scope_type.as_str(),
        scope_id,
        "PT_STUDENT_NOT_FOUND",
        "Mahasiswa tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    require(
        &state,
        "m_academic.pt_study_programs",
        req.study_program_id,
        scope_type.as_str(),
        scope_id,
        "PT_PROGRAM_NOT_FOUND",
        "Prodi tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    // The semester may be the foundation's, shared by its institutions (K-61).
    if !edutren_core::refs::reference_in_scope(
        &state.pool,
        "periods",
        scope_type,
        scope_id,
        auth.foundation_id,
        req.period_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "PT_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_krs_entries
            (id, scope_type, scope_id, student_id, study_program_id, period_id, semester, total_sks)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (student_id, period_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.study_program_id)
    .bind(req.period_id)
    .bind(req.semester)
    .bind(req.total_sks)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_KRS_DUPLICATE",
            Some("FR-EDU-01"),
            "KRS mahasiswa untuk periode itu sudah ada.",
        ));
    }
    let sql = format!(
        "SELECT {KRS_COLUMNS} FROM m_academic.pt_krs_entries WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, KrsRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_krs_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<KrsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "SUBMITTED", "APPROVED", "REJECTED"],
        "status",
        "PT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_academic.pt_krs_entries SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "PT_KRS_NOT_FOUND",
            "KRS tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {KRS_COLUMNS} FROM m_academic.pt_krs_entries WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, KrsRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateBapRequest {
    pub schedule_id: Uuid,
    pub held_on: String,
    pub topic: String,
    pub attendance_summary: Option<Value>,
    pub signed_document_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BapRow {
    pub id: Uuid,
    pub schedule_id: Uuid,
    pub held_on: NaiveDate,
    pub topic: String,
    pub attendance_summary: Value,
    pub signed_document_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct ScheduleQuery {
    pub schedule_id: Option<Uuid>,
}

pub async fn list_bap(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ScheduleQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BapRow>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, BapRow>(
        r#"
        SELECT id, schedule_id, held_on, topic, attendance_summary, signed_document_key, created_at
        FROM m_academic.pt_bap_logs
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR schedule_id = $3)
        AND ($4::uuid IS NULL OR (held_on, id) < (SELECT held_on, id FROM m_academic.pt_bap_logs WHERE id = $4))
        ORDER BY held_on DESC, id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.schedule_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_bap(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBapRequest>,
) -> Result<Json<ApiResponse<BapRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let held_on = parse_date(&req.held_on, "held_on", "PT_DATE_INVALID", None)?;
    let topic = clean_text(&req.topic, 300).ok_or_else(|| {
        invalid(
            "topic",
            "PT_TOPIC_INVALID",
            Some("FR-EDU-01"),
            "Topik perkuliahan wajib diisi, maksimal 300 karakter.",
            &req.topic,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_academic.edu_schedules",
        req.schedule_id,
        scope_type.as_str(),
        scope_id,
        "PT_SCHEDULE_NOT_FOUND",
        "Jadwal tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_bap_logs
            (id, scope_type, scope_id, schedule_id, held_on, topic,
             attendance_summary, signed_document_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (schedule_id, held_on) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.schedule_id)
    .bind(held_on)
    .bind(&topic)
    .bind(
        req.attendance_summary
            .unwrap_or_else(|| serde_json::json!({})),
    )
    .bind(optional_text(req.signed_document_key.as_deref()))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_BAP_DUPLICATE",
            Some("FR-EDU-01"),
            "BAP untuk jadwal dan tanggal itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, BapRow>(
        r#"
        SELECT id, schedule_id, held_on, topic, attendance_summary, signed_document_key, created_at
        FROM m_academic.pt_bap_logs WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateMbkmRequest {
    pub student_id: Uuid,
    pub activity: String,
    pub sks: i16,
    pub evidence_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MbkmRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub activity: String,
    pub sks: i16,
    pub evidence_key: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const MBKM_COLUMNS: &str = "id, student_id, activity, sks, evidence_key, status, created_at";

#[derive(Debug, Deserialize)]
pub struct StudentQuery {
    pub student_id: Option<Uuid>,
}

pub async fn list_mbkm(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<StudentQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<MbkmRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {MBKM_COLUMNS} FROM m_academic.pt_mbkm_rpl_conversions
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR student_id = $3)
         AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.pt_mbkm_rpl_conversions WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, MbkmRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.student_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_mbkm(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateMbkmRequest>,
) -> Result<Json<ApiResponse<MbkmRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let activity = clean_text(&req.activity, 200).ok_or_else(|| {
        invalid(
            "activity",
            "PT_ACTIVITY_INVALID",
            Some("FR-EDU-01"),
            "Aktivitas MBKM/RPL wajib diisi, maksimal 200 karakter.",
            &req.activity,
        )
    })?;
    if !(1..=30).contains(&req.sks) {
        return Err(invalid(
            "sks",
            "PT_SKS_INVALID",
            Some("FR-EDU-01"),
            "SKS konversi harus 1-30.",
            &req.sks.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_students.mod_students",
        req.student_id,
        scope_type.as_str(),
        scope_id,
        "PT_STUDENT_NOT_FOUND",
        "Mahasiswa tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_academic.pt_mbkm_rpl_conversions
            (id, scope_type, scope_id, student_id, activity, sks, evidence_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&activity)
    .bind(req.sks)
    .bind(optional_text(req.evidence_key.as_deref()))
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {MBKM_COLUMNS} FROM m_academic.pt_mbkm_rpl_conversions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, MbkmRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_mbkm_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<MbkmRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["PROPOSED", "APPROVED", "REJECTED"],
        "status",
        "PT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if status == "APPROVED" {
        let evidence: Option<String> = sqlx::query_scalar(
            "SELECT evidence_key FROM m_academic.pt_mbkm_rpl_conversions
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .flatten();
        if evidence.is_none() {
            return Err(AppError::conflict(
                "PT_EVIDENCE_REQUIRED",
                Some("FR-EDU-01"),
                "Bukti konversi wajib diunggah sebelum APPROVED.",
            ));
        }
    }
    let updated = sqlx::query(
        "UPDATE m_academic.pt_mbkm_rpl_conversions SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "PT_MBKM_NOT_FOUND",
            "Konversi MBKM tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {MBKM_COLUMNS} FROM m_academic.pt_mbkm_rpl_conversions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, MbkmRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateThesisRequest {
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub title: String,
    pub advisor_employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ThesisRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub study_program_id: Uuid,
    pub title: String,
    pub advisor_employee_id: Option<Uuid>,
    pub stage: String,
    pub decided_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

const THESIS_COLUMNS: &str =
    "id, student_id, study_program_id, title, advisor_employee_id, stage, decided_on, created_at";

pub async fn list_theses(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ThesisRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {THESIS_COLUMNS} FROM m_academic.pt_theses
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.pt_theses WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, ThesisRow>(&sql)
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

pub async fn create_thesis(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateThesisRequest>,
) -> Result<Json<ApiResponse<ThesisRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "PT_TITLE_INVALID",
            Some("FR-EDU-01"),
            "Judul tugas akhir wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_students.mod_students",
        req.student_id,
        scope_type.as_str(),
        scope_id,
        "PT_STUDENT_NOT_FOUND",
        "Mahasiswa tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    require(
        &state,
        "m_academic.pt_study_programs",
        req.study_program_id,
        scope_type.as_str(),
        scope_id,
        "PT_PROGRAM_NOT_FOUND",
        "Prodi tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    if let Some(advisor) = req.advisor_employee_id {
        require(
            &state,
            "m_employees.mod_employees",
            advisor,
            scope_type.as_str(),
            scope_id,
            "PT_ADVISOR_NOT_FOUND",
            "Pembimbing tidak ditemukan pada ruang kerja ini.",
        )
        .await?;
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_theses
            (id, scope_type, scope_id, student_id, study_program_id, title, advisor_employee_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.study_program_id)
    .bind(&title)
    .bind(req.advisor_employee_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_THESIS_DUPLICATE",
            Some("FR-EDU-01"),
            "Mahasiswa itu sudah punya tugas akhir.",
        ));
    }
    let sql = format!(
        "SELECT {THESIS_COLUMNS} FROM m_academic.pt_theses WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ThesisRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_thesis_stage(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<ThesisRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let stage = allowed(
        &req.status,
        &["PROPOSAL", "SEMINAR", "DEFENSE", "REVISION", "GRADUATED"],
        "status",
        "PT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let decided_on = (stage == "GRADUATED").then(|| Utc::now().date_naive());
    let updated = sqlx::query(
        "UPDATE m_academic.pt_theses SET stage = $1, decided_on = COALESCE($2, decided_on)
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(stage)
    .bind(decided_on)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "PT_THESIS_NOT_FOUND",
            "Tugas akhir tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {THESIS_COLUMNS} FROM m_academic.pt_theses WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ThesisRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateYudisiumRequest {
    pub student_id: Uuid,
    pub gpa: f64,
    pub graduated_on: String,
    pub ijazah_no: Option<String>,
    /// Diploma supplement (SKPI) parts, by name.
    pub skpi: Option<Value>,
    pub ceremony_id: Option<Uuid>,
    pub predicate: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct YudisiumRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub thesis_id: Option<Uuid>,
    pub gpa: f64,
    pub graduated_on: NaiveDate,
    pub ijazah_no: Option<String>,
    pub skpi: Value,
    pub created_at: DateTime<Utc>,
    pub ceremony_id: Option<Uuid>,
    pub predicate: Option<String>,
}

const YUDISIUM_COLUMNS: &str = "id, student_id, thesis_id, gpa::float8 AS gpa, graduated_on, ijazah_no, skpi, created_at, ceremony_id, predicate";

pub async fn list_yudisium(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<YudisiumRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {YUDISIUM_COLUMNS} FROM m_academic.pt_yudisium_graduations
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (graduated_on, id) < (SELECT graduated_on, id FROM m_academic.pt_yudisium_graduations WHERE id = $3))
        ORDER BY graduated_on DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, YudisiumRow>(&sql)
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

pub async fn create_yudisium(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateYudisiumRequest>,
) -> Result<Json<ApiResponse<YudisiumRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !req.gpa.is_finite() || !(0.0..=4.0).contains(&req.gpa) {
        return Err(invalid(
            "gpa",
            "PT_GPA_INVALID",
            Some("FR-EDU-01"),
            "IPK harus 0-4.",
            &req.gpa.to_string(),
        ));
    }
    let graduated_on = parse_date(&req.graduated_on, "graduated_on", "PT_DATE_INVALID", None)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_students.mod_students",
        req.student_id,
        scope_type.as_str(),
        scope_id,
        "PT_STUDENT_NOT_FOUND",
        "Mahasiswa tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    let thesis: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, stage FROM m_academic.pt_theses
         WHERE student_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((thesis_id, stage)) = thesis else {
        return Err(AppError::conflict(
            "PT_THESIS_REQUIRED",
            Some("FR-EDU-01"),
            "Yudisium memerlukan tugas akhir yang sudah lulus.",
        ));
    };
    if stage != "GRADUATED" {
        return Err(AppError::conflict(
            "PT_THESIS_NOT_GRADUATED",
            Some("FR-EDU-01"),
            "Tugas akhir mahasiswa ini belum lulus. Pindahkan tahapnya ke Lulus, lalu ulangi yudisium.",
        ));
    }
    let id = Uuid::now_v7();
    // The grade and the date stay in their own columns only: a copy in here goes stale.
    let skpi = match req.skpi {
        None => serde_json::json!({}),
        Some(parts @ Value::Object(_)) => parts,
        Some(other) => {
            return Err(invalid(
                "skpi",
                "PT_SKPI_INVALID",
                Some("FR-EDU-01"),
                "SKPI harus berisi bagian bernama.",
                &other.to_string(),
            ));
        }
    };
    ensure_reference(
        &state.pool,
        "m_academic.pt_ceremonies",
        "ceremony_id",
        &auth,
        req.ceremony_id,
    )
    .await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_yudisium_graduations
            (id, scope_type, scope_id, student_id, thesis_id, gpa, graduated_on, ijazah_no, skpi, ceremony_id, predicate)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7, $8, $9, $10, $11)
        ON CONFLICT (student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(thesis_id)
    .bind(req.gpa.to_string())
    .bind(graduated_on)
    .bind(optional_text(req.ijazah_no.as_deref()))
    .bind(skpi)
    .bind(req.ceremony_id)
    .bind(edutren_core::input::optional_text(req.predicate.as_deref(), "predicate", 40)?)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_YUDISIUM_DUPLICATE",
            Some("FR-EDU-01"),
            "Mahasiswa itu sudah diyudisium.",
        ));
    }
    let sql = format!(
        "SELECT {YUDISIUM_COLUMNS} FROM m_academic.pt_yudisium_graduations WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, YudisiumRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateBatchRequest {
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BatchRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_batches(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BatchRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, BatchRow>(
        r#"
        SELECT id, name, starts_on, ends_on, created_at
        FROM m_academic.pt_kkn_batches
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (starts_on, id) < (SELECT starts_on, id FROM m_academic.pt_kkn_batches WHERE id = $3))
        ORDER BY starts_on DESC, id DESC LIMIT $4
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

pub async fn create_batch(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBatchRequest>,
) -> Result<Json<ApiResponse<BatchRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 160).ok_or_else(|| {
        invalid(
            "name",
            "PT_NAME_INVALID",
            Some("FR-EDU-01"),
            "Nama batch KKN wajib diisi, maksimal 160 karakter.",
            &req.name,
        )
    })?;
    let starts_on = parse_date(&req.starts_on, "starts_on", "PT_DATE_INVALID", None)?;
    let ends_on = parse_date(&req.ends_on, "ends_on", "PT_DATE_INVALID", None)?;
    if ends_on < starts_on {
        return Err(invalid(
            "ends_on",
            "PT_RANGE_INVALID",
            Some("FR-EDU-01"),
            "ends_on harus setelah starts_on.",
            &req.ends_on,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_academic.pt_kkn_batches (id, scope_type, scope_id, name, starts_on, ends_on)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, BatchRow>(
        "SELECT id, name, starts_on, ends_on, created_at FROM m_academic.pt_kkn_batches WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateGroupRequest {
    pub batch_id: Uuid,
    pub village: String,
    pub dpl_employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct GroupRow {
    pub id: Uuid,
    pub batch_id: Uuid,
    pub village: String,
    pub dpl_employee_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct BatchQuery {
    pub batch_id: Option<Uuid>,
}

pub async fn list_groups(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<BatchQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GroupRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GroupRow>(
        r#"
        SELECT id, batch_id, village, dpl_employee_id, created_at
        FROM m_academic.pt_kkn_groups
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR batch_id = $3)
        AND ($4::uuid IS NULL OR (village, id) > (SELECT village, id FROM m_academic.pt_kkn_groups WHERE id = $4))
        ORDER BY village, id LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.batch_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateGroupRequest>,
) -> Result<Json<ApiResponse<GroupRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let village = clean_text(&req.village, 160).ok_or_else(|| {
        invalid(
            "village",
            "PT_VILLAGE_INVALID",
            Some("FR-EDU-01"),
            "Desa posko wajib diisi, maksimal 160 karakter.",
            &req.village,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_academic.pt_kkn_batches",
        req.batch_id,
        scope_type.as_str(),
        scope_id,
        "PT_BATCH_NOT_FOUND",
        "Batch KKN tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    if let Some(dpl) = req.dpl_employee_id {
        require(
            &state,
            "m_employees.mod_employees",
            dpl,
            scope_type.as_str(),
            scope_id,
            "PT_DPL_NOT_FOUND",
            "DPL tidak ditemukan pada ruang kerja ini.",
        )
        .await?;
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_kkn_groups (id, scope_type, scope_id, batch_id, village, dpl_employee_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (batch_id, village) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.batch_id)
    .bind(&village)
    .bind(req.dpl_employee_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_GROUP_DUPLICATE",
            Some("FR-EDU-01"),
            "Posko desa itu sudah ada pada batch ini.",
        ));
    }
    let row = sqlx::query_as::<_, GroupRow>(
        "SELECT id, batch_id, village, dpl_employee_id, created_at FROM m_academic.pt_kkn_groups WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateKknLogRequest {
    pub group_id: Uuid,
    pub log_date: String,
    pub activity: String,
    pub photo_key: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct KknLogRow {
    pub id: Uuid,
    pub group_id: Uuid,
    pub log_date: NaiveDate,
    pub activity: String,
    pub photo_key: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub created_at: DateTime<Utc>,
}

const KKN_COLUMNS: &str = "id, group_id, log_date, activity, photo_key, latitude::float8 AS latitude, longitude::float8 AS longitude, created_at";

#[derive(Debug, Deserialize)]
pub struct GroupQuery {
    pub group_id: Option<Uuid>,
}

fn coordinate(
    value: Option<f64>,
    limit: f64,
    field: &'static str,
) -> Result<Option<String>, AppError> {
    match value {
        None => Ok(None),
        Some(v) if v.is_finite() && (-limit..=limit).contains(&v) => Ok(Some(v.to_string())),
        Some(v) => Err(invalid(
            field,
            "PT_COORDINATE_INVALID",
            Some("FR-EDU-01"),
            "Koordinat di luar batas.",
            &v.to_string(),
        )),
    }
}

pub async fn list_kkn_logs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<GroupQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<KknLogRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {KKN_COLUMNS} FROM m_academic.pt_kkn_daily_logs
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR group_id = $3)
         AND ($4::uuid IS NULL OR (log_date, id) < (SELECT log_date, id FROM m_academic.pt_kkn_daily_logs WHERE id = $4))
        ORDER BY log_date DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, KknLogRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.group_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_kkn_log(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateKknLogRequest>,
) -> Result<Json<ApiResponse<KknLogRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let log_date = parse_date(&req.log_date, "log_date", "PT_DATE_INVALID", None)?;
    let activity = clean_text(&req.activity, 4000).ok_or_else(|| {
        invalid(
            "activity",
            "PT_ACTIVITY_INVALID",
            Some("FR-EDU-01"),
            "Aktivitas harian wajib diisi.",
            &req.activity,
        )
    })?;
    let latitude = coordinate(req.latitude, 90.0, "latitude")?;
    let longitude = coordinate(req.longitude, 180.0, "longitude")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require(
        &state,
        "m_academic.pt_kkn_groups",
        req.group_id,
        scope_type.as_str(),
        scope_id,
        "PT_GROUP_NOT_FOUND",
        "Posko KKN tidak ditemukan pada ruang kerja ini.",
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.pt_kkn_daily_logs
            (id, scope_type, scope_id, group_id, log_date, activity, photo_key, latitude, longitude)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric, $9::numeric)
        ON CONFLICT (group_id, log_date) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.group_id)
    .bind(log_date)
    .bind(&activity)
    .bind(optional_text(req.photo_key.as_deref()))
    .bind(&latitude)
    .bind(&longitude)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "PT_KKN_LOG_DUPLICATE",
            Some("FR-EDU-01"),
            "Log posko untuk tanggal itu sudah ada.",
        ));
    }
    let sql = format!(
        "SELECT {KKN_COLUMNS} FROM m_academic.pt_kkn_daily_logs WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, KknLogRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_gps_coordinates() {
        assert!(coordinate(Some(-6.2), 90.0, "latitude").unwrap().is_some());
        assert!(coordinate(Some(90.0), 90.0, "latitude").is_ok());
        assert!(coordinate(Some(91.0), 90.0, "latitude").is_err());
        assert!(coordinate(Some(f64::NAN), 90.0, "latitude").is_err());
        assert_eq!(coordinate(None, 90.0, "latitude").unwrap(), None);
    }

    #[test]
    fn normalizes_program_levels() {
        assert_eq!(
            allowed(
                "s1",
                &["D3", "D4", "S1", "S2", "S3"],
                "level",
                "PT_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "S1"
        );
        assert!(
            allowed(
                "SMA",
                &["D3", "D4", "S1", "S2", "S3"],
                "level",
                "PT_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }
}

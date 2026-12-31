//! Academic structure: grade levels, specializations, curricula, study groups and members.

use super::*;

#[derive(Debug, Deserialize)]
pub struct CreatePeriodRequest {
    /// Optional when `academic_year_id` + `semester` are set: the name is built from both.
    #[serde(default)]
    pub name: Option<String>,
    pub starts_on: String,
    pub ends_on: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub academic_year_id: Option<Uuid>,
    #[serde(default)]
    pub semester: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PeriodRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_active: bool,
    pub academic_year_id: Option<Uuid>,
    pub semester: Option<String>,
    pub created_at: DateTime<Utc>,
    pub scope_type: String,
}

pub(super) const PERIOD_COLUMNS: &str =
    "id, name, starts_on, ends_on, is_active, academic_year_id, semester, created_at, scope_type";

#[derive(Debug, Deserialize)]
pub struct CreateGradeLevelRequest {
    pub name: String,
    #[serde(default)]
    pub sequence: i32,
}

#[derive(Debug, Serialize, FromRow)]
pub struct GradeLevelRow {
    pub id: Uuid,
    pub name: String,
    pub sequence: i32,
    pub created_at: DateTime<Utc>,
    pub scope_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateSpecializationRequest {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SpecializationRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub scope_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCurriculumRequest {
    pub framework_type: String,
    pub name: String,
    #[serde(default)]
    pub grading_scale_config: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CurriculumRow {
    pub id: Uuid,
    pub framework_type: String,
    pub name: String,
    pub grading_scale_config: Value,
    pub created_at: DateTime<Utc>,
    pub scope_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateStudyGroupRequest {
    pub period_id: Uuid,
    pub grade_level_id: Uuid,
    pub name: String,
    pub group_type: String,
    pub specialization_id: Option<Uuid>,
    pub curriculum_id: Option<Uuid>,
    pub homeroom_employee_id: Option<Uuid>,
    /// Who fills in the co-curricular grades of this class.
    pub cocurricular_coordinator_id: Option<Uuid>,
    pub quota: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StudyGroupRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub grade_level_id: Uuid,
    pub grade_level_name: String,
    pub name: String,
    pub group_type: String,
    pub specialization_id: Option<Uuid>,
    pub curriculum_id: Option<Uuid>,
    pub homeroom_employee_id: Option<Uuid>,
    pub cocurricular_coordinator_id: Option<Uuid>,
    pub quota: i32,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct GroupFilter {
    pub period_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct JoinGroupRequest {
    pub student_id: Uuid,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MemberRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub joined_on: NaiveDate,
}

pub(super) fn clean_text(value: &str, max_chars: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_chars {
        return None;
    }
    Some(trimmed.to_string())
}

pub(super) fn parse_date(value: &str, field: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        AppError::validation(
            "ACADEMIC_DATE_INVALID",
            Some("FR-EDU-04"),
            format!("{field} harus berformat YYYY-MM-DD."),
            vec![FieldError {
                field: field.to_string(),
                issue: value.to_string(),
            }],
        )
    })
}

pub(super) fn parse_group_type(value: &str) -> Result<&'static str, AppError> {
    match value.trim().to_ascii_uppercase().as_str() {
        "PRIMARY_HOMEROOM" => Ok("PRIMARY_HOMEROOM"),
        "ELECTIVE_MOVING_CLASS" => Ok("ELECTIVE_MOVING_CLASS"),
        _ => Err(AppError::validation(
            "ACADEMIC_GROUP_TYPE_INVALID",
            Some("FR-EDU-04"),
            "group_type harus PRIMARY_HOMEROOM atau ELECTIVE_MOVING_CLASS.",
            vec![FieldError {
                field: "group_type".to_string(),
                issue: value.to_string(),
            }],
        )),
    }
}

pub(super) fn parse_quota(value: Option<i32>) -> Result<i32, AppError> {
    let quota = value.unwrap_or(32);
    if !(1..=200).contains(&quota) {
        return Err(AppError::validation(
            "ACADEMIC_GROUP_QUOTA_INVALID",
            Some("FR-EDU-04"),
            "Kuota rombel harus antara 1 dan 200.",
            vec![FieldError {
                field: "quota".to_string(),
                issue: quota.to_string(),
            }],
        ));
    }
    Ok(quota)
}

pub(super) fn parse_framework_type(value: &str) -> Result<&'static str, AppError> {
    const ALLOWED: [&str; 8] = [
        "MERDEKA",
        "PAUD",
        "K13",
        "PESANTREN_KMI",
        "PESANTREN_SALAF",
        "SKKNI_COURSE",
        "OBE_HIGHER_ED",
        "CUSTOM",
    ];
    let normalized = value.trim().to_ascii_uppercase();
    ALLOWED
        .iter()
        .copied()
        .find(|code| *code == normalized)
        .ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_FRAMEWORK_TYPE_INVALID",
                Some("FR-EDU-04"),
                "framework_type tidak dikenal.",
                vec![FieldError {
                    field: "framework_type".to_string(),
                    issue: value.to_string(),
                }],
            )
        })
}

pub(super) fn invalid_period_name(raw: &str) -> AppError {
    AppError::validation(
        "ACADEMIC_PERIOD_NAME_INVALID",
        Some("FR-EDU-04"),
        "Nama periode wajib diisi, maksimal 60 karakter.",
        vec![FieldError {
            field: "name".to_string(),
            issue: raw.to_string(),
        }],
    )
}

/// Semester is only `GANJIL`/`GENAP` (any case); empty means no semester.
pub(super) fn parse_semester(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let upper = value.to_ascii_uppercase();
    if upper != "GANJIL" && upper != "GENAP" {
        return Err(AppError::validation(
            "ACADEMIC_SEMESTER_INVALID",
            Some("FR-EDU-04"),
            "Semester harus Ganjil atau Genap.",
            vec![FieldError {
                field: "semester".to_string(),
                issue: value.to_string(),
            }],
        ));
    }
    Ok(Some(upper))
}

pub(super) fn semester_label(code: &str) -> &'static str {
    match code {
        "GANJIL" => "Ganjil",
        _ => "Genap",
    }
}

pub async fn list_grade_levels(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GradeLevelRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GradeLevelRow>(&format!(
        r#"
        SELECT id, name, sequence, created_at, scope_type
        FROM m_academic.edu_grade_levels
        WHERE {}
        AND ($4::uuid IS NULL OR (sequence, name, id) > (
              SELECT sequence, name, id FROM m_academic.edu_grade_levels WHERE id = $4))
        ORDER BY sequence, name, id
        LIMIT $5
        "#,
        setup::INHERITED_SCOPE_FILTER
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_grade_level(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateGradeLevelRequest>,
) -> Result<Json<ApiResponse<GradeLevelRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_grade_levels")?;
    let name = clean_text(&req.name, 40).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_GRADE_LEVEL_INVALID",
            Some("FR-EDU-04"),
            "Nama tingkat wajib diisi, maksimal 40 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    if req.sequence < 0 {
        return Err(AppError::validation(
            "ACADEMIC_GRADE_LEVEL_INVALID",
            Some("FR-EDU-04"),
            "Urutan tingkat tidak boleh negatif.",
            vec![FieldError {
                field: "sequence".to_string(),
                issue: req.sequence.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name, sequence)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(req.sequence)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_GRADE_LEVEL_DUPLICATE",
            Some("FR-EDU-04"),
            "Nama tingkat sudah ada pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, GradeLevelRow>(
        r#"
        SELECT id, name, sequence, created_at, scope_type
        FROM m_academic.edu_grade_levels WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_specializations(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SpecializationRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SpecializationRow>(&format!(
        r#"
        SELECT id, code, name, created_at, scope_type
        FROM m_academic.edu_specializations
        WHERE {}
        AND ($4::uuid IS NULL OR (code, id) > (
              SELECT code, id FROM m_academic.edu_specializations WHERE id = $4))
        ORDER BY code, id
        LIMIT $5
        "#,
        setup::INHERITED_SCOPE_FILTER
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_specialization(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSpecializationRequest>,
) -> Result<Json<ApiResponse<SpecializationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_specializations")?;
    let code = clean_text(&req.code, 20)
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| {
            c.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        })
        .ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_SPECIALIZATION_INVALID",
                Some("FR-EDU-04"),
                "Kode peminatan wajib huruf/angka/-/_ maksimal 20 karakter.",
                vec![FieldError {
                    field: "code".to_string(),
                    issue: req.code.clone(),
                }],
            )
        })?;
    let name = clean_text(&req.name, 60).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_SPECIALIZATION_INVALID",
            Some("FR-EDU-04"),
            "Nama peminatan wajib diisi, maksimal 60 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_specializations (id, scope_type, scope_id, code, name)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (scope_id, code) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .bind(&name)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_SPECIALIZATION_DUPLICATE",
            Some("FR-EDU-04"),
            "Kode peminatan sudah ada pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, SpecializationRow>(
        r#"
        SELECT id, code, name, created_at, scope_type
        FROM m_academic.edu_specializations WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_curricula(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CurriculumRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CurriculumRow>(&format!(
        r#"
        SELECT id, framework_type, name, grading_scale_config, created_at, scope_type
        FROM m_academic.cur_curricula
        WHERE {}
        AND ($4::uuid IS NULL OR (name, id) > (
              SELECT name, id FROM m_academic.cur_curricula WHERE id = $4))
        ORDER BY name, id
        LIMIT $5
        "#,
        setup::INHERITED_SCOPE_FILTER
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_curriculum(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCurriculumRequest>,
) -> Result<Json<ApiResponse<CurriculumRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "cur_curricula")?;
    let framework_type = parse_framework_type(&req.framework_type)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_CURRICULUM_NAME_INVALID",
            Some("FR-EDU-04"),
            "Nama kurikulum wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    let grading_scale_config = req.grading_scale_config.unwrap_or_else(|| json!({}));
    if !grading_scale_config.is_object() {
        return Err(AppError::validation(
            "ACADEMIC_GRADING_SCALE_INVALID",
            Some("FR-EDU-04"),
            "grading_scale_config harus berupa objek JSON.",
            vec![FieldError {
                field: "grading_scale_config".to_string(),
                issue: grading_scale_config.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.cur_curricula (id, scope_type, scope_id, framework_type, name, grading_scale_config)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(framework_type)
    .bind(&name)
    .bind(&grading_scale_config)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_CURRICULUM_DUPLICATE",
            Some("FR-EDU-04"),
            "Nama kurikulum sudah ada pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, CurriculumRow>(
        r#"
        SELECT id, framework_type, name, grading_scale_config, created_at, scope_type
        FROM m_academic.cur_curricula WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_study_groups(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<GroupFilter>,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<StudyGroupRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, StudyGroupRow>(
        r#"
        SELECT g.id, g.period_id, g.grade_level_id, gl.name AS grade_level_name, g.name,
               g.group_type, g.specialization_id, g.curriculum_id, g.homeroom_employee_id,
               g.cocurricular_coordinator_id, g.quota,
               (SELECT COUNT(*) FROM m_academic.edu_study_group_memberships m WHERE m.study_group_id = g.id) AS member_count,
               g.created_at
        FROM m_academic.edu_study_groups g
        JOIN m_academic.edu_grade_levels gl ON gl.id = g.grade_level_id
        WHERE g.scope_type = $1 AND g.scope_id = $2
          AND ($3::uuid IS NULL OR g.period_id = $3)
        AND ($4::uuid IS NULL OR (gl.sequence, g.name, g.id) > (
              SELECT gl2.sequence, g2.name, g2.id
              FROM m_academic.edu_study_groups g2
              JOIN m_academic.edu_grade_levels gl2 ON gl2.id = g2.grade_level_id
              WHERE g2.id = $4))
        ORDER BY gl.sequence, g.name, g.id
        LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_study_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateStudyGroupRequest>,
) -> Result<Json<ApiResponse<StudyGroupRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 40).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_GROUP_NAME_INVALID",
            Some("FR-EDU-04"),
            "Nama rombel wajib diisi, maksimal 40 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    let group_type = parse_group_type(&req.group_type)?;
    let quota = parse_quota(req.quota)?;

    // K-60: an institution uses the semesters, levels, and specializations of its foundation.
    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let period_ok: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.edu_academic_periods
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                 OR (scope_type = 'FOUNDATION' AND scope_id = $4))",
    )
    .bind(req.period_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?;
    if period_ok.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let level_ok: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.edu_grade_levels
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                 OR (scope_type = 'FOUNDATION' AND scope_id = $4))",
    )
    .bind(req.grade_level_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_optional(&mut *tx)
    .await?;
    if level_ok.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_GRADE_LEVEL_NOT_FOUND",
            "Tingkat tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(specialization_id) = req.specialization_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_academic.edu_specializations
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                 OR (scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(specialization_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "ACADEMIC_SPECIALIZATION_NOT_FOUND",
                "Peminatan tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    if let Some(curriculum_id) = req.curriculum_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_academic.cur_curricula
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                 OR (scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(curriculum_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "ACADEMIC_CURRICULUM_NOT_FOUND",
                "Kurikulum tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    for (employee, code, message) in [
        (
            req.homeroom_employee_id,
            "ACADEMIC_HOMEROOM_NOT_FOUND",
            "Guru wali kelas tidak ditemukan pada ruang kerja ini.",
        ),
        (
            req.cocurricular_coordinator_id,
            "ACADEMIC_COORDINATOR_NOT_FOUND",
            "Koordinator kokurikuler tidak ditemukan pada ruang kerja ini.",
        ),
    ] {
        if let Some(employee_id) = employee
            && !edutren_core::people::employee_in_scope(&mut *tx, scope_type, scope_id, employee_id)
                .await?
        {
            return Err(AppError::not_found(code, message));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_study_groups
            (id, scope_type, scope_id, period_id, grade_level_id, name, group_type,
             specialization_id, curriculum_id, homeroom_employee_id, quota,
             cocurricular_coordinator_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (period_id, scope_type, scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.grade_level_id)
    .bind(&name)
    .bind(group_type)
    .bind(req.specialization_id)
    .bind(req.curriculum_id)
    .bind(req.homeroom_employee_id)
    .bind(quota)
    .bind(req.cocurricular_coordinator_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_GROUP_DUPLICATE",
            Some("FR-EDU-04"),
            "Nama rombel sudah ada pada periode ini.",
        ));
    }

    let row = fetch_group(&mut tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub(super) async fn fetch_group(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<StudyGroupRow, AppError> {
    let row = sqlx::query_as::<_, StudyGroupRow>(
        r#"
        SELECT g.id, g.period_id, g.grade_level_id, gl.name AS grade_level_name, g.name,
               g.group_type, g.specialization_id, g.curriculum_id, g.homeroom_employee_id,
               g.cocurricular_coordinator_id, g.quota,
               (SELECT COUNT(*) FROM m_academic.edu_study_group_memberships m WHERE m.study_group_id = g.id) AS member_count,
               g.created_at
        FROM m_academic.edu_study_groups g
        JOIN m_academic.edu_grade_levels gl ON gl.id = g.grade_level_id
        WHERE g.id = $1 AND g.scope_type = $2 AND g.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

pub async fn list_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(group_id): Path<Uuid>,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<MemberRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // The cursor uses student_id (unique per group). Names are only known after labels load,
    // so name ordering applies within each page, not across pages.
    let members: Vec<(Uuid, NaiveDate)> = sqlx::query_as(
        r#"
        SELECT m.student_id, m.joined_on
        FROM m_academic.edu_study_group_memberships m
        WHERE m.study_group_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
          AND ($4::uuid IS NULL OR m.student_id > $4)
        ORDER BY m.student_id
        LIMIT $5
        "#,
    )
    .bind(group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    let paged = PaginatedResponse::from_keyset(members, limit, |(student_id, _)| *student_id);
    let members = paged.data;
    let ids: Vec<Uuid> = members.iter().map(|(id, _)| *id).collect();
    let labels = edutren_core::people::student_labels(&state.pool, scope_type, scope_id, &ids)
        .await?
        .into_iter()
        .map(|(id, name, _)| (id, name))
        .collect::<std::collections::HashMap<_, _>>();
    let mut rows: Vec<MemberRow> = members
        .into_iter()
        .filter_map(|(student_id, joined_on)| {
            Some(MemberRow {
                student_id,
                full_name: labels.get(&student_id)?.clone(),
                joined_on,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.full_name.cmp(&b.full_name));
    Ok(Json(PaginatedResponse {
        data: rows,
        meta: paged.meta,
    }))
}

pub async fn join_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(group_id): Path<Uuid>,
    Json(req): Json<JoinGroupRequest>,
) -> Result<Json<ApiResponse<MemberRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = classes::lock(&mut tx, scope_type, scope_id, group_id).await?;
    classes::join(&mut tx, scope_type, scope_id, &class, req.student_id, false).await?;

    let (student_id, joined_on): (Uuid, NaiveDate) = sqlx::query_as(
        r#"
        SELECT m.student_id, m.joined_on
        FROM m_academic.edu_study_group_memberships m
        WHERE m.study_group_id = $1 AND m.student_id = $2
        "#,
    )
    .bind(group_id)
    .bind(req.student_id)
    .fetch_one(&mut *tx)
    .await?;
    let full_name =
        edutren_core::people::student_labels(&mut *tx, scope_type, scope_id, &[student_id])
            .await?
            .into_iter()
            .next()
            .map(|(_, name, _)| name)
            .unwrap_or_default();
    tx.commit().await?;
    Ok(Json(ApiResponse::new(MemberRow {
        student_id,
        full_name,
        joined_on,
    })))
}

pub async fn leave_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((group_id, student_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    // Removing a student from a study group is a write: same guard and tenant
    // transaction as `join_group` (any signed-in user could remove members before).
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let removed = classes::leave(&mut tx, scope_type, scope_id, group_id, &[student_id]).await?;
    if removed == 0 {
        return Err(AppError::not_found(
            "ACADEMIC_MEMBER_NOT_FOUND",
            "Siswa tidak terdaftar pada rombel ini.",
        ));
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "removed": true }),
    )))
}

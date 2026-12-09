use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/periods", get(list_periods).post(create_period))
        .route("/periods/{id}/activate", post(activate_period))
        .route(
            "/grade-levels",
            get(list_grade_levels).post(create_grade_level),
        )
        .route(
            "/specializations",
            get(list_specializations).post(create_specialization),
        )
        .route("/curricula", get(list_curricula).post(create_curriculum))
        .route(
            "/study-groups",
            get(list_study_groups).post(create_study_group),
        )
        .route(
            "/study-groups/{id}/members",
            get(list_members).post(join_group),
        )
        .route(
            "/study-groups/{id}/members/{student_id}",
            axum::routing::delete(leave_group),
        )
        .route("/schedules", get(list_schedules).post(create_schedule))
        .route("/schedules/{id}/substitutions", post(create_substitution))
        .route(
            "/grade-components",
            get(list_components).post(create_component),
        )
        .route(
            "/grade-components/{id}/scores",
            get(list_scores).post(upsert_score),
        )
        .route(
            "/report-templates",
            get(list_report_templates).post(create_report_template),
        )
        .route(
            "/report-cards",
            get(list_report_cards).post(create_report_card),
        )
        .route("/report-cards/{id}/dispensations", post(grant_dispensation))
}

#[derive(Debug, Deserialize)]
pub struct CreatePeriodRequest {
    pub name: String,
    pub starts_on: String,
    pub ends_on: String,
    #[serde(default)]
    pub is_active: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PeriodRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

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

fn clean_text(value: &str, max_chars: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_chars {
        return None;
    }
    Some(trimmed.to_string())
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, AppError> {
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

fn parse_group_type(value: &str) -> Result<&'static str, AppError> {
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

fn parse_quota(value: Option<i32>) -> Result<i32, AppError> {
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

fn parse_framework_type(value: &str) -> Result<&'static str, AppError> {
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

fn invalid_period_name(raw: &str) -> AppError {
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

pub async fn list_periods(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PeriodRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, PeriodRow>(
        r#"
        SELECT id, name, starts_on, ends_on, is_active, created_at
        FROM edu_academic_periods
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY starts_on DESC LIMIT 100
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePeriodRequest>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 60).ok_or_else(|| invalid_period_name(&req.name))?;
    let starts_on = parse_date(&req.starts_on, "starts_on")?;
    let ends_on = parse_date(&req.ends_on, "ends_on")?;
    if ends_on <= starts_on {
        return Err(AppError::validation(
            "ACADEMIC_PERIOD_RANGE_INVALID",
            Some("FR-EDU-04"),
            "ends_on harus setelah starts_on.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: req.ends_on,
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if req.is_active {
        sqlx::query(
            r#"
            UPDATE edu_academic_periods SET is_active = FALSE
            WHERE scope_type = $1 AND scope_id = $2 AND is_active
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .bind(req.is_active)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_PERIOD_DUPLICATE",
            Some("FR-EDU-04"),
            "Nama periode sudah dipakai pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, PeriodRow>(
        r#"
        SELECT id, name, starts_on, ends_on, is_active, created_at
        FROM edu_academic_periods WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn activate_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM edu_academic_periods
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if found.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan.",
        ));
    }

    // Deactivate first: the partial unique index is checked per row, so a single
    // UPDATE that flips one row on before another goes off would collide.
    sqlx::query(
        r#"
        UPDATE edu_academic_periods SET is_active = FALSE
        WHERE scope_type = $1 AND scope_id = $2 AND is_active
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE edu_academic_periods SET is_active = TRUE
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, PeriodRow>(
        r#"
        SELECT id, name, starts_on, ends_on, is_active, created_at
        FROM edu_academic_periods WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_grade_levels(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<GradeLevelRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, GradeLevelRow>(
        r#"
        SELECT id, name, sequence, created_at
        FROM edu_grade_levels
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY sequence, name LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_grade_level(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateGradeLevelRequest>,
) -> Result<Json<ApiResponse<GradeLevelRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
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
        INSERT INTO edu_grade_levels (id, scope_type, scope_id, name, sequence)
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
        SELECT id, name, sequence, created_at
        FROM edu_grade_levels WHERE id = $1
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
) -> Result<Json<ApiResponse<Vec<SpecializationRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, SpecializationRow>(
        r#"
        SELECT id, code, name, created_at
        FROM edu_specializations
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY code LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_specialization(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSpecializationRequest>,
) -> Result<Json<ApiResponse<SpecializationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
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
        INSERT INTO edu_specializations (id, scope_type, scope_id, code, name)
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
        SELECT id, code, name, created_at
        FROM edu_specializations WHERE id = $1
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
) -> Result<Json<ApiResponse<Vec<CurriculumRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, CurriculumRow>(
        r#"
        SELECT id, framework_type, name, grading_scale_config, created_at
        FROM cur_curricula
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY name LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_curriculum(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCurriculumRequest>,
) -> Result<Json<ApiResponse<CurriculumRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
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
        INSERT INTO cur_curricula (id, scope_type, scope_id, framework_type, name, grading_scale_config)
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
        SELECT id, framework_type, name, grading_scale_config, created_at
        FROM cur_curricula WHERE id = $1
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
) -> Result<Json<ApiResponse<Vec<StudyGroupRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, StudyGroupRow>(
        r#"
        SELECT g.id, g.period_id, g.grade_level_id, gl.name AS grade_level_name, g.name,
               g.group_type, g.specialization_id, g.curriculum_id, g.homeroom_employee_id, g.quota,
               (SELECT COUNT(*) FROM edu_study_group_memberships m WHERE m.study_group_id = g.id) AS member_count,
               g.created_at
        FROM edu_study_groups g
        JOIN edu_grade_levels gl ON gl.id = g.grade_level_id
        WHERE g.scope_type = $1 AND g.scope_id = $2
          AND ($3::uuid IS NULL OR g.period_id = $3)
        ORDER BY gl.sequence, g.name LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let period_ok: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM edu_academic_periods WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.period_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if period_ok.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let level_ok: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM edu_grade_levels WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.grade_level_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
            "SELECT id FROM edu_specializations WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(specialization_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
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
            "SELECT id FROM cur_curricula WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(curriculum_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "ACADEMIC_CURRICULUM_NOT_FOUND",
                "Kurikulum tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    if let Some(employee_id) = req.homeroom_employee_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "ACADEMIC_HOMEROOM_NOT_FOUND",
                "Guru wali kelas tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_study_groups
            (id, scope_type, scope_id, period_id, grade_level_id, name, group_type,
             specialization_id, curriculum_id, homeroom_employee_id, quota)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (period_id, name) DO NOTHING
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

async fn fetch_group(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<StudyGroupRow, AppError> {
    let row = sqlx::query_as::<_, StudyGroupRow>(
        r#"
        SELECT g.id, g.period_id, g.grade_level_id, gl.name AS grade_level_name, g.name,
               g.group_type, g.specialization_id, g.curriculum_id, g.homeroom_employee_id, g.quota,
               (SELECT COUNT(*) FROM edu_study_group_memberships m WHERE m.study_group_id = g.id) AS member_count,
               g.created_at
        FROM edu_study_groups g
        JOIN edu_grade_levels gl ON gl.id = g.grade_level_id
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
) -> Result<Json<ApiResponse<Vec<MemberRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, MemberRow>(
        r#"
        SELECT m.student_id, s.full_name, m.joined_on
        FROM edu_study_group_memberships m
        JOIN mod_students s ON s.id = m.student_id
        WHERE m.study_group_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
        ORDER BY s.full_name LIMIT 500
        "#,
    )
    .bind(group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
    // Serializes concurrent joins for the same student so the homeroom invariant cannot race.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(req.student_id.to_string())
        .execute(&mut *tx)
        .await?;

    let group: Option<(Uuid, String, i32)> = sqlx::query_as(
        r#"
        SELECT period_id, group_type, quota FROM edu_study_groups
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE
        "#,
    )
    .bind(group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (period_id, group_type, quota) = group.ok_or_else(|| {
        AppError::not_found("ACADEMIC_GROUP_NOT_FOUND", "Rombel tidak ditemukan.")
    })?;

    let student_ok: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_students WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if student_ok.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let member_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM edu_study_group_memberships WHERE study_group_id = $1",
    )
    .bind(group_id)
    .fetch_one(&mut *tx)
    .await?;
    if member_count >= i64::from(quota) {
        return Err(AppError::conflict(
            "ACADEMIC_GROUP_QUOTA_FULL",
            Some("FR-EDU-04"),
            "Kuota rombel sudah penuh.",
        ));
    }

    let primary_period_id = (group_type == "PRIMARY_HOMEROOM").then_some(period_id);
    if let Some(primary_period_id) = primary_period_id {
        let taken: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM edu_study_group_memberships
            WHERE student_id = $1 AND primary_period_id = $2 LIMIT 1
            "#,
        )
        .bind(req.student_id)
        .bind(primary_period_id)
        .fetch_optional(&mut *tx)
        .await?;
        if taken.is_some() {
            return Err(AppError::conflict(
                "ACADEMIC_HOMEROOM_TAKEN",
                Some("FR-EDU-04"),
                "Siswa sudah memiliki rombel induk pada periode ini.",
            ));
        }
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_study_group_memberships
            (id, scope_type, scope_id, study_group_id, student_id, primary_period_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (study_group_id, student_id) DO NOTHING
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(group_id)
    .bind(req.student_id)
    .bind(primary_period_id)
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(result) if result.rows_affected() == 0 => {
            return Err(AppError::conflict(
                "ACADEMIC_MEMBER_DUPLICATE",
                Some("FR-EDU-04"),
                "Siswa sudah terdaftar di rombel ini.",
            ));
        }
        Ok(_) => {}
        Err(sqlx::Error::Database(db)) if db.constraint() == Some("uq_edu_study_group_primary") => {
            return Err(AppError::conflict(
                "ACADEMIC_HOMEROOM_TAKEN",
                Some("FR-EDU-04"),
                "Siswa sudah memiliki rombel induk pada periode ini.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let row = sqlx::query_as::<_, MemberRow>(
        r#"
        SELECT m.student_id, s.full_name, m.joined_on
        FROM edu_study_group_memberships m
        JOIN mod_students s ON s.id = m.student_id
        WHERE m.study_group_id = $1 AND m.student_id = $2
        "#,
    )
    .bind(group_id)
    .bind(req.student_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn leave_group(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((group_id, student_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let deleted = sqlx::query(
        r#"
        DELETE FROM edu_study_group_memberships
        WHERE study_group_id = $1 AND student_id = $2 AND scope_type = $3 AND scope_id = $4
        "#,
    )
    .bind(group_id)
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ACADEMIC_MEMBER_NOT_FOUND",
            "Siswa tidak terdaftar pada rombel ini.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "removed": true }),
    )))
}

// table names here are internal constants, never user input.
async fn scoped_exists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = $1 AND scope_type = $2 AND scope_id = $3");
    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(found.is_some())
}

fn parse_allowed<'a>(
    value: &str,
    allowed: &[&'a str],
    code: &'static str,
    field: &'static str,
) -> Result<&'a str, AppError> {
    let normalized = value.trim().to_ascii_uppercase();
    allowed
        .iter()
        .copied()
        .find(|item| *item == normalized)
        .ok_or_else(|| {
            AppError::validation(
                code,
                Some("FR-EDU-04"),
                format!("{field} tidak dikenal."),
                vec![FieldError {
                    field: field.to_string(),
                    issue: value.to_string(),
                }],
            )
        })
}

fn parse_minutes(value: &str, field: &'static str) -> Result<i16, AppError> {
    let invalid = || {
        AppError::validation(
            "ACADEMIC_TIME_INVALID",
            Some("FR-EDU-05"),
            format!("{field} harus berformat HH:MM (00:00-23:59)."),
            vec![FieldError {
                field: field.to_string(),
                issue: value.to_string(),
            }],
        )
    };
    let (hour, minute) = value.trim().split_once(':').ok_or_else(invalid)?;
    let hour: i16 = hour.parse().map_err(|_| invalid())?;
    let minute: i16 = minute.parse().map_err(|_| invalid())?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return Err(invalid());
    }
    Ok(hour * 60 + minute)
}

#[derive(Debug, Deserialize)]
pub struct ScheduleFilter {
    pub period_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateScheduleRequest {
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: String,
    pub ends_at: String,
    pub room: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ScheduleRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: String,
    pub ends_at: String,
    pub room: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSubstitutionRequest {
    pub substitute_employee_id: Uuid,
    pub substitute_date: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubstitutionRow {
    pub id: Uuid,
    pub schedule_id: Uuid,
    pub substitute_employee_id: Uuid,
    pub substitute_date: NaiveDate,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

const SCHEDULE_COLUMNS: &str = r#"
    s.id, s.period_id, s.study_group_id, s.subject, s.employee_id, s.day_of_week,
    lpad((s.starts_minute / 60)::text, 2, '0') || ':' || lpad((s.starts_minute % 60)::text, 2, '0') AS starts_at,
    lpad((s.ends_minute / 60)::text, 2, '0') || ':' || lpad((s.ends_minute % 60)::text, 2, '0') AS ends_at,
    s.room, s.created_at
"#;

pub async fn list_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ScheduleFilter>,
) -> Result<Json<ApiResponse<Vec<ScheduleRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {SCHEDULE_COLUMNS} FROM edu_schedules s
         WHERE s.scope_type = $1 AND s.scope_id = $2
           AND ($3::uuid IS NULL OR s.period_id = $3)
           AND ($4::uuid IS NULL OR s.study_group_id = $4)
         ORDER BY s.day_of_week, s.starts_minute LIMIT 500"
    );
    let rows = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.period_id)
        .bind(filter.study_group_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_schedule(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateScheduleRequest>,
) -> Result<Json<ApiResponse<ScheduleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_SUBJECT_INVALID",
            Some("FR-EDU-05"),
            "Mapel wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "subject".to_string(),
                issue: req.subject.clone(),
            }],
        )
    })?;
    if !(1..=7).contains(&req.day_of_week) {
        return Err(AppError::validation(
            "ACADEMIC_DAY_INVALID",
            Some("FR-EDU-05"),
            "day_of_week harus 1 (Senin) sampai 7 (Minggu).",
            vec![FieldError {
                field: "day_of_week".to_string(),
                issue: req.day_of_week.to_string(),
            }],
        ));
    }
    let starts_minute = parse_minutes(&req.starts_at, "starts_at")?;
    let ends_minute = parse_minutes(&req.ends_at, "ends_at")?;
    if ends_minute <= starts_minute {
        return Err(AppError::validation(
            "ACADEMIC_TIME_RANGE_INVALID",
            Some("FR-EDU-05"),
            "ends_at harus setelah starts_at.",
            vec![FieldError {
                field: "ends_at".to_string(),
                issue: req.ends_at.clone(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let group_period: Option<Uuid> = sqlx::query_scalar(
        "SELECT period_id FROM edu_study_groups WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.study_group_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(group_period) = group_period else {
        return Err(AppError::not_found(
            "ACADEMIC_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if group_period != req.period_id {
        return Err(AppError::validation(
            "ACADEMIC_SCHEDULE_PERIOD_MISMATCH",
            Some("FR-EDU-05"),
            "Periode jadwal harus sama dengan periode rombel.",
            vec![FieldError {
                field: "period_id".to_string(),
                issue: req.period_id.to_string(),
            }],
        ));
    }
    if let Some(employee_id) = req.employee_id
        && !scoped_exists(
            &mut tx,
            "mod_employees",
            employee_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_HOMEROOM_NOT_FOUND",
            "Guru tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_schedules
            (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
             day_of_week, starts_minute, ends_minute, room)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(req.employee_id)
    .bind(req.day_of_week)
    .bind(starts_minute)
    .bind(ends_minute)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(sqlx::Error::Database(db))
            if matches!(
                db.constraint(),
                Some("ex_edu_schedule_teacher") | Some("ex_edu_schedule_group")
            ) =>
        {
            return Err(AppError::conflict(
                "ACADEMIC_SCHEDULE_CONFLICT",
                Some("FR-EDU-05"),
                "Jadwal bentrok dengan guru atau rombel lain pada jam yang sama.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let sql = format!("SELECT {SCHEDULE_COLUMNS} FROM edu_schedules s WHERE s.id = $1");
    let row = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn create_substitution(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(schedule_id): Path<Uuid>,
    Json(req): Json<CreateSubstitutionRequest>,
) -> Result<Json<ApiResponse<SubstitutionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let substitute_date = parse_date(&req.substitute_date, "substitute_date")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "edu_schedules",
        schedule_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_SCHEDULE_NOT_FOUND",
            "Jadwal tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if !scoped_exists(
        &mut tx,
        "mod_employees",
        req.substitute_employee_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_HOMEROOM_NOT_FOUND",
            "Guru pengganti tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO edu_schedule_substitutions
            (id, scope_type, scope_id, schedule_id, substitute_employee_id, substitute_date, reason)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (schedule_id, substitute_date) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(schedule_id)
    .bind(req.substitute_employee_id)
    .bind(substitute_date)
    .bind(
        req.reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_SUBSTITUTION_DUPLICATE",
            Some("FR-EDU-05"),
            "Guru pengganti untuk tanggal tersebut sudah ditetapkan.",
        ));
    }

    let row = sqlx::query_as::<_, SubstitutionRow>(
        r#"
        SELECT id, schedule_id, substitute_employee_id, substitute_date, reason, created_at
        FROM edu_schedule_substitutions WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ComponentFilter {
    pub study_group_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateComponentRequest {
    pub study_group_id: Uuid,
    pub subject: String,
    pub name: String,
    pub weight_pct: Option<i16>,
    pub kktp: Option<i16>,
    pub remedial_policy: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ComponentRow {
    pub id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub name: String,
    pub weight_pct: i16,
    pub kktp: i16,
    pub remedial_policy: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_components(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ComponentFilter>,
) -> Result<Json<ApiResponse<Vec<ComponentRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ComponentRow>(
        r#"
        SELECT id, study_group_id, subject, name, weight_pct, kktp, remedial_policy, created_at
        FROM grd_components
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR study_group_id = $3)
        ORDER BY subject, name LIMIT 300
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.study_group_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_component(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateComponentRequest>,
) -> Result<Json<ApiResponse<ComponentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let subject = clean_text(&req.subject, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_SUBJECT_INVALID",
            Some("FR-EDU-06"),
            "Mapel wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "subject".to_string(),
                issue: req.subject.clone(),
            }],
        )
    })?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_COMPONENT_NAME_INVALID",
            Some("FR-EDU-06"),
            "Nama komponen wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    let weight_pct = req.weight_pct.unwrap_or(100);
    if !(1..=100).contains(&weight_pct) {
        return Err(AppError::validation(
            "ACADEMIC_COMPONENT_WEIGHT_INVALID",
            Some("FR-EDU-06"),
            "weight_pct harus 1-100.",
            vec![FieldError {
                field: "weight_pct".to_string(),
                issue: weight_pct.to_string(),
            }],
        ));
    }
    let kktp = req.kktp.unwrap_or(75);
    if !(0..=100).contains(&kktp) {
        return Err(AppError::validation(
            "ACADEMIC_COMPONENT_KKTP_INVALID",
            Some("FR-EDU-06"),
            "kktp harus 0-100.",
            vec![FieldError {
                field: "kktp".to_string(),
                issue: kktp.to_string(),
            }],
        ));
    }
    let remedial_policy = match req.remedial_policy.as_deref() {
        None => "HIGHEST",
        Some(value) => parse_allowed(
            value,
            &["HIGHEST", "CAPPED_KKM", "AVERAGE"],
            "ACADEMIC_REMEDIAL_POLICY_INVALID",
            "remedial_policy",
        )?,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "edu_study_groups",
        req.study_group_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_GROUP_NOT_FOUND",
            "Rombel tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO grd_components
            (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp, remedial_policy)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (study_group_id, subject, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(&name)
    .bind(weight_pct)
    .bind(kktp)
    .bind(remedial_policy)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_COMPONENT_DUPLICATE",
            Some("FR-EDU-06"),
            "Komponen penilaian dengan mapel dan nama itu sudah ada.",
        ));
    }

    let row = sqlx::query_as::<_, ComponentRow>(
        r#"
        SELECT id, study_group_id, subject, name, weight_pct, kktp, remedial_policy, created_at
        FROM grd_components WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ScoreRequest {
    pub student_id: Uuid,
    pub score: f64,
    pub letter: Option<String>,
    pub narrative: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ScoreRow {
    pub id: Uuid,
    pub component_id: Uuid,
    pub student_id: Uuid,
    pub score: f64,
    pub letter: Option<String>,
    pub narrative: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_scores(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ScoreRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, component_id, student_id, score::float8 AS score, letter, narrative, status, created_at
        FROM grd_scores
        WHERE component_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY student_id LIMIT 1000
        "#,
    )
    .bind(component_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn upsert_score(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
    Json(req): Json<ScoreRequest>,
) -> Result<Json<ApiResponse<ScoreRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !req.score.is_finite() || !(0.0..=100.0).contains(&req.score) {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_INVALID",
            Some("FR-EDU-06"),
            "score harus 0-100.",
            vec![FieldError {
                field: "score".to_string(),
                issue: req.score.to_string(),
            }],
        ));
    }
    let letter = match req
        .letter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) if value.chars().count() <= 4 => Some(value.to_ascii_uppercase()),
        Some(value) => {
            return Err(AppError::validation(
                "ACADEMIC_LETTER_INVALID",
                Some("FR-EDU-06"),
                "letter maksimal 4 karakter.",
                vec![FieldError {
                    field: "letter".to_string(),
                    issue: value.to_string(),
                }],
            ));
        }
        None => None,
    };
    let narrative = req
        .narrative
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(1000).collect::<String>());
    let status = match req.status.as_deref() {
        None => "DRAFT",
        Some(value) => parse_allowed(
            value,
            &["DRAFT", "FINAL"],
            "ACADEMIC_SCORE_STATUS_INVALID",
            "status",
        )?,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "grd_components",
        component_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_COMPONENT_NOT_FOUND",
            "Komponen penilaian tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if !scoped_exists(
        &mut tx,
        "mod_students",
        req.student_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let previous: Option<(Uuid, f64)> = sqlx::query_as(
        "SELECT id, score::float8 FROM grd_scores WHERE component_id = $1 AND student_id = $2 FOR UPDATE",
    )
    .bind(component_id)
    .bind(req.student_id)
    .fetch_optional(&mut *tx)
    .await?;

    let id = previous.as_ref().map_or_else(Uuid::now_v7, |(id, _)| *id);
    sqlx::query(
        r#"
        INSERT INTO grd_scores
            (id, scope_type, scope_id, component_id, student_id, score, letter, narrative, status)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7, $8, $9)
        ON CONFLICT (component_id, student_id) DO UPDATE
        SET score = EXCLUDED.score, letter = EXCLUDED.letter,
            narrative = EXCLUDED.narrative, status = EXCLUDED.status
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(component_id)
    .bind(req.student_id)
    .bind(req.score.to_string())
    .bind(&letter)
    .bind(&narrative)
    .bind(status)
    .execute(&mut *tx)
    .await?;

    if let Some((_, previous_score)) = previous
        && (previous_score - req.score).abs() > f64::EPSILON
    {
        sqlx::query(
            r#"
            INSERT INTO grd_remedial_logs
                (id, scope_type, scope_id, score_id, previous_score, new_score, note)
            VALUES ($1, $2, $3, $4, $5::numeric, $6::numeric, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(previous_score.to_string())
        .bind(req.score.to_string())
        .bind(
            req.narrative
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .execute(&mut *tx)
        .await?;
    }

    let row = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, component_id, student_id, score::float8 AS score, letter, narrative, status, created_at
        FROM grd_scores WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

const REPORT_FORMATS: &[&str] = &[
    "ACADEMIC",
    "P5_PROJECT",
    "PESANTREN_TAHFIDZ",
    "PAUD_NARRATIVE",
    "COURSE_PROGRESS",
    "HIGHER_ED_KHS",
];

#[derive(Debug, Deserialize)]
pub struct CreateReportTemplateRequest {
    pub name: String,
    pub format: String,
    #[serde(default)]
    pub layout: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReportTemplateRow {
    pub id: Uuid,
    pub name: String,
    pub format: String,
    pub layout: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn list_report_templates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ReportTemplateRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ReportTemplateRow>(
        r#"
        SELECT id, name, format, layout, created_at
        FROM rpt_templates
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY name LIMIT 100
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_report_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateReportTemplateRequest>,
) -> Result<Json<ApiResponse<ReportTemplateRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_TEMPLATE_NAME_INVALID",
            Some("FR-EDU-06"),
            "Nama template wajib diisi, maksimal 80 karakter.",
            vec![FieldError {
                field: "name".to_string(),
                issue: req.name.clone(),
            }],
        )
    })?;
    let format = parse_allowed(
        &req.format,
        REPORT_FORMATS,
        "ACADEMIC_REPORT_FORMAT_INVALID",
        "format",
    )?;
    let layout = req.layout.unwrap_or_else(|| json!({}));
    if !layout.is_object() {
        return Err(AppError::validation(
            "ACADEMIC_LAYOUT_INVALID",
            Some("FR-EDU-06"),
            "layout harus berupa objek JSON.",
            vec![FieldError {
                field: "layout".to_string(),
                issue: layout.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO rpt_templates (id, scope_type, scope_id, name, format, layout)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(format)
    .bind(&layout)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_TEMPLATE_DUPLICATE",
            Some("FR-EDU-06"),
            "Nama template rapor sudah ada pada ruang kerja ini.",
        ));
    }

    let row = sqlx::query_as::<_, ReportTemplateRow>(
        r#"
        SELECT id, name, format, layout, created_at FROM rpt_templates WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CardFilter {
    pub period_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReportCardRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub template_id: Uuid,
    #[serde(default)]
    pub payload: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReportCardRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub template_id: Uuid,
    pub payload: Value,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_report_cards(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<CardFilter>,
) -> Result<Json<ApiResponse<Vec<ReportCardRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ReportCardRow>(
        r#"
        SELECT id, period_id, student_id, template_id, payload, status, published_at, created_at
        FROM rpt_cards
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR period_id = $3)
          AND ($4::uuid IS NULL OR student_id = $4)
        ORDER BY created_at DESC LIMIT 500
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(filter.student_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_report_card(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateReportCardRequest>,
) -> Result<Json<ApiResponse<ReportCardRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let payload = req.payload.unwrap_or_else(|| json!({}));
    if !payload.is_object() {
        return Err(AppError::validation(
            "ACADEMIC_PAYLOAD_INVALID",
            Some("FR-EDU-06"),
            "payload harus berupa objek JSON.",
            vec![FieldError {
                field: "payload".to_string(),
                issue: payload.to_string(),
            }],
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (table, id, field) in [
        ("edu_academic_periods", req.period_id, "period_id"),
        ("mod_students", req.student_id, "student_id"),
        ("rpt_templates", req.template_id, "template_id"),
    ] {
        if !scoped_exists(&mut tx, table, id, scope_type.as_str(), scope_id).await? {
            return Err(AppError::not_found(
                "ACADEMIC_REFERENCE_NOT_FOUND",
                format!("{field} tidak ditemukan pada ruang kerja ini."),
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO rpt_cards (id, scope_type, scope_id, period_id, student_id, template_id, payload)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (period_id, student_id, template_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.student_id)
    .bind(req.template_id)
    .bind(&payload)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_CARD_DUPLICATE",
            Some("FR-EDU-06"),
            "Rapor siswa untuk periode dan template itu sudah ada.",
        ));
    }

    let row = sqlx::query_as::<_, ReportCardRow>(
        r#"
        SELECT id, period_id, student_id, template_id, payload, status, published_at, created_at
        FROM rpt_cards WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct DispensationRequest {
    pub reason: String,
    pub valid_until: Option<String>,
}

pub async fn grant_dispensation(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(card_id): Path<Uuid>,
    Json(req): Json<DispensationRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let reason = clean_text(&req.reason, 200).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_DISPENSATION_REASON_INVALID",
            Some("FR-EDU-06"),
            "Alasan dispensasi wajib diisi, maksimal 200 karakter.",
            vec![FieldError {
                field: "reason".to_string(),
                issue: req.reason.clone(),
            }],
        )
    })?;
    let valid_until = match req.valid_until.as_deref() {
        Some(value) => Some(parse_date(value, "valid_until")?),
        None => None,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(&mut tx, "rpt_cards", card_id, scope_type.as_str(), scope_id).await? {
        return Err(AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO rpt_dispensations (id, scope_type, scope_id, card_id, reason, valid_until)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (card_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(card_id)
    .bind(&reason)
    .bind(valid_until)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_DISPENSATION_DUPLICATE",
            Some("FR-EDU-06"),
            "Dispensasi untuk rapor ini sudah ada.",
        ));
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "card_id": card_id, "reason": reason, "valid_until": valid_until }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  VII A  ", 40), Some("VII A".to_string()));
        assert_eq!(clean_text("   ", 40), None);
        assert_eq!(clean_text(&"a".repeat(41), 40), None);
        assert_eq!(clean_text(&"é".repeat(40), 40).unwrap().chars().count(), 40);
    }

    #[test]
    fn parses_iso_dates_only() {
        assert_eq!(
            parse_date("2026-07-01", "starts_on").unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
        );
        assert!(parse_date("01-07-2026", "starts_on").is_err());
    }

    #[test]
    fn normalizes_group_types() {
        assert_eq!(
            parse_group_type("primary_homeroom").unwrap(),
            "PRIMARY_HOMEROOM"
        );
        assert_eq!(
            parse_group_type("Elective_Moving_Class").unwrap(),
            "ELECTIVE_MOVING_CLASS"
        );
        assert!(parse_group_type("HOMEROOM").is_err());
    }

    #[test]
    fn parses_clock_times() {
        assert_eq!(parse_minutes("07:30", "starts_at").unwrap(), 450);
        assert_eq!(parse_minutes(" 23:59 ", "ends_at").unwrap(), 1439);
        assert!(parse_minutes("24:00", "starts_at").is_err());
        assert!(parse_minutes("7.30", "starts_at").is_err());
    }

    #[test]
    fn normalizes_framework_types() {
        assert_eq!(parse_framework_type(" merdeka ").unwrap(), "MERDEKA");
        assert_eq!(
            parse_framework_type("obe_higher_ed").unwrap(),
            "OBE_HIGHER_ED"
        );
        assert!(parse_framework_type("IB").is_err());
    }

    #[test]
    fn enforces_quota_range() {
        assert_eq!(parse_quota(None).unwrap(), 32);
        assert_eq!(parse_quota(Some(1)).unwrap(), 1);
        assert!(parse_quota(Some(0)).is_err());
        assert!(parse_quota(Some(201)).is_err());
    }
}

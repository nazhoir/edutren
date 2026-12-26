mod class_members;
mod group_roster;
pub mod report_extras;
pub mod report_publish;
pub mod setup;
pub mod subject_catalog;
pub mod timetable;
mod timetable_solver;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    classes, db::begin_tenant_tx, foundation_basic::ensure_foundation_basic_writable,
    middleware::AuthContext, registry::ScopeType, state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, DocumentPdfQrEngine, FieldError, KeysetQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

/// Read port for other modules: students of the home class (`PRIMARY_HOMEROOM`) whose homeroom
/// teacher is `employee_id`. Calling modules do not touch `edu_*` tables directly.
pub async fn homeroom_student_ids(
    pool: &sqlx::PgPool,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        r#"
        SELECT DISTINCT m.student_id
        FROM m_academic.edu_study_group_memberships m
        JOIN m_academic.edu_study_groups g ON g.id = m.study_group_id
        WHERE g.group_type = 'PRIMARY_HOMEROOM'
          AND g.homeroom_employee_id = $3
          AND g.scope_type = $1 AND g.scope_id = $2
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .fetch_all(pool)
    .await?)
}

/// Read port: a class owned by this module exists in that workspace.
pub async fn study_group_in_scope(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    group_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_study_groups
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(group_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: a schedule owned by this module exists in that workspace.
pub async fn schedule_in_scope(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    schedule_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_schedules
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        )",
    )
    .bind(schedule_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: the student is a class member (RLS filters the workspace).
pub async fn is_group_member(
    conn: &mut sqlx::PgConnection,
    group_id: Uuid,
    student_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM m_academic.edu_study_group_memberships
            WHERE study_group_id = $1 AND student_id = $2
        )",
    )
    .bind(group_id)
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Read port: every class the student is in (RLS filters the workspace).
pub async fn student_group_ids(
    conn: &mut sqlx::PgConnection,
    student_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT study_group_id FROM m_academic.edu_study_group_memberships WHERE student_id = $1",
    )
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Teaching hours & substitute hours of an employee in a date range (BR-SCH-02).
///
/// One schedule session matching `edu_schedule_matches_date` counts as 1 lesson
/// hour. Dates covered by another teacher are reassigned: the original teacher gets none,
/// the substitute teacher gets 1 hour.
#[derive(Debug, Default, Serialize)]
pub struct TeachingHourSummary {
    pub teaching_hours: i32,
    pub substitute_hours: i32,
}

pub async fn teaching_hours_for_period(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<TeachingHourSummary, AppError> {
    let teaching_hours: i32 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::int
        FROM generate_series($4::date, $5::date, interval '1 day') AS g(day)
        JOIN m_academic.edu_schedules s ON s.scope_type = $1 AND s.scope_id = $2
        JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
        LEFT JOIN m_academic.edu_schedule_substitutions sub
            ON sub.schedule_id = s.id AND sub.substitute_date = g.day::date
        WHERE s.employee_id = $3
          AND sub.id IS NULL
          AND edu_schedule_matches_date(
                g.day::date, s.day_of_week, s.schedule_mode, s.cycle_length,
                s.active_weeks, s.cycle_anchor_date, s.specific_dates, p.starts_on
              )
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    let substitute_hours: i32 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::int
        FROM m_academic.edu_schedule_substitutions sub
        WHERE sub.scope_type = $1 AND sub.scope_id = $2
          AND sub.substitute_employee_id = $3
          AND sub.substitute_date BETWEEN $4::date AND $5::date
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_one(&mut *conn)
    .await?;
    Ok(TeachingHourSummary {
        teaching_hours,
        substitute_hours,
    })
}

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(setup::router())
        .merge(report_extras::router())
        .merge(report_publish::router())
        .merge(subject_catalog::router())
        .merge(timetable::router())
        .route("/periods", get(list_periods).post(create_period))
        .route("/periods/{id}", axum::routing::patch(update_period))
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
            get(list_members)
                .post(join_group)
                .patch(class_members::save_class_members),
        )
        .route(
            "/study-groups/{id}/roster",
            get(class_members::show_class_roster),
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
            "/teaching-assignments",
            get(list_teaching_assignments).post(create_teaching_assignment),
        )
        .route(
            "/teaching-assignments/{id}/members",
            get(list_teaching_group_members).put(set_teaching_group_members),
        )
        .route(
            "/teaching-assignments/{id}/roster",
            get(group_roster::show_group_roster).put(group_roster::save_group_roster),
        )
        .route("/scores", get(list_all_scores))
        .route("/remedial-logs", get(list_remedial_logs))
        .route(
            "/report-templates",
            get(list_report_templates).post(create_report_template),
        )
        .route(
            "/report-cards",
            get(list_report_cards).post(create_report_card),
        )
        .route("/report-cards/{id}/dispensations", post(grant_dispensation))
        .route("/report-cards/{id}/print", get(report_card_print))
        .route(
            "/report-periods",
            get(list_report_periods).post(create_report_period),
        )
        .route(
            "/report-periods/{id}",
            get(get_report_period)
                .patch(update_report_period)
                .delete(delete_report_period),
        )
        .route("/report-periods/{id}/pdf", get(report_period_pdf))
}

/// Student & guardian portal routes: only own/children's grades, KHS, schedules, KRS, and report
/// cards. The actor identity always comes from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/grades", get(portal_grades))
        .route("/semesters", get(portal_semesters))
        .route("/schedules", get(portal_schedules))
        .route("/classes", get(portal_classes))
        .route("/krs", get(portal_krs))
        .route("/report-cards", get(portal_report_cards))
        .route("/report-cards/{id}/print", get(portal_report_card_print))
}

/// Lesson schedule of the class the student/child is enrolled in (supports per-subject group splits
/// and an optional `?date=YYYY-MM-DD` for cycle/flexible date schedules).
pub async fn portal_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<PortalScheduleFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let sql = format!(
        r#"
        SELECT to_jsonb(sc)
            || jsonb_build_object('group_label', a.group_label) AS row
        FROM m_academic.edu_schedules sc
        JOIN m_academic.edu_academic_periods p ON p.id = sc.period_id
        JOIN m_academic.edu_study_group_memberships m ON m.study_group_id = sc.study_group_id
        LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = sc.assignment_id
        WHERE sc.scope_type = $1 AND sc.scope_id = $2
          AND m.scope_type = $1 AND m.scope_id = $2
          AND {}
          AND (
              sc.assignment_id IS NULL
              OR NOT EXISTS (
                  SELECT 1 FROM m_academic.edu_teaching_group_members gm
                  WHERE gm.assignment_id = sc.assignment_id
              )
              OR EXISTS (
                  SELECT 1 FROM m_academic.edu_teaching_group_members gm
                  WHERE gm.assignment_id = sc.assignment_id AND gm.student_id = m.student_id
              )
          )
          AND (
              $4::date IS NULL
              OR edu_schedule_matches_date(
                    $4::date, sc.day_of_week, sc.schedule_mode, sc.cycle_length,
                    sc.active_weeks, sc.cycle_anchor_date, sc.specific_dates, p.starts_on
                 )
          )
        AND ($5::uuid IS NULL OR (sc.day_of_week, sc.starts_minute, sc.id) > (SELECT day_of_week, starts_minute, id FROM m_academic.edu_schedules WHERE id = $5))
        ORDER BY sc.day_of_week, sc.starts_minute, sc.id LIMIT $6
        "#,
        edutren_core::portal_self::owned_person("m")
    );
    let rows: Vec<Value> = sqlx::query_scalar(&sql)
        .bind(actor.scope_type.as_str())
        .bind(actor.scope_id)
        .bind(actor.person_id)
        .bind(filter.date)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

#[derive(Debug, Deserialize, Default)]
pub struct PortalScheduleFilter {
    pub date: Option<NaiveDate>,
}

/// Classes the student/child attends.
pub async fn portal_classes(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT DISTINCT ON (g.id) to_jsonb(g) AS row
            FROM m_academic.edu_study_groups g
            JOIN m_academic.edu_study_group_memberships m ON m.study_group_id = g.id
            WHERE g.scope_type = $1 AND g.scope_id = $2
              AND m.scope_type = $1 AND m.scope_id = $2
              AND {}
            ORDER BY g.id LIMIT 50
            "#,
            edutren_core::portal_self::owned_person("m")
        ),
    )
    .await
}

/// KRS of the student (and the guardian's children) in the active workspace.
pub async fn portal_krs(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let student_ids = edutren_core::portal_self::owned_student_ids(&state, &actor).await?;
    let limit = page.clamped_limit();
    let rows = mod_higher_ed::portal_krs_rows(
        &state.pool,
        actor.scope_type.as_str(),
        actor.scope_id,
        &student_ids,
        page.cursor,
        limit,
    )
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

/// Published report cards/semester report cards for the student/child.
pub async fn portal_report_cards(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<Value>>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(c) AS row
            FROM m_academic.rpt_cards c
            WHERE c.scope_type = $1 AND c.scope_id = $2
              AND c.status = 'PUBLISHED'
              AND {}
            ORDER BY c.created_at DESC LIMIT 50
            "#,
            edutren_core::portal_self::owned_person("c")
        ),
    )
    .await
}

/// Assessment scores of the student/child, with the subject and component they belong to.
pub async fn portal_grades(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_scalar::<_, Value>(
        r#"
        SELECT jsonb_build_object(
                   'id', g.id, 'component_id', g.component_id, 'student_id', g.student_id,
                   'score', g.score::float8, 'letter', g.letter, 'narrative', g.narrative,
                   'status', g.status, 'created_at', g.created_at, 'mark', g.mark,
                   'subject', c.subject, 'component_name', c.name, 'kktp', c.kktp)
        FROM m_academic.grd_scores g
        JOIN m_academic.grd_components c ON c.id = g.component_id
        WHERE g.scope_type = $1 AND g.scope_id = $2
          AND (g.person_id = $3
               OR g.person_id IN (
                   SELECT student_person_id FROM core_guardianships WHERE guardian_person_id = $3))
        AND ($4::uuid IS NULL OR (g.created_at, g.id) < (SELECT created_at, id FROM m_academic.grd_scores WHERE id = $4))
        ORDER BY g.created_at DESC, g.id DESC LIMIT $5
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

pub async fn portal_semesters(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = mod_higher_ed::portal_semester_rows(
        &state.pool,
        &actor.scope_type,
        actor.scope_id,
        actor.person_id,
        page.cursor,
        limit,
    )
    .await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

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

const PERIOD_COLUMNS: &str =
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

/// Semester is only `GANJIL`/`GENAP` (any case); empty means no semester.
fn parse_semester(raw: Option<&str>) -> Result<Option<String>, AppError> {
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

fn semester_label(code: &str) -> &'static str {
    match code {
        "GANJIL" => "Ganjil",
        _ => "Genap",
    }
}

pub async fn list_periods(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PeriodRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let limit = page.clamped_limit();
    // The keyset cursor row is read with the same scope filter as the page itself.
    let rows = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE {}
           AND ($4::uuid IS NULL OR (starts_on, id) < (
                SELECT starts_on, id FROM m_academic.edu_academic_periods
                 WHERE id = $4
                   AND ((scope_type = $1 AND scope_id = $2)
                        OR ($3::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $3))))
         ORDER BY starts_on DESC, id DESC LIMIT $5",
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

pub async fn create_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePeriodRequest>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let starts_on = parse_date(&req.starts_on, "Tanggal mulai")?;
    let ends_on = parse_date(&req.ends_on, "Tanggal selesai")?;
    if ends_on <= starts_on {
        return Err(AppError::validation(
            "ACADEMIC_PERIOD_RANGE_INVALID",
            Some("FR-EDU-04"),
            "Tanggal selesai harus setelah tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: req.ends_on,
            }],
        ));
    }
    let semester = parse_semester(req.semester.as_deref())?;
    if semester.is_some() && req.academic_year_id.is_none() {
        return Err(AppError::validation(
            "ACADEMIC_YEAR_REQUIRED",
            Some("FR-EDU-04"),
            "Pilih tahun ajaran lebih dulu untuk semester ini.",
            vec![FieldError {
                field: "academic_year_id".to_string(),
                issue: "Wajib dipilih bila semester diisi.".to_string(),
            }],
        ));
    }

    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    let mut year_name: Option<String> = None;
    let mut year_scope: Option<String> = None;
    if let Some(year_id) = req.academic_year_id {
        let year: Option<(String, NaiveDate, NaiveDate, String)> = sqlx::query_as(
            "SELECT name, starts_on, ends_on, scope_type FROM m_academic.edu_academic_years
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                OR ($4::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(year_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((name, year_starts, year_ends, scope)) = year else {
            return Err(AppError::validation(
                "ACADEMIC_YEAR_NOT_FOUND",
                Some("FR-EDU-04"),
                "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
                vec![FieldError {
                    field: "academic_year_id".to_string(),
                    issue: "Tidak ditemukan.".to_string(),
                }],
            ));
        };
        if starts_on < year_starts || ends_on > year_ends {
            return Err(AppError::validation(
                "ACADEMIC_PERIOD_OUTSIDE_YEAR",
                Some("FR-EDU-04"),
                "Rentang semester harus berada di dalam rentang tahun ajaran.",
                vec![FieldError {
                    field: "starts_on".to_string(),
                    issue: format!("{year_starts} s.d. {year_ends}"),
                }],
            ));
        }
        year_name = Some(name);
        year_scope = Some(scope);
    }

    // The name is built from the academic year + semester so it is not typed twice.
    let requested_name = req.name.as_deref().unwrap_or("");
    let name = match (year_name.as_deref(), semester.as_deref()) {
        (Some(year), Some(code)) if requested_name.trim().is_empty() => {
            format!("{year} {}", semester_label(code))
        }
        _ => clean_text(requested_name, 60).ok_or_else(|| invalid_period_name(requested_name))?,
    };
    if name.chars().count() > 60 {
        return Err(invalid_period_name(&name));
    }

    if req.is_active {
        sqlx::query(
            r#"
            UPDATE m_academic.edu_academic_periods SET is_active = FALSE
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
        INSERT INTO m_academic.edu_academic_periods
            (id, scope_type, scope_id, name, starts_on, ends_on, is_active, academic_year_id, semester)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .bind(req.is_active)
    .bind(req.academic_year_id)
    .bind(semester.as_deref())
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_PERIOD_DUPLICATE",
            Some("FR-EDU-04"),
            "Semester atau periode ini sudah ada: nama yang sama, atau semester yang sama pada tahun ajaran itu.",
        ));
    }
    if req.is_active
        && let Some(year_id) = req.academic_year_id
        && year_scope.as_deref() == Some(scope_type.as_str())
    {
        setup::activate_year_tx(&mut tx, scope_type.as_str(), scope_id, year_id).await?;
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct UpdatePeriodRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub starts_on: Option<String>,
    #[serde(default)]
    pub ends_on: Option<String>,
    #[serde(default)]
    pub academic_year_id: Option<Uuid>,
    #[serde(default)]
    pub semester: Option<String>,
}

/// Change a semester/period. When the academic year or semester changes and no name is sent,
/// the name is rebuilt so it still matches both.
pub async fn update_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePeriodRequest>,
) -> Result<Json<ApiResponse<PeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let current = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan.",
        )
    })?;

    let starts_on = match req.starts_on.as_deref() {
        Some(raw) => parse_date(raw, "Tanggal mulai")?,
        None => current.starts_on,
    };
    let ends_on = match req.ends_on.as_deref() {
        Some(raw) => parse_date(raw, "Tanggal selesai")?,
        None => current.ends_on,
    };
    if ends_on <= starts_on {
        return Err(AppError::validation(
            "ACADEMIC_PERIOD_RANGE_INVALID",
            Some("FR-EDU-04"),
            "Tanggal selesai harus setelah tanggal mulai.",
            vec![FieldError {
                field: "ends_on".to_string(),
                issue: ends_on.to_string(),
            }],
        ));
    }
    let semester = match req.semester.as_deref() {
        Some(raw) => parse_semester(Some(raw))?,
        None => current.semester.clone(),
    };
    let year_id = req.academic_year_id.or(current.academic_year_id);
    if semester.is_some() && year_id.is_none() {
        return Err(AppError::validation(
            "ACADEMIC_YEAR_REQUIRED",
            Some("FR-EDU-04"),
            "Pilih tahun ajaran lebih dulu untuk semester ini.",
            vec![FieldError {
                field: "academic_year_id".to_string(),
                issue: "Wajib dipilih bila semester diisi.".to_string(),
            }],
        ));
    }
    let mut year_name: Option<String> = None;
    if let Some(year_id) = year_id {
        let year: Option<(String, NaiveDate, NaiveDate)> = sqlx::query_as(
            "SELECT name, starts_on, ends_on FROM m_academic.edu_academic_years
             WHERE id = $1 AND ((scope_type = $2 AND scope_id = $3)
                OR ($4::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $4))",
        )
        .bind(year_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(foundation_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((name, year_starts, year_ends)) = year else {
            return Err(AppError::validation(
                "ACADEMIC_YEAR_NOT_FOUND",
                Some("FR-EDU-04"),
                "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
                vec![FieldError {
                    field: "academic_year_id".to_string(),
                    issue: "Tidak ditemukan.".to_string(),
                }],
            ));
        };
        if starts_on < year_starts || ends_on > year_ends {
            return Err(AppError::validation(
                "ACADEMIC_PERIOD_OUTSIDE_YEAR",
                Some("FR-EDU-04"),
                "Rentang semester harus berada di dalam rentang tahun ajaran.",
                vec![FieldError {
                    field: "starts_on".to_string(),
                    issue: format!("{year_starts} s.d. {year_ends}"),
                }],
            ));
        }
        year_name = Some(name);
    }
    let relinked = year_id != current.academic_year_id || semester != current.semester;
    let name = match req.name.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(explicit) => clean_text(explicit, 60).ok_or_else(|| invalid_period_name(explicit))?,
        None if relinked => match (year_name.as_deref(), semester.as_deref()) {
            (Some(year), Some(code)) => format!("{year} {}", semester_label(code)),
            _ => current.name.clone(),
        },
        None => current.name.clone(),
    };
    if name.chars().count() > 60 {
        return Err(invalid_period_name(&name));
    }

    let updated = sqlx::query(
        "UPDATE m_academic.edu_academic_periods
            SET name = $4, starts_on = $5, ends_on = $6, academic_year_id = $7, semester = $8
          WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(starts_on)
    .bind(ends_on)
    .bind(year_id)
    .bind(semester.as_deref())
    .execute(&mut *tx)
    .await;
    match updated {
        Ok(_) => {}
        Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23505") => {
            return Err(AppError::conflict(
                "ACADEMIC_PERIOD_DUPLICATE",
                Some("FR-EDU-04"),
                "Semester atau periode ini sudah ada: nama yang sama, atau semester yang sama pada tahun ajaran itu.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_periods")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(Option<Uuid>, Option<String>)> = sqlx::query_as(
        r#"
        SELECT p.academic_year_id, y.scope_type
        FROM m_academic.edu_academic_periods p
        LEFT JOIN m_academic.edu_academic_years y ON y.id = p.academic_year_id
        WHERE p.id = $1 AND p.scope_type = $2 AND p.scope_id = $3 FOR UPDATE OF p
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((year_id, year_scope)) = found else {
        return Err(AppError::not_found(
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Periode akademik tidak ditemukan.",
        ));
    };

    // Deactivate first: the partial unique index is checked per row, so a single
    // UPDATE that flips one row on before another goes off would collide.
    sqlx::query(
        r#"
        UPDATE m_academic.edu_academic_periods SET is_active = FALSE
        WHERE scope_type = $1 AND scope_id = $2 AND is_active
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE m_academic.edu_academic_periods SET is_active = TRUE
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    // The active semester is always in the active academic year of the same workspace.
    // Foundation academic years are still controlled by the Foundation.
    if let Some(year_id) = year_id
        && year_scope.as_deref() == Some(scope_type.as_str())
    {
        setup::activate_year_tx(&mut tx, scope_type.as_str(), scope_id, year_id).await?;
    }

    let row = sqlx::query_as::<_, PeriodRow>(&format!(
        "SELECT {PERIOD_COLUMNS} FROM m_academic.edu_academic_periods
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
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
               g.group_type, g.specialization_id, g.curriculum_id, g.homeroom_employee_id, g.quota,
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
    if let Some(employee_id) = req.homeroom_employee_id {
        let found =
            edutren_core::people::employee_in_scope(&mut *tx, scope_type, scope_id, employee_id)
                .await?;
        if !found {
            return Err(AppError::not_found(
                "ACADEMIC_HOMEROOM_NOT_FOUND",
                "Guru wali kelas tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_study_groups
            (id, scope_type, scope_id, period_id, grade_level_id, name, group_type,
             specialization_id, curriculum_id, homeroom_employee_id, quota)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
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

/// Like [`scoped_exists`], and also finds basic data an institution inherits from its
/// foundation (K-60: semesters, subjects).
async fn basic_exists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &str,
    id: Uuid,
    auth: &AuthContext,
) -> Result<bool, AppError> {
    let (scope_type, scope_id, foundation_id) = setup::basic_read_scopes(auth)?;
    if table == "m_academic.edu_subjects" {
        return edutren_core::refs::reference_in_scope(
            &mut **tx,
            "subjects",
            scope_type,
            scope_id,
            foundation_id,
            id,
        )
        .await;
    }
    if scoped_exists(tx, table, id, scope_type.as_str(), scope_id).await? {
        return Ok(true);
    }
    match foundation_id {
        Some(foundation) => scoped_exists(tx, table, id, "FOUNDATION", foundation).await,
        None => Ok(false),
    }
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

fn resolve_minutes(
    clock: Option<&str>,
    minutes: Option<i16>,
    field: &'static str,
) -> Result<i16, AppError> {
    if let Some(raw) = clock.map(str::trim).filter(|s| !s.is_empty()) {
        return parse_minutes(raw, field);
    }
    if let Some(m) = minutes {
        if !(0..=1440).contains(&m) {
            return Err(AppError::validation(
                "ACADEMIC_TIME_INVALID",
                Some("FR-EDU-05"),
                format!("{field} harus 0..1440 menit."),
                vec![FieldError {
                    field: field.to_string(),
                    issue: m.to_string(),
                }],
            ));
        }
        return Ok(m);
    }
    Err(AppError::validation(
        "ACADEMIC_TIME_INVALID",
        Some("FR-EDU-05"),
        format!("{field} wajib diisi (HH:MM atau menit)."),
        vec![FieldError {
            field: field.to_string(),
            issue: String::new(),
        }],
    ))
}

#[derive(Debug, Deserialize, Default)]
pub struct ScheduleFilter {
    pub period_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateScheduleRequest {
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    pub assignment_id: Option<Uuid>,
    pub day_of_week: i16,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub starts_minute: Option<i16>,
    pub ends_minute: Option<i16>,
    pub room: Option<String>,
    #[serde(default)]
    pub room_shared: bool,
    pub schedule_mode: Option<String>,
    pub cycle_length: Option<i16>,
    pub active_weeks: Option<Vec<i16>>,
    pub cycle_anchor_date: Option<NaiveDate>,
    pub specific_dates: Option<Vec<NaiveDate>>,
    pub week_label: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ScheduleRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub study_group_id: Uuid,
    pub subject: String,
    pub employee_id: Option<Uuid>,
    /// Sent along because most roles that read the timetable may not list employees.
    #[sqlx(default)]
    pub employee_name: Option<String>,
    pub assignment_id: Option<Uuid>,
    pub group_label: Option<String>,
    pub day_of_week: i16,
    pub starts_at: String,
    pub ends_at: String,
    pub starts_minute: i16,
    pub ends_minute: i16,
    pub room: Option<String>,
    pub room_shared: bool,
    pub schedule_mode: String,
    pub cycle_length: i16,
    pub active_weeks: Value,
    pub cycle_anchor_date: Option<NaiveDate>,
    pub specific_dates: Value,
    pub week_label: Option<String>,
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
    s.id, s.period_id, s.study_group_id, s.subject, s.employee_id, s.assignment_id,
    a.group_label, s.day_of_week,
    lpad((s.starts_minute / 60)::text, 2, '0') || ':' || lpad((s.starts_minute % 60)::text, 2, '0') AS starts_at,
    lpad((s.ends_minute / 60)::text, 2, '0') || ':' || lpad((s.ends_minute % 60)::text, 2, '0') AS ends_at,
    s.starts_minute, s.ends_minute, s.room, s.room_shared, s.schedule_mode, s.cycle_length, s.active_weeks, s.cycle_anchor_date,
    s.specific_dates, s.week_label, s.created_at
"#;

async fn name_schedule_teachers(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope: &str,
    scope_id: Uuid,
    rows: &mut [ScheduleRow],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = rows.iter().filter_map(|r| r.employee_id).collect();
    let names: std::collections::HashMap<Uuid, String> =
        edutren_core::people::employee_labels(&mut **tx, scope, scope_id, &ids)
            .await?
            .into_iter()
            .collect();
    for row in rows {
        row.employee_name = row.employee_id.and_then(|id| names.get(&id).cloned());
    }
    Ok(())
}

pub async fn list_schedules(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ScheduleFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScheduleRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let sql = format!(
        "SELECT {SCHEDULE_COLUMNS} FROM m_academic.edu_schedules s
         JOIN m_academic.edu_academic_periods p ON p.id = s.period_id
         LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = s.assignment_id
         WHERE s.scope_type = $1 AND s.scope_id = $2
           AND ($3::uuid IS NULL OR s.period_id = $3)
           AND ($4::uuid IS NULL OR s.study_group_id = $4)
           AND ($5::uuid IS NULL OR s.employee_id = $5)
           AND (
               $6::date IS NULL
               OR edu_schedule_matches_date(
                    $6::date, s.day_of_week, s.schedule_mode, s.cycle_length,
                    s.active_weeks, s.cycle_anchor_date, s.specific_dates, p.starts_on
                  )
           )
         AND ($7::uuid IS NULL OR (s.day_of_week, s.starts_minute, s.id) > (SELECT day_of_week, starts_minute, id FROM m_academic.edu_schedules WHERE id = $7))
        ORDER BY s.day_of_week, s.starts_minute, s.id LIMIT $8"
    );
    let mut rows = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.period_id)
        .bind(filter.study_group_id)
        .bind(filter.employee_id)
        .bind(filter.date)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    name_schedule_teachers(&mut tx, scope_type.as_str(), scope_id, &mut rows).await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_schedule(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateScheduleRequest>,
) -> Result<Json<ApiResponse<ScheduleRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    timetable::require_scheduler(&auth)?;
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
    let starts_minute = resolve_minutes(req.starts_at.as_deref(), req.starts_minute, "starts_at")?;
    let ends_minute = resolve_minutes(req.ends_at.as_deref(), req.ends_minute, "ends_at")?;
    if ends_minute <= starts_minute {
        return Err(AppError::validation(
            "ACADEMIC_TIME_RANGE_INVALID",
            Some("FR-EDU-05"),
            "ends_at harus setelah starts_at.",
            vec![FieldError {
                field: "ends_at".to_string(),
                issue: req
                    .ends_at
                    .clone()
                    .unwrap_or_else(|| ends_minute.to_string()),
            }],
        ));
    }

    let schedule_mode = match req.schedule_mode.as_deref() {
        None => "EVERY_WEEK".to_string(),
        Some(value) => parse_allowed(
            value,
            &["EVERY_WEEK", "CYCLE", "CUSTOM_DATES"],
            "ACADEMIC_SCHEDULE_MODE_INVALID",
            "schedule_mode",
        )?
        .to_string(),
    };
    let cycle_length = req
        .cycle_length
        .unwrap_or(if schedule_mode == "CYCLE" { 2 } else { 1 });
    if !(1..=52).contains(&cycle_length) {
        return Err(AppError::validation(
            "ACADEMIC_CYCLE_LENGTH_INVALID",
            Some("FR-EDU-05"),
            "cycle_length harus antara 1 dan 52 pekan.",
            vec![FieldError {
                field: "cycle_length".to_string(),
                issue: cycle_length.to_string(),
            }],
        ));
    }
    let mut active_weeks = req.active_weeks.clone().unwrap_or_else(|| vec![1]);
    active_weeks.sort_unstable();
    active_weeks.dedup();
    if schedule_mode != "CUSTOM_DATES"
        && (active_weeks.is_empty() || active_weeks.iter().any(|&w| w < 1 || w > cycle_length))
    {
        return Err(AppError::validation(
            "ACADEMIC_ACTIVE_WEEKS_INVALID",
            Some("FR-EDU-05"),
            "active_weeks harus berisi nomor pekan 1..cycle_length.",
            vec![FieldError {
                field: "active_weeks".to_string(),
                issue: format!("{active_weeks:?}"),
            }],
        ));
    }
    if active_weeks.is_empty() {
        active_weeks.push(1);
    }
    let specific_dates = req.specific_dates.clone().unwrap_or_default();
    if schedule_mode == "CUSTOM_DATES" && specific_dates.is_empty() {
        return Err(AppError::validation(
            "ACADEMIC_SPECIFIC_DATES_REQUIRED",
            Some("FR-EDU-05"),
            "specific_dates wajib diisi jika schedule_mode adalah CUSTOM_DATES.",
            vec![FieldError {
                field: "specific_dates".to_string(),
                issue: "[]".to_string(),
            }],
        ));
    }
    let week_label = match req
        .week_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(clean_text(raw, 60).ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_WEEK_LABEL_INVALID",
                Some("FR-EDU-05"),
                "week_label maksimal 60 karakter.",
                vec![FieldError {
                    field: "week_label".to_string(),
                    issue: raw.to_string(),
                }],
            )
        })?),
        None => None,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let group_period: Option<Uuid> = sqlx::query_scalar(
        "SELECT period_id FROM m_academic.edu_study_groups WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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
            "m_employees.mod_employees",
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
    if let Some(assignment_id) = req.assignment_id {
        let a_row: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
            "SELECT period_id, study_group_id, employee_id
             FROM m_academic.edu_teaching_assignments
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(assignment_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((a_period, a_group, a_emp)) = a_row else {
            return Err(AppError::not_found(
                "ACADEMIC_ASSIGNMENT_NOT_FOUND",
                "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
            ));
        };
        if a_period != req.period_id || a_group != req.study_group_id {
            return Err(AppError::validation(
                "ACADEMIC_ASSIGNMENT_MISMATCH",
                Some("FR-EDU-05"),
                "Penugasan mengajar harus sesuai dengan periode dan rombel jadwal.",
                vec![FieldError {
                    field: "assignment_id".to_string(),
                    issue: assignment_id.to_string(),
                }],
            ));
        }
        if let Some(emp) = req.employee_id
            && emp != a_emp
        {
            return Err(AppError::validation(
                "ACADEMIC_ASSIGNMENT_TEACHER_MISMATCH",
                Some("FR-EDU-05"),
                "Guru pada jadwal harus sama dengan guru pada penugasan yang dipilih.",
                vec![FieldError {
                    field: "employee_id".to_string(),
                    issue: emp.to_string(),
                }],
            ));
        }
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.edu_schedules
            (id, scope_type, scope_id, period_id, study_group_id, subject, employee_id,
             assignment_id, day_of_week, starts_minute, ends_minute, room,
             schedule_mode, cycle_length, active_weeks, cycle_anchor_date, specific_dates, week_label,
             room_shared)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.study_group_id)
    .bind(&subject)
    .bind(req.employee_id)
    .bind(req.assignment_id)
    .bind(req.day_of_week)
    .bind(starts_minute)
    .bind(ends_minute)
    .bind(req.room.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&schedule_mode)
    .bind(cycle_length)
    .bind(json!(active_weeks))
    .bind(req.cycle_anchor_date)
    .bind(json!(specific_dates))
    .bind(week_label)
    .bind(req.room_shared)
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(err)
            if err
                .as_database_error()
                .is_some_and(|db| db.constraint() == Some(timetable::ROOM_CLASH)) =>
        {
            return Err(timetable::clash_error(err));
        }
        Err(sqlx::Error::Database(db))
            if matches!(
                db.constraint(),
                Some("ex_edu_schedule_teacher") | Some("ex_edu_schedule_group")
            ) || db.code().as_deref() == Some("23P01") =>
        {
            return Err(AppError::conflict(
                "ACADEMIC_SCHEDULE_CONFLICT",
                Some("FR-EDU-05"),
                "Jadwal bentrok dengan guru atau rombel lain pada jam, pekan, dan kelompok yang sama.",
            ));
        }
        Err(err) => return Err(err.into()),
    }

    let sql = format!(
        "SELECT {SCHEDULE_COLUMNS} FROM m_academic.edu_schedules s
         LEFT JOIN m_academic.edu_teaching_assignments a ON a.id = s.assignment_id
         WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3"
    );
    let mut row = sqlx::query_as::<_, ScheduleRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    name_schedule_teachers(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        std::slice::from_mut(&mut row),
    )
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
    timetable::require_scheduler(&auth)?;
    let substitute_date = parse_date(&req.substitute_date, "substitute_date")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.edu_schedules",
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
        "m_employees.mod_employees",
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
        INSERT INTO m_academic.edu_schedule_substitutions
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
        FROM m_academic.edu_schedule_substitutions WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
    pub kind: Option<String>,
    pub objective_code: Option<String>,
    pub assessed_on: Option<NaiveDate>,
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
    pub kind: Option<String>,
    pub objective_code: Option<String>,
    pub assessed_on: Option<NaiveDate>,
}

pub async fn list_components(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ComponentFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ComponentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ComponentRow>(
        r#"
        SELECT id, study_group_id, subject, name, weight_pct, kktp, remedial_policy, created_at, kind, objective_code, assessed_on
        FROM m_academic.grd_components
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR study_group_id = $3)
        AND ($4::uuid IS NULL OR (subject, name, id) > (SELECT subject, name, id FROM m_academic.grd_components WHERE id = $4))
        ORDER BY subject, name, id LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.study_group_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_component(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateComponentRequest>,
) -> Result<Json<ApiResponse<ComponentRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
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
        Some(value) => normalize_remedial_policy(value).ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_REMEDIAL_POLICY_INVALID",
                Some("FR-EDU-06"),
                "remedial_policy tidak dikenal.",
                vec![FieldError {
                    field: "remedial_policy".to_string(),
                    issue: value.to_string(),
                }],
            )
        })?,
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.edu_study_groups",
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
        INSERT INTO m_academic.grd_components
            (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp, remedial_policy, kind, objective_code, assessed_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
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
    .bind(edutren_core::input::optional_text(req.kind.as_deref(), "kind", 20)?.map(|v| v.to_ascii_uppercase()))
    .bind(edutren_core::input::optional_text(req.objective_code.as_deref(), "objective_code", 40)?)
    .bind(req.assessed_on)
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
        SELECT id, study_group_id, subject, name, weight_pct, kktp, remedial_policy, created_at, kind, objective_code, assessed_on
        FROM m_academic.grd_components WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
    pub mark: Option<String>,
}

pub async fn list_scores(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScoreRow>>, AppError> {
    require_read_permission(&auth, &[Permission::TeachingRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, component_id, student_id, score::float8 AS score, letter, narrative, status, created_at, mark
        FROM m_academic.grd_scores
        WHERE component_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (student_id, id) > (SELECT student_id, id FROM m_academic.grd_scores WHERE id = $4))
        ORDER BY student_id, id LIMIT $5
        "#,
    )
    .bind(component_id)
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
pub struct ScoreFilter {
    pub component_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

pub async fn list_all_scores(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ScoreFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ScoreRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, component_id, student_id, score::float8 AS score, letter, narrative, status, created_at, mark
        FROM m_academic.grd_scores
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR component_id = $3)
          AND ($4::uuid IS NULL OR student_id = $4)
        AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.grd_scores WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.component_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Deserialize)]
pub struct RemedialFilter {
    pub score_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
}

/// A mark that was changed after the first one: what it was, what was entered, what it became.
#[derive(Debug, Serialize, FromRow)]
pub struct RemedialRow {
    pub id: Uuid,
    pub score_id: Uuid,
    pub student_id: Uuid,
    pub component_id: Uuid,
    pub previous_score: f64,
    /// The mark of this attempt, before the remedial policy of the component.
    pub raw_score: f64,
    pub new_score: f64,
    pub note: Option<String>,
    pub source_type: String,
    pub created_at: DateTime<Utc>,
}

/// The first mark of a pupil is logged too, but it is not a remedial and stays out of this list.
pub async fn list_remedial_logs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<RemedialFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<RemedialRow>>, AppError> {
    require_permission(&auth, Permission::TeachingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RemedialRow>(
        r#"
        SELECT l.id, l.score_id, s.student_id, s.component_id,
               l.previous_score::float8 AS previous_score, l.raw_score::float8 AS raw_score,
               l.new_score::float8 AS new_score, l.note, l.source_type, l.created_at
        FROM m_academic.grd_remedial_logs l
        JOIN m_academic.grd_scores s ON s.id = l.score_id
        WHERE l.scope_type = $1 AND l.scope_id = $2
          AND ($3::uuid IS NULL OR l.score_id = $3)
          AND ($4::uuid IS NULL OR s.student_id = $4)
          AND EXISTS (SELECT 1 FROM m_academic.grd_remedial_logs e
                      WHERE e.score_id = l.score_id AND (e.created_at, e.id) < (l.created_at, l.id))
        AND ($5::uuid IS NULL OR (l.created_at, l.id) < (SELECT created_at, id FROM m_academic.grd_remedial_logs WHERE id = $5))
        ORDER BY l.created_at DESC, l.id DESC LIMIT $6
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.score_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Deserialize, Default)]
pub struct TeachingAssignmentFilter {
    pub period_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTeachingAssignmentRequest {
    pub period_id: Uuid,
    pub employee_id: Uuid,
    pub subject_id: Uuid,
    pub study_group_id: Uuid,
    pub weekly_hours: i32,
    pub sk_number: Option<String>,
    pub group_label: Option<String>,
    pub student_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct SetTeachingGroupMembersRequest {
    pub student_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TeachingAssignmentRow {
    pub id: Uuid,
    pub period_id: Uuid,
    pub employee_id: Uuid,
    pub subject_id: Uuid,
    pub study_group_id: Uuid,
    pub weekly_hours: i32,
    pub sk_number: Option<String>,
    pub group_label: Option<String>,
    pub member_count: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TeachingGroupMemberRow {
    pub id: Uuid,
    pub assignment_id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub nis: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_teaching_assignments(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<TeachingAssignmentFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<TeachingAssignmentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TeachingAssignmentRow>(
        r#"
        SELECT a.id, a.period_id, a.employee_id, a.subject_id, a.study_group_id, a.weekly_hours,
               a.sk_number, a.group_label,
               (SELECT COUNT(*) FROM m_academic.edu_teaching_group_members m WHERE m.assignment_id = a.id) AS member_count,
               a.status, a.created_at
        FROM m_academic.edu_teaching_assignments a
        WHERE a.scope_type = $1 AND a.scope_id = $2
          AND ($3::uuid IS NULL OR a.period_id = $3)
          AND ($4::uuid IS NULL OR a.employee_id = $4)
          AND ($5::uuid IS NULL OR a.study_group_id = $5)
          AND ($6::uuid IS NULL OR a.subject_id = $6)
        AND ($7::uuid IS NULL OR (a.created_at, a.id) < (SELECT created_at, id FROM m_academic.edu_teaching_assignments WHERE id = $7))
        ORDER BY a.created_at DESC, a.id DESC LIMIT $8
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(filter.employee_id)
    .bind(filter.study_group_id)
    .bind(filter.subject_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn apply_teaching_group_members(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    assignment_id: Uuid,
    study_group_id: Uuid,
    student_ids: &[Uuid],
) -> Result<(), AppError> {
    let mut unique_ids = student_ids.to_vec();
    unique_ids.sort_unstable();
    unique_ids.dedup();

    sqlx::query(
        "DELETE FROM m_academic.edu_teaching_group_members
         WHERE assignment_id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type)
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;

    for student_id in unique_ids {
        let in_membership: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM m_academic.edu_study_group_memberships m
                 WHERE m.study_group_id = $1 AND m.student_id = $2
                   AND m.scope_type = $3 AND m.scope_id = $4
             )",
        )
        .bind(study_group_id)
        .bind(student_id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_one(&mut **tx)
        .await?;
        let in_group = in_membership
            || edutren_core::people::student_homeroom_is(
                &mut **tx,
                scope_type,
                scope_id,
                student_id,
                study_group_id,
            )
            .await?;
        if !in_group {
            return Err(AppError::validation(
                "ACADEMIC_STUDENT_NOT_IN_GROUP",
                Some("FR-EDU-05"),
                "Siswa harus terdaftar sebagai anggota rombel terkait.",
                vec![FieldError {
                    field: "student_ids".to_string(),
                    issue: student_id.to_string(),
                }],
            ));
        }

        let inserted = sqlx::query(
            "INSERT INTO m_academic.edu_teaching_group_members
                (id, scope_type, scope_id, assignment_id, student_id)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type)
        .bind(scope_id)
        .bind(assignment_id)
        .bind(student_id)
        .execute(&mut **tx)
        .await;
        match inserted {
            Ok(_) => {}
            Err(sqlx::Error::Database(db)) if db.code().as_deref() == Some("23P01") => {
                return Err(AppError::conflict(
                    "ACADEMIC_GROUP_MEMBER_CONFLICT",
                    Some("FR-EDU-05"),
                    db.message(),
                ));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

pub async fn create_teaching_assignment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTeachingAssignmentRequest>,
) -> Result<Json<ApiResponse<TeachingAssignmentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.weekly_hours < 0 {
        return Err(AppError::validation(
            "ACADEMIC_WEEKLY_HOURS_INVALID",
            Some("FR-EDU-05"),
            "weekly_hours tidak boleh negatif.",
            vec![FieldError {
                field: "weekly_hours".to_string(),
                issue: req.weekly_hours.to_string(),
            }],
        ));
    }
    let group_label = match req
        .group_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(clean_text(raw, 40).ok_or_else(|| {
            AppError::validation(
                "ACADEMIC_GROUP_LABEL_INVALID",
                Some("FR-EDU-05"),
                "group_label maksimal 40 karakter.",
                vec![FieldError {
                    field: "group_label".to_string(),
                    issue: raw.to_string(),
                }],
            )
        })?),
        None => None,
    };
    let sk_number = req
        .sk_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>());

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for (table, id, field) in [
        (
            "m_academic.edu_academic_periods",
            req.period_id,
            "period_id",
        ),
        ("m_employees.mod_employees", req.employee_id, "employee_id"),
        ("m_academic.edu_subjects", req.subject_id, "subject_id"),
        (
            "m_academic.edu_study_groups",
            req.study_group_id,
            "study_group_id",
        ),
    ] {
        let inherited = matches!(field, "period_id" | "subject_id");
        let found = if inherited {
            basic_exists(&mut tx, table, id, &auth).await?
        } else {
            scoped_exists(&mut tx, table, id, scope_type.as_str(), scope_id).await?
        };
        if !found {
            return Err(AppError::not_found(
                "ACADEMIC_REFERENCE_NOT_FOUND",
                format!("{field} tidak ditemukan pada ruang kerja ini."),
            ));
        }
    }

    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_academic.edu_teaching_assignments
            (id, scope_type, scope_id, period_id, employee_id, subject_id, study_group_id,
             weekly_hours, sk_number, group_label)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.period_id)
    .bind(req.employee_id)
    .bind(req.subject_id)
    .bind(req.study_group_id)
    .bind(req.weekly_hours)
    .bind(&sk_number)
    .bind(&group_label)
    .execute(&mut *tx)
    .await?;

    if let Some(student_ids) = &req.student_ids {
        apply_teaching_group_members(
            &mut tx,
            scope_type.as_str(),
            scope_id,
            id,
            req.study_group_id,
            student_ids,
        )
        .await?;
    }

    let row = sqlx::query_as::<_, TeachingAssignmentRow>(
        r#"
        SELECT a.id, a.period_id, a.employee_id, a.subject_id, a.study_group_id, a.weekly_hours,
               a.sk_number, a.group_label,
               (SELECT COUNT(*) FROM m_academic.edu_teaching_group_members m WHERE m.assignment_id = a.id) AS member_count,
               a.status, a.created_at
        FROM m_academic.edu_teaching_assignments a
        WHERE a.id = $1 AND a.scope_type = $2 AND a.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_teaching_group_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<TeachingGroupMemberRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !scoped_exists(
        &mut tx,
        "m_academic.edu_teaching_assignments",
        assignment_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_ASSIGNMENT_NOT_FOUND",
            "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let rows = teaching_group_members_in(&mut tx, scope_type, scope_id, assignment_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn teaching_group_members_in(
    conn: &mut sqlx::PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    assignment_id: Uuid,
) -> Result<Vec<TeachingGroupMemberRow>, AppError> {
    let base: Vec<(Uuid, Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT m.id, m.assignment_id, m.student_id, m.created_at
         FROM m_academic.edu_teaching_group_members m
         WHERE m.assignment_id = $1 AND m.scope_type = $2 AND m.scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *conn)
    .await?;
    let ids: Vec<Uuid> = base
        .iter()
        .map(|(_, _, student_id, _)| *student_id)
        .collect();
    let labels = edutren_core::people::student_labels(&mut *conn, scope_type, scope_id, &ids)
        .await?
        .into_iter()
        .map(|(id, name, nis)| (id, (name, nis)))
        .collect::<std::collections::HashMap<_, _>>();
    let mut rows: Vec<TeachingGroupMemberRow> = base
        .into_iter()
        .filter_map(|(id, assignment_id, student_id, created_at)| {
            let (full_name, nis) = labels.get(&student_id)?.clone();
            Some(TeachingGroupMemberRow {
                id,
                assignment_id,
                student_id,
                full_name,
                nis,
                created_at,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.full_name.cmp(&b.full_name));
    Ok(rows)
}

pub async fn set_teaching_group_members(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(assignment_id): Path<Uuid>,
    Json(req): Json<SetTeachingGroupMembersRequest>,
) -> Result<Json<ApiResponse<Vec<TeachingGroupMemberRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let study_group_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT study_group_id FROM m_academic.edu_teaching_assignments
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(assignment_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(study_group_id) = study_group_id else {
        return Err(AppError::not_found(
            "ACADEMIC_ASSIGNMENT_NOT_FOUND",
            "Penugasan mengajar tidak ditemukan pada ruang kerja ini.",
        ));
    };

    apply_teaching_group_members(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        assignment_id,
        study_group_id,
        &req.student_ids,
    )
    .await?;

    let rows = teaching_group_members_in(&mut tx, scope_type, scope_id, assignment_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Recognized remedial policies; long name aliases are accepted and stored
/// in canonical form per the `grd_components` CHECK.
fn normalize_remedial_policy(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_uppercase().as_str() {
        "HIGHEST" | "HIGHEST_SCORE" => Some("HIGHEST"),
        "CAPPED_KKM" | "CAPPED_AT_KKM" => Some("CAPPED_KKM"),
        "AVERAGE" => Some("AVERAGE"),
        _ => None,
    }
}

fn round_score(value: f64) -> f64 {
    (value.clamp(0.0, 100.0) * 100.0).round() / 100.0
}

/// Final component score from all attempts (original score + remedials).
///
/// `HIGHEST` takes the highest; `CAPPED_KKM` caps remedial results at the
/// KKTP when the original score is below the KKTP; `AVERAGE` averages all attempts.
fn final_score(policy: &str, kktp: i16, attempts: &[f64]) -> f64 {
    if attempts.is_empty() {
        return 0.0;
    }
    let highest = attempts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let kktp = f64::from(kktp);
    let raw = match normalize_remedial_policy(policy).unwrap_or("HIGHEST") {
        "CAPPED_KKM" => {
            if attempts[0] >= kktp {
                highest
            } else {
                highest.min(kktp)
            }
        }
        "AVERAGE" => attempts.iter().sum::<f64>() / attempts.len() as f64,
        _ => highest,
    };
    round_score(raw)
}

struct ScoreAttempt {
    log_id: Uuid,
    raw: f64,
    source_type: String,
    source_id: Option<Uuid>,
}

struct ScoreWrite<'a> {
    scope_type: &'a str,
    scope_id: Uuid,
    component_id: Uuid,
    student_id: Uuid,
    raw_score: f64,
    letter: Option<&'a str>,
    narrative: Option<&'a str>,
    status: &'a str,
    source_type: &'a str,
    source_id: Option<Uuid>,
}

/// External scores (CBT/LMS) flowing into the academic gradebook.
pub struct ExternalScore<'a> {
    pub study_group_id: Uuid,
    pub subject: &'a str,
    pub student_id: Uuid,
    pub score: f64,
    pub source_type: &'a str,
    pub source_id: Uuid,
    pub note: Option<&'a str>,
}

async fn load_score_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    score_id: Uuid,
) -> Result<Vec<ScoreAttempt>, AppError> {
    let rows: Vec<(Uuid, f64, String, Option<Uuid>)> = sqlx::query_as(
        r#"
        SELECT id, raw_score::float8, source_type, source_id
        FROM m_academic.grd_remedial_logs
        WHERE score_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY created_at, id
        "#,
    )
    .bind(score_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(log_id, raw, source_type, source_id)| ScoreAttempt {
            log_id,
            raw,
            source_type,
            source_id,
        })
        .collect())
}

/// Writes one original score/attempt, computes the final score per the component's remedial
/// policy, and stores the original score trail in `grd_remedial_logs`.
async fn write_score_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    write: &ScoreWrite<'_>,
    kktp: i16,
    policy: &str,
) -> Result<ScoreRow, AppError> {
    let raw_score = round_score(write.raw_score);
    let previous: Option<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT id, score::float8 FROM m_academic.grd_scores
        WHERE component_id = $1 AND student_id = $2
          AND scope_type = $3 AND scope_id = $4
        FOR UPDATE
        "#,
    )
    .bind(write.component_id)
    .bind(write.student_id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .fetch_optional(&mut **tx)
    .await?;

    let (id, mut attempts, previous_final) = match &previous {
        Some((id, final_value)) => {
            let mut attempts =
                load_score_attempts(tx, write.scope_type, write.scope_id, *id).await?;
            if attempts.is_empty() {
                // Old rows from before attempt trails existed: keep the stored score as the original score.
                let log_id = Uuid::now_v7();
                sqlx::query(
                    r#"
                    INSERT INTO m_academic.grd_remedial_logs
                        (id, scope_type, scope_id, score_id, previous_score, new_score,
                         raw_score, note, source_type)
                    VALUES ($1, $2, $3, $4, $5::numeric, $5::numeric, $5::numeric,
                            'NILAI_AWAL', 'MANUAL')
                    "#,
                )
                .bind(log_id)
                .bind(write.scope_type)
                .bind(write.scope_id)
                .bind(id)
                .bind(format!("{final_value:.2}"))
                .execute(&mut **tx)
                .await?;
                attempts.push(ScoreAttempt {
                    log_id,
                    raw: *final_value,
                    source_type: "MANUAL".to_string(),
                    source_id: None,
                });
            }
            (*id, attempts, Some(*final_value))
        }
        None => (Uuid::now_v7(), Vec::new(), None),
    };

    let mut new_attempt: Option<(Uuid, Option<Uuid>)> = None;
    let mut modified_log_id: Option<Uuid> = None;
    if let Some(source_id) = write.source_id {
        if let Some(existing) = attempts
            .iter_mut()
            .find(|a| a.source_type == write.source_type && a.source_id == Some(source_id))
        {
            if (existing.raw - raw_score).abs() > f64::EPSILON {
                existing.raw = raw_score;
                modified_log_id = Some(existing.log_id);
            }
        } else {
            let log_id = Uuid::now_v7();
            attempts.push(ScoreAttempt {
                log_id,
                raw: raw_score,
                source_type: write.source_type.to_string(),
                source_id: Some(source_id),
            });
            new_attempt = Some((log_id, Some(source_id)));
        }
    } else {
        let duplicate = attempts
            .last()
            .is_some_and(|a| (a.raw - raw_score).abs() <= f64::EPSILON);
        if !duplicate {
            let log_id = Uuid::now_v7();
            attempts.push(ScoreAttempt {
                log_id,
                raw: raw_score,
                source_type: write.source_type.to_string(),
                source_id: None,
            });
            new_attempt = Some((log_id, None));
        }
    }

    let raw_values: Vec<f64> = attempts.iter().map(|a| a.raw).collect();
    let computed = final_score(policy, kktp, &raw_values);

    sqlx::query(
        r#"
        INSERT INTO m_academic.grd_scores
            (id, scope_type, scope_id, component_id, student_id, score, letter, narrative, status)
        VALUES ($1, $2, $3, $4, $5, $6::numeric, $7, $8, $9)
        ON CONFLICT (component_id, student_id) DO UPDATE
        SET score = EXCLUDED.score, letter = EXCLUDED.letter,
            narrative = EXCLUDED.narrative, status = EXCLUDED.status
        "#,
    )
    .bind(id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .bind(write.component_id)
    .bind(write.student_id)
    .bind(format!("{computed:.2}"))
    .bind(write.letter)
    .bind(write.narrative)
    .bind(write.status)
    .execute(&mut **tx)
    .await?;

    if let Some((log_id, source_id)) = new_attempt {
        let previous_value = previous_final.unwrap_or(raw_score);
        sqlx::query(
            r#"
            INSERT INTO m_academic.grd_remedial_logs
                (id, scope_type, scope_id, score_id, previous_score, new_score,
                 raw_score, note, source_type, source_id)
            VALUES ($1, $2, $3, $4, $5::numeric, $6::numeric, $7::numeric, $8, $9, $10)
            "#,
        )
        .bind(log_id)
        .bind(write.scope_type)
        .bind(write.scope_id)
        .bind(id)
        .bind(format!("{previous_value:.2}"))
        .bind(format!("{computed:.2}"))
        .bind(format!("{raw_score:.2}"))
        .bind(write.narrative)
        .bind(write.source_type)
        .bind(source_id)
        .execute(&mut **tx)
        .await?;
    } else if let Some(log_id) = modified_log_id {
        sqlx::query(
            r#"
            UPDATE m_academic.grd_remedial_logs
            SET raw_score = $1::numeric, new_score = $2::numeric
            WHERE id = $3 AND scope_type = $4 AND scope_id = $5
            "#,
        )
        .bind(format!("{raw_score:.2}"))
        .bind(format!("{computed:.2}"))
        .bind(log_id)
        .bind(write.scope_type)
        .bind(write.scope_id)
        .execute(&mut **tx)
        .await?;
    }

    let row = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, component_id, student_id, score::float8 AS score, letter, narrative, status, created_at, mark
        FROM m_academic.grd_scores WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(write.scope_type)
    .bind(write.scope_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

/// Write port for other modules (CBT/LMS): exam/assignment results flow into the
/// matching subject+class score component. `None` when the component does not exist yet.
pub async fn sync_external_score_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    score: &ExternalScore<'_>,
) -> Result<Option<ScoreRow>, AppError> {
    if !score.score.is_finite() || !(0.0..=100.0).contains(&score.score) {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_INVALID",
            Some("FR-EDU-06"),
            "score harus 0-100.",
            vec![FieldError {
                field: "score".to_string(),
                issue: score.score.to_string(),
            }],
        ));
    }
    if !matches!(score.source_type, "CBT" | "LMS") {
        return Err(AppError::validation(
            "ACADEMIC_SCORE_SOURCE_INVALID",
            Some("FR-EDU-06"),
            "source_type harus CBT atau LMS.",
            vec![FieldError {
                field: "source_type".to_string(),
                issue: score.source_type.to_string(),
            }],
        ));
    }
    let component: Option<(Uuid, i16, String)> = sqlx::query_as(
        r#"
        SELECT id, kktp, remedial_policy
        FROM m_academic.grd_components
        WHERE scope_type = $1 AND scope_id = $2
          AND study_group_id = $3 AND lower(subject) = lower($4)
        ORDER BY created_at, id
        LIMIT 1
        "#,
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(score.study_group_id)
    .bind(score.subject)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((component_id, kktp, policy)) = component else {
        return Ok(None);
    };
    let row = write_score_in_tx(
        tx,
        &ScoreWrite {
            scope_type,
            scope_id,
            component_id,
            student_id: score.student_id,
            raw_score: score.score,
            letter: None,
            narrative: score.note,
            status: "DRAFT",
            source_type: score.source_type,
            source_id: Some(score.source_id),
        },
        kktp,
        &policy,
    )
    .await?;
    Ok(Some(row))
}

pub async fn upsert_score(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(component_id): Path<Uuid>,
    Json(req): Json<ScoreRequest>,
) -> Result<Json<ApiResponse<ScoreRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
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
    let component: Option<(i16, String)> = sqlx::query_as(
        r#"
        SELECT kktp, remedial_policy
        FROM m_academic.grd_components
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(component_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((kktp, policy)) = component else {
        return Err(AppError::not_found(
            "ACADEMIC_COMPONENT_NOT_FOUND",
            "Komponen penilaian tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if !edutren_core::people::student_in_scope(&mut *tx, scope_type, scope_id, req.student_id)
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let row = write_score_in_tx(
        &mut tx,
        &ScoreWrite {
            scope_type: scope_type.as_str(),
            scope_id,
            component_id,
            student_id: req.student_id,
            raw_score: req.score,
            letter: letter.as_deref(),
            narrative: narrative.as_deref(),
            status,
            source_type: "MANUAL",
            source_id: None,
        },
        kktp,
        &policy,
    )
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ReportTemplateRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ReportTemplateRow>(
        r#"
        SELECT id, name, format, layout, created_at
        FROM m_academic.rpt_templates
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_academic.rpt_templates WHERE id = $3))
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
        INSERT INTO m_academic.rpt_templates (id, scope_type, scope_id, name, format, layout)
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
        SELECT id, name, format, layout, created_at FROM m_academic.rpt_templates WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ReportCardRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ReportCardRow>(
        r#"
        SELECT id, period_id, student_id, template_id, payload, status, published_at, created_at
        FROM m_academic.rpt_cards
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR period_id = $3)
          AND ($4::uuid IS NULL OR student_id = $4)
        AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_academic.rpt_cards WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.period_id)
    .bind(filter.student_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// One subject line on a printed report card: the weighted average of the scored
/// components of that subject in the student's study groups for the card's period.
#[derive(Debug, Serialize, FromRow)]
pub struct ReportCardSubjectLine {
    pub subject: String,
    pub score: Option<f64>,
    pub kktp: Option<f64>,
    pub narrative: Option<String>,
}

#[derive(Debug, FromRow)]
struct ReportCardPrintHead {
    id: Uuid,
    student_id: Uuid,
    payload: Value,
    status: String,
    published_at: Option<DateTime<Utc>>,
    period_name: String,
    template_name: String,
    template_format: String,
}

/// Data for printing one report card in the browser with the workspace print profile
/// (letterhead, paper, font). Holds only what a printed report card shows: no NIK,
/// address, or contact data of the student.
pub async fn report_card_print(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    report_card_data(&state, &auth, id, None).await
}

/// The same print data for the student or their guardian: published cards of their own only.
pub async fn portal_report_card_print(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    report_card_data(&state, &auth, id, Some(actor.person_id)).await
}

/// `reader` is the portal account's person; staff pass `None`.
async fn report_card_data(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    reader: Option<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope = scope_type.as_str();

    let card = sqlx::query_as::<_, ReportCardPrintHead>(
        r#"
        SELECT c.id, c.student_id, c.payload, c.status, c.published_at,
               p.name AS period_name, t.name AS template_name, t.format AS template_format
        FROM m_academic.rpt_cards c
        JOIN m_academic.edu_academic_periods p
          ON p.id = c.period_id
         AND ((p.scope_type = c.scope_type AND p.scope_id = c.scope_id)
              OR (p.scope_type = 'FOUNDATION' AND p.scope_id = $5))
        JOIN m_academic.rpt_templates t
          ON t.id = c.template_id AND t.scope_type = c.scope_type AND t.scope_id = c.scope_id
        WHERE c.id = $1 AND c.scope_type = $2 AND c.scope_id = $3
          AND ($4::uuid IS NULL OR (c.status = 'PUBLISHED' AND (c.person_id = $4
               OR c.person_id IN (
                    SELECT student_person_id FROM core_guardianships
                    WHERE guardian_person_id = $4))))
        "#,
    )
    .bind(id)
    .bind(scope)
    .bind(scope_id)
    .bind(reader)
    .bind(auth.foundation_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let card_id = card.id;
    let student_id = card.student_id;
    let (full_name, nis, nisn) = edutren_core::people::student_report_identity(
        &state.pool,
        scope_type,
        scope_id,
        student_id,
    )
    .await?
    .unwrap_or_default();

    let homeroom: Option<(String, Option<Uuid>)> = sqlx::query_as(
        r#"
        SELECT g.name, g.homeroom_employee_id
        FROM m_academic.edu_study_group_memberships m
        JOIN m_academic.edu_study_groups g
          ON g.id = m.study_group_id AND g.scope_type = m.scope_type AND g.scope_id = m.scope_id
        JOIN m_academic.rpt_cards c ON c.period_id = g.period_id AND c.id = $4
        WHERE m.student_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
          AND g.group_type = 'PRIMARY_HOMEROOM'
        LIMIT 1
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_optional(&state.pool)
    .await?;
    let homeroom_teacher = match homeroom.as_ref().and_then(|(_, teacher)| *teacher) {
        Some(employee_id) => {
            edutren_core::people::employee_name(&state.pool, scope_type, scope_id, employee_id)
                .await?
        }
        None => None,
    };

    let subjects = sqlx::query_as::<_, ReportCardSubjectLine>(
        r#"
        SELECT gc.subject,
               ROUND(SUM(sc.score * gc.weight_pct) / NULLIF(SUM(gc.weight_pct), 0), 2)::float8 AS score,
               ROUND(AVG(gc.kktp), 0)::float8 AS kktp,
               string_agg(NULLIF(sc.narrative, ''), ' ' ORDER BY gc.created_at) AS narrative
        FROM m_academic.grd_components gc
        JOIN m_academic.edu_study_groups g
          ON g.id = gc.study_group_id AND g.scope_type = gc.scope_type AND g.scope_id = gc.scope_id
        JOIN m_academic.rpt_cards c ON c.period_id = g.period_id AND c.id = $4
        JOIN m_academic.grd_scores sc
          ON sc.component_id = gc.id AND sc.student_id = $1
         AND sc.scope_type = gc.scope_type AND sc.scope_id = gc.scope_id
        WHERE gc.scope_type = $2 AND gc.scope_id = $3
        GROUP BY gc.subject
        ORDER BY gc.subject
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;

    let grades: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        r#"
        SELECT eg.extracurricular_id, eg.predicate, eg.note
        FROM m_academic.rpt_extracurricular_grades eg
        JOIN m_academic.rpt_cards c ON c.period_id = eg.period_id AND c.id = $4
        WHERE eg.student_id = $1 AND eg.scope_type = $2 AND eg.scope_id = $3
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;
    let ids: Vec<Uuid> = grades.iter().map(|(id, _, _)| *id).collect();
    let names: std::collections::HashMap<Uuid, String> =
        edutren_core::people::extracurricular_names(&state.pool, scope_type, scope_id, &ids)
            .await?
            .into_iter()
            .collect();
    let mut extracurriculars: Vec<Value> = grades
        .into_iter()
        .map(|(id, predicate, note)| {
            json!({
                "name": names.get(&id).cloned().unwrap_or_else(|| "-".to_string()),
                "predicate": predicate,
                "note": note,
            })
        })
        .collect();
    extracurriculars.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));

    let cocurricular: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        r#"
        SELECT k.theme, k.dimension, k.level, k.note
        FROM m_academic.rpt_cocurricular k
        JOIN m_academic.rpt_cards c ON c.period_id = k.period_id AND c.id = $4
        WHERE k.student_id = $1 AND k.scope_type = $2 AND k.scope_id = $3
        ORDER BY k.theme, k.dimension
        "#,
    )
    .bind(student_id)
    .bind(scope)
    .bind(scope_id)
    .bind(card_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(json!({
        "id": card.id,
        "status": card.status,
        "published_at": card.published_at,
        "payload": card.payload,
        "period_name": card.period_name,
        "template": { "name": card.template_name, "format": card.template_format },
        "student": { "full_name": full_name, "nis": nis, "nisn": nisn },
        "study_group": homeroom.as_ref().map(|(name, _)| name),
        "homeroom_teacher": homeroom_teacher,
        "subjects": subjects,
        "extracurriculars": extracurriculars,
        "cocurricular": cocurricular
            .into_iter()
            .map(|(theme, dimension, level, note)| json!({
                "theme": theme, "dimension": dimension, "level": level, "note": note
            }))
            .collect::<Vec<_>>(),
    }))))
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
        (
            "m_academic.edu_academic_periods",
            req.period_id,
            "period_id",
        ),
        ("m_academic.rpt_templates", req.template_id, "template_id"),
    ] {
        let inherited = matches!(field, "period_id" | "subject_id");
        let found = if inherited {
            basic_exists(&mut tx, table, id, &auth).await?
        } else {
            scoped_exists(&mut tx, table, id, scope_type.as_str(), scope_id).await?
        };
        if !found {
            return Err(AppError::not_found(
                "ACADEMIC_REFERENCE_NOT_FOUND",
                format!("{field} tidak ditemukan pada ruang kerja ini."),
            ));
        }
    }
    if !edutren_core::people::student_in_scope(&mut *tx, scope_type, scope_id, req.student_id)
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "student_id tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_cards (id, scope_type, scope_id, period_id, student_id, template_id, payload)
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
        FROM m_academic.rpt_cards WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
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
    if !scoped_exists(
        &mut tx,
        "m_academic.rpt_cards",
        card_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_CARD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_dispensations (id, scope_type, scope_id, card_id, reason, valid_until)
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

const REPORT_PERIOD_TYPES: &[&str] = &[
    "HARIAN",
    "MINGGUAN",
    "BULANAN",
    "PTS",
    "PAS",
    "PAT",
    "SEMESTER_GANJIL",
    "SEMESTER_GENAP",
    "KENAIKAN_KELAS",
    "PROJEK",
];
const REPORT_PERIOD_STATUSES: &[&str] = &["DRAFT", "ACTIVE", "COMPLETED"];
const REPORT_SEMESTERS: &[&str] = &["GANJIL", "GENAP"];

const REPORT_PERIOD_SELECT: &str = r#"
    SELECT rp.id, rp.name, rp.report_type, rp.period_id, p.name AS period_name,
           rp.semester, rp.study_group_id, g.name AS study_group_name,
           rp.fill_starts_on, rp.fill_ends_on, rp.status, rp.note,
           rp.created_at, rp.updated_at
    FROM m_academic.rpt_report_periods rp
    JOIN m_academic.edu_academic_periods p ON p.id = rp.period_id
    LEFT JOIN m_academic.edu_study_groups g ON g.id = rp.study_group_id
"#;

fn clean_note(value: &str) -> Result<Option<String>, AppError> {
    let trimmed = value.trim();
    if trimmed.chars().count() > 500 {
        return Err(AppError::validation(
            "ACADEMIC_REPORT_NOTE_INVALID",
            Some("FR-EDU-06"),
            "Keterangan maksimal 500 karakter.",
            vec![FieldError {
                field: "note".to_string(),
                issue: value.to_string(),
            }],
        ));
    }
    Ok((!trimmed.is_empty()).then(|| trimmed.to_string()))
}

fn optional_code(
    value: Option<&str>,
    allowed: &[&str],
    code: &'static str,
    field: &'static str,
) -> Result<Option<String>, AppError> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => Ok(Some(parse_allowed(v, allowed, code, field)?.to_string())),
        None => Ok(None),
    }
}

fn invalid_report_period_name(raw: &str) -> AppError {
    AppError::validation(
        "ACADEMIC_REPORT_NAME_INVALID",
        Some("FR-EDU-06"),
        "Nama rapor wajib diisi, maksimal 120 karakter.",
        vec![FieldError {
            field: "name".to_string(),
            issue: raw.to_string(),
        }],
    )
}

#[derive(Debug, Deserialize)]
pub struct ReportPeriodFilter {
    pub period_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
    pub semester: Option<String>,
    pub report_type: Option<String>,
    pub status: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReportPeriodRequest {
    pub name: String,
    pub report_type: String,
    pub period_id: Uuid,
    pub semester: String,
    pub study_group_id: Option<Uuid>,
    pub fill_starts_on: String,
    pub fill_ends_on: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateReportPeriodRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub report_type: Option<String>,
    #[serde(default)]
    pub period_id: Option<Uuid>,
    #[serde(default)]
    pub semester: Option<String>,
    #[serde(default)]
    pub study_group_id: Option<Uuid>,
    #[serde(default)]
    pub fill_starts_on: Option<String>,
    #[serde(default)]
    pub fill_ends_on: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReportPeriodRow {
    pub id: Uuid,
    pub name: String,
    pub report_type: String,
    pub period_id: Uuid,
    pub period_name: String,
    pub semester: String,
    pub study_group_id: Option<Uuid>,
    pub study_group_name: Option<String>,
    pub fill_starts_on: NaiveDate,
    pub fill_ends_on: NaiveDate,
    pub status: String,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct ReportPeriodEditRow {
    name: String,
    report_type: String,
    period_id: Uuid,
    semester: String,
    study_group_id: Option<Uuid>,
    fill_starts_on: NaiveDate,
    fill_ends_on: NaiveDate,
    status: String,
    note: Option<String>,
}

pub async fn list_report_periods(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ReportPeriodFilter>,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ReportPeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let report_type = optional_code(
        filter.report_type.as_deref(),
        REPORT_PERIOD_TYPES,
        "ACADEMIC_REPORT_TYPE_INVALID",
        "report_type",
    )?;
    let semester = optional_code(
        filter.semester.as_deref(),
        REPORT_SEMESTERS,
        "ACADEMIC_REPORT_SEMESTER_INVALID",
        "semester",
    )?;
    let status = optional_code(
        filter.status.as_deref(),
        REPORT_PERIOD_STATUSES,
        "ACADEMIC_REPORT_STATUS_INVALID",
        "status",
    )?;
    let q = filter
        .q
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| format!("%{v}%"));
    let limit = page.clamped_limit();
    let sql = format!(
        r#"{REPORT_PERIOD_SELECT}
        WHERE rp.scope_type = $1 AND rp.scope_id = $2
          AND ($3::uuid IS NULL OR rp.period_id = $3)
          AND ($4::uuid IS NULL OR rp.study_group_id = $4)
          AND ($5::text IS NULL OR rp.report_type = $5)
          AND ($6::text IS NULL OR rp.semester = $6)
          AND ($7::text IS NULL OR rp.status = $7)
          AND ($8::text IS NULL OR rp.name ILIKE $8)
          AND ($9::uuid IS NULL OR (rp.fill_starts_on, rp.created_at, rp.id) < (
                SELECT fill_starts_on, created_at, id FROM m_academic.rpt_report_periods WHERE id = $9))
        ORDER BY rp.fill_starts_on DESC, rp.created_at DESC, rp.id DESC
        LIMIT $10"#
    );
    let rows = sqlx::query_as::<_, ReportPeriodRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.period_id)
        .bind(filter.study_group_id)
        .bind(report_type)
        .bind(semester)
        .bind(status)
        .bind(q)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn get_report_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReportPeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = fetch_report_period(&state.pool, id, scope_type.as_str(), scope_id).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn create_report_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateReportPeriodRequest>,
) -> Result<Json<ApiResponse<ReportPeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 120).ok_or_else(|| invalid_report_period_name(&req.name))?;
    let report_type = parse_allowed(
        &req.report_type,
        REPORT_PERIOD_TYPES,
        "ACADEMIC_REPORT_TYPE_INVALID",
        "report_type",
    )?;
    let semester = parse_allowed(
        &req.semester,
        REPORT_SEMESTERS,
        "ACADEMIC_REPORT_SEMESTER_INVALID",
        "semester",
    )?;
    let fill_starts_on = parse_date(&req.fill_starts_on, "fill_starts_on")?;
    let fill_ends_on = parse_date(&req.fill_ends_on, "fill_ends_on")?;
    if fill_ends_on < fill_starts_on {
        return Err(AppError::validation(
            "ACADEMIC_REPORT_RANGE_INVALID",
            Some("FR-EDU-06"),
            "Tanggal penutupan tidak boleh sebelum tanggal mulai pengisian.",
            vec![FieldError {
                field: "fill_ends_on".to_string(),
                issue: req.fill_ends_on.clone(),
            }],
        ));
    }
    let note = req.note.as_deref().map(clean_note).transpose()?.flatten();

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if !basic_exists(
        &mut tx,
        "m_academic.edu_academic_periods",
        req.period_id,
        &auth,
    )
    .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(group_id) = req.study_group_id
        && !scoped_exists(
            &mut tx,
            "m_academic.edu_study_groups",
            group_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "Kelas tidak ditemukan pada ruang kerja ini.",
        ));
    }

    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_academic.rpt_report_periods
            (id, scope_type, scope_id, name, report_type, period_id, semester,
             study_group_id, fill_starts_on, fill_ends_on, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(report_type)
    .bind(req.period_id)
    .bind(semester)
    .bind(req.study_group_id)
    .bind(fill_starts_on)
    .bind(fill_ends_on)
    .bind(&note)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACADEMIC_REPORT_DUPLICATE",
            Some("FR-EDU-06"),
            "Nama rapor sudah ada pada ruang kerja ini.",
        ));
    }
    let row = fetch_report_period(&mut *tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn update_report_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateReportPeriodRequest>,
) -> Result<Json<ApiResponse<ReportPeriodRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, ReportPeriodEditRow>(
        r#"
        SELECT name, report_type, period_id, semester, study_group_id,
               fill_starts_on, fill_ends_on, status, note
        FROM m_academic.rpt_report_periods
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_REPORT_PERIOD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        )
    })?;

    let name = match req.name.as_deref() {
        Some(value) => clean_text(value, 120).ok_or_else(|| invalid_report_period_name(value))?,
        None => existing.name,
    };
    let report_type = match req.report_type.as_deref() {
        Some(value) => parse_allowed(
            value,
            REPORT_PERIOD_TYPES,
            "ACADEMIC_REPORT_TYPE_INVALID",
            "report_type",
        )?
        .to_string(),
        None => existing.report_type,
    };
    let semester = match req.semester.as_deref() {
        Some(value) => parse_allowed(
            value,
            REPORT_SEMESTERS,
            "ACADEMIC_REPORT_SEMESTER_INVALID",
            "semester",
        )?
        .to_string(),
        None => existing.semester,
    };
    let period_id = req.period_id.unwrap_or(existing.period_id);
    let study_group_id = req.study_group_id.or(existing.study_group_id);
    let fill_starts_on = match req.fill_starts_on.as_deref() {
        Some(value) => parse_date(value, "fill_starts_on")?,
        None => existing.fill_starts_on,
    };
    let fill_ends_on = match req.fill_ends_on.as_deref() {
        Some(value) => parse_date(value, "fill_ends_on")?,
        None => existing.fill_ends_on,
    };
    if fill_ends_on < fill_starts_on {
        return Err(AppError::validation(
            "ACADEMIC_REPORT_RANGE_INVALID",
            Some("FR-EDU-06"),
            "Tanggal penutupan tidak boleh sebelum tanggal mulai pengisian.",
            vec![FieldError {
                field: "fill_ends_on".to_string(),
                issue: fill_ends_on.to_string(),
            }],
        ));
    }
    let status = match req.status.as_deref() {
        Some(value) => parse_allowed(
            value,
            REPORT_PERIOD_STATUSES,
            "ACADEMIC_REPORT_STATUS_INVALID",
            "status",
        )?
        .to_string(),
        None => existing.status,
    };
    let note = match req.note.as_deref() {
        Some(value) => clean_note(value)?,
        None => existing.note,
    };

    if !basic_exists(&mut tx, "m_academic.edu_academic_periods", period_id, &auth).await? {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "Tahun ajaran tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(group_id) = study_group_id
        && !scoped_exists(
            &mut tx,
            "m_academic.edu_study_groups",
            group_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "ACADEMIC_REFERENCE_NOT_FOUND",
            "Kelas tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let duplicate: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM m_academic.rpt_report_periods WHERE scope_id = $1 AND name = $2 AND id <> $3",
    )
    .bind(scope_id)
    .bind(&name)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if duplicate.is_some() {
        return Err(AppError::conflict(
            "ACADEMIC_REPORT_DUPLICATE",
            Some("FR-EDU-06"),
            "Nama rapor sudah ada pada ruang kerja ini.",
        ));
    }

    sqlx::query(
        r#"
        UPDATE m_academic.rpt_report_periods
        SET name = $1, report_type = $2, period_id = $3, semester = $4,
            study_group_id = $5, fill_starts_on = $6, fill_ends_on = $7,
            status = $8, note = $9, updated_at = NOW()
        WHERE id = $10 AND scope_type = $11 AND scope_id = $12
        "#,
    )
    .bind(&name)
    .bind(&report_type)
    .bind(period_id)
    .bind(&semester)
    .bind(study_group_id)
    .bind(fill_starts_on)
    .bind(fill_ends_on)
    .bind(&status)
    .bind(&note)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    let row = fetch_report_period(&mut *tx, id, scope_type.as_str(), scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn delete_report_period(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let deleted = sqlx::query(
        "DELETE FROM m_academic.rpt_report_periods WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found(
            "ACADEMIC_REPORT_PERIOD_NOT_FOUND",
            "Rapor tidak ditemukan pada ruang kerja ini.",
        ));
    }
    Ok(Json(ApiResponse::new(json!({ "deleted": true }))))
}

pub async fn report_period_pdf(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = fetch_report_period(&state.pool, id, scope_type.as_str(), scope_id).await?;

    let class_label = row
        .study_group_name
        .clone()
        .unwrap_or_else(|| "Semua kelas".to_string());
    let note = row.note.clone().unwrap_or_else(|| "-".to_string());
    let lines = [
        format!("Jenis: {}", row.report_type),
        format!("Tahun ajaran: {}", row.period_name),
        format!("Semester: {}", row.semester),
        format!("Kelas: {class_label}"),
        format!(
            "Pengisian: {} s.d. {}",
            row.fill_starts_on, row.fill_ends_on
        ),
        format!("Status: {}", row.status),
        format!("Keterangan: {note}"),
    ];
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let hash = DocumentPdfQrEngine::sha256_hex(format!("{}:{}", row.id, row.updated_at).as_bytes());
    let url = format!("edutren:report-period/{}", row.id);
    let pdf = DocumentPdfQrEngine::build_pdf(&row.name, &line_refs, &hash, &url)?;

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/pdf")
        .body(Body::from(pdf))
        .expect("PDF response is valid"))
}

async fn fetch_report_period<'e, E>(
    executor: E,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<ReportPeriodRow, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    let sql = format!(
        r#"{REPORT_PERIOD_SELECT}
        WHERE rp.id = $1 AND rp.scope_type = $2 AND rp.scope_id = $3"#
    );
    sqlx::query_as::<_, ReportPeriodRow>(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(executor)
        .await?
        .ok_or_else(|| {
            AppError::not_found(
                "ACADEMIC_REPORT_PERIOD_NOT_FOUND",
                "Rapor tidak ditemukan pada ruang kerja ini.",
            )
        })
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

    #[test]
    fn remedial_policy_computes_final_score() {
        assert_eq!(final_score("HIGHEST", 75, &[60.0, 80.0]), 80.0);
        assert_eq!(final_score("HIGHEST_SCORE", 75, &[60.0, 80.0]), 80.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[60.0, 80.0]), 75.0);
        assert_eq!(final_score("CAPPED_AT_KKM", 75, &[60.0, 80.0]), 75.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[60.0, 70.0]), 70.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[80.0, 90.0]), 90.0);
        assert_eq!(final_score("AVERAGE", 75, &[60.0, 80.0]), 70.0);
        assert_eq!(final_score("AVERAGE", 75, &[60.0, 70.0, 80.0]), 70.0);
        assert_eq!(final_score("AVERAGE", 75, &[50.0, 50.0, 80.0]), 60.0);
        assert_eq!(normalize_remedial_policy("highest_score"), Some("HIGHEST"));
        assert_eq!(
            normalize_remedial_policy("capped_at_kkm"),
            Some("CAPPED_KKM")
        );
        assert_eq!(normalize_remedial_policy("lain"), None);
    }
}

//! ACT-16 & ACT-18: academic setup (academic years, subjects, rooms, time slots, calendar)
//! and grade promotion/graduation batches.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::{
    db::begin_tenant_tx,
    foundation_basic::{VISIBLE_SUBJECT_FILTER, ensure_foundation_basic_writable},
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct AcademicYearRow {
    pub id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
    pub scope_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAcademicYearRequest {
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubjectRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub category: String,
    pub weekly_hours: i32,
    pub kktp_default: i32,
    pub status: String,
    pub scope_type: String,
    pub framework_type: Option<String>,
    pub stage: Option<String>,
    pub cluster: Option<String>,
    pub subject_group: Option<String>,
    pub phases: Option<String>,
    /// Weekly lesson hours per grade, e.g. `{"10": 2, "11": 5}`; only for catalog subjects.
    pub grade_hours: Option<serde_json::Value>,
    pub shown_in: String,
    pub report_order: Option<i32>,
    pub levels: Option<String>,
}

const SUBJECT_COLUMNS: &str = "id, code, name, category, weekly_hours, kktp_default, status, scope_type, \
     framework_type, stage, cluster, subject_group, phases, grade_hours, shown_in, report_order, levels";

#[derive(Debug, Deserialize)]
pub struct CreateSubjectRequest {
    pub code: String,
    pub name: String,
    pub category: String,
    pub weekly_hours: Option<i32>,
    pub kktp_default: Option<i32>,
    pub framework_type: Option<String>,
    pub stage: Option<String>,
    pub cluster: Option<String>,
    pub subject_group: Option<String>,
    pub phases: Option<String>,
    pub report_order: Option<i32>,
    pub levels: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct RoomRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub capacity: Option<i32>,
    pub building: Option<String>,
    pub status: String,
    pub scope_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoomRequest {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub capacity: Option<i32>,
    pub building: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CalendarEventRow {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub audience: String,
    pub scope_type: String,
    pub is_effective_day: bool,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCalendarEventRequest {
    pub title: String,
    pub kind: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub audience: Option<String>,
    pub is_effective_day: Option<bool>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PromotionBatchRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
    pub status: String,
    pub meeting_on: Option<NaiveDate>,
    pub minutes_number: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePromotionBatchRequest {
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
    pub meeting_on: Option<NaiveDate>,
    pub minutes_number: Option<String>,
    pub note: Option<String>,
}

/// Basic academic data read scale: the active workspace + its parent foundation (when it is an institution).
/// Foundation rows are inherited by institutions as **read-only**; writes stay in the active scope.
pub(crate) fn basic_read_scopes(
    auth: &AuthContext,
) -> Result<(ScopeType, Uuid, Option<Uuid>), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let foundation_id = if scope_type == ScopeType::Institution {
        auth.foundation_id
    } else {
        None
    };
    Ok((scope_type, scope_id, foundation_id))
}

pub(crate) use edutren_core::foundation_basic::INHERITED_SCOPE_FILTER;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/years", get(list_years).post(create_year))
        .route("/years/{id}/activate", post(activate_year))
        .route("/subjects", get(list_subjects).post(create_subject))
        .route("/rooms", get(list_rooms).post(create_room))
        .route("/calendar-events", get(list_events).post(create_event))
        .route("/promotions", get(list_promotions).post(create_promotion))
}

async fn list_years(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AcademicYearRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, AcademicYearRow>(&format!(
        "SELECT id, name, starts_on, ends_on, status, scope_type FROM m_academic.edu_academic_years
         WHERE {INHERITED_SCOPE_FILTER} ORDER BY starts_on DESC"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_year(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateAcademicYearRequest>,
) -> Result<Json<ApiResponse<AcademicYearRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_years")?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(AppError::bad_request(
            "ACADEMIC_YEAR_NAME_INVALID",
            "Nama tahun ajaran wajib diisi, maksimal 40 karakter.",
        ));
    }
    if req.ends_on < req.starts_on {
        return Err(AppError::bad_request(
            "INVALID_DATE_RANGE",
            "Tanggal selesai harus setelah tanggal mulai.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, AcademicYearRow>(
        "INSERT INTO m_academic.edu_academic_years (id, scope_type, scope_id, name, starts_on, ends_on)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope_id, name) DO NOTHING
         RETURNING id, name, starts_on, ends_on, status, scope_type",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(req.starts_on)
    .bind(req.ends_on)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        return Err(AppError::conflict(
            "ACADEMIC_YEAR_DUPLICATE",
            None,
            "Tahun ajaran dengan nama itu sudah ada.",
        ));
    };
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Make one academic year active; the previous active year is archived and active semesters
/// of other years are deactivated (one active year and one active semester per workspace).
pub(crate) async fn activate_year_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    year_id: Uuid,
) -> Result<(), AppError> {
    // Deactivate first: the partial unique index is checked per row.
    sqlx::query(
        "UPDATE m_academic.edu_academic_years SET status = 'ARCHIVED', updated_at = NOW()
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE' AND id <> $3",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(year_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE m_academic.edu_academic_periods SET is_active = FALSE
         WHERE scope_type = $1 AND scope_id = $2 AND is_active
           AND academic_year_id IS NOT NULL AND academic_year_id <> $3",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(year_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE m_academic.edu_academic_years SET status = 'ACTIVE', updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(year_id)
    .bind(scope_type)
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn activate_year(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicYearRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_academic_years")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_academic.edu_academic_years
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    if found.is_none() {
        return Err(AppError::not_found(
            "ACADEMIC_YEAR_NOT_FOUND",
            "Tahun ajaran tidak ditemukan.",
        ));
    }
    activate_year_tx(&mut tx, scope_type.as_str(), scope_id, id).await?;
    let row = sqlx::query_as::<_, AcademicYearRow>(
        "SELECT id, name, starts_on, ends_on, status, scope_type FROM m_academic.edu_academic_years
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_subjects(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<SubjectRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, SubjectRow>(&format!(
        "SELECT {SUBJECT_COLUMNS} FROM m_academic.edu_subjects
         WHERE {VISIBLE_SUBJECT_FILTER} ORDER BY name"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

fn optional_text(value: Option<&str>, max: usize, label: &str) -> Result<Option<String>, AppError> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > max {
        return Err(AppError::bad_request(
            "SUBJECT_FIELD_TOO_LONG",
            format!("{label} paling banyak {max} karakter."),
        ));
    }
    Ok(Some(text.to_string()))
}

fn optional_choice(
    value: Option<&str>,
    allowed: &[&str],
    message: &str,
) -> Result<Option<String>, AppError> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let text = text.to_ascii_uppercase();
    if !allowed.contains(&text.as_str()) {
        return Err(AppError::bad_request("SUBJECT_CHOICE_INVALID", message));
    }
    Ok(Some(text))
}

/// `"c, a,b"` becomes `"A,B,C"`; anything outside phases A to F is refused.
fn normalize_phases(value: Option<&str>) -> Result<Option<String>, AppError> {
    let mut phases: Vec<String> = value
        .unwrap_or_default()
        .split(',')
        .map(|part| part.trim().to_ascii_uppercase())
        .filter(|part| !part.is_empty())
        .collect();
    if phases
        .iter()
        .any(|phase| !matches!(phase.as_str(), "A" | "B" | "C" | "D" | "E" | "F"))
    {
        return Err(AppError::bad_request(
            "SUBJECT_PHASE_INVALID",
            "Fase diisi huruf A sampai F, pisahkan dengan koma. Contoh: E,F.",
        ));
    }
    phases.sort();
    phases.dedup();
    Ok((!phases.is_empty()).then(|| phases.join(",")))
}

async fn create_subject(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSubjectRequest>,
) -> Result<Json<ApiResponse<SubjectRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_subjects")?;
    let framework = optional_choice(
        req.framework_type.as_deref(),
        &["MERDEKA", "K13", "CUSTOM"],
        "Kurikulum harus Merdeka, K13, atau kurikulum sendiri.",
    )?;
    let stage = optional_choice(
        req.stage.as_deref(),
        &["PAUD", "SD", "SMP", "SMA", "SMK"],
        "Jenjang harus PAUD, SD, SMP, SMA, atau SMK.",
    )?;
    let cluster = optional_text(req.cluster.as_deref(), 60, "Rumpun")?;
    let subject_group = optional_text(req.subject_group.as_deref(), 60, "Kelompok")?;
    let phases = normalize_phases(req.phases.as_deref())?;
    let code = req.code.trim().to_ascii_uppercase();

    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let taken: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM m_academic.edu_subjects
                        WHERE code = $4 AND {VISIBLE_SUBJECT_FILTER})"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(&code)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "SUBJECT_CODE_TAKEN",
            None,
            format!("Kode {code} sudah dipakai mata pelajaran lain."),
        ));
    }
    let row = sqlx::query_as::<_, SubjectRow>(&format!(
        "INSERT INTO m_academic.edu_subjects
            (id, scope_type, scope_id, code, name, category, weekly_hours, kktp_default,
             framework_type, stage, cluster, subject_group, phases, report_order, levels)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
         RETURNING {SUBJECT_COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&code)
    .bind(req.name.trim())
    .bind(req.category.trim().to_ascii_uppercase())
    .bind(req.weekly_hours.unwrap_or(2))
    .bind(req.kktp_default.unwrap_or(75))
    .bind(framework)
    .bind(stage)
    .bind(cluster)
    .bind(subject_group)
    .bind(phases)
    .bind(req.report_order)
    .bind(edutren_core::input::optional_text(
        req.levels.as_deref(),
        "levels",
        200,
    )?)
    .fetch_one(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "edu_subjects",
            entity_id: row.id,
            action: "SUBJECT_CREATED",
            before_state: None,
            after_state: AuditRecorder::to_json_opt(Some(&row)),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_rooms(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RoomRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, RoomRow>(&format!(
        "SELECT id, code, name, kind, capacity, building, status, scope_type
         FROM m_academic.edu_rooms
         WHERE {INHERITED_SCOPE_FILTER} ORDER BY code"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_room(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRoomRequest>,
) -> Result<Json<ApiResponse<RoomRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, RoomRow>(
        "INSERT INTO m_academic.edu_rooms (id, scope_type, scope_id, code, name, kind, capacity, building)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, code, name, kind, capacity, building, status, scope_type",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_ascii_uppercase())
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.capacity)
    .bind(req.building.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_events(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CalendarEventRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, CalendarEventRow>(&format!(
        "SELECT id, title, kind, starts_on, ends_on, audience, scope_type, is_effective_day, note
         FROM m_academic.edu_calendar_events
         WHERE {INHERITED_SCOPE_FILTER} ORDER BY starts_on"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_event(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCalendarEventRequest>,
) -> Result<Json<ApiResponse<CalendarEventRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    ensure_foundation_basic_writable(&auth, "academic", "edu_calendar_events")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, CalendarEventRow>(
        "INSERT INTO m_academic.edu_calendar_events (id, scope_type, scope_id, title, kind, starts_on, ends_on, audience, is_effective_day, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, title, kind, starts_on, ends_on, audience, scope_type, is_effective_day, note",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.title.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.starts_on)
    .bind(req.ends_on)
    .bind(
        req.audience
            .unwrap_or_else(|| "SEMUA".into())
            .to_ascii_uppercase(),
    )
    .bind(req.is_effective_day.unwrap_or(false))
    .bind(edutren_core::input::optional_text(req.note.as_deref(), "note", 2000)?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn list_promotions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PromotionBatchRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, PromotionBatchRow>(
        "SELECT id, name, kind, period_from_id, academic_year_to, status, meeting_on, minutes_number, note FROM m_academic.edu_promotion_batches
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY created_at DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePromotionBatchRequest>,
) -> Result<Json<ApiResponse<PromotionBatchRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, PromotionBatchRow>(
        "INSERT INTO m_academic.edu_promotion_batches (id, scope_type, scope_id, name, kind, period_from_id, academic_year_to, meeting_on, minutes_number, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING id, name, kind, period_from_id, academic_year_to, status, meeting_on, minutes_number, note",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.kind.trim().to_ascii_uppercase())
    .bind(req.period_from_id)
    .bind(req.academic_year_to.trim())
    .bind(req.meeting_on)
    .bind(edutren_core::input::optional_text(req.minutes_number.as_deref(), "minutes_number", 80)?)
    .bind(edutren_core::input::optional_text(req.note.as_deref(), "note", 2000)?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::normalize_phases;

    #[test]
    fn phases_are_sorted_and_checked() {
        assert_eq!(
            normalize_phases(Some("f, e,F")).unwrap().as_deref(),
            Some("E,F")
        );
        assert_eq!(normalize_phases(Some(" ")).unwrap(), None);
        assert!(normalize_phases(Some("G")).is_err());
    }
}

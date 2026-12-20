use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, registry::ScopeType, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/discipline-points", get(list_points).post(create_points))
        .route("/warning-letters", get(list_letters).post(create_letter))
        .route(
            "/extracurriculars",
            get(list_extracurriculars).post(create_extracurricular),
        )
        .route("/orgs", get(list_orgs).post(create_org))
}

/// Rute pemilih (konteks siswa). Identitas pemilih selalu dari token.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/discipline-points", get(portal_points))
}

/// Poin tata tertib siswa/anak — dibaca dari token, bukan parameter.
pub async fn portal_points(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(p) AS row
            FROM m_student_affairs.saf_discipline_points p
            WHERE p.scope_type = $1 AND p.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (p.recorded_on, p.id) < (SELECT recorded_on, id FROM m_student_affairs.saf_discipline_points WHERE id = $4))
            ORDER BY p.recorded_on DESC, p.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("p")
        ),
    &page,
    )
    .await
}

async fn require_student(
    state: &AppState,
    student_id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if edutren_core::people::student_in_scope(&state.pool, scope_type, scope_id, student_id).await?
    {
        return Ok(());
    }
    Err(AppError::not_found(
        "SAF_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreatePointsRequest {
    pub student_id: Uuid,
    pub points: i16,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PointsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub points: i16,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_points(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PointsRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, created_at
        FROM m_student_affairs.saf_discipline_points
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (recorded_on, created_at, id) < (SELECT recorded_on, created_at, id FROM m_student_affairs.saf_discipline_points WHERE id = $3))
        ORDER BY recorded_on DESC, created_at DESC, id DESC LIMIT $4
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

pub async fn create_points(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePointsRequest>,
) -> Result<Json<ApiResponse<PointsRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1..=100).contains(&req.points) {
        return Err(invalid(
            "points",
            "SAF_POINTS_INVALID",
            Some("FR-EDU-10"),
            "points harus 1-100.",
            &req.points.to_string(),
        ));
    }
    let category = clean_text(&req.category, 60).ok_or_else(|| {
        invalid(
            "category",
            "SAF_CATEGORY_INVALID",
            Some("FR-EDU-10"),
            "Kategori wajib diisi, maksimal 60 karakter.",
            &req.category,
        )
    })?;
    let recorded_on = match req
        .recorded_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
            invalid(
                "recorded_on",
                "SAF_DATE_INVALID",
                Some("FR-EDU-10"),
                "Tanggal harus YYYY-MM-DD.",
                value,
            )
        })?,
        None => Utc::now().date_naive(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_discipline_points
            (id, scope_type, scope_id, student_id, points, category, note, recorded_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.points)
    .bind(&category)
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(recorded_on)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, PointsRow>(
        r#"
        SELECT id, student_id, points, category, note, recorded_on, created_at
        FROM m_student_affairs.saf_discipline_points WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateLetterRequest {
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub signed_document_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct LetterRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: NaiveDate,
    pub signed_document_key: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_letters(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LetterRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_student_affairs.saf_warning_letters
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (issued_on, id) < (SELECT issued_on, id FROM m_student_affairs.saf_warning_letters WHERE id = $3))
        ORDER BY issued_on DESC, id DESC LIMIT $4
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

pub async fn create_letter(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateLetterRequest>,
) -> Result<Json<ApiResponse<LetterRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let level = allowed(
        &req.level,
        &["SP1", "SP2", "SP3"],
        "level",
        "SAF_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let reason = clean_text(&req.reason, 2000).ok_or_else(|| {
        invalid(
            "reason",
            "SAF_REASON_INVALID",
            Some("FR-EDU-10"),
            "Alasan wajib diisi, maksimal 2000 karakter.",
            &req.reason,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_warning_letters
            (id, scope_type, scope_id, student_id, level, reason, signed_document_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(level)
    .bind(&reason)
    .bind(
        req.signed_document_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, LetterRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, signed_document_key, created_at
        FROM m_student_affairs.saf_warning_letters WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateExtracurricularRequest {
    pub name: String,
    pub coach_employee_id: Option<Uuid>,
    pub schedule_note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ExtracurricularRow {
    pub id: Uuid,
    pub name: String,
    pub coach_employee_id: Option<Uuid>,
    pub schedule_note: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_extracurriculars(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ExtracurricularRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ExtracurricularRow>(
        r#"
        SELECT id, name, coach_employee_id, schedule_note, created_at
        FROM m_student_affairs.saf_extracurriculars
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_student_affairs.saf_extracurriculars WHERE id = $3))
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

pub async fn create_extracurricular(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateExtracurricularRequest>,
) -> Result<Json<ApiResponse<ExtracurricularRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "SAF_NAME_INVALID",
            Some("FR-EDU-10"),
            "Nama ekskul wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(coach) = req.coach_employee_id
        && !edutren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, coach)
            .await?
    {
        return Err(AppError::not_found(
            "SAF_COACH_NOT_FOUND",
            "Pembina tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_extracurriculars
            (id, scope_type, scope_id, name, coach_employee_id, schedule_note)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(req.coach_employee_id)
    .bind(
        req.schedule_note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_EXTRACURRICULAR_DUPLICATE",
            Some("FR-EDU-10"),
            "Nama ekskul sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, ExtracurricularRow>(
        r#"
        SELECT id, name, coach_employee_id, schedule_note, created_at
        FROM m_student_affairs.saf_extracurriculars WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateOrgRequest {
    pub name: String,
    pub org_type: String,
    pub period_label: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OrgRow {
    pub id: Uuid,
    pub name: String,
    pub org_type: String,
    pub period_label: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_orgs(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<OrgRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    // period_label DESC, name ASC, id ASC: kursor dibandingkan per bagian.
    let rows = sqlx::query_as::<_, OrgRow>(
        r#"
        SELECT id, name, org_type, period_label, created_at
        FROM m_student_affairs.saf_student_orgs
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR period_label < (
                SELECT period_label FROM m_student_affairs.saf_student_orgs WHERE id = $3)
              OR (period_label = (
                    SELECT period_label FROM m_student_affairs.saf_student_orgs WHERE id = $3)
                  AND (name, id) > (
                    SELECT name, id FROM m_student_affairs.saf_student_orgs WHERE id = $3)))
        ORDER BY period_label DESC, name, id LIMIT $4
        "#,
    )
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

pub async fn create_org(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateOrgRequest>,
) -> Result<Json<ApiResponse<OrgRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "SAF_NAME_INVALID",
            Some("FR-EDU-10"),
            "Nama organisasi wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    let org_type = allowed(
        &req.org_type,
        &["OSIS", "OPPM", "BEM"],
        "org_type",
        "SAF_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let period_label = clean_text(&req.period_label, 40).ok_or_else(|| {
        invalid(
            "period_label",
            "SAF_PERIOD_INVALID",
            Some("FR-EDU-10"),
            "Periode wajib diisi, maksimal 40 karakter.",
            &req.period_label,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_student_affairs.saf_student_orgs (id, scope_type, scope_id, name, org_type, period_label)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (scope_id, org_type, period_label) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(org_type)
    .bind(&period_label)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SAF_ORG_DUPLICATE",
            Some("FR-EDU-10"),
            "Organisasi dengan tipe dan periode itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, OrgRow>(
        "SELECT id, name, org_type, period_label, created_at FROM m_student_affairs.saf_student_orgs WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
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
    fn normalizes_org_types() {
        assert_eq!(
            allowed(
                "osis",
                &["OSIS", "OPPM", "BEM"],
                "org_type",
                "SAF_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "OSIS"
        );
        assert!(
            allowed(
                "KARANG_TARUNA",
                &["OSIS", "OPPM", "BEM"],
                "org_type",
                "SAF_VALUE_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }
}

//! Report periods: list, create, update, delete, and PDF.

use super::*;

pub(super) const REPORT_PERIOD_TYPES: &[&str] = &[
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
pub(super) const REPORT_PERIOD_STATUSES: &[&str] = &["DRAFT", "ACTIVE", "COMPLETED"];
pub(super) const REPORT_SEMESTERS: &[&str] = &["GANJIL", "GENAP"];

pub(super) const REPORT_PERIOD_SELECT: &str = r#"
    SELECT rp.id, rp.name, rp.report_type, rp.period_id, p.name AS period_name,
           rp.semester, rp.study_group_id, g.name AS study_group_name,
           rp.fill_starts_on, rp.fill_ends_on, rp.status, rp.note,
           rp.created_at, rp.updated_at
    FROM m_academic.rpt_report_periods rp
    JOIN m_academic.edu_academic_periods p ON p.id = rp.period_id
    LEFT JOIN m_academic.edu_study_groups g ON g.id = rp.study_group_id
"#;

pub(super) fn clean_note(value: &str) -> Result<Option<String>, AppError> {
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

pub(super) fn optional_code(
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

pub(super) fn invalid_report_period_name(raw: &str) -> AppError {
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
pub(super) struct ReportPeriodEditRow {
    pub(super) name: String,
    pub(super) report_type: String,
    pub(super) period_id: Uuid,
    pub(super) semester: String,
    pub(super) study_group_id: Option<Uuid>,
    pub(super) fill_starts_on: NaiveDate,
    pub(super) fill_ends_on: NaiveDate,
    pub(super) status: String,
    pub(super) note: Option<String>,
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

pub(super) async fn fetch_report_period<'e, E>(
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

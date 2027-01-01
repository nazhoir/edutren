pub mod educations;
pub mod hr_admin;
pub mod portal;
pub mod positions;
pub mod profile_rules;
pub mod reports;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, patch, post},
};
use edutren_core::permissions::{
    Permission, auth_grants, require_permission, require_read_permission,
};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, oversight, state::AppState};
use edutren_shared::numbering::next_unused_number;
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use profile_rules::Satminkal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct CreateRequest {
    pub nik: String,
    /// May be empty when the NIK is already registered as a user; the name is taken from the account.
    #[serde(default)]
    pub full_name: String,
    pub birth_date: String,
    pub position: Option<String>,
    pub birth_place: String,
    pub gender: String,
    pub marital_status: String,
    pub spouse_name: Option<String>,
    /// K-62: `GURU` or `TENDIK` (education personnel).
    #[serde(default)]
    pub gtk_type: Option<String>,
    /// Placement & contact filled in on the employee form; previously accepted
    /// but not saved, so the list/detail showed "—".
    #[serde(default)]
    pub employment_type: Option<String>,
    /// Nomor induk pegawai. Empty = issued from the format in menu Nomor induk.
    #[serde(default)]
    pub member_number: Option<String>,
    #[serde(default)]
    pub nip: Option<String>,
    #[serde(default)]
    pub nuptk: Option<String>,
    #[serde(default)]
    pub nidn: Option<String>,
    #[serde(default)]
    pub nidk: Option<String>,
    #[serde(default)]
    pub nup: Option<String>,
    /// K-66: lima atribut terpisah (lihat `docs/1797673274_AUDIT_…`).
    #[serde(default)]
    pub employee_class: Option<String>,
    #[serde(default)]
    pub workforce_category: Option<String>,
    #[serde(default)]
    pub employment_status: Option<String>,
    #[serde(default)]
    pub functional_role: Option<String>,
    #[serde(default)]
    pub started_on: Option<String>,
    #[serde(default)]
    pub appointed_on: Option<String>,
    #[serde(default)]
    pub satminkal_type: Option<String>,
    #[serde(default)]
    pub satminkal_id: Option<Uuid>,
    #[serde(default)]
    pub satminkal_name: Option<String>,
    #[serde(default)]
    pub functional_position: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    /// Education history is filled in separately through `POST /employees/{id}/educations`;
    /// the employee form does not send it, so it must be optional.
    #[serde(default)]
    pub educations: Vec<EducationInput>,
}

/// `PATCH /api/v1/employees/{id}`: biodata that may be changed.
///
/// The NIK cannot be changed (identity corrections go through person data). Optional columns
/// use `Option<Option<T>>` so three states stay distinct: not sent
/// (do not touch), sent as `null` (clear), and sent with a value (change).
#[derive(Debug, Default, Deserialize)]
pub struct UpdateRequest {
    #[serde(default)]
    pub nik: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub birth_place: Option<String>,
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub marital_status: Option<String>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub spouse_name: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub position: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub gtk_type: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub employment_type: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub member_number: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub nip: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub nuptk: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub nidn: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub nidk: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub nup: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub employee_class: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub workforce_category: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub employment_status: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub functional_role: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub started_on: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub appointed_on: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub satminkal_type: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub satminkal_id: Option<Option<Uuid>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub satminkal_name: Option<Option<String>>,
    /// Status verifikasi data (UNVERIFIED/NEEDS_REVIEW/VERIFIED).
    #[serde(default)]
    pub data_verification_status: Option<String>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub functional_position: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub phone: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::some_or_null"
    )]
    pub email: Option<Option<String>>,
    /// When sent, the whole education history is replaced and validated with BR-HR-01.
    #[serde(default)]
    pub educations: Option<Vec<EducationInput>>,
}

/// `POST /api/v1/employees/{id}/status`: inactive, retired, terminated, or active again.
#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    /// Effective date of the status change (YYYY-MM-DD); defaults to today.
    #[serde(default)]
    pub effective_on: Option<String>,
    /// The SK behind the status change (optional).
    #[serde(default)]
    pub sk_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EducationInput {
    pub level: String,
    pub year_in: Option<i32>,
    /// Optional on deserialization so empty rows produce per-column validation
    /// errors, not a `422` body rejection that users cannot read.
    #[serde(default)]
    pub year_out: Option<i32>,
    /// School, madrasah, pesantren, or university that issued the diploma.
    #[serde(default)]
    pub school_name: Option<String>,
    pub diploma_number: Option<String>,
    pub diploma_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EmployeeRow {
    pub id: Uuid,
    pub nik: String,
    pub full_name: String,
    pub birth_date: chrono::NaiveDate,
    pub education: Option<String>,
    pub position: Option<String>,
    pub employment_type: Option<String>,
    pub member_number: Option<String>,
    pub gender: Option<String>,
    pub gtk_type: Option<String>,
    pub employee_class: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
    pub functional_role: Option<String>,
    pub data_verification_status: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub nidn: Option<String>,
    pub functional_position: Option<String>,
    /// The institution that owns the row; empty for employees of the Foundation itself.
    #[sqlx(default)]
    pub institution_id: Option<Uuid>,
    #[sqlx(default)]
    pub institution_name: Option<String>,
}

/// Details of one employee for the detail page (`GET /api/v1/employees/{id}`).
#[derive(Debug, Serialize, FromRow)]
pub struct EmployeeDetail {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub person_id: Option<Uuid>,
    pub nik: String,
    pub full_name: String,
    pub birth_date: chrono::NaiveDate,
    pub birth_place: Option<String>,
    pub gender: Option<String>,
    pub marital_status: Option<String>,
    pub spouse_name: Option<String>,
    pub education: Option<String>,
    pub position: Option<String>,
    pub gtk_type: Option<String>,
    pub employment_type: Option<String>,
    pub member_number: Option<String>,
    pub nip: Option<String>,
    pub nuptk: Option<String>,
    pub nidn: Option<String>,
    pub nidk: Option<String>,
    pub nup: Option<String>,
    pub employee_class: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
    pub functional_role: Option<String>,
    pub started_on: Option<chrono::NaiveDate>,
    pub appointed_on: Option<chrono::NaiveDate>,
    pub satminkal_type: Option<String>,
    pub satminkal_id: Option<Uuid>,
    pub satminkal_name: Option<String>,
    pub data_verification_status: String,
    pub functional_position: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub sk_letter_id: Option<Uuid>,
    pub sk_issued_at: Option<chrono::DateTime<chrono::Utc>>,
    pub base_salary_minor: i64,
    pub ter_category: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EducationRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub level: String,
    pub year_in: Option<i32>,
    pub year_out: i32,
    pub school_name: Option<String>,
    pub diploma_number: Option<String>,
    pub diploma_key: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Read port: the employee's PPh 21 TER category in that workspace.
/// `None` when the employee does not exist; `Some(None)` when the column is empty.
pub async fn ter_category<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
) -> Result<Option<Option<String>>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT ter_category FROM m_employees.mod_employees
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(employee_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

/// Read port: salary calculation basis of all active employees in one workspace
/// for a pay period: `(employee_id, base_salary_minor, ter_category)`.
pub async fn active_payroll_baselines<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Vec<(Uuid, i64, Option<String>)>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, base_salary_minor, ter_category
         FROM m_employees.mod_employees
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
         ORDER BY id",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(executor)
    .await?)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/summary", get(reports::summary))
        .route("/reports/expiring-sk", get(reports::expiring_sk))
        .route("/reports/unverified", get(reports::unverified))
        .route("/import", post(reports::import))
        .route("/export", get(export_employees))
        .route("/{id}", get(get_one).patch(update))
        .route(
            "/{id}/educations",
            get(educations::list).post(educations::create),
        )
        .route(
            "/{id}/educations/{education_id}",
            patch(educations::update).delete(educations::remove),
        )
        .route(
            "/{id}/sk",
            get(hr_admin::list_sk).post(hr_admin::create_sk_document),
        )
        .route("/{id}/sk/{sk_id}", patch(hr_admin::update_sk_document))
        .route("/{id}/sk/{sk_id}/issue", post(hr_admin::issue_sk_document))
        .route(
            "/{id}/sk/{sk_id}/revoke",
            post(hr_admin::revoke_sk_document),
        )
        .route(
            "/{id}/sk/{sk_id}/supersede",
            post(hr_admin::supersede_sk_document),
        )
        .route("/{id}/sk/{sk_id}/file", get(hr_admin::get_sk_file))
        .route(
            "/{id}/assignments",
            get(hr_admin::list_assignments).post(hr_admin::create_assignment),
        )
        .route(
            "/{id}/assignments/{assignment_id}",
            patch(hr_admin::update_assignment),
        )
        .route("/{id}/history", get(hr_admin::history))
        .route("/{id}/status", post(change_status))
        .merge(positions::router())
}

/// Employee portal routes, mounted by the server at `/portal/employees`.
pub fn portal_router() -> Router<AppState> {
    portal::portal_router()
}

/// K-62: the GTK type is only `GURU` or `TENDIK`; empty is allowed for old data.
pub fn valid_gtk_type(value: Option<&str>) -> bool {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => true,
        Some(value) => matches!(value.to_uppercase().as_str(), "GURU" | "TENDIK"),
    }
}

pub fn valid_nik(nik: &str) -> bool {
    let nik = nik.trim();
    nik.len() == 16 && nik.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EducationLevelKind {
    Primary,
    Higher,
    Tertiary,
    Other,
}

fn education_level_kind(level: &str) -> EducationLevelKind {
    let upper = level.trim().to_uppercase();
    if upper.starts_with("SD") || upper.starts_with("MI") {
        EducationLevelKind::Primary
    } else if upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| matches!(part, "D1" | "D2" | "D3" | "D4" | "S1" | "S2" | "S3"))
    {
        EducationLevelKind::Tertiary
    } else if upper.starts_with("SMA")
        || upper.starts_with("SMK")
        || upper.starts_with("MA")
        || upper.starts_with("SLTA")
        || upper.contains("PESANTREN")
        || upper.contains("MAHAD")
    {
        EducationLevelKind::Higher
    } else {
        EducationLevelKind::Other
    }
}

fn filled(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|v| !v.is_empty())
}

fn cleaned(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

/// Pure BR-HR-01 check for biodata and education history.
pub fn validate_hr_profile(req: &CreateRequest) -> Result<(), AppError> {
    let mut errors = profile_errors(req);
    errors.extend(education_errors(&req.educations));
    validation_result(errors)
}

/// BR-HR-01 on the update path: biodata is always checked; the education history is only
/// checked when the caller sends its replacement. Old data that does not have two
/// education rows yet must not block biodata corrections.
fn validate_hr_update(
    req: &CreateRequest,
    educations: Option<&[EducationInput]>,
) -> Result<(), AppError> {
    let mut errors = profile_errors(req);
    if let Some(educations) = educations {
        errors.extend(education_errors(educations));
        errors.extend(school_errors(educations));
    }
    validation_result(errors)
}

fn validation_result(errors: Vec<FieldError>) -> Result<(), AppError> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::validation(
            "HR_PROFILE_INCOMPLETE",
            Some("BR-HR-01"),
            "Lengkapi biodata dan riwayat pendidikan GTK.",
            errors,
        ))
    }
}

fn profile_errors(req: &CreateRequest) -> Vec<FieldError> {
    let mut errors = Vec::new();

    if req.full_name.trim().is_empty() {
        errors.push(FieldError {
            field: "full_name".to_string(),
            issue: "Nama wajib diisi.".to_string(),
        });
    }
    if req.birth_place.trim().is_empty() {
        errors.push(FieldError {
            field: "birth_place".to_string(),
            issue: "Tempat lahir wajib diisi.".to_string(),
        });
    }
    if !matches!(req.gender.trim().to_uppercase().as_str(), "L" | "P") {
        errors.push(FieldError {
            field: "gender".to_string(),
            issue: "Jenis kelamin harus L atau P.".to_string(),
        });
    }
    if !valid_gtk_type(req.gtk_type.as_deref()) {
        errors.push(FieldError {
            field: "gtk_type".to_string(),
            issue: "Jenis GTK harus GURU atau TENDIK.".to_string(),
        });
    }
    if req.marital_status.trim().eq_ignore_ascii_case("KAWIN")
        && !filled(req.spouse_name.as_deref())
    {
        errors.push(FieldError {
            field: "spouse_name".to_string(),
            issue: "Nama pasangan wajib diisi jika status Kawin.".to_string(),
        });
    }
    errors
}

fn education_errors(educations: &[EducationInput]) -> Vec<FieldError> {
    let mut errors = Vec::new();

    if educations.len() < 2 {
        errors.push(FieldError {
            field: "educations".to_string(),
            issue: "Minimal 2 riwayat pendidikan wajib diisi.".to_string(),
        });
    } else {
        if !educations
            .iter()
            .any(|e| education_level_kind(&e.level) == EducationLevelKind::Primary)
        {
            errors.push(FieldError {
                field: "educations".to_string(),
                issue: "Wajib memiliki riwayat pendidikan SD/MI.".to_string(),
            });
        }
        if !educations.iter().any(|e| {
            matches!(
                education_level_kind(&e.level),
                EducationLevelKind::Higher | EducationLevelKind::Tertiary
            )
        }) {
            errors.push(FieldError {
                field: "educations".to_string(),
                issue: "Wajib memiliki pendidikan terakhir SLTA/sederajat ke atas.".to_string(),
            });
        }
    }

    for (index, education) in educations.iter().enumerate() {
        errors.extend(
            education_row_errors(education)
                .into_iter()
                .map(|(field, issue)| FieldError {
                    field: format!("educations[{index}].{field}"),
                    issue: issue.to_string(),
                }),
        );
    }

    errors
}

/// What one level is still missing, by column; the caller names the field.
fn education_row_errors(education: &EducationInput) -> Vec<(&'static str, &'static str)> {
    let mut errors = Vec::new();
    match education.year_out {
        None => errors.push(("year_out", "Tahun lulus wajib diisi.")),
        Some(year) if year <= 0 => errors.push(("year_out", "Tahun lulus harus lebih dari 0.")),
        Some(year) if education.year_in.is_some_and(|start| year < start) => {
            errors.push(("year_out", "Tahun lulus mendahului tahun masuk."))
        }
        Some(_) => {}
    }
    let kind = education_level_kind(&education.level);
    if matches!(
        kind,
        EducationLevelKind::Higher | EducationLevelKind::Tertiary
    ) {
        if !filled(education.diploma_number.as_deref()) {
            errors.push((
                "diploma_number",
                "Nomor ijazah wajib diisi untuk jenjang SLTA ke atas.",
            ));
        }
        if !filled(education.diploma_key.as_deref()) {
            errors.push((
                "diploma_key",
                "Scan ijazah wajib diunggah untuk jenjang SLTA ke atas.",
            ));
        }
    }
    if kind == EducationLevelKind::Tertiary && education.year_in.is_none() {
        errors.push((
            "year_in",
            "Tahun masuk wajib diisi untuk jenjang perguruan tinggi.",
        ));
    }
    errors
}

/// Forms always name the school; older rows and recruitment conversions may not know it.
fn school_errors(educations: &[EducationInput]) -> Vec<FieldError> {
    educations
        .iter()
        .enumerate()
        .filter(|(_, education)| !filled(education.school_name.as_deref()))
        .map(|(index, _)| FieldError {
            field: format!("educations[{index}].school_name"),
            issue: "Nama sekolah/lembaga/perguruan tinggi wajib diisi.".to_string(),
        })
        .collect()
}

/// BR-HR-02: only MANAGED institutions need foundation approval before SK issuance.
pub fn requires_sk_approval(governance_mode: Option<&str>) -> bool {
    governance_mode.is_some_and(|mode| mode.trim().eq_ignore_ascii_case("MANAGED"))
}

async fn active_governance_mode(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Option<String>, AppError> {
    let Some(institution_id) = auth.institution_id else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT governance_mode FROM core_institutions WHERE id = $1",
    )
    .bind(institution_id)
    .fetch_optional(&state.pool)
    .await?)
}

/// Employee list filters (K-66 Stage 7). All fields are optional and can be combined.
#[derive(Debug, Default, Deserialize)]
pub struct EmployeeListQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    /// Search by name, NIK, NIP, NUPTK, NIDN, NIDK, NUP, or member number.
    pub q: Option<String>,
    pub status: Option<String>,
    pub employee_class: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
    /// Unit id (`core_org_units`) on an active/planned assignment.
    pub unit_id: Option<Uuid>,
    /// One institution of the Foundation (Foundation workspace only).
    pub institution_id: Option<Uuid>,
}

/// K-66: keyset pagination + server-side search/filters.
///
/// The NIK is masked in the list unless the caller holds `HrWrite` (K-K). Full
/// details are still available at `GET /employees/{id}` for write permission holders.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<EmployeeListQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<EmployeeRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let limit = page.limit.unwrap_or(200).clamp(1, 200);
    let scope = oversight::read_scope(&state.pool, &auth, page.institution_id).await?;
    let q = page
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let status = page
        .status
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_uppercase);
    let employee_class = page
        .employee_class
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_uppercase);
    let workforce_category = page
        .workforce_category
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_uppercase);
    let employment_status = page
        .employment_status
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_uppercase);
    let can_read_full = auth_grants(&auth, Permission::HrWrite);

    let filter_sql = format!(
        r#"
        FROM m_employees.mod_employees e
        WHERE {}
          AND ($3::uuid IS NULL OR id < $3)
          AND ($4::text IS NULL OR full_name ILIKE '%' || $4 || '%'
               OR nik ILIKE '%' || $4 || '%'
               OR COALESCE(nip, '') ILIKE '%' || $4 || '%'
               OR COALESCE(nuptk, '') ILIKE '%' || $4 || '%'
               OR COALESCE(nidn, '') ILIKE '%' || $4 || '%'
               OR COALESCE(nidk, '') ILIKE '%' || $4 || '%'
               OR COALESCE(nup, '') ILIKE '%' || $4 || '%'
               OR COALESCE(member_number, '') ILIKE '%' || $4 || '%')
          AND ($5::text IS NULL OR status = $5)
          AND ($6::text IS NULL OR employee_class = $6)
          AND ($7::text IS NULL OR workforce_category = $7)
          AND ($8::text IS NULL OR employment_status = $8)
          AND ($9::uuid IS NULL OR id IN (
              SELECT employee_id FROM m_employees.hr_position_assignments
              WHERE unit_id = $9 AND status IN ('ACTIVE', 'PLANNED')))
    "#,
        oversight::scope_filter("e", 10)
    );
    let sql = format!(
        "SELECT id,
                CASE WHEN $11::boolean AND scope_id = $2 THEN nik ELSE '****' || right(nik, 4) END AS nik,
                full_name, birth_date, education, position, employment_type,
                member_number, gender, gtk_type, employee_class, workforce_category,
                employment_status, functional_role, data_verification_status,
                status, created_at, nidn, functional_position,
                CASE WHEN scope_type = 'INSTITUTION' THEN scope_id END AS institution_id,
                (SELECT i.name FROM core_institutions i WHERE i.id = e.scope_id) AS institution_name
         {filter_sql}
         ORDER BY id DESC LIMIT $12"
    );
    let mut tx = scope.begin(&state.pool, &auth).await?;
    let rows = sqlx::query_as::<_, EmployeeRow>(&sql)
        .bind(scope.scope_type.as_str())
        .bind(scope.own_id)
        .bind(page.cursor)
        .bind(q.as_deref())
        .bind(status.as_deref())
        .bind(employee_class.as_deref())
        .bind(workforce_category.as_deref())
        .bind(employment_status.as_deref())
        .bind(page.unit_id)
        .bind(&scope.institutions)
        .bind(can_read_full)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) {filter_sql}"))
        .bind(scope.scope_type.as_str())
        .bind(scope.own_id)
        .bind(None::<Uuid>)
        .bind(q.as_deref())
        .bind(status.as_deref())
        .bind(employee_class.as_deref())
        .bind(workforce_category.as_deref())
        .bind(employment_status.as_deref())
        .bind(page.unit_id)
        .bind(&scope.institutions)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(
        edutren_shared::PaginatedResponse::from_keyset_with_total(
            rows,
            limit,
            Some(total),
            |row| row.id,
        ),
    ))
}

/// Export the employee list as CSV; NIK is masked, other columns follow the read list.
pub async fn export_employees(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    edutren_core::export::export_csv_page(
        &state,
        &auth,
        "pegawai.csv",
        &[
            "nik_masked",
            "nama",
            "nomor_anggota",
            "jenis_pegawai",
            "kategori_tenaga_kerja",
            "peran_fungsional",
            "status_kepegawaian",
            "pendidikan",
            "jabatan",
            "satminkal",
            "verifikasi_data",
            "status",
        ],
        r#"
        SELECT id, '****' || right(nik, 4) AS nik_masked,
               full_name,
               member_number,
               employee_class,
               workforce_category,
               functional_role,
               employment_status,
               education,
               position,
               satminkal_name,
               data_verification_status,
               status
        FROM m_employees.mod_employees
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (full_name, id) > (SELECT full_name, id FROM m_employees.mod_employees WHERE id = $3))
        ORDER BY full_name, id LIMIT $4
        "#,
        &page,
    )
    .await
}

/// `GET /api/v1/employees/{id}`: details of one employee in the active workspace.
pub async fn get_one(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<EmployeeDetail>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut row = sqlx::query_as::<_, EmployeeDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, marital_status, spouse_name, education, position,
               gtk_type, employment_type, member_number, nip, nuptk, nidn, nidk, nup,
               employee_class, workforce_category, employment_status, functional_role,
               started_on, appointed_on, satminkal_type, satminkal_id, satminkal_name,
               data_verification_status, functional_position, phone, email, status,
               sk_letter_id, sk_issued_at, base_salary_minor, ter_category, created_at
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))?;
    // K-K: the list/detail is readable by all `HrRead` holders, but the full NIK/contact is only
    // for `HrWrite` holders so personal data does not leak to other roles.
    if !auth_grants(&auth, Permission::HrWrite) {
        row.nik = mask_nik(&row.nik);
        row.phone = row.phone.as_deref().map(mask_contact);
        row.email = row.email.as_deref().map(mask_email);
    } else {
        // F1.06: a full view of one record's personal data is recorded in the audit log.
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "mod_employees",
                entity_id: row.id,
                action: edutren_shared::pii::PII_VIEWED,
                before_state: None,
                after_state: Some(serde_json::json!({ "fields": ["nik", "phone", "email"] })),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        tx.commit().await?;
    }
    Ok(Json(ApiResponse::new(row)))
}

/// The full NIK is only for write permission holders; the masked form keeps 4 digits.
pub fn mask_nik(nik: &str) -> String {
    let digits: Vec<char> = nik.chars().collect();
    if digits.len() <= 4 {
        return "****".to_string();
    }
    format!(
        "****{}",
        digits[digits.len() - 4..].iter().collect::<String>()
    )
}

/// Phone: keep the last 4 digits.
pub fn mask_contact(value: &str) -> String {
    let value = value.trim();
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    format!(
        "****{}",
        chars[chars.len() - 4..].iter().collect::<String>()
    )
}

/// Email: keep the first letter and the domain.
pub fn mask_email(value: &str) -> String {
    match value.split_once('@') {
        Some((local, domain)) if !local.is_empty() => {
            let first = local.chars().next().unwrap_or('*');
            format!("{first}***@{domain}")
        }
        _ => "****".to_string(),
    }
}

/// Creates an employee profile. Reused by mod-recruitment for 1-click conversion.
pub async fn issue_employee(
    state: &AppState,
    auth: &AuthContext,
    req: &CreateRequest,
) -> Result<EmployeeRow, AppError> {
    if !valid_nik(&req.nik) {
        return Err(AppError::validation(
            "INVALID_NIK",
            Some("BR-EMP-01"),
            "NIK harus 16 digit angka.",
            vec![FieldError {
                field: "nik".to_string(),
                issue: "Gunakan 16 digit angka sesuai NIK KTP.".to_string(),
            }],
        ));
    }
    // The NIK is the person key: the name need not be retyped when the account already exists.
    let mut req = req.clone();
    if req.full_name.trim().is_empty() {
        req.full_name = sqlx::query_scalar::<_, Option<String>>("SELECT edutren_person_name($1)")
            .bind(req.nik.trim())
            .fetch_one(&state.pool)
            .await?
            .unwrap_or_default();
    }
    if req.full_name.trim().is_empty() {
        return Err(AppError::validation(
            "NAME_REQUIRED",
            Some("BR-EMP-01"),
            "Nama wajib diisi bila NIK belum terdaftar sebagai pengguna.",
            vec![FieldError {
                field: "full_name".to_string(),
                issue: "Isi nama lengkap atau daftarkan pengguna dengan NIK ini.".to_string(),
            }],
        ));
    }
    let birth_date =
        chrono::NaiveDate::parse_from_str(req.birth_date.trim(), "%Y-%m-%d").map_err(|_| {
            AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD.")
        })?;
    validate_hr_profile(&req)?;
    profile_rules::pair_category(&mut req.gtk_type, &mut req.workforce_category);

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    // BR-HR-02: in MANAGED mode new employees have status PENDING_SK until the SK
    // is approved and issued (outbox handler).
    let governance_mode = active_governance_mode(state, auth).await?;
    let status = if requires_sk_approval(governance_mode.as_deref()) {
        "PENDING_SK"
    } else {
        "ACTIVE"
    };
    let employee_class = req
        .employee_class
        .as_deref()
        .map(hr_admin::validate_employee_class)
        .transpose()?;
    let workforce_category = req
        .workforce_category
        .as_deref()
        .map(hr_admin::validate_workforce_category)
        .transpose()?;
    let started_on = hr_admin::optional_date(&req.started_on, "started_on")?;
    let appointed_on = hr_admin::optional_date(&req.appointed_on, "appointed_on")?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let employment_status = match req.employment_status.as_deref() {
        Some(value) => Some(
            hr_admin::validate_employment_status(&mut tx, scope_type.as_str(), scope_id, value)
                .await?,
        ),
        None => None,
    };
    let satminkal = profile_rules::resolve_satminkal(
        &mut tx,
        auth,
        Satminkal {
            kind: req.satminkal_type.clone(),
            id: req.satminkal_id,
            name: req.satminkal_name.clone(),
        },
    )
    .await?;
    // Nomor induk pegawai: a typed value is kept; an empty one is issued from the format in
    // menu Nomor induk, skipping numbers already in use.
    let member_number = match cleaned(req.member_number.as_deref()) {
        Some(value) => Some(value),
        None => Some(
            next_unused_number(
                &mut tx,
                scope_id,
                auth.foundation_id,
                "EMPLOYEE",
                "SELECT EXISTS (SELECT 1 FROM m_employees.mod_employees WHERE scope_id = $1 AND member_number = $2)",
            )
            .await?,
        ),
    };
    let result = sqlx::query(
        r#"
        INSERT INTO m_employees.mod_employees
            (id, scope_type, scope_id, nik, full_name, birth_date, position,
             gtk_type, birth_place, gender, marital_status, spouse_name, status,
             employment_type, nip, nuptk, nidn, functional_position, phone, email,
             nidk, nup, employee_class, workforce_category, employment_status,
             functional_role, started_on, appointed_on, satminkal_type, satminkal_id,
             satminkal_name, data_verification_status, member_number)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
                $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26,
                $27, $28, $29, $30, $31, 'VERIFIED', $32)
        ON CONFLICT (scope_id, nik) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.nik.trim())
    .bind(req.full_name.trim())
    .bind(birth_date)
    .bind(
        req.position
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.gtk_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_uppercase),
    )
    .bind(req.birth_place.trim())
    .bind(req.gender.trim().to_uppercase())
    .bind(req.marital_status.trim().to_uppercase())
    .bind(cleaned(req.spouse_name.as_deref()))
    .bind(status)
    .bind(
        req.employment_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_uppercase),
    )
    .bind(cleaned(req.nip.as_deref()))
    .bind(cleaned(req.nuptk.as_deref()))
    .bind(cleaned(req.nidn.as_deref()))
    .bind(cleaned(req.functional_position.as_deref()))
    .bind(cleaned(req.phone.as_deref()))
    .bind(cleaned(req.email.as_deref()))
    .bind(cleaned(req.nidk.as_deref()))
    .bind(cleaned(req.nup.as_deref()))
    .bind(employee_class.as_deref())
    .bind(workforce_category.as_deref())
    .bind(employment_status.as_deref())
    .bind(cleaned(req.functional_role.as_deref()).map(|value| value.to_ascii_uppercase()))
    .bind(started_on)
    .bind(appointed_on)
    .bind(satminkal.kind)
    .bind(satminkal.id)
    .bind(satminkal.name)
    .bind(member_number)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "NIK_ALREADY_USED",
            None,
            "NIK sudah terdaftar pada ruang kerja ini.",
        ));
    }

    // BR-IDN-01: employees and students with the same NIK share one core_persons row.
    let person_id: Option<Uuid> =
        sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(Uuid::now_v7())
            .bind(auth.foundation_id)
            .bind(auth.institution_id)
            .bind(req.nik.trim())
            .bind(req.full_name.trim())
            .bind(birth_date)
            .bind(req.birth_place.trim())
            .bind(req.gender.trim().to_uppercase())
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("UPDATE m_employees.mod_employees SET person_id = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
        .bind(person_id)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;

    for education in &req.educations {
        sqlx::query(
            r#"
            INSERT INTO m_employees.mod_employee_educations
                (id, scope_type, scope_id, employee_id, level, year_in, year_out,
                 diploma_number, diploma_key, school_name)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .bind(education.level.trim())
        .bind(education.year_in)
        .bind(education.year_out)
        .bind(cleaned(education.diploma_number.as_deref()))
        .bind(cleaned(education.diploma_key.as_deref()))
        .bind(cleaned(education.school_name.as_deref()))
        .execute(&mut *tx)
        .await?;
    }

    // K-66: the status history starts when the employee row is created. The start date
    // (when set) is used as the effective date; otherwise the recording date.
    sqlx::query(
        r#"
        INSERT INTO m_employees.hr_employment_status_history
            (id, scope_type, scope_id, employee_id, status, effective_on, reason, created_by)
        VALUES ($1, $2, $3, $4, $5, COALESCE($6::date, CURRENT_DATE),
                'Pencatatan pegawai baru', $7)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(status)
    .bind(started_on)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, EmployeeRow>(
        r#"
        SELECT id, nik, full_name, birth_date, education, position, employment_type,
               member_number, gender, gtk_type, employee_class, workforce_category,
               employment_status, functional_role, data_verification_status,
               status, created_at, nidn, functional_position
        FROM m_employees.mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<EmployeeRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    validation_result(school_errors(&req.educations))?;
    let row = issue_employee(&state, &auth, &req).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `PATCH /api/v1/employees/{id}`: change biodata with module validation.
///
/// The generic `/rows` path used to bypass BR-HR-01 and even allowed the NIK and
/// `person_id` to be overwritten. This handler rejects NIK changes and uses the same
/// validation as creation; the education history is only validated when sent again.
pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(mut req): Json<UpdateRequest>,
) -> Result<Json<ApiResponse<EmployeeDetail>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    let existing = sqlx::query_as::<_, EmployeeDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, marital_status, spouse_name, education, position,
               gtk_type, employment_type, member_number, nip, nuptk, nidn, nidk, nup,
               employee_class, workforce_category, employment_status, functional_role,
               started_on, appointed_on, satminkal_type, satminkal_id, satminkal_name,
               data_verification_status, functional_position, phone, email, status,
               sk_letter_id, sk_issued_at, base_salary_minor, ter_category, created_at
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))?;

    if let Some(nik) = req.nik.as_deref()
        && nik.trim() != existing.nik
    {
        return Err(AppError::validation(
            "NIK_IMMUTABLE",
            Some("BR-EMP-01"),
            "NIK tidak dapat diubah; koreksi identitas lewat data orang.",
            vec![FieldError {
                field: "nik".to_string(),
                issue: "NIK adalah kunci identitas orang dan tidak dapat diubah di sini."
                    .to_string(),
            }],
        ));
    }

    // The GTK type and the workforce category say the same thing: changing one moves the other.
    if let Some(gtk_type) = &req.gtk_type {
        req.workforce_category = Some(gtk_type.as_deref().and_then(profile_rules::category_of));
    } else if let Some(category) = &req.workforce_category {
        req.gtk_type = Some(category.as_deref().and_then(profile_rules::gtk_type_of));
    }
    if req.satminkal_type.is_some() || req.satminkal_id.is_some() || req.satminkal_name.is_some() {
        let same_kind = req
            .satminkal_type
            .as_ref()
            .is_none_or(|kind| *kind == existing.satminkal_type);
        let satminkal = profile_rules::resolve_satminkal(
            &mut tx,
            &auth,
            Satminkal {
                kind: req
                    .satminkal_type
                    .clone()
                    .unwrap_or_else(|| existing.satminkal_type.clone()),
                id: req
                    .satminkal_id
                    .unwrap_or(existing.satminkal_id.filter(|_| same_kind)),
                name: req
                    .satminkal_name
                    .clone()
                    .unwrap_or_else(|| existing.satminkal_name.clone()),
            },
        )
        .await?;
        req.satminkal_type = Some(satminkal.kind);
        req.satminkal_id = Some(satminkal.id);
        req.satminkal_name = Some(satminkal.name);
    }

    let existing_educations = sqlx::query_as::<_, EducationRow>(
        r#"
        SELECT e.id, e.employee_id, e.level, e.year_in, e.year_out, e.school_name, e.diploma_number,
               e.diploma_key, e.created_at
        FROM m_employees.mod_employee_educations e
        JOIN m_employees.mod_employees m ON m.id = e.employee_id
        WHERE e.employee_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
        ORDER BY e.year_out DESC, e.created_at DESC
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut merged = CreateRequest {
        nik: existing.nik.clone(),
        full_name: existing.full_name.clone(),
        birth_date: existing.birth_date.to_string(),
        position: existing.position.clone(),
        birth_place: existing.birth_place.clone().unwrap_or_default(),
        gender: existing.gender.clone().unwrap_or_default(),
        marital_status: existing.marital_status.clone().unwrap_or_default(),
        spouse_name: existing.spouse_name.clone(),
        gtk_type: existing.gtk_type.clone(),
        employment_type: existing.employment_type.clone(),
        member_number: existing.member_number.clone(),
        nip: existing.nip.clone(),
        nuptk: existing.nuptk.clone(),
        nidn: existing.nidn.clone(),
        nidk: existing.nidk.clone(),
        nup: existing.nup.clone(),
        employee_class: existing.employee_class.clone(),
        workforce_category: existing.workforce_category.clone(),
        employment_status: existing.employment_status.clone(),
        functional_role: existing.functional_role.clone(),
        started_on: existing.started_on.map(|date| date.to_string()),
        appointed_on: existing.appointed_on.map(|date| date.to_string()),
        satminkal_type: existing.satminkal_type.clone(),
        satminkal_id: existing.satminkal_id,
        satminkal_name: existing.satminkal_name.clone(),
        functional_position: existing.functional_position.clone(),
        phone: existing.phone.clone(),
        email: existing.email.clone(),
        educations: existing_educations
            .iter()
            .map(|education| EducationInput {
                level: education.level.clone(),
                year_in: education.year_in,
                year_out: Some(education.year_out),
                school_name: education.school_name.clone(),
                diploma_number: education.diploma_number.clone(),
                diploma_key: education.diploma_key.clone(),
            })
            .collect(),
    };
    if let Some(value) = &req.full_name {
        merged.full_name = value.clone();
    }
    if let Some(value) = &req.birth_place {
        merged.birth_place = value.clone();
    }
    if let Some(value) = &req.birth_date {
        merged.birth_date = value.clone();
    }
    if let Some(value) = &req.gender {
        merged.gender = value.clone();
    }
    if let Some(value) = &req.marital_status {
        merged.marital_status = value.clone();
    }
    if let Some(value) = &req.spouse_name {
        merged.spouse_name = value.clone();
    }
    if let Some(value) = &req.position {
        merged.position = value.clone();
    }
    if let Some(value) = &req.gtk_type {
        merged.gtk_type = value.clone();
    }
    if let Some(value) = &req.employment_type {
        merged.employment_type = value.clone();
    }
    if let Some(value) = &req.nip {
        merged.nip = value.clone();
    }
    if let Some(value) = &req.nuptk {
        merged.nuptk = value.clone();
    }
    if let Some(value) = &req.nidn {
        merged.nidn = value.clone();
    }
    if let Some(value) = &req.nidk {
        merged.nidk = value.clone();
    }
    if let Some(value) = &req.nup {
        merged.nup = value.clone();
    }
    if let Some(value) = &req.employee_class {
        merged.employee_class = value
            .clone()
            .map(|item| hr_admin::validate_employee_class(&item))
            .transpose()?;
    }
    if let Some(value) = &req.workforce_category {
        merged.workforce_category = value
            .clone()
            .map(|item| hr_admin::validate_workforce_category(&item))
            .transpose()?;
    }
    if let Some(value) = &req.employment_status {
        merged.employment_status = match value {
            Some(item) => Some(
                hr_admin::validate_employment_status(&mut tx, scope_type.as_str(), scope_id, item)
                    .await?,
            ),
            None => None,
        };
    }
    if let Some(value) = &req.functional_role {
        merged.functional_role = value
            .clone()
            .map(|item| item.trim().to_ascii_uppercase())
            .filter(|item| !item.is_empty());
    }
    if let Some(value) = &req.started_on {
        merged.started_on = value.clone();
    }
    if let Some(value) = &req.appointed_on {
        merged.appointed_on = value.clone();
    }
    if let Some(value) = &req.satminkal_type {
        merged.satminkal_type = value.clone();
    }
    if let Some(value) = &req.satminkal_id {
        merged.satminkal_id = *value;
    }
    if let Some(value) = &req.satminkal_name {
        merged.satminkal_name = value.clone();
    }
    if let Some(value) = &req.functional_position {
        merged.functional_position = value.clone();
    }
    if let Some(value) = &req.phone {
        merged.phone = value.clone();
    }
    if let Some(value) = &req.email {
        merged.email = value.clone();
    }
    validate_hr_update(&merged, req.educations.as_deref())?;

    if req.birth_date.is_some() {
        chrono::NaiveDate::parse_from_str(merged.birth_date.trim(), "%Y-%m-%d").map_err(|_| {
            AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD.")
        })?;
    }

    let mut sets = Vec::new();
    let mut values: Vec<Option<String>> = Vec::new();
    macro_rules! set_value {
        ($column:literal, $value:expr, $cast:literal) => {
            if let Some(value) = $value {
                values.push(
                    value
                        .map(|item: String| item.trim().to_string())
                        .filter(|item| !item.is_empty()),
                );
                sets.push(format!("{0} = ${1}{2}", $column, values.len() + 3, $cast));
            }
        };
    }

    set_value!("full_name", req.full_name.clone().map(Some), "");
    set_value!("birth_place", req.birth_place.clone().map(Some), "");
    set_value!("birth_date", req.birth_date.clone().map(Some), "::date");
    set_value!(
        "gender",
        req.gender
            .clone()
            .map(|value| Some(value.trim().to_uppercase())),
        ""
    );
    set_value!(
        "marital_status",
        req.marital_status
            .clone()
            .map(|value| Some(value.trim().to_uppercase())),
        ""
    );
    set_value!("spouse_name", req.spouse_name.clone(), "");
    set_value!("position", req.position.clone(), "");
    set_value!(
        "gtk_type",
        req.gtk_type
            .clone()
            .map(|value| value.map(|item| item.trim().to_uppercase())),
        ""
    );
    set_value!(
        "employment_type",
        req.employment_type
            .clone()
            .map(|value| value.map(|item| item.trim().to_uppercase())),
        ""
    );
    set_value!("member_number", req.member_number.clone(), "");
    set_value!("nip", req.nip.clone(), "");
    set_value!("nuptk", req.nuptk.clone(), "");
    set_value!("nidn", req.nidn.clone(), "");
    set_value!(
        "nidk",
        req.nidk
            .clone()
            .map(|value| value.map(|item| item.trim().to_string())),
        ""
    );
    set_value!(
        "nup",
        req.nup
            .clone()
            .map(|value| value.map(|item| item.trim().to_string())),
        ""
    );
    set_value!(
        "employee_class",
        req.employee_class
            .clone()
            .map(|value| value.map(|item| item.trim().to_ascii_uppercase())),
        ""
    );
    set_value!(
        "workforce_category",
        req.workforce_category
            .clone()
            .map(|value| value.map(|item| item.trim().to_ascii_uppercase())),
        ""
    );
    set_value!(
        "employment_status",
        req.employment_status
            .clone()
            .map(|value| value.map(|item| item.trim().to_ascii_uppercase())),
        ""
    );
    set_value!(
        "functional_role",
        req.functional_role
            .clone()
            .map(|value| value.map(|item| item.trim().to_ascii_uppercase())),
        ""
    );
    set_value!("started_on", req.started_on.clone(), "::date");
    set_value!("appointed_on", req.appointed_on.clone(), "::date");
    set_value!(
        "satminkal_type",
        req.satminkal_type
            .clone()
            .map(|value| value.map(|item| item.trim().to_ascii_uppercase())),
        ""
    );
    set_value!(
        "satminkal_id",
        req.satminkal_id.map(|value| value.map(|id| id.to_string())),
        "::uuid"
    );
    set_value!("satminkal_name", req.satminkal_name.clone(), "");
    let verification = match req.data_verification_status.as_deref() {
        Some(value) => {
            let value = value.trim().to_ascii_uppercase();
            if !matches!(value.as_str(), "UNVERIFIED" | "NEEDS_REVIEW" | "VERIFIED") {
                return Err(AppError::validation(
                    "INVALID_VERIFICATION_STATUS",
                    None,
                    "Status verifikasi data tidak dikenali.",
                    vec![FieldError {
                        field: "data_verification_status".to_string(),
                        issue: "Pilih UNVERIFIED, NEEDS_REVIEW, atau VERIFIED.".to_string(),
                    }],
                ));
            }
            Some(value)
        }
        None => None,
    };
    if let Some(value) = verification.as_deref() {
        sets.push(format!("data_verification_status = '{value}'"));
    }
    set_value!("functional_position", req.functional_position.clone(), "");
    set_value!("phone", req.phone.clone(), "");
    set_value!("email", req.email.clone(), "");

    let classification_touched = req.employee_class.is_some()
        || req.workforce_category.is_some()
        || req.employment_status.is_some()
        || req.functional_role.is_some()
        || req.nidk.is_some()
        || req.nup.is_some()
        || req.started_on.is_some()
        || req.appointed_on.is_some()
        || req.satminkal_type.is_some()
        || req.satminkal_id.is_some()
        || req.satminkal_name.is_some();
    if classification_touched && req.data_verification_status.is_none() {
        // Classification data changed by HR staff is considered verified,
        // unless the caller explicitly states another verification status.
        sets.push("data_verification_status = 'VERIFIED'".to_string());
    }

    if sets.is_empty() && req.educations.is_none() {
        return Err(AppError::bad_request(
            "EMPTY_UPDATE",
            "Tidak ada kolom yang dikirim untuk diubah.",
        ));
    }

    if !sets.is_empty() {
        let sql = format!(
            "UPDATE m_employees.mod_employees SET {} WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            sets.join(", ")
        );
        let mut query = sqlx::query(&sql)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id);
        for value in &values {
            query = query.bind(value);
        }
        query.execute(&mut *tx).await?;
    }

    if let Some(educations) = &req.educations {
        sqlx::query(
            "DELETE FROM m_employees.mod_employee_educations
             WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
        for education in educations {
            sqlx::query(
                r#"
                INSERT INTO m_employees.mod_employee_educations
                    (id, scope_type, scope_id, employee_id, level, year_in, year_out,
                     diploma_number, diploma_key, school_name)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(id)
            .bind(education.level.trim())
            .bind(education.year_in)
            .bind(education.year_out)
            .bind(cleaned(education.diploma_number.as_deref()))
            .bind(cleaned(education.diploma_key.as_deref()))
            .bind(cleaned(education.school_name.as_deref()))
            .execute(&mut *tx)
            .await?;
        }
    }

    let after = sqlx::query_as::<_, EmployeeDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, marital_status, spouse_name, education, position,
               gtk_type, employment_type, member_number, nip, nuptk, nidn, nidk, nup,
               employee_class, workforce_category, employment_status, functional_role,
               started_on, appointed_on, satminkal_type, satminkal_id, satminkal_name,
               data_verification_status, functional_position, phone, email, status,
               sk_letter_id, sk_issued_at, base_salary_minor, ter_category, created_at
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employees",
            entity_id: id,
            action: "UPDATED",
            before_state: serde_json::to_value(&existing).ok(),
            after_state: serde_json::to_value(&after).ok(),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

/// Employment status transitions: employees are not physically deleted, just deactivated,
/// retired, or terminated. `PENDING_SK` still waits for the SK decision.
pub fn employee_transition_allowed(current: &str, target: &str) -> bool {
    let current = current.trim().to_uppercase();
    let target = target.trim().to_uppercase();
    matches!(
        (current.as_str(), target.as_str()),
        (
            "ACTIVE",
            "INACTIVE" | "RETIRED" | "TERMINATED" | "LEAVE" | "SUSPENDED" | "DECEASED"
        ) | ("INACTIVE", "ACTIVE" | "RETIRED" | "TERMINATED" | "DECEASED")
            | ("LEAVE" | "SUSPENDED", "ACTIVE" | "INACTIVE" | "TERMINATED")
    )
}

/// `POST /api/v1/employees/{id}/status`: Deactivate/Retire/Dismiss actions.
pub async fn change_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<EmployeeDetail>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let target = req.status.trim().to_uppercase();
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, EmployeeDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, marital_status, spouse_name, education, position,
               gtk_type, employment_type, member_number, nip, nuptk, nidn, nidk, nup,
               employee_class, workforce_category, employment_status, functional_role,
               started_on, appointed_on, satminkal_type, satminkal_id, satminkal_name,
               data_verification_status, functional_position, phone, email, status,
               sk_letter_id, sk_issued_at, base_salary_minor, ter_category, created_at
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))?;

    if !employee_transition_allowed(&existing.status, &target) {
        return Err(AppError::validation(
            "INVALID_STATUS_TRANSITION",
            Some("BR-HR-02"),
            format!(
                "Status {} tidak dapat diubah menjadi {target}.",
                existing.status
            ),
            vec![FieldError {
                field: "status".to_string(),
                issue: "Pilih status yang sesuai alur kepegawaian.".to_string(),
            }],
        ));
    }

    sqlx::query(
        "UPDATE m_employees.mod_employees SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(&target)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    let effective_on = hr_admin::optional_date(&req.effective_on, "effective_on")?;
    if let Some(sk_id) = req.sk_id {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_employees.hr_sk_documents
             WHERE id = $1 AND employee_id = $2 AND scope_type = $3 AND scope_id = $4",
        )
        .bind(sk_id)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(AppError::not_found(
                "DECREE_NOT_FOUND",
                "SK tidak ditemukan pada pegawai ini.",
            ));
        }
    }
    sqlx::query(
        r#"
        INSERT INTO m_employees.hr_employment_status_history
            (id, scope_type, scope_id, employee_id, status, effective_on, reason, sk_id,
             created_by)
        VALUES ($1, $2, $3, $4, $5, COALESCE($6::date, CURRENT_DATE), $7, $8, $9)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(&target)
    .bind(effective_on)
    .bind(cleaned(req.reason.as_deref()))
    .bind(req.sk_id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let after = sqlx::query_as::<_, EmployeeDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, marital_status, spouse_name, education, position,
               gtk_type, employment_type, member_number, nip, nuptk, nidn, nidk, nup,
               employee_class, workforce_category, employment_status, functional_role,
               started_on, appointed_on, satminkal_type, satminkal_id, satminkal_name,
               data_verification_status, functional_position, phone, email, status,
               sk_letter_id, sk_issued_at, base_salary_minor, ter_category, created_at
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employees",
            entity_id: id,
            action: "STATUS_CHANGED",
            before_state: Some(serde_json::json!({ "status": existing.status })),
            after_state: Some(serde_json::json!({
                "status": after.status,
                "reason": cleaned(req.reason.as_deref()),
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

/// BR-HR-02: a final SK_REVIEW decision issues the SK and then
/// activates the employee. Idempotent: only `PENDING_SK` employees are processed.
pub async fn apply_sk_decision(
    state: &AppState,
    auth: &AuthContext,
    entity_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    // K-66: `entity_id` can be an SK id (new SK registry) or an employee id
    // (legacy `PENDING_SK` path). They never collide because an SK
    // always refers to an existing employee.
    if hr_admin::apply_sk_decision(state, auth, entity_id, decision).await? {
        return Ok(true);
    }
    apply_legacy_sk_decision(state, auth, entity_id, decision).await
}

async fn apply_legacy_sk_decision(
    state: &AppState,
    auth: &AuthContext,
    employee_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let employee: Option<EmployeeRow> = sqlx::query_as(
        r#"
        SELECT id, nik, full_name, birth_date, education, position, employment_type,
               member_number, gender, gtk_type, employee_class, workforce_category,
               employment_status, functional_role, data_verification_status,
               status, created_at, nidn, functional_position
        FROM m_employees.mod_employees
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'PENDING_SK'
        "#,
    )
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(employee) = employee else {
        return Ok(false);
    };
    if decision == "REJECTED" {
        sqlx::query(
            "UPDATE m_employees.mod_employees SET status = 'REJECTED_SK'
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(employee_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&state.pool)
        .await?;
        return Ok(true);
    }

    let title = format!("Surat Keterangan Kerja {}", employee.full_name);
    let body = format!(
        "Dengan ini dinyatakan bahwa {} dengan NIK {} bertugas sebagai {} pada ruang kerja ini.",
        employee.full_name,
        employee.nik,
        employee.position.as_deref().unwrap_or("staf")
    );
    let letter_id = mod_letters::issue_letter_kind(state, auth, &title, &body, Some("SK")).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_employees.mod_employees SET status = 'ACTIVE', sk_letter_id = $1, sk_issued_at = NOW()
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'PENDING_SK'",
    )
    .bind(letter_id)
    .bind(employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employees",
            entity_id: employee_id,
            action: "SK_ISSUED",
            before_state: Some(serde_json::json!({ "status": "PENDING_SK" })),
            after_state: Some(serde_json::json!({
                "status": "ACTIVE",
                "sk_letter_id": letter_id,
            })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_request() -> CreateRequest {
        CreateRequest {
            nik: "3174012308900001".to_string(),
            member_number: None,
            full_name: "Siti Aminah".to_string(),
            birth_date: "1990-08-23".to_string(),
            position: Some("Guru".to_string()),
            birth_place: "Bandung".to_string(),
            gender: "P".to_string(),
            marital_status: "BELUM KAWIN".to_string(),
            spouse_name: None,
            gtk_type: Some("GURU".to_string()),
            employment_type: None,
            nip: None,
            nuptk: None,
            nidn: None,
            nidk: None,
            nup: None,
            employee_class: None,
            workforce_category: None,
            employment_status: None,
            functional_role: None,
            started_on: None,
            appointed_on: None,
            satminkal_type: None,
            satminkal_id: None,
            satminkal_name: None,
            functional_position: None,
            phone: None,
            email: None,
            educations: vec![
                EducationInput {
                    level: "SD/MI".to_string(),
                    school_name: Some("SDN 1 Bandung".to_string()),
                    year_in: None,
                    year_out: Some(2002),
                    diploma_number: None,
                    diploma_key: Some("sd.pdf".to_string()),
                },
                EducationInput {
                    level: "S1".to_string(),
                    school_name: Some("UPI".to_string()),
                    year_in: Some(2008),
                    year_out: Some(2012),
                    diploma_number: Some("1234".to_string()),
                    diploma_key: Some("s1.pdf".to_string()),
                },
            ],
        }
    }

    #[test]
    fn accepts_16_digit_nik() {
        assert!(valid_nik("3174012308900001"));
    }

    #[test]
    fn rejects_short_and_non_numeric_nik() {
        assert!(!valid_nik("12345"));
        assert!(!valid_nik("317401230890000A"));
    }

    #[test]
    fn birth_date_format_is_iso() {
        assert!(chrono::NaiveDate::parse_from_str("1990-08-23", "%Y-%m-%d").is_ok());
        assert!(chrono::NaiveDate::parse_from_str("23-08-1990", "%Y-%m-%d").is_err());
    }

    #[test]
    fn accepts_complete_hr_profile() {
        assert!(validate_hr_profile(&valid_request()).is_ok());
    }

    #[test]
    fn update_without_educations_does_not_require_education_history() {
        let req = valid_request();
        assert!(validate_hr_update(&req, None).is_ok());
        assert!(validate_hr_update(&req, Some(&[])).is_err());
    }

    #[test]
    fn update_still_validates_biodata() {
        let mut req = valid_request();
        req.gender = "X".to_string();
        let err = validate_hr_update(&req, None).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(field_errors.iter().any(|e| e.field == "gender"));
    }

    #[test]
    fn employee_status_transitions_follow_policy() {
        assert!(employee_transition_allowed("ACTIVE", "INACTIVE"));
        assert!(employee_transition_allowed("ACTIVE", "RETIRED"));
        assert!(employee_transition_allowed("ACTIVE", "TERMINATED"));
        assert!(employee_transition_allowed("INACTIVE", "ACTIVE"));
        assert!(!employee_transition_allowed("ACTIVE", "ACTIVE"));
        assert!(!employee_transition_allowed("PENDING_SK", "INACTIVE"));
        assert!(!employee_transition_allowed("RETIRED", "ACTIVE"));
        assert!(!employee_transition_allowed("ACTIVE", "PENDING_SK"));
    }

    #[test]
    fn rejects_invalid_gender_and_empty_birth_place() {
        let mut req = valid_request();
        req.gender = "X".to_string();
        req.birth_place = "  ".to_string();
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(field_errors.iter().any(|e| e.field == "gender"));
        assert!(field_errors.iter().any(|e| e.field == "birth_place"));
    }

    #[test]
    fn requires_two_education_records_with_primary_and_higher_levels() {
        let mut req = valid_request();
        req.educations.truncate(1);
        assert!(validate_hr_profile(&req).is_err());

        let mut req = valid_request();
        req.educations[1].level = "SMP/MTs".to_string();
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(field_errors.iter().any(|e| e.field == "educations"));
    }

    #[test]
    fn requires_diploma_and_year_in_for_higher_levels() {
        let mut req = valid_request();
        req.educations[1].diploma_number = None;
        req.educations[1].diploma_key = None;
        req.educations[1].year_in = None;
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(
            field_errors
                .iter()
                .any(|e| e.field == "educations[1].diploma_number")
        );
        assert!(
            field_errors
                .iter()
                .any(|e| e.field == "educations[1].diploma_key")
        );
        assert!(
            field_errors
                .iter()
                .any(|e| e.field == "educations[1].year_in")
        );
    }

    #[test]
    fn requires_positive_graduation_year() {
        let mut req = valid_request();
        req.educations[0].year_out = Some(0);
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(
            field_errors
                .iter()
                .any(|e| e.field == "educations[0].year_out")
        );
    }

    #[test]
    fn missing_graduation_year_is_a_field_error_not_a_body_rejection() {
        let mut req = valid_request();
        req.educations[1].year_out = None;
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(
            field_errors
                .iter()
                .any(|e| e.field == "educations[1].year_out")
        );
    }

    #[test]
    fn requires_spouse_name_when_married() {
        let mut req = valid_request();
        req.marital_status = "Kawin".to_string();
        assert!(validate_hr_profile(&req).is_err());
        req.spouse_name = Some("Ahmad".to_string());
        assert!(validate_hr_profile(&req).is_ok());
    }

    #[test]
    fn only_managed_institutions_require_sk_approval() {
        assert!(requires_sk_approval(Some("MANAGED")));
        assert!(requires_sk_approval(Some(" managed ")));
        assert!(!requires_sk_approval(Some("STANDALONE")));
        assert!(!requires_sk_approval(None));
    }

    #[test]
    fn accepts_only_guru_or_tendik_gtk_type() {
        assert!(valid_gtk_type(None));
        assert!(valid_gtk_type(Some("  ")));
        assert!(valid_gtk_type(Some("guru")));
        assert!(valid_gtk_type(Some("TENDIK")));
        assert!(!valid_gtk_type(Some("STAF")));
    }

    #[test]
    fn rejects_unknown_gtk_type() {
        let mut req = valid_request();
        req.gtk_type = Some("STAF".to_string());
        let err = validate_hr_profile(&req).unwrap_err();
        let AppError::Unprocessable { field_errors, .. } = err else {
            panic!("expected validation error");
        };
        assert!(field_errors.iter().any(|e| e.field == "gtk_type"));
    }
}

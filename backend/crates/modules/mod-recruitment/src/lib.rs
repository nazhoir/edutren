use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::Datelike;
use edutren_core::permissions::{
    Permission, auth_grants, require_permission, require_read_permission,
};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct ApplicantRequest {
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub position: String,
    pub nik: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub gender: Option<String>,
    pub marital_status: Option<String>,
    pub spouse_name: Option<String>,
    pub highest_education: Option<String>,
    /// School or university of `highest_education`.
    #[serde(default)]
    pub last_school_name: Option<String>,
    pub diploma_number: Option<String>,
    pub diploma_key: Option<String>,
    pub sd_diploma_key: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StageRequest {
    pub stage: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ApplicantRow {
    pub id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub position: String,
    pub stage: String,
    pub source: Option<String>,
    pub converted_employee_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(sqlx::FromRow)]
struct ConversionDetails {
    nik: Option<String>,
    birth_date: Option<chrono::NaiveDate>,
    birth_place: Option<String>,
    gender: Option<String>,
    marital_status: Option<String>,
    spouse_name: Option<String>,
    highest_education: Option<String>,
    last_school_name: Option<String>,
    diploma_number: Option<String>,
    diploma_key: Option<String>,
    sd_diploma_key: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/stage", post(move_stage))
        .route("/{id}/convert", post(convert))
}

fn valid_stage(stage: &str) -> bool {
    matches!(
        stage.to_uppercase().as_str(),
        "APPLIED" | "SCREENING" | "INTERVIEW" | "OFFER" | "HIRED" | "REJECTED"
    )
}

fn required_conversion_data(
    nik: Option<String>,
    birth_date: Option<chrono::NaiveDate>,
) -> Result<(String, String), AppError> {
    let nik = match nik {
        Some(value) if mod_employees::valid_nik(&value) => value.trim().to_string(),
        _ => {
            return Err(AppError::validation(
                "CONVERSION_NIK_REQUIRED",
                Some("BR-REC-01"),
                "NIK pelamar wajib diisi dan berupa 16 digit angka sebelum dikonversi.",
                vec![edutren_shared::FieldError {
                    field: "nik".to_string(),
                    issue: "Lengkapi NIK pelamar pada data pendaftar.".to_string(),
                }],
            ));
        }
    };
    let birth_date = birth_date
        .map(|date| date.format("%Y-%m-%d").to_string())
        .ok_or_else(|| {
            AppError::validation(
                "CONVERSION_BIRTH_DATE_REQUIRED",
                Some("BR-REC-01"),
                "Tanggal lahir pelamar wajib diisi sebelum dikonversi.",
                vec![edutren_shared::FieldError {
                    field: "birth_date".to_string(),
                    issue: "Lengkapi tanggal lahir pelamar pada data pendaftar.".to_string(),
                }],
            )
        })?;
    Ok((nik, birth_date))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ApplicantRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ApplicantRow>(
        r#"
        SELECT id, full_name, email, phone, position, stage, source, converted_employee_id, created_at
        FROM m_recruitment.mod_applicants WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_recruitment.mod_applicants WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    // F1.06: the full applicant contact is only for `HrWrite`.
    let rows = if auth_grants(&auth, Permission::HrWrite) {
        rows
    } else {
        rows.into_iter()
            .map(|mut row| {
                row.email = row.email.as_deref().map(edutren_shared::pii::mask_email);
                row.phone = row.phone.as_deref().map(edutren_shared::pii::mask_phone);
                row
            })
            .collect()
    };
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn fetch_applicant(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<ApplicantRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query_as::<_, ApplicantRow>(
        r#"
        SELECT id, full_name, email, phone, position, stage, source, converted_employee_id, created_at
        FROM m_recruitment.mod_applicants WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("APPLICANT_NOT_FOUND", "Pelamar tidak ditemukan."))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ApplicantRequest>,
) -> Result<Json<ApiResponse<ApplicantRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    if req.full_name.trim().is_empty() || req.position.trim().is_empty() {
        return Err(AppError::bad_request(
            "APPLICANT_INCOMPLETE",
            "Nama dan posisi wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // F1.06: applicant diploma scans are stored as private files.
    for key in [req.diploma_key.as_deref(), req.sd_diploma_key.as_deref()]
        .into_iter()
        .flatten()
    {
        edutren_core::files::ensure_private_ref(
            &state.pool,
            scope_type.as_str(),
            scope_id,
            key,
            edutren_core::files::FilePurpose::ApplicantAttachment,
        )
        .await?;
    }
    let nik = req.nik.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let birth_date = req
        .birth_date
        .as_deref()
        .and_then(|value| chrono::NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok());
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_recruitment.mod_applicants
            (id, scope_type, scope_id, full_name, email, phone, position, nik, birth_date, source,
             birth_place, gender, marital_status, spouse_name, highest_education,
             diploma_number, diploma_key, sd_diploma_key, last_school_name)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.full_name.trim())
    .bind(
        req.email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.phone
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.position.trim())
    .bind(nik)
    .bind(birth_date)
    .bind(
        req.source
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.birth_place
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.gender
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.marital_status
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.spouse_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.highest_education
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.diploma_number
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.diploma_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.sd_diploma_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.last_school_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .execute(&state.pool)
    .await?;
    if let (Some(nik), Some(birth_date)) = (nik, birth_date) {
        // BR-IDN-01: applicants with a full NIK share the person profile.
        let person_id: Option<Uuid> =
            sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
                .bind(Uuid::now_v7())
                .bind(auth.foundation_id)
                .bind(auth.institution_id)
                .bind(nik)
                .bind(req.full_name.trim())
                .bind(birth_date)
                .bind(req.birth_place.as_deref().unwrap_or(""))
                .bind(req.gender.as_deref().unwrap_or(""))
                .fetch_one(&state.pool)
                .await?;
        sqlx::query("UPDATE m_recruitment.mod_applicants SET person_id = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
            .bind(person_id)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&state.pool)
            .await?;
    }
    fetch_applicant(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

pub async fn move_stage(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StageRequest>,
) -> Result<Json<ApiResponse<ApplicantRow>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let stage = req.stage.trim().to_uppercase();
    if !valid_stage(&stage) {
        return Err(AppError::bad_request(
            "INVALID_STAGE",
            "Tahap kanban tidak dikenali.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let result = sqlx::query(
        "UPDATE m_recruitment.mod_applicants SET stage = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(&stage)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "APPLICANT_NOT_FOUND",
            "Pelamar tidak ditemukan.",
        ));
    }
    fetch_applicant(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

pub async fn convert(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let applicant = fetch_applicant(&state, &auth, id).await?;
    if applicant.converted_employee_id.is_some() {
        return Err(AppError::conflict(
            "ALREADY_CONVERTED",
            None,
            "Pelamar sudah menjadi pegawai.",
        ));
    }

    let details: ConversionDetails = sqlx::query_as(
        r#"
        SELECT nik, birth_date, birth_place, gender, marital_status, spouse_name,
               highest_education, diploma_number, diploma_key, sd_diploma_key,
               last_school_name
        FROM m_recruitment.mod_applicants WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .unwrap_or(ConversionDetails {
        nik: None,
        birth_date: None,
        birth_place: None,
        gender: None,
        marital_status: None,
        spouse_name: None,
        highest_education: None,
        last_school_name: None,
        diploma_number: None,
        diploma_key: None,
        sd_diploma_key: None,
    });
    let (nik, birth_date) = required_conversion_data(details.nik, details.birth_date)?;
    let birth_place = details
        .birth_place
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            AppError::validation(
                "CONVERSION_BIRTH_PLACE_REQUIRED",
                Some("BR-HR-01"),
                "Tempat lahir pelamar wajib diisi sebelum konversi.",
                vec![edutren_shared::FieldError {
                    field: "birth_place".to_string(),
                    issue: "Lengkapi tempat lahir pelamar.".to_string(),
                }],
            )
        })?;
    let gender = details
        .gender
        .filter(|value| matches!(value.trim().to_uppercase().as_str(), "L" | "P"))
        .ok_or_else(|| {
            AppError::validation(
                "CONVERSION_GENDER_REQUIRED",
                Some("BR-HR-01"),
                "Jenis kelamin pelamar wajib diisi sebelum konversi.",
                vec![edutren_shared::FieldError {
                    field: "gender".to_string(),
                    issue: "Isi L atau P.".to_string(),
                }],
            )
        })?;
    let highest_education = details
        .highest_education
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            AppError::validation(
                "CONVERSION_EDUCATION_REQUIRED",
                Some("BR-HR-01"),
                "Pendidikan terakhir pelamar wajib diisi sebelum konversi.",
                vec![edutren_shared::FieldError {
                    field: "highest_education".to_string(),
                    issue: "Isi jenjang pendidikan terakhir.".to_string(),
                }],
            )
        })?;
    let graduation_year = chrono::NaiveDate::parse_from_str(&birth_date, "%Y-%m-%d")
        .map(|date| date.year() + 18)
        .unwrap_or(2010);

    let employee = mod_employees::issue_employee(
        &state,
        &auth,
        &mod_employees::CreateRequest {
            nik,
            full_name: applicant.full_name.clone(),
            birth_date,
            position: Some(applicant.position.clone()),
            birth_place,
            gender,
            marital_status: details
                .marital_status
                .unwrap_or_else(|| "BELUM KAWIN".to_string()),
            spouse_name: details.spouse_name,
            gtk_type: None,
            employment_type: None,
            member_number: None,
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
                mod_employees::EducationInput {
                    level: "SD/MI".to_string(),
                    year_in: None,
                    year_out: Some(graduation_year - 12),
                    school_name: None,
                    diploma_number: None,
                    diploma_key: details.sd_diploma_key,
                },
                mod_employees::EducationInput {
                    level: highest_education,
                    year_in: Some(graduation_year - 4),
                    year_out: Some(graduation_year),
                    school_name: details.last_school_name,
                    diploma_number: details.diploma_number,
                    diploma_key: details.diploma_key,
                },
            ],
        },
    )
    .await?;

    sqlx::query(
        "UPDATE m_recruitment.mod_applicants SET stage = 'HIRED', converted_employee_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(employee.id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "applicant_id": id,
        "employee_id": employee.id
    }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanban_stages_are_explicit() {
        assert!(valid_stage("interview"));
        assert!(valid_stage("HIRED"));
        assert!(!valid_stage("DONE"));
    }

    #[test]
    fn conversion_rejects_missing_nik() {
        let birth_date = chrono::NaiveDate::parse_from_str("1990-01-01", "%Y-%m-%d").unwrap();
        assert!(required_conversion_data(None, Some(birth_date)).is_err());
    }

    #[test]
    fn conversion_rejects_invalid_nik() {
        let birth_date = chrono::NaiveDate::parse_from_str("1990-01-01", "%Y-%m-%d").unwrap();
        assert!(required_conversion_data(Some("123".to_string()), Some(birth_date)).is_err());
    }

    #[test]
    fn conversion_accepts_valid_data() {
        let birth_date = chrono::NaiveDate::parse_from_str("1990-01-01", "%Y-%m-%d").unwrap();
        let (nik, date) =
            required_conversion_data(Some("3174012308900001".to_string()), Some(birth_date))
                .unwrap();
        assert_eq!(nik, "3174012308900001");
        assert_eq!(date, "1990-01-01");
    }
}

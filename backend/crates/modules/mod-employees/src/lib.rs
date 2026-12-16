pub mod positions;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct CreateRequest {
    pub nik: String,
    /// Boleh kosong bila NIK sudah terdaftar sebagai pengguna; nama diambil dari akun.
    #[serde(default)]
    pub full_name: String,
    pub birth_date: String,
    pub education: Option<String>,
    pub position: Option<String>,
    pub birth_place: String,
    pub gender: String,
    pub marital_status: String,
    pub spouse_name: Option<String>,
    pub educations: Vec<EducationInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EducationInput {
    pub level: String,
    pub year_in: Option<i32>,
    pub year_out: i32,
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
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EducationRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub level: String,
    pub year_in: Option<i32>,
    pub year_out: i32,
    pub diploma_number: Option<String>,
    pub diploma_key: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Port baca (T-222c): kategori TER PPh 21 pegawai pada ruang kerja itu.
/// `None` bila pegawai tidak ada; `Some(None)` bila kolomnya kosong.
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

/// Port baca (T-222c): dasar hitung gaji seluruh pegawai aktif satu ruang kerja
/// untuk periode gaji: `(employee_id, person_id, base_salary_minor, ter_category)`.
pub async fn active_payroll_baselines<'e, E>(
    executor: E,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Vec<(Uuid, Uuid, i64, Option<String>)>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_as(
        "SELECT id, COALESCE(person_id, id), base_salary_minor, ter_category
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
        .route("/export", get(export_employees))
        .route("/{id}/educations", get(list_educations))
        .route("/{id}/sk", post(create_sk))
        .merge(positions::router())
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
    if req.marital_status.trim().eq_ignore_ascii_case("KAWIN")
        && !filled(req.spouse_name.as_deref())
    {
        errors.push(FieldError {
            field: "spouse_name".to_string(),
            issue: "Nama pasangan wajib diisi jika status Kawin.".to_string(),
        });
    }

    if req.educations.len() < 2 {
        errors.push(FieldError {
            field: "educations".to_string(),
            issue: "Minimal 2 riwayat pendidikan wajib diisi.".to_string(),
        });
    } else {
        if !req
            .educations
            .iter()
            .any(|e| education_level_kind(&e.level) == EducationLevelKind::Primary)
        {
            errors.push(FieldError {
                field: "educations".to_string(),
                issue: "Wajib memiliki riwayat pendidikan SD/MI.".to_string(),
            });
        }
        if !req.educations.iter().any(|e| {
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

    for (index, education) in req.educations.iter().enumerate() {
        if education.year_out <= 0 {
            errors.push(FieldError {
                field: format!("educations[{index}].year_out"),
                issue: "Tahun lulus harus lebih dari 0.".to_string(),
            });
        }
        let kind = education_level_kind(&education.level);
        if matches!(
            kind,
            EducationLevelKind::Higher | EducationLevelKind::Tertiary
        ) {
            if !filled(education.diploma_number.as_deref()) {
                errors.push(FieldError {
                    field: format!("educations[{index}].diploma_number"),
                    issue: "Nomor ijazah wajib diisi untuk jenjang SLTA ke atas.".to_string(),
                });
            }
            if !filled(education.diploma_key.as_deref()) {
                errors.push(FieldError {
                    field: format!("educations[{index}].diploma_key"),
                    issue: "Scan ijazah wajib diunggah untuk jenjang SLTA ke atas.".to_string(),
                });
            }
        }
        if kind == EducationLevelKind::Tertiary && education.year_in.is_none() {
            errors.push(FieldError {
                field: format!("educations[{index}].year_in"),
                issue: "Tahun masuk wajib diisi untuk jenjang perguruan tinggi.".to_string(),
            });
        }
    }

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

/// T-103: paginasi keyset `?cursor=<id>&limit=` (id UUIDv7, terbaru dulu),
/// tanpa OFFSET. Default 200 agar tampilan lama tetap utuh; maksimum 200.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<EmployeeRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let limit = page.limit.unwrap_or(200).clamp(1, 200);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, EmployeeRow>(
        r#"
        SELECT id, nik, full_name, birth_date, education, position, status, created_at
        FROM m_employees.mod_employees
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR id < $3)
        ORDER BY id DESC LIMIT $4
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

/// Ekspor daftar pegawai sebagai CSV; NIK dimasker, kolom lain mengikuti daftar baca.
pub async fn export_employees(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    edutren_core::export::export_csv(
        &state,
        &auth,
        "pegawai.csv",
        &["nik_masked", "nama", "pendidikan", "jabatan", "status"],
        r#"
        SELECT '****' || right(nik, 4) AS nik_masked,
               full_name,
               education,
               position,
               status
        FROM m_employees.mod_employees
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY full_name LIMIT 10000
        "#,
    )
    .await
}

pub async fn list_educations(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<EducationRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, EducationRow>(
        r#"
        SELECT e.id, e.employee_id, e.level, e.year_in, e.year_out, e.diploma_number, e.diploma_key, e.created_at
        FROM m_employees.mod_employee_educations e
        JOIN m_employees.mod_employees m ON m.id = e.employee_id
        WHERE e.employee_id = $1 AND m.scope_type = $2 AND m.scope_id = $3
        ORDER BY e.year_out DESC, e.created_at DESC
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
    // NIK adalah kunci orang: nama tidak perlu diketik ulang bila akunnya sudah ada.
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

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    // BR-HR-02: pada mode MANAGED pegawai baru berstatus PENDING_SK sampai SK
    // disetujui dan terbit (handler outbox T-031).
    let governance_mode = active_governance_mode(state, auth).await?;
    let status = if requires_sk_approval(governance_mode.as_deref()) {
        "PENDING_SK"
    } else {
        "ACTIVE"
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        INSERT INTO m_employees.mod_employees
            (id, scope_type, scope_id, nik, full_name, birth_date, education, position,
             birth_place, gender, marital_status, spouse_name, status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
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
        req.education
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.position
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.birth_place.trim())
    .bind(req.gender.trim().to_uppercase())
    .bind(req.marital_status.trim().to_uppercase())
    .bind(cleaned(req.spouse_name.as_deref()))
    .bind(status)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "NIK_ALREADY_USED",
            None,
            "NIK sudah terdaftar pada ruang kerja ini.",
        ));
    }

    // BR-IDN-01: pegawai dan siswa dengan NIK sama berbagi satu core_persons.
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
    sqlx::query("UPDATE m_employees.mod_employees SET person_id = $1 WHERE id = $2")
        .bind(person_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;

    for education in &req.educations {
        sqlx::query(
            r#"
            INSERT INTO m_employees.mod_employee_educations
                (id, scope_type, scope_id, employee_id, level, year_in, year_out,
                 diploma_number, diploma_key)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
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
        .execute(&mut *tx)
        .await?;
    }

    let row = sqlx::query_as::<_, EmployeeRow>(
        r#"
        SELECT id, nik, full_name, birth_date, education, position, status, created_at
        FROM m_employees.mod_employees WHERE id = $1
        "#,
    )
    .bind(id)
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
    let row = issue_employee(&state, &auth, &req).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn create_sk(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let employee: EmployeeRow = sqlx::query_as(
        r#"
        SELECT id, nik, full_name, birth_date, education, position, status, created_at
        FROM m_employees.mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("EMPLOYEE_NOT_FOUND", "Pegawai tidak ditemukan."))?;

    let governance_mode = active_governance_mode(&state, &auth).await?;
    if requires_sk_approval(governance_mode.as_deref()) {
        let approval_id =
            mod_approvals::issue_request(&state, &auth, "employees", employee.id, "SK_REVIEW")
                .await?;
        return Ok(Json(ApiResponse::new(serde_json::json!({
            "approval_id": approval_id,
            "status": "PENDING",
            "employee_id": id
        }))));
    }

    let title = format!("Surat Keterangan Kerja {}", employee.full_name);
    let body = format!(
        "Dengan ini dinyatakan bahwa {} dengan NIK {} bertugas sebagai {} pada ruang kerja ini.",
        employee.full_name,
        employee.nik,
        employee.position.as_deref().unwrap_or("staf")
    );
    let letter_id = mod_letters::issue_letter(&state, &auth, &title, &body).await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "letter_id": letter_id,
        "employee_id": id
    }))))
}

/// T-031/BR-HR-02: keputusan SK_REVIEW yang final menerbitkan SK lalu
/// mengaktifkan pegawai. Idempoten: hanya pegawai `PENDING_SK` yang diproses.
pub async fn apply_sk_decision(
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
        SELECT id, nik, full_name, birth_date, education, position, status, created_at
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
    let letter_id = mod_letters::issue_letter(state, auth, &title, &body).await?;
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
            full_name: "Siti Aminah".to_string(),
            birth_date: "1990-08-23".to_string(),
            education: None,
            position: Some("Guru".to_string()),
            birth_place: "Bandung".to_string(),
            gender: "P".to_string(),
            marital_status: "BELUM KAWIN".to_string(),
            spouse_name: None,
            educations: vec![
                EducationInput {
                    level: "SD/MI".to_string(),
                    year_in: None,
                    year_out: 2002,
                    diploma_number: None,
                    diploma_key: Some("sd.pdf".to_string()),
                },
                EducationInput {
                    level: "S1".to_string(),
                    year_in: Some(2008),
                    year_out: 2012,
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
        req.educations[0].year_out = 0;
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
        assert!(!requires_sk_approval(Some("AFFILIATED")));
        assert!(!requires_sk_approval(None));
    }
}

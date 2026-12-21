pub mod ppdb;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use edutren_core::permissions::{
    Permission, auth_grants, require_permission, require_read_permission,
};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StudentInput {
    pub nik: String,
    /// May be empty when the NIK is already registered as a user; the name is taken from the account.
    #[serde(default)]
    pub full_name: String,
    pub birth_date: String,
    #[serde(default)]
    pub grade: Option<String>,
    /// Biodata & institution columns from the form; previously ignored so
    /// the list/detail showed "—" even when the user filled them in.
    #[serde(default)]
    pub nis: Option<String>,
    #[serde(default)]
    pub nisn: Option<String>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub birth_place: Option<String>,
    #[serde(default)]
    pub religion: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub study_group_id: Option<Uuid>,
    #[serde(default)]
    pub enrolled_on: Option<String>,
    #[serde(default)]
    pub boarding_status: Option<String>,
    #[serde(default)]
    pub study_program_id: Option<Uuid>,
    #[serde(default)]
    pub entry_year: Option<i32>,
    #[serde(default)]
    pub advisor_employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct ImportRequest {
    pub rows: Vec<StudentInput>,
}

/// `PATCH /api/v1/students/{id}`: school attributes that may be changed.
///
/// The NIK cannot be changed. Optional columns use `Option<Option<T>>` so
/// "not sent", "cleared", and "changed" stay distinct.
#[derive(Debug, Default, Deserialize)]
pub struct UpdateRequest {
    #[serde(default)]
    pub nik: Option<String>,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub birth_place: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub gender: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub religion: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub address: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub grade: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub nis: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub nisn: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub study_group_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub enrolled_on: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub boarding_status: Option<Option<String>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub study_program_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub entry_year: Option<Option<i32>>,
    #[serde(default, deserialize_with = "some_or_null")]
    pub advisor_employee_id: Option<Option<Uuid>>,
}

/// `POST /api/v1/students/{id}/status`: leave, transfer out, graduate, withdraw, reactivate.
#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
    #[serde(default)]
    pub effective_on: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

fn some_or_null<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

#[derive(Debug, Serialize, FromRow)]
pub struct StudentRow {
    pub id: Uuid,
    pub nik: String,
    pub full_name: String,
    pub birth_date: chrono::NaiveDate,
    pub grade: Option<String>,
    pub nis: Option<String>,
    pub nisn: Option<String>,
    pub gender: Option<String>,
    pub study_group_id: Option<Uuid>,
    pub boarding_status: Option<String>,
    pub study_program_id: Option<Uuid>,
    pub entry_year: Option<i32>,
    pub advisor_employee_id: Option<Uuid>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Details of one student for the detail page (`GET /api/v1/students/{id}`).
#[derive(Debug, Serialize, FromRow)]
pub struct StudentDetail {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub person_id: Option<Uuid>,
    pub nik: String,
    pub full_name: String,
    pub birth_date: chrono::NaiveDate,
    pub birth_place: Option<String>,
    pub gender: Option<String>,
    pub religion: Option<String>,
    pub address: Option<String>,
    pub grade: Option<String>,
    pub nis: Option<String>,
    pub nisn: Option<String>,
    pub study_group_id: Option<Uuid>,
    pub boarding_status: Option<String>,
    pub study_program_id: Option<Uuid>,
    pub entry_year: Option<i32>,
    pub advisor_employee_id: Option<Uuid>,
    pub enrolled_on: Option<chrono::NaiveDate>,
    pub enrollment_verified_at: Option<chrono::DateTime<chrono::Utc>>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/import", post(import_students))
        .route("/export", get(export_students))
        .route("/{id}", get(get_one).patch(update))
        .route("/{id}/status", post(change_status))
        .route(
            "/{id}/guardians",
            get(list_guardians)
                .post(link_guardian)
                .delete(unlink_guardian),
        )
        .merge(ppdb::router())
}

/// A student's guardians: `core_guardianships` relations + name & NIK from `core_persons`.
pub async fn list_guardians(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(student_id): axum::extract::Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT jsonb_build_object(
                   'guardian_person_id', g.guardian_person_id,
                   'full_name', p.full_name,
                   'nik', p.nik,
                   'student_id', s.id,
                   'student_person_id', s.person_id,
                   'created_at', g.created_at
               ) AS row
        FROM core_guardianships g
        JOIN core_persons p ON p.id = g.guardian_person_id
        JOIN m_students.mod_students s ON s.person_id = g.student_person_id
        WHERE s.id = $1 AND s.scope_type = $2 AND s.scope_id = $3
        AND ($4::uuid IS NULL OR (p.full_name, p.id) > (SELECT full_name, id FROM core_guardianships WHERE id = $4))
        ORDER BY p.full_name, p.id LIMIT $5
        "#,
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

#[derive(Debug, Deserialize)]
pub struct GuardianInput {
    /// The guardian person; `nik` is used when the person does not exist yet (created through `edutren_ensure_person`).
    pub guardian_person_id: Option<Uuid>,
    pub nik: Option<String>,
    pub full_name: Option<String>,
}

/// Link a guardian to a student. The guardian and student must be in the same institution.
pub async fn link_guardian(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(student_id): axum::extract::Path<Uuid>,
    Json(req): Json<GuardianInput>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let student_person: Option<Uuid> = sqlx::query_scalar(
        "SELECT person_id FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let student_person = student_person.ok_or_else(|| {
        AppError::not_found(
            "STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        )
    })?;

    let guardian_person_id = match req.guardian_person_id {
        Some(id) => id,
        None => {
            let nik = req.nik.as_deref().map(str::trim).unwrap_or_default();
            if nik.len() != 16 || !nik.bytes().all(|b| b.is_ascii_digit()) {
                return Err(AppError::validation(
                    "INVALID_NIK",
                    Some("BR-STU-01"),
                    "Pilih wali yang sudah terdaftar atau isi NIK 16 digit.",
                    vec![FieldError {
                        field: "guardian_person_id".to_string(),
                        issue: "Wali wajib dipilih.".to_string(),
                    }],
                ));
            }
            let full_name = req.full_name.as_deref().map(str::trim).unwrap_or_default();
            sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, NULL, '', '')")
                .bind(Uuid::now_v7())
                .bind(auth.foundation_id)
                .bind(auth.institution_id)
                .bind(nik)
                .bind(full_name)
                .fetch_one(&mut *tx)
                .await?
        }
    };

    let inserted = sqlx::query(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(guardian_person_id)
    .bind(student_person)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "GUARDIAN_ALREADY_LINKED",
            None,
            "Wali ini sudah tertaut ke siswa tersebut.",
        ));
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "student_id": student_id,
        "guardian_person_id": guardian_person_id
    }))))
}

/// Unlink a guardian from a student (`DELETE /{id}/guardians?guardian_person_id=`).
pub async fn unlink_guardian(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(student_id): axum::extract::Path<Uuid>,
    axum::extract::Query(link): axum::extract::Query<GuardianLink>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let student_person: Option<Uuid> = sqlx::query_scalar(
        "SELECT person_id FROM m_students.mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let Some(student_person) = student_person else {
        return Err(AppError::not_found(
            "STUDENT_NOT_FOUND",
            "Siswa tidak ditemukan pada ruang kerja ini.",
        ));
    };
    sqlx::query(
        "DELETE FROM core_guardianships
         WHERE guardian_person_id = $1 AND student_person_id = $2",
    )
    .bind(link.guardian_person_id)
    .bind(student_person)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "unlinked": true }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct GuardianLink {
    pub guardian_person_id: Uuid,
}

fn cleaned(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

fn parse_date(value: Option<&str>) -> Option<chrono::NaiveDate> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
}

fn validate(input: &StudentInput) -> Result<chrono::NaiveDate, AppError> {
    let nik = input.nik.trim();
    if nik.len() != 16 || !nik.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::validation(
            "INVALID_NIK",
            Some("BR-STU-01"),
            "NIK harus 16 digit angka.",
            vec![edutren_shared::FieldError {
                field: "nik".to_string(),
                issue: format!("NIK '{}' tidak valid.", input.nik),
            }],
        ));
    }
    if let Some(gender) = input
        .gender
        .as_deref()
        .map(str::trim)
        .filter(|g| !g.is_empty())
        && !matches!(gender.to_uppercase().as_str(), "L" | "P")
    {
        return Err(AppError::validation(
            "INVALID_GENDER",
            None,
            "Jenis kelamin harus L atau P.",
            vec![edutren_shared::FieldError {
                field: "gender".to_string(),
                issue: "Pilih laki-laki atau perempuan.".to_string(),
            }],
        ));
    }
    if let Some(enrolled_on) = input
        .enrolled_on
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        chrono::NaiveDate::parse_from_str(enrolled_on, "%Y-%m-%d").map_err(|_| {
            AppError::bad_request("INVALID_ENROLLED_ON", "Tanggal terdaftar harus YYYY-MM-DD.")
        })?;
    }
    chrono::NaiveDate::parse_from_str(input.birth_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD."))
}

/// Official name: use the input when present, otherwise take it from the NIK owner's account.
async fn person_name(pool: &sqlx::PgPool, nik: &str, provided: &str) -> Result<String, AppError> {
    if !provided.trim().is_empty() {
        return Ok(provided.trim().to_string());
    }
    let name = sqlx::query_scalar::<_, Option<String>>("SELECT edutren_person_name($1)")
        .bind(nik.trim())
        .fetch_one(pool)
        .await?
        .unwrap_or_default();
    if name.trim().is_empty() {
        return Err(AppError::validation(
            "NAME_REQUIRED",
            None,
            "Nama wajib diisi bila NIK belum terdaftar sebagai pengguna.",
            vec![FieldError {
                field: "full_name".to_string(),
                issue: "Isi nama lengkap atau daftarkan pengguna dengan NIK ini.".to_string(),
            }],
        ));
    }
    Ok(name)
}

/// The grade may only be a registered grade level name. The class grade
/// fills the `mod_students.grade` cache through a trigger, so free text is
/// useless and rejected so grade reports stay consistent.
async fn grade_name(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    requested: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(name) = requested.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let known: bool = sqlx::query_scalar("SELECT edutren_grade_level_known($1, $2, $3)")
        .bind(scope_type)
        .bind(scope_id)
        .bind(name)
        .fetch_one(&mut **tx)
        .await?;
    if !known {
        return Err(AppError::bad_request(
            "GRADE_UNKNOWN",
            format!("Kelas '{name}' bukan tingkat kelas terdaftar; isi teks bebas ditolak."),
        ));
    }
    Ok(Some(name.to_string()))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<StudentRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, nis, nisn, gender,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, status, created_at
        FROM m_students.mod_students
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_students.mod_students WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    // F1.06: the full NIK in the list is only for `AcademicWrite` holders.
    let rows = if auth_grants(&auth, Permission::AcademicWrite) {
        rows
    } else {
        rows.into_iter()
            .map(|mut row| {
                row.nik = edutren_shared::pii::mask_nik(&row.nik);
                row
            })
            .collect()
    };
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// `GET /api/v1/students/{id}`: details of one student in the active workspace.
pub async fn get_one(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<StudentDetail>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = sqlx::query_as::<_, StudentDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, religion, address, grade, nis, nisn,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, enrolled_on, enrollment_verified_at, status,
               created_at
        FROM m_students.mod_students
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("STUDENT_NOT_FOUND", "Peserta didik tidak ditemukan."))?;
    let row = reveal_or_mask(&state, &auth, row).await?;
    Ok(Json(ApiResponse::new(row)))
}

/// F1.06: full details (NIK, birthplace, address) are only for `AcademicWrite` and
/// recorded as `PII_VIEWED`; read-only roles receive the masked form.
async fn reveal_or_mask(
    state: &AppState,
    auth: &AuthContext,
    mut row: StudentDetail,
) -> Result<StudentDetail, AppError> {
    if auth_grants(auth, Permission::AcademicWrite) {
        let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "mod_students",
                entity_id: row.id,
                action: edutren_shared::pii::PII_VIEWED,
                before_state: None,
                after_state: Some(
                    serde_json::json!({ "fields": ["nik", "birth_place", "address"] }),
                ),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
        tx.commit().await?;
        return Ok(row);
    }
    row.nik = edutren_shared::pii::mask_nik(&row.nik);
    row.birth_place = row
        .birth_place
        .as_deref()
        .map(edutren_shared::pii::mask_text);
    row.address = row.address.as_deref().map(edutren_shared::pii::mask_text);
    Ok(row)
}

/// Export the student list as CSV.
///
/// The NIK is intentionally masked (`****xxxx`) so the downloaded file does not become a copy of
/// full personal data; other columns follow the read list.
pub async fn export_students(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    edutren_core::export::export_csv_page(
        &state,
        &auth,
        "peserta-didik.csv",
        &["nis", "nama", "tanggal_lahir", "kelas", "status"],
        r#"
        SELECT id, nis,
               full_name,
               to_char(birth_date, 'YYYY-MM-DD') AS birth_date,
               grade,
               status
        FROM m_students.mod_students
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (full_name, id) > (SELECT full_name, id FROM m_students.mod_students WHERE id = $3))
        ORDER BY full_name, id LIMIT $4
        "#,
        &page,
    )
    .await
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<StudentInput>,
) -> Result<Json<ApiResponse<StudentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let birth_date = validate(&req)?;
    let full_name = person_name(&state.pool, &req.nik, &req.full_name).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let grade = grade_name(&mut tx, scope_type.as_str(), scope_id, req.grade.as_deref()).await?;
    let enrolled_on = parse_date(req.enrolled_on.as_deref());
    let gender = cleaned(req.gender.as_deref()).map(|value| value.to_uppercase());
    let result = sqlx::query(
        r#"
        INSERT INTO m_students.mod_students
            (id, scope_type, scope_id, nik, full_name, birth_date, grade, nis, nisn,
             gender, birth_place, religion, address, study_group_id, enrolled_on,
             boarding_status, study_program_id, entry_year, advisor_employee_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
        ON CONFLICT (scope_id, nik) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.nik.trim())
    .bind(&full_name)
    .bind(birth_date)
    .bind(grade.as_deref())
    .bind(cleaned(req.nis.as_deref()))
    .bind(cleaned(req.nisn.as_deref()))
    .bind(gender.as_deref())
    .bind(cleaned(req.birth_place.as_deref()))
    .bind(cleaned(req.religion.as_deref()))
    .bind(cleaned(req.address.as_deref()))
    .bind(req.study_group_id)
    .bind(enrolled_on)
    .bind(cleaned(req.boarding_status.as_deref()))
    .bind(req.study_program_id)
    .bind(req.entry_year)
    .bind(req.advisor_employee_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "NIK_ALREADY_USED",
            None,
            "NIK sudah terdaftar pada ruang kerja ini.",
        ));
    }

    // BR-IDN-01: students and employees with the same NIK share one core_persons row.
    let person_id: Option<Uuid> =
        sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(Uuid::now_v7())
            .bind(auth.foundation_id)
            .bind(auth.institution_id)
            .bind(req.nik.trim())
            .bind(&full_name)
            .bind(birth_date)
            .bind(cleaned(req.birth_place.as_deref()).unwrap_or_default())
            .bind(gender.clone().unwrap_or_default())
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("UPDATE m_students.mod_students SET person_id = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
        .bind(person_id)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, nis, nisn, gender,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, status, created_at
        FROM m_students.mod_students WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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

/// `PATCH /api/v1/students/{id}`: change school attributes with module validation.
///
/// The generic `/rows` path used to bypass NIK/gender/grade validation and
/// allowed `nik`, `person_id`, and status to be overwritten directly.
pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    Json(req): Json<UpdateRequest>,
) -> Result<Json<ApiResponse<StudentDetail>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, StudentDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, religion, address, grade, nis, nisn,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, enrolled_on, enrollment_verified_at, status,
               created_at
        FROM m_students.mod_students
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("STUDENT_NOT_FOUND", "Peserta didik tidak ditemukan."))?;

    if let Some(nik) = req.nik.as_deref()
        && nik.trim() != existing.nik
    {
        return Err(AppError::validation(
            "NIK_IMMUTABLE",
            Some("BR-STU-01"),
            "NIK tidak dapat diubah; koreksi identitas lewat data orang.",
            vec![FieldError {
                field: "nik".to_string(),
                issue: "NIK adalah kunci identitas orang dan tidak dapat diubah di sini."
                    .to_string(),
            }],
        ));
    }
    if let Some(full_name) = req.full_name.as_deref()
        && full_name.trim().is_empty()
    {
        return Err(AppError::validation(
            "NAME_REQUIRED",
            Some("BR-STU-01"),
            "Nama wajib diisi.",
            vec![FieldError {
                field: "full_name".to_string(),
                issue: "Nama tidak boleh kosong.".to_string(),
            }],
        ));
    }
    if let Some(birth_date) = req.birth_date.as_deref() {
        chrono::NaiveDate::parse_from_str(birth_date.trim(), "%Y-%m-%d").map_err(|_| {
            AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD.")
        })?;
    }
    if let Some(gender) = req.gender.as_ref().and_then(|value| value.as_deref()) {
        let gender = gender.trim();
        if !gender.is_empty() && !matches!(gender.to_uppercase().as_str(), "L" | "P") {
            return Err(AppError::validation(
                "INVALID_GENDER",
                Some("BR-STU-01"),
                "Jenis kelamin harus L atau P.",
                vec![FieldError {
                    field: "gender".to_string(),
                    issue: "Pilih laki-laki atau perempuan.".to_string(),
                }],
            ));
        }
    }
    let today = chrono::Utc::now().date_naive();
    if let Some(enrolled_on) = req.enrolled_on.as_ref().and_then(|value| value.as_deref()) {
        let enrolled_on = enrolled_on.trim();
        if !enrolled_on.is_empty() {
            let date =
                chrono::NaiveDate::parse_from_str(enrolled_on, "%Y-%m-%d").map_err(|_| {
                    AppError::bad_request(
                        "INVALID_ENROLLED_ON",
                        "Tanggal terdaftar harus YYYY-MM-DD.",
                    )
                })?;
            if date > today {
                return Err(AppError::validation(
                    "ENROLLED_ON_IN_FUTURE",
                    Some("BR-STU-01"),
                    "Tanggal terdaftar tidak boleh di masa depan.",
                    vec![FieldError {
                        field: "enrolled_on".to_string(),
                        issue: "Pilih tanggal hari ini atau sebelumnya.".to_string(),
                    }],
                ));
            }
        }
    }
    let grade = match req.grade.as_ref() {
        Some(value) => grade_name(&mut tx, scope_type.as_str(), scope_id, value.as_deref()).await?,
        None => None,
    };
    if let Some(entry_year) = req.entry_year.flatten()
        && entry_year <= 0
    {
        return Err(AppError::validation(
            "INVALID_ENTRY_YEAR",
            Some("BR-STU-01"),
            "Tahun masuk harus lebih dari 0.",
            vec![FieldError {
                field: "entry_year".to_string(),
                issue: "Isi tahun masuk yang valid.".to_string(),
            }],
        ));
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
    set_value!("birth_date", req.birth_date.clone().map(Some), "::date");
    set_value!("birth_place", req.birth_place.clone(), "");
    set_value!(
        "gender",
        req.gender
            .clone()
            .map(|value| value.map(|item| item.trim().to_uppercase())),
        ""
    );
    set_value!("religion", req.religion.clone(), "");
    set_value!("address", req.address.clone(), "");
    if req.grade.is_some() {
        set_value!("grade", Some(grade.clone()), "");
    }
    set_value!("nis", req.nis.clone(), "");
    set_value!("nisn", req.nisn.clone(), "");
    set_value!(
        "study_group_id",
        req.study_group_id
            .map(|value| value.map(|id| id.to_string())),
        "::uuid"
    );
    set_value!("enrolled_on", req.enrolled_on.clone(), "::date");
    set_value!("boarding_status", req.boarding_status.clone(), "");
    set_value!(
        "study_program_id",
        req.study_program_id
            .map(|value| value.map(|id| id.to_string())),
        "::uuid"
    );
    set_value!(
        "entry_year",
        req.entry_year
            .map(|value| value.map(|year| year.to_string())),
        "::integer"
    );
    set_value!(
        "advisor_employee_id",
        req.advisor_employee_id
            .map(|value| value.map(|id| id.to_string())),
        "::uuid"
    );

    if sets.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_UPDATE",
            "Tidak ada kolom yang dikirim untuk diubah.",
        ));
    }

    let sql = format!(
        "UPDATE m_students.mod_students SET {} WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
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

    let after = sqlx::query_as::<_, StudentDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, religion, address, grade, nis, nisn,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, enrolled_on, enrollment_verified_at, status,
               created_at
        FROM m_students.mod_students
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
            entity_table: "mod_students",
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

/// Student status transitions following flow 10.1 (docs/modules/students.md).
pub fn student_transition_allowed(current: &str, target: &str) -> bool {
    let current = current.trim().to_uppercase();
    let target = target.trim().to_uppercase();
    matches!(
        (current.as_str(), target.as_str()),
        (
            "ACTIVE",
            "ON_LEAVE" | "TRANSFERRED_OUT" | "GRADUATED" | "DROPPED_OUT"
        ) | ("ON_LEAVE", "ACTIVE")
    )
}

/// `POST /api/v1/students/{id}/status`: leave, transfer out, graduate, withdraw, reactivate.
pub async fn change_status(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<StudentDetail>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let target = req.status.trim().to_uppercase();
    let reason = cleaned(req.reason.as_deref());
    if matches!(target.as_str(), "TRANSFERRED_OUT" | "DROPPED_OUT") && reason.is_none() {
        return Err(AppError::validation(
            "REASON_REQUIRED",
            Some("BR-STU-01"),
            "Mutasi keluar atau keluar wajib menyertakan alasan.",
            vec![FieldError {
                field: "reason".to_string(),
                issue: "Isi alasan/tujuan mutasi atau keluar.".to_string(),
            }],
        ));
    }
    let today = chrono::Utc::now().date_naive();
    let effective_on = match req.effective_on.as_deref().map(str::trim) {
        Some("") | None => today,
        Some(value) => {
            let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
                AppError::bad_request("INVALID_EFFECTIVE_ON", "Tanggal berlaku harus YYYY-MM-DD.")
            })?;
            if date > today {
                return Err(AppError::validation(
                    "EFFECTIVE_ON_IN_FUTURE",
                    Some("BR-STU-01"),
                    "Tanggal berlaku tidak boleh di masa depan.",
                    vec![FieldError {
                        field: "effective_on".to_string(),
                        issue: "Pilih tanggal hari ini atau sebelumnya.".to_string(),
                    }],
                ));
            }
            date
        }
    };

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let existing = sqlx::query_as::<_, StudentDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, religion, address, grade, nis, nisn,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, enrolled_on, enrollment_verified_at, status,
               created_at
        FROM m_students.mod_students
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("STUDENT_NOT_FOUND", "Peserta didik tidak ditemukan."))?;

    if !student_transition_allowed(&existing.status, &target) {
        return Err(AppError::validation(
            "INVALID_STATUS_TRANSITION",
            Some("BR-STU-01"),
            format!(
                "Status {} tidak dapat diubah menjadi {target}.",
                existing.status
            ),
            vec![FieldError {
                field: "status".to_string(),
                issue: "Pilih status yang sesuai alur peserta didik.".to_string(),
            }],
        ));
    }

    sqlx::query(
        "UPDATE m_students.mod_students SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(&target)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    let after = sqlx::query_as::<_, StudentDetail>(
        r#"
        SELECT id, scope_type, scope_id, person_id, nik, full_name, birth_date,
               birth_place, gender, religion, address, grade, nis, nisn,
               study_group_id, boarding_status, study_program_id, entry_year,
               advisor_employee_id, enrolled_on, enrollment_verified_at, status,
               created_at
        FROM m_students.mod_students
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
            entity_table: "mod_students",
            entity_id: id,
            action: "STATUS_CHANGED",
            before_state: Some(serde_json::json!({ "status": existing.status })),
            after_state: Some(serde_json::json!({
                "status": after.status,
                "effective_on": effective_on.to_string(),
                "reason": reason,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

pub async fn import_students(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ImportRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.rows.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_IMPORT",
            "Tidak ada baris untuk diimpor.",
        ));
    }
    for row in &req.rows {
        validate(row)?;
    }
    let mut names = Vec::with_capacity(req.rows.len());
    for row in &req.rows {
        names.push(person_name(&state.pool, &row.nik, &row.full_name).await?);
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut inserted = 0i64;
    for (row, full_name) in req.rows.iter().zip(&names) {
        let id = Uuid::now_v7();
        let birth_date = chrono::NaiveDate::parse_from_str(row.birth_date.trim(), "%Y-%m-%d")
            .expect("validate() already parsed the date");
        let grade =
            grade_name(&mut tx, scope_type.as_str(), scope_id, row.grade.as_deref()).await?;
        let enrolled_on = parse_date(row.enrolled_on.as_deref());
        let gender = cleaned(row.gender.as_deref()).map(|value| value.to_uppercase());
        let result = sqlx::query(
            r#"
            INSERT INTO m_students.mod_students
                (id, scope_type, scope_id, nik, full_name, birth_date, grade, nis, nisn,
                 gender, birth_place, religion, address, study_group_id, enrolled_on,
                 boarding_status, study_program_id, entry_year, advisor_employee_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
            ON CONFLICT (scope_id, nik) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(row.nik.trim())
        .bind(full_name)
        .bind(birth_date)
        .bind(grade.as_deref())
        .bind(cleaned(row.nis.as_deref()))
        .bind(cleaned(row.nisn.as_deref()))
        .bind(gender.as_deref())
        .bind(cleaned(row.birth_place.as_deref()))
        .bind(cleaned(row.religion.as_deref()))
        .bind(cleaned(row.address.as_deref()))
        .bind(row.study_group_id)
        .bind(enrolled_on)
        .bind(cleaned(row.boarding_status.as_deref()))
        .bind(row.study_program_id)
        .bind(row.entry_year)
        .bind(row.advisor_employee_id)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 0 {
            continue;
        }
        inserted += 1;
        let person_id: Option<Uuid> =
            sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
                .bind(Uuid::now_v7())
                .bind(auth.foundation_id)
                .bind(auth.institution_id)
                .bind(row.nik.trim())
                .bind(full_name)
                .bind(birth_date)
                .bind(cleaned(row.birth_place.as_deref()).unwrap_or_default())
                .bind(gender.clone().unwrap_or_default())
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("UPDATE m_students.mod_students SET person_id = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
            .bind(person_id)
            .bind(id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    Ok(Json(ApiResponse::new(serde_json::json!({
        "submitted": req.rows.len(),
        "inserted": inserted
    }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(nik: &str) -> StudentInput {
        StudentInput {
            nik: nik.to_string(),
            full_name: "Siswa Contoh".to_string(),
            birth_date: "2010-05-12".to_string(),
            grade: Some("VII A".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn accepts_valid_student() {
        assert!(validate(&input("3174012308900001")).is_ok());
    }

    #[test]
    fn rejects_invalid_nik_and_date() {
        assert!(validate(&input("123")).is_err());
        let mut bad = input("3174012308900001");
        bad.birth_date = "12-05-2010".to_string();
        assert!(validate(&bad).is_err());
    }

    #[test]
    fn student_status_transitions_follow_flow() {
        assert!(student_transition_allowed("ACTIVE", "ON_LEAVE"));
        assert!(student_transition_allowed("ACTIVE", "TRANSFERRED_OUT"));
        assert!(student_transition_allowed("ACTIVE", "GRADUATED"));
        assert!(student_transition_allowed("ACTIVE", "DROPPED_OUT"));
        assert!(student_transition_allowed("ON_LEAVE", "ACTIVE"));
        assert!(!student_transition_allowed("ON_LEAVE", "GRADUATED"));
        assert!(!student_transition_allowed("GRADUATED", "ACTIVE"));
        assert!(!student_transition_allowed("ACTIVE", "ACTIVE"));
    }
}

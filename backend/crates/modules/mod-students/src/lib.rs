pub mod ppdb;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct StudentInput {
    pub nik: String,
    /// Boleh kosong bila NIK sudah terdaftar sebagai pengguna; nama diambil dari akun.
    #[serde(default)]
    pub full_name: String,
    pub birth_date: String,
    pub grade: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ImportRequest {
    pub rows: Vec<StudentInput>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StudentRow {
    pub id: Uuid,
    pub nik: String,
    pub full_name: String,
    pub birth_date: chrono::NaiveDate,
    pub grade: Option<String>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/import", post(import_students))
        .route("/export", get(export_students))
        .route(
            "/{id}/guardians",
            get(list_guardians)
                .post(link_guardian)
                .delete(unlink_guardian),
        )
        .merge(ppdb::router())
}

/// Wali seorang siswa: relasi `core_guardianships` + nama & NIK dari `core_persons`.
pub async fn list_guardians(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(student_id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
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
        ORDER BY p.full_name LIMIT 20
        "#,
    )
    .bind(student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct GuardianInput {
    /// Person wali; `nik` dipakai bila person belum ada (dibuat lewat `edutren_ensure_person`).
    pub guardian_person_id: Option<Uuid>,
    pub nik: Option<String>,
    pub full_name: Option<String>,
}

/// Tautkan wali ke siswa. Wali dan siswa harus berada pada lembaga yang sama.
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

/// Lepas tautan wali dari siswa (`DELETE /{id}/guardians?guardian_person_id=`).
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
    chrono::NaiveDate::parse_from_str(input.birth_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD."))
}

/// Nama resmi: pakai isian bila ada, selain itu ambil dari akun pemilik NIK.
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

/// T-101: kelas hanya boleh nama tingkat kelas yang terdaftar. Kelas rombel
/// mengisi cache `mod_students.grade` lewat trigger, jadi teks bebas tidak
/// berguna dan ditolak agar laporan kelas konsisten.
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
) -> Result<Json<ApiResponse<Vec<StudentRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, status, created_at
        FROM m_students.mod_students
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Ekspor daftar peserta didik sebagai CSV.
///
/// NIK sengaja dimasker (`****xxxx`) agar berkas unduhan tidak menjadi salinan data
/// pribadi penuh; kolom lain mengikuti daftar baca.
pub async fn export_students(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    edutren_core::export::export_csv(
        &state,
        &auth,
        "peserta-didik.csv",
        &["nis", "nama", "tanggal_lahir", "kelas", "status"],
        r#"
        SELECT nis,
               full_name,
               to_char(birth_date, 'YYYY-MM-DD') AS birth_date,
               grade,
               status
        FROM m_students.mod_students
        WHERE scope_type = $1 AND scope_id = $2
        ORDER BY full_name LIMIT 10000
        "#,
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
    let result = sqlx::query(
        r#"
        INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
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
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "NIK_ALREADY_USED",
            None,
            "NIK sudah terdaftar pada ruang kerja ini.",
        ));
    }

    // BR-IDN-01: siswa dan pegawai dengan NIK sama berbagi satu core_persons.
    let person_id: Option<Uuid> =
        sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(Uuid::now_v7())
            .bind(auth.foundation_id)
            .bind(auth.institution_id)
            .bind(req.nik.trim())
            .bind(&full_name)
            .bind(birth_date)
            .bind("")
            .bind("")
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("UPDATE m_students.mod_students SET person_id = $1 WHERE id = $2")
        .bind(person_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, status, created_at
        FROM m_students.mod_students WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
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
        let result = sqlx::query(
            r#"
            INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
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
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 0 {
            continue;
        }
        inserted += 1;
        let person_id: Option<Uuid> =
            sqlx::query_scalar("SELECT edutren_ensure_person($1, $2, $3, $4, $5, $6, '', '')")
                .bind(Uuid::now_v7())
                .bind(auth.foundation_id)
                .bind(auth.institution_id)
                .bind(row.nik.trim())
                .bind(full_name)
                .bind(birth_date)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("UPDATE m_students.mod_students SET person_id = $1 WHERE id = $2")
            .bind(person_id)
            .bind(id)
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
}

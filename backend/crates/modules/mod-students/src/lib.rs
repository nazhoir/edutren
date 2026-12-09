use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct StudentInput {
    pub nik: String,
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
}

fn validate(input: &StudentInput) -> Result<chrono::NaiveDate, AppError> {
    let nik = input.nik.trim();
    if nik.len() != 16 || !nik.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::validation(
            "INVALID_NIK",
            Some("BR-STU-01"),
            "NIK harus 16 digit angka.",
            vec![postren_shared::FieldError {
                field: "nik".to_string(),
                issue: format!("NIK '{}' tidak valid.", input.nik),
            }],
        ));
    }
    chrono::NaiveDate::parse_from_str(input.birth_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir harus YYYY-MM-DD."))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<StudentRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, status, created_at
        FROM mod_students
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

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<StudentInput>,
) -> Result<Json<ApiResponse<StudentRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let birth_date = validate(&req)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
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
        req.grade
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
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
        sqlx::query_scalar("SELECT postren_ensure_person($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(Uuid::now_v7())
            .bind(auth.foundation_id)
            .bind(auth.institution_id)
            .bind(req.nik.trim())
            .bind(req.full_name.trim())
            .bind(birth_date)
            .bind("")
            .bind("")
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("UPDATE mod_students SET person_id = $1 WHERE id = $2")
        .bind(person_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query_as::<_, StudentRow>(
        r#"
        SELECT id, nik, full_name, birth_date, grade, status, created_at
        FROM mod_students WHERE id = $1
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

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mut inserted = 0i64;
    for row in &req.rows {
        let id = Uuid::now_v7();
        let birth_date = chrono::NaiveDate::parse_from_str(row.birth_date.trim(), "%Y-%m-%d")
            .expect("validate() already parsed the date");
        let result = sqlx::query(
            r#"
            INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (scope_id, nik) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(row.nik.trim())
        .bind(row.full_name.trim())
        .bind(birth_date)
        .bind(
            row.grade
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 0 {
            continue;
        }
        inserted += 1;
        let person_id: Option<Uuid> =
            sqlx::query_scalar("SELECT postren_ensure_person($1, $2, $3, $4, $5, $6, '', '')")
                .bind(Uuid::now_v7())
                .bind(auth.foundation_id)
                .bind(auth.institution_id)
                .bind(row.nik.trim())
                .bind(row.full_name.trim())
                .bind(birth_date)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("UPDATE mod_students SET person_id = $1 WHERE id = $2")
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

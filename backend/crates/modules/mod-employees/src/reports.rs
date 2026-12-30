//! K-66 Stage 7: summaries, SKs about to end, unverified data, and
//! bulk import (dry run first).
//!
//! All reports are limited to the token's scope and use `HrRead`/`HrWrite`.
//! Import is atomic: when one row is invalid, nothing is saved,
//! so half-done data never gets in.
use std::collections::HashSet;

use axum::{
    Json,
    extract::{Query, State},
};
use chrono::NaiveDate;
use edutren_core::{
    bulk_import::{ImportIssue, check_batch_size, row_issues},
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::numbering::next_unused_number;
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::{Acquire, FromRow};
use uuid::Uuid;

use crate::{hr_admin, mask_nik, profile_rules, profile_rules::Satminkal};

#[derive(Debug, FromRow, Serialize)]
pub struct CountRow {
    pub key: Option<String>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct SummaryResponse {
    pub total: i64,
    pub by_status: Vec<CountRow>,
    pub by_employee_class: Vec<CountRow>,
    pub by_workforce_category: Vec<CountRow>,
    pub by_employment_status: Vec<CountRow>,
    pub by_verification: Vec<CountRow>,
    pub by_gender: Vec<CountRow>,
    /// Employee distribution per active assignment unit (`unit_label`/`unit_type`).
    pub by_unit: Vec<CountRow>,
}

#[derive(Debug, Deserialize)]
pub struct ExpiringQuery {
    /// Window of days ahead; default 90, maximum 3650.
    pub days: Option<i64>,
    /// Include SKs whose end date has already passed (default `true`).
    #[serde(default = "default_true")]
    pub include_expired: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, FromRow, Serialize)]
pub struct ExpiringSkRow {
    pub sk_id: Uuid,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub nik_masked: String,
    pub number: Option<String>,
    pub title: String,
    pub purpose: String,
    pub effective_on: Option<NaiveDate>,
    pub ends_on: Option<NaiveDate>,
    pub days_remaining: Option<i32>,
}

#[derive(Debug, FromRow, Serialize)]
pub struct UnverifiedRow {
    pub id: Uuid,
    pub nik: String,
    pub full_name: String,
    pub employee_class: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
    pub data_verification_status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// `GET /employees/summary`: aggregate employee counts per classification attribute.
pub async fn summary(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<SummaryResponse>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let scope_type = scope_type.as_str();

    async fn counts(
        state: &AppState,
        column: &str,
        scope_type: &str,
        scope_id: Uuid,
    ) -> Result<Vec<CountRow>, AppError> {
        // `column` only comes from the fixed list below, not client input.
        let sql = format!(
            "SELECT {column}::text AS key, COUNT(*) AS total
             FROM m_employees.mod_employees
             WHERE scope_type = $1 AND scope_id = $2
             GROUP BY {column}
             ORDER BY total DESC, key NULLS LAST"
        );
        Ok(sqlx::query_as::<_, CountRow>(&sql)
            .bind(scope_type)
            .bind(scope_id)
            .fetch_all(&state.pool)
            .await?)
    }

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_employees.mod_employees WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;

    let by_unit: Vec<CountRow> = sqlx::query_as(
        "SELECT COALESCE(a.unit_label, a.unit_type, 'TANPA_UNIT') AS key,
                COUNT(DISTINCT a.employee_id) AS total
         FROM m_employees.hr_position_assignments a
         JOIN m_employees.mod_employees e ON e.id = a.employee_id
         WHERE e.scope_type = $1 AND e.scope_id = $2
           AND a.scope_type = $1 AND a.scope_id = $2
           AND a.status IN ('ACTIVE', 'PLANNED')
         GROUP BY 1
         ORDER BY total DESC, key",
    )
    .bind(scope_type)
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(ApiResponse::new(SummaryResponse {
        total,
        by_status: counts(&state, "status", scope_type, scope_id).await?,
        by_employee_class: counts(&state, "employee_class", scope_type, scope_id).await?,
        by_workforce_category: counts(&state, "workforce_category", scope_type, scope_id).await?,
        by_employment_status: counts(&state, "employment_status", scope_type, scope_id).await?,
        by_verification: counts(&state, "data_verification_status", scope_type, scope_id).await?,
        by_gender: counts(&state, "gender", scope_type, scope_id).await?,
        by_unit,
    })))
}

/// `GET /employees/reports/expiring-sk`: SK terbit yang segera berakhir.
pub async fn expiring_sk(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ExpiringQuery>,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<ExpiringSkRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let days = query.days.unwrap_or(90).clamp(1, 3650);
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, ExpiringSkRow>(
        r#"
        SELECT d.id AS sk_id,
               e.id AS employee_id,
               e.full_name AS employee_name,
               '****' || right(e.nik, 4) AS nik_masked,
               d.number,
               d.title,
               d.purpose,
               d.effective_on,
               d.ends_on,
               (d.ends_on - CURRENT_DATE)::int AS days_remaining
        FROM m_employees.hr_sk_documents d
        JOIN m_employees.mod_employees e ON e.id = d.employee_id
        WHERE d.scope_type = $1 AND d.scope_id = $2
          AND d.status = 'ISSUED'
          AND d.ends_on IS NOT NULL
          AND d.ends_on <= CURRENT_DATE + ($3::int * INTERVAL '1 day')
          AND ($4::boolean OR d.ends_on >= CURRENT_DATE)
          AND ($6::uuid IS NULL OR (d.ends_on, e.full_name, d.id) > (
                SELECT d2.ends_on, e2.full_name, d2.id
                FROM m_employees.hr_sk_documents d2
                JOIN m_employees.mod_employees e2 ON e2.id = d2.employee_id
                WHERE d2.id = $6))
        ORDER BY d.ends_on, e.full_name, d.id
        LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(days as i32)
    .bind(query.include_expired)
    .bind(limit + 1)
    .bind(page.cursor)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.sk_id,
    )))
}

/// `GET /employees/reports/unverified`: data not yet verified by HR staff.
pub async fn unverified(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<UnverifiedRow>>, AppError> {
    require_read_permission(&auth, &[Permission::HrRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, UnverifiedRow>(
        r#"
        SELECT id, '****' || right(nik, 4) AS nik, full_name, employee_class,
               workforce_category, employment_status, data_verification_status,
               created_at
        FROM m_employees.mod_employees
        WHERE scope_type = $1 AND scope_id = $2
          AND data_verification_status <> 'VERIFIED'
          AND ($3::uuid IS NULL OR (created_at, id) < (
                SELECT created_at, id FROM m_employees.mod_employees WHERE id = $3))
        ORDER BY created_at DESC, id DESC
        LIMIT $4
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

#[derive(Debug, Deserialize)]
pub struct ImportQuery {
    /// Default `true`: only validate without saving.
    #[serde(default = "default_true")]
    pub dry_run: bool,
}

#[derive(Debug, Deserialize)]
pub struct ImportRequest {
    /// CSV text whose first line holds the column names.
    #[serde(default)]
    pub csv: Option<String>,
    /// Rows keyed by field name (the spreadsheet import); wins over `csv`.
    #[serde(default)]
    pub rows: Option<Vec<ImportRow>>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct ImportRow {
    #[serde(skip)]
    line: usize,
    nik: String,
    full_name: String,
    birth_date: String,
    birth_place: Option<String>,
    gender: String,
    marital_status: Option<String>,
    spouse_name: Option<String>,
    gtk_type: Option<String>,
    employment_type: Option<String>,
    functional_position: Option<String>,
    education: Option<String>,
    position: Option<String>,
    employee_class: Option<String>,
    workforce_category: Option<String>,
    employment_status: Option<String>,
    functional_role: Option<String>,
    nip: Option<String>,
    nuptk: Option<String>,
    nidn: Option<String>,
    nidk: Option<String>,
    nup: Option<String>,
    started_on: Option<String>,
    appointed_on: Option<String>,
    satminkal_name: Option<String>,
    phone: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ImportPreviewRow {
    pub line: usize,
    pub nik_masked: String,
    pub full_name: String,
    pub employee_class: Option<String>,
    pub workforce_category: Option<String>,
    pub employment_status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ImportResponse {
    pub dry_run: bool,
    pub total_rows: usize,
    pub valid_rows: usize,
    pub inserted_rows: usize,
    pub skipped_duplicates: usize,
    pub issues: Vec<ImportIssue>,
    pub preview: Vec<ImportPreviewRow>,
}

/// Simple CSV parser (RFC 4180): double quotes, commas inside quotes, and
/// newlines inside quotes. Uses no extra dependencies.
fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        field.push('"');
                    } else {
                        quoted = false;
                    }
                }
                other => field.push(other),
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            ',' => record.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            '\n' => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            other => field.push(other),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

fn normalize_header(value: &str) -> String {
    value
        .trim()
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace([' ', '-'], "_")
}

fn trimmed(value: Option<&String>) -> Option<String> {
    value
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(str::to_string)
}

fn build_rows(csv: &str) -> Result<Vec<ImportRow>, AppError> {
    let records = parse_csv(csv);
    if records.len() < 2 {
        return Err(AppError::validation(
            "IMPORT_EMPTY",
            None,
            "CSV wajib memiliki baris judul dan minimal satu baris data.",
            vec![FieldError {
                field: "csv".to_string(),
                issue: "Tempel CSV dengan baris judul nik, full_name, birth_date, gender."
                    .to_string(),
            }],
        ));
    }
    let headers: Vec<String> = records[0]
        .iter()
        .map(|item| normalize_header(item))
        .collect();
    let index_of = |name: &str| headers.iter().position(|header| header == name);
    for required in ["nik", "full_name", "birth_date", "gender"] {
        if index_of(required).is_none() {
            return Err(AppError::validation(
                "IMPORT_HEADER_MISSING",
                None,
                format!("Kolom wajib `{required}` tidak ditemukan pada CSV."),
                vec![FieldError {
                    field: "csv".to_string(),
                    issue: format!("Tambahkan kolom `{required}` pada baris judul."),
                }],
            ));
        }
    }
    let mut rows = Vec::new();
    for (offset, record) in records.iter().enumerate().skip(1) {
        if record.iter().all(|item| item.trim().is_empty()) {
            continue;
        }
        let get = |name: &str| -> Option<String> {
            index_of(name)
                .and_then(|index| record.get(index))
                .and_then(|value| trimmed(Some(value)))
        };
        rows.push(ImportRow {
            line: offset + 1,
            nik: get("nik").unwrap_or_default(),
            full_name: get("full_name").unwrap_or_default(),
            birth_date: get("birth_date").unwrap_or_default(),
            birth_place: get("birth_place"),
            gender: get("gender").unwrap_or_default(),
            marital_status: get("marital_status"),
            spouse_name: get("spouse_name"),
            gtk_type: get("gtk_type"),
            employment_type: get("employment_type"),
            functional_position: get("functional_position"),
            education: get("education"),
            position: get("position"),
            employee_class: get("employee_class"),
            workforce_category: get("workforce_category"),
            employment_status: get("employment_status"),
            functional_role: get("functional_role"),
            nip: get("nip"),
            nuptk: get("nuptk"),
            nidn: get("nidn"),
            nidk: get("nidk"),
            nup: get("nup"),
            started_on: get("started_on"),
            appointed_on: get("appointed_on"),
            satminkal_name: get("satminkal_name"),
            phone: get("phone"),
            email: get("email"),
        });
    }
    Ok(rows)
}

/// Store one checked import row. Imported people wait for a data review.
async fn insert_import_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    row: &ImportRow,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let birth_date = NaiveDate::parse_from_str(row.birth_date.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::bad_request("INVALID_BIRTH_DATE", "Tanggal lahir tidak sah."))?;
    let started_on = hr_admin::optional_date(&row.started_on, "started_on")?;
    let appointed_on = hr_admin::optional_date(&row.appointed_on, "appointed_on")?;
    let mut employment_status = row.employment_status.clone();
    if let Some(value) = employment_status.as_deref() {
        employment_status = Some(
            hr_admin::validate_employment_status(tx, scope_type.as_str(), scope_id, value).await?,
        );
    }
    let mut employee_class = row.employee_class.clone();
    if let Some(value) = employee_class.as_deref() {
        employee_class = Some(hr_admin::validate_employee_class(value)?);
    }
    let mut workforce_category = row.workforce_category.clone();
    if let Some(value) = workforce_category.as_deref() {
        workforce_category = Some(hr_admin::validate_workforce_category(value)?);
    }
    let mut gtk_type = row.gtk_type.as_deref().map(str::to_uppercase);
    profile_rules::pair_category(&mut gtk_type, &mut workforce_category);
    // A name in the file is an outside employer; without one the home unit is this workspace.
    let satminkal = profile_rules::resolve_satminkal(
        &mut *tx,
        auth,
        Satminkal {
            kind: row.satminkal_name.as_ref().map(|_| "EXTERNAL".to_string()),
            id: None,
            name: row.satminkal_name.clone(),
        },
    )
    .await?;
    let member_number = next_unused_number(
        &mut *tx,
        scope_id,
        auth.foundation_id,
        "EMPLOYEE",
        "SELECT EXISTS (SELECT 1 FROM m_employees.mod_employees WHERE scope_id = $1 AND member_number = $2)",
    )
    .await?;
    let functional_role = row
        .functional_role
        .as_deref()
        .map(|value| value.trim().to_ascii_uppercase())
        .filter(|value| !value.is_empty());
    sqlx::query(
        r#"
        INSERT INTO m_employees.mod_employees
            (id, scope_type, scope_id, nik, full_name, birth_date, birth_place,
             gender, education, position, status, nip, nuptk, nidn, nidk, nup,
             employee_class, workforce_category, employment_status, functional_role,
             started_on, appointed_on, satminkal_type, satminkal_name, phone, email,
             marital_status, spouse_name, gtk_type, employment_type, functional_position,
             data_verification_status, satminkal_id, member_number)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'ACTIVE',$11,$12,$13,$14,$15,
                $16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,'NEEDS_REVIEW',$31,$32)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(row.nik.trim())
    .bind(row.full_name.trim())
    .bind(birth_date)
    .bind(row.birth_place.as_deref())
    .bind(row.gender.trim())
    .bind(row.education.as_deref())
    .bind(row.position.as_deref())
    .bind(row.nip.as_deref())
    .bind(row.nuptk.as_deref())
    .bind(row.nidn.as_deref())
    .bind(row.nidk.as_deref())
    .bind(row.nup.as_deref())
    .bind(employee_class.as_deref())
    .bind(workforce_category.as_deref())
    .bind(employment_status.as_deref())
    .bind(functional_role.as_deref())
    .bind(started_on)
    .bind(appointed_on)
    .bind(satminkal.kind)
    .bind(satminkal.name)
    .bind(row.phone.as_deref())
    .bind(row.email.as_deref())
    .bind(row.marital_status.as_deref().map(str::to_uppercase))
    .bind(row.spouse_name.as_deref())
    .bind(gtk_type)
    .bind(row.employment_type.as_deref().map(str::to_uppercase))
    .bind(row.functional_position.as_deref())
    .bind(satminkal.id)
    .bind(member_number)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_employees.hr_employment_status_history
            (id, scope_type, scope_id, employee_id, status, effective_on, reason,
             created_by)
        VALUES ($1, $2, $3, $4, 'ACTIVE', COALESCE($5::date, CURRENT_DATE),
                'Impor data pegawai', $6)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(started_on)
    .bind(auth.user_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Rows sent as JSON: numbered from 1, blank text treated as "not filled".
fn json_rows(rows: Vec<ImportRow>) -> Result<Vec<ImportRow>, AppError> {
    check_batch_size(rows.len())?;
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(index, mut row)| {
            row.line = index + 1;
            for value in [
                &mut row.birth_place,
                &mut row.marital_status,
                &mut row.spouse_name,
                &mut row.gtk_type,
                &mut row.employment_type,
                &mut row.functional_position,
                &mut row.education,
                &mut row.position,
                &mut row.employee_class,
                &mut row.workforce_category,
                &mut row.employment_status,
                &mut row.functional_role,
                &mut row.nip,
                &mut row.nuptk,
                &mut row.nidn,
                &mut row.nidk,
                &mut row.nup,
                &mut row.started_on,
                &mut row.appointed_on,
                &mut row.satminkal_name,
                &mut row.phone,
                &mut row.email,
            ] {
                *value = trimmed(value.as_ref());
            }
            row
        })
        .collect())
}

/// `POST /employees/import?dry_run=true`: check or store employees from JSON rows or CSV.
pub async fn import(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ImportQuery>,
    Json(req): Json<ImportRequest>,
) -> Result<Json<ApiResponse<ImportResponse>>, AppError> {
    require_permission(&auth, Permission::HrWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut rows = match req.rows {
        Some(rows) => json_rows(rows)?,
        None => build_rows(req.csv.as_deref().unwrap_or_default())?,
    };
    let mut issues = Vec::new();
    let mut seen_nik: HashSet<String> = HashSet::new();

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for row in &mut rows {
        // A macro (not a closure) so `issues` is not borrowed for the whole loop
        // body while `row` is also changed.
        macro_rules! issue {
            ($field:expr, $message:expr) => {
                issues.push(ImportIssue::new(row.line, $field, $message))
            };
        }
        let nik = row.nik.trim().to_string();
        if !crate::valid_nik(&nik) {
            issue!("nik", "NIK wajib 16 digit angka.");
        } else if !seen_nik.insert(nik.clone()) {
            issue!("nik", "NIK ganda di dalam berkas.");
        } else {
            row.nik = nik.clone();
        }
        if row.full_name.trim().is_empty() {
            issue!("full_name", "Nama wajib diisi.");
        }
        if NaiveDate::parse_from_str(row.birth_date.trim(), "%Y-%m-%d").is_err() {
            issue!("birth_date", "Tanggal lahir harus YYYY-MM-DD.");
        }
        let gender = row.gender.trim().to_ascii_uppercase();
        if !matches!(gender.as_str(), "L" | "P") {
            issue!("gender", "Jenis kelamin harus L atau P.");
        }
        row.gender = gender;
        if !crate::valid_gtk_type(row.gtk_type.as_deref()) {
            issue!("gtk_type", "Jenis GTK harus GURU atau TENDIK.");
        }
        if let Some(value) = row.employee_class.as_deref()
            && hr_admin::validate_employee_class(value).is_err()
        {
            issue!("employee_class", "Nilai jenis pegawai tidak dikenali.");
        }
        if let Some(value) = row.workforce_category.as_deref()
            && hr_admin::validate_workforce_category(value).is_err()
        {
            issue!(
                "workforce_category",
                "Nilai kategori tenaga kerja tidak dikenali."
            );
        }
        if let Some(value) = row.employment_status.as_deref()
            && hr_admin::validate_employment_status(&mut tx, scope_type.as_str(), scope_id, value)
                .await
                .is_err()
        {
            issue!("employment_status", "Status kepegawaian tidak dikenali.");
        }
        if let Some(value) = row.started_on.as_deref()
            && hr_admin::optional_date(&Some(value.to_string()), "started_on").is_err()
        {
            issue!("started_on", "Tanggal mulai harus YYYY-MM-DD.");
        }
        if let Some(value) = row.appointed_on.as_deref()
            && hr_admin::optional_date(&Some(value.to_string()), "appointed_on").is_err()
        {
            issue!("appointed_on", "Tanggal penetapan harus YYYY-MM-DD.");
        }
        if let Some(email) = row.email.as_deref()
            && (!email.contains('@') || email.len() > 160)
        {
            issue!("email", "Email tidak sah.");
        }
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_employees.mod_employees
             WHERE scope_type = $1 AND scope_id = $2 AND nik = $3",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&nik)
        .fetch_optional(&mut *tx)
        .await?;
        if existing.is_some() {
            issue!("nik", "NIK sudah terdaftar pada ruang kerja ini.");
        }
    }

    let mut inserted = 0usize;
    for row in &rows {
        if issues.iter().any(|issue| issue.line == row.line) {
            continue;
        }
        // A savepoint per row: the dry run meets the same database constraints, and one
        // rejected row does not hide the problems of the rows after it.
        let mut savepoint = tx.begin().await?;
        match insert_import_row(&mut savepoint, &auth, row).await {
            Ok(()) => {
                savepoint.commit().await?;
                inserted += 1;
            }
            Err(error) => {
                savepoint.rollback().await?;
                issues.extend(row_issues(row.line, error)?);
            }
        }
    }

    let valid_rows = rows
        .iter()
        .filter(|row| !issues.iter().any(|issue| issue.line == row.line))
        .count();
    let preview: Vec<ImportPreviewRow> = rows
        .iter()
        .filter(|row| !issues.iter().any(|issue| issue.line == row.line))
        .take(100)
        .map(|row| ImportPreviewRow {
            line: row.line,
            nik_masked: mask_nik(&row.nik),
            full_name: row.full_name.trim().to_string(),
            employee_class: row.employee_class.clone(),
            workforce_category: row.workforce_category.clone(),
            employment_status: row.employment_status.clone(),
        })
        .collect();

    if query.dry_run || !issues.is_empty() {
        tx.rollback().await?;
        return Ok(Json(ApiResponse::new(ImportResponse {
            dry_run: query.dry_run,
            total_rows: rows.len(),
            valid_rows,
            inserted_rows: 0,
            skipped_duplicates: 0,
            issues,
            preview,
        })));
    }

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_employees",
            entity_id: Uuid::now_v7(),
            action: "EMPLOYEES_IMPORTED",
            before_state: None,
            after_state: Some(serde_json::json!({ "inserted": inserted, "rows": rows.len() })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(Json(ApiResponse::new(ImportResponse {
        dry_run: false,
        total_rows: rows.len(),
        valid_rows,
        inserted_rows: inserted,
        skipped_duplicates: rows.len() - inserted,
        issues,
        preview,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_handles_quotes_and_commas() {
        let records = parse_csv("nik,nama\n1,\"Budi, S.Pd\"\n2,\"Ani \"\"A\"\"\"\n");
        assert_eq!(records.len(), 3);
        assert_eq!(records[1][1], "Budi, S.Pd");
        assert_eq!(records[2][1], "Ani \"A\"");
    }

    #[test]
    fn headers_are_normalized() {
        assert_eq!(normalize_header("\u{feff}Full Name "), "full_name");
        assert_eq!(normalize_header("EMPLOYEE-CLASS"), "employee_class");
    }

    #[test]
    fn json_rows_are_numbered_and_blank_text_is_dropped() {
        let rows: Vec<ImportRow> = serde_json::from_value(serde_json::json!([
            { "nik": "1", "full_name": "Budi", "email": "  " },
            { "nik": "2", "phone": " 0812 " },
        ]))
        .unwrap();
        let rows = json_rows(rows).unwrap();
        assert_eq!((rows[0].line, rows[1].line), (1, 2));
        assert_eq!(rows[0].email, None);
        assert_eq!(rows[1].phone.as_deref(), Some("0812"));
        assert!(json_rows(Vec::new()).is_err());
    }

    #[test]
    fn missing_required_header_is_rejected() {
        let error = build_rows("nik,nama\n1,Budi\n").unwrap_err();
        assert!(format!("{error:?}").contains("IMPORT_HEADER_MISSING"));
    }
}

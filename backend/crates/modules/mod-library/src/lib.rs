use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{clean_text, in_scope, invalid, parse_date};
use edutren_shared::numbering::{CodeList, next_code};
use edutren_shared::{ApiResponse, AppError, KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use uuid::Uuid;

const COPY_BARCODES: CodeList = CodeList {
    table: "m_library.lib_book_copies",
    column: "barcode",
    prefix: "BK",
    digits: 4,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/books", get(list_books).post(create_book))
        .route("/books/{id}/copies", get(list_copies).post(create_copy))
        .route("/circulations", get(list_circulations).post(borrow))
        .route("/circulations/{id}/return", post(return_copy))
        .route("/ebooks", get(list_ebooks).post(create_ebook))
        .route("/ebooks/{id}/read", post(log_read))
}

/// Reading catalog for the student portal: active books & e-books of one institution.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/catalog", get(portal_catalog))
}

pub async fn portal_catalog(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    // The catalog is not personal data, but it is still only for the portal context.
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(b) AS row
        FROM m_library.lib_catalog_books b
        WHERE b.scope_type = $1 AND b.scope_id = $2
        AND ($3::uuid IS NULL OR (b.title, b.id) > (SELECT title, id FROM m_library.lib_catalog_books WHERE id = $3))
        ORDER BY b.title, b.id LIMIT $4
        "#,
    )
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|row| row.get::<serde_json::Value, _>("row"))
    .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row["id"]
            .as_str()
            .and_then(|id| id.parse().ok())
            .unwrap_or_default()
    })))
}

fn parse_format(value: &str) -> Result<&'static str, AppError> {
    match value.trim().to_ascii_uppercase().as_str() {
        "PDF" => Ok("PDF"),
        "EPUB" => Ok("EPUB"),
        other => Err(invalid(
            "format",
            "LIB_FORMAT_INVALID",
            Some("FR-EDU-12"),
            "format harus PDF atau EPUB.",
            other,
        )),
    }
}

/// Fines in minor units (cents), K-20: no `f64` for money.
fn parse_fine(value: Option<i64>) -> Result<i64, AppError> {
    let fine = value.unwrap_or(0);
    if fine < 0 {
        return Err(invalid(
            "fine_amount_minor",
            "LIB_FINE_INVALID",
            Some("FR-EDU-12"),
            "fine_amount_minor tidak boleh negatif.",
            &fine.to_string(),
        ));
    }
    Ok(fine)
}

#[derive(Debug, Deserialize)]
pub struct CreateBookRequest {
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub published_year: Option<i16>,
    pub isbn: Option<String>,
    pub ddc: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BookRow {
    pub id: Uuid,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub published_year: Option<i16>,
    pub isbn: Option<String>,
    pub ddc: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_books(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BookRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, BookRow>(
        r#"
        SELECT id, title, author, publisher, published_year, isbn, ddc, created_at
        FROM m_library.lib_catalog_books
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (title, id) > (SELECT title, id FROM m_library.lib_catalog_books WHERE id = $3))
        ORDER BY title, id LIMIT $4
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

pub async fn create_book(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateBookRequest>,
) -> Result<Json<ApiResponse<BookRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 200).ok_or_else(|| {
        invalid(
            "title",
            "LIB_TITLE_INVALID",
            Some("FR-EDU-12"),
            "Judul buku wajib diisi, maksimal 200 karakter.",
            &req.title,
        )
    })?;
    if let Some(year) = req.published_year
        && !(1400..=2200).contains(&year)
    {
        return Err(invalid(
            "published_year",
            "LIB_YEAR_INVALID",
            Some("FR-EDU-12"),
            "published_year harus 1400-2200.",
            &year.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let isbn = req.isbn.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_library.lib_catalog_books
            (id, scope_type, scope_id, title, author, publisher, published_year, isbn, ddc)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (scope_id, isbn) WHERE isbn IS NOT NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(
        req.author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.publisher
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.published_year)
    .bind(isbn)
    .bind(req.ddc.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LIB_ISBN_DUPLICATE",
            Some("FR-EDU-12"),
            "Buku dengan ISBN itu sudah ada pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, BookRow>(
        r#"
        SELECT id, title, author, publisher, published_year, isbn, ddc, created_at
        FROM m_library.lib_catalog_books WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreateCopyRequest {
    /// Left empty, the next code of the workspace is used.
    #[serde(
        default,
        deserialize_with = "edutren_shared::http_helpers::text_or_empty"
    )]
    pub barcode: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CopyRow {
    pub id: Uuid,
    pub book_id: Uuid,
    pub barcode: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_copies(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(book_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CopyRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CopyRow>(
        r#"
        SELECT id, book_id, barcode, status, created_at
        FROM m_library.lib_book_copies
        WHERE book_id = $1 AND scope_type = $2 AND scope_id = $3
          AND ($4::uuid IS NULL OR (barcode, id) > (SELECT barcode, id FROM m_library.lib_book_copies WHERE id = $4))
        ORDER BY barcode, id LIMIT $5
        "#,
    )
    .bind(book_id)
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

pub async fn create_copy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(book_id): Path<Uuid>,
    Json(req): Json<CreateCopyRequest>,
) -> Result<Json<ApiResponse<CopyRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.barcode.trim().chars().count() > 40 {
        return Err(invalid(
            "barcode",
            "LIB_BARCODE_INVALID",
            Some("FR-EDU-12"),
            "Barcode maksimal 40 karakter.",
            &req.barcode,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_library.lib_catalog_books",
        book_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "LIB_BOOK_NOT_FOUND",
            "Buku tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let barcode = match req.barcode.trim() {
        "" => next_code(&mut tx, &COPY_BARCODES, scope_type.as_str(), scope_id).await?,
        typed => typed.to_string(),
    };
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_library.lib_book_copies (id, scope_type, scope_id, book_id, barcode)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (scope_id, barcode) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(book_id)
    .bind(&barcode)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LIB_BARCODE_DUPLICATE",
            Some("FR-EDU-12"),
            "Barcode eksemplar sudah dipakai.",
        ));
    }
    let row = sqlx::query_as::<_, CopyRow>(
        "SELECT id, book_id, barcode, status, created_at FROM m_library.lib_book_copies WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct BorrowRequest {
    pub copy_id: Uuid,
    pub student_id: Uuid,
    pub due_on: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CirculationRow {
    pub id: Uuid,
    pub copy_id: Uuid,
    pub student_id: Uuid,
    pub borrowed_on: NaiveDate,
    pub due_on: NaiveDate,
    pub returned_on: Option<NaiveDate>,
    pub fine_amount_minor: i64,
    pub created_at: DateTime<Utc>,
    pub status: String,
}

const CIRCULATION_COLUMNS: &str = r#"
    id, copy_id, student_id, borrowed_on, due_on, returned_on,
    fine_amount_minor, created_at, status
"#;

pub async fn list_circulations(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CirculationRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {CIRCULATION_COLUMNS} FROM m_library.lib_circulations
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_library.lib_circulations WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, CirculationRow>(&sql)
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

pub async fn borrow(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BorrowRequest>,
) -> Result<Json<ApiResponse<CirculationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let due_on = parse_date(&req.due_on, "due_on", "LIB_DATE_INVALID", None)?;
    if due_on < edutren_core::input::today() {
        return Err(invalid(
            "due_on",
            "LIB_DUE_PAST",
            Some("FR-EDU-12"),
            "Tanggal harus kembali tidak boleh sebelum hari ini.",
            &req.due_on,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    // Person identity through the kernel port, not by reading `mod_students`.
    let person_id =
        edutren_core::people::student_person(&state.pool, scope_type, scope_id, req.student_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(
                    "LIB_STUDENT_NOT_FOUND",
                    "Siswa tidak ditemukan pada ruang kerja ini.",
                )
            })?;
    edutren_core::people::assert_role(
        &state.pool,
        person_id,
        edutren_core::people::PersonRole::Student,
        scope_type,
        scope_id,
    )
    .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let loaned = sqlx::query(
        "UPDATE m_library.lib_book_copies SET status = 'LOANED'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'AVAILABLE'",
    )
    .bind(req.copy_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if loaned.rows_affected() == 0 {
        return Err(AppError::conflict(
            "LIB_COPY_NOT_AVAILABLE",
            Some("FR-EDU-12"),
            "Eksemplar tidak ditemukan atau sedang tidak tersedia.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_library.lib_circulations
            (id, scope_type, scope_id, copy_id, student_id, person_id, due_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.copy_id)
    .bind(req.student_id)
    .bind(person_id)
    .bind(due_on)
    .execute(&mut *tx)
    .await?;
    let sql = format!(
        "SELECT {CIRCULATION_COLUMNS} FROM m_library.lib_circulations WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, CirculationRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ReturnRequest {
    pub returned_on: Option<String>,
    pub fine_amount_minor: Option<i64>,
}

pub async fn return_copy(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReturnRequest>,
) -> Result<Json<ApiResponse<CirculationRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let returned_on = match req
        .returned_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => parse_date(value, "returned_on", "LIB_DATE_INVALID", None)?,
        None => edutren_core::input::today(),
    };
    let fine = parse_fine(req.fine_amount_minor)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let returned: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE m_library.lib_circulations
        SET returned_on = $1, status = 'RETURNED', fine_amount_minor = $2,
            -- EXPAND: kolom lama tetap diisi sampai tugas CONTRACT.
            fine_amount = ($2::numeric / 100)
        WHERE id = $3 AND scope_type = $4 AND scope_id = $5 AND returned_on IS NULL
        RETURNING copy_id
        "#,
    )
    .bind(returned_on)
    .bind(fine)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(copy_id) = returned else {
        return Err(AppError::conflict(
            "LIB_LOAN_NOT_ACTIVE",
            Some("FR-EDU-12"),
            "Peminjaman tidak ditemukan atau sudah dikembalikan.",
        ));
    };
    sqlx::query(
        "UPDATE m_library.lib_book_copies SET status = 'AVAILABLE'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(copy_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let sql = format!(
        "SELECT {CIRCULATION_COLUMNS} FROM m_library.lib_circulations
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, CirculationRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateEbookRequest {
    pub book_id: Option<Uuid>,
    pub title: String,
    pub format: String,
    pub file_key: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EbookRow {
    pub id: Uuid,
    pub book_id: Option<Uuid>,
    pub title: String,
    pub format: String,
    pub file_key: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_ebooks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<EbookRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, EbookRow>(
        r#"
        SELECT id, book_id, title, format, file_key, created_at
        FROM m_library.lib_ebooks
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (title, id) > (SELECT title, id FROM m_library.lib_ebooks WHERE id = $3))
        ORDER BY title, id LIMIT $4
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

pub async fn create_ebook(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateEbookRequest>,
) -> Result<Json<ApiResponse<EbookRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 200).ok_or_else(|| {
        invalid(
            "title",
            "LIB_TITLE_INVALID",
            Some("FR-EDU-12"),
            "Judul e-book wajib diisi, maksimal 200 karakter.",
            &req.title,
        )
    })?;
    let format = parse_format(&req.format)?;
    let file_key = clean_text(&req.file_key, 200).ok_or_else(|| {
        invalid(
            "file_key",
            "LIB_FILE_KEY_INVALID",
            Some("FR-EDU-12"),
            "file_key wajib diisi, maksimal 200 karakter.",
            &req.file_key,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(book_id) = req.book_id
        && !in_scope(
            &state.pool,
            "m_library.lib_catalog_books",
            book_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "LIB_BOOK_NOT_FOUND",
            "Buku tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_library.lib_ebooks (id, scope_type, scope_id, book_id, title, format, file_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.book_id)
    .bind(&title)
    .bind(format)
    .bind(&file_key)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, EbookRow>(
        r#"
        SELECT id, book_id, title, format, file_key, created_at
        FROM m_library.lib_ebooks WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct LogReadRequest {
    pub student_id: Uuid,
}

pub async fn log_read(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LogReadRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    auth.require_self_student(&state.pool, req.student_id)
        .await?;
    for (table, ref_id, code) in [
        ("m_library.lib_ebooks", id, "LIB_EBOOK_NOT_FOUND"),
        (
            "m_students.mod_students",
            req.student_id,
            "LIB_STUDENT_NOT_FOUND",
        ),
    ] {
        if !in_scope(&state.pool, table, ref_id, scope_type.as_str(), scope_id).await? {
            return Err(AppError::not_found(
                code,
                "Data tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }
    let person_id =
        edutren_core::people::student_person(&state.pool, scope_type, scope_id, req.student_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(
                    "LIB_STUDENT_NOT_FOUND",
                    "Siswa tidak ditemukan pada ruang kerja ini.",
                )
            })?;
    let log_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_library.lib_ebook_read_logs (id, scope_type, scope_id, ebook_id, student_id, person_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(log_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(id)
    .bind(req.student_id)
    .bind(person_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": log_id, "ebook_id": id }),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_ebook_formats() {
        assert_eq!(parse_format("pdf").unwrap(), "PDF");
        assert_eq!(parse_format(" Epub ").unwrap(), "EPUB");
        assert!(parse_format("MOBI").is_err());
    }

    #[test]
    fn rejects_negative_fine() {
        assert_eq!(parse_fine(None).unwrap(), 0);
        // Rp1,500.50 = 150050 cents, exact with no binary rounding.
        assert_eq!(parse_fine(Some(150_050)).unwrap(), 150_050);
        assert!(parse_fine(Some(-1)).is_err());
    }
}

// Institutional repository (FR-PT-02): Dublin Core metadata, per-chapter embargo,
// final project auto-ingest, and a public OAI-PMH endpoint.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}", get(get_item))
        .route("/items/{id}/status", post(set_item_status))
        .route("/items/from-thesis/{thesis_id}", post(ingest_thesis))
        .route("/items/{id}/files", get(list_files).post(create_file))
}

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/repository/oai", get(oai))
        .route("/repository/items", get(public_items))
}

#[derive(Debug, Deserialize)]
pub struct PublicItemsQuery {
    pub host: String,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PublicItem {
    pub id: Uuid,
    pub item_type: String,
    pub title: String,
    pub authors: String,
    pub abstract_text: Option<String>,
    pub keywords: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Repository catalog for the public `/repository` page (Phase 4): only
/// `PUBLISHED` items of the Host's workspace that has the `repository` module enabled.
pub async fn public_items(
    State(state): State<AppState>,
    Query(query): Query<PublicItemsQuery>,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<PublicItem>>, AppError> {
    let tenant = edutren_core::public_site::tenant_for_host(
        &state,
        query.host.trim(),
        edutren_shared::ModuleCode::Repository,
    )
    .await?;
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{}%", q.chars().take(100).collect::<String>()));
    let limit = page.clamped_limit();
    let items = sqlx::query_as::<_, PublicItem>(
        "SELECT id, item_type, title, authors, abstract AS abstract_text, keywords, created_at
         FROM m_repository.repo_items
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'PUBLISHED'
           AND ($3::text IS NULL OR title ILIKE $3 OR authors ILIKE $3
                OR COALESCE(keywords, '') ILIKE $3)
           AND ($4::uuid IS NULL OR (created_at, id) < (
                SELECT created_at, id FROM m_repository.repo_items WHERE id = $4))
         ORDER BY created_at DESC, id DESC
         LIMIT $5",
    )
    .bind(tenant.scope_type.as_str())
    .bind(tenant.scope_id)
    .bind(needle)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        items,
        limit,
        |row| row.id,
    )))
}

async fn fetch_item(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<ItemRow, AppError> {
    let sql = format!(
        "SELECT {ITEM_COLUMNS} FROM m_repository.repo_items WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    sqlx::query_as::<_, ItemRow>(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(not_found_item)
}

fn not_found_item() -> AppError {
    AppError::not_found(
        "REPO_ITEM_NOT_FOUND",
        "Item repository tidak ditemukan pada ruang kerja ini.",
    )
}

fn dc_metadata(
    title: &str,
    authors: &str,
    abstract_: Option<&str>,
    keywords: Option<&str>,
) -> Value {
    json!({
        "dc:title": title,
        "dc:creator": authors,
        "dc:description": abstract_,
        "dc:subject": keywords,
        "dc:date": edutren_core::input::today().to_string(),
        "dc:type": "Text",
    })
}

#[derive(Debug, Deserialize)]
pub struct CreateItemRequest {
    pub item_type: String,
    pub title: String,
    pub authors: String,
    #[serde(alias = "abstract")]
    pub abstract_text: Option<String>,
    pub keywords: Option<String>,
    pub thesis_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ItemRow {
    pub id: Uuid,
    pub item_type: String,
    pub title: String,
    pub authors: String,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub keywords: Option<String>,
    pub dc_metadata: Value,
    pub thesis_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const ITEM_COLUMNS: &str = "id, item_type, title, authors, abstract AS abstract_text, keywords, dc_metadata, thesis_id, status, created_at";

#[derive(Debug, Deserialize)]
pub struct ItemQuery {
    pub item_type: Option<String>,
    pub status: Option<String>,
}

pub async fn list_items(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ItemQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ItemRow>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let item_type = match query.item_type.as_deref() {
        Some(value) => Some(allowed(
            value,
            &["SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"],
            "item_type",
            "REPO_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?),
        None => None,
    };
    let status = match query.status.as_deref() {
        Some(value) => Some(allowed(
            value,
            &["DRAFT", "PUBLISHED", "WITHDRAWN"],
            "status",
            "REPO_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ITEM_COLUMNS} FROM m_repository.repo_items
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR item_type = $3)
           AND ($4::text IS NULL OR status = $4)
         AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_repository.repo_items WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6"
    );
    let rows = sqlx::query_as::<_, ItemRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(item_type)
        .bind(status)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn get_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ItemRow>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    Ok(Json(ApiResponse::new(
        fetch_item(&state, id, scope_type.as_str(), scope_id).await?,
    )))
}

pub async fn create_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateItemRequest>,
) -> Result<Json<ApiResponse<ItemRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let item_type = allowed(
        &req.item_type,
        &["SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"],
        "item_type",
        "REPO_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "REPO_TITLE_INVALID",
            Some("FR-PT-02"),
            "Judul wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let authors = clean_text(&req.authors, 300).ok_or_else(|| {
        invalid(
            "authors",
            "REPO_AUTHORS_INVALID",
            Some("FR-PT-02"),
            "Penulis wajib diisi, maksimal 300 karakter.",
            &req.authors,
        )
    })?;
    let abstract_text = clean_text(req.abstract_text.as_deref().unwrap_or(""), 20_000);
    let keywords = clean_text(req.keywords.as_deref().unwrap_or(""), 300);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let thesis_id = match req.thesis_id {
        Some(thesis_id) => {
            if mod_higher_ed::thesis_source(&state.pool, scope_type.as_str(), scope_id, thesis_id)
                .await?
                .is_none()
            {
                return Err(AppError::not_found(
                    "REPO_THESIS_NOT_FOUND",
                    "Tugas akhir tidak ditemukan pada ruang kerja ini.",
                ));
            }
            Some(thesis_id)
        }
        None => None,
    };
    let dc = dc_metadata(
        &title,
        &authors,
        abstract_text.as_deref(),
        keywords.as_deref(),
    );
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_repository.repo_items
            (id, scope_type, scope_id, item_type, title, authors, abstract, keywords, dc_metadata, thesis_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        ON CONFLICT (thesis_id) WHERE thesis_id IS NOT NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(item_type)
    .bind(&title)
    .bind(&authors)
    .bind(abstract_text)
    .bind(keywords)
    .bind(dc)
    .bind(thesis_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "REPO_THESIS_INGESTED",
            Some("FR-PT-02"),
            "Tugas akhir itu sudah masuk repository.",
        ));
    }
    Ok(Json(ApiResponse::new(
        fetch_item(&state, id, scope_type.as_str(), scope_id).await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_item_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<ItemRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "PUBLISHED", "WITHDRAWN"],
        "status",
        "REPO_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_repository.repo_items SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_item());
    }
    Ok(Json(ApiResponse::new(
        fetch_item(&state, id, scope_type.as_str(), scope_id).await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct IngestRequest {
    pub item_type: Option<String>,
}

pub async fn ingest_thesis(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(thesis_id): Path<Uuid>,
    Json(req): Json<IngestRequest>,
) -> Result<Json<ApiResponse<ItemRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let item_type = match req.item_type.as_deref() {
        Some(value) => allowed(
            value,
            &["SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"],
            "item_type",
            "REPO_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
        None => "SKRIPSI",
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let (thesis_title, thesis_student) =
        mod_higher_ed::thesis_source(&state.pool, scope_type.as_str(), scope_id, thesis_id)
            .await?
            .ok_or_else(|| {
                AppError::not_found(
                    "REPO_THESIS_NOT_FOUND",
                    "Tugas akhir tidak ditemukan pada ruang kerja ini.",
                )
            })?;
    let authors =
        edutren_core::people::student_name(&state.pool, scope_type, scope_id, thesis_student)
            .await?;
    let authors = authors.unwrap_or_else(|| "Tanpa Nama".to_string());
    let id = Uuid::now_v7();
    let dc = dc_metadata(&thesis_title, &authors, None, None);
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_repository.repo_items
            (id, scope_type, scope_id, item_type, title, authors, dc_metadata, thesis_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (thesis_id) WHERE thesis_id IS NOT NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(item_type)
    .bind(&thesis_title)
    .bind(&authors)
    .bind(dc)
    .bind(thesis_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "REPO_THESIS_INGESTED",
            Some("FR-PT-02"),
            "Tugas akhir itu sudah masuk repository.",
        ));
    }
    Ok(Json(ApiResponse::new(
        fetch_item(&state, id, scope_type.as_str(), scope_id).await?,
    )))
}

#[derive(Debug, Deserialize)]
pub struct CreateFileRequest {
    pub chapter: String,
    pub file_key: String,
    pub access_level: Option<String>,
    pub embargo_until: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct FileRow {
    pub id: Uuid,
    pub item_id: Uuid,
    pub chapter: String,
    pub file_key: String,
    pub access_level: String,
    pub embargo_until: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_files(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(item_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<FileRow>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, FileRow>(
        r#"
        SELECT id, item_id, chapter, file_key, access_level, embargo_until, created_at
        FROM m_repository.repo_item_files
        WHERE item_id = $1 AND scope_type = $2 AND scope_id = $3
        AND ($4::uuid IS NULL OR (chapter, id) > (SELECT chapter, id FROM m_repository.repo_item_files WHERE id = $4))
        ORDER BY chapter, id LIMIT $5
        "#,
    )
    .bind(item_id)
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

pub async fn create_file(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(item_id): Path<Uuid>,
    Json(req): Json<CreateFileRequest>,
) -> Result<Json<ApiResponse<FileRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let chapter = clean_text(&req.chapter, 20).ok_or_else(|| {
        invalid(
            "chapter",
            "REPO_CHAPTER_INVALID",
            Some("FR-PT-02"),
            "Bab wajib diisi, maksimal 20 karakter.",
            &req.chapter,
        )
    })?;
    let file_key = clean_text(&req.file_key, 300).ok_or_else(|| {
        invalid(
            "file_key",
            "REPO_FILE_INVALID",
            Some("FR-PT-02"),
            "file_key wajib diisi, maksimal 300 karakter.",
            &req.file_key,
        )
    })?;
    let access_level = match req.access_level.as_deref() {
        Some(value) => allowed(
            value,
            &["PUBLIC", "CAMPUS", "EMBARGOED"],
            "access_level",
            "REPO_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
        None => "CAMPUS",
    };
    let embargo_until = match (access_level, req.embargo_until.as_deref()) {
        ("EMBARGOED", Some(value)) => {
            let date = parse_date(value, "embargo_until", "REPO_DATE_INVALID", None)?;
            if date <= edutren_core::input::today() {
                return Err(invalid(
                    "embargo_until",
                    "REPO_EMBARGO_INVALID",
                    Some("FR-PT-02"),
                    "embargo_until harus di masa depan.",
                    value,
                ));
            }
            Some(date)
        }
        ("EMBARGOED", None) => {
            return Err(invalid(
                "embargo_until",
                "REPO_EMBARGO_REQUIRED",
                Some("FR-PT-02"),
                "Akses EMBARGOED wajib menyertakan embargo_until.",
                "",
            ));
        }
        (_, Some(_)) => {
            return Err(invalid(
                "embargo_until",
                "REPO_EMBARGO_UNEXPECTED",
                Some("FR-PT-02"),
                "embargo_until hanya untuk akses EMBARGOED.",
                "",
            ));
        }
        _ => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    fetch_item(&state, item_id, scope_type.as_str(), scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_repository.repo_item_files
            (id, scope_type, scope_id, item_id, chapter, file_key, access_level, embargo_until)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(item_id)
    .bind(&chapter)
    .bind(&file_key)
    .bind(access_level)
    .bind(embargo_until)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, FileRow>(
        r#"
        SELECT id, item_id, chapter, file_key, access_level, embargo_until, created_at
        FROM m_repository.repo_item_files WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct OaiQuery {
    pub verb: Option<String>,
    pub metadata_prefix: Option<String>,
    #[serde(rename = "resumptionToken")]
    pub resumption_token: Option<String>,
}

/// ListRecords page size (OAI-PMH uses a resumptionToken for the next page).
const OAI_PAGE_SIZE: i64 = 100;

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// OAI-PMH minimal (Identify + ListRecords) untuk panen metadata oai_dc.
pub async fn oai(
    State(state): State<AppState>,
    Query(query): Query<OaiQuery>,
) -> Result<impl IntoResponse, AppError> {
    let verb = query.verb.as_deref().unwrap_or("Identify");
    let body = match verb {
        "Identify" => "<Identify><repositoryName>Edutren Repository</repositoryName>\
             <baseURL>/api/v1/public/repository/oai</baseURL>\
             <protocolVersion>2.0</protocolVersion>\
             <earliestDatestamp>2026-01-01</earliestDatestamp>\
             <deletedRecord>no</deletedRecord><granularity>YYYY-MM-DD</granularity></Identify>"
            .to_string(),
        "ListRecords" => {
            let prefix = query.metadata_prefix.as_deref().unwrap_or("oai_dc");
            if prefix != "oai_dc" {
                return Err(invalid(
                    "metadataPrefix",
                    "REPO_OAI_PREFIX",
                    Some("FR-PT-02"),
                    "metadataPrefix harus oai_dc.",
                    prefix,
                ));
            }
            let cursor = match query.resumption_token.as_deref() {
                None => None,
                Some(token) => Some(Uuid::parse_str(token).map_err(|_| {
                    invalid(
                        "resumptionToken",
                        "REPO_OAI_TOKEN",
                        Some("FR-PT-02"),
                        "resumptionToken tidak valid.",
                        token,
                    )
                })?),
            };
            let mut rows = sqlx::query_as::<_, ItemRow>(&format!(
                "SELECT {ITEM_COLUMNS} FROM m_repository.repo_items
                 WHERE status = 'PUBLISHED'
                   AND ($1::uuid IS NULL OR (created_at, id) < (
                        SELECT created_at, id FROM m_repository.repo_items WHERE id = $1))
                 ORDER BY created_at DESC, id DESC LIMIT $2"
            ))
            .bind(cursor)
            .bind(OAI_PAGE_SIZE + 1)
            .fetch_all(&state.pool)
            .await?;
            let next = if rows.len() as i64 > OAI_PAGE_SIZE {
                rows.truncate(OAI_PAGE_SIZE as usize);
                rows.last().map(|row| row.id)
            } else {
                None
            };
            let token = match next {
                Some(id) => format!("<resumptionToken>{id}</resumptionToken>"),
                None => "<resumptionToken/>".to_string(),
            };
            let mut records = String::new();
            for row in rows {
                let dc = &row.dc_metadata;
                let field = |key: &str| {
                    dc.get(key)
                        .and_then(Value::as_str)
                        .map(xml_escape)
                        .unwrap_or_default()
                };
                records.push_str(&format!(
                    "<record><header><identifier>oai:edutren:{}</identifier>\
                     <datestamp>{}</datestamp></header><metadata>\
                     <oai_dc:dc xmlns:oai_dc=\"http://www.openarchives.org/OAI/2.0/oai_dc/\" \
                     xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
                     <dc:title>{}</dc:title><dc:creator>{}</dc:creator>\
                     <dc:description>{}</dc:description><dc:subject>{}</dc:subject>\
                     <dc:date>{}</dc:date><dc:type>{}</dc:type>\
                     </oai_dc:dc></metadata></record>",
                    row.id,
                    row.created_at.format("%Y-%m-%d"),
                    // The stored metadata is from the day the item was added; these can be edited.
                    xml_escape(&row.title),
                    xml_escape(&row.authors),
                    xml_escape(row.abstract_text.as_deref().unwrap_or_default()),
                    xml_escape(row.keywords.as_deref().unwrap_or_default()),
                    field("dc:date"),
                    field("dc:type"),
                ));
            }
            format!("<ListRecords>{records}{token}</ListRecords>")
        }
        other => {
            return Err(invalid(
                "verb",
                "REPO_OAI_VERB",
                Some("FR-PT-02"),
                "verb harus Identify atau ListRecords.",
                other,
            ));
        }
    };
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <OAI-PMH xmlns=\"http://www.openarchives.org/OAI/2.0/\">{body}</OAI-PMH>"
    );
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
        xml,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_dublin_core_metadata() {
        let dc = dc_metadata("Judul", "Penulis", Some("Abstrak"), Some("kata"));
        assert_eq!(dc["dc:title"], "Judul");
        assert_eq!(dc["dc:creator"], "Penulis");
        assert_eq!(dc["dc:subject"], "kata");
    }

    #[test]
    fn escapes_xml_entities() {
        assert_eq!(xml_escape("a & <b>"), "a &amp; &lt;b&gt;");
        assert_eq!(xml_escape("'q'"), "&apos;q&apos;");
    }
}

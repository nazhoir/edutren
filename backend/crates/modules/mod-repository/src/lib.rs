// Repository institusi (FR-PT-02): metadata Dublin Core, embargo per bab,
// auto-ingest tugas akhir, dan endpoint OAI-PMH publik.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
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
    Router::new().route("/repository/oai", get(oai))
}

fn invalid(field: &'static str, code: &'static str, message: &'static str, raw: &str) -> AppError {
    AppError::validation(
        code,
        Some("FR-PT-02"),
        message,
        vec![FieldError {
            field: field.to_string(),
            issue: raw.to_string(),
        }],
    )
}

fn clean_text(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return None;
    }
    Some(trimmed.to_string())
}

fn allowed<'a>(value: &str, list: &[&'a str], field: &'static str) -> Result<&'a str, AppError> {
    let normalized = value.trim().to_ascii_uppercase();
    list.iter()
        .copied()
        .find(|item| *item == normalized)
        .ok_or_else(|| invalid(field, "REPO_VALUE_INVALID", "Nilai tidak dikenal.", value))
}

fn parse_date(value: &str, field: &'static str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        invalid(
            field,
            "REPO_DATE_INVALID",
            "Tanggal harus berformat YYYY-MM-DD.",
            value,
        )
    })
}

async fn fetch_item(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<ItemRow, AppError> {
    let sql = format!(
        "SELECT {ITEM_COLUMNS} FROM repo_items WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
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
        "dc:date": Utc::now().format("%Y-%m-%d").to_string(),
        "dc:type": "Text",
    })
}

#[derive(Debug, Deserialize)]
pub struct CreateItemRequest {
    pub item_type: String,
    pub title: String,
    pub authors: String,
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
) -> Result<Json<ApiResponse<Vec<ItemRow>>>, AppError> {
    let item_type = match query.item_type.as_deref() {
        Some(value) => Some(allowed(
            value,
            &["SKRIPSI", "TESIS", "DISERTASI", "RISALAH", "KKN"],
            "item_type",
        )?),
        None => None,
    };
    let status = match query.status.as_deref() {
        Some(value) => Some(allowed(
            value,
            &["DRAFT", "PUBLISHED", "WITHDRAWN"],
            "status",
        )?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {ITEM_COLUMNS} FROM repo_items
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR item_type = $3)
           AND ($4::text IS NULL OR status = $4)
         ORDER BY created_at DESC LIMIT 200"
    );
    let rows = sqlx::query_as::<_, ItemRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(item_type)
        .bind(status)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn get_item(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ItemRow>>, AppError> {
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
    )?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "REPO_TITLE_INVALID",
            "Judul wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let authors = clean_text(&req.authors, 300).ok_or_else(|| {
        invalid(
            "authors",
            "REPO_AUTHORS_INVALID",
            "Penulis wajib diisi, maksimal 300 karakter.",
            &req.authors,
        )
    })?;
    let abstract_text = clean_text(req.abstract_text.as_deref().unwrap_or(""), 20_000);
    let keywords = clean_text(req.keywords.as_deref().unwrap_or(""), 300);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let thesis_id = match req.thesis_id {
        Some(thesis_id) => {
            let found: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM pt_theses
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            )
            .bind(thesis_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_optional(&state.pool)
            .await?;
            found
                .ok_or_else(|| {
                    AppError::not_found(
                        "REPO_THESIS_NOT_FOUND",
                        "Tugas akhir tidak ditemukan pada ruang kerja ini.",
                    )
                })?
                .into()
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
        INSERT INTO repo_items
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
    let status = allowed(&req.status, &["DRAFT", "PUBLISHED", "WITHDRAWN"], "status")?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE repo_items SET status = $1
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

#[derive(FromRow)]
struct ThesisSource {
    title: String,
    student_id: Uuid,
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
        )?,
        None => "SKRIPSI",
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let thesis: ThesisSource = sqlx::query_as(
        "SELECT title, student_id FROM pt_theses
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(thesis_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "REPO_THESIS_NOT_FOUND",
            "Tugas akhir tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let authors: Option<String> = sqlx::query_scalar(
        "SELECT full_name FROM mod_students
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(thesis.student_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let authors = authors.unwrap_or_else(|| "Tanpa Nama".to_string());
    let id = Uuid::now_v7();
    let dc = dc_metadata(&thesis.title, &authors, None, None);
    let inserted = sqlx::query(
        r#"
        INSERT INTO repo_items
            (id, scope_type, scope_id, item_type, title, authors, dc_metadata, thesis_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (thesis_id) WHERE thesis_id IS NOT NULL DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(item_type)
    .bind(&thesis.title)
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
) -> Result<Json<ApiResponse<Vec<FileRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, FileRow>(
        r#"
        SELECT id, item_id, chapter, file_key, access_level, embargo_until, created_at
        FROM repo_item_files
        WHERE item_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY chapter LIMIT 100
        "#,
    )
    .bind(item_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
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
            "Bab wajib diisi, maksimal 20 karakter.",
            &req.chapter,
        )
    })?;
    let file_key = clean_text(&req.file_key, 300).ok_or_else(|| {
        invalid(
            "file_key",
            "REPO_FILE_INVALID",
            "file_key wajib diisi, maksimal 300 karakter.",
            &req.file_key,
        )
    })?;
    let access_level = match req.access_level.as_deref() {
        Some(value) => allowed(value, &["PUBLIC", "CAMPUS", "EMBARGOED"], "access_level")?,
        None => "CAMPUS",
    };
    let embargo_until = match (access_level, req.embargo_until.as_deref()) {
        ("EMBARGOED", Some(value)) => {
            let date = parse_date(value, "embargo_until")?;
            if date <= Utc::now().date_naive() {
                return Err(invalid(
                    "embargo_until",
                    "REPO_EMBARGO_INVALID",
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
                "Akses EMBARGOED wajib menyertakan embargo_until.",
                "",
            ));
        }
        (_, Some(_)) => {
            return Err(invalid(
                "embargo_until",
                "REPO_EMBARGO_UNEXPECTED",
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
        INSERT INTO repo_item_files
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
        FROM repo_item_files WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct OaiQuery {
    pub verb: Option<String>,
    pub metadata_prefix: Option<String>,
}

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
        "Identify" => "<Identify><repositoryName>Postren Repository</repositoryName>\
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
                    "metadataPrefix harus oai_dc.",
                    prefix,
                ));
            }
            let rows = sqlx::query_as::<_, ItemRow>(&format!(
                "SELECT {ITEM_COLUMNS} FROM repo_items
                 WHERE status = 'PUBLISHED' ORDER BY created_at DESC LIMIT 100"
            ))
            .fetch_all(&state.pool)
            .await?;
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
                    "<record><header><identifier>oai:postren:{}</identifier>\
                     <datestamp>{}</datestamp></header><metadata>\
                     <oai_dc:dc xmlns:oai_dc=\"http://www.openarchives.org/OAI/2.0/oai_dc/\" \
                     xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
                     <dc:title>{}</dc:title><dc:creator>{}</dc:creator>\
                     <dc:description>{}</dc:description><dc:subject>{}</dc:subject>\
                     <dc:date>{}</dc:date><dc:type>{}</dc:type>\
                     </oai_dc:dc></metadata></record>",
                    row.id,
                    row.created_at.format("%Y-%m-%d"),
                    field("dc:title"),
                    field("dc:creator"),
                    field("dc:description"),
                    field("dc:subject"),
                    field("dc:date"),
                    field("dc:type"),
                ));
            }
            format!("<ListRecords>{records}</ListRecords>")
        }
        other => {
            return Err(invalid(
                "verb",
                "REPO_OAI_VERB",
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

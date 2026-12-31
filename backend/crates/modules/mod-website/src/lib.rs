// Page builder publik (FR-WEB-01) dan blog (FR-WEB-02).
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_matches;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::http_helpers::{allowed, clean_text, in_scope, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/websites", get(list_websites).post(create_website))
        .route("/websites/{id}/status", post(set_website_status))
        .route(
            "/websites/{id}/domain",
            post(set_domain).delete(clear_domain),
        )
        .route("/websites/{id}/domain/verify", post(verify_domain))
        .route("/websites/{id}/dns", get(get_website_dns))
        .route("/websites/{id}/pages", get(list_pages).post(create_page))
        .route("/pages/{id}/status", post(set_page_status))
        .route("/pages/{id}/blocks", get(list_blocks).post(create_block))
        .route(
            "/pages/{id}/blocks/{block_id}",
            axum::routing::patch(update_block).delete(delete_block),
        )
        .route("/pages/{id}/blocks/reorder", post(reorder_blocks))
}

pub fn blog_router() -> Router<AppState> {
    Router::new()
        .route("/categories", get(list_categories).post(create_category))
        .route("/posts", get(list_posts).post(create_post))
        .route("/posts/{id}/status", post(set_post_status))
}

/// No authentication: only LIVE/PUBLISHED content is served.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/websites", get(public_website_for_host))
        .route("/websites/{slug}", get(public_website))
        .route("/websites/{slug}/posts", get(public_posts))
        .route("/websites/{slug}/posts/{post_slug}", get(public_post))
}

fn valid_slug(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.len() <= 60
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[derive(Debug, Deserialize)]
pub struct CreateWebsiteRequest {
    pub name: String,
    pub slug: String,
    pub theme: Option<Value>,
    pub custom_domain: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct WebsiteRow {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub custom_domain: Option<String>,
    pub theme: Value,
    pub ssl_status: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const WEBSITE_COLUMNS: &str =
    "id, name, slug, custom_domain, theme, ssl_status, status, created_at";

pub async fn list_websites(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<WebsiteRow>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_website.cms_websites WHERE id = $3))
        ORDER BY name, id LIMIT $4"
    );
    let rows = sqlx::query_as::<_, WebsiteRow>(&sql)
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

pub async fn create_website(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateWebsiteRequest>,
) -> Result<Json<ApiResponse<WebsiteRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let name = clean_text(&req.name, 120).ok_or_else(|| {
        invalid(
            "name",
            "WEB_NAME_INVALID",
            Some("FR-WEB-01"),
            "Nama website wajib diisi, maksimal 120 karakter.",
            &req.name,
        )
    })?;
    if !valid_slug(&req.slug) {
        return Err(invalid(
            "slug",
            "WEB_SLUG_INVALID",
            Some("FR-WEB-01"),
            "Slug hanya huruf kecil, angka, dan tanda hubung (maks 60).",
            &req.slug,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_website.cms_websites
            (id, scope_type, scope_id, name, slug, custom_domain, theme)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (slug) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(req.slug.trim())
    .bind(non_empty(req.custom_domain.as_deref()))
    .bind(req.theme.unwrap_or_else(|| json!({})))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WEB_SLUG_DUPLICATE",
            Some("FR-WEB-01"),
            "Slug website sudah dipakai lembaga lain.",
        ));
    }
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_website_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<WebsiteRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "LIVE"],
        "status",
        "WEB_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if status == "LIVE" {
        let published: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_website.cms_pages
             WHERE website_id = $1 AND scope_type = $2 AND scope_id = $3
               AND status = 'PUBLISHED' LIMIT 1",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
        if published.is_none() {
            return Err(AppError::conflict(
                "WEB_NO_PUBLISHED_PAGE",
                Some("FR-WEB-01"),
                "Terbitkan minimal satu halaman sebelum website LIVE.",
            ));
        }
    }
    let updated = sqlx::query(
        "UPDATE m_website.cms_websites SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_website());
    }
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn not_found_website() -> AppError {
    AppError::not_found(
        "WEB_WEBSITE_NOT_FOUND",
        "Website tidak ditemukan pada ruang kerja ini.",
    )
}

#[derive(Debug, Deserialize)]
pub struct DomainRequest {
    pub custom_domain: String,
    pub ssl_status: Option<String>,
}

fn normalize_hostname(raw: &str) -> Option<String> {
    let bare = raw
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()?
        .split(':')
        .next()?
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if bare.is_empty()
        || bare.len() > 160
        || !bare.contains('.')
        || bare.parse::<std::net::IpAddr>().is_ok()
    {
        return None;
    }
    let labels_ok = bare.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    });
    labels_ok.then_some(bare)
}

fn site_dns_token(state: &AppState, website_id: Uuid) -> String {
    edutren_core::storage_bridge::site_dns_token(&state.config.jwt_access_secret, website_id)
}

fn server_target_host(state: &AppState) -> String {
    state
        .config
        .public_app_url
        .as_deref()
        .and_then(|raw| {
            raw.trim()
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .map(|host| host.split(':').next().unwrap_or(host))
                .filter(|host| !host.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "IP-SERVER-ANDA".to_string())
}

#[derive(Debug, Serialize)]
pub struct DnsRecordHint {
    pub record_type: String,
    pub host: String,
    pub value: String,
    pub purpose: String,
}

#[derive(Debug, Serialize)]
pub struct WebsiteDnsDto {
    pub website_id: Uuid,
    pub slug: String,
    pub custom_domain: Option<String>,
    pub ssl_status: String,
    pub verify_token: String,
    pub target_host: String,
    pub preview_path: String,
    pub records: Vec<DnsRecordHint>,
}

fn build_dns_dto(state: &AppState, row: &WebsiteRow) -> WebsiteDnsDto {
    let token = site_dns_token(state, row.id);
    let target = server_target_host(state);
    let is_ip = target.parse::<std::net::IpAddr>().is_ok();
    let mut records = Vec::new();
    if let Some(domain) = row.custom_domain.as_deref() {
        records.push(DnsRecordHint {
            record_type: if is_ip { "A" } else { "CNAME" }.to_string(),
            host: domain.to_string(),
            value: target.clone(),
            purpose: "Arahkan domain ke server Edutren ini".to_string(),
        });
        records.push(DnsRecordHint {
            record_type: "TXT".to_string(),
            host: format!("_edutren-verify.{domain}"),
            value: token.clone(),
            purpose: "Verifikasi kepemilikan domain sebelum SSL aktif".to_string(),
        });
    }
    WebsiteDnsDto {
        website_id: row.id,
        slug: row.slug.clone(),
        custom_domain: row.custom_domain.clone(),
        ssl_status: row.ssl_status.clone(),
        verify_token: token,
        target_host: target,
        preview_path: format!("/sites/{}", row.slug),
        records,
    }
}

pub async fn get_website_dns(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<WebsiteDnsDto>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(not_found_website)?;
    Ok(Json(ApiResponse::new(build_dns_dto(&state, &row))))
}

pub async fn clear_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<WebsiteRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_website.cms_websites SET custom_domain = NULL, ssl_status = 'PENDING'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(not_found_website());
    }
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Serialize)]
pub struct VerifyDomainResponse {
    pub verified: bool,
    pub ssl_status: String,
    pub message: String,
    pub dns: WebsiteDnsDto,
}

pub async fn verify_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<VerifyDomainResponse>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let mut row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(not_found_website)?;
    let Some(domain) = row.custom_domain.clone() else {
        return Err(AppError::bad_request(
            "WEB_DOMAIN_MISSING",
            "Tambahkan domain kustom terlebih dahulu sebelum verifikasi DNS.",
        ));
    };
    let token = site_dns_token(&state, row.id);
    let verified = edutren_core::domains::dns_verified(&domain, &token).await;
    let ssl_status = if verified { "ACTIVE" } else { "FAILED" };
    sqlx::query(
        "UPDATE m_website.cms_websites SET ssl_status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(ssl_status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    row.ssl_status = ssl_status.to_string();
    let message = if verified {
        format!("DNS domain {domain} terverifikasi dan siap melayani situs.")
    } else {
        format!(
            "Record TXT _edutren-verify.{domain} belum terdeteksi. Pastikan record sudah disimpan dan tunggu propagasi DNS."
        )
    };
    Ok(Json(ApiResponse::new(VerifyDomainResponse {
        verified,
        ssl_status: ssl_status.to_string(),
        message,
        dns: build_dns_dto(&state, &row),
    })))
}

pub async fn set_domain(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DomainRequest>,
) -> Result<Json<ApiResponse<WebsiteRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let domain = normalize_hostname(&req.custom_domain).ok_or_else(|| {
        invalid(
            "custom_domain",
            "WEB_DOMAIN_INVALID",
            Some("FR-WEB-01"),
            "Domain tidak valid. Masukkan nama host seperti sekolah.sch.id atau www.sekolah.sch.id.",
            &req.custom_domain,
        )
    })?;
    let ssl = match req.ssl_status.as_deref() {
        Some(value) => allowed(
            value,
            &["PENDING", "ACTIVE", "FAILED"],
            "ssl_status",
            "WEB_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
        None => "PENDING",
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_website.cms_websites SET custom_domain = $1, ssl_status = $2
         WHERE id = $3 AND scope_type = $4 AND scope_id = $5",
    )
    .bind(&domain)
    .bind(ssl)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await;
    let updated = match updated {
        Ok(done) => done,
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => {
            return Err(AppError::conflict(
                "WEB_DOMAIN_DUPLICATE",
                Some("FR-WEB-01"),
                "Domain sudah dipakai website lain.",
            ));
        }
        Err(err) => return Err(err.into()),
    };
    if updated.rows_affected() == 0 {
        return Err(not_found_website());
    }
    let sql = format!(
        "SELECT {WEBSITE_COLUMNS} FROM m_website.cms_websites WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, WebsiteRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreatePageRequest {
    pub slug: String,
    pub title: String,
    pub seo: Option<Value>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PageRow {
    pub id: Uuid,
    pub website_id: Uuid,
    pub slug: String,
    pub title: String,
    pub seo: Value,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const PAGE_COLUMNS: &str = "id, website_id, slug, title, seo, status, published_at, created_at";

pub async fn list_pages(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(website_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PageRow>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {PAGE_COLUMNS} FROM m_website.cms_pages
         WHERE website_id = $1 AND scope_type = $2 AND scope_id = $3
         AND ($4::uuid IS NULL OR (title, id) > (SELECT title, id FROM m_website.cms_pages WHERE id = $4))
        ORDER BY title, id LIMIT $5"
    );
    let rows = sqlx::query_as::<_, PageRow>(&sql)
        .bind(website_id)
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

pub async fn create_page(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(website_id): Path<Uuid>,
    Json(req): Json<CreatePageRequest>,
) -> Result<Json<ApiResponse<PageRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    if !valid_slug(&req.slug) {
        return Err(invalid(
            "slug",
            "WEB_SLUG_INVALID",
            Some("FR-WEB-01"),
            "Slug hanya huruf kecil, angka, dan tanda hubung (maks 60).",
            &req.slug,
        ));
    }
    let title = clean_text(&req.title, 200).ok_or_else(|| {
        invalid(
            "title",
            "WEB_TITLE_INVALID",
            Some("FR-WEB-01"),
            "Judul halaman wajib diisi, maksimal 200 karakter.",
            &req.title,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_website.cms_websites",
        website_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_website());
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_website.cms_pages (id, scope_type, scope_id, website_id, slug, title, seo)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (website_id, slug) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(website_id)
    .bind(req.slug.trim())
    .bind(&title)
    .bind(req.seo.unwrap_or_else(|| json!({})))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WEB_PAGE_DUPLICATE",
            Some("FR-WEB-01"),
            "Slug halaman sudah dipakai pada website ini.",
        ));
    }
    let sql = format!(
        "SELECT {PAGE_COLUMNS} FROM m_website.cms_pages WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PageRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_page_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<PageRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "PUBLISHED"],
        "status",
        "WEB_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_website.cms_pages
         SET status = $1, published_at = CASE WHEN $1 = 'PUBLISHED' THEN COALESCE(published_at, NOW()) END
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WEB_PAGE_NOT_FOUND",
            "Halaman tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {PAGE_COLUMNS} FROM m_website.cms_pages WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PageRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateBlockRequest {
    pub block_type: String,
    pub content: Option<Value>,
    pub position: Option<i16>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BlockRow {
    pub id: Uuid,
    pub page_id: Uuid,
    pub block_type: String,
    pub content: Value,
    pub position: i16,
    pub created_at: DateTime<Utc>,
}

pub async fn list_blocks(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(page_id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BlockRow>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT id, page_id, block_type, content, position, created_at
        FROM m_website.cms_page_blocks
        WHERE page_id = $1 AND scope_type = $2 AND scope_id = $3
          AND ($4::uuid IS NULL OR (position, created_at, id) > (
              SELECT position, created_at, id FROM m_website.cms_page_blocks WHERE id = $4))
        ORDER BY position, created_at, id LIMIT $5
        "#,
    )
    .bind(page_id)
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

pub async fn create_block(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(page_id): Path<Uuid>,
    Json(req): Json<CreateBlockRequest>,
) -> Result<Json<ApiResponse<BlockRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let block_type = clean_text(&req.block_type, 40).ok_or_else(|| {
        invalid(
            "block_type",
            "WEB_BLOCK_INVALID",
            Some("FR-WEB-01"),
            "Tipe blok wajib diisi, maksimal 40 karakter.",
            &req.block_type,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_website.cms_pages",
        page_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "WEB_PAGE_NOT_FOUND",
            "Halaman tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_website.cms_page_blocks (id, scope_type, scope_id, page_id, block_type, content, position)
        VALUES (
            $1, $2, $3, $4, $5, $6,
            COALESCE($7, (SELECT COALESCE(MAX(position), 0) + 1 FROM m_website.cms_page_blocks WHERE page_id = $4))
        )
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page_id)
    .bind(&block_type)
    .bind(req.content.unwrap_or_else(|| json!({})))
    .bind(req.position)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT id, page_id, block_type, content, position, created_at
        FROM m_website.cms_page_blocks WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct UpdateBlockRequest {
    #[serde(default)]
    pub block_type: Option<String>,
    #[serde(default)]
    pub content: Option<Value>,
    #[serde(default)]
    pub position: Option<i16>,
}

#[derive(Debug, Deserialize)]
pub struct ReorderBlocksRequest {
    pub block_ids: Vec<Uuid>,
}

pub async fn update_block(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((page_id, block_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateBlockRequest>,
) -> Result<Json<ApiResponse<BlockRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let block_type = match req.block_type.as_deref() {
        Some(raw) => Some(clean_text(raw, 40).ok_or_else(|| {
            invalid(
                "block_type",
                "WEB_BLOCK_INVALID",
                Some("FR-WEB-01"),
                "Tipe blok wajib diisi, maksimal 40 karakter.",
                raw,
            )
        })?),
        None => None,
    };
    let updated = sqlx::query(
        r#"
        UPDATE m_website.cms_page_blocks
        SET block_type = COALESCE($1, block_type),
            content = COALESCE($2, content),
            position = COALESCE($3, position)
        WHERE id = $4 AND page_id = $5 AND scope_type = $6 AND scope_id = $7
        "#,
    )
    .bind(block_type)
    .bind(req.content)
    .bind(req.position)
    .bind(block_id)
    .bind(page_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WEB_BLOCK_NOT_FOUND",
            "Blok halaman tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let row = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT id, page_id, block_type, content, position, created_at
        FROM m_website.cms_page_blocks
        WHERE id = $1 AND page_id = $2 AND scope_type = $3 AND scope_id = $4
        "#,
    )
    .bind(block_id)
    .bind(page_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn delete_block(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((page_id, block_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let deleted = sqlx::query(
        "DELETE FROM m_website.cms_page_blocks
         WHERE id = $1 AND page_id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(block_id)
    .bind(page_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WEB_BLOCK_NOT_FOUND",
            "Blok halaman tidak ditemukan pada ruang kerja ini.",
        ));
    }
    Ok(Json(ApiResponse::new(json!({ "deleted": block_id }))))
}

pub async fn reorder_blocks(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(page_id): Path<Uuid>,
    Json(req): Json<ReorderBlocksRequest>,
) -> Result<Json<ApiResponse<Vec<BlockRow>>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    if req.block_ids.is_empty() || req.block_ids.len() > 200 {
        return Err(AppError::bad_request(
            "WEB_BLOCK_REORDER_INVALID",
            "Daftar urutan blok harus berisi 1 sampai 200 ID blok.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_website.cms_pages",
        page_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "WEB_PAGE_NOT_FOUND",
            "Halaman tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let mut tx =
        edutren_core::db::begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id)
            .await?;
    for (idx, block_id) in req.block_ids.iter().enumerate() {
        let pos = i16::try_from(idx + 1).unwrap_or(i16::MAX);
        sqlx::query(
            "UPDATE m_website.cms_page_blocks
             SET position = $1
             WHERE id = $2 AND page_id = $3 AND scope_type = $4 AND scope_id = $5",
        )
        .bind(pos)
        .bind(block_id)
        .bind(page_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    }
    let rows = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT id, page_id, block_type, content, position, created_at
        FROM m_website.cms_page_blocks
        WHERE page_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY position, created_at, id
        LIMIT 200
        "#,
    )
    .bind(page_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub website_id: Uuid,
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CategoryRow {
    pub id: Uuid,
    pub website_id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct BlogQuery {
    pub website_id: Option<Uuid>,
}

pub async fn list_categories(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<BlogQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CategoryRow>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, CategoryRow>(
        r#"
        SELECT id, website_id, name, slug, created_at
        FROM m_blog.cms_blog_categories
        WHERE scope_type = $1 AND scope_id = $2
          AND ($3::uuid IS NULL OR website_id = $3)
        AND ($4::uuid IS NULL OR (name, id) > (SELECT name, id FROM m_blog.cms_blog_categories WHERE id = $4))
        ORDER BY name, id LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(query.website_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCategoryRequest>,
) -> Result<Json<ApiResponse<CategoryRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let name = clean_text(&req.name, 80).ok_or_else(|| {
        invalid(
            "name",
            "WEB_NAME_INVALID",
            Some("FR-WEB-01"),
            "Nama kategori wajib diisi, maksimal 80 karakter.",
            &req.name,
        )
    })?;
    if !valid_slug(&req.slug) {
        return Err(invalid(
            "slug",
            "WEB_SLUG_INVALID",
            Some("FR-WEB-01"),
            "Slug hanya huruf kecil, angka, dan tanda hubung (maks 60).",
            &req.slug,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_website.cms_websites",
        req.website_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_website());
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_blog.cms_blog_categories (id, scope_type, scope_id, website_id, name, slug)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (website_id, slug) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.website_id)
    .bind(&name)
    .bind(req.slug.trim())
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WEB_CATEGORY_DUPLICATE",
            Some("FR-WEB-02"),
            "Slug kategori sudah dipakai pada website ini.",
        ));
    }
    let row = sqlx::query_as::<_, CategoryRow>(
        r#"
        SELECT id, website_id, name, slug, created_at
        FROM m_blog.cms_blog_categories WHERE id = $1 AND scope_type = $2 AND scope_id = $3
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
pub struct CreatePostRequest {
    pub website_id: Uuid,
    pub category_id: Option<Uuid>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PostRow {
    pub id: Uuid,
    pub website_id: Uuid,
    pub category_id: Option<Uuid>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub status: String,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const POST_COLUMNS: &str =
    "id, website_id, category_id, title, slug, excerpt, body, status, published_at, created_at";

#[derive(Debug, Deserialize)]
pub struct PostQuery {
    pub website_id: Option<Uuid>,
    pub status: Option<String>,
}

pub async fn list_posts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<PostQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PostRow>>, AppError> {
    require_read_permission(&auth, &[Permission::ContentPublish])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status = match query.status.as_deref() {
        Some(value) => Some(allowed(
            value,
            &["DRAFT", "PUBLISHED", "ARCHIVED"],
            "status",
            "WEB_VALUE_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?),
        None => None,
    };
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {POST_COLUMNS} FROM m_blog.cms_blog_posts
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR website_id = $3)
           AND ($4::text IS NULL OR status = $4)
         AND ($5::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_blog.cms_blog_posts WHERE id = $5))
        ORDER BY created_at DESC, id DESC LIMIT $6"
    );
    let rows = sqlx::query_as::<_, PostRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.website_id)
        .bind(status)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_post(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePostRequest>,
) -> Result<Json<ApiResponse<PostRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let title = clean_text(&req.title, 200).ok_or_else(|| {
        invalid(
            "title",
            "WEB_TITLE_INVALID",
            Some("FR-WEB-01"),
            "Judul artikel wajib diisi, maksimal 200 karakter.",
            &req.title,
        )
    })?;
    if !valid_slug(&req.slug) {
        return Err(invalid(
            "slug",
            "WEB_SLUG_INVALID",
            Some("FR-WEB-01"),
            "Slug hanya huruf kecil, angka, dan tanda hubung (maks 60).",
            &req.slug,
        ));
    }
    let body = clean_text(&req.body, 100_000).ok_or_else(|| {
        invalid(
            "body",
            "WEB_BODY_INVALID",
            Some("FR-WEB-01"),
            "Isi artikel wajib diisi.",
            &req.body,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_website.cms_websites",
        req.website_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(not_found_website());
    }
    if let Some(category_id) = req.category_id
        && !in_scope(
            &state.pool,
            "m_blog.cms_blog_categories",
            category_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "WEB_CATEGORY_NOT_FOUND",
            "Kategori tidak ditemukan pada ruang kerja ini.",
        ));
    }
    ensure_matches(
        &state.pool,
        "m_blog.cms_blog_categories",
        "category_id",
        req.category_id,
        "website_id",
        Some(req.website_id),
    )
    .await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_blog.cms_blog_posts
            (id, scope_type, scope_id, website_id, category_id, title, slug, excerpt, body)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (website_id, slug) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.website_id)
    .bind(req.category_id)
    .bind(&title)
    .bind(req.slug.trim())
    .bind(non_empty(req.excerpt.as_deref()))
    .bind(&body)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WEB_POST_DUPLICATE",
            Some("FR-WEB-02"),
            "Slug artikel sudah dipakai pada website ini.",
        ));
    }
    let sql = format!(
        "SELECT {POST_COLUMNS} FROM m_blog.cms_blog_posts WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PostRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_post_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<PostRow>>, AppError> {
    require_permission(&auth, Permission::ContentPublish)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "PUBLISHED", "ARCHIVED"],
        "status",
        "WEB_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_blog.cms_blog_posts
         SET status = $1, published_at = CASE WHEN $1 = 'PUBLISHED' THEN COALESCE(published_at, NOW()) END
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WEB_POST_NOT_FOUND",
            "Artikel tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {POST_COLUMNS} FROM m_blog.cms_blog_posts WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, PostRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Serialize, FromRow)]
pub struct PublicPage {
    pub slug: String,
    pub title: String,
    pub seo: Value,
    pub blocks: Value,
}

#[derive(Debug, Serialize, FromRow)]
struct PublicWebsiteRow {
    id: Uuid,
    name: String,
    slug: String,
    theme: Value,
}

#[derive(Debug, Deserialize)]
pub struct HostQuery {
    pub host: String,
}

/// Institution site for the public page Host (Phase 4): the LIVE site of the workspace
/// that owns the Host, preferring the one whose `custom_domain` matches the Host. 404 when
/// the Host is not bound or the `website` module is not active in its workspace.
pub async fn public_website_for_host(
    State(state): State<AppState>,
    Query(query): Query<HostQuery>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let host = query.host.trim().to_ascii_lowercase();
    let tenant = edutren_core::public_site::tenant_for_host(
        &state,
        &host,
        edutren_shared::ModuleCode::Website,
    )
    .await?;
    let (slug, name): (String, String) = sqlx::query_as(
        "SELECT slug, name FROM m_website.cms_websites
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'LIVE'
         ORDER BY (custom_domain = $3) DESC NULLS LAST, created_at
         LIMIT 1",
    )
    .bind(tenant.scope_type.as_str())
    .bind(tenant.scope_id)
    .bind(&host)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(not_found_website)?;
    Ok(Json(ApiResponse::new(
        json!({ "slug": slug, "name": name }),
    )))
}

pub async fn public_website(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let website = sqlx::query_as::<_, PublicWebsiteRow>(
        "SELECT id, name, slug, theme FROM m_website.cms_websites
         WHERE slug = $1 AND status = 'LIVE' LIMIT 1",
    )
    .bind(slug.trim())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(not_found_website)?;
    let pages = sqlx::query_as::<_, PublicPage>(
        r#"
        SELECT p.slug, p.title, p.seo,
               COALESCE(
                   jsonb_agg(
                       jsonb_build_object(
                           'block_type', b.block_type,
                           'content', b.content,
                           'position', b.position
                       ) ORDER BY b.position
                   ) FILTER (WHERE b.id IS NOT NULL),
                   '[]'::jsonb
               ) AS blocks
        FROM m_website.cms_pages p
        LEFT JOIN m_website.cms_page_blocks b ON b.page_id = p.id
        WHERE p.website_id = $1 AND p.status = 'PUBLISHED'
        GROUP BY p.id
        ORDER BY p.title
        "#,
    )
    .bind(website.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(json!({
        "name": website.name,
        "slug": website.slug,
        "theme": website.theme,
        "pages": pages,
    }))))
}

#[derive(Debug, Serialize, FromRow)]
pub struct PublicPost {
    pub slug: String,
    pub title: String,
    pub excerpt: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
}

pub async fn public_posts(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ApiResponse<Vec<PublicPost>>>, AppError> {
    let rows = sqlx::query_as::<_, PublicPost>(
        r#"
        SELECT p.slug, p.title, p.excerpt, p.published_at
        FROM m_blog.cms_blog_posts p
        JOIN m_website.cms_websites w ON w.id = p.website_id
        WHERE w.slug = $1 AND w.status = 'LIVE' AND p.status = 'PUBLISHED'
        ORDER BY p.published_at DESC NULLS LAST LIMIT 50
        "#,
    )
    .bind(slug.trim())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Serialize, FromRow)]
pub struct PublicPostDetail {
    pub slug: String,
    pub title: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub published_at: Option<DateTime<Utc>>,
}

pub async fn public_post(
    State(state): State<AppState>,
    Path((slug, post_slug)): Path<(String, String)>,
) -> Result<Json<ApiResponse<PublicPostDetail>>, AppError> {
    let row = sqlx::query_as::<_, PublicPostDetail>(
        r#"
        SELECT p.slug, p.title, p.excerpt, p.body, p.published_at
        FROM m_blog.cms_blog_posts p
        JOIN m_website.cms_websites w ON w.id = p.website_id
        WHERE w.slug = $1 AND w.status = 'LIVE'
          AND p.slug = $2 AND p.status = 'PUBLISHED'
        LIMIT 1
        "#,
    )
    .bind(slug.trim())
    .bind(post_slug.trim())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "WEB_POST_NOT_FOUND",
            "Artikel tidak ditemukan atau belum terbit.",
        )
    })?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_slugs() {
        assert!(valid_slug("profil-sekolah"));
        assert!(valid_slug("2026"));
        assert!(!valid_slug("Profil Sekolah"));
        assert!(!valid_slug("profil_sekolah"));
        assert!(!valid_slug(""));
    }

    #[test]
    fn trims_optional_text() {
        assert_eq!(non_empty(Some("  ")), None);
        assert_eq!(non_empty(Some(" x ")), Some("x".to_string()));
        assert_eq!(non_empty(None), None);
    }
}

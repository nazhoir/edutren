//! Alumni & Tracer Study: alumni directory, career news, and job openings,
//! events, and news for alumni.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing, StatusRequest};

const ALUMNI: Listing = Listing {
    table: "m_alumni.alm_alumni",
    search: Some("full_name"),
    has_status: true,
    parent: None,
};
const POSTS: Listing = Listing {
    table: "m_alumni.alm_posts",
    search: Some("title"),
    has_status: true,
    parent: None,
};

pub const CAREER_STATUSES: &[&str] = &[
    "UNKNOWN",
    "STUDYING",
    "WORKING",
    "ENTREPRENEUR",
    "NOT_WORKING",
];

#[derive(Debug, Deserialize)]
pub struct AlumniRequest {
    pub full_name: Option<String>,
    pub graduation_year: i32,
    pub person_id: Option<Uuid>,
    pub last_level: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub occupation: Option<String>,
    pub employer: Option<String>,
    pub city: Option<String>,
    pub career_status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AlumniPostRequest {
    pub kind: String,
    pub title: String,
    pub body: Option<String>,
    pub location: Option<String>,
    pub starts_at: Option<chrono::DateTime<chrono::Utc>>,
    pub closes_on: Option<chrono::NaiveDate>,
    pub contact: Option<String>,
}

pub async fn list_alumni(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(common::page(&state, &auth, &ALUMNI, &query).await?))
}

pub async fn create_alumni(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AlumniRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if !(1900..=2200).contains(&req.graduation_year) {
        return Err(AppError::bad_request(
            "INVALID_GRADUATION_YEAR",
            "Tahun lulus tidak valid.",
        ));
    }
    let career = common::optional(&req.career_status).unwrap_or("UNKNOWN");
    if !CAREER_STATUSES.contains(&career) {
        return Err(AppError::bad_request(
            "INVALID_CAREER_STATUS",
            "Status karier tidak dikenal.",
        ));
    }
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    ensure_reference(&mut *tx, "persons", "person_id", &auth, req.person_id).await?;
    let full_name = common::person_name(
        &mut tx,
        &req.full_name,
        req.person_id,
        "ALUMNI_NAME_REQUIRED",
        "Nama alumni wajib diisi atau pilih dari data.",
    )
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_alumni.alm_alumni
            (id, scope_type, scope_id, person_id, full_name, graduation_year, last_level,
             phone, email, occupation, employer, city, career_status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.person_id)
    .bind(full_name)
    .bind(req.graduation_year)
    .bind(common::optional(&req.last_level))
    .bind(common::optional(&req.phone))
    .bind(common::optional(&req.email))
    .bind(common::optional(&req.occupation))
    .bind(common::optional(&req.employer))
    .bind(common::optional(&req.city))
    .bind(career)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, ALUMNI.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Tracer study summary: alumni count per career status and per graduation year.
pub async fn alumni_summary(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let by_career: Value = sqlx::query_scalar(
        r#"
        SELECT COALESCE(jsonb_object_agg(career_status, total), '{}'::jsonb)
        FROM (SELECT career_status, COUNT(*) AS total FROM m_alumni.alm_alumni
              WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
              GROUP BY career_status) s
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    let by_year: Value = sqlx::query_scalar(
        r#"
        SELECT COALESCE(jsonb_agg(jsonb_build_object('graduation_year', graduation_year, 'total', total)
                                  ORDER BY graduation_year DESC), '[]'::jsonb)
        FROM (SELECT graduation_year, COUNT(*) AS total FROM m_alumni.alm_alumni
              WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE'
              GROUP BY graduation_year) s
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "by_career_status": by_career, "by_graduation_year": by_year }),
    )))
}

pub async fn list_alumni_posts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    Ok(Json(common::page(&state, &auth, &POSTS, &query).await?))
}

pub async fn create_alumni_post(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AlumniPostRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let kind = req.kind.trim();
    if !["JOB", "EVENT", "NEWS"].contains(&kind) {
        return Err(AppError::bad_request(
            "INVALID_POST_KIND",
            "Jenis kiriman harus lowongan, acara, atau kabar.",
        ));
    }
    let title = common::required(&req.title, "POST_TITLE_REQUIRED", "Judul wajib diisi.")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        r#"
        INSERT INTO m_alumni.alm_posts
            (id, scope_type, scope_id, kind, title, body, location, starts_at, closes_on, contact)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(kind)
    .bind(title)
    .bind(common::optional(&req.body))
    .bind(common::optional(&req.location))
    .bind(req.starts_at)
    .bind(req.closes_on)
    .bind(common::optional(&req.contact))
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, POSTS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn set_alumni_post_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let row = common::set_status(
        &mut tx,
        POSTS.table,
        id,
        scope_type,
        scope_id,
        req.status.trim(),
        &["DRAFT", "PUBLISHED", "CLOSED"],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

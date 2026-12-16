// Portal jurnal (FR-PT-03): jurnal, terbitan, naskah, dan peer review
// double-blind (paket review menyembunyikan identitas penulis).
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use postren_core::permissions::{Permission, require_permission, require_read_permission};
use postren_core::{middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, FieldError};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/journals", get(list_journals).post(create_journal))
        .route("/journals/{id}/issues", get(list_issues).post(create_issue))
        .route(
            "/submissions",
            get(list_submissions).post(create_submission),
        )
        .route("/submissions/{id}/status", post(set_submission_status))
        .route("/submissions/{id}/review-package", get(review_package))
        .route(
            "/submissions/{id}/reviews",
            get(list_reviews).post(create_review),
        )
        .route(
            "/submissions/{id}/reviews/{review_id}/complete",
            post(complete_review),
        )
}

fn invalid(field: &'static str, code: &'static str, message: &'static str, raw: &str) -> AppError {
    AppError::validation(
        code,
        Some("FR-PT-03"),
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
        .ok_or_else(|| {
            invalid(
                field,
                "JOURNAL_VALUE_INVALID",
                "Nilai tidak dikenal.",
                value,
            )
        })
}

fn parse_date(value: &str, field: &'static str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").map_err(|_| {
        invalid(
            field,
            "JOURNAL_DATE_INVALID",
            "Tanggal harus berformat YYYY-MM-DD.",
            value,
        )
    })
}

async fn in_scope(
    state: &AppState,
    table: &str,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<bool, AppError> {
    // table names are internal constants, never user input.
    let sql = format!("SELECT 1 FROM {table} WHERE id = $1 AND scope_type = $2 AND scope_id = $3");
    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(scope_type)
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(found.is_some())
}

#[derive(Debug, Deserialize)]
pub struct CreateJournalRequest {
    pub name: String,
    pub issn: Option<String>,
    pub eissn: Option<String>,
    pub doi_prefix: Option<String>,
    pub ojs_url: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JournalRow {
    pub id: Uuid,
    pub name: String,
    pub issn: Option<String>,
    pub eissn: Option<String>,
    pub doi_prefix: Option<String>,
    pub ojs_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

const JOURNAL_COLUMNS: &str = "id, name, issn, eissn, doi_prefix, ojs_url, created_at";

pub async fn list_journals(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<JournalRow>>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {JOURNAL_COLUMNS} FROM m_journal.jrn_journals
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY name"
    );
    let rows = sqlx::query_as::<_, JournalRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_journal(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateJournalRequest>,
) -> Result<Json<ApiResponse<JournalRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = clean_text(&req.name, 200).ok_or_else(|| {
        invalid(
            "name",
            "JOURNAL_NAME_INVALID",
            "Nama jurnal wajib diisi, maksimal 200 karakter.",
            &req.name,
        )
    })?;
    let issn = optional_text(req.issn.as_deref());
    let eissn = optional_text(req.eissn.as_deref());
    if issn.is_none() && eissn.is_none() {
        return Err(invalid(
            "issn",
            "JOURNAL_ISSN_REQUIRED",
            "Minimal ISSN atau e-ISSN wajib diisi.",
            "",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_journal.jrn_journals
            (id, scope_type, scope_id, name, issn, eissn, doi_prefix, ojs_url)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, name) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&name)
    .bind(issn)
    .bind(eissn)
    .bind(optional_text(req.doi_prefix.as_deref()))
    .bind(optional_text(req.ojs_url.as_deref()))
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "JOURNAL_DUPLICATE",
            Some("FR-PT-03"),
            "Nama jurnal sudah ada pada ruang kerja ini.",
        ));
    }
    let sql = format!("SELECT {JOURNAL_COLUMNS} FROM m_journal.jrn_journals WHERE id = $1");
    let row = sqlx::query_as::<_, JournalRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

fn optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Deserialize)]
pub struct CreateIssueRequest {
    pub volume: i16,
    pub number: i16,
    pub year: i16,
    pub published_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct IssueRow {
    pub id: Uuid,
    pub journal_id: Uuid,
    pub volume: i16,
    pub number: i16,
    pub year: i16,
    pub published_on: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_issues(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(journal_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<IssueRow>>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, IssueRow>(
        r#"
        SELECT id, journal_id, volume, number, year, published_on, created_at
        FROM m_journal.jrn_issues
        WHERE journal_id = $1 AND scope_type = $2 AND scope_id = $3
        ORDER BY year DESC, volume DESC, number DESC LIMIT 100
        "#,
    )
    .bind(journal_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_issue(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(journal_id): Path<Uuid>,
    Json(req): Json<CreateIssueRequest>,
) -> Result<Json<ApiResponse<IssueRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    if req.volume <= 0 || req.number <= 0 || !(1900..=2200).contains(&req.year) {
        return Err(invalid(
            "volume",
            "JOURNAL_ISSUE_INVALID",
            "Volume/nomor harus positif dan tahun 1900-2200.",
            "issue",
        ));
    }
    let published_on = match req.published_on.as_deref() {
        Some(value) => Some(parse_date(value, "published_on")?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "m_journal.jrn_journals",
        journal_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "JOURNAL_NOT_FOUND",
            "Jurnal tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_journal.jrn_issues
            (id, scope_type, scope_id, journal_id, volume, number, year, published_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (journal_id, volume, number, year) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(journal_id)
    .bind(req.volume)
    .bind(req.number)
    .bind(req.year)
    .bind(published_on)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "JOURNAL_ISSUE_DUPLICATE",
            Some("FR-PT-03"),
            "Terbitan volume/nomor/tahun itu sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, IssueRow>(
        r#"
        SELECT id, journal_id, volume, number, year, published_on, created_at
        FROM m_journal.jrn_issues WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateSubmissionRequest {
    pub journal_id: Uuid,
    pub issue_id: Option<Uuid>,
    pub title: String,
    pub abstract_text: String,
    pub author_name: String,
    pub author_email: String,
    pub double_blind: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SubmissionRow {
    pub id: Uuid,
    pub journal_id: Uuid,
    pub issue_id: Option<Uuid>,
    pub title: String,
    pub abstract_text: String,
    pub author_name: String,
    pub author_email: String,
    pub double_blind: bool,
    pub status: String,
    pub submitted_at: DateTime<Utc>,
}

const SUBMISSION_COLUMNS: &str = "id, journal_id, issue_id, title, abstract AS abstract_text, author_name, author_email, double_blind, status, submitted_at";

#[derive(Debug, Deserialize)]
pub struct SubmissionQuery {
    pub journal_id: Option<Uuid>,
    pub status: Option<String>,
}

pub async fn list_submissions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<SubmissionQuery>,
) -> Result<Json<ApiResponse<Vec<SubmissionRow>>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let status = match query.status.as_deref() {
        Some(value) => Some(allowed(
            value,
            &[
                "SUBMITTED",
                "UNDER_REVIEW",
                "ACCEPTED",
                "REJECTED",
                "PUBLISHED",
            ],
            "status",
        )?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {SUBMISSION_COLUMNS} FROM m_journal.jrn_submissions
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR journal_id = $3)
           AND ($4::text IS NULL OR status = $4)
         ORDER BY submitted_at DESC LIMIT 200"
    );
    let rows = sqlx::query_as::<_, SubmissionRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(query.journal_id)
        .bind(status)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_submission(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSubmissionRequest>,
) -> Result<Json<ApiResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 300).ok_or_else(|| {
        invalid(
            "title",
            "JOURNAL_TITLE_INVALID",
            "Judul naskah wajib diisi, maksimal 300 karakter.",
            &req.title,
        )
    })?;
    let abstract_text = clean_text(&req.abstract_text, 20_000).ok_or_else(|| {
        invalid(
            "abstract_text",
            "JOURNAL_ABSTRACT_INVALID",
            "Abstrak wajib diisi.",
            &req.abstract_text,
        )
    })?;
    let author_name = clean_text(&req.author_name, 200).ok_or_else(|| {
        invalid(
            "author_name",
            "JOURNAL_AUTHOR_INVALID",
            "Nama penulis wajib diisi.",
            &req.author_name,
        )
    })?;
    let author_email = clean_text(&req.author_email, 200).ok_or_else(|| {
        invalid(
            "author_email",
            "JOURNAL_EMAIL_INVALID",
            "Email penulis wajib diisi.",
            &req.author_email,
        )
    })?;
    if !author_email.contains('@') {
        return Err(invalid(
            "author_email",
            "JOURNAL_EMAIL_INVALID",
            "Email penulis tidak valid.",
            &author_email,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "m_journal.jrn_journals",
        req.journal_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "JOURNAL_NOT_FOUND",
            "Jurnal tidak ditemukan pada ruang kerja ini.",
        ));
    }
    if let Some(issue_id) = req.issue_id
        && !in_scope(
            &state,
            "m_journal.jrn_issues",
            issue_id,
            scope_type.as_str(),
            scope_id,
        )
        .await?
    {
        return Err(AppError::not_found(
            "JOURNAL_ISSUE_NOT_FOUND",
            "Terbitan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_journal.jrn_submissions
            (id, scope_type, scope_id, journal_id, issue_id, title, abstract,
             author_name, author_email, double_blind)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.journal_id)
    .bind(req.issue_id)
    .bind(&title)
    .bind(&abstract_text)
    .bind(&author_name)
    .bind(&author_email)
    .bind(req.double_blind.unwrap_or(true))
    .execute(&state.pool)
    .await?;
    let sql = format!("SELECT {SUBMISSION_COLUMNS} FROM m_journal.jrn_submissions WHERE id = $1");
    let row = sqlx::query_as::<_, SubmissionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_submission_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<SubmissionRow>>, AppError> {
    require_permission(&auth, Permission::Approve)?;
    let status = allowed(
        &req.status,
        &[
            "SUBMITTED",
            "UNDER_REVIEW",
            "ACCEPTED",
            "REJECTED",
            "PUBLISHED",
        ],
        "status",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if status == "PUBLISHED" {
        let issue: Option<Uuid> = sqlx::query_scalar(
            "SELECT issue_id FROM m_journal.jrn_submissions
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?
        .flatten();
        if issue.is_none() {
            return Err(AppError::conflict(
                "JOURNAL_ISSUE_REQUIRED",
                Some("FR-PT-03"),
                "Naskah harus ditempatkan pada terbitan sebelum PUBLISHED.",
            ));
        }
    }
    let updated = sqlx::query(
        "UPDATE m_journal.jrn_submissions SET status = $1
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
            "JOURNAL_SUBMISSION_NOT_FOUND",
            "Naskah tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!("SELECT {SUBMISSION_COLUMNS} FROM m_journal.jrn_submissions WHERE id = $1");
    let row = sqlx::query_as::<_, SubmissionRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Serialize)]
pub struct ReviewPackage {
    pub submission_id: Uuid,
    pub title: String,
    pub abstract_text: String,
    pub author: Option<String>,
}

pub async fn review_package(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReviewPackage>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT title, abstract, author_name, double_blind FROM m_journal.jrn_submissions
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (title, abstract_text, author_name, double_blind) = row.ok_or_else(|| {
        AppError::not_found(
            "JOURNAL_SUBMISSION_NOT_FOUND",
            "Naskah tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    Ok(Json(ApiResponse::new(ReviewPackage {
        submission_id: id,
        title,
        abstract_text,
        author: (!double_blind).then_some(author_name),
    })))
}

#[derive(Debug, Deserialize)]
pub struct CreateReviewRequest {
    pub reviewer_ref: String,
    pub due_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ReviewRow {
    pub id: Uuid,
    pub submission_id: Uuid,
    pub reviewer_ref: String,
    pub recommendation: Option<String>,
    pub comments: Option<String>,
    pub due_on: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const REVIEW_COLUMNS: &str =
    "id, submission_id, reviewer_ref, recommendation, comments, due_on, completed_at, created_at";

pub async fn list_reviews(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(submission_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ReviewRow>>>, AppError> {
    require_read_permission(
        &auth,
        &[Permission::AcademicRead, Permission::ContentPublish],
    )?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {REVIEW_COLUMNS} FROM m_journal.jrn_peer_reviews
         WHERE submission_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY created_at LIMIT 50"
    );
    let rows = sqlx::query_as::<_, ReviewRow>(&sql)
        .bind(submission_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_review(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(submission_id): Path<Uuid>,
    Json(req): Json<CreateReviewRequest>,
) -> Result<Json<ApiResponse<ReviewRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let reviewer_ref = clean_text(&req.reviewer_ref, 80).ok_or_else(|| {
        invalid(
            "reviewer_ref",
            "JOURNAL_REVIEWER_INVALID",
            "Reviewer wajib diisi, maksimal 80 karakter.",
            &req.reviewer_ref,
        )
    })?;
    let due_on = match req.due_on.as_deref() {
        Some(value) => Some(parse_date(value, "due_on")?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state,
        "m_journal.jrn_submissions",
        submission_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "JOURNAL_SUBMISSION_NOT_FOUND",
            "Naskah tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_journal.jrn_peer_reviews
            (id, scope_type, scope_id, submission_id, reviewer_ref, due_on)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (submission_id, reviewer_ref) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(submission_id)
    .bind(&reviewer_ref)
    .bind(due_on)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "JOURNAL_REVIEWER_DUPLICATE",
            Some("FR-PT-03"),
            "Reviewer itu sudah ditugaskan pada naskah ini.",
        ));
    }
    let sql = format!("SELECT {REVIEW_COLUMNS} FROM m_journal.jrn_peer_reviews WHERE id = $1");
    let row = sqlx::query_as::<_, ReviewRow>(&sql)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CompleteReviewRequest {
    pub recommendation: String,
    pub comments: Option<String>,
}

pub async fn complete_review(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((submission_id, review_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CompleteReviewRequest>,
) -> Result<Json<ApiResponse<ReviewRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let recommendation = allowed(
        &req.recommendation,
        &["ACCEPT", "MINOR_REVISION", "MAJOR_REVISION", "REJECT"],
        "recommendation",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_journal.jrn_peer_reviews
         SET recommendation = $1, comments = $2, completed_at = NOW()
         WHERE id = $3 AND submission_id = $4 AND scope_type = $5 AND scope_id = $6
           AND completed_at IS NULL",
    )
    .bind(recommendation)
    .bind(clean_text(req.comments.as_deref().unwrap_or(""), 20_000))
    .bind(review_id)
    .bind(submission_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "JOURNAL_REVIEW_NOT_PENDING",
            Some("FR-PT-03"),
            "Review tidak ditemukan atau sudah selesai.",
        ));
    }
    let sql = format!("SELECT {REVIEW_COLUMNS} FROM m_journal.jrn_peer_reviews WHERE id = $1");
    let row = sqlx::query_as::<_, ReviewRow>(&sql)
        .bind(review_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_issuer_requirements() {
        assert!(optional_text(Some(" ")).is_none());
        assert_eq!(
            optional_text(Some("1234-5678")),
            Some("1234-5678".to_string())
        );
    }

    #[test]
    fn normalizes_recommendations() {
        assert_eq!(
            allowed("accept", &["ACCEPT", "REJECT"], "recommendation").unwrap(),
            "ACCEPT"
        );
        assert!(allowed("MAYBE", &["ACCEPT", "REJECT"], "recommendation").is_err());
    }
}

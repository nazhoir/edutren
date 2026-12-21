//! E-Vote: anonymous electronic elections (voter list, ballots, sealed results).
//!
//! Formerly part of Student Affairs (`mod-student-affairs`); this module separates
//! elections into their own `m_evote` schema. The rules are still BR-VOTE-01:
//! the voter is the owner of a student-context token, one vote per voter, and the
//! ballot box does not store voter identities.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::{AuthContext, ContextScopeType},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::http_helpers::{allowed, clean_text, in_scope, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/elections", get(list_elections).post(create_election))
        .route("/elections/{id}/status", post(set_election_status))
        .route("/elections/{id}/voters", post(add_voter))
        .route("/elections/{id}/results", get(results))
}

/// Voter routes (student context). The voter identity always comes from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/elections", get(portal_elections))
        .route("/elections/{id}/ballots", post(cast_ballot))
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "EVT_TIMESTAMP_INVALID",
                Some("FR-EDU-10"),
                "Waktu harus RFC 3339, mis. 2026-09-01T08:00:00+07:00.",
                value,
            )
        })
}

fn valid_window(start: DateTime<Utc>, end: DateTime<Utc>) -> bool {
    end > start
}

async fn require_student(
    state: &AppState,
    student_id: Uuid,
    scope_type: ScopeType,
    scope_id: Uuid,
) -> Result<(), AppError> {
    if edutren_core::people::student_in_scope(&state.pool, scope_type, scope_id, student_id).await?
    {
        return Ok(());
    }
    Err(AppError::not_found(
        "EVT_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreateElectionRequest {
    pub title: String,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ElectionRow {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const ELECTION_COLUMNS: &str = "id, title, starts_at, ends_at, status, created_at";

pub async fn list_elections(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ElectionRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_evote.saf_evote_elections
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (starts_at, id) < (SELECT starts_at, id FROM m_evote.saf_evote_elections WHERE id = $3))
        ORDER BY starts_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, ElectionRow>(&sql)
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

pub async fn create_election(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateElectionRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let title = clean_text(&req.title, 120).ok_or_else(|| {
        invalid(
            "title",
            "EVT_TITLE_INVALID",
            Some("FR-EDU-10"),
            "Judul pemilihan wajib diisi, maksimal 120 karakter.",
            &req.title,
        )
    })?;
    let starts_at = parse_ts(&req.starts_at, "starts_at")?;
    let ends_at = parse_ts(&req.ends_at, "ends_at")?;
    if !valid_window(starts_at, ends_at) {
        return Err(invalid(
            "ends_at",
            "EVT_RANGE_INVALID",
            Some("FR-EDU-10"),
            "ends_at harus setelah starts_at.",
            &req.ends_at,
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_evote.saf_evote_elections
            (id, scope_type, scope_id, title, starts_at, ends_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&title)
    .bind(starts_at)
    .bind(ends_at)
    .execute(&state.pool)
    .await?;
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_evote.saf_evote_elections
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ElectionRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct ElectionStatusRequest {
    pub status: String,
}

pub async fn set_election_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ElectionStatusRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let status = allowed(
        &req.status,
        &["DRAFT", "OPEN", "CLOSED", "PUBLISHED"],
        "status",
        "EVT_VALUE_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_evote.saf_evote_elections SET status = $1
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
            "EVT_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {ELECTION_COLUMNS} FROM m_evote.saf_evote_elections
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ElectionRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct AddVoterRequest {
    pub student_id: Uuid,
}

pub async fn add_voter(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<AddVoterRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !in_scope(
        &state.pool,
        "m_evote.saf_evote_elections",
        election_id,
        scope_type.as_str(),
        scope_id,
    )
    .await?
    {
        return Err(AppError::not_found(
            "EVT_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    }
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_evote.saf_evote_voter_roll (id, scope_type, scope_id, election_id, student_id)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (election_id, student_id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(req.student_id)
    .execute(&state.pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "EVT_VOTER_DUPLICATE",
            Some("FR-EDU-10"),
            "Siswa sudah terdaftar sebagai pemilih pada pemilihan ini.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "election_id": election_id, "student_id": req.student_id }),
    )))
}

/// `student_id` is not accepted: the voter is always the token owner.
#[derive(Debug, Deserialize)]
pub struct CastBallotRequest {
    pub candidate_ref: String,
}

fn require_student_context(auth: &AuthContext) -> Result<(), AppError> {
    if auth.ctx_type == Some(ContextScopeType::Student) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "STUDENT_CONTEXT_REQUIRED",
        Some("BR-VOTE-01"),
        "Pemungutan suara hanya dari konteks siswa.",
    ))
}

/// Elections that list the caller in the voter list, with whether they have voted.
#[derive(Debug, Serialize, FromRow)]
pub struct PortalElectionRow {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub status: String,
    pub has_voted: bool,
}

pub async fn portal_elections(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<PortalElectionRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    require_student_context(&auth)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, PortalElectionRow>(
        r#"
        SELECT e.id, e.title, e.starts_at, e.ends_at, e.status, r.has_voted
        FROM m_evote.saf_evote_elections e
        JOIN m_evote.saf_evote_voter_roll r ON r.election_id = e.id
        WHERE r.student_id = $1 AND e.scope_type = $2 AND e.scope_id = $3
        AND ($4::uuid IS NULL OR (e.starts_at, e.id) < (SELECT starts_at, id FROM m_evote.saf_evote_elections WHERE id = $4))
        ORDER BY e.starts_at DESC, e.id DESC LIMIT $5
        "#,
    )
    .bind(student_id)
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

pub async fn cast_ballot(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<CastBallotRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    require_student_context(&auth)?;
    let candidate_ref = clean_text(&req.candidate_ref, 80).ok_or_else(|| {
        invalid(
            "candidate_ref",
            "EVT_CANDIDATE_INVALID",
            Some("FR-EDU-10"),
            "Kandidat wajib diisi, maksimal 80 karakter.",
            &req.candidate_ref,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let student_id = auth.current_student(&state.pool).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let election: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_evote.saf_evote_elections
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(status) = election else {
        return Err(AppError::not_found(
            "EVT_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if status != "OPEN" {
        return Err(AppError::conflict(
            "EVT_ELECTION_NOT_OPEN",
            Some("FR-EDU-10"),
            "Pemilihan belum dibuka atau sudah ditutup.",
        ));
    }
    // The voting-right marker is updated first; the ballot box stays anonymous (BR-VOTE-01).
    let marked = sqlx::query(
        "UPDATE m_evote.saf_evote_voter_roll SET has_voted = TRUE
         WHERE election_id = $1 AND student_id = $2 AND has_voted = FALSE",
    )
    .bind(election_id)
    .bind(student_id)
    .execute(&mut *tx)
    .await?;
    if marked.rows_affected() == 0 {
        return Err(AppError::conflict(
            "EVT_ALREADY_VOTED",
            Some("BR-VOTE-01"),
            "Siswa tidak terdaftar sebagai pemilih atau sudah memilih.",
        ));
    }
    // UUIDv4 (not v7) and day-precision `cast_at`: ballot ids carry no
    // time that could be correlated with the order of voter list markers.
    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO m_evote.saf_evote_ballots (id, scope_type, scope_id, election_id, candidate_ref)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(&candidate_ref)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "ballot_id": id }),
    )))
}

fn results_visible(status: &str) -> bool {
    matches!(status, "CLOSED" | "PUBLISHED")
}

#[derive(Debug, Serialize, FromRow)]
pub struct ResultRow {
    pub candidate_ref: String,
    pub votes: i64,
}

pub async fn results(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ResultRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_evote.saf_evote_elections WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(status) = status else {
        return Err(AppError::not_found(
            "EVT_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        ));
    };
    if !results_visible(&status) {
        return Err(AppError::conflict(
            "EVT_RESULTS_SEALED",
            Some("BR-VOTE-01"),
            "Hasil baru dapat dibaca setelah pemilihan ditutup.",
        ));
    }
    let rows = sqlx::query_as::<_, ResultRow>(
        r#"
        SELECT candidate_ref, count(*) AS votes
        FROM m_evote.saf_evote_ballots
        WHERE election_id = $1 AND scope_type = $2 AND scope_id = $3
        GROUP BY candidate_ref
        ORDER BY votes DESC
        "#,
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_sealed_until_closed() {
        assert!(!results_visible("DRAFT"));
        assert!(!results_visible("OPEN"));
        assert!(results_visible("CLOSED"));
        assert!(results_visible("PUBLISHED"));
    }

    #[test]
    fn ballot_body_cannot_name_a_voter() {
        let req: CastBallotRequest = serde_json::from_value(serde_json::json!({
            "student_id": "00000000-0000-0000-0000-000000000001",
            "candidate_ref": "A"
        }))
        .unwrap();
        assert_eq!(req.candidate_ref, "A");
    }

    #[test]
    fn rejects_inverted_election_window() {
        let start = parse_ts("2026-09-01T10:00:00+07:00", "starts_at").unwrap();
        let end = parse_ts("2026-09-01T08:00:00+07:00", "ends_at").unwrap();
        let same = parse_ts("2026-09-01T10:00:00+07:00", "ends_at").unwrap();
        assert!(!valid_window(start, end));
        assert!(!valid_window(start, same));
        assert!(valid_window(end, start));
    }
}

//! E-Vote: anonymous electronic elections (voter list, ballots, sealed results).
//!
//! Formerly part of Student Affairs (`mod-student-affairs`); this module separates
//! elections into their own `m_evote` schema. The rules are still BR-VOTE-01:
//! the voter is the owner of a student-context token, one vote per voter, and the
//! ballot box does not store voter identities.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use chrono::{DateTime, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    change_log::{Change, record_change},
    db::begin_tenant_tx,
    input::{optional_text, required_text},
    middleware::{AuthContext, ContextScopeType},
    people,
    refs::ensure_reference,
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::http_helpers::{allowed, clean_text, invalid};
use edutren_shared::{ApiResponse, AppError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/elections", get(list_elections).post(create_election))
        .route(
            "/elections/{id}",
            patch(update_election).delete(delete_election),
        )
        .route("/elections/{id}/status", post(set_election_status))
        .route(
            "/elections/{id}/candidates",
            get(list_candidates).post(add_candidate),
        )
        .route("/elections/{id}/voters", post(add_voters))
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

fn checked(
    req: &CreateElectionRequest,
) -> Result<(String, DateTime<Utc>, DateTime<Utc>), AppError> {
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
            "Waktu selesai harus setelah waktu mulai.",
            &req.ends_at,
        ));
    }
    Ok((title, starts_at, ends_at))
}

pub async fn create_election(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateElectionRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (title, starts_at, ends_at) = checked(&req)?;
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

fn only_while_draft(election: &Election) -> Result<(), AppError> {
    if election.status == "DRAFT" {
        return Ok(());
    }
    Err(AppError::conflict(
        "EVT_ELECTION_STARTED",
        None,
        "Pemilihan yang sudah dibuka tidak bisa diubah atau dihapus.",
    ))
}

/// Correct the name or time of an election that has not opened yet.
pub async fn update_election(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateElectionRequest>,
) -> Result<Json<ApiResponse<ElectionRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (title, starts_at, ends_at) = checked(&req)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    only_while_draft(&lock_election(&mut tx, scope_type, scope_id, id).await?)?;
    let sql = format!(
        "UPDATE m_evote.saf_evote_elections SET title = $1, starts_at = $2, ends_at = $3
         WHERE id = $4 AND scope_type = $5 AND scope_id = $6 RETURNING {ELECTION_COLUMNS}"
    );
    let row: ElectionRow = sqlx::query_as(&sql)
        .bind(title)
        .bind(starts_at)
        .bind(ends_at)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "UPDATE",
            table: "saf_evote_elections",
            id,
            before: None,
            after: serde_json::to_value(&row).ok(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Drop an election that has not opened yet, with its candidates and voter list.
pub async fn delete_election(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    only_while_draft(&lock_election(&mut tx, scope_type, scope_id, id).await?)?;
    sqlx::query("DELETE FROM m_evote.saf_evote_elections WHERE id = $1 AND scope_type = $2 AND scope_id = $3")
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "DELETE",
            table: "saf_evote_elections",
            id,
            before: None,
            after: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "id": id }))))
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
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let current = lock_election(&mut tx, scope_type, scope_id, id).await?;
    if !next_step(&current.status, status) {
        return Err(AppError::conflict(
            "EVT_STEP_INVALID",
            Some("BR-VOTE-01"),
            "Urutannya: Draf, Dibuka, Ditutup, lalu Diumumkan. Pemilihan yang sudah ditutup tidak bisa dibuka lagi.",
        ));
    }
    if status == "OPEN" {
        let (candidates, voters): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM m_evote.saf_evote_candidates WHERE election_id = $1),
                    (SELECT COUNT(*) FROM m_evote.saf_evote_voter_roll WHERE election_id = $1)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if candidates < 2 || voters == 0 {
            return Err(AppError::conflict(
                "EVT_NOT_READY",
                None,
                "Isi dulu minimal dua calon dan daftar pemilihnya sebelum pemilihan dibuka.",
            ));
        }
        if current.ends_at <= Utc::now() {
            return Err(AppError::conflict(
                "EVT_RANGE_PAST",
                None,
                "Waktu pemilihan sudah lewat. Buat pemilihan baru dengan waktu yang akan datang.",
            ));
        }
    }
    sqlx::query("UPDATE m_evote.saf_evote_elections SET status = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
        .bind(status)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .execute(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "ELECTION_STATUS_CHANGED",
            table: "saf_evote_elections",
            id,
            before: Some(serde_json::json!({ "status": current.status })),
            after: Some(serde_json::json!({ "status": status })),
        },
    )
    .await?;
    tx.commit().await?;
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

#[derive(Debug, FromRow)]
struct Election {
    status: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

async fn lock_election(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    id: Uuid,
) -> Result<Election, AppError> {
    sqlx::query_as(
        "SELECT status, starts_at, ends_at FROM m_evote.saf_evote_elections
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "EVT_ELECTION_NOT_FOUND",
            "Pemilihan tidak ditemukan pada ruang kerja ini.",
        )
    })
}

/// An election only moves forward, so nobody votes after the result could be read.
fn next_step(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("DRAFT", "OPEN") | ("OPEN", "CLOSED") | ("CLOSED", "PUBLISHED")
    )
}

#[derive(Debug, Serialize, FromRow)]
pub struct CandidateRow {
    pub id: Uuid,
    pub election_id: Uuid,
    pub position: i16,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_candidates(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<CandidateRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as(
        "SELECT id, election_id, position, name, description, created_at
         FROM m_evote.saf_evote_candidates
         WHERE election_id = $1 AND scope_type = $2 AND scope_id = $3 ORDER BY position",
    )
    .bind(election_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct AddCandidateRequest {
    pub name: String,
    pub description: Option<String>,
}

/// A candidate or pair on the ballot; its number follows the order of adding.
pub async fn add_candidate(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<AddCandidateRequest>,
) -> Result<Json<ApiResponse<CandidateRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let name = required_text(&req.name, "name", 120)?;
    let description = optional_text(req.description.as_deref(), "description", 2000)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    if lock_election(&mut tx, scope_type, scope_id, election_id)
        .await?
        .status
        != "DRAFT"
    {
        return Err(AppError::conflict(
            "EVT_ELECTION_STARTED",
            None,
            "Calon hanya bisa ditambah selama pemilihan masih draf.",
        ));
    }
    let row: CandidateRow = sqlx::query_as(
        "INSERT INTO m_evote.saf_evote_candidates
            (id, scope_type, scope_id, election_id, position, name, description)
         SELECT $1, $2, $3, $4, COALESCE(MAX(position), 0) + 1, $5, $6
         FROM m_evote.saf_evote_candidates WHERE election_id = $4
         RETURNING id, election_id, position, name, description, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(name)
    .bind(description)
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "CANDIDATE_ADDED",
            table: "saf_evote_candidates",
            id: row.id,
            before: None,
            after: Some(serde_json::json!({ "name": row.name })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Who gets the right to vote: one student, a class, or everyone.
#[derive(Debug, Deserialize)]
pub struct AddVoterRequest {
    pub student_id: Option<Uuid>,
    pub study_group_id: Option<Uuid>,
}

/// Fill the voter list. Without a student or class every active student is listed; students
/// already on the list are left alone.
pub async fn add_voters(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(election_id): Path<Uuid>,
    Json(req): Json<AddVoterRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(student_id) = req.student_id {
        require_student(&state, student_id, scope_type, scope_id).await?;
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_reference(
        &mut *tx,
        "study-groups",
        "study_group_id",
        &auth,
        req.study_group_id,
    )
    .await?;
    let election = lock_election(&mut tx, scope_type, scope_id, election_id).await?;
    if !matches!(election.status.as_str(), "DRAFT" | "OPEN") {
        return Err(AppError::conflict(
            "EVT_ELECTION_CLOSED",
            None,
            "Pemilihan sudah ditutup, daftar pemilihnya tidak bisa ditambah.",
        ));
    }
    let students = match (req.student_id, req.study_group_id) {
        (Some(student_id), _) => vec![student_id],
        (None, Some(group)) => {
            people::homeroom_student_ids(&mut *tx, scope_type, scope_id, group).await?
        }
        (None, None) => people::active_students(&mut *tx, scope_type, scope_id)
            .await?
            .into_iter()
            .map(|(id, _, _)| id)
            .collect(),
    };
    let added = sqlx::query(
        "INSERT INTO m_evote.saf_evote_voter_roll (id, scope_type, scope_id, election_id, student_id)
         SELECT gen_random_uuid(), $1, $2, $3, s FROM UNNEST($4::uuid[]) s
         ON CONFLICT (election_id, student_id) DO NOTHING",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(election_id)
    .bind(&students)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if added == 0 {
        return Err(AppError::conflict(
            "EVT_VOTER_DUPLICATE",
            Some("FR-EDU-10"),
            "Tidak ada pemilih baru: semuanya sudah ada di daftar pemilih, atau kelasnya kosong.",
        ));
    }
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "VOTERS_ADDED",
            table: "saf_evote_elections",
            id: election_id,
            before: None,
            after: Some(serde_json::json!({ "added": added })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "election_id": election_id, "added": added }),
    )))
}

/// `student_id` is not accepted: the voter is always the token owner.
#[derive(Debug, Deserialize)]
pub struct CastBallotRequest {
    /// `id` of the candidate, as the portal list gives it.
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
    /// A vote is accepted now.
    pub can_vote: bool,
    pub candidates: serde_json::Value,
    /// Votes per candidate, once the result is announced.
    pub results: Option<serde_json::Value>,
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
        SELECT e.id, e.title, e.starts_at, e.ends_at, e.status, r.has_voted,
               (e.status = 'OPEN' AND NOT r.has_voted AND NOW() BETWEEN e.starts_at AND e.ends_at) AS can_vote,
               (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                           'id', c.id, 'position', c.position, 'name', c.name,
                           'description', c.description) ORDER BY c.position), '[]'::jsonb)
                FROM m_evote.saf_evote_candidates c WHERE c.election_id = e.id) AS candidates,
               CASE WHEN e.status = 'PUBLISHED' THEN
                   (SELECT COALESCE(jsonb_agg(jsonb_build_object('name', t.name, 'votes', t.votes)
                                              ORDER BY t.votes DESC, t.name), '[]'::jsonb)
                    FROM (SELECT COALESCE(c.name, b.candidate_ref) AS name, COUNT(b.candidate_ref) AS votes
                          FROM m_evote.saf_evote_candidates c
                          FULL JOIN (SELECT candidate_ref
                                     FROM m_evote.saf_evote_ballots WHERE election_id = e.id) b
                              ON c.id::text = b.candidate_ref
                          WHERE c.id IS NULL OR c.election_id = e.id
                          GROUP BY 1) t)
               END AS results
        FROM m_evote.saf_evote_elections e
        JOIN m_evote.saf_evote_voter_roll r ON r.election_id = e.id
        WHERE r.student_id = $1 AND e.scope_type = $2 AND e.scope_id = $3 AND e.status <> 'DRAFT'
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
    let election = lock_election(&mut tx, scope_type, scope_id, election_id).await?;
    if election.status != "OPEN" || !(election.starts_at..=election.ends_at).contains(&Utc::now()) {
        return Err(AppError::conflict(
            "EVT_ELECTION_NOT_OPEN",
            Some("FR-EDU-10"),
            "Pemilihan belum dibuka atau sudah ditutup.",
        ));
    }
    let on_ballot: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_evote.saf_evote_candidates
                        WHERE election_id = $1 AND id::text = $2)",
    )
    .bind(election_id)
    .bind(&candidate_ref)
    .fetch_one(&mut *tx)
    .await?;
    if !on_ballot {
        return Err(AppError::bad_request(
            "EVT_CANDIDATE_INVALID",
            "Calon ini tidak ada di surat suara. Muat ulang lalu pilih lagi.",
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
    pub name: String,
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
        SELECT c.id::text AS candidate_ref, c.name, COUNT(b.id) AS votes
        FROM m_evote.saf_evote_candidates c
        LEFT JOIN m_evote.saf_evote_ballots b
            ON b.election_id = c.election_id AND b.candidate_ref = c.id::text
        WHERE c.election_id = $1 AND c.scope_type = $2 AND c.scope_id = $3
        GROUP BY c.id, c.name
        UNION ALL
        -- Ballots from before elections had a list of candidates.
        SELECT b.candidate_ref, b.candidate_ref, COUNT(*)
        FROM m_evote.saf_evote_ballots b
        WHERE b.election_id = $1 AND b.scope_type = $2 AND b.scope_id = $3
          AND NOT EXISTS (SELECT 1 FROM m_evote.saf_evote_candidates c
                          WHERE c.id::text = b.candidate_ref)
        GROUP BY b.candidate_ref
        ORDER BY votes DESC, name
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

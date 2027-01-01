pub mod extended;
pub mod records;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::notifications::GuardianNotice;
use edutren_core::permissions::{
    Permission, require_any_permission, require_permission, role_grants,
};
use edutren_core::refs::{ensure_matches, ensure_reference};
use edutren_core::{
    db::begin_tenant_tx, middleware::AuthContext, registry::ScopeType, state::AppState,
};
use edutren_shared::audit::{AuditEntry, AuditRecorder};
use edutren_shared::http_helpers::{allowed, clean_text, invalid, parse_date};
use edutren_shared::{ApiResponse, AppError, FieldError};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Row as SqlxRow};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(extended::router())
        .merge(records::router())
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/{id}/status", post(set_session_status))
        .route("/cases", get(list_cases).post(create_case))
        .route("/cases/homeroom", get(homeroom_cases))
        .route("/cases/stats", get(case_stats))
        .route("/cases/{id}", get(get_case).patch(update_case))
        .route("/cases/{id}/access", post(grant_case_access))
        .route("/cases/{id}/status", post(set_case_status))
        .route("/interests", get(list_interests).post(create_interest))
        .route(
            "/home-visits",
            get(list_home_visits).post(create_home_visit),
        )
        .route("/summons", get(list_summons).post(create_summons))
}

/// Guardian route: only BK notes shared for their child (BR-BK-01).
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/cases", get(portal_cases))
        .route("/sessions", get(portal_sessions))
        .route("/requests", get(portal_requests).post(create_my_request))
}

/// Topics the table accepts.
const REQUEST_TOPICS: [&str; 6] = [
    "BELAJAR",
    "PRIBADI",
    "SOSIAL",
    "KARIR",
    "PERUNDUNGAN",
    "LAINNYA",
];

/// A student requests a BK session for themselves; the student number comes from the token, not input.
pub async fn create_my_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<MyRequestInput>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let student_id = auth.current_student(&state.pool).await?;
    let topic = req.topic.trim().to_ascii_uppercase();
    if !REQUEST_TOPICS.contains(&topic.as_str()) {
        return Err(AppError::validation(
            "TOPIC_REQUIRED",
            Some("FR-EDU-09"),
            "Pilih topik permintaan.",
            vec![FieldError {
                field: "topic".to_string(),
                issue: "Pilih topik dari daftar.".to_string(),
            }],
        ));
    }
    let row = sqlx::query(
        "INSERT INTO m_counseling.bk_requests (id, scope_type, scope_id, student_id, requested_by, topic, description, preferred_on)
         VALUES ($1, $2, $3, $4, 'SISWA', $5, $6, $7)
         RETURNING to_jsonb(bk_requests) AS row",
    )
    .bind(Uuid::now_v7())
    .bind(actor.scope_type.as_str())
    .bind(actor.scope_id)
    .bind(student_id)
    .bind(topic)
    .bind(req.description.as_deref().map(str::trim))
    .bind(req.preferred_on)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row.get("row"))))
}

#[derive(Debug, Deserialize)]
pub struct MyRequestInput {
    pub topic: String,
    pub description: Option<String>,
    pub preferred_on: Option<NaiveDate>,
}

/// Counseling requests owned by the student/child (not the whole BK queue).
pub async fn portal_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(r) AS row
            FROM m_counseling.bk_requests r
            WHERE r.scope_type = $1 AND r.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (r.created_at, r.id) < (SELECT created_at, id FROM m_counseling.bk_requests WHERE id = $4))
            ORDER BY r.created_at DESC, r.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_person("r")
        ),
        &page,
    )
    .await
}

fn parse_ts(value: &str, field: &'static str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value.trim())
        .map(|ts| ts.with_timezone(&Utc))
        .map_err(|_| {
            invalid(
                field,
                "BK_INVALID",
                Some("FR-EDU-09"),
                "Waktu harus RFC 3339, mis. 2026-07-10T08:00:00+07:00.",
                value,
            )
        })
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
        "BK_STUDENT_NOT_FOUND",
        "Siswa tidak ditemukan pada ruang kerja ini.",
    ))
}

#[derive(Debug, Deserialize)]
pub struct SessionFilter {
    pub student_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    pub student_id: Uuid,
    pub counselor_employee_id: Option<Uuid>,
    pub trigger_source: Option<String>,
    pub scheduled_at: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub share_with_guardian: bool,
    pub kind: Option<String>,
    pub field: Option<String>,
    pub topic: Option<String>,
    pub case_id: Option<Uuid>,
    pub follow_up: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub counselor_employee_id: Option<Uuid>,
    pub trigger_source: String,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub status: String,
    pub notes: Option<String>,
    pub share_with_guardian: bool,
    /// Origin of a referral session, e.g. the id of a discipline point record for `DISCIPLINE_ALERT`.
    pub source_ref: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub kind: Option<String>,
    pub field: Option<String>,
    pub topic: Option<String>,
    pub case_id: Option<Uuid>,
    pub follow_up: Option<String>,
}

const SESSION_COLUMNS: &str = r#"
    id, student_id, counselor_employee_id, trigger_source, scheduled_at, status,
    notes, share_with_guardian, source_ref, created_at, kind, field, topic, case_id, follow_up
"#;

pub async fn list_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(filter): axum::extract::Query<SessionFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {SESSION_COLUMNS} FROM m_counseling.bk_sessions
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::uuid IS NULL OR student_id = $3)
         AND ($4::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_counseling.bk_sessions WHERE id = $4))
        ORDER BY created_at DESC, id DESC LIMIT $5"
    );
    let rows = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(filter.student_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create_session(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let trigger_source = match req.trigger_source.as_deref() {
        None => "BOOKING",
        Some(value) => allowed(
            value,
            &[
                "BOOKING",
                "ATTENDANCE_ALERT",
                "DISCIPLINE_ALERT",
                "GRADE_DROP",
            ],
            "trigger_source",
            "BK_INVALID",
            None,
            "Nilai tidak dikenal.",
        )?,
    };
    let scheduled_at = match req
        .scheduled_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(parse_ts(value, "scheduled_at")?),
        None => None,
    };
    let notes = req
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(4000).collect::<String>());

    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    if let Some(employee_id) = req.counselor_employee_id {
        let found =
            edutren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, employee_id)
                .await?;
        if !found {
            return Err(AppError::not_found(
                "BK_COUNSELOR_NOT_FOUND",
                "Guru BK tidak ditemukan pada ruang kerja ini.",
            ));
        }
    }

    let id = Uuid::now_v7();
    ensure_reference(
        &state.pool,
        "m_counseling.bk_cases",
        "case_id",
        &auth,
        req.case_id,
    )
    .await?;
    ensure_matches(
        &state.pool,
        "m_counseling.bk_cases",
        "case_id",
        req.case_id,
        "student_id",
        Some(req.student_id),
    )
    .await?;
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_sessions
            (id, scope_type, scope_id, student_id, counselor_employee_id,
             trigger_source, scheduled_at, notes, share_with_guardian, kind, field, topic, case_id, follow_up)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(req.counselor_employee_id)
    .bind(trigger_source)
    .bind(scheduled_at)
    .bind(&notes)
    .bind(req.share_with_guardian)
    .bind(edutren_core::input::optional_text(req.kind.as_deref(), "kind", 24)?.map(|v| v.to_ascii_uppercase()))
    .bind(edutren_core::input::optional_text(req.field.as_deref(), "field", 16)?.map(|v| v.to_ascii_uppercase()))
    .bind(edutren_core::input::optional_text(req.topic.as_deref(), "topic", 200)?)
    .bind(req.case_id)
    .bind(edutren_core::input::optional_text(req.follow_up.as_deref(), "follow_up", 4000)?)
    .execute(&state.pool)
    .await?;

    let sql = format!(
        "SELECT {SESSION_COLUMNS} FROM m_counseling.bk_sessions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

pub async fn set_session_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<SessionRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let status = allowed(
        &req.status,
        &["REQUESTED", "SCHEDULED", "DONE", "CANCELLED"],
        "status",
        "BK_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let updated = sqlx::query(
        "UPDATE m_counseling.bk_sessions SET status = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(status)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "BK_SESSION_NOT_FOUND",
            "Sesi konseling tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let sql = format!(
        "SELECT {SESSION_COLUMNS} FROM m_counseling.bk_sessions WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, SessionRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateCaseRequest {
    pub student_id: Uuid,
    pub severity: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub share_with_guardian: bool,
    /// Konselor penanggung jawab; default pembuat kasus (K-19).
    pub counselor_user_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CaseRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub severity: String,
    pub summary: String,
    pub status: String,
    pub share_with_guardian: bool,
    pub counselor_user_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

const CASE_COLUMNS: &str = "c.id, c.student_id, c.severity, c.summary, c.status, c.share_with_guardian, c.counselor_user_id, c.created_at";

/// BK coordinator (K-19): an institution admin, or a BK role whose code contains
/// `KOORDINATOR`/`COORDINATOR`. Regular counselors only see their own cases.
fn is_bk_coordinator(auth: &AuthContext) -> bool {
    if auth.is_superadmin || role_grants(auth.role_code.as_deref(), Permission::Manage) {
        return true;
    }
    let role = auth
        .role_code
        .as_deref()
        .unwrap_or_default()
        .to_ascii_uppercase();
    role_grants(Some(&role), Permission::CounselingRead)
        && (role.contains("KOORDINATOR") || role.contains("COORDINATOR"))
}

/// SQL filter for readable cases: coordinators see all; otherwise the responsible
/// counselor or a holder of unexpired per-case access.
const CASE_ACCESS_PREDICATE: &str = r#"
    ($3::boolean OR c.counselor_user_id = $4 OR EXISTS (
        SELECT 1 FROM m_counseling.bk_case_access a
        WHERE a.case_id = c.id AND a.user_id = $4
          AND (a.expires_at IS NULL OR a.expires_at > NOW())
    ))
"#;

async fn audit_case_read(
    state: &AppState,
    auth: &AuthContext,
    case_ids: &[Uuid],
    action: &str,
) -> Result<(), AppError> {
    if case_ids.is_empty() {
        return Ok(());
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    for case_id in case_ids {
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "bk_cases",
                entity_id: *case_id,
                action,
                before_state: None,
                after_state: None,
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Consumer of the `discipline.point.referred.v1` event (routed by the gateway outbox worker).
///
/// Creates one BK session with source `DISCIPLINE_ALERT` for the referred student.
/// When BK is disabled after the referral was queued, the event is returned as an
/// error so the outbox retries (and then dead-letters, still stored), instead of
/// being marked done without a session. Redelivered events do not create duplicate
/// sessions because of the `source_ref` unique index.
pub async fn apply_discipline_referral(
    state: &AppState,
    auth: &AuthContext,
    referral: &edutren_shared::DisciplineReferral,
) -> Result<bool, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if !state
        .modules
        .is_enabled(scope_type, scope_id, edutren_shared::ModuleCode::Counseling)
        .await?
    {
        return Err(AppError::conflict(
            "BK_MODULE_DISABLED",
            None,
            "Modul BK tidak aktif; rujukan menunggu BK diaktifkan kembali.",
        ));
    }
    let mut notes = format!(
        "Rujukan Poin Pelanggaran: {} ({} poin, {}).",
        referral.category.trim(),
        referral.points,
        referral.recorded_on.format("%d-%m-%Y")
    );
    if let Some(note) = referral
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        notes.push(' ');
        notes.push_str(note);
    }
    let notes: String = notes.chars().take(4000).collect();
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let inserted = sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_sessions
            (id, scope_type, scope_id, student_id, trigger_source, notes, source_ref)
        VALUES ($1, $2, $3, $4, 'DISCIPLINE_ALERT', $5, $6)
        ON CONFLICT (scope_type, scope_id, trigger_source, source_ref)
            WHERE source_ref IS NOT NULL
        DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(referral.student_id)
    .bind(&notes)
    .bind(referral.point_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "bk_sessions",
            entity_id: id,
            action: "CREATE_FROM_DISCIPLINE",
            before_state: None,
            after_state: None,
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn list_cases(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<CaseRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {CASE_COLUMNS} FROM m_counseling.bk_cases c
         WHERE c.scope_type = $1 AND c.scope_id = $2 AND {CASE_ACCESS_PREDICATE}
           AND ($5::uuid IS NULL OR (c.created_at, c.id) < (
                SELECT created_at, id FROM m_counseling.bk_cases WHERE id = $5))
         ORDER BY c.created_at DESC, c.id DESC LIMIT $6"
    );
    let rows = sqlx::query_as::<_, CaseRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(is_bk_coordinator(&auth))
        .bind(auth.user_id)
        .bind(page.cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    // Audit only the rows actually returned (without the extra page-check row).
    let ids: Vec<Uuid> = rows.iter().take(limit as usize).map(|r| r.id).collect();
    audit_case_read(&state, &auth, &ids, "BK_CASE_READ").await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

pub async fn get_case(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CaseRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let sql = format!(
        "SELECT {CASE_COLUMNS} FROM m_counseling.bk_cases c
         WHERE c.scope_type = $1 AND c.scope_id = $2 AND {CASE_ACCESS_PREDICATE}
           AND c.id = $5"
    );
    let row = sqlx::query_as::<_, CaseRow>(&sql)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(is_bk_coordinator(&auth))
        .bind(auth.user_id)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::not_found("BK_CASE_NOT_FOUND", "Kasus tidak ditemukan."))?;
    audit_case_read(&state, &auth, &[row.id], "BK_CASE_READ").await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct GrantAccessRequest {
    pub user_id: Uuid,
    pub expires_at: Option<String>,
}

/// The responsible counselor or coordinator grants per-case read access,
/// e.g. to an accompanying homeroom teacher (K-19 item 2).
pub async fn grant_case_access(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<GrantAccessRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let expires_at = match req
        .expires_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => Some(parse_ts(value, "expires_at")?),
        None => None,
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let counselor: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT counselor_user_id FROM m_counseling.bk_cases
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(counselor) = counselor else {
        return Err(AppError::not_found(
            "BK_CASE_NOT_FOUND",
            "Kasus tidak ditemukan.",
        ));
    };
    if counselor != Some(auth.user_id) && !is_bk_coordinator(&auth) {
        return Err(AppError::forbidden(
            "BK_NOT_CASE_COUNSELOR",
            Some("BR-BK-01"),
            "Hanya konselor penanggung jawab atau koordinator BK yang dapat memberi akses.",
        ));
    }
    let member: Option<i32> = sqlx::query_scalar("SELECT 1 FROM core_users WHERE id = $1")
        .bind(req.user_id)
        .fetch_optional(&mut *tx)
        .await?;
    if member.is_none() {
        return Err(AppError::not_found(
            "BK_USER_NOT_FOUND",
            "Pengguna tidak ditemukan.",
        ));
    }
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_case_access (case_id, user_id, granted_by, expires_at)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (case_id, user_id)
        DO UPDATE SET granted_by = EXCLUDED.granted_by, granted_at = NOW(),
                      expires_at = EXCLUDED.expires_at
        "#,
    )
    .bind(id)
    .bind(req.user_id)
    .bind(auth.user_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "bk_cases",
            entity_id: id,
            action: "BK_CASE_ACCESS_GRANTED",
            before_state: None,
            after_state: Some(serde_json::json!({
                "user_id": req.user_id,
                "expires_at": expires_at,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "case_id": id, "user_id": req.user_id, "expires_at": expires_at }),
    )))
}

/// Follow a case up: open, monitored, or closed. Like access, it belongs to the responsible
/// counselor and the coordinator.
pub async fn set_case_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let status = allowed(
        &req.status,
        &["OPEN", "MONITORING", "CLOSED"],
        "status",
        "BK_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(Option<Uuid>, String)> = sqlx::query_as(
        "SELECT counselor_user_id, status FROM m_counseling.bk_cases
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((counselor, before)) = found else {
        return Err(AppError::not_found(
            "BK_CASE_NOT_FOUND",
            "Kasus tidak ditemukan.",
        ));
    };
    if counselor != Some(auth.user_id) && !is_bk_coordinator(&auth) {
        return Err(AppError::forbidden(
            "BK_NOT_CASE_COUNSELOR",
            Some("BR-BK-01"),
            "Hanya konselor penanggung jawab atau koordinator BK yang dapat mengubah status kasus.",
        ));
    }
    sqlx::query(
        "UPDATE m_counseling.bk_cases SET status = $2
         WHERE id = $1 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id)
    .bind(status)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    edutren_core::change_log::record_change(
        &mut tx,
        &auth,
        edutren_core::change_log::Change {
            action: "BK_CASE_STATUS_CHANGED",
            table: "bk_cases",
            id,
            before: Some(serde_json::json!({ "status": before })),
            after: Some(serde_json::json!({ "status": status })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": id, "status": status }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct UpdateCaseRequest {
    pub severity: Option<String>,
    pub summary: Option<String>,
    pub share_with_guardian: Option<bool>,
    /// Hand the case to another counselor; the coordinator decides that.
    pub counselor_user_id: Option<Uuid>,
}

/// Correct a case. Like its status, it belongs to the responsible counselor and the coordinator.
pub async fn update_case(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCaseRequest>,
) -> Result<Json<ApiResponse<CaseRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let summary = req.summary.as_deref().map(case_summary).transpose()?;
    let severity = req.severity.as_deref().map(case_severity).transpose()?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let counselor: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT counselor_user_id FROM m_counseling.bk_cases
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(counselor) = counselor else {
        return Err(AppError::not_found(
            "BK_CASE_NOT_FOUND",
            "Kasus tidak ditemukan.",
        ));
    };
    if counselor != Some(auth.user_id) && !is_bk_coordinator(&auth) {
        return Err(AppError::forbidden(
            "BK_NOT_CASE_COUNSELOR",
            Some("BR-BK-01"),
            "Hanya konselor penanggung jawab atau koordinator BK yang dapat mengubah kasus.",
        ));
    }
    let new_counselor = req.counselor_user_id.filter(|new| Some(*new) != counselor);
    require_counselor(&state, &auth, new_counselor).await?;
    let row = sqlx::query_as::<_, CaseRow>(&format!(
        "UPDATE m_counseling.bk_cases c
         SET severity = COALESCE($2, c.severity), summary = COALESCE($3, c.summary),
             share_with_guardian = COALESCE($4, c.share_with_guardian),
             counselor_user_id = COALESCE($5, c.counselor_user_id)
         WHERE c.id = $1 AND c.scope_type = $6 AND c.scope_id = $7 RETURNING {CASE_COLUMNS}"
    ))
    .bind(id)
    .bind(severity)
    .bind(summary)
    .bind(req.share_with_guardian)
    .bind(new_counselor)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    edutren_core::change_log::record_change(
        &mut tx,
        &auth,
        edutren_core::change_log::Change {
            action: "BK_CASE_UPDATED",
            table: "bk_cases",
            id,
            before: Some(serde_json::json!({ "counselor_user_id": counselor })),
            // Case summaries are intentionally not copied to the audit log.
            after: Some(serde_json::json!({
                "severity": row.severity,
                "share_with_guardian": row.share_with_guardian,
                "counselor_user_id": row.counselor_user_id,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Homeroom teacher: only the referral status of students in the home class they teach, without
/// case summaries (K-19 item 2).
#[derive(Debug, Serialize, FromRow)]
pub struct HomeroomCaseRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn homeroom_cases(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<HomeroomCaseRow>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let Some(employee_id) = auth.current_employee(&state.pool).await? else {
        return Ok(Json(PaginatedResponse::from_keyset(
            Vec::new(),
            page.clamped_limit(),
            |row: &HomeroomCaseRow| row.id,
        )));
    };
    let students =
        mod_academic::homeroom_student_ids(&state.pool, scope_type.as_str(), scope_id, employee_id)
            .await?;
    if students.is_empty() {
        return Ok(Json(PaginatedResponse::from_keyset(
            Vec::new(),
            page.clamped_limit(),
            |row: &HomeroomCaseRow| row.id,
        )));
    }
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, HomeroomCaseRow>(
        r#"
        SELECT c.id, c.student_id, c.status, c.created_at
        FROM m_counseling.bk_cases c
        WHERE c.scope_type = $1 AND c.scope_id = $2 AND c.student_id = ANY($3)
        AND ($4::uuid IS NULL OR (c.created_at, c.id) < (SELECT created_at, id FROM m_counseling.bk_cases WHERE id = $4))
        ORDER BY c.created_at DESC, c.id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&students)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

/// School/foundation head: aggregate statistics without identities (K-19 item 3).
#[derive(Debug, Serialize, FromRow)]
pub struct CaseStatRow {
    pub status: String,
    pub severity: String,
    pub total: i64,
}

pub async fn case_stats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<CaseStatRow>>>, AppError> {
    require_any_permission(&auth, &[Permission::Approve, Permission::CounselingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, CaseStatRow>(
        r#"
        SELECT status, severity, count(*) AS total
        FROM m_counseling.bk_cases
        WHERE scope_type = $1 AND scope_id = $2
        GROUP BY status, severity
        ORDER BY status, severity
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Notes shared with the guardian (`share_with_guardian = true`) for their child.
#[derive(Debug, Serialize, FromRow)]
pub struct GuardianCaseRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub severity: String,
    pub summary: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

pub async fn portal_cases(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GuardianCaseRow>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let guardian = auth.current_person(&state.pool).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GuardianCaseRow>(
        r#"
        SELECT c.id, c.student_id, c.severity, c.summary, c.status, c.created_at
        FROM m_counseling.bk_cases c
        WHERE c.scope_type = $1 AND c.scope_id = $2
          AND c.share_with_guardian = TRUE
          AND c.person_id IN (
              SELECT student_person_id FROM core_guardianships
              WHERE guardian_person_id = $3
          )
        AND ($4::uuid IS NULL OR (c.created_at, c.id) < (SELECT created_at, id FROM m_counseling.bk_cases WHERE id = $4))
        ORDER BY c.created_at DESC, c.id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(guardian)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

#[derive(Debug, Serialize, FromRow)]
pub struct GuardianSessionRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn portal_sessions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<GuardianSessionRow>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let guardian = auth.current_person(&state.pool).await?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, GuardianSessionRow>(
        r#"
        SELECT b.id, b.student_id, b.scheduled_at, b.status, b.notes, b.created_at
        FROM m_counseling.bk_sessions b
        WHERE b.scope_type = $1 AND b.scope_id = $2
          AND b.share_with_guardian = TRUE
          AND b.person_id IN (
              SELECT student_person_id FROM core_guardianships
              WHERE guardian_person_id = $3
          )
        AND ($4::uuid IS NULL OR (b.created_at, b.id) < (SELECT created_at, id FROM m_counseling.bk_sessions WHERE id = $4))
        ORDER BY b.created_at DESC, b.id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(guardian)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

fn case_summary(value: &str) -> Result<String, AppError> {
    clean_text(value, 200).ok_or_else(|| {
        invalid(
            "summary",
            "BK_INVALID",
            Some("FR-EDU-09"),
            "Ringkasan kasus wajib diisi, maksimal 200 karakter.",
            value,
        )
    })
}

fn case_severity(value: &str) -> Result<&'static str, AppError> {
    allowed(
        value,
        &["LOW", "MEDIUM", "HIGH"],
        "severity",
        "BK_INVALID",
        None,
        "Nilai tidak dikenal.",
    )
}

/// Only the coordinator hands a case to someone else, and only to a member of the workspace.
async fn require_counselor(
    state: &AppState,
    auth: &AuthContext,
    other: Option<Uuid>,
) -> Result<(), AppError> {
    let Some(counselor) = other else {
        return Ok(());
    };
    if !is_bk_coordinator(auth) {
        return Err(AppError::forbidden(
            "BK_NOT_CASE_COUNSELOR",
            Some("BR-BK-01"),
            "Hanya koordinator BK yang dapat menunjuk konselor lain.",
        ));
    }
    ensure_reference(
        &state.pool,
        "users",
        "counselor_user_id",
        auth,
        Some(counselor),
    )
    .await
}

pub async fn create_case(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCaseRequest>,
) -> Result<Json<ApiResponse<CaseRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let summary = case_summary(&req.summary)?;
    let severity = case_severity(req.severity.as_deref().unwrap_or("LOW"))?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let counselor = req.counselor_user_id.unwrap_or(auth.user_id);
    let other = Some(counselor).filter(|id| *id != auth.user_id);
    require_counselor(&state, &auth, other).await?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_cases
            (id, scope_type, scope_id, student_id, severity, summary, share_with_guardian,
             counselor_user_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(severity)
    .bind(&summary)
    .bind(req.share_with_guardian)
    .bind(counselor)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "bk_cases",
            entity_id: id,
            action: "BK_CASE_CREATED",
            before_state: None,
            // Case summaries are intentionally not copied to the audit log.
            after_state: Some(serde_json::json!({
                "student_id": req.student_id,
                "counselor_user_id": counselor,
            })),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    let sql = format!(
        "SELECT {CASE_COLUMNS} FROM m_counseling.bk_cases c
         WHERE c.id = $1 AND c.scope_type = $2 AND c.scope_id = $3"
    );
    let row = sqlx::query_as::<_, CaseRow>(&sql)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateInterestRequest {
    pub student_id: Uuid,
    pub instrument: String,
    #[serde(default)]
    pub result: Option<Value>,
    pub assessed_on: Option<NaiveDate>,
    pub summary: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct InterestRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub instrument: String,
    pub result: Value,
    pub created_at: DateTime<Utc>,
    pub assessed_on: Option<NaiveDate>,
    pub summary: Option<String>,
    pub status: Option<String>,
}

pub async fn list_interests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<InterestRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, InterestRow>(
        r#"
        SELECT id, student_id, instrument, result, created_at, assessed_on, summary, status
        FROM m_counseling.bk_interest_assessments
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_counseling.bk_interest_assessments WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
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

pub async fn create_interest(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateInterestRequest>,
) -> Result<Json<ApiResponse<InterestRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let instrument = clean_text(&req.instrument, 80).ok_or_else(|| {
        invalid(
            "instrument",
            "BK_INVALID",
            Some("FR-EDU-09"),
            "Nama instrumen wajib diisi, maksimal 80 karakter.",
            &req.instrument,
        )
    })?;
    let result = req.result.unwrap_or_else(|| serde_json::json!({}));
    if !result.is_object() {
        return Err(invalid(
            "result",
            "BK_INVALID",
            Some("FR-EDU-09"),
            "Hasil asesmen harus berupa objek JSON.",
            &result.to_string(),
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_interest_assessments
            (id, scope_type, scope_id, student_id, instrument, result, assessed_on, summary)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(&instrument)
    .bind(&result)
    .bind(req.assessed_on)
    .bind(edutren_core::input::optional_text(
        req.summary.as_deref(),
        "summary",
        4000,
    )?)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, InterestRow>(
        "SELECT id, student_id, instrument, result, created_at, assessed_on, summary, status FROM m_counseling.bk_interest_assessments WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateHomeVisitRequest {
    pub student_id: Uuid,
    pub visited_on: String,
    pub findings: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HomeVisitRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub visited_on: NaiveDate,
    pub findings: String,
    pub created_at: DateTime<Utc>,
}

pub async fn list_home_visits(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<HomeVisitRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, HomeVisitRow>(
        r#"
        SELECT id, student_id, visited_on, findings, created_at
        FROM m_counseling.bk_home_visits
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (visited_on, id) < (SELECT visited_on, id FROM m_counseling.bk_home_visits WHERE id = $3))
        ORDER BY visited_on DESC, id DESC LIMIT $4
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

pub async fn create_home_visit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateHomeVisitRequest>,
) -> Result<Json<ApiResponse<HomeVisitRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let visited_on = parse_date(&req.visited_on, "visited_on", "BK_INVALID", None)?;
    let findings = clean_text(&req.findings, 4000).ok_or_else(|| {
        invalid(
            "findings",
            "BK_INVALID",
            Some("FR-EDU-09"),
            "Temuan kunjungan wajib diisi, maksimal 4000 karakter.",
            &req.findings,
        )
    })?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_home_visits (id, scope_type, scope_id, student_id, visited_on, findings)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(visited_on)
    .bind(&findings)
    .execute(&state.pool)
    .await?;
    let row = sqlx::query_as::<_, HomeVisitRow>(
        "SELECT id, student_id, visited_on, findings, created_at FROM m_counseling.bk_home_visits WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct CreateSummonsRequest {
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SummonsRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub level: String,
    pub reason: String,
    pub issued_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub async fn list_summons(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SummonsRow>>, AppError> {
    require_permission(&auth, Permission::CounselingRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SummonsRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, created_at
        FROM m_counseling.bk_parent_summons
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (issued_on, id) < (SELECT issued_on, id FROM m_counseling.bk_parent_summons WHERE id = $3))
        ORDER BY issued_on DESC, id DESC LIMIT $4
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

pub async fn create_summons(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateSummonsRequest>,
) -> Result<Json<ApiResponse<SummonsRow>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let level = allowed(
        &req.level,
        &["SP1", "SP2", "SP3", "CALL"],
        "level",
        "BK_INVALID",
        None,
        "Nilai tidak dikenal.",
    )?;
    let reason = clean_text(&req.reason, 2000).ok_or_else(|| {
        invalid(
            "reason",
            "BK_INVALID",
            Some("FR-EDU-09"),
            "Alasan panggilan wajib diisi, maksimal 2000 karakter.",
            &req.reason,
        )
    })?;
    let issued_on = match req
        .issued_on
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(value) => parse_date(value, "issued_on", "BK_INVALID", None)?,
        None => edutren_core::input::today(),
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    require_student(&state, req.student_id, scope_type, scope_id).await?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_counseling.bk_parent_summons
            (id, scope_type, scope_id, student_id, level, reason, issued_on)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.student_id)
    .bind(level)
    .bind(&reason)
    .bind(issued_on)
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, SummonsRow>(
        r#"
        SELECT id, student_id, level, reason, issued_on, created_at
        FROM m_counseling.bk_parent_summons WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    // The reason stays between the counselor and the family: emails and lock screens are read by
    // others too.
    GuardianNotice::new(
        &auth,
        row.student_id,
        "counseling.summons.issued",
        "/guardian/counseling",
        format!("counseling-summons:{}", row.id),
        [
            (
                "level",
                match row.level.as_str() {
                    "CALL" => "Panggilan orang tua/wali".to_string(),
                    level => format!("Surat peringatan {level}"),
                },
            ),
            ("date", row.issued_on.format("%d-%m-%Y").to_string()),
        ],
    )
    .enqueue(&mut tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "bk_parent_summons",
            entity_id: row.id,
            action: "SUMMONS_ISSUED",
            before_state: None,
            after_state: Some(
                serde_json::json!({ "student_id": row.student_id, "level": row.level }),
            ),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn staff(role: &str) -> AuthContext {
        let mut auth = AuthContext::system(Uuid::now_v7(), None, Some(Uuid::now_v7()));
        auth.role_code = Some(role.to_string());
        auth
    }

    #[test]
    fn only_coordinators_see_every_case() {
        assert!(is_bk_coordinator(&staff("INSTITUTION_ADMIN")));
        assert!(is_bk_coordinator(&staff("KOORDINATOR_BK")));
        assert!(is_bk_coordinator(&staff("BK_COORDINATOR")));
        assert!(!is_bk_coordinator(&staff("GURU_BK")));
        assert!(!is_bk_coordinator(&staff("COUNSELOR")));
        assert!(!is_bk_coordinator(&staff("TEACHER")));
        // The word KOORDINATOR without a BK permission gives no case access.
        assert!(!is_bk_coordinator(&staff("KOORDINATOR_KURIKULUM")));
    }

    #[test]
    fn subject_teacher_cannot_read_cases() {
        assert!(require_permission(&staff("TEACHER"), Permission::CounselingRead).is_err());
        assert!(require_permission(&staff("GURU"), Permission::CounselingRead).is_err());
        assert!(require_permission(&staff("GURU_BK"), Permission::CounselingRead).is_ok());
    }

    #[test]
    fn normalizes_trigger_sources() {
        assert_eq!(
            allowed(
                "grade_drop",
                &["BOOKING", "GRADE_DROP"],
                "trigger_source",
                "BK_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .unwrap(),
            "GRADE_DROP"
        );
        assert!(
            allowed(
                "WHATSAPP",
                &["BOOKING", "GRADE_DROP"],
                "trigger_source",
                "BK_INVALID",
                None,
                "Nilai tidak dikenal."
            )
            .is_err()
        );
    }

    #[test]
    fn parses_dates_and_timestamps() {
        assert_eq!(
            parse_date("2026-07-06", "visited_on", "BK_INVALID", None)
                .unwrap()
                .to_string(),
            "2026-07-06"
        );
        assert!(parse_date("06-07-2026", "visited_on", "BK_INVALID", None).is_err());
        assert!(parse_ts("2026-07-06T09:00:00+07:00", "scheduled_at").is_ok());
        assert!(parse_ts("2026-07-06 09:00", "scheduled_at").is_err());
    }
}

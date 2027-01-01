use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::Path,
    extract::State,
    routing::{get, post},
};
use chrono::Utc;
use edutren_core::permissions::{
    Permission, auth_grants, require_permission, require_read_permission,
};
use edutren_core::refs::ensure_reference;
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    notifications::{module_label, stage_label},
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, ApprovalBridge, ApprovalEnvelope, AuditEntry, AuditRecorder,
    KeysetQuery, ModuleCode, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

pub mod crud_effects;

/// Read port: approval request status in that workspace.
/// Other modules do not read `mod_approval_requests` directly.
pub async fn request_status<'e, E>(
    executor: E,
    approval_id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<Option<String>, AppError>
where
    E: sqlx::PgExecutor<'e>,
{
    Ok(sqlx::query_scalar(
        "SELECT status FROM m_approvals.mod_approval_requests
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(approval_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(executor)
    .await?)
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub module_code: String,
    pub entity_id: Uuid,
    pub stage: String,
    #[serde(default)]
    pub category_code: Option<String>,
    #[serde(default)]
    pub amount_minor: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct DecideRequest {
    pub decision: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub min_amount_minor: i64,
    pub steps: Vec<CreateStepRequest>,
}

#[derive(Debug, Deserialize)]
pub struct CreateStepRequest {
    /// The position in the list when empty.
    pub step_order: Option<i32>,
    pub approver_role: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ApprovalRow {
    pub id: Uuid,
    pub module_code: String,
    pub entity_id: Uuid,
    pub stage: String,
    pub status: String,
    pub decision_note: Option<String>,
    pub created_at: chrono::DateTime<Utc>,
}

/// List row with the approver roles of the active step (computed from the category).
#[derive(Debug, Serialize, FromRow)]
pub struct ApprovalListRow {
    pub id: Uuid,
    pub module_code: String,
    pub entity_id: Uuid,
    pub stage: String,
    pub status: String,
    pub decision_note: Option<String>,
    pub created_at: chrono::DateTime<Utc>,
    pub current_step: i32,
    pub approver_role: Option<String>,
    pub requester_id: Uuid,
    pub category_id: Option<Uuid>,
    /// Table of a held change to basic data; with `entity_id` it names the changed row.
    pub target_table: Option<String>,
    /// What is asked, e.g. the amount of an expense claim or the dates of a leave.
    pub title: Option<String>,
    pub requester_name: Option<String>,
    /// It is this caller's turn to decide (the checks of [`decide_request`]).
    pub can_decide: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ApprovalDetailRow {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub module_code: String,
    pub entity_id: Uuid,
    pub stage: String,
    pub status: String,
    pub decision_note: Option<String>,
    pub requester_id: Uuid,
    pub decided_by: Option<Uuid>,
    pub decided_at: Option<chrono::DateTime<Utc>>,
    pub created_at: chrono::DateTime<Utc>,
    pub category_id: Option<Uuid>,
    pub current_step: i32,
    pub feature_key: Option<String>,
    pub action: Option<String>,
    pub payload: Option<serde_json::Value>,
    pub title: Option<String>,
    /// Approver roles at the active step (computed from the category).
    pub approver_role: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CategoryRow {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub code: String,
    pub name: String,
    pub min_amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StepRow {
    pub id: Uuid,
    pub category_id: Uuid,
    pub step_order: i32,
    pub approver_role: String,
}

#[derive(Debug, Serialize)]
pub struct CategoryWithSteps {
    #[serde(flatten)]
    pub category: CategoryRow,
    pub steps: Vec<StepRow>,
}

#[derive(Debug, FromRow)]
struct ApprovalState {
    status: String,
    category_id: Option<Uuid>,
    current_step: i32,
    requester_id: Uuid,
    module_code: String,
    entity_id: Uuid,
    stage: String,
}

/// BR-GOV-01: a requester may not decide their own request.
pub fn ensure_distinct_approver(requester_id: Uuid, actor_id: Uuid) -> Result<(), AppError> {
    if requester_id == actor_id {
        return Err(AppError::forbidden(
            "SELF_APPROVAL_FORBIDDEN",
            Some("BR-GOV-01"),
            "Pemohon tidak dapat menyetujui permintaannya sendiri.",
        ));
    }
    Ok(())
}

/// Role configured for a workflow step.
pub fn step_role_for(step: &StepRow) -> &str {
    step.approver_role.as_str()
}

pub fn role_matches_step(role_code: Option<&str>, expected_role: &str) -> bool {
    role_code
        .map(|role| role.trim().eq_ignore_ascii_case(expected_role.trim()))
        .unwrap_or(false)
}

/// Returns the next step and whether the last step has been reached.
pub fn advance_step(current_step: i32, total_steps: usize) -> (i32, bool) {
    if total_steps == 0 || current_step >= total_steps as i32 {
        (current_step, true)
    } else {
        (current_step + 1, false)
    }
}

/// Maps a decision to the resulting status and step. `total_steps` is None for
/// requests without a configured workflow (single-step behavior).
pub fn resolve_decision(
    decision: &str,
    current_step: i32,
    total_steps: Option<usize>,
) -> (&'static str, i32) {
    match decision {
        "REJECTED" => ("REJECTED", current_step),
        "REVISE" => ("REVISION_REQUESTED", 1),
        "APPROVED" => match total_steps {
            None => ("APPROVED", current_step),
            Some(total) => {
                let (next_step, complete) = advance_step(current_step, total);
                if complete {
                    ("APPROVED", next_step)
                } else {
                    ("PENDING", next_step)
                }
            }
        },
        _ => ("PENDING", current_step),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/categories", get(list_categories).post(create_category))
        .route("/{id}", get(get_one))
        .route("/{id}/decide", post(decide))
        .route("/{id}/cancel", post(cancel))
        .route("/{id}/resubmit", post(resubmit))
}

/// Default approval category per module. Created automatically when used,
/// so new workspaces do not need a separate seed.
pub const DEFAULT_CATEGORIES: &[(&str, &str, &str, &[&str])] = &[
    (
        "employees",
        "SK_REVIEW",
        "Persetujuan SK Pegawai",
        &["INSTITUTION_ADMIN"],
    ),
    (
        "expenses",
        "EXPENSE_CLAIM",
        "Persetujuan Klaim Biaya",
        &["INSTITUTION_ADMIN"],
    ),
    (
        "time_off",
        "LEAVE",
        "Persetujuan Cuti",
        &["INSTITUTION_ADMIN"],
    ),
    (
        "invoicing",
        "INVOICE_ADJUSTMENT",
        "Persetujuan Pembatalan/Credit Note Tagihan",
        &["INSTITUTION_ADMIN"],
    ),
    (
        "pos",
        "POS_VOID",
        "Persetujuan Void Penjualan POS",
        &["INSTITUTION_ADMIN"],
    ),
    (
        "letters",
        "LETTER_APPROVAL",
        "Persetujuan Surat Resmi",
        &["INSTITUTION_ADMIN"],
    ),
];

/// Indonesian labels for request statuses in decision notifications.
pub fn status_label(status: &str) -> String {
    match status.trim().to_uppercase().as_str() {
        "APPROVED" => "disetujui".to_string(),
        "REJECTED" => "ditolak".to_string(),
        "REVISION_REQUESTED" => "dikembalikan untuk revisi".to_string(),
        // Intermediate stage: the request is still moving on to the next approver.
        "PENDING" => "disetujui sebagian".to_string(),
        other => other.to_lowercase().replace('_', " "),
    }
}

/// The default category for `module_code`, if any.
pub fn default_category(
    module_code: &str,
) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    DEFAULT_CATEGORIES
        .iter()
        .find(|(module, ..)| *module == module_code)
        .map(|(_, code, name, roles)| (*code, *name, *roles))
}

async fn ensure_default_category(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: ScopeType,
    scope_id: Uuid,
    module_code: &str,
) -> Result<Option<Uuid>, AppError> {
    let Some((code, name, roles)) = default_category(module_code) else {
        return Ok(None);
    };
    let category_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO m_approvals.mod_approval_categories (id, scope_type, scope_id, code, name)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (scope_id, code) DO UPDATE SET name = EXCLUDED.name
        RETURNING id
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(code)
    .bind(name)
    .fetch_one(&mut **tx)
    .await?;
    for (index, role) in roles.iter().enumerate() {
        let step_order = i32::try_from(index + 1).unwrap_or(1);
        sqlx::query(
            r#"
            INSERT INTO m_approvals.mod_approval_steps (id, category_id, step_order, approver_role)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (category_id, step_order) DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(category_id)
        .bind(step_order)
        .bind(role)
        .execute(&mut **tx)
        .await?;
    }
    Ok(Some(category_id))
}

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    /// Only what waits for this caller's decision and what they asked for themselves.
    #[serde(default)]
    pub mine: bool,
}

/// Keyset pagination `?cursor=<id>&limit=` (UUIDv7 id, newest first),
/// without OFFSET. Default 200 so old views stay intact; maximum 200.
///
/// `title` can name an amount or a reason, so it is only sent to the requester, to whoever has
/// to decide, and to roles that approve.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(query): axum::extract::Query<ListQuery>,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<ApprovalListRow>>, AppError> {
    require_read_permission(&auth, &[Permission::SelfService])?;

    let limit = page.limit.unwrap_or(200).clamp(1, 200);
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let approves = auth.is_superadmin || auth_grants(&auth, Permission::Approve);
    let rows = sqlx::query_as::<_, ApprovalListRow>(
        r#"
        SELECT r.id, r.module_code, r.entity_id, r.stage, r.status, r.decision_note,
               r.created_at, r.current_step, s.approver_role, r.requester_id, r.category_id,
               r.payload ->> 'table' AS target_table,
               CASE WHEN $7 OR r.requester_id = $5
                         OR lower(trim(s.approver_role)) = lower(trim($6))
                    THEN r.title END AS title,
               (SELECT u.full_name FROM core_users u WHERE u.id = r.requester_id) AS requester_name,
               turn.is_mine AS can_decide
        FROM m_approvals.mod_approval_requests r
        LEFT JOIN LATERAL (
            SELECT step.approver_role
            FROM m_approvals.mod_approval_steps step
            WHERE step.category_id = r.category_id
              AND step.step_order = r.current_step
            LIMIT 1
        ) s ON TRUE
        CROSS JOIN LATERAL (
            SELECT (r.status = 'PENDING' AND r.requester_id <> $5
                    AND CASE WHEN r.category_id IS NULL THEN $7
                             ELSE lower(trim(s.approver_role)) = lower(trim($6)) END)
                   IS TRUE AS is_mine
        ) turn
        WHERE r.scope_type = $1 AND r.scope_id = $2
        AND ($3::uuid IS NULL OR r.id < $3)
        AND (NOT $8 OR turn.is_mine OR r.requester_id = $5)
        ORDER BY r.id DESC LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(auth.user_id)
    .bind(auth.role_code.as_deref())
    .bind(approves)
    .bind(query.mine)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(edutren_shared::PaginatedResponse::from_keyset(
        rows,
        limit,
        |row| row.id,
    )))
}

/// Detail of one approval request; used by the `/modules/approvals/...` detail page.
pub async fn get_one(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ApprovalDetailRow>>, AppError> {
    require_read_permission(&auth, &[Permission::SelfService])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut row = sqlx::query_as::<_, ApprovalDetailRow>(
        r#"
        SELECT r.id, r.scope_type, r.scope_id, r.module_code, r.entity_id, r.stage,
               r.status, r.decision_note, r.requester_id, r.decided_by, r.decided_at,
               r.created_at, r.category_id, r.current_step, r.feature_key, r.action,
               r.payload, r.title, s.approver_role
        FROM m_approvals.mod_approval_requests r
        LEFT JOIN LATERAL (
            SELECT step.approver_role
            FROM m_approvals.mod_approval_steps step
            WHERE step.category_id = r.category_id
              AND step.step_order = r.current_step
            LIMIT 1
        ) s ON TRUE
        WHERE r.id = $1 AND r.scope_type = $2 AND r.scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "APPROVAL_NOT_FOUND",
            "Permintaan persetujuan tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let may_read_title = auth.is_superadmin
        || row.requester_id == auth.user_id
        || auth_grants(&auth, Permission::Approve)
        || row
            .approver_role
            .as_deref()
            .is_some_and(|role| role_matches_step(auth.role_code.as_deref(), role));
    if !may_read_title {
        row.title = None;
    }
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_categories(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<CategoryWithSteps>>, AppError> {
    require_read_permission(&auth, &[Permission::SelfService])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let categories = sqlx::query_as::<_, CategoryRow>(
        r#"
        SELECT id, scope_type, scope_id, code, name, min_amount_minor
        FROM m_approvals.mod_approval_categories
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (code, id) > (
              SELECT code, id FROM m_approvals.mod_approval_categories WHERE id = $3))
        ORDER BY code, id
        LIMIT $4
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    let steps = sqlx::query_as::<_, StepRow>(
        r#"
        SELECT s.id, s.category_id, s.step_order, s.approver_role
        FROM m_approvals.mod_approval_steps s
        JOIN m_approvals.mod_approval_categories c ON c.id = s.category_id
        WHERE c.scope_type = $1 AND c.scope_id = $2
        ORDER BY s.step_order
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;

    let mut by_category: HashMap<Uuid, Vec<StepRow>> = HashMap::new();
    for step in steps {
        by_category.entry(step.category_id).or_default().push(step);
    }
    let rows = categories
        .into_iter()
        .map(|category| CategoryWithSteps {
            steps: by_category.remove(&category.id).unwrap_or_default(),
            category,
        })
        .collect();
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.category.id
    })))
}

pub async fn create_category(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCategoryRequest>,
) -> Result<Json<ApiResponse<CategoryWithSteps>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let code = req.code.trim();
    let name = req.name.trim();
    if code.is_empty() || name.is_empty() || req.steps.is_empty() {
        return Err(AppError::bad_request(
            "CATEGORY_INCOMPLETE",
            "Kode, nama, dan minimal satu langkah wajib diisi.",
        ));
    }
    if req
        .steps
        .iter()
        .any(|s| s.step_order.is_some_and(|order| order < 1) || s.approver_role.trim().is_empty())
    {
        return Err(AppError::bad_request(
            "CATEGORY_STEP_INVALID",
            "Urutan dan peran approval langkah tidak valid.",
        ));
    }
    if req.min_amount_minor < 0 {
        return Err(AppError::bad_request(
            "CATEGORY_AMOUNT_INVALID",
            "Nilai minimum tidak boleh negatif.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_approvals.mod_approval_categories WHERE scope_id = $1 AND code = $2",
    )
    .bind(scope_id)
    .bind(code)
    .fetch_optional(&state.pool)
    .await?;
    if existing.is_some() {
        return Err(AppError::conflict(
            "CATEGORY_CODE_EXISTS",
            None,
            "Kode kategori sudah digunakan.",
        ));
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_approvals.mod_approval_categories
            (id, scope_type, scope_id, code, name, min_amount_minor)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(code)
    .bind(name)
    .bind(req.min_amount_minor)
    .execute(&mut *tx)
    .await?;
    for (position, step) in (1..).zip(&req.steps) {
        sqlx::query(
            r#"
            INSERT INTO m_approvals.mod_approval_steps (id, category_id, step_order, approver_role)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(step.step_order.unwrap_or(position))
        .bind(step.approver_role.trim())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let category = sqlx::query_as::<_, CategoryRow>(
        r#"
        SELECT id, scope_type, scope_id, code, name, min_amount_minor
        FROM m_approvals.mod_approval_categories WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    let steps = sqlx::query_as::<_, StepRow>(
        r#"
        SELECT id, category_id, step_order, approver_role
        FROM m_approvals.mod_approval_steps WHERE category_id = $1 ORDER BY step_order
        "#,
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(CategoryWithSteps {
        category,
        steps,
    })))
}

/// Creates an approval request and writes its outbox event. Reused by other modules.
pub async fn issue_request(
    state: &AppState,
    auth: &AuthContext,
    module_code: &str,
    entity_id: Uuid,
    stage: &str,
) -> Result<Uuid, AppError> {
    issue_request_with_category(state, auth, module_code, entity_id, stage, None, None).await
}

/// Say in one line what a request is about, so an approver does not have to open the source
/// module. The source module writes the text; at most 240 characters are kept.
pub async fn describe_request(
    state: &AppState,
    auth: &AuthContext,
    request_id: Uuid,
    title: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_approvals.mod_approval_requests SET title = $4
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(title.trim().chars().take(240).collect::<String>())
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub use edutren_shared::money::rupiah;

/// Approver roles of a request in the active workspace, in stage order.
///
/// Used by source modules (e.g. `mod-employees`) to name the approval target
/// in a `202` reply without reading this module's approval tables directly.
pub async fn approver_roles(
    state: &AppState,
    auth: &AuthContext,
    request_id: Uuid,
) -> Result<Vec<String>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let roles = sqlx::query_scalar::<_, String>(
        r#"
        SELECT step.approver_role
        FROM m_approvals.mod_approval_requests req
        JOIN m_approvals.mod_approval_steps step ON step.category_id = req.category_id
        WHERE req.id = $1 AND req.scope_type = $2 AND req.scope_id = $3
        ORDER BY step.step_order
        "#,
    )
    .bind(request_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(roles)
}

fn parse_module(code: &str) -> Result<ModuleCode, AppError> {
    ModuleCode::parse(code).ok_or_else(|| {
        AppError::bad_request("UNKNOWN_MODULE", format!("Modul '{code}' tidak dikenali."))
    })
}

/// Table that holds what a module asks approval for. A request names its record only by module and
/// id, so the database cannot check it with a foreign key. Modules name a row they just wrote;
/// [`ensure_entity`] checks an id that comes from a client.
fn entity_table(module: ModuleCode) -> Option<&'static str> {
    Some(match module {
        ModuleCode::Employees => "m_employees.hr_sk_documents",
        ModuleCode::Expenses => "m_expenses.mod_expense_claims",
        ModuleCode::Invoicing => "m_invoicing.mod_invoice_adjustments",
        ModuleCode::Letters => "m_letters.mod_letters",
        ModuleCode::Pos => "m_pos.mod_pos_void_requests",
        ModuleCode::TimeOff => "m_time_off.mod_leave_requests",
        _ => return None,
    })
}

/// Refuse a request about a record that is not in this workspace, or that already waits for a
/// decision.
async fn ensure_entity(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    module: ModuleCode,
    entity_id: Uuid,
) -> Result<(), AppError> {
    let table = entity_table(module).ok_or_else(|| {
        AppError::bad_request(
            "APPROVAL_NOT_SUPPORTED",
            "Modul ini tidak punya data yang diajukan untuk persetujuan.",
        )
    })?;
    ensure_reference(&mut *conn, table, "entity_id", auth, Some(entity_id)).await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let waiting: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_approvals.mod_approval_requests
         WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3 AND entity_id = $4
           AND action IS NULL AND status IN ('PENDING', 'REVISION_REQUESTED'))",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(module.as_str())
    .bind(entity_id)
    .fetch_one(conn)
    .await?;
    if waiting {
        return Err(AppError::conflict(
            "APPROVAL_ALREADY_PENDING",
            None,
            "Data ini sudah diajukan dan menunggu persetujuan.",
        ));
    }
    Ok(())
}

/// Creates a request bound to a workflow category, if one is given.
pub async fn issue_request_with_category(
    state: &AppState,
    auth: &AuthContext,
    module_code: &str,
    entity_id: Uuid,
    stage: &str,
    category_code: Option<&str>,
    amount_minor: Option<i64>,
) -> Result<Uuid, AppError> {
    parse_module(module_code)?;
    if stage.trim().is_empty() {
        return Err(AppError::bad_request(
            "STAGE_REQUIRED",
            "Tahap wajib diisi.",
        ));
    }
    if amount_minor.is_some_and(|amount| amount < 0) {
        return Err(AppError::bad_request(
            "AMOUNT_INVALID",
            "Jumlah tidak boleh negatif.",
        ));
    }

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;

    let category_id = match category_code.map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => {
            let found: Option<(Uuid, i64)> = sqlx::query_as(
                r#"
                SELECT id, min_amount_minor FROM m_approvals.mod_approval_categories
                WHERE scope_type = $1 AND scope_id = $2 AND code = $3
                "#,
            )
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?;
            let (category_id, min_amount) = found.ok_or_else(|| {
                AppError::not_found("CATEGORY_NOT_FOUND", "Kategori approval tidak ditemukan.")
            })?;
            if amount_minor.is_some_and(|amount| amount < min_amount) {
                return Err(AppError::bad_request(
                    "CATEGORY_AMOUNT_BELOW_MINIMUM",
                    "Jumlah di bawah minimum kategori approval.",
                ));
            }
            Some(category_id)
        }
        // No explicit category: use the module's default category.
        None => ensure_default_category(&mut tx, scope_type, scope_id, module_code).await?,
    };

    sqlx::query(
        r#"
        INSERT INTO m_approvals.mod_approval_requests
            (id, scope_type, scope_id, module_code, entity_id, stage, requester_id, category_id, current_step)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 1)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(module_code)
    .bind(entity_id)
    .bind(stage.trim())
    .bind(auth.user_id)
    .bind(category_id)
    .execute(&mut *tx)
    .await?;

    ApprovalBridge::enqueue(
        &mut tx,
        &ApprovalEnvelope {
            module: module_code.to_string(),
            entity_id,
            requester_id: auth.user_id,
            stage: stage.trim().to_string(),
            decision: None,
            note: None,
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            event_id: Some(Uuid::now_v7()),
        },
    )
    .await?;

    // Approver tahap pertama menerima notifikasi (in-app/email/push).
    let approver_role: Option<String> = sqlx::query_scalar(
        "SELECT approver_role FROM m_approvals.mod_approval_steps
         WHERE category_id = $1 ORDER BY step_order LIMIT 1",
    )
    .bind(category_id)
    .fetch_optional(&mut *tx)
    .await?;
    let mut vars = serde_json::Map::new();
    vars.insert("stage".into(), serde_json::json!(stage_label(stage)));
    vars.insert(
        "module".into(),
        serde_json::json!(module_label(module_code)),
    );
    edutren_core::notifications::publish(
        state,
        &mut tx,
        edutren_core::notifications::NotifyEvent {
            scope_type,
            scope_id,
            user_id: None,
            role_code: Some(approver_role.as_deref().unwrap_or("INSTITUTION_ADMIN")),
            audience: "admin",
            kind: "ACTION",
            event_code: "approval.request.created",
            link: Some(&format!("/modules/approvals/inbox/{id}")),
            dedupe_key: Some(&format!("approval-created:{id}")),
            vars,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(id)
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<ApprovalRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let module = parse_module(&req.module_code)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    ensure_entity(&mut tx, &auth, module, req.entity_id).await?;
    tx.commit().await?;
    let id = issue_request_with_category(
        &state,
        &auth,
        &req.module_code,
        req.entity_id,
        &req.stage,
        req.category_code.as_deref(),
        req.amount_minor,
    )
    .await?;
    let row = sqlx::query_as::<_, ApprovalRow>(
        r#"
        SELECT id, module_code, entity_id, stage, status, decision_note, created_at
        FROM m_approvals.mod_approval_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn decide(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DecideRequest>,
) -> Result<Json<ApiResponse<ApprovalRow>>, AppError> {
    let decision = validate_decision(&req.decision)?;
    let row = decide_request(&state, &auth, id, &decision, req.note.as_deref()).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub fn validate_decision(decision: &str) -> Result<String, AppError> {
    let decision = decision.trim().to_uppercase();
    if !matches!(decision.as_str(), "APPROVED" | "REJECTED" | "REVISE") {
        return Err(AppError::bad_request(
            "INVALID_DECISION",
            "Keputusan harus APPROVED, REJECTED, atau REVISE.",
        ));
    }
    Ok(decision)
}

/// Approval decision core. Used by the endpoint and source modules so the
/// step/role ordering rules are not duplicated. Effects on the source module are queued to the
/// outbox only when the decision is final (APPROVED/REJECTED).
pub async fn decide_request(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    decision: &str,
    note: Option<&str>,
) -> Result<ApprovalRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let approval: Option<ApprovalState> = sqlx::query_as::<_, ApprovalState>(
        r#"
        SELECT status, category_id, current_step, requester_id, module_code, entity_id, stage
        FROM m_approvals.mod_approval_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let approval = approval.ok_or_else(|| {
        AppError::not_found(
            "APPROVAL_NOT_PENDING",
            "Permintaan tidak ditemukan atau sudah diputuskan.",
        )
    })?;
    if approval.status != "PENDING" {
        return Err(AppError::not_found(
            "APPROVAL_NOT_PENDING",
            "Permintaan tidak ditemukan atau sudah diputuskan.",
        ));
    }
    ensure_distinct_approver(approval.requester_id, auth.user_id)?;

    let total_steps = match approval.category_id {
        Some(category_id) => {
            let steps = sqlx::query_as::<_, StepRow>(
                r#"
                SELECT id, category_id, step_order, approver_role
                FROM m_approvals.mod_approval_steps WHERE category_id = $1 ORDER BY step_order
                "#,
            )
            .bind(category_id)
            .fetch_all(&mut *tx)
            .await?;
            let step = steps
                .get(usize::try_from(approval.current_step - 1).unwrap_or(usize::MAX))
                .ok_or_else(|| AppError::Internal("Approval step tidak ditemukan.".into()))?;
            if !role_matches_step(auth.role_code.as_deref(), step_role_for(step)) {
                return Err(AppError::forbidden(
                    "APPROVAL_STEP_ORDER",
                    Some("BR-GOV-01"),
                    "Bukan giliran peran Anda pada alur approval ini.",
                ));
            }
            Some(steps.len())
        }
        None => None,
    };
    let (status, current_step) = resolve_decision(decision, approval.current_step, total_steps);

    sqlx::query(
        r#"
        UPDATE m_approvals.mod_approval_requests
        SET status = $1, decision_note = $2, decided_by = $3, decided_at = NOW(), current_step = $4
        WHERE id = $5 AND scope_type = $6 AND scope_id = $7
        "#,
    )
    .bind(status)
    .bind(note.map(str::trim).filter(|s| !s.is_empty()))
    .bind(auth.user_id)
    .bind(current_step)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;

    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_approval_requests",
            entity_id: id,
            action: "DECIDE",
            before_state: Some(serde_json::json!({
                "status": approval.status,
                "current_step": approval.current_step,
            })),
            after_state: Some(serde_json::json!({
                "status": status,
                "current_step": current_step,
                "decision": decision,
            })),
            ip_address: None,
        },
    )
    .await?;

    // Generic CRUD changes (with a `payload`) are applied above, not through the worker;
    // outbox events are only for source module actions that have a decision handler.
    let staged = sqlx::query_scalar::<_, bool>(
        "SELECT payload IS NOT NULL FROM m_approvals.mod_approval_requests
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or(false);
    // The source module hears the final outcome, and that its record must be repaired first.
    if !staged && matches!(status, "APPROVED" | "REJECTED" | "REVISION_REQUESTED") {
        ApprovalBridge::enqueue(
            &mut tx,
            &ApprovalEnvelope {
                module: approval.module_code.clone(),
                entity_id: approval.entity_id,
                requester_id: approval.requester_id,
                stage: approval.stage.clone(),
                decision: Some(decision.to_string()),
                note: note.map(str::to_string),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                event_id: Some(Uuid::now_v7()),
            },
        )
        .await?;
    }

    // The requester is notified of every stage decision.
    let mut vars = serde_json::Map::new();
    vars.insert(
        "stage".into(),
        serde_json::json!(stage_label(&approval.stage)),
    );
    vars.insert(
        "module".into(),
        serde_json::json!(module_label(&approval.module_code)),
    );
    vars.insert("status".into(), serde_json::json!(status_label(status)));
    edutren_core::notifications::publish(
        state,
        &mut tx,
        edutren_core::notifications::NotifyEvent {
            scope_type,
            scope_id,
            user_id: Some(approval.requester_id),
            role_code: None,
            audience: "admin",
            kind: "INFO",
            event_code: "approval.request.decided",
            link: Some(&format!("/modules/approvals/requests/{id}")),
            dedupe_key: Some(&format!("approval-decided:{id}:{status}:{current_step}")),
            vars,
        },
    )
    .await?;

    tx.commit().await?;

    // Held generic CRUD changes (`202`) are applied after the decision is recorded.
    // If applying fails, the request is already APPROVED; the user can make the change again
    // (changes are idempotent per id) or cancel through the module's flow. The effect stays
    // atomic inside the `apply_staged_change` transaction.
    if staged && status == "APPROVED" {
        let _ = apply_crud_effect(state, auth, id, decision).await?;
    }

    let row = sqlx::query_as::<_, ApprovalRow>(
        r#"
        SELECT id, module_code, entity_id, stage, status, decision_note, created_at
        FROM m_approvals.mod_approval_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(row)
}

/// Apply a held generic CRUD change on an approval request.
///
/// Returns `Some(applied)` when the request came from the generic path
/// (`payload` set), `None` for other modules' requests. The original requester is used
/// as the actor so the audit records the person who submitted it, not the approver.
async fn apply_crud_effect(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    decision: &str,
) -> Result<Option<bool>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let Some((module_code, entity_id, action, payload, requester_id)) = sqlx::query_as::<
        _,
        (
            String,
            Uuid,
            Option<String>,
            Option<serde_json::Value>,
            Uuid,
        ),
    >(
        r#"
            SELECT module_code, entity_id, action, payload, requester_id
            FROM m_approvals.mod_approval_requests
            WHERE id = $1 AND scope_type = $2 AND scope_id = $3
            "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    else {
        return Ok(None);
    };
    let (Some(action), Some(payload)) = (action, payload) else {
        return Ok(None);
    };
    let Some(table) = payload.get("table").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };
    if decision != "APPROVED" {
        return Ok(Some(false));
    }
    let actor = AuthContext::system(requester_id, auth.foundation_id, auth.institution_id);
    let applied = crud_effects::apply_staged_change(
        state,
        &actor,
        &module_code,
        table,
        &action,
        entity_id,
        &payload,
    )
    .await?;
    Ok(Some(applied))
}

/// The requester cancels a request that has not been decided yet.
pub async fn cancel(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    body: axum::body::Bytes,
) -> Result<Json<ApiResponse<ApprovalRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let reason = edutren_core::input::note_in_body(&body, "reason", 500)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let current: Option<String> = sqlx::query_scalar(
        r#"
        SELECT status FROM m_approvals.mod_approval_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND requester_id = $4
        FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(current) =
        current.filter(|status| matches!(status.as_str(), "PENDING" | "REVISION_REQUESTED"))
    else {
        return Err(AppError::conflict(
            "APPROVAL_NOT_CANCELLABLE",
            None,
            "Hanya pemohon dapat membatalkan permintaan yang masih berjalan.",
        ));
    };
    sqlx::query(
        r#"
        UPDATE m_approvals.mod_approval_requests
        SET status = 'CANCELLED', decision_note = COALESCE($4, decision_note)
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&reason)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_approval_requests",
            entity_id: id,
            action: "CANCEL",
            before_state: Some(serde_json::json!({ "status": current })),
            after_state: Some(serde_json::json!({ "status": "CANCELLED", "reason": reason })),
            ip_address: None,
        },
    )
    .await?;
    tell_source(&mut tx, &auth, id, "CANCELLED").await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, ApprovalRow>(
        r#"
        SELECT id, module_code, entity_id, stage, status, decision_note, created_at
        FROM m_approvals.mod_approval_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

/// BR-GOV-01: after a REVISE decision the requester restarts the workflow at step one.
pub async fn resubmit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    body: axum::body::Bytes,
) -> Result<Json<ApiResponse<ApprovalRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    // The approver reads what was repaired in the place of their own earlier note.
    let repaired = edutren_core::input::note_in_body(&body, "note", 500)?
        .map(|note| format!("Perbaikan: {note}"));
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let found: Option<(String, Uuid)> = sqlx::query_as(
        r#"
        SELECT status, requester_id FROM m_approvals.mod_approval_requests
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, requester_id) = found.ok_or_else(|| {
        AppError::not_found("APPROVAL_NOT_FOUND", "Permintaan approval tidak ditemukan.")
    })?;
    if requester_id != auth.user_id {
        return Err(AppError::forbidden(
            "APPROVAL_RESUBMIT_FORBIDDEN",
            Some("BR-GOV-01"),
            "Hanya pemohon yang dapat mengirim ulang permintaan.",
        ));
    }
    if status != "REVISION_REQUESTED" {
        return Err(AppError::conflict(
            "APPROVAL_NOT_IN_REVISION",
            None,
            "Permintaan tidak sedang menunggu revisi.",
        ));
    }

    sqlx::query(
        r#"
        UPDATE m_approvals.mod_approval_requests
        SET status = 'PENDING', current_step = 1, decision_note = $4,
            decided_by = NULL, decided_at = NULL
        WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&repaired)
    .execute(&mut *tx)
    .await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_approval_requests",
            entity_id: id,
            action: "RESUBMIT",
            before_state: Some(serde_json::json!({ "status": "REVISION_REQUESTED" })),
            after_state: Some(
                serde_json::json!({ "status": "PENDING", "current_step": 1, "note": repaired }),
            ),
            ip_address: None,
        },
    )
    .await?;
    tell_source(&mut tx, &auth, id, "RESUBMITTED").await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, ApprovalRow>(
        r#"
        SELECT id, module_code, entity_id, stage, status, decision_note, created_at
        FROM m_approvals.mod_approval_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub struct ApprovalPortImpl;

impl edutren_core::ports::ApprovalPort for ApprovalPortImpl {
    #[allow(clippy::too_many_arguments)]
    fn create_request<'a>(
        &'a self,
        state: &'a AppState,
        auth: &'a AuthContext,
        module_code: &'a str,
        entity_id: Uuid,
        stage: &'a str,
        category_code: Option<&'a str>,
        title: &'a str,
    ) -> edutren_core::ports::PortFuture<'a, Uuid> {
        Box::pin(async move {
            let id = issue_request_with_category(
                state,
                auth,
                module_code,
                entity_id,
                stage,
                category_code,
                None,
            )
            .await?;
            describe_request(state, auth, id, title).await?;
            Ok(id)
        })
    }

    fn decide<'a>(
        &'a self,
        state: &'a AppState,
        auth: &'a AuthContext,
        request_id: Uuid,
        decision: &'a str,
        note: Option<&'a str>,
    ) -> edutren_core::ports::PortFuture<'a, String> {
        Box::pin(async move {
            Ok(decide_request(state, auth, request_id, decision, note)
                .await?
                .status)
        })
    }

    fn withdraw<'a>(
        &'a self,
        state: &'a AppState,
        auth: &'a AuthContext,
        request_id: Uuid,
        reason: &'a str,
    ) -> edutren_core::ports::PortFuture<'a, ()> {
        Box::pin(withdraw_request(state, auth, request_id, reason))
    }
}

/// Closes an open request because its record was taken back in the source module. The source
/// module already knows, so nothing is queued for it.
async fn withdraw_request(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    reason: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let closed = sqlx::query(
        "UPDATE m_approvals.mod_approval_requests SET status = 'CANCELLED', decision_note = $4
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND status IN ('PENDING', 'REVISION_REQUESTED')",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(reason)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if closed > 0 {
        AuditRecorder::record(
            &mut tx,
            AuditEntry {
                actor_user_id: Some(auth.user_id),
                foundation_id: auth.foundation_id,
                institution_id: auth.institution_id,
                entity_table: "mod_approval_requests",
                entity_id: id,
                action: "CANCEL",
                before_state: None,
                after_state: Some(serde_json::json!({ "status": "CANCELLED", "reason": reason })),
                ip_address: auth.client_ip.as_deref(),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Tells the source module that the requester took a request back or sent it in again, so its
/// record does not keep waiting for a decision that will never come.
async fn tell_source(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    outcome: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let source: Option<(String, Uuid, String, Uuid)> = sqlx::query_as(
        "SELECT module_code, entity_id, stage, requester_id
         FROM m_approvals.mod_approval_requests
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND payload IS NULL",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((module, entity_id, stage, requester_id)) = source else {
        return Ok(());
    };
    ApprovalBridge::enqueue(
        tx,
        &ApprovalEnvelope {
            module,
            entity_id,
            requester_id,
            stage,
            decision: Some(outcome.to_string()),
            note: None,
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            event_id: Some(Uuid::now_v7()),
        },
    )
    .await
    .map(|_| ())
}

/// Registers the approval queue port for other modules (e.g. `mod-letters`).
pub fn register_ports() {
    edutren_core::ports::register_approval_port(std::sync::Arc::new(ApprovalPortImpl));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_read_as_rupiah() {
        assert_eq!(rupiah(15_000_000), "Rp150.000");
        assert_eq!(rupiah(123_456_789), "Rp1.234.567,89");
        assert_eq!(rupiah(50_000), "Rp500");
        assert_eq!(rupiah(-100_000), "-Rp1.000");
    }

    #[test]
    fn rejects_unknown_module_code() {
        assert!(ModuleCode::parse("unknown").is_none());
        assert!(ModuleCode::parse("employees").is_some());
    }

    #[test]
    fn requester_cannot_approve_own_request() {
        let me = Uuid::now_v7();
        assert!(ensure_distinct_approver(me, me).is_err());
        assert!(ensure_distinct_approver(me, Uuid::now_v7()).is_ok());
    }

    #[test]
    fn decision_values_are_lowercase_safe() {
        assert_eq!(" approved ".trim().to_uppercase(), "APPROVED");
        assert_eq!(" revise ".trim().to_uppercase(), "REVISE");
    }

    #[test]
    fn step_role_for_returns_step_role() {
        let step = StepRow {
            id: Uuid::nil(),
            category_id: Uuid::nil(),
            step_order: 2,
            approver_role: "FINANCE_MANAGER".to_string(),
        };
        assert_eq!(step_role_for(&step), "FINANCE_MANAGER");
    }

    #[test]
    fn role_matches_step_ignores_case_and_surrounding_space() {
        assert!(role_matches_step(
            Some(" finance_manager "),
            "FINANCE_MANAGER"
        ));
        assert!(!role_matches_step(Some("STAFF"), "FINANCE_MANAGER"));
        assert!(!role_matches_step(None, "FINANCE_MANAGER"));
    }

    #[test]
    fn advance_step_stops_at_last_step() {
        assert_eq!(advance_step(1, 3), (2, false));
        assert_eq!(advance_step(2, 3), (3, false));
        assert_eq!(advance_step(3, 3), (3, true));
    }

    #[test]
    fn resolve_decision_enforces_sequential_quorum() {
        assert_eq!(resolve_decision("APPROVED", 1, Some(3)), ("PENDING", 2));
        assert_eq!(resolve_decision("APPROVED", 3, Some(3)), ("APPROVED", 3));
        assert_eq!(resolve_decision("REJECTED", 2, Some(3)), ("REJECTED", 2));
        assert_eq!(
            resolve_decision("REVISE", 2, Some(3)),
            ("REVISION_REQUESTED", 1)
        );
        assert_eq!(resolve_decision("APPROVED", 1, None), ("APPROVED", 1));
    }

    #[test]
    fn stage_and_module_labels_replace_raw_codes() {
        assert_eq!(stage_label("SK_REVIEW"), "SK pegawai");
        assert_eq!(stage_label(" sk_review "), "SK pegawai");
        assert_eq!(stage_label("EDIT"), "perubahan data");
        assert_eq!(module_label("employees"), "Pegawai");
        assert_eq!(module_label("time_off"), "Cuti");
    }

    #[test]
    fn status_label_reads_as_a_sentence() {
        assert_eq!(status_label("APPROVED"), "disetujui");
        assert_eq!(status_label(" rejected "), "ditolak");
        assert_eq!(
            status_label("REVISION_REQUESTED"),
            "dikembalikan untuk revisi"
        );
        assert_eq!(status_label("PENDING"), "disetujui sebagian");
    }
}

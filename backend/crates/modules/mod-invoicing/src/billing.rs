//! Endpoints for billing items: a charge, its recipients, and its issue schedule.
//!
//! The rules live in `edutren_core::billing`; this file checks permission, takes the scope from
//! the token, and reads or writes the item rows. A treasurer of a Foundation manages Foundation
//! items for its institutions, a treasurer of an institution only that institution's items.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::{
    billing::{self, Audience, BillingItem, ITEM_COLUMNS, Issued, Recipient, Schedule, Trigger},
    db::begin_system_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    scheduler::jobs::local_date,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, AuditEntry, AuditRecorder, KeysetQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// Names shown in a preview; the totals always cover every recipient.
const PREVIEW_NAMES: usize = 100;
const SEARCH_LIMIT: i64 = 20;
/// Rp100 billion per bill, far above any school fee, keeps totals inside `BIGINT`.
const MAX_AMOUNT_MINOR: i64 = 10_000_000_000_000;

#[derive(Debug, Deserialize)]
pub struct BillingItemRequest {
    pub name: String,
    pub amount_minor: i64,
    pub audience: Audience,
    pub schedule: Schedule,
    pub due_days: i32,
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    pub audience: Audience,
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct StudentSearch {
    pub q: String,
}

#[derive(Debug, Serialize)]
pub struct BillingItemDto {
    pub id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    pub audience: Audience,
    pub schedule: Schedule,
    pub due_days: i32,
    pub status: String,
    pub next_run_on: Option<NaiveDate>,
    pub last_run_on: Option<NaiveDate>,
    /// Bills made from this item, without voided ones.
    pub invoice_count: i64,
    pub billed_minor: i64,
    pub paid_minor: i64,
}

#[derive(Debug, FromRow)]
struct ItemWithTotals {
    #[sqlx(flatten)]
    item: BillingItem,
    invoice_count: i64,
    billed_minor: i64,
    paid_minor: i64,
}

impl TryFrom<ItemWithTotals> for BillingItemDto {
    type Error = AppError;

    fn try_from(row: ItemWithTotals) -> Result<Self, AppError> {
        let schedule = row.item.schedule()?;
        Ok(Self {
            id: row.item.id,
            name: row.item.name,
            amount_minor: row.item.amount_minor,
            audience: row.item.audience.0,
            schedule,
            due_days: row.item.due_days,
            status: row.item.status,
            next_run_on: row.item.next_run_on,
            last_run_on: row.item.last_run_on,
            invoice_count: row.invoice_count,
            billed_minor: row.billed_minor,
            paid_minor: row.paid_minor,
        })
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct RunRow {
    pub id: Uuid,
    pub billing_period: String,
    pub title: String,
    pub invoice_count: i32,
    pub total_minor: i64,
    pub automatic: bool,
    pub last_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct StudentName {
    pub student_id: Uuid,
    pub full_name: String,
}

#[derive(Debug, Serialize)]
pub struct BillingItemDetail {
    #[serde(flatten)]
    pub item: BillingItemDto,
    pub runs: Vec<RunRow>,
    /// Names of the students added or left out by hand.
    pub students: Vec<StudentName>,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub count: usize,
    pub institutions: Vec<PreviewInstitution>,
    pub recipients: Vec<Recipient>,
    pub skipped_institutions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct PreviewInstitution {
    pub id: Uuid,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Serialize, FromRow)]
pub struct IssuedInvoiceRow {
    pub id: Uuid,
    pub invoice_number: String,
    pub student_id: Uuid,
    pub title: Option<String>,
    pub institution_name: String,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub due_on: Option<NaiveDate>,
    pub status: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/billing-options", get(options))
        .route("/billing-students", get(search_students))
        .route("/billing-items", get(list).post(create))
        .route("/billing-items/preview", post(preview))
        .route("/billing-items/{id}", get(detail).put(update))
        .route("/billing-items/{id}/status", post(set_status))
        .route("/billing-items/{id}/issue", post(issue_now))
        .route("/billing-items/{id}/invoices", get(invoices))
}

fn totals_query(filter: &str) -> String {
    format!(
        "SELECT b.*, t.invoice_count, t.billed_minor, t.paid_minor
         FROM (SELECT {ITEM_COLUMNS} FROM m_invoicing.mod_billing_items
               WHERE scope_type = $1 AND scope_id = $2 {filter}) b
         CROSS JOIN LATERAL (
             SELECT COUNT(*) AS invoice_count,
                    COALESCE(SUM(i.total_minor), 0)::BIGINT AS billed_minor,
                    COALESCE(SUM(i.paid_minor), 0)::BIGINT AS paid_minor
             FROM m_invoicing.mod_invoices i
             WHERE i.billing_item_id = b.id AND i.status <> 'VOID') t
         ORDER BY b.id DESC"
    )
}

async fn options(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<billing::AudienceOptions>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let options = billing::audience_options(&mut tx, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(options)))
}

async fn search_students(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(search): Query<StudentSearch>,
) -> Result<Json<ApiResponse<Vec<Recipient>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let query = search.q.trim();
    if query.chars().count() < 2 {
        return Ok(Json(ApiResponse::new(Vec::new())));
    }
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows = billing::search_students(&mut tx, scope_type, scope_id, query, SEARCH_LIMIT).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<BillingItemDto>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows: Vec<ItemWithTotals> = sqlx::query_as(&totals_query(
        "AND ($3::uuid IS NULL OR id < $3) ORDER BY id DESC LIMIT $4",
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let rows = rows
        .into_iter()
        .map(BillingItemDto::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

async fn load_dto(
    conn: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
) -> Result<BillingItemDto, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row: Option<ItemWithTotals> = sqlx::query_as(&totals_query("AND id = $3"))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(id)
        .fetch_optional(conn)
        .await?;
    row.ok_or_else(|| {
        AppError::not_found("BILLING_ITEM_NOT_FOUND", "Item tagihan tidak ditemukan.")
    })?
    .try_into()
}

async fn detail(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<BillingItemDetail>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let item = load_dto(&mut tx, &auth, id).await?;
    let runs = sqlx::query_as(
        "SELECT id, billing_period, title, invoice_count, total_minor, automatic, last_error,
                updated_at
         FROM m_invoicing.mod_billing_runs
         WHERE billing_item_id = $1 AND scope_type = $2 AND scope_id = $3
         ORDER BY updated_at DESC, id DESC LIMIT 60",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = item
        .audience
        .student_ids
        .iter()
        .chain(&item.audience.excluded_student_ids)
        .copied()
        .collect();
    let students = billing::student_names(&mut tx, scope_type, scope_id, &ids)
        .await?
        .into_iter()
        .map(|(student_id, full_name)| StudentName {
            student_id,
            full_name,
        })
        .collect();
    tx.commit().await?;
    Ok(Json(ApiResponse::new(BillingItemDetail {
        item,
        runs,
        students,
    })))
}

async fn preview(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PreviewRequest>,
) -> Result<Json<ApiResponse<Preview>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    req.audience.validate()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let (mut rows, skipped_institutions) =
        billing::recipients(&mut tx, scope_type, scope_id, &req.audience).await?;
    tx.commit().await?;
    let count = rows.len();
    let mut institutions: Vec<PreviewInstitution> = Vec::new();
    for row in &rows {
        match institutions.last_mut() {
            Some(last) if last.id == row.institution_id => last.count += 1,
            _ => institutions.push(PreviewInstitution {
                id: row.institution_id,
                name: row.institution_name.clone(),
                count: 1,
            }),
        }
    }
    rows.truncate(PREVIEW_NAMES);
    Ok(Json(ApiResponse::new(Preview {
        count,
        institutions,
        recipients: rows,
        skipped_institutions,
    })))
}

struct ValidItem {
    name: String,
    amount_minor: i64,
    audience: Audience,
    schedule: Schedule,
    due_days: i32,
}

fn validated(req: BillingItemRequest) -> Result<ValidItem, AppError> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(AppError::bad_request(
            "BILLING_NAME_INVALID",
            "Nama item tagihan wajib diisi, paling banyak 120 karakter.",
        ));
    }
    if !(1..=MAX_AMOUNT_MINOR).contains(&req.amount_minor) {
        return Err(AppError::bad_request(
            "BILLING_AMOUNT_INVALID",
            "Nominal harus lebih dari Rp0 dan paling banyak Rp100 miliar.",
        ));
    }
    if !(0..=365).contains(&req.due_days) {
        return Err(AppError::bad_request(
            "BILLING_DUE_DAYS_INVALID",
            "Jatuh tempo diisi 0 sampai 365 hari setelah terbit.",
        ));
    }
    req.audience.validate()?;
    Ok(ValidItem {
        name,
        amount_minor: req.amount_minor,
        audience: req.audience,
        schedule: req.schedule.normalized()?,
        due_days: req.due_days,
    })
}

/// The next issue date from `from`, or an error when a scheduled item has none left.
fn next_run(schedule: &Schedule, from: NaiveDate) -> Result<Option<NaiveDate>, AppError> {
    let next = schedule.next_on_or_after(from);
    if next.is_none() && schedule.kind != billing::ScheduleKind::Manual {
        return Err(AppError::bad_request(
            "BILLING_SCHEDULE_PAST",
            "Jadwal ini tidak punya tanggal terbit lagi mulai hari ini. Ubah tanggalnya.",
        ));
    }
    Ok(next)
}

/// Today, or the day after the last issue when today's bills are already out.
fn earliest_next(item: &BillingItem, today: NaiveDate) -> NaiveDate {
    item.last_run_on
        .map_or(today, |last| today.max(last + chrono::Duration::days(1)))
}

async fn audit(
    conn: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
    action: &str,
    before: Option<&BillingItemDto>,
    after: &BillingItemDto,
) -> Result<(), AppError> {
    AuditRecorder::record(
        conn,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_billing_items",
            entity_id: id,
            action,
            before_state: AuditRecorder::to_json_opt(before),
            after_state: AuditRecorder::to_json_opt(Some(after)),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BillingItemRequest>,
) -> Result<Json<ApiResponse<BillingItemDto>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let item = validated(req)?;
    let next = next_run(&item.schedule, local_date(Utc::now()))?;
    let id = Uuid::now_v7();
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "INSERT INTO m_invoicing.mod_billing_items
            (id, scope_type, scope_id, name, amount_minor, audience, schedule_kind, starts_on,
             ends_on, weekdays, run_dates, due_days, next_run_on, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&item.name)
    .bind(item.amount_minor)
    .bind(sqlx::types::Json(&item.audience))
    .bind(item.schedule.kind.as_str())
    .bind(item.schedule.starts_on)
    .bind(item.schedule.ends_on)
    .bind(&item.schedule.weekdays)
    .bind(&item.schedule.run_dates)
    .bind(item.due_days)
    .bind(next)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    let dto = load_dto(&mut tx, &auth, id).await?;
    audit(&mut tx, &auth, id, "BILLING_ITEM_CREATED", None, &dto).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(dto)))
}

/// Replaces the item. Bills that are already out keep their amount and recipient.
async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<BillingItemRequest>,
) -> Result<Json<ApiResponse<BillingItemDto>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let item = validated(req)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let current = billing::lock_item(&mut tx, scope_type, scope_id, id).await?;
    if current.status == "ENDED" {
        return Err(ended());
    }
    let next = next_run(
        &item.schedule,
        earliest_next(&current, local_date(Utc::now())),
    )?;
    let before = load_dto(&mut tx, &auth, id).await?;
    sqlx::query(
        "UPDATE m_invoicing.mod_billing_items
         SET name = $4, amount_minor = $5, audience = $6, schedule_kind = $7, starts_on = $8,
             ends_on = $9, weekdays = $10, run_dates = $11, due_days = $12, next_run_on = $13,
             updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&item.name)
    .bind(item.amount_minor)
    .bind(sqlx::types::Json(&item.audience))
    .bind(item.schedule.kind.as_str())
    .bind(item.schedule.starts_on)
    .bind(item.schedule.ends_on)
    .bind(&item.schedule.weekdays)
    .bind(&item.schedule.run_dates)
    .bind(item.due_days)
    .bind(next)
    .execute(&mut *tx)
    .await?;
    let dto = load_dto(&mut tx, &auth, id).await?;
    audit(
        &mut tx,
        &auth,
        id,
        "BILLING_ITEM_UPDATED",
        Some(&before),
        &dto,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(dto)))
}

fn ended() -> AppError {
    AppError::conflict(
        "BILLING_ITEM_ENDED",
        None,
        "Item tagihan ini sudah berakhir. Buat item baru untuk menagih lagi.",
    )
}

/// Pause, resume, or end. Resuming continues from today: dates that passed while the item was
/// paused are not billed.
async fn set_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusRequest>,
) -> Result<Json<ApiResponse<BillingItemDto>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let status = req.status.trim().to_ascii_uppercase();
    if !matches!(status.as_str(), "ACTIVE" | "PAUSED" | "ENDED") {
        return Err(AppError::bad_request(
            "BILLING_STATUS_INVALID",
            "Status harus ACTIVE, PAUSED, atau ENDED.",
        ));
    }
    let mut tx = begin_system_tx(&state.pool).await?;
    let current = billing::lock_item(&mut tx, scope_type, scope_id, id).await?;
    if current.status == "ENDED" {
        return Err(ended());
    }
    let next = match status.as_str() {
        "ACTIVE" if current.status == "PAUSED" => next_run(
            &current.schedule()?,
            earliest_next(&current, local_date(Utc::now())),
        )?,
        "ENDED" => None,
        _ => current.next_run_on,
    };
    let before = load_dto(&mut tx, &auth, id).await?;
    sqlx::query(
        "UPDATE m_invoicing.mod_billing_items
         SET status = $4, next_run_on = $5, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&status)
    .bind(next)
    .execute(&mut *tx)
    .await?;
    let dto = load_dto(&mut tx, &auth, id).await?;
    audit(
        &mut tx,
        &auth,
        id,
        "BILLING_ITEM_STATUS",
        Some(&before),
        &dto,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(dto)))
}

/// Issues by hand. An item without a schedule bills everyone in its audience who has no bill
/// from it yet. A scheduled item only fills in its latest period, for students who joined later.
async fn issue_now(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Issued>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let today = local_date(Utc::now());
    let mut tx = begin_system_tx(&state.pool).await?;
    let item = billing::lock_item(&mut tx, scope_type, scope_id, id).await?;
    if item.status == "ENDED" {
        return Err(ended());
    }
    let manual = item.schedule()?.kind == billing::ScheduleKind::Manual;
    let issued_on = if manual {
        today
    } else {
        item.last_run_on.ok_or_else(|| {
            AppError::conflict(
                "BILLING_NOT_ISSUED_YET",
                None,
                "Item ini belum pernah terbit. Tagihan pertama terbit otomatis sesuai jadwal.",
            )
        })?
    };
    let issued = billing::issue(
        &mut tx,
        &item,
        issued_on,
        today,
        Trigger::User(auth.user_id),
    )
    .await?;
    if manual {
        sqlx::query(
            "UPDATE m_invoicing.mod_billing_items SET last_run_on = $4, updated_at = NOW()
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(today)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(issued)))
}

async fn invoices(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<IssuedInvoiceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows: Vec<IssuedInvoiceRow> = sqlx::query_as(
        "SELECT i.id, i.invoice_number, i.student_id, i.title, c.name AS institution_name,
                i.total_minor, i.paid_minor, i.due_on, i.status
         FROM m_invoicing.mod_invoices i
         JOIN core_institutions c ON c.id = i.scope_id
         WHERE i.billing_item_id = (
                   SELECT b.id FROM m_invoicing.mod_billing_items b
                   WHERE b.id = $1 AND b.scope_type = $2 AND b.scope_id = $3)
           AND ($4::uuid IS NULL OR i.id < $4)
         ORDER BY i.id DESC LIMIT $5",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

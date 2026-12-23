//! Cashier shifts: one drawer, one cashier. Sales land in the cashier's open shift, so the money
//! that should be in the drawer is known when it is counted.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::begin_tenant_tx,
    input::{field_error, optional_text},
    middleware::AuthContext,
    permissions::{Permission, auth_grants, require_any_permission, require_permission},
    rbac::FeatureAction,
    records::{Records, id_of, require_status, uuid_in},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, KeysetQuery, PaginatedResponse,
    journal::{JournalEntryLine, post_journal_in_tx},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::store::money;

const SHIFTS: Records = Records {
    module: "pos",
    table: "pos_shifts",
    stamped: true,
    duplicate: ALREADY_OPEN,
};
const ALREADY_OPEN: &str = "Shift Anda sebelumnya masih terbuka. Tutup dulu sebelum membuka lagi.";

#[derive(Debug, Serialize, FromRow)]
pub struct ShiftRow {
    pub id: Uuid,
    pub outlet_id: Uuid,
    pub cashier_user_id: Uuid,
    pub opening_cash_minor: i64,
    pub sales_total_minor: i64,
    pub status: String,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    /// Opening cash plus the cash sales of this shift.
    pub expected_cash_minor: i64,
    pub closing_cash_minor: Option<i64>,
    pub difference_minor: Option<i64>,
    pub deposited_minor: Option<i64>,
    pub note: Option<String>,
    /// Sales of this shift that were voided after it was closed.
    pub voided_total_minor: i64,
    /// The part of those that was paid in cash, so it is handed back out of this shift's money.
    pub voided_cash_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct OpenShiftRequest {
    pub outlet_id: Uuid,
    pub opening_cash_minor: Option<i64>,
}

#[derive(Serialize)]
struct OpenValues {
    outlet_id: Uuid,
    cashier_user_id: Uuid,
    opening_cash_minor: i64,
    expected_cash_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct CloseShiftRequest {
    /// Money counted in the drawer.
    pub closing_cash_minor: i64,
    /// Handed over right away; left out when that happens later.
    pub deposited_minor: Option<i64>,
    /// Required when the drawer does not match the sales.
    pub note: Option<String>,
}

#[derive(Serialize)]
struct CloseValues {
    status: &'static str,
    closed_at: DateTime<Utc>,
    closing_cash_minor: i64,
    difference_minor: i64,
    deposited_minor: Option<i64>,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DepositShiftRequest {
    pub deposited_minor: i64,
}

#[derive(Serialize)]
struct DepositValues {
    status: &'static str,
    deposited_minor: i64,
}

#[derive(Serialize)]
struct StatusValues {
    status: &'static str,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/shifts", get(list_shifts).post(open_shift))
        .route("/shifts/current", get(current_shift))
        .route("/shifts/{id}", get(show_shift))
        .route("/shifts/{id}/close", post(close_shift))
        .route("/shifts/{id}/deposit", post(deposit_shift))
        .route("/shifts/{id}/verify", post(verify_shift))
}

const READERS: &[Permission] = &[
    Permission::StoreSell,
    Permission::StoreManage,
    Permission::FinanceRead,
];

async fn list_shifts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ShiftRow>>, AppError> {
    require_any_permission(&auth, READERS)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, ShiftRow>(
        "SELECT id, outlet_id, cashier_user_id, opening_cash_minor, sales_total_minor, status, opened_at, closed_at, expected_cash_minor, closing_cash_minor, difference_minor, deposited_minor, note, voided_total_minor, voided_cash_minor FROM m_pos.pos_shifts
         WHERE scope_type = $1 AND scope_id = $2 AND ($3::uuid IS NULL OR (opened_at, id) < (SELECT opened_at, id FROM m_pos.pos_shifts WHERE id = $3))
        ORDER BY opened_at DESC, id DESC LIMIT $4",
    )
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

/// The caller's own open shift, or `null`.
async fn current_shift(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Option<ShiftRow>>>, AppError> {
    require_any_permission(&auth, READERS)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = sqlx::query_as::<_, ShiftRow>(
        "SELECT id, outlet_id, cashier_user_id, opening_cash_minor, sales_total_minor, status, opened_at, closed_at, expected_cash_minor, closing_cash_minor, difference_minor, deposited_minor, note, voided_total_minor, voided_cash_minor FROM m_pos.pos_shifts
         WHERE scope_type = $1 AND scope_id = $2 AND cashier_user_id = $3 AND status = 'OPEN'",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn show_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, READERS)?;
    SHIFTS.show(&state, &auth, id).await
}

async fn open_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<OpenShiftRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::StoreSell)?;
    let opening_cash = money(req.opening_cash_minor.unwrap_or(0), "opening_cash_minor")?;
    let mut tx = SHIFTS.begin(&state, &auth, FeatureAction::Create).await?;
    ensure_reference(
        &mut *tx,
        "m_pos.pos_outlets",
        "outlet_id",
        &auth,
        Some(req.outlet_id),
    )
    .await?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let selling: bool = sqlx::query_scalar(
        "SELECT status = 'OPEN' FROM m_pos.pos_outlets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.outlet_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if !selling {
        return Err(field_error(
            "outlet_id",
            "POS_OUTLET_CLOSED",
            "Outlet ini sedang ditutup. Pilih outlet yang dibuka.",
        ));
    }
    let row = SHIFTS
        .insert(
            &mut tx,
            &auth,
            &OpenValues {
                outlet_id: req.outlet_id,
                cashier_user_id: auth.user_id,
                opening_cash_minor: opening_cash,
                expected_cash_minor: opening_cash,
            },
        )
        .await
        .map_err(|error| match error {
            AppError::Conflict {
                code: "DUPLICATE_VALUE",
                ..
            } => AppError::conflict("POS_SHIFT_ALREADY_OPEN", None, ALREADY_OPEN),
            other => other,
        })?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Cashiers handle their own drawer; the shop manager may help with anyone's.
fn require_own_or_manager(auth: &AuthContext, shift: &Value) -> Result<(), AppError> {
    if auth.is_superadmin
        || auth_grants(auth, Permission::StoreManage)
        || uuid_in(shift, "cashier_user_id") == Some(auth.user_id)
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "POS_SHIFT_NOT_YOURS",
        None,
        "Ini shift kasir lain. Hanya kasirnya atau pengelola toko yang dapat menutup dan menyetornya.",
    ))
}

/// What is handed over cannot be more than what is left in the drawer: the counted money, less the
/// cash that went back to buyers since.
fn deposit(amount: i64, counted: i64, given_back: i64) -> Result<i64, AppError> {
    if (1..=counted - given_back).contains(&amount) {
        return Ok(amount);
    }
    Err(field_error(
        "deposited_minor",
        "POS_DEPOSIT_INVALID",
        if given_back > 0 {
            "Setoran harus lebih dari 0 dan tidak melebihi uang di laci setelah dikurangi penjualan yang dibatalkan."
        } else {
            "Setoran harus lebih dari 0 dan tidak melebihi uang yang dihitung di laci."
        },
    ))
}

async fn close_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<CloseShiftRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    let mut tx = SHIFTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = SHIFTS.lock(&mut tx, &auth, id).await?;
    require_own_or_manager(&auth, &before)?;
    require_status(&before, &["OPEN"], "Shift ini sudah ditutup.")?;
    let counted = money(req.closing_cash_minor, "closing_cash_minor")?;
    let note = optional_text(req.note.as_deref(), "note", 500)?;
    let difference = counted - before["expected_cash_minor"].as_i64().unwrap_or_default();
    if difference != 0 && note.is_none() {
        return Err(field_error(
            "note",
            "POS_SHIFT_NOTE_REQUIRED",
            if difference < 0 {
                "Uang di laci kurang dari catatan penjualan. Hitung ulang, atau tulis sebabnya di sini."
            } else {
                "Uang di laci lebih dari catatan penjualan. Hitung ulang, atau tulis sebabnya di sini."
            },
        ));
    }
    let deposited = req
        .deposited_minor
        .filter(|amount| *amount != 0)
        .map(|amount| deposit(amount, counted, 0))
        .transpose()?;
    let row = SHIFTS
        .update(
            &mut tx,
            &auth,
            &before,
            &CloseValues {
                status: if deposited.is_some() {
                    "DEPOSITED"
                } else {
                    "CLOSED"
                },
                closed_at: Utc::now(),
                closing_cash_minor: counted,
                difference_minor: difference,
                deposited_minor: deposited,
                note,
            },
        )
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn deposit_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DepositShiftRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreSell, Permission::StoreManage])?;
    let mut tx = SHIFTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = SHIFTS.lock(&mut tx, &auth, id).await?;
    require_own_or_manager(&auth, &before)?;
    require_status(
        &before,
        &["CLOSED"],
        "Setoran hanya dicatat sekali, setelah shift ditutup.",
    )?;
    let amount = |column: &str| before[column].as_i64().unwrap_or_default();
    let values = DepositValues {
        status: "DEPOSITED",
        deposited_minor: deposit(
            req.deposited_minor,
            amount("closing_cash_minor"),
            amount("voided_cash_minor"),
        )?,
    };
    let row = SHIFTS.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Someone other than the cashier agrees with the count. Only then is a difference booked.
async fn verify_shift(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::StoreManage, Permission::FinanceWrite])?;
    let mut tx = SHIFTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = SHIFTS.lock(&mut tx, &auth, id).await?;
    if uuid_in(&before, "cashier_user_id") == Some(auth.user_id) {
        return Err(AppError::forbidden(
            "POS_SHIFT_SELF_VERIFY",
            None,
            "Shift Anda sendiri diperiksa orang lain: pengelola toko, bendahara, atau admin.",
        ));
    }
    require_status(
        &before,
        &["CLOSED", "DEPOSITED"],
        "Hanya shift yang sudah ditutup dan belum diperiksa yang dapat diverifikasi.",
    )?;
    let row = SHIFTS
        .update(
            &mut tx,
            &auth,
            &before,
            &StatusValues { status: "VERIFIED" },
        )
        .await?;
    let difference = before["difference_minor"].as_i64().unwrap_or_default();
    let (debit, credit) = if difference < 0 {
        ("EXPENSE", "CASH")
    } else {
        ("CASH", "REVENUE")
    };
    let (scope_type, scope_id) = auth.active_module_scope()?;
    post_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        "pos_shift_difference",
        id_of(&before),
        "Selisih kas shift kasir",
        &JournalEntryLine::pair(debit, credit, difference.abs()),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// The cashier's open shift, held until the sale is saved. Goods of an outlet are only sold in a
/// shift of that outlet; a sale without shop goods joins the open shift if there is one.
pub(crate) async fn hold_own(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    outlet_id: Option<Uuid>,
) -> Result<Option<Uuid>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let shift: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, outlet_id FROM m_pos.pos_shifts
         WHERE scope_type = $1 AND scope_id = $2 AND cashier_user_id = $3 AND status = 'OPEN'
         FOR UPDATE",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.user_id)
    .fetch_optional(&mut **tx)
    .await?;
    match (shift, outlet_id) {
        (None, Some(_)) => Err(AppError::conflict(
            "POS_SHIFT_REQUIRED",
            None,
            "Buka shift kasir dulu sebelum menjual barang toko.",
        )),
        (Some((_, open_at)), Some(outlet)) if open_at != outlet => Err(AppError::conflict(
            "POS_SHIFT_OTHER_OUTLET",
            None,
            "Shift Anda terbuka di outlet lain. Tutup dulu, lalu buka shift di outlet ini.",
        )),
        (shift, _) => Ok(shift.map(|(id, _)| id)),
    }
}

/// Count a sale into the open shift that [`hold_own`] returned.
pub(crate) async fn count_sale(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    shift_id: Uuid,
    method: &str,
    amount_minor: i64,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_pos.pos_shifts
         SET sales_total_minor = sales_total_minor + $4,
             expected_cash_minor = expected_cash_minor + $5, updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'OPEN'",
    )
    .bind(shift_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(amount_minor)
    .bind(cash_part(method, amount_minor))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn cash_part(method: &str, amount_minor: i64) -> i64 {
    if method == "CASH" { amount_minor } else { 0 }
}

/// Take a voided sale out of its shift. A closed shift keeps the numbers its drawer was counted
/// with; what was voided since stands next to them.
pub(crate) async fn count_void(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    shift_id: Uuid,
    method: &str,
    amount_minor: i64,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    sqlx::query(
        "UPDATE m_pos.pos_shifts
         SET sales_total_minor = sales_total_minor - CASE WHEN status = 'OPEN' THEN $4 ELSE 0 END,
             expected_cash_minor =
                 expected_cash_minor - CASE WHEN status = 'OPEN' THEN $5 ELSE 0 END,
             voided_total_minor =
                 voided_total_minor + CASE WHEN status = 'OPEN' THEN 0 ELSE $4 END,
             voided_cash_minor = voided_cash_minor + CASE WHEN status = 'OPEN' THEN 0 ELSE $5 END,
             updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(shift_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(amount_minor)
    .bind(cash_part(method, amount_minor))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::deposit;

    #[test]
    fn a_deposit_comes_out_of_the_counted_money() {
        assert_eq!(deposit(500, 500, 0).unwrap(), 500);
        assert!(deposit(501, 500, 0).is_err());
        assert!(deposit(0, 500, 0).is_err());
        assert!(deposit(-1, 500, 0).is_err());
    }

    #[test]
    fn cash_given_back_is_not_deposited_anymore() {
        assert_eq!(deposit(300, 500, 200).unwrap(), 300);
        assert!(deposit(301, 500, 200).is_err());
        assert!(deposit(1, 500, 600).is_err());
    }
}

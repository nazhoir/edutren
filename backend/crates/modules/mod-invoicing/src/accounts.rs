//! Bank accounts that families transfer to, used as long as no payment provider is connected.
//! An institution without its own shows the accounts of its Foundation.
use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::{
    db::begin_tenant_tx,
    files::{self, FilePurpose},
    input::{field_error, optional_text, required_text},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    portal_self,
    ports::PayToAccount,
    registry::ScopeType,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct AccountRow {
    pub id: Uuid,
    pub bank_name: String,
    pub account_number: String,
    pub account_holder: String,
    pub note: Option<String>,
    pub is_active: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

const COLUMNS: &str = "id, bank_name, account_number, account_holder, note, is_active, created_at";

#[derive(Debug, Deserialize)]
pub struct AccountRequest {
    /// Required for a new account; left out of a change, they stay as they are.
    pub bank_name: Option<String>,
    pub account_number: Option<String>,
    pub account_holder: Option<String>,
    pub note: Option<String>,
    /// Shown to families; on when left out.
    pub is_active: Option<bool>,
}

/// Digits only, so the number families copy is the number the bank takes.
fn clean_number(value: &str) -> Result<String, AppError> {
    let digits: String = value
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.'))
        .collect();
    if (5..=30).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        Ok(digits)
    } else {
        Err(field_error(
            "account_number",
            "INVALID_ACCOUNT_NUMBER",
            "Nomor rekening harus 5 sampai 30 angka.",
        ))
    }
}

/// `GET /invoicing/payment-accounts`: every account of this workspace.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AccountRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_payment_accounts
         WHERE scope_type = $1 AND scope_id = $2
         ORDER BY is_active DESC, created_at, id"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AccountRequest>,
) -> Result<Json<ApiResponse<AccountRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    save(&state, &auth, None, &req).await
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AccountRequest>,
) -> Result<Json<ApiResponse<AccountRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    save(&state, &auth, Some(id), &req).await
}

async fn save(
    state: &AppState,
    auth: &AuthContext,
    id: Option<Uuid>,
    req: &AccountRequest,
) -> Result<Json<ApiResponse<AccountRow>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before: Option<AccountRow> = match id {
        Some(id) => Some(find(&mut tx, scope_type, scope_id, id).await?),
        None => None,
    };
    let old = before.as_ref();
    fn kept<'a>(new: &'a Option<String>, old: Option<&'a String>) -> &'a str {
        new.as_ref().or(old).map_or("", String::as_str)
    }
    let bank = required_text(
        kept(&req.bank_name, old.map(|row| &row.bank_name)),
        "bank_name",
        60,
    )?;
    let number = clean_number(kept(
        &req.account_number,
        old.map(|row| &row.account_number),
    ))?;
    let holder = required_text(
        kept(&req.account_holder, old.map(|row| &row.account_holder)),
        "account_holder",
        120,
    )?;
    let note = match req.note.as_deref() {
        Some(note) => optional_text(Some(note), "note", 300)?,
        None => old.and_then(|row| row.note.clone()),
    };
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_payment_accounts
         WHERE scope_type = $1 AND scope_id = $2 AND account_number = $3
           AND LOWER(bank_name) = LOWER($4) AND id IS DISTINCT FROM $5)",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&number)
    .bind(&bank)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "ACCOUNT_EXISTS",
            None,
            "Nomor rekening ini sudah ada di daftar.",
        ));
    }
    let active = req
        .is_active
        .unwrap_or_else(|| before.as_ref().is_none_or(|row| row.is_active));
    let sql = if id.is_some() {
        format!(
            "UPDATE m_invoicing.mod_payment_accounts
             SET bank_name = $4, account_number = $5, account_holder = $6, note = $7,
                 is_active = $8, updated_at = NOW()
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING {COLUMNS}"
        )
    } else {
        format!(
            "INSERT INTO m_invoicing.mod_payment_accounts
                (id, scope_type, scope_id, bank_name, account_number, account_holder, note, is_active)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {COLUMNS}"
        )
    };
    let row: AccountRow = sqlx::query_as(&sql)
        .bind(id.unwrap_or_else(Uuid::now_v7))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&bank)
        .bind(&number)
        .bind(&holder)
        .bind(&note)
        .bind(active)
        .fetch_one(&mut *tx)
        .await?;
    audit(
        &mut tx,
        auth,
        row.id,
        if id.is_some() {
            "PAYMENT_ACCOUNT_UPDATED"
        } else {
            "PAYMENT_ACCOUNT_CREATED"
        },
        AuditRecorder::to_json_opt(before.as_ref()),
        AuditRecorder::to_json_opt(Some(&row)),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// `DELETE /invoicing/payment-accounts/{id}`: an account with payments on it can only be hidden.
pub async fn remove(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AccountRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let row = find(&mut tx, scope_type, scope_id, id).await?;
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_invoice_payments WHERE account_id = $1)
             OR EXISTS (SELECT 1 FROM m_invoicing.mod_payment_confirmations WHERE account_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if used {
        return Err(AppError::conflict(
            "ACCOUNT_IN_USE",
            None,
            "Rekening ini sudah menerima pembayaran. Ubah lalu matikan \"Tampilkan\" agar tidak dipakai lagi.",
        ));
    }
    sqlx::query(
        "DELETE FROM m_invoicing.mod_payment_accounts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        id,
        "PAYMENT_ACCOUNT_DELETED",
        AuditRecorder::to_json_opt(Some(&row)),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn find(
    conn: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    id: Uuid,
) -> Result<AccountRow, AppError> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM m_invoicing.mod_payment_accounts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(|| AppError::not_found("ACCOUNT_NOT_FOUND", "Rekening tidak ditemukan."))
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    auth: &AuthContext,
    id: Uuid,
    action: &'static str,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_payment_accounts",
            entity_id: id,
            action,
            before_state: before,
            after_state: after,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await?;
    Ok(())
}

/// Accounts a payer of this workspace may transfer to: its own, or else those of the Foundation.
/// The caller's transaction must be allowed to see both scopes.
pub async fn usable(
    conn: &mut PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    foundation_id: Option<Uuid>,
) -> Result<Vec<PayToAccount>, AppError> {
    Ok(sqlx::query_as(
        "WITH open AS (
             SELECT a.*, a.scope_type = $1 AND a.scope_id = $2 AS own
             FROM m_invoicing.mod_payment_accounts a
             WHERE a.is_active AND ((a.scope_type = $1 AND a.scope_id = $2)
                                    OR (a.scope_type = 'FOUNDATION' AND a.scope_id = $3)))
         SELECT id, bank_name, account_number, account_holder, note, NOT own AS from_foundation
         FROM open WHERE own = (SELECT bool_or(own) FROM open)
         ORDER BY created_at, id",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(foundation_id)
    .fetch_all(conn)
    .await?)
}

pub(crate) async fn usable_here(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Vec<PayToAccount>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let accounts = usable(&mut tx, scope_type.as_str(), scope_id, auth.foundation_id).await?;
    tx.commit().await?;
    Ok(accounts)
}

/// `GET /invoicing/payment-accounts/usable`: what the counter can pick from.
pub async fn list_usable(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PayToAccount>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(ApiResponse::new(usable_here(&state, &auth).await?)))
}

/// `GET /portal/invoicing/payment-accounts`: where a family transfers to.
pub async fn portal_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PayToAccount>>>, AppError> {
    portal_self::actor(&state, &auth).await?;
    Ok(Json(ApiResponse::new(usable_here(&state, &auth).await?)))
}

pub(crate) async fn pick(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<PayToAccount, AppError> {
    usable_here(state, auth)
        .await?
        .into_iter()
        .find(|account| account.id == id)
        .ok_or_else(|| {
            field_error(
                "account_id",
                "ACCOUNT_NOT_FOUND",
                "Rekening ini sudah tidak dipakai. Pilih rekening lain.",
            )
        })
}

/// A picture or PDF of the transfer, stored in this workspace for that purpose.
pub async fn ensure_proof(
    state: &AppState,
    auth: &AuthContext,
    key: Option<&str>,
) -> Result<String, AppError> {
    let key = key.map(str::trim).unwrap_or_default();
    if files::parse_file_ref(key).is_none() {
        return Err(field_error(
            "proof_file_key",
            "TRANSFER_PROOF_REQUIRED",
            "Unggah bukti transfernya dulu.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    files::ensure_private_ref(
        &state.pool,
        scope_type.as_str(),
        scope_id,
        key,
        FilePurpose::PaymentProof,
    )
    .await?;
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_numbers_keep_only_digits() {
        assert_eq!(clean_number("123-456 7890").unwrap(), "1234567890");
        assert_eq!(clean_number("0812.3456.789").unwrap(), "08123456789");
        assert!(clean_number("12 34").is_err());
        assert!(clean_number("12345A").is_err());
        assert!(clean_number("").is_err());
    }
}

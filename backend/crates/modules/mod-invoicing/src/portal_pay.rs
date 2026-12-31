//! A guardian pays a child's bill from the child's wallet, in the portal. Their own account is the
//! consent, so no PIN or mandate is asked; the child's PIN stays the child's.
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use edutren_core::{
    db::begin_tenant_tx,
    middleware::AuthContext,
    permissions::{Permission, require_permission},
    portal_self,
    ports::{self, BillConsent},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{InvoiceRow, idempotency_key, lock_invoice, record_payment_in_tx, wallet_of_bill};

/// What the guardian sees of the wallet.
#[derive(Debug, Serialize)]
pub struct ChildWallet {
    pub balance_minor: i64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct PortalPayRequest {
    pub amount_minor: i64,
}

/// The bill belongs to a child of the caller, in the active workspace.
async fn ensure_childs_bill(
    state: &AppState,
    auth: &AuthContext,
    invoice_id: Uuid,
) -> Result<(), AppError> {
    require_permission(auth, Permission::PortalSelf)?;
    let actor = portal_self::actor(state, auth).await?;
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM m_invoicing.mod_invoices i
             JOIN core_guardianships g ON g.student_person_id = i.person_id
             WHERE i.id = $1 AND i.scope_type = $2 AND i.scope_id = $3
               AND g.guardian_person_id = $4)",
    )
    .bind(invoice_id)
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .bind(actor.person_id)
    .fetch_one(&state.pool)
    .await?;
    if found {
        Ok(())
    } else {
        Err(AppError::not_found(
            "INVOICE_NOT_FOUND",
            "Tagihan anak Anda tidak ditemukan.",
        ))
    }
}

/// `GET /portal/invoicing/{id}/wallet`: the balance next to the bill; empty without a wallet.
pub async fn portal_bill_wallet(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Option<ChildWallet>>>, AppError> {
    ensure_childs_bill(&state, &auth, id).await?;
    let wallet = wallet_of_bill(&state, &auth, id).await?;
    Ok(Json(ApiResponse::new(wallet.map(|wallet| ChildWallet {
        balance_minor: wallet.balance_minor,
        status: wallet.status,
    }))))
}

/// `POST /portal/invoicing/{id}/pay`: all or part of the bill. The bill and the wallet move in one
/// transaction, and a repeated `Idempotency-Key` pays once.
pub async fn portal_pay_bill(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PortalPayRequest>,
) -> Result<Json<ApiResponse<InvoiceRow>>, AppError> {
    ensure_childs_bill(&state, &auth, id).await?;
    let wallet = wallet_of_bill(&state, &auth, id)
        .await?
        .ok_or_else(|| AppError::not_found("WALLET_NOT_FOUND", "Anak Anda belum punya dompet."))?;
    let key = format!("{}:WALLET", idempotency_key(&headers));
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let (_, repeated) = lock_invoice(&mut tx, &auth, id, &key).await?;
    let row = record_payment_in_tx(
        &mut tx,
        &auth,
        id,
        "WALLET",
        req.amount_minor,
        &key,
        Some(&format!("INVOICE:{id}")),
    )
    .await?;
    if !repeated {
        ports::wallet_ledger()?
            .debit_for_bill(
                &mut tx,
                &state,
                &auth,
                wallet.wallet_id,
                id,
                req.amount_minor,
                BillConsent::Guardian,
            )
            .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

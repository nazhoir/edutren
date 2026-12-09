use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub employee_id: Uuid,
    pub amount_minor: i64,
    pub receipt_key: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ClaimRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub amount_minor: i64,
    pub receipt_key: String,
    pub note: Option<String>,
    pub status: String,
    pub approval_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn valid_claim_amount(amount_minor: i64) -> bool {
    amount_minor > 0
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create_claim))
        .route("/{id}/pay", post(pay))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ClaimRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, ClaimRow>(
        r#"
        SELECT id, employee_id, amount_minor, receipt_key, note, status, approval_id, created_at
        FROM mod_expense_claims WHERE scope_type = $1 AND scope_id = $2
        ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_claim(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<ClaimRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    if !valid_claim_amount(req.amount_minor) || req.receipt_key.trim().is_empty() {
        return Err(AppError::bad_request(
            "CLAIM_INCOMPLETE",
            "Jumlah dan kunci nota wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let employee: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM mod_employees WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(req.employee_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if employee.is_none() {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }
    if !auth.owns_employee(&state.pool, req.employee_id).await? {
        return Err(AppError::forbidden(
            "NOT_YOUR_RECORD",
            None,
            "Klaim hanya dapat diajukan untuk pegawai milik akun ini.",
        ));
    }

    let receipt_key = req.receipt_key.trim();
    let duplicate: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM mod_expense_claims
        WHERE scope_type = $1 AND scope_id = $2 AND receipt_key = $3 AND status <> 'REJECTED'
        LIMIT 1
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(receipt_key)
    .fetch_optional(&state.pool)
    .await?;
    if duplicate.is_some() {
        return Err(AppError::conflict(
            "DUPLICATE_RECEIPT",
            Some("BR-FIN-04"),
            "Nota dengan kunci atau hash ini sudah pernah diajukan.",
        ));
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO mod_expense_claims
            (id, scope_type, scope_id, employee_id, amount_minor, receipt_key, note)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.employee_id)
    .bind(req.amount_minor)
    .bind(req.receipt_key.trim())
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await?;
    let approval_id = mod_approvals::issue_request(&state, &auth, "expenses", id, "REVIEW").await?;
    sqlx::query("UPDATE mod_expense_claims SET approval_id = $1 WHERE id = $2")
        .bind(approval_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    fetch_claim(&state, id, scope_type.as_str(), scope_id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

pub async fn pay(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ClaimRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let claim = fetch_claim(&state, id, scope_type.as_str(), scope_id).await?;
    let approval_status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM mod_approval_requests WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(claim.approval_id.unwrap_or_default())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if approval_status.as_deref() != Some("APPROVED") {
        return Err(AppError::forbidden(
            "APPROVAL_REQUIRED",
            None,
            "Klaim belum disetujui.",
        ));
    }
    if claim.status == "PAID" {
        return Err(AppError::conflict(
            "ALREADY_PAID",
            None,
            "Klaim sudah dibayar.",
        ));
    }
    if claim.status == "REIMBURSED_IN_PAYROLL" {
        return Err(AppError::conflict(
            "REIMBURSED_IN_PAYROLL",
            Some("BR-FIN-03"),
            "Klaim sudah diganti lewat slip gaji.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE mod_expense_claims SET status = 'PAID'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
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
            entity_table: "mod_expense_claims",
            entity_id: id,
            action: "CLAIM_PAID",
            before_state: AuditRecorder::to_json_opt(Some(&claim)),
            after_state: Some(serde_json::json!({ "status": "PAID" })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    fetch_claim(&state, id, scope_type.as_str(), scope_id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

/// T-031: menerapkan keputusan approval ke klaim biaya. Idempoten — hanya klaim
/// berstatus `PENDING` yang berubah, jadi worker boleh mengulang event.
pub async fn apply_approval_decision(
    state: &AppState,
    auth: &AuthContext,
    claim_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let updated = sqlx::query(
        "UPDATE mod_expense_claims SET status = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'PENDING'",
    )
    .bind(decision)
    .bind(claim_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: "mod_expense_claims",
            entity_id: claim_id,
            action: "APPROVAL_SYNC",
            before_state: Some(serde_json::json!({ "status": "PENDING" })),
            after_state: Some(serde_json::json!({ "status": decision })),
            ip_address: None,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

async fn fetch_claim(
    state: &AppState,
    id: Uuid,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<ClaimRow, AppError> {
    let row = sqlx::query_as::<_, ClaimRow>(
        r#"
        SELECT id, employee_id, amount_minor, receipt_key, note, status, approval_id, created_at
        FROM mod_expense_claims WHERE id = $1 AND scope_type = $2 AND scope_id = $3
        "#,
    )
    .bind(id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("CLAIM_NOT_FOUND", "Klaim tidak ditemukan."))?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_amount_must_be_positive() {
        assert!(valid_claim_amount(1));
        assert!(!valid_claim_amount(-1));
        assert!(!valid_claim_amount(0));
    }
}

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, AuditEntry, AuditRecorder};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Read port: the employee's approved claims for that month, locked
/// (`FOR UPDATE`) so parallel payslips do not use the same claims.
pub async fn claims_for_payroll(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
    employee_id: Uuid,
    period: &str,
    cutoff_date: Option<chrono::NaiveDate>,
) -> Result<Vec<(Uuid, i64)>, AppError> {
    Ok(sqlx::query_as(
        r#"
        SELECT id, amount_minor FROM m_expenses.mod_expense_claims
        WHERE employee_id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'APPROVED'
          AND TO_CHAR(created_at, 'YYYY-MM') = $4
          AND ($5::date IS NULL OR created_at::date <= $5::date)
        ORDER BY id
        FOR UPDATE
        "#,
    )
    .bind(employee_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(period)
    .bind(cutoff_date)
    .fetch_all(&mut *conn)
    .await?)
}

/// Write port: claims already included in a payslip are marked paid.
pub async fn mark_claims_reimbursed(
    conn: &mut sqlx::PgConnection,
    claim_ids: &[Uuid],
) -> Result<(), AppError> {
    if claim_ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE m_expenses.mod_expense_claims SET status = 'REIMBURSED_IN_PAYROLL' WHERE id = ANY($1)",
    )
    .bind(claim_ids)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// Left out by the form: the claim is always for the caller.
    pub employee_id: Option<Uuid>,
    pub amount_minor: i64,
    pub receipt_key: String,
    pub note: Option<String>,
    /// Printed receipt number (optional), compared with other claims (BR-FIN-04).
    pub receipt_number: Option<String>,
    /// Receipt file content (base64); the SHA-256 is computed on the server, not trusted from the client.
    pub receipt_base64: Option<String>,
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
    pub receipt_sha256: Option<String>,
    pub receipt_number: Option<String>,
    /// Other claims in the same month with the same hash or receipt number.
    /// A warning for the reviewer, not a rejection (BR-FIN-04).
    pub duplicate_of_claim_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

const CLAIM_COLUMNS: &str = "id, employee_id, amount_minor, receipt_key, note, status, approval_id,      receipt_sha256, receipt_number, duplicate_of_claim_id, created_at";

/// Base64 receipt file → hex SHA-256. Limit 2 MiB after decoding.
pub fn receipt_digest(encoded: &str) -> Result<String, AppError> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|_| {
            AppError::bad_request("RECEIPT_INVALID", "Berkas nota harus base64 yang valid.")
        })?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err(AppError::bad_request(
            "RECEIPT_INVALID",
            "Berkas nota kosong atau melebihi 2 MiB.",
        ));
    }
    Ok(edutren_shared::DocumentPdfQrEngine::sha256_hex(&bytes))
}

pub fn valid_claim_amount(amount_minor: i64) -> bool {
    amount_minor > 0
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create_claim))
        .route("/{id}/pay", post(pay))
}

/// Employee portal route: the caller's own expense claims.
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/", get(portal_claims))
}

pub async fn portal_claims(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<Json<edutren_shared::PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::staff_actor(&state, &auth).await?;
    edutren_core::portal_self::rows_paged(
        &state,
        &actor,
        &format!(
            r#"
            SELECT to_jsonb(c) AS row
            FROM m_expenses.mod_expense_claims c
            WHERE c.scope_type = $1 AND c.scope_id = $2 AND {}
            AND ($4::uuid IS NULL OR (c.created_at, c.id) < (SELECT created_at, id FROM m_expenses.mod_expense_claims WHERE id = $4))
            ORDER BY c.created_at DESC, c.id DESC LIMIT $5
            "#,
            edutren_core::portal_self::owned_employee_person("c")
        ),
    &page,
    )
    .await
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<ClaimRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;

    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let sql = format!(
        "SELECT {CLAIM_COLUMNS} FROM m_expenses.mod_expense_claims
         WHERE scope_type = $1 AND scope_id = $2
         AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_expenses.mod_expense_claims WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4"
    );
    let rows = sqlx::query_as::<_, ClaimRow>(&sql)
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

pub async fn create_claim(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<ClaimRow>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    if !valid_claim_amount(req.amount_minor) || req.receipt_key.trim().is_empty() {
        return Err(AppError::bad_request(
            "CLAIM_INCOMPLETE",
            "Jumlah dan foto nota wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    if let Some(id) = req.employee_id
        && !edutren_core::people::employee_in_scope(&state.pool, scope_type, scope_id, id).await?
    {
        return Err(AppError::not_found(
            "EMPLOYEE_NOT_FOUND",
            "Pegawai tidak ditemukan.",
        ));
    }
    let employee_id = auth.own_employee(&state.pool, req.employee_id).await?;

    let receipt_key = req.receipt_key.trim();
    // F1.06: receipts are stored as private files, not raw content in the database.
    edutren_core::files::ensure_private_ref(
        &state.pool,
        scope_type.as_str(),
        scope_id,
        receipt_key,
        edutren_core::files::FilePurpose::ExpenseReceipt,
    )
    .await?;
    let duplicate: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM m_expenses.mod_expense_claims
        WHERE scope_type = $1 AND scope_id = $2 AND receipt_key = $3 AND status NOT IN ('REJECTED', 'CANCELLED')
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

    let receipt_sha256 = match req
        .receipt_base64
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        Some(encoded) => Some(receipt_digest(encoded)?),
        None => {
            edutren_core::files::stored_digest(
                &state.pool,
                scope_type.as_str(),
                scope_id,
                receipt_key,
            )
            .await?
        }
    };
    let receipt_number = req
        .receipt_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>());
    // (BR-FIN-04): the same receipt (hash or number) in the current month
    // is flagged as a duplicate for the reviewer, not rejected.
    let duplicate_of: Option<Uuid> = if receipt_sha256.is_some() || receipt_number.is_some() {
        sqlx::query_scalar(
            r#"
            SELECT id FROM m_expenses.mod_expense_claims
            WHERE scope_type = $1 AND scope_id = $2 AND status NOT IN ('REJECTED', 'CANCELLED')
              AND created_at >= date_trunc('month', NOW())
              AND ((receipt_sha256 IS NOT NULL AND receipt_sha256 = $3)
                OR (receipt_number IS NOT NULL AND receipt_number = $4))
            ORDER BY id
            LIMIT 1
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(receipt_sha256.as_deref())
        .bind(receipt_number.as_deref())
        .fetch_optional(&state.pool)
        .await?
    } else {
        None
    };

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        r#"
        INSERT INTO m_expenses.mod_expense_claims
            (id, scope_type, scope_id, employee_id, amount_minor, receipt_key, note,
             receipt_sha256, receipt_number, duplicate_of_claim_id)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(employee_id)
    .bind(req.amount_minor)
    .bind(req.receipt_key.trim())
    .bind(req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(receipt_sha256.as_deref())
    .bind(receipt_number.as_deref())
    .bind(duplicate_of)
    .execute(&mut *tx)
    .await?;
    let approval_id = mod_approvals::issue_request(&state, &auth, "expenses", id, "REVIEW").await?;
    let amount = mod_approvals::rupiah(req.amount_minor);
    let title = match req.note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(note) => format!("Klaim nota {amount}: {note}"),
        None => format!("Klaim nota {amount}"),
    };
    mod_approvals::describe_request(&state, &auth, approval_id, &title).await?;
    sqlx::query("UPDATE m_expenses.mod_expense_claims SET approval_id = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4")
        .bind(approval_id)
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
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
    let approval_status = mod_approvals::request_status(
        &state.pool,
        claim.approval_id.unwrap_or_default(),
        scope_type.as_str(),
        scope_id,
    )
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
        "UPDATE m_expenses.mod_expense_claims SET status = 'PAID'
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    // Expense claim payments are charged to an expense account and reduce cash.
    edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        scope_type.as_str(),
        scope_id,
        "expense_claim",
        id,
        &format!("Pembayaran klaim biaya {id}"),
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "EXPENSE",
                debit_minor: claim.amount_minor,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "CASH",
                debit_minor: 0,
                credit_minor: claim.amount_minor,
            },
        ],
    )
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

/// Applies an approval decision to an expense claim. Idempotent — only claims
/// with status `PENDING` change, so the worker may repeat the event.
pub async fn apply_approval_decision(
    state: &AppState,
    auth: &AuthContext,
    claim_id: Uuid,
    decision: &str,
) -> Result<bool, AppError> {
    if !matches!(decision, "APPROVED" | "REJECTED" | "CANCELLED") {
        return Ok(false);
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let updated = sqlx::query(
        "UPDATE m_expenses.mod_expense_claims SET status = $1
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
    let sql = format!(
        "SELECT {CLAIM_COLUMNS} FROM m_expenses.mod_expense_claims
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    );
    let row = sqlx::query_as::<_, ClaimRow>(&sql)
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
    fn receipt_digest_is_server_side_sha256() {
        // "nota" → base64 "bm90YQ=="
        assert_eq!(
            receipt_digest("bm90YQ==").unwrap(),
            edutren_shared::DocumentPdfQrEngine::sha256_hex(b"nota")
        );
        assert!(receipt_digest("%%%").is_err());
        assert!(receipt_digest("").is_err());
    }

    #[test]
    fn claim_amount_must_be_positive() {
        assert!(valid_claim_amount(1));
        assert!(!valid_claim_amount(-1));
        assert!(!valid_claim_amount(0));
    }
}

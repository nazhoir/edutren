use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use postren_core::permissions::{Permission, require_permission};
use postren_core::{db::begin_tenant_tx, middleware::AuthContext, state::AppState};
use postren_shared::{ApiResponse, AppError, SequenceNumberEngine};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct AccountRequest {
    pub code: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Deserialize)]
pub struct JournalLine {
    pub account_id: Uuid,
    pub debit_minor: i64,
    pub credit_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct JournalRequest {
    pub description: String,
    pub lines: Vec<JournalLine>,
}

#[derive(Debug, Deserialize)]
pub struct BudgetRequest {
    pub name: String,
    pub period: String,
    pub amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AccountRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct JournalRow {
    pub id: Uuid,
    pub journal_number: String,
    pub description: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct BudgetRow {
    pub id: Uuid,
    pub name: String,
    pub period: String,
    pub amount_minor: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_accounts).post(create_account))
        .route("/accounts", get(list_accounts).post(create_account))
        .route("/journals", get(list_journals).post(create_journal))
        .route("/journals/{id}/reverse", post(reverse_journal))
        .route("/budgets", get(list_budgets).post(create_budget))
}

pub async fn list_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<AccountRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, AccountRow>(
        "SELECT id, code, name, category FROM mod_accounts WHERE scope_type = $1 AND scope_id = $2 ORDER BY code",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AccountRequest>,
) -> Result<Json<ApiResponse<AccountRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let category = req.category.trim().to_uppercase();
    if !matches!(
        category.as_str(),
        "ASSET" | "LIABILITY" | "EQUITY" | "REVENUE" | "EXPENSE"
    ) {
        return Err(AppError::bad_request(
            "INVALID_CATEGORY",
            "Kategori harus ASSET, LIABILITY, EQUITY, REVENUE, atau EXPENSE.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO mod_accounts (id, scope_type, scope_id, code, name, category) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (scope_id, code) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.code.trim().to_uppercase())
    .bind(req.name.trim())
    .bind(&category)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "ACCOUNT_EXISTS",
            None,
            "Kode akun sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, AccountRow>(
        "SELECT id, code, name, category FROM mod_accounts WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub fn balanced(lines: &[JournalLine]) -> bool {
    if lines.len() < 2 {
        return false;
    }
    let debit: i64 = lines.iter().map(|line| line.debit_minor).sum();
    let credit: i64 = lines.iter().map(|line| line.credit_minor).sum();
    debit == credit
        && debit > 0
        && lines
            .iter()
            .all(|line| line.debit_minor >= 0 && line.credit_minor >= 0)
}

pub async fn list_journals(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<JournalRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, JournalRow>(
        "SELECT id, journal_number, description, created_at FROM mod_journals WHERE scope_type = $1 AND scope_id = $2 ORDER BY created_at DESC LIMIT 200",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_journal(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<JournalRequest>,
) -> Result<Json<ApiResponse<JournalRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.description.trim().is_empty() || !balanced(&req.lines) {
        return Err(AppError::bad_request(
            "UNBALANCED_JOURNAL",
            "Jurnal harus memiliki minimal dua baris dengan total debit sama dengan kredit.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    for line in &req.lines {
        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM mod_accounts WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(line.account_id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&state.pool)
        .await?;
        if exists.is_none() {
            return Err(AppError::not_found(
                "ACCOUNT_NOT_FOUND",
                "Akun tidak ditemukan.",
            ));
        }
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let number = SequenceNumberEngine::next_formatted(&mut tx, scope_id, "journal", "JRN").await?;
    sqlx::query(
        "INSERT INTO mod_journals (id, scope_type, scope_id, journal_number, description) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&number)
    .bind(req.description.trim())
    .execute(&mut *tx)
    .await?;
    for line in &req.lines {
        sqlx::query(
            "INSERT INTO mod_journal_lines (id, journal_id, account_id, debit_minor, credit_minor) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(line.account_id)
        .bind(line.debit_minor)
        .bind(line.credit_minor)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let row = sqlx::query_as::<_, JournalRow>(
        "SELECT id, journal_number, description, created_at FROM mod_journals WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn reverse_journal(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<JournalRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let original: Option<(String, String)> = sqlx::query_as(
        "SELECT journal_number, status FROM mod_journals WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    let (number, status) = original
        .ok_or_else(|| AppError::not_found("JOURNAL_NOT_FOUND", "Jurnal tidak ditemukan."))?;
    if status != "POSTED" {
        return Err(AppError::conflict(
            "ALREADY_REVERSED",
            None,
            "Jurnal ini sudah dibalik.",
        ));
    }

    let reversal_id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let reversal_number =
        SequenceNumberEngine::next_formatted(&mut tx, scope_id, "journal", "JRN").await?;
    sqlx::query(
        r#"
        INSERT INTO mod_journals (id, scope_type, scope_id, journal_number, description, reverses_journal_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(reversal_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&reversal_number)
    .bind(format!("Reversal {number}"))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // BR-FIN-01: koreksi jurnal terposting hanya lewat jurnal balik dengan debit/kredit tertukar.
    sqlx::query(
        r#"
        INSERT INTO mod_journal_lines (id, journal_id, account_id, debit_minor, credit_minor)
        SELECT gen_random_uuid(), $1, account_id, credit_minor, debit_minor
        FROM mod_journal_lines WHERE journal_id = $2
        "#,
    )
    .bind(reversal_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE mod_journals SET status = 'REVERSED', reversed_by_journal_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(reversal_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, JournalRow>(
        "SELECT id, journal_number, description, created_at FROM mod_journals WHERE id = $1",
    )
    .bind(reversal_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn list_budgets(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<BudgetRow>>>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let rows = sqlx::query_as::<_, BudgetRow>(
        "SELECT id, name, period, amount_minor FROM mod_budgets WHERE scope_type = $1 AND scope_id = $2 ORDER BY period DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

pub async fn create_budget(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BudgetRequest>,
) -> Result<Json<ApiResponse<BudgetRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.name.trim().is_empty() || req.period.trim().is_empty() || req.amount_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_BUDGET",
            "Nama, periode, dan jumlah RAPBS/RKAS wajib valid.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let id = Uuid::now_v7();
    let result = sqlx::query(
        "INSERT INTO mod_budgets (id, scope_type, scope_id, name, period, amount_minor) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (scope_id, name, period) DO NOTHING",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.name.trim())
    .bind(req.period.trim())
    .bind(req.amount_minor)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "BUDGET_EXISTS",
            None,
            "Anggaran periode ini sudah ada.",
        ));
    }
    let row = sqlx::query_as::<_, BudgetRow>(
        "SELECT id, name, period, amount_minor FROM mod_budgets WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(debit: i64, credit: i64) -> JournalLine {
        JournalLine {
            account_id: Uuid::now_v7(),
            debit_minor: debit,
            credit_minor: credit,
        }
    }

    #[test]
    fn balanced_journal_passes() {
        assert!(balanced(&[line(100, 0), line(0, 100)]));
    }

    #[test]
    fn unbalanced_journal_fails() {
        assert!(!balanced(&[line(100, 0), line(0, 90)]));
        assert!(!balanced(&[line(100, 0)]));
    }

    #[test]
    fn negative_amounts_are_rejected() {
        assert!(!balanced(&[line(-100, 0), line(0, -100)]));
    }
}

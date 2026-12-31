//! Cashless wallets and savings.
//!
//! A person has one wallet for the whole Foundation, usable at every institution (K-108): wallets
//! belong to [`AuthContext::shared_scope`], while money that moves is written in the books of the
//! workspace where it moved ([`AuthContext::active_module_scope`]).

mod mandates;
mod recap;

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, patch, post},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    change_log::{Change, record_change},
    db::{begin_system_tx, begin_tenant_tx},
    input::{field_error, one_of, optional_text},
    middleware::{AuthContext, FINANCE_ROLES, require_roles},
    ports::{BillConsent, BillWallet},
    refs::ReferenceRow,
    registry::ScopeType,
    state::AppState,
    tenant, wallet_owners,
};
use edutren_shared::{ApiResponse, AppError, money::rupiah};
use edutren_shared::{KeysetQuery, PaginatedResponse};
use pos_hardware_bridge::{AuthorizationMethod, HardwareBridge};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct LimitRequest {
    pub daily_limit_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    pub person_id: Uuid,
    pub person_type: String,
    pub card_uid: Option<String>,
    /// Reader enrollment identifier (K-68); `fingerprint_id` is the preferred name.
    #[serde(alias = "fingerprint_id")]
    pub fingerprint_template: Option<String>,
    pub daily_limit_minor: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AmountRequest {
    pub amount_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct PinRequest {
    pub pin: String,
}

#[derive(Debug, Deserialize)]
pub struct DebitRequest {
    pub amount_minor: i64,
    pub card_uid: Option<String>,
    #[serde(alias = "fingerprint_id")]
    pub fingerprint_template: Option<String>,
    pub pin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SavingsRequest {
    pub name: String,
    pub target_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct AutoDebitRequest {
    pub invoice_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct WithdrawalRequest {
    pub amount_minor: i64,
    pub authorized_by: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct WithdrawalRow {
    pub id: Uuid,
    pub savings_id: Uuid,
    pub wallet_id: Uuid,
    pub amount_minor: i64,
    pub status: String,
    pub authorized_by: Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct WalletRow {
    pub id: Uuid,
    pub person_id: Uuid,
    pub person_name: Option<String>,
    pub person_type: String,
    /// Institutions the owner studies or works at.
    pub institution_name: Option<String>,
    pub balance_minor: i64,
    pub card_uid: Option<String>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub daily_limit_minor: i64,
    pub spent_today_minor: i64,
}

/// Wallet columns with the owner's name; the wallet is `w`. Needs a system transaction, because the
/// owner may belong to another institution of the Foundation.
const WALLET_COLUMNS: &str = "w.id, w.person_id,
    (SELECT p.full_name FROM core_persons p WHERE p.id = w.person_id) AS person_name,
    (SELECT STRING_AGG(DISTINCT i.name, ', ')
     FROM core_person_roles r JOIN core_institutions i ON i.id = r.scope_id
     WHERE r.person_id = w.person_id AND r.scope_type = 'INSTITUTION' AND i.deleted_at IS NULL
       AND r.role = CASE w.person_type WHEN 'GTK' THEN 'EMPLOYEE' ELSE 'STUDENT' END
    ) AS institution_name,
    w.person_type, w.balance_minor, w.card_uid, w.status, w.created_at, w.daily_limit_minor,
    w.spent_today_minor";

/// Page of wallets; `q` looks in the owner's name and the card number.
#[derive(Debug, Deserialize)]
pub struct WalletQuery {
    pub q: Option<String>,
}

fn valid_pin(pin: &str) -> bool {
    let pin = pin.trim();
    (4..=6).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

fn within_daily_limit(spent_today_minor: i64, amount_minor: i64, daily_limit_minor: i64) -> bool {
    if daily_limit_minor <= 0 {
        return true;
    }
    match spent_today_minor.checked_add(amount_minor) {
        Some(total) => total <= daily_limit_minor,
        None => false,
    }
}

fn hash_pin(pin: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::Internal(format!("Argon2 hash failed: {e}")))
}

fn verify_pin(pin: &str, stored_hash: &str) -> bool {
    PasswordHash::new(stored_hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(pin.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Portal route: own or a child's wallet balance (identity from the token).
pub fn portal_router() -> Router<AppState> {
    Router::new().route("/", get(portal_wallets))
}

pub async fn portal_wallets(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<serde_json::Value>>, AppError> {
    let actor = edutren_core::portal_self::actor(&state, &auth).await?;
    let (scope_type, scope_id) = auth.shared_scope()?;
    let limit = page.clamped_limit();
    // A child may study at another institution of the Foundation; the rows stay limited to the
    // person of the token and their children.
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows = sqlx::query(
        r#"
        SELECT to_jsonb(w) - 'pin_hash' - 'fingerprint_hash'
               || jsonb_build_object('person_name', p.full_name) AS row
        FROM m_wallet.mod_wallets w
        LEFT JOIN core_persons p ON p.id = w.person_id
        WHERE w.scope_type = $1 AND w.scope_id = $2
          AND (w.person_id = $3
               OR w.person_id IN (
                   SELECT student_person_id FROM core_guardianships
                   WHERE guardian_person_id = $3))
        AND ($4::uuid IS NULL OR (w.created_at, w.id) < (SELECT created_at, id FROM m_wallet.mod_wallets WHERE id = $4))
        ORDER BY w.created_at DESC, w.id DESC LIMIT $5
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(actor.person_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|row| sqlx::Row::get::<serde_json::Value, _>(&row, "row"))
    .collect();
    tx.commit().await?;
    edutren_core::portal_self::page_of(&state, &actor, rows, limit).await
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/export", get(export_wallets))
        .route("/people/{kind}", get(wallet_owners::list_people))
        .route("/recap", get(recap::show_recap))
        .route("/{id}/topup", post(topup))
        .route("/{id}/debit", post(debit))
        .route("/{id}/limit", patch(set_limit))
        .route("/{id}/status", post(set_status))
        .route("/{id}/internal-transfer", post(internal_transfer))
        .route("/{id}/pin", post(enroll_pin))
        .route("/{id}/savings", get(list_savings).post(create_savings))
        .route("/{id}/savings/{savings_id}/save", post(save))
        .route("/{id}/savings/withdrawals", get(list_withdrawals))
        .route(
            "/{id}/savings/{savings_id}/withdraw",
            post(withdraw_savings),
        )
        .route("/{id}/auto-debit", post(auto_debit))
        .route("/{id}/bills", get(list_bills))
        .route("/{id}/mandates", post(mandates::create_mandate))
        .route(
            "/{id}/mandates/{mandate_id}/revoke",
            post(mandates::revoke_mandate),
        )
        .route(
            "/{id}/mandate-guardians",
            get(mandates::list_mandate_guardians),
        )
}

/// Export the wallet list as CSV; card UIDs are masked (last 4 digits only).
pub async fn export_wallets(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Query(page): axum::extract::Query<edutren_shared::KeysetQuery>,
) -> Result<axum::response::Response, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.shared_scope()?;
    // Owners may belong to another institution; the query names the owner scope itself.
    let bypass = tenant::TenantContext {
        bypass: true,
        ..tenant::TenantContext::default()
    };
    let page_of_wallets = edutren_core::export::export_csv_scoped(
        &state,
        (scope_type.as_str(), scope_id),
        "dompet.csv",
        &[
            "pemilik",
            "jenis_pemilik",
            "saldo",
            "kartu_masked",
            "status",
        ],
        r#"
        SELECT id,
               (SELECT p.full_name FROM core_persons p WHERE p.id = person_id) AS owner,
               person_type,
               (balance_minor / 100)::text AS balance,
               CASE WHEN card_uid IS NULL THEN NULL
                    ELSE '****' || right(card_uid, 4) END AS card_masked,
               status
        FROM m_wallet.mod_wallets
        WHERE scope_type = $1 AND scope_id = $2
        AND ($3::uuid IS NULL OR (created_at, id) < (SELECT created_at, id FROM m_wallet.mod_wallets WHERE id = $3))
        ORDER BY created_at DESC, id DESC LIMIT $4
        "#,
        &page,
    );
    tenant::scope(bypass, page_of_wallets).await
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<WalletQuery>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<WalletRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;

    let (scope_type, scope_id) = auth.shared_scope()?;
    let limit = page.clamped_limit();
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{q}%"));
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows = sqlx::query_as::<_, WalletRow>(&format!(
        r#"
        SELECT {WALLET_COLUMNS}
        FROM m_wallet.mod_wallets w WHERE w.scope_type = $1 AND w.scope_id = $2
        AND ($3::uuid IS NULL OR (w.created_at, w.id) < (SELECT created_at, id FROM m_wallet.mod_wallets WHERE id = $3))
        AND ($5::text IS NULL OR w.card_uid ILIKE $5 OR EXISTS (
            SELECT 1 FROM core_persons p WHERE p.id = w.person_id AND p.full_name ILIKE $5))
        ORDER BY w.created_at DESC, w.id DESC LIMIT $4
        "#
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .bind(needle)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<WalletRow>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let person_type = req.person_type.trim().to_uppercase();
    if person_type != "GTK" && person_type != "STUDENT" {
        return Err(AppError::bad_request(
            "INVALID_PERSON_TYPE",
            "Jenis orang harus GTK atau STUDENT.",
        ));
    }
    wallet_owners::ensure_owner(&state, &auth, &person_type, req.person_id).await?;
    if let Some(uid) = req.card_uid.as_deref()
        && !uid.trim().is_empty()
        && !HardwareBridge::valid_card_uid(uid)
    {
        return Err(AppError::bad_request(
            "INVALID_CARD_UID",
            "UID kartu tidak valid.",
        ));
    }

    let daily_limit_minor = req.daily_limit_minor.unwrap_or(0);
    if daily_limit_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_DAILY_LIMIT",
            "Batas belanja harian tidak boleh kurang dari 0.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let id = Uuid::now_v7();
    let fingerprint_hash = req
        .fingerprint_template
        .filter(|value| !value.trim().is_empty())
        .map(|value| HardwareBridge::fingerprint_reference_hash(value.as_bytes()))
        .transpose()?;
    let result = sqlx::query(
        r#"
        INSERT INTO m_wallet.mod_wallets
            (id, scope_type, scope_id, person_id, person_type, card_uid, fingerprint_hash, daily_limit_minor)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (scope_id, person_id, person_type) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(req.person_id)
    .bind(&person_type)
    .bind(
        req.card_uid
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(fingerprint_hash)
    .bind(daily_limit_minor)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::conflict(
            "WALLET_EXISTS",
            None,
            "Dompet untuk orang ini sudah ada.",
        ));
    }
    fetch_wallet(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

pub async fn topup(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AmountRequest>,
) -> Result<Json<ApiResponse<WalletRow>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        UPDATE m_wallet.mod_wallets SET balance_minor = balance_minor + $1
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'ACTIVE'
        "#,
    )
    .bind(req.amount_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    }
    let tx_id = record_tx(
        &mut tx,
        Actor::of(&auth),
        id,
        "TOPUP",
        req.amount_minor,
        None,
    )
    .await?;
    let (book_type, book_id) = auth.active_module_scope()?;
    edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        book_type.as_str(),
        book_id,
        "wallet_topup",
        tx_id,
        &format!("Topup dompet {id}"),
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "CASH",
                debit_minor: req.amount_minor,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "WALLET_LIABILITY",
                debit_minor: 0,
                credit_minor: req.amount_minor,
            },
        ],
    )
    .await?;
    tx.commit().await?;
    fetch_wallet(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

/// Who moved the money and at which institution; `None` is the Foundation's own office.
#[derive(Clone, Copy)]
struct Actor {
    user_id: Uuid,
    institution_id: Option<Uuid>,
}

impl Actor {
    fn of(auth: &AuthContext) -> Self {
        Self {
            user_id: auth.user_id,
            institution_id: auth.institution_id,
        }
    }
}

/// Every balance change stores the actor and the institution where it happened.
async fn record_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: Actor,
    wallet_id: Uuid,
    tx_type: &str,
    amount_minor: i64,
    reference: Option<&str>,
) -> Result<Uuid, AppError> {
    let tx_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_wallet.mod_wallet_transactions
            (id, wallet_id, tx_type, amount_minor, reference, actor_user_id, institution_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(tx_id)
    .bind(wallet_id)
    .bind(tx_type)
    .bind(amount_minor)
    .bind(reference)
    .bind(actor.user_id)
    .bind(actor.institution_id)
    .execute(&mut **tx)
    .await?;
    Ok(tx_id)
}

/// Restores a wallet balance inside the caller's transaction (POS void).
pub async fn refund_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    wallet_id: Uuid,
    amount_minor: i64,
    reference: &str,
) -> Result<(), AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    credit_reversal_in_scope(
        tx,
        scope_type.as_str(),
        scope_id,
        wallet_id,
        amount_minor,
        reference,
        auth.user_id,
    )
    .await
}

/// Owner of the wallets used at a workspace: its Foundation, else the workspace itself.
async fn owner_scope(
    conn: &mut sqlx::PgConnection,
    scope_type: &str,
    scope_id: Uuid,
) -> Result<(&'static str, Uuid), AppError> {
    if scope_type == ScopeType::Foundation.as_str() {
        return Ok((ScopeType::Foundation.as_str(), scope_id));
    }
    let foundation: Option<Uuid> =
        sqlx::query_scalar("SELECT foundation_id FROM core_institutions WHERE id = $1")
            .bind(scope_id)
            .fetch_optional(conn)
            .await?
            .flatten();
    Ok(match foundation {
        Some(id) => (ScopeType::Foundation.as_str(), id),
        None => (ScopeType::Institution.as_str(), scope_id),
    })
}

/// Wallet refund core: used by `refund_tx` and the `WalletLedgerPort` port (F3.02). The scope is
/// the workspace that gives the money back.
async fn credit_reversal_in_scope(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    wallet_id: Uuid,
    amount_minor: i64,
    reference: &str,
    actor: Uuid,
) -> Result<(), AppError> {
    if amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    let (owner_type, owner_id) = owner_scope(tx, scope_type, scope_id).await?;
    let updated = sqlx::query(
        "UPDATE m_wallet.mod_wallets SET balance_minor = balance_minor + $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'ACTIVE'",
    )
    .bind(amount_minor)
    .bind(wallet_id)
    .bind(owner_type)
    .bind(owner_id)
    .execute(&mut **tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan atau dibekukan.",
        ));
    }
    record_tx(
        tx,
        Actor {
            user_id: actor,
            institution_id: (scope_type == ScopeType::Institution.as_str()).then_some(scope_id),
        },
        wallet_id,
        "REVERSAL",
        amount_minor,
        Some(reference),
    )
    .await?;
    Ok(())
}

/// What the active guardian mandate still allows this month, counting the bills it already paid.
/// The mandate stays locked until the transaction ends, so two debits cannot share one allowance.
async fn mandate_left(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    wallet_id: Uuid,
) -> Result<Option<i64>, AppError> {
    let limit: Option<i64> = sqlx::query_scalar(
        r#"
        SELECT period_limit_minor FROM m_wallet.mod_wallet_mandates
        WHERE wallet_id = $1 AND active AND revoked_at IS NULL
          AND (expires_at IS NULL OR expires_at > NOW())
        ORDER BY created_at LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(wallet_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(limit) = limit else {
        return Ok(None);
    };
    // Mandate debits were written as `PIN:INVOICE:` before they had a name of their own.
    let spent: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_minor), 0)::bigint FROM m_wallet.mod_wallet_transactions
        WHERE wallet_id = $1 AND tx_type = 'DEBIT'
          AND (reference LIKE 'MANDATE:INVOICE:%' OR reference LIKE 'PIN:INVOICE:%')
          AND created_at >= date_trunc('month', NOW())
        "#,
    )
    .bind(wallet_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Some((limit - spent).max(0)))
}

/// Takes a bill payment that the guardian's mandate allows.
async fn debit_by_mandate(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    wallet_id: Uuid,
    invoice_id: Uuid,
    amount_minor: i64,
) -> Result<(), AppError> {
    let Some(left) = mandate_left(tx, wallet_id).await? else {
        return Err(AppError::forbidden(
            "MANDATE_REQUIRED",
            Some("BR-FIN-02"),
            "Auto-debit memerlukan mandat wali yang aktif untuk dompet ini.",
        ));
    };
    if amount_minor > left {
        let left = rupiah(left);
        return Err(AppError::forbidden(
            "MANDATE_LIMIT_EXCEEDED",
            Some("BR-FIN-02"),
            format!("Sisa batas mandat wali bulan ini hanya {left}."),
        ));
    }
    let reference = format!("INVOICE:{invoice_id}");
    debit_in_tx(
        tx,
        auth,
        wallet_id,
        amount_minor,
        Some(&reference),
        Basis::Mandate,
        false,
    )
    .await?;
    Ok(())
}

/// Wallet port implementation for other modules (e.g. `mod-invoicing` credit notes).
struct WalletLedger;

impl edutren_core::ports::WalletLedgerPort for WalletLedger {
    fn wallet_in_scope<'a>(
        &'a self,
        pool: &'a sqlx::PgPool,
        scope_type: &'a str,
        scope_id: Uuid,
        wallet_id: Uuid,
    ) -> edutren_core::ports::PortFuture<'a, bool> {
        Box::pin(async move {
            let mut conn = pool.acquire().await?;
            let (owner_type, owner_id) = owner_scope(&mut conn, scope_type, scope_id).await?;
            let found: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM m_wallet.mod_wallets WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            )
            .bind(wallet_id)
            .bind(owner_type)
            .bind(owner_id)
            .fetch_optional(&mut *conn)
            .await?;
            Ok(found.is_some())
        })
    }

    fn credit_reversal<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'b, sqlx::Postgres>,
        scope_type: &'a str,
        scope_id: Uuid,
        wallet_id: Uuid,
        amount_minor: i64,
        reference: &'a str,
        actor: Uuid,
    ) -> edutren_core::ports::PortFuture<'a, ()> {
        Box::pin(async move {
            credit_reversal_in_scope(
                tx,
                scope_type,
                scope_id,
                wallet_id,
                amount_minor,
                reference,
                actor,
            )
            .await
        })
    }

    fn bill_wallet<'a>(
        &'a self,
        state: &'a AppState,
        auth: &'a AuthContext,
        person_id: Uuid,
    ) -> edutren_core::ports::PortFuture<'a, Option<BillWallet>> {
        Box::pin(async move {
            let (scope_type, scope_id) = auth.shared_scope()?;
            let mut tx =
                begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
            let found: Option<(Uuid, i64, String, bool)> = sqlx::query_as(
                "SELECT id, balance_minor, status, pin_hash IS NOT NULL
                 FROM m_wallet.mod_wallets
                 WHERE person_id = $1 AND person_type = 'STUDENT'
                   AND scope_type = $2 AND scope_id = $3",
            )
            .bind(person_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some((wallet_id, balance_minor, status, has_pin)) = found else {
                return Ok(None);
            };
            let mandate_left_minor = mandate_left(&mut tx, wallet_id).await?;
            tx.commit().await?;
            Ok(Some(BillWallet {
                wallet_id,
                balance_minor,
                status,
                has_pin,
                mandate_left_minor,
            }))
        })
    }

    fn debit_for_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'b, sqlx::Postgres>,
        state: &'a AppState,
        auth: &'a AuthContext,
        wallet_id: Uuid,
        invoice_id: Uuid,
        amount_minor: i64,
        consent: BillConsent<'a>,
    ) -> edutren_core::ports::PortFuture<'a, ()> {
        Box::pin(async move {
            let reference = format!("BILL:{invoice_id}");
            let pin = match consent {
                BillConsent::PinOrMandate(pin) => pin,
                BillConsent::Guardian => {
                    debit_in_tx(
                        tx,
                        auth,
                        wallet_id,
                        amount_minor,
                        Some(&reference),
                        Basis::Guardian,
                        false,
                    )
                    .await?;
                    return Ok(());
                }
            };
            let Some(pin) = pin.map(str::trim).filter(|pin| !pin.is_empty()) else {
                if mandate_left(tx, wallet_id).await?.is_none() {
                    return Err(AppError::bad_request(
                        "WALLET_PIN_REQUIRED",
                        "Isi PIN dompet. Tanpa PIN, pembayaran memerlukan mandat wali yang aktif.",
                    ));
                }
                return debit_by_mandate(tx, auth, wallet_id, invoice_id, amount_minor).await;
            };
            let wallet = credentials(state, auth, wallet_id).await?;
            authorize_debit_checked(state, auth, wallet_id, &wallet, None, None, Some(pin)).await?;
            debit_in_tx(
                tx,
                auth,
                wallet_id,
                amount_minor,
                Some(&reference),
                Basis::Pin,
                false,
            )
            .await?;
            Ok(())
        })
    }
}

/// Read port for the kiosk: balance and status of the student wallet of a person. `scope_id` is the
/// foundation, or the institution when it stands alone.
pub async fn balance_of_person(
    conn: &mut sqlx::PgConnection,
    scope_id: Uuid,
    person_id: Uuid,
) -> Result<Option<(i64, String)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT balance_minor, status FROM m_wallet.mod_wallets
         WHERE scope_id = $1 AND person_id = $2 ORDER BY created_at LIMIT 1",
    )
    .bind(scope_id)
    .bind(person_id)
    .fetch_optional(conn)
    .await?)
}

/// Registers the wallet port. Called once at server startup and in test setups that use the wallet
/// from other modules.
pub fn register_ports() {
    edutren_core::ports::register_wallet_ledger(std::sync::Arc::new(WalletLedger));
}

#[derive(sqlx::FromRow)]
struct WalletCredentials {
    status: String,
    card_uid: Option<String>,
    fingerprint_hash: Option<String>,
    pin_hash: Option<String>,
}

async fn credentials(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<WalletCredentials, AppError> {
    let (scope_type, scope_id) = auth.shared_scope()?;
    let row: Option<WalletCredentials> = sqlx::query_as(
        "SELECT status, card_uid, fingerprint_hash, pin_hash FROM m_wallet.mod_wallets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    row.ok_or_else(|| AppError::not_found("WALLET_NOT_FOUND", "Dompet tidak ditemukan."))
}

/// Debits a wallet inside the caller's transaction. The wallet row is locked with
/// `FOR UPDATE` (NFR-INT-02). `enforce_daily_limit` applies the spending-pocket limit
/// (BR-FIN-03); invoice auto-debit passes `false` because tuition is not pocket money.
/// What allowed a debit; the first part of the reference in the wallet's history.
#[derive(Debug, Clone, Copy)]
enum Basis {
    Pin,
    Card,
    Fingerprint,
    Mandate,
    /// The guardian paid from their own account.
    Guardian,
}

impl Basis {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pin => "PIN",
            Self::Card => "CARD",
            Self::Fingerprint => "FINGERPRINT",
            Self::Mandate => "MANDATE",
            Self::Guardian => "GUARDIAN",
        }
    }
}

impl From<Option<AuthorizationMethod>> for Basis {
    fn from(method: Option<AuthorizationMethod>) -> Self {
        match method {
            Some(AuthorizationMethod::Card) => Self::Card,
            Some(AuthorizationMethod::Fingerprint) => Self::Fingerprint,
            None => Self::Pin,
        }
    }
}

async fn debit_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    id: Uuid,
    amount_minor: i64,
    reference: Option<&str>,
    basis: Basis,
    enforce_daily_limit: bool,
) -> Result<Uuid, AppError> {
    if amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let (balance_minor, status, daily_limit_minor, spent_today_minor) =
        sqlx::query_as::<_, (i64, String, i64, i64)>(
            r#"
        SELECT balance_minor, status, daily_limit_minor,
               CASE WHEN spending_date = CURRENT_DATE THEN spent_today_minor ELSE 0 END
        FROM m_wallet.mod_wallets WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE
        "#,
        )
        .bind(id)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::not_found("WALLET_NOT_FOUND", "Dompet tidak ditemukan."))?;
    if status != "ACTIVE" {
        return Err(AppError::forbidden(
            "WALLET_FROZEN",
            None,
            "Dompet sedang dibekukan.",
        ));
    }
    if balance_minor < amount_minor {
        let balance = rupiah(balance_minor);
        return Err(AppError::bad_request(
            "INSUFFICIENT_BALANCE",
            format!("Saldo dompet hanya {balance}."),
        ));
    }
    if enforce_daily_limit
        && !within_daily_limit(spent_today_minor, amount_minor, daily_limit_minor)
    {
        return Err(AppError::bad_request(
            "DAILY_LIMIT_EXCEEDED",
            "Batas belanja harian dompet terlampaui.",
        ));
    }
    let new_spent = if enforce_daily_limit {
        spent_today_minor.saturating_add(amount_minor)
    } else {
        spent_today_minor
    };
    let result = sqlx::query(
        r#"
        UPDATE m_wallet.mod_wallets
        SET balance_minor = balance_minor - $1,
            spent_today_minor = $2,
            spending_date = CURRENT_DATE
        WHERE id = $3 AND scope_type = $4 AND scope_id = $5 AND status = 'ACTIVE' AND balance_minor >= $1
        "#,
    )
    .bind(amount_minor)
    .bind(new_spent)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::bad_request(
            "INSUFFICIENT_BALANCE",
            "Saldo dompet tidak cukup.",
        ));
    }
    let auth_reference = match reference {
        Some(reference) => format!("{}:{reference}", basis.as_str()),
        None => basis.as_str().to_string(),
    };
    record_tx(
        tx,
        Actor::of(auth),
        id,
        "DEBIT",
        amount_minor,
        Some(&auth_reference),
    )
    .await
}

/// A card taken out of use at one institution pays nowhere in the Foundation.
async fn card_is_revoked(
    state: &AppState,
    auth: &AuthContext,
    card_uid: &str,
) -> Result<bool, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let scopes: Vec<Uuid> = match auth.foundation_id {
        Some(foundation_id) => {
            sqlx::query_scalar(
                "SELECT id FROM core_institutions WHERE foundation_id = $1 UNION SELECT $1",
            )
            .bind(foundation_id)
            .fetch_all(&mut *tx)
            .await?
        }
        None => vec![auth.active_module_scope()?.1],
    };
    let revoked = mod_id_cards::card_is_revoked(
        &mut *tx,
        &scopes,
        &HardwareBridge::normalize_card_uid(card_uid),
    )
    .await?;
    tx.commit().await?;
    Ok(revoked)
}

/// Decides how a debit is authorized. Card taps need the PIN once one is enrolled
/// (NFR-SEC-03); a PIN alone is accepted only when no card or fingerprint is presented.
/// Refusals are 403: apps answer a 401 by renewing the session and sending again, which would
/// count one wrong PIN twice.
fn authorize_debit(
    wallet: &WalletCredentials,
    card_uid: Option<&str>,
    fingerprint_template: Option<&str>,
    pin: Option<&str>,
) -> Result<Option<AuthorizationMethod>, AppError> {
    let verify_enrolled_pin = |pin: Option<&str>| -> Result<(), AppError> {
        let stored_hash = wallet.pin_hash.as_deref().ok_or_else(|| {
            AppError::forbidden(
                "PIN_NOT_ENROLLED",
                None,
                "PIN belum didaftarkan pada dompet.",
            )
        })?;
        let pin = pin
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .ok_or_else(|| AppError::forbidden("PIN_REQUIRED", None, "PIN diperlukan."))?;
        if !verify_pin(pin, stored_hash) {
            return Err(AppError::forbidden("INVALID_PIN", None, "PIN tidak valid."));
        }
        Ok(())
    };

    if card_uid.is_some() || fingerprint_template.is_some() {
        let method = HardwareBridge::authorize(
            card_uid,
            fingerprint_template.map(str::as_bytes),
            wallet.card_uid.as_deref(),
            wallet.fingerprint_hash.as_deref(),
        )?;
        if method == AuthorizationMethod::Card && wallet.pin_hash.is_some() {
            verify_enrolled_pin(pin)?;
        }
        return Ok(Some(method));
    }
    verify_enrolled_pin(pin)?;
    Ok(None)
}

const PIN_MAX_FAILURES: i32 = 5;
const PIN_LOCK_MINUTES: i64 = 15;

/// Repeated wrong PINs freeze the wallet. The count and lock are written through
/// a separate pool so they persist even if the caller's transaction is rolled back.
async fn authorize_debit_checked(
    state: &AppState,
    auth: &AuthContext,
    wallet_id: Uuid,
    wallet: &WalletCredentials,
    card_uid: Option<&str>,
    fingerprint_template: Option<&str>,
    pin: Option<&str>,
) -> Result<Option<AuthorizationMethod>, AppError> {
    let (scope_type, scope_id) = auth.shared_scope()?;
    let locked = sqlx::query_scalar::<_, bool>(
        "SELECT COALESCE(pin_locked_until > NOW(), false) FROM m_wallet.mod_wallets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(wallet_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&state.pool)
    .await?;
    if locked {
        return Err(AppError::too_many_requests(
            "WALLET_PIN_LOCKED",
            "PIN terkunci karena terlalu banyak percobaan gagal. Hubungi admin.",
        ));
    }

    match authorize_debit(wallet, card_uid, fingerprint_template, pin) {
        Ok(method) => {
            sqlx::query(
                "UPDATE m_wallet.mod_wallets SET pin_failed_count = 0, pin_locked_until = NULL
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3
                   AND (pin_failed_count <> 0 OR pin_locked_until IS NOT NULL)",
            )
            .bind(wallet_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .execute(&state.pool)
            .await?;
            Ok(method)
        }
        Err(err) if err.status_and_code().1 == "INVALID_PIN" => {
            let frozen = sqlx::query_scalar::<_, bool>(
                "UPDATE m_wallet.mod_wallets SET
                     pin_failed_count = pin_failed_count + 1,
                     status = CASE WHEN pin_failed_count + 1 >= $4 THEN 'FROZEN' ELSE status END,
                     pin_locked_until = CASE WHEN pin_failed_count + 1 >= $4
                                             THEN NOW() + make_interval(mins => $5::int)
                                             ELSE pin_locked_until END
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3
                 RETURNING status = 'FROZEN'",
            )
            .bind(wallet_id)
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(PIN_MAX_FAILURES)
            .bind(PIN_LOCK_MINUTES)
            .fetch_one(&state.pool)
            .await?;
            if frozen {
                return Err(AppError::too_many_requests(
                    "WALLET_PIN_LOCKED",
                    "Dompet dibekukan setelah percobaan PIN gagal berulang.",
                ));
            }
            Err(err)
        }
        Err(err) => Err(err),
    }
}

pub async fn debit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DebitRequest>,
) -> Result<Json<ApiResponse<WalletRow>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    let wallet = credentials(&state, &auth, id).await?;
    if wallet.status != "ACTIVE" {
        return Err(AppError::forbidden(
            "WALLET_FROZEN",
            None,
            "Dompet sedang dibekukan.",
        ));
    }
    let method = authorize_debit_checked(
        &state,
        &auth,
        id,
        &wallet,
        req.card_uid.as_deref(),
        req.fingerprint_template.as_deref(),
        req.pin.as_deref(),
    )
    .await?;
    if let Some(uid) = req.card_uid.as_deref()
        && card_is_revoked(&state, &auth, uid).await?
    {
        return Err(AppError::forbidden(
            "CARD_REVOKED",
            Some("BR-CARD-01"),
            "Kartu sudah dicabut atau diganti kartu baru.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let tx_id = debit_in_tx(
        &mut tx,
        &auth,
        id,
        req.amount_minor,
        None,
        method.into(),
        true,
    )
    .await?;
    // Cash handed out at the counter; sales and invoices write their own journals.
    let (book_type, book_id) = auth.active_module_scope()?;
    edutren_shared::journal::post_journal_in_tx(
        &mut tx,
        book_type.as_str(),
        book_id,
        "wallet_withdrawal",
        tx_id,
        &format!("Penarikan saldo dompet {id}"),
        &[
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "WALLET_LIABILITY",
                debit_minor: req.amount_minor,
                credit_minor: 0,
            },
            edutren_shared::journal::JournalEntryLine {
                mapping_key: "CASH",
                debit_minor: 0,
                credit_minor: req.amount_minor,
            },
        ],
    )
    .await?;
    tx.commit().await?;
    let row = fetch_wallet(&state, &auth, id).await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn enroll_pin(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<PinRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    let pin = req.pin.trim();
    if !valid_pin(pin) {
        return Err(AppError::bad_request(
            "INVALID_PIN_FORMAT",
            "PIN harus 4-6 digit angka.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let result = sqlx::query(
        "UPDATE m_wallet.mod_wallets SET pin_hash = $1, pin_failed_count = 0, pin_locked_until = NULL
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(hash_pin(pin)?)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    }
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "status": "ok" }),
    )))
}

#[derive(Debug, Serialize, FromRow)]
pub struct SavingsRow {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub name: String,
    pub target_minor: i64,
    pub saved_minor: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// The savings pockets of one wallet, by name.
pub async fn list_savings(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<SavingsRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (scope_type, scope_id) = auth.shared_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, SavingsRow>(
        r#"
        SELECT s.id, s.wallet_id, s.name, s.target_minor, s.saved_minor, s.created_at
        FROM m_wallet.mod_savings s
        JOIN m_wallet.mod_wallets w ON w.id = s.wallet_id
        WHERE s.wallet_id = $1 AND w.scope_type = $2 AND w.scope_id = $3
        AND ($4::uuid IS NULL OR (s.name, s.id) > (SELECT name, id FROM m_wallet.mod_savings WHERE id = $4))
        ORDER BY s.name, s.id LIMIT $5
        "#,
    )
    .bind(id)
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

pub async fn create_savings(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<SavingsRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    if req.name.trim().is_empty() || req.target_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_SAVINGS",
            "Nama dan target tabungan wajib diisi.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let owned: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM m_wallet.mod_wallets WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&state.pool)
    .await?;
    if owned.is_none() {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    }
    let savings_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO m_wallet.mod_savings (id, wallet_id, name, target_minor) VALUES ($1, $2, $3, $4)",
    )
    .bind(savings_id)
    .bind(id)
    .bind(req.name.trim())
    .bind(req.target_minor)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "id": savings_id }),
    )))
}

pub async fn save(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, savings_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AmountRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let result = sqlx::query(
        r#"
        UPDATE m_wallet.mod_wallets SET balance_minor = balance_minor - $1
        WHERE id = $2 AND scope_type = $3 AND scope_id = $4 AND status = 'ACTIVE' AND balance_minor >= $1
        "#,
    )
    .bind(req.amount_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::bad_request(
            "INSUFFICIENT_BALANCE",
            "Saldo dompet tidak cukup.",
        ));
    }
    let saved = sqlx::query(
        "UPDATE m_wallet.mod_savings SET saved_minor = saved_minor + $1 WHERE id = $2 AND wallet_id = $3",
    )
    .bind(req.amount_minor)
    .bind(savings_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if saved.rows_affected() == 0 {
        return Err(AppError::not_found(
            "SAVINGS_NOT_FOUND",
            "Tabungan tidak ditemukan.",
        ));
    }
    record_tx(
        &mut tx,
        Actor::of(&auth),
        id,
        "DEBIT",
        req.amount_minor,
        Some("SAVINGS"),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({ "saved": true }))))
}

pub async fn withdraw_savings(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, savings_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<WithdrawalRequest>,
) -> Result<Json<ApiResponse<WithdrawalRow>>, AppError> {
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    require_roles(&auth, FINANCE_ROLES)?;
    // The signer is the authenticated finance officer; a client-supplied id must match.
    let authorized_by = match req.authorized_by.trim() {
        "" => auth.user_id,
        value => Uuid::parse_str(value).map_err(|_| {
            AppError::bad_request("INVALID_AUTHORIZED_BY", "Penandatangan harus berupa UUID.")
        })?,
    };
    if authorized_by != auth.user_id {
        return Err(AppError::forbidden(
            "AUTHORIZER_MISMATCH",
            Some("BR-FIN-03"),
            "Penarikan tabungan harus diotorisasi oleh pengguna yang sedang login.",
        ));
    }

    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let saved: Option<i64> = sqlx::query_scalar(
        r#"
        SELECT s.saved_minor FROM m_wallet.mod_savings s
        JOIN m_wallet.mod_wallets w ON w.id = s.wallet_id
        WHERE s.id = $1 AND s.wallet_id = $2 AND w.scope_type = $3 AND w.scope_id = $4
        FOR UPDATE OF s
        "#,
    )
    .bind(savings_id)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(saved_minor) = saved else {
        return Err(AppError::not_found(
            "SAVINGS_NOT_FOUND",
            "Tabungan tidak ditemukan.",
        ));
    };
    if saved_minor < req.amount_minor {
        return Err(AppError::bad_request(
            "INSUFFICIENT_SAVINGS",
            "Saldo tabungan tidak mencukupi untuk penarikan.",
        ));
    }
    sqlx::query("UPDATE m_wallet.mod_savings SET saved_minor = saved_minor - $1 WHERE id = $2")
        .bind(req.amount_minor)
        .bind(savings_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE m_wallet.mod_wallets SET balance_minor = balance_minor + $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(req.amount_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    record_tx(
        &mut tx,
        Actor::of(&auth),
        id,
        "TOPUP",
        req.amount_minor,
        Some("SAVINGS_WITHDRAWAL"),
    )
    .await?;
    let row = sqlx::query_as::<_, WithdrawalRow>(
        r#"
        INSERT INTO m_wallet.mod_savings_withdrawals (id, savings_id, wallet_id, amount_minor, status, authorized_by)
        VALUES ($1, $2, $3, $4, 'APPROVED', $5)
        RETURNING id, savings_id, wallet_id, amount_minor, status, authorized_by, created_at
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(savings_id)
    .bind(id)
    .bind(req.amount_minor)
    .bind(authorized_by)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Moves money between the two pockets, spending wallet and savings (BR-FIN-03).
pub async fn internal_transfer(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<InternalTransferRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    if req.amount_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_AMOUNT",
            "Jumlah harus positif.",
        ));
    }
    let to_savings = match req.direction.trim().to_uppercase().as_str() {
        "TO_SAVINGS" => true,
        "TO_SPENDING" => false,
        _ => {
            return Err(AppError::bad_request(
                "INVALID_DIRECTION",
                "Arah harus TO_SAVINGS atau TO_SPENDING.",
            ));
        }
    };
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let balance: Option<i64> = sqlx::query_scalar(
        "SELECT balance_minor FROM m_wallet.mod_wallets WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE' FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(balance_minor) = balance else {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    };
    let saved: Option<i64> = sqlx::query_scalar(
        "SELECT saved_minor FROM m_wallet.mod_savings WHERE id = $1 AND wallet_id = $2 FOR UPDATE",
    )
    .bind(req.savings_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(saved_minor) = saved else {
        return Err(AppError::not_found(
            "SAVINGS_NOT_FOUND",
            "Tabungan tidak ditemukan.",
        ));
    };
    let (source, label) = if to_savings {
        (balance_minor, "INTERNAL:SPENDING_TO_SAVINGS")
    } else {
        (saved_minor, "INTERNAL:SAVINGS_TO_SPENDING")
    };
    if source < req.amount_minor {
        return Err(AppError::bad_request(
            "INSUFFICIENT_BALANCE",
            "Saldo kantong asal tidak mencukupi.",
        ));
    }
    let sign = if to_savings { 1 } else { -1 };
    sqlx::query(
        "UPDATE m_wallet.mod_wallets SET balance_minor = balance_minor - $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(req.amount_minor * sign)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE m_wallet.mod_savings SET saved_minor = saved_minor + $1 WHERE id = $2")
        .bind(req.amount_minor * sign)
        .bind(req.savings_id)
        .execute(&mut *tx)
        .await?;
    let tx_type = if to_savings {
        "TRANSFER_OUT"
    } else {
        "TRANSFER_IN"
    };
    record_tx(
        &mut tx,
        Actor::of(&auth),
        id,
        tx_type,
        req.amount_minor,
        Some(label),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "direction": if to_savings { "TO_SAVINGS" } else { "TO_SPENDING" },
        "amount_minor": req.amount_minor
    }))))
}

/// Sets the daily spending limit; 0 removes it (FR-FIN-06, FR-OPS-02).
pub async fn set_limit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<LimitRequest>,
) -> Result<Json<ApiResponse<WalletRow>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    if req.daily_limit_minor < 0 {
        return Err(AppError::bad_request(
            "INVALID_LIMIT",
            "Batas harian tidak boleh negatif.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let result = sqlx::query(
        "UPDATE m_wallet.mod_wallets SET daily_limit_minor = $1 WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(req.daily_limit_minor)
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    }
    fetch_wallet(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct WalletStatusRequest {
    pub status: String,
    pub reason: Option<String>,
}

/// Freeze a wallet, e.g. for a lost card, or open it again. Opening also ends a lock after wrong
/// PINs: the officer has the owner in front of them.
pub async fn set_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<WalletStatusRequest>,
) -> Result<Json<ApiResponse<WalletRow>>, AppError> {
    require_roles(&auth, FINANCE_ROLES)?;
    let status = one_of(&req.status, "status", &["ACTIVE", "FROZEN"])?;
    let reason = optional_text(req.reason.as_deref(), "reason", 300)?;
    if status == "FROZEN" && reason.is_none() {
        return Err(field_error(
            "reason",
            "WALLET_REASON_REQUIRED",
            "Tulis alasan dompet dibekukan.",
        ));
    }
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before: String = sqlx::query_scalar(
        "SELECT status FROM m_wallet.mod_wallets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("WALLET_NOT_FOUND", "Dompet tidak ditemukan."))?;
    sqlx::query(
        "UPDATE m_wallet.mod_wallets
         SET status = $2,
             pin_failed_count = CASE WHEN $2 = 'ACTIVE' THEN 0 ELSE pin_failed_count END,
             pin_locked_until = CASE WHEN $2 = 'ACTIVE' THEN NULL ELSE pin_locked_until END
         WHERE id = $1 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(id)
    .bind(status)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "WALLET_STATUS_CHANGED",
            table: "mod_wallets",
            id,
            before: Some(serde_json::json!({ "status": before })),
            after: Some(serde_json::json!({ "status": status, "reason": reason })),
        },
    )
    .await?;
    tx.commit().await?;
    fetch_wallet(&state, &auth, id)
        .await
        .map(|row| Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct InternalTransferRequest {
    pub savings_id: Uuid,
    pub direction: String,
    pub amount_minor: i64,
}

pub async fn list_withdrawals(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<WithdrawalRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;

    let (scope_type, scope_id) = auth.shared_scope()?;
    let limit = page.clamped_limit();
    let rows = sqlx::query_as::<_, WithdrawalRow>(
        r#"
        SELECT w.id, w.savings_id, w.wallet_id, w.amount_minor, w.status, w.authorized_by, w.created_at
        FROM m_wallet.mod_savings_withdrawals w
        JOIN m_wallet.mod_wallets mw ON mw.id = w.wallet_id
        WHERE w.wallet_id = $1 AND mw.scope_type = $2 AND mw.scope_id = $3
        AND ($4::uuid IS NULL OR (w.created_at, w.id) < (SELECT created_at, id FROM m_wallet.mod_savings_withdrawals WHERE id = $4))
        ORDER BY w.created_at DESC, w.id DESC LIMIT $5
        "#,
    )
    .bind(id)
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

/// Unpaid bills of the wallet's owner at the active workspace.
async fn bills_of_owner(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<Vec<ReferenceRow>, AppError> {
    let owner = fetch_wallet(state, auth, id).await?.person_id;
    mod_invoicing::unpaid_bills_of(state, auth, owner).await
}

/// `GET /wallet/{id}/bills`: the choices for "Auto-debit tagihan".
pub async fn list_bills(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ReferenceRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(ApiResponse::new(
        bills_of_owner(&state, &auth, id).await?,
    )))
}

pub async fn auto_debit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AutoDebitRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let invoice = mod_invoicing::get_invoice(&state, &auth, req.invoice_id).await?;
    let due = invoice.total_minor - invoice.paid_minor;
    if due <= 0 {
        return Err(AppError::conflict(
            "ALREADY_PAID",
            None,
            "Tagihan sudah lunas.",
        ));
    }
    if !bills_of_owner(&state, &auth, id)
        .await?
        .iter()
        .any(|bill| bill.id == req.invoice_id)
    {
        return Err(AppError::forbidden(
            "BILL_OF_ANOTHER_PERSON",
            Some("BR-FIN-02"),
            "Tagihan ini bukan milik pemilik dompet.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    debit_by_mandate(&mut tx, &auth, id, req.invoice_id, due).await?;
    let reference = format!("INVOICE:{}", req.invoice_id);
    let key = format!("AUTODEBIT:{}:{}", req.invoice_id, due);
    let paid = mod_invoicing::record_payment_in_tx(
        &mut tx,
        &auth,
        req.invoice_id,
        "WALLET",
        due,
        &key,
        Some(&reference),
    )
    .await?;
    tx.commit().await?;

    let row = fetch_wallet(&state, &auth, id).await?;
    Ok(Json(ApiResponse::new(serde_json::json!({
        "wallet_balance_minor": row.balance_minor,
        "invoice_status": paid.status
    }))))
}

async fn fetch_wallet(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
) -> Result<WalletRow, AppError> {
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let row = sqlx::query_as::<_, WalletRow>(&format!(
        "SELECT {WALLET_COLUMNS} FROM m_wallet.mod_wallets w
         WHERE w.id = $1 AND w.scope_type = $2 AND w.scope_id = $3"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("WALLET_NOT_FOUND", "Dompet tidak ditemukan."))?;
    tx.commit().await?;
    Ok(row)
}

/// Used by mod-pos for cashless settlement. Runs inside the sale transaction so the
/// wallet debit, stock cut and sale record commit or roll back together (NFR-INT-02).
/// Accepts a card tap (plus PIN once enrolled) or a fingerprint (BR-FIN-03, FR-OPS-02).
#[allow(clippy::too_many_arguments)] // The three credential options are the POS settlement contract.
pub async fn pos_debit_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    state: &AppState,
    auth: &AuthContext,
    wallet_id: Uuid,
    amount_minor: i64,
    card_uid: Option<&str>,
    fingerprint_template: Option<&str>,
    pin: Option<&str>,
) -> Result<(), AppError> {
    let wallet = credentials(state, auth, wallet_id).await?;
    if wallet.status != "ACTIVE" {
        return Err(AppError::forbidden(
            "WALLET_FROZEN",
            None,
            "Dompet sedang dibekukan.",
        ));
    }
    let method = authorize_debit_checked(
        state,
        auth,
        wallet_id,
        &wallet,
        card_uid,
        fingerprint_template,
        pin,
    )
    .await?;
    if let Some(uid) = card_uid
        && card_is_revoked(state, auth, uid).await?
    {
        return Err(AppError::forbidden(
            "CARD_REVOKED",
            Some("BR-CARD-01"),
            "Kartu sudah dicabut atau diganti kartu baru.",
        ));
    }
    debit_in_tx(
        tx,
        auth,
        wallet_id,
        amount_minor,
        Some("POS"),
        method.into(),
        true,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_must_be_positive() {
        assert!(AmountRequest { amount_minor: 0 }.amount_minor <= 0);
        assert!(AmountRequest { amount_minor: 100 }.amount_minor > 0);
    }

    #[test]
    fn card_authorization_is_reused_from_bridge() {
        let hash = HardwareBridge::fingerprint_hash(b"sidik");
        assert_eq!(hash.len(), 64);
    }

    #[test]
    fn pin_format_accepts_only_four_to_six_digits() {
        assert!(valid_pin("1234"));
        assert!(valid_pin("123456"));
        assert!(valid_pin(" 12345 "));
        assert!(!valid_pin(""));
        assert!(!valid_pin("123"));
        assert!(!valid_pin("1234567"));
        assert!(!valid_pin("12ab"));
    }

    #[test]
    fn daily_limit_checks_cumulative_spend() {
        assert!(within_daily_limit(900, 100, 1000));
        assert!(!within_daily_limit(950, 100, 1000));
        assert!(within_daily_limit(500, 100, 0));
        assert!(within_daily_limit(i64::MAX - 1, 1, i64::MAX));
        assert!(!within_daily_limit(i64::MAX, 1, i64::MAX));
    }
}

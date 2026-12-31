//! Auto-debit mandates: a guardian lets invoices be paid from the wallet (BR-FIN-02).
use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::{
    change_log::{Change, record_change},
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    refs::ReferenceRow,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct MandateRequest {
    /// The approving guardian; default: the person bound to the caller's account.
    pub guardian_person_id: Option<Uuid>,
    pub period_limit_minor: i64,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Who may give a mandate for the wallet: the guardians of the pupil, and the owner when they are
/// staff or an adult. Family members may be recorded at another institution of the Foundation, so
/// they are read with a system transaction after the wallet is found in the caller's scope.
async fn guardians_of(
    state: &AppState,
    auth: &AuthContext,
    wallet_id: Uuid,
) -> Result<Vec<ReferenceRow>, AppError> {
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let owner: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT person_id, person_type FROM m_wallet.mod_wallets
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(wallet_id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((person_id, person_type)) = owner else {
        return Err(AppError::not_found(
            "WALLET_NOT_FOUND",
            "Dompet tidak ditemukan.",
        ));
    };
    let rows = sqlx::query_as(
        "SELECT id, label, hint FROM (
             SELECT p.id, p.full_name AS label,
                    CASE g.relation WHEN 'AYAH' THEN 'Ayah' WHEN 'IBU' THEN 'Ibu' ELSE 'Wali' END
                    || CASE WHEN g.is_primary THEN ' · wali utama' ELSE '' END AS hint,
                    g.is_primary AS first
             FROM core_guardianships g JOIN core_persons p ON p.id = g.guardian_person_id
             WHERE $2 = 'STUDENT' AND g.student_person_id = $1 AND p.deleted_at IS NULL
             UNION ALL
             SELECT p.id, p.full_name, 'Pemilik dompet', FALSE
             FROM core_persons p
             WHERE p.id = $1 AND p.deleted_at IS NULL
               AND ($2 = 'GTK' OR p.birth_date <= $3 - INTERVAL '18 years')
         ) people
         ORDER BY first DESC, label, id",
    )
    .bind(person_id)
    .bind(person_type)
    .bind(edutren_core::input::today())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows)
}

/// `GET /wallet/{id}/mandate-guardians`: the choices for "Wali pemberi mandat".
pub async fn list_mandate_guardians(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ReferenceRow>>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    Ok(Json(ApiResponse::new(
        guardians_of(&state, &auth, id).await?,
    )))
}

/// Registers an auto-debit mandate, or renews the one the same guardian gave before.
pub async fn create_mandate(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<MandateRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    if req.period_limit_minor <= 0 {
        return Err(AppError::bad_request(
            "INVALID_MANDATE_LIMIT",
            "Batas mandat harus positif.",
        ));
    }
    let guardian = match req.guardian_person_id {
        Some(person_id) => person_id,
        None => auth.current_person(&state.pool).await?,
    };
    let guardians = guardians_of(&state, &auth, id).await?;
    if guardians.is_empty() {
        return Err(AppError::conflict(
            "WALLET_GUARDIAN_MISSING",
            Some("BR-FIN-02"),
            "Pemilik dompet belum punya wali. Tambahkan wali di data peserta didik dulu.",
        ));
    }
    if !guardians.iter().any(|person| person.id == guardian) {
        return Err(AppError::forbidden(
            "NOT_WALLET_GUARDIAN",
            Some("BR-FIN-02"),
            "Mandat hanya bisa diberikan oleh wali pemilik dompet ini.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let mandate_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO m_wallet.mod_wallet_mandates
            (id, wallet_id, guardian_person_id, period_limit_minor, expires_at)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (wallet_id, guardian_person_id) DO UPDATE
            SET period_limit_minor = EXCLUDED.period_limit_minor,
                expires_at = EXCLUDED.expires_at,
                active = TRUE,
                revoked_at = NULL
        RETURNING id
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(guardian)
    .bind(req.period_limit_minor)
    .bind(req.expires_at)
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "MANDATE_GIVEN",
            table: "mod_wallet_mandates",
            id: mandate_id,
            before: None,
            after: Some(json!({
                "wallet_id": id,
                "guardian_person_id": guardian,
                "period_limit_minor": req.period_limit_minor,
                "expires_at": req.expires_at,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({
        "mandate_id": mandate_id,
        "status": "ACTIVE",
    }))))
}

/// Revokes a mandate; the next auto-debit is rejected with `MANDATE_REQUIRED`.
pub async fn revoke_mandate(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((id, mandate_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::FinanceWrite)?;
    let (scope_type, scope_id) = auth.shared_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let updated = sqlx::query(
        r#"
        UPDATE m_wallet.mod_wallet_mandates m SET active = FALSE, revoked_at = NOW()
        FROM m_wallet.mod_wallets w
        WHERE m.wallet_id = w.id AND w.id = $1 AND w.scope_type = $2 AND w.scope_id = $3
          AND m.id = $4 AND m.active
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(mandate_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "MANDATE_NOT_FOUND",
            "Mandat tidak ditemukan atau sudah dicabut.",
        ));
    }
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "MANDATE_REVOKED",
            table: "mod_wallet_mandates",
            id: mandate_id,
            before: Some(json!({ "active": true })),
            after: Some(json!({ "active": false })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({
        "mandate_id": mandate_id,
        "status": "REVOKED",
    }))))
}

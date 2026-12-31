//! People who may own a wallet: pupils and staff of every institution in the Foundation (K-108).
//!
//! Other reference lists stop at the active workspace. A wallet serves the whole Foundation, so
//! this list reads all of its institutions with a filter of its own instead of row security.
use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_shared::{AppError, PaginatedResponse};
use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    db::begin_system_tx,
    middleware::AuthContext,
    permissions::{Permission, require_read_permission},
    refs::ReferenceRow,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct PeopleQuery {
    pub q: Option<String>,
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
    /// Comma separated ids: names exactly these people.
    pub ids: Option<String>,
}

const STUDENTS: &str = "
    SELECT DISTINCT ON (s.person_id) s.person_id AS id, s.full_name AS label,
           CONCAT_WS(' · ', NULLIF(s.nis, ''), i.name) AS hint
    FROM m_students.mod_students s
    LEFT JOIN core_institutions i ON i.id = s.scope_id
    WHERE s.person_id IS NOT NULL AND (s.scope_id = $1 OR i.foundation_id = $1)
    ORDER BY s.person_id, s.created_at DESC";

const EMPLOYEES: &str = "
    SELECT DISTINCT ON (e.person_id) e.person_id AS id, e.full_name AS label,
           CONCAT_WS(' · ', COALESCE(NULLIF(e.member_number, ''), e.position), i.name) AS hint
    FROM m_employees.mod_employees e
    LEFT JOIN core_institutions i ON i.id = e.scope_id
    WHERE e.person_id IS NOT NULL AND (e.scope_id = $1 OR i.foundation_id = $1)
    ORDER BY e.person_id, e.created_at DESC";

/// Who gave a mandate for a wallet of this scope, to show their name in the Foundation's list too.
const MANDATE_GIVERS: &str = "
    SELECT DISTINCT p.id, p.full_name AS label, NULL::text AS hint
    FROM m_wallet.mod_wallet_mandates m
    JOIN m_wallet.mod_wallets w ON w.id = m.wallet_id
    JOIN core_persons p ON p.id = m.guardian_person_id
    WHERE w.scope_id = $1";

fn owners_sql(person_type: &str) -> Result<&'static str, AppError> {
    match person_type {
        "STUDENT" => Ok(STUDENTS),
        "GTK" => Ok(EMPLOYEES),
        _ => Err(AppError::bad_request(
            "INVALID_PERSON_TYPE",
            "Jenis orang harus GTK atau STUDENT.",
        )),
    }
}

/// Refuses a person who neither studies nor works anywhere in the caller's Foundation.
pub async fn ensure_owner(
    state: &AppState,
    auth: &AuthContext,
    person_type: &str,
    person_id: Uuid,
) -> Result<(), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let known = is_owner(&mut tx, auth, person_type, person_id).await?;
    tx.commit().await?;
    if known {
        return Ok(());
    }
    Err(AppError::not_found(
        "REFERENCE_NOT_FOUND",
        "Pemilik dompet tidak ditemukan di Yayasan ini. Pilih dari daftar peserta didik atau pegawai.",
    ))
}

async fn is_owner(
    conn: &mut PgConnection,
    auth: &AuthContext,
    person_type: &str,
    person_id: Uuid,
) -> Result<bool, AppError> {
    let (_, scope_id) = auth.shared_scope()?;
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM ({}) owner WHERE owner.id = $2)",
        owners_sql(person_type)?
    ))
    .bind(scope_id)
    .bind(person_id)
    .fetch_one(conn)
    .await?)
}

/// `GET /wallet/people/{kind}`: `students` and `staff` a wallet can be opened for, with their
/// institution, or the `guardians` who gave a mandate.
pub async fn list_people(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(kind): Path<String>,
    Query(query): Query<PeopleQuery>,
) -> Result<Json<PaginatedResponse<ReferenceRow>>, AppError> {
    require_read_permission(&auth, &[Permission::FinanceRead])?;
    let (_, scope_id) = auth.shared_scope()?;
    let people = match kind.as_str() {
        "students" => STUDENTS,
        "staff" => EMPLOYEES,
        "guardians" => MANDATE_GIVERS,
        _ => {
            return Err(AppError::not_found(
                "REFERENCE_NOT_FOUND",
                "Daftar ini tidak ada.",
            ));
        }
    };
    let limit = query.limit.unwrap_or(25).clamp(1, 100);
    let ids: Option<Vec<Uuid>> = query.ids.as_deref().map(|ids| {
        ids.split(',')
            .filter_map(|id| id.trim().parse().ok())
            .take(100)
            .collect()
    });
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{q}%"));
    let sql = format!(
        "WITH owner AS ({people})
         SELECT id, label, hint FROM owner
         WHERE ($2::uuid[] IS NULL OR id = ANY($2))
           AND ($3::text IS NULL OR label ILIKE $3 OR hint ILIKE $3)
           AND ($4::uuid IS NULL
                OR (label, id) > (SELECT last.label, last.id FROM owner last WHERE last.id = $4))
         ORDER BY label, id LIMIT $5"
    );
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows: Vec<ReferenceRow> = sqlx::query_as(&sql)
        .bind(scope_id)
        .bind(ids)
        .bind(needle)
        .bind(query.cursor)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

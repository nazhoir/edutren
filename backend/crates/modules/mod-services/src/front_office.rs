//! Guest Book: visiting guests, the employee they are visiting, and the exit time.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::refs::ensure_reference;
use edutren_core::{middleware::AuthContext, state::AppState};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::{self, ListQuery, Listing};

const VISITORS: Listing = Listing {
    table: "m_front_office.fo_visitors",
    search: Some("visitor_name"),
    has_status: true,
    parent: None,
};

#[derive(Debug, Deserialize)]
pub struct VisitorRequest {
    pub visitor_name: String,
    pub purpose: String,
    pub organization: Option<String>,
    pub phone: Option<String>,
    pub host_person_id: Option<Uuid>,
    pub host_name: Option<String>,
}

pub async fn list_front_office_visitors(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::LetterProcess])?;
    Ok(Json(common::page(&state, &auth, &VISITORS, &query).await?))
}

pub async fn check_in_visitor(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<VisitorRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::LetterProcess)?;
    let name = common::required(
        &req.visitor_name,
        "VISITOR_NAME_REQUIRED",
        "Nama tamu wajib diisi.",
    )?;
    let purpose = common::required(&req.purpose, "PURPOSE_REQUIRED", "Keperluan wajib diisi.")?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    ensure_reference(
        &state.pool,
        "persons",
        "host_person_id",
        &auth,
        req.host_person_id,
    )
    .await?;
    let host_name = match (req.host_person_id, common::optional(&req.host_name)) {
        (_, Some(name)) => Some(name.to_string()),
        (Some(person_id), None) => edutren_core::people::lookup(&state.pool, person_id)
            .await?
            .map(|person| person.full_name),
        (None, None) => None,
    };
    let id = Uuid::now_v7();
    let mut tx = common::tenant_tx(&state, &auth).await?;
    sqlx::query(
        r#"
        INSERT INTO m_front_office.fo_visitors
            (id, scope_type, scope_id, visitor_name, organization, phone, purpose, host_person_id, host_name)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#,
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(common::optional(&req.organization))
    .bind(common::optional(&req.phone))
    .bind(purpose)
    .bind(req.host_person_id)
    .bind(host_name)
    .execute(&mut *tx)
    .await?;
    let row = common::one(&mut tx, VISITORS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn check_out_visitor(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::LetterProcess)?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let result = sqlx::query(
        "UPDATE m_front_office.fo_visitors SET status = 'OUT', checked_out_at = NOW(), updated_at = NOW() \
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 AND status = 'IN'",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found(
            "VISITOR_NOT_IN",
            "Tamu tidak ditemukan atau sudah keluar.",
        ));
    }
    let row = common::one(&mut tx, VISITORS.table, id, scope_type, scope_id).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// Today's summary: the number of guests who came and those still on site.
pub async fn front_office_today(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::LetterProcess])?;
    let (scope_type, scope_id) = common::scope(&auth)?;
    let mut tx = common::tenant_tx(&state, &auth).await?;
    let (arrived, inside): (i64, i64) = sqlx::query_as(
        r#"
        SELECT COUNT(*), COUNT(*) FILTER (WHERE status = 'IN')
        FROM m_front_office.fo_visitors
        WHERE scope_type = $1 AND scope_id = $2 AND checked_in_at >= date_trunc('day', NOW())
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "arrived_today": arrived, "still_inside": inside }),
    )))
}

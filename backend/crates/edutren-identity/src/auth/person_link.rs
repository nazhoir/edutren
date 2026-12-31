//! Links an account to a person by hand.
//!
//! The database links accounts by NIK on its own. When the NIK is missing or typed wrong on one
//! side, an administrator picks the person here; without a link the account sees no attendance,
//! leave, payslip, or grades of its own.
use axum::{
    Json,
    extract::{Path, State},
};
use edutren_shared::{ApiResponse, AppError};
use serde::Deserialize;
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use super::active_scope;
use crate::{
    change_log::{Change, record_change},
    db::begin_system_tx,
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    refs::reference_in_scope,
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct LinkPersonRequest {
    pub person_id: Uuid,
}

/// Pupils, staff, alumni, and guardians recorded in the active workspace.
async fn is_known(state: &AppState, auth: &AuthContext, person_id: Uuid) -> Result<bool, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    reference_in_scope(
        &state.pool,
        "persons",
        scope_type,
        scope_id,
        auth.foundation_id,
        person_id,
    )
    .await
}

/// Link an account of the active workspace to one of the people recorded there.
#[utoipa::path(
    put,
    path = "/api/v1/auth/users/{user_id}/person",
    tag = "Auth",
    request_body = LinkPersonRequest,
    responses((status = 200, body = ApiResponse<serde_json::Value>))
)]
pub async fn link_person(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(user_id): Path<Uuid>,
    Json(req): Json<LinkPersonRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;
    if !is_known(&state, &auth, req.person_id).await? {
        return Err(AppError::not_found(
            "PERSON_NOT_FOUND",
            "Orang ini tidak tercatat di ruang kerja ini.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let account = sqlx::query(
        "SELECT u.person_id FROM core_users u
         WHERE u.id = $1 AND EXISTS (
             SELECT 1 FROM core_context_memberships m
             WHERE m.user_id = u.id AND m.is_active
               AND (m.scope_type = $2 OR m.scope_type IN ('GUARDIAN', 'STUDENT'))
               AND ($3::uuid IS NULL OR m.foundation_id = $3)
               AND ($4::uuid IS NULL OR m.institution_id = $4))
         FOR UPDATE OF u",
    )
    .bind(user_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "USER_NOT_IN_WORKSPACE",
            "Pengguna tidak memiliki penugasan pada ruang kerja ini.",
        )
    })?;
    let before: Option<Uuid> = account.get("person_id");
    // An account linked elsewhere belongs to that workspace's administrator.
    if let Some(linked) = before
        && linked != req.person_id
        && !is_known(&state, &auth, linked).await?
    {
        return Err(AppError::forbidden(
            "PERSON_LINKED_ELSEWHERE",
            None,
            "Akun ini sudah ditautkan ke data orang di lembaga lain. Minta admin lembaga itu mengubahnya.",
        ));
    }
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_users WHERE person_id = $1 AND id <> $2)",
    )
    .bind(req.person_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "PERSON_ALREADY_LINKED",
            None,
            "Orang ini sudah punya akun lain.",
        ));
    }
    sqlx::query("UPDATE core_users SET person_id = $1, updated_at = NOW() WHERE id = $2")
        .bind(req.person_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "ACCOUNT_PERSON_LINKED",
            table: "core_users",
            id: user_id,
            before: Some(serde_json::json!({ "person_id": before })),
            after: Some(serde_json::json!({ "person_id": req.person_id })),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        serde_json::json!({ "person_id": req.person_id }),
    )))
}

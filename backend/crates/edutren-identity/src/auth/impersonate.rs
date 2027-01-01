//! "Masuk sebagai": an administrator opens the account of an employee, student, or guardian of
//! the active workspace (K-122). What the visit may not do is in `edutren_core::impersonation`.
use axum::{Json, Router, extract::State, routing::post};
use chrono::{DateTime, Duration, Utc};
use edutren_core::impersonation::{self, Impersonation, MAX_MINUTES};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    AuthTokenResponse, ContextMembershipDto, active_scope, default_scope_from_ctx, devices,
    encode_access_token, fetch_user_contexts, resolve_role_permissions,
};
use crate::{
    change_log::{Change, record_change},
    db::begin_system_tx,
    middleware::{ADMIN_ROLES, AuthContext, require_roles},
    permissions::Permission,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/impersonations", post(start))
        .route("/impersonations/stop", post(stop))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartRequest {
    /// The role to open: one person can be a teacher and a guardian.
    pub membership_id: Uuid,
    /// Why; the owner of the account reads it.
    pub reason: String,
}

/// What the web shows while an administrator is in someone's account.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitDto {
    pub admin_name: String,
    pub reason: String,
    pub expires_at: DateTime<Utc>,
}

fn same_workspace(a: &ContextMembershipDto, foundation: Option<Uuid>, inst: Option<Uuid>) -> bool {
    match inst {
        Some(id) => a.institution_id == Some(id),
        None => a.institution_id.is_none() && a.foundation_id == foundation,
    }
}

/// The roles the session can change to. An administrator stays in the workspace they manage,
/// even when the owner of the account also works elsewhere.
pub(super) async fn visible_contexts(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Vec<ContextMembershipDto>, AppError> {
    let mut contexts = fetch_user_contexts(state, auth.user_id).await?;
    if impersonation::current().is_some() {
        contexts.retain(|context| same_workspace(context, auth.foundation_id, auth.institution_id));
    }
    Ok(contexts)
}

pub(super) async fn visit_of_request(state: &AppState) -> Result<Option<VisitDto>, AppError> {
    let Some(visit) = impersonation::current() else {
        return Ok(None);
    };
    let row = sqlx::query(
        "SELECT a.full_name, i.reason, i.expires_at FROM core_impersonations i
         JOIN core_users a ON a.id = i.admin_user_id WHERE i.id = $1",
    )
    .bind(visit.id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.map(|row| VisitDto {
        admin_name: row.get("full_name"),
        reason: row.get("reason"),
        expires_at: row.get("expires_at"),
    }))
}

pub(super) async fn expires_at(state: &AppState, visit: Impersonation) -> Result<i64, AppError> {
    let until: DateTime<Utc> =
        sqlx::query_scalar("SELECT expires_at FROM core_impersonations WHERE id = $1")
            .bind(visit.id)
            .fetch_one(&state.pool)
            .await?;
    Ok(until.timestamp())
}

/// Open the account behind one membership of the active workspace.
///
/// Refused for administrators: with their account an administrator could reach what their own
/// role does not give, and the log would show the wrong one of two equals.
#[utoipa::path(
    post,
    path = "/api/v1/auth/impersonations",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = StartRequest,
    responses((status = 200, body = ApiResponse<AuthTokenResponse>))
)]
pub async fn start(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<StartRequest>,
) -> Result<Json<ApiResponse<AuthTokenResponse>>, AppError> {
    require_roles(&auth, ADMIN_ROLES)?;
    let (scope_type, foundation_id, institution_id) = active_scope(&auth)?;
    let reason = req.reason.trim();
    if !(5..=300).contains(&reason.chars().count()) {
        return Err(AppError::bad_request(
            "REASON_REQUIRED",
            "Isi alasannya, 5 sampai 300 huruf. Pemilik akun akan membacanya.",
        ));
    }

    let mut tx = begin_system_tx(&state.pool).await?;
    let target = sqlx::query(
        "SELECT u.id, u.full_name, u.is_active, u.is_superadmin, u.token_version
         FROM core_context_memberships m
         JOIN core_users u ON u.id = m.user_id
         WHERE m.id = $1 AND m.is_active
           AND (m.scope_type = $2
                OR ($4::uuid IS NOT NULL AND m.scope_type IN ('GUARDIAN', 'STUDENT')))
           AND ($3::uuid IS NULL OR m.foundation_id = $3)
           AND ($4::uuid IS NULL OR m.institution_id = $4)",
    )
    .bind(req.membership_id)
    .bind(&scope_type)
    .bind(foundation_id)
    .bind(institution_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "MEMBERSHIP_NOT_FOUND",
            "Pengguna ini tidak ada pada ruang kerja yang sedang dibuka.",
        )
    })?;
    let target_id: Uuid = target.get("id");
    if target_id == auth.user_id {
        return Err(AppError::bad_request(
            "CANNOT_IMPERSONATE_SELF",
            "Ini akun Anda sendiri.",
        ));
    }
    if !target.get::<bool, _>("is_active") {
        return Err(AppError::conflict(
            "ACCOUNT_NOT_ACTIVE",
            None,
            "Akun ini belum diaktifkan pemiliknya atau sedang dinonaktifkan.",
        ));
    }
    let contexts = fetch_user_contexts(&state, target_id).await?;
    let mut is_admin: bool = target.get("is_superadmin");
    for context in &contexts {
        is_admin |= resolve_role_permissions(&state, context)
            .await?
            .iter()
            .any(|granted| granted == Permission::Manage.as_str());
    }
    if is_admin {
        return Err(AppError::forbidden(
            "CANNOT_IMPERSONATE_ADMIN",
            None,
            "Akun admin tidak dapat dibuka admin lain. Minta pemiliknya masuk sendiri.",
        ));
    }

    let visit = Impersonation {
        id: Uuid::now_v7(),
        admin_id: auth.user_id,
    };
    let until = Utc::now() + Duration::minutes(MAX_MINUTES);
    // One visit at a time: a forgotten one does not stay open next to the new one.
    sqlx::query(
        "UPDATE core_impersonations SET ended_at = NOW()
         WHERE admin_user_id = $1 AND ended_at IS NULL",
    )
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO core_impersonations
             (id, admin_user_id, admin_token_version, target_user_id, membership_id, reason, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(visit.id)
    .bind(auth.user_id)
    .bind(auth.token_version)
    .bind(target_id)
    .bind(req.membership_id)
    .bind(reason)
    .bind(until)
    .execute(&mut *tx)
    .await?;
    let admin_name: String = sqlx::query_scalar("SELECT full_name FROM core_users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_one(&mut *tx)
        .await?;
    record_change(
        &mut tx,
        &auth,
        Change {
            action: "IMPERSONATION_STARTED",
            table: "core_users",
            id: target_id,
            before: None,
            after: Some(serde_json::json!({
                "full_name": target.get::<String, _>("full_name"),
                "reason": reason,
                "expires_at": until,
            })),
        },
    )
    .await?;
    tx.commit().await?;

    let active = contexts
        .iter()
        .find(|context| context.id == req.membership_id)
        .cloned()
        .ok_or_else(|| AppError::Internal("impersonated membership vanished".into()))?;
    devices::tell(
        &state,
        target_id,
        default_scope_from_ctx(&active),
        "security.impersonated",
        &[("admin", &admin_name), ("reason", reason)],
    )
    .await;

    let access_token = encode_access_token(
        &state,
        target_id,
        Some(&active),
        false,
        target.get("token_version"),
        Some(visit),
        until.timestamp(),
    )
    .await?;
    let available_contexts = contexts
        .into_iter()
        .filter(|context| same_workspace(context, active.foundation_id, active.institution_id))
        .collect();
    Ok(Json(ApiResponse::new(AuthTokenResponse {
        access_token,
        // Nothing to renew: the visit ends by itself.
        refresh_token: String::new(),
        expires_in_secs: MAX_MINUTES * 60,
        active_context: Some(active),
        available_contexts,
        mfa_challenge: None,
        mfa_enrollment_required: false,
    })))
}

/// Close the visit this request belongs to.
pub(super) async fn end(
    state: &AppState,
    auth: &AuthContext,
    visit: Impersonation,
) -> Result<(), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let started: Option<DateTime<Utc>> = sqlx::query_scalar(
        "UPDATE core_impersonations SET ended_at = NOW()
         WHERE id = $1 AND ended_at IS NULL RETURNING started_at",
    )
    .bind(visit.id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(started) = started {
        record_change(
            &mut tx,
            auth,
            Change {
                action: "IMPERSONATION_ENDED",
                table: "core_users",
                id: auth.user_id,
                before: None,
                after: Some(serde_json::json!({
                    "minutes": (Utc::now() - started).num_minutes(),
                })),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Go back to the administrator's own account.
#[utoipa::path(
    post,
    path = "/api/v1/auth/impersonations/stop",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, body = ApiResponse<bool>))
)]
pub async fn stop(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<bool>>, AppError> {
    let Some(visit) = impersonation::current() else {
        return Err(AppError::bad_request(
            "NOT_IMPERSONATING",
            "Anda sudah memakai akun sendiri.",
        ));
    };
    end(&state, &auth, visit).await?;
    Ok(Json(ApiResponse::new(true)))
}

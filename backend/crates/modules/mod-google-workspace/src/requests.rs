//! What people ask for and an admin decides: an address of their own, or a password reset when
//! the workspace wants a say in it.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::begin_system_tx,
    input::optional_text,
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    accounts::{NewRow, record},
    addresses::check_email,
    google::NewUser,
    workspace::{self, Audience, Notice, Scope, audit, ensure_visible, notify, temporary_password},
};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AccountRequest {
    pub id: Uuid,
    pub kind: String,
    #[serde(skip)]
    pub user_id: Uuid,
    pub person_id: Uuid,
    pub person_kind: String,
    pub full_name: String,
    pub account_id: Option<Uuid>,
    pub email: String,
    pub status: String,
    pub note: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub const REQUEST_COLUMNS: &str = "id, kind, user_id, person_id, person_kind, full_name,
    account_id, email, status, note, decided_at, created_at";

#[derive(Debug, Deserialize)]
pub struct RequestQuery {
    /// `open` (default) lists what waits for a decision; `all` adds the latest decided ones.
    pub show: Option<String>,
}

pub async fn list_requests(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<RequestQuery>,
) -> Result<Json<ApiResponse<Vec<AccountRequest>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows = sqlx::query_as(&format!(
        "SELECT {REQUEST_COLUMNS} FROM m_google_workspace.gws_requests
         WHERE scope_type = $1 AND scope_id = $2 AND ($3 OR status = 'PENDING')
         ORDER BY (status = 'PENDING') DESC, created_at DESC, id DESC LIMIT 200"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(query.show.as_deref() == Some("all"))
    .fetch_all(&mut *tx)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// Locks a request that still waits, so two admins cannot both decide it.
async fn pending(
    conn: &mut PgConnection,
    scope: Scope,
    id: Uuid,
) -> Result<AccountRequest, AppError> {
    let row: Option<AccountRequest> = sqlx::query_as(&format!(
        "SELECT {REQUEST_COLUMNS} FROM m_google_workspace.gws_requests
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(conn)
    .await?;
    let row = row.ok_or_else(|| {
        AppError::not_found("GWS_REQUEST_NOT_FOUND", "Pengajuan tidak ditemukan.")
    })?;
    if row.status != "PENDING" {
        return Err(AppError::conflict(
            "GWS_REQUEST_DECIDED",
            None,
            "Pengajuan ini sudah diputuskan.",
        ));
    }
    Ok(row)
}

struct Decision<'a> {
    status: &'a str,
    email: &'a str,
    account_id: Option<Uuid>,
    note: Option<&'a str>,
    title: &'a str,
    message: String,
}

async fn decide(
    state: &AppState,
    conn: &mut PgConnection,
    auth: &AuthContext,
    scope: Scope,
    request: &AccountRequest,
    decision: Decision<'_>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE m_google_workspace.gws_requests
         SET status = $2, email = $3, account_id = COALESCE($4, account_id), note = $5,
             decided_by = $6, decided_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND scope_id = $7",
    )
    .bind(request.id)
    .bind(decision.status)
    .bind(decision.email)
    .bind(decision.account_id)
    .bind(decision.note)
    .bind(auth.user_id)
    .bind(scope.id)
    .execute(&mut *conn)
    .await?;
    audit(
        conn,
        auth,
        scope,
        "gws_requests",
        request.id,
        if decision.status == "REJECTED" {
            "GWS_REQUEST_REJECTED"
        } else {
            "GWS_REQUEST_APPROVED"
        },
        json!({ "kind": request.kind, "email": decision.email, "note": decision.note }),
    )
    .await?;
    notify(
        state,
        conn,
        scope,
        Notice {
            to: Audience::Person {
                user_id: request.user_id,
                student: request.person_kind == "STUDENT",
            },
            event_code: "google_workspace.request.decided",
            link: None,
            dedupe_key: None,
            vars: json!({ "title": decision.title, "message": decision.message }),
        },
    )
    .await
}

#[derive(Debug, Deserialize)]
pub struct ApproveRequest {
    /// A different address than the one asked for.
    pub email: Option<String>,
    pub org_unit_path: Option<String>,
}

pub async fn approve_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ApproveRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let request = pending(&mut tx, scope, id).await?;
    if request.kind == "RESET" {
        let message = format!(
            "Anda bisa mengatur ulang kata sandi {} dalam 24 jam ke depan lewat Profil, bagian Akun Google.",
            request.email
        );
        decide(
            &state,
            &mut tx,
            &auth,
            scope,
            &request,
            Decision {
                status: "APPROVED",
                email: &request.email,
                account_id: None,
                note: None,
                title: "Reset kata sandi Google disetujui",
                message,
            },
        )
        .await?;
        tx.commit().await?;
        return Ok(Json(ApiResponse::new(
            json!({ "id": id, "status": "APPROVED" }),
        )));
    }

    let wanted = req.email.as_deref().unwrap_or(&request.email);
    let (email, domain) = check_email(wanted)?;
    let found = workspace::required(&state, scope).await?;
    found.check_domain(&domain)?;
    let settings = workspace::settings(&state, scope).await?;
    let student = request.person_kind == "STUDENT";
    let org_unit = found.org_unit(req.org_unit_path.as_deref(), settings.org_unit_for(student))?;
    let directory = found.directory(&state).await?;
    // An address that already exists is an old account of this person: the admin vouches for that
    // by approving, and it is linked instead of made.
    let (user, linked) = match directory.find_user(&email).await? {
        Some(user) => {
            found.check_user(&user)?;
            (user, true)
        }
        None => {
            // Nobody learns this password. The owner sets the first one from their own page.
            let password = temporary_password();
            let user = directory
                .create_user(NewUser {
                    email: &email,
                    full_name: &request.full_name,
                    org_unit_path: &org_unit,
                    password: &password,
                })
                .await?;
            (user, false)
        }
    };
    let account_id = record(
        &state,
        &auth,
        scope,
        &found,
        NewRow {
            user: &user,
            person_id: Some(request.person_id),
            kind: &request.person_kind,
            full_name: &request.full_name,
            origin: if linked { "LINKED" } else { "CLAIMED" },
            password_issued: linked,
        },
    )
    .await?;
    let message = if linked {
        format!("Akun {email} sekarang terhubung ke Edutren.")
    } else {
        format!(
            "Akun {email} sudah dibuat. Buka Profil, bagian Akun Google, untuk mengambil kata sandi pertamanya."
        )
    };
    decide(
        &state,
        &mut tx,
        &auth,
        scope,
        &request,
        Decision {
            status: "DONE",
            email: &email,
            account_id: Some(account_id),
            note: None,
            title: "Email Google Anda disetujui",
            message,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({
        "id": id,
        "status": "DONE",
        "email": email,
        "linked": linked,
        "account_id": account_id,
    }))))
}

#[derive(Debug, Deserialize)]
pub struct RejectRequest {
    pub note: Option<String>,
}

pub async fn reject_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RejectRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let note = optional_text(req.note.as_deref(), "note", 300)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let request = pending(&mut tx, scope, id).await?;
    let (title, what) = if request.kind == "CLAIM" {
        ("Pengajuan email Google ditolak", "Alamat")
    } else {
        ("Reset kata sandi Google ditolak", "Reset kata sandi")
    };
    let message = match &note {
        Some(note) => format!("{what} {} ditolak. {note}", request.email),
        None => format!("{what} {} ditolak admin.", request.email),
    };
    decide(
        &state,
        &mut tx,
        &auth,
        scope,
        &request,
        Decision {
            status: "REJECTED",
            email: &request.email,
            account_id: None,
            note: note.as_deref(),
            title,
            message,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "status": "REJECTED" }),
    )))
}

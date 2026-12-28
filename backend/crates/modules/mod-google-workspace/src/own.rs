//! A person's own Google accounts. Staff and students use the same routes; whose accounts they
//! are comes from the sign-in, never from the request.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Duration, Utc};
use edutren_core::{
    db::begin_system_tx,
    middleware::AuthContext,
    people::{self, PersonRole, RosterFilter},
    permissions::{Permission, require_permission},
    portal_self::staff_actor,
    state::AppState,
};
use edutren_identity::auth::confirm_password;
use edutren_shared::{ApiResponse, AppError};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    accounts::{ACCOUNT_COLUMNS, Account, kind_of, reset_password, target},
    addresses::{check_email, claim_free, local_part},
    requests::{AccountRequest, REQUEST_COLUMNS},
    workspace::{self, Audience, Notice, Scope, audit, notify},
};

/// How long an approval to reset stays good.
const APPROVAL_HOURS: i64 = 24;

struct Me {
    person_id: Uuid,
    full_name: String,
    number: Option<String>,
    role: PersonRole,
}

/// The caller as an active student or employee of this workspace. Guardians and accounts without
/// a personal record are neither, and have no Google account to claim here.
async fn me(state: &AppState, auth: &AuthContext, scope: Scope) -> Result<Option<Me>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let person_id: Option<Uuid> =
        sqlx::query_scalar("SELECT person_id FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    let Some(person_id) = person_id else {
        return Ok(None);
    };
    // Ordered by role, so an employee who also studies here counts as an employee.
    let person = people::roster(
        &mut *tx,
        scope.kind,
        scope.id,
        RosterFilter {
            person_ids: Some(&[person_id]),
            limit: 1,
            ..RosterFilter::default()
        },
    )
    .await?
    .pop();
    Ok(person.map(|person| Me {
        person_id,
        full_name: person.full_name,
        number: person.number,
        role: if person.role == "STUDENT" {
            PersonRole::Student
        } else {
            PersonRole::Employee
        },
    }))
}

async fn approved_at(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Option<(String, Option<DateTime<Utc>>)>, AppError> {
    Ok(sqlx::query_as(
        "SELECT status, decided_at FROM m_google_workspace.gws_requests
         WHERE account_id = $1 AND kind = 'RESET' AND status IN ('PENDING', 'APPROVED')",
    )
    .bind(account_id)
    .fetch_optional(conn)
    .await?)
}

fn still_good(decided_at: Option<DateTime<Utc>>) -> bool {
    decided_at.is_some_and(|at| at > Utc::now() - Duration::hours(APPROVAL_HOURS))
}

/// Everything the "Akun Google" card on the profile needs, also when there is nothing to do there.
pub async fn own_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)
        .or_else(|_| require_permission(&auth, Permission::SelfService))?;
    let scope = Scope::of(&auth)?;
    let settings = workspace::settings(&state, scope).await?;
    let found = workspace::find(&state, scope).await?;
    let me = me(&state, &auth, scope).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let (sso_provider,): (Option<String>,) =
        sqlx::query_as("SELECT sso_provider FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await?;
    let Some(me) = me else {
        return Ok(Json(ApiResponse::new(json!({
            "connected": found.is_some(),
            "listed": false,
            "accounts": [],
            "requests": [],
        }))));
    };
    let accounts: Vec<Account> = sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM m_google_workspace.gws_accounts
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3 ORDER BY created_at, id"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(me.person_id)
    .fetch_all(&mut *tx)
    .await?;
    let requests: Vec<AccountRequest> = sqlx::query_as(&format!(
        "SELECT {REQUEST_COLUMNS} FROM m_google_workspace.gws_requests
         WHERE scope_type = $1 AND scope_id = $2 AND person_id = $3
           AND (status IN ('PENDING', 'APPROVED') OR created_at > NOW() - INTERVAL '30 days')
         ORDER BY created_at DESC, id DESC LIMIT 10"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(me.person_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut rows = Vec::with_capacity(accounts.len());
    for account in accounts {
        let request = approved_at(&mut tx, account.id).await?;
        // What pressing the reset button will do for this account.
        let reset = match request {
            _ if account.status == "SUSPENDED" => "BLOCKED",
            _ if !settings.reset_needs_approval || !account.password_issued => "READY",
            Some((status, at)) if status == "APPROVED" && still_good(at) => "READY",
            Some((status, _)) if status == "PENDING" => "WAITING",
            _ => "ASK",
        };
        rows.push(json!({
            "id": account.id,
            "email": account.email,
            "status": account.status,
            "password_issued": account.password_issued,
            "password_reset_at": account.password_reset_at,
            "reset": reset,
        }));
    }
    let student = me.role == PersonRole::Student;
    let mut claim = Value::Null;
    if let Some(found) = found.as_ref().filter(|_| settings.claims_enabled)
        && let Some(domain) = settings.domain_for(found, student)
    {
        let mut taken = sqlx::query_scalar::<_, String>(
            "SELECT email FROM m_google_workspace.gws_accounts WHERE split_part(email, '@', 2) = $1
             UNION SELECT email FROM m_google_workspace.gws_requests
              WHERE kind = 'CLAIM' AND status = 'PENDING' AND split_part(email, '@', 2) = $1",
        )
        .bind(domain)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
        claim = json!({
            "domain": domain,
            "suggestion": local_part(
                settings.pattern_for(student),
                &me.full_name,
                me.number.as_deref(),
            )
            .map(|local| claim_free(&local, domain, &mut taken)),
        });
    }
    Ok(Json(ApiResponse::new(json!({
        "connected": found.is_some(),
        "listed": true,
        "claim": claim,
        "reset_needs_approval": settings.reset_needs_approval,
        // Without an Edutren password there is nothing to confirm a reset with.
        "sso_provider": sso_provider,
        "accounts": rows,
        "requests": requests,
    }))))
}

#[derive(Debug, Deserialize)]
pub struct ClaimRequest {
    pub email: String,
}

/// Asks for an address. Nothing happens at Google until an admin approves.
pub async fn claim_address(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ClaimRequest>,
) -> Result<Json<ApiResponse<AccountRequest>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let actor = staff_actor(&state, &auth).await?;
    let scope = Scope::of(&auth)?;
    let settings = workspace::settings(&state, scope).await?;
    let found = workspace::required(&state, scope).await?;
    if !settings.claims_enabled {
        return Err(AppError::forbidden(
            "GWS_CLAIMS_CLOSED",
            None,
            "Lembaga ini tidak menerima pengajuan email. Hubungi admin lembaga.",
        ));
    }
    let me = me(&state, &auth, scope).await?.ok_or_else(|| {
        AppError::forbidden(
            "GWS_PERSON_NOT_LISTED",
            None,
            "Akun Anda belum terhubung ke data siswa atau pegawai yang aktif di lembaga ini. Hubungi admin lembaga.",
        )
    })?;
    let (email, domain) = check_email(&req.email)?;
    let expected = settings.domain_for(&found, me.role == PersonRole::Student);
    if expected != Some(domain.as_str()) {
        return Err(AppError::bad_request(
            "GWS_DOMAIN_NOT_ALLOWED",
            format!(
                "Alamat Anda harus berakhiran @{}.",
                expected.unwrap_or_default()
            ),
        ));
    }
    let mut tx = begin_system_tx(&state.pool).await?;
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_google_workspace.gws_accounts WHERE email = $1)
             OR EXISTS (SELECT 1 FROM m_google_workspace.gws_requests
                         WHERE email = $1 AND kind = 'CLAIM' AND status = 'PENDING'
                           AND person_id <> $2)",
    )
    .bind(&email)
    .bind(actor.person_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::conflict(
            "GWS_ADDRESS_TAKEN",
            None,
            "Alamat itu sudah dipakai atau diajukan orang lain. Pilih alamat lain.",
        ));
    }
    let row: Option<AccountRequest> = sqlx::query_as(&format!(
        "INSERT INTO m_google_workspace.gws_requests
             (id, scope_type, scope_id, kind, user_id, person_id, person_kind, full_name, email)
         VALUES ($1, $2, $3, 'CLAIM', $4, $5, $6, $7, $8)
         ON CONFLICT DO NOTHING RETURNING {REQUEST_COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(auth.user_id)
    .bind(actor.person_id)
    .bind(kind_of(me.role))
    .bind(&me.full_name)
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?;
    let row = row.ok_or_else(|| {
        AppError::conflict(
            "GWS_CLAIM_WAITING",
            None,
            "Pengajuan Anda sebelumnya masih menunggu admin. Batalkan dulu bila ingin mengganti alamatnya.",
        )
    })?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_requests",
        row.id,
        "GWS_ADDRESS_CLAIMED",
        json!({ "email": email }),
    )
    .await?;
    tell_admins(&state, &mut tx, scope, &row).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn tell_admins(
    state: &AppState,
    conn: &mut PgConnection,
    scope: Scope,
    request: &AccountRequest,
) -> Result<(), AppError> {
    let what = if request.kind == "CLAIM" {
        format!("alamat {}", request.email)
    } else {
        format!("reset kata sandi {}", request.email)
    };
    notify(
        state,
        conn,
        scope,
        Notice {
            to: Audience::Admins,
            event_code: "google_workspace.request.new",
            link: Some("/modules/google_workspace/requests"),
            dedupe_key: Some(format!("gws-request:{}", request.id)),
            vars: json!({ "name": request.full_name, "what": what }),
        },
    )
    .await
}

pub async fn cancel_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let actor = staff_actor(&state, &auth).await?;
    let scope = Scope::of(&auth)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let done = sqlx::query(
        "UPDATE m_google_workspace.gws_requests SET status = 'CANCELLED', updated_at = NOW()
         WHERE id = $1 AND person_id = $2 AND scope_type = $3 AND scope_id = $4
           AND status = 'PENDING'",
    )
    .bind(id)
    .bind(actor.person_id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if done == 0 {
        return Err(AppError::conflict(
            "GWS_REQUEST_DECIDED",
            None,
            "Pengajuan ini sudah diputuskan atau dibatalkan.",
        ));
    }
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_requests",
        id,
        "GWS_REQUEST_CANCELLED",
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "status": "CANCELLED" }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct OwnResetRequest {
    /// The caller's Edutren password, typed again.
    pub password: String,
}

/// Resets the caller's Google password at once, or asks an admin first when the workspace wants
/// that. The first password of an account made from a claim never needs a second approval.
pub async fn reset_own_password(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<OwnResetRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::SelfService)?;
    let actor = staff_actor(&state, &auth).await?;
    let scope = Scope::of(&auth)?;
    confirm_password(&state, &auth, &req.password).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let account: Account = sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM m_google_workspace.gws_accounts
         WHERE id = $1 AND person_id = $2 AND scope_type = $3 AND scope_id = $4"
    ))
    .bind(id)
    .bind(actor.person_id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("GWS_ACCOUNT_NOT_FOUND", "Akun Google tidak ditemukan."))?;
    if account
        .password_reset_at
        .is_some_and(|at| at > Utc::now() - Duration::seconds(30))
    {
        return Err(AppError::too_many_requests(
            "GWS_RESET_TOO_SOON",
            "Kata sandi akun ini baru saja diatur ulang. Tunggu setengah menit bila ingin mengulang.",
        ));
    }
    let settings = workspace::settings(&state, scope).await?;
    let request = approved_at(&mut tx, account.id).await?;
    let approved =
        matches!(&request, Some((status, at)) if status == "APPROVED" && still_good(*at));
    if settings.reset_needs_approval && account.password_issued && !approved {
        if let Some((status, _)) = &request
            && status == "PENDING"
        {
            return Ok(Json(ApiResponse::new(json!({ "status": "WAITING" }))));
        }
        // An approval that ran out makes room for a new request.
        sqlx::query(
            "UPDATE m_google_workspace.gws_requests SET status = 'CANCELLED', updated_at = NOW()
             WHERE account_id = $1 AND kind = 'RESET' AND status = 'APPROVED'",
        )
        .bind(account.id)
        .execute(&mut *tx)
        .await?;
        let row: AccountRequest = sqlx::query_as(&format!(
            "INSERT INTO m_google_workspace.gws_requests
                 (id, scope_type, scope_id, kind, user_id, person_id, person_kind, full_name,
                  account_id, email)
             VALUES ($1, $2, $3, 'RESET', $4, $5, $6, $7, $8, $9)
             RETURNING {REQUEST_COLUMNS}"
        ))
        .bind(Uuid::now_v7())
        .bind(scope.kind.as_str())
        .bind(scope.id)
        .bind(auth.user_id)
        .bind(actor.person_id)
        .bind(if account.kind == "STUDENT" {
            "STUDENT"
        } else {
            "STAFF"
        })
        .bind(&account.full_name)
        .bind(account.id)
        .bind(&account.email)
        .fetch_one(&mut *tx)
        .await?;
        audit(
            &mut tx,
            &auth,
            scope,
            "gws_requests",
            row.id,
            "GWS_RESET_REQUESTED",
            json!({ "email": account.email }),
        )
        .await?;
        tell_admins(&state, &mut tx, scope, &row).await?;
        tx.commit().await?;
        return Ok(Json(ApiResponse::new(json!({ "status": "WAITING" }))));
    }
    tx.commit().await?;
    let target = target(&state, scope, account).await?;
    let password = reset_password(&state, &auth, scope, &target, true).await?;
    Ok(Json(ApiResponse::new(json!({
        "status": "DONE",
        "email": target.account.email,
        "temporary_password": password,
    }))))
}

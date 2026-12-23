//! Suspends the accounts of people who graduated, moved away, or stopped working here.
//!
//! The first night such a person is seen only starts the clock and tells the admins; the account
//! is suspended after the number of days the workspace chose. Suspending keeps mail and files,
//! and an admin can restore the account at any time.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use edutren_core::{
    db::begin_system_tx,
    middleware::AuthContext,
    people::{self, RosterFilter},
    registry::ScopeType,
    scheduler::{JobDefinition, JobFuture},
    state::AppState,
};
use edutren_shared::AppError;
use serde_json::json;
use uuid::Uuid;

use crate::workspace::{self, Audience, Notice, Scope, audit, notify};

pub const JOB_CODE: &str = "google_workspace.departures";
/// Suspended per workspace and night. Google limits writes; the rest follows the next night.
const NIGHTLY_LIMIT: i64 = 300;

pub fn job() -> JobDefinition {
    JobDefinition {
        code: JOB_CODE,
        name: "Penangguhan akun Google orang yang sudah keluar atau lulus",
        module_code: Some("google_workspace"),
        cron: "20 19 * * *",
        handler: std::sync::Arc::new(|state: AppState| {
            Box::pin(async move { run(&state, Utc::now()).await }) as JobFuture
        }),
    }
}

/// Returns how many accounts were suspended.
pub async fn run(state: &AppState, now: DateTime<Utc>) -> Result<usize, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let scopes: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT scope_type, scope_id FROM m_google_workspace.gws_accounts
         WHERE person_id IS NOT NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut suspended = 0;
    for (kind, id) in scopes {
        let scope = Scope {
            kind: if kind == "FOUNDATION" {
                ScopeType::Foundation
            } else {
                ScopeType::Institution
            },
            id,
        };
        // One workspace with a broken key must not hold up the others.
        match run_scope(state, scope, now).await {
            Ok(count) => suspended += count,
            Err(error) => {
                tracing::warn!(%error, scope_id = %id, "penangguhan akun Google dilewati");
            }
        }
    }
    Ok(suspended)
}

async fn run_scope(state: &AppState, scope: Scope, now: DateTime<Utc>) -> Result<usize, AppError> {
    let settings = workspace::settings(state, scope).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let accounts: Vec<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT id, person_id, departed_at IS NOT NULL
         FROM m_google_workspace.gws_accounts
         WHERE scope_type = $1 AND scope_id = $2 AND person_id IS NOT NULL",
    )
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_all(&mut *tx)
    .await?;
    let mut present: HashMap<Uuid, bool> = HashMap::new();
    let person_ids: Vec<Uuid> = accounts.iter().map(|(_, person, _)| *person).collect();
    for chunk in person_ids.chunks(2000) {
        for person in people::roster(
            &mut *tx,
            scope.kind,
            scope.id,
            RosterFilter {
                person_ids: Some(chunk),
                include_departed: true,
                limit: 5000,
                ..RosterFilter::default()
            },
        )
        .await?
        {
            // Somebody who graduated and now teaches here is still present.
            *present.entry(person.person_id).or_default() |= !person.departed;
        }
    }
    // A person without any row was deleted, not marked as gone. That is left to the admin.
    let gone = |person: &Uuid| present.get(person) == Some(&false);
    let newly_gone: Vec<Uuid> = accounts
        .iter()
        .filter(|(_, person, marked)| gone(person) && !marked)
        .map(|(id, _, _)| *id)
        .collect();
    let back: Vec<Uuid> = accounts
        .iter()
        .filter(|(_, person, marked)| *marked && present.get(person) == Some(&true))
        .map(|(id, _, _)| *id)
        .collect();
    sqlx::query(
        "UPDATE m_google_workspace.gws_accounts
         SET departed_at = CASE WHEN id = ANY($1) THEN $3 END,
             keep_active = keep_active AND id = ANY($1), updated_at = NOW()
         WHERE id = ANY($1) OR id = ANY($2)",
    )
    .bind(&newly_gone)
    .bind(&back)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    if !settings.auto_suspend {
        tx.commit().await?;
        return Ok(0);
    }
    let wait = Duration::days(i64::from(settings.suspend_after_days));
    if !newly_gone.is_empty() && settings.suspend_after_days > 0 {
        notify(
            state,
            &mut tx,
            scope,
            Notice {
                to: Audience::Admins,
                event_code: "google_workspace.accounts.departed",
                link: Some("/modules/google_workspace/accounts"),
                dedupe_key: Some(format!("gws-departed:{}:{}", scope.id, now.date_naive())),
                vars: json!({
                    "count": newly_gone.len(),
                    "date": (now + wait + Duration::hours(7)).format("%d-%m-%Y").to_string(),
                }),
            },
        )
        .await?;
    }
    let due: Vec<(Uuid, Uuid, String, String)> = sqlx::query_as(
        "SELECT id, connection_id, google_user_id, email FROM m_google_workspace.gws_accounts
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE' AND NOT keep_active
           AND departed_at <= $3
         ORDER BY departed_at, id LIMIT $4",
    )
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(now - wait)
    .bind(NIGHTLY_LIMIT)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let system = AuthContext::system(Uuid::nil(), scope.foundation_id(), scope.institution_id());
    let mut open: Option<(Uuid, workspace::Workspace, crate::google::Directory)> = None;
    let mut suspended = 0;
    for (id, connection_id, google_user_id, email) in due {
        if open
            .as_ref()
            .is_none_or(|(key, _, _)| *key != connection_id)
        {
            let found = workspace::of_connection(state, scope, connection_id).await?;
            let directory = found.directory(state).await?;
            open = Some((connection_id, found, directory));
        }
        let Some((_, found, directory)) = &open else {
            continue;
        };
        let user = match directory.user(&google_user_id).await {
            Ok(user) if found.check_user(&user).is_ok() => user,
            // Deleted, moved out of reach, or made a Google admin: not ours to touch.
            Ok(_) | Err(crate::google::GoogleError::NotFound) => continue,
            Err(error) => return Err(error.into()),
        };
        if !user.suspended {
            directory.set_suspended(&google_user_id, true).await?;
        }
        let mut tx = begin_system_tx(&state.pool).await?;
        sqlx::query(
            "UPDATE m_google_workspace.gws_accounts
             SET status = 'SUSPENDED', updated_at = NOW() WHERE id = $1 AND scope_id = $2",
        )
        .bind(id)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
        audit(
            &mut tx,
            &system,
            scope,
            "gws_accounts",
            id,
            "GWS_ACCOUNT_SUSPENDED",
            json!({ "email": email, "reason": "departed" }),
        )
        .await?;
        tx.commit().await?;
        suspended += 1;
    }
    Ok(suspended)
}

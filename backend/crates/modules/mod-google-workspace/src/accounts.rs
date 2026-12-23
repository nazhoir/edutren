//! Google accounts of the people in one workspace: made in bulk, linked, reset, and suspended.

use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    people::{self, PersonRole, RosterFilter, RosterPerson},
    permissions::{Permission, require_permission, require_read_permission},
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    addresses::{check_email, check_pattern, claim_free, local_part},
    google::{Directory, GoogleError, GoogleUser, NewUser},
    workspace::{
        self, Audience, Notice, Scope, Workspace, audit, ensure_visible, notify, temporary_password,
    },
};

/// Accounts made per request. Google allows a few writes per second, so the page sends a class in
/// several rounds and shows how far it is.
const CREATE_LIMIT: usize = 20;
const LINK_LIMIT: usize = 50;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Account {
    pub id: Uuid,
    #[serde(skip)]
    pub connection_id: Uuid,
    #[serde(skip)]
    pub google_user_id: String,
    pub person_id: Option<Uuid>,
    pub kind: String,
    pub email: String,
    pub full_name: String,
    pub org_unit_path: String,
    pub status: String,
    pub origin: String,
    pub password_issued: bool,
    pub password_reset_at: Option<DateTime<Utc>>,
    pub departed_at: Option<DateTime<Utc>>,
    pub keep_active: bool,
    pub created_at: DateTime<Utc>,
    /// NIS or NIP, and class or position, from the person's own record.
    #[sqlx(default)]
    pub number: Option<String>,
    #[sqlx(default)]
    pub unit: Option<String>,
}

pub const ACCOUNT_COLUMNS: &str = "id, connection_id, google_user_id, person_id, kind, email,
    full_name, org_unit_path, status, origin, password_issued, password_reset_at, departed_at,
    keep_active, created_at";

pub const fn kind_of(role: PersonRole) -> &'static str {
    match role {
        PersonRole::Student => "STUDENT",
        _ => "STAFF",
    }
}

fn role_of(raw: &str) -> Result<PersonRole, AppError> {
    match raw.trim().to_uppercase().as_str() {
        "STUDENT" => Ok(PersonRole::Student),
        "EMPLOYEE" | "STAFF" => Ok(PersonRole::Employee),
        _ => Err(AppError::bad_request(
            "GWS_ROLE_INVALID",
            "Pilih siswa atau pegawai.",
        )),
    }
}

/// Adds the class or position of the people behind the accounts.
async fn with_units(
    conn: &mut PgConnection,
    scope: Scope,
    accounts: &mut [Account],
) -> Result<(), AppError> {
    let ids: Vec<Uuid> = accounts.iter().filter_map(|a| a.person_id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let people = people::roster(
        conn,
        scope.kind,
        scope.id,
        RosterFilter {
            person_ids: Some(&ids),
            include_departed: true,
            limit: 5000,
            ..RosterFilter::default()
        },
    )
    .await?;
    let by_person: HashMap<(Uuid, bool), &RosterPerson> = people
        .iter()
        .map(|person| ((person.person_id, person.role == "STUDENT"), person))
        .collect();
    for account in accounts {
        if let Some(person) = account
            .person_id
            .and_then(|id| by_person.get(&(id, account.kind == "STUDENT")))
        {
            account.number.clone_from(&person.number);
            account.unit.clone_from(&person.unit);
        }
    }
    Ok(())
}

pub async fn all_of(conn: &mut PgConnection, scope: Scope) -> Result<Vec<Account>, AppError> {
    let mut rows: Vec<Account> = sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM m_google_workspace.gws_accounts
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY LOWER(full_name), id LIMIT 5000"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_all(&mut *conn)
    .await?;
    with_units(conn, scope, &mut rows).await?;
    Ok(rows)
}

#[derive(Debug, Deserialize)]
pub struct AccountQuery {
    pub q: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    /// Class or position.
    pub unit: Option<String>,
    /// The accounts of the person behind one Edutren user.
    pub user_id: Option<Uuid>,
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
}

pub async fn list_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<AccountQuery>,
) -> Result<Json<PaginatedResponse<Account>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let text = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    let mut tx = begin_system_tx(&state.pool).await?;
    let mut only: Option<Vec<Uuid>> = None;
    if let Some(user_id) = query.user_id {
        let person: Option<Uuid> =
            sqlx::query_scalar("SELECT person_id FROM core_users WHERE id = $1")
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?
                .flatten();
        only = Some(person.into_iter().collect());
    } else if let Some(unit) = text(&query.unit) {
        let people = people::roster(
            &mut *tx,
            scope.kind,
            scope.id,
            RosterFilter {
                unit: Some(&unit),
                include_departed: true,
                limit: 5000,
                ..RosterFilter::default()
            },
        )
        .await?;
        only = Some(people.into_iter().map(|person| person.person_id).collect());
    }
    let search = text(&query.q).map(|q| format!("%{}%", q.to_lowercase()));
    let kind = text(&query.kind).map(|kind| kind.to_uppercase());
    let status = text(&query.status).map(|status| status.to_uppercase());
    let filter = "scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR LOWER(full_name) LIKE $3 OR email LIKE $3)
           AND ($4::text IS NULL OR kind = $4)
           AND ($5::text IS NULL OR status = $5)
           AND ($6::uuid[] IS NULL OR person_id = ANY($6))";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM m_google_workspace.gws_accounts WHERE {filter}"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(&search)
    .bind(&kind)
    .bind(&status)
    .bind(&only)
    .fetch_one(&mut *tx)
    .await?;
    let mut rows: Vec<Account> = sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM m_google_workspace.gws_accounts
         WHERE {filter}
           AND ($7::uuid IS NULL OR (LOWER(full_name), id) > (
               SELECT LOWER(full_name), id FROM m_google_workspace.gws_accounts
                WHERE id = $7 AND scope_id = $2))
         ORDER BY LOWER(full_name), id LIMIT $8"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(&search)
    .bind(&kind)
    .bind(&status)
    .bind(&only)
    .bind(query.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    with_units(&mut tx, scope, &mut rows).await?;
    Ok(Json(PaginatedResponse::from_keyset_with_total(
        rows,
        limit,
        Some(total),
        |account| account.id,
    )))
}

#[derive(Debug, Deserialize)]
pub struct CandidateQuery {
    /// `STUDENT` or `EMPLOYEE`.
    pub role: String,
    pub unit: Option<String>,
    pub q: Option<String>,
    pub domain: Option<String>,
    pub pattern: Option<String>,
    /// Also list people who already have an account; one person may have several.
    pub again: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Candidate {
    pub person_id: Uuid,
    pub full_name: String,
    pub number: Option<String>,
    pub unit: Option<String>,
    /// `None` when the pattern needs something this person does not have.
    pub email: Option<String>,
}

/// People without an account yet, each with a proposed address that is still free in Edutren.
pub async fn candidates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<CandidateQuery>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let found = workspace::required(&state, scope).await?;
    let settings = workspace::settings(&state, scope).await?;
    let role = role_of(&query.role)?;
    let student = role == PersonRole::Student;
    let domain = match query.domain.as_deref().map(str::trim) {
        Some(domain) if !domain.is_empty() => {
            let domain = domain.to_lowercase();
            found.check_domain(&domain)?;
            domain
        }
        _ => settings
            .domain_for(&found, student)
            .unwrap_or_default()
            .to_string(),
    };
    let pattern = match query.pattern.as_deref().map(str::trim) {
        Some(pattern) if !pattern.is_empty() => check_pattern(pattern)?,
        _ => settings.pattern_for(student).to_string(),
    };
    let mut tx = begin_system_tx(&state.pool).await?;
    let served: Vec<Uuid> = if query.again == Some(true) {
        Vec::new()
    } else {
        sqlx::query_scalar(
            "SELECT DISTINCT person_id FROM m_google_workspace.gws_accounts
             WHERE scope_type = $1 AND scope_id = $2 AND person_id IS NOT NULL",
        )
        .bind(scope.kind.as_str())
        .bind(scope.id)
        .fetch_all(&mut *tx)
        .await?
    };
    let people = people::roster(
        &mut *tx,
        scope.kind,
        scope.id,
        RosterFilter {
            role: Some(role),
            unit: query.unit.as_deref(),
            query: query.q.as_deref(),
            except: &served,
            limit: 1000,
            ..RosterFilter::default()
        },
    )
    .await?;
    // Addresses are unique per Workspace, whoever they belong to.
    let mut taken: HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT email FROM m_google_workspace.gws_accounts WHERE split_part(email, '@', 2) = $1
         UNION SELECT email FROM m_google_workspace.gws_requests
          WHERE kind = 'CLAIM' AND status = 'PENDING' AND split_part(email, '@', 2) = $1",
    )
    .bind(&domain)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let items: Vec<Candidate> = people
        .into_iter()
        .map(|person| Candidate {
            email: local_part(&pattern, &person.full_name, person.number.as_deref())
                .map(|local| claim_free(&local, &domain, &mut taken)),
            person_id: person.person_id,
            full_name: person.full_name,
            number: person.number,
            unit: person.unit,
        })
        .collect();
    let org_unit_path = found.org_unit(None, settings.org_unit_for(student))?;
    Ok(Json(ApiResponse::new(json!({
        "items": items,
        "domain": domain,
        "pattern": pattern,
        "org_unit_path": org_unit_path,
    }))))
}

#[derive(Debug, Deserialize)]
pub struct CreateItem {
    pub person_id: Uuid,
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateRequest {
    /// `STUDENT` or `EMPLOYEE`.
    pub role: String,
    pub org_unit_path: Option<String>,
    pub items: Vec<CreateItem>,
}

#[derive(Debug, Serialize)]
pub struct CreateResult {
    pub person_id: Uuid,
    pub full_name: String,
    pub email: String,
    /// `CREATED`, `EXISTS` (the address is taken at Google), or `FAILED`.
    pub result: &'static str,
    pub message: Option<String>,
    /// Shown once; Edutren does not keep it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporary_password: Option<String>,
}

/// Makes accounts at Google. Every person is a step of its own: one refusal does not undo the
/// others, and the answer says what happened to each.
pub async fn create_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateRequest>,
) -> Result<Json<ApiResponse<Vec<CreateResult>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    if req.items.is_empty() || req.items.len() > CREATE_LIMIT {
        return Err(AppError::bad_request(
            "GWS_BATCH_SIZE",
            format!("Buat 1 sampai {CREATE_LIMIT} akun sekali jalan."),
        ));
    }
    let role = role_of(&req.role)?;
    let student = role == PersonRole::Student;
    let found = workspace::required(&state, scope).await?;
    let settings = workspace::settings(&state, scope).await?;
    let org_unit = found.org_unit(req.org_unit_path.as_deref(), settings.org_unit_for(student))?;
    let ids: Vec<Uuid> = req.items.iter().map(|item| item.person_id).collect();
    let mut tx = begin_system_tx(&state.pool).await?;
    let people: HashMap<Uuid, RosterPerson> = people::roster(
        &mut *tx,
        scope.kind,
        scope.id,
        RosterFilter {
            role: Some(role),
            person_ids: Some(&ids),
            limit: 100,
            ..RosterFilter::default()
        },
    )
    .await?
    .into_iter()
    .map(|person| (person.person_id, person))
    .collect();
    tx.commit().await?;
    let directory = found.directory(&state).await?;
    let mut results = Vec::with_capacity(req.items.len());
    for item in req.items {
        let Some(person) = people.get(&item.person_id) else {
            return Err(AppError::not_found(
                "GWS_PERSON_NOT_FOUND",
                "Ada orang yang tidak lagi aktif di lembaga ini. Muat ulang daftarnya.",
            ));
        };
        let mut result = CreateResult {
            person_id: item.person_id,
            full_name: person.full_name.clone(),
            email: item.email.trim().to_lowercase(),
            result: "FAILED",
            message: None,
            temporary_password: None,
        };
        let checked = check_email(&item.email)
            .and_then(|(email, domain)| found.check_domain(&domain).map(|()| email));
        let email = match checked {
            Ok(email) => email,
            Err(error) => {
                result.message = Some(error.to_string());
                results.push(result);
                continue;
            }
        };
        let password = temporary_password();
        let created = directory
            .create_user(NewUser {
                email: &email,
                full_name: &person.full_name,
                org_unit_path: &org_unit,
                password: &password,
            })
            .await;
        match created {
            Ok(user) => {
                record(
                    &state,
                    &auth,
                    scope,
                    &found,
                    NewRow {
                        user: &user,
                        person_id: Some(item.person_id),
                        kind: kind_of(role),
                        full_name: &person.full_name,
                        origin: "CREATED",
                        password_issued: true,
                    },
                )
                .await?;
                result.result = "CREATED";
                result.temporary_password = Some(password);
            }
            Err(GoogleError::Exists) => {
                result.result = "EXISTS";
                result.message = Some(
                    "Alamat ini sudah dipakai di Google. Ganti alamatnya, atau tautkan akun yang ada."
                        .into(),
                );
            }
            Err(error) => result.message = Some(error.message()),
        }
        results.push(result);
    }
    Ok(Json(ApiResponse::new(results)))
}

pub struct NewRow<'a> {
    pub user: &'a GoogleUser,
    pub person_id: Option<Uuid>,
    pub kind: &'a str,
    pub full_name: &'a str,
    pub origin: &'a str,
    pub password_issued: bool,
}

/// Writes down an account that exists at Google.
pub async fn record(
    state: &AppState,
    auth: &AuthContext,
    scope: Scope,
    found: &Workspace,
    row: NewRow<'_>,
) -> Result<Uuid, AppError> {
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO m_google_workspace.gws_accounts
             (id, scope_type, scope_id, connection_id, person_id, kind, google_user_id, email,
              full_name, org_unit_path, status, origin, password_issued)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(found.connection.id)
    .bind(row.person_id)
    .bind(row.kind)
    .bind(&row.user.id)
    .bind(row.user.email())
    .bind(row.full_name)
    .bind(if row.user.org_unit_path.is_empty() {
        "/"
    } else {
        &row.user.org_unit_path
    })
    .bind(if row.user.suspended {
        "SUSPENDED"
    } else {
        "ACTIVE"
    })
    .bind(row.origin)
    .bind(row.password_issued)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| {
        AppError::conflict(
            "GWS_ALREADY_LINKED",
            None,
            format!("Akun {} sudah tercatat di Edutren.", row.user.email()),
        )
    })?;
    audit(
        &mut tx,
        auth,
        scope,
        "gws_accounts",
        id,
        if row.origin == "LINKED" {
            "GWS_ACCOUNT_LINKED"
        } else {
            "GWS_ACCOUNT_CREATED"
        },
        json!({
            "email": row.user.email(),
            "person_id": row.person_id,
            "org_unit_path": row.user.org_unit_path,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

#[derive(Debug, Deserialize)]
pub struct DirectoryQuery {
    pub q: Option<String>,
    pub page: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DirectoryEntry {
    pub google_user_id: String,
    pub email: String,
    pub full_name: String,
    pub org_unit_path: String,
    pub suspended: bool,
    /// The one person in this workspace with exactly this name.
    pub suggested_person_id: Option<Uuid>,
    pub suggested_role: Option<String>,
    pub suggested_label: Option<String>,
}

fn same_name(name: &str) -> String {
    name.split(',')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Accounts at Google that are not in Edutren yet, for linking.
pub async fn directory_search(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<DirectoryQuery>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    ensure_visible(&state, &auth, scope).await?;
    let found = workspace::required(&state, scope).await?;
    let directory = found.directory(&state).await?;
    let quoted = |text: &str| {
        let clean: String = text
            .chars()
            .filter(|c| !matches!(c, '\'' | '"' | '\\'))
            .collect();
        format!("'{}'", clean.trim())
    };
    let mut parts = Vec::new();
    if let Some(share) = &found.share {
        parts.push(format!("orgUnitPath={}", quoted(&share.org_unit_path)));
    }
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        parts.push(
            if !q.contains(char::is_whitespace)
                && (q.contains(['@', '.']) || q.chars().any(|c| c.is_ascii_digit()))
            {
                format!("email:{}*", quoted(q).trim_matches('\''))
            } else {
                format!("name:{}", quoted(q))
            },
        );
    }
    let search = parts.join(" ");
    let page = directory
        .users(
            (!search.is_empty()).then_some(search.as_str()),
            query.page.as_deref(),
        )
        .await?;
    let ids: Vec<String> = page.users.iter().map(|user| user.id.clone()).collect();
    let mut tx = begin_system_tx(&state.pool).await?;
    let linked: HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT google_user_id FROM m_google_workspace.gws_accounts
         WHERE connection_id = $1 AND google_user_id = ANY($2)",
    )
    .bind(found.connection.id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let people = people::roster(
        &mut *tx,
        scope.kind,
        scope.id,
        RosterFilter {
            limit: 5000,
            ..RosterFilter::default()
        },
    )
    .await?;
    let mut by_name: HashMap<String, Vec<&RosterPerson>> = HashMap::new();
    for person in &people {
        by_name
            .entry(same_name(&person.full_name))
            .or_default()
            .push(person);
    }
    let items: Vec<DirectoryEntry> = page
        .users
        .into_iter()
        .filter(|user| !linked.contains(&user.id) && found.check_user(user).is_ok())
        .map(|user| {
            // Two people with one name are left for the admin to tell apart.
            let match_ = by_name
                .get(&same_name(&user.name.full_name))
                .filter(|people| people.len() == 1)
                .map(|people| people[0]);
            DirectoryEntry {
                email: user.email(),
                google_user_id: user.id,
                full_name: user.name.full_name,
                org_unit_path: user.org_unit_path,
                suspended: user.suspended,
                suggested_person_id: match_.map(|person| person.person_id),
                suggested_role: match_.map(|person| person.role.clone()),
                suggested_label: match_.map(|person| match &person.unit {
                    Some(unit) => format!("{} ({unit})", person.full_name),
                    None => person.full_name.clone(),
                }),
            }
        })
        .collect();
    Ok(Json(ApiResponse::new(
        json!({ "items": items, "next_page": page.next_page }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct LinkItem {
    pub google_user_id: String,
    /// Empty for an address that belongs to no single person, such as the school office.
    pub person_id: Option<Uuid>,
    pub role: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LinkRequest {
    pub items: Vec<LinkItem>,
}

pub async fn link_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<LinkRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    if req.items.is_empty() || req.items.len() > LINK_LIMIT {
        return Err(AppError::bad_request(
            "GWS_BATCH_SIZE",
            format!("Tautkan 1 sampai {LINK_LIMIT} akun sekali jalan."),
        ));
    }
    let found = workspace::required(&state, scope).await?;
    let directory = found.directory(&state).await?;
    let mut linked = 0;
    let mut failed: Vec<Value> = Vec::new();
    for item in req.items {
        let outcome = link_one(&state, &auth, scope, &found, &directory, &item).await;
        match outcome {
            Ok(()) => linked += 1,
            Err(error) => failed.push(json!({
                "google_user_id": item.google_user_id,
                "message": error.to_string(),
            })),
        }
    }
    Ok(Json(ApiResponse::new(
        json!({ "linked": linked, "failed": failed }),
    )))
}

async fn link_one(
    state: &AppState,
    auth: &AuthContext,
    scope: Scope,
    found: &Workspace,
    directory: &Directory,
    item: &LinkItem,
) -> Result<(), AppError> {
    let user = directory.user(&item.google_user_id).await?;
    found.check_user(&user)?;
    let mut kind = "OTHER";
    let mut full_name = user.name.full_name.clone();
    if let Some(person_id) = item.person_id {
        let role = role_of(item.role.as_deref().unwrap_or_default())?;
        let mut tx = begin_system_tx(&state.pool).await?;
        let person = people::roster(
            &mut *tx,
            scope.kind,
            scope.id,
            RosterFilter {
                role: Some(role),
                person_ids: Some(&[person_id]),
                include_departed: true,
                limit: 1,
                ..RosterFilter::default()
            },
        )
        .await?
        .pop()
        .ok_or_else(|| {
            AppError::not_found(
                "GWS_PERSON_NOT_FOUND",
                "Orang itu tidak ada di lembaga ini.",
            )
        })?;
        kind = kind_of(role);
        full_name = person.full_name;
    }
    if full_name.is_empty() {
        full_name = user.email();
    }
    record(
        state,
        auth,
        scope,
        found,
        NewRow {
            user: &user,
            person_id: item.person_id,
            kind,
            full_name: &full_name,
            origin: "LINKED",
            password_issued: true,
        },
    )
    .await
    .map(|_| ())
}

/// An account of this scope, with the Workspace it lives in and its state at Google right now.
pub struct Target {
    pub account: Account,
    pub directory: Directory,
}

pub async fn target(state: &AppState, scope: Scope, account: Account) -> Result<Target, AppError> {
    let found = workspace::of_connection(state, scope, account.connection_id).await?;
    let directory = found.directory(state).await?;
    let user = directory.user(&account.google_user_id).await?;
    found.check_user(&user)?;
    let status = if user.suspended {
        "SUSPENDED"
    } else {
        "ACTIVE"
    };
    if user.email() != account.email
        || user.org_unit_path != account.org_unit_path
        || status != account.status
    {
        // Somebody changed the account in Google Admin.
        let mut tx = begin_system_tx(&state.pool).await?;
        sqlx::query(
            "UPDATE m_google_workspace.gws_accounts
             SET email = $2, org_unit_path = $3, status = $4, updated_at = NOW()
             WHERE id = $1 AND scope_id = $5",
        )
        .bind(account.id)
        .bind(user.email())
        .bind(&user.org_unit_path)
        .bind(status)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }
    Ok(Target {
        account: Account {
            email: user.email(),
            org_unit_path: user.org_unit_path,
            status: status.into(),
            ..account
        },
        directory,
    })
}

async fn load(state: &AppState, scope: Scope, id: Uuid) -> Result<Account, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query_as(&format!(
        "SELECT {ACCOUNT_COLUMNS} FROM m_google_workspace.gws_accounts
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3"
    ))
    .bind(id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("GWS_ACCOUNT_NOT_FOUND", "Akun Google tidak ditemukan."))
}

/// Gives an account a new temporary password and writes that down, without the password.
pub async fn reset_password(
    state: &AppState,
    auth: &AuthContext,
    scope: Scope,
    target: &Target,
    by_owner: bool,
) -> Result<String, AppError> {
    let account = &target.account;
    if account.status == "SUSPENDED" {
        return Err(AppError::conflict(
            "GWS_ACCOUNT_SUSPENDED",
            None,
            "Akun Google ini sedang ditangguhkan. Aktifkan dulu, lalu atur ulang kata sandinya.",
        ));
    }
    let password = temporary_password();
    target
        .directory
        .set_password(&account.google_user_id, &password)
        .await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "UPDATE m_google_workspace.gws_accounts
         SET password_issued = TRUE, password_reset_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND scope_id = $2",
    )
    .bind(account.id)
    .bind(scope.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE m_google_workspace.gws_requests SET status = 'DONE', updated_at = NOW()
         WHERE account_id = $1 AND kind = 'RESET' AND status IN ('PENDING', 'APPROVED')",
    )
    .bind(account.id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        auth,
        scope,
        "gws_accounts",
        account.id,
        "GWS_PASSWORD_RESET",
        json!({ "email": account.email, "by_owner": by_owner }),
    )
    .await?;
    for user_id in owners(&mut tx, account.person_id).await? {
        notify(
            state,
            &mut tx,
            scope,
            Notice {
                to: Audience::Person {
                    user_id,
                    student: account.kind == "STUDENT",
                },
                event_code: "google_workspace.password.reset",
                link: None,
                dedupe_key: None,
                vars: json!({
                    "email": account.email,
                    "by": if by_owner { "dari akun Edutren Anda" } else { "oleh admin" },
                }),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(password)
}

pub async fn owners(
    conn: &mut PgConnection,
    person_id: Option<Uuid>,
) -> Result<Vec<Uuid>, AppError> {
    let Some(person_id) = person_id else {
        return Ok(Vec::new());
    };
    Ok(
        sqlx::query_scalar("SELECT id FROM core_users WHERE person_id = $1 AND is_active")
            .bind(person_id)
            .fetch_all(conn)
            .await?,
    )
}

pub async fn reset_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let target = target(&state, scope, load(&state, scope, id).await?).await?;
    let password = reset_password(&state, &auth, scope, &target, false).await?;
    Ok(Json(ApiResponse::new(json!({
        "id": id,
        "email": target.account.email,
        "full_name": target.account.full_name,
        "temporary_password": password,
    }))))
}

async fn set_suspended(
    state: &AppState,
    auth: &AuthContext,
    id: Uuid,
    suspended: bool,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    let scope = Scope::of(auth)?;
    let target = target(state, scope, load(state, scope, id).await?).await?;
    target
        .directory
        .set_suspended(&target.account.google_user_id, suspended)
        .await?;
    let status = if suspended { "SUSPENDED" } else { "ACTIVE" };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // Restoring the account of somebody who left is a decision; the nightly job respects it.
    sqlx::query(
        "UPDATE m_google_workspace.gws_accounts
         SET status = $2, keep_active = NOT $3 AND departed_at IS NOT NULL, updated_at = NOW()
         WHERE id = $1 AND scope_id = $4",
    )
    .bind(id)
    .bind(status)
    .bind(suspended)
    .bind(scope.id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        auth,
        scope,
        "gws_accounts",
        id,
        if suspended {
            "GWS_ACCOUNT_SUSPENDED"
        } else {
            "GWS_ACCOUNT_RESTORED"
        },
        json!({ "email": target.account.email }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "status": status }),
    )))
}

pub async fn suspend_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    set_suspended(&state, &auth, id, true).await
}

pub async fn restore_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    set_suspended(&state, &auth, id, false).await
}

#[derive(Debug, Deserialize)]
pub struct MoveRequest {
    pub org_unit_path: String,
}

pub async fn move_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<MoveRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let account = load(&state, scope, id).await?;
    let path = workspace::of_connection(&state, scope, account.connection_id)
        .await?
        .org_unit(Some(&req.org_unit_path), None)?;
    let target = target(&state, scope, account).await?;
    target
        .directory
        .move_user(&target.account.google_user_id, &path)
        .await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query(
        "UPDATE m_google_workspace.gws_accounts
         SET org_unit_path = $2, updated_at = NOW() WHERE id = $1 AND scope_id = $3",
    )
    .bind(id)
    .bind(&path)
    .bind(scope.id)
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_accounts",
        id,
        "GWS_ACCOUNT_MOVED",
        json!({ "email": target.account.email, "from": target.account.org_unit_path, "to": path }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "org_unit_path": path }),
    )))
}

/// Forgets an account in Edutren. It stays as it is at Google.
pub async fn unlink_account(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let account = load(&state, scope, id).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    sqlx::query("DELETE FROM m_google_workspace.gws_accounts WHERE id = $1 AND scope_id = $2")
        .bind(id)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_accounts",
        id,
        "GWS_ACCOUNT_UNLINKED",
        json!({ "email": account.email }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "unlinked": true }),
    )))
}

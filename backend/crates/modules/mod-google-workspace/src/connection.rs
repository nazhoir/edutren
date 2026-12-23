//! Connecting a Workspace, its settings, and what a foundation shares with its institutions.

use axum::{
    Json,
    extract::{Path, State},
};
use edutren_core::{
    db::{begin_system_tx, begin_tenant_tx},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    registry::ScopeType,
    secret_box,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    addresses::{check_email, check_pattern},
    google::{Directory, SCOPES, ServiceAccount},
    workspace::{self, SERVICE, Scope, Settings, audit, clean_path, ensure_visible},
};

/// Everything the first tab shows. It names the service account but never its key.
pub async fn overview(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    let visible = ensure_visible(&state, &auth, scope).await.is_ok();
    let settings = workspace::settings(&state, scope).await?;
    let found = workspace::find(&state, scope).await?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let (accounts, suspended, groups, pending): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
            (SELECT COUNT(*) FROM m_google_workspace.gws_accounts
              WHERE scope_type = $1 AND scope_id = $2),
            (SELECT COUNT(*) FROM m_google_workspace.gws_accounts
              WHERE scope_type = $1 AND scope_id = $2 AND status = 'SUSPENDED'),
            (SELECT COUNT(*) FROM m_google_workspace.gws_groups
              WHERE scope_type = $1 AND scope_id = $2),
            (SELECT COUNT(*) FROM m_google_workspace.gws_requests
              WHERE scope_type = $1 AND scope_id = $2 AND status = 'PENDING')",
    )
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_one(&mut *tx)
    .await?;
    let connection = found.map(|found| {
        let own = !found.is_shared();
        json!({
            "id": found.connection.id,
            "owner": if own { "OWN" } else { "FOUNDATION" },
            // The credentials of a shared Workspace are the foundation's business.
            "admin_email": own.then_some(&found.connection.admin_email),
            "client_email": own.then_some(&found.connection.client_email),
            "status": found.connection.status,
            "last_error": own.then_some(&found.connection.last_error),
            "checked_at": found.connection.checked_at,
            "domains": found.domains,
            "org_unit_path": found.share.as_ref().map(|share| &share.org_unit_path),
        })
    });
    Ok(Json(ApiResponse::new(json!({
        "connection": connection,
        "settings": settings,
        "details_visible": visible,
        "scopes": SCOPES,
        "counts": {
            "accounts": accounts,
            "suspended": suspended,
            "groups": groups,
            "pending_requests": pending,
        },
    }))))
}

#[derive(Debug, Deserialize)]
pub struct ConnectRequest {
    /// A super admin of the Workspace; Edutren acts in their name.
    pub admin_email: String,
    /// The service account key file as downloaded from Google Cloud.
    pub private_key_json: String,
    /// Needed when accounts of another Workspace are still linked: they are unlinked.
    pub replace: Option<bool>,
}

pub async fn connect(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ConnectRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let (admin_email, _) = check_email(&req.admin_email)?;
    let account = ServiceAccount::parse(&req.private_key_json)?;
    let directory = Directory::connect(&state.config, &account, &admin_email).await?;
    let admin = directory.user(&admin_email).await?;
    if !admin.is_admin {
        return Err(AppError::bad_request(
            "GWS_ADMIN_REQUIRED",
            "Akun itu bukan super admin Google Workspace. Isi email super admin.",
        ));
    }
    let domains = directory.domains().await?;
    // Reading units and groups needs the other scopes, so a missing one shows up now instead of
    // in the middle of the first bulk run.
    directory.org_units().await?;
    if domains.is_empty() {
        return Err(AppError::bad_request(
            "GWS_NO_DOMAIN",
            "Workspace ini belum punya domain yang terverifikasi.",
        ));
    }

    let sealed = secret_box::seal(
        &state.config,
        SERVICE,
        scope.id,
        &serde_json::to_string(&account)
            .map_err(|error| AppError::Internal(format!("kunci Google: {error}")))?,
    )?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let names: Vec<String> = domains
        .iter()
        .map(|domain| domain.domain_name.to_lowercase())
        .collect();
    let taken: Option<String> = sqlx::query_scalar(
        "SELECT domain FROM m_google_workspace.gws_domains
         WHERE domain = ANY($1) AND NOT (scope_type = $2 AND scope_id = $3) LIMIT 1",
    )
    .bind(&names)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(domain) = taken {
        return Err(AppError::conflict(
            "GWS_DOMAIN_TAKEN",
            None,
            format!(
                "Domain {domain} sudah dihubungkan oleh yayasan atau lembaga lain. Satu domain hanya punya satu pemilik. Bila ini Workspace yayasan, minta admin yayasan mengizinkan lembaga ini memakainya."
            ),
        ));
    }

    if let Some(old) = workspace::own_connection(&mut tx, scope).await?
        && old.customer_id != admin.customer_id
    {
        let linked: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM m_google_workspace.gws_accounts WHERE connection_id = $1",
        )
        .bind(old.id)
        .fetch_one(&mut *tx)
        .await?;
        if linked > 0 && req.replace != Some(true) {
            return Err(AppError::conflict(
                "GWS_OTHER_WORKSPACE",
                None,
                format!(
                    "Kunci ini milik Google Workspace yang berbeda. {linked} akun dari Workspace lama masih tercatat dan tautannya akan dilepas bila Anda melanjutkan. Akunnya di Google tidak berubah."
                ),
            ));
        }
        sqlx::query(
            "DELETE FROM m_google_workspace.gws_connections WHERE id = $1 AND scope_id = $2",
        )
        .bind(old.id)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO m_google_workspace.gws_connections
             (id, scope_type, scope_id, admin_email, client_email, credentials_ciphertext, customer_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (scope_type, scope_id) DO UPDATE
         SET admin_email = EXCLUDED.admin_email, client_email = EXCLUDED.client_email,
             credentials_ciphertext = EXCLUDED.credentials_ciphertext,
             customer_id = EXCLUDED.customer_id, status = 'ACTIVE', last_error = NULL,
             checked_at = NOW(), updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(&admin_email)
    .bind(&account.client_email)
    .bind(&sealed)
    .bind(&admin.customer_id)
    .fetch_one(&mut *tx)
    .await?;
    store_domains(&mut tx, scope, id, &domains).await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_connections",
        id,
        "GWS_CONNECTED",
        json!({ "admin_email": admin_email, "client_email": account.client_email, "domains": names }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "id": id, "domains": names }),
    )))
}

async fn store_domains(
    conn: &mut sqlx::PgConnection,
    scope: Scope,
    connection_id: Uuid,
    domains: &[crate::google::GoogleDomain],
) -> Result<(), AppError> {
    let names: Vec<String> = domains
        .iter()
        .map(|domain| domain.domain_name.to_lowercase())
        .collect();
    sqlx::query(
        "DELETE FROM m_google_workspace.gws_domains
         WHERE connection_id = $1 AND domain <> ALL($2)",
    )
    .bind(connection_id)
    .bind(&names)
    .execute(&mut *conn)
    .await?;
    for domain in domains {
        // A domain that somebody else connected in the meantime stays theirs.
        sqlx::query(
            "INSERT INTO m_google_workspace.gws_domains
                 (id, scope_type, scope_id, connection_id, domain, is_primary)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (domain) DO UPDATE SET is_primary = EXCLUDED.is_primary
             WHERE m_google_workspace.gws_domains.connection_id = EXCLUDED.connection_id",
        )
        .bind(Uuid::now_v7())
        .bind(scope.kind.as_str())
        .bind(scope.id)
        .bind(connection_id)
        .bind(domain.domain_name.to_lowercase())
        .bind(domain.is_primary)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Signs in again and refreshes the domain list. Any admin who uses the Workspace may ask.
pub async fn check_connection(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    let found = workspace::required(&state, scope).await?;
    let directory = found.directory(&state).await?;
    let domains = match directory.domains().await {
        Ok(domains) => domains,
        Err(error) => {
            workspace::mark(&state, &found.connection, Some(&error.message())).await?;
            return Err(error.into());
        }
    };
    workspace::mark(&state, &found.connection, None).await?;
    if !found.is_shared() {
        let mut tx = begin_system_tx(&state.pool).await?;
        store_domains(&mut tx, scope, found.connection.id, &domains).await?;
        tx.commit().await?;
    }
    Ok(Json(ApiResponse::new(json!({ "status": "ACTIVE" }))))
}

/// Deletes the credentials and the links. Nothing changes at Google.
pub async fn disconnect(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    // The rows of institutions that used a foundation's Workspace go too, so this is not a
    // tenant transaction. Only the caller's own connection is ever matched.
    let mut tx = begin_system_tx(&state.pool).await?;
    let connection = workspace::own_connection(&mut tx, scope)
        .await?
        .ok_or_else(|| {
            AppError::not_found("GWS_NOT_CONNECTED", "Google Workspace belum terhubung.")
        })?;
    let accounts: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_google_workspace.gws_accounts WHERE connection_id = $1",
    )
    .bind(connection.id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM m_google_workspace.gws_connections WHERE id = $1 AND scope_id = $2")
        .bind(connection.id)
        .bind(scope.id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_connections",
        connection.id,
        "GWS_DISCONNECTED",
        json!({ "unlinked_accounts": accounts }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "disconnected": true, "unlinked_accounts": accounts }),
    )))
}

#[derive(Debug, Deserialize)]
pub struct SettingsRequest {
    pub reset_needs_approval: bool,
    pub foundation_can_view: bool,
    pub claims_enabled: bool,
    pub auto_suspend: bool,
    pub suspend_after_days: i32,
    pub staff_domain: Option<String>,
    pub student_domain: Option<String>,
    pub staff_pattern: String,
    pub student_pattern: String,
    pub staff_org_unit: Option<String>,
    pub student_org_unit: Option<String>,
}

fn filled(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

pub async fn save_settings(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SettingsRequest>,
) -> Result<Json<ApiResponse<Settings>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    if !(0..=365).contains(&req.suspend_after_days) {
        return Err(AppError::bad_request(
            "GWS_SUSPEND_DAYS_INVALID",
            "Jeda penangguhan antara 0 sampai 365 hari.",
        ));
    }
    let mut settings = Settings {
        reset_needs_approval: req.reset_needs_approval,
        // An institution without a foundation, and a foundation itself, have nobody to show.
        foundation_can_view: req.foundation_can_view && scope.is_institution(),
        claims_enabled: req.claims_enabled,
        auto_suspend: req.auto_suspend,
        suspend_after_days: req.suspend_after_days,
        staff_domain: filled(req.staff_domain).map(|domain| domain.to_lowercase()),
        student_domain: filled(req.student_domain).map(|domain| domain.to_lowercase()),
        staff_pattern: check_pattern(&req.staff_pattern)?,
        student_pattern: check_pattern(&req.student_pattern)?,
        staff_org_unit: filled(req.staff_org_unit),
        student_org_unit: filled(req.student_org_unit),
    };
    let found = workspace::find(&state, scope).await?;
    for domain in [&settings.staff_domain, &settings.student_domain]
        .into_iter()
        .flatten()
    {
        if let Some(found) = &found {
            found.check_domain(domain)?;
        }
    }
    for unit in [&mut settings.staff_org_unit, &mut settings.student_org_unit] {
        if let Some(path) = unit.clone() {
            *unit = Some(match &found {
                Some(found) => found.org_unit(Some(&path), None)?,
                None => clean_path(&path)?,
            });
        }
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO m_google_workspace.gws_settings
             (id, scope_type, scope_id, reset_needs_approval, foundation_can_view, claims_enabled,
              auto_suspend, suspend_after_days, staff_domain, student_domain, staff_pattern,
              student_pattern, staff_org_unit, student_org_unit)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         ON CONFLICT (scope_type, scope_id) DO UPDATE
         SET reset_needs_approval = EXCLUDED.reset_needs_approval,
             foundation_can_view = EXCLUDED.foundation_can_view,
             claims_enabled = EXCLUDED.claims_enabled, auto_suspend = EXCLUDED.auto_suspend,
             suspend_after_days = EXCLUDED.suspend_after_days,
             staff_domain = EXCLUDED.staff_domain, student_domain = EXCLUDED.student_domain,
             staff_pattern = EXCLUDED.staff_pattern, student_pattern = EXCLUDED.student_pattern,
             staff_org_unit = EXCLUDED.staff_org_unit,
             student_org_unit = EXCLUDED.student_org_unit, updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .bind(settings.reset_needs_approval)
    .bind(settings.foundation_can_view)
    .bind(settings.claims_enabled)
    .bind(settings.auto_suspend)
    .bind(settings.suspend_after_days)
    .bind(&settings.staff_domain)
    .bind(&settings.student_domain)
    .bind(&settings.staff_pattern)
    .bind(&settings.student_pattern)
    .bind(&settings.staff_org_unit)
    .bind(&settings.student_org_unit)
    .fetch_one(&mut *tx)
    .await?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_settings",
        id,
        "GWS_SETTINGS_SAVED",
        serde_json::to_value(&settings).unwrap_or_default(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(settings)))
}

fn require_foundation(scope: Scope) -> Result<(), AppError> {
    if scope.kind == ScopeType::Foundation {
        return Ok(());
    }
    Err(AppError::forbidden(
        "GWS_FOUNDATION_ONLY",
        None,
        "Halaman ini hanya ada di ruang kerja yayasan.",
    ))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct InstitutionSummary {
    pub institution_id: Uuid,
    pub name: String,
    pub has_own_workspace: bool,
    pub shared_domain: Option<String>,
    pub shared_org_unit_path: Option<String>,
    pub accounts: i64,
    pub suspended: i64,
    pub pending_requests: i64,
    pub details_visible: bool,
}

/// Counts per institution. This is all a foundation sees unless the institution allows more.
pub async fn institutions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<InstitutionSummary>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    require_foundation(scope)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    let rows: Vec<InstitutionSummary> = sqlx::query_as(
        "SELECT i.id AS institution_id, i.name,
                EXISTS (SELECT 1 FROM m_google_workspace.gws_connections c
                         WHERE c.scope_type = 'INSTITUTION' AND c.scope_id = i.id) AS has_own_workspace,
                s.domain AS shared_domain, s.org_unit_path AS shared_org_unit_path,
                COALESCE(a.total, 0) AS accounts, COALESCE(a.suspended, 0) AS suspended,
                (SELECT COUNT(*) FROM m_google_workspace.gws_requests r
                  WHERE r.scope_type = 'INSTITUTION' AND r.scope_id = i.id
                    AND r.status = 'PENDING') AS pending_requests,
                COALESCE(g.foundation_can_view, FALSE) AS details_visible
         FROM core_institutions i
         LEFT JOIN m_google_workspace.gws_shares s
                ON s.institution_id = i.id AND s.scope_id = i.foundation_id
         LEFT JOIN m_google_workspace.gws_settings g
                ON g.scope_type = 'INSTITUTION' AND g.scope_id = i.id
         LEFT JOIN LATERAL (
             SELECT COUNT(*) AS total, COUNT(*) FILTER (WHERE x.status = 'SUSPENDED') AS suspended
             FROM m_google_workspace.gws_accounts x
             WHERE x.scope_type = 'INSTITUTION' AND x.scope_id = i.id) a ON TRUE
         WHERE i.foundation_id = $1 AND i.deleted_at IS NULL
         ORDER BY LOWER(i.name), i.id",
    )
    .bind(scope.id)
    .fetch_all(&mut *tx)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

#[derive(Debug, Deserialize)]
pub struct ShareRequest {
    pub domain: String,
    /// Everything the institution manages stays inside this unit. It is made when missing.
    pub org_unit_path: String,
}

async fn own_institution(
    conn: &mut sqlx::PgConnection,
    foundation_id: Uuid,
    institution_id: Uuid,
) -> Result<(), AppError> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core_institutions
          WHERE id = $1 AND foundation_id = $2 AND deleted_at IS NULL)",
    )
    .bind(institution_id)
    .bind(foundation_id)
    .fetch_one(conn)
    .await?;
    if found {
        return Ok(());
    }
    Err(AppError::not_found(
        "INSTITUTION_NOT_FOUND",
        "Lembaga itu tidak ada di yayasan ini.",
    ))
}

pub async fn share_with_institution(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ShareRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    require_foundation(scope)?;
    let found = workspace::required(&state, scope).await?;
    let domain = req.domain.trim().to_lowercase();
    found.check_domain(&domain)?;
    let path = clean_path(&req.org_unit_path)?;
    if path == "/" {
        return Err(AppError::bad_request(
            "GWS_SHARE_NEEDS_UNIT",
            "Pilih satu unit organisasi untuk lembaga ini, misalnya /SMA. Unit utama (/) memuat akun semua lembaga.",
        ));
    }
    let mut tx = begin_system_tx(&state.pool).await?;
    own_institution(&mut tx, scope.id, id).await?;
    // Two institutions in one unit, or one inside the other, could reset each other's accounts.
    let overlap: Option<String> = sqlx::query_scalar(
        "SELECT i.name FROM m_google_workspace.gws_shares s
         JOIN core_institutions i ON i.id = s.institution_id
         WHERE s.connection_id = $1 AND s.institution_id <> $2
           AND (s.org_unit_path = $3
                OR starts_with(s.org_unit_path, $3 || '/')
                OR starts_with($3, s.org_unit_path || '/'))
         LIMIT 1",
    )
    .bind(found.connection.id)
    .bind(id)
    .bind(&path)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(name) = overlap {
        return Err(AppError::conflict(
            "GWS_UNIT_IN_USE",
            None,
            format!("Unit organisasi itu bertumpuk dengan milik {name}. Pilih unit lain."),
        ));
    }
    let directory = found.directory(&state).await?;
    make_org_unit(&directory, &path).await?;
    let row: Uuid = sqlx::query_scalar(
        "INSERT INTO m_google_workspace.gws_shares
             (id, scope_type, scope_id, connection_id, institution_id, domain, org_unit_path)
         VALUES ($1, 'FOUNDATION', $2, $3, $4, $5, $6)
         ON CONFLICT (institution_id) DO UPDATE
         SET scope_id = EXCLUDED.scope_id, connection_id = EXCLUDED.connection_id,
             domain = EXCLUDED.domain, org_unit_path = EXCLUDED.org_unit_path, updated_at = NOW()
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(scope.id)
    .bind(found.connection.id)
    .bind(id)
    .bind(&domain)
    .bind(&path)
    .fetch_one(&mut *tx)
    .await?;
    let after = json!({ "institution_id": id, "domain": domain, "org_unit_path": path });
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_shares",
        row,
        "GWS_SHARED",
        after.clone(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

/// Makes the parts of a path that do not exist yet.
async fn make_org_unit(directory: &Directory, path: &str) -> Result<(), AppError> {
    let known: Vec<String> = directory
        .org_units()
        .await?
        .into_iter()
        .map(|unit| unit.path.to_lowercase())
        .collect();
    let mut parent = String::new();
    for name in path.split('/').skip(1) {
        let here = format!("{parent}/{name}");
        if !known.contains(&here.to_lowercase()) {
            let above = if parent.is_empty() { "/" } else { &parent };
            directory.create_org_unit(name, above).await?;
        }
        parent = here;
    }
    Ok(())
}

pub async fn stop_sharing(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let scope = Scope::of(&auth)?;
    require_foundation(scope)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, None).await?;
    let row: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM m_google_workspace.gws_shares
         WHERE institution_id = $1 AND scope_type = $2 AND scope_id = $3 RETURNING id",
    )
    .bind(id)
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?;
    let row = row.ok_or_else(|| {
        AppError::not_found("GWS_SHARE_NOT_FOUND", "Lembaga ini belum diberi izin.")
    })?;
    audit(
        &mut tx,
        &auth,
        scope,
        "gws_shares",
        row,
        "GWS_SHARE_ENDED",
        json!({ "institution_id": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "ended": true }))))
}

/// The accounts of one institution, only when it allows its foundation to look.
pub async fn institution_accounts(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<crate::accounts::Account>>>, AppError> {
    require_read_permission(&auth, &[Permission::Manage])?;
    let scope = Scope::of(&auth)?;
    require_foundation(scope)?;
    let mut tx = begin_system_tx(&state.pool).await?;
    own_institution(&mut tx, scope.id, id).await?;
    let institution = Scope {
        kind: ScopeType::Institution,
        id,
    };
    if !workspace::settings(&state, institution)
        .await?
        .foundation_can_view
    {
        return Err(AppError::forbidden(
            "GWS_PRIVATE",
            None,
            "Lembaga ini belum mengizinkan yayasan melihat rincian akun Google.",
        ));
    }
    Ok(Json(ApiResponse::new(
        crate::accounts::all_of(&mut tx, institution).await?,
    )))
}

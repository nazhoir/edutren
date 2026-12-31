//! Which Google Workspace a request works on, and how far it may reach there.
//!
//! An institution that connected its own Workspace uses that one. Without its own it may use the
//! foundation's, when the foundation allows it, and is then kept inside one domain and one
//! organizational unit. Credentials are read here only, and never leave the server.

use chrono::{DateTime, Utc};
use edutren_core::{
    db::begin_system_tx,
    foundation_policy::FOUNDATION_ADMIN,
    middleware::AuthContext,
    notifications::{NotifyEvent, publish},
    registry::ScopeType,
    secret_box,
    state::AppState,
};
use edutren_shared::{AppError, AuditEntry, AuditRecorder};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::google::{Directory, GoogleError, GoogleUser, ServiceAccount};

pub const SERVICE: &str = "mod-google-workspace";

/// The workspace in Edutren that a request or job acts for.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    pub kind: ScopeType,
    pub id: Uuid,
}

impl Scope {
    pub fn of(auth: &AuthContext) -> Result<Self, AppError> {
        let (kind, id) = auth.active_module_scope()?;
        Ok(Self { kind, id })
    }

    pub fn is_institution(&self) -> bool {
        self.kind == ScopeType::Institution
    }

    pub fn admin_role(&self) -> &'static str {
        match self.kind {
            ScopeType::Foundation => "FOUNDATION_ADMIN",
            ScopeType::Institution => "INSTITUTION_ADMIN",
        }
    }

    pub fn foundation_id(&self) -> Option<Uuid> {
        (self.kind == ScopeType::Foundation).then_some(self.id)
    }

    pub fn institution_id(&self) -> Option<Uuid> {
        (self.kind == ScopeType::Institution).then_some(self.id)
    }
}

/// Never serialized: it holds the sealed credentials.
#[derive(Clone, sqlx::FromRow)]
pub struct Connection {
    pub id: Uuid,
    pub scope_type: String,
    pub scope_id: Uuid,
    pub admin_email: String,
    pub client_email: String,
    credentials_ciphertext: String,
    pub customer_id: String,
    pub status: String,
    pub last_error: Option<String>,
    pub checked_at: DateTime<Utc>,
}

/// The part of the foundation's Workspace that one institution may use.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Share {
    pub domain: String,
    pub org_unit_path: String,
}

pub struct Workspace {
    pub connection: Connection,
    /// Set when the Workspace belongs to the foundation of the acting institution.
    pub share: Option<Share>,
    pub domains: Vec<String>,
}

const CONNECTION_COLUMNS: &str = "c.id, c.scope_type, c.scope_id, c.admin_email, c.client_email,
    c.credentials_ciphertext, c.customer_id, c.status, c.last_error, c.checked_at";

pub async fn own_connection(
    conn: &mut PgConnection,
    scope: Scope,
) -> Result<Option<Connection>, AppError> {
    Ok(sqlx::query_as(&format!(
        "SELECT {CONNECTION_COLUMNS} FROM m_google_workspace.gws_connections c
         WHERE c.scope_type = $1 AND c.scope_id = $2"
    ))
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(conn)
    .await?)
}

async fn share_of(
    conn: &mut PgConnection,
    institution_id: Uuid,
) -> Result<Option<(Uuid, Share)>, AppError> {
    // An institution that moved to another foundation loses what the old one allowed.
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT s.connection_id, s.domain, s.org_unit_path
         FROM m_google_workspace.gws_shares s
         JOIN core_institutions i ON i.id = s.institution_id AND i.foundation_id = s.scope_id
         WHERE s.institution_id = $1",
    )
    .bind(institution_id)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|(connection_id, domain, org_unit_path)| {
        (
            connection_id,
            Share {
                domain,
                org_unit_path,
            },
        )
    }))
}

async fn connection_by_id(
    conn: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Connection>, AppError> {
    // scope-lint: allow, the callers check who owns it or that it is shared with them.
    Ok(sqlx::query_as(&format!(
        "SELECT {CONNECTION_COLUMNS} FROM m_google_workspace.gws_connections c WHERE c.id = $1"
    ))
    .bind(id)
    .fetch_optional(conn)
    .await?)
}

async fn assemble(
    conn: &mut PgConnection,
    connection: Connection,
    share: Option<Share>,
) -> Result<Workspace, AppError> {
    let domains = match &share {
        Some(share) => vec![share.domain.clone()],
        None => {
            sqlx::query_scalar(
                "SELECT domain FROM m_google_workspace.gws_domains
                 WHERE connection_id = $1 ORDER BY is_primary DESC, domain",
            )
            .bind(connection.id)
            .fetch_all(conn)
            .await?
        }
    };
    Ok(Workspace {
        connection,
        share,
        domains,
    })
}

/// The Workspace new accounts of this scope go to: its own first, then the foundation's.
pub async fn find(state: &AppState, scope: Scope) -> Result<Option<Workspace>, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    if let Some(connection) = own_connection(&mut tx, scope).await? {
        return Ok(Some(assemble(&mut tx, connection, None).await?));
    }
    if !scope.is_institution() {
        return Ok(None);
    }
    let Some((connection_id, share)) = share_of(&mut tx, scope.id).await? else {
        return Ok(None);
    };
    match connection_by_id(&mut tx, connection_id).await? {
        Some(connection) => Ok(Some(assemble(&mut tx, connection, Some(share)).await?)),
        None => Ok(None),
    }
}

pub async fn required(state: &AppState, scope: Scope) -> Result<Workspace, AppError> {
    find(state, scope).await?.ok_or_else(|| {
        AppError::conflict(
            "GWS_NOT_CONNECTED",
            None,
            "Google Workspace belum terhubung. Admin menghubungkannya di tab Koneksi.",
        )
    })
}

/// The Workspace an existing account or group lives in. It can differ from [`find`] when an
/// institution connected its own Workspace after using the foundation's.
pub async fn of_connection(
    state: &AppState,
    scope: Scope,
    connection_id: Uuid,
) -> Result<Workspace, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let connection = connection_by_id(&mut tx, connection_id)
        .await?
        .ok_or_else(|| AppError::not_found("GWS_NOT_CONNECTED", "Koneksinya sudah diputus."))?;
    if connection.scope_type == scope.kind.as_str() && connection.scope_id == scope.id {
        return assemble(&mut tx, connection, None).await;
    }
    match share_of(&mut tx, scope.id).await? {
        Some((shared, share)) if scope.is_institution() && shared == connection_id => {
            assemble(&mut tx, connection, Some(share)).await
        }
        _ => Err(AppError::forbidden(
            "GWS_SHARE_ENDED",
            None,
            "Akun ini ada di Google Workspace yayasan, dan yayasan tidak lagi mengizinkan lembaga ini mengelolanya.",
        )),
    }
}

fn inside(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Cleans an organizational unit path such as `/Siswa/Kelas 7`.
pub fn clean_path(raw: &str) -> Result<String, AppError> {
    let path = raw.trim().trim_end_matches('/');
    if path.is_empty() {
        return Ok("/".into());
    }
    let valid = path.starts_with('/')
        && path.len() <= 400
        && path.split('/').skip(1).all(|part| {
            !part.trim().is_empty()
                && part != "."
                && part != ".."
                && !part.chars().any(char::is_control)
        });
    if !valid {
        return Err(AppError::bad_request(
            "GWS_ORG_UNIT_INVALID",
            "Unit organisasi ditulis seperti di Google, misalnya /Siswa atau /Pegawai/Guru.",
        ));
    }
    Ok(path.to_string())
}

impl Workspace {
    pub fn is_shared(&self) -> bool {
        self.share.is_some()
    }

    fn outside(&self) -> AppError {
        let unit = self
            .share
            .as_ref()
            .map(|share| share.org_unit_path.as_str())
            .unwrap_or("/");
        AppError::forbidden(
            "GWS_OUTSIDE_SHARE",
            None,
            format!(
                "Di Google Workspace yayasan, lembaga ini hanya boleh mengelola unit organisasi {unit} dan isinya."
            ),
        )
    }

    /// The organizational unit to use: the one asked for, else the default one, always within
    /// what this scope may touch.
    pub fn org_unit(
        &self,
        asked: Option<&str>,
        fallback: Option<&str>,
    ) -> Result<String, AppError> {
        let wanted = asked
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .or(fallback.map(str::trim).filter(|text| !text.is_empty()));
        let root = self
            .share
            .as_ref()
            .map_or("/", |share| share.org_unit_path.as_str());
        let Some(wanted) = wanted else {
            return Ok(root.to_string());
        };
        let path = clean_path(wanted)?;
        if self.is_shared() && !inside(&path, root) {
            return Err(self.outside());
        }
        Ok(path)
    }

    pub fn may_see_unit(&self, path: &str) -> bool {
        self.share
            .as_ref()
            .is_none_or(|share| inside(path, &share.org_unit_path))
    }

    pub fn check_domain(&self, domain: &str) -> Result<(), AppError> {
        if self.domains.iter().any(|own| own == domain) {
            return Ok(());
        }
        Err(AppError::bad_request(
            "GWS_DOMAIN_NOT_ALLOWED",
            format!(
                "Domain @{domain} tidak bisa dipakai di sini. Yang tersedia: {}.",
                self.domains
                    .iter()
                    .map(|own| format!("@{own}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ))
    }

    /// Whether this scope may manage an account that already exists at Google. Accounts that run
    /// the Workspace are out of reach for everybody: a reset there would hand over the Workspace.
    pub fn check_user(&self, user: &GoogleUser) -> Result<(), AppError> {
        if let Some(share) = &self.share {
            let domain = user.email().split_once('@').map(|(_, d)| d.to_string());
            if domain.as_deref() != Some(share.domain.as_str())
                || !inside(&user.org_unit_path, &share.org_unit_path)
            {
                return Err(self.outside());
            }
        }
        if user.administers_google()
            || user
                .email()
                .eq_ignore_ascii_case(&self.connection.admin_email)
        {
            return Err(AppError::forbidden(
                "GWS_GOOGLE_ADMIN",
                None,
                "Ini akun admin Google Workspace. Kelola akun itu langsung di Admin Google.",
            ));
        }
        Ok(())
    }

    pub async fn directory(&self, state: &AppState) -> Result<Directory, AppError> {
        let sealed = secret_box::open(
            &state.config,
            SERVICE,
            self.connection.scope_id,
            &self.connection.credentials_ciphertext,
        );
        let account: Option<ServiceAccount> =
            sealed.ok().and_then(|raw| serde_json::from_str(&raw).ok());
        let account = account.ok_or_else(|| {
            AppError::conflict(
                "GWS_KEY_UNREADABLE",
                None,
                "Kunci Google tersimpan tidak bisa dibuka karena rahasia server berubah. Pemilik koneksi perlu mengunggah kuncinya lagi.",
            )
        })?;
        match Directory::connect(&state.config, &account, &self.connection.admin_email).await {
            Ok(directory) => {
                if self.connection.status != "ACTIVE" {
                    mark(state, &self.connection, None).await?;
                }
                Ok(directory)
            }
            Err(error) => {
                if let GoogleError::Denied(reason) = &error {
                    mark(state, &self.connection, Some(reason)).await?;
                }
                Err(error.into())
            }
        }
    }
}

/// Records whether the credentials still work, and tells the owner's admins once a day when not.
pub async fn mark(
    state: &AppState,
    connection: &Connection,
    failure: Option<&str>,
) -> Result<(), AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    sqlx::query(
        "UPDATE m_google_workspace.gws_connections
         SET status = $2, last_error = $3, checked_at = NOW(), updated_at = NOW()
         WHERE id = $1 AND scope_id = $4",
    )
    .bind(connection.id)
    .bind(if failure.is_some() { "ERROR" } else { "ACTIVE" })
    .bind(failure)
    .bind(connection.scope_id)
    .execute(&mut *tx)
    .await?;
    if let Some(reason) = failure {
        let scope = Scope {
            kind: if connection.scope_type == "FOUNDATION" {
                ScopeType::Foundation
            } else {
                ScopeType::Institution
            },
            id: connection.scope_id,
        };
        notify(
            state,
            &mut tx,
            scope,
            Notice {
                to: Audience::Admins,
                event_code: "google_workspace.connection.failed",
                link: Some("/modules/google_workspace/connection"),
                dedupe_key: Some(format!(
                    "gws-connection:{}:{}",
                    connection.id,
                    edutren_core::input::today()
                )),
                vars: serde_json::json!({ "reason": reason }),
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Settings {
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

impl Default for Settings {
    fn default() -> Self {
        Self {
            reset_needs_approval: false,
            foundation_can_view: false,
            claims_enabled: true,
            auto_suspend: true,
            suspend_after_days: 7,
            staff_domain: None,
            student_domain: None,
            staff_pattern: "{depan}.{belakang}".into(),
            student_pattern: "{nomor}".into(),
            staff_org_unit: None,
            student_org_unit: None,
        }
    }
}

impl Settings {
    pub fn domain_for<'a>(&'a self, workspace: &'a Workspace, student: bool) -> Option<&'a str> {
        let chosen = if student {
            &self.student_domain
        } else {
            &self.staff_domain
        };
        chosen
            .as_deref()
            .filter(|domain| workspace.domains.iter().any(|own| own == domain))
            .or(workspace.domains.first().map(String::as_str))
    }

    pub fn pattern_for(&self, student: bool) -> &str {
        if student {
            &self.student_pattern
        } else {
            &self.staff_pattern
        }
    }

    pub fn org_unit_for(&self, student: bool) -> Option<&str> {
        if student {
            self.student_org_unit.as_deref()
        } else {
            self.staff_org_unit.as_deref()
        }
    }
}

pub async fn settings(state: &AppState, scope: Scope) -> Result<Settings, AppError> {
    let mut tx = begin_system_tx(&state.pool).await?;
    let row: Option<Settings> = sqlx::query_as(
        "SELECT reset_needs_approval, foundation_can_view, claims_enabled, auto_suspend,
                suspend_after_days, staff_domain, student_domain, staff_pattern, student_pattern,
                staff_org_unit, student_org_unit
         FROM m_google_workspace.gws_settings WHERE scope_type = $1 AND scope_id = $2",
    )
    .bind(scope.kind.as_str())
    .bind(scope.id)
    .fetch_optional(&mut *tx)
    .await?;
    Ok(row.unwrap_or_default())
}

/// A foundation admin who opened an institution sees its accounts only when it says so.
pub async fn ensure_visible(
    state: &AppState,
    auth: &AuthContext,
    scope: Scope,
) -> Result<(), AppError> {
    let from_foundation = auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.eq_ignore_ascii_case(FOUNDATION_ADMIN));
    if !scope.is_institution()
        || !from_foundation
        || settings(state, scope).await?.foundation_can_view
    {
        return Ok(());
    }
    Err(AppError::forbidden(
        "GWS_PRIVATE",
        None,
        "Lembaga ini belum mengizinkan yayasan melihat rincian akun Google. Ringkasannya ada di ruang kerja yayasan.",
    ))
}

/// Who hears about something.
#[derive(Clone, Copy)]
pub enum Audience {
    Admins,
    /// One person, a student or not.
    Person {
        user_id: Uuid,
        student: bool,
    },
}

pub struct Notice<'a> {
    pub to: Audience,
    pub event_code: &'a str,
    pub link: Option<&'a str>,
    pub dedupe_key: Option<String>,
    pub vars: Value,
}

pub async fn notify(
    state: &AppState,
    conn: &mut PgConnection,
    scope: Scope,
    notice: Notice<'_>,
) -> Result<(), AppError> {
    // A person finds their accounts on their own profile.
    let (user_id, role_code, audience, link) = match notice.to {
        Audience::Admins => (None, Some(scope.admin_role()), "admin", notice.link),
        Audience::Person { user_id, student } if student => {
            (Some(user_id), None, "siswa", Some("/student/profile"))
        }
        Audience::Person { user_id, .. } => (Some(user_id), None, "guru", Some("/profile")),
    };
    publish(
        state,
        conn,
        NotifyEvent {
            scope_type: scope.kind,
            scope_id: scope.id,
            user_id,
            role_code,
            audience,
            kind: "INFO",
            event_code: notice.event_code,
            link,
            dedupe_key: notice.dedupe_key.as_deref(),
            vars: notice.vars.as_object().cloned().unwrap_or_default(),
        },
    )
    .await?;
    Ok(())
}

/// Audit row for a change at Google. The state never holds a password.
pub async fn audit(
    conn: &mut PgConnection,
    auth: &AuthContext,
    scope: Scope,
    table: &str,
    id: Uuid,
    action: &str,
    after: Value,
) -> Result<(), AppError> {
    AuditRecorder::record(
        conn,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id.or(scope.foundation_id()),
            institution_id: scope.institution_id(),
            entity_table: table,
            entity_id: id,
            action,
            before_state: None,
            after_state: Some(after),
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

/// A password that is easy to copy from paper: no characters that look alike.
pub fn temporary_password() -> String {
    use rand::Rng;
    const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rngs::OsRng;
    let mut group = || -> String {
        (0..4)
            .map(|_| LETTERS[rng.gen_range(0..LETTERS.len())] as char)
            .collect()
    };
    format!("{}-{}-{}", group(), group(), group())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(share: Option<Share>) -> Workspace {
        Workspace {
            connection: Connection {
                id: Uuid::now_v7(),
                scope_type: "FOUNDATION".into(),
                scope_id: Uuid::now_v7(),
                admin_email: "admin@yayasan.id".into(),
                client_email: String::new(),
                credentials_ciphertext: String::new(),
                customer_id: String::new(),
                status: "ACTIVE".into(),
                last_error: None,
                checked_at: Utc::now(),
            },
            domains: vec!["yayasan.id".into()],
            share,
        }
    }

    fn user(email: &str, path: &str) -> GoogleUser {
        GoogleUser {
            primary_email: email.into(),
            org_unit_path: path.into(),
            ..GoogleUser::default()
        }
    }

    #[test]
    fn a_shared_workspace_ends_at_its_org_unit() {
        let shared = workspace(Some(Share {
            domain: "yayasan.id".into(),
            org_unit_path: "/SMA".into(),
        }));
        assert_eq!(shared.org_unit(None, None).ok().as_deref(), Some("/SMA"));
        assert_eq!(
            shared.org_unit(Some("/SMA/Guru/"), None).ok().as_deref(),
            Some("/SMA/Guru")
        );
        assert!(shared.org_unit(Some("/SMAN"), None).is_err());
        assert!(shared.org_unit(Some("/SMA/../SMP"), None).is_err());
        assert!(
            shared
                .check_user(&user("a@yayasan.id", "/SMA/Guru"))
                .is_ok()
        );
        assert!(shared.check_user(&user("a@yayasan.id", "/SMP")).is_err());
        assert!(shared.check_user(&user("a@lain.id", "/SMA")).is_err());
    }

    #[test]
    fn google_admins_are_out_of_reach() {
        let own = workspace(None);
        assert!(own.check_user(&user("guru@yayasan.id", "/")).is_ok());
        assert!(own.check_user(&user("Admin@yayasan.id", "/")).is_err());
        let delegated = GoogleUser {
            is_delegated_admin: true,
            ..user("tu@yayasan.id", "/")
        };
        assert!(own.check_user(&delegated).is_err());
    }

    #[test]
    fn temporary_passwords_differ_and_are_long_enough() {
        let (a, b) = (temporary_password(), temporary_password());
        assert_ne!(a, b);
        assert_eq!(a.len(), 14);
    }
}

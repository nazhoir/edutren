//! License tokens of this installation: checks when a workspace is created,
//! activation, and the daily report.
//!
//! Tokens are issued by the Edutren dashboard at `api.edutren.com` as PASETO
//! `v4.public` (contract: `edutren-website/docs/LICENSE-API.md`); the token format is
//! handled in `license_console.rs`. This module:
//!
//! 1. **Offline** — checks the token signature with `EDUTREN_LICENSE_PUBLIC_KEY` when a
//!    workspace is created, without network I/O.
//! 2. **Activation** — binds the token to this installation through `activate_url`
//!    (`/etc/edutren/edutren.toml` or `EDUTREN_LICENSE_ACTIVATE_URL`).
//! 3. **Report** — a daily job sends the heartbeat and stores the answer in
//!    `core_license_status`.
//!
//! When `EDUTREN_LICENSE_PUBLIC_KEY` is empty outside production, the token is only
//! checked for length (>= 8) so development installations and tests keep working.
//! This lenient mode is logged as a warning at start.
//!
//! The rules and the database code live in `edutren_licensing` (`policy`, `store`);
//! this module connects them to [`AppState`] and keeps the old paths.

use edutren_shared::AppError;

use crate::config::AppConfig;
use crate::state::AppState;

pub use edutren_licensing::LicenseError;
pub use edutren_licensing::host::{LicenseConfig, LicenseHost};
pub use edutren_licensing::policy::*;
pub use edutren_licensing::store::*;

impl LicenseConfig for AppConfig {
    fn license_public_key(&self) -> Option<&str> {
        self.license_public_key.as_deref()
    }
    fn license_issuer(&self) -> Option<&str> {
        self.license_issuer.as_deref()
    }
    fn license_installation_id(&self) -> Option<&str> {
        self.license_installation_id.as_deref()
    }
    fn license_activate_url(&self) -> Option<&str> {
        self.license_activate_url.as_deref()
    }
    fn public_app_url(&self) -> Option<&str> {
        self.public_app_url.as_deref()
    }
    fn is_production(&self) -> bool {
        AppConfig::is_production(self)
    }
}

impl LicenseHost for AppState {
    type Config = AppConfig;

    fn pool(&self) -> &sqlx::PgPool {
        &self.pool
    }
    fn license_config(&self) -> &AppConfig {
        &self.config
    }
    async fn after_report(&self) -> Result<(), AppError> {
        crate::branding::sync(self).await.map(|_| ())
    }
    async fn module_names(&self) -> Result<Vec<(String, String)>, AppError> {
        Ok(self
            .modules
            .catalog()
            .await?
            .into_iter()
            .map(|manifest| (manifest.id, manifest.name.id))
            .collect())
    }
}

/// Refuse to switch on a separately sold module that was not bought. Modules that are
/// already on are left alone (see [`ensure_modules_purchased`]).
pub async fn ensure_purchased(
    state: &AppState,
    scope_type: crate::registry::ScopeType,
    scope_id: uuid::Uuid,
    targets: &[&str],
    foundation: Option<(crate::registry::ScopeType, uuid::Uuid)>,
) -> Result<(), AppError> {
    let plan = state
        .modules
        .plan_install(scope_type, scope_id, targets, foundation)
        .await?;
    let active = state.modules.enabled_ids(scope_type, scope_id).await?;
    let added: Vec<String> = plan
        .steps
        .into_iter()
        .filter(|step| !active.contains(step))
        .collect();
    ensure_modules_purchased(state, scope_type.as_str(), scope_id, &added).await
}

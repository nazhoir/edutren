//! What the license code needs from the application that embeds it.

use std::future::Future;

use edutren_shared::AppError;
use sqlx::PgPool;

/// License settings of the installation (`EDUTREN_LICENSE_*`, `PUBLIC_APP_URL`).
pub trait LicenseConfig {
    /// Console public key; without it tokens are only checked for length.
    fn license_public_key(&self) -> Option<&str>;
    /// Expected `iss` of console tokens, when set.
    fn license_issuer(&self) -> Option<&str>;
    /// `EDUTREN_INSTALLATION_ID`, when set.
    fn license_installation_id(&self) -> Option<&str>;
    /// Activation URL of the console.
    fn license_activate_url(&self) -> Option<&str>;
    /// Public URL of this installation, sent as `domain`.
    fn public_app_url(&self) -> Option<&str>;
    fn is_production(&self) -> bool;
}

/// Application state seen by the license code.
pub trait LicenseHost: Send + Sync {
    type Config: LicenseConfig + Send + Sync;

    fn pool(&self) -> &PgPool;
    fn license_config(&self) -> &Self::Config;
    /// Runs after a console report was stored, for data derived from it (branding).
    fn after_report(&self) -> impl Future<Output = Result<(), AppError>> + Send;
    /// `(module id, display name)` of every known module, for refusal messages.
    fn module_names(&self) -> impl Future<Output = Result<Vec<(String, String)>, AppError>> + Send;
}

//! License tokens issued by the Edutren console (`api.edutren.com`): PASETO `v4.public`
//! verification, console claims, and parsing of activation and heartbeat answers.
//! Storage and the activation flow stay in `edutren-core` (`license`, `license_console`).

pub mod console;
mod error;
pub mod paseto_v4;
pub mod policy;

pub use error::LicenseError;

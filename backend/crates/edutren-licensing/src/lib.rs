//! License tokens issued by the Edutren console (`api.edutren.com`): PASETO `v4.public`
//! verification, console claims, and parsing of activation and heartbeat answers (`console`).
//! Also the database side: activation, the daily report, the status table, and the write
//! lock (`store`, `console_store`, `lock`), behind the [`host::LicenseHost`] trait.

pub mod console;
pub mod console_store;
mod db;
mod error;
pub mod host;
pub mod lock;
pub mod paseto_v4;
pub mod policy;
pub mod store;

pub use error::LicenseError;

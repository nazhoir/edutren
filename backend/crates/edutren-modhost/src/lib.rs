//! Module hosting primitives that need nothing from the gateway: the built-in module
//! manifest catalog, the rules a manifest must meet (`module_trust`), artifact signature
//! checks, per-module database role names, and the sidecar process runner.
//!
//! `edutren-core` re-exports every module here under its old path
//! (`edutren_core::module_catalog`, `edutren_core::runner`, …).

pub mod artifact_trust;
pub mod module_catalog;
pub mod module_db;
pub mod module_trust;
pub mod runner;

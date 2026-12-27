//! Module gateway: sidecar supervisor and request proxy (`module_host`), module binary
//! downloads (`module_artifacts`), placements on other servers (`module_placement`), and
//! the installed-app screens (`apps`).
//!
//! The modules were part of `edutren-core`; they still name core items as `crate::…`
//! through the glob imports below.

#![allow(unused_imports)]

use edutren_core::*;
use edutren_identity::*;

pub mod apps;
pub mod module_artifacts;
pub mod module_host;
pub mod module_placement;

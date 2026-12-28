//! Identity: password and session sign-in (`auth`), the built-in OIDC provider and
//! external IdP login (`sso`), MFA (`mfa`), and the mobile app bootstrap (`mobile`).
//!
//! The modules were part of `edutren-core`; they still name core items as `crate::…`
//! through the glob import below.

#![allow(unused_imports)]

use edutren_core::*;

pub mod auth;
pub mod mfa;
pub mod mobile;
pub mod sso;

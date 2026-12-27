//! Installation lock from the Edutren console license; the rules live in
//! `edutren_licensing::lock`.

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::state::AppState;

pub use edutren_licensing::lock::*;

/// Gateway layer: refuse writes with `403 LICENSE_LOCKED` while the license is locked.
pub async fn lock_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    guard(&state, request, next).await
}

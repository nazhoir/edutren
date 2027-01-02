//! Online payments through a provider the school connects itself: Midtrans, Xendit, or DOKU.
//!
//! - [`provider`]: how each of them is called, and how their notifications are verified.
//! - [`channels`]: the ways to pay, and what every provider calls them.
//! - [`connections`]: the school's keys and which way to pay goes through whom.
//! - [`charges`]: payment pages for bills, and recording the money that came in.

pub mod channels;
pub mod charges;
pub mod connections;
pub mod provider;

use axum::{Router, routing::post};
use edutren_core::state::AppState;

/// Provider notifications and receipt verification (mounted at `/api/v1/public`).
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route(
            "/payments/notifications/{token}",
            post(charges::notification),
        )
        .route(
            "/payments/receipts/{id}",
            axum::routing::get(super::receipts::public_receipt),
        )
}

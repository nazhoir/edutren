//! Google Workspace: accounts, organizational units, and groups of the people in Edutren.
//!
//! A foundation and every institution may connect a Workspace of their own; an institution
//! without one may use the foundation's when that is allowed. The service account key is sealed
//! at rest and only `workspace.rs` opens it.

use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};
use edutren_core::state::AppState;

pub mod accounts;
pub mod addresses;
pub mod connection;
pub mod departures;
pub mod google;
pub mod groups;
pub mod own;
pub mod requests;
pub mod workspace;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/overview", get(connection::overview))
        .route(
            "/connection",
            put(connection::connect).delete(connection::disconnect),
        )
        .route("/connection/check", post(connection::check_connection))
        .route("/settings", put(connection::save_settings))
        .route("/institutions", get(connection::institutions))
        .route(
            "/institutions/{id}/share",
            put(connection::share_with_institution).delete(connection::stop_sharing),
        )
        .route(
            "/institutions/{id}/accounts",
            get(connection::institution_accounts),
        )
        .route(
            "/accounts",
            get(accounts::list_accounts).post(accounts::create_accounts),
        )
        .route("/accounts/link", post(accounts::link_accounts))
        .route(
            "/accounts/{id}",
            patch(accounts::move_account).delete(accounts::unlink_account),
        )
        .route("/accounts/{id}/reset", post(accounts::reset_account))
        .route("/accounts/{id}/suspend", post(accounts::suspend_account))
        .route("/accounts/{id}/restore", post(accounts::restore_account))
        .route("/candidates", get(accounts::candidates))
        .route("/directory", get(accounts::directory_search))
        .route(
            "/org-units",
            get(groups::list_org_units).post(groups::create_org_unit),
        )
        .route(
            "/groups",
            get(groups::list_groups).post(groups::create_group),
        )
        .route("/groups/link", post(groups::link_group))
        .route("/groups/{id}/remove", post(groups::remove_group))
        .route(
            "/groups/{id}/members",
            get(groups::list_members).post(groups::add_members),
        )
        .route(
            "/groups/{id}/members/{member_id}",
            delete(groups::remove_member),
        )
        .route("/requests", get(requests::list_requests))
        .route("/requests/{id}/approve", post(requests::approve_request))
        .route("/requests/{id}/reject", post(requests::reject_request))
}

/// The caller's own accounts, for staff and for the student portal.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/accounts", get(own::own_accounts))
        .route("/accounts/{id}/reset", post(own::reset_own_password))
        .route("/claims", post(own::claim_address))
        .route("/requests/{id}/cancel", post(own::cancel_request))
}

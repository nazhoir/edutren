pub mod apps;
pub mod auth;
pub mod binding;
pub mod config;
pub mod db;
pub mod domains;
pub mod idempotency;
pub mod middleware;
pub mod module_artifacts;
pub mod module_host;
pub mod module_placement;
pub mod org;
pub mod outbox;
pub mod permissions;
pub mod registry;
pub mod state;
pub mod tenant;

use axum::Router;
use state::AppState;
use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

struct BearerSecurityAddon;

impl Modify for BearerSecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Postren Modular ERP & Education API",
        version = "0.1.0",
        description = "API Inti & Katalog 34 Modul Postren (Yayasan & Lembaga Pendidikan)"
    ),
    modifiers(&BearerSecurityAddon),
    paths(
        auth::setup_status,
        auth::setup,
        auth::activate,
        auth::login,
        auth::refresh_token,
        auth::switch_context,
        auth::ppdb_register,
        auth::invite_user,
        auth::list_users,
        auth::update_membership_role,
        auth::reissue_activation,
        auth::me,
        org::create_foundation,
        org::create_institution,
        org::create_integration_token,
        org::verify_integration,
        org::list_foundation_institutions,
        org::invite_link,
        org::respond_link,
        org::lookup_nik,
        apps::list_apps,
        apps::install_app,
        apps::disable_app,
        domains::get_domain_settings,
        domains::update_domain_settings,
        domains::public_cookie_domain,
        apps::public_mobile_brand,
        apps::update_mobile_branding,
        module_artifacts::list_module_binaries,
        module_artifacts::install_module_binary,
        module_artifacts::remove_module_binary,
        module_artifacts::restart_server,
        module_placement::list_placements,
        module_placement::update_placements,
    )
)]
pub struct CoreApiDoc;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest("/setup", auth::setup_router())
        .nest("/apps", apps::router())
        .merge(domains::router())
        .merge(apps::branding_router())
        .nest(
            "/system",
            module_artifacts::router().merge(module_placement::router()),
        )
        .merge(org::router())
}

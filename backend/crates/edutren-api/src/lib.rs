//! The `/api/v1` router and the OpenAPI document of the core endpoints, assembled from
//! `edutren-core`, `edutren-identity`, and `edutren-module-gateway`. Route modules are
//! reached by their old names (`auth::router()`, `org::router()`, …) through the glob
//! imports below.

#![allow(unused_imports)]

use edutren_core::*;
use edutren_identity::*;
use edutren_module_gateway::*;

pub mod module_openapi;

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
        title = "Edutren Modular ERP & Education API",
        version = "0.1.0",
        description = "API Inti & Katalog 34 Modul Edutren (Yayasan & Lembaga Pendidikan)"
    ),
    modifiers(&BearerSecurityAddon),
    paths(
        auth::setup_status,
        auth::setup,
        auth::activate,
        auth::change_password,
        auth::impersonate::start,
        auth::impersonate::stop,
        auth::password_reset::forgot_password,
        auth::password_reset::check_reset_token,
        auth::password_reset::reset_password,
        auth::password_reset::admin_reset,
        auth::login,
        auth::refresh_token,
        auth::switch_context,
        auth::ppdb_register,
        auth::invite_user,
        auth::list_users,
        auth::add_membership_role,
        auth::update_membership_role,
        auth::remove_membership,
        auth::reissue_activation,
        auth::person_link::link_person,
        auth::me,
        org::create_foundation,
        org::create_institution,
        org::list_foundation_institutions,
        org::lookup_nik,
        org::own_person,
        photos::put_photo,
        photos::delete_photo,
        photos::list_photos,
        apps::list_apps,
        apps::list_module_ui,
        apps::install_app,
        apps::disable_app,
        apps::archive_app,
        apps::purge_app,
        apps::import_app,
        apps::get_bundle,
        apps::install_bundle,
        lifecycle::list_operations,
        lifecycle::preview_operation,
        lifecycle::list_groups,
        lifecycle::install_group,
        lifecycle::disable_group,
        domains::get_domain_settings,
        domains::update_domain_settings,
        domains::list_bindings,
        domains::create_binding,
        domains::verify_binding,
        domains::domain_ask,
        domains::report_tls_status,
        domains::public_cookie_domain,
        domains::host_context,
        mobile::bootstrap,
        mobile::list_policies,
        mobile::put_policy,
        mobile::remove_policy,
        mobile::list_channels,
        mobile::put_channel,
        mobile::remove_channel,
        sso::list_clients,
        sso::create_client,
        sso::authorize,
        sso::logout,
        sso::discovery,
        sso::jwks,
        sso::token,
        sso::userinfo,
        sso::exchange_session,
        sso::list_upstream_policies,
        sso::upsert_upstream_policy,
        sso::upstream_providers,
        sso::upstream_start,
        sso::upstream_callback,
        sso::redeem_login_ticket,
        sso::exchange_edutren_sso,
        sso::sync_edutren_sso_members,
        service_accounts::list,
        service_accounts::create,
        service_accounts::rotate,
        service_accounts::revoke,
        sharing::list_datasets,
        sharing::list_policies,
        sharing::create_policy,
        sharing::approve_policy,
        sharing::revoke_policy,
        sharing::read_dataset,
        mfa::status,
        mfa::enroll,
        mfa::verify,
        mfa::disable,
        mfa::get_policy,
        mfa::update_policy,
        branding::public_mobile_brand,
        branding::brand_asset,
        branding::get_branding,
        branding::refresh_branding,
        module_artifacts::list_module_binaries,
        module_artifacts::install_module_binary,
        module_artifacts::remove_module_binary,
        module_artifacts::install_module_package,
        module_artifacts::uninstall_module_package,
        module_artifacts::restart_server,
        module_placement::list_placements,
        module_placement::update_placements,
        readiness::readiness,
        print_profile::get_profile,
    )
)]
pub struct CoreApiDoc;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest(
            "/roles",
            auth::roles_router().merge(rbac::roles_ext_router()),
        )
        .nest("/approval-policies", rbac::approval_policies_router())
        .nest("/number-formats", numbering::router())
        .nest("/persons", documents::router().merge(photos::router()))
        .nest("/files", files::router())
        .nest("/backups", backups::router())
        .nest("/dev-seed", dev_seed::router())
        .nest("/org-archive", org_archive::router())
        .nest("/notifications", notifications::notifications_router())
        .nest("/announcements", notifications::announcements_router())
        .nest("/settings", settings::settings_router())
        .nest("/print-profile", print_profile::router())
        .nest("/setup", auth::setup_router())
        .nest("/apps", apps::router().merge(lifecycle::router()))
        .nest("/audit-logs", write_audit::router())
        .nest("/rows", generic_crud::router())
        .nest("/refs", refs::router())
        .nest("/org-units", org_units::router())
        .merge(domains::router())
        .nest("/email-domains", email_bridge::domain_router())
        .nest("/mobile", mobile::router())
        .nest("/partner", partner_api::router())
        .merge(service_accounts::router())
        .nest("/sharing", sharing::router())
        .nest("/shared", sharing::gateway_router())
        .nest("/sso", sso::router())
        .merge(branding::router())
        .nest(
            "/system",
            module_artifacts::router()
                .merge(module_placement::router())
                .merge(readiness::router())
                .merge(system_version::router())
                .merge(system_update::router())
                .merge(storage_bridge::router())
                .merge(email_bridge::system_router())
                .merge(sso::system_router())
                .merge(security::router())
                .merge(settings::status_router()),
        )
        .merge(org::router())
}

pub mod agent;
pub mod apps;
pub mod archive;
pub mod auth;
pub mod backups;
pub mod billing;
pub mod binding;
pub mod branding;
pub mod bulk_import;
pub mod change_log;
pub mod classes;
pub mod config;
pub mod config_file;
pub mod db;
pub mod dev_seed;
pub mod documents;
pub mod domains;
pub mod email_bridge;
pub mod export;
pub mod files;
pub mod foundation_basic;
pub mod foundation_policy;
pub mod generic_crud;
pub mod idempotency;
pub mod input;
pub mod license;
/// Console (`api.edutren.com`) license tokens, activation, and heartbeat.
pub mod license_console;
/// Write lock while the console license is not active (`lock_after`).
pub mod license_lock;
pub mod lifecycle;
pub mod mailer;
pub mod mfa;
pub mod middleware;
pub mod migrate;
pub mod mobile;
pub mod module_artifacts;
pub mod module_host;
pub mod module_openapi;
pub mod module_placement;
pub mod notifications;
pub mod numbering;
pub mod org;
pub mod org_archive;
pub mod org_join;
pub mod org_units;
pub mod outbound;
pub mod outbox;
pub mod partner_api;
pub mod people;
pub mod permissions;
pub mod portal_self;
pub mod ports;
pub mod print_profile;
pub mod public_site;
pub mod rbac;
pub mod readiness;
pub mod records;
pub mod refs;
pub mod registry;
pub mod scheduler;
pub mod secret_box;
pub mod security;
pub mod service_accounts;
pub mod settings;
pub mod sharing;
pub mod sso;
pub mod state;
pub mod storage_bridge;
pub mod system_version;
pub mod tenant;
pub mod writable_columns;
pub mod write_audit;

pub use edutren_licensing::paseto_v4;
pub use edutren_modhost::{artifact_trust, module_catalog, module_db, module_trust, runner};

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
        auth::me,
        org::create_foundation,
        org::create_institution,
        org::list_foundation_institutions,
        org::lookup_nik,
        org::own_person,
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
        .nest("/persons", documents::router())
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
                .merge(storage_bridge::router())
                .merge(email_bridge::system_router())
                .merge(sso::system_router())
                .merge(security::router())
                .merge(settings::status_router()),
        )
        .merge(org::router())
}

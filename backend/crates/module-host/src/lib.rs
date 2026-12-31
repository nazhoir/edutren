//! Sidecar process for one module: mounts the router of a single service only.
//!
//! The core holds no module logic when `EDUTREN_MODULES=sidecar`; this binary
//! is what gets downloaded through the module panel and then run again along with the server.

use std::net::SocketAddr;

use axum::{
    Router,
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use edutren_core::{config::AppConfig, db::create_pg_pool, state::AppState};
use edutren_shared::MODULE_ROUTES;

/// Run the module service. Never returns: exits with code 1 on failure.
pub fn run(service: &'static str) {
    run_services(&[service]);
}

/// Run one process for several modules: a combined runtime unit.
///
/// Only for modules with the same trust tier; one DB pool is shared,
/// so the combined unit's DB role must cover its members' schemas.
pub fn run_services(services: &[&'static str]) {
    if services.is_empty() {
        eprintln!("edutren-module-unit: daftar layanan kosong");
        std::process::exit(1);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,edutren_module_host=info,edutren_core=info".into()),
        )
        .init();

    // Cross-module ports: `mod-invoicing` credit notes use wallet; `mod-letters` uses approvals;
    // `mod-sign` reports signing outcomes to letters; instalment plans ask invoicing about a bill.
    mod_wallet::register_ports();
    mod_approvals::register_ports();
    mod_letters::register_ports();
    mod_invoicing::register_ports();

    let label = services.join(",");
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("{label}: gagal membuat runtime: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = runtime.block_on(serve(services)) {
        eprintln!("{label}: {err:#}");
        std::process::exit(1);
    }
}

/// Services combined into one process, from `EDUTREN_MODULE_SERVICES`
/// (comma-separated). Names must exist in `MODULE_ROUTES`.
pub fn parse_services(raw: &str) -> anyhow::Result<Vec<&'static str>> {
    let mut services: Vec<&'static str> = Vec::new();
    for name in raw
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let service = MODULE_ROUTES
            .iter()
            .map(|route| route.service)
            .find(|service| *service == name)
            .ok_or_else(|| anyhow::anyhow!("layanan modul '{name}' tidak dikenal"))?;
        if !services.contains(&service) {
            services.push(service);
        }
    }
    if services.is_empty() {
        anyhow::bail!("EDUTREN_MODULE_SERVICES tidak berisi layanan dikenal");
    }
    Ok(services)
}

/// Entry point of the `edutren-module-unit` bin: reads the service from the environment.
pub fn run_from_env() {
    let raw = std::env::var("EDUTREN_MODULE_SERVICES").unwrap_or_default();
    match parse_services(&raw) {
        Ok(services) => run_services(&services),
        Err(error) => {
            eprintln!("edutren-module-unit: {error:#}");
            std::process::exit(1);
        }
    }
}

async fn serve(services: &[&'static str]) -> anyhow::Result<()> {
    let config = AppConfig::from_env().map_err(|message| anyhow::anyhow!(message))?;
    let pool = create_pg_pool(&config.database_url, config.database_max_connections).await?;
    let state = AppState::new(pool, config.clone());

    let mut app = Router::new();
    for route in MODULE_ROUTES
        .iter()
        .filter(|route| services.contains(&route.service))
    {
        let router = router(route.prefix, route.guard.is_none())
            .ok_or_else(|| anyhow::anyhow!("rute '{}' tidak punya router", route.prefix))?;
        let mount = match route.guard {
            Some(_) => format!("/api/v1/{}", route.prefix),
            // Public routers already hold their own prefix (`/websites`, `/repository/oai`).
            None => "/api/v1/public".to_string(),
        };
        let router = if route.guard.is_none() {
            router.layer(from_fn(edutren_core::middleware::public_scope))
        } else {
            router
        };
        app = app.nest(&mount, router);
        if route.guard.is_some()
            && let Some(portal) = portal_router(route.prefix)
        {
            app = app.nest(&format!("/api/v1/portal/{}", route.prefix), portal);
        }
    }

    // RLS: the sidecar receives the same token from the core; the tenant context is taken
    // again here because the process is separate from the core pool.
    let app = app
        .route("/health/live", get(|| async { "ok" }))
        .layer(from_fn_with_state(
            state.clone(),
            edutren_core::middleware::tenant_scope,
        ))
        .with_state(state);

    #[cfg(unix)]
    if let Some(path) = std::env::var("EDUTREN_MODULE_SOCKET")
        .ok()
        .filter(|path| !path.trim().is_empty())
    {
        use std::os::unix::fs::PermissionsExt;

        let allowed_uid: u32 = std::env::var("EDUTREN_ALLOWED_PEER_UID")
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| anyhow::anyhow!("EDUTREN_ALLOWED_PEER_UID tidak valid"))?;
        let _ = std::fs::remove_file(&path);
        let listener = tokio::net::UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660))?;
        tracing::info!(services = %services.join(","), path = %path, "Modul mendengarkan soket Unix");
        axum::serve(
            PeerCheckedUnix {
                listener,
                allowed_uid,
            },
            app,
        )
        .await?;
        return Ok(());
    }

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(services = %services.join(","), %addr, "Modul siap");
    axum::serve(listener, app).await?;
    Ok(())
}

/// Unix socket listener that rejects connections from UIDs other than the gateway.
#[cfg(unix)]
struct PeerCheckedUnix {
    listener: tokio::net::UnixListener,
    allowed_uid: u32,
}

#[cfg(unix)]
impl axum::serve::Listener for PeerCheckedUnix {
    type Io = tokio::net::UnixStream;
    type Addr = tokio::net::unix::SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.listener.accept().await {
                Ok((stream, addr)) => {
                    let peer_uid = stream.peer_cred().map(|cred| cred.uid()).ok();
                    if peer_uid == Some(self.allowed_uid) {
                        return (stream, addr);
                    }
                    tracing::warn!(?peer_uid, "Koneksi soket modul dari UID tidak diizinkan");
                }
                Err(err) => {
                    if err.kind() != std::io::ErrorKind::ConnectionAborted {
                        tracing::warn!(error = %err, "Gagal menerima koneksi soket modul");
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

fn router(prefix: &str, public: bool) -> Option<Router<AppState>> {
    if public {
        return match prefix {
            "websites" => Some(mod_website::public_router()),
            "repository" => Some(mod_repository::public_router()),
            "payments" => Some(mod_invoicing::public_router()),
            "ppdb" => Some(mod_students::public_router()),
            "verify" => Some(mod_sign::public_router()),
            "id-cards" => Some(mod_id_cards::public_router()),
            "journals" => Some(mod_journal::public_router()),
            "kiosk" => Some(mod_services::public_router()),
            _ => None,
        };
    }
    Some(match prefix {
        "approvals" => mod_approvals::router(),
        "sign" => mod_sign::router(),
        "letters" => mod_letters::router(),
        "employees" => mod_employees::router(),
        "students" => mod_students::router(),
        "attendance" => mod_attendance::router(),
        "invoicing" => mod_invoicing::router(),
        "id_cards" => mod_id_cards::router(),
        "wallet" => mod_wallet::router(),
        "pos" => mod_pos::router(),
        "inventory" => mod_inventory::router(),
        "expenses" => mod_expenses::router(),
        "accounting" => mod_accounting::router(),
        "assets" => mod_assets::router(),
        "time_off" => mod_time_off::router(),
        "payroll" => mod_payroll::router(),
        "recruitment" => mod_recruitment::router(),
        "appraisals" => mod_appraisals::router(),
        "academic" => mod_academic::router(),
        "teaching_modules" => mod_teaching_modules::router(),
        "elearning" => mod_elearning::router(),
        "cbt" => mod_cbt::router(),
        "counseling" => mod_counseling::router(),
        "student_affairs" => mod_student_affairs::router(),
        "evote" => mod_evote::router(),
        "discipline" => mod_discipline::router(),
        "industry" => mod_industry::router(),
        "library" => mod_library::router(),
        "boarding" => mod_boarding::router(),
        "courses" => mod_courses::router(),
        "website" => mod_website::router(),
        "blog" => mod_website::blog_router(),
        "pddikti" => mod_pddikti::router(),
        "repository" => mod_repository::router(),
        "journal" => mod_journal::router(),
        "qa" => mod_qa::spmi_router(),
        "lppm" => mod_qa::lppm_router(),
        "higher_ed" => mod_higher_ed::router(),
        "alumni" => mod_services::alumni_router(),
        "installments" => mod_services::installments_router(),
        "ziswaf" => mod_services::ziswaf_router(),
        "cooperative" => mod_services::cooperative_router(),
        "parent_shop" => mod_services::parent_shop_router(),
        "guest_house" => mod_services::guest_house_router(),
        "kiosk" => mod_services::kiosk_router(),
        "transport" => mod_services::transport_router(),
        "front_office" => mod_services::front_office_router(),
        "obe" => mod_services::obe_router(),
        "open_api" => mod_services::open_api_router(),
        "dapodik_emis" => mod_integrations::dapodik_emis_router(),
        "whatsapp" => mod_integrations::whatsapp_router(),
        "ai_assistant" => mod_integrations::ai_assistant_router(),
        "google_workspace" => mod_google_workspace::router(),
        _ => return None,
    })
}

/// Routes under `/portal/{prefix}` where guardians, students, and staff reach their own data.
fn portal_router(prefix: &str) -> Option<Router<AppState>> {
    Some(match prefix {
        "employees" => mod_employees::portal_router(),
        "cbt" => mod_cbt::portal_router(),
        "discipline" => mod_discipline::portal_router(),
        "evote" => mod_evote::portal_router(),
        "parent_shop" => mod_services::parent_shop_portal_router(),
        "counseling" => mod_counseling::portal_router(),
        "academic" => mod_academic::portal_router(),
        "higher_ed" => mod_higher_ed::portal_router(),
        "boarding" => mod_boarding::portal_router(),
        "payroll" => mod_payroll::portal_router(),
        "courses" => mod_courses::portal_router(),
        "invoicing" => mod_invoicing::portal_router(),
        "attendance" => mod_attendance::portal_router(),
        "time_off" => mod_time_off::portal_router(),
        "expenses" => mod_expenses::portal_router(),
        "google_workspace" => mod_google_workspace::portal_router(),
        "appraisals" => mod_appraisals::portal_router(),
        "letters" => mod_letters::portal_router(),
        "id_cards" => mod_id_cards::portal_router(),
        "wallet" => mod_wallet::portal_router(),
        "elearning" => mod_elearning::portal_router(),
        "industry" => mod_industry::portal_router(),
        "library" => mod_library::portal_router(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{parse_services, portal_router, router};
    use edutren_shared::MODULE_ROUTES;

    /// A route without a router stops its whole service at start.
    #[test]
    fn every_route_has_a_router() {
        for route in MODULE_ROUTES {
            assert!(
                router(route.prefix, route.guard.is_none()).is_some(),
                "rute '{}' tidak punya router",
                route.prefix
            );
        }
    }

    #[test]
    fn portal_routes_match_the_embedded_server() {
        let server = include_str!("../../../bins/edutren-server/src/main.rs");
        let embedded: BTreeSet<&str> = server
            .split("\"/portal/")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        let served: BTreeSet<&str> = MODULE_ROUTES
            .iter()
            .filter(|route| route.guard.is_some() && portal_router(route.prefix).is_some())
            .map(|route| route.prefix)
            .collect();
        assert!(embedded.contains("google_workspace"));
        assert_eq!(served, embedded);
    }

    #[test]
    fn public_routes_match_the_embedded_server() {
        let server = include_str!("../../../bins/edutren-server/src/main.rs");
        let embedded: BTreeSet<String> = server
            .split("::public_router()")
            .filter_map(|before| before.rsplit("merge(").next())
            .filter(|name| name.starts_with("mod_"))
            .map(|name| name.replace('_', "-"))
            .collect();
        let served: BTreeSet<String> = MODULE_ROUTES
            .iter()
            .filter(|route| route.guard.is_none())
            .map(|route| route.service.to_string())
            .collect();
        assert!(embedded.contains("mod-invoicing"));
        assert_eq!(served, embedded);
    }

    #[test]
    fn layanan_gabungan_dibaca_dan_diduplikasi_dibuang() {
        assert_eq!(
            parse_services("mod-academic").unwrap(),
            vec!["mod-academic"]
        );
        assert_eq!(
            parse_services(" mod-academic , mod-cbt ,mod-academic").unwrap(),
            vec!["mod-academic", "mod-cbt"]
        );
    }

    #[test]
    fn layanan_asing_atau_kosong_ditolak() {
        assert!(parse_services("mod-tidak-ada").is_err());
        assert!(parse_services("").is_err());
        assert!(parse_services(" , ").is_err());
    }

    /// All official services must be combinable; otherwise the combined unit
    /// would never start for those members.
    #[test]
    fn semua_layanan_resmi_bisa_digabung() {
        let joined = edutren_shared::MODULE_SERVICES.join(",");
        assert_eq!(
            parse_services(&joined).unwrap(),
            edutren_shared::MODULE_SERVICES.to_vec()
        );
        assert!(
            MODULE_ROUTES
                .iter()
                .all(|route| edutren_shared::MODULE_SERVICES.contains(&route.service))
        );
    }
}

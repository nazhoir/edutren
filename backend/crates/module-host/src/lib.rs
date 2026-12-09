//! Proses sidecar satu modul: memasang router milik satu layanan saja.
//!
//! Inti tidak memegang logika modul saat `POSTREN_MODULES=sidecar`; binary ini
//! yang diunduh lewat panel modul lalu dijalankan ulang bersama server.

use std::net::SocketAddr;

use axum::{
    Router,
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use postren_core::{config::AppConfig, db::create_pg_pool, state::AppState};
use postren_shared::MODULE_ROUTES;

/// Jalankan layanan modul. Tidak pernah kembali: keluar dengan kode 1 saat gagal.
pub fn run(service: &'static str) {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "postren_module_host=info,postren_core=info".into()),
        )
        .init();

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("{service}: gagal membuat runtime: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = runtime.block_on(serve(service)) {
        eprintln!("{service}: {err:#}");
        std::process::exit(1);
    }
}

async fn serve(service: &'static str) -> anyhow::Result<()> {
    let config = AppConfig::from_env().map_err(|message| anyhow::anyhow!(message))?;
    let pool = create_pg_pool(&config.database_url, config.database_max_connections).await?;
    let state = AppState::new(pool, config.clone());

    let mut app = Router::new();
    for route in MODULE_ROUTES
        .iter()
        .filter(|route| route.service == service)
    {
        let router = router(route.prefix, route.guard.is_none())
            .ok_or_else(|| anyhow::anyhow!("rute '{}' tidak punya router", route.prefix))?;
        let mount = match route.guard {
            Some(_) => format!("/api/v1/{}", route.prefix),
            // Router publik sudah memuat prefix-nya sendiri (`/websites`, `/repository/oai`).
            None => "/api/v1/public".to_string(),
        };
        let router = if route.guard.is_none() {
            router.layer(from_fn(postren_core::middleware::public_scope))
        } else {
            router
        };
        app = app.nest(&mount, router);
    }

    // RLS: sidecar menerima token yang sama dari inti; konteks tenant diambil
    // kembali di sini karena prosesnya terpisah dari pool inti.
    let app = app
        .route("/health/live", get(|| async { "ok" }))
        .layer(from_fn_with_state(
            state.clone(),
            postren_core::middleware::tenant_scope,
        ))
        .with_state(state);

    #[cfg(unix)]
    if let Some(path) = std::env::var("POSTREN_MODULE_SOCKET")
        .ok()
        .filter(|path| !path.trim().is_empty())
    {
        let allowed_uid: u32 = std::env::var("POSTREN_ALLOWED_PEER_UID")
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| anyhow::anyhow!("POSTREN_ALLOWED_PEER_UID tidak valid"))?;
        let _ = std::fs::remove_file(&path);
        let listener = tokio::net::UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660))?;
        tracing::info!(%service, path = %path, "Modul sidecar mendengarkan soket Unix");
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
    tracing::info!(%service, %addr, "Modul sidecar siap");
    axum::serve(listener, app).await?;
    Ok(())
}

/// Listener soket Unix yang menolak koneksi dari UID selain gateway (T-290).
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
        "industry" => mod_industry::router(),
        "library" => mod_library::router(),
        "boarding" => mod_boarding::router(),
        "website" => mod_website::router(),
        "blog" => mod_website::blog_router(),
        "pddikti" => mod_pddikti::router(),
        "repository" => mod_repository::router(),
        "journal" => mod_journal::router(),
        "qa" => mod_qa::spmi_router(),
        "lppm" => mod_qa::lppm_router(),
        "higher_ed" => mod_higher_ed::router(),
        _ => return None,
    })
}

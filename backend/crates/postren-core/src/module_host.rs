//! Supervisor sidecar modul: menjalankan binary modul, mem-proxy rute, dan
//! menyediakan daftar binary yang terpasang.

use std::net::Ipv4Addr;
use std::time::Duration;

use axum::{
    Router,
    body::Body,
    extract::{Extension, OriginalUri, Request, State},
    http::{Method, StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::any,
};
use postren_shared::{MODULE_ROUTES, MODULE_SERVICES, service_binary_name, service_port_offset};

use crate::{
    config::{AppConfig, ModulesMode},
    idempotency::idempotency_guard,
    middleware::{AuthContext, RouteAudience, module_guard},
    state::AppState,
};

/// Anak proses sidecar. Dibuang saat server berhenti (`kill_on_drop`).
pub struct Sidecars {
    children: Vec<tokio::process::Child>,
}

impl Sidecars {
    pub fn empty() -> Self {
        Self {
            children: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }
}

/// Jalankan binary modul yang sudah ada di `POSTREN_MODULES_DIR`.
///
/// Hanya layanan yang ditempatkan di mesin ini yang dijalankan; layanan milik
/// node lain dilewati karena prosesnya hidup di server tersebut. Binary yang
/// belum diunduh juga dilewati; permintaannya dijawab 503 oleh proxy sampai
/// admin memasang binary dan me-restart layanan.
pub async fn start_sidecars(config: &AppConfig, targets: &ModuleTargets) -> Sidecars {
    if config.modules_mode == ModulesMode::Embedded {
        return Sidecars::empty();
    }

    let mut children = Vec::new();
    let mut pending = Vec::new();
    for (index, service) in MODULE_SERVICES.iter().enumerate() {
        if !targets.is_local(service) {
            continue;
        }
        let binary = config.modules_dir.join(service_binary_name(service));
        if !binary.is_file() {
            continue;
        }
        let port = config.module_port_base + index as u16;
        match tokio::process::Command::new(&binary)
            .env("APP_HOST", "127.0.0.1")
            .env("APP_PORT", port.to_string())
            .env("DATABASE_MAX_CONNECTIONS", "4")
            .kill_on_drop(true)
            .spawn()
        {
            Ok(child) => {
                tracing::info!(%service, port, "Modul sidecar dijalankan");
                pending.push((children.len(), port, *service));
                children.push(child);
            }
            Err(err) => {
                tracing::error!(%service, error = %err, "Gagal menjalankan modul sidecar");
            }
        }
    }

    wait_ready(&mut children, &pending).await;
    Sidecars { children }
}

async fn wait_ready(children: &mut [tokio::process::Child], pending: &[(usize, u16, &str)]) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let mut ready = vec![false; pending.len()];
    loop {
        for (slot, (index, port, service)) in pending.iter().enumerate() {
            if ready[slot] {
                continue;
            }
            if children[*index].try_wait().ok().flatten().is_some() {
                tracing::error!(%service, "Modul sidecar berhenti saat start");
                ready[slot] = true;
                continue;
            }
            if tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, *port))
                .await
                .is_ok()
            {
                ready[slot] = true;
            }
        }
        if ready.iter().all(|flag| *flag) || tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    for (slot, (_, port, service)) in pending.iter().enumerate() {
        if !ready[slot] {
            tracing::error!(%service, port, "Modul sidecar tidak siap dalam 20 detik");
        }
    }
}

#[derive(Clone)]
struct ProxyTarget {
    base: String,
    client: reqwest::Client,
}

/// Alamat proses modul per layanan.
///
/// Pemasangan hari ini semua lokal (`127.0.0.1:8100+`), dengan pengecualian
/// `POSTREN_MODULE_NODES` (`layanan=base_url`) untuk modul yang sudah berada di
/// server lain. Saat modul bridge menangani penyiapan server (SSH key) dan
/// registry node, sumbernya diganti pembacaan registry ke struct yang sama;
/// router proxy, guard, dan binary modul tidak perlu berubah karena bridge
/// memakai path `/api/v1/...` yang identik.
#[derive(Clone, Default)]
pub struct ModuleTargets {
    bases: std::collections::HashMap<&'static str, String>,
    local: Vec<&'static str>,
}

impl ModuleTargets {
    /// Baca penempatan dari tabel (diubah admin global di dashboard) lalu
    /// susun basis URL tiap layanan; tanpa baris = proses lokal.
    pub async fn load(config: &AppConfig, pool: &sqlx::PgPool) -> Self {
        let placements = crate::module_placement::load_placements(pool).await;
        Self::resolve(config, &placements)
    }

    pub fn resolve(
        config: &AppConfig,
        placements: &std::collections::HashMap<String, String>,
    ) -> Self {
        let mut bases = std::collections::HashMap::new();
        let mut local = Vec::new();
        for service in MODULE_SERVICES {
            match crate::module_placement::effective_base(config, placements, service) {
                Some(base) => {
                    bases.insert(*service, base);
                }
                None => {
                    if let Some(offset) = service_port_offset(service) {
                        bases.insert(
                            *service,
                            format!("http://127.0.0.1:{}", config.module_port_base + offset),
                        );
                        local.push(*service);
                    }
                }
            }
        }
        Self { bases, local }
    }

    pub fn base_for(&self, service: &str) -> Option<&str> {
        self.bases.get(service).map(String::as_str)
    }

    /// Binary modul ini dijalankan oleh proses inti (bukan node lain).
    pub fn is_local(&self, service: &str) -> bool {
        self.local.contains(&service)
    }
}

fn proxy_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_default()
}

fn target_for(targets: &ModuleTargets, service: &str, client: &reqwest::Client) -> ProxyTarget {
    ProxyTarget {
        base: targets.base_for(service).unwrap_or_default().to_string(),
        client: client.clone(),
    }
}

/// Rute modul ber-guard untuk mode sidecar.
pub fn proxy_routes(state: &AppState, targets: &ModuleTargets) -> Router<AppState> {
    let client = proxy_client();
    let mut router = Router::<AppState>::new();
    for route in MODULE_ROUTES.iter() {
        let Some(code) = route.guard else {
            continue;
        };
        let sub = Router::<AppState>::new()
            .route("/", any(proxy))
            .route("/{*rest}", any(proxy))
            .layer(Extension(target_for(targets, route.service, &client)));
        let sub = sub.layer(from_fn_with_state(
            state.clone(),
            move |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(State(s), auth, RouteAudience::Staff, code, req, next)
            },
        ));
        let sub = if route.idempotent {
            sub.layer(from_fn_with_state(state.clone(), idempotency_guard))
        } else {
            sub
        };
        router = router.nest(&format!("/{}", route.prefix), sub);
    }
    router
}

/// Rute publik modul, dipasang di dalam nest `/public` inti.
pub fn public_proxy_routes(targets: &ModuleTargets) -> Router<AppState> {
    let client = proxy_client();
    let mut router = Router::<AppState>::new();
    for route in MODULE_ROUTES.iter().filter(|route| route.guard.is_none()) {
        let sub = Router::<AppState>::new()
            .route("/", any(proxy))
            .route("/{*rest}", any(proxy))
            .layer(Extension(target_for(targets, route.service, &client)));
        router = router.nest(&format!("/{}", route.prefix), sub);
    }
    router
}

const SKIP_REQUEST_HEADERS: [&str; 5] = [
    "host",
    "content-length",
    "connection",
    "transfer-encoding",
    "keep-alive",
];

async fn proxy(
    Extension(target): Extension<ProxyTarget>,
    OriginalUri(uri): OriginalUri,
    req: Request,
) -> Response {
    if target.base.is_empty() {
        return unavailable(
            "MODULE_NODE_UNKNOWN",
            "Modul belum ditempatkan pada node mana pun.",
        );
    }
    let path_and_query = uri
        .path_and_query()
        .map(|value| value.as_str())
        .unwrap_or("/");
    let mut outbound = target.client.request(
        req.method().clone(),
        format!("{}{path_and_query}", target.base),
    );
    for (name, value) in req.headers() {
        if SKIP_REQUEST_HEADERS.contains(&name.as_str()) {
            continue;
        }
        outbound = outbound.header(name, value);
    }

    let method = req.method().clone();
    let body = req.into_body();
    let outbound = if matches!(method, Method::GET | Method::HEAD) {
        outbound
    } else {
        outbound.body(reqwest::Body::wrap_stream(body.into_data_stream()))
    };
    let upstream = match outbound.send().await {
        Ok(response) => response,
        Err(err) => {
            tracing::error!(error = %err, target = %target.base, "Modul sidecar tidak dapat dihubungi");
            return unavailable(
                "MODULE_SIDECAR_DOWN",
                "Binary modul belum terpasang atau layanan modul sedang mati.",
            );
        }
    };

    let mut response = Response::builder().status(upstream.status());
    for (name, value) in upstream.headers() {
        if matches!(
            name.as_str(),
            "connection" | "transfer-encoding" | "keep-alive" | "upgrade"
        ) {
            continue;
        }
        response = response.header(name, value);
    }
    response
        .body(Body::from_stream(upstream.bytes_stream()))
        .unwrap_or_else(|_| unavailable("MODULE_PROXY_FAILED", "Respons modul tidak valid."))
}

fn unavailable(code: &'static str, message: &'static str) -> Response {
    let body = serde_json::json!({
        "error": {
            "code": code,
            "message": message,
            "field_errors": [],
            "trace_id": format!("req_{}", uuid::Uuid::now_v7().simple()),
        }
    });
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

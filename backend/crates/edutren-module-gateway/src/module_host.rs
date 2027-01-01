//! Module sidecar supervisor: runs module binaries, proxies routes, and
//! provides the list of installed binaries.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    extract::{OriginalUri, Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use edutren_shared::{service_binary_name, service_port_offset};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};

pub use crate::module_runtime::{ModuleRuntime, ModuleTargets, RuntimeRoute, load_runtime};

use crate::{
    config::{AppConfig, ModulesMode},
    middleware::{AccessToken, AuthContext, JwtClaims, RouteAudience},
    runner::{ProcessRunner, Runner, RunnerStatus, UnitSpec},
    state::AppState,
};

/// Sidecar child process. Dropped when the server stops (`kill_on_drop`).
pub struct Sidecars {
    runner: Arc<ProcessRunner>,
    specs: Vec<UnitSpec>,
}

impl Sidecars {
    pub fn empty() -> Self {
        Self {
            runner: Arc::new(ProcessRunner::default()),
            specs: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// Process supervision status for this service, when its unit is local.
    pub fn status(&self, service: &str) -> Option<RunnerStatus> {
        let spec = self
            .specs
            .iter()
            .find(|spec| spec.services.iter().any(|item| item == service))?;
        self.runner.known_status(&spec.unit)
    }
}

/// Internal Ed25519 identity key pair (hex): PKCS#8 for the gateway, raw 32 bytes
/// for modules. Modules only receive the public key through the environment.
pub fn generate_identity() -> Result<(String, String), String> {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| "gagal membuat kunci identitas modul".to_string())?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| "kunci identitas modul tidak valid".to_string())?;
    use ring::signature::KeyPair as _;
    Ok((
        hex::encode(pkcs8.as_ref()),
        hex::encode(keypair.public_key().as_ref()),
    ))
}

/// Gateway identity assertion for one request forwarded to a module.
/// Valid for 60 seconds; the module verifies it with the public key (without `JWT_*`).
pub fn sign_internal_token(config: &AppConfig, auth: &AuthContext) -> Option<String> {
    let der = hex::decode(config.module_identity_private_key.as_deref()?).ok()?;
    let now = chrono::Utc::now().timestamp();
    let claims = JwtClaims {
        sub: auth.user_id,
        ctx_type: auth.ctx_type,
        ctx_id: auth.ctx_id,
        foundation_id: auth.foundation_id,
        institution_id: auth.institution_id,
        role_code: auth.role_code.clone(),
        is_superadmin: auth.is_superadmin,
        token_version: auth.token_version,
        permissions: None,
        exp: (now + 60) as usize,
        iat: now as usize,
    };
    encode(
        &Header::new(Algorithm::EdDSA),
        &AccessToken {
            claims,
            acting: edutren_core::impersonation::current(),
        },
        &EncodingKey::from_ed_der(&der),
    )
    .ok()
}

/// Minimum environment for module processes. The gateway JWT secrets are never
/// passed on; `EDUTREN_NO_DOTENV` stops the module from loading another `.env`.
fn sidecar_env(
    config: &AppConfig,
    port: u16,
    socket: Option<&std::path::Path>,
    include_database: bool,
    service: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut env = vec![
        ("APP_HOST".to_string(), "127.0.0.1".to_string()),
        ("APP_PORT".to_string(), port.to_string()),
        ("APP_ENV".to_string(), config.env.clone()),
        ("EDUTREN_NO_DOTENV".to_string(), "1".to_string()),
    ];
    // Tier 2 / api_only modules receive no DB credentials.
    if include_database {
        // F3.05: with the master secret, the module only receives the `edutren_mod_<module>` role.
        let url = match config.module_db_secret.as_deref() {
            Some(secret) => {
                crate::module_db::module_database_url(&config.database_url, service, secret)?
            }
            None => config.database_url.clone(),
        };
        env.push(("DATABASE_URL".to_string(), url));
        env.push(("DATABASE_MAX_CONNECTIONS".to_string(), "4".to_string()));
    }
    if let Some(public_key) = config.module_identity_public_key.as_deref() {
        env.push((
            "MODULE_IDENTITY_PUBLIC_KEY".to_string(),
            public_key.to_string(),
        ));
    }
    if let Some(path) = socket {
        env.push((
            "EDUTREN_MODULE_SOCKET".to_string(),
            path.display().to_string(),
        ));
        #[cfg(unix)]
        env.push((
            "EDUTREN_ALLOWED_PEER_UID".to_string(),
            gateway_uid().to_string(),
        ));
    }
    if crate::secret_box::SEALING_SERVICES.contains(&service) {
        env.push((
            crate::secret_box::KEY_ENV.to_string(),
            crate::secret_box::module_key(config, service),
        ));
    }
    // Only the invoicing process verifies payment provider callbacks.
    let gateway_keys: &[&str] = if service == "mod-invoicing" {
        &[
            "EDUTREN_PAYMENT_GATEWAY_PROVIDER",
            "EDUTREN_PAYMENT_GATEWAY_SECRET",
        ]
    } else {
        &[]
    };
    for key in ["RUST_LOG", "PUBLIC_APP_URL", "LOCAL_STORAGE_DIR"]
        .iter()
        .chain(gateway_keys)
    {
        if let Ok(value) = std::env::var(key) {
            env.push((key.to_string(), value));
        }
    }
    Ok(env)
}

/// Run module binaries already present in `EDUTREN_MODULES_DIR`.
///
/// Only services with the `PROCESS` runner are run here; `REMOTE`
/// services live on another node, `CONTAINER` ones are run by `edutren-agent`,
/// and `EMBEDDED` ones run in the core process. Binaries not downloaded yet are skipped;
/// their requests get a 503 from the proxy until the admin installs the binary.
pub async fn start_sidecars(state: &AppState, runtime: &ModuleRuntime) -> Sidecars {
    let config = &state.config;
    if config.modules_mode == ModulesMode::Embedded {
        return Sidecars::empty();
    }
    let agent = crate::agent::AgentClient::from_config(config);
    if agent.is_some() && config.module_socket_dir.is_none() {
        // A systemd unit does not receive APP_PORT from the gateway; without a Unix socket
        // the module would use its default port and the gateway proxy would not find it.
        tracing::warn!(
            "EDUTREN_AGENT_SOCKET diisi tetapi EDUTREN_MODULE_SOCKET_DIR kosong; \
             modul systemd tidak akan dapat dihubungi"
        );
    }
    let mut specs = Vec::new();
    for service in &runtime.services {
        if !runtime.targets.is_local(service) {
            continue;
        }
        if let Some(spec) = spawn_service(state, runtime, service, agent.as_ref()).await {
            specs.push(spec);
        }
    }
    wait_ready(&state.runners, &specs).await;
    Sidecars {
        runner: state.runners.clone(),
        specs,
    }
}

/// Start one service added at runtime. Without a
/// local binary/agent, the service is left as `503 MODULE_SIDECAR_DOWN` by the proxy.
pub async fn start_runtime_service(
    state: &AppState,
    runtime: &ModuleRuntime,
    service: &str,
) -> bool {
    if state.config.modules_mode != ModulesMode::Sidecar || !runtime.targets.is_local(service) {
        return false;
    }
    let agent = crate::agent::AgentClient::from_config(&state.config);
    spawn_service(state, runtime, service, agent.as_ref())
        .await
        .is_some()
}

/// Stop the local process of a service uninstalled at runtime.
pub async fn stop_runtime_service(state: &AppState, runtime: &ModuleRuntime, service: &str) {
    if !runtime.targets.is_local(service) {
        return;
    }
    let spec = UnitSpec {
        unit: format!("edutren-module@{service}"),
        services: vec![service.to_string()],
        program: state.config.modules_dir.join(service_binary_name(service)),
        args: Vec::new(),
        env: Vec::new(),
        current_dir: Some(state.config.modules_dir.clone()),
        socket: module_socket(&state.config, service),
        port: runtime.ports.get(service).copied().unwrap_or(0),
    };
    if let Err(err) = state.runners.stop(&spec).await {
        tracing::warn!(%service, error = %err, "Gagal menghentikan sidecar modul");
    }
}

async fn spawn_service(
    state: &AppState,
    runtime: &ModuleRuntime,
    service: &str,
    agent: Option<&crate::agent::AgentClient>,
) -> Option<UnitSpec> {
    let config = &state.config;
    let binary = config.modules_dir.join(service_binary_name(service));
    // With the agent, binaries live in `/usr/lib/edutren/modules` and the systemd
    // unit runs them; whether a local file exists is irrelevant.
    if agent.is_none() && !binary.is_file() {
        return None;
    }
    let port = runtime
        .ports
        .get(service)
        .copied()
        .or_else(|| service_port_offset(service).map(|offset| config.module_port_base + offset))
        .unwrap_or(config.module_port_base);
    let socket = module_socket(config, service);
    #[cfg(unix)]
    if let Some(path) = socket.as_deref() {
        spawn_bridge(port, path.to_path_buf());
    }
    let spec = UnitSpec {
        unit: format!("edutren-module@{service}"),
        services: vec![service.to_string()],
        program: binary,
        args: Vec::new(),
        env: match sidecar_env(
            config,
            port,
            socket.as_deref(),
            !runtime.no_database_services.contains(service),
            service,
        ) {
            Ok(env) => env,
            Err(err) => {
                tracing::error!(service, error = %err, "modul tidak dijalankan: kredensial DB modul tidak valid");
                return None;
            }
        },
        current_dir: Some(config.modules_dir.clone()),
        socket: socket.clone(),
        port,
    };
    // The systemd unit supervises restarts and the cgroup; the gateway
    // is no longer the parent of module processes when the agent is available.
    if let Some(agent) = agent {
        match agent
            .call("START", crate::agent::module_of(service), None)
            .await
        {
            Ok(_) => {
                tracing::info!(%service, port, "Unit systemd modul dinyalakan");
                return Some(spec);
            }
            Err(err) => {
                tracing::error!(%service, error = %err, "Gagal menyalakan unit systemd modul");
                return None;
            }
        }
    }
    match state.runners.start(&spec).await {
        Ok(()) => {
            tracing::info!(%service, port, "Modul sidecar dijalankan");
            Some(spec)
        }
        Err(err) => {
            tracing::error!(%service, error = %err, "Gagal menjalankan modul sidecar");
            None
        }
    }
}

/// Module Unix socket when production mode enables it. The directory is created by
/// the gateway; a failure to create it falls back to loopback TCP and is logged.
fn module_socket(config: &AppConfig, service: &str) -> Option<std::path::PathBuf> {
    let dir = config.module_socket_dir.as_ref()?;
    if let Err(err) = std::fs::create_dir_all(dir) {
        tracing::error!(error = %err, dir = %dir.display(), "Gagal membuat direktori soket modul; memakai TCP loopback");
        return None;
    }
    Some(dir.join(format!("{service}.sock")))
}

#[cfg(unix)]
fn gateway_uid() -> u32 {
    // The gateway and sidecars run as the same user; only that process
    // may connect to module sockets.
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn spawn_bridge(port: u16, socket: std::path::PathBuf) {
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => listener,
            Err(err) => {
                tracing::error!(error = %err, port, "Gagal membuka jembatan TCPâ†’soket modul");
                return;
            }
        };
        loop {
            let Ok((mut tcp, _)) = listener.accept().await else {
                continue;
            };
            let socket = socket.clone();
            tokio::spawn(async move {
                match tokio::net::UnixStream::connect(&socket).await {
                    Ok(mut unix) => {
                        let _ = tokio::io::copy_bidirectional(&mut tcp, &mut unix).await;
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, socket = %socket.display(), "Soket modul belum siap");
                    }
                }
            });
        }
    });
}

async fn wait_ready(runner: &ProcessRunner, specs: &[UnitSpec]) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let mut ready = vec![false; specs.len()];
    loop {
        for (slot, spec) in specs.iter().enumerate() {
            if ready[slot] {
                continue;
            }
            if runner.status(spec).await == RunnerStatus::Failed {
                tracing::error!(service = %spec.services.join(","), "Modul sidecar berhenti saat start");
                ready[slot] = true;
                continue;
            }
            let reachable = match spec.socket.as_deref() {
                #[cfg(unix)]
                Some(path) => tokio::net::UnixStream::connect(path).await.is_ok(),
                _ => tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, spec.port))
                    .await
                    .is_ok(),
            };
            if reachable {
                ready[slot] = true;
            }
        }
        if ready.iter().all(|flag| *flag) || tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    for (slot, spec) in specs.iter().enumerate() {
        if !ready[slot] {
            tracing::error!(
                service = %spec.services.join(","),
                port = spec.port,
                "Modul sidecar tidak siap dalam 20 detik"
            );
        }
    }
}

fn proxy_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_default()
}

/// Guarded module route dispatcher (sidecar mode): the prefix is looked up in the runtime
/// table read from the manifests, so new package modules are served immediately
/// and uninstalled ones return 404 immediately without a gateway restart.
/// `/portal/{prefix}` goes to the same service and also admits guardians and students, who
/// reach only their own data there. Package modules have no portal routes.
pub async fn module_fallback(
    State(state): State<AppState>,
    auth: AuthContext,
    OriginalUri(uri): OriginalUri,
    req: Request,
) -> Response {
    let path = uri.path();
    let Some(rest) = path.strip_prefix("/api/v1/") else {
        return not_found();
    };
    let (audience, rest) = match rest.strip_prefix("portal/") {
        Some(own) => (RouteAudience::Portal, own),
        None => (RouteAudience::Staff, rest),
    };
    let staff = matches!(audience, RouteAudience::Staff);
    let prefix = rest.split('/').next().unwrap_or_default();
    let runtime = match state.runtime().await {
        Ok(runtime) => runtime,
        Err(err) => return err.into_response(),
    };
    let Some(route) = runtime.route(prefix, false) else {
        return not_found();
    };
    let Some(guard) = route.guard.clone() else {
        return not_found();
    };
    if !staff && edutren_shared::ModuleCode::parse(&guard).is_none() {
        return not_found();
    }
    if let Err(err) = crate::middleware::authorize_module(&state, &auth, audience, &guard).await {
        return err.into_response();
    }
    if staff
        && let Err(err) = crate::foundation_policy::authorize(&auth, &guard, req.method(), path)
    {
        return err.into_response();
    }
    // Facet routes (parent features split into their own modules) also need the facet
    // to be active, the same as `module_guard` in embedded mode.
    if let Some(facet) = edutren_shared::ModuleCode::parse(&guard)
        .and_then(|host| edutren_shared::facets::facet_for_path(host, path))
        && let Err(err) =
            crate::middleware::authorize_module(&state, &auth, audience, facet.as_str())
                .await
                .and_then(|()| {
                    if staff {
                        crate::foundation_policy::authorize(
                            &auth,
                            facet.as_str(),
                            req.method(),
                            path,
                        )
                    } else {
                        Ok(())
                    }
                })
    {
        return err.into_response();
    }
    let mut req = req;
    req.extensions_mut().insert(auth.clone());
    let service = route.service.clone();
    // Portal routes take no `Idempotency-Key`, the same as in embedded mode.
    let idempotent = staff && route.idempotent;

    let next_state = state.clone();
    let next_runtime = runtime.clone();
    let next_auth = auth.clone();
    let next_service = service.clone();
    let next = move |req: Request| {
        let state = next_state.clone();
        let runtime = next_runtime.clone();
        let auth = next_auth.clone();
        let service = next_service.clone();
        async move {
            if idempotent {
                match crate::idempotency::idempotency_with(&state, &auth, req, |req| {
                    let state = state.clone();
                    let runtime = runtime.clone();
                    let service = service.clone();
                    async move { proxy_to(&state, &runtime, &service, req).await }
                })
                .await
                {
                    Ok(response) => response,
                    Err(err) => err.into_response(),
                }
            } else {
                proxy_to(&state, &runtime, &service, req).await
            }
        }
    };
    crate::write_audit::audit_write_with(&state, &auth, &guard, req, next).await
}

/// Public module route dispatcher inside the `/api/v1/public` nest.
pub async fn public_fallback(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    req: Request,
) -> Response {
    let path = uri.path();
    let Some(rest) = path.strip_prefix("/api/v1/public/") else {
        return not_found();
    };
    let prefix = rest.split('/').next().unwrap_or_default();
    let runtime = match state.runtime().await {
        Ok(runtime) => runtime,
        Err(err) => return err.into_response(),
    };
    let Some(route) = runtime.route(prefix, true) else {
        return not_found();
    };
    let service = route.service.clone();
    proxy_to(&state, &runtime, &service, req).await
}

fn not_found() -> Response {
    let body = serde_json::json!({
        "error": {
            "code": "ROUTE_NOT_FOUND",
            "message": "Rute tidak ditemukan.",
            "field_errors": [],
            "trace_id": format!("req_{}", uuid::Uuid::now_v7().simple()),
        }
    });
    (
        StatusCode::NOT_FOUND,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

const SKIP_REQUEST_HEADERS: [&str; 5] = [
    "host",
    "content-length",
    "connection",
    "transfer-encoding",
    "keep-alive",
];

async fn proxy_to(
    state: &AppState,
    runtime: &ModuleRuntime,
    service: &str,
    req: Request,
) -> Response {
    let Some(base) = runtime.targets.base_for(service) else {
        return unavailable(
            "MODULE_NODE_UNKNOWN",
            "Modul belum ditempatkan pada node mana pun.",
        );
    };
    let base = base.to_string();
    let client = proxy_client();
    // The user is already verified by the guard; the module receives a gateway-signed
    // identity assertion, not the access token or the JWT secret.
    let internal = req
        .extensions()
        .get::<AuthContext>()
        .and_then(|auth| sign_internal_token(&state.config, auth));
    let path_and_query = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|original| original.0.path_and_query().map(|value| value.as_str()))
        .unwrap_or_else(|| req.uri().path_and_query().map(|value| value.as_str()))
        .unwrap_or("/");
    let mut outbound = client.request(req.method().clone(), format!("{base}{path_and_query}"));
    for (name, value) in req.headers() {
        if SKIP_REQUEST_HEADERS.contains(&name.as_str()) {
            continue;
        }
        if internal.is_some() && name == header::AUTHORIZATION {
            continue;
        }
        outbound = outbound.header(name, value);
    }
    if let Some(token) = internal {
        outbound = outbound.header(header::AUTHORIZATION, format!("Bearer {token}"));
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
            tracing::error!(error = %err, target = %base, "Modul sidecar tidak dapat dihubungi");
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jsonwebtoken::{DecodingKey, Validation, decode};
    use uuid::Uuid;

    use super::*;
    use crate::module_runtime::Placement;
    use crate::runner::RunnerKind;
    use crate::{
        config::{AppConfig, AppMode},
        middleware::{AuthContext, ClientPlatform, JwtClaims},
    };

    fn config(public_key: Option<String>) -> AppConfig {
        AppConfig {
            host: "127.0.0.1".to_string(),
            port: 0,
            env: "test".to_string(),
            mode: AppMode::Api,
            database_url: "postgres://uji".to_string(),
            migration_database_url: None,
            database_max_connections: 1,
            revalidate_sessions: false,
            jwt_access_secret: "rahasia_gateway_jangan_diteruskan".to_string(),
            jwt_refresh_secret: "rahasia_refresh_jangan_diteruskan".to_string(),
            module_identity_private_key: None,
            module_identity_public_key: public_key,
            jwt_access_ttl_secs: 900,
            jwt_refresh_ttl_days: 30,
            cors_allowed_origins: Vec::new(),
            trusted_proxies: Vec::new(),
            modules_mode: ModulesMode::Sidecar,
            modules_dir: PathBuf::from("."),
            private_storage_dir: std::env::temp_dir(),
            archive_signing_key: None,
            archive_public_key: None,
            module_port_base: 8100,
            module_socket_dir: None,
            module_artifact_base: None,
            module_artifact_public_key: None,
            module_artifact_keys: None,
            module_artifact_revoked_keys: None,
            module_db_secret: None,
            module_nodes: Default::default(),
            agent_socket: None,
            module_package_version: None,
            smtp_host: None,
            smtp_port: 587,
            smtp_username: None,
            smtp_password: None,
            smtp_from: "Edutren <no-reply@uji.local>".to_string(),
            push_url: String::new(),
            expo_access_token: None,
            scheduler_interval_secs: 30,
            scheduler_lease_secs: 300,
            proxy_secret: None,
            sso_issuer: "http://localhost:5173".to_string(),
            sso_signing_key: None,
            sso_key_id: None,
            sso_google_client_id: None,
            sso_google_client_secret: None,
            sso_microsoft_client_id: None,
            sso_microsoft_client_secret: None,
            sso_microsoft_tenant: "common".to_string(),
            sso_edutren_client_id: None,
            sso_edutren_client_secret: None,
            sso_upstream_base_url: None,
            google_api_base_url: None,
            module_secret_key: None,
            license_public_key: None,
            license_issuer: None,
            license_activate_url: None,
            license_installation_id: None,
            public_app_url: None,
            license_dashboard_url: None,
            update: Default::default(),
        }
    }

    fn auth() -> AuthContext {
        AuthContext {
            user_id: Uuid::now_v7(),
            ctx_type: None,
            ctx_id: None,
            foundation_id: None,
            institution_id: Some(Uuid::now_v7()),
            role_code: Some("INSTITUTION_ADMIN".to_string()),
            permissions: None,
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        }
    }

    #[test]
    fn runner_berpindah_tanpa_ubah_kode_atau_data() {
        let cfg = config(None);
        let service = "mod-academic";
        let lokal = ModuleTargets::resolve(&cfg, &std::collections::HashMap::new());
        assert_eq!(lokal.kind_for(service), Some(RunnerKind::Process));
        assert!(lokal.is_local(service));
        let base_lokal = lokal.base_for(service).expect("port lokal").to_string();
        assert!(base_lokal.starts_with("http://127.0.0.1:"));

        let mut placements = std::collections::HashMap::new();
        placements.insert(
            service.to_string(),
            Placement {
                runner: RunnerKind::Remote,
                base_url: Some("https://node-2.contoh.id".to_string()),
                unit: None,
                status: RunnerStatus::Unknown,
            },
        );
        let remote = ModuleTargets::resolve(&cfg, &placements);
        assert_eq!(remote.kind_for(service), Some(RunnerKind::Remote));
        assert!(!remote.is_local(service));
        assert_eq!(remote.base_for(service), Some("https://node-2.contoh.id"));

        placements.insert(
            service.to_string(),
            Placement {
                runner: RunnerKind::Container,
                base_url: None,
                unit: Some("edutren-module@keuangan".to_string()),
                status: RunnerStatus::Unknown,
            },
        );
        let container = ModuleTargets::resolve(&cfg, &placements);
        assert_eq!(container.kind_for(service), Some(RunnerKind::Container));
        assert!(!container.is_local(service));
        assert_eq!(container.base_for(service), Some(base_lokal.as_str()));

        // Manifests with container isolation are never run as local processes,
        // including when there is no placement row yet.
        let mut wajib_container = ModuleTargets::resolve(&cfg, &std::collections::HashMap::new());
        assert!(wajib_container.is_local(service));
        wajib_container.require_container(service, 8100);
        assert_eq!(
            wajib_container.kind_for(service),
            Some(RunnerKind::Container)
        );
        assert!(!wajib_container.is_local(service));
    }

    #[test]
    fn environment_modul_tanpa_rahasia_jwt() {
        let (private_key, public_key) = generate_identity().expect("kunci identitas");
        let mut cfg = config(Some(public_key.clone()));
        cfg.module_identity_private_key = Some(private_key);
        let env = sidecar_env(&cfg, 8100, None, true, "academic").expect("env");
        assert!(
            !env.iter().any(|(key, _)| key.starts_with("JWT_")),
            "modul tidak boleh mewarisi rahasia JWT gateway"
        );
        assert!(!env.iter().any(|(key, _)| key == crate::secret_box::KEY_ENV));
        let sealing = sidecar_env(&cfg, 8100, None, true, "mod-google-workspace").expect("env");
        assert!(sealing.iter().any(|(key, value)| {
            key == crate::secret_box::KEY_ENV && !value.contains(&cfg.jwt_access_secret)
        }));
        assert!(env.iter().any(|(key, _)| key == "DATABASE_URL"));
        let api_only = sidecar_env(&cfg, 8100, None, false, "academic").expect("env");
        assert!(!api_only.iter().any(|(key, _)| key == "DATABASE_URL"));
        assert!(
            !api_only
                .iter()
                .any(|(key, _)| key == "DATABASE_MAX_CONNECTIONS")
        );
        assert!(
            env.iter().any(|(key, value)| {
                key == "MODULE_IDENTITY_PUBLIC_KEY" && value == &public_key
            })
        );
    }

    #[test]
    fn pernyataan_identitas_diverifikasi_kunci_publik() {
        let (private_key, public_key) = generate_identity().expect("kunci identitas");
        let mut cfg = config(Some(public_key.clone()));
        cfg.module_identity_private_key = Some(private_key);
        let source = auth();
        let token = sign_internal_token(&cfg, &source).expect("token identitas");
        let der = hex::decode(public_key).expect("public key hex");
        let decoded = decode::<JwtClaims>(
            &token,
            &DecodingKey::from_ed_der(&der),
            &Validation::new(Algorithm::EdDSA),
        )
        .expect("token diverifikasi modul");
        assert_eq!(decoded.claims.sub, source.user_id);
        assert_eq!(decoded.claims.institution_id, source.institution_id);
    }
}

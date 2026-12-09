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
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use postren_shared::{MODULE_ROUTES, MODULE_SERVICES, service_binary_name, service_port_offset};

use crate::{
    config::{AppConfig, ModulesMode},
    idempotency::idempotency_guard,
    middleware::{AuthContext, JwtClaims, RouteAudience, module_guard},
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

/// Pasangan kunci identitas internal Ed25519 (hex): PKCS#8 untuk gateway, 32 byte
/// mentah untuk modul. Modul hanya menerima kunci publik lewat environment.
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

/// Pernyataan identitas gateway untuk satu request yang diteruskan ke modul.
/// Berlaku 60 detik; modul memverifikasinya dengan kunci publik (tanpa `JWT_*`).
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
        exp: (now + 60) as usize,
        iat: now as usize,
    };
    encode(
        &Header::new(Algorithm::EdDSA),
        &claims,
        &EncodingKey::from_ed_der(&der),
    )
    .ok()
}

/// Environment minimum untuk proses modul (T-290). Rahasia JWT gateway tidak
/// pernah diteruskan; `POSTREN_NO_DOTENV` mencegah modul memuat `.env` lain.
fn sidecar_env(
    config: &AppConfig,
    port: u16,
    socket: Option<&std::path::Path>,
) -> Vec<(String, String)> {
    let mut env = vec![
        ("APP_HOST".to_string(), "127.0.0.1".to_string()),
        ("APP_PORT".to_string(), port.to_string()),
        ("APP_ENV".to_string(), config.env.clone()),
        ("DATABASE_URL".to_string(), config.database_url.clone()),
        ("DATABASE_MAX_CONNECTIONS".to_string(), "4".to_string()),
        ("POSTREN_NO_DOTENV".to_string(), "1".to_string()),
    ];
    if let Some(public_key) = config.module_identity_public_key.as_deref() {
        env.push((
            "MODULE_IDENTITY_PUBLIC_KEY".to_string(),
            public_key.to_string(),
        ));
    }
    if let Some(path) = socket {
        env.push((
            "POSTREN_MODULE_SOCKET".to_string(),
            path.display().to_string(),
        ));
        #[cfg(unix)]
        env.push((
            "POSTREN_ALLOWED_PEER_UID".to_string(),
            gateway_uid().to_string(),
        ));
    }
    for key in ["RUST_LOG", "PUBLIC_APP_URL", "LOCAL_STORAGE_DIR"] {
        if let Ok(value) = std::env::var(key) {
            env.push((key.to_string(), value));
        }
    }
    env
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
        let socket = module_socket(config, service);
        #[cfg(unix)]
        if let Some(path) = socket.as_deref() {
            spawn_bridge(port, path.to_path_buf());
        }
        let mut command = tokio::process::Command::new(&binary);
        command
            .env_clear()
            .envs(sidecar_env(config, port, socket.as_deref()))
            .current_dir(&config.modules_dir)
            .kill_on_drop(true);
        match command.spawn() {
            Ok(child) => {
                tracing::info!(%service, port, "Modul sidecar dijalankan");
                pending.push((children.len(), port, *service, socket));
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

/// Soket Unix modul bila mode produksi mengaktifkannya. Direktori dibuat oleh
/// gateway; kegagalan membuat direktori jatuh ke TCP loopback dan dicatat.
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
    // Gateway dan sidecar berjalan sebagai pengguna yang sama; hanya proses itu
    // yang boleh menghubungi soket modul (T-290).
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn spawn_bridge(port: u16, socket: std::path::PathBuf) {
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => listener,
            Err(err) => {
                tracing::error!(error = %err, port, "Gagal membuka jembatan TCP→soket modul");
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

async fn wait_ready(
    children: &mut [tokio::process::Child],
    pending: &[(usize, u16, &str, Option<std::path::PathBuf>)],
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let mut ready = vec![false; pending.len()];
    loop {
        for (slot, (index, port, service, socket)) in pending.iter().enumerate() {
            if ready[slot] {
                continue;
            }
            if children[*index].try_wait().ok().flatten().is_some() {
                tracing::error!(%service, "Modul sidecar berhenti saat start");
                ready[slot] = true;
                continue;
            }
            let reachable = match socket {
                #[cfg(unix)]
                Some(path) => tokio::net::UnixStream::connect(path).await.is_ok(),
                _ => tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, *port))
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
    for (slot, (_, port, service, _)) in pending.iter().enumerate() {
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
    State(state): State<AppState>,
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
    // Pengguna sudah diverifikasi `module_guard`; modul menerima pernyataan
    // identitas bertanda tangan gateway, bukan token akses atau rahasia JWT.
    let internal = req
        .extensions()
        .get::<AuthContext>()
        .and_then(|auth| sign_internal_token(&state.config, auth));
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jsonwebtoken::{DecodingKey, Validation, decode};
    use postren_shared::RuntimeProfile;
    use uuid::Uuid;

    use super::*;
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
            profile: RuntimeProfile::Lite,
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
            module_port_base: 8100,
            module_socket_dir: None,
            module_artifact_base: None,
            module_nodes: Default::default(),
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
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        }
    }

    #[test]
    fn environment_modul_tanpa_rahasia_jwt() {
        let (private_key, public_key) = generate_identity().expect("kunci identitas");
        let mut cfg = config(Some(public_key.clone()));
        cfg.module_identity_private_key = Some(private_key);
        let env = sidecar_env(&cfg, 8100, None);
        assert!(
            !env.iter().any(|(key, _)| key.starts_with("JWT_")),
            "modul tidak boleh mewarisi rahasia JWT gateway"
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

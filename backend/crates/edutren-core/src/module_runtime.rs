//! Module runtime table the gateway state holds: services, routes, ports, base URLs, and
//! where each service runs (`core_module_placements`). The supervisor, proxy, and placement
//! screens that use it live in `edutren-module-gateway`.

use std::collections::HashMap;

use edutren_shared::{AppError, MODULE_SERVICES, service_port_offset};
use sqlx::Row;

use crate::{
    config::{AppConfig, ModulesMode},
    registry::ModuleRegistry,
    runner::{RunnerKind, RunnerStatus},
};

/// One `core_module_placements` row: the runtime driver of one module service.
#[derive(Debug, Clone)]
pub struct Placement {
    pub runner: RunnerKind,
    /// Only for `REMOTE`; `None` means a process/container on this machine.
    pub base_url: Option<String>,
    pub unit: Option<String>,
    pub status: RunnerStatus,
}

/// Without a row: `PROCESS` in sidecar mode, `EMBEDDED` in embedded mode.
pub fn default_runner(config: &AppConfig) -> RunnerKind {
    match config.modules_mode {
        ModulesMode::Sidecar => RunnerKind::Process,
        ModulesMode::Embedded => RunnerKind::Embedded,
    }
}

/// Effective base URL for a service, used at start and when deciding
/// whether a binary needs to be downloaded. Order: placement row (only `REMOTE`
/// has a URL), then the `EDUTREN_MODULE_NODES` env, then the local process.
pub fn effective_base(
    config: &AppConfig,
    placements: &HashMap<String, Placement>,
    service: &str,
) -> Option<String> {
    match placements.get(service) {
        Some(placement) => placement.base_url.clone(),
        None => config.module_nodes.get(service).cloned(),
    }
}

pub async fn load_placements(pool: &sqlx::PgPool) -> HashMap<String, Placement> {
    match sqlx::query("SELECT service, runner, base_url, unit, status FROM core_module_placements")
        .fetch_all(pool)
        .await
    {
        Ok(rows) => rows
            .into_iter()
            .map(|row| {
                let runner: String = row.get("runner");
                (
                    row.get::<String, _>("service"),
                    Placement {
                        runner: RunnerKind::parse(&runner).unwrap_or(RunnerKind::Remote),
                        base_url: row.get("base_url"),
                        unit: row.get("unit"),
                        status: RunnerStatus::parse(&row.get::<String, _>("status")),
                    },
                )
            })
            .collect(),
        Err(err) => {
            tracing::error!(error = %err, "Gagal membaca penempatan modul; memakai lokal");
            HashMap::new()
        }
    }
}

/// One module route read from a manifest in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRoute {
    pub prefix: String,
    pub guard: Option<String>,
    pub public: bool,
    pub service: String,
    pub idempotent: bool,
}

/// Gateway runtime table: services, routes, ports, and base URLs from the manifests in the
/// catalog + placements, rebuilt without a restart.
#[derive(Clone, Default)]
pub struct ModuleRuntime {
    pub services: Vec<String>,
    pub targets: ModuleTargets,
    pub ports: HashMap<String, u16>,
    pub routes: Vec<RuntimeRoute>,
    /// Services whose modules are `api_only`/tier 2: the gateway must not
    /// inject `DATABASE_URL` into their processes.
    pub no_database_services: std::collections::HashSet<String>,
}

impl ModuleRuntime {
    pub fn route(&self, prefix: &str, public: bool) -> Option<&RuntimeRoute> {
        self.routes
            .iter()
            .find(|route| route.public == public && route.prefix == prefix)
    }

    /// Guarded modules served by a service (placement panel filter).
    pub fn modules_for_service(&self, service: &str) -> Vec<String> {
        let mut modules: Vec<String> = self
            .routes
            .iter()
            .filter(|route| route.service == service)
            .filter_map(|route| route.guard.clone())
            .collect();
        modules.sort();
        modules.dedup();
        modules
    }
}

/// Build the runtime table from the manifest catalog + placements + stored ports.
pub async fn load_runtime(
    pool: &sqlx::PgPool,
    config: &AppConfig,
    modules: &ModuleRegistry,
) -> Result<ModuleRuntime, AppError> {
    let catalog = modules.catalog().await?;
    let mut services: Vec<String> = Vec::new();
    let mut routes: Vec<RuntimeRoute> = Vec::new();
    let mut no_database_services = std::collections::HashSet::new();
    let mut container_services = Vec::new();
    for manifest in &catalog {
        let default_service = manifest
            .runtime
            .service
            .clone()
            .unwrap_or_else(|| manifest.id.clone());
        if !crate::module_trust::database_credentials_allowed(manifest) {
            for service in manifest.runtime.services(&manifest.id) {
                no_database_services.insert(service);
            }
        }
        if crate::module_trust::requires_container(manifest) {
            container_services.extend(manifest.runtime.services(&manifest.id));
        }
        for service in manifest.runtime.services(&manifest.id) {
            if !services.contains(&service) {
                services.push(service);
            }
        }
        for route in &manifest.runtime.routes {
            let service = route
                .service
                .clone()
                .unwrap_or_else(|| default_service.clone());
            if !services.contains(&service) {
                services.push(service.clone());
            }
            let resolved = RuntimeRoute {
                prefix: route.prefix.clone(),
                guard: if route.public {
                    None
                } else {
                    route.guard.clone().or_else(|| Some(manifest.id.clone()))
                },
                public: route.public,
                service,
                idempotent: route.idempotent,
            };
            if !routes
                .iter()
                .any(|entry| entry.prefix == resolved.prefix && entry.public == resolved.public)
            {
                routes.push(resolved);
            }
        }
    }
    let ports = ensure_service_ports(pool, config, &services).await?;
    let placements = load_placements(pool).await;
    let mut targets = ModuleTargets::resolve_services(config, &services, &ports, &placements);
    for service in &container_services {
        if let Some(port) = ports.get(service).copied() {
            targets.require_container(service, port);
        }
    }
    Ok(ModuleRuntime {
        services,
        targets,
        ports,
        routes,
        no_database_services,
    })
}

pub const PORT_ALLOC_LOCK: i64 = 0x706f_7274_706f_7274;

pub async fn read_service_ports(
    conn: &mut sqlx::PgConnection,
) -> Result<HashMap<String, u16>, AppError> {
    let rows = sqlx::query("SELECT service, port FROM core_module_ports")
        .fetch_all(&mut *conn)
        .await?;
    let mut ports = HashMap::new();
    for row in rows {
        let service: String = row.get("service");
        let port: i32 = row.get("port");
        if let Ok(port) = u16::try_from(port) {
            ports.insert(service, port);
        }
    }
    Ok(ports)
}

/// Ensure every service has a port in `core_module_ports`. Built-in services
/// use `module_port_base + offset`; new module services get a free port
/// starting after all built-in offsets.
pub async fn ensure_service_ports(
    pool: &sqlx::PgPool,
    config: &AppConfig,
    services: &[String],
) -> Result<HashMap<String, u16>, AppError> {
    let mut conn = pool.acquire().await?;
    let ports = read_service_ports(&mut conn).await?;
    drop(conn);
    if services.iter().all(|service| ports.contains_key(service)) {
        return Ok(ports);
    }
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(PORT_ALLOC_LOCK)
        .execute(&mut *tx)
        .await?;
    let mut ports = read_service_ports(&mut tx).await?;
    let first_dynamic = config
        .module_port_base
        .saturating_add(MODULE_SERVICES.len() as u16);
    for service in services {
        if ports.contains_key(service) {
            continue;
        }
        let preferred = service_port_offset(service)
            .and_then(|offset| config.module_port_base.checked_add(offset));
        let mut chosen = preferred.filter(|port| !ports.values().any(|taken| taken == port));
        if chosen.is_none() {
            for port in first_dynamic..=u16::MAX {
                if !ports.values().any(|taken| *taken == port) {
                    chosen = Some(port);
                    break;
                }
            }
        }
        let port = chosen.ok_or_else(|| {
            AppError::Internal(format!("tidak ada port bebas untuk layanan '{service}'"))
        })?;
        sqlx::query(
            "INSERT INTO core_module_ports (service, port) VALUES ($1, $2) \
             ON CONFLICT (service) DO NOTHING",
        )
        .bind(service)
        .bind(i32::from(port))
        .execute(&mut *tx)
        .await?;
        ports.insert(service.clone(), port);
    }
    tx.commit().await?;
    Ok(ports)
}

/// Module process address per service.
///
/// Today's installs are all local (`127.0.0.1:8100+`), with the exception of
/// `EDUTREN_MODULE_NODES` and `core_module_placements` for modules already
/// on another server. When the bridge module handles server setup (SSH
/// key) and the node registry, the source is replaced by reading the registry into the same
/// struct; the proxy router, guards, and module binaries do not need to change because
/// the bridge uses the identical `/api/v1/...` paths.
#[derive(Clone, Default)]
pub struct ModuleTargets {
    bases: HashMap<String, String>,
    local: Vec<String>,
    kinds: HashMap<String, RunnerKind>,
}

impl ModuleTargets {
    /// Read placements from the table (changed by the global admin in the dashboard) and
    /// build each service's base URL; no row = local process.
    pub async fn load(config: &AppConfig, pool: &sqlx::PgPool) -> Self {
        let placements = load_placements(pool).await;
        Self::resolve(config, &placements)
    }

    pub fn resolve(config: &AppConfig, placements: &HashMap<String, Placement>) -> Self {
        let services: Vec<String> = MODULE_SERVICES
            .iter()
            .map(|service| (*service).to_string())
            .collect();
        let ports: HashMap<String, u16> = MODULE_SERVICES
            .iter()
            .filter_map(|service| {
                service_port_offset(service).map(|offset| {
                    (
                        (*service).to_string(),
                        config.module_port_base.saturating_add(offset),
                    )
                })
            })
            .collect();
        Self::resolve_services(config, &services, &ports, placements)
    }

    pub fn resolve_services(
        config: &AppConfig,
        services: &[String],
        ports: &HashMap<String, u16>,
        placements: &HashMap<String, Placement>,
    ) -> Self {
        let mut bases = HashMap::new();
        let mut local = Vec::new();
        let mut kinds = HashMap::new();
        for service in services {
            let Some(port) = ports.get(service).copied().or_else(|| {
                service_port_offset(service)
                    .and_then(|offset| config.module_port_base.checked_add(offset))
            }) else {
                continue;
            };
            let placement = placements.get(service);
            let kind = match placement {
                Some(placement) => placement.runner,
                None if config.module_nodes.contains_key(service) => RunnerKind::Remote,
                None => default_runner(config),
            };
            match kind {
                RunnerKind::Remote => {
                    if let Some(base) = placement
                        .and_then(|placement| placement.base_url.clone())
                        .or_else(|| config.module_nodes.get(service).cloned())
                    {
                        bases.insert(service.clone(), base);
                    }
                }
                RunnerKind::Process => {
                    bases.insert(service.clone(), format!("http://127.0.0.1:{port}"));
                    local.push(service.clone());
                }
                // `CONTAINER` is run by the agent on the same port; `EMBEDDED`
                // only has meaning in embedded mode (no proxy is mounted).
                RunnerKind::Container | RunnerKind::Embedded => {
                    bases.insert(service.clone(), format!("http://127.0.0.1:{port}"));
                }
            }
            kinds.insert(service.clone(), kind);
        }
        Self {
            bases,
            local,
            kinds,
        }
    }

    /// Services whose manifest uses container isolation must not run
    /// as a local process even when there is no placement row yet.
    pub fn require_container(&mut self, service: &str, port: u16) {
        self.local.retain(|candidate| candidate != service);
        self.kinds
            .insert(service.to_string(), RunnerKind::Container);
        self.bases
            .insert(service.to_string(), format!("http://127.0.0.1:{port}"));
    }

    pub fn base_for(&self, service: &str) -> Option<&str> {
        self.bases.get(service).map(String::as_str)
    }

    pub fn kind_for(&self, service: &str) -> Option<RunnerKind> {
        self.kinds.get(service).copied()
    }

    /// This module's binary is run by the core process (not another node/agent).
    pub fn is_local(&self, service: &str) -> bool {
        self.local.iter().any(|candidate| candidate == service)
    }
}

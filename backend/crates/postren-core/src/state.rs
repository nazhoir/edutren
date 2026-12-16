use std::time::Duration;

use moka::future::Cache;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::AppConfig,
    registry::{ModuleRegistry, ScopeType},
    runner::ProcessRunner,
    scheduler::{self, JobRegistry},
};

#[derive(Debug, Clone)]
pub struct WorkspaceEntitlement {
    pub mobile_app_enabled: bool,
    pub custom_branding_enabled: bool,
    pub plan_type: String,
    pub max_paid_modules: i16,
    pub brand_slug: Option<String>,
}

/// Cuplikan runtime gerbang beserta waktu pembacaan untuk cache TTL singkat.
pub type RuntimeSnapshot = (
    std::time::Instant,
    std::sync::Arc<crate::module_host::ModuleRuntime>,
);

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
    pub modules: ModuleRegistry,
    pub entitlements: Cache<(ScopeType, Uuid), WorkspaceEntitlement>,
    /// T-080: registri job terjadwal; gateway boleh menambah job modul saat startup.
    pub jobs: JobRegistry,
    /// T-291/T-292: pengawas anak proses modul; statusnya dibaca panel modul.
    pub runners: std::sync::Arc<ProcessRunner>,
    /// Pemegang kunci job (`locked_by`) untuk instance proses ini.
    pub instance_id: String,
    /// T-231: pemetaan `Host` + path → target domain; TTL 5 detik = batas atas
    /// keterlambatan setelah binding diubah instance lain.
    pub host_bindings: Cache<(String, String), Option<crate::domains::HostBinding>>,
    /// T-217: tabel rute/layanan/port runtime dari manifest di registri.
    pub runtime_cache: std::sync::Arc<tokio::sync::RwLock<Option<RuntimeSnapshot>>>,
}

impl AppState {
    pub fn new(pool: PgPool, config: AppConfig) -> Self {
        let modules = ModuleRegistry::new(pool.clone());
        let entitlements = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(60))
            .build();
        let host_bindings = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(5))
            .build();
        Self {
            pool,
            config,
            modules,
            entitlements,
            host_bindings,
            runtime_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
            jobs: scheduler::jobs::core_registry(),
            runners: std::sync::Arc::new(ProcessRunner::default()),
            instance_id: format!(
                "{}:{}",
                std::env::var("HOSTNAME").unwrap_or_else(|_| "postren".to_string()),
                std::process::id()
            ),
        }
    }

    /// Tabel rute runtime (manifest registri + penempatan + port) dengan cache
    /// singkat 2 detik; perubahan lokal membuang cache lewat `invalidate_runtime`.
    pub async fn runtime(
        &self,
    ) -> Result<std::sync::Arc<crate::module_host::ModuleRuntime>, postren_shared::AppError> {
        const TTL: Duration = Duration::from_secs(2);
        {
            let guard = self.runtime_cache.read().await;
            if let Some((at, runtime)) = guard.as_ref()
                && at.elapsed() < TTL
            {
                return Ok(runtime.clone());
            }
        }
        let loaded = std::sync::Arc::new(
            crate::module_host::load_runtime(&self.pool, &self.config, &self.modules).await?,
        );
        *self.runtime_cache.write().await = Some((std::time::Instant::now(), loaded.clone()));
        Ok(loaded)
    }

    pub async fn invalidate_runtime(&self) {
        *self.runtime_cache.write().await = None;
    }
}

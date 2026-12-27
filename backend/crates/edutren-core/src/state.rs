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

/// Gateway runtime snapshot with its read time for a short TTL cache.
pub type RuntimeSnapshot = (
    std::time::Instant,
    std::sync::Arc<crate::module_runtime::ModuleRuntime>,
);

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
    pub modules: ModuleRegistry,
    /// Slug of the workspace's own Play Store app (`None` = only the official app).
    pub brand_slugs: Cache<(ScopeType, Uuid), Option<String>>,
    /// Scheduled job registry; the gateway may add module jobs at startup.
    pub jobs: JobRegistry,
    /// Module child process supervisor; its status is read by the module panel.
    pub runners: std::sync::Arc<ProcessRunner>,
    /// Job lock holder (`locked_by`) for this process instance.
    pub instance_id: String,
    /// `Host` + path → domain target mapping; the 5-second TTL = the upper bound
    /// on delay after another instance changes a binding.
    pub host_bindings: Cache<(String, String), Option<crate::domains::HostBinding>>,
    /// Runtime route/service/port table from the manifests in the registry.
    pub runtime_cache: std::sync::Arc<tokio::sync::RwLock<Option<RuntimeSnapshot>>>,
}

impl AppState {
    pub fn new(pool: PgPool, config: AppConfig) -> Self {
        let modules = ModuleRegistry::new(pool.clone());
        let brand_slugs = Cache::builder()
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
            brand_slugs,
            host_bindings,
            runtime_cache: std::sync::Arc::new(tokio::sync::RwLock::new(None)),
            jobs: scheduler::jobs::core_registry(),
            runners: std::sync::Arc::new(ProcessRunner::default()),
            instance_id: format!(
                "{}:{}",
                std::env::var("HOSTNAME").unwrap_or_else(|_| "edutren".to_string()),
                std::process::id()
            ),
        }
    }

    /// Runtime route table (registry manifests + placements + ports) with a short
    /// 2-second cache; local changes drop the cache through `invalidate_runtime`.
    pub async fn runtime(
        &self,
    ) -> Result<std::sync::Arc<crate::module_runtime::ModuleRuntime>, edutren_shared::AppError>
    {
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
            crate::module_runtime::load_runtime(&self.pool, &self.config, &self.modules).await?,
        );
        *self.runtime_cache.write().await = Some((std::time::Instant::now(), loaded.clone()));
        Ok(loaded)
    }

    pub async fn invalidate_runtime(&self) {
        *self.runtime_cache.write().await = None;
    }
}

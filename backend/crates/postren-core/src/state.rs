use std::time::Duration;

use moka::future::Cache;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::AppConfig,
    registry::{ModuleRegistry, ScopeType},
};

#[derive(Debug, Clone)]
pub struct WorkspaceEntitlement {
    pub mobile_app_enabled: bool,
    pub custom_branding_enabled: bool,
    pub plan_type: String,
    pub max_paid_modules: i16,
    pub brand_slug: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
    pub modules: ModuleRegistry,
    pub entitlements: Cache<(ScopeType, Uuid), WorkspaceEntitlement>,
}

impl AppState {
    pub fn new(pool: PgPool, config: AppConfig) -> Self {
        let modules = ModuleRegistry::new(pool.clone());
        let entitlements = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(60))
            .build();
        Self {
            pool,
            config,
            modules,
            entitlements,
        }
    }
}

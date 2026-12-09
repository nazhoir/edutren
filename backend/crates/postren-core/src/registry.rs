use std::{collections::HashSet, time::Duration};

use moka::future::Cache;
use postren_shared::{AppError, ModuleCode, find_active_dependents, resolve_install_order};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopeType {
    Foundation,
    Institution,
}

impl ScopeType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Foundation => "FOUNDATION",
            Self::Institution => "INSTITUTION",
        }
    }
}

/// L1 in-memory TinyLFU cache + PostgreSQL-backed registry for the 34 modular apps.
#[derive(Clone)]
pub struct ModuleRegistry {
    pool: PgPool,
    cache: Cache<(ScopeType, Uuid), HashSet<ModuleCode>>,
}

impl ModuleRegistry {
    pub fn new(pool: PgPool) -> Self {
        let cache = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(60))
            .build();
        Self { pool, cache }
    }

    pub async fn get_enabled_modules(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<HashSet<ModuleCode>, AppError> {
        let key = (scope_type, scope_id);
        if let Some(cached) = self.cache.get(&key).await {
            return Ok(cached);
        }

        let rows = sqlx::query(
            r#"
            SELECT module_code
            FROM core_workspace_modules
            WHERE scope_type = $1 AND scope_id = $2 AND is_enabled = TRUE
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&self.pool)
        .await?;

        let mut set = HashSet::with_capacity(rows.len());
        for row in rows {
            let code_str: String = row.get("module_code");
            if let Some(code) = ModuleCode::parse(&code_str) {
                set.insert(code);
            }
        }

        self.cache.insert(key, set.clone()).await;
        Ok(set)
    }

    pub async fn is_enabled(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        module: ModuleCode,
    ) -> Result<bool, AppError> {
        let set = self.get_enabled_modules(scope_type, scope_id).await?;
        Ok(set.contains(&module))
    }

    /// Installs a module and automatically installs its transitive dependencies (BR-MOD-01).
    pub async fn install_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: ModuleCode,
        actor_user_id: Uuid,
    ) -> Result<Vec<ModuleCode>, AppError> {
        let order = resolve_install_order(target);
        let codes: Vec<&str> = order.iter().map(|m| m.as_str()).collect();
        let ids: Vec<Uuid> = (0..codes.len()).map(|_| Uuid::now_v7()).collect();

        sqlx::query(
            r#"
            INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled, installed_by_user_id)
            SELECT u.id, $2, $3, u.code, TRUE, $4
            FROM UNNEST($1::uuid[], $5::text[]) AS u(id, code)
            ON CONFLICT (scope_type, scope_id, module_code)
            DO UPDATE SET is_enabled = TRUE, updated_at = NOW()
            "#,
        )
        .bind(&ids)
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(actor_user_id)
        .bind(&codes)
        .execute(&self.pool)
        .await?;

        self.cache.invalidate(&(scope_type, scope_id)).await;
        Ok(order)
    }

    /// Disables a module safely without dropping database tables, blocking if active modules depend on it (BR-MOD-02).
    pub async fn disable_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: ModuleCode,
    ) -> Result<(), AppError> {
        let active = self.get_enabled_modules(scope_type, scope_id).await?;
        let dependents = find_active_dependents(target, &active);
        if !dependents.is_empty() {
            let dep_names: Vec<&str> = dependents.iter().map(|m| m.as_str()).collect();
            return Err(AppError::conflict(
                "MODULE_HAS_ACTIVE_DEPENDENTS",
                Some("BR-MOD-02"),
                format!(
                    "Modul '{}' tidak dapat dinonaktifkan karena masih dibutuhkan oleh: {}",
                    target.as_str(),
                    dep_names.join(", ")
                ),
            ));
        }

        sqlx::query(
            r#"
            UPDATE core_workspace_modules
            SET is_enabled = FALSE, updated_at = NOW()
            WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(target.as_str())
        .execute(&self.pool)
        .await?;

        self.cache.invalidate(&(scope_type, scope_id)).await;
        Ok(())
    }
}

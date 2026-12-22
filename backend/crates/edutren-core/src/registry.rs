//! Per-workspace module registry.
//!
//! The catalog is read from `core_module_catalog`/`core_module_versions` (filled from
//! manifests at start); the manifest constants are the fallback when the tables are empty.
//! Install/uninstall plans are computed by the dependency resolver. Changes are
//! broadcast through `pg_notify` so other instances drop their cache within ≤ 5 seconds.
use std::{collections::HashSet, sync::Arc, time::Duration};

use edutren_shared::{
    AppError, InstallPlan, ModuleCode, ModuleSpec, ResolveProblem, resolve_disable, resolve_install,
};
use moka::future::Cache;
use sqlx::postgres::PgListener;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::module_catalog::CatalogManifest;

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

const NOTIFY_CHANNEL: &str = "edutren_module_registry";

/// L1 in-memory TinyLFU cache + PostgreSQL-backed registry for the modular apps.
#[derive(Clone)]
pub struct ModuleRegistry {
    pool: PgPool,
    cache: Cache<(ScopeType, Uuid), Arc<HashSet<String>>>,
}

impl ModuleRegistry {
    pub fn new(pool: PgPool) -> Self {
        // A 5-second TTL = the upper bound on delay when a NOTIFY is missed (a new
        // instance just started, the listener connection dropped); NOTIFY makes changes instant.
        let cache = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(5))
            .build();
        Self { pool, cache }
    }

    /// Active modules as raw codes (including platform modules without routes).
    /// Transaction with the tenant context for one workspace (F1.04).
    async fn scope_tx(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<sqlx::Transaction<'_, sqlx::Postgres>, AppError> {
        match scope_type {
            ScopeType::Foundation => {
                crate::db::begin_tenant_tx(&self.pool, Some(scope_id), None).await
            }
            ScopeType::Institution => {
                crate::db::begin_tenant_tx(&self.pool, None, Some(scope_id)).await
            }
        }
    }

    /// All workspace module rows (`module_code` -> `is_enabled`), distinguishing
    /// never-installed modules from disabled modules whose data is retained.
    pub async fn module_states(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<std::collections::HashMap<String, bool>, AppError> {
        let mut tx = self.scope_tx(scope_type, scope_id).await?;
        let rows = sqlx::query(
            r#"
            SELECT module_code, is_enabled
            FROM core_workspace_modules
            WHERE scope_type = $1 AND scope_id = $2
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(rows
            .into_iter()
            .map(|row| (row.get("module_code"), row.get("is_enabled")))
            .collect())
    }

    pub async fn enabled_ids(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<Arc<HashSet<String>>, AppError> {
        let key = (scope_type, scope_id);
        if let Some(cached) = self.cache.get(&key).await {
            return Ok(cached);
        }

        // Read in that workspace's tenant context (F1.04), so it is ready for RLS.
        let mut tx = self.scope_tx(scope_type, scope_id).await?;
        let rows = sqlx::query(
            r#"
            SELECT module_code
            FROM core_workspace_modules
            WHERE scope_type = $1 AND scope_id = $2 AND is_enabled = TRUE
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut set: HashSet<String> = rows.iter().map(|row| row.get("module_code")).collect();
        // K-51: modules whose manifest only applies at the institution scale never
        // count as active in a foundation workspace (leftovers of old activations or
        // test data). The embedded catalog is used when the version table is still empty.
        if scope_type == ScopeType::Foundation {
            let catalog = self.catalog().await?;
            for manifest in &catalog {
                if manifest.applies_to.scopes.len() == 1
                    && manifest.applies_to.scopes[0] == "institution"
                {
                    set.remove(&manifest.id);
                }
            }
        }
        let set = Arc::new(set);
        self.cache.insert(key, set.clone()).await;
        Ok(set)
    }

    /// K-51: whether the module applies to this workspace scale according to the manifest
    /// (`applies_to.scopes`). Unknown module → `true` (left to other validation).
    pub async fn module_applies_to_scope(
        &self,
        scope_type: ScopeType,
        module_code: &str,
    ) -> Result<bool, AppError> {
        let catalog = self.catalog().await?;
        let Some(manifest) = catalog.iter().find(|m| m.id == module_code) else {
            return Ok(true);
        };
        let scope = match scope_type {
            ScopeType::Foundation => "foundation",
            ScopeType::Institution => "institution",
        };
        Ok(manifest.applies_to.scopes.is_empty()
            || manifest.applies_to.scopes.iter().any(|s| s == scope))
    }

    pub async fn get_enabled_modules(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<HashSet<ModuleCode>, AppError> {
        let ids = self.enabled_ids(scope_type, scope_id).await?;
        Ok(ids
            .iter()
            .filter_map(|code| ModuleCode::parse(code))
            .collect())
    }

    pub async fn is_enabled(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        module: ModuleCode,
    ) -> Result<bool, AppError> {
        let set = self.enabled_ids(scope_type, scope_id).await?;
        Ok(set.contains(module.as_str()))
    }

    /// Catalog from the registry table; falls back to the embedded manifests (transition period).
    pub async fn catalog(&self) -> Result<Vec<CatalogManifest>, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT DISTINCT ON (module_id) manifest
            FROM core_module_versions
            WHERE status <> 'YANKED'
            ORDER BY module_id, published_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        let mut catalog = Vec::with_capacity(rows.len());
        for row in rows {
            let value: serde_json::Value = row.try_get("manifest")?;
            match serde_json::from_value::<CatalogManifest>(value) {
                Ok(manifest) => catalog.push(manifest),
                Err(err) => {
                    tracing::warn!(error = %err, "manifest katalog tidak terbaca; dilewati")
                }
            }
        }
        if catalog.is_empty() {
            return Ok(crate::module_catalog::builtin().to_vec());
        }
        catalog.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(catalog)
    }

    /// Fills catalog/versions/instances from the embedded manifest (idempotent).
    pub async fn sync_catalog(&self) -> Result<(), AppError> {
        for manifest in crate::module_catalog::builtin() {
            sqlx::query(
                r#"
                INSERT INTO core_module_catalog (module_id, kind, publisher, category)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (module_id) DO UPDATE
                SET kind = EXCLUDED.kind,
                    publisher = EXCLUDED.publisher,
                    category = EXCLUDED.category
                "#,
            )
            .bind(&manifest.id)
            .bind(&manifest.kind)
            .bind(&manifest.publisher)
            .bind(&manifest.category)
            .execute(&self.pool)
            .await?;

            let value = serde_json::to_value(manifest)
                .map_err(|err| AppError::Internal(format!("manifest ke JSON: {err}")))?;
            sqlx::query(
                r#"
                INSERT INTO core_module_versions (module_id, version, manifest)
                VALUES ($1, $2, $3)
                ON CONFLICT (module_id, version) DO UPDATE
                SET manifest = EXCLUDED.manifest
                "#,
            )
            .bind(&manifest.id)
            .bind(&manifest.version)
            .bind(value)
            .execute(&self.pool)
            .await?;

            // K-51: modules whose new manifest is limited to the institution scale must not
            // stay active in a foundation workspace (old data from before the scope limit).
            if manifest.applies_to.scopes.len() == 1
                && manifest.applies_to.scopes[0] == "institution"
            {
                sqlx::query(
                    "UPDATE core_workspace_modules
                     SET is_enabled = FALSE, state = 'INACTIVE', updated_at = NOW()
                     WHERE scope_type = 'FOUNDATION' AND module_code = $1 AND is_enabled = TRUE",
                )
                .bind(&manifest.id)
                .execute(&self.pool)
                .await?;
            }
            sqlx::query(
                r#"
                INSERT INTO core_instance_modules
                    (module_id, installed_version, state, runtime_model, schema_name)
                VALUES ($1, $2, 'INSTALLED', $3, $4)
                ON CONFLICT (module_id) DO UPDATE
                SET installed_version = EXCLUDED.installed_version,
                    runtime_model = EXCLUDED.runtime_model,
                    schema_name = EXCLUDED.schema_name
                "#,
            )
            .bind(&manifest.id)
            .bind(&manifest.version)
            .bind(&manifest.runtime.model)
            .bind(&manifest.data.schema)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    /// Workspace facts for the fit engine: the institution's category, type, and
    /// capabilities. Foundations have no category, so the
    /// category/type rules are skipped.
    pub async fn workspace_facts(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<edutren_shared::WorkspaceFacts, AppError> {
        let mut facts = edutren_shared::WorkspaceFacts {
            scope: match scope_type {
                ScopeType::Foundation => "foundation".to_string(),
                ScopeType::Institution => "institution".to_string(),
            },
            ..edutren_shared::WorkspaceFacts::default()
        };
        if scope_type == ScopeType::Institution {
            let row = sqlx::query(
                "SELECT category, sub_type FROM core_institutions
                 WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(scope_id)
            .fetch_optional(&self.pool)
            .await?;
            if let Some(row) = row {
                facts.category = row.try_get("category").ok();
                facts.institution_type = row.try_get("sub_type").ok().flatten();
            }
            // RLS tables: read in the workspace's own tenant context.
            let mut tx = self.scope_tx(scope_type, scope_id).await?;
            facts.capabilities = sqlx::query_scalar(
                "SELECT capability FROM core_institution_capabilities
                 WHERE scope_type = 'INSTITUTION' AND scope_id = $1",
            )
            .bind(scope_id)
            .fetch_all(&mut *tx)
            .await?;
            tx.commit().await?;
        }
        Ok(facts)
    }

    /// Loads distinct categories of active child institutions under a foundation.
    pub async fn foundation_child_categories(
        &self,
        foundation_id: Uuid,
    ) -> Result<HashSet<String>, AppError> {
        let mut sys_tx = crate::db::begin_system_tx(&self.pool).await?;
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT upper(category) FROM core_institutions
             WHERE foundation_id = $1 AND deleted_at IS NULL",
        )
        .bind(foundation_id)
        .fetch_all(&mut *sys_tx)
        .await?;
        let _ = sys_tx.commit().await;
        Ok(rows.into_iter().collect())
    }

    /// Returns a human-readable block reason when a foundation tries to install a module
    /// whose `applies_to.categories` requires an institution category it does not have yet.
    pub fn foundation_category_block(
        manifest: &CatalogManifest,
        child_categories: &HashSet<String>,
    ) -> Option<String> {
        let cats = &manifest.applies_to.categories;
        if cats.is_empty() || cats.iter().any(|c| c == "*") {
            return None;
        }
        if cats
            .iter()
            .any(|c| child_categories.contains(&c.to_ascii_uppercase()))
        {
            return None;
        }
        if cats.len() == 1 && cats[0].eq_ignore_ascii_case("HIGHER_ED") {
            return Some(
                "Tambahkan lembaga Perguruan Tinggi terlebih dahulu di bawah yayasan ini sebelum memasang modul ini."
                    .to_string(),
            );
        }
        Some(format!(
            "Tambahkan lembaga dengan kategori yang sesuai ({}) terlebih dahulu di bawah yayasan ini sebelum memasang modul ini.",
            cats.join(", ")
        ))
    }

    /// Ensure every module in the plan applies to this workspace.
    async fn ensure_applicable(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        catalog: &[CatalogManifest],
        modules: &[String],
    ) -> Result<(), AppError> {
        let facts = self.workspace_facts(scope_type, scope_id).await?;
        let child_categories = if scope_type == ScopeType::Foundation {
            Some(self.foundation_child_categories(scope_id).await?)
        } else {
            None
        };
        let mut blocked = Vec::new();
        for module in modules {
            let Some(manifest) = catalog.iter().find(|m| m.id == *module) else {
                continue;
            };
            let verdict = manifest.applies_to.verdict(&facts);
            if !verdict.installable {
                blocked.push(format!(
                    "'{module}': {}",
                    verdict
                        .reason
                        .unwrap_or_else(|| "tidak berlaku".to_string())
                ));
                continue;
            }
            if let Some(ref cats) = child_categories
                && let Some(reason) = Self::foundation_category_block(manifest, cats)
            {
                blocked.push(format!("'{module}': {reason}"));
            }
        }
        if blocked.is_empty() {
            return Ok(());
        }
        Err(AppError::bad_request(
            "MODULE_NOT_APPLICABLE",
            format!(
                "Modul tidak dapat dipasang di ruang kerja ini: {}.",
                blocked.join("; ")
            ),
        ))
    }

    /// BR-MOD-01: pasang target beserta prasyarat kerasnya.
    pub async fn install_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
        actor_user_id: Uuid,
        foundation: Option<(ScopeType, Uuid)>,
    ) -> Result<Vec<String>, AppError> {
        self.install_many(scope_type, scope_id, &[target], actor_user_id, foundation)
            .await
    }

    /// Install plan for one/several targets without writing anything
    /// (used by preview). Step order = execution order.
    pub async fn plan_install(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        targets: &[&str],
        foundation: Option<(ScopeType, Uuid)>,
    ) -> Result<InstallPlan, AppError> {
        let catalog = self.catalog().await?;
        let specs: Vec<ModuleSpec> = catalog.iter().map(CatalogManifest::spec).collect();
        let enabled = self.enabled_ids(scope_type, scope_id).await?;
        let mut local = installed(&catalog, &enabled);
        let inherited = match foundation {
            Some((_, foundation_id)) if scope_type == ScopeType::Institution => {
                let ids = self
                    .enabled_ids(ScopeType::Foundation, foundation_id)
                    .await?;
                installed(&catalog, &ids)
            }
            _ => Vec::new(),
        };

        let mut plan = InstallPlan::default();
        for target in targets {
            let resolved =
                resolve_install(target, &specs, &local, &inherited).map_err(resolve_error)?;
            plan.recommended
                .extend(resolved.recommended.iter().cloned());
            for step in resolved.steps {
                if plan.steps.contains(&step) {
                    continue;
                }
                if let Some(spec) = specs.iter().find(|spec| spec.id == step) {
                    // Planned steps are treated as installed for the next
                    // target, so a group is installed in one plan.
                    local.push(edutren_shared::InstalledModule {
                        id: spec.id.clone(),
                        version: spec.version.clone(),
                    });
                }
                plan.steps.push(step);
            }
        }
        plan.recommended.sort();
        plan.recommended.dedup();
        self.ensure_applicable(scope_type, scope_id, &catalog, &plan.steps)
            .await?;
        Ok(plan)
    }

    /// Install one/several targets in one transaction (group
    /// all-or-nothing). One failed step = nothing is written.
    pub async fn install_many(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        targets: &[&str],
        actor_user_id: Uuid,
        foundation: Option<(ScopeType, Uuid)>,
    ) -> Result<Vec<String>, AppError> {
        let plan = self
            .plan_install(scope_type, scope_id, targets, foundation)
            .await?;
        let catalog = self.catalog().await?;
        let versions: std::collections::HashMap<&str, &str> = catalog
            .iter()
            .map(|manifest| (manifest.id.as_str(), manifest.version.as_str()))
            .collect();
        let mut plan = plan;
        plan.steps = targets_last(
            with_facets(&plan.steps, |code| versions.contains_key(code)),
            targets,
        );
        let mut tx = self.scope_tx(scope_type, scope_id).await?;
        for module in &plan.steps {
            sqlx::query(
                r#"
                INSERT INTO core_workspace_modules
                    (id, scope_type, scope_id, module_code, is_enabled,
                     installed_by_user_id, installed_version, state)
                VALUES ($1, $2, $3, $4, TRUE, $5, $6, 'ACTIVE')
                ON CONFLICT (scope_type, scope_id, module_code) DO UPDATE
                SET is_enabled = TRUE,
                    state = 'ACTIVE',
                    installed_version = EXCLUDED.installed_version,
                    updated_at = NOW()
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(module)
            .bind(actor_user_id)
            .bind(versions.get(module.as_str()).copied())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        self.changed(scope_type, scope_id).await;

        let installed_employees = plan.steps.iter().any(|m| m == "employees");
        if installed_employees {
            let mut sys_tx = crate::db::begin_system_tx(&self.pool).await?;
            crate::org::ensure_workspace_admin_employees(
                &mut sys_tx,
                scope_type.as_str(),
                scope_id,
            )
            .await?;
            sys_tx.commit().await?;
        }

        // Shared cross-institution modules enabled at the Foundation level (cashless card,
        // wallet, ID cards, and HR modules) are propagated to every active child institution
        // so one activation serves the whole foundation immediately.
        const SHARED_FOUNDATION_MODULES: &[&str] = &[
            "wallet",
            "cashless_card",
            "id_cards",
            "employees",
            "payroll",
            "time_off",
            "appraisals",
            "recruitment",
            "attendance",
        ];
        if scope_type == ScopeType::Foundation {
            let propagated: Vec<&String> = plan
                .steps
                .iter()
                .filter(|code| SHARED_FOUNDATION_MODULES.contains(&code.as_str()))
                .collect();
            if !propagated.is_empty() {
                let mut sys_tx = crate::db::begin_system_tx(&self.pool).await?;
                let children: Vec<(Uuid, String)> = sqlx::query_as(
                    "SELECT id, category FROM core_institutions WHERE foundation_id = $1 AND deleted_at IS NULL",
                )
                .bind(scope_id)
                .fetch_all(&mut *sys_tx)
                .await?;
                let catalog_map: std::collections::HashMap<String, _> = self
                    .catalog()
                    .await?
                    .into_iter()
                    .map(|m| (m.id.clone(), m))
                    .collect();
                let mut ids = Vec::new();
                let mut child_ids_out = Vec::new();
                let mut mod_codes = Vec::new();
                let mut mod_versions: Vec<Option<String>> = Vec::new();
                let mut touched_children = std::collections::HashSet::new();
                for (child_id, category) in &children {
                    for module in &propagated {
                        if let Some(m) = catalog_map.get(module.as_str()) {
                            let cats = &m.applies_to.categories;
                            if !cats.is_empty()
                                && !cats.iter().any(|c| c.eq_ignore_ascii_case(category))
                            {
                                continue;
                            }
                        }
                        ids.push(Uuid::now_v7());
                        child_ids_out.push(*child_id);
                        mod_codes.push(module.as_str().to_string());
                        mod_versions.push(versions.get(module.as_str()).map(|s| s.to_string()));
                        touched_children.insert(*child_id);
                    }
                }
                if !ids.is_empty() {
                    sqlx::query(
                        r#"
                        INSERT INTO core_workspace_modules
                            (id, scope_type, scope_id, module_code, is_enabled,
                             installed_by_user_id, installed_version, state)
                        SELECT id, 'INSTITUTION', child_id, module_code, TRUE, $5, installed_version, 'ACTIVE'
                        FROM unnest($1::uuid[], $2::uuid[], $3::text[], $4::text[])
                            AS t(id, child_id, module_code, installed_version)
                        ON CONFLICT (scope_type, scope_id, module_code) DO NOTHING
                        "#,
                    )
                    .bind(&ids)
                    .bind(&child_ids_out)
                    .bind(&mod_codes)
                    .bind(&mod_versions)
                    .bind(actor_user_id)
                    .execute(&mut *sys_tx)
                    .await?;
                }
                if installed_employees {
                    for (child_id, _) in &children {
                        crate::org::ensure_workspace_admin_employees(
                            &mut sys_tx,
                            "INSTITUTION",
                            *child_id,
                        )
                        .await?;
                    }
                }
                sys_tx.commit().await?;
                for child_id in touched_children {
                    self.changed(ScopeType::Institution, child_id).await;
                }
            }
        }

        tracing::info!(
            scope = ?scope_type,
            %scope_id,
            targets = ?targets,
            steps = ?plan.steps,
            recommended = ?plan.recommended,
            "modul dipasang"
        );
        Ok(plan.steps)
    }

    /// K-56: a new institution under a Foundation inherits the Foundation's modules that apply
    /// to its institution type. Runs inside the institution creation transaction so the
    /// institution never appears without modules if inheritance fails.
    pub async fn inherit_from_foundation(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        institution_id: Uuid,
        foundation_id: Uuid,
        facts: &edutren_shared::WorkspaceFacts,
        actor_user_id: Uuid,
    ) -> Result<Vec<String>, AppError> {
        let foundation_modules: Vec<String> = sqlx::query_scalar(
            "SELECT module_code
               FROM core_workspace_modules
              WHERE scope_type = 'FOUNDATION' AND scope_id = $1 AND is_enabled = TRUE
              ORDER BY module_code",
        )
        .bind(foundation_id)
        .fetch_all(&mut **tx)
        .await?;
        if foundation_modules.is_empty() {
            return Ok(Vec::new());
        }

        let catalog = self.catalog().await?;
        let inherited = modules_applicable_for(&catalog, facts, &foundation_modules);
        let versions: std::collections::HashMap<&str, &str> = catalog
            .iter()
            .map(|manifest| (manifest.id.as_str(), manifest.version.as_str()))
            .collect();
        for module in &inherited {
            sqlx::query(
                r#"
                INSERT INTO core_workspace_modules
                    (id, scope_type, scope_id, module_code, is_enabled,
                     installed_by_user_id, installed_version, state)
                VALUES ($1, 'INSTITUTION', $2, $3, TRUE, $4, $5, 'ACTIVE')
                ON CONFLICT (scope_type, scope_id, module_code) DO NOTHING
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(institution_id)
            .bind(module)
            .bind(actor_user_id)
            .bind(versions.get(module.as_str()).copied())
            .execute(&mut **tx)
            .await?;
        }
        Ok(inherited)
    }

    /// Dependents that block uninstalling (used by preview).
    pub async fn plan_disable(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<Vec<String>, AppError> {
        let catalog = self.catalog().await?;
        if !catalog.iter().any(|manifest| manifest.id == target) {
            return Err(AppError::not_found(
                "MODULE_NOT_FOUND",
                format!("Modul '{target}' tidak dikenali."),
            ));
        }
        let specs: Vec<ModuleSpec> = catalog.iter().map(CatalogManifest::spec).collect();
        let enabled = self.enabled_ids(scope_type, scope_id).await?;
        // Facets are uninstalled together with their parent, so the facet itself does not
        // block; active dependents of a facet still block.
        let cascade = cascaded_facets(target, |code| enabled.contains(code));
        let local: Vec<_> = installed(&catalog, &enabled)
            .into_iter()
            .filter(|module| !cascade.contains(&module.id))
            .collect();
        let mut soft = resolve_disable(target, &specs, &local)
            .map(|plan| plan.soft_dependents)
            .map_err(resolve_error)?;
        for facet in &cascade {
            let plan = resolve_disable(facet, &specs, &local).map_err(resolve_error)?;
            for module in plan.soft_dependents {
                if !soft.contains(&module) {
                    soft.push(module);
                }
            }
        }
        Ok(soft)
    }

    /// Active facets of `target` in the workspace (disabled/uninstalled along with it).
    async fn active_facets(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<Vec<String>, AppError> {
        let enabled = self.enabled_ids(scope_type, scope_id).await?;
        Ok(cascaded_facets(target, |code| enabled.contains(code)))
    }

    /// BR-MOD-02: reject uninstalling while active hard dependents exist.
    pub async fn disable_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<(), AppError> {
        self.plan_disable(scope_type, scope_id, target).await?;
        let mut codes = self.active_facets(scope_type, scope_id, target).await?;
        codes.push(target.to_string());

        let mut tx = self.scope_tx(scope_type, scope_id).await?;
        sqlx::query(
            r#"
            UPDATE core_workspace_modules
            SET is_enabled = FALSE, state = 'INACTIVE', updated_at = NOW()
            WHERE scope_type = $1 AND scope_id = $2 AND module_code = ANY($3)
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(&codes)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        self.changed(scope_type, scope_id).await;
        Ok(())
    }

    /// Uninstall a module from the workspace: the registry row is deleted. The caller must
    /// ensure there is no data (`archive::data_counts`) first. Hard dependents
    /// that are still active still block (BR-MOD-02).
    pub async fn uninstall_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<(), AppError> {
        self.plan_disable(scope_type, scope_id, target).await?;
        let facets = self.active_facets(scope_type, scope_id, target).await?;

        let mut tx = self.scope_tx(scope_type, scope_id).await?;
        let removed = sqlx::query(
            "DELETE FROM core_workspace_modules
             WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3",
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(target)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if removed == 0 {
            return Err(AppError::not_found(
                "MODULE_NOT_INSTALLED",
                format!("Modul '{target}' tidak terpasang pada ruang kerja ini."),
            ));
        }
        if !facets.is_empty() {
            sqlx::query(
                "DELETE FROM core_workspace_modules
                 WHERE scope_type = $1 AND scope_id = $2 AND module_code = ANY($3)",
            )
            .bind(scope_type.as_str())
            .bind(scope_id)
            .bind(&facets)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        self.changed(scope_type, scope_id).await;
        Ok(())
    }

    /// Uninstall group members; members still needed by other active modules
    /// are skipped and reported, instead of failing the whole operation.
    pub async fn disable_many(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        targets: &[&str],
    ) -> (Vec<String>, Vec<String>) {
        let mut disabled = Vec::new();
        let mut skipped = Vec::new();
        for target in targets {
            match self.plan_disable(scope_type, scope_id, target).await {
                Ok(_) => {
                    if let Err(err) = self.disable_module(scope_type, scope_id, target).await {
                        skipped.push(format!("{target}: {err}"));
                    } else {
                        disabled.push((*target).to_string());
                    }
                }
                Err(err) => skipped.push(format!("{target}: {err}")),
            }
        }
        (disabled, skipped)
    }

    /// Notify other instances after a module status change.
    async fn changed(&self, scope_type: ScopeType, scope_id: Uuid) {
        self.cache.invalidate(&(scope_type, scope_id)).await;
        let payload = format!("{}:{scope_id}", scope_type.as_str());
        if let Err(err) = sqlx::query("SELECT pg_notify($1, $2)")
            .bind(NOTIFY_CHANNEL)
            .bind(&payload)
            .execute(&self.pool)
            .await
        {
            tracing::warn!(error = %err, "gagal menyiarkan perubahan registri modul");
        }
    }

    /// Drop the local cache when another instance changes the registry.
    ///
    /// The `LISTEN` connection is created before the function returns, so changes after
    /// startup are not missed. When the connection drops, the listener reconnects in the
    /// background; the 5-second cache TTL bounds the delay.
    pub async fn spawn_invalidation_listener(&self) {
        let cache = self.cache.clone();
        let pool = self.pool.clone();
        let mut listener = connect_listener(&pool).await;
        tokio::spawn(async move {
            loop {
                let Some(active) = listener.as_mut() else {
                    listener = connect_listener(&pool).await;
                    continue;
                };
                if active.recv().await.is_err() {
                    listener = None;
                } else {
                    cache.invalidate_all();
                }
            }
        });
    }
}

async fn connect_listener(pool: &PgPool) -> Option<PgListener> {
    loop {
        match PgListener::connect_with(pool).await {
            Ok(mut listener) => match listener.listen(NOTIFY_CHANNEL).await {
                Ok(()) => return Some(listener),
                Err(err) => {
                    tracing::warn!(error = %err, "LISTEN registri modul gagal");
                }
            },
            Err(err) => {
                tracing::warn!(error = %err, "listener registri modul gagal tersambung")
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn installed(
    catalog: &[CatalogManifest],
    enabled: &HashSet<String>,
) -> Vec<edutren_shared::InstalledModule> {
    catalog
        .iter()
        .filter(|manifest| enabled.contains(&manifest.id))
        .map(|manifest| edutren_shared::InstalledModule {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
        })
        .collect()
}

/// K-56: filter module candidates with the workspace fit rules.
/// Modules that do not apply to the institution's category/type/capabilities are skipped,
/// instead of failing the inheritance.
pub fn modules_applicable_for(
    catalog: &[CatalogManifest],
    facts: &edutren_shared::WorkspaceFacts,
    candidates: &[String],
) -> Vec<String> {
    candidates
        .iter()
        .filter(|code| {
            catalog
                .iter()
                .find(|manifest| &manifest.id == *code)
                .is_some_and(|manifest| manifest.applies_to.verdict(facts).installable)
        })
        .cloned()
        .collect()
}

fn resolve_error(problems: Vec<ResolveProblem>) -> AppError {
    let message = problems
        .iter()
        .map(ResolveProblem::message)
        .collect::<Vec<_>>()
        .join(" ");
    let Some(first) = problems.first() else {
        return AppError::bad_request("MODULE_DEPENDENCY_MISSING", message);
    };
    match first.code() {
        "MODULE_DEPENDENT_ACTIVE" | "MODULE_CONFLICT" => {
            AppError::conflict(first.code(), Some("BR-MOD-02"), message)
        }
        "MODULE_NOT_FOUND" => AppError::not_found(first.code(), message),
        code => AppError::bad_request(code, message),
    }
}

/// Install steps plus the facets of every parent module being installed
/// (`edutren_shared::facets`): installing Boarding still gives Tahfidz, Permits,
/// and Health as before those features became their own modules. Facets that
/// are not in the catalog are skipped.
fn with_facets(steps: &[String], in_catalog: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = steps.to_vec();
    for step in steps {
        let Some(host) = edutren_shared::ModuleCode::parse(step) else {
            continue;
        };
        for facet in edutren_shared::facets::facets_of(host) {
            let code = facet.code.as_str();
            if in_catalog(code) && !out.iter().any(|existing| existing == code) {
                out.push(code.to_string());
            }
        }
    }
    out
}

/// Facets of `target` that pass `active`: disabled/uninstalled together
/// with their parent, because facets have no tables of their own.
fn cascaded_facets(target: &str, active: impl Fn(&str) -> bool) -> Vec<String> {
    let Some(host) = edutren_shared::ModuleCode::parse(target) else {
        return Vec::new();
    };
    edutren_shared::facets::facets_of(host)
        .map(|facet| facet.code.as_str())
        .filter(|code| active(code))
        .map(str::to_string)
        .collect()
}

/// BR-MOD-01: the target stays at the end of the install steps even when facets are added.
fn targets_last(steps: Vec<String>, targets: &[&str]) -> Vec<String> {
    let (mut rest, tail): (Vec<String>, Vec<String>) = steps
        .into_iter()
        .partition(|step| !targets.contains(&step.as_str()));
    rest.extend(tail);
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundation_blocks_higher_ed_modules_without_higher_ed_child() {
        let catalog = crate::module_catalog::builtin();
        let thesis = catalog
            .iter()
            .find(|m| m.id == "thesis")
            .expect("thesis manifest");
        let accounting = catalog
            .iter()
            .find(|m| m.id == "accounting")
            .expect("accounting manifest");

        let only_formal: HashSet<String> = ["FORMAL".to_string()].into_iter().collect();
        let has_pt: HashSet<String> = ["FORMAL".to_string(), "HIGHER_ED".to_string()]
            .into_iter()
            .collect();
        let empty: HashSet<String> = HashSet::new();

        assert!(ModuleRegistry::foundation_category_block(thesis, &empty).is_some());
        assert!(ModuleRegistry::foundation_category_block(thesis, &only_formal).is_some());
        assert!(ModuleRegistry::foundation_category_block(thesis, &has_pt).is_none());
        assert!(ModuleRegistry::foundation_category_block(accounting, &empty).is_none());
    }

    #[test]
    fn disabling_a_host_cascades_to_its_active_facets() {
        let out = cascaded_facets("boarding", |code| code != "health");
        assert_eq!(out, ["tahfidz", "permits"]);
        assert!(cascaded_facets("alumni", |_| true).is_empty());
    }

    #[test]
    fn install_targets_stay_last() {
        let steps = with_facets(&["students".to_string(), "cbt".to_string()], |_| true);
        let out = targets_last(steps, &["cbt"]);
        assert_eq!(out.last().map(String::as_str), Some("cbt"));
        assert!(out.iter().any(|step| step == "question_bank"));
    }

    #[test]
    fn installing_a_host_adds_its_facets() {
        let steps = vec!["students".to_string(), "boarding".to_string()];
        let out = with_facets(&steps, |code| code != "health");
        assert_eq!(
            out,
            ["students", "boarding", "admissions", "tahfidz", "permits"]
        );
        // Facets already in the plan are not duplicated.
        let again = with_facets(&out, |_| true);
        assert_eq!(again.iter().filter(|s| *s == "tahfidz").count(), 1);
    }

    fn institution_facts(category: &str, capabilities: &[&str]) -> edutren_shared::WorkspaceFacts {
        edutren_shared::WorkspaceFacts {
            scope: "institution".to_string(),
            category: Some(category.to_string()),
            institution_type: None,
            capabilities: capabilities.iter().map(|value| value.to_string()).collect(),
        }
    }

    fn candidates() -> Vec<String> {
        ["boarding", "invoicing", "journal"]
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn inherited_modules_follow_institution_category_and_capabilities() {
        let catalog = crate::module_catalog::builtin();
        let formal =
            modules_applicable_for(catalog, &institution_facts("FORMAL", &[]), &candidates());
        assert!(formal.contains(&"invoicing".to_string()));
        assert!(!formal.contains(&"journal".to_string()));
        assert!(!formal.contains(&"boarding".to_string()));

        let higher_ed = modules_applicable_for(
            catalog,
            &institution_facts("HIGHER_ED", &["boarding"]),
            &candidates(),
        );
        assert!(higher_ed.contains(&"journal".to_string()));
        assert!(higher_ed.contains(&"boarding".to_string()));
    }

    #[test]
    fn inherited_modules_skip_unknown_codes() {
        let catalog = crate::module_catalog::builtin();
        let selected = modules_applicable_for(
            catalog,
            &institution_facts("FORMAL", &[]),
            &["tidak_ada".to_string()],
        );
        assert!(selected.is_empty());
    }
}

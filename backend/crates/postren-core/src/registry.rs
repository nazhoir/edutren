//! Registri modul per ruang kerja (T-210/T-121).
//!
//! Katalog dibaca dari `core_module_catalog`/`core_module_versions` (diisi dari
//! manifest saat start); konstanta manifest menjadi fallback bila tabel kosong.
//! Rencana pasang/copot dihitung resolver dependensi (T-212). Perubahan
//! disiarkan lewat `pg_notify` sehingga instance lain membuang cache ≤ 5 detik.
use std::{collections::HashSet, sync::Arc, time::Duration};

use moka::future::Cache;
use postren_shared::{
    AppError, InstallPlan, ModuleCode, ModuleSpec, ResolveProblem, resolve_disable, resolve_install,
};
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

const NOTIFY_CHANNEL: &str = "postren_module_registry";

/// L1 in-memory TinyLFU cache + PostgreSQL-backed registry for the modular apps.
#[derive(Clone)]
pub struct ModuleRegistry {
    pool: PgPool,
    cache: Cache<(ScopeType, Uuid), Arc<HashSet<String>>>,
}

impl ModuleRegistry {
    pub fn new(pool: PgPool) -> Self {
        // TTL 5 detik = batas atas keterlambatan bila NOTIFY terlewat (instance
        // baru hidup, koneksi listener putus); NOTIFY membuat perubahan instan.
        let cache = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(5))
            .build();
        Self { pool, cache }
    }

    /// Modul aktif sebagai kode mentah (termasuk modul platform tanpa rute).
    pub async fn enabled_ids(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<Arc<HashSet<String>>, AppError> {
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

        let set: HashSet<String> = rows.iter().map(|row| row.get("module_code")).collect();
        let set = Arc::new(set);
        self.cache.insert(key, set.clone()).await;
        Ok(set)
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

    /// Katalog dari tabel registri; fallback ke manifest tertanam (masa transisi).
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

    /// T-210: isi katalog/versi/instance dari manifest tertanam (idempoten).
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

    /// Fakta ruang kerja untuk mesin kecocokan (T-211): kategori, jenis, dan
    /// kapabilitas lembaga. Yayasan tidak punya kategori sehingga aturan
    /// kategori/jenis dilewati.
    pub async fn workspace_facts(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<postren_shared::WorkspaceFacts, AppError> {
        let mut facts = postren_shared::WorkspaceFacts {
            scope: match scope_type {
                ScopeType::Foundation => "foundation".to_string(),
                ScopeType::Institution => "institution".to_string(),
            },
            ..postren_shared::WorkspaceFacts::default()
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
            facts.capabilities = sqlx::query_scalar(
                "SELECT capability FROM core_institution_capabilities
                 WHERE scope_type = 'INSTITUTION' AND scope_id = $1",
            )
            .bind(scope_id)
            .fetch_all(&self.pool)
            .await?;
        }
        Ok(facts)
    }

    /// T-211: pastikan setiap modul dalam rencana berlaku untuk ruang kerja ini.
    async fn ensure_applicable(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        catalog: &[CatalogManifest],
        modules: &[String],
    ) -> Result<(), AppError> {
        let facts = self.workspace_facts(scope_type, scope_id).await?;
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

    /// T-212/BR-MOD-01: pasang target beserta prasyarat kerasnya.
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

    /// Rencana pasang untuk satu/beberapa target tanpa menulis apa pun
    /// (dipakai pratinjau T-213). Urutan langkah = urutan eksekusi.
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
                    // Langkah yang direncanakan dianggap terpasang untuk target
                    // berikutnya, sehingga grup dipasang dalam satu rencana.
                    local.push(postren_shared::InstalledModule {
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

    /// Pasang satu/beberapa target dalam satu transaksi (T-216: grup
    /// all-or-nothing). Gagal satu langkah = tidak ada yang ditulis.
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
        let mut tx = self.pool.begin().await?;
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

    /// Dependen yang menghalangi copot (dipakai pratinjau T-213).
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
        let local = installed(&catalog, &enabled);
        resolve_disable(target, &specs, &local)
            .map(|plan| plan.soft_dependents)
            .map_err(resolve_error)
    }

    /// T-212/BR-MOD-02: tolak copot selama ada dependen keras yang aktif.
    pub async fn disable_module(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<(), AppError> {
        self.plan_disable(scope_type, scope_id, target).await?;

        sqlx::query(
            r#"
            UPDATE core_workspace_modules
            SET is_enabled = FALSE, state = 'INACTIVE', updated_at = NOW()
            WHERE scope_type = $1 AND scope_id = $2 AND module_code = $3
            "#,
        )
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(target)
        .execute(&self.pool)
        .await?;

        self.changed(scope_type, scope_id).await;
        Ok(())
    }

    /// T-216: copot anggota grup; anggota yang masih dibutuhkan modul aktif
    /// lain dilewati dan dilaporkan, bukan menggagalkan seluruh operasi.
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

    /// T-121: beri tahu instance lain setelah perubahan status modul.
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

    /// T-121: buang cache lokal saat instance lain mengubah registri.
    ///
    /// Koneksi `LISTEN` dibuat sebelum fungsi kembali, jadi perubahan setelah
    /// startup tidak terlewat. Bila koneksi putus, listener disambung ulang di
    /// latar; TTL cache 5 detik menjaga batas keterlambatan.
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
) -> Vec<postren_shared::InstalledModule> {
    catalog
        .iter()
        .filter(|manifest| enabled.contains(&manifest.id))
        .map(|manifest| postren_shared::InstalledModule {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
        })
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

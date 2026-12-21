//! Registri modul per ruang kerja.
//!
//! Katalog dibaca dari `core_module_catalog`/`core_module_versions` (diisi dari
//! manifest saat start); konstanta manifest menjadi fallback bila tabel kosong.
//! Rencana pasang/copot dihitung resolver dependensi. Perubahan
//! disiarkan lewat `pg_notify` sehingga instance lain membuang cache ≤ 5 detik.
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
        // TTL 5 detik = batas atas keterlambatan bila NOTIFY terlewat (instance
        // baru hidup, koneksi listener putus); NOTIFY membuat perubahan instan.
        let cache = Cache::builder()
            .max_capacity(10_000)
            .time_to_live(Duration::from_secs(5))
            .build();
        Self { pool, cache }
    }

    /// Modul aktif sebagai kode mentah (termasuk modul platform tanpa rute).
    /// Transaksi dengan konteks tenant untuk satu ruang kerja (F1.04).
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

    pub async fn enabled_ids(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
    ) -> Result<Arc<HashSet<String>>, AppError> {
        let key = (scope_type, scope_id);
        if let Some(cached) = self.cache.get(&key).await {
            return Ok(cached);
        }

        // Dibaca dalam konteks tenant ruang kerja itu (F1.04), agar siap untuk RLS.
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
        // K-51: modul yang manifest-nya hanya berlaku di skala lembaga tidak pernah
        // ikut sebagai aktif di ruang kerja yayasan (sisa aktivasi lama atau data
        // uji). Katalog tertanam dipakai bila tabel versi masih kosong.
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

    /// K-51: apakah modul berlaku untuk skala ruang kerja ini menurut manifest
    /// (`applies_to.scopes`). Modul tak dikenal → `true` (diserahkan ke validasi lain).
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

    /// Isi katalog/versi/instance dari manifest tertanam (idempoten).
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

            // K-51: modul yang manifest barunya dibatasi ke skala lembaga tidak boleh
            // tetap aktif di ruang kerja yayasan (data lama sebelum batas scope).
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

    /// Fakta ruang kerja untuk mesin kecocokan: kategori, jenis, dan
    /// kapabilitas lembaga. Yayasan tidak punya kategori sehingga aturan
    /// kategori/jenis dilewati.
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
            // Tabel ber-RLS: dibaca dalam konteks tenant ruang kerja itu sendiri.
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

    /// Pastikan setiap modul dalam rencana berlaku untuk ruang kerja ini.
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

    /// Rencana pasang untuk satu/beberapa target tanpa menulis apa pun
    /// (dipakai pratinjau). Urutan langkah = urutan eksekusi.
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

    /// Pasang satu/beberapa target dalam satu transaksi (grup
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

    /// K-56: lembaga baru di bawah Yayasan mewarisi modul Yayasan yang berlaku
    /// untuk jenis lembaganya. Berjalan dalam transaksi pembuatan lembaga agar
    /// lembaga tidak pernah tampil tanpa modul bila pewarisan gagal.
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

    /// Dependen yang menghalangi copot (dipakai pratinjau).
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
        // Faset ikut dicopot bersama induknya, jadi faset itu sendiri tidak
        // menghalangi; dependen aktif dari faset tetap menghalangi.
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

    /// Faset `target` yang aktif pada ruang kerja (ikut dinonaktifkan/dicopot).
    async fn active_facets(
        &self,
        scope_type: ScopeType,
        scope_id: Uuid,
        target: &str,
    ) -> Result<Vec<String>, AppError> {
        let enabled = self.enabled_ids(scope_type, scope_id).await?;
        Ok(cascaded_facets(target, |code| enabled.contains(code)))
    }

    /// BR-MOD-02: tolak copot selama ada dependen keras yang aktif.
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

    /// Copot modul dari ruang kerja: baris registri dihapus. Pemanggil wajib
    /// memastikan tidak ada data (`archive::data_counts`) lebih dulu. Dependen
    /// keras yang masih aktif tetap menolak (BR-MOD-02).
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

    /// Copot anggota grup; anggota yang masih dibutuhkan modul aktif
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

    /// Beri tahu instance lain setelah perubahan status modul.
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

    /// Buang cache lokal saat instance lain mengubah registri.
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

/// K-56: saring kandidat modul dengan aturan kecocokan ruang kerja.
/// Modul yang tidak berlaku untuk kategori/jenis/kapabilitas lembaga dilewati,
/// bukan menggagalkan pewarisan.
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

/// Langkah pasang ditambah faset dari setiap modul induk yang ikut dipasang
/// (`edutren_shared::facets`): memasang Boarding tetap memberi Tahfidz, Perizinan,
/// dan Kesehatan seperti sebelum fitur itu dijadikan modul sendiri. Faset yang
/// tidak ada di katalog dilewati.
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

/// Faset milik `target` yang lolos `active`: ikut dinonaktifkan/dicopot
/// bersama induknya, karena faset tidak punya tabel sendiri.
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

/// BR-MOD-01: target tetap di akhir langkah pasang walau faset ditambahkan.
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
        // Faset yang sudah ada di rencana tidak digandakan.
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

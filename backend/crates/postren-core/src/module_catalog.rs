//! Katalog modul bawaan dari manifest (T-210/T-245).
//!
//! `module_manifests.json` dibangkitkan `tools/analysis/gen_module_manifests.py`
//! dari manifest tiap crate dan manifest modul platform. Isinya juga disalin ke
//! `core_module_catalog`/`core_module_versions` saat start; konstanta ini
//! menjadi fallback bila tabel katalog kosong (masa transisi).
use std::collections::HashSet;
use std::sync::OnceLock;

use postren_shared::module_resolver::{CapabilityNeed, Dependency, ModuleSpec};
use serde::{Deserialize, Serialize};

const BUILTIN: &str = include_str!("module_manifests.json");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CatalogManifest {
    pub id: String,
    pub version: String,
    pub kind: String,
    pub publisher: String,
    pub category: String,
    /// Tingkat kepercayaan 0/1/2 (T-297); `None` only for legacy manifests
    /// and rejected by `module_trust::validate`.
    #[serde(default)]
    pub trust_tier: Option<u8>,
    pub name: Localized,
    pub summary: Localized,
    #[serde(default)]
    pub dependencies: Dependencies,
    #[serde(default)]
    pub applies_to: AppliesToManifest,
    pub runtime: Runtime,
    pub data: DataInfo,
    /// Dataset berbagi antar ruang kerja (T-250, dokumen 09 §sharing).
    #[serde(default)]
    pub sharing: Option<SharingInfo>,
    /// Kebijakan copot/arsip (dokumen 09 §7): `archive`, `disable`, atau `purge`.
    #[serde(default)]
    pub uninstall: Option<UninstallInfo>,
}

/// `sharing` manifest: dataset yang boleh dibagikan modul ini.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SharingInfo {
    #[serde(default)]
    pub datasets: Vec<SharingDataset>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SharingDataset {
    pub id: String,
    pub classification: String,
    pub modes: Vec<String>,
    #[serde(default)]
    pub default_mode: Option<String>,
}

/// `uninstall` manifest: kebijakan bawaan dan tabel yang tidak boleh dihapus.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UninstallInfo {
    #[serde(default)]
    pub default_policy: String,
    #[serde(default)]
    pub allow_purge: bool,
    #[serde(default)]
    pub protected_tables: Vec<String>,
}

/// `applies_to` manifest (dokumen 09) dalam bentuk siap dievaluasi T-211.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AppliesToManifest {
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub institution_types: TypeFilters,
    #[serde(default)]
    pub requires_capabilities: Vec<String>,
    #[serde(default)]
    pub suggested_capabilities: Vec<String>,
    #[serde(default)]
    pub fit: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TypeFilters {
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

impl AppliesToManifest {
    pub fn rules(&self) -> postren_shared::AppliesTo {
        postren_shared::AppliesTo {
            scopes: self.scopes.clone(),
            categories: self.categories.clone(),
            include_types: self.institution_types.include.clone(),
            exclude_types: self.institution_types.exclude.clone(),
            requires_capabilities: self.requires_capabilities.clone(),
            fit: self.fit.clone(),
        }
    }

    pub fn verdict(&self, facts: &postren_shared::WorkspaceFacts) -> postren_shared::Applicability {
        postren_shared::evaluate(&self.rules(), facts)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DataInfo {
    pub schema: String,
    /// Kolom tenant standar (`scope` = `scope_type`/`scope_id`).
    #[serde(default)]
    pub tenant_column: Option<String>,
    /// Tabel milik modul; dipakai pemetaan migrasi `legacy` dan generator.
    #[serde(default)]
    pub tables: Vec<DataTableInfo>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DataTableInfo {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Localized {
    pub id: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Dependencies {
    #[serde(default)]
    pub requires: Vec<DependencyEntry>,
    #[serde(default)]
    pub recommends: Vec<DependencyEntry>,
    #[serde(default)]
    pub conflicts: Vec<DependencyEntry>,
    #[serde(default)]
    pub capabilities: Capabilities,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DependencyEntry {
    pub module: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub inheritable: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Capabilities {
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub requires: Vec<CapabilityEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityEntry {
    pub capability: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Runtime {
    pub model: String,
    #[serde(default)]
    pub api_prefix: String,
    #[serde(default)]
    pub service: Option<String>,
    /// Rute yang dilayani modul ini; sumber tabel rute gerbang (T-217).
    #[serde(default)]
    pub routes: Vec<RuntimeRoute>,
    /// Aturan isolasi/data/sumber daya tingkat kepercayaan (T-297).
    #[serde(default)]
    pub isolation: Option<String>,
    #[serde(default)]
    pub data_access: Option<String>,
    #[serde(default)]
    pub resources: Option<ResourcesInfo>,
    #[serde(default)]
    pub network: Option<NetworkInfo>,
    #[serde(default)]
    pub image: Option<ImageInfo>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ResourcesInfo {
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub cpu_millicores: Option<u32>,
    #[serde(default)]
    pub db_connections: Option<u32>,
    #[serde(default)]
    pub disk_mb: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct NetworkInfo {
    #[serde(default)]
    pub egress_mode: Option<String>,
    #[serde(default)]
    pub egress_hosts: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ImageInfo {
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RuntimeRoute {
    pub prefix: String,
    #[serde(default)]
    pub guard: Option<String>,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub idempotent: bool,
}

impl Runtime {
    /// Layanan semua rute modul ini (tanpa duplikat, urut manifest).
    pub fn services(&self, module_id: &str) -> Vec<String> {
        let mut services = Vec::new();
        let default = self.service.as_deref().unwrap_or(module_id);
        for route in &self.routes {
            let service = route.service.as_deref().unwrap_or(default);
            if !services.iter().any(|item| item == service) {
                services.push(service.to_string());
            }
        }
        if services.is_empty() && self.service.is_some() {
            services.push(default.to_string());
        }
        services
    }
}

impl CatalogManifest {
    pub fn spec(&self) -> ModuleSpec {
        ModuleSpec {
            id: self.id.clone(),
            version: self.version.clone(),
            requires: self.dependencies.requires.iter().map(entry).collect(),
            recommends: self
                .dependencies
                .recommends
                .iter()
                .map(|entry| entry.module.clone())
                .collect(),
            conflicts: self
                .dependencies
                .conflicts
                .iter()
                .map(|entry| entry.module.clone())
                .collect(),
            provides: self.dependencies.capabilities.provides.clone(),
            needs: self
                .dependencies
                .capabilities
                .requires
                .iter()
                .map(|need| CapabilityNeed {
                    capability: need.capability.clone(),
                    optional: need.optional,
                })
                .collect(),
        }
    }
}

fn entry(dependency: &DependencyEntry) -> Dependency {
    Dependency {
        module: dependency.module.clone(),
        version: dependency.version.clone(),
        inheritable: dependency.inheritable,
    }
}

pub fn builtin() -> &'static [CatalogManifest] {
    static CATALOG: OnceLock<Vec<CatalogManifest>> = OnceLock::new();
    CATALOG
        .get_or_init(|| serde_json::from_str(BUILTIN).expect("module_manifests.json harus valid"))
}

pub fn specs() -> Vec<ModuleSpec> {
    builtin().iter().map(CatalogManifest::spec).collect()
}

/// Dataset berbagi yang dideklarasikan manifest (`sharing.datasets`), urut id.
/// Gateway hanya melayani id yang punya read model; sisanya tampil `supported:
/// false` agar perbedaan manifest–kode terlihat.
pub fn sharing_datasets() -> Vec<(String, String, Vec<String>)> {
    let mut items: Vec<(String, String, Vec<String>)> = builtin()
        .iter()
        .flat_map(|module| module.sharing.iter().flat_map(|sharing| &sharing.datasets))
        .map(|dataset| {
            (
                dataset.id.clone(),
                dataset.classification.clone(),
                dataset.modes.clone(),
            )
        })
        .collect();
    items.sort();
    items
}

/// Kapabilitas tersedia bila ada modul aktif mana pun yang menyediakannya.
pub fn has_capability(enabled: &HashSet<String>, capability: &str) -> bool {
    builtin().iter().any(|module| {
        enabled.contains(&module.id)
            && module
                .dependencies
                .capabilities
                .provides
                .iter()
                .any(|provided| provided == capability)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_every_module_code() {
        for code in postren_shared::ALL_MODULES {
            assert!(
                builtin().iter().any(|module| module.id == code.as_str()),
                "manifest {} hilang",
                code.as_str()
            );
        }
    }

    #[test]
    fn platform_modules_declare_capabilities() {
        let platform: Vec<_> = builtin()
            .iter()
            .filter(|module| module.kind == "platform")
            .map(|module| module.id.as_str())
            .collect();
        assert_eq!(
            platform,
            vec!["files", "notifications", "payments_gateway", "webhooks"]
        );
        for module in builtin().iter().filter(|m| m.kind == "platform") {
            assert!(
                !module.dependencies.capabilities.provides.is_empty(),
                "modul platform {} tanpa provides",
                module.id
            );
        }
    }

    #[test]
    fn builtin_manifests_pass_trust_tier_rules() {
        for manifest in builtin() {
            crate::module_trust::validate(manifest)
                .unwrap_or_else(|err| panic!("manifest {}: {err}", manifest.id));
        }
    }

    #[test]
    fn invoicing_needs_payment_gateway_capability() {
        let invoicing = builtin()
            .iter()
            .find(|module| module.id == "invoicing")
            .expect("invoicing");
        assert!(
            invoicing
                .dependencies
                .capabilities
                .requires
                .iter()
                .any(|need| { need.capability == "payments.gateway" && need.optional })
        );
    }

    #[test]
    fn capability_follows_enabled_modules() {
        let mut enabled = HashSet::new();
        assert!(!has_capability(&enabled, "payments.gateway"));
        enabled.insert("invoicing".to_string());
        assert!(!has_capability(&enabled, "payments.gateway"));
        enabled.insert("payments_gateway".to_string());
        assert!(has_capability(&enabled, "payments.gateway"));
        assert!(!has_capability(&enabled, "identity.sso"));
    }

    #[test]
    fn manifest_runtime_routes_match_static_routes() {
        use postren_shared::MODULE_ROUTES;
        for route in MODULE_ROUTES {
            match route.guard {
                Some(code) => {
                    let manifest = builtin()
                        .iter()
                        .find(|module| module.id == code.as_str())
                        .unwrap_or_else(|| panic!("manifest {} hilang", code.as_str()));
                    let entry = manifest
                        .runtime
                        .routes
                        .iter()
                        .find(|entry| !entry.public && entry.prefix == route.prefix)
                        .unwrap_or_else(|| panic!("rute {} hilang dari manifest", route.prefix));
                    assert_eq!(entry.guard.as_deref(), Some(code.as_str()));
                    assert_eq!(
                        entry
                            .service
                            .as_deref()
                            .or(manifest.runtime.service.as_deref())
                            .unwrap_or(code.as_str()),
                        route.service,
                        "layanan rute {}",
                        route.prefix
                    );
                    assert_eq!(entry.idempotent, route.idempotent);
                }
                None => {
                    assert!(
                        builtin()
                            .iter()
                            .any(|module| module.runtime.routes.iter().any(|entry| {
                                entry.public
                                    && entry.prefix == route.prefix
                                    && entry
                                        .service
                                        .as_deref()
                                        .or(module.runtime.service.as_deref())
                                        .unwrap_or(&module.id)
                                        == route.service
                            })),
                        "rute publik {} ({}) hilang dari manifest",
                        route.prefix,
                        route.service
                    );
                }
            }
        }
        let declared: HashSet<String> = builtin()
            .iter()
            .flat_map(|module| module.runtime.services(&module.id))
            .collect();
        let expected: HashSet<String> = postren_shared::MODULE_SERVICES
            .iter()
            .map(|service| (*service).to_string())
            .collect();
        assert_eq!(declared, expected);
    }
}

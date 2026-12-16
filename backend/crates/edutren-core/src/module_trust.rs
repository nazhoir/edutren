//! T-297: aturan tingkat kepercayaan manifest modul.
//!
//! Level 0 = resmi Edutren (boleh embedded), 1 = mitra terverifikasi (harus
//! sidecar berisolasi), 2 = tidak tepercaya (wajib container, tanpa kredensial
//! DB, image bersematan digest, jaringan terbatas). Aturan yang sama tertulis
//! di `docs/system-analysis/specs/module-manifest.schema.json`.

use crate::module_catalog::CatalogManifest;

/// Validasi aturan tingkat kepercayaan; pesan galat menyebut field yang
/// melanggar agar preflight pemasangan dapat menolak dengan alasan jelas.
pub fn validate(manifest: &CatalogManifest) -> Result<(), String> {
    let tier = manifest
        .trust_tier
        .ok_or_else(|| "trust_tier wajib diisi".to_string())?;
    if tier > 2 {
        return Err("trust_tier harus 0, 1, atau 2".to_string());
    }
    let runtime = &manifest.runtime;
    match runtime.model.as_str() {
        "embedded" => {
            if tier != 0 {
                return Err("model embedded hanya untuk trust_tier 0".to_string());
            }
            if runtime.isolation.as_deref() != Some("none") {
                return Err("model embedded wajib isolation none".to_string());
            }
        }
        "sidecar" => {
            if !matches!(
                runtime.isolation.as_deref(),
                Some("os_sandbox") | Some("container")
            ) {
                return Err("sidecar wajib isolation os_sandbox atau container".to_string());
            }
            if !matches!(
                runtime.data_access.as_deref(),
                Some("db_role") | Some("api_only")
            ) {
                return Err("sidecar wajib data_access db_role atau api_only".to_string());
            }
            if runtime.resources.is_none() {
                return Err("sidecar wajib resources".to_string());
            }
            if tier == 2 {
                if runtime.isolation.as_deref() != Some("container") {
                    return Err("trust_tier 2 wajib isolation container".to_string());
                }
                if runtime.data_access.as_deref() != Some("api_only") {
                    return Err("trust_tier 2 wajib data_access api_only".to_string());
                }
                let Some(network) = runtime.network.as_ref() else {
                    return Err("trust_tier 2 wajib network".to_string());
                };
                if !matches!(
                    network.egress_mode.as_deref(),
                    Some("none") | Some("allowlist")
                ) {
                    return Err(
                        "trust_tier 2 wajib network.egress_mode none atau allowlist".to_string()
                    );
                }
                let Some(image) = runtime.image.as_ref() else {
                    return Err("trust_tier 2 wajib image".to_string());
                };
                if !image.reference.as_deref().is_some_and(is_digest_pinned) {
                    return Err(
                        "trust_tier 2 wajib image.reference bersematan @sha256:<64 hex>"
                            .to_string(),
                    );
                }
                if manifest
                    .sharing
                    .as_ref()
                    .is_some_and(|sharing| !sharing.datasets.is_empty())
                {
                    return Err("trust_tier 2 tidak boleh mendeklarasikan sharing".to_string());
                }
            }
        }
        other => return Err(format!("runtime.model '{other}' tidak dikenal")),
    }
    Ok(())
}

/// Gateway hanya menyuntikkan kredensial DB untuk modul tingkat 0/1 dengan
/// akses data `db_role`; tingkat 2 dan `api_only` hanya lewat API gateway.
pub fn database_credentials_allowed(manifest: &CatalogManifest) -> bool {
    manifest.trust_tier.unwrap_or(0) < 2
        && manifest.runtime.data_access.as_deref() != Some("api_only")
}

/// Manifest dengan `runtime.isolation: container` hanya boleh berjalan di
/// container, bukan proses lokal gateway (T-295/T-297).
pub fn requires_container(manifest: &CatalogManifest) -> bool {
    manifest.runtime.isolation.as_deref() == Some("container")
}

/// Runner yang boleh dipakai layanan untuk manifest bertingkat ini.
pub fn runner_allowed(manifest: &CatalogManifest, runner: &str) -> Result<(), String> {
    let tier = manifest.trust_tier.unwrap_or(0);
    if requires_container(manifest) && runner != "CONTAINER" {
        return Err(format!(
            "manifest berisolation container tidak boleh berjalan dengan runner {runner}"
        ));
    }
    match runner {
        "CONTAINER" => Ok(()),
        "PROCESS" if tier < 2 => Ok(()),
        "REMOTE" if tier < 2 => Ok(()),
        _ => Err(format!(
            "trust_tier {tier} tidak boleh berjalan dengan runner {runner}"
        )),
    }
}

fn is_digest_pinned(reference: &str) -> bool {
    reference
        .rsplit_once("@sha256:")
        .is_some_and(|(name, digest)| {
            !name.is_empty()
                && digest.len() == 64
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module_catalog::Runtime;
    use crate::module_catalog::{ImageInfo, NetworkInfo, ResourcesInfo};

    fn manifest(trust_tier: u8, model: &str) -> CatalogManifest {
        serde_json::from_str(&format!(
            r#"{{
                "id": "uji_modul",
                "version": "0.1.0",
                "kind": "domain",
                "publisher": "uji",
                "category": "operations",
                "name": {{ "id": "Uji" }},
                "summary": {{ "id": "Uji" }},
                "trust_tier": {trust_tier},
                "runtime": {{ "model": "{model}", "isolation": "none" }},
                "data": {{ "schema": "m_uji_modul" }}
            }}"#
        ))
        .expect("manifest uji")
    }

    fn tier_two() -> CatalogManifest {
        let mut manifest = manifest(2, "sidecar");
        manifest.runtime = Runtime {
            model: "sidecar".to_string(),
            isolation: Some("container".to_string()),
            data_access: Some("api_only".to_string()),
            resources: Some(ResourcesInfo {
                memory_mb: Some(128),
                ..ResourcesInfo::default()
            }),
            network: Some(NetworkInfo {
                egress_mode: Some("none".to_string()),
                egress_hosts: None,
            }),
            image: Some(ImageInfo {
                reference: Some(format!("registry.local/uji@sha256:{}", "a".repeat(64))),
                signature: None,
            }),
            ..Runtime::default()
        };
        manifest
    }

    #[test]
    fn accepts_valid_tiers_and_rejects_each_violation() {
        assert!(validate(&manifest(0, "embedded")).is_ok());

        let mut missing_tier = manifest(0, "embedded");
        missing_tier.trust_tier = None;
        assert!(validate(&missing_tier).is_err());

        let mut tier0_embedded_isolation = manifest(0, "embedded");
        tier0_embedded_isolation.runtime.isolation = Some("container".to_string());
        assert!(validate(&tier0_embedded_isolation).is_err());

        let tier1_embedded = manifest(1, "embedded");
        assert!(validate(&tier1_embedded).is_err());

        let mut sidecar = manifest(1, "sidecar");
        assert!(validate(&sidecar).is_err());
        sidecar.runtime.isolation = Some("os_sandbox".to_string());
        assert!(validate(&sidecar).is_err());
        sidecar.runtime.data_access = Some("db_role".to_string());
        assert!(validate(&sidecar).is_err());
        sidecar.runtime.resources = Some(ResourcesInfo::default());
        assert!(validate(&sidecar).is_ok());

        let valid = tier_two();
        assert!(validate(&valid).is_ok());

        let mut db_role = tier_two();
        db_role.runtime.data_access = Some("db_role".to_string());
        assert!(validate(&db_role).is_err());

        let mut os_sandbox = tier_two();
        os_sandbox.runtime.isolation = Some("os_sandbox".to_string());
        assert!(validate(&os_sandbox).is_err());

        let mut embedded = tier_two();
        embedded.runtime.model = "embedded".to_string();
        assert!(validate(&embedded).is_err());

        let mut no_network = tier_two();
        no_network.runtime.network = None;
        assert!(validate(&no_network).is_err());

        let mut open_network = tier_two();
        open_network.runtime.network = Some(NetworkInfo {
            egress_mode: Some("admin_configured".to_string()),
            egress_hosts: None,
        });
        assert!(validate(&open_network).is_err());

        let mut no_image = tier_two();
        no_image.runtime.image = None;
        assert!(validate(&no_image).is_err());

        let mut unpinned = tier_two();
        unpinned.runtime.image = Some(ImageInfo {
            reference: Some("registry.local/uji:latest".to_string()),
            signature: None,
        });
        assert!(validate(&unpinned).is_err());

        let mut sharing = tier_two();
        sharing.sharing = Some(crate::module_catalog::SharingInfo {
            datasets: vec![crate::module_catalog::SharingDataset {
                id: "uji.data".to_string(),
                classification: "INTERNAL".to_string(),
                modes: vec!["READ".to_string()],
                default_mode: None,
            }],
        });
        assert!(validate(&sharing).is_err());
    }

    #[test]
    fn credentials_and_runner_follow_trust_tier() {
        assert!(database_credentials_allowed(&manifest(0, "embedded")));
        let two = tier_two();
        assert!(!database_credentials_allowed(&two));
        assert!(runner_allowed(&manifest(0, "embedded"), "PROCESS").is_ok());
        assert!(runner_allowed(&two, "PROCESS").is_err());
        assert!(runner_allowed(&two, "REMOTE").is_err());
        assert!(runner_allowed(&two, "CONTAINER").is_ok());
        // Tier 1 dengan isolation container juga tidak boleh PROCESS.
        let mut tier1 = manifest(1, "sidecar");
        tier1.runtime.isolation = Some("container".to_string());
        tier1.runtime.data_access = Some("db_role".to_string());
        tier1.runtime.resources = Some(ResourcesInfo::default());
        assert!(runner_allowed(&tier1, "PROCESS").is_err());
        assert!(runner_allowed(&tier1, "CONTAINER").is_ok());
    }
}

//! Jalur tetap agen. Semua jalur diturunkan dari nama modul yang sudah
//! divalidasi (`protocol::validate_module`), tidak pernah dari permintaan.

use std::path::{Path, PathBuf};

use crate::protocol::{self, AgentError};

#[derive(Debug, Clone)]
pub struct AgentPaths {
    /// Binary modul, mis. `/usr/lib/postren/modules/postren-mod-academic`.
    pub modules: PathBuf,
    /// Akar drop-in unit, mis. `/etc/systemd/system`.
    pub systemd: PathBuf,
    /// Berkas environment berisi kredensial DB modul.
    pub credentials: PathBuf,
}

impl Default for AgentPaths {
    fn default() -> Self {
        Self {
            modules: PathBuf::from("/usr/lib/postren/modules"),
            systemd: PathBuf::from("/etc/systemd/system"),
            credentials: PathBuf::from("/etc/postren/credentials"),
        }
    }
}

impl AgentPaths {
    pub fn binary(&self, module: &str) -> PathBuf {
        self.modules
            .join(format!("postren-{}", protocol::service(module)))
    }

    pub fn dropin_dir(&self, module: &str) -> PathBuf {
        self.systemd
            .join(format!("{}.service.d", protocol::unit(module)))
    }

    pub fn credential(&self, module: &str) -> PathBuf {
        self.credentials
            .join(format!("{}.env", protocol::service(module)))
    }
}

/// Direktori paket satu versi di repositori terkonfigurasi.
pub fn repository_version(repository: &Path, version: &str) -> Result<PathBuf, AgentError> {
    protocol::validate_version(version)?;
    Ok(repository.join(version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jalur_berada_di_bawah_akar_tetap() {
        let paths = AgentPaths::default();
        assert_eq!(
            paths.binary("academic"),
            PathBuf::from("/usr/lib/postren/modules/postren-mod-academic")
        );
        assert_eq!(
            paths.dropin_dir("time_off"),
            PathBuf::from("/etc/systemd/system/postren-module@mod-time_off.service.d")
        );
        assert_eq!(
            paths.credential("cbt"),
            PathBuf::from("/etc/postren/credentials/mod-cbt.env")
        );
    }

    #[test]
    fn repositori_menolak_versi_traversal() {
        let root = Path::new("/var/lib/postren/packages");
        assert_eq!(
            repository_version(root, "0.1.0").unwrap(),
            PathBuf::from("/var/lib/postren/packages/0.1.0")
        );
        for version in ["../etc", "0.1.0/../../root", "..", ""] {
            assert!(
                repository_version(root, version).is_err(),
                "versi '{version}' seharusnya ditolak"
            );
        }
    }
}

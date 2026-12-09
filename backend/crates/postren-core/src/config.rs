use std::env;
use std::path::PathBuf;

use postren_shared::RuntimeProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    All,
    Api,
    Worker,
    Migrate,
}

/// Modul dijalankan di dalam proses inti (`embedded`) atau sebagai sidecar
/// terpisah yang binary-nya diunduh per modul (`sidecar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulesMode {
    Embedded,
    Sidecar,
}

impl ModulesMode {
    pub fn from_env() -> Self {
        match env::var("POSTREN_MODULES").as_deref() {
            Ok("sidecar") => Self::Sidecar,
            _ => Self::Embedded,
        }
    }
}

impl AppMode {
    pub fn from_env() -> Self {
        match env::var("APP_MODE").as_deref() {
            Ok("api") => Self::Api,
            Ok("worker") => Self::Worker,
            Ok("migrate") => Self::Migrate,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub env: String,
    pub mode: AppMode,
    pub profile: RuntimeProfile,
    pub database_url: String,
    /// Koneksi pemilik skema untuk migrasi. Bila kosong, memakai `database_url`
    /// (mode pengembangan satu role).
    pub migration_database_url: Option<String>,
    pub database_max_connections: u32,
    /// Cek `is_active`/`token_version` per request (T-061). Dimatikan hanya oleh
    /// harness uji yang tidak memakai database.
    pub revalidate_sessions: bool,
    pub jwt_access_secret: String,
    pub jwt_refresh_secret: String,
    /// Ed25519 (hex DER) untuk pernyataan identitas gateway→modul. Gateway memakai
    /// private key; modul hanya memegang public key sehingga tidak perlu `JWT_*`.
    pub module_identity_private_key: Option<String>,
    pub module_identity_public_key: Option<String>,
    pub jwt_access_ttl_secs: i64,
    pub jwt_refresh_ttl_days: i64,
    pub cors_allowed_origins: Vec<String>,
    /// Alamat proxy yang berhak mengisi `X-Forwarded-For` (T-063). Di luar daftar
    /// ini, IP klien diambil dari alamat soket.
    pub trusted_proxies: Vec<std::net::IpAddr>,
    pub modules_mode: ModulesMode,
    pub modules_dir: PathBuf,
    pub module_port_base: u16,
    /// Direktori soket Unix untuk sidecar (produksi). Kosong = TCP loopback.
    pub module_socket_dir: Option<PathBuf>,
    pub module_artifact_base: Option<String>,
    /// Penempatan modul di server lain: `layanan=base_url`, dipisah koma.
    /// Nanti diisi dari registry node oleh modul bridge; hari ini lewat env.
    pub module_nodes: std::collections::HashMap<String, String>,
}

impl AppConfig {
    /// `APP_ENV=production` mematikan dokumentasi API dan mengaktifkan perilaku
    /// produksi lain (mis. Swagger tidak dipasang).
    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }

    pub fn from_env() -> Result<Self, String> {
        if env::var("POSTREN_NO_DOTENV").is_err() {
            let _ = dotenvy::dotenv();
        }

        let host = env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let port = env::var("APP_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL belum dikonfigurasi pada environment".to_string())?;
        let migration_database_url = env::var("MIGRATION_DATABASE_URL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let profile = RuntimeProfile::from_env();
        let database_max_connections = env::var("DATABASE_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(profile.settings().max_db_connections);

        let jwt_access_secret = env::var("JWT_ACCESS_SECRET").unwrap_or_else(|_| {
            "dev_only_access_secret_change_me_at_least_32_bytes_long".to_string()
        });
        let jwt_refresh_secret = env::var("JWT_REFRESH_SECRET").unwrap_or_else(|_| {
            "dev_only_refresh_secret_change_me_at_least_32_bytes_long".to_string()
        });

        let module_identity_private_key = env::var("MODULE_IDENTITY_PRIVATE_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let module_identity_public_key = env::var("MODULE_IDENTITY_PUBLIC_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let jwt_access_ttl_secs = env::var("JWT_ACCESS_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(900);
        let jwt_refresh_ttl_days = env::var("JWT_REFRESH_TTL_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(30);

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        // Hanya proxy ini yang boleh menentukan IP klien lewat X-Forwarded-For.
        let trusted_proxies = env::var("TRUSTED_PROXIES")
            .unwrap_or_else(|_| "127.0.0.1,::1".to_string())
            .split(',')
            .filter_map(|value| value.trim().parse().ok())
            .collect();

        let module_port_base = env::var("POSTREN_MODULE_PORT_BASE")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8100);
        let module_socket_dir = env::var("POSTREN_MODULE_SOCKET_DIR")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let modules_dir = PathBuf::from(
            env::var("POSTREN_MODULES_DIR")
                .unwrap_or_else(|_| "/var/lib/postren/modules".to_string()),
        );
        let module_artifact_base = env::var("POSTREN_MODULE_ARTIFACT_BASE")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty());

        let module_nodes =
            parse_module_nodes(&env::var("POSTREN_MODULE_NODES").unwrap_or_default());

        Ok(Self {
            host,
            port,
            env: app_env,
            mode: AppMode::from_env(),
            profile,
            database_url,
            migration_database_url,
            database_max_connections,
            revalidate_sessions: true,
            jwt_access_secret,
            jwt_refresh_secret,
            module_identity_private_key,
            module_identity_public_key,
            jwt_access_ttl_secs,
            jwt_refresh_ttl_days,
            cors_allowed_origins,
            trusted_proxies,
            modules_mode: ModulesMode::from_env(),
            modules_dir,
            module_port_base,
            module_socket_dir,
            module_artifact_base,
            module_nodes,
        })
    }
}

fn parse_module_nodes(raw: &str) -> std::collections::HashMap<String, String> {
    raw.split(',')
        .filter_map(|entry| entry.split_once('='))
        .map(|(service, base)| {
            (
                service.trim().to_string(),
                base.trim().trim_end_matches('/').to_string(),
            )
        })
        .filter(|(service, base)| !service.is_empty() && !base.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_module_nodes;

    #[test]
    fn parses_module_nodes() {
        let nodes = parse_module_nodes(
            " mod-academic=http://10.0.0.5:8080/ , mod-library=https://lib.node.id ",
        );
        assert_eq!(nodes.get("mod-academic").unwrap(), "http://10.0.0.5:8080");
        assert_eq!(nodes.get("mod-library").unwrap(), "https://lib.node.id");
        assert!(parse_module_nodes("").is_empty());
        assert!(parse_module_nodes("mod-x").is_empty());
    }
}

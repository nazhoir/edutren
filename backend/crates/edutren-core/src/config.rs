use std::env;
use std::path::PathBuf;

use edutren_shared::RuntimeProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    All,
    Api,
    Worker,
    Migrate,
    Seed,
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
        match env::var("EDUTREN_MODULES").as_deref() {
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
            Ok("seed") => Self::Seed,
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
    /// Kunci publik Ed25519 publisher modul (hex) untuk memverifikasi
    /// `index.json` bertanda tangan (T-201). Kosong = jalur lama `.sha256`.
    pub module_artifact_public_key: Option<String>,
    /// Penempatan modul di server lain: `layanan=base_url`, dipisah koma.
    /// Nanti diisi dari registry node oleh modul bridge; hari ini lewat env.
    pub module_nodes: std::collections::HashMap<String, String>,
    /// T-304: soket agen root. Kosong = operasi modul dilakukan proses gateway
    /// sendiri (unduh binary + `ProcessRunner`), bukan lewat `edutren-agent`.
    pub agent_socket: Option<PathBuf>,
    /// T-304: versi paket di repositori offline agen
    /// (`/var/lib/edutren/packages/<versi>`). Kosong = ambil segmen terakhir
    /// `EDUTREN_MODULE_ARTIFACT_BASE`.
    pub module_package_version: Option<String>,
    /// T-081: SMTP kanal email. Bila `smtp_host` kosong, kanal email dilewati
    /// (bukan galat) sehingga instalasi tanpa email tetap berjalan.
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
    /// T-081: kunci server FCM (HTTP legacy) untuk kanal push. Kosong = dilewati.
    pub fcm_server_key: Option<String>,
    /// T-080: jeda polling scheduler dan masa berlaku kunci job.
    pub scheduler_interval_secs: u64,
    pub scheduler_lease_secs: i32,
    /// T-232: kunci bersama reverse proxy untuk melaporkan status penerbitan
    /// sertifikat (`POST /api/v1/internal/domain-tls`). Kosong = callback mati.
    pub proxy_secret: Option<String>,
    /// T-240: `iss` OIDC dan dasar URL discovery SSO. Kosong = `PUBLIC_APP_URL`.
    pub sso_issuer: String,
    /// T-240: kunci penanda tangan Ed25519 (PKCS#8 hex). Kosong = SSO mati (500).
    pub sso_signing_key: Option<String>,
    /// T-240: `kid` JWKS. Kosong = 16 karakter pertama SHA-256 kunci publik.
    pub sso_key_id: Option<String>,
    /// T-242: klien OAuth Google Workspace (rahasia hanya di env).
    pub sso_google_client_id: Option<String>,
    pub sso_google_client_secret: Option<String>,
    /// T-242: klien OAuth Microsoft Entra.
    pub sso_microsoft_client_id: Option<String>,
    pub sso_microsoft_client_secret: Option<String>,
    /// T-242: tenant Entra (`common`, `organizations`, atau ID tenant).
    pub sso_microsoft_tenant: String,
    /// T-242: alihkan seluruh endpoint penyedia ke server uji (CI tanpa internet).
    pub sso_upstream_base_url: Option<String>,
}

impl AppConfig {
    /// `APP_ENV=production` mematikan dokumentasi API dan mengaktifkan perilaku
    /// produksi lain (mis. Swagger tidak dipasang).
    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }

    pub fn from_env() -> Result<Self, String> {
        if env::var("EDUTREN_NO_DOTENV").is_err() {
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

        let module_port_base = env::var("EDUTREN_MODULE_PORT_BASE")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8100);
        let module_socket_dir = env::var("EDUTREN_MODULE_SOCKET_DIR")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let modules_dir = PathBuf::from(
            env::var("EDUTREN_MODULES_DIR")
                .unwrap_or_else(|_| "/var/lib/edutren/modules".to_string()),
        );
        let module_artifact_base = env::var("EDUTREN_MODULE_ARTIFACT_BASE")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty());
        let module_artifact_public_key = env::var("EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let module_nodes =
            parse_module_nodes(&env::var("EDUTREN_MODULE_NODES").unwrap_or_default());
        let agent_socket = optional_env("EDUTREN_AGENT_SOCKET").map(PathBuf::from);
        let module_package_version = optional_env("EDUTREN_MODULE_PACKAGE_VERSION");

        let smtp_host = optional_env("SMTP_HOST");
        let smtp_port = env::var("SMTP_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(587);
        let smtp_username = optional_env("SMTP_USERNAME");
        let smtp_password = optional_env("SMTP_PASSWORD");
        let smtp_from = env::var("SMTP_FROM")
            .unwrap_or_else(|_| "Edutren <no-reply@edutren.local>".to_string());
        let fcm_server_key = optional_env("FCM_SERVER_KEY");
        let scheduler_interval_secs = env::var("SCHEDULER_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(30)
            .max(1);
        let scheduler_lease_secs = env::var("SCHEDULER_LEASE_SECS")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(300)
            .max(30);
        let proxy_secret = optional_env("EDUTREN_PROXY_SECRET");
        let sso_issuer = env::var("EDUTREN_SSO_ISSUER")
            .or_else(|_| env::var("PUBLIC_APP_URL"))
            .unwrap_or_else(|_| "http://localhost:5173".to_string());
        let sso_signing_key = optional_env("EDUTREN_SSO_SIGNING_KEY");
        let sso_key_id = optional_env("EDUTREN_SSO_KEY_ID");
        let sso_google_client_id = optional_env("EDUTREN_SSO_GOOGLE_CLIENT_ID");
        let sso_google_client_secret = optional_env("EDUTREN_SSO_GOOGLE_CLIENT_SECRET");
        let sso_microsoft_client_id = optional_env("EDUTREN_SSO_MICROSOFT_CLIENT_ID");
        let sso_microsoft_client_secret = optional_env("EDUTREN_SSO_MICROSOFT_CLIENT_SECRET");
        let sso_microsoft_tenant = env::var("EDUTREN_SSO_MICROSOFT_TENANT")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "common".to_string());
        let sso_upstream_base_url = optional_env("EDUTREN_SSO_UPSTREAM_BASE_URL");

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
            module_artifact_public_key,
            module_nodes,
            agent_socket,
            module_package_version,
            smtp_host,
            smtp_port,
            smtp_username,
            smtp_password,
            smtp_from,
            fcm_server_key,
            scheduler_interval_secs,
            scheduler_lease_secs,
            proxy_secret,
            sso_issuer,
            sso_signing_key,
            sso_key_id,
            sso_google_client_id,
            sso_google_client_secret,
            sso_microsoft_client_id,
            sso_microsoft_client_secret,
            sso_microsoft_tenant,
            sso_upstream_base_url,
        })
    }
}

fn optional_env(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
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

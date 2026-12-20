use std::env;
use std::path::PathBuf;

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
    pub database_url: String,
    /// Koneksi pemilik skema untuk migrasi. Bila kosong, memakai `database_url`
    /// (mode pengembangan satu role).
    pub migration_database_url: Option<String>,
    pub database_max_connections: u32,
    /// Cek `is_active`/`token_version` per request. Dimatikan hanya oleh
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
    /// Alamat proxy yang berhak mengisi `X-Forwarded-For`. Di luar daftar
    /// ini, IP klien diambil dari alamat soket.
    pub trusted_proxies: Vec<std::net::IpAddr>,
    pub modules_mode: ModulesMode,
    pub modules_dir: PathBuf,
    /// F1.06: direktori berkas privat (KTP, KK, ijazah, nota). Wajib di luar aset web
    /// publik dan hanya dapat dibaca proses gateway. `EDUTREN_PRIVATE_STORAGE_DIR`.
    pub private_storage_dir: PathBuf,
    /// Kunci privat PKCS#8 Ed25519 (hex) untuk menandatangani arsip lembaga (F2.03).
    /// Rahasia: hanya dari env. Kosong = ekspor arsip ditolak.
    pub archive_signing_key: Option<String>,
    /// Kunci publik Ed25519 (hex) untuk memverifikasi arsip lembaga (F2.03/F2.04).
    pub archive_public_key: Option<String>,
    pub module_port_base: u16,
    /// Direktori soket Unix untuk sidecar (produksi). Kosong = TCP loopback.
    pub module_socket_dir: Option<PathBuf>,
    pub module_artifact_base: Option<String>,
    /// Kunci publik Ed25519 publisher modul (hex) untuk memverifikasi
    /// `index.json` bertanda tangan. Kosong = jalur lama `.sha256`.
    pub module_artifact_public_key: Option<String>,
    /// Daftar kunci publik tepercaya `key_id:hex` dipisah koma (F3.08, rotasi kunci).
    /// Diutamakan di atas `module_artifact_public_key`.
    pub module_artifact_keys: Option<String>,
    /// `key_id` yang dicabut, dipisah koma (F3.08). Paket yang ditandatangani kunci ini ditolak.
    pub module_artifact_revoked_keys: Option<String>,
    /// Rahasia induk kredensial DB per modul (F3.05). Bila kosong, proses modul memakai `DATABASE_URL` bersama.
    pub module_db_secret: Option<String>,
    /// Penempatan modul di server lain: `layanan=base_url`, dipisah koma.
    /// Nanti diisi dari registry node oleh modul bridge; hari ini lewat env.
    pub module_nodes: std::collections::HashMap<String, String>,
    /// Soket agen root. Kosong = operasi modul dilakukan proses gateway
    /// sendiri (unduh binary + `ProcessRunner`), bukan lewat `edutren-agent`.
    pub agent_socket: Option<PathBuf>,
    /// Versi paket di repositori offline agen
    /// (`/var/lib/edutren/packages/<versi>`). Kosong = ambil segmen terakhir
    /// `EDUTREN_MODULE_ARTIFACT_BASE`.
    pub module_package_version: Option<String>,
    /// SMTP kanal email. Bila `smtp_host` kosong, kanal email dilewati
    /// (bukan galat) sehingga instalasi tanpa email tetap berjalan.
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
    /// Kunci server FCM (HTTP legacy) untuk kanal push. Kosong = dilewati.
    pub fcm_server_key: Option<String>,
    /// Jeda polling scheduler dan masa berlaku kunci job.
    pub scheduler_interval_secs: u64,
    pub scheduler_lease_secs: i32,
    /// Kunci bersama reverse proxy untuk melaporkan status penerbitan
    /// sertifikat (`POST /api/v1/internal/domain-tls`). Kosong = callback mati.
    pub proxy_secret: Option<String>,
    /// `iss` OIDC dan dasar URL discovery SSO. Kosong = `PUBLIC_APP_URL`.
    pub sso_issuer: String,
    /// Kunci penanda tangan Ed25519 (PKCS#8 hex). Kosong = SSO mati (500).
    pub sso_signing_key: Option<String>,
    /// `kid` JWKS. Kosong = 16 karakter pertama SHA-256 kunci publik.
    pub sso_key_id: Option<String>,
    /// Klien OAuth Google Workspace (rahasia hanya di env).
    pub sso_google_client_id: Option<String>,
    pub sso_google_client_secret: Option<String>,
    /// Klien OAuth Microsoft Entra.
    pub sso_microsoft_client_id: Option<String>,
    pub sso_microsoft_client_secret: Option<String>,
    /// Tenant Entra (`common`, `organizations`, atau ID tenant).
    pub sso_microsoft_tenant: String,
    /// Alihkan seluruh endpoint penyedia ke server uji (CI tanpa internet).
    pub sso_upstream_base_url: Option<String>,
    /// Kunci publik Ed25519 console (base64url/hex 32 byte). Kosong =
    /// verifikasi kriptografis lisensi dimatikan (mode lama, lihat `license.rs`).
    pub license_public_key: Option<String>,
    /// `iss` token lisensi yang diterima.
    pub license_issuer: String,
    /// URL `POST /api/v1/licenses/verify` milik console. Kosong = tanpa
    /// cek status daring (verifikasi luring tetap berjalan).
    pub license_verify_url: Option<String>,
    /// URL `POST /api/v1/licenses/activate`. Kosong = diturunkan dari
    /// `license_verify_url` dengan mengganti akhiran `/verify` menjadi
    /// `/activate`; bila keduanya kosong, ikatan IP tidak ditegakkan.
    pub license_activate_url: Option<String>,
    /// Identitas instalasi yang stabil untuk aktivasi lisensi (`installation_id` console).
    /// Wajib saat aktivasi diaktifkan; tanpa ini aktivasi ditolak (fail closed).
    pub license_installation_id: Option<String>,
    /// `PUBLIC_APP_URL` untuk `domain` aktivasi (host saja).
    pub public_app_url: Option<String>,
    /// IP server yang dikirim saat aktivasi. Kosong = deteksi alamat
    /// keluar otomatis, atau IP yang terlihat oleh console.
    pub license_server_ip: Option<String>,
    /// Masa tenggang tanpa cek status sukses sebelum `UNVERIFIED`.
    pub license_grace_days: i64,
    /// Dashboard Edutren tempat pendaftar membuat token (`EDUTREN_LICENSE_DASHBOARD_URL`,
    /// mis. `https://dash.edutren.com`). Kosong = origin `EDUTREN_LICENSE_VERIFY_URL`.
    pub license_dashboard_url: Option<String>,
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
        if app_env.eq_ignore_ascii_case("production") {
            let issues = production_config_issues(optional_env);
            if !issues.is_empty() {
                return Err(format!(
                    "Konfigurasi produksi tidak valid:\n- {}",
                    issues.join("\n- ")
                ));
            }
        }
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

        let database_max_connections = env::var("DATABASE_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(10);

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
        let private_storage_dir = PathBuf::from(
            env::var("EDUTREN_PRIVATE_STORAGE_DIR")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "/var/lib/edutren/private".to_string()),
        );
        let module_artifact_base = env::var("EDUTREN_MODULE_ARTIFACT_BASE")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty());
        let module_artifact_public_key = env::var("EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let module_artifact_keys = env::var("EDUTREN_MODULE_ARTIFACT_KEYS")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let module_artifact_revoked_keys = env::var("EDUTREN_MODULE_ARTIFACT_REVOKED_KEYS")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let module_db_secret = env::var("EDUTREN_MODULE_DB_SECRET")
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
        let license_public_key = optional_env("EDUTREN_LICENSE_PUBLIC_KEY");
        let license_issuer = env::var("EDUTREN_LICENSE_ISSUER")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| crate::license::DEFAULT_ISSUER.to_string());
        let license_verify_url = optional_env("EDUTREN_LICENSE_VERIFY_URL");
        let license_activate_url = optional_env("EDUTREN_LICENSE_ACTIVATE_URL");
        let license_installation_id = optional_env("EDUTREN_INSTALLATION_ID");
        let public_app_url = optional_env("PUBLIC_APP_URL");
        let license_server_ip = optional_env("EDUTREN_LICENSE_SERVER_IP");
        let license_dashboard_url = optional_env("EDUTREN_LICENSE_DASHBOARD_URL");
        let license_grace_days = env::var("EDUTREN_LICENSE_GRACE_DAYS")
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|value| *value >= 0)
            .unwrap_or(30);

        Ok(Self {
            host,
            port,
            env: app_env,
            mode: AppMode::from_env(),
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
            private_storage_dir,
            archive_signing_key: env::var("EDUTREN_ARCHIVE_SIGNING_KEY")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            archive_public_key: env::var("EDUTREN_ARCHIVE_PUBLIC_KEY")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            module_port_base,
            module_socket_dir,
            module_artifact_base,
            module_artifact_public_key,
            module_artifact_keys,
            module_artifact_revoked_keys,
            module_db_secret,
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
            license_public_key,
            license_issuer,
            license_verify_url,
            license_activate_url,
            license_installation_id,
            public_app_url,
            license_server_ip,
            license_grace_days,
            license_dashboard_url,
        })
    }
}

/// Memeriksa konfigurasi yang wajib benar saat `APP_ENV=production` (F1.01).
/// `get` mengembalikan nilai variabel (sudah di-trim, kosong dianggap tidak ada).
/// Galat hanya menyebut nama variabel, tidak pernah nilainya.
pub fn production_config_issues(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    const DEV_PREFIX: &str = "dev_only_";
    let mut issues = Vec::new();

    for key in ["JWT_ACCESS_SECRET", "JWT_REFRESH_SECRET"] {
        match get(key) {
            None => issues.push(format!("{key} wajib diisi pada APP_ENV=production.")),
            Some(v) if v.starts_with(DEV_PREFIX) => issues.push(format!(
                "{key} masih memakai nilai bawaan pengembangan; ganti dengan rahasia acak."
            )),
            Some(v) if v.len() < 32 => {
                issues.push(format!("{key} harus minimal 32 byte."));
            }
            Some(_) => {}
        }
    }

    for key in [
        "EDUTREN_LICENSE_PUBLIC_KEY",
        "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY",
        "PUBLIC_APP_URL",
    ] {
        if get(key).is_none() {
            issues.push(format!("{key} wajib diisi pada APP_ENV=production."));
        }
    }

    match get("DATABASE_URL") {
        None => issues.push("DATABASE_URL wajib diisi pada APP_ENV=production.".to_string()),
        Some(url) => {
            let user = url
                .split_once("://")
                .map(|(_, rest)| rest)
                .and_then(|rest| rest.split_once('@'))
                .and_then(|(auth, _)| auth.split_once(':').map(|(u, _)| u).or(Some(auth)));
            if matches!(user, Some("postgres")) {
                issues.push(
                    "DATABASE_URL memakai pengguna superuser 'postgres'; gunakan peran aplikasi non-owner."
                        .to_string(),
                );
            }
        }
    }

    match get("CORS_ALLOWED_ORIGINS") {
        None => issues.push(
            "CORS_ALLOWED_ORIGINS wajib diisi pada APP_ENV=production (bawaan localhost tidak boleh dipakai)."
                .to_string(),
        ),
        Some(v) if v.contains("localhost") || v.contains("127.0.0.1") => issues.push(
            "CORS_ALLOWED_ORIGINS masih memuat localhost atau 127.0.0.1 pada APP_ENV=production."
                .to_string(),
        ),
        Some(_) => {}
    }

    issues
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
    use super::{parse_module_nodes, production_config_issues};
    use std::collections::HashMap;

    const GOOD_SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn good_env() -> Vec<(&'static str, String)> {
        vec![
            ("JWT_ACCESS_SECRET", GOOD_SECRET.to_string()),
            ("JWT_REFRESH_SECRET", GOOD_SECRET.to_string()),
            ("EDUTREN_LICENSE_PUBLIC_KEY", "k".to_string()),
            ("EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY", "k".to_string()),
            ("PUBLIC_APP_URL", "https://sekolah.contoh.id".to_string()),
            (
                "DATABASE_URL",
                "postgres://edutren_app:x@db:5432/edutren".to_string(),
            ),
            ("CORS_ALLOWED_ORIGINS", "https://erp.contoh.id".to_string()),
        ]
    }

    fn env_from(pairs: &[(&'static str, String)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    #[test]
    fn production_accepts_complete_config() {
        assert!(production_config_issues(env_from(&good_env())).is_empty());
    }

    #[test]
    fn production_rejects_default_or_short_jwt_secret() {
        let mut vars = good_env();
        vars[0].1 = "dev_only_access_secret_change_me_at_least_32_bytes_long".to_string();
        let issues = production_config_issues(env_from(&vars));
        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("JWT_ACCESS_SECRET"));
        assert!(!issues[0].contains("dev_only"));

        let mut short = good_env();
        short[1].1 = "abc".to_string();
        let issues = production_config_issues(env_from(&short));
        assert!(issues.iter().any(|m| m.contains("JWT_REFRESH_SECRET")));
    }

    #[test]
    fn production_requires_public_keys_and_public_url() {
        let vars: Vec<_> = good_env()
            .into_iter()
            .filter(|(k, _)| {
                !matches!(
                    *k,
                    "EDUTREN_LICENSE_PUBLIC_KEY"
                        | "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY"
                        | "PUBLIC_APP_URL"
                )
            })
            .collect();
        let issues = production_config_issues(env_from(&vars));
        assert_eq!(issues.len(), 3);
        assert!(
            issues
                .iter()
                .any(|m| m.contains("EDUTREN_LICENSE_PUBLIC_KEY"))
        );
        assert!(
            issues
                .iter()
                .any(|m| m.contains("EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY"))
        );
        assert!(issues.iter().any(|m| m.contains("PUBLIC_APP_URL")));
    }

    #[test]
    fn production_rejects_superuser_database_and_localhost_cors() {
        let mut vars = good_env();
        vars[5].1 = "postgres://postgres:rahasia@db:5432/edutren".to_string();
        vars[6].1 = "http://localhost:5173".to_string();
        let issues = production_config_issues(env_from(&vars));
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().any(|m| m.contains("superuser")));
        assert!(issues.iter().any(|m| m.contains("CORS_ALLOWED_ORIGINS")));
        assert!(!issues.iter().any(|m| m.contains("rahasia")));
    }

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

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

/// Modules run inside the core process (`embedded`) or as a separate
/// sidecar whose binary is downloaded per module (`sidecar`).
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
    /// Schema owner connection for migrations. When empty, `database_url` is used
    /// (single-role development mode).
    pub migration_database_url: Option<String>,
    pub database_max_connections: u32,
    /// Per-request `is_active`/`token_version` check. Only turned off by
    /// test harnesses that do not use a database.
    pub revalidate_sessions: bool,
    pub jwt_access_secret: String,
    pub jwt_refresh_secret: String,
    /// Ed25519 (hex DER) for gateway→module identity assertions. The gateway uses the
    /// private key; modules only hold the public key so they do not need `JWT_*`.
    pub module_identity_private_key: Option<String>,
    pub module_identity_public_key: Option<String>,
    pub jwt_access_ttl_secs: i64,
    pub jwt_refresh_ttl_days: i64,
    pub cors_allowed_origins: Vec<String>,
    /// Proxies allowed to set `X-Forwarded-For`: addresses or CIDR ranges (a container network
    /// hands out a new address on every deploy). Outside this list, the client IP is taken from
    /// the socket address.
    pub trusted_proxies: Vec<ipnet::IpNet>,
    pub modules_mode: ModulesMode,
    pub modules_dir: PathBuf,
    /// F1.06: private file directory (KTP, KK, diplomas, receipts). Must be outside the public
    /// web assets and readable only by the gateway process. `EDUTREN_PRIVATE_STORAGE_DIR`.
    pub private_storage_dir: PathBuf,
    /// Ed25519 PKCS#8 private key (hex) for signing institution archives (F2.03).
    /// Secret: from env only. Empty = archive export is rejected.
    pub archive_signing_key: Option<String>,
    /// Ed25519 public key (hex) for verifying institution archives (F2.03/F2.04).
    pub archive_public_key: Option<String>,
    pub module_port_base: u16,
    /// Unix socket directory for sidecars (production). Empty = loopback TCP.
    pub module_socket_dir: Option<PathBuf>,
    pub module_artifact_base: Option<String>,
    /// Module publisher Ed25519 public key (hex) for verifying the
    /// signed `index.json`. Empty = legacy `.sha256` path.
    pub module_artifact_public_key: Option<String>,
    /// Comma-separated list of trusted public keys `key_id:hex` (F3.08, key rotation).
    /// Takes precedence over `module_artifact_public_key`.
    pub module_artifact_keys: Option<String>,
    /// Comma-separated revoked `key_id`s (F3.08). Packages signed with these keys are rejected.
    pub module_artifact_revoked_keys: Option<String>,
    /// Master secret for per-module DB credentials (F3.05). When empty, module processes use the shared `DATABASE_URL`.
    pub module_db_secret: Option<String>,
    /// Module placement on other servers: `service=base_url`, comma-separated.
    /// Later filled from the node registry by the bridge module; today through env.
    pub module_nodes: std::collections::HashMap<String, String>,
    /// Root agent socket. Empty = module operations are done by the gateway process
    /// itself (binary download + `ProcessRunner`), not through `edutren-agent`.
    pub agent_socket: Option<PathBuf>,
    /// Package version in the agent's offline repository
    /// (`/var/lib/edutren/packages/<version>`). Empty = take the last segment of
    /// `EDUTREN_MODULE_ARTIFACT_BASE`.
    pub module_package_version: Option<String>,
    /// Email channel SMTP. When `smtp_host` is empty, the email channel is skipped
    /// (not an error) so installations without email keep running.
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
    /// Expo push service, which reaches Android (FCM) and iOS (APNs) for the mobile app.
    /// `EDUTREN_PUSH_URL` replaces it in tests.
    pub push_url: String,
    /// Only needed when the Expo project enforces push security (`EXPO_ACCESS_TOKEN`).
    pub expo_access_token: Option<String>,
    /// Scheduler polling interval and job lock lifetime.
    pub scheduler_interval_secs: u64,
    pub scheduler_lease_secs: i32,
    /// Shared reverse proxy key for reporting certificate issuance
    /// status (`POST /api/v1/internal/domain-tls`). Empty = callback disabled.
    pub proxy_secret: Option<String>,
    /// OIDC `iss` and the SSO discovery base URL. Empty = `PUBLIC_APP_URL`.
    pub sso_issuer: String,
    /// Ed25519 signing key (PKCS#8 hex). Empty = SSO is off (500).
    pub sso_signing_key: Option<String>,
    /// JWKS `kid`. Empty = the first 16 characters of the public key's SHA-256.
    pub sso_key_id: Option<String>,
    /// Google Workspace OAuth client (secrets only in env).
    pub sso_google_client_id: Option<String>,
    pub sso_google_client_secret: Option<String>,
    /// Klien OAuth Microsoft Entra.
    pub sso_microsoft_client_id: Option<String>,
    pub sso_microsoft_client_secret: Option<String>,
    /// Tenant Entra (`common`, `organizations`, atau ID tenant).
    pub sso_microsoft_tenant: String,
    /// Edutren dashboard/API OIDC client (from `edutren-website`).
    pub sso_edutren_client_id: Option<String>,
    pub sso_edutren_client_secret: Option<String>,
    /// Redirect all provider endpoints to a test server (CI without internet).
    pub sso_upstream_base_url: Option<String>,
    /// Redirect Google Admin SDK calls to a test server (CI without internet).
    pub google_api_base_url: Option<String>,
    /// Replaces the addresses of Midtrans, Xendit, and DOKU in tests. Refused in production.
    pub payment_api_base_url: Option<String>,
    /// Seals secrets that modules store. Only set in a module process: the gateway passes a key
    /// of that module there, because modules never receive `JWT_*` (see `secret_box`).
    pub module_secret_key: Option<String>,
    /// Edutren dashboard Ed25519 public key (PASERK `k4.public.…`, base64url or hex,
    /// 32 bytes). Empty = cryptographic license verification disabled (lenient mode
    /// outside production, see `license.rs`).
    pub license_public_key: Option<String>,
    /// Expected license token `iss` (`EDUTREN_LICENSE_ISSUER`). Empty = not compared;
    /// the signature proves the origin of the token.
    pub license_issuer: Option<String>,
    /// `POST /v1/licenses/activate` URL (`activate_url` in the configuration file).
    /// Empty = activation and the daily report are skipped.
    pub license_activate_url: Option<String>,
    /// Stable installation identity for license activation (console `installation_id`).
    /// Required when activation is enabled; without it activation is rejected (fail closed).
    pub license_installation_id: Option<String>,
    /// `PUBLIC_APP_URL` untuk `domain` aktivasi (host saja).
    pub public_app_url: Option<String>,
    /// Edutren dashboard where applicants create tokens (`dashboard_url` in the
    /// configuration file, e.g. `https://dash.edutren.com`).
    pub license_dashboard_url: Option<String>,
    /// Updating from the web (K-124).
    pub update: crate::system_update::UpdateSettings,
}

impl AppConfig {
    /// `APP_ENV=production` turns off API documentation and enables other production
    /// behavior (e.g. Swagger is not mounted).
    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }

    /// Whether `X-Forwarded-For` from this peer may be believed (`TRUSTED_PROXIES`).
    pub fn trusts_proxy(&self, peer: std::net::IpAddr) -> bool {
        in_networks(&self.trusted_proxies, peer)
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

        // Only these proxies may set the client IP through X-Forwarded-For.
        let trusted_proxies = parse_trusted_proxies(
            &env::var("TRUSTED_PROXIES").unwrap_or_else(|_| "127.0.0.1,::1".to_string()),
        );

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
        let push_url = optional_env("EDUTREN_PUSH_URL")
            .unwrap_or_else(|| "https://exp.host/--/api/v2/push/send".to_string());
        let expo_access_token = optional_env("EXPO_ACCESS_TOKEN");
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
        // A wrong key would only show up later as a mobile app that cannot load anything.
        if let Some(key) = sso_signing_key.as_deref() {
            edutren_auth::jws::parse_signing_key(key)?;
        }
        let sso_key_id = optional_env("EDUTREN_SSO_KEY_ID");
        let sso_google_client_id = optional_env("EDUTREN_SSO_GOOGLE_CLIENT_ID");
        let sso_google_client_secret = optional_env("EDUTREN_SSO_GOOGLE_CLIENT_SECRET");
        let sso_microsoft_client_id = optional_env("EDUTREN_SSO_MICROSOFT_CLIENT_ID");
        let sso_microsoft_client_secret = optional_env("EDUTREN_SSO_MICROSOFT_CLIENT_SECRET");
        let sso_microsoft_tenant = env::var("EDUTREN_SSO_MICROSOFT_TENANT")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "common".to_string());
        let sso_edutren_client_id = optional_env("EDUTREN_SSO_EDUTREN_CLIENT_ID");
        let sso_edutren_client_secret = optional_env("EDUTREN_SSO_EDUTREN_CLIENT_SECRET");
        let sso_upstream_base_url = optional_env("EDUTREN_SSO_UPSTREAM_BASE_URL");
        let google_api_base_url = optional_env("EDUTREN_GOOGLE_API_BASE_URL");
        let payment_api_base_url = optional_env("EDUTREN_PAYMENT_API_BASE_URL");
        let module_secret_key = optional_env(crate::secret_box::KEY_ENV);
        let license_public_key = optional_env("EDUTREN_LICENSE_PUBLIC_KEY");
        let license_issuer = optional_env("EDUTREN_LICENSE_ISSUER");
        // License service settings live in the configuration file
        // (`/etc/edutren/edutren.toml`); a non-empty environment variable still wins.
        let file = crate::config_file::load()?;
        let license_activate_url =
            optional_env("EDUTREN_LICENSE_ACTIVATE_URL").or(file.license_activate_url);
        let license_installation_id =
            optional_env("EDUTREN_INSTALLATION_ID").or(file.installation_id);
        let public_app_url = optional_env("PUBLIC_APP_URL");
        let license_dashboard_url =
            optional_env("EDUTREN_LICENSE_DASHBOARD_URL").or(file.license_dashboard_url);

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
            push_url,
            expo_access_token,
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
            sso_edutren_client_id,
            sso_edutren_client_secret,
            sso_upstream_base_url,
            google_api_base_url,
            payment_api_base_url,
            module_secret_key,
            license_public_key,
            license_issuer,
            license_activate_url,
            license_installation_id,
            public_app_url,
            license_dashboard_url,
            update: crate::system_update::UpdateSettings::from_lookup(optional_env),
        })
    }
}

/// Reads `TRUSTED_PROXIES`: comma-separated addresses or CIDR ranges.
fn parse_trusted_proxies(value: &str) -> Vec<ipnet::IpNet> {
    value
        .split(',')
        .map(str::trim)
        .filter_map(|entry| {
            entry
                .parse()
                .ok()
                .or_else(|| entry.parse::<std::net::IpAddr>().ok().map(Into::into))
        })
        .collect()
}

fn in_networks(networks: &[ipnet::IpNet], ip: std::net::IpAddr) -> bool {
    let ip = ip.to_canonical();
    networks.iter().any(|network| network.contains(&ip))
}

/// Checks configuration that must be correct when `APP_ENV=production` (F1.01).
/// `get` returns the variable's value (already trimmed; empty counts as missing).
/// Errors only name the variable, never its value.
pub fn production_config_issues(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    const DEV_PREFIX: &str = "dev_only_";
    // Older compose files wrote `${NAME:?NAME wajib diisi}`. Coolify saves that message as the
    // value, which gives every such installation the same publicly known secret.
    const HINT_TEXT: &str = "wajib diisi";
    let mut issues = Vec::new();

    for key in [
        "JWT_ACCESS_SECRET",
        "JWT_REFRESH_SECRET",
        "EDUTREN_MODULE_DB_SECRET",
        "EDUTREN_LICENSE_PUBLIC_KEY",
        "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY",
        "PUBLIC_APP_URL",
    ] {
        if get(key).is_some_and(|value| value.contains(HINT_TEXT)) {
            issues.push(format!(
                "{key} masih berisi teks petunjuk, bukan nilai sebenarnya; isi dengan nilai asli."
            ));
        }
    }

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
    if get("PUBLIC_APP_URL").is_some_and(|v| !v.contains(HINT_TEXT) && !is_http_address(&v)) {
        issues.push(
            "PUBLIC_APP_URL harus alamat lengkap yang diawali https:// (contoh https://erp.sekolah.sch.id)."
                .to_string(),
        );
    }

    // A test address would receive what is signed with the schools' Google and payment keys.
    for name in [
        "EDUTREN_GOOGLE_API_BASE_URL",
        "EDUTREN_PAYMENT_API_BASE_URL",
    ] {
        if get(name).is_some() {
            issues.push(format!(
                "{name} hanya untuk pengujian; hapus pada APP_ENV=production."
            ));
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

fn is_http_address(value: &str) -> bool {
    value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .is_some_and(|host| !host.is_empty() && !host.contains(char::is_whitespace))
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
    use super::{in_networks, parse_module_nodes, parse_trusted_proxies, production_config_issues};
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
    fn trusted_proxies_accept_addresses_and_ranges() {
        let trusted = |list: &str, ip: &str| {
            in_networks(&parse_trusted_proxies(list), ip.parse().expect("ip uji"))
        };
        let docker = "127.0.0.1, ::1,172.16.0.0/12,bukan-alamat,fc00::/7";
        for ip in [
            "127.0.0.1",
            "::1",
            "172.18.0.4",
            "::ffff:172.18.0.4",
            "fd00::7",
        ] {
            assert!(trusted(docker, ip), "{ip}");
        }
        for ip in ["127.0.0.2", "172.32.0.1", "203.0.113.7", "2001:db8::1"] {
            assert!(!trusted(docker, ip), "{ip}");
        }
        assert!(!trusted("", "127.0.0.1"));
    }

    #[test]
    fn production_accepts_complete_config() {
        assert!(production_config_issues(env_from(&good_env())).is_empty());
    }

    #[test]
    fn production_rejects_hint_text_left_as_a_value() {
        for key in [
            "JWT_ACCESS_SECRET",
            "JWT_REFRESH_SECRET",
            "EDUTREN_LICENSE_PUBLIC_KEY",
            "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY",
            "PUBLIC_APP_URL",
            "EDUTREN_MODULE_DB_SECRET",
        ] {
            let mut vars: Vec<_> = good_env().into_iter().filter(|(k, _)| *k != key).collect();
            vars.push((key, format!("{key} wajib diisi (minimal 32 karakter)")));
            let issues = production_config_issues(env_from(&vars));
            assert_eq!(issues.len(), 1, "{key}: {issues:?}");
            assert!(issues[0].starts_with(key), "{issues:?}");
            assert!(issues[0].contains("teks petunjuk"), "{issues:?}");
        }
    }

    #[test]
    fn production_rejects_a_public_address_without_scheme() {
        for value in ["erp.sekolah.sch.id", "https://", "https://erp sekolah"] {
            let mut vars = good_env();
            vars[4].1 = value.to_string();
            let issues = production_config_issues(env_from(&vars));
            assert_eq!(issues.len(), 1, "{value}: {issues:?}");
            assert!(issues[0].starts_with("PUBLIC_APP_URL"), "{issues:?}");
        }
        let mut vars = good_env();
        vars[4].1 = "http://192.168.1.10:3000/".to_string();
        assert!(production_config_issues(env_from(&vars)).is_empty());
    }

    #[test]
    fn production_rejects_test_addresses() {
        for name in [
            "EDUTREN_GOOGLE_API_BASE_URL",
            "EDUTREN_PAYMENT_API_BASE_URL",
        ] {
            let mut env = good_env();
            env.push((name, "http://127.0.0.1:1".into()));
            let issues = production_config_issues(env_from(&env));
            assert_eq!(issues.len(), 1);
            assert!(issues[0].contains(name));
        }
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

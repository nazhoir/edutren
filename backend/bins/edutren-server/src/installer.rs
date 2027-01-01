//! One-command installer for Ubuntu/Debian: `edutren-server install`.
//!
//! Sets up PostgreSQL, the system user, the environment file, systemd units,
//! and (when present) the Node web service. Module binaries are downloaded later
//! through the module panel and activated by restarting the service.
//!
//! The `/setup` page is opened through the server IP (`HOST=0.0.0.0:3000`); the domain and
//! subdomain are pointed after the first admin is created, then `install --domain …`
//! is run again to move the web `ORIGIN` and the API CORS.

#[cfg(unix)]
pub fn run() -> anyhow::Result<()> {
    unix_install::run(unix_install::parse_args()?)
}

#[cfg(not(unix))]
pub fn run() -> anyhow::Result<()> {
    anyhow::bail!("Pemasang ini hanya untuk Linux (Ubuntu/Debian).")
}

/// Lets the service user read `/etc/edutren/edutren.toml`: the folder becomes
/// `root:edutren 0750` and a missing file is created with the release defaults. Used by
/// `install` and by `upgrade`, because servers installed before the configuration file
/// existed have `/etc/edutren` owned by `root:root`.
#[cfg(unix)]
pub fn ensure_config_access() -> anyhow::Result<()> {
    unix_install::ensure_config_access()
}

#[cfg(unix)]
mod unix_install {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    const ENV_FILE: &str = "/etc/edutren/edutren.env";
    const CONFIG_FILE: &str = edutren_core::config_file::DEFAULT_PATH;
    const BIN_PATH: &str = "/usr/local/bin/edutren-server";
    const MODULES_DIR: &str = "/var/lib/edutren/modules";
    const WEB_DIR: &str = "/opt/edutren/web";

    const USAGE: &str =
        "pemakaian: edutren-server install [--domain http://IP-SERVER:3000 | https://domain.anda]
       [--license-public-key KUNCI]
       [--license-activate-url https://api.edutren.com/v1/licenses/activate]
       [--module-public-key KUNCI]
       [--repair | --fresh]
       [--reset-db]";

    const DEFAULT_LICENSE_PUBLIC_KEY_URL: &str = "https://api.edutren.com/v1/licenses/public-key";

    /// Options of `edutren-server install`.
    ///
    /// `--domain` sets the web service `ORIGIN`, the API `CORS_ALLOWED_ORIGINS`, and
    /// `PUBLIC_APP_URL` (base URL of document verification QR codes). Without it the
    /// installer uses `http://<public-IP>:3000` so the `/setup` page can be opened from
    /// another machine before the domain/subdomain is pointed. A value that does not match
    /// the browser origin makes login/forms fail with `CSRF_ORIGIN_MISMATCH`.
    ///
    /// `--repair` (alias `--fresh`) overwrites existing configuration, env file,
    /// credentials, and systemd units from scratch. With `--reset-db` it also drops and
    /// recreates the PostgreSQL `edutren` database.
    ///
    /// Default license/package keys are embedded when the official release is built
    /// (`EDUTREN_DEFAULT_*`); the options here override them.
    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct InstallArgs {
        pub domain: Option<String>,
        pub license_public_key: Option<String>,
        pub license_activate_url: Option<String>,
        pub module_public_key: Option<String>,
        pub repair: bool,
        pub reset_db: bool,
    }

    pub fn parse_args() -> anyhow::Result<InstallArgs> {
        parse_args_from(std::env::args().skip(2))
    }

    fn parse_args_from(args: impl IntoIterator<Item = String>) -> anyhow::Result<InstallArgs> {
        let mut out = InstallArgs::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg == "--help" || arg == "-h" {
                anyhow::bail!(USAGE);
            }
            if arg == "--repair" || arg == "--fresh" {
                out.repair = true;
                continue;
            }
            if arg == "--reset-db" {
                out.reset_db = true;
                continue;
            }
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => {
                    (flag.to_string(), Some(value.to_string()))
                }
                _ => (arg.clone(), None),
            };
            let value = match inline {
                Some(value) => value,
                None => args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("{flag} butuh nilai\n{USAGE}"))?,
            };
            match flag.as_str() {
                "--domain" | "--public-url" => out.domain = Some(normalize_domain(&value)?),
                "--license-public-key" => {
                    out.license_public_key = Some(normalize_license_key(&value, &flag)?)
                }
                "--license-activate-url" => {
                    out.license_activate_url = Some(normalize_domain(&value)?)
                }
                "--module-public-key" => {
                    out.module_public_key = Some(normalize_key(&value, &flag)?)
                }
                _ => anyhow::bail!("argumen tidak dikenal: {arg}\n{USAGE}"),
            }
        }
        if out.reset_db && !out.repair {
            anyhow::bail!("--reset-db hanya boleh dipakai bersama --repair atau --fresh\n{USAGE}");
        }
        Ok(out)
    }

    /// Ed25519 public key in hex or base64url (the formats the gateway accepts).
    fn normalize_key(raw: &str, flag: &str) -> anyhow::Result<String> {
        let value = raw.trim();
        let valid = !value.is_empty()
            && value.len() <= 128
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !valid {
            anyhow::bail!("{flag}: kunci publik harus hex atau base64url tanpa spasi");
        }
        Ok(value.to_string())
    }

    /// Ed25519 license public key in PASERK (`k4.public.…`), base64url, or hex.
    fn normalize_license_key(raw: &str, flag: &str) -> anyhow::Result<String> {
        let value = raw.trim();
        let body = value.strip_prefix("k4.public.").unwrap_or(value);
        let valid = !body.is_empty()
            && value.len() <= 160
            && body
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !valid {
            anyhow::bail!(
                "{flag}: kunci publik lisensi harus PASERK (k4.public.…), hex, atau base64url tanpa spasi"
            );
        }
        Ok(value.to_string())
    }

    /// Extracts the license public key from `GET /v1/licenses/public-key`, preferring
    /// the key marked `"status": "active"`.
    fn extract_license_public_key_from_json(body: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(body).ok()?;
        if let Some(keys) = value.get("keys").and_then(serde_json::Value::as_array) {
            let active = keys
                .iter()
                .find(|entry| {
                    entry.get("status").and_then(serde_json::Value::as_str) == Some("active")
                })
                .or_else(|| keys.first());
            if let Some(key) = active
                .and_then(|entry| {
                    entry
                        .get("paserk")
                        .or_else(|| entry.get("public_key"))
                        .or_else(|| entry.get("key"))
                })
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(key.to_string());
            }
        }
        for field in ["paserk", "public_key", "key"] {
            if let Some(key) = value
                .get(field)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(key.to_string());
            }
        }
        None
    }

    /// Derives `.../v1/licenses/public-key` from an `activate_url` when possible.
    fn public_key_url_from_activate(activate_url: &str) -> String {
        let trimmed = activate_url.trim().trim_end_matches('/');
        if let Some(base) = trimmed.strip_suffix("/activate") {
            format!("{base}/public-key")
        } else {
            DEFAULT_LICENSE_PUBLIC_KEY_URL.to_string()
        }
    }

    /// Fetches the Edutren license public key automatically so users do not have to
    /// supply it manually when the server can reach the official license service.
    fn fetch_license_public_key(activate_url: &str) -> Option<String> {
        let url = if activate_url.trim().is_empty() {
            DEFAULT_LICENSE_PUBLIC_KEY_URL.to_string()
        } else {
            public_key_url_from_activate(activate_url)
        };
        let output = Command::new("curl")
            .args(["-fsS", "--max-time", "10", &url])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let body = String::from_utf8_lossy(&output.stdout);
        extract_license_public_key_from_json(&body)
    }

    /// License/package env values written by the installer: command-line options, then
    /// the official release defaults embedded at build time.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct KeySettings {
        license_public_key: String,
        license_activate_url: String,
        module_public_key: String,
    }

    fn key_settings(args: &InstallArgs) -> KeySettings {
        let pick = |flag: &Option<String>, default: Option<&'static str>| {
            flag.clone()
                .or_else(|| default.map(str::to_string))
                .unwrap_or_default()
        };
        KeySettings {
            license_public_key: pick(
                &args.license_public_key,
                option_env!("EDUTREN_DEFAULT_LICENSE_PUBLIC_KEY"),
            ),
            license_activate_url: pick(
                &args.license_activate_url,
                option_env!("EDUTREN_DEFAULT_LICENSE_ACTIVATE_URL"),
            ),
            module_public_key: pick(
                &args.module_public_key,
                option_env!("EDUTREN_DEFAULT_MODULE_ARTIFACT_PUBLIC_KEY"),
            ),
        }
    }

    /// Origin the browser uses during setup: the public server IP first.
    ///
    /// The domain/subdomain is usually pointed only **after** setup finishes, so the
    /// installer default is `http://<public-IP>:3000` so the `/setup` page can be
    /// opened from another machine. Cloud VMs (e.g. EC2) often only list a private VPC IP
    /// in `hostname -I`, so public IP lookup runs first. A wrong value makes login/forms
    /// fail with `CSRF_ORIGIN_MISMATCH`.
    fn default_origin(candidates: &[String]) -> String {
        match candidates.first() {
            Some(ip) => format!("http://{ip}:3000"),
            None => "http://127.0.0.1:3000".to_string(),
        }
    }

    /// True when `ip` is a globally routable public IPv4 address (not loopback, private
    /// RFC1918, link-local, CGNAT, documentation, multicast, broadcast, or unspecified).
    fn is_public_ipv4(ip: std::net::Ipv4Addr) -> bool {
        let octets = ip.octets();
        let is_cgnat = octets[0] == 100 && (64..=127).contains(&octets[1]);
        let is_doc = (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
            || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
            || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113);
        !(ip.is_private()
            || ip.is_loopback()
            || ip.is_link_local()
            || ip.is_broadcast()
            || ip.is_multicast()
            || ip.is_unspecified()
            || is_cgnat
            || is_doc)
    }

    /// Orders candidate IPs with public IPv4 addresses first, deduplicated.
    fn merge_server_ips(external_public: Option<String>, local: Vec<String>) -> Vec<String> {
        let mut out = Vec::new();
        let mut push_unique = |ip: String| {
            if !out.contains(&ip) {
                out.push(ip);
            }
        };
        if let Some(ip) = external_public
            && ip.parse::<std::net::Ipv4Addr>().is_ok_and(is_public_ipv4)
        {
            push_unique(ip);
        }
        for ip in &local {
            if ip.parse::<std::net::Ipv4Addr>().is_ok_and(is_public_ipv4) {
                push_unique(ip.clone());
            }
        }
        for ip in local {
            if ip
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|addr| !addr.is_loopback() && !addr.is_link_local())
            {
                push_unique(ip);
            }
        }
        out
    }

    /// Queries external IP echo services for the server's public IPv4 address.
    fn detect_public_ip() -> Option<String> {
        for url in [
            "https://api.ipify.org",
            "https://checkip.amazonaws.com",
            "https://ifconfig.me/ip",
        ] {
            let Ok(output) = Command::new("curl")
                .args(["-4", "-fsS", "--max-time", "4", url])
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.parse::<std::net::Ipv4Addr>().is_ok_and(is_public_ipv4) {
                return Some(text);
            }
        }
        None
    }

    /// Non-loopback IPv4 addresses for the server, with the public IPv4 first.
    fn server_ips() -> Vec<String> {
        let local = Command::new("hostname")
            .arg("-I")
            .output()
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .split_whitespace()
                    .filter(|candidate| candidate.parse::<std::net::Ipv4Addr>().is_ok())
                    .filter(|candidate| {
                        !candidate.starts_with("127.") && !candidate.starts_with("169.254.")
                    })
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let has_local_public = local
            .iter()
            .any(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok_and(is_public_ipv4));
        let external = if has_local_public {
            None
        } else {
            detect_public_ip()
        };
        merge_server_ips(external, local)
    }

    fn normalize_domain(raw: &str) -> anyhow::Result<String> {
        let value = raw.trim().trim_end_matches('/').to_string();
        let bare = value
            .strip_prefix("https://")
            .or_else(|| value.strip_prefix("http://"))
            .ok_or_else(|| {
                anyhow::anyhow!("alamat harus diawali http:// atau https:// (diterima: {value})")
            })?;
        if bare.is_empty() || bare.contains(char::is_whitespace) {
            anyhow::bail!("alamat tidak valid: {value}");
        }
        Ok(value)
    }

    pub fn run(args: InstallArgs) -> anyhow::Result<()> {
        let domain = args.domain.clone();
        let mut keys = key_settings(&args);
        if !cfg!(target_os = "linux") {
            anyhow::bail!("Pemasang ini hanya untuk Linux (Ubuntu/Debian).");
        }
        require_root()?;
        // Only an env file that asks for sidecar modules conflicts with an embedded
        // binary; a fresh env file is written for the binary's own mode.
        if cfg!(feature = "embedded")
            && Path::new(ENV_FILE).exists()
            && env_value(ENV_FILE, "EDUTREN_MODULES")? == "sidecar"
        {
            println!(
                "PERINGATAN: {ENV_FILE} memakai EDUTREN_MODULES=sidecar, tetapi binary ini memuat modul embedded. Ganti ke EDUTREN_MODULES=embedded, atau pasang build --no-default-features untuk mode sidecar."
            );
        }
        let exe = std::env::current_exe()?;

        if args.repair {
            // Stop running services before overwriting binaries, config, or resetting the DB.
            let _ = Command::new("systemctl")
                .args(["stop", "edutren-web", "edutren"])
                .status();
            println!(
                "Mode repair / reinstall: menimpa konfigurasi, env, biner, dan unit systemd dari awal."
            );
        }

        install_binary(&exe)?;
        create_layout()?;
        ensure_postgres()?;

        let fresh = !Path::new(ENV_FILE).exists() || args.repair;
        // Origin the browser uses. Priority: `--domain`, then the existing env file
        // (unless `--repair`), then the server public IP so `/setup` can be opened
        // before the domain/subdomain is pointed.
        let candidates = if domain.is_none() {
            server_ips()
        } else {
            Vec::new()
        };
        let (origin, origin_source) = match &domain {
            Some(value) => (value.clone(), "opsi --domain"),
            None if fresh => (default_origin(&candidates), "deteksi IP publik server"),
            None => match env_origin(ENV_FILE)? {
                Some(value) => (value, "berkas env yang sudah ada"),
                None => (default_origin(&candidates), "deteksi IP publik server"),
            },
        };
        if domain.is_none() {
            if candidates.is_empty() {
                println!(
                    "PERINGATAN: IP publik server tidak terdeteksi; ORIGIN memakai {origin}. Buka /setup dari\nmesin ini saja, atau jalankan ulang: edutren-server install --domain http://IP-PUBLIK:3000"
                );
            } else {
                println!(
                    "Alamat yang bisa dipakai membuka /setup: {}",
                    candidates
                        .iter()
                        .map(|ip| format!("http://{ip}:3000"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                println!(
                    "Origin aktif: {origin}. Bila bukan alamat itu yang dipakai, jalankan ulang:\n  edutren-server install --domain http://IP-PUBLIK:3000"
                );
            }
        }

        write_config_file(&keys, &args)?;
        // Auto-fetch the official license public key when it is still missing so users
        // only need to paste their license token at /setup.
        if keys.license_public_key.is_empty()
            && (fresh || env_value(ENV_FILE, "EDUTREN_LICENSE_PUBLIC_KEY")?.is_empty())
            && let Some(fetched) = fetch_license_public_key(&keys.license_activate_url)
        {
            println!("Kunci publik lisensi diambil otomatis dari layanan Edutren.");
            keys.license_public_key = fetched;
        }

        // Credentials are always known: created on fresh install or `--repair`, or read
        // (and backfilled if missing) from the existing env file on safe reinstalls.
        let (app_password, migration_password) = if fresh {
            let app = random_hex(24);
            let migrator = random_hex(24);
            write_env_file(&app, &migrator, &origin, &keys)?;
            if args.repair {
                println!("Environment {ENV_FILE} dibuat ulang dari awal.");
            }
            (app, migrator)
        } else {
            println!("Environment {ENV_FILE} sudah ada; kredensial lama dipertahankan.");
            // The IP/domain can change after setup; only the origin lines are
            // updated, so `install --domain …` can simply be run again
            // when DNS is ready, without touching valid credentials.
            upsert_env_origin(ENV_FILE, &origin)?;
            upsert_env_key(ENV_FILE, "PUBLIC_APP_URL=", &origin)?;
            // Keys are updated when given explicitly, or when the existing env lacks them.
            for (key, explicit, resolved) in [
                (
                    "EDUTREN_LICENSE_PUBLIC_KEY=",
                    &args.license_public_key,
                    &keys.license_public_key,
                ),
                (
                    "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=",
                    &args.module_public_key,
                    &keys.module_public_key,
                ),
            ] {
                if let Some(value) = explicit {
                    upsert_env_key(ENV_FILE, key, value)?;
                } else if !resolved.is_empty()
                    && env_value(ENV_FILE, key.trim_end_matches('='))?.is_empty()
                {
                    upsert_env_key(ENV_FILE, key, resolved)?;
                    println!("{} ditambahkan ke {ENV_FILE}.", key.trim_end_matches('='));
                }
            }
            let existing = fs::read_to_string(ENV_FILE)
                .map_err(|err| anyhow::anyhow!("tidak dapat membaca {ENV_FILE}: {err}"))?;
            let modules_mode = if cfg!(feature = "embedded") {
                "embedded"
            } else {
                "sidecar"
            };
            let (updated, app, migrator, added) = ensure_existing_env_complete(
                &existing,
                &origin,
                modules_mode,
                || random_hex(24),
                || random_hex(32),
            );
            if !added.is_empty() {
                fs::write(ENV_FILE, updated)?;
                fs::set_permissions(ENV_FILE, fs::Permissions::from_mode(0o640))?;
                let _ = Command::new("chown")
                    .args(["root:edutren", ENV_FILE])
                    .status();
                println!(
                    "Env yang hilang ditambahkan ke {ENV_FILE}: {}",
                    added.join(", ")
                );
            }
            (app, migrator)
        };
        if args.reset_db {
            reset_database()?;
            clear_storage_dir()?;
        }
        provision_database(&app_password, &migration_password)?;

        write_api_unit()?;
        write_restart_sudoers()?;
        let web_ready = write_web_unit(&origin)?;

        systemctl(&["daemon-reload"])?;
        // `restart` (not just `enable --now`) so freshly written env is read
        // on a reinstall.
        // A unit that kept failing before this run (e.g. a broken configuration that this
        // run fixes) is held by systemd's start limit; clear it so the restart is attempted.
        // Quiet: on a fresh install the units are not loaded yet and systemctl says so.
        let _ = Command::new("systemctl")
            .args(["reset-failed", "edutren", "edutren-web"])
            .stderr(std::process::Stdio::null())
            .status();
        systemctl(&["enable", "--now", "edutren"])?;
        systemctl(&["restart", "edutren"])?;
        if web_ready {
            systemctl(&["enable", "--now", "edutren-web"])?;
            systemctl(&["restart", "edutren-web"])?;
        }

        if let Err(err) = crate::updater::install_units() {
            println!("PERINGATAN: pembaruan dari web belum aktif: {err}");
        }

        println!("\nEdutren terpasang.");
        println!("- API      : http://127.0.0.1:8080");
        if web_ready {
            println!("- Web      : {origin} (0.0.0.0:3000 di server)");
        } else {
            println!(
                "- Web      : belum aktif. Salin hasil build web ke {WEB_DIR}/build lalu jalankan\n             systemctl enable --now edutren-web (butuh Node 20+ di server)."
            );
        }
        println!("- Env      : {ENV_FILE}");
        println!("- Config   : {CONFIG_FILE} (URL layanan lisensi dan ID instalasi)");
        println!("- Modul    : {MODULES_DIR}");
        println!("- Origin   : {origin} (dari {origin_source})");
        println!(
            "- Setup    : {origin}/setup — buka dari peramban untuk membuat admin global pertama."
        );
        println!(
            "- Domain   : arahkan domain/subdomain setelah penyiapan selesai, lalu jalankan ulang\n             `edutren-server install --domain https://domain.anda` agar ORIGIN web dan\n             CORS API ikut pindah."
        );
        #[cfg(not(feature = "embedded"))]
        println!(
            "- Modul    : isi EDUTREN_MODULE_ARTIFACT_BASE di berkas env agar modul bisa diunduh."
        );
        if fresh && keys.license_public_key.is_empty() {
            println!(
                "- Lisensi  : EDUTREN_LICENSE_PUBLIC_KEY kosong; API tidak bisa berjalan pada\n             APP_ENV=production sampai kunci diisi: edutren-server install --license-public-key KUNCI"
            );
        }
        println!("- Restart  : setiap perubahan modul butuh `systemctl restart edutren`.");
        Ok(())
    }

    fn require_root() -> anyhow::Result<()> {
        let output = Command::new("id").arg("-u").output()?;
        let uid = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if uid != "0" {
            anyhow::bail!("Jalankan sebagai root: sudo edutren-server install");
        }
        Ok(())
    }

    fn install_binary(exe: &Path) -> anyhow::Result<()> {
        let target = Path::new(BIN_PATH);
        if exe != target {
            // Copy next to the target, then rename: overwriting the file in place fails
            // with "Text file busy" while the service still runs the old binary.
            let staged = target.with_extension("new");
            fs::copy(exe, &staged)?;
            fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))?;
            fs::rename(&staged, target)?;
        }
        Ok(())
    }

    fn create_layout() -> anyhow::Result<()> {
        fs::create_dir_all("/etc/edutren")?;
        fs::create_dir_all(MODULES_DIR)?;
        fs::create_dir_all(WEB_DIR)?;
        // Module upload files (ProtectSystem=strict makes /var read-only).
        fs::create_dir_all("/var/lib/edutren/storage")?;
        fs::create_dir_all("/run/edutren")?;
        // A reinstall finds the user already there; skip useradd so it prints nothing.
        let user_exists = Command::new("id")
            .args(["-u", "edutren"])
            .output()
            .is_ok_and(|output| output.status.success());
        if !user_exists {
            let _ = Command::new("useradd")
                .args([
                    "--system",
                    "--home",
                    "/var/lib/edutren",
                    "--shell",
                    "/usr/sbin/nologin",
                    "edutren",
                ])
                .status();
        }
        for path in ["/var/lib/edutren", MODULES_DIR, "/run/edutren"] {
            let _ = Command::new("chown")
                .args(["-R", "edutren:edutren", path])
                .status();
        }
        fs::set_permissions("/run/edutren", fs::Permissions::from_mode(0o750))?;
        fs::set_permissions("/etc/edutren", fs::Permissions::from_mode(0o750))?;
        Ok(())
    }

    pub fn ensure_config_access() -> anyhow::Result<()> {
        fs::create_dir_all("/etc/edutren")?;
        fs::set_permissions("/etc/edutren", fs::Permissions::from_mode(0o750))?;
        // The folder also holds the env file (read by systemd as root) and keys that
        // stay 0600 root; group access only lets the service reach the config file.
        let _ = Command::new("chown")
            .args(["root:edutren", "/etc/edutren"])
            .status();
        let path = Path::new(CONFIG_FILE);
        if !path.exists() {
            fs::write(path, edutren_core::config_file::DEFAULT_CONTENT)?;
            println!("Konfigurasi {CONFIG_FILE} dibuat.");
        }
        fs::set_permissions(path, fs::Permissions::from_mode(0o640))?;
        let _ = Command::new("chown")
            .args(["root:edutren", CONFIG_FILE])
            .status();
        Ok(())
    }

    fn ensure_postgres() -> anyhow::Result<()> {
        if Command::new("psql").arg("--version").output().is_err() {
            println!("Memasang PostgreSQL...");
            run_cmd("apt-get", &["update"])?;
            run_cmd(
                "apt-get",
                &[
                    "install",
                    "-y",
                    "--no-install-recommends",
                    "postgresql",
                    "postgresql-contrib",
                ],
            )?;
        }
        run_cmd("systemctl", &["enable", "--now", "postgresql"])?;
        Ok(())
    }

    fn write_env_file(
        app_password: &str,
        migration_password: &str,
        origin: &str,
        keys: &KeySettings,
    ) -> anyhow::Result<()> {
        let mut content = env_file_content(
            app_password,
            migration_password,
            origin,
            keys,
            &random_hex(32),
            &random_hex(32),
            &random_hex(32),
        );
        content.push_str(&format!(
            "# Penanda tangan layar aplikasi HP dan masuk SSO dari instalasi ini.\nEDUTREN_SSO_SIGNING_KEY={}\n",
            sso_signing_key()?
        ));
        fs::write(ENV_FILE, content)?;
        fs::set_permissions(ENV_FILE, fs::Permissions::from_mode(0o640))?;
        let _ = Command::new("chown")
            .args(["root:edutren", ENV_FILE])
            .status();
        Ok(())
    }

    fn sso_signing_key() -> anyhow::Result<String> {
        edutren_identity::sso::generate_signing_key()
            .map(|(key, _)| key)
            .map_err(|error| anyhow::anyhow!("kunci SSO tidak dapat dibuat: {error}"))
    }

    fn env_file_content(
        app_password: &str,
        migration_password: &str,
        origin: &str,
        keys: &KeySettings,
        access: &str,
        refresh: &str,
        module_db_secret: &str,
    ) -> String {
        // The embedded binary already contains every module; only the
        // --no-default-features build needs sidecar mode.
        let modules_mode = if cfg!(feature = "embedded") {
            "embedded"
        } else {
            "sidecar"
        };
        format!(
            "APP_ENV=production
APP_HOST=127.0.0.1
APP_PORT=8080
DATABASE_URL=postgres://edutren_app:{app_password}@127.0.0.1:5432/edutren
MIGRATION_DATABASE_URL=postgres://edutren_migrator:{migration_password}@127.0.0.1:5432/edutren
DATABASE_MAX_CONNECTIONS=20
JWT_ACCESS_SECRET={access}
JWT_REFRESH_SECRET={refresh}
# Rahasia induk sandi peran database per modul (wajib di produksi, minimal 32 karakter).
EDUTREN_MODULE_DB_SECRET={module_db_secret}
CORS_ALLOWED_ORIGINS={origin}
# Dasar URL publik: QR verifikasi dokumen (`/verify/{{id}}`), tautan email, SSO.
PUBLIC_APP_URL={origin}
# Hanya proksi lokal (web/SvelteKit) yang boleh mengisi X-Forwarded-For.
TRUSTED_PROXIES=127.0.0.1,::1
EDUTREN_MODULES={modules_mode}
EDUTREN_MODULES_DIR={MODULES_DIR}
# Soket Unix modul; modul menolak koneksi dari UID selain gateway.
EDUTREN_MODULE_SOCKET_DIR=/run/edutren
# Penyimpanan lokal modul; satu-satunya jalur tulis di bawah ProtectSystem=strict.
LOCAL_STORAGE_DIR=/var/lib/edutren/storage
# Isi dengan folder rilis artefak, mis. https://artifacts.contoh.id/edutren/v0.1.0
EDUTREN_MODULE_ARTIFACT_BASE=
# Wajib untuk memasang modul: kunci publik Ed25519 publisher (hex). Tanpa ini
# checksum tanpa tanda tangan ditolak.
EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY={module_key}
# Versi paket di repositori offline agen (opsional; bawaan: segmen terakhir
# EDUTREN_MODULE_ARTIFACT_BASE).
EDUTREN_MODULE_PACKAGE_VERSION=
# Kosong = gateway menjalankan modul sendiri; isi untuk menyerahkan unit ke
# systemd lewat edutren-agent.
EDUTREN_AGENT_SOCKET=
# Cadangan bootstrap penempatan modul; utamakan halaman Server di dashboard.
EDUTREN_MODULE_NODES=
# Lisensi: kunci publik Ed25519 penerbit token. APP_ENV=production menolak
# pembuatan ruang kerja bila kunci kosong (K-C). URL layanan lisensi dan ID
# instalasi ada di /etc/edutren/edutren.toml.
EDUTREN_LICENSE_PUBLIC_KEY={license_key}
",
            module_key = keys.module_public_key,
            license_key = keys.license_public_key,
        )
    }

    /// Origin currently written in the env file (`None` when the line is missing).
    ///
    /// Used when `install` is run again without `--domain`: an already configured
    /// final domain must not be overwritten by a detected IP just because the
    /// command was repeated (e.g. after a binary update).
    fn env_origin(path: &str) -> anyhow::Result<Option<String>> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        Ok(content
            .lines()
            .find_map(|line| line.trim().strip_prefix("CORS_ALLOWED_ORIGINS="))
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string))
    }

    /// Updates `CORS_ALLOWED_ORIGINS` in an existing env file.
    /// Used when `install --domain …` is run again after the domain/subdomain is
    /// pointed: credentials are not touched, only the origin moves. Other lines
    /// (including comments) are kept as they are.
    /// Writes `/etc/edutren/edutren.toml` when missing or `--repair`, then applies
    /// license URLs given on the command line (or release defaults on a fresh/repaired file).
    fn write_config_file(keys: &KeySettings, args: &InstallArgs) -> anyhow::Result<()> {
        let path = Path::new(CONFIG_FILE);
        let fresh = !path.exists() || args.repair;
        let mut content = if fresh {
            edutren_core::config_file::DEFAULT_CONTENT.to_string()
        } else {
            fs::read_to_string(path)
                .map_err(|err| anyhow::anyhow!("tidak dapat membaca {CONFIG_FILE}: {err}"))?
        };
        let updates = config_updates(keys, args, fresh);
        for (key, value) in &updates {
            content = edutren_core::config_file::set_license_value(&content, key, value)
                .map_err(|err| anyhow::anyhow!("{CONFIG_FILE}: {err}"))?;
        }
        if fresh || !updates.is_empty() {
            fs::write(path, content)?;
            println!(
                "Konfigurasi {CONFIG_FILE} {}.",
                if args.repair {
                    "dibuat ulang"
                } else if fresh {
                    "dibuat"
                } else {
                    "diperbarui"
                }
            );
        }
        ensure_config_access()
    }

    /// License URLs to write into the configuration file: explicit options always,
    /// release defaults when the file is created or repaired.
    fn config_updates(
        keys: &KeySettings,
        args: &InstallArgs,
        fresh: bool,
    ) -> Vec<(&'static str, String)> {
        let value = match &args.license_activate_url {
            Some(value) => Some(value.clone()),
            None if fresh && !keys.license_activate_url.is_empty() => {
                Some(keys.license_activate_url.clone())
            }
            None => None,
        };
        value
            .map(|value| vec![("activate_url", value)])
            .unwrap_or_default()
    }

    /// Value of `KEY=value` in an env file; empty when the line is missing.
    fn env_value(path: &str, key: &str) -> anyhow::Result<String> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        let prefix = format!("{key}=");
        Ok(content
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .map(|value| value.trim().to_string())
            .unwrap_or_default())
    }

    fn upsert_env_origin(path: &str, origin: &str) -> anyhow::Result<()> {
        upsert_env_key(path, "CORS_ALLOWED_ORIGINS=", origin)
    }

    /// Replaces or adds one `KEY=value` line without touching other lines.
    fn upsert_env_key(path: &str, key: &str, value: &str) -> anyhow::Result<()> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        let mut replaced = false;
        let mut lines: Vec<String> = content
            .lines()
            .map(|line| {
                if line.trim_start().starts_with(key) {
                    replaced = true;
                    format!("{key}{value}")
                } else {
                    line.to_string()
                }
            })
            .collect();
        if !replaced {
            lines.push(format!("{key}{value}"));
        }
        let mut updated = lines.join("\n");
        updated.push('\n');
        fs::write(path, updated)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o640))?;
        let _ = Command::new("chown").args(["root:edutren", path]).status();
        Ok(())
    }

    /// Ensures an existing env file has all required database and runtime entries.
    /// Valid existing credentials are preserved; missing or broken lines are filled in
    /// so `install` recovers cleanly from partial or older env files.
    fn ensure_existing_env_complete(
        content: &str,
        origin: &str,
        modules_mode: &str,
        mut gen_db_password: impl FnMut() -> String,
        mut gen_secret: impl FnMut() -> String,
    ) -> (String, String, String, Vec<&'static str>) {
        let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
        let mut added = Vec::new();

        let get_val = |lines: &[String], key: &str| -> Option<String> {
            let prefix = format!("{key}=");
            lines
                .iter()
                .find_map(|line| line.trim().strip_prefix(&prefix))
                .map(|value| value.trim().to_string())
        };
        let set_val = |lines: &mut Vec<String>, key: &str, value: &str| {
            let prefix = format!("{key}=");
            let new_line = format!("{key}={value}");
            if let Some(slot) = lines
                .iter_mut()
                .find(|line| line.trim_start().starts_with(&prefix))
            {
                *slot = new_line;
            } else {
                lines.push(new_line);
            }
        };

        let db_password_for = |lines: &mut Vec<String>,
                               key: &'static str,
                               user: &str,
                               generate: &mut dyn FnMut() -> String,
                               added: &mut Vec<&'static str>|
         -> String {
            if let Some(raw) = get_val(lines, key)
                && let Some(pw) = password_from_url(&raw)
            {
                return pw;
            }
            let pw = generate();
            set_val(
                lines,
                key,
                &format!("postgres://{user}:{pw}@127.0.0.1:5432/edutren"),
            );
            added.push(key);
            pw
        };

        let app_pw = db_password_for(
            &mut lines,
            "DATABASE_URL",
            "edutren_app",
            &mut gen_db_password,
            &mut added,
        );
        let migrator_pw = db_password_for(
            &mut lines,
            "MIGRATION_DATABASE_URL",
            "edutren_migrator",
            &mut gen_db_password,
            &mut added,
        );

        for (key, value_fn) in [
            ("APP_ENV", "production".to_string()),
            ("APP_HOST", "127.0.0.1".to_string()),
            ("APP_PORT", "8080".to_string()),
            ("DATABASE_MAX_CONNECTIONS", "20".to_string()),
            ("TRUSTED_PROXIES", "127.0.0.1,::1".to_string()),
            ("EDUTREN_MODULES", modules_mode.to_string()),
            ("EDUTREN_MODULES_DIR", MODULES_DIR.to_string()),
            ("EDUTREN_MODULE_SOCKET_DIR", "/run/edutren".to_string()),
            ("LOCAL_STORAGE_DIR", "/var/lib/edutren/storage".to_string()),
            ("CORS_ALLOWED_ORIGINS", origin.to_string()),
            ("PUBLIC_APP_URL", origin.to_string()),
        ] {
            if get_val(&lines, key).is_none_or(|v| v.is_empty()) {
                set_val(&mut lines, key, &value_fn);
                added.push(key);
            }
        }

        for secret_key in [
            "JWT_ACCESS_SECRET",
            "JWT_REFRESH_SECRET",
            "EDUTREN_MODULE_DB_SECRET",
        ] {
            if get_val(&lines, secret_key).is_none_or(|v| v.is_empty()) {
                set_val(&mut lines, secret_key, &gen_secret());
                added.push(secret_key);
            }
        }

        let mut updated = lines.join("\n");
        updated.push('\n');
        (updated, app_pw, migrator_pw, added)
    }

    /// Drops and recreates the `edutren` database cleanly for `--repair --reset-db`.
    fn reset_database() -> anyhow::Result<()> {
        let db_exists = psql_as_postgres("SELECT 1 FROM pg_database WHERE datname='edutren'")?;
        if db_exists.trim() == "1" {
            println!("Menghapus database PostgreSQL 'edutren' untuk pemasangan ulang dari awal...");
            psql_as_postgres(
                "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname='edutren' AND pid <> pg_backend_pid()",
            )?;
            psql_as_postgres("DROP DATABASE IF EXISTS edutren")?;
        }
        Ok(())
    }

    /// Clears local module upload storage when resetting the database from scratch.
    fn clear_storage_dir() -> anyhow::Result<()> {
        let storage = Path::new("/var/lib/edutren/storage");
        if storage.exists() {
            fs::remove_dir_all(storage)?;
        }
        fs::create_dir_all(storage)?;
        let _ = Command::new("chown")
            .args(["-R", "edutren:edutren", "/var/lib/edutren/storage"])
            .status();
        Ok(())
    }

    fn provision_database(app_password: &str, migration_password: &str) -> anyhow::Result<()> {
        let app = app_password.replace('\'', "''");
        let migrator = migration_password.replace('\'', "''");
        // The application role is DML only and subject to RLS; migrations use the schema owner.
        for (role, password) in [("edutren_app", &app), ("edutren_migrator", &migrator)] {
            let exists =
                psql_as_postgres(&format!("SELECT 1 FROM pg_roles WHERE rolname='{role}'"))?;
            let attrs = if role == "edutren_app" {
                "LOGIN NOINHERIT NOBYPASSRLS"
            } else {
                "LOGIN NOINHERIT"
            };
            if exists.trim() == "1" {
                psql_as_postgres(&format!(
                    "ALTER ROLE {role} WITH {attrs} PASSWORD '{password}'"
                ))?;
            } else {
                psql_as_postgres(&format!(
                    "CREATE ROLE {role} WITH {attrs} PASSWORD '{password}'"
                ))?;
            }
        }
        let db_exists = psql_as_postgres("SELECT 1 FROM pg_database WHERE datname='edutren'")?;
        if db_exists.trim() != "1" {
            psql_as_postgres("CREATE DATABASE edutren OWNER edutren_migrator")?;
        } else {
            psql_as_postgres("ALTER DATABASE edutren OWNER TO edutren_migrator")?;
        }
        // Extensions are created as superuser so migrations (run as
        // edutren_migrator) only need to see that they exist.
        psql_as_postgres_in(
            "edutren",
            "CREATE EXTENSION IF NOT EXISTS pgcrypto; \
             CREATE EXTENSION IF NOT EXISTS citext; \
             CREATE EXTENSION IF NOT EXISTS btree_gist; \
             GRANT ALL ON SCHEMA public TO edutren_migrator;",
        )?;
        Ok(())
    }

    fn psql_as_postgres(sql: &str) -> anyhow::Result<String> {
        psql_as_postgres_in("postgres", sql)
    }

    fn psql_as_postgres_in(database: &str, sql: &str) -> anyhow::Result<String> {
        let output = Command::new("su")
            .args([
                "-s",
                "/bin/sh",
                "postgres",
                "-c",
                &format!("psql -d {database} -tAc \"{}\"", sql.replace('"', "\\\"")),
            ])
            .output()?;
        if !output.status.success() {
            anyhow::bail!(
                "psql gagal: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn write_api_unit() -> anyhow::Result<()> {
        let unit = format!(
            "[Unit]
Description=Edutren API dan inti modul
After=network.target postgresql.service
Wants=postgresql.service

[Service]
Type=simple
User=edutren
Group=edutren
WorkingDirectory=/var/lib/edutren
# /run/edutren untuk soket Unix modul; dibuat systemd dengan pemilik edutren.
RuntimeDirectory=edutren
RuntimeDirectoryMode=0750
EnvironmentFile={ENV_FILE}
ExecStart={BIN_PATH}
Restart=on-failure
RestartSec=3
# Sidecar modul ikut berhenti saat layanan inti di-restart.
KillMode=control-group
# Pengerasan baseline; batas cgroup/IP menunggu manifest runtime.
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectKernelLogs=yes
ProtectControlGroups=yes
ProtectClock=yes
ProtectHostname=yes
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes
RemoveIPC=yes
CapabilityBoundingSet=
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
SystemCallFilter=@system-service
SystemCallErrorNumber=EPERM
ReadWritePaths=/var/lib/edutren

[Install]
WantedBy=multi-user.target
"
        );
        fs::write("/etc/systemd/system/edutren.service", unit)?;
        Ok(())
    }

    /// Lets the service restart itself from the admin panel without a root shell.
    fn write_restart_sudoers() -> anyhow::Result<()> {
        let path = "/etc/sudoers.d/edutren-restart";
        fs::write(
            path,
            "edutren ALL=(root) NOPASSWD: /usr/bin/systemctl restart edutren\n",
        )?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o440))?;
        Ok(())
    }

    /// Absolute path of `node` from `PATH`: systemd does not search `PATH` the way a
    /// shell does, and Node.js may live in /usr/bin (distribution, NodeSource) or
    /// /usr/local/bin (official tarball).
    fn node_path() -> Option<std::path::PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|dir| dir.join("node"))
            .find(|candidate| {
                candidate.is_file()
                    && Command::new(candidate)
                        .arg("--version")
                        .output()
                        .is_ok_and(|out| out.status.success())
            })
    }

    fn write_web_unit(origin: &str) -> anyhow::Result<bool> {
        if !Path::new(WEB_DIR).join("build/index.js").exists() {
            return Ok(false);
        }
        let Some(node) = node_path() else {
            println!("Node belum terpasang; layanan web dilewati.");
            return Ok(false);
        };
        let node = node.display();
        // SvelteKit uses ORIGIN as the base URL of requests, so this value
        // must match the browser origin exactly (including scheme and port).
        let unit = format!(
            "[Unit]
Description=Edutren Web (SvelteKit)
After=network.target edutren.service

[Service]
Type=simple
WorkingDirectory={WEB_DIR}
Environment=PUBLIC_API_BASE_URL_INTERNAL=http://127.0.0.1:8080/api/v1
Environment=ORIGIN={origin}
# 0.0.0.0 agar /setup bisa dibuka lewat IP server dari mesin lain sebelum domain
# diarahkan. API tetap hanya di 127.0.0.1 (diprokisikan lewat rute /api).
Environment=HOST=0.0.0.0
Environment=PORT=3000
# Percaya X-Forwarded-For dari Caddy (satu lapis) agar audit memakai IP klien asli.
Environment=ADDRESS_HEADER=X-Forwarded-For
Environment=XFF_DEPTH=1
# Unggahan berkas privat sampai 5 MB (sekitar 7 MB sebagai JSON); bawaan adapter 512 KB.
Environment=BODY_SIZE_LIMIT=8M
ExecStart={node} build
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
"
        );
        fs::write("/etc/systemd/system/edutren-web.service", unit)?;
        Ok(true)
    }

    fn systemctl(args: &[&str]) -> anyhow::Result<()> {
        run_cmd("systemctl", args)
    }

    fn run_cmd(program: &str, args: &[&str]) -> anyhow::Result<()> {
        let status = Command::new(program).args(args).status()?;
        if !status.success() {
            anyhow::bail!("{program} {} gagal ({status})", args.join(" "));
        }
        Ok(())
    }

    /// Extracts password from a PostgreSQL connection URL.
    fn password_from_url(url: &str) -> Option<String> {
        let userinfo = url
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('@'))
            .map(|(userinfo, _)| userinfo)?;
        userinfo
            .split_once(':')
            .map(|(_, password)| password)
            .filter(|password| !password.is_empty())
            .map(str::to_string)
    }

    /// Password from `DATABASE_URL`/`MIGRATION_DATABASE_URL` in the env file.
    ///
    /// Kept for unit tests verifying URL password parsing from env files.
    #[cfg(test)]
    fn env_password(path: &str, key: &str) -> anyhow::Result<String> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        let prefix = format!("{key}=");
        let line = content
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .ok_or_else(|| anyhow::anyhow!("{key} tidak ditemukan di {path}"))?;
        if !line.contains("://") || !line.contains('@') {
            anyhow::bail!("{key} di {path} bukan URL PostgreSQL");
        }
        password_from_url(line).ok_or_else(|| {
            anyhow::anyhow!(
                "{key} di {path} tidak memuat kata sandi; periksa berkas env lalu jalankan ulang"
            )
        })
    }

    fn random_hex(bytes: usize) -> String {
        (0..bytes)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::{
            InstallArgs, KeySettings, config_updates, env_file_content, env_origin, env_password,
            normalize_domain, parse_args_from, upsert_env_key, upsert_env_origin,
        };

        fn args(list: &[&str]) -> anyhow::Result<InstallArgs> {
            parse_args_from(list.iter().map(|item| item.to_string()))
        }

        #[test]
        fn opsi_kunci_dan_domain_dibaca_dua_bentuk() {
            let parsed = args(&[
                "--domain",
                "https://sekolah.contoh.id/",
                "--license-public-key=abcDEF_09-",
                "--license-activate-url",
                "https://console.contoh.id/api/v1/licenses/activate",
                "--module-public-key",
                "00ff",
                "--repair",
                "--reset-db",
            ])
            .expect("opsi valid");
            assert_eq!(
                parsed,
                InstallArgs {
                    domain: Some("https://sekolah.contoh.id".into()),
                    license_public_key: Some("abcDEF_09-".into()),
                    license_activate_url: Some(
                        "https://console.contoh.id/api/v1/licenses/activate".into()
                    ),
                    module_public_key: Some("00ff".into()),
                    repair: true,
                    reset_db: true,
                }
            );
            assert_eq!(
                args(&["--fresh"]).unwrap(),
                InstallArgs {
                    repair: true,
                    ..InstallArgs::default()
                }
            );
            assert_eq!(args(&[]).unwrap(), InstallArgs::default());
        }

        #[test]
        fn opsi_kunci_lisensi_paserk_diterima() {
            let parsed = args(&[
                "--license-public-key",
                "k4.public.abcdefghijklmnopqrstuvwxyz0123456789_-",
            ])
            .expect("PASERK harus diterima");
            assert_eq!(
                parsed.license_public_key.as_deref(),
                Some("k4.public.abcdefghijklmnopqrstuvwxyz0123456789_-")
            );
            assert!(args(&["--license-public-key", "k4.public."]).is_err());
            assert!(args(&["--license-public-key", "k4.public.ada spasi"]).is_err());
        }

        #[test]
        fn opsi_salah_ditolak() {
            assert!(args(&["--domain"]).is_err(), "nilai wajib");
            assert!(args(&["--license-public-key", "kunci spasi"]).is_err());
            assert!(
                args(&["--license-verify-url", "https://x.example/verify"]).is_err(),
                "opsi URL verifikasi token lama sudah dihapus"
            );
            assert!(args(&["--license-activate-url", "console.contoh.id"]).is_err());
            assert!(
                args(&["--reset-db"]).is_err(),
                "--reset-db harus bersama --repair/--fresh"
            );
            assert!(args(&["--tidak-dikenal", "x"]).is_err());
        }

        #[test]
        fn deteksi_ip_publik_mengutamakan_ip_publik_di_atas_privat() {
            use super::{default_origin, is_public_ipv4, merge_server_ips};
            assert!(is_public_ipv4("108.136.243.22".parse().unwrap()));
            assert!(!is_public_ipv4("172.31.10.127".parse().unwrap()));
            assert!(!is_public_ipv4("10.0.0.5".parse().unwrap()));
            assert!(!is_public_ipv4("192.168.1.10".parse().unwrap()));
            assert!(!is_public_ipv4("100.64.0.1".parse().unwrap()));
            assert!(!is_public_ipv4("127.0.0.1".parse().unwrap()));
            assert!(!is_public_ipv4("169.254.169.254".parse().unwrap()));

            let merged =
                merge_server_ips(Some("108.136.243.22".into()), vec!["172.31.10.127".into()]);
            assert_eq!(merged, vec!["108.136.243.22", "172.31.10.127"]);
            assert_eq!(default_origin(&merged), "http://108.136.243.22:3000");

            let local_pub =
                merge_server_ips(None, vec!["172.31.10.127".into(), "108.136.243.22".into()]);
            assert_eq!(local_pub, vec!["108.136.243.22", "172.31.10.127"]);
        }

        #[test]
        fn ekstrak_kunci_lisensi_mengutamakan_status_active() {
            use super::{extract_license_public_key_from_json, public_key_url_from_activate};
            let body = r#"{
                "issuer": "https://api.edutren.com",
                "keys": [
                    { "kid": "k4.pid.old", "paserk": "k4.public.oldkey", "status": "retired" },
                    { "kid": "k4.pid.cur", "paserk": "k4.public.activekey", "status": "active" }
                ]
            }"#;
            assert_eq!(
                extract_license_public_key_from_json(body).as_deref(),
                Some("k4.public.activekey")
            );
            assert_eq!(
                public_key_url_from_activate("https://api.edutren.com/v1/licenses/activate"),
                "https://api.edutren.com/v1/licenses/public-key"
            );
        }

        #[test]
        fn env_lama_tidak_lengkap_dilengkapi_tanpa_menimpa_kredensial_valid() {
            use super::ensure_existing_env_complete;
            let mut db_seq = ["new_app_pw", "new_mig_pw"].into_iter();
            let mut sec_seq = ["jwt_a", "jwt_r", "mod_s"].into_iter();
            let (updated, app_pw, mig_pw, added) = ensure_existing_env_complete(
                "EDUTREN_MODULE_DB_SECRET=existing_mod\n",
                "http://108.136.243.22:3000",
                "embedded",
                || db_seq.next().unwrap().to_string(),
                || sec_seq.next().unwrap().to_string(),
            );
            assert_eq!(app_pw, "new_app_pw");
            assert_eq!(mig_pw, "new_mig_pw");
            assert!(added.contains(&"DATABASE_URL"));
            assert!(added.contains(&"MIGRATION_DATABASE_URL"));
            assert!(!added.contains(&"EDUTREN_MODULE_DB_SECRET"));
            assert!(updated.contains("EDUTREN_MODULE_DB_SECRET=existing_mod"));
            assert!(
                updated.contains(
                    "DATABASE_URL=postgres://edutren_app:new_app_pw@127.0.0.1:5432/edutren"
                )
            );
            assert!(updated.contains(
                "MIGRATION_DATABASE_URL=postgres://edutren_migrator:new_mig_pw@127.0.0.1:5432/edutren"
            ));
            assert!(updated.contains("PUBLIC_APP_URL=http://108.136.243.22:3000"));
        }

        #[test]
        fn env_baru_memuat_url_publik_dan_kunci() {
            let keys = KeySettings {
                license_public_key: "KUNCI_LISENSI".into(),
                license_activate_url: "https://console.contoh.id/api/v1/licenses/activate".into(),
                module_public_key: "KUNCI_PAKET".into(),
            };
            let content = env_file_content(
                "app",
                "mig",
                "https://sekolah.contoh.id",
                &keys,
                "a",
                "r",
                "modsecret",
            );
            for line in [
                "PUBLIC_APP_URL=https://sekolah.contoh.id",
                "CORS_ALLOWED_ORIGINS=https://sekolah.contoh.id",
                "EDUTREN_LICENSE_PUBLIC_KEY=KUNCI_LISENSI",
                "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=KUNCI_PAKET",
                "EDUTREN_MODULE_DB_SECRET=modsecret",
            ] {
                assert!(content.lines().any(|l| l == line), "baris hilang: {line}");
            }
            // License service URLs live in the configuration file, not in the env file.
            assert!(!content.contains("EDUTREN_LICENSE_ACTIVATE_URL"));
            let empty = env_file_content(
                "a",
                "m",
                "http://10.0.0.2:3000",
                &KeySettings::default(),
                "a",
                "r",
                "s",
            );
            assert!(empty.lines().any(|l| l == "EDUTREN_LICENSE_PUBLIC_KEY="));
            assert!(
                empty
                    .lines()
                    .any(|l| l == "PUBLIC_APP_URL=http://10.0.0.2:3000")
            );
        }

        #[test]
        fn license_urls_go_to_the_config_file() {
            let keys = KeySettings {
                license_activate_url: "https://c.example/v1/licenses/activate".into(),
                ..KeySettings::default()
            };
            // Release defaults are written only when the file is created.
            let fresh = config_updates(&keys, &InstallArgs::default(), true);
            assert_eq!(
                fresh,
                vec![(
                    "activate_url",
                    "https://c.example/v1/licenses/activate".to_string()
                )]
            );
            assert!(config_updates(&keys, &InstallArgs::default(), false).is_empty());
            // Explicit options are always applied.
            let args = InstallArgs {
                license_activate_url: Some("https://d.example/activate".into()),
                ..InstallArgs::default()
            };
            assert_eq!(
                config_updates(&KeySettings::default(), &args, false),
                vec![("activate_url", "https://d.example/activate".to_string())]
            );
        }

        #[test]
        fn domain_dinormalkan_tanpa_slash_akhir() {
            assert_eq!(
                normalize_domain("https://sekolah.contoh.id/").unwrap(),
                "https://sekolah.contoh.id"
            );
            assert_eq!(
                normalize_domain(" http://10.0.0.2:3000 ").unwrap(),
                "http://10.0.0.2:3000"
            );
        }

        #[test]
        fn domain_tanpa_skema_ditolak() {
            assert!(normalize_domain("sekolah.contoh.id").is_err());
            assert!(normalize_domain("https://").is_err());
            assert!(normalize_domain("https://a b").is_err());
        }

        #[test]
        fn kata_sandi_dibaca_dari_url_env() {
            let path = std::env::temp_dir().join(format!(
                "edutren-installer-{}-{}.env",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or_default()
            ));
            std::fs::write(
                &path,
                "APP_ENV=production\nDATABASE_URL=postgres://edutren_app:abcdef123456@127.0.0.1:5432/edutren\n",
            )
            .unwrap();
            let password = env_password(path.to_str().unwrap(), "DATABASE_URL").unwrap();
            assert_eq!(password, "abcdef123456");
            let _ = std::fs::remove_file(&path);
        }

        #[test]
        fn url_tanpa_kata_sandi_ditolak() {
            let path = std::env::temp_dir()
                .join(format!("edutren-installer-nopw-{}.env", std::process::id()));
            std::fs::write(
                &path,
                "DATABASE_URL=postgres://edutren_app@127.0.0.1/edutren\n",
            )
            .unwrap();
            assert!(env_password(path.to_str().unwrap(), "DATABASE_URL").is_err());
            let _ = std::fs::remove_file(&path);
        }

        /// Temporary env file; unique name per test so it is safe to run in parallel.
        fn temp_env_file(tag: &str) -> std::path::PathBuf {
            std::env::temp_dir().join(format!(
                "edutren-installer-{tag}-{}-{}.env",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or_default()
            ))
        }

        #[test]
        fn origin_env_diganti_tanpa_menyentuh_baris_lain() {
            let path = temp_env_file("origin");
            std::fs::write(
                &path,
                "APP_ENV=production\nCORS_ALLOWED_ORIGINS=http://127.0.0.1:3000\nJWT_ACCESS_SECRET=abc\n",
            )
            .unwrap();
            upsert_env_origin(path.to_str().unwrap(), "http://10.0.0.2:3000").unwrap();
            let content = std::fs::read_to_string(&path).unwrap();
            assert_eq!(
                content,
                "APP_ENV=production\nCORS_ALLOWED_ORIGINS=http://10.0.0.2:3000\nJWT_ACCESS_SECRET=abc\n"
            );
            let _ = std::fs::remove_file(&path);
        }

        #[test]
        fn origin_env_ditambahkan_bila_hilang() {
            let path = temp_env_file("origin-baru");
            std::fs::write(&path, "APP_ENV=production\n").unwrap();
            upsert_env_origin(path.to_str().unwrap(), "https://sekolah.contoh.id").unwrap();
            let content = std::fs::read_to_string(&path).unwrap();
            assert!(content.ends_with("CORS_ALLOWED_ORIGINS=https://sekolah.contoh.id\n"));
            let _ = std::fs::remove_file(&path);
        }

        #[test]
        fn url_publik_ikut_pindah_tanpa_menyentuh_baris_lain() {
            let path = temp_env_file("public-url");
            std::fs::write(
                &path,
                "APP_ENV=production\nPUBLIC_APP_URL=http://10.0.0.2:3000\nJWT_ACCESS_SECRET=abc\n",
            )
            .unwrap();
            let file = path.to_str().unwrap();
            upsert_env_key(file, "PUBLIC_APP_URL=", "https://sekolah.contoh.id").unwrap();
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                "APP_ENV=production\nPUBLIC_APP_URL=https://sekolah.contoh.id\nJWT_ACCESS_SECRET=abc\n"
            );
            let _ = std::fs::remove_file(&path);
        }

        #[test]
        fn origin_lama_dibaca_dari_env() {
            let path = temp_env_file("origin-baca");
            std::fs::write(
                &path,
                "APP_ENV=production\nCORS_ALLOWED_ORIGINS=https://erp.contoh.id,http://10.0.0.2:3000\n",
            )
            .unwrap();
            assert_eq!(
                env_origin(path.to_str().unwrap()).unwrap().as_deref(),
                Some("https://erp.contoh.id")
            );

            std::fs::write(&path, "APP_ENV=production\nCORS_ALLOWED_ORIGINS=\n").unwrap();
            assert_eq!(env_origin(path.to_str().unwrap()).unwrap(), None);

            std::fs::write(&path, "APP_ENV=production\n").unwrap();
            assert_eq!(env_origin(path.to_str().unwrap()).unwrap(), None);
            let _ = std::fs::remove_file(&path);
        }
    }
}

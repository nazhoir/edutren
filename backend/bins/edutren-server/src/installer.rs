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
       [--module-public-key KUNCI]";

    /// Options of `edutren-server install`.
    ///
    /// `--domain` sets the web service `ORIGIN`, the API `CORS_ALLOWED_ORIGINS`, and
    /// `PUBLIC_APP_URL` (base URL of document verification QR codes). Without it the
    /// installer uses `http://<server-IP>:3000` so the `/setup` page can be opened from
    /// another machine before the domain/subdomain is pointed. A value that does not match
    /// the browser origin makes login/forms fail with `CSRF_ORIGIN_MISMATCH`.
    ///
    /// Default license/package keys are embedded when the official release is built
    /// (`EDUTREN_DEFAULT_*`); the options here override them.
    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct InstallArgs {
        pub domain: Option<String>,
        pub license_public_key: Option<String>,
        pub license_activate_url: Option<String>,
        pub module_public_key: Option<String>,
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
                    let key = value.trim();
                    // The license service publishes PASERK (`k4.public.…`); base64url
                    // and hex are accepted too, as the gateway does.
                    if edutren_core::license_console::decode_public_key(key).is_none() {
                        anyhow::bail!(
                            "{flag}: kunci publik lisensi harus berbentuk k4.public.…, base64url, atau hex (32 byte)"
                        );
                    }
                    out.license_public_key = Some(key.to_string())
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

    /// Origin the browser uses during setup: the server IP first.
    ///
    /// The domain/subdomain is usually pointed only **after** setup finishes, so the
    /// installer default is `http://<server-IP>:3000` so the `/setup` page can be
    /// opened from another machine. When the server has several addresses, the admin should
    /// run `install --domain http://IP-in-use:3000`; a wrong value
    /// makes login/forms fail with `CSRF_ORIGIN_MISMATCH`.
    fn default_origin() -> String {
        match server_ips().first() {
            Some(ip) => format!("http://{ip}:3000"),
            None => "http://127.0.0.1:3000".to_string(),
        }
    }

    /// Non-loopback IPv4 addresses owned by the server, according to `hostname -I`.
    ///
    /// Only for the default suggestion; the right address is still set by the admin through
    /// `--domain` because one machine can have a public IP, a LAN IP, and a container
    /// bridge at the same time.
    fn server_ips() -> Vec<String> {
        let Ok(output) = Command::new("hostname").arg("-I").output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .filter(|candidate| candidate.parse::<std::net::Ipv4Addr>().is_ok())
            .filter(|candidate| {
                !candidate.starts_with("127.") && !candidate.starts_with("169.254.")
            })
            .map(str::to_string)
            .collect()
    }

    /// Carrier-grade NAT range (100.64.0.0/10), private in practice.
    fn is_shared(addr: std::net::Ipv4Addr) -> bool {
        let [a, b, ..] = addr.octets();
        a == 100 && (64..128).contains(&b)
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
        let keys = key_settings(&args);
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

        install_binary(&exe)?;
        create_layout()?;
        ensure_postgres()?;

        let fresh = !Path::new(ENV_FILE).exists();
        // Origin the browser uses. Priority: `--domain`, then the existing env file
        // (do not overwrite the final domain with an IP), then the server IP so
        // `/setup` can be opened before the domain/subdomain is pointed.
        let (origin, origin_source) = match &domain {
            Some(value) => (value.clone(), "opsi --domain"),
            None if fresh => (default_origin(), "deteksi IP server"),
            None => match env_origin(ENV_FILE)? {
                Some(value) => (value, "berkas env yang sudah ada"),
                None => (default_origin(), "deteksi IP server"),
            },
        };
        if domain.is_none() {
            let candidates = server_ips();
            if candidates.is_empty() {
                println!(
                    "PERINGATAN: IP server tidak terdeteksi; ORIGIN memakai {origin}. Buka /setup dari\nmesin ini saja, atau jalankan ulang: edutren-server install --domain http://IP-SERVER:3000"
                );
            } else {
                println!(
                    "Alamat yang bisa dipakai membuka /setup: {}",
                    candidates
                        .iter()
                        .map(|ip| {
                            let private = ip
                                .parse::<std::net::Ipv4Addr>()
                                .is_ok_and(|addr| addr.is_private() || is_shared(addr));
                            format!(
                                "http://{ip}:3000{}",
                                if private { " (IP privat)" } else { "" }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                println!(
                    "IP privat hanya terjangkau dari jaringan yang sama. Di server cloud (mis. AWS),\nIP publik tidak terlihat dari dalam server; jalankan ulang dengan alamat publik:\n  edutren-server install --domain http://IP-PUBLIK:3000"
                );
            }
        }
        // Credentials are always known: created on the first install, read
        // again from the env file on later installs. Database provisioning
        // runs on both paths so a repeated `install` restores a deleted role/database
        // instead of finishing "successfully" with a gateway that cannot
        // connect.
        write_config_file(&keys, &args)?;
        let (app_password, migration_password) = if fresh {
            let app = random_hex(24);
            let migrator = random_hex(24);
            write_env_file(&app, &migrator, &origin, &keys)?;
            (app, migrator)
        } else {
            println!("Environment {ENV_FILE} sudah ada; kredensial lama dipertahankan.");
            // An env file from an interrupted or hand-made setup can miss required lines
            // (for example DATABASE_URL). Add the missing ones with fresh values instead of
            // stopping; existing lines are kept as they are.
            let added = complete_env_file(ENV_FILE, &origin, &keys)?;
            if !added.is_empty() {
                println!(
                    "Baris yang belum ada ditambahkan ke {ENV_FILE}: {}.",
                    added.join(", ")
                );
            }
            // The IP/domain can change after setup; only the origin lines are
            // updated, so `install --domain …` can simply be run again
            // when DNS is ready, without touching credentials.
            upsert_env_origin(ENV_FILE, &origin)?;
            upsert_env_key(ENV_FILE, "PUBLIC_APP_URL=", &origin)?;
            // Keys are only overwritten when given explicitly; build defaults do not
            // overwrite keys the admin has already configured.
            // The license URLs now live in the configuration file; values given here go
            // there (see `write_config_file`).
            for (key, value) in [
                ("EDUTREN_LICENSE_PUBLIC_KEY=", &args.license_public_key),
                (
                    "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=",
                    &args.module_public_key,
                ),
            ] {
                if let Some(value) = value {
                    upsert_env_key(ENV_FILE, key, value)?;
                }
            }
            // Older env files lack the module database secret, which production requires.
            if env_value(ENV_FILE, "EDUTREN_MODULE_DB_SECRET")?.is_empty() {
                upsert_env_key(ENV_FILE, "EDUTREN_MODULE_DB_SECRET=", &random_hex(32))?;
                println!("EDUTREN_MODULE_DB_SECRET ditambahkan ke {ENV_FILE}.");
            }
            (
                env_password(ENV_FILE, "DATABASE_URL")?,
                env_password(ENV_FILE, "MIGRATION_DATABASE_URL")?,
            )
        };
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
        println!(
            "- Modul    : isi EDUTREN_MODULE_ARTIFACT_BASE di berkas env agar modul bisa diunduh."
        );
        if fresh && keys.license_public_key.is_empty() {
            println!(
                "- Lisensi  : EDUTREN_LICENSE_PUBLIC_KEY kosong; APP_ENV=production menolak pembuatan\n             ruang kerja sampai kunci diisi: edutren-server install --license-public-key KUNCI"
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
        let content = env_file_content(
            app_password,
            migration_password,
            origin,
            keys,
            &random_hex(32),
            &random_hex(32),
            &random_hex(32),
        );
        fs::write(ENV_FILE, content)?;
        fs::set_permissions(ENV_FILE, fs::Permissions::from_mode(0o640))?;
        let _ = Command::new("chown")
            .args(["root:edutren", ENV_FILE])
            .status();
        Ok(())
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
    /// Writes `/etc/edutren/edutren.toml` when it is missing, then applies license URLs
    /// given on the command line (or embedded as release defaults on a fresh file).
    fn write_config_file(keys: &KeySettings, args: &InstallArgs) -> anyhow::Result<()> {
        let path = Path::new(CONFIG_FILE);
        let fresh = !path.exists();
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
                if fresh { "dibuat" } else { "diperbarui" }
            );
        }
        ensure_config_access()
    }

    /// License URLs to write into the configuration file: explicit options always,
    /// release defaults only when the file is created.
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

    /// Appends every `KEY=value` line of a fresh env file whose key is missing or empty
    /// in `path`, with new random credentials. Returns the keys that were added.
    fn complete_env_file(
        path: &str,
        origin: &str,
        keys: &KeySettings,
    ) -> anyhow::Result<Vec<String>> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        let template = env_file_content(
            &random_hex(24),
            &random_hex(24),
            origin,
            keys,
            &random_hex(32),
            &random_hex(32),
            &random_hex(32),
        );
        let (updated, added) = missing_env_lines(&content, &template);
        if !added.is_empty() {
            fs::write(path, updated)?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o640))?;
        }
        Ok(added)
    }

    /// `content` with the lines of `template` whose key is absent or empty in `content`
    /// appended (an empty line is replaced). Keys that are empty in the template too
    /// (optional settings) are only added when absent.
    fn missing_env_lines(content: &str, template: &str) -> (String, Vec<String>) {
        let value_of = |text: &str, key: &str| -> Option<String> {
            let prefix = format!("{key}=");
            text.lines()
                .find_map(|line| line.trim().strip_prefix(&prefix))
                .map(|value| value.trim().to_string())
        };
        let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
        let mut added = Vec::new();
        for line in template.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };
            match value_of(content, key) {
                None => {
                    lines.push(trimmed.to_string());
                    added.push(key.to_string());
                }
                Some(current) if current.is_empty() && !value.trim().is_empty() => {
                    let prefix = format!("{key}=");
                    if let Some(existing) = lines
                        .iter_mut()
                        .find(|line| line.trim().starts_with(&prefix))
                    {
                        *existing = trimmed.to_string();
                    }
                    added.push(key.to_string());
                }
                Some(_) => {}
            }
        }
        let mut updated = lines.join("\n");
        updated.push('\n');
        (updated, added)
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

    /// Password from `DATABASE_URL`/`MIGRATION_DATABASE_URL` in the env file.
    ///
    /// Used when `install` is run again: the role and database are restored
    /// with the same password, without rewriting the env file. The password
    /// is generated by the installer as hex, so there is no URL escaping to decode.
    fn env_password(path: &str, key: &str) -> anyhow::Result<String> {
        let content = fs::read_to_string(path)
            .map_err(|err| anyhow::anyhow!("tidak dapat membaca {path}: {err}"))?;
        let prefix = format!("{key}=");
        let line = content
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .ok_or_else(|| anyhow::anyhow!("{key} tidak ditemukan di {path}"))?;
        let userinfo = line
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('@'))
            .map(|(userinfo, _)| userinfo)
            .ok_or_else(|| anyhow::anyhow!("{key} di {path} bukan URL PostgreSQL"))?;
        let password = userinfo
            .split_once(':')
            .map(|(_, password)| password)
            .filter(|password| !password.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "{key} di {path} tidak memuat kata sandi; periksa berkas env lalu jalankan ulang"
                )
            })?;
        Ok(password.to_string())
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
            is_shared, missing_env_lines, normalize_domain, parse_args_from, upsert_env_key,
            upsert_env_origin,
        };

        fn args(list: &[&str]) -> anyhow::Result<InstallArgs> {
            parse_args_from(list.iter().map(|item| item.to_string()))
        }

        #[test]
        fn opsi_kunci_dan_domain_dibaca_dua_bentuk() {
            let parsed = args(&[
                "--domain",
                "https://sekolah.contoh.id/",
                "--license-public-key=k4.public.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
                "--license-activate-url",
                "https://console.contoh.id/api/v1/licenses/activate",
                "--module-public-key",
                "00ff",
            ])
            .expect("opsi valid");
            assert_eq!(
                parsed,
                InstallArgs {
                    domain: Some("https://sekolah.contoh.id".into()),
                    license_public_key: Some(
                        "k4.public.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()
                    ),
                    license_activate_url: Some(
                        "https://console.contoh.id/api/v1/licenses/activate".into()
                    ),
                    module_public_key: Some("00ff".into()),
                }
            );
            assert_eq!(args(&[]).unwrap(), InstallArgs::default());
        }

        #[test]
        fn opsi_salah_ditolak() {
            assert!(args(&["--domain"]).is_err(), "nilai wajib");
            assert!(args(&["--license-public-key", "kunci spasi"]).is_err());
            assert!(
                args(&["--license-public-key", "abcDEF_09-"]).is_err(),
                "bukan 32 byte"
            );
            assert!(
                args(&[
                    "--license-public-key",
                    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                ])
                .is_ok(),
                "base64url"
            );
            assert!(
                args(&[
                    "--license-public-key",
                    "0000000000000000000000000000000000000000000000000000000000000000"
                ])
                .is_ok(),
                "hex"
            );
            assert!(
                args(&["--license-verify-url", "https://x.example/verify"]).is_err(),
                "opsi URL verifikasi token lama sudah dihapus"
            );
            assert!(args(&["--license-activate-url", "console.contoh.id"]).is_err());
            assert!(args(&["--tidak-dikenal", "x"]).is_err());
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
        fn env_lama_tanpa_database_url_dilengkapi() {
            let template = env_file_content(
                "app",
                "mig",
                "http://203.0.113.5:3000",
                &KeySettings {
                    license_public_key: "KUNCI".into(),
                    ..KeySettings::default()
                },
                "a",
                "r",
                "s",
            );
            let old = "# catatan admin\nAPP_ENV=production\nEDUTREN_LICENSE_PUBLIC_KEY=\nCORS_ALLOWED_ORIGINS=https://lama.contoh.id\n";
            let (updated, added) = missing_env_lines(old, &template);
            assert!(updated.starts_with("# catatan admin\nAPP_ENV=production\n"));
            assert!(
                updated
                    .lines()
                    .any(|l| l == "DATABASE_URL=postgres://edutren_app:app@127.0.0.1:5432/edutren")
            );
            assert!(
                updated
                    .lines()
                    .any(|l| l == "EDUTREN_LICENSE_PUBLIC_KEY=KUNCI")
            );
            // Existing values stay, including the origin.
            assert!(
                updated
                    .lines()
                    .any(|l| l == "CORS_ALLOWED_ORIGINS=https://lama.contoh.id")
            );
            assert_eq!(updated.matches("CORS_ALLOWED_ORIGINS=").count(), 1);
            for key in [
                "DATABASE_URL",
                "MIGRATION_DATABASE_URL",
                "JWT_ACCESS_SECRET",
                "EDUTREN_LICENSE_PUBLIC_KEY",
            ] {
                assert!(added.iter().any(|k| k == key), "{key}");
            }
            assert!(
                !added
                    .iter()
                    .any(|k| k == "APP_ENV" || k == "CORS_ALLOWED_ORIGINS")
            );

            // A complete file is left alone.
            let (same, none) = missing_env_lines(&template, &template);
            assert!(none.is_empty());
            assert_eq!(same.trim_end(), template.trim_end());
        }

        #[test]
        fn rentang_cgnat_dianggap_privat() {
            assert!(is_shared("100.64.0.1".parse().unwrap()));
            assert!(is_shared("100.127.255.1".parse().unwrap()));
            assert!(!is_shared("100.128.0.1".parse().unwrap()));
            assert!(!is_shared("108.136.243.22".parse().unwrap()));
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

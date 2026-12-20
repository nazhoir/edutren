//! Pemasang satu perintah untuk Ubuntu/Debian: `edutren-server install`.
//!
//! Menyiapkan PostgreSQL, pengguna sistem, berkas environment, unit systemd,
//! dan (bila ada) layanan web Node. Binary modul diunduh belakangan lewat
//! panel modul lalu diaktifkan dengan restart layanan.
//!
//! Halaman `/setup` dibuka lewat IP server (`HOST=0.0.0.0:3000`); domain dan
//! subdomain diarahkan setelah admin pertama dibuat, lalu `install --domain …`
//! dijalankan ulang untuk memindahkan `ORIGIN` web dan CORS API.

#[cfg(unix)]
pub fn run() -> anyhow::Result<()> {
    unix_install::run(unix_install::parse_args()?)
}

#[cfg(not(unix))]
pub fn run() -> anyhow::Result<()> {
    anyhow::bail!("Pemasang ini hanya untuk Linux (Ubuntu/Debian).")
}

#[cfg(unix)]
mod unix_install {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    const ENV_FILE: &str = "/etc/edutren/edutren.env";
    const BIN_PATH: &str = "/usr/local/bin/edutren-server";
    const MODULES_DIR: &str = "/var/lib/edutren/modules";
    const WEB_DIR: &str = "/opt/edutren/web";

    const USAGE: &str =
        "pemakaian: edutren-server install [--domain http://IP-SERVER:3000 | https://domain.anda]
       [--license-public-key KUNCI] [--license-verify-url https://console/.../licenses/verify]
       [--license-activate-url https://console/.../licenses/activate]
       [--module-public-key KUNCI]";

    /// Opsi `edutren-server install`.
    ///
    /// `--domain` menentukan `ORIGIN` layanan web, `CORS_ALLOWED_ORIGINS` API, dan
    /// `PUBLIC_APP_URL` (dasar URL QR verifikasi dokumen). Tanpa nilai ini pemasang
    /// memakai `http://<IP-server>:3000` supaya halaman `/setup` bisa dibuka dari
    /// mesin lain sebelum domain/subdomain diarahkan. Nilai yang tidak cocok dengan
    /// origin peramban membuat login/form ditolak `CSRF_ORIGIN_MISMATCH`.
    ///
    /// Kunci lisensi/paket bawaan tertanam saat build rilis resmi
    /// (`EDUTREN_DEFAULT_*`); opsi di sini menimpanya.
    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct InstallArgs {
        pub domain: Option<String>,
        pub license_public_key: Option<String>,
        pub license_verify_url: Option<String>,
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
                    out.license_public_key = Some(normalize_key(&value, &flag)?)
                }
                "--license-verify-url" => out.license_verify_url = Some(normalize_domain(&value)?),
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

    /// Kunci publik Ed25519 dalam hex atau base64url (format yang diterima gateway).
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

    /// Nilai env lisensi/paket yang ditulis pemasang: opsi baris perintah, lalu
    /// bawaan rilis resmi yang tertanam saat build.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct KeySettings {
        license_public_key: String,
        license_verify_url: String,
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
            license_verify_url: pick(
                &args.license_verify_url,
                option_env!("EDUTREN_DEFAULT_LICENSE_VERIFY_URL"),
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

    /// Origin yang dipakai peramban saat penyiapan: IP server lebih dulu.
    ///
    /// Domain/subdomain biasanya baru diarahkan **setelah** penyiapan selesai, jadi
    /// bawaan pemasang adalah `http://<IP-server>:3000` agar halaman `/setup` bisa
    /// dibuka dari mesin lain. Bila server punya beberapa alamat, admin sebaiknya
    /// menjalankan `install --domain http://IP-yang-dipakai:3000`; nilai yang salah
    /// membuat login/form ditolak `CSRF_ORIGIN_MISMATCH`.
    fn default_origin() -> String {
        match server_ips().first() {
            Some(ip) => format!("http://{ip}:3000"),
            None => "http://127.0.0.1:3000".to_string(),
        }
    }

    /// Alamat IPv4 non-loopback yang dimiliki server, menurut `hostname -I`.
    ///
    /// Hanya untuk saran bawaan; alamat yang benar tetap ditentukan admin lewat
    /// `--domain` karena satu mesin bisa punya IP publik, IP LAN, dan jembatan
    /// container sekaligus.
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
        if cfg!(feature = "embedded") {
            println!(
                "PERINGATAN: binary ini memuat modul embedded. Pemasangan sidecar memakai build --no-default-features; EDUTREN_MODULES=sidecar pada binary ini tidak akan menemukan kode modul."
            );
        }
        let exe = std::env::current_exe()?;

        install_binary(&exe)?;
        create_layout()?;
        ensure_postgres()?;

        let fresh = !Path::new(ENV_FILE).exists();
        // Origin yang dipakai peramban. Prioritas: `--domain`, lalu berkas env yang
        // sudah ada (jangan menimpa domain final dengan IP), lalu IP server supaya
        // `/setup` bisa dibuka sebelum domain/subdomain diarahkan.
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
                        .map(|ip| format!("http://{ip}:3000"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                println!(
                    "Bila bukan alamat itu yang dipakai, jalankan ulang:\n  edutren-server install --domain http://IP-SERVER:3000"
                );
            }
        }
        // Kredensial selalu diketahui: dibuat baru pada instalasi pertama, dibaca
        // ulang dari berkas env pada instalasi berikutnya. Provisioning basis data
        // dijalankan pada kedua jalur supaya `install` ulang memulihkan role/basis
        // data yang terhapus, bukan selesai "sukses" dengan gateway yang tak bisa
        // konek.
        let (app_password, migration_password) = if fresh {
            let app = random_hex(24);
            let migrator = random_hex(24);
            write_env_file(&app, &migrator, &origin, &keys)?;
            (app, migrator)
        } else {
            println!("Environment {ENV_FILE} sudah ada; kredensial lama dipertahankan.");
            // IP/domain bisa berubah setelah penyiapan; hanya baris origin yang
            // diperbarui sehingga `install --domain …` cukup dijalankan ulang
            // ketika DNS siap, tanpa menyentuh kredensial.
            upsert_env_origin(ENV_FILE, &origin)?;
            upsert_env_key(ENV_FILE, "PUBLIC_APP_URL=", &origin)?;
            // Kunci hanya ditimpa bila diberikan eksplisit; bawaan build tidak
            // menimpa kunci yang sudah dikonfigurasi admin.
            for (key, value) in [
                ("EDUTREN_LICENSE_PUBLIC_KEY=", &args.license_public_key),
                ("EDUTREN_LICENSE_VERIFY_URL=", &args.license_verify_url),
                ("EDUTREN_LICENSE_ACTIVATE_URL=", &args.license_activate_url),
                (
                    "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=",
                    &args.module_public_key,
                ),
            ] {
                if let Some(value) = value {
                    upsert_env_key(ENV_FILE, key, value)?;
                }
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
        // `restart` (bukan hanya `enable --now`) agar env yang baru ditulis terbaca
        // pada instalasi ulang.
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
            fs::copy(exe, target)?;
            fs::set_permissions(target, fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    fn create_layout() -> anyhow::Result<()> {
        fs::create_dir_all("/etc/edutren")?;
        fs::create_dir_all(MODULES_DIR)?;
        fs::create_dir_all(WEB_DIR)?;
        // Berkas unggahan modul (ProtectSystem=strict membuat /var read-only).
        fs::create_dir_all("/var/lib/edutren/storage")?;
        fs::create_dir_all("/run/edutren")?;
        // Idempoten: useradd gagal bila pengguna sudah ada, dan itu bukan masalah.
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
        for path in ["/var/lib/edutren", MODULES_DIR, "/run/edutren"] {
            let _ = Command::new("chown")
                .args(["-R", "edutren:edutren", path])
                .status();
        }
        fs::set_permissions("/run/edutren", fs::Permissions::from_mode(0o750))?;
        fs::set_permissions("/etc/edutren", fs::Permissions::from_mode(0o750))?;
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
    ) -> String {
        // Binary embedded sudah memuat semua modul; hanya build
        // --no-default-features yang butuh mode sidecar.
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
# Lisensi: kunci publik Ed25519 penerbit token EDT1, URL verifikasi
# dan aktivasi console (satu token terikat ke satu IP server). APP_ENV=production
# menolak pembuatan ruang kerja bila kunci kosong (K-C).
EDUTREN_LICENSE_PUBLIC_KEY={license_key}
EDUTREN_LICENSE_VERIFY_URL={verify_url}
EDUTREN_LICENSE_ACTIVATE_URL={activate_url}
",
            module_key = keys.module_public_key,
            license_key = keys.license_public_key,
            verify_url = keys.license_verify_url,
            activate_url = keys.license_activate_url,
        )
    }

    /// Origin yang sedang tertulis di berkas env (`None` bila barisnya tidak ada).
    ///
    /// Dipakai saat `install` dijalankan ulang tanpa `--domain`: domain final yang
    /// sudah dikonfigurasi tidak boleh ditimpa IP hasil deteksi hanya karena
    /// perintahnya diulang (mis. setelah pembaruan binary).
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

    /// Perbarui `CORS_ALLOWED_ORIGINS` pada berkas env yang sudah ada.
    /// Dipakai saat `install --domain …` dijalankan ulang setelah domain/subdomain
    /// diarahkan: kredensial tidak disentuh, hanya origin yang dipindah. Baris lain
    /// (termasuk komentar) dipertahankan apa adanya.
    fn upsert_env_origin(path: &str, origin: &str) -> anyhow::Result<()> {
        upsert_env_key(path, "CORS_ALLOWED_ORIGINS=", origin)
    }

    /// Ganti atau tambahkan satu baris `KEY=nilai` tanpa menyentuh baris lain.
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
        // Role aplikasi hanya DML dan tunduk RLS; migrasi memakai pemilik skema.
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
        // Ekstensi dibuat sebagai superuser agar migrasi (dijalankan sebagai
        // edutren_migrator) cukup melihatnya sudah ada.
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

    /// Izinkan layanan me-restart dirinya sendiri dari panel admin tanpa shell root.
    fn write_restart_sudoers() -> anyhow::Result<()> {
        let path = "/etc/sudoers.d/edutren-restart";
        fs::write(
            path,
            "edutren ALL=(root) NOPASSWD: /usr/bin/systemctl restart edutren\n",
        )?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o440))?;
        Ok(())
    }

    fn write_web_unit(origin: &str) -> anyhow::Result<bool> {
        if !Path::new(WEB_DIR).join("build/index.js").exists() {
            return Ok(false);
        }
        if Command::new("node").arg("--version").output().is_err() {
            println!("Node belum terpasang; layanan web dilewati.");
            return Ok(false);
        }
        // SvelteKit memakai ORIGIN sebagai basis URL permintaan, sehingga nilai ini
        // harus sama persis dengan origin peramban (termasuk skema dan port).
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
ExecStart=/usr/bin/node build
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

    /// Kata sandi dari `DATABASE_URL`/`MIGRATION_DATABASE_URL` di berkas env.
    ///
    /// Dipakai saat `install` dijalankan ulang: role dan basis data dipulihkan
    /// dengan kata sandi yang sama, tanpa menulis ulang berkas env. Kata sandi
    /// dibuat pemasang sebagai hex, jadi tidak ada escape URL yang perlu diurai.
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
            InstallArgs, KeySettings, env_file_content, env_origin, env_password, normalize_domain,
            parse_args_from, upsert_env_key, upsert_env_origin,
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
                "--license-verify-url",
                "https://console.contoh.id/api/v1/licenses/verify",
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
                    license_public_key: Some("abcDEF_09-".into()),
                    license_verify_url: Some(
                        "https://console.contoh.id/api/v1/licenses/verify".into()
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
            assert!(args(&["--license-verify-url", "console.contoh.id"]).is_err());
            assert!(args(&["--license-activate-url", "console.contoh.id"]).is_err());
            assert!(args(&["--tidak-dikenal", "x"]).is_err());
        }

        #[test]
        fn env_baru_memuat_url_publik_dan_kunci() {
            let keys = KeySettings {
                license_public_key: "KUNCI_LISENSI".into(),
                license_verify_url: "https://console.contoh.id/api/v1/licenses/verify".into(),
                license_activate_url: "https://console.contoh.id/api/v1/licenses/activate".into(),
                module_public_key: "KUNCI_PAKET".into(),
            };
            let content =
                env_file_content("app", "mig", "https://sekolah.contoh.id", &keys, "a", "r");
            for line in [
                "PUBLIC_APP_URL=https://sekolah.contoh.id",
                "CORS_ALLOWED_ORIGINS=https://sekolah.contoh.id",
                "EDUTREN_LICENSE_PUBLIC_KEY=KUNCI_LISENSI",
                "EDUTREN_LICENSE_VERIFY_URL=https://console.contoh.id/api/v1/licenses/verify",
                "EDUTREN_LICENSE_ACTIVATE_URL=https://console.contoh.id/api/v1/licenses/activate",
                "EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=KUNCI_PAKET",
            ] {
                assert!(content.lines().any(|l| l == line), "baris hilang: {line}");
            }
            let empty = env_file_content(
                "a",
                "m",
                "http://10.0.0.2:3000",
                &KeySettings::default(),
                "a",
                "r",
            );
            assert!(empty.lines().any(|l| l == "EDUTREN_LICENSE_PUBLIC_KEY="));
            assert!(empty.lines().any(|l| l == "EDUTREN_LICENSE_ACTIVATE_URL="));
            assert!(
                empty
                    .lines()
                    .any(|l| l == "PUBLIC_APP_URL=http://10.0.0.2:3000")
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

        /// Berkas env sementara; nama unik per uji agar aman dijalankan paralel.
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

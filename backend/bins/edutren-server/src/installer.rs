//! Pemasang satu perintah untuk Ubuntu/Debian: `edutren-server install`.
//!
//! Menyiapkan PostgreSQL, pengguna sistem, berkas environment, unit systemd,
//! dan (bila ada) layanan web Node. Binary modul diunduh belakangan lewat
//! panel modul lalu diaktifkan dengan restart layanan.

#[cfg(unix)]
pub fn run() -> anyhow::Result<()> {
    unix_install::run()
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

    pub fn run() -> anyhow::Result<()> {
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
        if fresh {
            let app_password = random_hex(24);
            let migration_password = random_hex(24);
            write_env_file(&app_password, &migration_password)?;
            provision_database(&app_password, &migration_password)?;
        } else {
            println!("Environment {ENV_FILE} sudah ada; kredensial lama dipertahankan.");
        }

        write_api_unit()?;
        write_restart_sudoers()?;
        let web_ready = write_web_unit()?;

        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "--now", "edutren"])?;
        if web_ready {
            systemctl(&["enable", "--now", "edutren-web"])?;
        }

        println!("\nEdutren terpasang.");
        println!("- API      : http://127.0.0.1:8080");
        if web_ready {
            println!("- Web      : http://127.0.0.1:3000");
        } else {
            println!(
                "- Web      : belum aktif. Salin hasil build web ke {WEB_DIR}/build lalu jalankan\n             systemctl enable --now edutren-web (butuh Node 20+ di server)."
            );
        }
        println!("- Env      : {ENV_FILE}");
        println!("- Modul    : {MODULES_DIR}");
        println!(
            "- Langkah  : buka http://<domain>/setup untuk membuat admin global pertama,\n             lalu isi EDUTREN_MODULE_ARTIFACT_BASE di berkas env agar modul bisa diunduh."
        );
        println!("- Setiap perubahan modul butuh restart: systemctl restart edutren");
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

    fn write_env_file(app_password: &str, migration_password: &str) -> anyhow::Result<()> {
        // Binary embedded sudah memuat semua modul; hanya build
        // --no-default-features yang butuh mode sidecar.
        let modules_mode = if cfg!(feature = "embedded") {
            "embedded"
        } else {
            "sidecar"
        };
        let content = format!(
            "APP_ENV=production
APP_HOST=127.0.0.1
APP_PORT=8080
APP_PROFILE=lite
DATABASE_URL=postgres://edutren_app:{app_password}@127.0.0.1:5432/edutren
MIGRATION_DATABASE_URL=postgres://edutren_migrator:{migration_password}@127.0.0.1:5432/edutren
DATABASE_MAX_CONNECTIONS=20
JWT_ACCESS_SECRET={access}
JWT_REFRESH_SECRET={refresh}
CORS_ALLOWED_ORIGINS=http://127.0.0.1:3000
# Hanya proksi lokal (web/SvelteKit) yang boleh mengisi X-Forwarded-For (T-063).
TRUSTED_PROXIES=127.0.0.1,::1
EDUTREN_MODULES={modules_mode}
EDUTREN_MODULES_DIR={MODULES_DIR}
# Soket Unix modul (T-290); modul menolak koneksi dari UID selain gateway.
EDUTREN_MODULE_SOCKET_DIR=/run/edutren
# Penyimpanan lokal modul; satu-satunya jalur tulis di bawah ProtectSystem=strict.
LOCAL_STORAGE_DIR=/var/lib/edutren/storage
# Isi dengan folder rilis artefak, mis. https://artifacts.contoh.id/edutren/v0.1.0
EDUTREN_MODULE_ARTIFACT_BASE=
# Wajib untuk memasang modul: kunci publik Ed25519 publisher (hex). Tanpa ini
# checksum tanpa tanda tangan ditolak (T-125).
EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY=
# Versi paket di repositori offline agen (opsional; bawaan: segmen terakhir
# EDUTREN_MODULE_ARTIFACT_BASE).
EDUTREN_MODULE_PACKAGE_VERSION=
# Kosong = gateway menjalankan modul sendiri; isi untuk menyerahkan unit ke
# systemd lewat edutren-agent (T-304).
EDUTREN_AGENT_SOCKET=
# Cadangan bootstrap penempatan modul; utamakan halaman Server di dashboard.
EDUTREN_MODULE_NODES=
",
            access = random_hex(32),
            refresh = random_hex(32),
        );
        fs::write(ENV_FILE, content)?;
        fs::set_permissions(ENV_FILE, fs::Permissions::from_mode(0o640))?;
        let _ = Command::new("chown")
            .args(["root:edutren", ENV_FILE])
            .status();
        Ok(())
    }

    fn provision_database(app_password: &str, migration_password: &str) -> anyhow::Result<()> {
        let app = app_password.replace('\'', "''");
        let migrator = migration_password.replace('\'', "''");
        // T-020: role aplikasi hanya DML dan tunduk RLS; migrasi memakai pemilik skema.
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
# /run/edutren untuk soket Unix modul (T-290); dibuat systemd dengan pemilik edutren.
RuntimeDirectory=edutren
RuntimeDirectoryMode=0750
EnvironmentFile={ENV_FILE}
ExecStart={BIN_PATH}
Restart=on-failure
RestartSec=3
# Sidecar modul ikut berhenti saat layanan inti di-restart.
KillMode=control-group
# Pengerasan baseline (T-296); batas cgroup/IP menunggu manifest runtime (WP-3.1).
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

    fn write_web_unit() -> anyhow::Result<bool> {
        if !Path::new(WEB_DIR).join("build/index.js").exists() {
            return Ok(false);
        }
        if Command::new("node").arg("--version").output().is_err() {
            println!("Node belum terpasang; layanan web dilewati.");
            return Ok(false);
        }
        let unit = format!(
            "[Unit]
Description=Edutren Web (SvelteKit)
After=network.target edutren.service

[Service]
Type=simple
WorkingDirectory={WEB_DIR}
Environment=PUBLIC_API_BASE_URL_INTERNAL=http://127.0.0.1:8080/api/v1
Environment=ORIGIN=http://127.0.0.1:3000
Environment=HOST=127.0.0.1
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

    fn random_hex(bytes: usize) -> String {
        (0..bytes)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect()
    }
}

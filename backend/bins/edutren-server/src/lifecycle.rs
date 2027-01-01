//! Installation lifecycle: `edutren-server upgrade | rollback | uninstall` (F6.01).
//!
//! Complements `install`. `upgrade` keeps the active binary as `.prev`, installs the new
//! binary, then waits for `/health/live`; when it is not healthy, the old binary is restored
//! automatically. `rollback` swaps the active binary with `.prev`. Database migrations are not
//! reversed because migrations only move forward: back up the database before upgrading (see
//! `docs/07-deployment/backup-restore-runbook.md`).
//! `uninstall` stops and removes the units and binaries. Data and the env file stay
//! unless `--purge` is given. The PostgreSQL database is never deleted automatically.

#[cfg(unix)]
pub fn run(command: &str) -> anyhow::Result<()> {
    unix::run(command, std::env::args().skip(2).collect())
}

#[cfg(not(unix))]
pub fn run(_command: &str) -> anyhow::Result<()> {
    anyhow::bail!("Perintah ini hanya untuk Linux (Ubuntu/Debian).")
}

/// Copies `src` to `dst` through a temporary file and then renames it, so `dst` is never
/// half written. The result is executable (0755).
#[cfg(any(unix, test))]
pub fn replace_binary(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let tmp = sibling(dst, ".new");
    std::fs::copy(src, &tmp)?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&tmp, dst)
}

/// Swaps the contents of `active` and `prev`. Used by `rollback`; `prev` must exist.
#[cfg(any(unix, test))]
pub fn swap_binaries(active: &std::path::Path, prev: &std::path::Path) -> std::io::Result<()> {
    let tmp = sibling(active, ".swap");
    std::fs::rename(active, &tmp)?;
    if let Err(err) = std::fs::rename(prev, active) {
        // Restore the original position so the active binary is not lost.
        let _ = std::fs::rename(&tmp, active);
        return Err(err);
    }
    std::fs::rename(&tmp, prev)
}

/// Request body limit of the web unit: private file uploads are up to 5 MB (about 7 MB as
/// JSON), while adapter-node accepts 512 KB by default.
#[cfg(any(unix, test))]
pub const WEB_BODY_SIZE_LIMIT_LINE: &str = "Environment=BODY_SIZE_LIMIT=8M";

/// Adds settings that newer installers write to an existing `edutren-web.service`, so an
/// upgraded install behaves like a fresh one. Returns `None` when nothing is missing.
#[cfg(any(unix, test))]
pub fn upgrade_web_unit(unit: &str) -> Option<String> {
    if unit.lines().any(|line| {
        line.trim_start()
            .starts_with("Environment=BODY_SIZE_LIMIT=")
    }) {
        return None;
    }
    let mut out = String::with_capacity(unit.len() + WEB_BODY_SIZE_LIMIT_LINE.len() + 1);
    let mut inserted = false;
    for line in unit.split_inclusive('\n') {
        if !inserted && line.trim_start().starts_with("ExecStart=") {
            out.push_str(WEB_BODY_SIZE_LIMIT_LINE);
            out.push('\n');
            inserted = true;
        }
        out.push_str(line);
    }
    inserted.then_some(out)
}

#[cfg(any(unix, test))]
fn sibling(path: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::{replace_binary, swap_binaries};

    const BIN_PATH: &str = "/usr/local/bin/edutren-server";
    const PREV_PATH: &str = "/usr/local/bin/edutren-server.prev";
    const HEALTH_URL: &str = "http://127.0.0.1:8080/health/live";
    /// Written by installers before 0.1.7; the service no longer needs it.
    const SUDOERS: &str = "/etc/sudoers.d/edutren-restart";
    /// Stop order: no new update first, then web, then the core, then the agent.
    const SERVICES: [&str; 4] = [
        "edutren-update.path",
        "edutren-web",
        "edutren",
        "edutren-agent",
    ];
    const UNIT_FILES: [&str; 6] = [
        "edutren-update.path",
        "edutren-update.service",
        "edutren.service",
        "edutren-web.service",
        "edutren-agent.service",
        "edutren-module@.service",
    ];
    /// Directories removed by `uninstall --purge`: env, data, modules, and web files.
    const PURGE_DIRS: [&str; 5] = [
        "/etc/edutren",
        "/var/lib/edutren",
        "/var/lib/edutren-update",
        "/opt/edutren",
        "/usr/lib/edutren",
    ];
    const HEALTH_TIMEOUT: Duration = Duration::from_secs(30);

    const USAGE: &str = "pemakaian:
  edutren-server upgrade            (jalankan dari biner baru, mis. ./edutren-server upgrade)
  edutren-server rollback
  edutren-server uninstall [--purge]";

    pub fn run(command: &str, args: Vec<String>) -> anyhow::Result<()> {
        match command {
            "upgrade" | "rollback" if !args.is_empty() => {
                anyhow::bail!("{command} tidak menerima argumen\n{USAGE}")
            }
            "upgrade" => upgrade(),
            "rollback" => rollback(),
            "uninstall" => {
                let purge = parse_uninstall(&args)?;
                uninstall(purge)
            }
            other => anyhow::bail!("perintah tidak dikenal: {other}\n{USAGE}"),
        }
    }

    /// Only `--purge` is accepted; other arguments are rejected.
    fn parse_uninstall(args: &[String]) -> anyhow::Result<bool> {
        match args {
            [] => Ok(false),
            [flag] if flag == "--purge" => Ok(true),
            _ => anyhow::bail!(
                "argumen uninstall tidak dikenal: {}\n{USAGE}",
                args.join(" ")
            ),
        }
    }

    fn upgrade() -> anyhow::Result<()> {
        require_root()?;
        let exe = std::env::current_exe()?;
        let target = Path::new(BIN_PATH);
        let prev = Path::new(PREV_PATH);

        if target.exists() {
            fs::copy(target, prev)?;
            println!("Biner lama disimpan ke {PREV_PATH}.");
        }
        replace_binary(&exe, target)?;
        println!("Biner baru terpasang di {BIN_PATH}.");
        crate::installer::ensure_config_access()?;
        update_web_unit()?;
        if let Err(err) = run_migrations(target) {
            eprintln!("Sinkronisasi skema database gagal: {err}. Mengembalikan versi sebelumnya.");
            eprintln!(
                "Catatan: migrasi yang sudah terlanjur diterapkan tidak dibalik otomatis. Periksa status basis data dan pulihkan dari cadangan bila perlu."
            );
            if prev.exists() {
                let _ = replace_binary(prev, target);
                let _ = restart_stack();
            }
            anyhow::bail!("upgrade dibatalkan karena migrasi gagal: {err}");
        }
        restart_stack()?;
        remove_file_if_exists(Path::new(SUDOERS))?;

        if let Err(err) = wait_healthy() {
            eprintln!("Upgrade tidak sehat: {err}. Mengembalikan versi sebelumnya.");
            if prev.exists() {
                replace_binary(prev, target)?;
                restart_stack()?;
                wait_healthy().map_err(|e| anyhow::anyhow!("versi lama juga tidak sehat: {e}"))?;
                anyhow::bail!("upgrade dibatalkan; versi sebelumnya dipulihkan dan sehat");
            }
            anyhow::bail!("upgrade gagal dan tidak ada versi sebelumnya untuk dipulihkan");
        }

        // The new version already runs, so this must not turn a good upgrade into a failed one.
        if let Err(err) = crate::updater::install_units() {
            eprintln!("Pembaruan dari web belum aktif: {err}");
        }

        println!("Upgrade selesai dan sehat ({HEALTH_URL}).");
        println!(
            "Migrasi basis data yang baru diterapkan tidak dibalik oleh rollback. Cadangkan basis data\nsebelum upgrade berikutnya."
        );
        Ok(())
    }

    fn rollback() -> anyhow::Result<()> {
        require_root()?;
        let target = Path::new(BIN_PATH);
        let prev = Path::new(PREV_PATH);
        if !prev.exists() {
            anyhow::bail!(
                "tidak ada versi sebelumnya ({PREV_PATH}); rollback tidak bisa dilakukan"
            );
        }
        swap_binaries(target, prev)?;
        println!("Biner aktif ditukar dengan {PREV_PATH}.");
        restart_stack()?;
        wait_healthy()?;
        println!("Rollback selesai dan sehat.");
        println!(
            "Migrasi basis data tidak dibalik. Bila versi baru sudah menerapkan migrasi, pulihkan\nbasis data dari cadangan (lihat docs/07-deployment/backup-restore-runbook.md)."
        );
        Ok(())
    }

    fn uninstall(purge: bool) -> anyhow::Result<()> {
        require_root()?;
        for service in SERVICES {
            // A service that is not installed is not an error.
            let _ = systemctl(&["disable", "--now", service]);
        }
        for unit in UNIT_FILES {
            remove_file_if_exists(Path::new("/etc/systemd/system").join(unit).as_path())?;
        }
        remove_file_if_exists(Path::new(SUDOERS))?;
        remove_file_if_exists(Path::new(BIN_PATH))?;
        remove_file_if_exists(Path::new(PREV_PATH))?;
        let _ = systemctl(&["daemon-reload"]);

        if purge {
            for dir in PURGE_DIRS {
                let path = Path::new(dir);
                if path.exists() {
                    fs::remove_dir_all(path)?;
                    println!("Dihapus: {dir}");
                }
            }
            println!("Semua data dan berkas env dihapus (--purge).");
        } else {
            println!(
                "Data dan berkas env dipertahankan: {}. Gunakan --purge untuk menghapusnya.",
                PURGE_DIRS.join(", ")
            );
        }
        println!(
            "Basis data PostgreSQL tidak dihapus. Bila perlu dihapus, lakukan setelah cadangan:\n  sudo -u postgres dropdb edutren"
        );
        Ok(())
    }

    /// Brings an existing `edutren-web.service` up to the current installer's settings.
    fn update_web_unit() -> anyhow::Result<()> {
        let path = Path::new("/etc/systemd/system/edutren-web.service");
        let Ok(unit) = fs::read_to_string(path) else {
            return Ok(());
        };
        if let Some(updated) = super::upgrade_web_unit(&unit) {
            fs::write(path, updated)?;
            println!("Unit edutren-web diperbarui: batas ukuran unggahan 8 MB.");
        }
        Ok(())
    }

    /// Runs core and installed-module database migrations with the new binary before
    /// restarting the live service, loading `/etc/edutren/edutren.env` (using
    /// `MIGRATION_DATABASE_URL` when set, else `DATABASE_URL`).
    fn run_migrations(binary: &Path) -> anyhow::Result<()> {
        let mut cmd = Command::new(binary);
        cmd.env("APP_MODE", "migrate");
        let env_path = Path::new("/etc/edutren/edutren.env");
        if env_path.exists() {
            let env_text = fs::read_to_string(env_path)
                .map_err(|e| anyhow::anyhow!("gagal membaca {}: {e}", env_path.display()))?;
            for raw in env_text.lines() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let line = line.strip_prefix("export ").map(str::trim).unwrap_or(line);
                if let Some((k, v)) = line.split_once('=') {
                    let key = k.trim();
                    let v = v.trim();
                    let val = if v.len() >= 2
                        && ((v.starts_with('"') && v.ends_with('"'))
                            || (v.starts_with('\'') && v.ends_with('\'')))
                    {
                        &v[1..v.len() - 1]
                    } else {
                        v
                    };
                    if !key.is_empty() {
                        cmd.env(key, val);
                    }
                }
            }
        }
        println!("Menjalankan sinkronisasi skema database (APP_MODE=migrate)...");
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("APP_MODE=migrate keluar dengan status {status}");
        }
        println!("Skema inti dan modul terpasang tersinkronisasi.");
        Ok(())
    }

    fn restart_stack() -> anyhow::Result<()> {
        systemctl(&["daemon-reload"])?;
        systemctl(&["restart", "edutren"])?;
        if is_active("edutren-web") {
            systemctl(&["restart", "edutren-web"])?;
        }
        Ok(())
    }

    /// Wait until `/health/live` is healthy, up to `HEALTH_TIMEOUT`. Needs `curl` on the server.
    fn wait_healthy() -> anyhow::Result<()> {
        let deadline = Instant::now() + HEALTH_TIMEOUT;
        loop {
            let healthy = Command::new("curl")
                .args(["-fsS", "--max-time", "3", "-o", "/dev/null", HEALTH_URL])
                // Connection errors are expected while the service starts.
                .stderr(std::process::Stdio::null())
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
            if healthy {
                return Ok(());
            }
            if Instant::now() >= deadline {
                anyhow::bail!(
                    "{HEALTH_URL} tidak sehat dalam {} detik",
                    HEALTH_TIMEOUT.as_secs()
                );
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn is_active(unit: &str) -> bool {
        Command::new("systemctl")
            .args(["is-active", "--quiet", unit])
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    fn remove_file_if_exists(path: &Path) -> anyhow::Result<()> {
        match fs::remove_file(path) {
            Ok(()) => {
                println!("Dihapus: {}", path.display());
                Ok(())
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    fn require_root() -> anyhow::Result<()> {
        let output = Command::new("id").arg("-u").output()?;
        let uid = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if uid != "0" {
            anyhow::bail!("Jalankan sebagai root: sudo edutren-server <perintah>");
        }
        Ok(())
    }

    fn systemctl(args: &[&str]) -> anyhow::Result<()> {
        let status = Command::new("systemctl").args(args).status()?;
        if !status.success() {
            anyhow::bail!("systemctl {} gagal ({status})", args.join(" "));
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::parse_uninstall;

        fn args(list: &[&str]) -> Vec<String> {
            list.iter().map(|item| item.to_string()).collect()
        }

        #[test]
        fn uninstall_menerima_purge_saja() {
            assert!(!parse_uninstall(&args(&[])).unwrap());
            assert!(parse_uninstall(&args(&["--purge"])).unwrap());
            assert!(parse_uninstall(&args(&["--hapus"])).is_err());
            assert!(parse_uninstall(&args(&["--purge", "--force"])).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WEB_BODY_SIZE_LIMIT_LINE, replace_binary, swap_binaries, upgrade_web_unit};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("edutren-lifecycle-{tag}-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn replace_binary_menyalin_dan_membuat_bisa_dieksekusi() {
        let dir = temp_dir("replace");
        let src = dir.join("baru");
        let dst = dir.join("aktif");
        fs::write(&src, b"versi baru").unwrap();
        fs::write(&dst, b"versi lama").unwrap();
        fs::set_permissions(&dst, fs::Permissions::from_mode(0o700)).unwrap();

        replace_binary(&src, &dst).unwrap();

        assert_eq!(fs::read(&dst).unwrap(), b"versi baru");
        assert_eq!(
            fs::metadata(&dst).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert!(
            !dir.join("aktif.new").exists(),
            "berkas sementara dibersihkan"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_binaries_menukar_isi_dua_berkas() {
        let dir = temp_dir("swap");
        let aktif = dir.join("aktif");
        let prev = dir.join("prev");
        fs::write(&aktif, b"baru").unwrap();
        fs::write(&prev, b"lama").unwrap();

        swap_binaries(&aktif, &prev).unwrap();

        assert_eq!(fs::read(&aktif).unwrap(), b"lama");
        assert_eq!(fs::read(&prev).unwrap(), b"baru");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_gagal_tanpa_menghilangkan_biner_aktif() {
        let dir = temp_dir("swap-gagal");
        let aktif = dir.join("aktif");
        let prev = dir.join("tidak-ada");
        fs::write(&aktif, b"aktif").unwrap();

        assert!(swap_binaries(&aktif, &prev).is_err());
        assert_eq!(
            fs::read(&aktif).unwrap(),
            b"aktif",
            "biner aktif dipulihkan"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    const OLD_WEB_UNIT: &str =
        "[Service]\nEnvironment=XFF_DEPTH=1\nExecStart=/usr/bin/node build\nRestart=on-failure\n";

    #[test]
    fn upgrade_web_unit_adds_the_body_limit_before_exec_start() {
        let updated = upgrade_web_unit(OLD_WEB_UNIT).expect("an old unit needs an update");
        assert_eq!(
            updated,
            format!(
                "[Service]\nEnvironment=XFF_DEPTH=1\n{WEB_BODY_SIZE_LIMIT_LINE}\nExecStart=/usr/bin/node build\nRestart=on-failure\n"
            )
        );
    }

    #[test]
    fn upgrade_web_unit_keeps_an_existing_body_limit() {
        let unit = "[Service]\nEnvironment=BODY_SIZE_LIMIT=20M\nExecStart=/usr/bin/node build\n";
        assert!(upgrade_web_unit(unit).is_none());
        let fresh = upgrade_web_unit(OLD_WEB_UNIT).unwrap();
        assert!(upgrade_web_unit(&fresh).is_none());
    }

    #[test]
    fn upgrade_web_unit_leaves_a_unit_without_exec_start() {
        assert!(upgrade_web_unit("[Service]\nEnvironment=PORT=3000\n").is_none());
    }
}

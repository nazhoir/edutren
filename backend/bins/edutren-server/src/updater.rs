//! Root side of an update started from the web (K-124).
//!
//! `edutren-update.path` starts `edutren-server apply-update` when the API leaves a request (see
//! `edutren_core::system_update`). Everything in that request is untrusted: this process only
//! takes a release number from it, refuses anything that is not newer than what is installed, and
//! then runs the `update.sh` that the installer put in a folder only root can change.

#[cfg(unix)]
pub use unix::{apply, enable, install_units};

#[cfg(not(unix))]
pub fn apply() -> anyhow::Result<()> {
    anyhow::bail!("Perintah ini hanya untuk Linux (Ubuntu/Debian).")
}

#[cfg(not(unix))]
pub fn enable() -> anyhow::Result<()> {
    anyhow::bail!("Perintah ini hanya untuk Linux (Ubuntu/Debian).")
}

/// What to tell the admin after `update.sh` failed: its own failure lines, without the rest of
/// the log.
#[cfg(any(unix, test))]
fn failure_message(log: &str) -> String {
    let pick = |mark: &str| -> Vec<&str> {
        log.lines()
            .filter_map(|line| line.trim().strip_prefix(mark))
            .map(str::trim)
            .collect()
    };
    let checks = pick("[GAGAL]");
    let fatal = pick("GAGAL:");
    let text = if !checks.is_empty() {
        format!("Server belum siap diperbarui: {}.", checks.join("; "))
    } else if let Some(last) = fatal.last() {
        format!("{last}.")
    } else if let Some(line) = log
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("Pembaruan ke "))
    {
        line.to_string()
    } else {
        "Pembaruan berhenti dengan galat.".to_string()
    };
    text.chars().take(500).collect()
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::io::Read;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use chrono::Utc;
    use edutren_core::system_update::{
        LOG_FILE, READY_FILE, REQUEST_FILE, STATE_DIR, STATUS_FILE, STEP_FILE, UpdateRequest,
        UpdateState, UpdateStatus, release_tag,
    };
    use edutren_core::system_version::{compare_version, current_version};

    use crate::lifecycle::replace_binary;

    const SCRIPT: &str = "/usr/lib/edutren/update.sh";
    const PATH_UNIT: &str = "/etc/systemd/system/edutren-update.path";
    const SERVICE_UNIT: &str = "/etc/systemd/system/edutren-update.service";
    const MAX_REQUEST_BYTES: u64 = 4 * 1024;

    const PATH_UNIT_TEXT: &str = "[Unit]
Description=Menunggu permintaan pembaruan Edutren dari web

[Path]
PathExists=/var/lib/edutren/update-request.json

[Install]
WantedBy=multi-user.target
";

    // Not hardened like the API unit: it replaces binaries and units and runs pg_dump.
    const SERVICE_UNIT_TEXT: &str = "[Unit]
Description=Pembaruan Edutren yang diminta dari web
After=network-online.target

[Service]
Type=oneshot
# Opsional: EDUTREN_REPO, EDUTREN_BACKUP_DIR, EDUTREN_RELEASE_PUBKEY.
EnvironmentFile=-/etc/edutren/update.env
ExecStart=/usr/local/bin/edutren-server apply-update
TimeoutStartSec=60min
ProtectHome=yes
PrivateTmp=yes
";

    struct Paths {
        request: PathBuf,
        state: PathBuf,
        script: PathBuf,
    }

    impl Default for Paths {
        fn default() -> Self {
            Self {
                request: PathBuf::from(REQUEST_FILE),
                state: PathBuf::from(STATE_DIR),
                script: PathBuf::from(SCRIPT),
            }
        }
    }

    pub fn apply() -> anyhow::Result<()> {
        require_root()?;
        apply_in(&Paths::default(), &current_version())
    }

    /// `edutren-server enable-web-update`: the same step as in an upgrade, on its own.
    pub fn enable() -> anyhow::Result<()> {
        require_root()?;
        install_units()
    }

    fn require_root() -> anyhow::Result<()> {
        let output = Command::new("id").arg("-u").output()?;
        if String::from_utf8_lossy(&output.stdout).trim() != "0" {
            anyhow::bail!("Jalankan sebagai root: sudo edutren-server <perintah>");
        }
        Ok(())
    }

    /// Takes the request away before looking at it, so a bad one cannot start this again. The
    /// folder belongs to the API user, hence no symlinks, no pipes, and a size limit.
    fn take_request(path: &Path) -> anyhow::Result<UpdateRequest> {
        let opened = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path);
        fs::remove_file(path)?;
        let file = opened?;
        if !file.metadata()?.is_file() {
            anyhow::bail!("permintaan pembaruan bukan berkas biasa");
        }
        let mut text = String::new();
        file.take(MAX_REQUEST_BYTES).read_to_string(&mut text)?;
        Ok(serde_json::from_str(&text)?)
    }

    fn write_status(paths: &Paths, status: &UpdateStatus) -> anyhow::Result<()> {
        let target = paths.state.join(STATUS_FILE);
        let draft = paths.state.join("status.json.new");
        fs::write(&draft, serde_json::to_vec(status)?)?;
        fs::set_permissions(&draft, fs::Permissions::from_mode(0o644))?;
        fs::rename(draft, target)?;
        Ok(())
    }

    fn apply_in(paths: &Paths, current: &str) -> anyhow::Result<()> {
        let request = take_request(&paths.request)?;
        let _ = fs::remove_file(paths.state.join(STEP_FILE));
        let log_path = paths.state.join(LOG_FILE);
        let log = fs::File::create(&log_path)?;
        fs::set_permissions(&log_path, fs::Permissions::from_mode(0o644))?;
        let mut status = UpdateStatus {
            id: request.id,
            state: UpdateState::Running,
            message: None,
            finished_at: None,
        };
        write_status(paths, &status)?;

        let result = run(paths, &request.version, current, log);
        status.state = if result.is_ok() {
            UpdateState::Succeeded
        } else {
            UpdateState::Failed
        };
        status.message = result.as_ref().err().map(ToString::to_string);
        status.finished_at = Some(Utc::now());
        write_status(paths, &status)?;
        result
    }

    fn run(paths: &Paths, version: &str, current: &str, log: fs::File) -> anyhow::Result<()> {
        let Some(tag) = release_tag(version) else {
            anyhow::bail!("Versi yang diminta tidak sah.");
        };
        // Never backwards: an older release cannot read a database that is already migrated.
        if !compare_version(&tag, current).is_gt() {
            anyhow::bail!("Versi {tag} tidak lebih baru dari yang terpasang ({current}).");
        }
        let ended = Command::new("bash")
            .arg(&paths.script)
            .args(["--version", &tag, "--yes"])
            .env("EDUTREN_STEP_FILE", paths.state.join(STEP_FILE))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .status()
            .map_err(|error| anyhow::anyhow!("update.sh tidak dapat dijalankan: {error}"))?;
        if ended.success() {
            return Ok(());
        }
        let text = fs::read(paths.state.join(LOG_FILE)).unwrap_or_default();
        anyhow::bail!(super::failure_message(&String::from_utf8_lossy(&text)))
    }

    /// Turns on updating from the web. `update.sh` lies next to the binary in a release package; a
    /// server installed from a self-built binary has none, and keeps updating by hand.
    pub fn install_units() -> anyhow::Result<()> {
        let source = std::env::current_exe()?.with_file_name("update.sh");
        if source.exists() && source != Path::new(SCRIPT) {
            fs::create_dir_all("/usr/lib/edutren")?;
            // Renamed into place: bash may be reading the old script right now.
            replace_binary(&source, Path::new(SCRIPT))?;
        }
        if !Path::new(SCRIPT).exists() {
            println!(
                "Pembaruan dari web tidak diaktifkan: update.sh tidak ada di samping biner ini."
            );
            return Ok(());
        }
        fs::create_dir_all(STATE_DIR)?;
        fs::set_permissions(STATE_DIR, fs::Permissions::from_mode(0o750))?;
        run_ok("chown", &["root:edutren", STATE_DIR])?;
        fs::write(PATH_UNIT, PATH_UNIT_TEXT)?;
        fs::write(SERVICE_UNIT, SERVICE_UNIT_TEXT)?;
        run_ok("systemctl", &["daemon-reload"])?;
        run_ok("systemctl", &["enable", "--now", "edutren-update.path"])?;
        let ready = Path::new(STATE_DIR).join(READY_FILE);
        fs::write(&ready, "")?;
        fs::set_permissions(&ready, fs::Permissions::from_mode(0o644))?;
        println!("Pembaruan dari web aktif (menu Server > Versi & pembaruan).");
        Ok(())
    }

    fn run_ok(program: &str, args: &[&str]) -> anyhow::Result<()> {
        let status = Command::new(program).args(args).status()?;
        if !status.success() {
            anyhow::bail!("{program} {} gagal ({status})", args.join(" "));
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use edutren_core::system_update::{UpdateRequest, UpdateState, UpdateStatus};
        use uuid::Uuid;

        struct Server {
            dir: PathBuf,
            paths: Paths,
        }

        impl Server {
            /// A server whose `update.sh` is `script`.
            fn new(script: &str) -> Self {
                let dir = std::env::temp_dir().join(format!("edutren-apply-{}", Uuid::now_v7()));
                let paths = Paths {
                    request: dir.join("request.json"),
                    state: dir.join("state"),
                    script: dir.join("update.sh"),
                };
                fs::create_dir_all(&paths.state).unwrap();
                fs::write(&paths.script, script).unwrap();
                Self { dir, paths }
            }

            fn ask(&self, version: &str) -> Uuid {
                let id = Uuid::now_v7();
                let request = UpdateRequest {
                    id,
                    version: version.to_string(),
                };
                fs::write(&self.paths.request, serde_json::to_vec(&request).unwrap()).unwrap();
                id
            }

            fn status(&self) -> UpdateStatus {
                serde_json::from_slice(&fs::read(self.paths.state.join(STATUS_FILE)).unwrap())
                    .unwrap()
            }

            fn ran(&self) -> bool {
                self.dir.join("ran").exists()
            }
        }

        impl Drop for Server {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.dir);
            }
        }

        const OK_SCRIPT: &str = "echo \"$@\" > \"$(dirname \"$0\")/ran\"; echo INSTALL > \"$EDUTREN_STEP_FILE\"; echo selesai\n";

        #[test]
        fn a_newer_release_is_installed_and_reported() {
            let server = Server::new(OK_SCRIPT);
            let id = server.ask("0.2.0");
            apply_in(&server.paths, "v0.1.6").unwrap();
            let status = server.status();
            assert_eq!((status.id, status.state), (id, UpdateState::Succeeded));
            assert!(status.finished_at.is_some());
            assert_eq!(
                fs::read_to_string(server.dir.join("ran")).unwrap().trim(),
                "--version v0.2.0 --yes"
            );
            assert_eq!(
                fs::read_to_string(server.paths.state.join(LOG_FILE)).unwrap(),
                "selesai\n"
            );
            assert!(!server.paths.request.exists(), "the request is used once");
        }

        #[test]
        fn an_older_equal_or_odd_version_never_reaches_the_script() {
            for version in [
                "v0.1.5",
                "v0.1.6",
                "latest",
                "../../x",
                "v0.2.0 --skip-backup",
            ] {
                let server = Server::new(OK_SCRIPT);
                server.ask(version);
                assert!(apply_in(&server.paths, "v0.1.6").is_err(), "{version}");
                assert_eq!(server.status().state, UpdateState::Failed);
                assert!(!server.ran(), "{version}");
                assert!(!server.paths.request.exists());
            }
        }

        #[test]
        fn a_link_or_extra_field_is_not_a_request() {
            let server = Server::new(OK_SCRIPT);
            let real = server.dir.join("other.json");
            fs::write(
                &real,
                format!("{{\"id\":\"{}\",\"version\":\"v9.0.0\"}}", Uuid::now_v7()),
            )
            .unwrap();
            std::os::unix::fs::symlink(&real, &server.paths.request).unwrap();
            assert!(apply_in(&server.paths, "v0.1.6").is_err());
            assert!(real.exists() && !server.paths.request.exists());

            fs::write(
                &server.paths.request,
                format!(
                    "{{\"id\":\"{}\",\"version\":\"v9.0.0\",\"repo\":\"x/y\"}}",
                    Uuid::now_v7()
                ),
            )
            .unwrap();
            assert!(apply_in(&server.paths, "v0.1.6").is_err());
            assert!(!server.ran());
        }

        #[test]
        fn a_failed_script_reports_its_own_reason() {
            let server =
                Server::new("echo 'GAGAL: checksum edutren-web tidak cocok' >&2; exit 1\n");
            server.ask("v0.2.0");
            assert!(apply_in(&server.paths, "v0.1.6").is_err());
            let status = server.status();
            assert_eq!(status.state, UpdateState::Failed);
            assert_eq!(
                status.message.as_deref(),
                Some("checksum edutren-web tidak cocok.")
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::failure_message;

    #[test]
    fn the_reason_is_taken_from_the_log() {
        assert_eq!(
            failure_message(
                "  [ OK ]  root\n  [GAGAL] pg_dump tidak ditemukan\n  [GAGAL] disk penuh\n\nServer belum siap"
            ),
            "Server belum siap diperbarui: pg_dump tidak ditemukan; disk penuh."
        );
        assert_eq!(
            failure_message(
                "Upgrade tidak sehat\n\nPembaruan ke v0.2.0 gagal; versi v0.1.6 dipulihkan.\nCadangan database: /x"
            ),
            "Pembaruan ke v0.2.0 gagal; versi v0.1.6 dipulihkan."
        );
        assert_eq!(
            failure_message("apa saja"),
            "Pembaruan berhenti dengan galat."
        );
    }
}

//! Operasi tetap agen (T-304). Setiap operasi hanya menyentuh jalur yang
//! diturunkan dari nama modul tervalidasi dan menjalankan perintah dengan
//! argumen tetap (tanpa shell).

use std::os::unix::fs::PermissionsExt;

use ring::rand::SecureRandom;
use tokio::process::Command;

use crate::{
    config::Config,
    package, paths,
    protocol::{self, AgentError, Operation, Response},
};

const MAX_PACKAGE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_LOG_BYTES: usize = 64 * 1024;

pub async fn execute(operation: Operation, config: &Config) -> Response {
    match operation {
        Operation::Install { module, version } => install(&module, &version, config).await,
        Operation::Remove { module } => remove(&module, config).await,
        Operation::Start { module } => control(&module, "start", config).await,
        Operation::Stop { module } => control(&module, "stop", config).await,
        Operation::Status { module } => status(&module, config).await,
        Operation::Logs { module, lines } => logs(&module, lines, config).await,
        Operation::CreateDbRole { module } => create_db_role(&module, config).await,
    }
}

async fn install(module: &str, version: &str, config: &Config) -> Response {
    let directory = match paths::repository_version(&config.repository, version) {
        Ok(directory) => directory,
        Err(error) => return Response::error(error.code, error.message),
    };
    let index_path = directory.join("index.json");
    let signature_path = directory.join("index.json.sig");
    let index_bytes = match tokio::fs::read(&index_path).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::error(
                "AGENT_REPOSITORY_MISSING",
                format!("{} tidak ditemukan.", index_path.display()),
            );
        }
    };
    let signature = match tokio::fs::read_to_string(&signature_path).await {
        Ok(signature) => signature,
        Err(_) => {
            return Response::error(
                "AGENT_UNSIGNED_PACKAGE",
                "index.json.sig tidak ada; paket tanpa tanda tangan ditolak.",
            );
        }
    };
    let index = match package::verify_index(&index_bytes, &signature, &config.publisher_key) {
        Ok(index) => index,
        Err(error) => return Response::error(error.code, error.message),
    };
    let name = protocol::artifact(module, &config.arch);
    let expected = match package::artifact_checksum(&index, &name) {
        Ok(expected) => expected,
        Err(error) => return Response::error(error.code, error.message),
    };
    let artifact_path = directory.join(&name);
    let metadata = match tokio::fs::metadata(&artifact_path).await {
        Ok(metadata) => metadata,
        Err(_) => {
            return Response::error(
                "AGENT_PACKAGE_MISSING",
                format!("{} tidak ada di repositori.", artifact_path.display()),
            );
        }
    };
    if metadata.len() > MAX_PACKAGE_BYTES {
        return Response::error("AGENT_PACKAGE_TOO_LARGE", "Paket modul melebihi 200 MB.");
    }
    let bytes = match tokio::fs::read(&artifact_path).await {
        Ok(bytes) => bytes,
        Err(error) => return Response::error("AGENT_PACKAGE_READ_FAILED", error.to_string()),
    };
    if let Err(error) = package::verify_artifact(&name, &bytes, &expected) {
        return Response::error(error.code, error.message);
    }

    if let Err(error) = tokio::fs::create_dir_all(&config.paths.modules).await {
        return Response::error("AGENT_IO", error.to_string());
    }
    let staging = config.paths.modules.join(format!(".{name}.part"));
    let target = config.paths.binary(module);
    if let Err(error) = tokio::fs::write(&staging, &bytes).await {
        return Response::error("AGENT_IO", error.to_string());
    }
    if let Err(error) =
        tokio::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)).await
    {
        return Response::error("AGENT_IO", error.to_string());
    }
    if let Err(error) = tokio::fs::rename(&staging, &target).await {
        let _ = tokio::fs::remove_file(&staging).await;
        return Response::error("AGENT_IO", error.to_string());
    }
    let _ = systemctl(config, &["daemon-reload"]).await;
    tracing::info!(%module, %version, path = %target.display(), "modul terpasang");
    Response::with_detail("INSTALLED", target.display().to_string())
}

async fn remove(module: &str, config: &Config) -> Response {
    let unit = protocol::unit(module);
    let _ = systemctl(config, &["stop", &unit]).await;
    let _ = systemctl(config, &["disable", &unit]).await;

    let binary = config.paths.binary(module);
    if let Err(error) = tokio::fs::remove_file(&binary).await {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Response::error("AGENT_IO", error.to_string());
        }
    }
    let _ = tokio::fs::remove_dir_all(config.paths.dropin_dir(module)).await;
    let _ = tokio::fs::remove_file(config.paths.credential(module)).await;
    let _ = systemctl(config, &["daemon-reload"]).await;
    tracing::info!(%module, "modul dicopot");
    Response::ok("REMOVED")
}

async fn control(module: &str, action: &str, config: &Config) -> Response {
    let unit = protocol::unit(module);
    match systemctl(config, &[action, &unit]).await {
        Ok(output) if output.status.success() => Response::ok(if action == "start" {
            "STARTED"
        } else {
            "STOPPED"
        }),
        Ok(output) => Response::error(
            "AGENT_SYSTEMD_FAILED",
            format!(
                "systemctl {action} {unit}: {}",
                stderr(&output.stderr).unwrap_or_else(|| format!("kode {}", output.status))
            ),
        ),
        Err(error) => Response::error(error.code, error.message),
    }
}

async fn status(module: &str, config: &Config) -> Response {
    let unit = protocol::unit(module);
    match systemctl(config, &["is-active", &unit]).await {
        Ok(output) => {
            let state = stdout(&output.stdout).unwrap_or_else(|| "unknown".to_string());
            let status = if output.status.success() {
                "RUNNING"
            } else {
                "STOPPED"
            };
            Response::with_detail(status, state)
        }
        Err(error) => Response::error(error.code, error.message),
    }
}

async fn logs(module: &str, lines: u32, config: &Config) -> Response {
    let unit = protocol::unit(module);
    let count = lines.to_string();
    let output = Command::new(&config.journalctl)
        .args(["-u", &unit, "-n", &count, "--no-pager", "-o", "cat"])
        .env("LC_ALL", "C")
        .output()
        .await;
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            Response::with_detail("LOGS", protocol::truncate(&text, MAX_LOG_BYTES))
        }
        Ok(output) => Response::error(
            "AGENT_LOGS_FAILED",
            stderr(&output.stderr).unwrap_or_else(|| format!("kode {}", output.status)),
        ),
        Err(error) => Response::error("AGENT_JOURNAL_UNAVAILABLE", error.to_string()),
    }
}

async fn create_db_role(module: &str, config: &Config) -> Response {
    let role = format!("edutren_m_{module}");
    let password = match random_hex(24) {
        Ok(password) => password,
        Err(error) => return Response::error(error.code, error.message),
    };
    let sql = "DO $do$ BEGIN \
         IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'role') THEN \
           EXECUTE format('CREATE ROLE %I LOGIN PASSWORD %L', :'role', :'password'); \
         ELSE \
           EXECUTE format('ALTER ROLE %I LOGIN PASSWORD %L', :'role', :'password'); \
         END IF; \
       END $do$;";
    let output = Command::new(&config.psql)
        .args([
            "--no-psqlrc",
            "--quiet",
            "--set",
            &format!("role={role}"),
            "--set",
            &format!("password={password}"),
            "--command",
            sql,
        ])
        .env("LC_ALL", "C")
        .output()
        .await;
    match output {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            return Response::error(
                "AGENT_DB_ROLE_FAILED",
                stderr(&output.stderr).unwrap_or_else(|| format!("kode {}", output.status)),
            );
        }
        Err(error) => {
            return Response::error("AGENT_PSQL_UNAVAILABLE", error.to_string());
        }
    }

    let directory = &config.paths.credentials;
    if let Err(error) = tokio::fs::create_dir_all(directory).await {
        return Response::error("AGENT_IO", error.to_string());
    }
    let _ = tokio::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o750)).await;
    let file = config.paths.credential(module);
    let body = format!("EDUTREN_DB_USER={role}\nEDUTREN_DB_PASSWORD={password}\n");
    if let Err(error) = tokio::fs::write(&file, body.as_bytes()).await {
        return Response::error("AGENT_IO", error.to_string());
    }
    if let Err(error) =
        tokio::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).await
    {
        return Response::error("AGENT_IO", error.to_string());
    }
    tracing::info!(%module, %role, path = %file.display(), "peran DB modul siap");
    Response::with_detail("CREATED", format!("peran {role} siap"))
}

async fn systemctl(config: &Config, args: &[&str]) -> Result<std::process::Output, AgentError> {
    Command::new(&config.systemctl)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .await
        .map_err(|error| {
            AgentError::new(
                "AGENT_SYSTEMD_UNAVAILABLE",
                format!("systemctl tidak dapat dijalankan: {error}"),
            )
        })
}

fn random_hex(bytes: usize) -> Result<String, AgentError> {
    let mut buffer = vec![0u8; bytes];
    ring::rand::SystemRandom::new()
        .fill(&mut buffer)
        .map_err(|_| AgentError::new("AGENT_RANDOM_FAILED", "Gagal membuat kata sandi acak."))?;
    Ok(hex::encode(buffer))
}

fn stdout(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn stderr(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes).trim().to_string();
    (!text.is_empty()).then(|| protocol::truncate(&text, 2000).to_string())
}

#[cfg(test)]
mod tests {
    use crate::protocol::truncate;

    #[test]
    fn log_dipotong_di_batas_karakter() {
        let text = "baris\n".repeat(1000);
        let cut = truncate(&text, 32);
        assert_eq!(cut.len(), 32);
        assert!(text.starts_with(cut));
    }

    #[test]
    fn teks_pendek_tidak_berubah() {
        assert_eq!(truncate("ok", 32), "ok");
    }
}

//! `edutren-agent` — root daemon for module operations.
//!
//! The gateway (user `edutren`) connects to a Unix socket; the agent checks the
//! peer UID with `SO_PEERCRED`, validates the request, then runs a fixed
//! operation without a shell. The agent never accepts file paths from the caller.

// The protocol/paths/package modules are only used by the Unix daemon; on Windows
// they are still compiled so their unit tests run with `cargo test`.
#![cfg_attr(not(unix), allow(dead_code))]

mod config;
#[cfg(unix)]
mod ops;
mod package;
mod paths;
mod protocol;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    unix_main::run()
}

#[cfg(not(unix))]
fn main() {
    eprintln!("edutren-agent hanya tersedia untuk Linux (systemd).");
    std::process::exit(1);
}

#[cfg(unix)]
mod unix_main {
    use std::os::unix::fs::PermissionsExt;
    use std::process::ExitCode;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use crate::{config, ops, package, protocol};

    /// One request per connection, capped at 8 KiB so the gateway cannot
    /// flood the agent with a huge body.
    const MAX_REQUEST_BYTES: u64 = 8 * 1024;

    pub fn run() -> ExitCode {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "edutren_agent=info".into()),
            )
            .init();

        let config = match config::parse_args(std::env::args().skip(1)) {
            Ok(Some(config)) => config,
            Ok(None) => {
                print!("{}", config::HELP);
                return ExitCode::SUCCESS;
            }
            Err(message) => {
                eprintln!("edutren-agent: {message}");
                eprintln!("pakai --help untuk daftar opsi");
                return ExitCode::FAILURE;
            }
        };

        let owner = unsafe { libc::geteuid() };
        if owner != 0 {
            eprintln!("edutren-agent: harus dijalankan sebagai root (uid 0), sekarang {owner}");
            return ExitCode::FAILURE;
        }
        if package::decode_hex(&config.publisher_key).is_none_or(|key| key.len() != 32) {
            eprintln!("edutren-agent: --public-key harus hex Ed25519 32 bita");
            return ExitCode::FAILURE;
        }

        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("edutren-agent: gagal membuat runtime: {error}");
                return ExitCode::FAILURE;
            }
        };
        match runtime.block_on(serve(config)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("edutren-agent: {error:#}");
                ExitCode::FAILURE
            }
        }
    }

    async fn serve(config: config::Config) -> anyhow::Result<()> {
        let _ = tokio::fs::remove_file(&config.socket).await;
        let listener = tokio::net::UnixListener::bind(&config.socket)?;
        tokio::fs::set_permissions(&config.socket, std::fs::Permissions::from_mode(0o660)).await?;
        tracing::info!(
            socket = %config.socket.display(),
            allowed_uid = config.allowed_uid,
            "agen siap"
        );
        loop {
            let (mut stream, _) = listener.accept().await?;
            // `SO_PEERCRED` is taken by the kernel when the connection is made; no caller
            // data is used to decide the identity.
            let peer = stream.peer_cred().ok().map(|cred| cred.uid());
            if peer != Some(config.allowed_uid) {
                tracing::warn!(?peer, "koneksi ditolak: UID tidak diizinkan");
                continue;
            }
            let config = config.clone();
            tokio::spawn(async move {
                let response = handle(&mut stream, &config).await;
                let mut body = serde_json::to_vec(&response).unwrap_or_default();
                body.push(b'\n');
                let _ = stream.write_all(&body).await;
                let _ = stream.flush().await;
            });
        }
    }

    async fn handle(
        stream: &mut tokio::net::UnixStream,
        config: &config::Config,
    ) -> protocol::Response {
        // One request = one JSON line; the connection closes after the reply.
        let mut body = Vec::new();
        let mut limited = stream.take(MAX_REQUEST_BYTES + 1);
        let mut reader = tokio::io::BufReader::new(&mut limited);
        if let Err(error) =
            tokio::io::AsyncBufReadExt::read_until(&mut reader, b'\n', &mut body).await
        {
            return protocol::Response::error("AGENT_READ_FAILED", error.to_string());
        }
        if body.is_empty() {
            return protocol::Response::error("AGENT_REQUEST_EMPTY", "Permintaan kosong.");
        }
        if body.len() as u64 > MAX_REQUEST_BYTES {
            return protocol::Response::error(
                "AGENT_REQUEST_TOO_LARGE",
                "Permintaan melebihi 8 KiB.",
            );
        }
        let request = match serde_json::from_slice::<protocol::Request>(&body) {
            Ok(request) => request,
            Err(error) => {
                return protocol::Response::error(
                    "AGENT_REQUEST_INVALID",
                    format!("Permintaan bukan JSON yang sah: {error}"),
                );
            }
        };
        match protocol::parse(request) {
            Ok(operation) => {
                tracing::info!(
                    op = operation.name(),
                    module = operation.module(),
                    "operasi"
                );
                ops::execute(operation, config).await
            }
            Err(error) => protocol::Response::error(error.code, error.message),
        }
    }
}

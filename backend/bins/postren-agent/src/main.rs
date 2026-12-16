//! `postren-agent` — daemon root operasi modul (T-304).
//!
//! Gateway (pengguna `postren`) menghubungi soket Unix; agen memeriksa UID
//! peer dengan `SO_PEERCRED`, memvalidasi permintaan, lalu menjalankan operasi
//! tetap tanpa shell. Agen tidak pernah menerima jalur berkas dari pemanggil.

// Modul protokol/jalur/paket hanya dipakai daemon Unix; di Windows tetap
// dikompilasi agar uji unitnya ikut `cargo test`.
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
    eprintln!("postren-agent hanya tersedia untuk Linux (systemd).");
    std::process::exit(1);
}

#[cfg(unix)]
mod unix_main {
    use std::os::unix::fs::PermissionsExt;
    use std::process::ExitCode;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use crate::{config, ops, package, protocol};

    /// Satu permintaan per koneksi, dibatasi 8 KiB agar gateway tidak bisa
    /// membanjiri agen dengan badan raksasa.
    const MAX_REQUEST_BYTES: u64 = 8 * 1024;

    pub fn run() -> ExitCode {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "postren_agent=info".into()),
            )
            .init();

        let config = match config::parse_args(std::env::args().skip(1)) {
            Ok(Some(config)) => config,
            Ok(None) => {
                print!("{}", config::HELP);
                return ExitCode::SUCCESS;
            }
            Err(message) => {
                eprintln!("postren-agent: {message}");
                eprintln!("pakai --help untuk daftar opsi");
                return ExitCode::FAILURE;
            }
        };

        let owner = unsafe { libc::geteuid() };
        if owner != 0 {
            eprintln!("postren-agent: harus dijalankan sebagai root (uid 0), sekarang {owner}");
            return ExitCode::FAILURE;
        }
        if package::decode_hex(&config.publisher_key).is_none_or(|key| key.len() != 32) {
            eprintln!("postren-agent: --public-key harus hex Ed25519 32 bita");
            return ExitCode::FAILURE;
        }

        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("postren-agent: gagal membuat runtime: {error}");
                return ExitCode::FAILURE;
            }
        };
        match runtime.block_on(serve(config)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("postren-agent: {error:#}");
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
            // `SO_PEERCRED` diambil kernel saat koneksi dibuat; tidak ada data
            // pemanggil yang dipakai untuk menentukan identitas.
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
        // Satu permintaan = satu baris JSON; koneksi ditutup setelah balasan.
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

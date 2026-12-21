//! `edutren-agent` client: one JSON request per line on a Unix socket.
//!
//! The gateway can only request fixed operations; the agent validates the module name.
//! Without `EDUTREN_AGENT_SOCKET` (development mode), module operations are still
//! done by the gateway process as before.

use std::path::PathBuf;

use edutren_shared::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
struct Call<'a> {
    op: &'a str,
    module: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
pub struct AgentReply {
    pub ok: bool,
    pub status: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AgentClient {
    socket: PathBuf,
}

/// `mod-academic` → `academic`: the agent uses the manifest id, not the service name.
pub fn module_of(service: &str) -> &str {
    service.strip_prefix("mod-").unwrap_or(service)
}

impl AgentClient {
    pub fn from_socket(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }

    pub fn from_config(config: &crate::config::AppConfig) -> Option<Self> {
        config.agent_socket.clone().map(Self::from_socket)
    }

    pub async fn call(
        &self,
        op: &str,
        module: &str,
        version: Option<&str>,
    ) -> Result<AgentReply, AppError> {
        let body = serde_json::to_vec(&Call {
            op,
            module,
            version,
        })
        .map_err(|error| AppError::Internal(format!("permintaan agen: {error}")))?;
        let reply = self.exchange(&body).await?;
        if reply.ok {
            tracing::info!(op, module, status = %reply.status, "operasi agen modul");
            Ok(reply)
        } else {
            tracing::warn!(op, module, status = %reply.status, "agen menolak operasi");
            Err(AppError::conflict(
                "MODULE_AGENT_REJECTED",
                None,
                format!("{}: {}", reply.status, reply.detail.unwrap_or_default()),
            ))
        }
    }

    #[cfg(unix)]
    async fn exchange(&self, body: &[u8]) -> Result<AgentReply, AppError> {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

        let mut stream = tokio::net::UnixStream::connect(&self.socket)
            .await
            .map_err(|error| {
                AppError::Internal(format!(
                    "soket agen {} tidak dapat dihubungi: {error}",
                    self.socket.display()
                ))
            })?;
        let mut line = body.to_vec();
        line.push(b'\n');
        stream
            .write_all(&line)
            .await
            .map_err(|error| AppError::Internal(format!("gagal menulis ke agen: {error}")))?;
        let mut reply = Vec::new();
        tokio::io::BufReader::new(&mut stream)
            .take(64 * 1024)
            .read_until(b'\n', &mut reply)
            .await
            .map_err(|error| AppError::Internal(format!("gagal membaca balasan agen: {error}")))?;
        serde_json::from_slice(&reply)
            .map_err(|error| AppError::Internal(format!("balasan agen tidak sah: {error}")))
    }

    #[cfg(not(unix))]
    async fn exchange(&self, _body: &[u8]) -> Result<AgentReply, AppError> {
        Err(AppError::conflict(
            "MODULE_AGENT_UNSUPPORTED",
            None,
            format!(
                "Agen modul hanya tersedia di Linux dengan soket Unix (EDUTREN_AGENT_SOCKET={}).",
                self.socket.display()
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::{AgentClient, AgentReply};
    use super::{Call, module_of};

    #[test]
    fn nama_layanan_dipetakan_ke_id_manifest() {
        assert_eq!(module_of("mod-academic"), "academic");
        assert_eq!(module_of("mod-time_off"), "time_off");
        assert_eq!(module_of("academic"), "academic");
    }

    /// A real Unix socket: the client sends one JSON line and reads the
    /// reply; only runs on Linux (the socket path does not exist on Windows).
    #[cfg(unix)]
    #[tokio::test]
    async fn satu_baris_permintaan_dan_balasan_lewat_soket() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

        let socket = std::env::temp_dir().join(format!(
            "edutren-agent-uji-{}-{}.sock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let listener = tokio::net::UnixListener::bind(&socket).expect("soket uji");
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("koneksi");
            let mut line = String::new();
            tokio::io::BufReader::new(&mut stream)
                .read_line(&mut line)
                .await
                .expect("baca permintaan");
            let request: serde_json::Value = serde_json::from_str(&line).expect("JSON");
            assert_eq!(request["op"], "START");
            assert_eq!(request["module"], "academic");
            stream
                .write_all(b"{\"ok\":true,\"status\":\"STARTED\"}\n")
                .await
                .expect("tulis balasan");
        });

        let client = AgentClient::from_socket(&socket);
        let reply: AgentReply = client
            .call("START", "academic", None)
            .await
            .expect("balasan");
        assert!(reply.ok);
        assert_eq!(reply.status, "STARTED");
        server.await.expect("server selesai");
        let _ = tokio::fs::remove_file(&socket).await;
    }

    #[test]
    fn permintaan_hanya_memuat_op_dan_modul() {
        let body = serde_json::to_value(Call {
            op: "START",
            module: "academic",
            version: None,
        })
        .unwrap();
        assert_eq!(
            body,
            serde_json::json!({"op": "START", "module": "academic"})
        );
        let install = serde_json::to_value(Call {
            op: "INSTALL",
            module: "academic",
            version: Some("0.1.0"),
        })
        .unwrap();
        assert_eq!(
            install,
            serde_json::json!({"op": "INSTALL", "module": "academic", "version": "0.1.0"})
        );
    }
}

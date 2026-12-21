//! Fixed operations the gateway may request. All input is validated
//! here, before any file or system command is touched.

use std::fmt;

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub op: String,
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    /// Only for `LOGS`: number of lines, 1–500 (default 100).
    #[serde(default)]
    pub lines: Option<u32>,
}

#[derive(Debug, serde::Serialize)]
pub struct Response {
    pub ok: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Response {
    pub fn ok(status: &str) -> Self {
        Self {
            ok: true,
            status: status.to_string(),
            detail: None,
        }
    }

    pub fn with_detail(status: &str, detail: impl Into<String>) -> Self {
        Self {
            ok: true,
            status: status.to_string(),
            detail: Some(detail.into()),
        }
    }

    pub fn error(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            ok: false,
            status: code.to_string(),
            detail: Some(detail.into()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct AgentError {
    pub code: &'static str,
    pub message: String,
}

impl AgentError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for AgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Operation {
    Install { module: String, version: String },
    Remove { module: String },
    Start { module: String },
    Stop { module: String },
    Status { module: String },
    Logs { module: String, lines: u32 },
    CreateDbRole { module: String },
}

impl Operation {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Install { .. } => "install",
            Self::Remove { .. } => "remove",
            Self::Start { .. } => "start",
            Self::Stop { .. } => "stop",
            Self::Status { .. } => "status",
            Self::Logs { .. } => "logs",
            Self::CreateDbRole { .. } => "create_db_role",
        }
    }

    pub fn module(&self) -> &str {
        match self {
            Self::Install { module, .. }
            | Self::Remove { module }
            | Self::Start { module }
            | Self::Stop { module }
            | Self::Status { module }
            | Self::Logs { module, .. }
            | Self::CreateDbRole { module } => module,
        }
    }
}

/// Module name from the manifest (`academic`, `time_off`): lowercase letters, digits,
/// underscores; 2–40 characters and starting with a letter.
pub fn validate_module(value: &str) -> Result<(), AgentError> {
    let valid = (2..=40).contains(&value.len())
        && value
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_lowercase())
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        });
    if valid {
        Ok(())
    } else {
        Err(AgentError::new(
            "AGENT_MODULE_INVALID",
            "Nama modul harus huruf kecil/angka/garis bawah, 2–40 karakter.",
        ))
    }
}

/// Package version (`0.1.0`, `1.2.3-rc.1`): no slashes and no `..`,
/// so it cannot escape the repository directory.
pub fn validate_version(value: &str) -> Result<(), AgentError> {
    let valid = (1..=32).contains(&value.len())
        && value
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '+' | '_' | '-')
        })
        && !value.contains("..");
    if valid {
        Ok(())
    } else {
        Err(AgentError::new(
            "AGENT_VERSION_INVALID",
            "Versi paket hanya boleh huruf/angka/`.`/`+`/`_`/`-`, tanpa `..`.",
        ))
    }
}

pub fn parse(request: Request) -> Result<Operation, AgentError> {
    let module = request.module.as_deref().unwrap_or_default().trim();
    validate_module(module)?;
    let module = module.to_string();
    let operation = request.op.trim().to_ascii_uppercase();
    match operation.as_str() {
        "INSTALL" => {
            let version = request.version.as_deref().unwrap_or_default().trim();
            validate_version(version)?;
            Ok(Operation::Install {
                module,
                version: version.to_string(),
            })
        }
        "REMOVE" => Ok(Operation::Remove { module }),
        "START" => Ok(Operation::Start { module }),
        "STOP" => Ok(Operation::Stop { module }),
        "STATUS" => Ok(Operation::Status { module }),
        "LOGS" => {
            let lines = request.lines.unwrap_or(100);
            if !(1..=500).contains(&lines) {
                return Err(AgentError::new(
                    "AGENT_LOG_LINES_INVALID",
                    "Jumlah baris log harus 1–500.",
                ));
            }
            Ok(Operation::Logs { module, lines })
        }
        "CREATE_DB_ROLE" => Ok(Operation::CreateDbRole { module }),
        other => Err(AgentError::new(
            "AGENT_OP_UNKNOWN",
            format!("Operasi '{}' tidak dikenal.", truncate(other, 40)),
        )),
    }
}

/// Module service name, the same as the binary name in the repository and the
/// systemd unit instance name (`edutren-module@mod-academic`).
pub fn service(module: &str) -> String {
    format!("mod-{module}")
}

pub fn unit(module: &str) -> String {
    format!("edutren-module@{}", service(module))
}

pub fn artifact(module: &str, arch: &str) -> String {
    format!("edutren-mod-{module}-{arch}-linux")
}

pub fn truncate(value: &str, max: usize) -> &str {
    match value.char_indices().nth(max) {
        Some((index, _)) => &value[..index],
        None => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(op: &str) -> Request {
        Request {
            op: op.to_string(),
            module: Some("academic".to_string()),
            version: None,
            lines: None,
        }
    }

    #[test]
    fn operasi_dikenali_tanpa_membedakan_huruf() {
        assert_eq!(
            parse(request("status")).unwrap(),
            Operation::Status {
                module: "academic".to_string()
            }
        );
        assert_eq!(
            parse(request("Create_DB_Role")).unwrap(),
            Operation::CreateDbRole {
                module: "academic".to_string()
            }
        );
        let mut install = request("INSTALL");
        install.version = Some("0.1.0".to_string());
        assert_eq!(
            parse(install).unwrap(),
            Operation::Install {
                module: "academic".to_string(),
                version: "0.1.0".to_string()
            }
        );
    }

    #[test]
    fn operasi_asing_dan_tanpa_modul_ditolak() {
        let unknown = parse(request("drop_table")).unwrap_err();
        assert_eq!(unknown.code, "AGENT_OP_UNKNOWN");
        let mut empty = request("start");
        empty.module = Some(String::new());
        assert_eq!(parse(empty).unwrap_err().code, "AGENT_MODULE_INVALID");
        let mut missing = request("start");
        missing.module = None;
        assert_eq!(parse(missing).unwrap_err().code, "AGENT_MODULE_INVALID");
    }

    #[test]
    fn fuzz_nama_modul_tidak_bisa_keluar_jalur() {
        let too_long = "x".repeat(41);
        for value in [
            "../etc/passwd",
            "academic/../../x",
            "academic;rm -rf /",
            "Academic",
            "acad emic",
            "a",
            too_long.as_str(),
            "mod-academic",
            "academic\0",
            "$(id)",
            "`id`",
            " académic",
        ] {
            assert!(
                validate_module(value).is_err(),
                "nama modul '{value}' seharusnya ditolak"
            );
        }
        assert!(validate_module("academic").is_ok());
        assert!(validate_module("time_off").is_ok());
        assert!(validate_module("cbt2").is_ok());
    }

    #[test]
    fn fuzz_versi_tidak_bisa_traversal() {
        let too_long = "x".repeat(33);
        for value in [
            "../0.1.0",
            "0.1.0/../../x",
            "..",
            "0.1.0 ",
            "-1",
            too_long.as_str(),
            "0.1.0\n",
        ] {
            assert!(
                validate_version(value).is_err(),
                "versi '{value}' seharusnya ditolak"
            );
        }
        assert!(validate_version("0.1.0").is_ok());
        assert!(validate_version("1.2.3-rc.1").is_ok());
        assert!(validate_version("20261215+build.7").is_ok());
    }

    #[test]
    fn batas_baris_log() {
        let mut logs = request("logs");
        logs.lines = Some(0);
        assert_eq!(parse(logs).unwrap_err().code, "AGENT_LOG_LINES_INVALID");
        let mut logs = request("logs");
        logs.lines = Some(501);
        assert_eq!(parse(logs).unwrap_err().code, "AGENT_LOG_LINES_INVALID");
        let mut logs = request("logs");
        logs.lines = None;
        assert_eq!(
            parse(logs).unwrap(),
            Operation::Logs {
                module: "academic".to_string(),
                lines: 100
            }
        );
    }

    #[test]
    fn nama_layanan_unit_dan_artefak_konsisten() {
        assert_eq!(service("academic"), "mod-academic");
        assert_eq!(unit("academic"), "edutren-module@mod-academic");
        assert_eq!(
            artifact("academic", "x86_64"),
            "edutren-mod-academic-x86_64-linux"
        );
    }

    #[test]
    fn permintaan_dengan_kolom_asing_ditolak() {
        let raw = r#"{"op":"status","module":"academic","path":"/etc/shadow"}"#;
        assert!(serde_json::from_str::<Request>(raw).is_err());
    }
}

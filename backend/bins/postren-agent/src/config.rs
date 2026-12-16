//! Konfigurasi agen: hanya dari argumen baris perintah (berkas unit), bukan
//! dari permintaan gateway.

use std::path::PathBuf;

use crate::paths::AgentPaths;

pub const HELP: &str = "\
postren-agent — daemon root operasi modul Postren (T-304)

Pemakaian:
  postren-agent --public-key <hex> --allowed-uid <uid> [opsi]

Wajib:
  --public-key <hex>     kunci publik Ed25519 publisher paket modul
  --allowed-uid <uid>    hanya UID ini (pengguna postren) yang boleh menghubungi

Opsi:
  --socket <jalur>       soket Unix (bawaan /run/postren/agent.sock)
  --repository <jalur>   akar repositori paket (bawaan /var/lib/postren/packages)
  --modules-dir <jalur>  binary modul (bawaan /usr/lib/postren/modules)
  --systemd-dir <jalur>  akar unit systemd (bawaan /etc/systemd/system)
  --credentials-dir <jalur>  kredensial DB modul (bawaan /etc/postren/credentials)
  --psql <jalur>         bawaan /usr/bin/psql
  --systemctl <jalur>    bawaan /usr/bin/systemctl
  --journalctl <jalur>   bawaan /usr/bin/journalctl
  --arch <x86_64|aarch64>  bawaan mengikuti mesin
  -h, --help             tampilkan bantuan ini
";

#[derive(Debug, Clone)]
pub struct Config {
    pub socket: PathBuf,
    pub allowed_uid: u32,
    pub repository: PathBuf,
    pub publisher_key: String,
    pub arch: String,
    pub psql: PathBuf,
    pub systemctl: PathBuf,
    pub journalctl: PathBuf,
    pub paths: AgentPaths,
}

/// `Ok(None)` berarti `--help` diminta.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Config>, String> {
    let mut paths = AgentPaths::default();
    let mut config = Config {
        socket: PathBuf::from("/run/postren/agent.sock"),
        allowed_uid: 0,
        repository: PathBuf::from("/var/lib/postren/packages"),
        publisher_key: String::new(),
        arch: default_arch(),
        psql: PathBuf::from("/usr/bin/psql"),
        systemctl: PathBuf::from("/usr/bin/systemctl"),
        journalctl: PathBuf::from("/usr/bin/journalctl"),
        paths: AgentPaths::default(),
    };
    let mut allowed_uid: Option<u32> = None;
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "-h" | "--help" => return Ok(None),
            "--socket" => config.socket = PathBuf::from(value(&mut args, &flag)?),
            "--repository" => config.repository = PathBuf::from(value(&mut args, &flag)?),
            "--modules-dir" => paths.modules = PathBuf::from(value(&mut args, &flag)?),
            "--systemd-dir" => paths.systemd = PathBuf::from(value(&mut args, &flag)?),
            "--credentials-dir" => paths.credentials = PathBuf::from(value(&mut args, &flag)?),
            "--psql" => config.psql = PathBuf::from(value(&mut args, &flag)?),
            "--systemctl" => config.systemctl = PathBuf::from(value(&mut args, &flag)?),
            "--journalctl" => config.journalctl = PathBuf::from(value(&mut args, &flag)?),
            "--arch" => config.arch = value(&mut args, &flag)?,
            "--public-key" => config.publisher_key = value(&mut args, &flag)?,
            "--allowed-uid" => {
                let raw = value(&mut args, &flag)?;
                allowed_uid = Some(
                    raw.parse()
                        .map_err(|_| format!("--allowed-uid '{raw}' bukan angka."))?,
                );
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
    }
    config.allowed_uid = allowed_uid.ok_or("--allowed-uid wajib diisi")?;
    if config.publisher_key.trim().is_empty() {
        return Err("--public-key wajib diisi".to_string());
    }
    if !matches!(config.arch.as_str(), "x86_64" | "aarch64") {
        return Err(format!("--arch '{}' belum didukung", config.arch));
    }
    config.paths = paths;
    Ok(Some(config))
}

fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("{flag} butuh nilai"))
}

fn default_arch() -> String {
    match std::env::consts::ARCH {
        "aarch64" => "aarch64".to_string(),
        _ => "x86_64".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Config>, String> {
        parse_args(args.iter().map(|value| value.to_string()))
    }

    #[test]
    fn bawaan_sesuai_jalur_tetap() {
        let config = parse(&["--public-key", "aabb", "--allowed-uid", "998"])
            .unwrap()
            .unwrap();
        assert_eq!(config.allowed_uid, 998);
        assert_eq!(config.socket, PathBuf::from("/run/postren/agent.sock"));
        assert_eq!(
            config.paths.modules,
            PathBuf::from("/usr/lib/postren/modules")
        );
        assert_eq!(
            config.repository,
            PathBuf::from("/var/lib/postren/packages")
        );
    }

    #[test]
    fn opsi_menimpa_bawaan() {
        let config = parse(&[
            "--public-key",
            "aabb",
            "--allowed-uid",
            "1001",
            "--socket",
            "/run/uji/agent.sock",
            "--modules-dir",
            "/srv/uji/modules",
            "--credentials-dir",
            "/srv/uji/credentials",
            "--arch",
            "aarch64",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(config.socket, PathBuf::from("/run/uji/agent.sock"));
        assert_eq!(config.paths.modules, PathBuf::from("/srv/uji/modules"));
        assert_eq!(
            config.paths.credentials,
            PathBuf::from("/srv/uji/credentials")
        );
        assert_eq!(config.arch, "aarch64");
    }

    #[test]
    fn argumen_wajib_dan_asing_ditolak() {
        assert!(parse(&["--allowed-uid", "998"]).is_err());
        assert!(parse(&["--public-key", "aabb"]).is_err());
        assert!(parse(&["--public-key", "aabb", "--allowed-uid", "bukan"]).is_err());
        assert!(parse(&["--public-key", "aabb", "--allowed-uid", "998", "--root"]).is_err());
        assert!(parse(&["--public-key"]).is_err());
        assert!(
            parse(&[
                "--public-key",
                "aabb",
                "--allowed-uid",
                "998",
                "--arch",
                "sparc"
            ])
            .is_err()
        );
        assert!(parse(&["--help"]).unwrap().is_none());
    }
}

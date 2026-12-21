//! The Edutren configuration file (`/etc/edutren/edutren.toml`).
//!
//! Holds settings that do not belong in the environment, such as the license service
//! URLs. A non-empty environment variable still takes precedence over the file, so older
//! installations that set these values in their env file keep working.
//!
//! Only a small TOML subset is read: `[section]` headers, `key = "string"` lines, and `#`
//! comments. Unknown sections or keys are errors, so a typo stops the server instead of
//! being ignored.

use std::path::{Path, PathBuf};

/// Default location written by the installer and shipped in the API image.
pub const DEFAULT_PATH: &str = "/etc/edutren/edutren.toml";

/// Environment variable that points to another configuration file.
pub const PATH_ENV: &str = "EDUTREN_CONFIG_FILE";

/// The default file content (`config/edutren.toml`), written by the installer.
pub const DEFAULT_CONTENT: &str = include_str!("../config/edutren.toml");

/// Keys of the `[license]` section.
pub const LICENSE_KEYS: [&str; 3] = ["activate_url", "dashboard_url", "installation_id"];

/// Values read from the configuration file. Empty strings count as unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileConfig {
    pub license_activate_url: Option<String>,
    pub license_dashboard_url: Option<String>,
    pub installation_id: Option<String>,
}

/// Reads the configuration file from `EDUTREN_CONFIG_FILE` or the default path.
///
/// A missing file at the default path is not an error (development and tests run
/// without one); a missing file named by `EDUTREN_CONFIG_FILE` is.
pub fn load() -> Result<FileConfig, String> {
    match std::env::var(PATH_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(path) => load_from(Path::new(&path), true),
        None => load_from(Path::new(DEFAULT_PATH), false),
    }
}

/// Reads `path`. With `required` false, a missing file yields the empty configuration.
pub fn load_from(path: &Path, required: bool) -> Result<FileConfig, String> {
    match std::fs::read_to_string(path) {
        Ok(content) => parse(&content).map_err(|err| format!("{}: {err}", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && !required => {
            Ok(FileConfig::default())
        }
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => Err(format!(
            "berkas konfigurasi {} tidak dapat dibaca: {err}. Folder dan berkasnya harus bisa \
             dibaca grup edutren (chown root:edutren, chmod 0750 untuk folder dan 0640 untuk \
             berkas); `edutren-server upgrade` dan `edutren-server install` mengaturnya.",
            path.display()
        )),
        Err(err) => Err(format!(
            "berkas konfigurasi {} tidak dapat dibaca: {err}",
            path.display()
        )),
    }
}

/// Parses the configuration file content.
pub fn parse(content: &str) -> Result<FileConfig, String> {
    let mut config = FileConfig::default();
    let mut section: Option<String> = None;
    for (index, raw) in content.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            let name = name
                .strip_suffix(']')
                .ok_or_else(|| format!("baris {line_no}: judul bagian tidak ditutup `]`"))?
                .trim();
            if name != "license" {
                return Err(format!("baris {line_no}: bagian `[{name}]` tidak dikenal"));
            }
            section = Some(name.to_string());
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("baris {line_no}: harus berbentuk `kunci = \"nilai\"`"))?;
        let key = key.trim();
        let value = parse_string(value.trim()).ok_or_else(|| {
            format!("baris {line_no}: nilai `{key}` harus teks dalam tanda kutip")
        })?;
        if section.as_deref() != Some("license") {
            return Err(format!(
                "baris {line_no}: `{key}` harus berada di bawah bagian `[license]`"
            ));
        }
        let value = Some(value.trim().to_string()).filter(|value| !value.is_empty());
        if let Some(url) = value.as_deref()
            && key.ends_with("_url")
            && !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err(format!(
                "baris {line_no}: `{key}` harus diawali https:// atau http://"
            ));
        }
        match key {
            "activate_url" => config.license_activate_url = value,
            "dashboard_url" => config.license_dashboard_url = value,
            "installation_id" => config.installation_id = value,
            // Written by earlier releases for the old token format; still read so an
            // existing file keeps working, but the value is no longer used.
            "verify_url" => {}
            other => {
                return Err(format!(
                    "baris {line_no}: kunci `{other}` tidak dikenal di bagian `[license]`"
                ));
            }
        }
    }
    Ok(config)
}

/// A double-quoted string with an optional trailing comment. Escapes are not supported:
/// the values are URLs and ids, which never need them.
fn parse_string(value: &str) -> Option<String> {
    let rest = value.strip_prefix('"')?;
    let end = rest.find('"')?;
    let inner = &rest[..end];
    let tail = rest[end + 1..].trim();
    if inner.contains('\\') || !(tail.is_empty() || tail.starts_with('#')) {
        return None;
    }
    Some(inner.to_string())
}

/// Returns `content` with `key` in `[license]` set to `value`, keeping comments and other
/// lines. Adds the key (and the section) when missing. Used by the installer.
pub fn set_license_value(content: &str, key: &str, value: &str) -> Result<String, String> {
    if !LICENSE_KEYS.contains(&key) {
        return Err(format!("kunci `{key}` tidak dikenal di bagian `[license]`"));
    }
    if value.contains('"') || value.contains('\\') || value.contains('\n') {
        return Err(format!(
            "nilai `{key}` memuat karakter yang tidak diizinkan"
        ));
    }
    let new_line = format!("{key} = \"{value}\"");
    let mut out: Vec<String> = Vec::new();
    let mut in_license = false;
    let mut license_seen = false;
    let mut replaced = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            if in_license && !replaced {
                insert_before_trailing_blank(&mut out, new_line.clone());
                replaced = true;
            }
            in_license = line == "[license]";
            license_seen |= in_license;
        } else if in_license
            && !replaced
            && line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim() == key && !line.starts_with('#'))
        {
            out.push(new_line.clone());
            replaced = true;
            continue;
        }
        out.push(raw.to_string());
    }
    if !replaced {
        if !license_seen {
            if out.last().is_some_and(|line| !line.trim().is_empty()) {
                out.push(String::new());
            }
            out.push("[license]".to_string());
        }
        out.push(new_line);
    }
    let mut text = out.join("\n");
    text.push('\n');
    parse(&text)?;
    Ok(text)
}

fn insert_before_trailing_blank(out: &mut Vec<String>, line: String) {
    let mut at = out.len();
    while at > 0 && out[at - 1].trim().is_empty() {
        at -= 1;
    }
    out.insert(at, line);
}

/// The path that `load` reads, for messages.
pub fn effective_path() -> PathBuf {
    std::env::var(PATH_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_PATH))
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_CONTENT, FileConfig, load_from, parse, set_license_value};

    #[test]
    fn default_file_holds_the_official_license_urls() {
        let config = parse(DEFAULT_CONTENT).unwrap();
        assert_eq!(
            config.license_activate_url.as_deref(),
            Some("https://api.edutren.com/v1/licenses/activate")
        );
        assert_eq!(
            config.license_dashboard_url.as_deref(),
            Some("https://dash.edutren.com")
        );
        assert_eq!(config.installation_id, None);
    }

    #[test]
    fn values_and_trailing_comments_are_read() {
        let config = parse(
            "# top\n[license]\nactivate_url = \"https://c.example/v1/licenses/activate\" # own console\ninstallation_id = \"inst-1\"\n",
        )
        .unwrap();
        assert_eq!(
            config.license_activate_url.as_deref(),
            Some("https://c.example/v1/licenses/activate")
        );
        assert_eq!(config.installation_id.as_deref(), Some("inst-1"));
    }

    #[test]
    fn typos_and_bad_values_are_rejected() {
        assert!(parse("[license]\nactivate_ur = \"https://x\"\n").is_err());
        assert!(parse("[lisensi]\n").is_err());
        assert!(parse("activate_url = \"https://x\"\n").is_err());
        assert!(parse("[license]\nactivate_url = https://x\n").is_err());
        assert!(parse("[license]\nactivate_url = \"ftp://x\"\n").is_err());
        assert!(parse("[license]\nactivate_url = \"https://x\" extra\n").is_err());
        assert!(parse("[license\n").is_err());
        // `verify_url` belonged to the old token format: files from earlier releases
        // still parse, and the value is ignored.
        assert_eq!(
            parse("[license]\nverify_url = \"\"\nactivate_url = \"https://a.example\"\n")
                .unwrap()
                .license_activate_url
                .as_deref(),
            Some("https://a.example")
        );
    }

    #[test]
    fn missing_default_file_is_empty_but_missing_named_file_is_an_error() {
        let path = std::path::Path::new("/nonexistent/edutren/edutren.toml");
        assert_eq!(load_from(path, false).unwrap(), FileConfig::default());
        assert!(load_from(path, true).is_err());
    }

    #[test]
    fn set_license_value_replaces_in_place_and_keeps_comments() {
        let updated = set_license_value(
            DEFAULT_CONTENT,
            "activate_url",
            "https://c.example/activate",
        )
        .unwrap();
        assert!(updated.contains("# Where license tokens from the Edutren dashboard"));
        assert_eq!(
            parse(&updated).unwrap().license_activate_url.as_deref(),
            Some("https://c.example/activate")
        );
        assert_eq!(updated.matches("activate_url =").count(), 1);
        assert_eq!(updated.lines().count(), DEFAULT_CONTENT.lines().count());
    }

    #[test]
    fn set_license_value_adds_missing_keys_and_sections() {
        let added = set_license_value("[license]\n\n", "installation_id", "inst-9").unwrap();
        assert_eq!(
            parse(&added).unwrap().installation_id.as_deref(),
            Some("inst-9")
        );
        let fresh =
            set_license_value("# empty\n", "activate_url", "https://a.example/activate").unwrap();
        assert!(fresh.contains("[license]\nactivate_url = \"https://a.example/activate\""));
        assert!(set_license_value("", "unknown", "x").is_err());
        assert!(set_license_value("", "activate_url", "https://x\"y").is_err());
    }
}

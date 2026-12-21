//! License API contract between `edutren-platform` and `edutren-console`.
//!
//! This test reads `edutren-console/backend/docs/openapi.yaml` (through
//! `EDUTREN_CONSOLE_OPENAPI` or the sibling repo path) and then ensures the
//! endpoints, statuses, license limits, and error codes the platform reads are really
//! listed in the console specification.
//!
//! When the specification is unavailable, the test is skipped so a standalone platform build
//! does not fail. Run `infra/license-contract-test.sh` for the mandatory mode.

use std::path::PathBuf;

fn spec_path() -> PathBuf {
    if let Ok(path) = std::env::var("EDUTREN_CONSOLE_OPENAPI") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../edutren-console/backend/docs/openapi.yaml")
}

fn read_spec() -> Option<String> {
    let path = spec_path();
    match std::fs::read_to_string(&path) {
        Ok(spec) => Some(spec),
        Err(err) => {
            if std::env::var("EDUTREN_CONSOLE_OPENAPI_REQUIRED").as_deref() == Ok("1") {
                panic!(
                    "spesifikasi kontrak console wajib ada di {}: {err}",
                    path.display()
                );
            }
            eprintln!(
                "lewati uji kontrak console: {} tidak terbaca ({err})",
                path.display()
            );
            None
        }
    }
}

/// Content lines of a YAML block with a given indentation.
fn block<'a>(spec: &'a str, header: &str, indent: usize) -> Vec<&'a str> {
    let target = format!("{}{}", " ".repeat(indent), header);
    let mut inside = false;
    let mut lines = Vec::new();
    for line in spec.lines() {
        if !inside {
            if line.trim_end() == target {
                inside = true;
            }
            continue;
        }
        if line.trim().is_empty() {
            lines.push(line);
            continue;
        }
        let current = line.len() - line.trim_start().len();
        if current <= indent {
            break;
        }
        lines.push(line);
    }
    assert!(!lines.is_empty(), "blok `{header}` tidak ditemukan");
    lines
}

/// The `required:` list of a schema block, supporting inline and list forms.
fn required(spec: &str, schema: &str) -> Vec<String> {
    let lines = block(spec, &format!("{schema}:"), 4);
    let Some(start) = lines
        .iter()
        .position(|line| line.trim_start().starts_with("required:"))
    else {
        panic!("skema {schema} tidak punya daftar required");
    };

    let first = lines[start]
        .trim_start()
        .trim_start_matches("required:")
        .trim();
    let mut raw = first.to_string();
    let mut index = start;
    while !raw.ends_with(']') {
        index += 1;
        raw.push(' ');
        raw.push_str(
            lines
                .get(index)
                .expect("daftar required tidak ditutup")
                .trim(),
        );
    }

    raw.trim_matches(|ch| ch == '[' || ch == ']' || ch == ' ')
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn has_property(spec: &str, schema: &str, property: &str) -> bool {
    let prefix = format!("{property}:");
    block(spec, &format!("{schema}:"), 4)
        .iter()
        .any(|line| line.trim_start().starts_with(&prefix))
}

fn has_enum_value(spec: &str, schema: &str, value: &str) -> bool {
    block(spec, &format!("{schema}:"), 4).iter().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("enum:") && trimmed.contains(value)
    })
}

fn has_path(spec: &str, path: &str) -> bool {
    spec.lines().any(|line| line == format!("  {path}:"))
}

#[test]
fn console_openapi_memuat_endpoint_yang_dipakai_platform() {
    let Some(spec) = read_spec() else { return };
    assert!(spec.contains("openapi: 3.0.3"), "versi OpenAPI berubah");
    for path in [
        "/api/v1/public/license-key",
        "/api/v1/licenses/activate",
        "/api/v1/licenses/verify",
    ] {
        assert!(has_path(&spec, path), "path {path} hilang dari kontrak");
    }
    for operation in ["operationId: activateLicense", "operationId: verifyLicense"] {
        assert!(spec.contains(operation), "{operation} hilang dari kontrak");
    }
}

#[test]
fn batas_lisensi_sama_dengan_tipe_platform() {
    let Some(spec) = read_spec() else { return };
    let limits = edutren_core::license::LicenseLimits {
        workspaces: 3,
        institutions: 40,
    };
    let serialized = serde_json::to_value(&limits).expect("LicenseLimits harus bisa diserialisasi");
    let mut platform: Vec<String> = serialized
        .as_object()
        .expect("LicenseLimits harus objek")
        .keys()
        .cloned()
        .collect();
    platform.sort();

    let mut documented = required(&spec, "LicenseLimits");
    documented.sort();
    assert_eq!(
        platform, documented,
        "field LicenseLimits di platform dan console berbeda"
    );
}

#[test]
fn permintaan_aktivasi_dan_verifikasi_sesuai_kontrak() {
    let Some(spec) = read_spec() else { return };
    for property in ["token", "server_ip", "hostname"] {
        assert!(
            has_property(&spec, "ActivateRequest", property),
            "ActivateRequest kehilangan properti {property}"
        );
    }
    for property in ["token", "server_ip"] {
        assert!(
            has_property(&spec, "VerifyRequest", property),
            "VerifyRequest kehilangan properti {property}"
        );
    }
}

#[test]
fn respons_verifikasi_sesuai_pembaca_platform() {
    let Some(spec) = read_spec() else { return };
    let fields = required(&spec, "VerifyResult");
    for field in ["status", "expires_at", "limits", "bound"] {
        assert!(
            fields.iter().any(|item| item == field),
            "VerifyResult tidak mewajibkan {field}"
        );
    }
    for field in ["revoked_at", "revoked_reason"] {
        assert!(
            has_property(&spec, "VerifyResult", field),
            "VerifyResult kehilangan properti {field}"
        );
    }
    for status in ["VALID", "EXPIRED", "REVOKED"] {
        assert!(
            has_enum_value(&spec, "VerifyResult", status),
            "status {status} tidak ada di enum VerifyResult"
        );
    }
}

#[test]
fn respons_aktivasi_sesuai_pembaca_platform() {
    let Some(spec) = read_spec() else { return };
    let fields = required(&spec, "ActivationResult");
    for field in ["status", "bound_ip"] {
        assert!(
            fields.iter().any(|item| item == field),
            "ActivationResult tidak mewajibkan {field}"
        );
    }
    for status in ["BOUND", "ALREADY_BOUND"] {
        assert!(
            has_enum_value(&spec, "ActivationResult", status),
            "status aktivasi {status} tidak ada di enum ActivationResult"
        );
    }
}

#[test]
fn kode_galat_yang_ditangani_platform_terdokumentasi() {
    let Some(spec) = read_spec() else { return };
    assert!(
        has_property(&spec, "ErrorResponse", "error"),
        "ErrorResponse harus memuat `error`"
    );
    for code in [
        "LICENSE_TOKEN_MALFORMED",
        "LICENSE_SIGNATURE_INVALID",
        "LICENSE_VERSION_UNSUPPORTED",
        "LICENSE_EXPIRED",
        "LICENSE_ISSUER_MISMATCH",
        "LICENSE_NOT_REGISTERED",
        "LICENSE_REVOKED",
        "LICENSE_IP_MISMATCH",
        "LICENSE_IP_INVALID",
        "LICENSE_IP_REQUIRED",
        "RATE_LIMITED",
    ] {
        assert!(spec.contains(code), "kode galat {code} tidak tercantum");
    }
}

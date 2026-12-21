//! Lightweight SVG safety validator & sanitizer for user-uploaded brand assets
//! (letterheads, logos, signatures, stamps).
//!
//! Rejects executable or externally-referencing SVG constructs so SVG assets can be
//! safely embedded as data URLs or served with `image/svg+xml` without opening XSS/SSRF.

use crate::AppError;

const FORBIDDEN_ELEMENTS: &[&str] = &[
    "script",
    "foreignobject",
    "iframe",
    "object",
    "embed",
    "applet",
    "audio",
    "video",
    "link",
    "meta",
];

const FORBIDDEN_SUBSTRINGS: &[&str] = &[
    "javascript:",
    "vbscript:",
    "data:text/html",
    "data:application/xhtml",
    "expression(",
    "@import",
    "<!entity",
    "<!doctype",
];

/// Validates raw SVG bytes and returns `Ok(())` when safe, or a descriptive 400 error.
pub fn validate_safe_svg(bytes: &[u8], max_bytes: usize) -> Result<(), AppError> {
    if bytes.is_empty() {
        return Err(AppError::bad_request(
            "ASSET_EMPTY",
            "Berkas SVG tidak boleh kosong.",
        ));
    }
    if bytes.len() > max_bytes {
        return Err(AppError::bad_request(
            "ASSET_TOO_LARGE",
            format!("Ukuran SVG melebihi batas {} KB.", max_bytes / 1024),
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| AppError::bad_request("ASSET_INVALID", "Berkas SVG harus UTF-8 valid."))?;
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let lower = trimmed.to_ascii_lowercase();

    if !lower.contains("<svg") || !lower.contains("</svg>") {
        return Err(AppError::bad_request(
            "ASSET_INVALID_SVG",
            "Berkas bukan dokumen SVG yang valid.",
        ));
    }
    for needle in FORBIDDEN_SUBSTRINGS {
        if lower.contains(needle) {
            return Err(AppError::bad_request(
                "ASSET_UNSAFE_SVG",
                "Berkas SVG mengandung konten yang tidak diizinkan.",
            ));
        }
    }
    for tag in FORBIDDEN_ELEMENTS {
        let open_needle = format!("<{tag}");
        let mut search = lower.as_str();
        while let Some(pos) = search.find(&open_needle) {
            let after = search.as_bytes().get(pos + open_needle.len()).copied();
            if matches!(
                after,
                None | Some(b' ')
                    | Some(b'\t')
                    | Some(b'\n')
                    | Some(b'\r')
                    | Some(b'>')
                    | Some(b'/')
            ) {
                return Err(AppError::bad_request(
                    "ASSET_UNSAFE_SVG",
                    format!("Elemen <{tag}> tidak diizinkan dalam SVG."),
                ));
            }
            search = &search[pos + open_needle.len()..];
        }
    }
    // Reject inline event handlers (`onload=`, `onclick=`, `onerror=`, etc.)
    if has_event_handler_attr(&lower) {
        return Err(AppError::bad_request(
            "ASSET_UNSAFE_SVG",
            "Atribut event (on*) tidak diizinkan dalam SVG.",
        ));
    }
    // Reject external HTTP(S) references in href / xlink:href / url(...)
    if has_external_reference(&lower) {
        return Err(AppError::bad_request(
            "ASSET_UNSAFE_SVG",
            "Referensi eksternal (http/https) tidak diizinkan dalam SVG.",
        ));
    }
    Ok(())
}

fn has_event_handler_attr(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i] == b'o'
            && bytes[i + 1] == b'n'
            && (i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'<'))
        {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            if j > i + 2 {
                let mut k = j;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'=' {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn has_external_reference(lower: &str) -> bool {
    for marker in ["href=", "xlink:href="] {
        let mut rest = lower;
        while let Some(pos) = rest.find(marker) {
            let after = rest[pos + marker.len()..].trim_start();
            let val = after
                .strip_prefix('"')
                .or_else(|| after.strip_prefix('\''))
                .unwrap_or(after);
            let val = val.trim_start();
            if val.starts_with("http://") || val.starts_with("https://") || val.starts_with("//") {
                return true;
            }
            rest = &rest[pos + marker.len()..];
        }
    }
    let mut url_rest = lower;
    while let Some(pos) = url_rest.find("url(") {
        let after = url_rest[pos + 4..]
            .trim_start()
            .trim_start_matches(['"', '\'']);
        if after.starts_with("http://") || after.starts_with("https://") || after.starts_with("//")
        {
            return true;
        }
        url_rest = &url_rest[pos + 4..];
    }
    false
}

/// Verifies declared MIME type against file magic bytes (or safe SVG validator).
pub fn validate_image_bytes(mime: &str, bytes: &[u8], max_bytes: usize) -> Result<(), AppError> {
    if bytes.is_empty() {
        return Err(AppError::bad_request(
            "ASSET_EMPTY",
            "Berkas gambar tidak boleh kosong.",
        ));
    }
    if bytes.len() > max_bytes {
        return Err(AppError::bad_request(
            "ASSET_TOO_LARGE",
            format!("Ukuran berkas melebihi batas {} KB.", max_bytes / 1024),
        ));
    }
    match mime {
        "image/png" => {
            if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                return Err(AppError::bad_request(
                    "ASSET_INVALID_MIME",
                    "Isi berkas bukan gambar PNG yang valid.",
                ));
            }
            Ok(())
        }
        "image/jpeg" => {
            if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                return Err(AppError::bad_request(
                    "ASSET_INVALID_MIME",
                    "Isi berkas bukan gambar JPG yang valid.",
                ));
            }
            Ok(())
        }
        "image/webp" => {
            if !(bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP") {
                return Err(AppError::bad_request(
                    "ASSET_INVALID_MIME",
                    "Isi berkas bukan gambar WebP yang valid.",
                ));
            }
            Ok(())
        }
        "image/svg+xml" => validate_safe_svg(bytes, max_bytes),
        _ => Err(AppError::bad_request(
            "ASSET_UNSUPPORTED_TYPE",
            "Format berkas harus PNG, JPG, WebP, atau SVG.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_clean_svg_and_rejects_xss() {
        let good = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0b6b4e"/></svg>"##;
        assert!(validate_safe_svg(good, 1024).is_ok());

        for bad in [
            br#"<svg><script>alert(1)</script></svg>"#.as_slice(),
            br#"<svg onload="alert(1)"><circle r="5"/></svg>"#.as_slice(),
            br#"<svg><foreignObject><div>x</div></foreignObject></svg>"#.as_slice(),
            br#"<svg><a xlink:href="javascript:alert(1)">x</a></svg>"#.as_slice(),
            br#"<svg><image href="https://evil.example/x.png"/></svg>"#.as_slice(),
            br#"<!DOCTYPE svg [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><svg>&xxe;</svg>"#
                .as_slice(),
        ] {
            assert!(
                validate_safe_svg(bad, 1024).is_err(),
                "expected reject: {}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn validates_raster_magic_bytes() {
        assert!(
            validate_image_bytes(
                "image/png",
                &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0],
                1024
            )
            .is_ok()
        );
        assert!(validate_image_bytes("image/png", b"not a png", 1024).is_err());
        assert!(validate_image_bytes("image/jpeg", &[0xFF, 0xD8, 0xFF, 0xE0], 1024).is_ok());
        assert!(validate_image_bytes("image/webp", b"RIFF1234WEBP", 1024).is_ok());
        assert!(validate_image_bytes("text/html", b"<b>x</b>", 1024).is_err());
    }
}

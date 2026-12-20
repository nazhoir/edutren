use edutren_shared::AppError;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationMethod {
    Card,
    Fingerprint,
}

/// Translates USB card and fingerprint reader input into wallet authorization decisions.
pub struct HardwareBridge;

/// Longest accepted enrollment identifier; templates are hundreds of bytes.
pub const MAX_FINGERPRINT_REFERENCE_LEN: usize = 128;

impl HardwareBridge {
    pub fn normalize_card_uid(uid: &str) -> String {
        uid.trim().to_ascii_uppercase().replace([':', '-', ' '], "")
    }

    pub fn valid_card_uid(uid: &str) -> bool {
        let uid = Self::normalize_card_uid(uid);
        uid.len() >= 8 && uid.len() <= 32 && uid.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// Validates a fingerprint enrollment reference sent by a reader (K-68).
    ///
    /// Matching happens on the device; the server only receives a stable
    /// enrollment identifier and stores its SHA-256. Raw ISO 19794-2 / ANSI 378
    /// templates, images, and oversized payloads are rejected so no biometric
    /// data reaches the database.
    pub fn validate_fingerprint_reference(reference: &[u8]) -> Result<(), AppError> {
        let rejected = || {
            AppError::bad_request(
                "FINGERPRINT_TEMPLATE_NOT_ACCEPTED",
                "Kirim ID pendaftaran sidik jari dari perangkat, bukan template atau gambar sidik jari.",
            )
        };
        let trimmed = reference.trim_ascii();
        if trimmed.is_empty() {
            return Err(AppError::bad_request(
                "FINGERPRINT_REQUIRED",
                "ID sidik jari diperlukan.",
            ));
        }
        if trimmed.len() > MAX_FINGERPRINT_REFERENCE_LEN {
            return Err(rejected());
        }
        const BINARY_MAGICS: [&[u8]; 6] = [
            b"FMR\0",
            b"\x89PNG",
            b"\xFF\xD8\xFF",
            b"BM",
            b"II*\0",
            b"MM\0*",
        ];
        if BINARY_MAGICS.iter().any(|magic| trimmed.starts_with(magic)) {
            return Err(rejected());
        }
        // Base64 ISO template ("FMR\0" -> "Rk1SAA") or a data URL.
        let lower = String::from_utf8_lossy(&trimmed[..trimmed.len().min(8)]).to_ascii_lowercase();
        if lower.starts_with("rk1sa") || lower.starts_with("data:") {
            return Err(rejected());
        }
        if !trimmed
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'))
        {
            return Err(rejected());
        }
        Ok(())
    }

    /// Validates the reference and returns the hash stored in `fingerprint_hash`.
    pub fn fingerprint_reference_hash(reference: &[u8]) -> Result<String, AppError> {
        Self::validate_fingerprint_reference(reference)?;
        Ok(Self::fingerprint_hash(reference.trim_ascii()))
    }

    pub fn fingerprint_hash(template: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(template);
        format!("{:x}", hasher.finalize())
    }

    pub fn authorize(
        card_uid: Option<&str>,
        fingerprint_template: Option<&[u8]>,
        allowed_card_uid: Option<&str>,
        allowed_fingerprint_hash: Option<&str>,
    ) -> Result<AuthorizationMethod, AppError> {
        if let Some(uid) = card_uid {
            if !Self::valid_card_uid(uid) {
                return Err(AppError::bad_request(
                    "INVALID_CARD_UID",
                    "UID kartu tidak valid.",
                ));
            }
            let expected = allowed_card_uid
                .map(Self::normalize_card_uid)
                .ok_or_else(|| {
                    AppError::forbidden(
                        "CARD_NOT_ENROLLED",
                        None,
                        "Kartu ini belum terdaftar pada dompet.",
                    )
                })?;
            if Self::normalize_card_uid(uid) == expected {
                return Ok(AuthorizationMethod::Card);
            }
            return Err(AppError::forbidden(
                "CARD_MISMATCH",
                None,
                "Kartu tidak cocok dengan dompet ini.",
            ));
        }

        if let Some(template) = fingerprint_template {
            let hash = Self::fingerprint_reference_hash(template)?;
            let expected = allowed_fingerprint_hash.ok_or_else(|| {
                AppError::forbidden(
                    "FINGERPRINT_NOT_ENROLLED",
                    None,
                    "Sidik jari belum terdaftar pada dompet.",
                )
            })?;
            if hash == expected {
                return Ok(AuthorizationMethod::Fingerprint);
            }
            return Err(AppError::forbidden(
                "FINGERPRINT_MISMATCH",
                None,
                "Sidik jari tidak cocok dengan dompet ini.",
            ));
        }

        Err(AppError::bad_request(
            "AUTHORIZATION_REQUIRED",
            "Kartu atau sidik jari diperlukan.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_card_uid() {
        assert_eq!(
            HardwareBridge::normalize_card_uid("04:a2:bc:11"),
            "04A2BC11"
        );
        assert!(HardwareBridge::valid_card_uid("04:a2:bc:11"));
        assert!(!HardwareBridge::valid_card_uid("zz"));
    }

    #[test]
    fn card_authorization_matches_enrolled_uid() {
        let method =
            HardwareBridge::authorize(Some("04:a2:bc:11"), None, Some("04A2BC11"), None).unwrap();
        assert_eq!(method, AuthorizationMethod::Card);
    }

    #[test]
    fn fingerprint_authorization_matches_template() {
        let template = b"reader-01:enroll-0042";
        let hash = HardwareBridge::fingerprint_hash(template);
        let method = HardwareBridge::authorize(None, Some(template), None, Some(&hash)).unwrap();
        assert_eq!(method, AuthorizationMethod::Fingerprint);
    }

    #[test]
    fn rejects_raw_templates_and_images() {
        let mut iso = b"FMR\0 20".to_vec();
        iso.extend_from_slice(&[0u8; 40]);
        let cases: Vec<&[u8]> = vec![
            &iso,
            b"Rk1SACAyMAAAAADkAAABPAFiAMUAxQEAAAAoQ4BeAGMAAAAAAA",
            b"data:image/png;base64,iVBORw0KGgo",
            b"\x89PNG\r\n",
            b"\xFF\xD8\xFF\xE0",
            b"bukan id valid dengan spasi",
            &[b'a'; MAX_FINGERPRINT_REFERENCE_LEN + 1],
        ];
        for case in cases {
            let err = HardwareBridge::validate_fingerprint_reference(case).unwrap_err();
            assert_eq!(
                err.status_and_code().1,
                "FINGERPRINT_TEMPLATE_NOT_ACCEPTED",
                "{case:?}"
            );
        }
        assert!(HardwareBridge::validate_fingerprint_reference(b"  ").is_err());
        assert!(HardwareBridge::validate_fingerprint_reference(b"ZK-4500:17").is_ok());
        assert_eq!(
            HardwareBridge::fingerprint_reference_hash(b" ZK-4500:17 ").unwrap(),
            HardwareBridge::fingerprint_hash(b"ZK-4500:17")
        );
    }

    #[test]
    fn rejects_missing_and_mismatched_credentials() {
        assert!(HardwareBridge::authorize(None, None, None, None).is_err());
        assert!(HardwareBridge::authorize(Some("04A2BC99"), None, Some("04A2BC11"), None).is_err());
    }
}

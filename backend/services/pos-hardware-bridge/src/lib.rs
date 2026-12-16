use edutren_shared::AppError;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationMethod {
    Card,
    Fingerprint,
}

/// Translates USB card and fingerprint reader input into wallet authorization decisions.
pub struct HardwareBridge;

impl HardwareBridge {
    pub fn normalize_card_uid(uid: &str) -> String {
        uid.trim().to_ascii_uppercase().replace([':', '-', ' '], "")
    }

    pub fn valid_card_uid(uid: &str) -> bool {
        let uid = Self::normalize_card_uid(uid);
        uid.len() >= 8 && uid.len() <= 32 && uid.bytes().all(|b| b.is_ascii_hexdigit())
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
            let hash = Self::fingerprint_hash(template);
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
        let template = b"sidik jari contoh";
        let hash = HardwareBridge::fingerprint_hash(template);
        let method = HardwareBridge::authorize(None, Some(template), None, Some(&hash)).unwrap();
        assert_eq!(method, AuthorizationMethod::Fingerprint);
    }

    #[test]
    fn rejects_missing_and_mismatched_credentials() {
        assert!(HardwareBridge::authorize(None, None, None, None).is_err());
        assert!(HardwareBridge::authorize(Some("04A2BC99"), None, Some("04A2BC11"), None).is_err());
    }
}

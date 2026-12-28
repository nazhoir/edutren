//! Why a license token was refused.

use edutren_shared::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseError {
    Malformed,
    InvalidSignature,
    UnsupportedVersion,
    Expired,
    WrongIssuer,
    InvalidPublicKey,
    /// Console tokens only: `nbf` is still in the future.
    NotYetValid,
}

impl LicenseError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Malformed => "LICENSE_TOKEN_MALFORMED",
            Self::InvalidSignature => "LICENSE_SIGNATURE_INVALID",
            Self::UnsupportedVersion => "LICENSE_VERSION_UNSUPPORTED",
            Self::Expired => "LICENSE_EXPIRED",
            Self::WrongIssuer => "LICENSE_ISSUER_MISMATCH",
            Self::InvalidPublicKey => "LICENSE_PUBLIC_KEY_INVALID",
            Self::NotYetValid => "LICENSE_NOT_YET_VALID",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Malformed => "Token lisensi tidak dikenali.",
            Self::InvalidSignature => "Tanda tangan token lisensi tidak sah.",
            Self::UnsupportedVersion => "Versi token lisensi tidak didukung.",
            Self::Expired => "Token lisensi sudah kedaluwarsa.",
            Self::WrongIssuer => "Token lisensi diterbitkan pihak lain.",
            Self::InvalidPublicKey => "Kunci publik console tidak valid.",
            Self::NotYetValid => "Token lisensi belum berlaku.",
        }
    }

    pub fn app_error(self) -> AppError {
        AppError::bad_request(self.code(), self.message())
    }
}

impl std::fmt::Display for LicenseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

//! TOTP (RFC 6238, SHA-1, 6 digits, 30 s step) and recovery-code normalisation.

use std::time::{SystemTime, UNIX_EPOCH};

pub const TOTP_STEP_SECS: u64 = 30;

pub const TOTP_DIGITS: u32 = 6;

/// Clock drift tolerance: one step before/after (±30 s).
pub const TOTP_SKEW_STEPS: i64 = 1;

pub const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(
                BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize],
            ));
        }
    }
    if bits > 0 {
        out.push(char::from(
            BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize],
        ));
    }
    out
}

pub fn base32_decode(value: &str) -> Option<Vec<u8>> {
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    let mut out = Vec::new();
    for ch in value.chars().filter(|c| *c != '=' && !c.is_whitespace()) {
        let index = BASE32_ALPHABET
            .iter()
            .position(|candidate| char::from(*candidate).eq_ignore_ascii_case(&ch))?;
        buffer = (buffer << 5) | index as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// HOTP (RFC 4226) with a configurable number of digits so the official
/// RFC 6238 test vectors (8 digits) can be used as is.
pub fn hotp(secret: &[u8], counter: u64, digits: u32) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = ring::hmac::sign(&key, &counter.to_be_bytes());
    let bytes = tag.as_ref();
    let offset = usize::from(bytes[bytes.len() - 1] & 0x0f);
    let binary = (u32::from(bytes[offset]) & 0x7f) << 24
        | u32::from(bytes[offset + 1]) << 16
        | u32::from(bytes[offset + 2]) << 8
        | u32::from(bytes[offset + 3]);
    let modulo = 10u32.pow(digits);
    format!("{:0width$}", binary % modulo, width = digits as usize)
}

pub fn totp_at(secret: &[u8], unix_secs: u64, digits: u32) -> String {
    hotp(secret, unix_secs / TOTP_STEP_SECS, digits)
}

/// Match a 6-digit code with a tolerance of one step back/forward.
pub fn totp_matches(secret: &[u8], code: &str) -> bool {
    let code = code.trim();
    if code.len() != TOTP_DIGITS as usize || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    let step = now.as_secs() / TOTP_STEP_SECS;
    (-TOTP_SKEW_STEPS..=TOTP_SKEW_STEPS).any(|offset| {
        let counter = step.saturating_add_signed(offset);
        let counter = counter.saturating_mul(TOTP_STEP_SECS);
        let candidate = totp_at(secret, counter, TOTP_DIGITS);
        constant_time_eq(candidate.as_bytes(), code.as_bytes())
    })
}

/// Simple constant-time comparison: same length and no differing bytes.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Recovery code: 10 hex characters, shown as `xxxxx-xxxxx`.
pub fn normalize_recovery_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4648 §10 vectors for base32.
    #[test]
    fn base32_bolak_balik_sesuai_rfc4648() {
        let text = b"12345678901234567890";
        assert_eq!(base32_encode(text), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
            text
        );
        assert!(
            base32_decode("GEZD1").is_none(),
            "karakter di luar alfabet ditolak"
        );
    }

    /// Vektor RFC 6238 (SHA-1) dengan 8 digit; rahasia ASCII "12345678901234567890".
    #[test]
    fn totp_vektor_rfc6238() {
        let secret = b"12345678901234567890";
        for (unix_secs, expected) in [
            (59u64, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            assert_eq!(totp_at(secret, unix_secs, 8), expected, "detik {unix_secs}");
        }
    }

    #[test]
    fn kode_pemulihan_dinormalkan() {
        assert_eq!(normalize_recovery_code("ab12c-d34e5"), "AB12CD34E5");
        assert_eq!(normalize_recovery_code(" ab12c d34e5 "), "AB12CD34E5");
    }

    #[test]
    fn kode_salah_dan_panjang_tak_lazim_ditolak() {
        let secret = base32_decode(&base32_encode(b"12345678901234567890")).unwrap();
        assert!(!totp_matches(&secret, "abc123"));
        assert!(!totp_matches(&secret, "12345"));
        assert!(
            !totp_matches(&secret, "000000"),
            "kode di luar jendela waktu"
        );
    }
}

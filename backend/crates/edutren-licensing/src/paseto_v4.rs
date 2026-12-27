//! PASETO `v4.public` (PASERK `k4.public`) verification for console license tokens.
//!
//! The Edutren dashboard (`api.edutren.com`) issues `v4.public.<body>[.<footer>]` tokens.
//! The Ed25519 signature is computed over the Pre-Authentication Encoding (PAE) of
//! `["v4.public.", payload, footer, implicit_assertion]`, per the PASETO specification.
//! This module only verifies the signature and token shape; claim mapping and
//! policies (expiry, issuer, status) are done by the caller.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::signature::{ED25519, UnparsedPublicKey};

pub const HEADER: &str = "v4.public.";
const SIGNATURE_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasetoError {
    /// The token shape does not match `v4.public.<body>[.<footer>]` or the base64 is broken.
    Malformed,
    /// The signature does not match the public key and implicit assertion.
    InvalidSignature,
}

/// Token content whose signature has been verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub payload: Vec<u8>,
    pub footer: Vec<u8>,
}

/// Verify `token` with a raw Ed25519 public key (32 bytes) and an implicit assertion.
pub fn verify_v4_public(
    token: &str,
    public_key: &[u8],
    implicit_assertion: &[u8],
) -> Result<Verified, PasetoError> {
    let rest = token.strip_prefix(HEADER).ok_or(PasetoError::Malformed)?;
    let mut parts = rest.split('.');
    let body_b64 = parts.next().ok_or(PasetoError::Malformed)?;
    let footer_b64 = parts.next();
    if parts.next().is_some() {
        return Err(PasetoError::Malformed);
    }

    let body = URL_SAFE_NO_PAD
        .decode(body_b64)
        .map_err(|_| PasetoError::Malformed)?;
    if body.len() < SIGNATURE_LEN {
        return Err(PasetoError::Malformed);
    }
    let (payload, signature) = body.split_at(body.len() - SIGNATURE_LEN);

    let footer = match footer_b64 {
        None => Vec::new(),
        // A footer that is present but empty is invalid per the specification.
        Some("") => return Err(PasetoError::Malformed),
        Some(raw) => URL_SAFE_NO_PAD
            .decode(raw)
            .map_err(|_| PasetoError::Malformed)?,
    };

    let message = pae(&[HEADER.as_bytes(), payload, &footer, implicit_assertion]);
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(&message, signature)
        .map_err(|_| PasetoError::InvalidSignature)?;

    Ok(Verified {
        payload: payload.to_vec(),
        footer,
    })
}

/// Pre-Authentication Encoding: the number of pieces and each piece's length in LE64.
fn pae(pieces: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&le64(pieces.len() as u64));
    for piece in pieces {
        out.extend_from_slice(&le64(piece.len() as u64));
        out.extend_from_slice(piece);
    }
    out
}

/// LE64 with the highest bit cleared (per the PASETO specification).
fn le64(value: u64) -> [u8; 8] {
    (value & 0x7fff_ffff_ffff_ffff).to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::{PasetoError, pae, verify_v4_public};
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::signature::{Ed25519KeyPair, KeyPair};

    const IMPLICIT: &[u8] = b"edutren-license-v1";

    fn keypair() -> Ed25519KeyPair {
        // Fixed test seed; only for tests, not a production key.
        let seed = [7u8; 32];
        Ed25519KeyPair::from_seed_unchecked(&seed).unwrap()
    }

    fn sign_token(payload: &[u8], footer: Option<&[u8]>, implicit: &[u8]) -> String {
        let kp = keypair();
        let footer_bytes = footer.unwrap_or(&[]);
        let message = pae(&[super::HEADER.as_bytes(), payload, footer_bytes, implicit]);
        let signature = kp.sign(&message);
        let mut body = payload.to_vec();
        body.extend_from_slice(signature.as_ref());
        let mut token = format!("{}{}", super::HEADER, URL_SAFE_NO_PAD.encode(body));
        if let Some(footer) = footer {
            token.push('.');
            token.push_str(&URL_SAFE_NO_PAD.encode(footer));
        }
        token
    }

    fn public() -> Vec<u8> {
        keypair().public_key().as_ref().to_vec()
    }

    #[test]
    fn token_sah_dengan_dan_tanpa_footer_terverifikasi() {
        let payload = br#"{"iss":"https://api.edutren.com","ver":1}"#;
        let footer = br#"{"kid":"k4.pid.test"}"#;

        let with_footer = sign_token(payload, Some(footer), IMPLICIT);
        let verified = verify_v4_public(&with_footer, &public(), IMPLICIT).unwrap();
        assert_eq!(verified.payload, payload);
        assert_eq!(verified.footer, footer);

        let without = sign_token(payload, None, IMPLICIT);
        let verified = verify_v4_public(&without, &public(), IMPLICIT).unwrap();
        assert!(verified.footer.is_empty());
    }

    #[test]
    fn tanda_tangan_salah_ditolak() {
        let token = sign_token(b"{\"ver\":1}", None, IMPLICIT);
        let mut bytes = token.into_bytes();
        // Change one character inside the body (before the footer).
        let index = super::HEADER.len() + 5;
        bytes[index] = if bytes[index] == b'A' { b'B' } else { b'A' };
        let tampered = String::from_utf8(bytes).unwrap();
        assert_eq!(
            verify_v4_public(&tampered, &public(), IMPLICIT),
            Err(PasetoError::InvalidSignature)
        );
    }

    #[test]
    fn implicit_assertion_berbeda_ditolak() {
        let token = sign_token(b"{\"ver\":1}", None, IMPLICIT);
        assert_eq!(
            verify_v4_public(&token, &public(), b"lain"),
            Err(PasetoError::InvalidSignature)
        );
    }

    #[test]
    fn footer_yang_diubah_ditolak() {
        let footer = br#"{"kid":"a"}"#;
        let token = sign_token(b"{\"ver\":1}", Some(footer), IMPLICIT);
        let forged = token.replace(
            &URL_SAFE_NO_PAD.encode(footer),
            &URL_SAFE_NO_PAD.encode(br#"{"kid":"b"}"#),
        );
        assert_eq!(
            verify_v4_public(&forged, &public(), IMPLICIT),
            Err(PasetoError::InvalidSignature)
        );
    }

    #[test]
    fn bentuk_salah_ditolak() {
        let pk = public();
        assert_eq!(
            verify_v4_public("v3.public.abc", &pk, IMPLICIT),
            Err(PasetoError::Malformed)
        );
        assert_eq!(
            verify_v4_public("v4.public.", &pk, IMPLICIT),
            Err(PasetoError::Malformed)
        );
        assert_eq!(
            verify_v4_public("v4.public.!!!", &pk, IMPLICIT),
            Err(PasetoError::Malformed)
        );
        assert_eq!(
            verify_v4_public("v4.public.AAAA.", &pk, IMPLICIT),
            Err(PasetoError::Malformed)
        );
        assert_eq!(
            verify_v4_public("v4.public.AAAA.BBBB.CCCC", &pk, IMPLICIT),
            Err(PasetoError::Malformed)
        );
    }

    /// Test with a real console token: only runs when `EDUTREN_PASETO_SAMPLE_TOKEN`
    /// and `EDUTREN_PASETO_SAMPLE_PUBLIC_KEY` are set (base64url, 32 bytes). Does not store the token.
    #[test]
    #[ignore]
    fn token_console_sungguhan_terverifikasi() {
        let token = std::env::var("EDUTREN_PASETO_SAMPLE_TOKEN").expect("token contoh");
        let key_b64 = std::env::var("EDUTREN_PASETO_SAMPLE_PUBLIC_KEY").expect("kunci contoh");
        let key = URL_SAFE_NO_PAD
            .decode(key_b64.trim())
            .expect("kunci base64url");
        let verified = verify_v4_public(token.trim(), &key, IMPLICIT).expect("tanda tangan sah");
        assert!(!verified.payload.is_empty());
    }
}

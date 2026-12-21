//! F3.08: trusted keys for signatures of `.pmod` packages and `index.json`.
//!
//! Several Ed25519 public keys can be trusted at once, each with a `key_id`, so
//! rotation does not break installs: the new key is added first, packages are signed with
//! the new key, then the old key is revoked. A revoked key is rejected even when its signature matches.
//!
//! Configuration (env; no secrets here, only PUBLIC keys):
//! - `EDUTREN_MODULE_ARTIFACT_KEYS`: comma-separated list of `key_id:public_hex`.
//! - `EDUTREN_MODULE_ARTIFACT_REVOKED_KEYS`: comma-separated list of revoked `key_id`s.
//! - `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` (legacy): when `EDUTREN_MODULE_ARTIFACT_KEYS` is empty, this key
//!   is used with `key_id` `default`.
//!
//! The signer's private key is never on the server; signing is done offline.

use std::collections::{BTreeMap, BTreeSet};

use edutren_shared::AppError;

/// Verification result that distinguishes "no match" from "matches an already revoked key".
#[derive(Debug, PartialEq, Eq)]
pub enum TrustOutcome {
    /// Matches a trusted key; holds the `key_id`.
    Trusted(String),
    /// Matches a revoked key.
    Revoked(String),
    /// Matches no key.
    Invalid,
}

#[derive(Debug, Clone, Default)]
pub struct ArtifactTrust {
    /// `key_id` -> kunci publik mentah (32 byte).
    keys: BTreeMap<String, Vec<u8>>,
    revoked: BTreeSet<String>,
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    let value = value.trim();
    // `from_str_radix` accepts a `+` sign; only hex digits are accepted here.
    if value.is_empty()
        || !value.len().is_multiple_of(2)
        || !value.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect()
}

impl ArtifactTrust {
    /// Builds from configuration text. Keys must be Ed25519 hex (32 bytes) and `key_id`s unique.
    pub fn parse(keys_spec: &str, revoked_spec: &str) -> Result<Self, String> {
        let mut keys = BTreeMap::new();
        for entry in keys_spec
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let (id, hex) = entry
                .split_once(':')
                .ok_or_else(|| "entri kunci tanpa `key_id:` di depan".to_string())?;
            let id = id.trim();
            if id.is_empty() {
                return Err("key_id kosong".to_string());
            }
            let bytes = decode_hex(hex)
                .filter(|b| b.len() == 32)
                .ok_or_else(|| format!("kunci `{id}` bukan hex Ed25519 32 byte"))?;
            if keys.insert(id.to_string(), bytes).is_some() {
                return Err(format!("key_id `{id}` dobel"));
            }
        }
        let revoked = revoked_spec
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        Ok(Self { keys, revoked })
    }

    /// One key without revocation, for the legacy `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` path.
    pub fn single(public_key_hex: &str) -> Result<Self, String> {
        Self::parse(&format!("default:{public_key_hex}"), "")
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Checks a hex signature over `message`. A revoked key is never considered trusted.
    pub fn check(&self, message: &[u8], signature_hex: &str) -> TrustOutcome {
        let Some(signature) = decode_hex(signature_hex) else {
            return TrustOutcome::Invalid;
        };
        for (id, key) in &self.keys {
            if self.revoked.contains(id) {
                continue;
            }
            if ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
                .verify(message, &signature)
                .is_ok()
            {
                return TrustOutcome::Trusted(id.clone());
            }
        }
        for (id, key) in &self.keys {
            if self.revoked.contains(id)
                && ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
                    .verify(message, &signature)
                    .is_ok()
            {
                return TrustOutcome::Revoked(id.clone());
            }
        }
        TrustOutcome::Invalid
    }
}

/// Builds trust from configuration. `Ok(None)` when there are no keys at all.
pub fn from_config(
    keys: Option<&str>,
    revoked: Option<&str>,
    legacy_public_key: Option<&str>,
) -> Result<Option<ArtifactTrust>, AppError> {
    let invalid = |detail: String| {
        AppError::bad_request(
            "MODULE_ARTIFACT_KEY_INVALID",
            format!("Konfigurasi kunci publisher tidak sah: {detail}"),
        )
    };
    if let Some(spec) = keys.filter(|s| !s.trim().is_empty()) {
        return ArtifactTrust::parse(spec, revoked.unwrap_or(""))
            .map(Some)
            .map_err(invalid);
    }
    match legacy_public_key.filter(|s| !s.trim().is_empty()) {
        Some(hex) => ArtifactTrust::single(hex).map(Some).map_err(invalid),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_harus_digit_hex_murni() {
        assert!(decode_hex("+f").is_none());
        assert!(decode_hex("0g").is_none());
        assert_eq!(decode_hex("0aFF"), Some(vec![0x0a, 0xff]));
    }
    use ring::signature::KeyPair as _;

    fn keypair() -> (ring::signature::Ed25519KeyPair, String) {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).expect("kunci uji");
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji");
        let hex: String = pair
            .public_key()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        (pair, hex)
    }

    fn sign_hex(pair: &ring::signature::Ed25519KeyPair, message: &[u8]) -> String {
        pair.sign(message)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn rotasi_menerima_kunci_lama_dan_baru_lalu_cabut_kunci_lama() {
        let (old, old_hex) = keypair();
        let (new, new_hex) = keypair();
        let msg = b"paket-uji";

        // Phase 1: only the old key.
        let trust = ArtifactTrust::parse(&format!("lama:{old_hex}"), "").unwrap();
        assert_eq!(
            trust.check(msg, &sign_hex(&old, msg)),
            TrustOutcome::Trusted("lama".into())
        );

        // Phase 2: the new key is added; both keys are valid (no service downtime).
        let trust = ArtifactTrust::parse(&format!("lama:{old_hex},baru:{new_hex}"), "").unwrap();
        assert_eq!(
            trust.check(msg, &sign_hex(&old, msg)),
            TrustOutcome::Trusted("lama".into())
        );
        assert_eq!(
            trust.check(msg, &sign_hex(&new, msg)),
            TrustOutcome::Trusted("baru".into())
        );

        // Phase 3: the old key is revoked; old packages are rejected, new packages stay valid.
        let trust =
            ArtifactTrust::parse(&format!("lama:{old_hex},baru:{new_hex}"), "lama").unwrap();
        assert_eq!(
            trust.check(msg, &sign_hex(&old, msg)),
            TrustOutcome::Revoked("lama".into())
        );
        assert_eq!(
            trust.check(msg, &sign_hex(&new, msg)),
            TrustOutcome::Trusted("baru".into())
        );
    }

    #[test]
    fn tanda_tangan_salah_atau_pesan_berubah_ditolak() {
        let (pair, hex) = keypair();
        let trust = ArtifactTrust::parse(&format!("k:{hex}"), "").unwrap();
        let sig = sign_hex(&pair, b"asli");
        assert_eq!(trust.check(b"diubah", &sig), TrustOutcome::Invalid);
        assert_eq!(trust.check(b"asli", "zz"), TrustOutcome::Invalid);
        let (other, _) = keypair();
        assert_eq!(
            trust.check(b"asli", &sign_hex(&other, b"asli")),
            TrustOutcome::Invalid
        );
    }

    #[test]
    fn konfigurasi_tidak_sah_ditolak() {
        assert!(ArtifactTrust::parse("tanpa-titik-dua", "").is_err());
        assert!(ArtifactTrust::parse("k:abcd", "").is_err());
        let (_, hex) = keypair();
        assert!(ArtifactTrust::parse(&format!("k:{hex},k:{hex}"), "").is_err());
    }

    #[test]
    fn kunci_lama_satu_variabel_tetap_didukung() {
        let (pair, hex) = keypair();
        let trust = from_config(None, None, Some(&hex)).unwrap().unwrap();
        assert_eq!(
            trust.check(b"x", &sign_hex(&pair, b"x")),
            TrustOutcome::Trusted("default".into())
        );
        assert!(from_config(None, None, None).unwrap().is_none());
    }
}

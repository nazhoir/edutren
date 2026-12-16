//! Verifikasi paket modul (T-201/T-304): katalog `index.json` bertanda tangan
//! Ed25519 publisher, lalu checksum SHA-256 artefak `edutren-mod-*`.

use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::protocol::AgentError;

#[derive(Debug, Deserialize)]
pub struct Index {
    pub format: u32,
    pub artifacts: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub name: String,
    pub sha256: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn decode_hex(value: &str) -> Option<Vec<u8>> {
    let value = value.trim();
    if !value.len().is_multiple_of(2) || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&value[index..index + 2], 16).ok())
        .collect()
}

/// Verifikasi tanda tangan publisher atas `index.json` apa adanya, lalu baca
/// katalognya. Tanda tangan kosong dianggap paket tak bertanda tangan.
pub fn verify_index(
    index_bytes: &[u8],
    signature_hex: &str,
    public_key_hex: &str,
) -> Result<Index, AgentError> {
    if signature_hex.trim().is_empty() {
        return Err(AgentError::new(
            "AGENT_UNSIGNED_PACKAGE",
            "Paket tanpa tanda tangan publisher ditolak.",
        ));
    }
    let public_key = decode_hex(public_key_hex).ok_or_else(|| {
        AgentError::new(
            "AGENT_PUBLISHER_KEY_INVALID",
            "Kunci publisher agen bukan hex Ed25519 yang sah.",
        )
    })?;
    let signature = decode_hex(signature_hex).ok_or_else(|| {
        AgentError::new(
            "AGENT_SIGNATURE_INVALID",
            "Berkas tanda tangan tidak berisi hex yang sah.",
        )
    })?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(index_bytes, &signature)
        .map_err(|_| {
            AgentError::new(
                "AGENT_SIGNATURE_INVALID",
                "Tanda tangan index.json tidak cocok dengan kunci publisher.",
            )
        })?;
    let index: Index = serde_json::from_slice(index_bytes).map_err(|error| {
        AgentError::new(
            "AGENT_INDEX_INVALID",
            format!("index.json tidak dapat dibaca: {error}"),
        )
    })?;
    if index.format != 1 {
        return Err(AgentError::new(
            "AGENT_INDEX_INVALID",
            format!("format index.json {} belum didukung.", index.format),
        ));
    }
    Ok(index)
}

/// Checksum tercatat untuk satu artefak; nama wajib `edutren-mod-*`.
pub fn artifact_checksum(index: &Index, name: &str) -> Result<String, AgentError> {
    if !name.starts_with("edutren-mod-") {
        return Err(AgentError::new(
            "AGENT_ARTIFACT_NAME_INVALID",
            format!("'{name}' bukan paket modul edutren-mod-*."),
        ));
    }
    let entry = index
        .artifacts
        .iter()
        .find(|entry| entry.name == name)
        .ok_or_else(|| {
            AgentError::new(
                "AGENT_ARTIFACT_NOT_LISTED",
                format!("Artefak '{name}' tidak tercantum di index.json."),
            )
        })?;
    let checksum = entry.sha256.to_ascii_lowercase();
    if checksum.len() != 64 || !checksum.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AgentError::new(
            "AGENT_CHECKSUM_INVALID",
            format!("sha256 artefak '{name}' tidak valid."),
        ));
    }
    Ok(checksum)
}

pub fn verify_artifact(name: &str, bytes: &[u8], expected: &str) -> Result<(), AgentError> {
    if sha256_hex(bytes) != expected {
        return Err(AgentError::new(
            "AGENT_CHECKSUM_MISMATCH",
            format!("Checksum '{name}' tidak cocok; paket ditolak."),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn identity() -> (Ed25519KeyPair, String) {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("kunci uji");
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("kunci uji");
        let public = hex::encode(pair.public_key().as_ref());
        (pair, public)
    }

    fn catalog(name: &str, checksum: &str) -> Vec<u8> {
        serde_json::json!({
            "format": 1,
            "publisher": "edutren",
            "artifacts": [{ "name": name, "sha256": checksum }]
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn katalog_bertanda_tangan_diterima() {
        let (key, public) = identity();
        let checksum = sha256_hex(b"binary-modul");
        let index_bytes = catalog("edutren-mod-academic-x86_64-linux", &checksum);
        let signature = hex::encode(key.sign(&index_bytes).as_ref());
        let index = verify_index(&index_bytes, &signature, &public).expect("katalog sah");
        assert_eq!(
            artifact_checksum(&index, "edutren-mod-academic-x86_64-linux").unwrap(),
            checksum
        );
        verify_artifact(
            "edutren-mod-academic-x86_64-linux",
            b"binary-modul",
            &checksum,
        )
        .expect("checksum cocok");
    }

    #[test]
    fn paket_tanpa_tanda_tangan_ditolak() {
        let (_, public) = identity();
        let index_bytes = catalog("edutren-mod-academic-x86_64-linux", &sha256_hex(b"x"));
        for signature in ["", "   ", "\n"] {
            let error = verify_index(&index_bytes, signature, &public).unwrap_err();
            assert_eq!(error.code, "AGENT_UNSIGNED_PACKAGE");
        }
    }

    #[test]
    fn katalog_diubah_atau_kunci_lain_ditolak() {
        let (key, public) = identity();
        let index_bytes = catalog("edutren-mod-academic-x86_64-linux", &sha256_hex(b"x"));
        let signature = hex::encode(key.sign(&index_bytes).as_ref());
        let tampered = String::from_utf8(index_bytes.clone())
            .unwrap()
            .replace("x86_64", "aarch64");
        assert_eq!(
            verify_index(tampered.as_bytes(), &signature, &public)
                .unwrap_err()
                .code,
            "AGENT_SIGNATURE_INVALID"
        );
        let (_, other_public) = identity();
        assert_eq!(
            verify_index(&index_bytes, &signature, &other_public)
                .unwrap_err()
                .code,
            "AGENT_SIGNATURE_INVALID"
        );
    }

    #[test]
    fn artefak_asing_atau_checksum_salah_ditolak() {
        let (key, public) = identity();
        let index_bytes = catalog("edutren-mod-academic-x86_64-linux", &sha256_hex(b"x"));
        let signature = hex::encode(key.sign(&index_bytes).as_ref());
        let index = verify_index(&index_bytes, &signature, &public).unwrap();
        assert_eq!(
            artifact_checksum(&index, "edutren-server-x86_64-linux")
                .unwrap_err()
                .code,
            "AGENT_ARTIFACT_NAME_INVALID"
        );
        assert_eq!(
            artifact_checksum(&index, "edutren-mod-cbt-x86_64-linux")
                .unwrap_err()
                .code,
            "AGENT_ARTIFACT_NOT_LISTED"
        );
        assert_eq!(
            verify_artifact(
                "edutren-mod-academic-x86_64-linux",
                b"diubah",
                &sha256_hex(b"x")
            )
            .unwrap_err()
            .code,
            "AGENT_CHECKSUM_MISMATCH"
        );
    }
}

//! Encryption at rest for credentials that a module stores (AES-256-GCM).
//!
//! Every module has a key of its own, derived one way from `JWT_ACCESS_SECRET`: a module process
//! gets only its key and cannot work back to the gateway secret. The owner of a credential is part
//! of the key too, so a ciphertext copied to another workspace's row does not open there.

use edutren_shared::AppError;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    config::AppConfig,
    storage_bridge::{decrypt_secret, encrypt_secret},
};

/// Variable through which the gateway hands a module process its key.
pub const KEY_ENV: &str = "EDUTREN_MODULE_SECRET_KEY";

/// Services that store credentials; other module processes get no key.
pub const SEALING_SERVICES: &[&str] = &["mod-google-workspace", "mod-invoicing", "mod-services"];

/// The key of one module service.
pub fn module_key(config: &AppConfig, service: &str) -> String {
    if let Some(key) = &config.module_secret_key {
        return key.clone();
    }
    let mut digest = Sha256::new();
    digest.update(b"edutren-module-secret:");
    digest.update(service.as_bytes());
    digest.update(b":");
    digest.update(config.jwt_access_secret.as_bytes());
    hex::encode(digest.finalize())
}

fn label(service: &str, owner: Uuid) -> Vec<u8> {
    format!("{service}:{owner}").into_bytes()
}

pub fn seal(
    config: &AppConfig,
    service: &str,
    owner: Uuid,
    plaintext: &str,
) -> Result<String, AppError> {
    encrypt_secret(
        &module_key(config, service),
        &label(service, owner),
        plaintext,
    )
}

pub fn open(
    config: &AppConfig,
    service: &str,
    owner: Uuid,
    sealed: &str,
) -> Result<String, AppError> {
    decrypt_secret(&module_key(config, service), &label(service, owner), sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_secret_opens_only_for_its_owner() {
        let owner = Uuid::now_v7();
        let key = "a".repeat(64);
        let sealed = encrypt_secret(&key, &label("mod-x", owner), "rahasia").expect("seal");
        assert!(!sealed.contains("rahasia"));
        assert_eq!(
            decrypt_secret(&key, &label("mod-x", owner), &sealed).expect("open"),
            "rahasia"
        );
        assert!(decrypt_secret(&key, &label("mod-x", Uuid::now_v7()), &sealed).is_err());
        assert!(decrypt_secret(&key, &label("mod-y", owner), &sealed).is_err());
    }
}

//! Per-module database credentials (F3.05).
//!
//! Module sidecar processes no longer receive the application role's `DATABASE_URL` (which can read all schemas).
//! Each module uses an `edutren_mod_<module>` role with privileges only on the `m_<module>` schema and core tables.
//! Its password is derived deterministically from one operator secret `EDUTREN_MODULE_DB_SECRET` with
//! HMAC-SHA256 (hex output), so the gateway and the `infra/postgres/module-db-roles.sh` script produce the same value
//! without storing a password per module.

use sha2::{Digest, Sha256};

/// Minimum secret length; shorter ones are rejected so it is not easy to guess.
pub const MIN_SECRET_LEN: usize = 32;

/// Database role name for module `module` (module code without the `m_` prefix).
pub fn role_for(module: &str) -> String {
    format!("edutren_mod_{module}")
}

/// Module role password: HMAC-SHA256(secret, module code) in hex.
pub fn password_for(secret: &str, module: &str) -> Result<String, String> {
    if secret.len() < MIN_SECRET_LEN {
        return Err(format!(
            "EDUTREN_MODULE_DB_SECRET minimal {MIN_SECRET_LEN} karakter."
        ));
    }
    Ok(hex(&hmac_sha256(secret.as_bytes(), module.as_bytes())))
}

/// Rewrites `postgres://user:pass@host/db` into a URL with the module role. Host, port, database name, and
/// query parameters stay from `base`. `base` must not contain `@` in the password (the base password is not used
/// here).
pub fn module_database_url(base: &str, module: &str, secret: &str) -> Result<String, String> {
    let (scheme, rest) = base
        .split_once("://")
        .ok_or("DATABASE_URL tidak berbentuk postgres://")?;
    let (_, after_at) = rest
        .split_once('@')
        .ok_or("DATABASE_URL tidak memuat kredensial")?;
    let password = password_for(secret, module)?;
    Ok(format!(
        "{scheme}://{}:{password}@{after_at}",
        role_for(module)
    ))
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= block[i];
        opad[i] ^= block[i];
    }
    let inner = Sha256::new()
        .chain_update(ipad)
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(opad)
        .chain_update(inner)
        .finalize()
        .into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sesuai_rfc4231_kasus_2() {
        // RFC 4231 test case 2.
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn password_deterministik_per_modul_dan_rahasia() {
        let secret = "s".repeat(MIN_SECRET_LEN);
        let a = password_for(&secret, "academic").expect("password");
        assert_eq!(a, password_for(&secret, "academic").expect("password"));
        assert_ne!(a, password_for(&secret, "wallet").expect("password"));
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn rahasia_pendek_ditolak() {
        assert!(password_for("pendek", "academic").is_err());
    }

    #[test]
    fn url_modul_mengganti_peran_dan_mempertahankan_host() {
        let secret = "r".repeat(MIN_SECRET_LEN);
        let url = module_database_url(
            "postgres://edutren_app:APPSECRET@127.0.0.1:5434/edutren_test?sslmode=disable",
            "wallet",
            &secret,
        )
        .expect("url");
        assert!(url.starts_with("postgres://edutren_mod_wallet:"));
        assert!(url.ends_with("@127.0.0.1:5434/edutren_test?sslmode=disable"));
        assert!(!url.contains("APPSECRET"));
    }

    #[test]
    fn url_tanpa_kredensial_ditolak() {
        let secret = "r".repeat(MIN_SECRET_LEN);
        assert!(module_database_url("postgres://127.0.0.1/db", "wallet", &secret).is_err());
    }
}

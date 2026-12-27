//! Shared helpers: issuer, hashing, JWS signing keys, PKCE and redirect rules.

use super::*;

pub(super) fn issuer(config: &crate::config::AppConfig) -> String {
    config.sso_issuer.trim_end_matches('/').to_string()
}

pub(super) fn sha256_hex(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

pub(super) fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(super) fn constant_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Signing key: PKCS#8 Ed25519 (hex) → `EncodingKey`, `kid`, and the public
/// JWK. `kid` = the first 8 bytes of the public key's SHA-256.
pub(super) struct SigningMaterial {
    pub(super) kid: String,
    pub(super) encoding: EncodingKey,
    pub(super) public_raw: [u8; 32],
}

/// Read `EDUTREN_SSO_SIGNING_KEY`. Both PKCS#8 forms are accepted: the one of
/// `edutren-server sso-key` and the shorter one `openssl genpkey` writes, which leaves out the
/// public key.
pub fn parse_signing_key(
    hex_key: &str,
) -> Result<(Vec<u8>, ring::signature::Ed25519KeyPair), &'static str> {
    let pkcs8 = hex::decode(hex_key.trim())
        .map_err(|_| "EDUTREN_SSO_SIGNING_KEY harus berupa hex, bukan PEM atau base64")?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8_maybe_unchecked(&pkcs8).map_err(
        |_| "EDUTREN_SSO_SIGNING_KEY bukan kunci Ed25519 PKCS#8; buat dengan `edutren-server sso-key`",
    )?;
    Ok((pkcs8, keypair))
}

pub(super) fn signing_material(
    config: &crate::config::AppConfig,
) -> Result<SigningMaterial, AppError> {
    let hex_key = config.sso_signing_key.as_deref().ok_or_else(|| {
        AppError::Internal(
            "Kunci penanda tangan SSO belum dikonfigurasi (EDUTREN_SSO_SIGNING_KEY).".to_string(),
        )
    })?;
    let (pkcs8, keypair) =
        parse_signing_key(hex_key).map_err(|reason| AppError::Internal(reason.to_string()))?;
    use ring::signature::KeyPair as _;
    let mut public_raw = [0u8; 32];
    public_raw.copy_from_slice(keypair.public_key().as_ref());
    let kid = config
        .sso_key_id
        .clone()
        .unwrap_or_else(|| sha256_hex(&hex::encode(public_raw))[..16].to_string());
    Ok(SigningMaterial {
        kid,
        encoding: EncodingKey::from_ed_der(pkcs8.as_ref()),
        public_raw,
    })
}

pub(super) fn decoding_key(public_raw: &[u8; 32]) -> DecodingKey {
    // jsonwebtoken verifies EdDSA with a raw 32-byte public key
    // (`UnparsedPublicKey`), not SubjectPublicKeyInfo.
    DecodingKey::from_ed_der(public_raw)
}

/// New key pair (PKCS#8 hex, `kid`) for dev/testing and manual rotation.
pub fn generate_signing_key() -> Result<(String, String), AppError> {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| AppError::Internal("gagal membuat kunci SSO".to_string()))?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| AppError::Internal("kunci SSO tidak sah".to_string()))?;
    use ring::signature::KeyPair as _;
    let kid = sha256_hex(&hex::encode(keypair.public_key().as_ref()))[..16].to_string();
    Ok((hex::encode(pkcs8.as_ref()), kid))
}

/// Compact JWS for the mobile screen manifest, with the same signing key
/// as the IdP. `None` when `EDUTREN_SSO_SIGNING_KEY` is not set yet.
pub fn sign_jws(
    config: &crate::config::AppConfig,
    payload: &str,
) -> Result<Option<(String, String)>, AppError> {
    let Some(hex_key) = config.sso_signing_key.as_deref() else {
        return Ok(None);
    };
    let (_, keypair) =
        parse_signing_key(hex_key).map_err(|reason| AppError::Internal(reason.to_string()))?;
    use ring::signature::KeyPair as _;
    let kid = config.sso_key_id.clone().unwrap_or_else(|| {
        sha256_hex(&hex::encode(keypair.public_key().as_ref()))[..16].to_string()
    });
    let header = json!({ "alg": "EdDSA", "kid": kid, "typ": "JWT" }).to_string();
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.as_bytes()),
        URL_SAFE_NO_PAD.encode(payload.as_bytes())
    );
    let signature = URL_SAFE_NO_PAD.encode(keypair.sign(signing_input.as_bytes()).as_ref());
    Ok(Some((kid, format!("{signing_input}.{signature}"))))
}

/// PKCE: `S256` compares `BASE64URL(SHA256(verifier))`, `plain` compares
/// directly. The verifier length is bounded by RFC 7636 (43–128).
pub fn pkce_matches(verifier: &str, challenge: &str, method: &str) -> bool {
    if !(43..=128).contains(&verifier.len()) {
        return false;
    }
    match method {
        "plain" => constant_eq(verifier, challenge),
        _ => constant_eq(&base64url(&Sha256::digest(verifier.as_bytes())), challenge),
    }
}

/// Redirect URIs must be registered exactly; `http` only for development loopback
/// and the `edutren://`/`edutren-<slug>://` schemes for white-label mobile apps.
pub(super) fn redirect_allowed(uri: &str, allowed: &[String]) -> bool {
    if !allowed.iter().any(|item| item == uri) {
        return false;
    }
    uri.starts_with("https://")
        || uri.starts_with("http://localhost")
        || uri.starts_with("http://127.0.0.1")
        || native_redirect(uri)
}

/// Skema aplikasi mobile: `edutren://…` atau `edutren-<slug>://…`.
pub(super) fn native_redirect(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("edutren") else {
        return false;
    };
    let Some((label, _)) = rest.split_once("://") else {
        return false;
    };
    label.is_empty()
        || (label.starts_with('-')
            && label[1..]
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

pub(super) fn require_scope_name(value: &str) -> Result<String, AppError> {
    let scope = value.trim();
    if scope.is_empty() {
        return Ok("openid profile".to_string());
    }
    if !scope
        .split_whitespace()
        .all(|item| item == "openid" || item == "profile" || item == "email")
    {
        return Err(AppError::bad_request(
            "SSO_SCOPE_UNSUPPORTED",
            "scope yang didukung: openid, profile, email.",
        ));
    }
    Ok(scope.to_string())
}

pub(super) fn client_id_for(target_type: &str, id: Uuid) -> String {
    format!(
        "edutren-{}-{}",
        target_type.to_ascii_lowercase(),
        id.simple()
    )
}

pub(super) fn scope_target_allowed(target_type: &str, target_code: Option<&str>) -> bool {
    match target_type {
        "WORKSPACE" => target_code.is_none(),
        "GROUP" | "MODULE" => target_code.is_some(),
        _ => false,
    }
}

// ---------------------------------------------------------- klien OIDC

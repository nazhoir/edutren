//! Ed25519 signing key of the built-in OIDC provider (`EDUTREN_SSO_SIGNING_KEY`).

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

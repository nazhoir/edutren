//! Credential primitives with no database or HTTP: Argon2id password hashing and TOTP
//! codes (RFC 6238) with recovery-code normalisation. The sign-in flow that uses them
//! stays in `edutren-core` (`auth`, `mfa`).

pub mod jws;
pub mod password;
pub mod totp;

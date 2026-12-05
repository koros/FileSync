//! Bounded password and opaque-token primitives, independent of transport/storage.
// SPDX-License-Identifier: Apache-2.0

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Credential input or vetted cryptographic operation failed; no secrets are attached.
#[derive(Debug, PartialEq, Eq)]
pub enum IdentityError {
    /// Input violates the documented local-identity policy.
    InvalidInput,
    /// Randomness or password hashing is unavailable.
    Unavailable,
}
impl std::fmt::Display for IdentityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "Invalid identity input",
            Self::Unavailable => "Identity cryptography unavailable",
        })
    }
}
impl std::error::Error for IdentityError {}

/// Canonical local username: 1–64 ASCII letters/digits/underscore/hyphen, starting with a letter.
pub fn normalize_username(value: &str) -> Result<String, IdentityError> {
    if value.is_empty()
        || value.len() > 64
        || !value.bytes().enumerate().all(|(i, b)| {
            if i == 0 {
                b.is_ascii_alphabetic()
            } else {
                b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
            }
        })
    {
        return Err(IdentityError::InvalidInput);
    }
    Ok(value.to_ascii_lowercase())
}

fn parameters() -> Result<Params, IdentityError> {
    Params::new(65536, 3, 1, Some(32)).map_err(|_| IdentityError::Unavailable)
}

/// Produce a domain-separated persistent login-limit key without storing the raw username.
pub fn login_bucket(username: &str) -> Result<String, IdentityError> {
    let canonical = normalize_username(username)?;
    let mut digest = Sha256::new();
    digest.update(b"filesync-login-limit-v1\0");
    digest.update(canonical.as_bytes());
    Ok(format!(
        "user:{}",
        URL_SAFE_NO_PAD.encode(digest.finalize())
    ))
}

/// Hash a new 15–256 character password (at most 1024 UTF-8 bytes) with salted Argon2id.
///
/// Callers must run this CPU/memory work outside asynchronous executors and bound concurrency.
pub fn hash_password(password: &str) -> Result<String, IdentityError> {
    if password.len() > 1024 || !(15..=256).contains(&password.chars().count()) {
        return Err(IdentityError::InvalidInput);
    }
    Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters()?)
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| IdentityError::Unavailable)
}

/// Verify only the reviewed Argon2id parameter profile; malformed/unbounded hashes fail closed.
///
/// Passwords are never truncated or normalized. No plaintext comparison or custom KDF is used.
pub fn verify_password(encoded: &str, password: &str) -> bool {
    if encoded.len() > 256 || password.len() > 1024 {
        return false;
    }
    let Ok(parsed) = PasswordHash::new(encoded) else {
        return false;
    };
    let Ok(params) = Params::try_from(&parsed) else {
        return false;
    };
    if parsed.algorithm.as_str() != "argon2id"
        || parsed.version != Some(19)
        || params.m_cost() != 65536
        || params.t_cost() != 3
        || params.p_cost() != 1
        || params.output_len() != Some(32)
    {
        return false;
    }
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// A fresh 256-bit bearer token. Deliberately implements neither Debug nor Display.
pub struct SessionToken {
    value: Zeroizing<String>,
    verifier: [u8; 32],
}
impl SessionToken {
    /// Expose the token only for the one-time authenticated response or private test setup.
    pub fn expose(&self) -> &str {
        &self.value
    }
    /// Server-side SHA-256 verifier; never persist the bearer string.
    pub fn verifier(&self) -> &[u8; 32] {
        &self.verifier
    }
}

/// Obtain a new token from the operating system's cryptographic random source.
pub fn issue_token() -> Result<SessionToken, IdentityError> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| IdentityError::Unavailable)?;
    Ok(SessionToken {
        value: Zeroizing::new(URL_SAFE_NO_PAD.encode(*bytes)),
        verifier: Sha256::digest(*bytes).into(),
    })
}

/// Parse a canonical, bounded token and calculate its server lookup verifier.
pub fn token_verifier(value: &str) -> Option<[u8; 32]> {
    if value.len() != 43 {
        return None;
    }
    let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(value).ok()?);
    if bytes.len() != 32 || URL_SAFE_NO_PAD.encode(bytes.as_slice()) != value {
        return None;
    }
    Some(Sha256::digest(bytes.as_slice()).into())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

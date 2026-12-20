//! Secrets we hand out (session and API tokens, emailed links and codes) and the
//! hashes we keep instead. A leaked database holds no usable secret.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Prefixes say what a secret is, so it's recognizable in logs and secret scanners.
pub const SESSION_PREFIX: &str = "obs_";
pub const API_TOKEN_PREFIX: &str = "obt_";
pub const LINK_PREFIX: &str = "obl_";
/// OAuth: an authorization code, a refresh token, and an authorization request's id.
pub const CODE_PREFIX: &str = "oba_";
pub const REFRESH_PREFIX: &str = "obr_";
pub const REQUEST_PREFIX: &str = "obq_";

/// 256 random bits, URL-safe, after `prefix`.
pub fn token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the OS random number generator failed");
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// A uniformly random six-digit code.
pub fn code() -> String {
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).expect("the OS random number generator failed");
        let value = u32::from_le_bytes(bytes);
        // 4_294_000_000 is the largest multiple of a million under u32::MAX, so no
        // code is likelier than another.
        if value < 4_294_000_000 {
            return format!("{:06}", value % 1_000_000);
        }
    }
}

/// SHA-256 of a secret. The secrets are random, so no salt or slow hash is needed.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretHash(Vec<u8>);

impl SecretHash {
    pub fn of(secret: &str) -> Self {
        Self(Sha256::digest(secret.as_bytes()).to_vec())
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Compares in constant time, so timing doesn't reveal how much matched.
    pub fn matches(&self, secret: &str) -> bool {
        Self::of(secret).0.ct_eq(&self.0).into()
    }
}

impl fmt::Debug for SecretHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretHash(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_prefixed_and_unique() {
        let (a, b) = (token(SESSION_PREFIX), token(SESSION_PREFIX));
        assert!(a.starts_with("obs_") && a.len() == 4 + 43);
        assert_ne!(a, b);
    }

    #[test]
    fn codes_are_six_digits() {
        for _ in 0..100 {
            let code = code();
            assert!(code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()), "{code}");
        }
    }

    #[test]
    fn a_hash_matches_only_its_secret() {
        let hash = SecretHash::of("obs_abc");
        assert!(hash.matches("obs_abc"));
        assert!(!hash.matches("obs_abd"));
    }
}

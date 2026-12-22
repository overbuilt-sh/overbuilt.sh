//! The key that opens a service's stats: totals for whoever runs the platform.
//! Only the key's SHA-256 is configured (`STATS_KEY_SHA256`), so the server's
//! settings don't reveal the key. That's enough because the key is long and
//! random (`openssl rand -hex 32`); don't use a password.

use anyhow::{Context as _, Result};
use axum::http::{HeaderMap, header};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::Config;

#[derive(Debug, Clone)]
pub struct StatsKey(Option<[u8; 32]>);

impl StatsKey {
    /// Without the setting, nothing opens the stats.
    pub fn from_config(config: &Config) -> Result<Self> {
        config
            .setting("STATS_KEY_SHA256")
            .map(|hex| parse(&hex).context("STATS_KEY_SHA256 must be a SHA-256 in hex"))
            .transpose()
            .map(Self)
    }

    /// Whether the request carries the key, as `Authorization: Bearer <key>`.
    pub fn opens(&self, headers: &HeaderMap) -> bool {
        let sent = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        match (&self.0, sent) {
            (Some(expected), Some(sent)) => Sha256::digest(sent.as_bytes()).as_slice().ct_eq(expected).into(),
            _ => false,
        }
    }
}

fn parse(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    // printf 'the key' | shasum -a 256
    const HASH: &str = "3a0aac44832e55528a834fec737786c999e7b8dea8bd601bb59f195237d58b2e";

    fn key(hash: Option<&str>) -> Result<StatsKey> {
        let config = Config::for_test("test", String::new());
        StatsKey::from_config(&match hash {
            Some(hash) => config.with_setting("STATS_KEY_SHA256", hash),
            None => config,
        })
    }

    fn sending(value: &str) -> HeaderMap {
        HeaderMap::from_iter([(header::AUTHORIZATION, value.parse().unwrap())])
    }

    #[test]
    fn only_the_key_opens_it() {
        let key = key(Some(HASH)).unwrap();
        assert!(key.opens(&sending("Bearer the key")));
        assert!(!key.opens(&sending("Bearer another key")));
        assert!(!key.opens(&sending(&format!("Bearer {HASH}"))));
        assert!(!key.opens(&sending("the key")));
        assert!(!key.opens(&HeaderMap::new()));
    }

    #[test]
    fn nothing_opens_it_when_unset() {
        let key = key(None).unwrap();
        assert!(!key.opens(&sending("Bearer the key")));
        assert!(!key.opens(&sending("Bearer ")));
    }

    #[test]
    fn a_malformed_hash_is_an_error() {
        assert!(key(Some("not a hash")).is_err());
    }
}

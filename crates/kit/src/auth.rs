//! Who is calling: services resolve a request's session cookie or bearer token
//! through identity's `POST /identity/v1/introspect`, cached briefly so a page
//! load's burst of requests costs one lookup. Revocation takes effect within
//! [`Authenticator::TTL`].

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use axum::http::{HeaderMap, header};
use serde::Deserialize;
use uuid::Uuid;

use crate::{Config, Environment};

/// The cookie identity sets for a signed-in browser.
pub const SESSION_COOKIE: &str = "ob_session";

/// The setting with the secret services show each other, and the header it goes
/// in. [`crate::Platform`] makes one up for the services it runs together.
pub const PLATFORM_KEY: &str = "PLATFORM_KEY";
pub const PLATFORM_KEY_HEADER: &str = "x-overbuilt-platform-key";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Policy {
    pub permissions: Vec<String>,
    pub resources: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialKind {
    Session,
    ApiToken,
}

/// The user behind a request and what their credential may do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Principal {
    pub user_id: Uuid,
    pub email: String,
    #[serde(default)]
    pub display_name: String,
    pub email_verified: bool,
    pub kind: CredentialKind,
    pub credential_id: String,
    /// An API token's name (an OAuth app's own name); none for sessions.
    #[serde(default)]
    pub credential_name: Option<String>,
    /// Sessions act as the user; tokens only as their policies allow.
    pub full_access: bool,
    #[serde(default)]
    pub policies: Vec<Policy>,
}

/// Which resources a credential may use a permission on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    All,
    /// Only these resource ids, e.g. `tasks.project:<id>`. May be empty.
    Only(Vec<String>),
}

impl Scope {
    pub fn includes(&self, resource: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(resources) => resources.iter().any(|allowed| allowed == resource),
        }
    }
}

impl Principal {
    /// Whether the credential may do `permission` on `resource`.
    pub fn can(&self, permission: &str, resource: &str) -> bool {
        self.scope(permission).includes(resource)
    }

    /// Everything `permission` is granted on, to filter lists by.
    pub fn scope(&self, permission: &str) -> Scope {
        if self.full_access {
            return Scope::All;
        }
        let mut resources = Vec::new();
        for policy in self
            .policies
            .iter()
            .filter(|policy| policy.permissions.iter().any(|granted| granted == permission))
        {
            if policy.resources.iter().any(|resource| resource == "*") {
                return Scope::All;
            }
            resources.extend(policy.resources.iter().cloned());
        }
        Scope::Only(resources)
    }
}

/// The token a request carries: a bearer token first, else the session cookie.
pub fn credential(headers: &HeaderMap) -> Option<String> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| !token.is_empty());
    if let Some(token) = bearer {
        return Some(token.to_owned());
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == SESSION_COOKIE && !value.is_empty()).then(|| value.to_owned())
        })
}

#[derive(Deserialize)]
struct Introspection {
    active: bool,
    principal: Option<Principal>,
}

pub struct Authenticator {
    client: reqwest::Client,
    introspect_url: String,
    cache: Mutex<HashMap<String, (Instant, Option<Principal>)>>,
}

impl Authenticator {
    /// How long an answer is reused.
    pub const TTL: Duration = Duration::from_secs(5);
    /// Unknown tokens are rechecked sooner, so a just-created one works at once.
    const NEGATIVE_TTL: Duration = Duration::from_secs(2);
    const MAX_CACHED: usize = 10_000;

    pub fn new(identity_url: &str) -> Result<Self> {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(5)).build()?;
        let introspect_url = format!("{}/identity/v1/introspect", identity_url.trim_end_matches('/'));
        Ok(Self {
            client,
            introspect_url,
            cache: Mutex::default(),
        })
    }

    /// Where identity is: `IDENTITY_URL`, else the platform this service runs
    /// in, else locally identity's default port.
    pub fn from_config(config: &Config) -> Result<Self> {
        let url = match config.setting("IDENTITY_URL").or_else(|| config.setting("PLATFORM_URL")) {
            Some(url) => url,
            None if config.environment == Environment::Local => "http://127.0.0.1:7100".into(),
            None => bail!("IDENTITY_URL is required"),
        };
        Self::new(&url)
    }

    /// The request's principal, or `None` without a valid credential.
    pub async fn authenticate(&self, headers: &HeaderMap) -> Result<Option<Principal>> {
        match credential(headers) {
            Some(token) => self.introspect(&token).await,
            None => Ok(None),
        }
    }

    pub async fn introspect(&self, token: &str) -> Result<Option<Principal>> {
        let now = Instant::now();
        if let Some((at, principal)) = self.cache.lock().expect("auth cache lock").get(token) {
            let ttl = if principal.is_some() { Self::TTL } else { Self::NEGATIVE_TTL };
            if now.duration_since(*at) < ttl {
                return Ok(principal.clone());
            }
        }
        let response = self
            .client
            .post(&self.introspect_url)
            .json(&serde_json::json!({ "token": token }))
            .send()
            .await
            .context("identity is unreachable")?;
        if !response.status().is_success() {
            bail!("identity answered introspection with {}", response.status());
        }
        let introspection: Introspection = response.json().await.context("identity's introspection answer is malformed")?;
        let principal = if introspection.active { introspection.principal } else { None };
        let mut cache = self.cache.lock().expect("auth cache lock");
        if cache.len() >= Self::MAX_CACHED {
            cache.retain(|_, (at, _)| now.duration_since(*at) < Self::TTL);
            if cache.len() >= Self::MAX_CACHED {
                cache.clear();
            }
        }
        cache.insert(token.to_owned(), (now, principal.clone()));
        Ok(principal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn principal(full_access: bool, policies: Vec<Policy>) -> Principal {
        Principal {
            user_id: Uuid::nil(),
            email: "ada@example.com".into(),
            display_name: "Ada".into(),
            email_verified: true,
            kind: if full_access {
                CredentialKind::Session
            } else {
                CredentialKind::ApiToken
            },
            credential_id: "x".into(),
            credential_name: None,
            full_access,
            policies,
        }
    }

    fn policy(permissions: &[&str], resources: &[&str]) -> Policy {
        Policy {
            permissions: permissions.iter().map(|p| (*p).to_owned()).collect(),
            resources: resources.iter().map(|r| (*r).to_owned()).collect(),
        }
    }

    #[test]
    fn sessions_may_do_anything() {
        assert!(principal(true, vec![]).can("tasks.tasks.edit", "tasks.project:a"));
    }

    #[test]
    fn tokens_may_do_what_their_policies_grant() {
        let token = principal(
            false,
            vec![
                policy(&["tasks.tasks.read"], &["tasks.project:a"]),
                policy(&["tasks.tasks.read", "tasks.tasks.edit"], &["tasks.project:b"]),
            ],
        );
        assert!(token.can("tasks.tasks.read", "tasks.project:a"));
        assert!(!token.can("tasks.tasks.edit", "tasks.project:a"));
        assert!(token.can("tasks.tasks.edit", "tasks.project:b"));
        assert_eq!(
            token.scope("tasks.tasks.read"),
            Scope::Only(vec!["tasks.project:a".into(), "tasks.project:b".into()])
        );
        assert_eq!(token.scope("tasks.comments.read"), Scope::Only(vec![]));
        assert_eq!(
            principal(false, vec![policy(&["tasks.tasks.read"], &["*"])]).scope("tasks.tasks.read"),
            Scope::All
        );
    }

    #[test]
    fn reads_the_bearer_token_first_then_the_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "a=1; ob_session=obs_x".parse().unwrap());
        assert_eq!(credential(&headers), Some("obs_x".into()));
        headers.insert(header::AUTHORIZATION, "Bearer obt_y".parse().unwrap());
        assert_eq!(credential(&headers), Some("obt_y".into()));
    }
}

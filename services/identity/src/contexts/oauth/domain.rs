//! OAuth 2.1 for apps acting for a user, such as MCP clients: who the apps are,
//! what they asked for, what the user allowed, and the codes and refresh tokens
//! that carry that allowance. Every client is public and proves itself with PKCE.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::kernel::UserId;
use crate::kernel::secret::{self, CODE_PREFIX, REFRESH_PREFIX, REQUEST_PREFIX, SecretHash};

/// Errors in RFC 6749's terms, so the interface can answer with its codes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OAuthError {
    #[error("{0}")]
    InvalidRequest(String),
    #[error("{0}")]
    InvalidClientMetadata(String),
    #[error("{0}")]
    InvalidRedirectUri(String),
    #[error("unknown client")]
    InvalidClient,
    /// A code or refresh token that's wrong, expired, used, or someone else's.
    #[error("{0}")]
    InvalidGrant(String),
    #[error("{0}")]
    InvalidScope(String),
    #[error("{0}")]
    InvalidTarget(String),
    #[error("{0}")]
    UnsupportedGrantType(String),
    /// No such authorization request, or it's no longer waiting for an answer.
    #[error("this request has expired or was already answered; start again from the app")]
    RequestGone,
}

impl OAuthError {
    /// The RFC's `error` code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRequest(_) | Self::RequestGone => "invalid_request",
            Self::InvalidClientMetadata(_) => "invalid_client_metadata",
            Self::InvalidRedirectUri(_) => "invalid_redirect_uri",
            Self::InvalidClient => "invalid_client",
            Self::InvalidGrant(_) => "invalid_grant",
            Self::InvalidScope(_) => "invalid_scope",
            Self::InvalidTarget(_) => "invalid_target",
            Self::UnsupportedGrantType(_) => "unsupported_grant_type",
        }
    }
}

fn invalid(message: impl Into<String>) -> OAuthError {
    OAuthError::InvalidRequest(message.into())
}

/// What an app may do: permissions on resources, as in an API token policy. The
/// tokens context checks them against its catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub permissions: Vec<String>,
    pub resources: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Client {
    pub id: Uuid,
    pub name: String,
    pub redirect_uris: Vec<String>,
    pub client_uri: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Client {
    pub const NAME_MAX_CHARS: usize = 100;
    pub const MAX_REDIRECT_URIS: usize = 10;

    pub fn register(
        name: Option<&str>,
        redirect_uris: &[String],
        client_uri: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Self, OAuthError> {
        let name = name.map(str::trim).filter(|name| !name.is_empty()).unwrap_or("Unnamed app");
        if name.chars().count() > Self::NAME_MAX_CHARS {
            return Err(OAuthError::InvalidClientMetadata(format!(
                "client_name is at most {} characters",
                Self::NAME_MAX_CHARS
            )));
        }
        if redirect_uris.is_empty() || redirect_uris.len() > Self::MAX_REDIRECT_URIS {
            return Err(OAuthError::InvalidRedirectUri(format!(
                "give 1 to {} redirect_uris",
                Self::MAX_REDIRECT_URIS
            )));
        }
        if let Some(bad) = redirect_uris.iter().find(|uri| !valid_redirect_uri(uri)) {
            return Err(OAuthError::InvalidRedirectUri(format!(
                "{bad:?} can't be a redirect URI: use https, http on localhost, or an app's own scheme, without a fragment"
            )));
        }
        let client_uri = client_uri.map(str::trim).filter(|uri| !uri.is_empty());
        if client_uri.is_some_and(|uri| !(uri.starts_with("https://") || uri.starts_with("http://")) || uri.len() > 500) {
            return Err(OAuthError::InvalidClientMetadata("client_uri must be an http(s) URL".into()));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            name: name.to_owned(),
            redirect_uris: redirect_uris.to_vec(),
            client_uri: client_uri.map(str::to_owned),
            created_at: now,
        })
    }

    /// Whether `uri` is one of this client's. Loopback URIs match on any port,
    /// since native apps listen wherever they can (RFC 8252 section 7.3).
    pub fn accepts_redirect(&self, uri: &str) -> bool {
        self.redirect_uris
            .iter()
            .any(|registered| registered == uri || same_loopback_ignoring_port(registered, uri))
    }
}

impl Client {
    /// Whether `other` is this same app registered again. MCP clients register
    /// anew each time they connect, often on a different loopback port, so the
    /// same name sending people to the same places counts as the same app.
    pub fn same_app_as(&self, other: &Client) -> bool {
        let places = |client: &Client| {
            let mut places: Vec<String> = client.redirect_uris.iter().map(|uri| without_loopback_port(uri)).collect();
            places.sort();
            places.dedup();
            places
        };
        self.id == other.id || (self.name == other.name && places(self) == places(other))
    }
}

/// `uri` with a loopback host's port dropped.
fn without_loopback_port(uri: &str) -> String {
    match split_uri(uri) {
        Some(("http", authority, rest)) if is_loopback(authority) => format!("http://{}{rest}", host_without_port(authority)),
        _ => uri.to_owned(),
    }
}

const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// The scheme, host (with port) and the rest of an absolute URI.
fn split_uri(uri: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = uri.split_once("://")?;
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    Some((scheme, &rest[..end], &rest[end..]))
}

fn host_without_port(authority: &str) -> &str {
    if authority.starts_with('[') {
        return authority.split_once(']').map_or(authority, |(host, _)| &authority[..=host.len()]);
    }
    authority.split_once(':').map_or(authority, |(host, _)| host)
}

fn is_loopback(authority: &str) -> bool {
    LOOPBACK_HOSTS.contains(&host_without_port(authority))
}

fn same_loopback_ignoring_port(registered: &str, uri: &str) -> bool {
    match (split_uri(registered), split_uri(uri)) {
        (Some(("http", a_host, a_rest)), Some(("http", b_host, b_rest))) => {
            is_loopback(a_host) && host_without_port(a_host) == host_without_port(b_host) && a_rest == b_rest
        }
        _ => false,
    }
}

fn valid_redirect_uri(uri: &str) -> bool {
    if uri.len() > 2000 || uri.contains('#') || uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if let Some((scheme, authority, _)) = split_uri(uri) {
        return match scheme {
            "https" => !authority.is_empty(),
            "http" => is_loopback(authority),
            _ => private_scheme(scheme),
        };
    }
    // An app's own scheme without "//", such as "com.example.app:/callback".
    uri.split_once(':')
        .is_some_and(|(scheme, rest)| private_scheme(scheme) && !rest.is_empty())
}

/// A native app's scheme, not one a browser would run or read files with.
fn private_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
        && !matches!(
            scheme,
            "http" | "https" | "javascript" | "data" | "file" | "vbscript" | "about" | "blob"
        )
}

/// The host a redirect URI goes to, to show the user, or the scheme for apps.
pub fn redirect_host(uri: &str) -> String {
    match split_uri(uri) {
        Some(("http" | "https", authority, _)) => authority.to_owned(),
        Some((scheme, _, _)) => format!("{scheme}:"),
        None => uri.split_once(':').map_or(uri, |(scheme, _)| scheme).to_owned() + ":",
    }
}

/// A PKCE S256 challenge: BASE64URL(SHA-256(verifier)).
pub fn challenge_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// 43 to 128 unreserved characters (RFC 7636 section 4.1).
fn valid_verifier(verifier: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && verifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~'))
}

/// An authorization in progress: the app's request, then the user's answer, then
/// the code exchanged for tokens once.
#[derive(Debug, Clone)]
pub struct AuthorizationRequest {
    /// Random: it's in the consent page's URL.
    pub id: String,
    pub client_id: Uuid,
    pub redirect_uri: String,
    pub code_challenge: String,
    pub state: Option<String>,
    pub requested_permissions: Vec<String>,
    pub resource: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub user_id: Option<UserId>,
    pub grant_id: Option<Uuid>,
    pub code_hash: Option<SecretHash>,
    pub answered_at: Option<DateTime<Utc>>,
    pub consumed_at: Option<DateTime<Utc>>,
}

/// What the app sent to the authorize endpoint, already matched to its client.
pub struct Asked<'a> {
    pub client: &'a Client,
    pub redirect_uri: &'a str,
    pub code_challenge: Option<&'a str>,
    pub code_challenge_method: Option<&'a str>,
    pub state: Option<&'a str>,
    pub requested_permissions: Vec<String>,
    pub resource: Option<&'a str>,
}

impl AuthorizationRequest {
    /// How long the user has to answer.
    pub const TIME_TO_ANSWER: Duration = Duration::minutes(15);
    /// How long the app has to exchange the code once the user approves.
    pub const CODE_LIFETIME: Duration = Duration::minutes(1);

    pub fn new(asked: Asked<'_>, now: DateTime<Utc>) -> Result<Self, OAuthError> {
        let challenge = asked
            .code_challenge
            .ok_or_else(|| invalid("code_challenge is required (PKCE with S256)"))?;
        if asked.code_challenge_method != Some("S256") {
            return Err(invalid("code_challenge_method must be S256"));
        }
        if challenge.len() != 43 || !challenge.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(invalid("code_challenge must be a base64url SHA-256"));
        }
        if asked.state.is_some_and(|state| state.len() > 1000) {
            return Err(invalid("state is too long"));
        }
        Ok(Self {
            id: secret::token(REQUEST_PREFIX),
            client_id: asked.client.id,
            redirect_uri: asked.redirect_uri.to_owned(),
            code_challenge: challenge.to_owned(),
            state: asked.state.map(str::to_owned),
            requested_permissions: asked.requested_permissions,
            resource: asked.resource.map(str::to_owned),
            created_at: now,
            expires_at: now + Self::TIME_TO_ANSWER,
            user_id: None,
            grant_id: None,
            code_hash: None,
            answered_at: None,
            consumed_at: None,
        })
    }

    pub fn is_waiting(&self, now: DateTime<Utc>) -> bool {
        self.answered_at.is_none() && now < self.expires_at
    }

    /// The user said yes; returns the code to send the app.
    pub fn approve(&mut self, user_id: UserId, grant_id: Uuid, now: DateTime<Utc>) -> Result<String, OAuthError> {
        if !self.is_waiting(now) {
            return Err(OAuthError::RequestGone);
        }
        let code = secret::token(CODE_PREFIX);
        self.user_id = Some(user_id);
        self.grant_id = Some(grant_id);
        self.code_hash = Some(SecretHash::of(&code));
        self.answered_at = Some(now);
        self.expires_at = now + Self::CODE_LIFETIME;
        Ok(code)
    }

    pub fn deny(&mut self, user_id: UserId, now: DateTime<Utc>) -> Result<(), OAuthError> {
        if !self.is_waiting(now) {
            return Err(OAuthError::RequestGone);
        }
        self.user_id = Some(user_id);
        self.answered_at = Some(now);
        Ok(())
    }

    /// Spends the code: the same client, the same redirect URI, the verifier
    /// behind the challenge, once, in time. Returns the grant it carries.
    pub fn redeem(&mut self, client_id: Uuid, redirect_uri: Option<&str>, verifier: &str, now: DateTime<Utc>) -> Result<Uuid, OAuthError> {
        let bad = |why: &str| OAuthError::InvalidGrant(why.to_owned());
        let grant = self.grant_id.ok_or_else(|| bad("the code is invalid"))?;
        if self.consumed_at.is_some() {
            return Err(bad("the code was already used"));
        }
        if now >= self.expires_at {
            return Err(bad("the code has expired"));
        }
        if client_id != self.client_id {
            return Err(bad("the code was issued to another client"));
        }
        if redirect_uri.is_some_and(|uri| uri != self.redirect_uri) {
            return Err(bad("redirect_uri doesn't match the authorization request"));
        }
        if !valid_verifier(verifier) || challenge_of(verifier) != self.code_challenge {
            return Err(bad("code_verifier doesn't match the code_challenge"));
        }
        self.consumed_at = Some(now);
        Ok(grant)
    }
}

/// A user's consent for an app.
#[derive(Debug, Clone)]
pub struct Grant {
    pub id: Uuid,
    pub user_id: UserId,
    pub client_id: Uuid,
    pub scopes: Vec<Scope>,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

impl Grant {
    pub fn new(user_id: UserId, client_id: Uuid, scopes: Vec<Scope>, now: DateTime<Utc>) -> Self {
        Self {
            id: Uuid::now_v7(),
            user_id,
            client_id,
            scopes,
            created_at: now,
            revoked_at: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.revoked_at.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct RefreshToken {
    pub id: Uuid,
    pub grant_id: Uuid,
    pub token_hash: SecretHash,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
}

impl RefreshToken {
    /// Unused this long, a connection lapses and the app must ask again.
    pub const LIFETIME: Duration = Duration::days(30);

    pub fn issue(grant_id: Uuid, now: DateTime<Utc>) -> (Self, String) {
        let secret = secret::token(REFRESH_PREFIX);
        let token = Self {
            id: Uuid::now_v7(),
            grant_id,
            token_hash: SecretHash::of(&secret),
            created_at: now,
            expires_at: now + Self::LIFETIME,
            used_at: None,
        };
        (token, secret)
    }
}

/// How long an app's access token lasts; it gets new ones with its refresh token.
pub const ACCESS_TOKEN_LIFETIME: Duration = Duration::hours(1);

#[cfg(test)]
mod tests {
    use super::*;

    fn uris(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn client(redirects: &[&str]) -> Client {
        Client::register(Some("Test"), &uris(redirects), None, Utc::now()).unwrap()
    }

    #[test]
    fn redirect_uris_must_be_safe() {
        for good in [
            "https://app.example.com/cb",
            "http://localhost:3000/cb",
            "http://127.0.0.1/cb",
            "cursor://oauth/cb",
            "com.example.app:/cb",
        ] {
            assert!(valid_redirect_uri(good), "{good}");
        }
        for bad in [
            "http://example.com/cb",
            "https://app.example.com/cb#frag",
            "javascript:alert(1)",
            "data:text/html,hi",
            "file:///etc/passwd",
            "https:///cb",
            "not a uri",
        ] {
            assert!(!valid_redirect_uri(bad), "{bad}");
        }
        assert!(Client::register(None, &uris(&["http://evil.example/cb"]), None, Utc::now()).is_err());
        assert!(Client::register(None, &[], None, Utc::now()).is_err());
    }

    #[test]
    fn loopback_redirects_match_on_any_port() {
        let client = client(&["http://127.0.0.1:3000/callback", "https://app.example.com/cb"]);
        assert!(client.accepts_redirect("http://127.0.0.1:51234/callback"));
        assert!(!client.accepts_redirect("http://127.0.0.1:51234/other"));
        assert!(!client.accepts_redirect("http://localhost:3000/callback"));
        assert!(client.accepts_redirect("https://app.example.com/cb"));
        assert!(!client.accepts_redirect("https://app.example.com:8443/cb"));
    }

    #[test]
    fn an_app_registered_again_is_the_same_app() {
        let first = client(&["http://127.0.0.1:3000/callback"]);
        let again = Client::register(Some("Test"), &uris(&["http://127.0.0.1:51234/callback"]), None, Utc::now()).unwrap();
        let other_name = Client::register(Some("Other"), &uris(&["http://127.0.0.1:3000/callback"]), None, Utc::now()).unwrap();
        let other_place = Client::register(Some("Test"), &uris(&["https://test.example/cb"]), None, Utc::now()).unwrap();
        assert!(first.same_app_as(&again));
        assert!(!first.same_app_as(&other_name));
        assert!(!first.same_app_as(&other_place));
    }

    #[test]
    fn redirect_hosts_are_shown_plainly() {
        assert_eq!(redirect_host("https://app.example.com/cb?x=1"), "app.example.com");
        assert_eq!(redirect_host("http://localhost:3000/cb"), "localhost:3000");
        assert_eq!(redirect_host("cursor://oauth/cb"), "cursor:");
        assert_eq!(redirect_host("com.example.app:/cb"), "com.example.app:");
    }

    fn asked<'a>(client: &'a Client, challenge: &'a str) -> Asked<'a> {
        Asked {
            client,
            redirect_uri: "http://localhost:3000/cb",
            code_challenge: Some(challenge),
            code_challenge_method: Some("S256"),
            state: Some("xyz"),
            requested_permissions: vec!["tasks.tasks.read".into()],
            resource: None,
        }
    }

    #[test]
    fn a_code_is_redeemed_once_with_the_right_verifier() {
        let now = Utc::now();
        let client = client(&["http://localhost:3000/cb"]);
        let verifier = "a".repeat(43);
        let challenge = challenge_of(&verifier);
        let mut request = AuthorizationRequest::new(asked(&client, &challenge), now).unwrap();
        let grant = Uuid::now_v7();
        request.approve(UserId::generate(), grant, now).unwrap();
        assert!(request.approve(UserId::generate(), grant, now).is_err(), "answered already");

        let mut wrong = request.clone();
        assert!(wrong.redeem(client.id, None, &"b".repeat(43), now).is_err());
        assert!(wrong.redeem(Uuid::now_v7(), None, &verifier, now).is_err());
        assert!(
            wrong
                .redeem(client.id, Some("http://localhost:3000/other"), &verifier, now)
                .is_err()
        );
        assert!(wrong.redeem(client.id, None, &verifier, now + Duration::minutes(2)).is_err());

        assert_eq!(
            request.redeem(client.id, Some("http://localhost:3000/cb"), &verifier, now),
            Ok(grant)
        );
        assert!(request.redeem(client.id, None, &verifier, now).is_err(), "used already");
    }

    #[test]
    fn pkce_is_required() {
        let now = Utc::now();
        let client = client(&["http://localhost:3000/cb"]);
        let challenge = challenge_of(&"a".repeat(43));
        let mut plain = asked(&client, &challenge);
        plain.code_challenge_method = Some("plain");
        assert!(AuthorizationRequest::new(plain, now).is_err());
        let mut none = asked(&client, &challenge);
        none.code_challenge = None;
        assert!(AuthorizationRequest::new(none, now).is_err());
        assert!(AuthorizationRequest::new(asked(&client, "short"), now).is_err());
    }

    #[test]
    fn requests_expire_unanswered() {
        let now = Utc::now();
        let client = client(&["http://localhost:3000/cb"]);
        let challenge = challenge_of(&"a".repeat(43));
        let mut request = AuthorizationRequest::new(asked(&client, &challenge), now).unwrap();
        assert!(request.is_waiting(now));
        assert_eq!(
            request.deny(UserId::generate(), now + Duration::hours(1)),
            Err(OAuthError::RequestGone)
        );
    }
}

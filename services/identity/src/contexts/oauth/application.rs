use std::future::Future;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::domain::{ACCESS_TOKEN_LIFETIME, Asked, Scope};
// Part of this context's public API.
pub use super::domain::{AuthorizationRequest, Client, Grant, OAuthError, RefreshToken, redirect_host};
use crate::contexts::tokens::application::{Policy, PolicyInput, TokenError, TokenStore, Tokens};
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub trait OAuthStore: Send + Sync + 'static {
    fn insert_client(&self, client: &Client) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn client(&self, id: Uuid) -> impl Future<Output = anyhow::Result<Option<Client>>> + Send;
    fn insert_request(&self, request: &AuthorizationRequest) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn request(&self, id: &str) -> impl Future<Output = anyhow::Result<Option<AuthorizationRequest>>> + Send;
    fn request_by_code(&self, code_hash: &SecretHash) -> impl Future<Output = anyhow::Result<Option<AuthorizationRequest>>> + Send;
    fn save_request(&self, request: &AuthorizationRequest) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn insert_grant(&self, grant: &Grant) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn grant(&self, id: Uuid) -> impl Future<Output = anyhow::Result<Option<Grant>>> + Send;
    fn active_grants(&self, user_id: UserId) -> impl Future<Output = anyhow::Result<Vec<(Grant, Client)>>> + Send;
    /// Revokes the user's active grants for a client, returning their ids.
    fn revoke_grants_for_client(
        &self,
        user_id: UserId,
        client_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = anyhow::Result<Vec<Uuid>>> + Send;
    /// Revokes one grant; false if it wasn't active.
    fn revoke_grant(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn insert_refresh(&self, token: &RefreshToken) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn refresh_by_hash(&self, hash: &SecretHash) -> impl Future<Output = anyhow::Result<Option<RefreshToken>>> + Send;
    /// Marks a refresh token used; false if it already was (someone else got there first).
    fn use_refresh(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    OAuth(#[from] OAuthError),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl From<crate::contexts::tokens::application::Error> for Error {
    fn from(error: crate::contexts::tokens::application::Error) -> Self {
        use crate::contexts::tokens::application::Error as TokensError;
        match error {
            TokensError::Token(error) => error.into(),
            TokensError::Internal(error) => Self::Internal(error),
        }
    }
}

impl From<TokenError> for Error {
    fn from(error: TokenError) -> Self {
        Self::OAuth(OAuthError::InvalidScope(error.to_string()))
    }
}

/// What the authorize endpoint received.
#[derive(Debug, Default)]
pub struct AuthorizeParams {
    pub response_type: Option<String>,
    pub client_id: Option<String>,
    pub redirect_uri: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub state: Option<String>,
    pub scope: Option<String>,
    pub resource: Option<String>,
}

/// Where the authorize endpoint sends the browser.
pub enum Authorized {
    /// To the consent page.
    Consent(String),
    /// Back to the app, with an error it should show.
    ErrorToClient(String),
}

pub struct Issued {
    pub access_token: String,
    pub expires_in: i64,
    pub refresh_token: String,
    pub scope: String,
}

pub struct Connection {
    pub grant: Grant,
    pub client: Client,
    pub policies: Vec<Policy>,
    pub last_used_at: Option<DateTime<Utc>>,
}

pub struct OAuth<S, T> {
    store: S,
    tokens: Arc<Tokens<T>>,
    /// The authorization server's identifier: the API's origin.
    issuer: String,
    /// The accounts app's consent page.
    consent_url: String,
}

impl<S: OAuthStore, T: TokenStore> OAuth<S, T> {
    pub fn new(store: S, tokens: Arc<Tokens<T>>, issuer: &str, accounts_url: &str) -> Self {
        Self {
            store,
            tokens,
            issuer: issuer.trim_end_matches('/').to_owned(),
            consent_url: format!("{}/oauth/consent", accounts_url.trim_end_matches('/')),
        }
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Dynamic client registration (RFC 7591).
    pub async fn register(
        &self,
        name: Option<&str>,
        redirect_uris: &[String],
        client_uri: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Client, Error> {
        let client = Client::register(name, redirect_uris, client_uri, now)?;
        self.store.insert_client(&client).await?;
        Ok(client)
    }

    /// The client an id names, if it's real.
    async fn client(&self, raw: &str) -> Result<Client, Error> {
        let id = Uuid::parse_str(raw).map_err(|_| OAuthError::InvalidClient)?;
        Ok(self.store.client(id).await?.ok_or(OAuthError::InvalidClient)?)
    }

    /// Checks an authorization request and parks it for the user to answer.
    /// Errors before the redirect URI is known to be the client's can't go back to
    /// the app, so they're returned for the endpoint to show.
    pub async fn authorize(&self, params: AuthorizeParams, now: DateTime<Utc>) -> Result<Authorized, Error> {
        let client = self
            .client(
                params
                    .client_id
                    .as_deref()
                    .ok_or_else(|| OAuthError::InvalidRequest("client_id is required".into()))?,
            )
            .await?;
        let redirect_uri = match params.redirect_uri.as_deref() {
            Some(uri) if client.accepts_redirect(uri) => uri.to_owned(),
            Some(_) => return Err(OAuthError::InvalidRequest("redirect_uri isn't one this client registered".into()).into()),
            None if client.redirect_uris.len() == 1 => client.redirect_uris[0].clone(),
            None => return Err(OAuthError::InvalidRequest("redirect_uri is required".into()).into()),
        };
        let back = |error: OAuthError| Authorized::ErrorToClient(self.error_redirect(&redirect_uri, &error, params.state.as_deref()));
        if params.response_type.as_deref() != Some("code") {
            return Ok(back(OAuthError::InvalidRequest("response_type must be code".into())));
        }
        if let Some(resource) = params.resource.as_deref()
            && !self.serves(resource)
        {
            return Ok(back(OAuthError::InvalidTarget(format!("{resource} isn't served here"))));
        }
        let catalog = self.tokens.catalog();
        let requested: Vec<String> = params
            .scope
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .filter(|scope| catalog.iter().any(|permission| permission.id == *scope))
            .map(str::to_owned)
            .collect();
        let asked = Asked {
            client: &client,
            redirect_uri: &redirect_uri,
            code_challenge: params.code_challenge.as_deref(),
            code_challenge_method: params.code_challenge_method.as_deref(),
            state: params.state.as_deref(),
            requested_permissions: requested,
            resource: params.resource.as_deref(),
        };
        let request = match AuthorizationRequest::new(asked, now) {
            Ok(request) => request,
            Err(error) => return Ok(back(error)),
        };
        self.store.insert_request(&request).await?;
        Ok(Authorized::Consent(format!("{}?request={}", self.consent_url, request.id)))
    }

    /// Whether `resource` is an API on this server.
    fn serves(&self, resource: &str) -> bool {
        resource == self.issuer || resource.strip_prefix(&self.issuer).is_some_and(|path| path.starts_with('/'))
    }

    fn error_redirect(&self, redirect_uri: &str, error: &OAuthError, state: Option<&str>) -> String {
        let mut query = vec![("error", error.code().to_owned()), ("error_description", error.to_string())];
        if let Some(state) = state {
            query.push(("state", state.to_owned()));
        }
        query.push(("iss", self.issuer.clone()));
        with_query(redirect_uri, &query)
    }

    /// A request waiting for the user's answer, and the app asking.
    pub async fn pending(&self, id: &str, now: DateTime<Utc>) -> Result<(AuthorizationRequest, Client), Error> {
        let request = self
            .store
            .request(id)
            .await?
            .filter(|request| request.is_waiting(now))
            .ok_or(OAuthError::RequestGone)?;
        let client = self.store.client(request.client_id).await?.ok_or(OAuthError::RequestGone)?;
        Ok((request, client))
    }

    /// The user allows the app `policies`; returns where to send them: back to the
    /// app with a code. Any earlier connection to the same app is replaced.
    pub async fn approve(&self, user_id: UserId, id: &str, policies: &[PolicyInput], now: DateTime<Utc>) -> Result<String, Error> {
        let (mut request, client) = self.pending(id, now).await?;
        let checked = self.tokens.policies(policies)?;
        if checked.is_empty() {
            return Err(OAuthError::InvalidScope("allow the app at least one permission".into()).into());
        }
        for old in self.store.revoke_grants_for_client(user_id, client.id, now).await? {
            self.tokens.revoke_for_grant(old, now).await?;
        }
        let scopes = checked
            .iter()
            .map(|policy| Scope {
                permissions: policy.permissions.clone(),
                resources: policy.resources.to_strings(),
            })
            .collect();
        let grant = Grant::new(user_id, client.id, scopes, now);
        self.store.insert_grant(&grant).await?;
        let code = request.approve(user_id, grant.id, now)?;
        self.store.save_request(&request).await?;
        let mut query = vec![("code", code)];
        if let Some(state) = &request.state {
            query.push(("state", state.clone()));
        }
        query.push(("iss", self.issuer.clone()));
        Ok(with_query(&request.redirect_uri, &query))
    }

    /// The user refuses; returns where to send them: back to the app, which is told.
    pub async fn deny(&self, user_id: UserId, id: &str, now: DateTime<Utc>) -> Result<String, Error> {
        let (mut request, _) = self.pending(id, now).await?;
        request.deny(user_id, now)?;
        self.store.save_request(&request).await?;
        let mut query = vec![
            ("error", "access_denied".to_owned()),
            ("error_description", "the user declined".to_owned()),
        ];
        if let Some(state) = &request.state {
            query.push(("state", state.clone()));
        }
        query.push(("iss", self.issuer.clone()));
        Ok(with_query(&request.redirect_uri, &query))
    }

    /// The token endpoint's `authorization_code` grant.
    pub async fn exchange_code(
        &self,
        client_id: &str,
        code: &str,
        redirect_uri: Option<&str>,
        verifier: &str,
        now: DateTime<Utc>,
    ) -> Result<Issued, Error> {
        let client = self.client(client_id).await?;
        let mut request = self
            .store
            .request_by_code(&SecretHash::of(code))
            .await?
            .ok_or_else(|| OAuthError::InvalidGrant("the code is invalid".into()))?;
        let redeemed = request.redeem(client.id, redirect_uri, verifier, now);
        if redeemed.is_err() && request.consumed_at.is_some() {
            // A code used twice may have been stolen: end what it started (RFC 6749 4.1.2).
            if let Some(grant) = request.grant_id {
                self.revoke(grant, now).await?;
            }
        }
        let grant_id = redeemed?;
        self.store.save_request(&request).await?;
        let grant = self.active_grant(grant_id).await?;
        self.issue(&grant, &client, now).await
    }

    /// The token endpoint's `refresh_token` grant. Refresh tokens rotate; using
    /// one twice revokes the whole grant, since one of the two users stole it.
    pub async fn refresh(&self, client_id: &str, secret: &str, now: DateTime<Utc>) -> Result<Issued, Error> {
        let client = self.client(client_id).await?;
        let invalid = || OAuthError::InvalidGrant("the refresh token is invalid or expired".into());
        let token = self.store.refresh_by_hash(&SecretHash::of(secret)).await?.ok_or_else(invalid)?;
        let grant = self.active_grant(token.grant_id).await?;
        if grant.client_id != client.id {
            return Err(invalid().into());
        }
        if token.used_at.is_some() || !self.store.use_refresh(token.id, now).await? {
            self.revoke(grant.id, now).await?;
            return Err(invalid().into());
        }
        if now >= token.expires_at {
            return Err(invalid().into());
        }
        self.issue(&grant, &client, now).await
    }

    async fn active_grant(&self, id: Uuid) -> Result<Grant, Error> {
        Ok(self
            .store
            .grant(id)
            .await?
            .filter(Grant::is_active)
            .ok_or_else(|| OAuthError::InvalidGrant("the app's access was revoked".into()))?)
    }

    async fn issue(&self, grant: &Grant, client: &Client, now: DateTime<Utc>) -> Result<Issued, Error> {
        let policies = self.policies(grant)?;
        let scope = scope_string(&policies);
        let (_, access_token) = self
            .tokens
            .create_for_grant(grant.user_id, &client.name, policies, grant.id, now + ACCESS_TOKEN_LIFETIME, now)
            .await?;
        let (refresh, refresh_token) = RefreshToken::issue(grant.id, now);
        self.store.insert_refresh(&refresh).await?;
        Ok(Issued {
            access_token,
            expires_in: ACCESS_TOKEN_LIFETIME.num_seconds(),
            refresh_token,
            scope,
        })
    }

    fn policies(&self, grant: &Grant) -> Result<Vec<Policy>, Error> {
        let inputs: Vec<PolicyInput> = grant
            .scopes
            .iter()
            .map(|scope| PolicyInput {
                permissions: scope.permissions.clone(),
                resources: scope.resources.clone(),
            })
            .collect();
        Ok(self.tokens.policies(&inputs)?)
    }

    /// RFC 7009: the holder gives a token up. A refresh token ends the whole
    /// connection; an access token just itself. Unknown tokens are no error.
    pub async fn revoke_token(&self, secret: &str, now: DateTime<Utc>) -> Result<(), Error> {
        if let Some(token) = self.store.refresh_by_hash(&SecretHash::of(secret)).await? {
            return self.revoke(token.grant_id, now).await;
        }
        if secret.starts_with(crate::kernel::secret::API_TOKEN_PREFIX) {
            // Only tokens an app holds; a person's own API tokens are theirs to manage.
            if let Some(token) = self.tokens.resolve(secret, now).await?
                && token.grant_id.is_some()
            {
                self.tokens.revoke_secret(secret, now).await?;
            }
        }
        Ok(())
    }

    async fn revoke(&self, grant_id: Uuid, now: DateTime<Utc>) -> Result<(), Error> {
        self.store.revoke_grant(grant_id, now).await?;
        self.tokens.revoke_for_grant(grant_id, now).await?;
        Ok(())
    }

    /// The apps the user has connected.
    pub async fn connections(&self, user_id: UserId) -> Result<Vec<Connection>, Error> {
        let mut connections = Vec::new();
        for (grant, client) in self.store.active_grants(user_id).await? {
            let policies = self.policies(&grant)?;
            let last_used_at = self.tokens.grant_last_used(grant.id).await?;
            connections.push(Connection {
                grant,
                client,
                policies,
                last_used_at,
            });
        }
        Ok(connections)
    }

    /// Disconnects one of the user's apps; false if there was no such connection.
    pub async fn disconnect(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> Result<bool, Error> {
        match self.store.grant(id).await? {
            Some(grant) if grant.user_id == user_id && grant.is_active() => {
                self.revoke(grant.id, now).await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

fn scope_string(policies: &[Policy]) -> String {
    let mut permissions: Vec<&str> = policies
        .iter()
        .flat_map(|policy| policy.permissions.iter().map(String::as_str))
        .collect();
    permissions.sort_unstable();
    permissions.dedup();
    permissions.join(" ")
}

/// `uri` with `query` appended, percent-encoded.
fn with_query(uri: &str, query: &[(&str, String)]) -> String {
    let encoded: Vec<String> = query
        .iter()
        .map(|(key, value)| format!("{key}={}", percent_encode(value)))
        .collect();
    let separator = if uri.contains('?') { '&' } else { '?' };
    format!("{uri}{separator}{}", encoded.join("&"))
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(
            with_query("http://localhost/cb", &[("state", "a b&c".into())]),
            "http://localhost/cb?state=a%20b%26c"
        );
        assert_eq!(
            with_query("https://x.test/cb?app=1", &[("code", "oba_x-y".into())]),
            "https://x.test/cb?app=1&code=oba_x-y"
        );
    }
}

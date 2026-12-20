use std::future::Future;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::domain::CATALOG;
// Part of this context's public API.
pub use super::domain::{ApiToken, PermissionDef, Policy, TokenError};
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub trait TokenStore: Send + Sync + 'static {
    fn insert(&self, token: &ApiToken) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<Vec<ApiToken>>> + Send;
    fn by_secret(&self, token_hash: &SecretHash) -> impl Future<Output = anyhow::Result<Option<ApiToken>>> + Send;
    /// Revokes one of the user's tokens; false if there was no such active token.
    fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn record_use(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// Revokes every token an app holds through `grant_id`.
    fn revoke_for_grant(&self, grant_id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// When any of the grant's tokens was last used.
    fn grant_last_used(&self, grant_id: Uuid) -> impl Future<Output = anyhow::Result<Option<DateTime<Utc>>>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Token(#[from] TokenError),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// A policy as requested: permission and resource ids, unchecked.
pub struct PolicyInput {
    pub permissions: Vec<String>,
    pub resources: Vec<String>,
}

pub struct Tokens<S> {
    store: S,
}

impl<S: TokenStore> Tokens<S> {
    /// `last_used_at` is updated at most this often, to spare a write per request.
    const USE_RECORD_INTERVAL: Duration = Duration::minutes(1);

    pub fn new(store: S) -> Self {
        Self { store }
    }

    pub fn catalog(&self) -> &'static [PermissionDef] {
        CATALOG
    }

    pub async fn create(
        &self,
        user_id: UserId,
        name: &str,
        policies: &[PolicyInput],
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<(ApiToken, String), Error> {
        let policies = self.policies(policies)?;
        let (token, secret) = ApiToken::issue(user_id, name, policies, expires_at, now)?;
        self.store.insert(&token).await?;
        Ok((token, secret))
    }

    /// A token for an app acting through an OAuth grant, within `policies`.
    pub async fn create_for_grant(
        &self,
        user_id: UserId,
        app_name: &str,
        policies: Vec<Policy>,
        grant_id: Uuid,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<(ApiToken, String), Error> {
        let (token, secret) = ApiToken::issue_for_grant(user_id, app_name, policies, grant_id, expires_at, now)?;
        self.store.insert(&token).await?;
        Ok((token, secret))
    }

    pub async fn revoke_for_grant(&self, grant_id: Uuid, now: DateTime<Utc>) -> anyhow::Result<()> {
        self.store.revoke_for_grant(grant_id, now).await
    }

    pub async fn grant_last_used(&self, grant_id: Uuid) -> anyhow::Result<Option<DateTime<Utc>>> {
        self.store.grant_last_used(grant_id).await
    }

    /// Checks requested policies against the catalog.
    pub fn policies(&self, policies: &[PolicyInput]) -> Result<Vec<Policy>, TokenError> {
        policies
            .iter()
            .map(|policy| Policy::new(&policy.permissions, &policy.resources))
            .collect()
    }

    /// Revokes the token a secret belongs to, whoever's it is: whoever holds a
    /// secret may give it up (RFC 7009).
    pub async fn revoke_secret(&self, secret: &str, now: DateTime<Utc>) -> anyhow::Result<()> {
        if let Some(token) = self.store.by_secret(&SecretHash::of(secret)).await? {
            self.store.revoke(token.user_id, token.id, now).await?;
        }
        Ok(())
    }

    pub async fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<Vec<ApiToken>> {
        self.store.active_for(user_id, now).await
    }

    pub async fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        self.store.revoke(user_id, id, now).await
    }

    /// The active token a secret belongs to.
    pub async fn resolve(&self, secret: &str, now: DateTime<Utc>) -> anyhow::Result<Option<ApiToken>> {
        let Some(token) = self
            .store
            .by_secret(&SecretHash::of(secret))
            .await?
            .filter(|token| token.is_active(now))
        else {
            return Ok(None);
        };
        if token.last_used_at.is_none_or(|used| now - used >= Self::USE_RECORD_INTERVAL) {
            self.store.record_use(token.id, now).await?;
        }
        Ok(Some(token))
    }
}

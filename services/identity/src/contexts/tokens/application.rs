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
        let policies = policies
            .iter()
            .map(|policy| Policy::new(&policy.permissions, &policy.resources))
            .collect::<Result<Vec<_>, TokenError>>()?;
        let (token, secret) = ApiToken::issue(user_id, name, policies, expires_at, now)?;
        self.store.insert(&token).await?;
        Ok((token, secret))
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

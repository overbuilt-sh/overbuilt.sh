use std::future::Future;

use chrono::{DateTime, Utc};
use uuid::Uuid;

pub use super::domain::Session;
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub trait SessionStore: Send + Sync + 'static {
    fn insert(&self, session: &Session) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn by_token(&self, token_hash: &SecretHash) -> impl Future<Output = anyhow::Result<Option<Session>>> + Send;
    fn save_activity(&self, session: &Session) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<Vec<Session>>> + Send;
    /// Revokes one of the user's sessions; false if there was no such active session.
    fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn revoke_all(&self, user_id: UserId, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<()>> + Send;
}

pub struct Sessions<S> {
    store: S,
}

impl<S: SessionStore> Sessions<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    /// Starts a session, returning it and the token for the cookie.
    pub async fn start(&self, user_id: UserId, user_agent: Option<&str>, now: DateTime<Utc>) -> anyhow::Result<(Session, String)> {
        let (session, token) = Session::start(user_id, user_agent, now);
        self.store.insert(&session).await?;
        Ok((session, token))
    }

    /// The active session a token belongs to, kept alive by the use.
    pub async fn resolve(&self, token: &str, now: DateTime<Utc>) -> anyhow::Result<Option<Session>> {
        let Some(mut session) = self
            .store
            .by_token(&SecretHash::of(token))
            .await?
            .filter(|session| session.is_active(now))
        else {
            return Ok(None);
        };
        if session.touch(now) {
            self.store.save_activity(&session).await?;
        }
        Ok(Some(session))
    }

    pub async fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<Vec<Session>> {
        self.store.active_for(user_id, now).await
    }

    pub async fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        self.store.revoke(user_id, id, now).await
    }

    pub async fn revoke_all(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<()> {
        self.store.revoke_all(user_id, now).await
    }
}

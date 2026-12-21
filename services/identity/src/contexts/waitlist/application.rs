use std::future::Future;

use chrono::{DateTime, Utc};

pub use super::domain::{Entry, InvalidEmail};

pub trait WaitlistStore: Send + Sync + 'static {
    /// Adds the entry unless its address is already on the list, keeping the
    /// first join time; true if it was new.
    fn add(&self, entry: &Entry) -> impl Future<Output = anyhow::Result<bool>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Invalid(#[from] InvalidEmail),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub struct Waitlist<S> {
    store: S,
}

impl<S: WaitlistStore> Waitlist<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    /// Puts an address on the list. Joining twice is fine and changes nothing.
    pub async fn join(&self, raw_email: &str, now: DateTime<Utc>) -> Result<bool, Error> {
        let entry = Entry::new(raw_email, now)?;
        let added = self.store.add(&entry).await?;
        if added {
            tracing::info!("waitlist: someone joined");
        }
        Ok(added)
    }
}

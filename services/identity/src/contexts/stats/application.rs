use std::future::Future;

pub use super::domain::{DayCount, Totals};

pub trait StatsStore: Send + Sync + 'static {
    fn totals(&self) -> impl Future<Output = anyhow::Result<Totals>> + Send;
}

pub struct Stats<S> {
    store: S,
}

impl<S: StatsStore> Stats<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    pub async fn totals(&self) -> anyhow::Result<Totals> {
        self.store.totals().await
    }
}

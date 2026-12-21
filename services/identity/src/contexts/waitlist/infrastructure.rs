use sqlx::PgPool;

use super::application::WaitlistStore;
use super::domain::Entry;

pub struct PgWaitlistStore {
    db: PgPool,
}

impl PgWaitlistStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

impl WaitlistStore for PgWaitlistStore {
    async fn add(&self, entry: &Entry) -> anyhow::Result<bool> {
        let added = sqlx::query("INSERT INTO waitlist (email, joined_at) VALUES ($1, $2) ON CONFLICT (email) DO NOTHING")
            .bind(entry.email.as_str())
            .bind(entry.joined_at)
            .execute(&self.db)
            .await?;
        Ok(added.rows_affected() == 1)
    }
}

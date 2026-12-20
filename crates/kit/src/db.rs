use std::time::Duration;

use anyhow::{Context as _, Result};
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

use crate::Config;

pub async fn connect(config: &Config) -> Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .with_context(|| format!("could not connect to {}'s database", config.service))
}

pub async fn migrate(pool: &PgPool, migrator: &Migrator) -> Result<()> {
    migrator.run(pool).await.context("migrations failed")?;
    tracing::info!(applied = migrator.iter().count(), "migrations are up to date");
    Ok(())
}

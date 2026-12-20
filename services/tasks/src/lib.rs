//! tasks: what this service does.

mod contexts;

use sqlx::migrate::Migrator;

static MIGRATOR: Migrator = sqlx::migrate!();

pub struct Tasks;

impl kit::Service for Tasks {
    const NAME: &'static str = "tasks";
    const DEFAULT_PORT: u16 = 7101;

    fn migrator() -> &'static Migrator {
        &MIGRATOR
    }

    async fn router(context: kit::Context) -> anyhow::Result<axum::Router> {
        Ok(axum::Router::new().merge(contexts::example::router(&context)))
    }
}

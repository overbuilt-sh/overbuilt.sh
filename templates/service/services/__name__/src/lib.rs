//! __name__: what this service does.

mod contexts;

use sqlx::migrate::Migrator;

static MIGRATOR: Migrator = sqlx::migrate!();

pub struct __Name__;

impl kit::Service for __Name__ {
    const NAME: &'static str = "__name__";
    const DEFAULT_PORT: u16 = __port__;

    fn migrator() -> &'static Migrator {
        &MIGRATOR
    }

    async fn router(context: kit::Context) -> anyhow::Result<axum::Router> {
        Ok(axum::Router::new().merge(contexts::example::router(&context)))
    }
}

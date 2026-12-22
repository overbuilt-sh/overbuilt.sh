//! The platform every service is built on. A service supplies its name, port,
//! migrations and routes by implementing [`Service`]; `kit` does the rest:
//! configuration, logging, the HTTP server with health checks and graceful
//! shutdown, the database pool, and the `serve`/`migrate`/`healthcheck` CLI.
//!
//! ```ignore
//! fn main() -> anyhow::Result<()> {
//!     kit::run::<tasks::Tasks>()
//! }
//! ```

pub mod auth;
pub mod config;
pub mod db;
pub mod mail;
pub mod platform;
pub mod server;
pub mod stats;
pub mod telemetry;

use std::future::Future;

use anyhow::Result;
use clap::{Parser, Subcommand};

pub use config::{Config, Environment};
pub use platform::Platform;
pub use server::Context;

/// A deployable backend. One implementation per crate in `services/`.
pub trait Service: Send + Sync + 'static {
    /// Lower-case name, the same as the crate and its `contracts/` directory. It
    /// prefixes the service's environment variables (`TASKS_DATABASE_URL`) and names
    /// its local database.
    const NAME: &'static str;

    /// Port the service listens on unless `<NAME>_PORT` says otherwise. Unique per
    /// service so several can run side by side locally.
    const DEFAULT_PORT: u16;

    /// The service's embedded migrations: `sqlx::migrate!()` over its `migrations/`.
    fn migrator() -> &'static sqlx::migrate::Migrator;

    /// Builds the service's routes, usually by merging each bounded context's router.
    /// Health checks and middleware are added by `kit`.
    fn router(context: Context) -> impl Future<Output = Result<axum::Router>> + Send;
}

#[derive(Parser)]
#[command(about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Serve HTTP (the default).
    Serve,
    /// Apply pending migrations, then exit. Run before a deploy; `serve` never migrates.
    Migrate,
    /// Exit 0 when the local server answers /healthz. For container health checks.
    Healthcheck,
}

/// Entry point for a service binary: parses the command line and runs it.
pub fn run<S: Service>() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::load(S::NAME, S::DEFAULT_PORT)?;
    if !matches!(cli.command, Some(Command::Healthcheck)) {
        telemetry::init(&config);
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async move {
            match cli.command.unwrap_or(Command::Serve) {
                Command::Serve => server::serve::<S>(config).await,
                Command::Migrate => {
                    let pool = db::connect(&config).await?;
                    db::migrate(&pool, S::migrator()).await
                }
                Command::Healthcheck => server::healthcheck(&config).await,
            }
        })
}

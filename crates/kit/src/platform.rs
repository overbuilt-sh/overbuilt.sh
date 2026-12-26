//! Several services in one process, on one port: how production runs them, at
//! `api.overbuilt.sh`. Every service's routes carry its own prefix
//! (`/identity/v1`, `/tasks/v1`), so their routers merge without colliding.
//! Each keeps its own settings (`<NAME>_*`), database and migrations.
//!
//! ```ignore
//! fn main() -> anyhow::Result<()> {
//!     kit::Platform::new("api", 7080).with::<identity::Identity>().with::<tasks::Tasks>().run()
//! }
//! ```

use std::future::Future;
use std::pin::Pin;

use anyhow::{Context as _, Result};
use axum::Router;
use clap::Parser;
use sqlx::migrate::Migrator;
use tokio::net::TcpListener;

use crate::{Cli, Command, Config, Context, Service, db, server, telemetry};

type BuildRouter = fn(Context) -> Pin<Box<dyn Future<Output = Result<Router>> + Send>>;

struct Mounted {
    name: &'static str,
    default_port: u16,
    migrator: &'static Migrator,
    router: BuildRouter,
}

pub struct Platform {
    name: &'static str,
    default_port: u16,
    services: Vec<Mounted>,
}

impl Platform {
    /// `name` prefixes the platform's own settings (`API_PORT`, `API_CORS_ORIGINS`).
    pub fn new(name: &'static str, default_port: u16) -> Self {
        Self {
            name,
            default_port,
            services: Vec::new(),
        }
    }

    #[must_use]
    pub fn with<S: Service>(mut self) -> Self {
        self.services.push(Mounted {
            name: S::NAME,
            default_port: S::DEFAULT_PORT,
            migrator: S::migrator(),
            router: |context| Box::pin(S::router(context)),
        });
        self
    }

    /// Parses the command line and runs it: `serve` (the default), `migrate`
    /// (every service's migrations) or `healthcheck`.
    pub fn run(self) -> Result<()> {
        let cli = Cli::parse();
        let config = Config::load_server(self.name, self.default_port)?;
        if !matches!(cli.command, Some(Command::Healthcheck)) {
            telemetry::init(&config);
        }
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?
            .block_on(async move {
                match cli.command.unwrap_or(Command::Serve) {
                    Command::Serve => self.serve(config).await,
                    Command::Migrate => self.migrate().await,
                    Command::Healthcheck => server::healthcheck(&config).await,
                }
            })
    }

    async fn migrate(&self) -> Result<()> {
        for service in &self.services {
            let config = Config::load(service.name, service.default_port)?;
            let pool = db::connect(&config).await?;
            db::migrate(&pool, service.migrator)
                .await
                .with_context(|| format!("migrating {}", service.name))?;
        }
        Ok(())
    }

    async fn serve(&self, config: Config) -> Result<()> {
        let listener = TcpListener::bind(config.addr)
            .await
            .with_context(|| format!("could not listen on {}", config.addr))?;
        // Services reach each other over HTTP, here at the platform's own address.
        let own_url = format!("http://127.0.0.1:{}", listener.local_addr()?.port());
        let (router, databases) = self.build(&own_url).await?;
        let app = server::with_middleware(router.merge(server::health(databases)), &config);
        server::serve_router(listener, app, self.name, &config).await
    }

    async fn build(&self, own_url: &str) -> Result<(Router, Vec<sqlx::PgPool>)> {
        let mut router = Router::new();
        let mut databases = Vec::new();
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|error| anyhow::anyhow!("no randomness: {error}"))?;
        let key: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
        for service in &self.services {
            let mut config = Config::load(service.name, service.default_port)?;
            config.addr = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
            if config.setting("PLATFORM_URL").is_none() {
                config = config.with_setting("PLATFORM_URL", own_url);
            }
            if config.setting(crate::auth::PLATFORM_KEY).is_none() {
                config = config.with_setting(crate::auth::PLATFORM_KEY, key.clone());
            }
            let db = db::connect(&config).await?;
            databases.push(db.clone());
            let routes = (service.router)(Context { config, db })
                .await
                .with_context(|| format!("building {}", service.name))?;
            router = router.merge(routes);
        }
        Ok((router, databases))
    }
}

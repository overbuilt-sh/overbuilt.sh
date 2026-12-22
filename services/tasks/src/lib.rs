//! tasks: a multi-user task app. Projects (with a private inbox each), tasks
//! with subtasks, tags, links, due dates, reminders and snoozing, shared
//! projects by invitation, comments, an activity log, notifications, a home view
//! of what needs attention, and an MCP server so AI assistants can use it too.
//!
//! People sign in with identity; this service asks identity who a request is
//! from (see `kit::auth`) and enforces token policies per project.

// The MCP tool list is one large json! literal.
#![recursion_limit = "256"]

mod contexts;
mod http;
mod kernel;

use std::sync::Arc;
use std::time::Duration;

use anyhow::bail;
use kit::Environment;
use sqlx::migrate::Migrator;

use contexts::comments::application::Comments;
use contexts::comments::infrastructure::PgComments;
use contexts::feed::application::Feed;
use contexts::feed::infrastructure::PgFeed;
use contexts::home::application::Home;
use contexts::people::application::People;
use contexts::people::infrastructure::PgPeople;
use contexts::projects::application::Projects;
use contexts::projects::infrastructure::PgProjects;
use contexts::stats::application::Stats;
use contexts::stats::infrastructure::PgStatsStore;
use contexts::tasks::infrastructure::PgTasks;
use contexts::uploads::application::{ObjectStore, Uploads};
use contexts::uploads::infrastructure::{LocalStore, PgUploads, R2Store, Unconfigured};

static MIGRATOR: Migrator = sqlx::migrate!();

pub struct Tasks;

/// The composition root: each context's use cases wired to their adapters.
pub(crate) struct App {
    pub auth: kit::auth::Authenticator,
    pub people: Arc<People>,
    pub projects: Arc<Projects>,
    pub tasks: Arc<contexts::tasks::application::Tasks>,
    pub comments: Arc<Comments>,
    pub home: Arc<Home>,
    pub uploads: Arc<Uploads>,
    pub stats: Stats<PgStatsStore>,
    pub stats_key: kit::stats::StatsKey,
}

impl kit::Service for Tasks {
    const NAME: &'static str = "tasks";
    const DEFAULT_PORT: u16 = 7101;

    fn migrator() -> &'static Migrator {
        &MIGRATOR
    }

    async fn router(context: kit::Context) -> anyhow::Result<axum::Router> {
        let config = &context.config;
        let local = config.environment == Environment::Local;

        // The tasks web app, for links in emails.
        let app_url = match config.setting("APP_URL") {
            Some(url) => url,
            None if local => "http://localhost:5174".into(),
            None => bail!("TASKS_APP_URL is required"),
        };
        let mail_config = match config.setting("MAIL_FROM") {
            Some(_) => config.clone(),
            None => config.clone().with_setting("MAIL_FROM", "Overbuilt Tasks <tasks@overbuilt.sh>"),
        };
        let mailer = kit::mail::Mailer::from_config(&mail_config)?;

        let db = &context.db;
        let people = Arc::new(People::new(Arc::new(PgPeople::new(db.clone()))));
        let feed = Arc::new(Feed::new(Arc::new(PgFeed::new(db.clone()))));
        let projects = Arc::new(Projects::new(
            Arc::new(PgProjects::new(db.clone())),
            people.clone(),
            feed.clone(),
            mailer.clone(),
            app_url.clone(),
        ));
        let tasks = Arc::new(contexts::tasks::application::Tasks::new(
            Arc::new(PgTasks::new(db.clone())),
            projects.clone(),
            people.clone(),
            feed.clone(),
        ));
        let comments = Arc::new(Comments::new(
            Arc::new(PgComments::new(db.clone())),
            tasks.clone(),
            projects.clone(),
            feed.clone(),
        ));
        let home = Arc::new(Home::new(
            tasks.clone(),
            projects.clone(),
            people.clone(),
            feed.clone(),
            mailer,
            app_url.clone(),
        ));

        // Files added to tasks: a private R2 bucket when it's configured, else
        // (locally) a directory. Either way the api serves them, checking access.
        let objects: Arc<dyn ObjectStore> = match config.setting("R2_ACCESS_KEY_ID") {
            Some(access_key_id) => {
                let secret = config.setting("R2_SECRET_ACCESS_KEY").unwrap_or_default();
                let Some(endpoint) = config.setting("R2_ENDPOINT") else {
                    bail!("R2_ENDPOINT (https://<account>.r2.cloudflarestorage.com) is required with R2_ACCESS_KEY_ID")
                };
                let bucket = config.setting("R2_BUCKET").unwrap_or_else(|| "overbuilt-uploads".into());
                Arc::new(R2Store::new(&endpoint, &bucket, &access_key_id, &secret)?)
            }
            None if local => Arc::new(LocalStore {
                dir: config
                    .setting("UPLOADS_DIR")
                    .map_or_else(|| std::env::temp_dir().join("overbuilt-uploads"), Into::into),
            }),
            // Everything else works without uploads, so a missing key shouldn't stop the api.
            None => {
                tracing::warn!("R2_ACCESS_KEY_ID isn't set: uploads will fail");
                Arc::new(Unconfigured)
            }
        };
        let api_url = match config.setting("API_URL") {
            Some(url) => url,
            None if local => format!("http://localhost:{}", Self::DEFAULT_PORT),
            None => bail!("API_URL (where clients reach the API, e.g. https://api.overbuilt.sh) is required"),
        };
        let millis = |name: &str| config.setting(name).and_then(|ms| ms.parse().ok()).map(Duration::from_millis);
        let mut uploads = Uploads::new(objects, Arc::new(PgUploads::new(db.clone())), tasks.clone(), &api_url);
        if let Some(keep) = millis("UPLOAD_KEEP_UNUSED_MS") {
            uploads = uploads.keeping_unused_for(keep);
        }
        let uploads = Arc::new(uploads);
        // Files nobody uses any more (removed from notes, on deleted tasks) go
        // after a day; checked hourly.
        let sweep_every = millis("UPLOAD_SWEEP_INTERVAL_MS").unwrap_or(Duration::from_secs(60 * 60));
        tokio::spawn(uploads.clone().run_sweeps(sweep_every));

        let interval = config
            .setting("REMINDER_INTERVAL_MS")
            .and_then(|ms| ms.parse().ok())
            .map_or(Home::REMINDER_INTERVAL, Duration::from_millis);
        tokio::spawn(home.clone().run_reminders(interval));

        let app = Arc::new(App {
            auth: kit::auth::Authenticator::from_config(config)?,
            people,
            projects,
            tasks,
            comments,
            home,
            uploads,
            stats: Stats::new(PgStatsStore::new(db.clone())),
            stats_key: kit::stats::StatsKey::from_config(config)?,
        });
        Ok(axum::Router::new()
            .merge(contexts::projects::router(app.clone()))
            .merge(contexts::tasks::router(app.clone()))
            .merge(contexts::comments::router(app.clone()))
            .merge(contexts::home::router(app.clone()))
            .merge(contexts::uploads::router(app.clone()))
            .merge(contexts::stats::router(app.clone()))
            .merge(contexts::mcp::router(app, config)?))
    }
}

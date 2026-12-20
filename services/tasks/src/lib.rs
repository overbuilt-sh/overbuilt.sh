//! tasks: a multi-user task app. Projects (with a private inbox each), tasks
//! with subtasks, tags, links, due dates, reminders and snoozing, shared
//! projects by invitation, comments, an activity log, notifications, a home view
//! of what needs attention, and an MCP server so AI assistants can use it too.
//!
//! People sign in with identity; this service asks identity who a request is
//! from (see `kit::auth`) and enforces token policies per project.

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
use contexts::tasks::infrastructure::PgTasks;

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
        });
        Ok(axum::Router::new()
            .merge(contexts::projects::router(app.clone()))
            .merge(contexts::tasks::router(app.clone()))
            .merge(contexts::comments::router(app.clone()))
            .merge(contexts::home::router(app.clone()))
            .merge(contexts::mcp::router(app, config)?))
    }
}

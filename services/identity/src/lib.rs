//! identity: accounts shared by every Overbuilt app. Sign-up and sign-in (email
//! and password, or an emailed code or link), sessions, scoped API tokens, and
//! OAuth 2.1 for apps such as MCP clients, and the introspection endpoint other
//! services authenticate requests with. Also the early-access waitlist.

mod auth;
mod contexts;
mod kernel;

use std::sync::Arc;

use anyhow::bail;
use kit::Environment;
use sqlx::migrate::Migrator;

use contexts::accounts::application::Accounts;
use contexts::accounts::infrastructure::{Argon2Hasher, KitMailer, PgAccountStore};
use contexts::oauth::application::OAuth;
use contexts::oauth::infrastructure::PgOAuthStore;
use contexts::sessions::application::Sessions;
use contexts::sessions::infrastructure::PgSessionStore;
use contexts::stats::application::Stats;
use contexts::stats::infrastructure::PgStatsStore;
use contexts::tokens::application::Tokens;
use contexts::tokens::infrastructure::PgTokenStore;
use contexts::waitlist::application::Waitlist;
use contexts::waitlist::infrastructure::PgWaitlistStore;

static MIGRATOR: Migrator = sqlx::migrate!();

pub struct Identity;

/// The composition root: each context's use cases wired to their adapters,
/// shared by the interfaces.
pub(crate) struct App {
    pub accounts: Accounts<PgAccountStore, Argon2Hasher, KitMailer>,
    pub sessions: Sessions<PgSessionStore>,
    pub tokens: Arc<Tokens<PgTokenStore>>,
    pub oauth: OAuth<PgOAuthStore, PgTokenStore>,
    pub waitlist: Waitlist<PgWaitlistStore>,
    pub stats: Stats<PgStatsStore>,
    pub stats_key: kit::stats::StatsKey,
    pub settings: Settings,
}

pub(crate) struct Settings {
    /// `Domain` for the session cookie, e.g. `.overbuilt.sh` to share it across
    /// apps. Unset, the cookie belongs to the host that set it.
    pub cookie_domain: Option<String>,
    pub secure_cookies: bool,
}

impl kit::Service for Identity {
    const NAME: &'static str = "identity";
    const DEFAULT_PORT: u16 = 7100;

    fn migrator() -> &'static Migrator {
        &MIGRATOR
    }

    async fn router(context: kit::Context) -> anyhow::Result<axum::Router> {
        let config = &context.config;
        let local = config.environment == Environment::Local;

        // Where emailed links point: the accounts web app.
        let public_url = match config.setting("PUBLIC_URL") {
            Some(url) => url,
            None if local => "http://localhost:5173".into(),
            None => bail!("IDENTITY_PUBLIC_URL is required"),
        };
        let mail_config = match config.setting("MAIL_FROM") {
            Some(_) => config.clone(),
            None => config.clone().with_setting("MAIL_FROM", "Overbuilt <accounts@overbuilt.sh>"),
        };
        let mailer = KitMailer(kit::mail::Mailer::from_config(&mail_config)?);
        // The OAuth issuer: where apps reach the API, e.g. https://api.overbuilt.sh.
        let issuer = match config.setting("API_URL") {
            Some(url) => url,
            None if local => format!("http://localhost:{}", config.addr.port()),
            None => bail!("API_URL (where clients reach the API, e.g. https://api.overbuilt.sh) is required"),
        };
        let tokens = Arc::new(Tokens::new(PgTokenStore::new(context.db.clone())));

        let app = Arc::new(App {
            oauth: OAuth::new(PgOAuthStore::new(context.db.clone()), tokens.clone(), &issuer, &public_url),
            accounts: Accounts::new(PgAccountStore::new(context.db.clone()), Argon2Hasher, mailer, public_url),
            sessions: Sessions::new(PgSessionStore::new(context.db.clone())),
            waitlist: Waitlist::new(PgWaitlistStore::new(context.db.clone())),
            stats: Stats::new(PgStatsStore::new(context.db.clone())),
            stats_key: kit::stats::StatsKey::from_config(config)?,
            tokens,
            settings: Settings {
                cookie_domain: config.setting("COOKIE_DOMAIN"),
                secure_cookies: !local,
            },
        });

        Ok(axum::Router::new()
            .merge(contexts::accounts::router(app.clone()))
            .merge(contexts::sessions::router(app.clone()))
            .merge(contexts::tokens::router(app.clone()))
            .merge(contexts::oauth::router(app.clone()))
            .merge(contexts::waitlist::router(app.clone()))
            .merge(contexts::stats::router(app.clone()))
            .merge(auth::router(app)))
    }
}

//! identity: accounts shared by every Overbuilt app. Sign-up and sign-in (email
//! and password, or an emailed code or link), sessions, scoped API tokens, and
//! OAuth 2.1 for apps such as MCP clients, and the introspection endpoint other
//! services authenticate requests with. Also plans and who has them, and the
//! early-access waitlist.

mod auth;
mod contexts;
mod kernel;

use std::sync::Arc;

use anyhow::bail;
use kit::Environment;
use sqlx::migrate::Migrator;

use contexts::accounts::application::Accounts;
use contexts::accounts::infrastructure::{Argon2Hasher, KitMailer, PgAccountStore};
use contexts::billing::application::Billing;
use contexts::billing::infrastructure::{PgBilling, Whop};
use contexts::oauth::application::OAuth;
use contexts::oauth::infrastructure::PgOAuthStore;
use contexts::sessions::application::Sessions;
use contexts::sessions::infrastructure::PgSessionStore;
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
    pub billing: Billing<PgBilling, Arc<Whop>>,
    pub whop: Arc<Whop>,
    pub settings: Settings,
}

pub(crate) struct Settings {
    /// `Domain` for the session cookie, e.g. `.overbuilt.sh` to share it across
    /// apps. Unset, the cookie belongs to the host that set it.
    pub cookie_domain: Option<String>,
    pub secure_cookies: bool,
    /// What the platform's other services show to ask about people's plans.
    pub platform_key: Option<String>,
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

        let whop = Arc::new(Whop::from_config(config)?);
        let app = Arc::new(App {
            billing: Billing::new(PgBilling::new(context.db.clone()), whop.clone(), &public_url),
            whop,
            oauth: OAuth::new(PgOAuthStore::new(context.db.clone()), tokens.clone(), &issuer, &public_url),
            accounts: Accounts::new(PgAccountStore::new(context.db.clone()), Argon2Hasher, mailer, public_url),
            sessions: Sessions::new(PgSessionStore::new(context.db.clone())),
            waitlist: Waitlist::new(PgWaitlistStore::new(context.db.clone())),
            tokens,
            settings: Settings {
                cookie_domain: config.setting("COOKIE_DOMAIN"),
                secure_cookies: !local,
                platform_key: config.setting(kit::auth::PLATFORM_KEY),
            },
        });

        let sweeping = app.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Billing::<PgBilling, Arc<Whop>>::SWEEP_INTERVAL);
            loop {
                interval.tick().await;
                if let Err(error) = sweeping.billing.sweep(chrono::Utc::now()).await {
                    tracing::error!(%error, "checking memberships failed");
                }
            }
        });

        Ok(axum::Router::new()
            .merge(contexts::accounts::router(app.clone()))
            .merge(contexts::sessions::router(app.clone()))
            .merge(contexts::tokens::router(app.clone()))
            .merge(contexts::oauth::router(app.clone()))
            .merge(contexts::waitlist::router(app.clone()))
            .merge(contexts::billing::router(app.clone()))
            .merge(auth::router(app)))
    }
}

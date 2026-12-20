//! identity: accounts shared by every Overbuilt app. Sign-up and sign-in (email
//! and password, or an emailed code or link), sessions, scoped API tokens, and
//! the introspection endpoint other services authenticate requests with.

mod auth;
mod contexts;
mod kernel;

use std::sync::Arc;

use anyhow::bail;
use kit::Environment;
use sqlx::migrate::Migrator;

use contexts::accounts::application::Accounts;
use contexts::accounts::infrastructure::{AnyMailer, Argon2Hasher, PgAccountStore, ResendMailer};
use contexts::sessions::application::Sessions;
use contexts::sessions::infrastructure::PgSessionStore;
use contexts::tokens::application::Tokens;
use contexts::tokens::infrastructure::PgTokenStore;

static MIGRATOR: Migrator = sqlx::migrate!();

pub struct Identity;

/// The composition root: each context's use cases wired to their adapters,
/// shared by the interfaces.
pub(crate) struct App {
    pub accounts: Accounts<PgAccountStore, Argon2Hasher, AnyMailer>,
    pub sessions: Sessions<PgSessionStore>,
    pub tokens: Tokens<PgTokenStore>,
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
        let mailer = match config.setting("RESEND_API_KEY") {
            Some(key) => {
                let from = config
                    .setting("MAIL_FROM")
                    .unwrap_or_else(|| "Overbuilt <accounts@overbuilt.sh>".into());
                AnyMailer::Resend(Arc::new(ResendMailer::new(key, from)?))
            }
            None if local => AnyMailer::Console,
            None => bail!("IDENTITY_RESEND_API_KEY is required outside local development"),
        };

        let app = Arc::new(App {
            accounts: Accounts::new(PgAccountStore::new(context.db.clone()), Argon2Hasher, mailer, public_url),
            sessions: Sessions::new(PgSessionStore::new(context.db.clone())),
            tokens: Tokens::new(PgTokenStore::new(context.db.clone())),
            settings: Settings {
                cookie_domain: config.setting("COOKIE_DOMAIN"),
                secure_cookies: !local,
            },
        });

        Ok(axum::Router::new()
            .merge(contexts::accounts::router(app.clone()))
            .merge(contexts::sessions::router(app.clone()))
            .merge(contexts::tokens::router(app.clone()))
            .merge(auth::router(app)))
    }
}

/// For tests: the email the local console mailer has "sent".
#[doc(hidden)]
pub mod testing {
    pub use crate::contexts::accounts::infrastructure::{SentMail, sent_to};
}

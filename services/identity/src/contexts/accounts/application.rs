//! Account use cases. Storage, password hashing and email go through the ports
//! below; `infrastructure` implements them.

use std::future::Future;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::domain::{Challenge, ChallengeSecrets, DisplayName, NewPassword, PasswordHash, Purpose};
// Part of this context's public API: what its use cases return and fail with.
pub use super::domain::{AccountError, User};
use crate::kernel::secret::SecretHash;
use crate::kernel::{Email, UserId};

pub trait AccountStore: Send + Sync + 'static {
    fn user(&self, id: UserId) -> impl Future<Output = anyhow::Result<Option<User>>> + Send;
    fn user_by_email(&self, email: &Email) -> impl Future<Output = anyhow::Result<Option<User>>> + Send;
    /// Inserts a new user; false when the email is already taken.
    fn insert_user(&self, user: &User) -> impl Future<Output = anyhow::Result<bool>> + Send;
    fn save_user(&self, user: &User, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn insert_challenge(&self, challenge: &Challenge) -> impl Future<Output = anyhow::Result<()>> + Send;
    fn challenge_by_token(&self, token_hash: &SecretHash) -> impl Future<Output = anyhow::Result<Option<Challenge>>> + Send;
    fn latest_challenge(&self, email: &Email, purpose: Purpose) -> impl Future<Output = anyhow::Result<Option<Challenge>>> + Send;
    fn record_failed_attempt(&self, id: Uuid) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// Marks a challenge used; false if something else used it first.
    fn consume_challenge(&self, id: Uuid, now: DateTime<Utc>) -> impl Future<Output = anyhow::Result<bool>> + Send;
}

pub trait PasswordHasher: Send + Sync + 'static {
    fn hash(&self, password: &NewPassword) -> impl Future<Output = anyhow::Result<PasswordHash>> + Send;
    /// False for a wrong password. With no hash (unknown email, email-only
    /// account) it still does the work of a check, so timing doesn't tell.
    fn verify(&self, password: &str, hash: Option<&PasswordHash>) -> impl Future<Output = bool> + Send;
}

pub struct Mail {
    pub to: Email,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

impl Mail {
    fn new(to: Email, subject: impl Into<String>, template: kit::mail::Template) -> Self {
        let message = template.message(to.as_str(), subject);
        Self {
            to,
            subject: message.subject,
            text: message.text,
            html: message.html,
        }
    }
}

pub trait Mailer: Send + Sync + 'static {
    fn send(&self, mail: Mail) -> impl Future<Output = anyhow::Result<()>> + Send;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Accounts<S, H, M> {
    store: S,
    hasher: H,
    mailer: M,
    /// Where emailed links point: the accounts web app.
    public_url: String,
}

impl<S: AccountStore, H: PasswordHasher, M: Mailer> Accounts<S, H, M> {
    pub fn new(store: S, hasher: H, mailer: M, public_url: String) -> Self {
        Self {
            store,
            hasher,
            mailer,
            public_url: public_url.trim_end_matches('/').to_owned(),
        }
    }

    pub async fn user(&self, id: UserId) -> Result<Option<User>> {
        Ok(self.store.user(id).await?)
    }

    pub async fn user_by_email(&self, email: &str) -> Result<Option<User>> {
        match Email::parse(email) {
            Ok(email) => Ok(self.store.user_by_email(&email).await?),
            Err(_) => Ok(None),
        }
    }

    pub async fn sign_up(&self, email: &str, password: &str, display_name: &str, now: DateTime<Utc>) -> Result<User> {
        let email = Email::parse(email).map_err(|error| AccountError::Invalid(error.to_string()))?;
        let display_name = DisplayName::parse(display_name)?;
        let password = NewPassword::parse(password)?;
        if self.store.user_by_email(&email).await?.is_some() {
            return Err(AccountError::EmailTaken.into());
        }
        let user = User::register(email, display_name, Some(self.hasher.hash(&password).await?), now);
        if !self.store.insert_user(&user).await? {
            return Err(AccountError::EmailTaken.into());
        }
        self.send_verification(&user, now).await?;
        Ok(user)
    }

    pub async fn sign_in_with_password(&self, email: &str, password: &str) -> Result<User> {
        let user = match Email::parse(email) {
            Ok(email) => self.store.user_by_email(&email).await?,
            Err(_) => None,
        };
        // Exactly one check either way (an unknown email or an email-only account
        // checks against nothing), so timing doesn't reveal whether an account exists.
        let verified = self
            .hasher
            .verify(password, user.as_ref().and_then(|user| user.password_hash.as_ref()))
            .await;
        match user {
            Some(user) if verified => Ok(user),
            _ => Err(AccountError::InvalidCredentials.into()),
        }
    }

    /// Emails a sign-in code and link, unless one went out in the last minute.
    pub async fn request_sign_in_code(&self, email: &str, now: DateTime<Utc>) -> Result<()> {
        let email = Email::parse(email).map_err(|error| AccountError::Invalid(error.to_string()))?;
        if self.throttled(&email, Purpose::SignIn, now).await? {
            return Ok(());
        }
        let user = self.store.user_by_email(&email).await?;
        let (challenge, secrets) = Challenge::issue(Purpose::SignIn, email.clone(), user.map(|user| user.id), now);
        self.store.insert_challenge(&challenge).await?;
        let ChallengeSecrets { token, code } = secrets;
        let code = code.unwrap_or_default();
        let link = format!("{}/sign-in/verify?token={token}", self.public_url);
        self.mailer
            .send(Mail::new(
                email,
                format!("Your Overbuilt sign-in code: {code}"),
                kit::mail::Template::new("Your sign-in code")
                    .text("Enter this code to sign in to Overbuilt:")
                    .code(&code)
                    .text("Or sign in straight from this email:")
                    .button("Sign in to Overbuilt", &link)
                    .note("The code and link work once and expire in 15 minutes. If you didn't ask to sign in, you can ignore this email."),
            ))
            .await?;
        Ok(())
    }

    /// Signs in with the emailed code. An address with no account gets one.
    pub async fn sign_in_with_code(&self, email: &str, code: &str, now: DateTime<Utc>) -> Result<User> {
        let email = Email::parse(email).map_err(|_| AccountError::InvalidProof)?;
        let challenge = self
            .store
            .latest_challenge(&email, Purpose::SignIn)
            .await?
            .filter(|challenge| challenge.is_open(now));
        let Some(challenge) = challenge else {
            return Err(AccountError::InvalidProof.into());
        };
        if !challenge.code_matches(code) {
            self.store.record_failed_attempt(challenge.id).await?;
            return Err(AccountError::InvalidProof.into());
        }
        self.redeem(&challenge, now).await?;
        self.find_or_create_verified(challenge.email, now).await
    }

    /// Signs in with the emailed link. An address with no account gets one.
    pub async fn sign_in_with_link(&self, token: &str, now: DateTime<Utc>) -> Result<User> {
        let challenge = self.open_challenge(token, Purpose::SignIn, now).await?;
        self.redeem(&challenge, now).await?;
        self.find_or_create_verified(challenge.email, now).await
    }

    pub async fn verify_email(&self, token: &str, now: DateTime<Utc>) -> Result<User> {
        let challenge = self.open_challenge(token, Purpose::VerifyEmail, now).await?;
        let user_id = challenge.user_id.ok_or(AccountError::InvalidProof)?;
        let mut user = self.store.user(user_id).await?.ok_or(AccountError::InvalidProof)?;
        // A link sent to an address the account no longer has proves nothing.
        if user.email != challenge.email {
            return Err(AccountError::InvalidProof.into());
        }
        self.redeem(&challenge, now).await?;
        user.verify_email(now);
        self.store.save_user(&user, now).await?;
        Ok(user)
    }

    pub async fn resend_verification(&self, user_id: UserId, now: DateTime<Utc>) -> Result<()> {
        let user = self.store.user(user_id).await?.ok_or(AccountError::NotFound)?;
        if user.email_verified() || self.throttled(&user.email, Purpose::VerifyEmail, now).await? {
            return Ok(());
        }
        self.send_verification(&user, now).await
    }

    /// Emails a reset link if the address has an account; says nothing either way.
    pub async fn request_password_reset(&self, email: &str, now: DateTime<Utc>) -> Result<()> {
        let Ok(email) = Email::parse(email) else {
            return Ok(());
        };
        let Some(user) = self.store.user_by_email(&email).await? else {
            return Ok(());
        };
        if self.throttled(&email, Purpose::ResetPassword, now).await? {
            return Ok(());
        }
        let (challenge, secrets) = Challenge::issue(Purpose::ResetPassword, email.clone(), Some(user.id), now);
        self.store.insert_challenge(&challenge).await?;
        let link = format!("{}/reset-password?token={}", self.public_url, secrets.token);
        self.mailer
            .send(Mail::new(
                email,
                "Reset your Overbuilt password",
                kit::mail::Template::new("Reset your password")
                    .text("Someone asked to reset the password for your Overbuilt account. If it was you, choose a new one:")
                    .button("Choose a new password", &link)
                    .note("The link works once and expires in an hour. If you didn't ask for this, ignore this email; your password hasn't changed."),
            ))
            .await?;
        Ok(())
    }

    /// Sets a new password from a reset link. The caller signs out every session.
    pub async fn reset_password(&self, token: &str, password: &str, now: DateTime<Utc>) -> Result<User> {
        let password = NewPassword::parse(password)?;
        let challenge = self.open_challenge(token, Purpose::ResetPassword, now).await?;
        let user_id = challenge.user_id.ok_or(AccountError::InvalidProof)?;
        let mut user = self.store.user(user_id).await?.ok_or(AccountError::InvalidProof)?;
        self.redeem(&challenge, now).await?;
        user.password_hash = Some(self.hasher.hash(&password).await?);
        // The link reached the inbox, which proves the address.
        user.verify_email(now);
        self.store.save_user(&user, now).await?;
        Ok(user)
    }

    pub async fn update_display_name(&self, user_id: UserId, display_name: &str, now: DateTime<Utc>) -> Result<User> {
        let mut user = self.store.user(user_id).await?.ok_or(AccountError::NotFound)?;
        user.display_name = DisplayName::parse(display_name)?;
        self.store.save_user(&user, now).await?;
        Ok(user)
    }

    async fn send_verification(&self, user: &User, now: DateTime<Utc>) -> Result<()> {
        let (challenge, secrets) = Challenge::issue(Purpose::VerifyEmail, user.email.clone(), Some(user.id), now);
        self.store.insert_challenge(&challenge).await?;
        let link = format!("{}/verify-email?token={}", self.public_url, secrets.token);
        self.mailer
            .send(Mail::new(
                user.email.clone(),
                "Confirm your email for Overbuilt",
                kit::mail::Template::new("Confirm your email")
                    .text(format!(
                        "Hi {}, confirm {} to finish setting up your Overbuilt account.",
                        user.display_name.as_str(),
                        user.email
                    ))
                    .button("Confirm email", &link)
                    .note("The link expires in 3 days. If you didn't create an account, you can ignore this email."),
            ))
            .await?;
        Ok(())
    }

    async fn throttled(&self, email: &Email, purpose: Purpose, now: DateTime<Utc>) -> Result<bool> {
        Ok(self
            .store
            .latest_challenge(email, purpose)
            .await?
            .is_some_and(|challenge| challenge.throttles_resend(now)))
    }

    async fn open_challenge(&self, token: &str, purpose: Purpose, now: DateTime<Utc>) -> Result<Challenge> {
        self.store
            .challenge_by_token(&SecretHash::of(token))
            .await?
            .filter(|challenge| challenge.purpose == purpose && challenge.is_open(now))
            .ok_or_else(|| AccountError::InvalidProof.into())
    }

    async fn redeem(&self, challenge: &Challenge, now: DateTime<Utc>) -> Result<()> {
        if self.store.consume_challenge(challenge.id, now).await? {
            Ok(())
        } else {
            Err(AccountError::InvalidProof.into())
        }
    }

    async fn find_or_create_verified(&self, email: Email, now: DateTime<Utc>) -> Result<User> {
        if let Some(mut user) = self.store.user_by_email(&email).await? {
            if !user.email_verified() {
                user.verify_email(now);
                self.store.save_user(&user, now).await?;
            }
            return Ok(user);
        }
        let mut user = User::register(email.clone(), DisplayName::from_email(&email), None, now);
        user.verify_email(now);
        if self.store.insert_user(&user).await? {
            return Ok(user);
        }
        // Someone created the account in between: use theirs.
        self.store.user_by_email(&email).await?.ok_or_else(|| AccountError::NotFound.into())
    }
}

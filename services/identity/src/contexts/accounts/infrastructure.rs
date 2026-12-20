//! Adapters for the accounts ports: Postgres, argon2id, and email through Resend
//! or, locally, the console.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::Context as _;
use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash as Phc;
use argon2::password_hash::{PasswordHasher as _, PasswordVerifier as _};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::application::{AccountStore, Mail, Mailer, PasswordHasher};
use super::domain::{Challenge, DisplayName, NewPassword, PasswordHash, Purpose, User};
use crate::kernel::secret::SecretHash;
use crate::kernel::{Email, UserId};

pub struct PgAccountStore {
    db: PgPool,
}

impl PgAccountStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    display_name: String,
    password_hash: Option<String>,
    email_verified_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl UserRow {
    fn into_user(self) -> anyhow::Result<User> {
        Ok(User {
            id: UserId::from_uuid(self.id),
            email: Email::parse(&self.email).context("stored email is invalid")?,
            display_name: DisplayName::parse(&self.display_name).context("stored display name is invalid")?,
            password_hash: self.password_hash.map(PasswordHash),
            email_verified_at: self.email_verified_at,
            created_at: self.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct ChallengeRow {
    id: Uuid,
    purpose: String,
    email: String,
    user_id: Option<Uuid>,
    token_hash: Vec<u8>,
    code_hash: Option<Vec<u8>>,
    attempts: i32,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl ChallengeRow {
    fn into_challenge(self) -> anyhow::Result<Challenge> {
        Ok(Challenge {
            id: self.id,
            purpose: Purpose::parse(&self.purpose).context("stored challenge purpose is unknown")?,
            email: Email::parse(&self.email).context("stored email is invalid")?,
            user_id: self.user_id.map(UserId::from_uuid),
            token_hash: SecretHash::from_bytes(self.token_hash),
            code_hash: self.code_hash.map(SecretHash::from_bytes),
            attempts: self.attempts,
            expires_at: self.expires_at,
            consumed_at: self.consumed_at,
            created_at: self.created_at,
        })
    }
}

const USER_COLUMNS: &str = "SELECT id, email, display_name, password_hash, email_verified_at, created_at FROM users";
const CHALLENGE_COLUMNS: &str =
    "SELECT id, purpose, email, user_id, token_hash, code_hash, attempts, expires_at, consumed_at, created_at FROM email_challenges";

impl AccountStore for PgAccountStore {
    async fn user(&self, id: UserId) -> anyhow::Result<Option<User>> {
        let row: Option<UserRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{USER_COLUMNS} WHERE id = $1")))
            .bind(id.as_uuid())
            .fetch_optional(&self.db)
            .await?;
        row.map(UserRow::into_user).transpose()
    }

    async fn user_by_email(&self, email: &Email) -> anyhow::Result<Option<User>> {
        let row: Option<UserRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{USER_COLUMNS} WHERE email = $1")))
            .bind(email.as_str())
            .fetch_optional(&self.db)
            .await?;
        row.map(UserRow::into_user).transpose()
    }

    async fn insert_user(&self, user: &User) -> anyhow::Result<bool> {
        let inserted = sqlx::query(
            "INSERT INTO users (id, email, display_name, password_hash, email_verified_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $6) ON CONFLICT (email) DO NOTHING",
        )
        .bind(user.id.as_uuid())
        .bind(user.email.as_str())
        .bind(user.display_name.as_str())
        .bind(user.password_hash.as_ref().map(|hash| hash.0.as_str()))
        .bind(user.email_verified_at)
        .bind(user.created_at)
        .execute(&self.db)
        .await?;
        Ok(inserted.rows_affected() == 1)
    }

    async fn save_user(&self, user: &User, now: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query("UPDATE users SET display_name = $2, password_hash = $3, email_verified_at = $4, updated_at = $5 WHERE id = $1")
            .bind(user.id.as_uuid())
            .bind(user.display_name.as_str())
            .bind(user.password_hash.as_ref().map(|hash| hash.0.as_str()))
            .bind(user.email_verified_at)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn insert_challenge(&self, challenge: &Challenge) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO email_challenges (id, purpose, email, user_id, token_hash, code_hash, attempts, expires_at, consumed_at, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(challenge.id)
        .bind(challenge.purpose.as_str())
        .bind(challenge.email.as_str())
        .bind(challenge.user_id.map(UserId::as_uuid))
        .bind(challenge.token_hash.as_bytes())
        .bind(challenge.code_hash.as_ref().map(SecretHash::as_bytes))
        .bind(challenge.attempts)
        .bind(challenge.expires_at)
        .bind(challenge.consumed_at)
        .bind(challenge.created_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn challenge_by_token(&self, token_hash: &SecretHash) -> anyhow::Result<Option<Challenge>> {
        let row: Option<ChallengeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{CHALLENGE_COLUMNS} WHERE token_hash = $1")))
            .bind(token_hash.as_bytes())
            .fetch_optional(&self.db)
            .await?;
        row.map(ChallengeRow::into_challenge).transpose()
    }

    async fn latest_challenge(&self, email: &Email, purpose: Purpose) -> anyhow::Result<Option<Challenge>> {
        let row: Option<ChallengeRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{CHALLENGE_COLUMNS} WHERE email = $1 AND purpose = $2 ORDER BY created_at DESC LIMIT 1"
        )))
        .bind(email.as_str())
        .bind(purpose.as_str())
        .fetch_optional(&self.db)
        .await?;
        row.map(ChallengeRow::into_challenge).transpose()
    }

    async fn record_failed_attempt(&self, id: Uuid) -> anyhow::Result<()> {
        sqlx::query("UPDATE email_challenges SET attempts = attempts + 1 WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn consume_challenge(&self, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        let consumed = sqlx::query("UPDATE email_challenges SET consumed_at = $2 WHERE id = $1 AND consumed_at IS NULL")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(consumed.rows_affected() == 1)
    }
}

/// argon2id with the crate's defaults (19 MiB, 2 passes), off the async threads.
#[derive(Clone, Default)]
pub struct Argon2Hasher;

impl PasswordHasher for Argon2Hasher {
    async fn hash(&self, password: &NewPassword) -> anyhow::Result<PasswordHash> {
        let password = password.as_str().to_owned();
        tokio::task::spawn_blocking(move || {
            let hash = Argon2::default()
                .hash_password(password.as_bytes())
                .map_err(|error| anyhow::anyhow!("hashing failed: {error}"))?;
            Ok(PasswordHash(hash.to_string()))
        })
        .await?
    }

    async fn verify(&self, password: &str, hash: Option<&PasswordHash>) -> bool {
        let password = password.to_owned();
        let (hash, real) = match hash {
            Some(hash) => (hash.0.clone(), true),
            None => (dummy_hash().to_owned(), false),
        };
        tokio::task::spawn_blocking(move || {
            let matches = Phc::new(&hash).is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok());
            matches && real
        })
        .await
        .unwrap_or(false)
    }
}

/// A hash of a random password, checked when there is no real one.
fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| {
        let password = crate::kernel::secret::token("");
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .unwrap_or_default()
    })
}

/// Sends mail through Resend in production; locally, logs it and keeps it in
/// memory so tests can read the codes and links.
#[derive(Clone)]
pub enum AnyMailer {
    Resend(Arc<ResendMailer>),
    Console,
}

impl Mailer for AnyMailer {
    async fn send(&self, mail: Mail) -> anyhow::Result<()> {
        match self {
            Self::Resend(resend) => resend.send(mail).await,
            Self::Console => {
                tracing::info!(to = %mail.to, subject = %mail.subject, "email (not sent: no Resend key)\n{}", mail.text);
                outbox().lock().expect("outbox lock").push(SentMail {
                    to: mail.to.to_string(),
                    subject: mail.subject,
                    text: mail.text,
                });
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SentMail {
    pub to: String,
    pub subject: String,
    pub text: String,
}

fn outbox() -> &'static Mutex<Vec<SentMail>> {
    static OUTBOX: OnceLock<Mutex<Vec<SentMail>>> = OnceLock::new();
    OUTBOX.get_or_init(Mutex::default)
}

/// Mail the console mailer has "sent" to an address, oldest first.
pub fn sent_to(address: &str) -> Vec<SentMail> {
    let address = address.trim().to_lowercase();
    outbox()
        .lock()
        .expect("outbox lock")
        .iter()
        .filter(|mail| mail.to == address)
        .cloned()
        .collect()
}

pub struct ResendMailer {
    client: reqwest::Client,
    api_key: String,
    from: String,
}

impl ResendMailer {
    pub fn new(api_key: String, from: String) -> anyhow::Result<Self> {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build()?;
        Ok(Self { client, api_key, from })
    }

    async fn send(&self, mail: Mail) -> anyhow::Result<()> {
        let response = self
            .client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&serde_json::json!({ "from": self.from, "to": [mail.to.as_str()], "subject": mail.subject, "text": mail.text }))
            .send()
            .await
            .context("Resend is unreachable")?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Resend refused the email ({status}): {body}");
        }
        Ok(())
    }
}

//! Users, and the emailed proofs (challenges) that verify an address, sign in
//! without a password, or reset one.

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::kernel::secret::{self, SecretHash};
use crate::kernel::{Email, UserId};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountError {
    #[error("{0}")]
    Invalid(String),
    #[error("an account with that email already exists")]
    EmailTaken,
    #[error("the email or password is incorrect")]
    InvalidCredentials,
    #[error("that code or link is wrong, expired or already used")]
    InvalidProof,
    #[error("no such account")]
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    pub const MAX_CHARS: usize = 80;

    pub fn parse(raw: &str) -> Result<Self, AccountError> {
        let name = raw.trim();
        match name.chars().count() {
            0 => Err(AccountError::Invalid("a display name can't be blank".into())),
            n if n > Self::MAX_CHARS => Err(AccountError::Invalid(format!(
                "a display name is at most {} characters",
                Self::MAX_CHARS
            ))),
            _ => Ok(Self(name.to_owned())),
        }
    }

    /// The name a new email-only account starts with: the address's local part.
    pub fn from_email(email: &Email) -> Self {
        Self::parse(email.local_part()).unwrap_or_else(|_| Self("New user".into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A password someone is setting, checked against the policy. Existing passwords
/// are never held in the domain, only their hashes.
pub struct NewPassword(String);

impl NewPassword {
    pub const MIN_CHARS: usize = 10;
    pub const MAX_CHARS: usize = 128;

    pub fn parse(raw: &str) -> Result<Self, AccountError> {
        let length = raw.chars().count();
        if length < Self::MIN_CHARS {
            return Err(AccountError::Invalid(format!(
                "a password needs at least {} characters",
                Self::MIN_CHARS
            )));
        }
        if length > Self::MAX_CHARS {
            return Err(AccountError::Invalid(format!(
                "a password is at most {} characters",
                Self::MAX_CHARS
            )));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An argon2id hash in PHC format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordHash(pub String);

#[derive(Debug, Clone)]
pub struct User {
    pub id: UserId,
    pub email: Email,
    pub display_name: DisplayName,
    pub password_hash: Option<PasswordHash>,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl User {
    pub fn register(email: Email, display_name: DisplayName, password_hash: Option<PasswordHash>, now: DateTime<Utc>) -> Self {
        Self {
            id: UserId::generate(),
            email,
            display_name,
            password_hash,
            email_verified_at: None,
            created_at: now,
        }
    }

    pub fn email_verified(&self) -> bool {
        self.email_verified_at.is_some()
    }

    /// Marks the address verified; verifying twice keeps the first time.
    pub fn verify_email(&mut self, now: DateTime<Utc>) {
        self.email_verified_at.get_or_insert(now);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    VerifyEmail,
    SignIn,
    ResetPassword,
}

impl Purpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifyEmail => "verify_email",
            Self::SignIn => "sign_in",
            Self::ResetPassword => "reset_password",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        [Self::VerifyEmail, Self::SignIn, Self::ResetPassword]
            .into_iter()
            .find(|purpose| purpose.as_str() == raw)
    }

    fn lifetime(self) -> Duration {
        match self {
            Self::VerifyEmail => Duration::days(3),
            Self::SignIn => Duration::minutes(15),
            Self::ResetPassword => Duration::hours(1),
        }
    }
}

/// The secrets a new challenge sends. Only their hashes are kept.
pub struct ChallengeSecrets {
    pub token: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Challenge {
    pub id: Uuid,
    pub purpose: Purpose,
    pub email: Email,
    pub user_id: Option<UserId>,
    pub token_hash: SecretHash,
    pub code_hash: Option<SecretHash>,
    pub attempts: i32,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Challenge {
    /// Wrong codes allowed before a sign-in code stops working: six digits are a
    /// million guesses, so a handful keeps guessing hopeless.
    pub const MAX_ATTEMPTS: i32 = 5;

    /// How long to wait before emailing the same address the same thing again.
    pub const RESEND_AFTER: Duration = Duration::seconds(60);

    /// A challenge with a link token, and for sign-in a six-digit code as well.
    pub fn issue(purpose: Purpose, email: Email, user_id: Option<UserId>, now: DateTime<Utc>) -> (Self, ChallengeSecrets) {
        let token = secret::token(secret::LINK_PREFIX);
        let code = (purpose == Purpose::SignIn).then(secret::code);
        let challenge = Self {
            id: Uuid::now_v7(),
            purpose,
            email,
            user_id,
            token_hash: SecretHash::of(&token),
            code_hash: code.as_deref().map(SecretHash::of),
            attempts: 0,
            expires_at: now + purpose.lifetime(),
            consumed_at: None,
            created_at: now,
        };
        (challenge, ChallengeSecrets { token, code })
    }

    pub fn is_open(&self, now: DateTime<Utc>) -> bool {
        self.consumed_at.is_none() && now < self.expires_at && self.attempts < Self::MAX_ATTEMPTS
    }

    /// Whether a new email would come too soon after this one.
    pub fn throttles_resend(&self, now: DateTime<Utc>) -> bool {
        self.is_open(now) && now - self.created_at < Self::RESEND_AFTER
    }

    pub fn code_matches(&self, code: &str) -> bool {
        self.code_hash.as_ref().is_some_and(|hash| hash.matches(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn email() -> Email {
        Email::parse("ada@example.com").unwrap()
    }

    #[test]
    fn passwords_follow_the_policy() {
        assert!(NewPassword::parse("short").is_err());
        assert!(NewPassword::parse(&"x".repeat(129)).is_err());
        assert!(NewPassword::parse("correct horse").is_ok());
    }

    #[test]
    fn display_names_are_trimmed_and_bounded() {
        assert_eq!(DisplayName::parse("  Ada ").unwrap().as_str(), "Ada");
        assert!(DisplayName::parse(" ").is_err());
        assert_eq!(DisplayName::from_email(&email()).as_str(), "ada");
    }

    #[test]
    fn verifying_keeps_the_first_time() {
        let now = Utc::now();
        let mut user = User::register(email(), DisplayName::from_email(&email()), None, now);
        user.verify_email(now);
        user.verify_email(now + Duration::days(1));
        assert_eq!(user.email_verified_at, Some(now));
    }

    #[test]
    fn only_sign_in_challenges_have_codes() {
        let now = Utc::now();
        let (sign_in, secrets) = Challenge::issue(Purpose::SignIn, email(), None, now);
        assert!(sign_in.code_matches(secrets.code.as_deref().unwrap()));
        assert!(!sign_in.code_matches("000000") || secrets.code.as_deref() == Some("000000"));
        let (reset, secrets) = Challenge::issue(Purpose::ResetPassword, email(), None, now);
        assert!(secrets.code.is_none() && reset.code_hash.is_none());
        assert!(reset.token_hash.matches(&secrets.token));
    }

    #[test]
    fn a_challenge_closes_when_used_expired_or_guessed_at() {
        let now = Utc::now();
        let (mut challenge, _) = Challenge::issue(Purpose::SignIn, email(), None, now);
        assert!(challenge.is_open(now) && challenge.throttles_resend(now + Duration::seconds(30)));
        assert!(!challenge.throttles_resend(now + Duration::seconds(61)));
        assert!(!challenge.is_open(now + Duration::minutes(16)));
        challenge.attempts = Challenge::MAX_ATTEMPTS;
        assert!(!challenge.is_open(now));
        challenge.attempts = 0;
        challenge.consumed_at = Some(now);
        assert!(!challenge.is_open(now));
    }
}

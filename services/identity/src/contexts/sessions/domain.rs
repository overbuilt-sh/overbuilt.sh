//! A signed-in browser or device. The token is the `ob_session` cookie; only its
//! hash is kept.

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::kernel::UserId;
use crate::kernel::secret::{self, SecretHash};

#[derive(Debug, Clone)]
pub struct Session {
    pub id: Uuid,
    pub user_id: UserId,
    pub token_hash: SecretHash,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

impl Session {
    /// Sessions slide: each use (at most hourly) pushes expiry this far out.
    pub const LIFETIME: Duration = Duration::days(30);
    const TOUCH_AFTER: Duration = Duration::hours(1);
    const USER_AGENT_MAX_CHARS: usize = 300;

    /// A new session and the token to hand to the browser.
    pub fn start(user_id: UserId, user_agent: Option<&str>, now: DateTime<Utc>) -> (Self, String) {
        let token = secret::token(secret::SESSION_PREFIX);
        let session = Self {
            id: Uuid::now_v7(),
            user_id,
            token_hash: SecretHash::of(&token),
            user_agent: user_agent.map(|agent| agent.chars().take(Self::USER_AGENT_MAX_CHARS).collect()),
            created_at: now,
            last_seen_at: now,
            expires_at: now + Self::LIFETIME,
            revoked_at: None,
        };
        (session, token)
    }

    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && now < self.expires_at
    }

    /// Records use, returning whether anything changed worth saving.
    pub fn touch(&mut self, now: DateTime<Utc>) -> bool {
        if now - self.last_seen_at < Self::TOUCH_AFTER {
            return false;
        }
        self.last_seen_at = now;
        self.expires_at = now + Self::LIFETIME;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_slide_but_not_on_every_request() {
        let now = Utc::now();
        let (mut session, token) = Session::start(UserId::generate(), Some("Firefox"), now);
        assert!(token.starts_with("obs_") && session.token_hash.matches(&token));
        assert!(!session.touch(now + Duration::minutes(5)));
        assert!(session.touch(now + Duration::hours(2)));
        assert_eq!(session.expires_at, now + Duration::hours(2) + Session::LIFETIME);
    }

    #[test]
    fn a_session_ends_when_revoked_or_expired() {
        let now = Utc::now();
        let (mut session, _) = Session::start(UserId::generate(), None, now);
        assert!(session.is_active(now));
        assert!(!session.is_active(now + Session::LIFETIME));
        session.revoked_at = Some(now);
        assert!(!session.is_active(now));
    }

    #[test]
    fn long_user_agents_are_cut() {
        let (session, _) = Session::start(UserId::generate(), Some(&"x".repeat(1000)), Utc::now());
        assert_eq!(session.user_agent.unwrap().len(), 300);
    }
}

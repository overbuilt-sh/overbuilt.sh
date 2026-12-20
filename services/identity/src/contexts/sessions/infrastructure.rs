use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::application::SessionStore;
use super::domain::Session;
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub struct PgSessionStore {
    db: PgPool,
}

impl PgSessionStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    user_id: Uuid,
    token_hash: Vec<u8>,
    user_agent: Option<String>,
    created_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    revoked_at: Option<DateTime<Utc>>,
}

impl From<SessionRow> for Session {
    fn from(row: SessionRow) -> Self {
        Self {
            id: row.id,
            user_id: UserId::from_uuid(row.user_id),
            token_hash: SecretHash::from_bytes(row.token_hash),
            user_agent: row.user_agent,
            created_at: row.created_at,
            last_seen_at: row.last_seen_at,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
        }
    }
}

const COLUMNS: &str = "SELECT id, user_id, token_hash, user_agent, created_at, last_seen_at, expires_at, revoked_at FROM sessions";

impl SessionStore for PgSessionStore {
    async fn insert(&self, session: &Session) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO sessions (id, user_id, token_hash, user_agent, created_at, last_seen_at, expires_at, revoked_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(session.id)
        .bind(session.user_id.as_uuid())
        .bind(session.token_hash.as_bytes())
        .bind(session.user_agent.as_deref())
        .bind(session.created_at)
        .bind(session.last_seen_at)
        .bind(session.expires_at)
        .bind(session.revoked_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn by_token(&self, token_hash: &SecretHash) -> anyhow::Result<Option<Session>> {
        let row: Option<SessionRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{COLUMNS} WHERE token_hash = $1")))
            .bind(token_hash.as_bytes())
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(Session::from))
    }

    async fn save_activity(&self, session: &Session) -> anyhow::Result<()> {
        sqlx::query("UPDATE sessions SET last_seen_at = $2, expires_at = $3 WHERE id = $1")
            .bind(session.id)
            .bind(session.last_seen_at)
            .bind(session.expires_at)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<Vec<Session>> {
        let rows: Vec<SessionRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{COLUMNS} WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > $2 ORDER BY last_seen_at DESC"
        )))
        .bind(user_id.as_uuid())
        .bind(now)
        .fetch_all(&self.db)
        .await?;
        Ok(rows.into_iter().map(Session::from).collect())
    }

    async fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        let revoked = sqlx::query("UPDATE sessions SET revoked_at = $3 WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL")
            .bind(id)
            .bind(user_id.as_uuid())
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(revoked.rows_affected() == 1)
    }

    async fn revoke_all(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query("UPDATE sessions SET revoked_at = $2 WHERE user_id = $1 AND revoked_at IS NULL")
            .bind(user_id.as_uuid())
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

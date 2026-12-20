use anyhow::Context as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::application::TokenStore;
use super::domain::{ApiToken, Policy};
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub struct PgTokenStore {
    db: PgPool,
}

impl PgTokenStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

/// How a policy is stored in the `policies` jsonb column.
#[derive(Serialize, Deserialize)]
struct StoredPolicy {
    permissions: Vec<String>,
    resources: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: Uuid,
    user_id: Uuid,
    name: String,
    prefix: String,
    token_hash: Vec<u8>,
    policies: Json<Vec<StoredPolicy>>,
    created_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
    last_used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    grant_id: Option<Uuid>,
}

impl TokenRow {
    fn into_token(self) -> anyhow::Result<ApiToken> {
        let policies = self
            .policies
            .0
            .iter()
            .map(|policy| Policy::new(&policy.permissions, &policy.resources))
            .collect::<Result<Vec<_>, _>>()
            .context("a stored token policy no longer validates")?;
        Ok(ApiToken {
            id: self.id,
            user_id: UserId::from_uuid(self.user_id),
            name: self.name,
            prefix: self.prefix,
            token_hash: SecretHash::from_bytes(self.token_hash),
            policies,
            created_at: self.created_at,
            expires_at: self.expires_at,
            last_used_at: self.last_used_at,
            revoked_at: self.revoked_at,
            grant_id: self.grant_id,
        })
    }
}

const COLUMNS: &str =
    "SELECT id, user_id, name, prefix, token_hash, policies, created_at, expires_at, last_used_at, revoked_at, grant_id FROM api_tokens";

impl TokenStore for PgTokenStore {
    async fn insert(&self, token: &ApiToken) -> anyhow::Result<()> {
        let policies: Vec<StoredPolicy> = token
            .policies
            .iter()
            .map(|policy| StoredPolicy {
                permissions: policy.permissions.clone(),
                resources: policy.resources.to_strings(),
            })
            .collect();
        sqlx::query(
            "INSERT INTO api_tokens (id, user_id, name, prefix, token_hash, policies, created_at, expires_at, last_used_at, revoked_at, grant_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(token.id)
        .bind(token.user_id.as_uuid())
        .bind(&token.name)
        .bind(&token.prefix)
        .bind(token.token_hash.as_bytes())
        .bind(Json(policies))
        .bind(token.created_at)
        .bind(token.expires_at)
        .bind(token.last_used_at)
        .bind(token.revoked_at)
        .bind(token.grant_id)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn active_for(&self, user_id: UserId, now: DateTime<Utc>) -> anyhow::Result<Vec<ApiToken>> {
        let rows: Vec<TokenRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{COLUMNS} WHERE user_id = $1 AND grant_id IS NULL AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at > $2) ORDER BY created_at DESC"
        )))
        .bind(user_id.as_uuid())
        .bind(now)
        .fetch_all(&self.db)
        .await?;
        rows.into_iter().map(TokenRow::into_token).collect()
    }

    async fn by_secret(&self, token_hash: &SecretHash) -> anyhow::Result<Option<ApiToken>> {
        let row: Option<TokenRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{COLUMNS} WHERE token_hash = $1")))
            .bind(token_hash.as_bytes())
            .fetch_optional(&self.db)
            .await?;
        row.map(TokenRow::into_token).transpose()
    }

    async fn revoke(&self, user_id: UserId, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        let revoked = sqlx::query("UPDATE api_tokens SET revoked_at = $3 WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL")
            .bind(id)
            .bind(user_id.as_uuid())
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(revoked.rows_affected() == 1)
    }

    async fn record_use(&self, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query("UPDATE api_tokens SET last_used_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn revoke_for_grant(&self, grant_id: Uuid, now: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query("UPDATE api_tokens SET revoked_at = $2 WHERE grant_id = $1 AND revoked_at IS NULL")
            .bind(grant_id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn grant_last_used(&self, grant_id: Uuid) -> anyhow::Result<Option<DateTime<Utc>>> {
        let (last,): (Option<DateTime<Utc>>,) = sqlx::query_as("SELECT max(last_used_at) FROM api_tokens WHERE grant_id = $1")
            .bind(grant_id)
            .fetch_one(&self.db)
            .await?;
        Ok(last)
    }
}

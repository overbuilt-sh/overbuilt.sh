use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::application::{AuthorizationRequest, Client, Grant, OAuthStore, RefreshToken};
use super::domain::Scope;
use crate::kernel::UserId;
use crate::kernel::secret::SecretHash;

pub struct PgOAuthStore {
    db: PgPool,
}

impl PgOAuthStore {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

/// How a grant's scopes are stored, like an API token's policies.
#[derive(Serialize, Deserialize)]
struct StoredScope {
    permissions: Vec<String>,
    resources: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct ClientRow {
    id: Uuid,
    name: String,
    redirect_uris: Vec<String>,
    client_uri: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<ClientRow> for Client {
    fn from(row: ClientRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            redirect_uris: row.redirect_uris,
            client_uri: row.client_uri,
            created_at: row.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct RequestRow {
    id: String,
    client_id: Uuid,
    redirect_uri: String,
    code_challenge: String,
    state: Option<String>,
    requested_permissions: Vec<String>,
    resource: Option<String>,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    user_id: Option<Uuid>,
    grant_id: Option<Uuid>,
    code_hash: Option<Vec<u8>>,
    answered_at: Option<DateTime<Utc>>,
    consumed_at: Option<DateTime<Utc>>,
}

impl From<RequestRow> for AuthorizationRequest {
    fn from(row: RequestRow) -> Self {
        Self {
            id: row.id,
            client_id: row.client_id,
            redirect_uri: row.redirect_uri,
            code_challenge: row.code_challenge,
            state: row.state,
            requested_permissions: row.requested_permissions,
            resource: row.resource,
            created_at: row.created_at,
            expires_at: row.expires_at,
            user_id: row.user_id.map(UserId::from_uuid),
            grant_id: row.grant_id,
            code_hash: row.code_hash.map(SecretHash::from_bytes),
            answered_at: row.answered_at,
            consumed_at: row.consumed_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct GrantRow {
    id: Uuid,
    user_id: Uuid,
    client_id: Uuid,
    policies: Json<Vec<StoredScope>>,
    created_at: DateTime<Utc>,
    revoked_at: Option<DateTime<Utc>>,
}

impl From<GrantRow> for Grant {
    fn from(row: GrantRow) -> Self {
        Self {
            id: row.id,
            user_id: UserId::from_uuid(row.user_id),
            client_id: row.client_id,
            scopes: row
                .policies
                .0
                .into_iter()
                .map(|scope| Scope {
                    permissions: scope.permissions,
                    resources: scope.resources,
                })
                .collect(),
            created_at: row.created_at,
            revoked_at: row.revoked_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct RefreshRow {
    id: Uuid,
    grant_id: Uuid,
    token_hash: Vec<u8>,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
}

impl From<RefreshRow> for RefreshToken {
    fn from(row: RefreshRow) -> Self {
        Self {
            id: row.id,
            grant_id: row.grant_id,
            token_hash: SecretHash::from_bytes(row.token_hash),
            created_at: row.created_at,
            expires_at: row.expires_at,
            used_at: row.used_at,
        }
    }
}

const CLIENT_COLUMNS: &str = "SELECT id, name, redirect_uris, client_uri, created_at FROM oauth_clients";
const REQUEST_COLUMNS: &str = "SELECT id, client_id, redirect_uri, code_challenge, state, requested_permissions, resource, created_at, \
     expires_at, user_id, grant_id, code_hash, answered_at, consumed_at FROM oauth_requests";
const GRANT_COLUMNS: &str = "SELECT id, user_id, client_id, policies, created_at, revoked_at FROM oauth_grants";
const REFRESH_COLUMNS: &str = "SELECT id, grant_id, token_hash, created_at, expires_at, used_at FROM oauth_refresh_tokens";

impl OAuthStore for PgOAuthStore {
    async fn insert_client(&self, client: &Client) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO oauth_clients (id, name, redirect_uris, client_uri, created_at) VALUES ($1, $2, $3, $4, $5)")
            .bind(client.id)
            .bind(&client.name)
            .bind(&client.redirect_uris)
            .bind(&client.client_uri)
            .bind(client.created_at)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn client(&self, id: Uuid) -> anyhow::Result<Option<Client>> {
        let row: Option<ClientRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{CLIENT_COLUMNS} WHERE id = $1")))
            .bind(id)
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(Client::from))
    }

    async fn insert_request(&self, request: &AuthorizationRequest) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO oauth_requests (id, client_id, redirect_uri, code_challenge, state, requested_permissions, resource, created_at, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&request.id)
        .bind(request.client_id)
        .bind(&request.redirect_uri)
        .bind(&request.code_challenge)
        .bind(&request.state)
        .bind(&request.requested_permissions)
        .bind(&request.resource)
        .bind(request.created_at)
        .bind(request.expires_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn request(&self, id: &str) -> anyhow::Result<Option<AuthorizationRequest>> {
        let row: Option<RequestRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{REQUEST_COLUMNS} WHERE id = $1")))
            .bind(id)
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(AuthorizationRequest::from))
    }

    async fn request_by_code(&self, code_hash: &SecretHash) -> anyhow::Result<Option<AuthorizationRequest>> {
        let row: Option<RequestRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{REQUEST_COLUMNS} WHERE code_hash = $1")))
            .bind(code_hash.as_bytes())
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(AuthorizationRequest::from))
    }

    async fn save_request(&self, request: &AuthorizationRequest) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE oauth_requests SET expires_at = $2, user_id = $3, grant_id = $4, code_hash = $5, answered_at = $6, consumed_at = $7
             WHERE id = $1",
        )
        .bind(&request.id)
        .bind(request.expires_at)
        .bind(request.user_id.map(UserId::as_uuid))
        .bind(request.grant_id)
        .bind(request.code_hash.as_ref().map(SecretHash::as_bytes))
        .bind(request.answered_at)
        .bind(request.consumed_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn insert_grant(&self, grant: &Grant) -> anyhow::Result<()> {
        let scopes: Vec<StoredScope> = grant
            .scopes
            .iter()
            .map(|scope| StoredScope {
                permissions: scope.permissions.clone(),
                resources: scope.resources.clone(),
            })
            .collect();
        sqlx::query("INSERT INTO oauth_grants (id, user_id, client_id, policies, created_at, revoked_at) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(grant.id)
            .bind(grant.user_id.as_uuid())
            .bind(grant.client_id)
            .bind(Json(scopes))
            .bind(grant.created_at)
            .bind(grant.revoked_at)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    async fn grant(&self, id: Uuid) -> anyhow::Result<Option<Grant>> {
        let row: Option<GrantRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{GRANT_COLUMNS} WHERE id = $1")))
            .bind(id)
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(Grant::from))
    }

    async fn active_grants(&self, user_id: UserId) -> anyhow::Result<Vec<(Grant, Client)>> {
        let rows: Vec<GrantRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{GRANT_COLUMNS} WHERE user_id = $1 AND revoked_at IS NULL ORDER BY created_at DESC"
        )))
        .bind(user_id.as_uuid())
        .fetch_all(&self.db)
        .await?;
        let mut grants = Vec::with_capacity(rows.len());
        for row in rows {
            let grant = Grant::from(row);
            if let Some(client) = self.client(grant.client_id).await? {
                grants.push((grant, client));
            }
        }
        Ok(grants)
    }

    async fn revoke_grants_for_client(&self, user_id: UserId, client_id: Uuid, now: DateTime<Utc>) -> anyhow::Result<Vec<Uuid>> {
        let ids: Vec<(Uuid,)> = sqlx::query_as(
            "UPDATE oauth_grants SET revoked_at = $3 WHERE user_id = $1 AND client_id = $2 AND revoked_at IS NULL RETURNING id",
        )
        .bind(user_id.as_uuid())
        .bind(client_id)
        .bind(now)
        .fetch_all(&self.db)
        .await?;
        Ok(ids.into_iter().map(|(id,)| id).collect())
    }

    async fn revoke_grant(&self, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        let revoked = sqlx::query("UPDATE oauth_grants SET revoked_at = $2 WHERE id = $1 AND revoked_at IS NULL")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(revoked.rows_affected() == 1)
    }

    async fn insert_refresh(&self, token: &RefreshToken) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO oauth_refresh_tokens (id, grant_id, token_hash, created_at, expires_at, used_at) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(token.id)
        .bind(token.grant_id)
        .bind(token.token_hash.as_bytes())
        .bind(token.created_at)
        .bind(token.expires_at)
        .bind(token.used_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn refresh_by_hash(&self, hash: &SecretHash) -> anyhow::Result<Option<RefreshToken>> {
        let row: Option<RefreshRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{REFRESH_COLUMNS} WHERE token_hash = $1")))
            .bind(hash.as_bytes())
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(RefreshToken::from))
    }

    async fn use_refresh(&self, id: Uuid, now: DateTime<Utc>) -> anyhow::Result<bool> {
        let used = sqlx::query("UPDATE oauth_refresh_tokens SET used_at = $2 WHERE id = $1 AND used_at IS NULL")
            .bind(id)
            .bind(now)
            .execute(&self.db)
            .await?;
        Ok(used.rows_affected() == 1)
    }
}

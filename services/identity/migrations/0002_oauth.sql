-- oauth: apps (such as MCP clients) that act for a user with their consent.

-- Registered by the apps themselves (RFC 7591). All are public clients, proving
-- themselves with PKCE instead of a secret.
CREATE TABLE oauth_clients (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    redirect_uris text[] NOT NULL,
    client_uri text,
    created_at timestamptz NOT NULL
);

-- A user's consent: an app may act for them within these policies.
CREATE TABLE oauth_grants (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id uuid NOT NULL REFERENCES oauth_clients (id) ON DELETE CASCADE,
    policies jsonb NOT NULL,
    created_at timestamptz NOT NULL,
    revoked_at timestamptz
);
CREATE INDEX oauth_grants_active_by_user ON oauth_grants (user_id) WHERE revoked_at IS NULL;

-- An authorization in progress: asked for, then approved or denied on the
-- consent page, then exchanged for tokens once.
CREATE TABLE oauth_requests (
    id text PRIMARY KEY,                    -- random; it's in the consent page's URL
    client_id uuid NOT NULL REFERENCES oauth_clients (id) ON DELETE CASCADE,
    redirect_uri text NOT NULL,
    code_challenge text NOT NULL,           -- PKCE S256
    state text,
    requested_permissions text[] NOT NULL,
    resource text,
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    user_id uuid REFERENCES users (id) ON DELETE CASCADE,
    grant_id uuid REFERENCES oauth_grants (id) ON DELETE CASCADE,
    code_hash bytea UNIQUE,
    answered_at timestamptz,
    consumed_at timestamptz
);

-- Refresh tokens rotate: each works once and is replaced. Using one twice
-- means it leaked, and revokes the grant.
CREATE TABLE oauth_refresh_tokens (
    id uuid PRIMARY KEY,
    grant_id uuid NOT NULL REFERENCES oauth_grants (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    used_at timestamptz
);

-- An app's access tokens are API tokens tied to its grant.
ALTER TABLE api_tokens ADD COLUMN grant_id uuid REFERENCES oauth_grants (id) ON DELETE CASCADE;
CREATE INDEX api_tokens_by_grant ON api_tokens (grant_id) WHERE grant_id IS NOT NULL;

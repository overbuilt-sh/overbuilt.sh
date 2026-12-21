-- workspaces: a named group of projects in the sidebar. Its members can see
-- and work in every project inside it.
CREATE TABLE workspaces (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    owner_id uuid NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE TABLE workspace_members (
    workspace_id uuid NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    user_id uuid NOT NULL,
    role text NOT NULL CHECK (role IN ('owner', 'member')),
    joined_at timestamptz NOT NULL,
    PRIMARY KEY (workspace_id, user_id)
);
CREATE INDEX workspace_members_by_user ON workspace_members (user_id);

CREATE TABLE workspace_invitations (
    id uuid PRIMARY KEY,
    workspace_id uuid NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    email text NOT NULL,                 -- normalized: trimmed, lower-case
    invited_by uuid NOT NULL,
    created_at timestamptz NOT NULL,
    UNIQUE (workspace_id, email)
);
CREATE INDEX workspace_invitations_by_email ON workspace_invitations (email);

-- Deleting a workspace keeps its projects; they move back to the top level.
ALTER TABLE projects ADD COLUMN workspace_id uuid REFERENCES workspaces (id) ON DELETE SET NULL;
CREATE INDEX projects_by_workspace ON projects (workspace_id) WHERE workspace_id IS NOT NULL;

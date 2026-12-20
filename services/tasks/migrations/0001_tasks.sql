-- people: who's who, as identity last described them.
CREATE TABLE people (
    id uuid PRIMARY KEY,
    email text NOT NULL,
    display_name text NOT NULL,
    updated_at timestamptz NOT NULL
);
CREATE INDEX people_email ON people (email);

-- projects
CREATE TABLE projects (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    description text NOT NULL DEFAULT '',
    color text NOT NULL,
    owner_id uuid NOT NULL,
    inbox_of uuid UNIQUE,                -- set for a person's private inbox
    archived_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE TABLE memberships (
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    user_id uuid NOT NULL,
    role text NOT NULL CHECK (role IN ('owner', 'member')),
    joined_at timestamptz NOT NULL,
    PRIMARY KEY (project_id, user_id)
);
CREATE INDEX memberships_by_user ON memberships (user_id);

CREATE TABLE invitations (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    email text NOT NULL,                 -- normalized: trimmed, lower-case
    invited_by uuid NOT NULL,
    created_at timestamptz NOT NULL,
    UNIQUE (project_id, email)
);
CREATE INDEX invitations_by_email ON invitations (email);

-- tasks
CREATE TABLE tasks (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    parent_id uuid REFERENCES tasks (id) ON DELETE CASCADE,
    title text NOT NULL,
    notes text NOT NULL DEFAULT '',
    status text NOT NULL CHECK (status IN ('todo', 'in_progress', 'waiting', 'done', 'cancelled')),
    priority text NOT NULL CHECK (priority IN ('none', 'low', 'medium', 'high', 'urgent')),
    due_date date,
    tags text[] NOT NULL DEFAULT '{}',
    links jsonb NOT NULL DEFAULT '[]',
    assignee_id uuid,
    assigned_by uuid,
    assigned_at timestamptz,
    created_by uuid NOT NULL,
    reminder_at timestamptz,
    reminded_at timestamptz,             -- when the current reminder went out
    snoozed_until timestamptz,
    completed_at timestamptz,
    position double precision NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
CREATE INDEX tasks_by_project ON tasks (project_id, parent_id, position);
CREATE INDEX tasks_by_assignee ON tasks (assignee_id) WHERE assignee_id IS NOT NULL;
CREATE INDEX tasks_by_creator ON tasks (created_by);
CREATE INDEX tasks_reminders_due ON tasks (reminder_at) WHERE reminder_at IS NOT NULL AND reminded_at IS NULL;
CREATE INDEX tasks_tags ON tasks USING gin (tags);

-- comments
CREATE TABLE comments (
    id uuid PRIMARY KEY,
    task_id uuid NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    author_id uuid NOT NULL,
    body text NOT NULL,
    created_at timestamptz NOT NULL,
    edited_at timestamptz
);
CREATE INDEX comments_by_task ON comments (task_id, created_at);

-- feed: the activity log (kept when a task is deleted) and notifications.
CREATE TABLE activity (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    task_id uuid,
    actor_id uuid NOT NULL,
    kind text NOT NULL,
    summary text NOT NULL,
    created_at timestamptz NOT NULL
);
CREATE INDEX activity_by_project ON activity (project_id, created_at DESC);
CREATE INDEX activity_by_task ON activity (task_id, created_at DESC) WHERE task_id IS NOT NULL;

CREATE TABLE notifications (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL,
    kind text NOT NULL,
    title text NOT NULL,
    body text NOT NULL,
    task_id uuid,
    project_id uuid,
    actor_id uuid,
    created_at timestamptz NOT NULL,
    read_at timestamptz
);
CREATE INDEX notifications_by_user ON notifications (user_id, created_at DESC);

-- uploads: files added to a task's notes and comments. The files are in a
-- private bucket under `key`; the api serves one only to people who can see
-- its task.
CREATE TABLE uploads (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL,
    task_id uuid NOT NULL,
    key text NOT NULL UNIQUE,
    name text NOT NULL,
    content_type text NOT NULL,
    bytes bigint NOT NULL,
    created_at timestamptz NOT NULL
);
CREATE INDEX uploads_by_task ON uploads (task_id);
CREATE INDEX uploads_by_owner ON uploads (owner_id, created_at);

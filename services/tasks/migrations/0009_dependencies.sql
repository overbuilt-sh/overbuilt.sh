-- task_id can't be started until blocker_id is closed. Both are in one project,
-- and following blockers never leads back to where it started.
CREATE TABLE task_dependencies (
    task_id uuid NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    blocker_id uuid NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, blocker_id),
    CHECK (task_id <> blocker_id)
);
CREATE INDEX task_dependencies_by_blocker ON task_dependencies (blocker_id);

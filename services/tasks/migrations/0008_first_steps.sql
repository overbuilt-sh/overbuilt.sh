-- How far someone is in getting started. Each step is filled in when it really
-- happens; closed_at is when they were done with the list, or skipped it.
CREATE TABLE first_steps (
    user_id uuid PRIMARY KEY,
    app text,                 -- the first app they connected
    connected_at timestamptz,
    added_at timestamptz,     -- an app added a task for them
    claimed_at timestamptz,   -- an app started on a task
    claimed_task uuid,        -- which one
    closed_at timestamptz
);

-- People whose apps already work on tasks don't need the list.
INSERT INTO first_steps (user_id, closed_at)
SELECT DISTINCT actor_id, now() FROM activity WHERE kind = 'task.claimed';

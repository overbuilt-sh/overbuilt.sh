-- Who completed or cancelled a task, beside when (completed_at).
ALTER TABLE tasks ADD COLUMN completed_by uuid;

-- For tasks already closed: the change is in the activity at the same moment,
-- or the task was closed from the start.
UPDATE tasks t
   SET completed_by = coalesce(
           (SELECT a.actor_id FROM activity a
             WHERE a.task_id = t.id AND a.kind = 'task.status' AND a.created_at = t.completed_at
             LIMIT 1),
           CASE WHEN t.completed_at = t.created_at THEN t.created_by END)
 WHERE t.completed_at IS NOT NULL;

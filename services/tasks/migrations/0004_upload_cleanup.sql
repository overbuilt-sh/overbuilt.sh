-- When a file stopped being used: it's in neither its task's notes nor any of
-- its comments, or the task is gone. Files unused for a day are deleted; a
-- file used again (an undo, a draft saved late) is kept.
ALTER TABLE uploads ADD COLUMN unused_since timestamptz;
CREATE INDEX uploads_unused ON uploads (unused_since) WHERE unused_since IS NOT NULL;

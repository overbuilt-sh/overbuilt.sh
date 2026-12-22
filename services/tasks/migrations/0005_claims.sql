-- An AI app's claim on a task: it alone may change the task until the claim
-- expires. On the task's own row, so that taking a claim and refusing everyone
-- else's changes are each one atomic update.
ALTER TABLE tasks
    ADD COLUMN claim_id uuid,                               -- known only to the app holding it
    ADD COLUMN claim_user_id uuid,                          -- who the app acts for
    ADD COLUMN claim_agent text,                            -- the app's name
    ADD COLUMN claim_minutes integer,                       -- how long each renewal lasts
    ADD COLUMN claimed_at timestamptz,
    ADD COLUMN claim_expires_at timestamptz,
    ADD COLUMN claim_moved boolean NOT NULL DEFAULT false;  -- claiming moved it to in_progress; releasing moves it back

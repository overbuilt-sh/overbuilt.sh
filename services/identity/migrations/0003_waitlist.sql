-- Early access to what Overbuilt builds next. One row per address: the email
-- is normalized (trimmed, lower-cased) before it gets here, so the primary key
-- is what filters out duplicates.
CREATE TABLE waitlist (
    email TEXT PRIMARY KEY,
    joined_at TIMESTAMPTZ NOT NULL
);

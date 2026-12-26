-- How emailing an invitation went, so its sender can be told and try again.
ALTER TABLE invitations
    ADD COLUMN emailed_at timestamptz,                      -- the last try
    ADD COLUMN email_failed boolean NOT NULL DEFAULT false; -- that try didn't go out
ALTER TABLE workspace_invitations
    ADD COLUMN emailed_at timestamptz,
    ADD COLUMN email_failed boolean NOT NULL DEFAULT false;
UPDATE invitations SET emailed_at = created_at;
UPDATE workspace_invitations SET emailed_at = created_at;

-- An operator session's label (the admin API's POST /v1/users/{user}/sessions): what its user's Sessions card names it
-- by. Null for every other session.
ALTER TABLE website_sessions ADD COLUMN label text;
ALTER TABLE website_sessions ADD CONSTRAINT website_sessions_label_operator
    CHECK (label IS NULL OR (login_id IS NULL AND viewed_by IS NULL AND operator_until_ms IS NOT NULL));

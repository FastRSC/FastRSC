-- A test login (docs/staff-pages.md, New login): a user an admin made with a name alone, which no sign-in method may
-- ever be linked to, so the only way in is View as. Otherwise an ordinary user.
ALTER TABLE users ADD COLUMN test boolean NOT NULL DEFAULT false;

-- A View as session (docs/staff-pages.md, View as): a website session of the user viewed, started by the admin in
-- viewed_by, signed in with no login of the user's and held no longer than operator_until_ms. It ends with the admin's
-- user.
ALTER TABLE website_sessions ADD COLUMN viewed_by bigint REFERENCES users ON DELETE CASCADE;
ALTER TABLE website_sessions ADD CONSTRAINT website_sessions_view_as_lapses
    CHECK (viewed_by IS NULL OR (login_id IS NULL AND operator_until_ms IS NOT NULL));
CREATE INDEX website_sessions_viewed_by ON website_sessions (viewed_by) WHERE viewed_by IS NOT NULL;

-- A website session the operator minted on the box (UsersCli session): it was signed in with no login of the user's,
-- so it names none, and it holds no longer than operator_until_ms, which a renewal never moves its expiry past.
ALTER TABLE website_sessions ALTER COLUMN login_id DROP NOT NULL;
ALTER TABLE website_sessions ADD COLUMN operator_until_ms bigint;
ALTER TABLE website_sessions ADD CONSTRAINT website_sessions_login_or_operator
    CHECK (login_id IS NOT NULL OR operator_until_ms IS NOT NULL);

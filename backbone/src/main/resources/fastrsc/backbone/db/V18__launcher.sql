-- The launcher's sessions (docs/launcher.md §4): one login token per sign-in of a launcher or a runner, which opens every
-- character of its user in every realm and the launcher's API, kept until unused for its idle time. Times are the
-- database's clock, in ms.

-- 'launcher': a launcher; 'runner': a headless runner; each signed in by a device code. Both open every account of
-- their user, so they name none.
ALTER TABLE login_tokens DROP CONSTRAINT login_tokens_kind_check;
ALTER TABLE login_tokens ADD CONSTRAINT login_tokens_kind_check CHECK (kind IN ('browser', 'launcher', 'runner'));
ALTER TABLE login_tokens ALTER COLUMN account_id DROP NOT NULL;
ALTER TABLE login_tokens ADD CONSTRAINT login_tokens_account CHECK ((account_id IS NULL) = (kind IN ('launcher', 'runner')));
-- what the user's list of sessions names a session by
ALTER TABLE login_tokens ADD COLUMN id bigint GENERATED ALWAYS AS IDENTITY UNIQUE;
-- what the launcher or runner calls its machine (its host name), and where it was last used from
ALTER TABLE login_tokens ADD COLUMN label text NOT NULL DEFAULT '';
ALTER TABLE login_tokens ADD COLUMN last_ip text NOT NULL DEFAULT '';

-- A launcher's or runner's sign-in waiting: its device code's SHA-256, which it polls with, and the user code its user
-- types on the website; its user's once approved.
CREATE TABLE launcher_grants (
    code_hash  bytea   PRIMARY KEY,
    kind       text    NOT NULL CHECK (kind IN ('launcher', 'runner')),
    user_id    bigint  REFERENCES users ON DELETE CASCADE,
    user_code  text    NOT NULL UNIQUE,
    label      text    NOT NULL,
    -- how many times the user code was looked up; past a few, it is spent
    looks      int     NOT NULL DEFAULT 0,
    -- refused by the user it was shown to (user_id): its poll answers so, once
    denied     boolean NOT NULL DEFAULT false,
    -- the address the launcher or runner asked from, and when, which the approval page shows
    ip         text    NOT NULL DEFAULT '',
    created_ms bigint  NOT NULL DEFAULT 0,
    expires_ms bigint  NOT NULL,
    -- a device code's last poll, which an earlier poll than its interval is told to slow down by
    polled_ms  bigint  NOT NULL DEFAULT 0
);
CREATE INDEX launcher_grants_user ON launcher_grants (user_id) WHERE user_id IS NOT NULL;

-- The login token that opened each account's game session, by that session's epoch: revoking a token kicks the
-- characters it logged in whose session is still that one.
CREATE TABLE token_logins (
    account_id bigint PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    token_hash bytea  NOT NULL,
    epoch      bigint NOT NULL
);
CREATE INDEX token_logins_token ON token_logins (token_hash);

-- A ban also drops the user's approvals waiting; every write of the game password and every ban still revokes every
-- login token of the user, the launcher's and the runner's among them.
CREATE OR REPLACE FUNCTION login_tokens_revoke() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM login_tokens WHERE user_id = NEW.id;
    IF NEW.banned_until_ms <> 0 AND NEW.banned_until_ms IS DISTINCT FROM OLD.banned_until_ms THEN
        DELETE FROM launcher_grants WHERE user_id = NEW.id;
    END IF;
    RETURN NULL;
END
$$;

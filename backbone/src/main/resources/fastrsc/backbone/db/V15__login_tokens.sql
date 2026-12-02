-- Login tokens (docs/bot-transport.md §4, docs/2026-11-27-users-and-accounts.md, Login tokens): a random secret that opens
-- one account's login in place of the game password. A row keeps only the token's SHA-256. Times are the database's
-- clock, in ms.
CREATE TABLE login_tokens (
    token_hash      bytea    PRIMARY KEY,
    -- 'browser': minted by the website for its signed-in user's browser client, carried in the login's password field
    kind            text     NOT NULL CHECK (kind IN ('browser')),
    account_id      bigint   NOT NULL REFERENCES accounts ON DELETE CASCADE,
    -- the account's user when it was minted: it opens nothing once the account is another user's
    user_id         bigint   NOT NULL REFERENCES users ON DELETE CASCADE,
    -- the realm it opens the account in; null for every realm
    realm           smallint REFERENCES realms,
    -- the website session that minted it, whose end revokes it
    website_session text     REFERENCES website_sessions ON DELETE CASCADE,
    created_ms      bigint   NOT NULL,
    -- 0 until a login it opened was claimed
    last_used_ms    bigint   NOT NULL DEFAULT 0,
    -- until when it opens a login
    expires_ms      bigint   NOT NULL,
    -- how long it stays open after each claim of a login it opened, and after that login's logout
    idle_ms         bigint   NOT NULL CHECK (idle_ms > 0)
);
CREATE INDEX login_tokens_account ON login_tokens (account_id);
CREATE INDEX login_tokens_user ON login_tokens (user_id);
CREATE INDEX login_tokens_session ON login_tokens (website_session) WHERE website_session IS NOT NULL;

-- Every write of a user's game password, and every ban of the user, revokes the user's tokens in its own transaction,
-- whoever writes it (the game, the website, staff, the operator's tools, an import).
CREATE FUNCTION login_tokens_revoke() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM login_tokens WHERE user_id = NEW.id;
    RETURN NULL;
END
$$;
CREATE TRIGGER users_revoke_login_tokens AFTER UPDATE OF password, password_salt, banned_until_ms ON users FOR EACH ROW
    WHEN (OLD.password IS DISTINCT FROM NEW.password OR OLD.password_salt IS DISTINCT FROM NEW.password_salt
        OR (NEW.banned_until_ms <> 0 AND NEW.banned_until_ms IS DISTINCT FROM OLD.banned_until_ms))
    EXECUTE FUNCTION login_tokens_revoke();

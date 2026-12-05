-- Users (docs/2026-11-27-users-and-accounts.md): the person, who owns accounts and signs in to the website. The rank,
-- the ban, the mutes and the game password move from the account to its user: one value for every account the user
-- owns, which a game client logs in to with the account's name and the user's password. An account keeps its name,
-- its version and its socials; an account change of any of a user's accounts writes the user's row and moves every one
-- of its accounts' versions on (AccountRows.change).
CREATE TABLE users (
    id              bigint  GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- what staff call the user: the first login's display name, the account name of a user a registration made, or the
    -- operator's choice; not unique and never a credential
    label           text    NOT NULL,
    rank            integer NOT NULL DEFAULT 10,
    -- -1 for good, 0 for none, else until when in ms
    banned_until_ms bigint  NOT NULL DEFAULT 0,
    -- the account-level cache keys (the mutes), as accounts held them
    cache_key       smallint[],
    cache_type      smallint[],
    cache_value     text[],
    -- the game password every account of the user logs in with; '' while none is set, which no login matches
    password        text    NOT NULL DEFAULT '',
    -- non-empty only for a pre-bcrypt account an import brought in
    password_salt   text    NOT NULL DEFAULT '',
    created_ms      bigint  NOT NULL,
    -- how many accounts the user may own, set by an admin; null takes signup_policy.default_allowance
    allowance       integer CHECK (allowance >= 0)
);

-- How a user signs in to the website: one row a provider's subject, at most one a provider for a user. The names and
-- avatar are as the provider last gave them, for staff and the user's own page.
CREATE TABLE user_logins (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id      bigint NOT NULL REFERENCES users ON DELETE CASCADE,
    provider     text   NOT NULL,
    subject      text   NOT NULL,
    username     text   NOT NULL DEFAULT '',
    display_name text   NOT NULL DEFAULT '',
    avatar       text   NOT NULL DEFAULT '',
    linked_ms    bigint NOT NULL,
    -- 0 until the first sign-in with it (a login an admin linked)
    last_used_ms bigint NOT NULL DEFAULT 0,
    UNIQUE (provider, subject),
    UNIQUE (user_id, provider)
);
CREATE INDEX user_logins_username ON user_logins (lower(username));
CREATE INDEX user_logins_display_name ON user_logins (lower(display_name));

-- The sign-up rules, one row, changed by the operator (UsersCli policy): the allowance every user has unless an admin
-- sets theirs, and whether creating an account on the website needs a linked login.
CREATE TABLE signup_policy (
    only_row            boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    default_allowance   integer NOT NULL DEFAULT 100 CHECK (default_allowance >= 0),
    accounts_need_login boolean NOT NULL DEFAULT true
);
INSERT INTO signup_policy DEFAULT VALUES;

ALTER TABLE accounts ADD COLUMN user_id bigint REFERENCES users;

-- Each account made before users is a user of its own, as a registration's, an import's and the tools' are: the user
-- takes the account's rank, ban, account-level keys and password, so every account logs in and plays as before. The
-- operator gathers their own accounts under one user afterwards (UsersCli give).
ALTER TABLE users ADD COLUMN made_for bigint;
INSERT INTO users (label, rank, banned_until_ms, cache_key, cache_type, cache_value, password, password_salt, created_ms, made_for)
SELECT a.username, a.rank, a.banned_until_ms, a.cache_key, a.cache_type, a.cache_value, a.password, a.password_salt,
    a.created_ws * 1000, a.id
FROM accounts a ORDER BY a.id;
UPDATE accounts a SET user_id = u.id FROM users u WHERE u.made_for = a.id;
ALTER TABLE users DROP COLUMN made_for;

ALTER TABLE accounts ALTER COLUMN user_id SET NOT NULL;
CREATE INDEX accounts_user ON accounts (user_id);
ALTER TABLE accounts DROP COLUMN rank, DROP COLUMN banned_until_ms, DROP COLUMN cache_key, DROP COLUMN cache_type,
    DROP COLUMN cache_value, DROP COLUMN password, DROP COLUMN password_salt;

-- A website session is the user's. One signed in with an account's name and the game password names that account and
-- keeps the password's digest, so a password change ends it; one signed in with a provider names that login, so an
-- unlink ends it.
ALTER TABLE website_sessions ADD COLUMN user_id bigint REFERENCES users ON DELETE CASCADE;
ALTER TABLE website_sessions ADD COLUMN login_id bigint REFERENCES user_logins ON DELETE CASCADE;
UPDATE website_sessions s SET user_id = a.user_id FROM accounts a WHERE a.id = s.account_id;
ALTER TABLE website_sessions ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE website_sessions ALTER COLUMN account_id DROP NOT NULL;
ALTER TABLE website_sessions ALTER COLUMN password_sha256 DROP NOT NULL;
CREATE INDEX website_sessions_user ON website_sessions (user_id);

-- A staff row's issuing user, and the user a row is about where it is a user's (a login linked, an allowance set).
ALTER TABLE staff_actions ADD COLUMN issuer_user_id bigint;
ALTER TABLE staff_actions ADD COLUMN user_id bigint;
UPDATE staff_actions s SET issuer_user_id = a.user_id FROM accounts a WHERE a.id = s.issuer_id;
CREATE INDEX staff_actions_user ON staff_actions (user_id, at) WHERE user_id IS NOT NULL;
CREATE INDEX staff_actions_issuer_user ON staff_actions (issuer_user_id, at) WHERE issuer_user_id IS NOT NULL;

UPDATE login_sessions l SET user_id = a.user_id FROM accounts a WHERE a.id = l.account_id;

-- The world map's logins (docs/2026-11-24-world-map.md §6.15), the admin API's alone: a row per session, from its login
-- to its logout, its revocation or its expiry. The browser's cookie holds the session's token; the row holds only the
-- token's SHA-256. The login's staff flag and the SHA-256 of the account's password as it stood are kept so that a
-- change of either ends the session. Times are the admin API's wall clock, in ms.
CREATE TABLE map_sessions (
    id               text    PRIMARY KEY,
    token_sha256     bytea   NOT NULL UNIQUE,
    account_id       bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    staff            boolean NOT NULL,
    password_sha256  bytea   NOT NULL,
    created_ms       bigint  NOT NULL,
    last_seen_ms     bigint  NOT NULL,
    expires_ms       bigint  NOT NULL,
    peer             text    NOT NULL,
    user_agent       text    NOT NULL
);
CREATE INDEX map_sessions_account ON map_sessions (account_id);
CREATE INDEX map_sessions_expires ON map_sessions (expires_ms);

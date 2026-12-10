-- The keys a map link's token is signed with (docs/2026-11-24-world-map.md §7.2): the website makes them, a new one when
-- the newest is a day old, and deletes those two days old; a world reads one by its id the first time a token names it.
CREATE TABLE map_token_keys (
    id      bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    secret  bytea       NOT NULL CHECK (length(secret) = 32),
    created timestamptz NOT NULL DEFAULT now()
);

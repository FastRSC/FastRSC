-- The login history (docs/schema.md §2.2, Logs and records): a row a game session, from the join to the logout, and a
-- row a refused login, for staff alone (the admin API's /v1/logins and /v1/login-refusals): the game never reads
-- them. Each world's history writer drains its events once a second, on a connection of its own that commits without
-- waiting for the flush. Times are the world's wall clock in ms, but an estimated logout's (below). A partition a month
-- of the login's (or the refusal's) wall ms, made ahead by the worlds' upkeep (Partitions); the default partition takes
-- a row no partition covers.

-- How a session ended. server_stop is also a session its world left open: the instance went down with it (its stop, a
-- reap, a boot of the world again after a crash), closed at the instance's last heartbeat with logout_estimated set.
CREATE TYPE session_end AS ENUM ('logout', 'idle', 'client_timeout', 'connection_lost', 'kicked', 'banned', 'session_lost',
    'error', 'server_stop', 'server_restart', 'unknown');

-- A session is keyed by the world instance that held it and its number in that boot (seq), which together are the
-- session's id; the login's ms is the partition's key. account_id and realm are the character's, taken as the row is
-- written; user_id is the user's once the users layer exists (docs/2026-11-27-users-and-accounts.md), null until then.
-- ip is the socket's address as the world counts it (text, as characters.last_ip), net the same parsed where it is a
-- literal, for the queries by address and prefix; a WebSocket's User-Agent, Origin and X-Forwarded-For are kept as its
-- handshake sent them, none trusted. client_family is the protocol family it was served as (custom, r235, …); a custom
-- client's uid and map hash, and its Android flag, as its login sent them. response is the login's answer before a
-- client's translation of it. The login_ and logout_ figures are the character's as the login loaded it and as its
-- final save wrote it: the tile, the combat level, the total of the max levels, the coins carried and banked, the wealth
-- at the items' default prices, and total_played (game ms); a session that ended with no save has the tile and total
-- level alone.
CREATE TABLE login_sessions (
    login_ms         bigint      NOT NULL,
    instance         bigint      NOT NULL,
    seq              integer     NOT NULL,
    world            integer     NOT NULL,
    realm            smallint    NOT NULL,
    account_id       bigint      NOT NULL,
    character_id     bigint      NOT NULL,
    user_id          bigint,
    username         text        NOT NULL,
    ip               text        NOT NULL,
    net              inet,
    port             integer     NOT NULL,
    websocket        boolean     NOT NULL,
    tls              boolean,
    user_agent       text,
    origin           text,
    forwarded_for    text,
    client_family    text,
    client_version   integer     NOT NULL,
    android          boolean     NOT NULL,
    client_uid       bigint,
    client_hash      text,
    reconnect        boolean     NOT NULL,
    response         integer     NOT NULL,
    login_x          integer,
    login_y          integer,
    login_combat     integer,
    login_total      integer,
    login_coins      bigint,
    login_wealth     bigint,
    login_played_ms  bigint,
    logout_ms        bigint,
    logout_reason    session_end,
    logout_detail    text,
    logout_estimated boolean     NOT NULL DEFAULT false,
    logout_x         integer,
    logout_y         integer,
    logout_combat    integer,
    logout_total     integer,
    logout_coins     bigint,
    logout_wealth    bigint,
    logout_played_ms bigint,
    PRIMARY KEY (instance, seq, login_ms)
) PARTITION BY RANGE (login_ms);
CREATE TABLE login_sessions_default PARTITION OF login_sessions DEFAULT;
-- A character's, an account's, a user's and an address's sessions, newest first; who was online at a time (a session's
-- span as a range, open while it has no logout); the sessions an instance left open, which its going down closes.
CREATE INDEX login_sessions_character ON login_sessions (character_id, login_ms);
CREATE INDEX login_sessions_account ON login_sessions (account_id, login_ms);
CREATE INDEX login_sessions_user ON login_sessions (user_id, login_ms) WHERE user_id IS NOT NULL;
CREATE INDEX login_sessions_net ON login_sessions (net, login_ms);
CREATE INDEX login_sessions_span ON login_sessions USING gist (int8range(login_ms, logout_ms));
CREATE INDEX login_sessions_open ON login_sessions (world, instance) WHERE logout_ms IS NULL;

-- Why a login was refused, by its answer (LoginResponse.java:5-24): a database failure (0), a wrong password or no such
-- account (3), already logged in (4), a client to update (5), the address's players (6), the address's attempts (7), a
-- ban (11 while it runs, 12 for good), a full world (14), members only (15), a world taking no logins (24: a countdown's
-- last 30 s, or run out), any other code.
CREATE TYPE login_refusal AS ENUM ('database_error', 'invalid_credentials', 'already_logged_in', 'client_outdated',
    'ip_in_use', 'attempts_exceeded', 'banned', 'banned_permanently', 'world_full', 'members_only', 'not_accepting', 'other');

-- A refused login: the name as typed (sanitized as every login's), the account of that name where there is one, the
-- character the login read where it got that far, and the connection's and client's facts as login_sessions has them.
-- id orders refusals of the same ms. Read by name, by address and newest first over all.
CREATE TABLE login_refusals (
    id             bigint        GENERATED ALWAYS AS IDENTITY,
    at_ms          bigint        NOT NULL,
    world          integer       NOT NULL,
    realm          smallint      NOT NULL,
    name           text          NOT NULL,
    account_id     bigint,
    character_id   bigint,
    refusal        login_refusal NOT NULL,
    response       integer       NOT NULL,
    reconnect      boolean       NOT NULL,
    ip             text          NOT NULL,
    net            inet,
    port           integer       NOT NULL,
    websocket      boolean       NOT NULL,
    tls            boolean,
    user_agent     text,
    origin         text,
    forwarded_for  text,
    client_family  text,
    client_version integer       NOT NULL,
    android        boolean       NOT NULL,
    client_uid     bigint,
    client_hash    text
) PARTITION BY RANGE (at_ms);
CREATE TABLE login_refusals_default PARTITION OF login_refusals DEFAULT;
CREATE INDEX login_refusals_name ON login_refusals (lower(name), at_ms);
CREATE INDEX login_refusals_net ON login_refusals (net, at_ms);
CREATE INDEX login_refusals_at ON login_refusals (at_ms, id);

-- This month's and next month's partitions, as the upkeep names them, so no row a world writes before its first pass
-- lands in the default partition, whose rows of a month keep that month's partition from being made.
DO $$
DECLARE
    t text;
    m date;
BEGIN
    FOREACH t IN ARRAY ARRAY['login_sessions', 'login_refusals'] LOOP
        FOR i IN 0..1 LOOP
            m := (date_trunc('month', now() AT TIME ZONE 'UTC') + make_interval(months => i))::date;
            EXECUTE format('CREATE TABLE %I PARTITION OF %I FOR VALUES FROM (%s) TO (%s)', t || '_' || to_char(m, 'YYYYMM'), t,
                (extract(epoch FROM m::timestamp AT TIME ZONE 'UTC') * 1000)::bigint,
                (extract(epoch FROM (m + interval '1 month')::timestamp AT TIME ZONE 'UTC') * 1000)::bigint);
        END LOOP;
    END LOOP;
END
$$;

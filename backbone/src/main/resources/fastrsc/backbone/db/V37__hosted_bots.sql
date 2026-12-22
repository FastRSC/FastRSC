-- A user's bot scripts and their hosted bots (docs/hosted-engine.md §12): the files the lab syncs, each with a version
-- a write names to be taken, and a character of theirs running a script compiled from them on the hosted engine, which
-- the realm's JVM reads and hands its engine.

-- The online limit's count (D-online-limit), one rule for a login's claim and a hosted bot's start: the accounts of
-- the user's with a session in the realm held by a live world instance, whichever way each logged in (a client, a bot
-- channel, a hosted seat).
CREATE FUNCTION online_accounts(the_user bigint, the_realm smallint, expiry_secs double precision) RETURNS SETOF bigint
    LANGUAGE sql STABLE AS $$
    SELECT a.id FROM accounts a JOIN game_sessions s ON s.account_id = a.id AND s.realm = the_realm
        JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up
            AND w.heartbeat > now() - make_interval(secs => expiry_secs)
        WHERE a.user_id = the_user
$$;

CREATE OR REPLACE FUNCTION online_admits(claimed bigint, claimed_realm smallint, expiry_secs double precision) RETURNS boolean
    LANGUAGE plpgsql VOLATILE AS $$
DECLARE
    the_user  bigint;
    the_rank  integer;
    the_limit integer;
    others    integer;
BEGIN
    SELECT a.user_id, u.rank, coalesce(u.online_limit, (SELECT p.default_online_limit FROM signup_policy p))
        INTO the_user, the_rank, the_limit FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.id = claimed;
    IF the_user IS NULL OR the_rank < 8 THEN
        RETURN true;
    END IF;
    PERFORM pg_advisory_xact_lock(hashtextextended('online limit ' || the_user || ' ' || claimed_realm, 0));
    SELECT count(*) INTO others FROM online_accounts(the_user, claimed_realm, expiry_secs) o WHERE o <> claimed;
    RETURN others < coalesce(the_limit, 300);
END
$$;

-- Every file's version from one sequence: a version is never taken twice, so a file deleted and written again has
-- another, and a write naming the old one is refused.
CREATE SEQUENCE script_file_versions;

CREATE TABLE script_files (
    user_id    bigint      NOT NULL REFERENCES users ON DELETE CASCADE,
    path       text        NOT NULL CHECK (octet_length(path) BETWEEN 1 AND 200),
    text       text        NOT NULL,
    bytes      integer     GENERATED ALWAYS AS (octet_length(text)) STORED,
    version    bigint      NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, path)
);

-- A character's hosted bot: the script it was assigned (its entry file, the versions of the files it was compiled
-- from, its IR and the IR's SHA-256), the world it runs on, whether its owner wants it running, and what the realm's JVM
-- last said became of it. generation grows with each start and each new program: the JVM mints the character a hosted
-- token for each, and writes a state only of the generation it ran.
CREATE TABLE hosted_bots (
    character_id bigint      PRIMARY KEY REFERENCES characters ON DELETE CASCADE,
    user_id      bigint      NOT NULL REFERENCES users ON DELETE CASCADE,
    realm        smallint    NOT NULL REFERENCES realms,
    world        integer     NOT NULL CHECK (world BETWEEN 1 AND 65535),
    entry        text        NOT NULL,
    files        jsonb       NOT NULL,
    ir           text        NOT NULL,
    ir_sha256    bytea       NOT NULL CHECK (octet_length(ir_sha256) = 32),
    interests    integer     NOT NULL,
    desired      text        NOT NULL DEFAULT 'stopped' CHECK (desired IN ('running', 'stopped')),
    generation   bigint      NOT NULL DEFAULT 1,
    state        text        NOT NULL DEFAULT 'stopped' CHECK (state IN ('starting', 'running', 'faulted', 'stopped')),
    reason       text        NOT NULL DEFAULT '',
    state_at     timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX hosted_bots_running ON hosted_bots (realm) WHERE desired = 'running';
CREATE INDEX hosted_bots_user ON hosted_bots (user_id);

-- The realm's JVMs' doorbell: a change of what runs where rings it with the realm's id. A reader reads the rows again on
-- each ring and every few seconds without one.
CREATE FUNCTION hosted_bots_notify() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM pg_notify('fastrsc_hosted_bots', OLD.realm::text);
    ELSE
        PERFORM pg_notify('fastrsc_hosted_bots', NEW.realm::text);
    END IF;
    RETURN NULL;
END
$$;

CREATE TRIGGER hosted_bots_notify AFTER INSERT OR DELETE OR UPDATE OF desired, generation, world, ir_sha256 ON hosted_bots
    FOR EACH ROW EXECUTE FUNCTION hosted_bots_notify();

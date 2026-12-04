-- Tables named by their role (docs/schema.md §2.2): the live claim of each account's game session, the dupe guard, is
-- game_sessions; the history of game sessions is game_session_log; the credentials that open game sessions (the
-- browser client's play tickets, the launchers' and runners' sessions) are session_tokens. Each is renamed in place,
-- with its partitions, indexes, constraints and sequences: no row is rewritten.
DO $$
DECLARE
    pair   text[];
    rel    oid;
    r      record;
BEGIN
    FOREACH pair SLICE 1 IN ARRAY ARRAY[['sessions', 'game_sessions'], ['login_sessions', 'game_session_log'],
            ['login_tokens', 'session_tokens']] LOOP
        rel := pair[1]::regclass;
        -- A constraint of the parent's is renamed in its partitions with it; the rest are each table's own.
        FOR r IN SELECT c.conrelid::regclass AS tab, c.conname FROM pg_constraint c
                WHERE c.conrelid IN (SELECT rel UNION SELECT inhrelid FROM pg_inherits WHERE inhparent = rel)
                AND c.contype NOT IN ('p', 'u', 'x') AND c.conislocal AND starts_with(c.conname, pair[1] || '_') LOOP
            EXECUTE format('ALTER TABLE %s RENAME CONSTRAINT %I TO %I', r.tab, r.conname,
                pair[2] || substr(r.conname, length(pair[1]) + 1));
        END LOOP;
        -- Indexes, a primary or unique key's renaming its constraint with it.
        FOR r IN SELECT i.indexrelid::regclass AS idx, c.relname FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
                WHERE i.indrelid IN (SELECT rel UNION SELECT inhrelid FROM pg_inherits WHERE inhparent = rel)
                AND starts_with(c.relname, pair[1] || '_') LOOP
            EXECUTE format('ALTER INDEX %s RENAME TO %I', r.idx, pair[2] || substr(r.relname, length(pair[1]) + 1));
        END LOOP;
        FOR r IN SELECT d.objid::regclass AS seq, c.relname FROM pg_depend d JOIN pg_class c ON c.oid = d.objid
                WHERE d.refobjid = rel AND d.classid = 'pg_class'::regclass AND c.relkind = 'S'
                AND starts_with(c.relname, pair[1] || '_') LOOP
            EXECUTE format('ALTER SEQUENCE %s RENAME TO %I', r.seq, pair[2] || substr(r.relname, length(pair[1]) + 1));
        END LOOP;
        FOR r IN SELECT inhrelid::regclass AS part, c.relname FROM pg_inherits JOIN pg_class c ON c.oid = inhrelid
                WHERE inhparent = rel AND starts_with(c.relname, pair[1] || '_') LOOP
            EXECUTE format('ALTER TABLE %s RENAME TO %I', r.part, pair[2] || substr(r.relname, length(pair[1]) + 1));
        END LOOP;
        EXECUTE format('ALTER TABLE %s RENAME TO %I', rel::regclass, pair[2]);
    END LOOP;
END
$$;

-- The session token that opened each game session's current epoch, null for a login no token opened: every statement
-- that moves the epoch on clears it, and a claim of a login a token opened sets it in the transaction that moves the
-- token's expiry, while the token still opens the account. Revoking a token kicks the characters whose held session
-- names it.
ALTER TABLE game_sessions ADD COLUMN token_hash bytea;
UPDATE game_sessions s SET token_hash = l.token_hash FROM token_logins l WHERE l.account_id = s.account_id AND l.epoch = s.epoch;
CREATE INDEX game_sessions_token ON game_sessions (token_hash) WHERE token_hash IS NOT NULL;
DROP TABLE token_logins;

-- The trigger's function names its table in its body, so the body is written again under the new names.
ALTER TRIGGER users_revoke_login_tokens ON users RENAME TO users_revoke_session_tokens;
ALTER FUNCTION login_tokens_revoke() RENAME TO session_tokens_revoke;
CREATE OR REPLACE FUNCTION session_tokens_revoke() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM session_tokens WHERE user_id = NEW.id;
    IF NEW.banned_until_ms <> 0 AND NEW.banned_until_ms IS DISTINCT FROM OLD.banned_until_ms THEN
        DELETE FROM launcher_grants WHERE user_id = NEW.id;
    END IF;
    RETURN NULL;
END
$$;

-- online_admits names its tables in its body too.
CREATE OR REPLACE FUNCTION online_admits(claimed bigint, expiry_secs double precision) RETURNS boolean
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
    PERFORM pg_advisory_xact_lock(hashtextextended('online limit ' || the_user, 0));
    SELECT count(*) INTO others FROM accounts a JOIN game_sessions s ON s.account_id = a.id
        JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up
            AND w.heartbeat > now() - make_interval(secs => expiry_secs)
        WHERE a.user_id = the_user AND a.id <> claimed;
    RETURN others < coalesce(the_limit, 100);
END
$$;

-- The user's mutes and map opt-out (CharacterStore.UserFlags) as columns of their own, in place of the users row's
-- cache arrays, which held nothing else. Upstream keeps the mutes in the player's cache as mute_expires and global_mute
-- (Longs) and shadow_mute (a Boolean); a key never stored is null here, as upstream's offline mutes tell it from 0.
--   mute_until_ms, global_mute_until_ms: -1 for good, 0 for none, else until when in ms; null never set
--   shadow_mute: null never set
--   map_hidden: hidden from the public world map (::mapoptout)
-- A value that does not read as its type (only ::setcache could store one) is taken as never set. No character's cache
-- holds one of these keys: every save and import has left them out since V1.
ALTER TABLE users
    ADD COLUMN mute_until_ms        bigint,
    ADD COLUMN global_mute_until_ms bigint,
    ADD COLUMN shadow_mute          boolean,
    ADD COLUMN map_hidden           boolean NOT NULL DEFAULT false;

UPDATE users u SET mute_until_ms = f.mute, global_mute_until_ms = f.global_mute, shadow_mute = f.shadow,
    map_hidden = coalesce(f.hidden, false)
FROM (SELECT x.id,
        max(CASE WHEN n.name = 'mute_expires' AND btrim(k.v) ~ '^-?[0-9]{1,18}$' THEN btrim(k.v)::bigint END) mute,
        max(CASE WHEN n.name = 'global_mute' AND btrim(k.v) ~ '^-?[0-9]{1,18}$' THEN btrim(k.v)::bigint END) global_mute,
        bool_or(CASE WHEN n.name = 'shadow_mute' AND k.v IN ('true', 'false') THEN k.v = 'true' END) shadow,
        bool_or(CASE WHEN n.name = 'map_hidden' THEN k.v IN ('true', '1') END) hidden
    FROM users x CROSS JOIN LATERAL unnest(x.cache_key, x.cache_value) k (k, v) JOIN cache_keys n ON n.id = k.k
    WHERE x.cache_key IS NOT NULL
    GROUP BY x.id) f
WHERE u.id = f.id;

ALTER TABLE users DROP COLUMN cache_key, DROP COLUMN cache_type, DROP COLUMN cache_value;

-- A character's creation time and address are its account's: every way a character is made (a registration, the
-- website, the tools, an import, a realm's first boot) makes it with its account's. The staff pages' list of a realm's
-- characters, newest made first, walks the accounts by their creation instead, each one's character in the realm found
-- by characters (account_id, realm). Dropping the columns rewrites no row.
DROP INDEX characters_realm_created;
CREATE INDEX accounts_created ON accounts (created_ws, id);
ALTER TABLE characters DROP COLUMN created_ws, DROP COLUMN creation_ip;

-- The website's password login is gone: its sessions (those with no provider login behind them) end here, and with
-- them the columns only they used. Each login token one of them minted goes with it (ON DELETE CASCADE).
DELETE FROM website_sessions WHERE login_id IS NULL;
ALTER TABLE website_sessions ALTER COLUMN login_id SET NOT NULL;
ALTER TABLE website_sessions DROP COLUMN password_sha256;
ALTER TABLE website_sessions DROP COLUMN account_id;

-- Recovery questions, contact details, recovery attempts and security change rows are not kept
-- (D-security-details-unkept, D-no-recovery, U113): dropped with what they held.
DROP TABLE account_recovery;
DROP TABLE account_recovery_attempts;
DROP TABLE account_contact_details;
DROP TABLE security_events;
ALTER TABLE accounts DROP COLUMN last_recovery_try;

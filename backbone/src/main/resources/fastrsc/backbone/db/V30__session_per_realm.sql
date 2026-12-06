-- A name may be logged in once in each realm at the same time (docs/2026-11-27-users-and-accounts.md, Concurrent play):
-- the game session, the dupe guard, is each character's, keyed by its account and its realm. Each realm's claim locks,
-- tests and moves its own row and puts its epoch on its own character alone; a login in another realm leaves it as it
-- is. A row is made from its character when a claim, a registration or an account change first needs it.
ALTER TABLE game_sessions DROP CONSTRAINT game_sessions_pkey;
ALTER TABLE game_sessions ADD COLUMN realm smallint;
-- A held session is its world's realm's; every other character of the account gets a row of its own at the account's
-- epoch, which no character's holder is above (a free session's opener with it), and a free session's row goes once
-- each realm has one.
UPDATE game_sessions s SET realm = w.realm FROM worlds w WHERE w.number = s.world;
INSERT INTO game_sessions (account_id, realm, epoch, token_hash)
    SELECT ch.account_id, ch.realm, s.epoch, CASE WHEN s.realm IS NULL THEN s.token_hash END FROM characters ch
    JOIN game_sessions s ON s.account_id = ch.account_id
    WHERE s.realm IS NULL OR s.realm <> ch.realm;
DELETE FROM game_sessions WHERE realm IS NULL;
ALTER TABLE game_sessions ALTER COLUMN realm SET NOT NULL;
ALTER TABLE game_sessions ADD PRIMARY KEY (account_id, realm);
ALTER TABLE game_sessions ADD CONSTRAINT game_sessions_character FOREIGN KEY (account_id, realm)
    REFERENCES characters (account_id, realm) ON DELETE CASCADE;

-- The online limit counts characters: the claimed character's own session is never counted against it, the same
-- account's in another realm is.
DROP FUNCTION online_admits(bigint, double precision);
CREATE FUNCTION online_admits(claimed bigint, claimed_realm smallint, expiry_secs double precision) RETURNS boolean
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
        WHERE a.user_id = the_user AND (s.account_id, s.realm) <> (claimed, claimed_realm);
    RETURN others < coalesce(the_limit, 100);
END
$$;

-- A keyed bus message is kept per (kind, key, scope): a player's presence is keyed by its name's hash and scoped by its
-- realm, so a name online in two realms has a presence in each. 0 for every other keyed message.
ALTER TABLE bus_messages ADD COLUMN state_scope smallint;
ALTER TABLE bus_state ADD COLUMN scope smallint NOT NULL DEFAULT 0;
ALTER TABLE bus_state DROP CONSTRAINT bus_state_pkey;
ALTER TABLE bus_state ADD PRIMARY KEY (kind, key, scope);

-- The privacy settings are the name's, the same in every realm (D-socials-every-realm): each account's characters take
-- its Kimchi character's.
UPDATE characters c SET block_chat = k.block_chat, block_private = k.block_private, block_trade = k.block_trade,
        block_duel = k.block_duel
    FROM characters k JOIN realms r ON r.id = k.realm AND r.name = 'kimchi'
    WHERE k.account_id = c.account_id AND c.id <> k.id;

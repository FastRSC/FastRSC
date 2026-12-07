-- The online limit is per realm (D-online-limit): a user may have their limit's characters logged in in each realm at
-- once. A claim counts the user's other characters' sessions in its own realm alone, held by a live world instance,
-- under the user's advisory lock for that realm: two claims of one user's characters in one realm count one after the
-- other, claims in different realms never meet. users.online_limit keeps its value, now a realm's.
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
    SELECT count(*) INTO others FROM accounts a JOIN game_sessions s ON s.account_id = a.id AND s.realm = claimed_realm
        JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up
            AND w.heartbeat > now() - make_interval(secs => expiry_secs)
        WHERE a.user_id = the_user AND a.id <> claimed;
    RETURN others < coalesce(the_limit, 300);
END
$$;

ALTER TABLE signup_policy ALTER COLUMN default_online_limit SET DEFAULT 300;
UPDATE signup_policy SET default_online_limit = 300;

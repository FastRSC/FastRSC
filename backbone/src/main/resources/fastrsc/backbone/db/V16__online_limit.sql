-- The online limit (docs/2026-11-27-users-and-accounts.md, The online limit): a user's limit counts their characters
-- logged in at once, over every world of every realm, not the accounts they own; making accounts on the website is
-- paced by a bucket per user instead. users.online_limit: how many characters the user may have logged in at once, set
-- by an admin; null takes signup_policy.default_online_limit.
ALTER TABLE users RENAME COLUMN allowance TO online_limit;
ALTER TABLE users RENAME CONSTRAINT users_allowance_check TO users_online_limit_check;
-- When the user's bucket of account creations is full again (epoch ms, the website's clock; 0 full): each account the
-- user makes on the website moves it on by the policy's refill from now or from itself, whichever is later, and one is
-- refused while it is more than the burst less one refill ahead of now.
ALTER TABLE users ADD COLUMN create_bucket_full_ms bigint NOT NULL DEFAULT 0;

ALTER TABLE signup_policy RENAME COLUMN default_allowance TO default_online_limit;
ALTER TABLE signup_policy RENAME CONSTRAINT signup_policy_default_allowance_check TO signup_policy_default_online_limit_check;
-- How many accounts a user may make on the website at once, and how often one more comes back after.
ALTER TABLE signup_policy ADD COLUMN create_burst integer NOT NULL DEFAULT 100 CHECK (create_burst >= 1);
ALTER TABLE signup_policy ADD COLUMN create_refill_seconds integer NOT NULL DEFAULT 600 CHECK (create_refill_seconds >= 1);

-- Whether the user owning the account may have it logged in beside their characters logged in already: fewer of their
-- other accounts' sessions are held by a live world instance (up, its heartbeat younger than the expiry) than their
-- limit, so a world that crashed counts none once its heartbeat is stale. A claim calls it with the account's session
-- row locked. It takes the user's advisory lock, held to the claim's commit, before it counts: two claims of one
-- user's accounts, on any worlds, count one after the other. VOLATILE, so the count takes a snapshot of its own after
-- the lock and sees every claim committed before it, inside a claim's single statement too. Staff, a rank before the
-- Player Moderator group's (8, Group.java:14-18), have no limit.
CREATE FUNCTION online_admits(claimed bigint, expiry_secs double precision) RETURNS boolean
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
    SELECT count(*) INTO others FROM accounts a JOIN sessions s ON s.account_id = a.id
        JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up
            AND w.heartbeat > now() - make_interval(secs => expiry_secs)
        WHERE a.user_id = the_user AND a.id <> claimed;
    RETURN others < coalesce(the_limit, 100);
END
$$;

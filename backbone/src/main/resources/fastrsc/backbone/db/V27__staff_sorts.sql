-- The staff pages' orders (Order, StaffReads, LoginHistoryReads): each list a page at a time from its last row shown,
-- walked from an index's end where its order is one, rather than every row read and sorted.

-- The audit by when (its first order), by action, by issuer and by world: each index the order's keys as Order writes
-- them, a key that may be empty as whether it is, then its value, then the row's id. The rows are only ever added.
CREATE INDEX staff_actions_at_id ON staff_actions (at, id);
CREATE INDEX staff_actions_action ON staff_actions (action, id);
CREATE INDEX staff_actions_issuer_order ON staff_actions ((lower(issuer) IS NULL), (coalesce(lower(issuer), '')), id);
CREATE INDEX staff_actions_world_order ON staff_actions ((nullif(world, 0) IS NULL), (coalesce(nullif(world, 0), 0)), id);

-- The logins by when each was linked, their first order.
CREATE INDEX user_logins_linked ON user_logins (linked_ms, id);

-- The world of each character's last session, for a realm's characters by world: the login history's newest row of each
-- character, kept as each row is written, so the order reads one row a character rather than searching every month of
-- the history for each. No foreign key: a row of a character deleted since is never read.
CREATE TABLE character_last_world (
    character_id bigint  PRIMARY KEY,
    login_ms     bigint  NOT NULL,
    world        integer NOT NULL
);
INSERT INTO character_last_world (character_id, login_ms, world)
    SELECT DISTINCT ON (character_id) character_id, login_ms, world FROM game_session_log ORDER BY character_id, login_ms DESC, instance DESC, seq DESC;

CREATE FUNCTION character_last_world() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO character_last_world (character_id, login_ms, world) VALUES (NEW.character_id, NEW.login_ms, NEW.world)
        ON CONFLICT (character_id) DO UPDATE SET login_ms = excluded.login_ms, world = excluded.world
        WHERE character_last_world.login_ms <= excluded.login_ms;
    RETURN NULL;
END
$$;
CREATE TRIGGER character_last_world AFTER INSERT ON game_session_log FOR EACH ROW EXECUTE FUNCTION character_last_world();

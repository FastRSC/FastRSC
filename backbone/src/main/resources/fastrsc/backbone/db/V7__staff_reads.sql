-- The staff pages' reads (docs/schema.md §2.2, Account): who issued a staff row by account, and the staff rules.

-- The account of the staff member a row is by, where one is: a world map session's own account, the staff character's
-- account of an in-game command, the account named as the issuer of an account change made in a world, the session's
-- account of a staff read. Null for the operator's tools. issuer keeps the name as it was.
ALTER TABLE staff_actions ADD COLUMN issuer_id bigint;
CREATE INDEX staff_actions_issuer ON staff_actions (issuer_id, at) WHERE issuer_id IS NOT NULL;

UPDATE staff_actions SET issuer_id = account_id WHERE action = 'map_session';
UPDATE staff_actions s SET issuer_id = ch.account_id FROM characters ch
    WHERE s.action LIKE 'staff_log %' AND jsonb_typeof(s.detail -> 'staff_character') = 'number'
    AND ch.id = (s.detail ->> 'staff_character')::bigint;
UPDATE staff_actions s SET issuer_id = a.id FROM accounts a
    WHERE s.issuer_id IS NULL AND s.world <> 0 AND s.issuer IS NOT NULL AND lower(a.username) = lower(s.issuer);

-- A staff capability's least group where the deployment moves it from the default (fastrsc.server.staff.StaffRules):
-- the capability by its key (see_ip, read_pms, …), the group a step of upstream's staff chain (Owner 0, Admin 1, Super
-- Moderator 2, Moderator 3, Player Moderator 8). The admin module reads it at every staff read, each world at its boot.
CREATE TABLE staff_rules (
    capability text    PRIMARY KEY,
    min_group  integer NOT NULL CHECK (min_group IN (0, 1, 2, 3, 8))
);

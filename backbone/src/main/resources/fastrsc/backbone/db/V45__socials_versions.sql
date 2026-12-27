-- The friends, ignores, four stored privacy settings and waiting delayed ignores are the account's in every realm
-- (D-socials-every-realm). The privacy settings move to the account from its characters, which V30 made the same: its
-- last saved character's. socials_version is the place on the bus of the last change to them that the stored ones
-- hold: a save writes them only over an older one, and a login makes every change after it on the bus (kind 15, the
-- name's hash the body's first eight bytes) on top of them; the bus keeps those changes until a save has stored them.
-- No change of kind 15 predates this migration, so every account starts at 0, its delayed ignores in its characters'
-- caches until its first such save.
ALTER TABLE accounts ADD COLUMN socials_version bigint NOT NULL DEFAULT 0, ADD COLUMN block_chat integer NOT NULL DEFAULT 0,
    ADD COLUMN block_private integer NOT NULL DEFAULT 0, ADD COLUMN block_trade integer NOT NULL DEFAULT 0,
    ADD COLUMN block_duel integer NOT NULL DEFAULT 0, ADD COLUMN delayed_ignores text NOT NULL DEFAULT '';
UPDATE accounts a SET block_chat = c.block_chat, block_private = c.block_private, block_trade = c.block_trade,
        block_duel = c.block_duel
    FROM (SELECT DISTINCT ON (account_id) account_id, block_chat, block_private, block_trade, block_duel FROM characters
          ORDER BY account_id, saved_at DESC NULLS LAST, id) c
    WHERE c.account_id = a.id;
CREATE INDEX bus_messages_socials ON bus_messages (substring(body FROM 1 FOR 8), id) WHERE kind = 15;

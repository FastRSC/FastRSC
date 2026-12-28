-- The bus's messages partitioned by id, so its pruning drops whole partitions and deletes no row (docs/backbone.md,
-- "Messaging"). Partition k holds the ids from k * 2^32 up to (k + 1) * 2^32, named bus_messages_<k>; the prune opens
-- the next partition by moving the head to the id before its first, and drops a partition once its last message is past
-- the retention. The table as it stands becomes partition 0, its rows and their ids as they are.
ALTER TABLE bus_messages RENAME TO bus_messages_0;
ALTER INDEX bus_messages_pkey RENAME TO bus_messages_0_pkey;
ALTER INDEX bus_messages_socials RENAME TO bus_messages_0_socials;
DROP INDEX bus_messages_posted;

CREATE TABLE bus_messages (
    id          bigint      NOT NULL,
    from_world  integer     NOT NULL,
    instance    bigint      NOT NULL,
    to_world    integer     NOT NULL,
    kind        smallint    NOT NULL,
    body        bytea       NOT NULL,
    state_key   bigint,
    epoch       bigint,
    retire      boolean,
    posted_at   timestamptz NOT NULL DEFAULT now(),
    state_scope smallint,
    PRIMARY KEY (id)
) PARTITION BY RANGE (id);
CREATE INDEX bus_messages_socials ON bus_messages (substring(body FROM 1 FOR 8), id) WHERE kind = 15;
ALTER TABLE bus_messages ATTACH PARTITION bus_messages_0 FOR VALUES FROM (0) TO (4294967296);
CREATE TABLE bus_messages_1 PARTITION OF bus_messages FOR VALUES FROM (4294967296) TO (8589934592);

-- A change to a name's socials (kind 15) that its account's stored ones do not hold when the prune drops its
-- partition, kept for a login of the account, which reads these with the bus's own (D-socials-every-realm). Kept under
-- the account, so a rename leaves it in place; the prune deletes it once a save has stored it.
CREATE TABLE bus_socials (
    account_id bigint NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    id         bigint NOT NULL,
    body       bytea  NOT NULL,
    PRIMARY KEY (account_id, id)
);

-- The last bus id an instance's reader had read through at its last beat; null before its first beat, as it joined at
-- the head. While up, it holds back the drop of a partition it has not read through, for a retention more at most.
ALTER TABLE worlds ADD COLUMN bus_read bigint;

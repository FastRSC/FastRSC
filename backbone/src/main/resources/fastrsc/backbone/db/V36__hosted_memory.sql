-- A hosted bot's memory as the world keeps it (docs/hosted-engine.md §10), as bytes the engine alone reads: written in
-- the transaction of the saves of the character whose bot made it, so the character and its memory are of one save.
-- A store's base is the store whole, its log the changes made since, one after another.

-- bot.memory: the character's own.
CREATE TABLE hosted_memory (
    character_id bigint      PRIMARY KEY REFERENCES characters ON DELETE CASCADE,
    base         bytea       NOT NULL,
    log          bytea       NOT NULL,
    saved_at     timestamptz NOT NULL DEFAULT now()
);

-- bot.worldMemory: the user's on one world, written with any of the user's characters' saves on that world.
CREATE TABLE hosted_world_memory (
    user_id  bigint      NOT NULL REFERENCES users ON DELETE CASCADE,
    world    integer     NOT NULL CHECK (world BETWEEN 1 AND 65535),
    base     bytea       NOT NULL,
    log      bytea       NOT NULL,
    saved_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, world)
);

-- bot.userMemory: the user's across every world, its version only growing: a write of an earlier one is dropped.
CREATE TABLE hosted_user_memory (
    user_id  bigint      PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    version  bigint      NOT NULL CHECK (version > 0),
    memory   bytea       NOT NULL,
    saved_at timestamptz NOT NULL DEFAULT now()
);

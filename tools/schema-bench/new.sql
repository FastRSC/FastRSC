-- The prototype of fastrsc's schema redesigned (docs/schema.md): one baseline, no migrations before it. Measured by
-- SchemaBench against the V1-V13 schema it replaces. Clock rule: a time a world stores is its wall clock's and is
-- bigint (wall seconds, suffix _ws; wall milliseconds, suffix _ms), as it must round-trip exactly and replay
-- deterministically; a stamp of the database's own clock is timestamptz.

-- ---- Deployment ----

CREATE TABLE realms (
    id   smallint PRIMARY KEY,
    name text     NOT NULL UNIQUE
);

CREATE SEQUENCE world_instances;

-- One row per world number; the heartbeat rewrites it every second, so it leaves room for HOT updates.
CREATE TABLE worlds (
    number    integer     PRIMARY KEY CHECK (number BETWEEN 1 AND 65535),
    realm     smallint    NOT NULL REFERENCES realms,
    name      text        NOT NULL,
    instance  bigint      NOT NULL,
    up        boolean     NOT NULL,
    heartbeat timestamptz NOT NULL,
    booted_at timestamptz NOT NULL
) WITH (fillfactor = 50);

-- ---- The account (identity): one per username across the deployment ----

-- Everything a login, a claim and every world's account index read of an account, in one narrow row. Rank, bans and
-- mutes are the account's (docs/account-changes.md): an account change writes them, with version + 1; no character
-- save touches this row. Ends are deployment milliseconds: -1 for good, 0 for none.
CREATE TABLE accounts (
    id                bigint   GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    username          text     NOT NULL,
    username_hash     bigint   NOT NULL,
    rank              smallint NOT NULL DEFAULT 10,
    version           bigint   NOT NULL DEFAULT 0,
    banned_until_ms   bigint   NOT NULL DEFAULT 0,
    muted_until_ms    bigint   NOT NULL DEFAULT 0,
    global_muted_until_ms bigint NOT NULL DEFAULT 0,
    shadow_muted_until_ms bigint NOT NULL DEFAULT 0,
    password          text     NOT NULL,
    -- upstream's players.salt: non-empty only for a pre-bcrypt account an import brought in
    password_salt     text     NOT NULL DEFAULT '',
    former_name       text     NOT NULL DEFAULT '',
    rename_required   boolean  NOT NULL DEFAULT false,
    created_ws        bigint   NOT NULL,
    creation_ip       text     NOT NULL
);
CREATE UNIQUE INDEX accounts_username ON accounts (lower(username));
CREATE UNIQUE INDEX accounts_username_hash ON accounts (username_hash);
CREATE INDEX accounts_registration ON accounts (creation_ip, created_ws);

-- upstream's former_names
CREATE TABLE account_former_names (
    account_id  bigint   NOT NULL REFERENCES accounts ON DELETE CASCADE,
    ord         integer  NOT NULL,
    former_name text     NOT NULL,
    change_type smallint NOT NULL,
    changed_ws  bigint   NOT NULL,
    changed_by  text     NOT NULL,
    reason      text     NOT NULL,
    PRIMARY KEY (account_id, ord)
);
CREATE INDEX account_former_names_name ON account_former_names (lower(former_name));

-- Friends and ignores, the account's in every realm, one row per entry keyed by the other's hash, so the holder writes
-- only the entries its player changed and a rename moves another account's entries in place. ord keeps the list's order.
CREATE TABLE account_friends (
    account_id  bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    hash        bigint  NOT NULL,
    ord         integer NOT NULL,
    name        text    NOT NULL,
    former_name text    NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, hash)
);
CREATE INDEX account_friends_hash ON account_friends (hash);

CREATE TABLE account_ignores (
    account_id  bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    hash        bigint  NOT NULL,
    ord         integer NOT NULL,
    former_hash bigint  NOT NULL,
    PRIMARY KEY (account_id, hash)
);
CREATE INDEX account_ignores_hash ON account_ignores (hash);

-- One session per account across the deployment: written by claims, releases and reaps only, never by a save. The epoch
-- only grows; the claim copies it into the character's holder, which every save checks.
CREATE TABLE sessions (
    account_id bigint      PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    epoch      bigint      NOT NULL DEFAULT 0,
    world      integer,
    instance   bigint,
    claimed_at timestamptz,
    CHECK ((world IS NULL) = (instance IS NULL))
) WITH (fillfactor = 80);
CREATE INDEX sessions_held ON sessions (world, instance) WHERE world IS NOT NULL;

-- ---- The character: one per account per realm, written by the world that holds its session ----

-- Every cache key content has used, so a character's row holds a two-byte id for each instead of the name. Each world
-- keeps the table in memory; a key new to the deployment is added in the transaction of the save that first writes it.
CREATE TABLE cache_keys (
    id   smallint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text     NOT NULL UNIQUE
);

-- The whole character but its bank and presets, in one row a save rewrites in place. Containers are parallel arrays in
-- slot order (inventory and bank are dense lists; equipment lists its filled positions). The columns every save changes
-- come last, so a heap-only update's WAL record, which logs only what differs between the old and new tuple's common
-- prefix and suffix, is a few dozen bytes for a save that moved the player and nothing else.
CREATE TABLE characters (
    id             bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id     bigint      NOT NULL REFERENCES accounts,
    realm          smallint    NOT NULL REFERENCES realms,
    -- the session epoch the holding world claimed; 0 while no world holds it. A save writes only where it matches.
    holder         bigint      NOT NULL DEFAULT 0,
    created_ws     bigint      NOT NULL,
    creation_ip    text        NOT NULL,
    last_login_ws  bigint      NOT NULL,
    last_ip        text        NOT NULL,
    hair_colour    integer     NOT NULL,
    top_colour     integer     NOT NULL,
    trouser_colour integer     NOT NULL,
    skin_colour    integer     NOT NULL,
    head_sprite    integer     NOT NULL,
    body_sprite    integer     NOT NULL,
    male           boolean     NOT NULL,
    block_chat     integer     NOT NULL,
    block_private  integer     NOT NULL,
    block_trade    integer     NOT NULL,
    block_duel     integer     NOT NULL,
    camera_auto    boolean     NOT NULL,
    one_mouse      boolean     NOT NULL,
    sound_off      boolean     NOT NULL,
    -- null where the world keeps no iron man row (MySqlGameDatabase.java:1578-1590)
    iron_mode        integer,
    iron_restriction integer,
    iron_hc_death    integer,
    -- the cache's keys by their id in cache_keys, its types (0 Integer, 1 String, 2 Boolean, 3 Long) and values, by key
    cache_key      smallint[]  NOT NULL,
    cache_type     smallint[]  NOT NULL,
    cache_value    text[]      NOT NULL,
    quest_id       integer[]   NOT NULL,
    quest_stage    integer[]   NOT NULL,
    kill_npc       integer[]   NOT NULL,
    kill_count     integer[]   NOT NULL,
    eq_slot        integer[]   NOT NULL,
    eq_item        integer[]   NOT NULL,
    eq_amount      integer[]   NOT NULL,
    eq_noted       boolean[]   NOT NULL,
    inv_item       integer[]   NOT NULL,
    inv_amount     integer[]   NOT NULL,
    inv_noted      boolean[]   NOT NULL,
    inv_worn       boolean[]   NOT NULL,
    skill_cur      integer[]   NOT NULL,
    skill_max      integer[]   NOT NULL,
    skill_xp       bigint[]    NOT NULL,
    quest_points   integer     NOT NULL,
    pk_kills       integer     NOT NULL,
    pk_deaths      integer     NOT NULL,
    npc_kills      integer     NOT NULL,
    combat_style   integer     NOT NULL,
    fatigue        integer     NOT NULL,
    x              integer     NOT NULL,
    y              integer     NOT NULL,
    -- one more at every save: a save writes only where it is the store's image's, so a commit whose outcome the store
    -- does not know (a lazy commit before a crash, a connection lost at the commit) is found, not guessed at
    save_seq       bigint      NOT NULL DEFAULT 0,
    saved_at       timestamptz,
    UNIQUE (account_id, realm)
) WITH (fillfactor = 75, autovacuum_vacuum_scale_factor = 0.5);
-- Every save is a heap-only update, whose dead version the next update of the page prunes, so about one dead tuple a page
-- stands at any time; vacuum would only dirty every page again (a full-page image each after a checkpoint). It runs
-- rarely, for the visibility map and freezing.

-- The bank, a row per character, rewritten when it changes. Past about 2 kB (some 220 slots) it is compressed and
-- stored out of line, so the character's row and this one stay small for every save that leaves the bank alone.
CREATE TABLE character_banks (
    character_id bigint    PRIMARY KEY REFERENCES characters ON DELETE CASCADE,
    item         integer[] NOT NULL,
    amount       integer[] NOT NULL,
    noted        boolean[] NOT NULL
) WITH (fillfactor = 80, autovacuum_vacuum_scale_factor = 0.05);

-- Bank presets (want_bank_presets), a row per preset, rewritten when it changes.
CREATE TABLE character_presets (
    character_id bigint    NOT NULL REFERENCES characters ON DELETE CASCADE,
    preset       smallint  NOT NULL,
    inv_item     integer[] NOT NULL,
    inv_amount   integer[] NOT NULL,
    inv_noted    boolean[] NOT NULL,
    eq_slot      integer[] NOT NULL,
    eq_item      integer[] NOT NULL,
    eq_amount    integer[] NOT NULL,
    eq_noted     boolean[] NOT NULL,
    PRIMARY KEY (character_id, preset)
);

-- The variant measured against character_banks: a row per bank slot.
CREATE TABLE bank_slots (
    character_id bigint  NOT NULL REFERENCES characters ON DELETE CASCADE,
    slot         integer NOT NULL,
    item         integer NOT NULL,
    amount       integer NOT NULL,
    noted        boolean NOT NULL,
    PRIMARY KEY (character_id, slot)
);

-- ---- Realm-wide: the auction house, which every world of the realm serves (docs/auction-house.md) ----

-- the ids the next listing and the next claim get, one past the largest ever given (upstream's AUTOINCREMENT)
CREATE TABLE auction_book (
    realm        smallint PRIMARY KEY REFERENCES realms,
    next_auction integer  NOT NULL,
    next_claim   integer  NOT NULL
);

-- upstream's auctions; id is the game's, per realm; seller is the character's id; version counts the row's changes
CREATE TABLE auctions (
    realm       smallint NOT NULL REFERENCES realms,
    id          integer  NOT NULL,
    item_id     integer  NOT NULL,
    amount      integer  NOT NULL,
    amount_left integer  NOT NULL,
    price       integer  NOT NULL,
    seller      integer  NOT NULL,
    seller_name text     NOT NULL,
    buyers      text     NOT NULL,
    sold_out    boolean  NOT NULL,
    cancelled   boolean  NOT NULL,
    time_ws     bigint   NOT NULL,
    version     integer  NOT NULL DEFAULT 1,
    PRIMARY KEY (realm, id)
) WITH (fillfactor = 85);

-- upstream's expired_auctions: a sale's coins or a listing's items waiting at a banker
CREATE TABLE auction_claims (
    realm        smallint NOT NULL REFERENCES realms,
    id           integer  NOT NULL,
    character_id integer  NOT NULL,
    item_id      integer  NOT NULL,
    amount       integer  NOT NULL,
    time_ws      bigint   NOT NULL,
    claim_ws     bigint   NOT NULL,
    claimed      boolean  NOT NULL,
    explanation  text     NOT NULL,
    version      integer  NOT NULL DEFAULT 1,
    PRIMARY KEY (realm, id)
) WITH (fillfactor = 85);

-- each character's last auction house operation, by the world instance that asked and its key for it, written in the
-- operation's transaction: what that world reads, under the character's row lock, when the answer was lost
CREATE TABLE auction_marks (
    character_id bigint PRIMARY KEY REFERENCES characters ON DELETE CASCADE,
    instance     bigint NOT NULL,
    op_key       bigint NOT NULL
);

-- ---- Deployment-wide: clans (their members are accounts) ----

CREATE TABLE clan_book (
    one     boolean PRIMARY KEY DEFAULT true CHECK (one),
    next_id integer NOT NULL
);
INSERT INTO clan_book (one, next_id) VALUES (true, 1);

-- name_key, tag_key and username_key fold as String.equalsIgnoreCase compares (ClanStore.key); null for a value whose
-- fold is not known, which every op reads.
CREATE TABLE clans (
    id                integer  PRIMARY KEY,
    name              text     NOT NULL,
    tag               text     NOT NULL,
    leader            text     NOT NULL,
    kick_setting      smallint NOT NULL,
    invite_setting    smallint NOT NULL,
    allow_search_join smallint NOT NULL,
    clan_points       integer  NOT NULL DEFAULT 0,
    version           integer  NOT NULL,
    deleted           boolean  NOT NULL DEFAULT false,
    name_key          text,
    tag_key           text
);
CREATE UNIQUE INDEX clans_name ON clans (lower(name)) WHERE NOT deleted;
CREATE UNIQUE INDEX clans_tag ON clans (lower(tag)) WHERE NOT deleted;
CREATE INDEX clans_name_key ON clans (name_key) WHERE NOT deleted;
CREATE INDEX clans_tag_key ON clans (tag_key) WHERE NOT deleted;
CREATE INDEX clans_unkeyed ON clans (id) WHERE NOT deleted AND (name_key IS NULL OR tag_key IS NULL);

CREATE TABLE clan_members (
    clan_id      integer  NOT NULL REFERENCES clans ON DELETE CASCADE,
    ord          integer  NOT NULL,
    account_id   bigint   NOT NULL UNIQUE REFERENCES accounts ON DELETE CASCADE,
    username     text     NOT NULL,
    username_key text,
    rank         smallint NOT NULL,
    kills        integer  NOT NULL DEFAULT 0,
    deaths       integer  NOT NULL DEFAULT 0,
    PRIMARY KEY (clan_id, ord)
);
CREATE INDEX clan_members_username_key ON clan_members (username_key);
CREATE INDEX clan_members_unkeyed ON clan_members (clan_id) WHERE username_key IS NULL;

-- ---- The bus between worlds ----

-- Every bus write bumps this row in its transaction, so ids commit in id order. NOTIFY is only the doorbell.
CREATE TABLE bus_head (
    one          boolean PRIMARY KEY DEFAULT true CHECK (one),
    last_id      bigint  NOT NULL,
    pruned_below bigint  NOT NULL
) WITH (fillfactor = 10);
INSERT INTO bus_head (last_id, pruned_below) VALUES (0, 1);

-- to_world 0: every world but the sender; -1: every world. Pruned from the oldest by id; posted_at is BRIN-indexed, as
-- it rises with the id.
CREATE TABLE bus_messages (
    id         bigint      PRIMARY KEY,
    from_world integer     NOT NULL,
    instance   bigint      NOT NULL,
    to_world   integer     NOT NULL,
    kind       smallint    NOT NULL,
    body       bytea       NOT NULL,
    state_key  bigint,
    epoch      bigint,
    retire     boolean,
    posted_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX bus_messages_posted ON bus_messages USING brin (posted_at);

-- The latest keyed message per (kind, key): presence. Rewritten at each change of a player's presence.
CREATE TABLE bus_state (
    kind       smallint NOT NULL,
    key        bigint   NOT NULL,
    from_world integer  NOT NULL,
    instance   bigint   NOT NULL,
    epoch      bigint   NOT NULL,
    message_id bigint   NOT NULL,
    body       bytea    NOT NULL,
    PRIMARY KEY (kind, key)
) WITH (fillfactor = 70);
CREATE INDEX bus_state_world ON bus_state (from_world, instance);

-- ---- The deployment's IP sanctions (build1, D-ip-sanctions-shared) ----

CREATE TYPE sanction_kind AS ENUM ('ban', 'mute');

CREATE TABLE ip_sanctions (
    kind          sanction_kind NOT NULL,
    host          text          NOT NULL,
    -- deployment milliseconds, null for good
    expires_ms    bigint,
    version       bigint        NOT NULL DEFAULT 0,
    PRIMARY KEY (kind, host)
);

CREATE TABLE ip_sanction_list (
    kind sanction_kind NOT NULL,
    host text          NOT NULL,
    PRIMARY KEY (kind, host)
);

CREATE TABLE ip_sanction_imports (
    kind        sanction_kind NOT NULL,
    host        text          NOT NULL,
    imported_at timestamptz   NOT NULL DEFAULT now(),
    PRIMARY KEY (kind, host)
);

-- ---- The account's security (cold: written by the player's own changes and the tools) ----

CREATE TABLE account_recovery (
    account_id    bigint  NOT NULL REFERENCES accounts ON DELETE CASCADE,
    pending       boolean NOT NULL,
    questions     text[]  NOT NULL CHECK (cardinality(questions) = 5),
    answers       text[]  NOT NULL CHECK (cardinality(answers) = 5),
    set_ws        bigint  NOT NULL,
    set_ip        text    NOT NULL,
    previous_pass text    NOT NULL DEFAULT '',
    earlier_pass  text    NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, pending)
);

CREATE TABLE account_recovery_attempts (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id bigint NOT NULL REFERENCES accounts ON DELETE CASCADE,
    username   text   NOT NULL,
    at_ws      bigint NOT NULL,
    ip         text   NOT NULL
);
ALTER TABLE accounts ADD COLUMN last_recovery_try bigint;

CREATE TABLE account_contact_details (
    account_id  bigint PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    full_name   text   NOT NULL,
    zip_code    text   NOT NULL,
    country     text   NOT NULL,
    email       text,
    modified_ws bigint NOT NULL,
    ip          text   NOT NULL
);

-- ---- Durable records, each written in the transaction of what it records ----

-- An account change's row (docs/account-changes.md §4.2): the change, its issuer and the version it made.
CREATE TABLE staff_actions (
    id         bigint      GENERATED ALWAYS AS IDENTITY,
    at         timestamptz NOT NULL DEFAULT now(),
    account_id bigint      NOT NULL,
    version    bigint      NOT NULL,
    world      integer     NOT NULL,
    issuer     bigint,
    action     text        NOT NULL,
    detail     jsonb       NOT NULL,
    PRIMARY KEY (id, at)
) PARTITION BY RANGE (at);
CREATE INDEX staff_actions_account ON staff_actions (account_id, at);

-- upstream's player_security_changes, without hashes (U113)
CREATE TABLE security_events (
    id         bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id bigint      NOT NULL REFERENCES accounts ON DELETE CASCADE,
    world      integer     NOT NULL,
    event      text        NOT NULL,
    at_ws      bigint      NOT NULL,
    ip         text        NOT NULL,
    message    text        NOT NULL
);
CREATE INDEX security_events_account ON security_events (account_id, id);

-- integrity's hand-overs (V13): a row in the taker's save's transaction. Partitioned by month.
CREATE TYPE handover_cause AS ENUM ('trade', 'duel', 'drop', 'death', 'shop', 'script', 'auction', 'telegrab');
CREATE TABLE handovers (
    at        timestamptz    NOT NULL,
    realm     smallint       NOT NULL,
    world     integer        NOT NULL,
    save_pass bigint         NOT NULL,
    pairing   bigint         NOT NULL,
    giver     bigint         NOT NULL,
    taker     bigint         NOT NULL,
    item_id   integer        NOT NULL,
    noted     boolean        NOT NULL,
    amount    bigint         NOT NULL,
    cause     handover_cause NOT NULL
) PARTITION BY RANGE (at);
CREATE INDEX handovers_giver ON handovers (giver, at);
CREATE INDEX handovers_taker ON handovers (taker, at);
CREATE INDEX handovers_item ON handovers (realm, item_id, at);

-- Abuse reports, which staff read: durable, as a staff record.
CREATE TABLE abuse_reports (
    id                 bigint   GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    at_ws              bigint   NOT NULL,
    world              integer  NOT NULL,
    reporter           bigint   NOT NULL,
    reported           bigint   NOT NULL,
    reason             integer  NOT NULL,
    chatlog            text,
    reporter_x         integer,
    reporter_y         integer,
    reported_x         integer  NOT NULL DEFAULT 0,
    reported_y         integer,
    suggests_or_mutes  boolean,
    tried_apply_action boolean
);
CREATE INDEX abuse_reports_at ON abuse_reports (at_ws);

-- A 235 client's login nonces, upstream's logins with its unique nonce (core.sql:226-236,
-- mysql/patches/2023_02_01_former_names.sql:24-26): a login is refused when its nonce was used before.
CREATE TABLE login_nonces (
    nonce          text    PRIMARY KEY,
    character_id   bigint  NOT NULL,
    at_ws          bigint  NOT NULL,
    ip             text    NOT NULL,
    client_version integer
);

-- ---- The game logs: lossy by design (a full queue drops), written without waiting for the flush ----

CREATE TYPE log_kind AS ENUM ('chat', 'private', 'trade', 'generic', 'live_feed');

-- One table for upstream's chat_logs, private_message_logs, trade_logs, generic_logs and live_feeds, a partition a day
-- (game seconds), dropped whole past the retention when one is set (game_log_retention_days; unset keeps every day).
-- The day being written has only its BRIN index; a closed day gets its btree by actor, so no random index page is
-- dirtied as lines come in.
CREATE TABLE game_log (
    at_ws   bigint   NOT NULL,
    world   smallint NOT NULL,
    kind    log_kind NOT NULL,
    actor   bigint,
    target  bigint,
    message text,
    detail  jsonb
) PARTITION BY RANGE (at_ws);
CREATE INDEX game_log_at ON game_log USING brin (at_ws);
CREATE TABLE game_log_d0 PARTITION OF game_log FOR VALUES FROM (1789900000) TO (1790100000);

-- ---- The importer's provenance ----

CREATE TABLE imports (
    id              bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    source_kind     text        NOT NULL CHECK (source_kind IN ('database', 'website-export')),
    source_server   text        NOT NULL,
    source_account  bigint      NOT NULL,
    source_username text        NOT NULL,
    exported_ms     bigint      NOT NULL,
    signed          boolean     NOT NULL,
    realm           smallint    REFERENCES realms,
    account_id      bigint      REFERENCES accounts ON DELETE SET NULL,
    character_id    bigint      REFERENCES characters ON DELETE SET NULL,
    account_made    boolean     NOT NULL DEFAULT false,
    outcome         text        NOT NULL CHECK (outcome IN ('imported', 'refused')),
    hook            text,
    report          text        NOT NULL,
    source_banned   text        NOT NULL,
    source_muted    text        NOT NULL,
    source_offences integer     NOT NULL,
    imported_at     timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX imports_once ON imports (lower(source_server), source_account) WHERE outcome = 'imported';

CREATE TABLE import_leftovers (
    import_id    bigint NOT NULL REFERENCES imports ON DELETE CASCADE,
    source_table text   NOT NULL,
    row_data     jsonb  NOT NULL
);
CREATE INDEX import_leftovers_import ON import_leftovers (import_id);

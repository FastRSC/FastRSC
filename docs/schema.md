# The schema, redesigned

A design, measured and decided (§5), built on branch `schema-build` (§4 steps 1 to 9 and 11; step 10's replays are the
lead's check before the merge). The user's brief: "redesign our database schema
to actually be efficient and sane. There is no reason to copy upstream their database schema, in fact, we explicitly dont
want to … us being multi world and realm changes things a lot. And we're in postgres, so we should keep its quirks in
mind. we havent yet gone live, so you can just refactor freely with no worries for migrations."

What it serves: design §1's target (two realms of five worlds of 2,000 players, one Postgres on an i5-6600K with 16 GB)
and §7's rule that the store be much faster than upstream's, while every player sees upstream's bytes. Inputs:
- `docs/account-changes.md` (branch `account-changes`), with the user's decisions: one rank per identity, bans and mutes
  on the identity with no realm scope at all, and a staff index over every identity;
- `integrity` (`docs/item-integrity.md`): joint saves, link saves, hand-over rows (V13);
- `build1`: shared IP sanctions (V12), staff orders on the bus.

§1 to §3 measure the prototype, `new.sql`, which `V1__schema.sql` was made from (§4 step 1). The bench,
`tools/schema-bench/` (§6), builds and measures the schema the migrations make.

**In short.**
- **What is wrong.** A save's WAL is full-page images (85% on main's schema): after each checkpoint the first change
  to a page logs all 8 kB of it, and a save changes a page in each of two to six tables, plus their primary keys
  whenever the update leaves its page, plus a sessions page for the check. A list stored a row per element is rewritten
  row by row when it shifts: an item eaten is 22 dead tuples, a withdrawal from a bank of 1,200 is 1,196 dead tuples
  and 483 kB of WAL. About 200 rows a character, 385 MB for 20,000. Account state (rank, mutes) rides in every save. The
  game logs are a durable commit each batch into name indexes written at random, 0.42 MB/s of WAL at the target, more
  than half the saves', kept for ever.
- **The design.** The account row holds everything account-level, and no save touches it. The character is one row of
  arrays rewritten in place, a heap-only update with the changing columns last; the bank is a second row. The session
  check is a token (`holder`) on the character's row instead of a lock of the session row each save, with a save
  sequence that makes a lost lazy commit exact to find. The game logs are one table partitioned by day, lazily committed
  once a second, BRIN-indexed, kept for ever unless an operator sets a number of days. Plus four Postgres settings:
  `wal_compression = lz4`, a 15-minute checkpoint, lz4 TOAST, 512 MB of shared buffers.
- **Measured** on one scratch Postgres with main's own writer against the prototype's, the same 20,000 characters and the
  same saves: a save writes 2.2 times less WAL, 2.3 times fewer full-page images and table pages, 3.6 times fewer dead
  tuples, and uses a third less of Postgres's CPU; its p99 is 2.3 to 2.7 ms against 17 to 48, and the lane allocates a
  third. With the settings too, a save is 1.15 kB of WAL against main's 7.0 today (2.1 with the settings alone). At
  the target: WAL 1.13 MB/s to 0.24 (97 GB a day to 21, the replica's archive 1.5 TB to 0.3), checkpoint writes
  0.38 MB/s to 0.04, Postgres 0.14 cores to 0.09, dead tuples 44,000 a minute to 12,500. The login's read is 0.23 ms
  against 0.53 at the median.
- **What it does not buy:** players. Postgres was 0.07 of r4's 2.44 cores; the schema frees under 3% of the budget of
  two cores, 400 to 500 players.
- **The build** lands after integrity (build1 is on `main`), with account-changes' steps 1 to 4, in about 2 to 3 weeks
  (§4). Nothing a player sees changes. §5 records the decisions.

## 1. What is wrong today

### 1.1 How it was measured

One scratch Postgres 18.6 (zonky's binaries, the tests' and the benches'): `shared_buffers` 512 MB, `synchronous_commit`
on, `fsync` and `full_page_writes` on, data checksums on (initdb's default from 18, so Debian's clusters have them too),
`wal_compression` off, as the bench and `deploy/postgresql.conf` have them; on the data volume, the box shared with other
agents (load 12 to 20). Each schema in a database of its own on that server:
- **old**: main's V1 to V12 (`866215d9`, build1 merged) and integrity's V13, written by main's own code. The bench links
  main's deployment jar (`02185ff`, whose `Writes` and `PgCharacterStore` build1's merge left as they were) and calls
  `Writes.add` and `Writes.flush` with `PgCharacterStore`'s session check, as `PgCharacterStore.commit` runs them, and
  `PgCharacterStore.readCharacter` for the login's read;
- **new**: the prototype, written by the bench's prototype of the new store (`NewWrites`);
- **rows**: the prototype with the bank as a row per slot instead of a row of arrays.

**The characters** are the persistence bench's (`docs/persistence-bench.md`, The accounts): 18 skills, 20 to 30 inventory
items with the first four worn, a bank of 40 to 160, 20 cache keys of all four types, 6 to 18 quests, 3 to 12 kill
counts, up to ten friends and two ignores; 20,000 of them, the target's ten worlds. 200 more have banks of 1,200.

**The saves** follow one model of play, seeded by character and save, so every schema writes the same changes: 35% of
characters walk and chat, 30% gather and bank, 20% fight and eat, 10% thieve, 5% quest and trade. At intensity 1 a save
changes about as many rows of main's schema as the persistence bench's saves did (§1.2, the last paragraph); intensity 3
is a busier world. Each character saves once an interval, the interval's saves spread evenly, on 80 lanes (eight a
world), each lane committing what waits in it as one transaction, lazily, as main's store does.

**Time is compressed tenfold.** A save every 30 s and a checkpoint every 30 s stand for the Radium realm's 300 s
autosave and Postgres's 5 min checkpoint, so each character saves once a checkpoint, as live; 20,000 characters then save
660 times a second. Per save, every count is the live one; per second, divide by ten. The check: main's schema at
intensity 1 writes 4.66 MB of WAL a second, 0.47 divided by ten, and the r4 run of the full target (the perf branch's
store, no game logs, 75 saves a second) measured 0.49 MB/s (`perf/i5-r4-both-perf-final`). The deployment's cabbage
realm saved every 60 s on Cabbage's conf, five times a checkpoint: measured as its own case (§3.3). On Coleslaw's conf
it saves every 240 s (`deploy/kimchi.conf:29`), between the two cases.

Postgres's counters before and after each run: the WAL by its insert position; full-page images and records from
`pg_stat_wal` and `pg_walinspect`; `pg_stat_io`'s bytes written to relations and to the WAL; `pg_stat_user_tables`
(updates, heap-only updates, updates to a new page, deletes, dead tuples, autovacuum runs); `pg_stat_statements`; every
Postgres process's CPU from `/proc`. Each writer flushes its statistics before a reading (`pg_stat_force_next_flush`).
A lane's JVM allocation and CPU are `ThreadMXBean`'s over its writes. Every run starts on a fresh copy of the seeded
database (`CREATE DATABASE … TEMPLATE … STRATEGY FILE_COPY`) after a checkpoint.

### 1.2 A save, kind by kind

200 characters a kind, each on pages of its own (every hundredth of the 20,000; the banks of 1,200 their own 200),
one durable transaction a save, autovacuum off and the tables vacuumed before each kind (`SchemaBench.micro`). "After a
checkpoint" is the save's cost when its pages are first changed since the checkpoint, the Radium realm's case;
"pages already dirty" is the same kind again before the next checkpoint, a save's records alone. Statements count every
one but `BEGIN`, `COMMIT` and `SET`, the foreign keys' checks included.

| Save | main: WAL after a checkpoint | its full-page images | WAL, pages already dirty | statements | dead tuples | new: WAL after a checkpoint | its images | WAL, pages already dirty | statements | dead tuples |
|---|---|---|---|---|---|---|---|---|---|---|
| nothing changed (the stamp) | 20.9 kB | 2.69 | 308 B | 2.0 | 1.0 | 7.6 kB | 1.26 | 191 B | 1.0 | 1.0 |
| the tile only | 6.7 kB | 1.00 | 342 B | 2.0 | 1.0 | 7.6 kB | 1.07 | 199 B | 1.0 | 1.0 |
| one inventory slot's amount | 22.1 kB | 2.90 | 804 B | 3.0 | 2.0 | 7.6 kB | 1.06 | 675 B | 1.0 | 1.0 |
| an item eaten (slot 4 of the inventory removed) | 29.4 kB | 3.13 | 3.9 kB | 4.6 | 21.9 | 7.6 kB | 1.06 | 801 B | 1.0 | 1.0 |
| one skill's experience | 21.4 kB | 2.85 | 577 B | 3.0 | 2.0 | 7.6 kB | 1.06 | 267 B | 1.0 | 1.0 |
| a fight (four skills, hits, a kill count, an item eaten) | 45.6 kB | 5.69 | 3.6 kB | 6.6 | 22.9 | 7.6 kB | 1.06 | 923 B | 1.0 | 1.0 |
| one cache key | 20.2 kB | 2.71 | 581 B | 3.0 | 2.0 | 7.6 kB | 1.06 | 1.2 kB | 1.0 | 1.0 |
| one quest stage | 15.7 kB | 1.98 | 534 B | 3.0 | 2.0 | 7.6 kB | 1.06 | 1.0 kB | 1.0 | 1.0 |
| a friend added | 30.5 kB | 3.82 | 1.9 kB | 10.5 | 5.7 | 22.0 kB | 3.08 | 576 B | 3.0 | 1.0 |
| one bank slot's amount, bank of 40 to 160 | 15.2 kB | 2.02 | 490 B | 3.0 | 2.0 | 14.9 kB | 2.07 | 334 B | 2.0 | 2.0 |
| a deposit (10 slots out, 10 stacks up), bank of 40 to 160 | 27.3 kB | 3.31 | 1.8 kB | 4.0 | 21.0 | 14.9 kB | 2.08 | 446 B | 2.0 | 2.0 |
| a withdrawal emptying bank slot 5, bank of 40 to 160 | 56.1 kB | 4.37 | 19.7 kB | 5.7 | 89.2 | 14.9 kB | 2.06 | 1.1 kB | 2.0 | 2.0 |
| one bank slot's amount, bank of 1,200 | 17.2 kB | 2.72 | 925 B | 3.0 | 2.0 | 20.2 kB | 1.54 | 9.0 kB | 2.0 | 2.0 |
| a deposit, bank of 1,200 | 28.4 kB | 3.08 | 3.3 kB | 4.0 | 21.0 | 20.6 kB | 1.57 | 9.0 kB | 2.0 | 2.0 |
| a withdrawal emptying bank slot 5, bank of 1,200 | 483.2 kB | 16.44 | 341.6 kB | 15.0 | 1,196 | 20.3 kB | 1.58 | 9.2 kB | 2.0 | 2.0 |

Which pages each dirtied (`pg_get_wal_block_info` over the kind's 200 saves, `micro-3.txt`): on main, the sessions page
of the check (150 pages for the 200 characters), the characters page, and for each child table changed its heap page and,
when the update could not stay on its page, its primary key's page; a friend added also the identity's page, which the
foreign key's lock dirties. On the new schema, the characters page; the bank's page or its TOAST chunks; a friend
added, the account's page and the friend index's. Two of main's rows are the seed's doing: "nothing changed" came first,
on pages the seed filled, so each update moved its row and wrote three index entries; "the tile only" then found those
200 rows moved onto 9 pages together, so it imaged one page for many characters. The steady state between them is the
stream's (§3.2).

The new schema's cost is flat: a save that changes only the character's row costs one page whatever changed in it.
Main's grows with the tables a save touches and the rows a list's shift moves. The one kind where the new schema writes
more is one slot of a bank of 1,200: its arrays are rewritten whole where main updates one row, 20.2 kB against 17.2
after a checkpoint and 9.0 kB against 925 B on dirty pages. A deposit there is still cheaper (20.6 against 28.4 kB), and
a shift 24 times cheaper.

**The bank as rows** (the `rows` variant, the same saves): one slot's amount 22.6 kB after a checkpoint, a deposit
27.3 kB, a withdrawal that empties a slot 56.2 kB and 89 dead tuples at 160 slots; 18.3, 23.1 and 460.2 kB at 1,200.
The arrays are cheaper in every kind but a single slot of a bank of 1,200.

**The play model against the persistence bench.** Rows a save of main's schema, main's own persistence bench at its
300 s window (`perf/persist-store-300s`, `statements.tsv`) against the stream at intensity 1 (`runs-2121.txt`): item rows
upserted 1.19 against 1.63, deleted 0.45 against 0.21, skills 0.36 against 0.42, cache keys 0.53 against 0.50, quests
and kill counts 0.79 against 0.33. Intensity 3 is two to three times main's bench in every table.

### 1.3 The save's WAL is full-page images

After a checkpoint, the first change to a page writes the whole page to the WAL (`full_page_writes`, which crash
safety needs), about 8 kB, however few bytes changed. When each character saves about once a checkpoint, as the
Radium realm does (300 s against 5 min), nearly every page a save dirties is a first change. So the WAL is pages,
not rows. On the save stream at the persistence bench's mix (§3.2), by `pg_walinspect`:

| WAL of the stream, 180 s | main's schema | new |
|---|---|---|
| In all | 850 MB | 396 MB |
| Full-page images | 723 MB (85%) | 292 MB (74%) |
| of which index pages (`Btree`) | 219 MB | 14 MB |
| of which hint bits (`XLOG`, `FPI_FOR_HINT`, data checksums) | 269 MB | 134 MB |
| Records | 127 MB | 104 MB |
| Pages imaged a checkpoint, about | 15,000 | 6,000 |

Main's save dirties a page in every table it changes and, wherever the update cannot stay on its page, one in that
table's primary key; and a sessions page for the check. The new save dirties the character's page, and the bank's when
the bank changed. Its floor is the character table's size: 20,000 characters on about 5,000 pages image about 5,000
pages a checkpoint, which only fewer pages (denser rows), compressed images (`wal_compression`) or fewer checkpoints
lower (§3.3).

Main's index images come from its non-HOT updates and inserts (§1.4). A hint-bit image is a page whose first change
since the checkpoint was a read setting its tuples' hint bits; the write that follows needs no image of its own, so
these replace update images rather than add to them.

### 1.4 Dead tuples and bloat

A list stored a row per element is rewritten row by row whenever it shifts. An item eaten from slot 4 of 28 moves every
item after it up a slot: 23 rows upserted and the last deleted, 21.9 dead tuples (§1.2). A withdrawal that empties a
bank slot moves every slot after it: 89 dead tuples at a bank of 160 and 1,196 at 1,200, 483 kB of WAL. A friend list
that changes is deleted and inserted whole (`Writes.java:146-159`). And `character_items`' pages are full, so half of its
updates cannot stay on their page.

The save stream (§3.2), 180 s at 660 saves a second:

| Table (main) | Updates | Heap-only | Moved to another page | Deletes | Dead tuples a minute |
|---|---|---|---|---|---|
| `character_items` | 149,717 | 73,395 (49%) | 76,322 | 25,156 | 57,587 |
| `characters` | 120,000 | 109,240 (91%) | 10,760 | | 39,517 |
| `character_cache` | 59,888 | 50,462 (84%) | 9,426 | | 19,722 |
| `character_skills` | 50,676 | 40,106 (79%) | 10,570 | | 16,688 |
| `character_progress` | 33,452 | 19,775 (59%) | 13,677 | | 11,016 |
| `identity_friends` | | | | 5,757 | 1,896 |
| All | | | | | 146,426 (3.71 a save) |

| Table (new) | Updates | Heap-only | Moved to another page | Deletes | Dead tuples a minute |
|---|---|---|---|---|---|
| `characters` | 120,000 | 116,924 (97%) | 3,076 | | 39,517 |
| `character_banks` | 4,851 | 4,828 (99.5%) | 23 | | 1,597 |
| All | | | | | 41,114 (1.04 a save) |

Every update moved to another page writes an entry into each of its table's indexes and leaves a dead index entry for
vacuum; main moved 120,755 rows in the run against the new schema's 3,099. At the target's 200 saves a second (§2.2),
main makes about 44,500 dead tuples a minute and the new schema about 12,500, nearly all of them heap-only versions
that the next save of the page prunes without vacuum.

**Vacuum's own images.** A vacuum pass over a table after a checkpoint images every page it changes. In the new
schema's calibration run, one autovacuum of `characters` at the scale factor first tried (0.02) wrote 21.6 MB of
images (3,598 pages, `PRUNE_VACUUM_SCAN`): the hot table's autovacuum is set rarely (§2.2), since its pruning on access
already reclaims each page's dead versions.

### 1.5 Width, rows and indexes

The seeded databases, 20,200 characters (200 with banks of 1,200), after `VACUUM`:

| Table | main: rows | heap + indexes | new: rows | heap + indexes |
|---|---|---|---|---|
| characters' items (inventory, equipment, bank) | 2,733,139 | 157 + 83 MB | (in `characters`) + 20,200 banks | 25 + 0.6 MB (banks) |
| cache | 404,000 | 25 + 24 MB | (in `characters`) | |
| quests and kill counts | 391,440 | 20 + 13 MB | (in `characters`) | |
| skills | 363,600 | 18 + 12 MB | (in `characters`) | |
| characters | 20,200 | 3.5 + 1.7 MB (3 indexes) | 20,200 | 40 + 1.4 MB (2 indexes) |
| friends and ignores | 120,145 | 7.1 + 4.4 MB | 120,145 | 7.1 + 6.8 MB |
| identities or accounts, sessions, settings | 60,600 | 4.2 + 3.2 MB | 40,400 | 4.0 + 2.8 MB |
| The database | | 385 MB | | 97 MB |

About 200 rows a character on main against 7, each row with its 24-byte header and 4-byte line pointer and an index
entry of 16 to 24 bytes: some 10 kB a character in headers and index entries alone. A character's new row is 1,486 bytes
on average with the cache keys by id (1,826 with them by name), at most 1,640: the cache 396, the inventory 336, the
skills 279, quests and kill counts 239, about 440 of it the twenty arrays' headers. Four rows share a page at
fillfactor 75 (3.995 measured). A bank row is 997 bytes at 40 to 160 slots (99 on average) and 8,865 at 1,200, out of
line and compressed.

Write amplification, the stream at the bench's mix: main changes 4.2 rows a save (inserted, updated and deleted, its
characters' rows included), of which 1.0 is moved to another page with an entry into every index; the new schema
changes 1.06 rows, 0.03 moved.

The working set shrinks with it: at 20,000 characters the new tables are 97 MB against 385, so 512 MB of shared buffers
hold every online character with room for the logs and the bus, where today's 1 GB (`deploy/postgresql.conf`) was sized
for the old (§3.6).

### 1.6 The login's read

Main's login read is already one statement (`PgCharacterStore.READ`, `loadForLogin`): the identity, the session, the
bans aggregated from `sanctions`, the character's head, and a `LATERAL` sorted `array_agg` over each of nine child
tables. For a character of the bench's shape that is about 200 rows by nine index scans: 37 buffers (`EXPLAIN (ANALYZE,
BUFFERS)`, 33 hit and 4 read), 0.39 to 0.42 ms of execution. The claim then locks the session and, when the session
moved since the read, reads it all again. A first login in another realm writes the character through every child
table. §3.4 has the new read beside it.

### 1.7 Hot and cold tables

| Table | Today, written by | New |
|---|---|---|
| `characters` | every save (the head and its stamp, `group_id` with it) | every save, the only table most saves write |
| `game_sessions` (`sessions` before V23) | every save: the check's row lock, a WAL record and a page each | claims, releases and reaps only |
| `character_items`, `_skills`, `_cache`, `_progress` | most saves, a row per element changed and every row after a shift | gone: arrays in `characters`; the bank in `character_banks`, when it changed |
| `identity_friends`, `identity_ignores` | a changed list deleted and inserted whole | an entry when it changed |
| `identities` | registration and renames, and every friend row inserted (its foreign key's `KEY SHARE` lock on the identity's row writes a lock record and dirties its page) | registration and account changes, and a friend entry added (the same lock) |
| `worlds` | every heartbeat, a durable commit | every heartbeat, lazy |
| `bus_head` | every bus write | the same |
| game log tables | a durable commit for each batch as soon as rows wait (`GameLogWriter.run`), about six a second a world at main's persist bench, into two to four btree indexes each | a lazy commit a second a world into one table with a BRIN |
| imports, clans, auctions, sanctions | rare | rare |

### 1.8 The bus, presence and the game logs

Main's persistence bench (`scratch/integrity/perf/persist-main`, main at `02185ff`, one world of 2,000, its 300 s
window, `statements.tsv` and `report.md`):

| Per second, one world | |
|---|---|
| Commits | 18.3: saves' transactions 8.4, login reads and claims 2.6, the heartbeat 1, game log batches the other 6.3 |
| WAL written / fsynced (`pg_stat_io`) | 183 kB in 11.2 writes, each a flush, for 90.8 kB of WAL: each durable commit rewrites the partly filled WAL page |
| Game log rows | 28: chat 26.5, generic lines 1.3, trades 0.6 (the walk-and-chat sample talks often) |
| Game logs' WAL | 9.3 kB, a tenth of the WAL, in a third of the commits, each waiting for its flush; on tables minutes old, whose name indexes were still small (four hours of rows make it four times that, §3.5) |

Each game log batch is a durable transaction of its own (`PgCharacterStore.gameLogs`, `db.tx`), as soon as a row waits
(`GameLogWriter.run`), into tables indexed on `lower(sender)`, `lower(reciever)`, `lower(player1)`, `lower(player2)` and
`time`: every line inserts into two to four btrees, the name indexes at random leaves. They have no retention, so a
year is a year of rows and indexes, which vacuum must go on freezing as they grow.

The bus is small beside it: at r2 (five Uranium worlds, the bench's relogins at 0.44 a second a world,
`perf/i5-r2-uranium5-perf-6`), 10 messages a second, 5.8 writing transactions (each `UPDATE bus_head`, the inserts and a
`NOTIFY`) and 5.5 presence rows upserted or deleted, for the five worlds; its reads are index range scans of a few rows.
`bus_messages` has a btree on `posted_at` that only the prune and the lag gauge read. Presence (`bus_state`) is a row a
player, rewritten at each change. The heartbeat is a durable commit a second a world.

### 1.9 What else is upstream's habit, not a design

- **Account state on the character.** `characters.group_id` is a realm character's and every stamped save writes it
  (`Writes.java:103`, :126); the mutes are cache rows of each realm's character (`AccountRows.putCache`), written back
  by its holder's save. `docs/account-changes.md` §2.4 has the full list; the user's decisions put them on the identity.
- **Realm names as text keys** on every character, auction and session-adjacent row, and in `characters_realm`'s index.
- **Three clocks without a rule:** game seconds (`created_at`, `last_login`, the logs' `time`), epoch milliseconds
  (`sanctions.until_ms`, `imports.exported_at`) and `timestamptz` (`heartbeat`, `posted_at`), the same kind of value
  under each name.
- **Upstream's column names kept for upstream's tools** (`reciever`, `player1_items`, `staff_x`), which fastrsc's
  operators do not run.
- **Seven log tables** shaped as upstream's, each with its own indexes on `lower(name)`, none with a retention.
- **Per-row upstream layout of lists**: a container slot, a skill, a cache key, a quest or a friend is a row, so a list
  that shifts (an item eaten, a stack withdrawn, a friend list changed) is rewritten row by row, and a friend list is
  deleted and inserted whole (`Writes.java:146-159`).

## 2. The new schema

### 2.1 Rules

1. **Ownership is a table's.** Deployment, account, character, realm, deployment-wide state and logs are separate tables;
   no table holds two owners' state, so no writer rewrites another's.
2. **One row per hot thing, rewritten in place.** What a save writes for one character is one row, a heap-only update:
   one page dirtied, no index touched. The bank, which changes less and weighs more, is a second row. Lists are arrays
   in that row, in their order, not a row per element.
3. **The save never writes account state** (`docs/account-changes.md` §4.5), and never locks the session: it checks a
   token on the character's own row (§2.3).
4. **One clock rule.** A time a world stores is the wall clock's (design §2: the game clock, which times only what
   elapses within one world, never reaches a row) and is `bigint`: wall seconds (`_ws`) or wall milliseconds (`_ms`),
   which must round-trip exactly and replay deterministically, a replay's wall clock being the recorded one. A stamp of
   the database's own clock is `timestamptz` (`now()`).
5. **Narrow keys:** a realm is `smallint`, a character and an account `bigint` identity columns, a cache key a `smallint`
   id. A value the engine holds as `int` is `integer` in the table, never narrower, and an IP is `text`, so no save can be
   refused by a type the engine does not share (`docs/item-integrity.md` §14.4 lists such refusals as the one way a
   save fails).
6. **A log is not a record.** What upstream's lossy logger writes (chat, private messages, trades, generic lines, the
   live feed) and its drop logs go to one table partitioned by day, without waiting for the flush; a retention, where one is set,
   drops days. What staff or the
   integrity rules depend on (account changes, hand-overs, abuse reports) is a durable row in the
   transaction of what it records.
7. **Each table says how it is vacuumed and filled** (fillfactor, autovacuum), from what writes it.

### 2.2 Tables

The full DDL is `backbone/src/main/resources/fastrsc/backbone/db/V1__schema.sql`, made from the prototype. By layer: who writes each table, how often, in which transaction, and
what Postgres does for it. Rates are the target's with the deployment's confs: 10,000 authentic players saving every
300 s and 10,000 cabbage players every 60 s, 200 saves a second, and a login or a logout a second or two a world.

**Deployment**

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `realms` | `id smallint`, name (`radium`, `kimchi`; V20 renamed `authentic` and `cabbage` to them in place); the character a registration there makes (V14: `new_x`, `new_y`, `new_level`, `new_xp`, from the realm's conf, null until a world of it has booted) | a boot's declaration; each world's store at boot writes the new character, moves every character there never logged in to its tile, then makes it for every account without one in the realm, in one transaction | the boot's own, the row locked, so an account made meanwhile is either seen by it or sees the new character (`FOR SHARE`) | every realm column is this `smallint` |
| `worlds` | number, realm, name, instance, up, heartbeat, booted_at, bus_batch, clan_item | each world's heartbeat, once a second (10/s); each bus batch and clan write its world sends, its number; a boot, a reap, a stop | the beat alone, not waiting for the flush (a lost beat is a second older, against a 30 s expiry); a bus batch's or clan write's number in its own transaction; a reap with its sessions, durable | fillfactor 50: every beat and every number a heap-only update on its own page |

**Account** (the identity: one per username, every realm)

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `users` (V13) | the person (`docs/2026-11-27-users-and-accounts.md`): label, its handle (V21: 8 random base32 characters, unique, what the staff pages name it by), rank, the end of the ban, the mutes (V23: `mute_until_ms` and `global_mute_until_ms`, -1 for good, 0 none, else the end in wall ms; `shadow_mute`; each null where never set, as upstream's offline mutes tell a key never stored from 0) and `map_hidden` (`::mapoptout`), upstream's game password and legacy salt every account of theirs logs in with in game (`''` while none is set; the world's own login, registration and change keep and check it, no website flow sets or shows it), created, the online limit an admin set (null: the policy's, V16), when its bucket of website account creations is full again (`create_bucket_full_ms`, V16) | a provider's first sign-in, a registration or import (a user per account), the tools; account changes of any of its accounts (`AccountRows.change`: rank, ban, mutes, password); the online limit; each account made on the website (the bucket, under the row's lock) | the change's own, durable, row locked `FOR UPDATE` before its accounts' rows | small; read joined to `accounts` by every login and every world's boot |
| `user_logins` (V13) | a provider's subject of a user's: provider, subject, the username, display name and avatar as given, linked, last used | a sign-in (its names and last use), an admin's link or unlink | the sign-in's own; the link's with its staff row | unique `(provider, subject)` and `(user_id, provider)`; `lower(username)`, `lower(display_name)` for staff's search |
| `signup_policy` (V13) | one row: the default online limit (100, V16), whether making an account on the website needs a linked login, and that pace: `create_burst` (100) at once, one back each `create_refill_seconds` (600) (V16) | the operator (`UsersCli policy`) | its own, with a staff row | |
| `accounts` | username, base-37 hash, its user, version, former name (upstream's `players.former_name`: the one former name the game sends beside the name, to a 235 client's friend list and private messages, and a login by `$` and the name finds, which a rename sets by its kind, `MySqlGameDatabase.java:179-221`: the old name, `$` and the old name, none, or the one before kept), `rename_required`, created and the creation IP, which are its characters' too (every way a character is made makes it with its account's; V23); the rank, ban, mutes and password are its user's (V13) | registration, the website, the tools and imports, each with the account's character in every realm (`PgCharacterStore.newCharacters`); account changes (`docs/account-changes.md` §4.2), each with `version + 1`, every account of the user's: rare. Never a save | the change's own, durable, row locked `FOR UPDATE` after its user's | about 100 bytes, since every world's boot reads every row; unique `lower(username)` and `username_hash`, `(creation_ip, created_ws)` for registration's limit, `user_id`, `(created_ws, id)` for the staff pages' list of a realm's characters newest made first (V23) |
| `account_former_names` | upstream's former_names: every rename's old name, its kind, when, by whom and why, in order. The history, beside `accounts.former_name`'s current one, which it cannot stand in for: the kinds that keep the name before or clear it, and an import's `players.former_name` with no history row, leave the two apart. A name here is kept from new accounts | renames, imports | the rename's | `lower(former_name)` for the login by a name taken from its account (kinds 1 and 3), the website's names check and the staff pages' filter |
| `account_friends`, `account_ignores` | an entry per (account, the other's hash): ord, names; an ignore per (account, the other's hash, `nth`, which of the list's entries of that hash it is, as upstream's list may name one twice): ord, former hash | the holder's save, only the entries that changed (a friend or an ignore added is one insert; an ignore's ord never changes while it stays, an entry added going after every other and one taken off leaving a gap, so a place that moved up writes nothing), matched by hash, so an entry a rename moved is never put back; a rename, the entries of its hash, in place | the save's; the rename's | an index on `hash` for the rename; the foreign key's `KEY SHARE` lock dirties the account's page (§1.2: a friend added dirties three pages) |
| `game_sessions` (V23, `sessions` before) | the live claim of each account's game session, the dupe guard: epoch, world, instance, claimed_at, and the session token that opened the current epoch (`token_hash`, null for a login no token opened) | claims, final saves' releases, reaps: one each a login and a logout; a claim of a login a session token opened sets `token_hash`, and every statement that moves the epoch on clears it | the claim's one statement, which counts the user's sessions held by live worlds under a per-user advisory lock (`online_admits`, V16); the token's write in the transaction that moves the token's expiry, only while the token still opens the account; the final save's; the reap's | fillfactor 80. The partial index on held sessions makes each claim and release a non-HOT update, two index entries a login: nothing at login rates. A partial index on `token_hash` where set, which a revocation and a world's keep-open read. No save touches it (§2.3) |
| `staff_actions` | an account change's row: account, version, world, issuer and the issuer's account (`issuer_id`, `V7__staff_reads`) and user (`issuer_user_id`, V13), the user a row is about (`user_id`, V13: a login linked, an online limit set, a lookup), action, detail (`jsonb`: each action's fields); a staff read's (`staff_read`: the read, its arguments and counts, the session and address) | each account change; each staff read, one a call | the change's; the read's own, before its answer is given | partitioned by month; `(account_id, at)`, `(issuer_id, at)` |
| `staff_rules` | a staff capability's least group where the deployment moves it from `StaffRules`' default (`see_private`, `audit_all`, …) | the operator, by hand | | read by the staff reads at every call and each world at its boot |
| `website_sessions` | a website session, a user's: id, the token's SHA-256, the user, and the provider's login it signed in with (`login_id`, so an unlink ends it), none for one the operator minted (`UsersCli session`), which holds until `operator_until_ms` however it is used (`V24__operator_sessions`); whether its rank was staff (under the staff rules) at the login, made, last used, ends (ms), address, User-Agent (`V2__map_sessions`, renamed by `V9__website_sessions`) | the admin module: a sign-in, its renewal (at most once a minute a session), its end, a user's every session at once | the API's own, one statement each | unique on the token's hash; `user_id`, `expires_ms`; expired rows deleted at each sign-in, each with its end staff row |
| `session_tokens` (V23, `login_tokens` before) | the credentials that open game sessions: a login token (`docs/2026-11-27-users-and-accounts.md`, Login tokens): its SHA-256, kind (`browser`; `launcher` or `runner`, V18: a launcher's or runner's session, no account and no realm, with an id, a label and the last address), its handle (V21: 32 random hex characters, unique, what the account page names a launcher's or runner's session by), account, user, realm (null for every realm), the website session that minted it, made, last used, until when it opens a login and how long each use keeps it open (ms, the database's clock) (`V15__login_tokens`) | the website, a row each time the Play now frame loads for a signed-in user, and once per sign-in of a launcher or runner (`/api/launcher/token`); a world's claim of a login it opened (refused once the row is gone; with the game session's `token_hash` in one transaction), its once-a-minute keep-open of the launcher and runner tokens of logins it holds, and that login's logout move its expiry; a logout, the minting session's end (cascade), the user's revocation of a launcher's or runner's session and a trigger on `users` (a game password written, a ban) delete | the mint's own; the claim's a statement after it; the logout's release transaction; the login's account read looks it up by hash in its one statement | the hash; `account_id`, `user_id`, `website_session`; `machine`; a user's expired browser rows no world holds a login of deleted at each mint; lapsed launcher and runner rows no world holds a login of deleted at each device code |
| `launcher_grants` (V18) | a launcher's or runner's sign-in waiting (`docs/launcher.md` §4.3): its device code's SHA-256, its kind, the user (once approved), the user code, the label, the lookups of the user code, the address that asked, made, its end (10 minutes), its last poll | `/api/launcher/device` makes one; `/api/launcher/link` counts a lookup (past 5 it deletes the row) and approves; the poll that takes it deletes it; a ban deletes the user's | each call's own | the hash; `user_code` (unique); `user_id`; lapsed rows deleted at each device code |

**Character** (one per account per realm, written by the world holding its session)

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `characters` | holder, `save_seq`, the head, appearance, settings, iron man, the cache (key ids, types, values), quests, kill counts, equipment, inventory, skills, counts, tile, `saved_at`, and last the login's time and IP | every save (200/s), the claim, the final save, a reap | the lane's group transaction (integrity's joint and link saves included), lazy for autosaves | heap-only updates: fillfactor 75 (four rows of about 1.5 kB a page, one row's room free), two indexes, on columns no save changes. The columns every save changes come last, so an update on a page already dirty since the checkpoint logs a few hundred bytes (prefix and suffix compression of a same-page update). The login's time and IP, which the first save after each login changes, come after them (`V4__login_columns_tail`): that save logs 95 bytes instead of the whole row's 1,149 (the production host's 4,145 characters, pages already dirty). Autovacuum at a scale factor of 0.5: on-access pruning clears each page's last dead version, and vacuum would only dirty every page again |
| `character_banks` | `item[]`, `amount[]`, `noted[]` in slot order | a save whose bank changed | the same | fillfactor 80. Past about 2 kB (about 220 slots) the arrays are compressed and stored out of line (TOAST), so the rows sharing its page stay small. Rewritten whole: a withdrawal that moves 150 slots up costs what one slot's change does |
| `character_presets` | a row per preset: inventory and equipment arrays | a save whose presets changed, on `want_bank_presets` worlds | the same | |
| `cache_keys` | `id smallint`, name | a key new to the deployment | the save that first writes it | each world keeps it in memory; a character's row holds two bytes a key instead of its name |

**Realm** (every world of the realm serves its auction house, `docs/auction-house.md`)

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `auction_book` | the realm's next listing and claim ids, one past the largest ever given | the first operation that gives an id, then each sale and each claim made | the operation's, under its row's lock | |
| `auctions`, `auction_claims` | upstream's auctions and expired_auctions, by realm and the game's id; seller and claimant by character id; a version counting each row's changes | each listing, purchase, cancel, collection, removal and return | the operation's with its character (D-auction-operations), each row it decides on read `FOR UPDATE` | fillfactor 85; each world loads its realm's rows by the primary key at boot, then takes them from the bus |
| `auction_marks` | each character's last operation: the asking world instance and its key | each operation that writes a character | the operation's | read under the character's row lock to tell a lost answer landed |

**Deployment-wide**

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `clan_book`, `clans`, `clan_members` | as today, members by account | each clan op, about a thousand a second at most (`clan_book`'s lock) | the record's | unchanged |
| `ip_sanctions`, `ip_sanction_list`, `ip_sanction_imports`, `ip_sanction_versions` | build1's, the kind an enum, an end in deployment ms, a version per kind that every change of the kind bumps, clears and reloads among them (`docs/backbone.md`, Staff orders) | rare | the change's | |
| `filter_words`, `filter_word_imports`, `filter_word_versions` | the chat filter's lists, a row a line of upstream's files in the list's order (`position`), each word a data root's file has given them, a version per list that every change bumps (`docs/backbone.md`, Staff orders; V10) | a word command's sync, rare | the change's, with its staff row | `(kind, word)` for a removal's first row |
| `bus_head`, `bus_messages`, `bus_state` | as today | every bus write (a few to tens a second); presence at each change; a prune every 100 beats | the writer's, durable: a reader sees a commit before its flush, so a lazy bus write lost in a crash would be one other worlds had applied | `bus_head` fillfactor 10 (one row every writer rewrites); BRIN on `posted_at`, which rises with the id, instead of a btree; `bus_state` fillfactor 70 |

**Logs and records**

| Table | Holds | Written by, how often | Transaction | Postgres |
|---|---|---|---|---|
| `game_log_chunks`, read through the view `game_log` | a row a chunk: one world's lines of one kind and one UTC day, their columns as parallel arrays in the lines' order (wall second, actor and target as character ids, message, detail as `jsonb`: a trade's items and IPs, a drop's item, amount and NPC), the chunk's first and last wall seconds beside them; an array whose every line is NULL is NULL. `game_log` unnests them, a line a row, with a line's columns (`at_ws, world, kind, actor, target, message, detail`) and the line's `chunk`, `line`, `chunk_from_ws` and `chunk_to_ws`. The log is read through two functions the planner inlines: `game_log_between(from_ws, to_ws)`, the lines of those wall seconds (to `to_ws` not included), and `game_log_by_actor(x)`, one actor's lines; a read of the view by `at_ws` alone unpacks every chunk of its days | each world's log writer, a drain a second: a chunk a kind, one multi-row insert | its own connection, not waiting for the flush; a batch holding a staff row or a report waits | partitioned by day of game time, each day's `CHECK` on its last second so `game_log_between`, bounding `chunk_from_ws` and `chunk_to_ws`, prunes the days both ways; `toast_tuple_target = 128`, so a chunk's arrays go to TOAST compressed; the day being written has a BRIN on (from, to) and GINs with `fastupdate` on its chunks' actors and targets (§3.5); a closed day is packed again, a world and kind at a time in the lines' order, into chunks of up to 1,000 lines, and gets GINs on the chunks' actors and targets in place of the open day's, in one transaction; a day past `game_log_retention_days`, when it is set, is dropped, never deleted |
| `handovers` | integrity's | the taker's save | the save's | partitioned by month; indexes by `(giver, at)` and `(taker, at)`; a query by item scans the months it names |
| `abuse_reports` | upstream's game_reports, by character id | each report | its own, durable | |
| `login_nonces` | a 235 client's login nonces | each 235 login | the login's | the nonce is the key |
| `game_session_log` (V6 as `login_sessions`, renamed with its partitions by V23) | the login history: a row a game session, keyed by the world instance and its number in that boot; character, account and its user (V13), realm, world; the login's and the logout's wall ms; how it ended (`session_end`: logout, idle, client_timeout, connection_lost, kicked, banned, session_lost, error, server_stop, server_restart, unknown) with the caller's detail; the socket's address (`ip` text, and `net inet` where it is a literal) and port; TCP or WebSocket, TLS, a WebSocket's User-Agent, Origin and X-Forwarded-For as sent (never trusted); the protocol family, version, Android flag, a custom client's uid and map hash; reconnect and the login's answer; at login and at logout the tile, combat level, total level, coins, wealth at default prices and `total_played` | each world's history writer, a drain a second: a session's open at its join, its close at its final save (one insert when both fall in one drain) | its own connection, not waiting for the flush | partitioned by month of the login's wall ms (the worlds' upkeep, `Partitions`), a month dropped whole once its every row is older than `login_history_retention_days` when it is set; indexes by `(character_id, login_ms)`, `(account_id, login_ms)`, `(net, login_ms)`, `(user_id, login_ms)` where set, a GiST on `int8range(login_ms, logout_ms)` (who was online at a time) and a partial `(world, instance)` on the open rows; an instance's going down (`Deployment.down`: its stop, a reap, the next boot after a crash) closes what it left open as `server_stop` at its last heartbeat, `logout_estimated`, and each upkeep pass closes those of an instance no longer up; never read by the game (§3.8) |
| `login_refusals` (V6) | a refused login: the name as typed, the account of that name and the character the login read where there are ones, `login_refusal` (database_error, invalid_credentials, already_logged_in, client_outdated, ip_in_use, attempts_exceeded, banned, banned_permanently, world_full, members_only, not_accepting, other) and the answer's code, and the connection's and client's facts as `game_session_log` | the same writer, at the answer | the same | partitioned by month of wall ms; `(lower(name), at_ms)`, `(net, at_ms)`, `(at_ms, id)` |
| `imports`, `import_leftovers` | as today | the importer | the import's | |

### 2.3 The session check moves onto the character's row

Today every save locks its character's session row (`SELECT … FOR SHARE`, `PgCharacterStore.java:1536-1542`), which
writes a lock record and dirties a sessions page: a second page a save, a second full-page image after each checkpoint
(§1.3). In the new schema the character carries `holder`, the session epoch its holding world claimed, and 0 while no
world holds it:

| Step | Statement |
|---|---|
| Claim | the session row locked `FOR UPDATE`, the holder's liveness and this instance's tested, the epoch raised by one, and, in the same statement, `UPDATE characters SET holder = CASE WHEN realm = $realm THEN $epoch ELSE 0 END WHERE account_id = $account`: the claimed realm's character takes the epoch, the account's others in other realms lose any they had |
| Save | `UPDATE characters SET … WHERE id = $id AND holder = $epoch AND save_seq = $seq`: no row written means the session was lost (or the image is stale, below), and the store writes nothing else of that character; its row lock, held to the commit, is what keeps a claim from slipping in, as the session row's share lock does today |
| Final save | the same update setting `holder = 0`, the session kept; once its commit is answered, `UPDATE game_sessions SET world = NULL … WHERE account_id = $a AND epoch = $e AND world = $w AND instance = $i` in a transaction of its own that waits for the log, so no claim takes a session whose holder may still change its player (`docs/backbone.md`, Sessions) |
| Reap, take-over, clean stop (`Deployment` marking an instance down) | its sessions freed and, in the same statement, `UPDATE characters SET holder = 0` for each freed account whose holder was the freed epoch |
| Offline staff writes (integrity's F7, account-changes §4.10) | the session row `FOR UPDATE`, refused unless free, then the character written where `holder = 0`, and the epoch moved on |

The guarantees are today's: a save commits only while its world holds the epoch it claimed; a claim waits for a save's
commit (the character's row lock) and reads what it committed; a world reaped while partitioned finds `holder` 0 and
writes nothing. `ClaimRaceTest`, `PartitionTest`, `SessionsTest`, `BatchTest` and integrity's `JointSaveTest` must pass
unchanged.

**`save_seq`** rises by one at every save, and a save writes only where it is the image's. A commit whose outcome the
store does not know (a lazy commit before a crash, a connection lost at the commit: integrity's F4) is found exactly at
the next save, which then reads the row back and writes every column, where today integrity reads the character again
on a heuristic (`docs/item-integrity.md` §12, F4).

### 2.4 What Postgres does for it

| Feature | Where | Why, and the quirk it answers |
|---|---|---|
| Heap-only (HOT) updates, fillfactor | `characters`, `character_banks`, `game_sessions`, `worlds`, `bus_head`, `bus_state` | An update that changes no indexed column and fits on its page writes no index entry and leaves a dead version that the next access to the page prunes, with no vacuum. It needs free room on the page, which fillfactor reserves at insert time. Half of today's `character_items` updates are not heap-only (§1.4): its pages are full, so the update moves the row and inserts into its index |
| Same-page update compression | `characters` | A heap update whose new version lands on the old one's page logs only the bytes between the common prefix and suffix of the two (not under `wal_level = logical`, which logs the whole tuple: `deploy/postgresql.conf` keeps `replica`). The columns every save changes sit at the row's end |
| Arrays | containers, skills, cache, quests, kills | One value per list, bound from a Java array as it stands (pgjdbc's `setObject(int[])`); readable in SQL (`unnest`, `= ANY`), which `bytea` packing is not. A list's shift (an item eaten, a stack withdrawn) is one value changed, not every row after it |
| TOAST, `default_toast_compression = lz4` | `character_banks`, `game_log_chunks` | A bank past about 2 kB is compressed and stored out of line, and its row keeps an 18-byte pointer; an update that leaves the bank alone copies the pointer, not the bank. A log chunk's partition sets `toast_tuple_target = 128`, so the arrays of any chunk of more than a few lines are compressed together and stored out of line: a second's lines of one kind repeat their time, their actors and most of their text. zonky's binaries have only pglz; Debian's and PGDG's builds have lz4 and zstd, and Postgres 19 defaults to lz4 where it is built with it |
| A dictionary | `cache_keys` | Twenty cache keys by name were 396 of a character row's 1,826 bytes; by id they are 64 |
| Range partitions, `DROP` for retention | `game_log_chunks` (a day), `handovers`, `staff_actions` (a month) | A retention, where one is set, is a dropped file, not a `DELETE` that leaves dead tuples and index bloat; and no partition grows past a day's or month's size, so an anti-wraparound freeze scans one partition at a time, each frozen once soon after it closes |
| BRIN | `game_log_chunks (from_ws, to_ws)`, `bus_messages.posted_at` | A few pages for a whole partition, on a column that rises with the insert order; a log day's GIN on its chunks' actors is made only once the day is closed, so no log line dirties a random index page while it is being written. A small chunk can land in a gap an earlier page kept (the free space map), so a log day's block ranges overlap in time and a minute's read visits more ranges than a table of lines did (§3.5) |
| Per-transaction `synchronous_commit` | lazy autosaves (design §7), heartbeats, game logs | Today every game log batch and every heartbeat waits for the flush: at main's persist bench they are 40% of a world's commits (§1.8). Durable stay: final and forced saves, claims, account changes, the bus, clan ops, and a game log batch holding a staff row or a report. A lane's connection, and the game logs' own, starts lazy and a durable transaction says `SET LOCAL synchronous_commit = on`, so the common transaction makes no extra round trip; one method of the store decides |
| Autovacuum per table | `characters` 0.5; `character_banks` 0.05; the logs' partitions at the defaults, whose insert-triggered vacuum freezes a day as it fills | A heap-only table's pruning does vacuum's work, and each vacuum pass after a checkpoint is a full-page image of every page it touches (measured: one pass over `characters` wrote 21.6 MB, §1.4) |
| Identity columns | accounts, characters, records | `GENERATED ALWAYS`; the importer and tests use `OVERRIDING SYSTEM VALUE` where an id is given |
| Enums | `log_kind`, `handover_cause`, `sanction_kind` | Four bytes a row on tables that grow, readable in SQL; `ALTER TYPE … ADD VALUE` extends one. Cold tables keep `text` with a `CHECK` |
| Advisory locks | migrations (`Database.open`), the importer's account, partition maintenance | as today, and one for the world that makes tomorrow's log partition and indexes yesterday's |
| `LISTEN`/`NOTIFY` | the bus's doorbell | Only a doorbell, as today. A transaction that notifies takes a database-wide lock at its commit, so no save transaction notifies: account news no longer rides on saves (`docs/account-changes.md` §4.11) |
| Prepared statements | everywhere | One shape per statement: a save is one `UPDATE` a character, batched, whatever changed (unchanged arrays are `NULL` and `coalesce` keeps the stored value); a log batch is one multi-row insert, a chunk a kind. Today `reWriteBatchedInserts` makes a statement per batch size (six shapes of the items insert in one window), each planned apart |
| Data checksums | the cluster | On by default from Postgres 18. The first hint-bit change of a page after a checkpoint is logged as a full-page image (`FPI_FOR_HINT`). Kept: on a heap-only table that page is the one the save writes anyway, so it replaces the update's image rather than adding one |

### 2.5 Rejected

| Rejected | Why |
|---|---|
| The bank as a row per slot (the `rows` variant) | Measured (§1.2): a withdrawal that empties a slot moves every slot after it, 89 rows at 160 slots and 1,196 at 1,200 (56 kB and 460 kB of WAL against 15 and 20); a single slot's change is no cheaper (22.6 kB against 14.9) |
| The bank inside the character's row | One statement a save, but which columns the toaster compresses or moves out of line depends on the row's total size, so the hot row's layout would change with the bank's |
| The character as one `jsonb` | Every key in every row, numbers as text-like numerics, Integer and Long told apart only by a convention, and a parse in Java on every load |
| Arrays of a composite type (`item_slot[]`) | Each element carries a 24-byte tuple header |
| Containers packed into `bytea` | Smallest and fastest to parse, but opaque to an operator's SQL; the arrays are within a few hundred bytes of it |
| A bank write in the same statement as the character's (a data-modifying CTE) | Postgres runs a statement's CTEs in no defined order, and the bank must be written only after the character's row lock has checked the holder |
| Save logic in PL/pgSQL | The store's diffing stays in Java, where it is tested; the database runs plain statements |
| `UNLOGGED` tables | None qualifies: sessions, the bus and heartbeats are anti-dupe or decide liveness, presence is replayed from the bus, and the logs are the operators' |
| The bus on `NOTIFY` alone | A payload is lost while a listener is away, and capped at 8 kB (design §8) |
| Sessions folded into accounts | A claim's and a release's updates are non-HOT (the held-session index) on the row every world's boot reads |
| `inet` for IPs | A save refused for a string the engine accepted is the one failure integrity cannot let through (§2.1, rule 5) |
| A case-insensitive collation for usernames | ICU's nondeterministic collations refuse `LIKE` and cost every comparison; `lower()` is upstream's own test |
| Friends by account id | A rename would touch no list, but the engine and the wire key friends by hash, and account-changes keeps hashes; a later option |
| A rank or a ban per realm | The user's decisions on `docs/account-changes.md` |
| `bus_messages` partitioned by time | Its retention is 60 minutes and its rows a few a second: the prune's `DELETE` leaves little |
| `wal_level = logical` | It turns off the same-page update compression the character's row relies on |
| A side table for the character's cold columns (creation, appearance, settings) | About 80 of the row's 1,500 bytes, for a second row at every login |
| Fewer, packed arrays (an item's id, amount and flags in one `bigint`) | Some 200 bytes of headers a row, for bit-packing every reader and operator must undo; compression of the images does more (§3.3) |

### 2.6 Experience

Upstream keeps a skill's experience as an int of quarter points (`Skills.java:25`), added to with int arithmetic
(`:212`) and compared unsigned with the conf's `experience_limit` (`:214`): its MySQL columns are signed `int(9)`
(`core.sql:70-93`), so a skill past 2^31 quarter points is stored negative, and one past 2^32 has wrapped. A realm can
now count past that (`uncapped_experience`, D-uncapped-experience; `docs/deploy.md`), so `characters.skill_xp` is a
`bigint[]` (`V12__skill_xp_bigint`) holding the true count, never negative, whatever the realm's setting:

| Where | What it holds |
|---|---|
| `characters.skill_xp`, `CharacterRow.xp` | the true count, 0 to `Long.MAX_VALUE` (`Xp.stored`) |
| `Player.xp` on a realm without the switch | upstream's int itself, signed, so every comparison, level, digest field and wire value is upstream's; a count read past 2^32 - 1 is held at it (`Xp.loaded`) |
| `Player.xp` on a realm with it | the true count; additions saturate at `Long.MAX_VALUE` (about 2.3e18 experience, which no player reaches) and stop at 0 |
| the wire | an authentic client (115 to 235) reads the int signed: the count up to `Integer.MAX_VALUE` (536,870,911 experience shown); the custom client reads it unsigned: up to 2^32 - 1 (1,073,741,823 shown). Past that the client shows its ceiling while the world counts on. Without the switch every value is an int, sent as its bits (`Xp.authenticWire`, `Xp.customWire`) |
| the level | the curve's, as upstream's; a count past its last step the level limit (`SkillTable.levelForExperience(long, …)`) |
| content (`Skills.getExperience`) | upstream's int: the held value, with the switch held at `Integer.MAX_VALUE` |
| staff reads (`StaffReads.Skill.experience`) | the stored count, a JSON number (exact to 2^53 quarter points, past any count reached) |

`V12` rewrites `skill_xp` in place, each element `v < 0 ? v + 2^32 : v`, so a count upstream's int had wrapped
negative is its unsigned value, which is what upstream's limit and its website read (Website-Portal `HiscoresController.php:69`'s
`& 0xFFFFFFFF`). A count that had wrapped past 2^32 was lost upstream, and stays so. The importer reads an upstream
row's experience the same way (`Importer.translate`). A new character's starting experience (`NewCharacter.xp`,
`RealmDefaults.xp`) stays an int, a curve value.

The migration is numbered 12; the users' (`V13__users`) comes after it, so the list's order is the order they landed in.

## 3. The save and login paths, measured

### 3.1 The statements

A lane's transaction, today and in the new schema. Integrity's group (a pass's linked clusters, one transaction across
lanes) is the same transaction with more characters in it; its hand-over and auction rows are among the dependent rows.

| | Today (main, with integrity) | New |
|---|---|---|
| Begin | `SET LOCAL synchronous_commit = off` for a lazy one: a round trip | nothing for a lazy one (the lane's connection starts lazy); `SET LOCAL synchronous_commit = on` for a final or forced save |
| Session check | `WITH h AS (SELECT * FROM unnest(ids, epochs, releases)) … FOR SHARE OF sessions … UPDATE sessions SET world = NULL … RETURNING`: a round trip, a lock record and a page a character | none: in the character's own update |
| The character | `UPDATE characters SET group_id, x, y, …, saved_at = now()` batched; then a batch per child table that changed: `DELETE FROM character_items` by slot, `INSERT INTO character_items … ON CONFLICT DO UPDATE` (a statement per batch size), the same for skills, cache, progress, settings, iron man, presets; friends and ignores deleted and inserted whole | `UPDATE characters SET holder = CASE WHEN $release THEN 0 ELSE holder END, …, inv_item = coalesce($inv_item, inv_item), …, x = $x, y = $y, save_seq = save_seq + 1, saved_at = now() WHERE id = $id AND holder = $epoch AND save_seq = $seq`, one batch for every character of the transaction, whatever changed |
| Its dependents, for the characters written | | one batch each, only when present: `UPDATE character_banks SET item, amount, noted`; `INSERT … ON CONFLICT` and `DELETE` of the friend entries that changed, `DELETE`, `UPDATE` and an insert or move to the end of the ignore entries that changed; presets; integrity's `INSERT INTO handovers` and auction rows |
| Final saves | the release in the session check's statement | `UPDATE game_sessions SET world = NULL, instance = NULL WHERE account_id = $a AND epoch = $e AND world = $w AND instance = $i`, batched, in a transaction after the final saves' commit is answered |
| Account news | `post(… accountMessage …)` when the group changed, with its `NOTIFY` | none (account-changes) |
| Commit | | |
| Round trips, a typical autosave | 4 to 7 | 2 (the batch, the commit); 3 when a bank changed |

A row the character's update does not write (`0` updated) is a lost session or a stale image. The store reads `holder`
and `save_seq` of those alone (never otherwise): a holder that moved is `SessionLost`, as today; a sequence that moved is
an image to read again and write whole, in the next transaction.

**The login.**

| Step | Today | New |
|---|---|---|
| The read (`loadForLogin`), one statement | the identity, its password, its bans aggregated from `sanctions`, its session, the character's head, and a `LATERAL` `array_agg` of each child table (skills, items, cache, progress, settings, iron man, friends, ignores, presets), each sorted | the account row (password, rank, version, ban and mute ends), its session, the character's row and its bank row by primary keys, the friends and ignores aggregated by `ord`; presets on a world that keeps them |
| The claim, one statement | the session `FOR UPDATE`, liveness, epoch + 1 | the same, plus the holder onto the account's characters, and the account snapshot and version returned under the session's lock (`docs/account-changes.md` §4.6) |
| A first login in the realm | the claim inserts the character and writes its rows through `Writes` | none: the character is made with the account, or by the realm's first boot (V14) |

### 3.2 Before and after: the save stream

20,000 characters, each saving every 30 s, for 180 s, on 80 lanes, lazy commits; each figure a save's, so at live time
it is the same a save and a tenth a second (§1.1). Main's and the new schema's bench-mix runs were each made twice, at a
load of 10 to 26 on the box; a range is the two.

| A save, at the bench's mix | main | new | main ÷ new | main, busy (intensity 3) | new, busy |
|---|---|---|---|---|---|
| Saves a second, offered and met | 658.6 | 658.6 | | 658.6 | 658.6 |
| Latency, its call to its commit: p50 / p99 | 0.84 / 17 to 48 ms | 0.55 / 2.3 to 2.7 ms | 1.5 / 7 to 18 | 0.95 / 5.9 ms | 0.37 / 2.4 ms |
| The worst save | 1.9 and 2.5 s | 0.12 and 0.14 s | | 0.64 s | 0.27 s |
| WAL | 6.9 to 7.1 kB | 3.1 to 3.3 kB | 2.2 | 9.3 kB | 4.0 kB |
| Full-page images | 0.78 to 0.81 | 0.33 to 0.36 | 2.3 | 1.01 | 0.39 |
| Table pages written (`pg_stat_io`, checkpoints and the background writer) | 4.8 to 5.1 kB | 2.1 to 2.2 kB | 2.3 | 6.4 kB | 2.4 kB |
| WAL written (`pg_stat_io`: the WAL writer's rewrites of partly filled pages included) | 7.9 to 14.1 kB | 3.2 to 6.5 kB | about 2 | 18.5 kB | 7.9 kB |
| Postgres's CPU (every process, the checkpointer and WAL writer included) | 632 to 635 µs | 421 to 428 µs | 1.5 | 727 µs | 247 µs |
| Dead tuples | 3.71 | 1.04 | 3.6 | 6.86 | 1.10 |
| Rows moved to another page (an entry in every index) | 0.94 to 1.0 | 0.02 to 0.03 | 40 | 1.08 | 0.02 |
| The lane's JVM: allocated / CPU (the diff, the binding, the driver) | 18.2 kB / 147 µs | 6.6 kB / 89 µs | 2.8 / 1.7 | 20.6 kB / 164 µs | 7.4 kB / 82 µs |
| Round trips a transaction | 4 to 7 | 2 | | | |
| Tables written | 2 to 6 and their indexes | 1, or 2 when the bank changed | | | |

Postgres's CPU a save moves with the box: the busy new run's 247 µs is below its bench run's, not a property of busier
saves. Every other figure held within a few percent between the repeated runs, but the WAL writer's rewrites. Main's
two bench runs each had a stall near two seconds; no run of the new schema went past 0.3 s.

**At one world of 2,000**, the persistence bench's scale, divide by ten: at the Radium realm's 300 s autosave
(6.7 saves a second) main writes 47 kB of WAL a second and makes 1,490 dead tuples a minute, the new schema 22 kB and
420.

**The bank's representation** hardly shows in this mix (4% of saves change a bank): the `rows` variant wrote 3.2 kB a
save against the arrays' 3.3. The arrays are chosen for the cases the mix holds few of (§1.2: shifts and big banks) and
for the read (§3.4).

### 3.3 Settings, and the Kimchi realm's 60 s autosave

The same stream with Postgres's settings changed one at a time. `wal_compression = pglz` stands in for lz4, which
zonky's binaries lack (§2.4): lz4 compresses pages to about the same size at a fraction of pglz's CPU. A 90 s checkpoint
in compressed time is a 15 min one live, so each character saves three times a checkpoint at the Radium realm's
300 s; 150 s is today's 5 min for the Kimchi realm's 60 s autosave, five saves a checkpoint.

| A save | main: WAL | its images | table pages written | Postgres CPU | new: WAL | its images | table pages written | Postgres CPU |
|---|---|---|---|---|---|---|---|---|
| Authentic today (5 min, uncompressed; a save a checkpoint) | 6.9 to 7.1 kB | 0.78 to 0.81 | 4.8 to 5.1 kB | 632 to 635 µs | 3.1 to 3.3 kB | 0.33 to 0.36 | 2.1 to 2.2 kB | 421 to 428 µs |
| `wal_compression` | 3.35 kB | 0.76 | 4.9 kB | 759 µs | 1.64 kB | 0.35 | 2.2 kB | 433 µs |
| `checkpoint_timeout = 15min` (three saves a checkpoint) | 3.91 kB | 0.39 | 1.8 kB | 615 µs | 1.74 kB | 0.13 | 0.55 kB | 372 µs |
| Both, the proposal | 2.12 kB | 0.39 | 1.8 kB | 741 µs | 1.15 kB | 0.13 | 0.55 kB | 449 µs |
| Cabbage's conf (60 s autosave, 5 min: five saves a checkpoint) | 2.84 kB | 0.26 | 1.2 kB | 625 µs | 1.43 kB | 0.08 | 0.36 kB | 420 µs |

- **Compression** shrinks the images 2.6 times on main's pages and 3.1 times on the new schema's (723 to 277 MB, 292 to
  94 MB), halving the WAL; the pages written by checkpoints are unchanged. pglz cost main 20% more CPU; lz4 costs less.
- **A longer checkpoint** takes nearly half off both schemas' WAL, and writes a quarter of the table pages,
  since a page dirtied by three saves is written once. The cost is crash recovery: up to 15 minutes of WAL to replay,
  some hundreds of MB at the target (§3.6), seconds to read back. `max_wal_size = 4GB` keeps a burst from forcing an
  early checkpoint.
- **The schema and the settings multiply.** The settings alone take main's save from 7.0 to 2.1 kB of WAL; the schema
  alone takes it to 3.2; both, to 1.15, a sixth. The new schema's remaining WAL is mostly records (about 850 bytes a
  save: the update's changed bytes and the commit), which no setting removes.
- **The Kimchi realm's 60 s autosave** already sees five saves a checkpoint, so its images matter less: 2.84 against
  1.43 kB a save. With the proposal it sees fifteen.

### 3.4 The login

2,000 reads of random characters of the 20,200, after a warm pass, on each schema's seeded copy (`SchemaBench.login`;
main's by its own `PgCharacterStore.readCharacter`):

| The login's read | main | new |
|---|---|---|
| p50 / p99, the read's statement and its result into the JVM | 0.53 / 1.59 ms | 0.23 / 0.45 ms |
| Buffers (`EXPLAIN (ANALYZE, BUFFERS)`, characters 7 and 10,000) | 37 | 30 |
| Execution | 0.39 to 0.42 ms | 0.17 to 0.32 ms |
| JVM a read: allocated / CPU | 64.8 kB / 80 µs | 36.8 kB / 47 µs |
| Rows read | about 200 | 2, and the friend and ignore entries |

The prototype reads the friends' three arrays and the ignores' two by five subqueries; one `LATERAL` each, as main's,
is about nine buffers fewer. The claim is the same statement as today's with the holder's update in it. A login in the
store was already two round trips (`docs/persistence-bench.md`, The store redesigned); what the schema changes is what
the read reads.

### 3.5 The game logs

Ten worlds' log writers at main's persist bench's rate (26 chat lines, 1 private message, 1.3 generic lines and 0.6
trades a second a world: 289 rows a second in all), 120 s from a checkpoint, on tables already holding about four hours
of rows (5 million, `logs-2.txt`; on empty tables, `logs-1.txt`, main's WAL is a quarter of this, its index pages few):

| Game logs, 289 rows a second | main as today: a durable commit each batch (62.5 a second) | main's tables, a lazy commit a second a world | the new `game_log`, a lazy commit a second a world |
|---|---|---|---|
| WAL | 0.42 MB/s (1,468 B a row) | 0.43 MB/s | 0.05 MB/s (179 B a row) |
| Full-page images in the 120 s | 5,775 | 5,912 | 271 |
| WAL written (`pg_stat_io`) | 0.53 MB/s | 0.44 MB/s | 0.06 MB/s |
| WAL flushes | 13 a second | 2.2 a second | 2.0 a second |
| Postgres's CPU | 0.019 cores | 0.009 cores | 0.004 cores |
| On disk, a row with its indexes | 112 B | | 73 B, and the closed day's btree |

The commits' policy halves the CPU and takes the flushes from 13 a second to 2; the table takes the WAL from 0.42 MB/s to
0.05, since a line no longer lands on a random leaf of a name index. At this rate the logs are 25 million rows a day,
2.8 GB a day on main's tables and 1.8 GB a day of a table of lines, both kept for ever by default (§5, decision 4).

The stress deployment on the bench box wrote 551 lines a second, 92% of fastrsc's own WAL at 129 B a line, as a table of
lines. Six hours of its non-chat lines (2,754,611 of one world, 12:00 to 18:00 CET of 2026-11-28, 98% generic lines),
written again through `GameLogs.write` a world's second at a time (21,579 batches) on a scratch Postgres 19 (lz4,
`full_page_writes = off` as on the box), first into a table of lines and then into `game_log_chunks`:

| Six hours, 2,754,611 lines | a row a line | a chunk a kind a drain | the closed day packed again, 1,000 lines a chunk |
|---|---|---|---|
| WAL | 336 MB, 122 B a line | 56.8 MB, 20.6 B a line | the packing writes 22.1 MB more, 8.0 B a line, once |
| A batch's write and commit (mean, p50, p99) | 0.72, 0.42, 1.74 ms | 0.44, 0.32, 0.97 ms | |
| Postgres's CPU | 6.5 s, 0.30 ms a batch | 3.9 s, 0.18 ms a batch | |
| Packing the closed day and its GIN | | | 5.9 s, one transaction |
| Rows | 2,754,611 | 41,379 | 2,758 |
| On disk, the open day | 261 MB (95 B a line) | 51.6 MB: heap 16.5, TOAST 35.0 (18.7 B a line) | |
| The closed day's index by actor, and its WAL | btree on (actor, at_ws) 26.3 MB, 23.8 MB, 3.2 s | GIN on actors 0.8 MB, 0.5 MB, 0.12 s | GIN 0.35 MB |
| On disk, the closed day | 287.6 MB | 52.4 MB | 23.4 MB: heap 0.35, TOAST 22.7 (8.5 B a line) |
| A minute's lines (9,532), warm | 282 buffers, 4 to 9 ms | `game_log_between`: 1,807 buffers, 7 to 14 ms; the view by `at_ws` alone: every chunk of the day, 155,424 buffers, 1.4 s | `game_log_between`: 168 buffers, 8 to 13 ms |
| An actor's lines (24,095), warm | 4,750 buffers, 29 ms | `game_log_by_actor`: 4,434 chunks unpacked, 39,909 buffers, 0.26 to 0.32 s | `game_log_by_actor`: 31,693 buffers, 0.92 to 0.98 s |

**The open day's GINs** (`V8__game_log_party`, `Partitions`). The same six hours again, each generic line about a player
naming its character as main's writer does (2,402,688 of the 2,754,611 lines carry an actor, 1,334 characters), a drain a
second into a fresh day partition, two runs each (`full_page_writes = off`, lz4):

| Six hours, 2,754,611 lines, 21,579 drains | the BRIN alone | GIN on actors, `fastupdate` | GINs on actors and targets, `fastupdate` | GIN on actors, `fastupdate = off` | one GIN on (actor, target) |
|---|---|---|---|---|---|
| WAL | 65.4 MB, 23.7 B a line | 118 to 119 MB, 42.8 to 43.3 B | 124.5 MB, 45.2 B | 1,177 MB, 427 B | 141 MB, 51.1 B |
| A drain's write and commit: mean, p50, p99 | 0.30, 0.29, 0.59 ms | 0.35 to 0.37, 0.31 to 0.32, 0.65 to 0.72 ms | 0.34, 0.31 to 0.32, 0.62 to 0.68 ms | 1.21, 0.64, 2.01 ms | 0.39, 0.32, 0.69 ms |
| p99.9, and drains past 5 ms | 1.0 to 1.2 ms, 3 or 4 | 3.2 to 4.5 ms, 18 to 21 | 2.2 to 3.2 ms, 18 to 20 | 209 ms, 109 | 15 ms, 30 |
| Postgres's CPU (every process) | 3.5 s, 0.16 ms a drain | 4.2 to 4.6 s | 4.3 s, 0.20 ms a drain | 11.7 s | 4.4 s |
| The open day's indexes at six hours | 24 kB | 10.2 MB | 11.4 MB | 6.1 MB | 10.9 MB |

A pending list fills and is merged into the index by the drain that fills it, so a few drains in a thousand take a few
milliseconds; one run of each of the actors' GIN and the pair's had a single drain of 0.6 s. The log writer is off the
game thread and commits lazily, so neither reaches a player. With `fastupdate = off` every chunk writes into random leaves:
eighteen times the WAL. At the stress deployment's 551 lines a second the pair costs 11.8 kB/s more WAL, about 1.0 GB a
day, and 0.04 ms of Postgres's CPU a drain.

| Reads at six hours of the open day, warm, newest first | the BRIN alone | the GINs |
|---|---|---|
| A character's lines, 188 lines in 188 chunks | 56,061 buffers, 63 to 70 ms | 1,250 buffers, 3.0 to 3.1 ms |
| A busy character's lines, 24,095 in 4,434 chunks | 93,165 buffers, 268 to 275 ms | 40,014 buffers, 200 to 215 ms |
| Lines to a character (9 lines) | 5.4 to 5.6 ms (a scan of the targets, NULL in most chunks) | 11 buffers |
| Lines by or to a character, 2,600 chunks | 127 to 152 ms | 79 ms |

Without the GINs a read by a character scans every chunk of the day so far and unpacks its actors: its cost grows with the
day and with the worlds and kinds writing, about four times this at midnight and once again for each world. With them a
character's read costs its own chunks.

**The closed day's GIN on targets.** Packed again (3.6 s here), its GIN on actors took 0.24 s, 0.97 MB and 0.65 MB of WAL;
on targets 0.17 s, 24 kB and 5.6 kB, since in this sample only the 58 trades name a target (private messages, which do,
were none). A read of the lines to a character was 0.3 ms by a scan and 0.18 ms by the GIN; by or to a character 344 ms
by a scan against 291 by the two GINs, the cost being in unpacking 1,000-line chunks. It is kept for its cost against a
day of private messages, which name a target each.

Packing a closed day again halves it once more and makes a minute's read cheap, as a day's chunks are then few and in
time order; a read by actor gets about three times dearer, since each chunk holding the actor is a thousand lines,
about thirty times a table of lines'. A partition's default `toast_tuple_target` keeps most chunks inline: 55.4 MB and 20.1 B of WAL a line. A read pays for
unpacking whole chunks. A read by actor costs about ten times a table of lines' (0.32 s against 29 ms for 24,095
lines): each chunk holding the actor is read entire, and the generic lines of this sample have no actor, so with them
carrying one the GIN finds more chunks. Small chunks fill gaps earlier pages kept, so the open
day's block ranges overlap in time and the BRIN gives a minute's read about ten ranges instead of two.

### 3.6 At the target, and the headroom

The target with the deployment's confs (§2.2): 33.3 authentic saves a second at a save a checkpoint, 166.7 cabbage saves
at five, the game logs at main's persist bench's rate. Each line is the measured cost a save or a row times the target's
rate; the Kimchi realm under the proposal (fifteen saves a checkpoint) is the five-save run's records with a third of its
images, compressed as measured. Logins, the bus and heartbeats are left out of every column (a few kB a second).

| At the target | main, today's settings | main, the proposed settings | new, today's settings | new, the proposed settings |
|---|---|---|---|---|
| WAL, saves | 0.71 MB/s | 0.27 MB/s | 0.35 MB/s | 0.19 MB/s |
| WAL, game logs | 0.42 MB/s | about 0.2 MB/s | 0.05 MB/s | 0.05 MB/s |
| WAL a day, and the replica's 15 days of archive (`deploy/postgresql-replica.conf`, plain `cp`) | 97 GB; 1.5 TB | 40 GB; 0.6 TB | 34 GB; 0.5 TB | 21 GB; 0.3 TB |
| Table pages written (checkpoints) | 0.38 MB/s | 0.12 MB/s | 0.13 MB/s | 0.04 MB/s |
| Postgres's CPU | 0.14 cores | 0.15 cores (pglz; lz4 less) | 0.09 cores | 0.09 cores |
| Dead tuples a minute | 44,000 | 44,000 | 12,500 | 12,500 |
| The lanes' JVM: allocation, CPU | 3.6 MB/s, 0.029 cores | | 1.3 MB/s, 0.018 cores | |
| Hours a replica may be away before its slot (`max_slot_wal_keep_size = 20GB`) is dropped | 5 | 12 | 14 | 23 |
| The account and character tables at 20,000 characters | 385 MB | | 97 MB | |

**Postgres's memory.** At r4 Postgres's PSS was 404 MB with 1 GB of shared buffers (`perf/i5-r4-both-perf-final`): it
touched about 400 MB. The new characters' tables are a quarter of main's, and the logs' current day is written at its
end alone, where main's name indexes are written at random leaves that grow every day. 512 MB holds the new schema's
whole working set at the target; the 512 MB freed go to the page cache or the heaps.

**The game thread's side.** A save's snapshot (`Logins.toRow`) builds a `Slot` a slot of every container and copies the
cache, quests and kill counts into maps: 6.4 kB and about 3 µs a save on this box (`SnapshotBench`), 1.3 MB/s at the
target. Arrays would be 1.5 kB, and the changed containers' alone 0.3 kB. The schema does not need it; it is an engine
change the store makes possible, not part of this plan.

**Headroom.** At r4 (`perf/i5-r4-both-perf-final`, 19,993 players, stock confs) the servers and Postgres used 2.44 cores,
Postgres 0.07 of them. Players are bounded by the game threads and the logins' bcrypt, not by Postgres. At the
deployment's confs, main's Postgres would use about 0.14 cores for saves and logs and the new schema's 0.09, so the
schema frees about 0.05 to 0.06 cores: under 3% of the budget of two cores (`docs/performance.md`), which at r4's
0.122 cores a thousand players is 400 to 500 players more within it (16,400 to about 16,850). The schema buys the disk
(a fifth of the WAL, a tenth of the table writes, a fifth of the archive), the tails, dead tuples and memory, not
players.

**The ceiling.** 10,000 saves a second offered for 45 s (`ceiling-1.txt`): both schemas kept up (9,530 a second, about
one save a transaction, so the 80 lanes were not the limit) and Postgres used 4.9 cores for main's and 3.0 for the new
schema's, 512 against 315 µs a save; p99 461 against 264 ms. A world's ceiling stays the lanes', far past any autosave.

### 3.7 The full system

This document stands on the statement-level comparison above. The full-system numbers (the persistence and r4 benches,
with the engine, the bus and the logins in them) will be measured once, at a milestone, not now.

### 3.8 The login history

What staff read to find alts and sessions (`game_session_log`, `login_refusals`, V6; the admin API's `/v1/logins` and
`/v1/login-refusals`, `docs/backbone.md`). Upstream writes a `logins` row a 235 client's login, with its nonces (`MySqlQueries.java:231`), which `login_nonces` keeps; fastrsc kept only each character's
`last_login_ws` and `last_ip`, which stay as they are (written by the first save after the join, at the row's tail, V4):
the login's read and every staff command that reads them take them from the character's row, and the history answers
the rest.

- **The game thread** only enqueues: at the join an event holding the login's row (already read) and the connection's
  facts, at the final save one holding the row that save builds anyway, at a refusal the request's facts. The writer's
  thread works out the figures (coins, wealth, combat level) from those rows and drains once a second into its own
  connection without waiting for the flush, as the game logs do. A full queue (20,000 events) drops and counts; a batch
  the database refuses is tried again. Nothing a player sees moves: no draw, no byte, no order; `EmbeddedDeployment.rows`
  leaves the two tables out, as they hold nothing a save writes.
- **Volume.** The production host's stress deployment (3,100 bots relogging across three Kimchi worlds) logged 89,070 logins over
  2.1 days, 11,303 in its busiest hour (3.1 a second) and 1,372 in its busiest minute: about 100,000 sessions a day, 3
  million a month.
- **Cost**, measured on a builder's embedded Postgres (`full_page_writes` on, fresh tables, so the WAL counts every
  page's first image): 50,000 sessions written as a world's drains of three opens and their closes, 1.6 kB of WAL a
  session (its insert and its close, every index), 299 B of heap and 366 B of indexes a session on disk, a drain's
  transaction 0.48 ms at the median and 0.66 ms at p99. At the stress rate that is about 66 MB a day on disk and a few
  kB a second of WAL, beside the saves' 0.19 to 0.35 MB/s (§3.6); at 3 million sessions a month, 2 GB a month, so a
  month a partition, dropped whole should a retention be set.
- **Reads**, on those 50,000: a character's newest 50 sessions 0.2 ms (60 buffers, the index backwards); a /16's 200
  sessions 1.5 ms; who was online on a world at a time, 601 sessions on the GiST, 1.1 ms.
- **`net`** is `inet` beside the text `ip`, which stays the address as the engine had it (§2.1, rule 5): the writer sets
  it only for an IPv4 or IPv6 literal, so no row is refused for its address, and a prefix is read as its first to its
  last address on the btree.

## 4. The build plan

**Order.** integrity owns the save path and build1 the bus orders and V12; account-changes removes account state from
the save and adds the account change. build1 is on `main` (`866215d9`). The schema lands once integrity is too, as one
branch with account-changes' steps 1 to 4, which its own plan already lands together ("the save cannot drop the fields
before the change path writes them"). Rebasing integrity onto a new store would redo its work; landing after it redoes
none of it.

| # | Step | Code | Size |
|---|---|---|---|
| 1 | One baseline, `V1__schema.sql`, from the prototype: V1 to V13 deleted (no data is kept; `schema_migrations` starts again). The scratch template (`Database.scratch`) is unchanged | `backbone/src/main/resources/fastrsc/backbone/db/`, `Database` | S |
| 2 | The store's writes: `Writes` replaced by a writer of the character's row (arrays, the cache key dictionary, `holder`, `save_seq`), the bank row, friend and ignore entries, presets; the session check gone from `commit`; the lazy connection and its durable `SET LOCAL`; integrity's hand-over and auction rows and joint groups kept as they are, its F4 re-read replaced by `save_seq` | `PgCharacterStore`, `Writes` | M |
| 3 | The store's reads and sessions: `loadForLogin`'s one statement, the claim's holder and account snapshot, `fullClaim`'s first login, release, `Deployment`'s reap and stop zeroing holders, `staffIndex` and `accounts` over the account table (account-changes §4.8), `linkedPlayers`, the offline staff writes under the session lock (integrity's F7) | `PgCharacterStore`, `Deployment`, `WorldNode` | M |
| 4 | The account: `AccountRows` becomes account-changes' account change (rank, the ban's and mutes' ends, rename with `account_friends` by hash, version, `staff_actions`), the tools and the admin API on it. `sanctions` becomes the account row's four ends, its history `staff_actions` | `AccountRows`, `admin/Accounts`, `AdminApi`, `openapi.yaml` | M (account-changes' step 2) |
| 5 | The importer: the account's fields onto `accounts` (rank by the `group` hook), the character as one row, friends and ignores by entry (a friend's repeated hash kept once, the first; an ignore's kept, as upstream's list keeps it), cache keys through the dictionary, auctions by realm id | `importer/Importer`, `UpstreamAccount` | M |
| 6 | Game logs: `GameLogRow` with character ids; `GameLogWriter`'s drain every second; the sink one `INSERT … SELECT FROM unnest(...)` into `game_log`, lazy; partition upkeep on the heartbeat under an advisory lock (tomorrow's made, yesterday's indexed, the days past `game_log_retention_days` dropped when it is set; the property in `deploy/*.properties` and `docs/deploy.md`, unset); `game_logs` kinds unchanged; abuse reports to `abuse_reports` and staff rows to `staff_actions`, both durable | `server.persist.GameLogRow`, `GameLogWriter`, `PgCharacterStore.gameLogs`, `StaffLog` | M |
| 7 | Bus, clans, IP sanctions, auctions: the column renames (`identity_id` → `account_id`, realm ids), build1's sanction ends in ms with versions | `PgBus` (no change but the DDL), `ClanStore`, `PgClanTables`, `IpSanctions`, `PgCharacterStore`'s market | S |
| 8 | Postgres's settings in `deploy/postgresql.conf` (§3.3) and `docs/deploy.md`; the bench's and tests' Postgres (`Servers.postgres`, `TestPostgres`) with the same | `deploy/`, `load/`, test fixtures | S |
| 9 | Tests: `StoreTest` (every field round-trips; a save writes one row: by `xmin`, the character's row and, when the bank changed, the bank's), `SaveRoundTripTest`, `BatchTest`, `SessionsTest`, `ClaimRaceTest`, `PartitionTest`, integrity's `JointSaveTest` and `WorldDeathTest`, `ImporterTest`, `MysqlImporterTest`, `WebsiteExportTest`, `AccountsTest`, `AdminApiTest`, `StaffRowsTest`, `BusTest`, `ClanStoreTest`, `ScratchTest`; a test that a holder moved by a claim refuses a save in flight (`SessionLost`), and that a `save_seq` moved by a lost commit has the save read the row again; `EmbeddedDeployment.rows()`' digest over the new tables | `backbone/src/test` | M |
| 10 | The replays (every corpus clean, as on `main`: nothing a player sees moves) | | M (machine time) |
| 11 | Docs: `docs/backbone.md` (the schema, the store, sessions), `docs/persistence-bench.md` (the runs), `docs/deploy.md`; the deviation register's persistence rows (`D-lazy-autosaves`, `D-session-lost`, `D-postgres-wait`, `U20`, `U21`, `U22`, integrity's `D-joint-saves`, `D-handover-rows`, `D-auction-operations`, `D-stored-writes-held`, build1's `D-ip-sanctions-shared`) get their new sites; no row is added, since nothing here is a player's to see; `:deviations:render` | `docs/` | S |

About 2 to 3 weeks of one agent's work for steps 2 to 9, half of it the store; account-changes' steps 2 to 4 ride with it.

**What a player could observe: nothing.** What is saved and when stays upstream's (design §7). A load returns the same
`CharacterRow`: containers, quests (in saved order), kill counts, the cache in key order and friends in list order, as
today's arrays and ord columns give them, which `SaveRoundTripTest` and every SAVED digest check. The logs' drain time,
their table and their commit are operators' only. The session check's mechanism is not visible; its guarantees are
today's (§2.3).

## 5. Decisions (2026-11-17)

Q4 to Q6 are the user's; Q1 to Q3 and Q7 the lead's, on this document's recommendations.

1. **The session check is on the character's row** (§2.3): a save writes only where `holder` is its epoch and
   `save_seq` its image's, instead of locking the session row each save; claims, releases and reaps set `holder`. It
   takes the sessions page out of every save, and makes integrity's lost-commit re-read exact. It is the anti-dupe guard
   restated, so it lands only with `ClaimRaceTest`, `PartitionTest`, `SessionsTest`, `BatchTest` and integrity's
   `JointSaveTest` unchanged and passing.
2. **The character is one row of arrays, the bank a second**, instead of a row per slot, skill, cache key, quest and
   kill count (§1.2, §3.2).
3. **Cache keys go through a deployment-wide dictionary** (`cache_keys`), two bytes a key in the row instead of its
   name: a fifth of the row (1,826 to 1,486 bytes), four rows a page instead of three, for one small table each world
   keeps in memory.
4. **The game logs are one table partitioned by day, by character id, drained once a second, and their retention is
   the operator's:** "Could be forever could be 90 days." A deployment property beside `bus_retention_minutes`,
   `game_log_retention_days`, keeps that many days; unset, the default, keeps every day, so nothing is dropped unless an
   operator sets it. The partitions by day stay either way: a retention set later drops whole days, never a `DELETE`.
   Kept for ever at the target's rate (§3.5) the table grows by 1.8 GB a day, about 0.65 TB a year, in 365 partitions a
   year; an insert and a query bounded by time touch only their days. Abuse reports, account changes' staff rows and
   hand-overs are durable rows of their own and are kept for ever whatever the setting. The login history's retention
   is likewise the operator's, `login_history_retention_days`, a month at a time; unset keeps every month.
5. **Heartbeats and game logs commit without waiting for the flush,** as autosaves do (design §7). A crash of Postgres
   loses at most its last commits, under a second's (three times `wal_writer_delay`): a beat a second old against a
   30 s expiry, a second of log lines. Final and
   forced saves, claims, account changes, the bus and clan ops wait for it.

   The trade logs are not what traces a dupe, so losing their last second loses no evidence. Integrity's records of an
   item passed between players are its hand-over rows (`docs/item-integrity.md` §14.6), each written in the taker's
   save's transaction, the joint one where the two were linked, so a row is stored exactly when the item it records is.
   A trade's end is a forced save of both sides (`docs/item-integrity.md` §3, the save kinds), which waits for the
   flush. Beside them is integrity's audit log, a file per world outside Postgres, written before the save pass hands
   anything to the store and synced once a second (`docs/item-integrity.md` §14.6). A trade log line is upstream's
   operator record of the same trade (items and IPs), not a record any integrity rule reads.
6. **Postgres's settings, all four** (§3.3): `wal_compression = lz4`, `checkpoint_timeout = 15min` with
   `max_wal_size = 4GB`, `default_toast_compression = lz4`, `shared_buffers = 512MB`. Crash recovery replays up to
   15 minutes of WAL, some 200 MB at the target (§3.6), seconds to replay.
7. **Data checksums stay on** (Postgres 18's default). They cost the hint-bit images of §1.3, which on the new schema
   land on pages the save writes anyway, and they catch a failing disk's corruption at the read.

The build lands after integrity is on `main`, as one branch with account-changes' steps 1 to 4 (§4).

## 6. The bench

`tools/schema-bench/` builds the schema the migrations make and measures it with the store's own code, on one scratch
Postgres 19 cluster with §1.1's settings. `run.sh setup` makes the cluster and one database, running
`backbone/src/main/resources/fastrsc/backbone/db/`'s migrations in order, each in one transaction, and seeds it with
§1.1's characters: 20,000 with banks of 40 to 160 (`N` sets how many) and 200 with banks of 1,200, each an account of a
user of its own made by `PgCharacterStore.insertAccount` and `CharacterRows.insert`, its friends and ignores written by
`CharacterRows.Batch`, every session held by one world. Each other subcommand runs on a fresh copy of that database:
- `micro`: each save kind of §1.2 on 200 characters, after a checkpoint and again;
- `stream <name> <intensity> <seconds> [setting=value …]`: every character saving each 30 s on 80 lanes, autosaves (§3.2);
- `series`: the stream at the bench's mix twice, busy, and under §3.3's settings, then `login`, `logs`, `logs full` and
  `ceiling`;
- `login`: the login's read of 2,000 random characters after a warm pass, and its plan (§3.4);
- `logs [full]`: ten worlds' game log writers draining once a second for 120 s (§3.5), on a database of its own made by
  the migrations, its day's partition and GINs made by `Partitions.upkeep`; `full` first fills the day with four hours
  of lines;
- `ceiling`: 10,000 saves a second offered for 45 s (§3.6);
- `stop`: the cluster stopped.

`SchemaBench.java` sits in `fastrsc.backbone.store` and is compiled against a deployment jar of the checkout
(`:backbone:fatJar`; `JAR` names another). A save is a transaction as `PgCharacterStore.commit` runs a lane's saves:
`CharacterRows.Batch`'s update of the characters' rows, then their dependent rows, the wait for the flush asked unless
the saves are autosaves alone. The login's read is the store's own statement and reader (`PgCharacterStore.readAccount`);
a game log drain is `GameLogs.write` on a connection that does not wait for the flush. `SnapshotBench.java` measures the
game thread's snapshot of a save; `parse.py` prints a line a stream run. `SCRATCH` names the scratch directory (by default
`~/projects/openrsc/fastrsc-data/scratch/schema/`) and `PORT` the cluster's port.

The outputs this document quotes were measured on the prototype and the schemas it was compared with (§1.1), and are
kept in `tools/schema-bench/results/` (`micro-3.txt`, `runs-2121.txt`, `runs-2147.txt`, `login-1.txt`, `logs-1.txt`,
`logs-2.txt`, `ceiling-1.txt`). The bench builds only the current schema, so those comparisons are not run again.

What it does not measure: the engine (the save's pace is the bench's, not a world's), the store's lanes' queueing in
front of a busy engine, the bus, logins under a ramp, and the i5 (§3.7).

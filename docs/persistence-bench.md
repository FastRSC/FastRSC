# Persistence against upstream

Design §7: fastrsc's store must be much faster than upstream's, measured on the same hardware, fastrsc on Postgres and
upstream on MySQL/MariaDB, as their live servers run. This is the bench and its numbers: one world of 2,000 players on
each, the same accounts and the same players, under a full world's autosave, a login storm and a shutdown.

The runs below are of the schema before `V1__schema` (`docs/schema.md`), which has not been benched whole: its
statement-level numbers are `docs/schema.md` §6's. `PersistBench` and `PersistMicro` run on it, their own embedded
Postgres still at the settings these runs had.

**In short**, on the same box under the same 2,000 playing clients: fastrsc's store sustains at least 456 saves a
second where upstream's one login thread tops out at 22 (20.6× and more); a save costs it 10× fewer round trips, 9×
fewer log bytes, 7× fewer bytes written and 20× less database CPU; its game thread never waits on the database, where
upstream's ticks waited up to 1.4 s; a full world's shutdown save takes 10 s instead of 129 s. Its weak point is the
commit's WAL flush, which makes its p99 save and its median login slower than upstream's at the stock autosave rate,
and which a redesign can batch away (the end of this page).

**Redesigned** (branch `store`, The store redesigned): a lane commits what waits in it as one transaction, and a login
is one read and one claim on a lane of its own. It sustains at least 1,564 saves a second with all 2,000 players in
(upstream 22, 70× and more; main's store 779 with its logins starved, 2.0×), and at `default.conf`'s 30 s autosave a
save costs 0.91 round trips, 708 bytes of WAL and 0.33 ms of database CPU (upstream's 59.4, 49.9 kB and 26.2 ms: 65×,
70× and 79× less). At a 3 s autosave, against main's store in the same hour, a save waits 28 ms at the median from its
call to its commit instead of 120, and the logins keep coming in. At the stock 300 s autosave its p99 save is 538 ms
(main's 2.32 s, upstream's 224 ms without its queue), its storm's logins come in 2.4 times faster than main's, and a
full world's shutdown saves are committed 0.17 s after the stop (main 15.5 s, upstream 129 s after its countdown).

## The bench

`java -jar fastrsc-load.jar persist --kind reference|deployment --jar <reference or deployment jar> --data-root <dir>
--out <dir> [--players 2000] [--phases storm,window,shutdown] [--rate 6] [--settle 60] [--window 300] [--churn 0.5]
[--churners 100] [--auto-save <ms>] [--server-heap 3g] [--db-memory 1G] [--port 43320] [--db-port 43345] [--load
play|walk] [--stacks false]`, then `persist <out dir>` for the report alone. Code: `load/` (`PersistBench`,
`PersistServers`, `PersistReport`, `PersistLoad`, `PersistAccounts`, `UpstreamSeed`, `MariadbServer`).

**Upstream** is the reference jar (`b62470c93`, upstream `273e630b6` with the harness's patches, all off live) booted
live as `com.openrsc.server.Server uranium.conf`: the stock conf with its two ports moved, and `connections.conf`
switched to `db_type: mysql` on the bench's MariaDB, which is how upstream's live servers run.
- **MariaDB 11.4.5** (MariaDB4j's binaries), configured as upstream's deployment configures it (`server/inc/my.cnf`,
  `innodb.cnf`, docker-compose.yml): `skip-name-resolve`, the binary log off, `innodb_flush_method=littlesync`, native
  AIO off, `max_allowed_packet=1024M`, `wait_timeout=360000`; MariaDB's defaults otherwise, durable commits
  (`innodb_flush_log_at_trx_commit=1`) among them. The buffer pool is 1 GB, as Postgres's shared buffers are;
  upstream's deployment leaves it at the default 128 MB, which the bench's few hundred MB of rows would also fit.
- **The schema** is made as upstream's deployment makes it (Makefile:121-123, :139-148): the database, core.sql and
  the seven add-ons through MariaDB's own client, then the nine patches in date order, each recorded in `db_patches`
  (JDBCPatchApplier.java:48-63), which the server's boot then finds applied (Server.java:379-387) and runs nothing.

**fastrsc** is the deployment jar (`fastrsc.backbone.Main` on a deployment file: one world of realm `authentic`,
`uranium.conf`, a pool of 8 connections, 8 store lanes, the bus in memory) on an embedded Postgres 18.6 (zonky):
`shared_buffers=1GB`, `synchronous_commit=on`, `fsync=on`, `full_page_writes=on` (zonky's own default turns synchronous
commit off), and `pg_stat_statements` loaded.

Both databases' files are on the data volume (ext4 on LVM), the same disk for both.

**The accounts** are the load generator's (`Kit.row` for each `Mix.Plan`, `docs/performance.md`), the same rows into
both stores: into Postgres through `PgCharacterStore`'s inserts, into upstream's schema by `UpstreamSeed` as upstream's
server would hold them (`players`, the three stat tables and `capped_experience`, every item an `itemstatuses` row with
its `invitems`, `bank` or `equipped` row, `quests`, `player_cache`, `npckills`). A character carries 20 to 30 inventory
items (worn ones flagged), a bank of 40 to 160 items, 20 cache keys, 6 to 18 quest stages and 3 to 12 kill counts. One
more account is an administrator, who sends upstream's `::shutdown`.

**The load** is the playing generator (`docs/performance.md`): its default mix on Uranium, crowding 1.3 (mining,
fishing, woodcutting with banking, fighting with loot, pickpocketing and stalls, dialogue, trading pairs, walks between
towns, idlers). Its 100 first idlers are moved to the end of the list and played by `PersistLoad`'s walk-and-chat client
instead, which keeps every login's latency (from the login packet to the answer); during the window `--churn` of them a
second log out (the logout request) and in again, so logins and logout saves go on under the autosave, as a live
world's do.

**Phases**: `storm` (every player started at once; the server's login limits decide the pace: upstream's login executor
processes `max_logins_per_server_per_tick`, 5, a tick and drops the rest unanswered, LoginExecutor.java:64-69, and
fastrsc does the same), a 60 s settle, `window` (300 s, one whole autosave interval of the stock conf, 300 s), then
`shutdown`: upstream has no shutdown hook, so a SIGTERM saves nobody; its stop with saves is the administrator's
`::shutdown`, at least 30 s of countdown (Admins.java:87, :877-889), then `Server.stop` (Server.java:583-590). fastrsc's
is SIGTERM, whose shutdown hook saves everyone (`backbone/Main.java`).

**What is measured**, per stretch:
- **The store's calls**, traced by the server's flight recording with `jdk.MethodTrace` (no stacks, no code change):
  upstream's `PlayerService.savePlayer`, `loadPlayer` and `LoginRequest.processInternal`; fastrsc's
  `Database.transaction`, each named by what ran inside it on its thread (a save runs `PgCharacterStore.check`, a claim
  `alive`, a load `read` alone).
- **Round trips**: every command Connector/J sends (`NativeProtocol.sendCommand`, a ping included) and every wait of
  pgjdbc for its results (`QueryExecutorImpl.processResults`), with the thread; a round trip inside a save's span on the
  same thread counts for that save.
- **The tick blocked on the database**: round trips on the game thread, and on upstream's event threads, which a tick
  awaits (`executor.invokeAll`, GameEventHandler.java:87, :111).
- **The database's counters** before and after: MariaDB's `SHOW GLOBAL STATUS` (statements by kind, InnoDB's redo
  bytes and fsyncs, rows); Postgres's `pg_stat_database`, `pg_stat_wal`, `pg_stat_io`, `pg_stat_checkpointer`, and
  `pg_stat_statements` over the window. Bytes written per process from `/proc/<pid>/io`, CPU from `/proc/<pid>/stat`
  (Postgres's backends and its exited children included).
- **The database's sessions** every 200 ms: Postgres's client backends by state and wait event, MariaDB's connections
  by command and state (`SHOW PROCESSLIST`).
- **The clients' logins**: the sampled players' latencies; for the generator's players, their mean and max.

**The jars**: the reference `b62470c93.jar` (sha256 `893dc55e…`); fastrsc's deployment jar built from `96fe42d`
(sha256 `a2dbdc48…`), before main's Postgres-only merge (`50bf761`), whose store changes (the lanes' shutdown, the
migration's refactor) leave a save's and a load's statements as they were.

**The box**: the i9-10900K dev box, shared with four other agents throughout (load average 15 to 45 during the runs;
`memory.current` 11 to 18 GB at each start). No CPU pinning: the two servers and both databases ran on whatever cores
were free, under the same conditions for each. Every run took `perf/bench.lock`, so no two benches overlapped; the
other agents' builds and tests did. Single latencies and maxima move with that noise; counts, bytes and CPU per save
do not.

## The runs

| Run | Server, database | Autosave | Players in | Stretches |
|---|---|---|---|---|
| `persist-ref-300` | reference, MariaDB | 300 s (stock) | storm | storm (capped at 1,200 s: 1,422 online), settle, window, shutdown |
| `persist-pg-300` | fastrsc, Postgres | 300 s (stock) | storm | storm (994 s to 1,982 online), settle, window (1,997 online), shutdown |
| `persist-ref-300r` | reference, MariaDB | 300 s | ramp, 4 a second | window, shutdown |
| `persist-ref-30` | reference, MariaDB | 30 s (`default.conf`'s) | ramp, 4 a second | window (120 s) |
| `persist-pg-30` | fastrsc, Postgres | 30 s | ramp, 7 a second | window (120 s) |
| `persist-pg-3` | fastrsc, Postgres | 3 s | ramp, 7 a second | window (120 s): the store's ceiling |

Outputs under `~/projects/openrsc/fastrsc-data/perf/<run>/` (`report.md`, the recording, the database's
counters, `statements.tsv`, `waits.tsv`, `logins.tsv`), the logs beside them.

## Where fastrsc's Postgres time goes

From `persist-pg-300`'s window (300 s, 1,997 online, the stock 300 s autosave; 2,568 saves, 285 logins of the churning
sample): `pg_stat_statements` over the window, divided by the saves or the logins whose statements they are, and
pgjdbc's round trips traced inside each save's transaction.

**A save** is one transaction on a lane, 5.7 round trips (measured), and these statements on average:

| Statement | Per save | WAL bytes per call |
|---|---|---|
| `SET SESSION CHARACTERISTICS … READ COMMITTED` (`Database.transaction` sets the isolation on every transaction; pgjdbc sends it each time) | 1 (1.38 over every write transaction) | 0 |
| `BEGIN` (sent with the first statement, no round trip of its own) | 1 | 0 |
| `UPDATE sessions SET saved_at = now() …` (the session check) | 1.00 | 176 |
| `UPDATE characters SET …` (the head: tile, fatigue, login, counts) | 0.95 | 311 |
| `DELETE FROM character_items WHERE character_id, container, slot` (batched) | 0.55 | 329 |
| `INSERT INTO character_items … ON CONFLICT` (multi-row, by batch size) | 0.54 | 3,000 to 8,700 |
| `INSERT INTO character_skills … ON CONFLICT` | 0.29 | 2,200 to 4,300 |
| `INSERT INTO character_cache … ON CONFLICT` | 0.25 | 1,900 to 3,400 |
| `INSERT INTO character_progress … ON CONFLICT` | 0.23 | 900 to 4,700 |
| `SELECT 1 FROM ONLY characters … FOR KEY SHARE` (each inserted child row's foreign key, server-side, no round trip) | 1.75 | 88 |
| `COMMIT` | 1 | the commit record |

- **WAL: 5.9 kB a save** (15.1 MB over the window), 0.6 full-page images a save. The rewritten rows are a handful: 1.7
  inserted, 4.0 updated and 0.5 deleted tuples a save.
- **Time**: a save takes 9.4 ms at the median, but executing its statements takes under 0.5 ms (all statements of the
  window, saves, logins and heartbeats together, executed in 1.2 s of 300). The rest is the commit's WAL flush
  (`synchronous_commit=on`, one fsync per commit, grouped when commits coincide). Sampling the client backends every
  200 ms, the active ones were waiting on `LWLock:WALWrite` 788 times and on `IO:WalSync` 458 times, and on the CPU
  55 times: over 95% of a save's time in Postgres is the commit's flush. The p99, 522 ms, is the same wait on a disk
  the box's other agents share.
- **Locks**: no lock waits sampled, no deadlocks. The session row is locked from the check to the commit.
- **CPU**: Postgres used 4.0 s of CPU in the window, 1.6 ms a save, 0.013 cores; the deployment's JVM 0.43 cores.

**A login** is three transactions and about 35 statements (per churning login, measured):
- the password and ban (`loginData`): a read-only snapshot, `BEGIN READ ONLY`, `SET … REPEATABLE READ`, one `SELECT`,
  `SET … READ COMMITTED` back;
- the load: a read-only snapshot, the same three settings and **11 `SELECT`s** (identity, character id, head, skills,
  items, cache, progress, settings, iron man, friends, ignores);
- the claim: a transaction that locks the session row (`INSERT … ON CONFLICT DO NOTHING`, `SELECT … FOR UPDATE`), tests
  the holder's world (`alive`), bumps the epoch, then **reads the character again**, the same 11 `SELECT`s under the
  lock.

**Not on the tick.** No round trip ran on the game thread in any stretch of any run: 0 in the window and 0 in the
storm, against upstream's (below).

## Head to head: a full world under the stock autosave

The window of each 300 s run with the whole world in: the reference's from `persist-ref-300r` (a 4/s ramp, 1,996
online), fastrsc's from `persist-pg-300` (after its storm, 1,997 online). 300 s is one whole autosave interval, so every
player saved about once, plus the trades' forced saves and the churning sample's logout saves. The factor is upstream's
over fastrsc's (above 1: fastrsc better).

| Measure | Upstream on MariaDB | fastrsc on Postgres | Factor |
|---|---|---|---|
| Saves in the window (a second) | 2,513 (8.4) | 2,568 (8.6) | the same load |
| Save latency, p50 / p99 / max | 36.8 / 224 / 1,522 ms | 9.4 / 522 / 930 ms | 3.9× / 0.43× / 1.6× |
| Round trips a save | 59.5 | 5.7 | 10.4× |
| Statements a save (every statement of the window over its saves) | 58.6 | 11.8 | 5.0× |
| Log bytes a save (InnoDB redo; Postgres WAL) | 53.8 kB | 5.9 kB | 9.1× |
| Bytes the database's processes wrote, a save (`/proc/<pid>/io`) | 155 kB | 21.8 kB | 7.1× |
| Database CPU, a save | 31.9 ms | 1.57 ms | 20× |
| Database CPU, cores over the window | 0.267 | 0.013 | 20× |
| The tick blocked on the database: mean a tick / worst tick | 13.9 ms / 1,374 ms | 0 / 0 | none in fastrsc |
| Login, the client's p50 / p99 (the churning sample, under the autosave) | 180 ms / 2.41 s | 340 ms / 1.22 s | 0.53× / 2.0× |
| The store's login work, p99 (upstream's login request on its login thread; fastrsc's load / claim) | 536 ms | 29 / 291 ms | 1.8× |
| The server JVM's CPU, cores | 1.11 | 0.43 | 2.6× |
| Shutdown: the last save committed after the saves began | +129 s (after the 30 s countdown) | +10.4 s | 12.4× |
| Shutdown: database CPU | 75.0 s | 2.1 s | 36× |

- **Upstream's saves are one thread's.** Its login thread runs every save, then the logins, one statement at a time on
  its one connection (LoginExecutor.java:57-74, MySQLDatabaseConnection.java:116-126); at 8.4 saves a second it spent
  39.9% of the wall clock in round trips. Each statement costs it three: `isValid(2)` (a ping) and `SELECT
  CURRENT_DATE` (MySQLDatabaseConnection.java:91) before the statement itself, on every `getConnection()`: 37.5 of its
  58.6 statements a save are selects.
- **Upstream's tick waits on the database.** Every login's completion runs
  `MySqlGameLogger.run(PlayerOnlineFlagQuery)` on an event thread inside the tick's `invokeAll`
  (LoginRequest.java:144-147, LoginPacketHandler.java:570, ActionSender.java:2068, World.java:678,
  MySqlGameLogger.java:135-137), four round trips; 1,339 of them in the window held its ticks 4.3 s in all, 1.37 s in
  the worst tick. Its game logs (chat, trades, logins) are another thread's 118 round trips a second. fastrsc's game
  thread made none.
- **fastrsc's p99 save is worse**, and its p50 login. Both are the commit's WAL flush, waited for by a save holding
  one of the eight lanes' connections (below): Postgres fsyncs every commit, and eight lanes commit independently,
  where upstream's one thread commits one save at a time with InnoDB's own group flush. The login also runs its three
  transactions one after another in the login lane (password, load, claim), each with its commit or snapshot.
- **The ticks** in these windows: upstream 973 ms mean (p99 1,617 ms) against its 640 ms budget, fastrsc 220 ms (p99
  384 ms) on the same box. That is the whole engine, not the store; `docs/performance.md` has it.

## One save at a time (`persist --micro true --bank <slots>`: `perf/persist-micro-bank160`, `-bank1200`)

`PersistMicro`: fastrsc's own `PgCharacterStore.write` (reached by reflection) and the session check, one transaction a
save as the store's, on an embedded Postgres with the bench's durability settings and the store's connection settings
(`reWriteBatchedInserts`, `prepareThreshold=3`), autovacuum off and the tables vacuumed after the first save. 200
characters of 18 skills, 30 inventory items, 20 cache keys and 12 quests, each save measured over all 200: statements
from `pg_stat_statements` (the server-side foreign-key checks among them), WAL from the insert position. The times are
the box's fsync, which the other agents' I/O moves; the counts and bytes do not move.

| Save | Bank of 160: statements | WAL bytes | ms | Bank of 1,200: statements | WAL bytes | ms |
|---|---|---|---|---|---|---|
| the first (every row new: 190 or 1,230 item rows) | 259 (246 of them foreign-key checks) | 52,284 | 16.8 | 1,306 (1,286 foreign-key checks; 13 multi-row item inserts) | 272,659 | 34.5 |
| nothing changed: the session check alone | 1 | 127 | 5.8 | 1 | 127 | 5.6 |
| the tile only | 2 | 279 | 4.0 | 2 | 279 | 5.6 |
| one bank slot's amount | 2 | 425 | 4.0 | 2 | 425 | 5.8 |
| one inventory slot's amount | 2 | 358 | 5.7 | 2 | 426 | 4.2 |
| one skill's experience | 2 | 348 | 4.7 | 2 | 348 | 19.3 |
| one cache key | 2 | 343 | 7.0 | 2 | 343 | 3.9 |

After its first save a character costs what changed, whatever its bank holds; the bank's size shows only at its first
save and at every load, which reads every row.

## The store notes, measured

The pg-only agent's four notes on fastrsc's store, against `persist-pg-300`'s window and the micro-measure:

1. **"A load is about 11 queries."** Confirmed: 11 `SELECT`s (identity, character id, head, skills, items, cache,
   progress, settings, iron man, friends, ignores), 1.98 of each per login in the window, plus `BEGIN READ ONLY` and two
   `SET SESSION CHARACTERISTICS` (to repeatable read and back). But a login does more than a load: its claim reads the
   same 11 again under the session lock, and the password check is a snapshot of its own, so a login is three
   transactions and about 35 statements.
2. **"A save is one round trip per table touched."** Roughly confirmed: 5.7 round trips a save measured, for a save
   touching the session, the head and on average one or two of items, skills, cache and progress. Two of the round
   trips touch no table: `SET SESSION CHARACTERISTICS … READ COMMITTED`, sent before every transaction (the default
   already), and the `COMMIT`. Inside the tables, items go as one statement per batch (deletes pipelined, inserts
   rewritten multi-row), and every inserted child row costs a server-side foreign-key check (1.75 a save in the window,
   1,286 for a 1,200-slot first save).
3. **"Every save rewrites `sessions.saved_at`."** Confirmed: 2,571 `UPDATE sessions SET saved_at = now() …` for 2,568
   saves in the window, 176 bytes of WAL each there (110 in the micro-measure); a save of an unchanged character is that
   update, its commit record and one fsync: 127 bytes of WAL, 4 to 6 ms of the box's fsync. In the window it was the
   statement with the most execution time (254 ms of the window's 1.2 s).
4. **"Items are one row per slot."** Confirmed: a 1,200-slot bank is 1,200 rows (1,230 with the inventory); its first
   save writes 273 kB of WAL in 1,306 statements (35 ms), against 52 kB for 160 slots. Afterwards dirty tracking keeps
   it cheap: one changed slot is 425 bytes of WAL at 160 slots or 1,200. The cost that stays is the load's, every row
   read at each login (twice, per note 1).

## Saves a second, sustained

Upstream's autosave at `default.conf`'s 30 s (`persist-ref-30`) asks 2,000 players for 67 saves a second. Its one login
thread reached **22.1 saves a second** in the window, 90.7% of its wall clock in round trips, at 35 ms a save at the
median: its ceiling on this box. The logins it runs after the saves in each pass starved meanwhile: after a 4/s ramp
and ten more minutes only 937 players were in, 27,911 login attempts had gone unanswered, and in the window it answered
20 logins in 120 s, a client waiting 20 s for one.

fastrsc met the same 30 s autosave in full (`persist-pg-30`): its 7/s ramp brought 1,982 players in by 286 s with no
login dropped, and the window held **67.9 saves a second** (the 66.7 asked), 9.4 / 189 ms at p50 / p99, 4.4 round
trips and 815 bytes of WAL a save, 0.57 ms of database CPU a save (0.039 cores).

At a 3 s autosave (`persist-pg-3`, a ceiling test no conf asks for) it held **456 saves a second** over its window with
1,473 players in (491 asked), 5.5 / 90 ms at p50 / p99, 3.5 round trips and 248 bytes of WAL a save, the eight lanes
65% of their time in round trips, the database at 0.135 cores. Its sessions were waiting on the WAL: 19,550 samples on
`LWLock:WALWrite` and 3,441 on `IO:WalSync` against 5,399 sample rounds. There the logins starved as upstream's do at
30 s: the login lane's three transactions queue for the same pool of eight connections and the same WAL flush, and the
churning sample was never let back in.

| Saves a second, sustained, on this box | Upstream on MariaDB | fastrsc on Postgres | Factor |
|---|---|---|---|
| The ceiling | 22.1 (one thread, 91% in round trips) | at least 456 (eight lanes, 65% in round trips) | at least 20.6× |
| A 30 s autosave of 2,000 (67 a second asked) | not met: 22.1, 937 players in | met: 67.9, 1,982 in | |

## The login storm

Every player started at once; each server's own limit decides the pace, upstream's 5 logins a tick with the rest
dropped unanswered (LoginExecutor.java:64-69), and fastrsc's the same. A dropped client waits out its 30 s and tries
again, so both storms are slow, and the drop rule, not the store, sets their pace.

| Storm of 2,000 | Upstream on MariaDB | fastrsc on Postgres | Factor |
|---|---|---|---|
| Players in | 1,422 when capped at 1,200 s | 1,982 (99%) in 994 s | |
| Login attempts dropped unanswered (the generator's players and the sample) | 39,743 by the cap | 26,173 | |
| Sampled client logins answered, p50 / p99 | 4.1 / 25.2 s | 0.44 / 1.25 s | 9.4× / 20× |
| The store's login work, p50 / p99 (upstream's login request; fastrsc's claim) | 167 / 472 ms | 17.7 ms (load p99) / 171 ms (claim p99) | 2.8× at p99 |
| The tick blocked on the database: mean / worst tick | 9.6 ms / 1,042 ms | 0 / 0 | none in fastrsc |
| Ticks, mean / p99 / max | 597 / 1,467 / 2,718 ms | 113 / 372 / 1,378 ms | |
| Database CPU, cores | 0.147 | 0.013 | 11× |

Upstream's login thread also ran every autosave that fell due during its 20 minutes (4,079 saves), each before the
pass's logins.

## The shutdown

With the world full, the servers' own stop with everyone's save: upstream's administrator `::shutdown` (its minimum,
30 s of countdown, then `Server.stop`'s unregistering), fastrsc's SIGTERM.

| Shutdown of a full world | Upstream on MariaDB (`persist-ref-300r`, 1,996 online) | fastrsc on Postgres (`persist-pg-300`, 1,997 online) | Factor |
|---|---|---|---|
| The last save committed | +159.1 s (+129 s after the countdown) | +10.4 s, every session saved | 12.4× |
| The process gone | +169.9 s | +11.4 s | 14.9× |
| Database CPU | 75.0 s | 2.1 s | 36× |
| Bytes the database wrote | 278 MB | 22 MB | 12.5× |

Upstream has no shutdown hook: a SIGTERM stops it with nobody saved since their last autosave.

## What the numbers point at, for the store's redesign

In order of what they would buy, from the measures above:

1. **The commit's WAL flush is a save's time.** Over 95% of a save's time in Postgres, and both its p99 and the
   login's p50, are spent waiting on `WALWrite` and `WalSync`; a save's statements execute in under half a
   millisecond. Fewer commits for the same saves (an autosave pass's due characters in one transaction a lane, or
   `commit_delay` grouping) would cut most of it; so would `synchronous_commit=off` for autosaves only, if losing the
   last fraction of a second of autosaves on a crash is acceptable (the final save and the trade's forced saves keep
   it on). The session check stays correct either way: it is inside each character's write, under its row lock.
2. **Logins starve behind saves** at high save rates (`persist-pg-3`), and queue at high login rates
   (`persist-pg-30`'s ramp, a sampled client waiting 6.2 s at the median near 7 logins a second): one login at a time
   in the lane, three transactions each (password, load, claim). Folding the password check into the load's snapshot,
   and the load into the claim (it reads the character again anyway), would make a login one transaction and halve
   its reads; a pool or lane of its own would keep saves from starving it.
3. **Round trips that touch nothing**: `SET SESSION CHARACTERISTICS` before every transaction (1 a write transaction,
   2 a snapshot), the isolation level being the default already; about one round trip in five of a save's.
4. **Foreign-key checks**: one `SELECT 1 … FOR KEY SHARE` a child row inserted, 1,286 in a 1,200-slot first save,
   1.75 a save in the window. They cost no round trip but are a fifth of the window's statements.
5. **The session check's write** (note 3 above) is 127 bytes of WAL and an fsync even for an unchanged character, but
   at these rates it is small next to item 1.

The redesign below takes them in that order.

## The store redesigned (branch `store`)

The redesign the list above points at, step by step on the same bench, each step's jar against the one before it,
then the whole against main's store and upstream's.

**What changed**, in the order the list ranks it:

1. **Grouped commits** (`f402e2a`). A lane is a virtual thread taking its queue in order. The writes waiting at the
   head of its queue, up to 256, commit in one transaction: the session check of every character in one statement,
   each kind of row of all of them in one batch, one commit and one log flush. An executor pass asks for its saves
   together (`CharacterStore.saveAll`), and so do the shutdown and the replays' SAVED digests; writes that arrive while
   a commit waits on the flush share the next one. A character whose session was lost is left out and refused with
   `SessionLost`, the others committed; any other failure writes the transaction again one character at a time, so it
   fails only the character it is about. When a save happens is upstream's; only the commit's mechanics change, and in
   lockstep the pass still waits for each save at the tick boundary.
2. **A login is a read and a claim** (`4375c0e`). The read (`loadForLogin`) is one statement: the identity, its
   password, its ban, its session, the character's head and each of its tables gathered into arrays. The claim is one
   more: it locks the session, tests the holder's liveness and this instance's, takes the next epoch, and reads the
   character again only when the session the read saw was held or has moved since (a save in between had to hold the
   session). Logins have a lane and a connection of their own. Literally one transaction would hold a transaction open
   across the password check and the game thread's other tests (nothing may be written before the password checks);
   the read is one snapshot and the claim one transaction already, so it would buy nothing but an idle transaction.
3. **No round trip that touches nothing** (`d1d230d`). No transaction sets its isolation (read committed is the
   default; a snapshot sets repeatable read in its first statement), single-statement reads run committed as they go,
   and each lane writes on a connection of its own, so no pool check (`isValid`) precedes a save after an idle spell.
4. **The session check without a write of the session** (`30c0cff`, `V8__save_stamp`). The check locks the rows
   (`FOR SHARE`) instead of updating them, and a final save's release is in the same statement. The stamp the check
   wrote (`sessions.saved_at`), which the bench's shutdown count and `EngineOnBackboneTest`'s "nothing written" read,
   is the character's now (`characters.saved_at`), written with the head row, which every save therefore writes.
5. **Evaluated, not changed**: containers stay one row a slot, the foreign keys stay, fillfactor stays the default
   (below).
6. **`lazy_autosaves`** (`bb44017`), a world key, on by default (the user's decision, design §7; the bench turns it
   off unless `--lazy-autosaves true`, as upstream's commits are durable): a transaction of the autosave interval's
   saves alone commits with `synchronous_commit` off. A final save, a forced save (a trade's, a duel's, the bank's,
   the auction house's, content's) and the next save after one asked while another was queued keep waiting for the
   flush.

And from `docs/performance.md`'s "What to optimise next", items 2 and 3 (`4281e67`): the login lane takes a pass's
requests only once it holds nothing of an earlier pass, so a pass past `max_logins_per_server_per_tick` drops the rest
as upstream's does (LoginExecutor.java:64-69); the password is checked right after the login's read, off the game
thread (two game-thread completions a login instead of four); and bcrypt runs on two platform threads per JVM, off the
socket carriers.

**The runs.** The bench above, 2,000 players, a 7 a second ramp and a 120 s window (`--phases ramp,window --window
120`), at an autosave of 30 s (`default.conf`'s: 67 saves a second asked), 3 s (667) or 1 s (2,000). The jars:
- `a9b9590`, the branch's base: main's store (main at `8b13263` has the same server and store sources);
- each step's commit, then `bb44017`, the whole ("final");
- for latency against main, main's `8b13263` with the store's events added and nothing else (`StoreEvents` on its
  `Database.transaction`s), so its saves are timed as the branch's are, from the call to the commit with the lane's
  queue included. The base's runs have no events: their save latency is the transaction's alone (the Tx columns).

Each server is seeded by its own load jar (main's schema is V7, the branch's V8). The box was shared with three other
agents all afternoon, at a load average of 7 to 55, given with each run. The counts, bytes and CPU per save move
little with it; the latencies and the logins move a lot. Outputs: the steps under `perf/persist-store-steps/` (`base-3`
to `s4-3`, `base-30` to `s3-30`, the micro runs), the rest under `perf/` (`persist-main-3`, `-1`, `-300s`;
`persist-store-3`, `-30`, `-1`, `-300s`, `-lazy-3`, `-lazy-30`).

### Step by step

The windows, at a 3 s autosave (about 1,990 online in each):

| Jar | Load | Saves/s | Save p50 / p99 | Tx p50 / p99 | Saves a tx | Round trips a save | Commits a save | WAL a save | WAL fsyncs | DB CPU a save | Ramp login p50 | Window login p50 / p99 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 16-20 | 614 | | 5.2 / 38 ms | 1 | 3.5 | 2.0 | 288 B | 20,241 | 0.28 ms | 14.6 s | 545 ms / 6.36 s |
| 1: grouped commits | 20-36 | 628 | 28 / 1,513 ms | 22 / 1,207 ms | 46.8 | 0.14 | 0.1 | 200 B | 871 | 0.06 ms | 11.3 s | 292 ms / 2.83 s |
| 2: login read and claim | 28-21 | 624 | 24 / 1,197 ms | 19 / 1,193 ms | 47.8 | 0.14 | 0.1 | 197 B | 780 | 0.05 ms | 0.45 s | 239 / 625 ms |
| 3: no empty round trips | 27-34 | 625 | 26 / 385 ms | 20 / 444 ms | 46.2 | 0.11 | 0.0 | 200 B | 827 | 0.05 ms | 0.44 s | 236 / 623 ms |
| 4: session lock, stamp on the head | 38 | 625 | 29 / 879 ms | 22 / 837 ms | 47.4 | 0.10 | 0.0 | 255 B | 919 | 0.07 ms | 0.54 s | 300 / 878 ms |
| final (and items 2, 3) | 43-31 | 631 | 28 / 631 ms | 22 / 591 ms | 47.9 | 0.10 | 0.0 | 253 B | 945 | 0.07 ms | 0.50 s | 294 / 561 ms |

And at 30 s (about 1,995 online):

| Jar | Load | Saves/s | Save p50 / p99 | Tx p50 / p99 | Saves a tx | Round trips a save | Commits a save | WAL a save | WAL fsyncs | DB CPU a save | Ramp login p50 | Window login p50 / p99 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base | 20 | 68.9 | | 5.5 / 189 ms | 1 | 4.45 | 2.3 | 831 B | 3,443 | 0.48 ms | 409 ms | 214 ms / 2.47 s |
| 1 | 21-25 | 68.9 | 13.5 / 2,370 ms | 12.0 / 485 ms | 5.27 | 1.22 | 0.7 | 779 B | 808 | 0.29 ms | 407 ms | 232 ms / 2.17 s |
| 2 | 34-38 | 69.2 | 13.5 / 1,844 ms | 11.9 / 194 ms | 5.25 | 1.24 | 0.6 | 774 B | 843 | 0.30 ms | 527 ms | 256 ms / 1.42 s |
| 3 | 54-50 | 69.2 | 30.6 / 1,368 ms | 26.9 / 896 ms | 5.13 | 0.90 | 0.2 | 735 B | 769 | 0.31 ms | 12.4 s | 342 ms / 1.60 s |
| final | 55-49 | 69.3 | 18.8 / 298 ms | 15.8 / 250 ms | 5.00 | 0.91 | 0.3 | 708 B | 936 | 0.33 ms | 584 ms | 373 / 618 ms |

"Commits a save" is `pg_stat_database.xact_commit` over the saves (an autocommit statement is a commit too); the WAL
and its fsyncs are `pg_stat_wal` and `pg_stat_io`'s; a login is the churning sample's, from the login packet to the
answer, in the ramp (7 a second) and in the window.

- **Step 1** cut a save's round trips 25 times at 3 s (3.5 to 0.14) and 3.6 times at 30 s, the WAL flushes 23 and 4.3
  times, and the database's CPU a save 4.7 and 1.7 times. Its p99 rose: one stall of the shared disk's flush (a commit
  waiting 0.5 to 1 s, every lane at once, which the base's transactions met too) now holds a whole batch, 47 saves a
  lane at 3 s, so it reaches the p99 of the saves where it reached a handful before.
- **Step 2** let the logins through: the login lane no longer queues for the pool's eight connections and the saves'
  flushes, so the sampled ramp's login fell from 11.3 s to 0.45 s at 3 s. A login is 2.0 round trips in the store, the
  read and the claim, against three transactions and about 35 statements before.
- **Step 3** took the isolation `SET`s and the pool's `isValid`: 1.24 round trips a save to 0.90 at 30 s, the commits a
  save from 0.6 to 0.2.
- **Step 4** traded the session's update for a row lock and the head's stamp. The micro-measure (below, against main's
  above) prices it: a save writes about 107 bytes of WAL more than main's, whatever it changed (234 against 127 for an
  unchanged character, 340 against 279 for a tile), since the stamp rewrites the head (129 bytes) where only a change
  did, and the lock is 54 bytes where the update was about 110. At 3 s, where many saves change nothing, the bench's
  WAL a save rose from 200 to 255 bytes; at 30 s, where most saves move the head anyway, it fell from 735 to 708 (the
  final jar against step 3's; step 4 alone was not run at 30 s). The stamp is only read by the bench's shutdown count
  and one test; without it the check would be the lock alone.
- The **latency columns** move with the box more than with the steps: the 30 s runs of step 3 and of the final jar
  ran at a load of 50 to 55 against the base's 20. Step 3's ramp at that load queued its logins behind each other
  (12.4 s at the median); the final jar's lane bound dropped the excess instead (below), and the logins it answered
  came in 584 ms.

### Evaluated, not changed (`persist --micro true`: `perf/persist-store-steps/micro-bank160`, `-bank1200`)

`PersistMicro` on the final store, 200 characters a save kind as before, and two variants of the schema measured on
the same saves: the child tables without their foreign keys, and each container as one row (a `bytea` of 13 bytes a
slot).

| Save | Bank of 160: statements / WAL / ms | without foreign keys | Bank of 1,200: statements / WAL / ms | without foreign keys |
|---|---|---|---|---|
| the first save | 260 / 52,303 B / 12.3 | 14 / 52,219 B / 9.6 | 1,307 / 272,678 B / 32.9 | 21 / 272,609 B / 22.7 |
| one bank slot's amount | 3 / 532 B / 26.7 | 3 / 530 B / 3.8 | 3 / 532 B / 4.3 | 3 / 531 B / 6.3 |
| a deposit (10 inventory slots out, 10 bank amounts up) | 14 / 3,582 B / 4.9 | 14 / 3,628 B / 3.7 | 14 / 3,608 B / 5.0 | 14 / 3,699 B / 5.9 |
| a refill (10 inventory slots in) | 14 / 2,517 B / 5.3 | 4 / 2,464 B / 4.2 | 14 / 2,482 B / 5.4 | 4 / 2,424 B / 4.4 |

The containers' writes alone (the item rows' statements; for one row a container, its rewrite and commit):

| Save | One row a slot, bank of 160 | One row a container | One row a slot, bank of 1,200 | One row a container |
|---|---|---|---|---|
| the first save | 38,794 B | 2,213 B | 251,243 B | 11,064 B |
| one bank slot's amount | 288 B | 1,615 B | 288 B | 10,717 B |
| one inventory slot's amount | 223 B | 170 B | 288 B | 265 B |
| a deposit | 3,240 B | 1,986 B | 3,267 B | 11,082 B |
| a refill | 2,197 B | 562 B | 2,163 B | 600 B |
| the read | the whole character's login read, 1.44 ms | the containers', 0.10 ms | 3.82 ms | 0.19 ms |

- **Foreign keys stay.** Their checks are server-side and cost no round trip; their lock of the character's row is
  54 bytes of WAL a save that inserts child rows, however many it inserts. Only a first save gains from dropping them
  (12.3 to 9.6 ms at 160 slots, 32.9 to 22.7 at 1,200), and a first save happens once a character.
- **Containers stay one row a slot.** One row a container writes less for every save kind but one: an inventory slot
  170 against 223 bytes, a deposit 1,986 against 3,240 at 160 slots, a refill 562 against 2,197, and its read is
  quicker. The one is a bank's single slot, which rewrites the whole bank: 1,615 against 288 bytes at 160 slots,
  10,717 at 1,200, and a deposit at 1,200 slots 11,082 against 3,267. What would win is the inventory and the
  equipment as one row each and the bank a row a slot. It is not done: WAL bytes are not what limits the store (its
  flushes and round trips are, above), and it is a schema change with its own migration and replays.
- **Fillfactor stays the default.** The hot tables' updates were already 91 to 100% HOT in every window
  (`pg_stat_user_tables`), so leaving room on the pages would buy nothing.

### `lazy_autosaves` (item 6, on by default)

| Run | Load | Saves/s | Save p50 / p99 | Tx p50 / p99 | WAL fsyncs | Window login p50 / p99 |
|---|---|---|---|---|---|---|
| 3 s, durable (`persist-store-3`) | 43-31 | 631 | 28 / 631 ms | 22 / 591 ms | 945 | 294 / 561 ms |
| 3 s, lazy (`persist-store-lazy-3`) | 19-12 | 632 | 6.1 / 66 ms | 4.5 / 65 ms | 661 | 173 / 413 ms |
| 30 s, durable (`persist-store-30`) | 55-49 | 69.3 | 18.8 / 298 ms | 15.8 / 250 ms | 936 | 373 / 618 ms |
| 30 s, lazy (`persist-store-lazy-30`) | 31-19 | 69.0 | 4.2 / 77 ms | 3.6 / 74 ms | 706 | 208 / 796 ms |

A periodic save's transaction no longer waits for its flush: its median falls from 16 to 22 ms to 3.6 to 4.5 ms.
The lazy runs had the quieter box, so part of the p99's fall is the box's. The trade, which the user took (design §7):
on a crash of Postgres or the box, the autosaves committed in the last moments before it (at most three times
`wal_writer_delay`, 600 ms at its default) are lost, each character as its save before; final and forced saves stay
durable. Every other run on this page has it off.

### The login lane and bcrypt (items 2 and 3)

The ramps of the same bench, 7 logins a second, before items 2 and 3 (step 4's jar) and after (the final jar), from
the server's flight recording (`jdk.ThreadCPULoad`, `jdk.ExecutionSample` with BCrypt in the stack):

| Ramp | Load | Carriers (cores) | bcrypt's threads (cores) | bcrypt's samples on | Players' logins unanswered | Sampled login p50 / p99 |
|---|---|---|---|---|---|---|
| 3 s, step 4 (`s4-3`) | 38 | 0.236 | | the world's virtual workers: 6,356 | 0 | 538 ms / 1.20 s |
| 3 s, final (`persist-store-3`) | 43-31 | 0.028 | 0.190 | `bcrypt` threads: 6,570 | 66 | 505 / 976 ms |
| 30 s, step 3 (`s3-30`) | 54-50 | 0.220 | | the world's virtual workers: 8,052 | 0 | 12.4 / 12.8 s |
| 30 s, final (`persist-store-30`) | 55-49 | 0.034 | 0.199 | `bcrypt` threads: 6,988 | 365 | 584 ms / 1.82 s |

- **bcrypt is off the carriers**, which keep the sockets: 0.028 to 0.034 cores, against 0.22 to 0.24 when the checks
  ran on them. The checks cost the same CPU on their own two threads, which also cap how many run at once.
- **The lane is bounded.** A login holds the lane from its request to its answer: its read, its bcrypt, its claim and
  its two waits for the game thread between ticks. When that is slower than the requests come, the requests past the
  tick's five are dropped, as upstream's pass drops them, where the lane before queued them without bound: on the box
  at a load of 50, the step 3 ramp's logins waited 12 s, and the final jar answered its logins in 0.6 s and left 365
  of 2,254 tries unanswered, each tried again after its 30 s. On a quieter box (the 1 s and lazy runs, loads 7 to 31)
  it left 15 to 141.

### Against main and upstream

Main's store from the base's runs (the same sources as main) and from main with the events added; upstream from the
runs above (`persist-ref-30`, the same 30 s autosave). Upstream's save latency is `savePlayer`'s time on its login
thread, the request's wait in the login executor's set not in it; the branch's includes its lane's queue.

| Measure | Upstream on MariaDB | Main's store | The branch's store | Against upstream | Against main |
|---|---|---|---|---|---|
| Sustained saves a second, the ceiling | 22.1 (one thread, 91% in round trips) | 779 at a 1 s autosave, its logins starved: 1,116 players in (`persist-main-1`) | at least 1,564 at 1 s with 1,996 in, the eight lanes at 0.75 of one lane's time in round trips (`persist-store-1`) | at least 70× | at least 2.0× |
| A 30 s autosave of 2,000 (67 a second asked) | not met: 22.1, 937 players in | met: 68.9 (`base-30`) | met: 69.3 (`persist-store-30`) | 3.1× | |
| Round trips a save, at 30 s | 59.4 | 4.45 | 0.91 | 65× | 4.9× |
| Log bytes a save, at 30 s (InnoDB redo; WAL) | 49.9 kB | 831 B | 708 B | 70× | 1.2× |
| Database CPU a save, at 30 s | 26.2 ms (0.579 cores) | 0.48 ms (0.033 cores) | 0.33 ms (0.023 cores) | 79× | 1.5× |
| WAL flushes over the 30 s window | | 3,443 | 936 | | 3.7× |
| At 3 s: saves a second, players in | | 275, 654 in, 25,853 login tries unanswered in the ramp (`persist-main-3`, load 48) | 631, 1,992 in (`persist-store-3`, load 43-31) | | 2.3× |
| At 3 s: save p50 / p99, the queue included | | 120 ms / 2.57 s (its transactions 7.5 / 77 ms) | 28 / 631 ms | | 4.3× / 4.1× |
| At 3 s: round trips, WAL flushes, database CPU a save | | 3.41, 11,672 in all, 0.36 ms | 0.10, 945, 0.07 ms | | 34×, 12×, 5.1× |
| At 1 s: save p50 / p99 | | 475 ms / 3.29 s (779 a second) | 58 / 766 ms (1,564 a second) | | 8.2× / 4.3× |
| A login in the store | | three transactions (password, load, claim), about 35 statements | 2.0 round trips: one read, one claim | | |
| Login, the churning sample's p50 / p99 in the window, at 30 s | 20.3 s (one login answered in 120 s) | 214 ms / 2.47 s (load 20) | 373 / 618 ms (load 55-49) | | 0.57× / 4.0× |

- **Main's lanes queue.** At 3 s its transactions took 7.5 ms at the median, but a save waited 120 ms from its call
  to its commit: eight lanes, one transaction a save, each waiting for its own flush. Its logins starved behind them
  (654 players in at 3 s, 1,116 at 1 s). The branch's lanes take what waits as one transaction, and its logins have
  their own lane and connection.
- **The p99 is still the shared disk's flush stalls.** Every run here shared its disk with the other agents' builds,
  tests and databases; a stall holds every lane's batch at once.

**The stock 300 s autosave**, its storm and its shutdown, main's store (`persist-main-300s`) and the branch's at its
head (`bb4d7e4`, `persist-store-300s`) run one after the other at a load of 36 to 48, upstream from the head to head
above (`persist-ref-300r`, its window after a ramp):

| Measure | Upstream on MariaDB | Main's store | The branch's store | Against upstream | Against main |
|---|---|---|---|---|---|
| Saves in the window (a second), online | 2,513 (8.4), 1,996 | 2,846 (9.5), 1,996 | 2,837 (9.5), 1,998 | the same load | |
| Save p50 / p99 | 36.8 / 224 ms (`savePlayer` alone) | 18.9 ms / 2.32 s, the queue included (its transactions 13.0 / 919 ms) | 14.3 / 538 ms (its transactions 12.8 / 409 ms) | 2.6× / 0.42× | 1.3× / 4.3× |
| Round trips a save | 59.5 | 5.38 | 3.07 (1.32 saves a transaction) | 19× | 1.8× |
| Commits a save | | 3.5 | 1.0 | | 3.5× |
| Log bytes a save | 53.8 kB | 5.0 kB | 5.1 kB | 10.6× | 0.98× |
| WAL flushes in the window | | 2,276 | 1,724 | | 1.3× |
| Database CPU a save | 31.9 ms | 1.45 ms | 1.46 ms | 22× | 1.0× |
| Login, the churning sample's p50 / p99 in the window | 180 ms / 2.41 s | 417 ms / 4.47 s | 339 ms / 1.09 s | 0.53× / 2.2× | 1.2× / 4.1× |
| Storm: players in | 1,422 at the 1,200 s cap | 1,981 in 1,175 s | 1,962 at the 1,200 s cap | | |
| Storm: sampled logins answered, p50 / p99 | 4.1 / 25.2 s | 899 ms / 5.90 s | 370 ms / 2.75 s | 11× / 9.2× | 2.4× / 2.1× |
| Storm: the store's login work, p99 | 472 ms (the login request) | 57 ms (load), 379 ms (claim) | 15 ms (read), 157 ms (claim) | | |
| Shutdown: every session's save committed | +129 s after the 30 s countdown | +15.5 s (1,996) | +0.17 s (1,997) | | 93× |
| Shutdown: the process gone | +169.9 s | +16.8 s | +1.6 s | 104× | 10× |
| Shutdown: database CPU / bytes it wrote | 75.0 s / 278 MB | 2.39 s / 27.4 MB | 0.71 s / 7.4 MB | 106× / 37× | 3.4× / 3.7× |

- At 300 s the saves are sparse (1.32 a transaction), so a save costs about what main's does in bytes and CPU; the
  gain is the round trips and commits it does not make and the queue it does not wait in. The WAL a save is the
  same within 2%: the head's stamp costs what the session's update did, since nearly every save rewrites the head.
- The storm's pace is the drop rule's, for both (five logins a tick, a dropped client back after its 30 s); the
  logins answered come in 2.4 times faster than main's.
- The shutdown's saves are one `saveAll`: each lane commits its share in transactions of up to 256.

## Not measured

- **The game thread's time blocked on fastrsc's store** is zero by tracing pgjdbc's round trips by thread; a tick
  waiting on a store future some other way (a `join`) would not show there. None was seen in the ticks' phases either.
- **Upstream's save latency** is `savePlayer`'s duration on its login thread; the time a save request waited in the
  login executor's set before the pass took it is not in it (main's store, without the store's events, timed its
  transaction likewise; the branch's and main's with the events time a save from its call, its lane's queue
  included).
- **Upstream on Postgres, fastrsc on MariaDB**: neither is run live (design §7).
- **A quiet box**: every run shared the box with other agents' builds and tests; the latencies and maxima are this
  box's on this day, the counts and bytes are not.
- **Upstream's 3 s autosave**: not run, its 30 s run already holding its one thread at 91%.
- **The bytes written per process** include each database's own background writing (checkpoints, page flushes) over
  the stretch, charged to the saves of that stretch.
- **Main's store at 30 s with the store's events**: its first run seeded the branch's V8 schema, which main's session
  check cannot write, and was discarded; the base's run stands for it, its transactions timed alone. Nor the i5
  stand-in's r1 and r2 after items 2 and 3 (`perf/i5-r1-store-30c0cff` is r1 before them).
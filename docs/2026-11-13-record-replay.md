# fastrsc: record/replay harness

Design, 2026-11-13. Companion to `2026-11-13-design.md` §2–§4: how the bot ITs' sessions with the
reference become a reusable input corpus, and how a replay is compared tick by tick.

**Line references**
- `S/…` is the lab fork, `server/src/com/openrsc/server/…`, at `lab/main` `5c83e9107`. That is also
  headless-bot-java's `openrsc` submodule.
- `P/…` is the lab fork's `server/plugins/com/openrsc/server/plugins/…`.
- `B/…` is headless-bot-java at `0033f54ba`, and `IT/…` is its
  `integration-tests/src/test/java/openrsc/it/…`.

The hooks are designed against the lab fork. The port onto `273e630b6` moves line numbers, not the
shape. "(inferred)" marks what I read off the code but did not run.

## 0. Decisions

1. **Record on the server, at the point where input is consumed.** Never record on the host. How the
   host paced the world then stops mattering: stepped or client-paced, heartbeats on the wall clock,
   launch races. The recording states which tick consumed which bytes.
2. **A recording is per-connection byte streams plus per-tick marks.** Each connection has an inbound
   and an outbound stream. The marks say "inbound up to offset O must be in before tick k" and
   "outbound had reached offset O at the start and at the end of tick k". There is also a state
   digest per tick.
3. **Replay always runs host-exclusive lockstep.** The driver is a TCP client plus eleven control
   calls (§4.5). The same driver replays into the reference (the determinism check) and into fastrsc.
4. **The corpus is recorded against the reference jar, not the lab fork.** The lab fork changes
   Coleslaw's timings (design §3), so its recordings are no spec for fastrsc. They are still the way
   to shake out the recorder and to measure the lab fork's remaining nondeterminism.
5. **Faithful recording needs reference patches beyond the hooks** (§7):
   - a boot seed (R2);
   - a replayable clock origin (R3);
   - input gated per connection (R6);
   - logins and logout saves completing between ticks (R1);
   - the session ID drawn from the seed (R5).

## 1. What is recorded per lease

### 1.1 The harness the recorder sees through

- **Loading.** The host loads the server jar in a class loader of its own, one per `TestWorld`
  (IT/EmbeddedServers.java:674-695). It drives the server by reflection through 27 methods
  (:112-170). Only `java.*` types cross (S/EmbeddedServer.java:21-23).
- **Settings.**
  - The ITs' `SETTINGS` (IT/EmbeddedServers.java:59-73), including `session_id_sender_timer=0`.
  - `lockstep=true` (:82-92).
  - The `ServerKind` overlay, and `server_name=embedded<N>` numbered by boot order (:356-359).
  - `start` adds `server_port=0`, `io_threads=1`, SQLite in memory and no websockets
    (S/EmbeddedServer.java:94-103).
- **Lease, in order:**
  1. `acquire` → `resume` (IT/EmbeddedServers.java:338-341).
  2. `describe`: `seed(test.hashCode())`, then `mark` (B/integration-tests/…/ServerPool.java:316-326).
  3. Only for `@WallClock`: `tickLength(128)` and `lockstep(false)` (IT/ServerHarness.java:101-105,
     IT/EmbeddedServers.java:445-457).
  4. `step`: `hostExclusive(true)` and a `TickedWorld` (:459-485).
- **One `TickedWorld.tick`** (IT/TickedWorld.java:133-191):
  1. `stepSwarm`.
  2. Wait up to 5 s for bot launches.
  3. `wrote(user, conn.bytesWritten)` for every gated bot.
  4. `tickOnce(10 s)`.
  5. Read `bundlesSent`. Release each bot once per 79-bundle it was sent, and wait for its turn to
     end.
- **The server's gate.** In host-exclusive mode, `due()` requires all of these
  (S/LockstepGate.java:203-224):
  - a permit;
  - `allRead()`: every *player's* `bytesHandled ≥ bytesAcked` (:263-271);
  - `LoginExecutor.idle()`;
  - the auction house idle, for at most 1 s.

  `tickOnce` returns once the tick counter moves (:289-306). A player's bundle is followed by one
  empty 248 frame (S/model/entity/player/Player.java:2579-2591), and the bot ends its tick on that
  frame (B/core/…/runtime/AccountLoop.java:755).
- **Teardown.**
  - `TestBot.close` calls `releaseWorld`: `hostExclusive(false)` and `hostDrive(false)`
    (IT/EmbeddedServers.java:577-597). **The logout ticks are client-paced.**
  - Closing the lease calls `release` (:604-652): `beforeTick(null)`, then, asynchronously, `reset()`
    and `pause()`. `reset()` stops the server and boots a fresh `Server` on the same port, with a new
    world, in-memory DB, RNG and `LockstepGate` (S/EmbeddedServer.java:361-365).
- **Sweeps lease servers directly** (IT/TransportEntryIT.java:819, IT/CombatCampSweepIT.java:177):
  - up to `poolSize()` independent servers at once;
  - no `describe`, so no seed;
  - no `step`, so client-paced lockstep, with the swarm stepped from `beforeTick` on the game thread
    (IT/EmbeddedServers.java:517-536, S/LockstepGate.java:356-370);
  - one lease spans many cases. `testreset` resets the account, not the world
    (P/authentic/commands/TestSetup.java:70-73).

### 1.2 Host calls, and which of them mutate the server

| Call | Effect on the server | Recorded as |
|---|---|---|
| `init`, `start(conf, overrides)`, `reset()` | Boot | META + INIT |
| `seed(long)` | Reseeds the server RNG and redraws the PID order (S/EmbeddedServer.java:217-226) | HOST, replayed |
| `lockstep(bool)` | Flips `LOCKSTEP`, which gates `now()`, `deferJoin`, the 248 frame and plugin retire (:232-235) | HOST. `false` marks the lease wall-clock: not replayable |
| `tickLength(int)` | Rewrites `GAME_TICK`, `WALKING_TICK`, `DURATION_TICK` and `MILLISECONDS_BETWEEN_CASTS` (:254-260). It also rescales the tick counter, because `getCurrentTick` divides by `GAME_TICK` (S/Server.java:1290-1292) | HOST. Wall-clock leases only |
| `pause()`, `resume()` | Shift the tick clock; the count continues (S/Server.java:1323-1344) | HOST. Between leases only |
| `hostExclusive`, `hostDrive`, `step`, `ack`, `wrote`, `tickOnce`, `awaitNextTick` | Pacing: they decide *when* a tick runs, never what it does | HOST (informational). Replay ignores them |
| `beforeTick(Runnable)` | Host code on the game thread before each tick | HOST, plus HOOK each time it runs |
| `mark(String)` | A log line | MARK (an annotation) |
| `port`, `logFile`, `tick`, `gameTick`, `durationTick`, `now`, `bundleNow`, `bundlesSent`, `players`, `groundItems`, `holdings`, `close` | Read only. `players`, `groundItems` and `holdings` iterate world state from the host thread; in a client-paced lease that races a tick, but reads only (inferred) | Not recorded |

**`beforeTick` hooks.**
- The only one installed is the swarm's coordinator pass, `stepSwarm()` (IT/EmbeddedServers.java:531-535,
  B/core/…/swarm/SwarmRunner.java:1321-1325).
- Its only handle on the server is `now()` (`runInStep`, :1313-1317; IT/EmbeddedServers.java:523).
- It launches bots and steps scripts, and every one of those effects reaches the server over TCP.

**So no host call mutates game state outside the wire except `seed`, `lockstep`, `tickLength` and
`reset`.**

`::testreset` and `::setcachekey` are chat commands (P/authentic/commands/TestSetup.java:86-101).
They are applied inside the tick that drains the packet, so they are ordinary inbound bytes.

### 1.3 Contents

| Part | Content |
|---|---|
| META | <ul><li>Format version.</li><li>Reference git sha and embedded-jar sha256.</li><li>Data-root digest: `conf/`, `database/sqlite` with the custom-addon recipe (IT/EmbeddedServers.java:697-731), plugins.</li><li>Base conf name and sha256.</li><li>**The full resolved settings**, sorted.</li><li>`ServerKind` label, `server_name`.</li><li>Boot seed, clock origin, `GAME_TICK`, `DURATION_TICK`.</li><li>sha256 of the RSA modulus; JDK; recorder options.</li></ul> |
| Lease | Test label, lease sequence, world, seed, bot sha. END adds the test outcome |
| INIT | Digest of the booted world before tick 0 (§1.4) |
| Connections | <ul><li>CONN_OPEN: ordinal in accept order, client port (information only), tick, inside a tick or not.</li><li>PEER_CLOSE.</li><li>SERVER_CLOSE, at an outbound offset.</li></ul> |
| Inbound | <ul><li>IN: raw bytes as the socket delivered them, plus `outSeen`, the server's outbound offset on that connection when the tap saw them.</li><li>DELIVER(conn, k, offset): bytes up to `offset` must be in before tick k.</li><li>CLIENT_CLOSE(conn, k).</li></ul> |
| Outbound | <ul><li>OUT: raw bytes as written to the socket. That covers the session ID, the login response, the config block, encoded frames and the 248s.</li><li>OUT_FENCE(conn, k, `pre`\|`end`).</li></ul> |
| Events | <ul><li>LOGIN(conn, username, client version, response, ISAAC keys or none).</li><li>JOIN(conn, k, server index).</li><li>LOGOUT(username, tick of the unregister, tick of the removal, and its thread).</li><li>SESSION_ID(conn, value, width 0/4/8).</li></ul> |
| Host | HOST(call, args, tick, inside a tick or not, thread); HOOK(k); MARK(text) |
| Digest | TICK_START(k); TICK_END(k, digest) every tick |
| Async | ASYNC(kind, tick, detail): something ran off the game thread while a tick ran, or a completion landed late. Together these records are the reference's open nondeterminism |

**DELIVER: the tick that consumes the bytes.**
- **A logged-in packet** is due at the tick whose drain took it, `Player.processIncomingPackets`
  (S/…/Player.java:2494). The offset is the end of the last packet queued for that player when the
  drain ran. That includes packets the `PACKET_LIMIT` check dropped (:2411).
- **A pre-login packet** (S/net/RSCConnectionHandler.java:94-108):
  - a login that succeeded is due at its JOIN tick, the `LockstepGate.ticked()` that queued the held
    join (S/LockstepGate.java:402-410);
  - anything else is due at the first tick to start after it was handled: a 19 config request, a
    failed login, an ignored frame of 10 bytes or fewer.
- **A peer close** is due at the first tick to start after `channelInactive`. If the close fell inside
  tick k before the logout phase (S/Server.java:850-852), the recorder also writes ASYNC: a replay can
  only close between ticks.

For host-exclusive leases this is exact, heartbeats included: the drain stamp places them. In
client-paced leases it is exact up to the drain. Their logins, logouts and closes inside a tick are
flagged ASYNC.

### 1.4 The digest per tick (v1)

**When.** After tick k's cleanup, `dailyShutdownEvent` and `resetEvent`, and **before**
`advanceTicks(1)` (S/Server.java:887-890). Then `tickOnce`, which returns on the counter move, can
never return before the digest exists. Today's positions-only digest (S/Server.java:735-760, logged at
:891-896) comes after the advance and labels the tick k+1. This one labels it k.

**Encoding.**
- Each category's hash is the wrapping 64-bit sum, over its entities, of `XXH64(seed = category,
  canonical(key, fields))`. The reference's iteration order never leaks into it.
- Within an entity, fields follow the order below, and lists keep their observable order.
- Canonical form: zigzag varints, length-prefixed UTF-8, one-byte booleans.

| # | Category | Key | Fields, in order |
|---|---|---|---|
| 0 | `players.pos` | username | server index, x, y, direction |
| 1 | `players.stats` | username | per skill id: current, max, xp. HP and prayer points are the HITS and PRAYER skills |
| 2 | `players.vitals` | username | fatigue, combat style, prayers on (bitset), skull ticks left, poisoned |
| 3 | `players.inv` | username | per slot: catalog id, amount, noted, wielded |
| 4 | `players.worn` | username | per equipment slot: catalog id, amount. Equipment-tab worlds; on Uranium the `wielded` flag covers it |
| 5 | `players.bank` | username | per slot: catalog id, amount; then presets |
| 6 | `players.progress` | username | (quest id, stage) sorted; quest points; NPC kill counts sorted |
| 7 | `players.cache` | username | (key, type, value) sorted by key |
| 8 | `players.interaction` | username | <ul><li>busy, in combat;</li><li>opponent (kind, index);</li><li>bank, shop, trade or duel open, and the partner;</li><li>menu (hash of its options);</li><li>sleeping;</li><li>following (kind, index).</li></ul> |
| 9 | `npcs` | index | id, x, y, hits current, alive or awaiting respawn, opponent (kind, index), direction |
| 10 | `ground` | tile (x, y) | items in the tile's own order: catalog id, amount, owner, visible to all |
| 11 | `scenery` | — | A running sum since boot: plus on register, minus on unregister, of (x, y, wall or object, id, direction) (S/model/world/World.java:489, :771) |
| 12 | `pid` | — | Order-sensitive hash of the PID processing order (S/util/PidShuffler.java:14-28) |
| 13 | `rng` | stream | Draws so far. Lab fork: the server's `CountingRandom` (S/util/CountingRandom.java), plus `unbound` for the static fallback (S/util/rsc/DataConversions.java:46). Reference: one per keyed stream |
| 14 | `counts` | — | players, NPCs, ground items, scenery overlay entries |
| 15 | `market` | — | Auction-house listings (custom worlds) |

- **Each tick writes:** k, `nowMs`, a 16-bit mask of the categories whose hash changed since the
  previous tick, those hashes, and the RNG deltas.
- **On a divergence** the comparator asks both sides for `dump()`, the same fields per entity as
  JSON, so the report names the entity and the field (§5).
- **Left out on purpose:** event queues, timers and plugin state. fastrsc structures them differently
  (design §5). A diverging timer shows when it fires.

## 2. Hook points in the reference

**Zero cost when off.**
- `Recorder.ON` is a `static final boolean`, read from `-Dopenrsc.record` when the class
  initialises. Every hook is `if (Recorder.ON) …`, which the JIT folds away when it is off.
- The pipeline tap is only added when recording, so a stock server gets no extra handler, field
  write, allocation or call.
- There is one recorder per `Server`. Hooks only enqueue onto an MPSC queue, and a writer thread
  drains it.
- The hook patch still has to pass design §3.3: byte-identical with recording off and on. The replay
  driver's own reads are the oracle (§4.1).

| # | Hook | Lab fork | Records |
|---|---|---|---|
| H1 | Pipeline tap: a `ChannelDuplexHandler`, `addFirst` in `initChannel` | S/Server.java:534-538. The WS variants are :562-566 and :578-582; WS is off when embedded (S/EmbeddedServer.java:103) | <ul><li>`channelActive` → CONN_OPEN (assigns the ordinal).</li><li>`channelRead(ByteBuf)` → IN + `outSeen`.</li><li>`write(ByteBuf)` → OUT.</li><li>`write(Fence)` → OUT_FENCE; the fence is swallowed.</li><li>`close()` → SERVER_CLOSE.</li><li>`channelInactive` with no `close()` before it → PEER_CLOSE.</li></ul>At the head, so it sees bytes before `RSCMultiPortDecoder` (S/net/RSCMultiPortDecoder.java:28-52) and after the encoders, raw ByteBufs too (S/net/RSCSessionIdSender.java:32, :39). Everything runs on the single IO worker (`io_threads=1`, S/EmbeddedServer.java:97), so IN and OUT on a connection stay ordered |
| H2 | Stream offset of a packet | S/net/RSCProtocolDecoder.java:31-40, beside `addWireBytes` (:37) | `packet.streamEnd`: bytes consumed on the connection so far |
| H3 | Pre-login packet handled | S/net/RSCConnectionHandler.java:94-108 | (conn, `streamEnd`, kind config/login/ignored, tick, inside a tick or not). Resolved into DELIVER at H6 or H7 |
| H4 | Packet queued | S/…/Player.java:2407-2417 | `lastQueuedEnd = packet.streamEnd`, set under the `incomingPackets` lock, dropped packets included. A drop also writes ASYNC |
| H5 | Drain | S/…/Player.java:2494, inside the lock | DELIVER(conn, k, `lastQueuedEnd`) when it has moved |
| H6 | Tick start | S/Server.java:818-820, after `lockstepGate.ticked()` | TICK_START(k). A `pre` fence on every channel. Resolves pending pre-login packets and peer closes into DELIVER or CLIENT_CLOSE(k) |
| H7 | Joins | S/LockstepGate.java:402-410. Non-lockstep path: S/login/LoginRequest.java:161-163 | JOIN(conn, k), in the username order the gate queues them |
| H8 | Logout phase | S/Server.java:850 | The logout phase has been reached; peer-close resolution needs it |
| H9 | Tick end | S/Server.java:887-890, before `advanceTicks` | Digest → TICK_END(k). An `end` fence on every channel. Both exist before `tickOnce`'s caller can see the counter move |
| H10 | Login | S/login/LoginRequest.java:129-166 (response :131-136). ISAAC keys: S/net/rsc/LoginPacketHandler.java:209-213, :291-295 | LOGIN. The keys are only there so the comparator can decode ISAAC opcodes |
| H11 | Logout | S/…/Player.java:2472-2480; S/login/PlayerSaveRequest.java:59-72 | LOGOUT. A removal off the game thread while a tick runs → ASYNC |
| H12 | Session ID | S/net/RSCSessionIdSender.java:28-44 | SESSION_ID. Sent or skipped against a read already seen (the race with S/net/RSCConnectionHandler.java:67) → ASYNC |
| H13 | Host calls | S/EmbeddedServer.java: `seed` :217, `lockstep` :232, `tickLength` :254, `hostExclusive` :263, `hostDrive` :192, `step` :197, `pause` :169, `resume` :174, `beforeTick` :371, `mark` :142, `reset` :361, `close` :387. Hook run: S/LockstepGate.java:362-369 | HOST, HOOK, MARK |
| H14 | RNG | S/util/CountingRandom.java:20-24; static fallback S/util/rsc/DataConversions.java:46, :431-434 | Draws per stream. A draw on a thread other than the game or plugin threads while a tick runs → ASYNC; the thread check runs in record mode only |
| H15 | Scenery and ground items | S/model/world/World.java:489 and :771 (register/unregister scenery), :641 and :846 (ground items) | Running hashes for digest categories 10 and 11 |
| H16 | Recording control | New: `EmbeddedServer.recordTo(path, labelJson)` | Writes the file; buffers since boot. `null` ends it, before `reset` or `close` |
| H17 | Stack overflow | S/plugins/handler/PluginHandler.java:261-266 (a plugin's InvocationTargetException); log4j's status logger | ASYNC `stack-overflow` (§10.4) |

**Fences.**
- At H6 and H9 the game thread calls `channel.write(Fence)` on every registered channel.
- Netty runs writes in the order they reach the event loop's task queue (inferred). So every byte the
  server issued before a fence lies before it in the stream, whichever thread issued it: game, login,
  IO or session-ID thread.
- Attribution therefore follows the time a write was issued, not when the IO thread got round to it.
- A fence is recorded only when the outbound offset has moved since the last one.

## 3. File format

**One file per lease:** `<Class>#<method>[<world>].<seq>.rrec.zst`.

**Layout.**
- A 16-byte plain header: magic `RRC\1`, u16 format version, u16 flags (wall-clock, client-paced
  ticks present, truncated), 8 reserved bytes.
- Then zstd frames, one per chunk. A chunk closes after 1,000 ticks or 8 MiB raw, whichever comes
  first.
  - Each frame decodes on its own, so a reader can seek, and a killed JVM leaves every finished chunk
    readable.
  - Level 3 while recording. `rrec recompress` takes the corpus to level 19.
- The last frame holds END and the chunk index (first tick and file offset per chunk). A 16-byte
  footer follows: the index offset and the magic. A file without a footer is read sequentially up to
  its last whole frame.

**Records** are a u8 type, a varint length and the payload. Inside a chunk, ticks are deltas from the
last TICK_START; `conn` is the varint ordinal.

| Type | Name | Payload |
|---|---|---|
| 0x01 | META | UTF-8 JSON (§1.3) |
| 0x02 | INIT | digest |
| 0x03 | TICK_START | k |
| 0x04 | TICK_END | k, `nowMs`, mask, hashes, RNG deltas |
| 0x10 | CONN_OPEN | conn, client port, tick, inside a tick or not |
| 0x11 | IN | conn, `outSeen`, bytes |
| 0x12 | OUT | conn, bytes |
| 0x13 | OUT_FENCE | conn, k, `pre`\|`end` (the offset is implied by the running total) |
| 0x14 | DELIVER | conn, k, inbound offset |
| 0x15 | CLIENT_CLOSE | conn, k |
| 0x16 | SERVER_CLOSE | conn, outbound offset, tick, inside a tick or not |
| 0x17 | PEER_CLOSE | conn, tick, inside a tick or not |
| 0x20 | LOGIN | conn, username, client version, response, keys[4] or none |
| 0x21 | JOIN | conn, k, server index |
| 0x22 | LOGOUT | username, tick of the unregister, tick of the removal, thread, inside a tick or not |
| 0x23 | SESSION_ID | conn, value, width |
| 0x30 | HOST | call, typed args, tick, inside a tick or not, thread |
| 0x31 | HOOK | k |
| 0x32 | MARK | text |
| 0x40 | ASYNC | kind, tick, detail |
| 0x7F | END | reason, last tick, outcome JSON, chunk index |

**What the writer guarantees.** Every record stamped k lies before TICK_END(k). A reader can therefore
buffer one tick group and act on it. Each IN lies before any DELIVER that covers it.

**Size estimate.**
- **Measured.** One full IT run had 2,295 leases
  (`.worktrees/proxy-map-planner/integration-tests/target/it-timings.csv`): 383,701 ticks over 111.1
  lease-minutes.
  - That is about 3,450 ticks per IT-minute.
  - Ticks per lease: p50 49, p90 365, p99 1,905, max 3,854, mean 167.
  - A live bundle is 704–935 B, measured on crowded live worlds (memory: disk usage plan).
- **Assumed.**
  - 2 connections per tick on average: most ITs run one bot, swarm ITs 5–20.
  - 300 B outbound and 20 B inbound per player-tick.

| Part | Raw B/tick | zstd-3 B/tick (assumed ratio) |
|---|---|---|
| Outbound | 600 | 100 (6×: bundles repeat tick to tick) |
| Inbound | 40 | 13 (3×) |
| Marks (DELIVER, fences, TICK_*) | 25 | 8 |
| Digest (about 5 changed hashes, mask, RNG) | 46 | 42 (hashes don't compress) |
| **Total** | **≈ 710** | **≈ 165** |

- **Per IT-minute:** about 2.4 MB raw, about 0.6 MB compressed.
- **Corpus:** 1,180 methods × 167 ticks ≈ 200k ticks ≈ 140 MB raw, ≈ 35 MB compressed. Allow 3× for
  swarm-heavy runs.

That is small enough to keep the full digest every tick, with no sampling and no dictionary for now.
Recording costs about 2.4 MB/min of copying plus zstd-3, which is negligible next to a tick.

## 4. Replay

### 4.1 Driver

The driver is a black box over TCP sockets plus the control calls of §4.5. It lives in the fastrsc repo
(`harness/`) and loads the target jar in a class loader of its own, by reflection, the way
IT/EmbeddedServers.java:674-695 does.

**Setup**
1. **Check META against the target.** A determinism replay needs the same reference sha and jar sha.
   The data-root digest must always match.
2. **Boot.** `start(conf, recorded settings ∪ {lockstep: true, boot_seed, clock_origin})`, then
   `hostExclusive(true)`. A target whose manifest says `Embedded-Store: postgres` (fastrsc's) keeps its rows on an
   embedded Postgres, one for the verify JVM, started before the first target loads and named to every loader in
   the system properties `fastrsc.store.host` and `fastrsc.store.user` (`StoreServer`). Each `start` clones the
   schema's template into a scratch database of its own, every sequence fresh, and `stop` drops it. The
   reference names no store and keeps upstream's SQLite in memory.
3. **Compare INIT.** A mismatch stops the replay: it means data drift or nondeterminism at boot.

**Per tick k** (the driver reads records up to TICK_END(k) first):

```
A. Between ticks
   apply the HOST records due before k that mutate state: seed.
       (lockstep(false) or tickLength ⇒ refuse the file)
   for each CONN_OPEN admitted before k (its ADMIT(k); without one, due before k), in ordinal order:
       connect; awaitAccepted(port)
       (one accepted between ticks after the pass had begun is due before k and admitted before k + 1)
   for each conn, in ordinal order:
       for each DELIVER range due before k:
           wait until bytes read on conn ≥ min(outSeen of its IN chunks, recorded pre-fence(k))
               (the client waited for the server: session ID before login)
           write the range                        (one write per conn per tick)
       wroteOn(port, total written)
   for each CLIENT_CLOSE due before k: close the socket; closedOn(port)
       unless the client closed after its login answer, which only the pass right before
       tick k writes (§10.7), so inside tickOnce: that close waits for C

B. tickOnce(timeout)
       false ⇒ divergence "tick k did not run", plus what the gate is waiting for

C. for each conn with recorded output up to end-fence(k), in ordinal order:
       read exactly up to the recorded end-fence offset; timeout ⇒ short read
       a close that waited for the pass: read up to where the client closed, then close the
           socket; closedOn(port)
       if the segment holds a bundle, assert its last frame is the 248
       compare (§5); stop at the first divergence
   compare digest() with TICK_END(k)

D. After the last tick: the inputs due after it (answered between ticks, §10.4); wait 50 ms;
   any extra byte on any conn ⇒ divergence.

E. Where recordTo(null) ran: saved() (§10.8), if the target has it and the recording's END says
   "finished"; compare it with the SAVED records, username by username (§5). Then stop().
```

**A close after the pass.** A client that reads its login answer and closes, both before tick k,
closes in the recording after output the server writes only inside `tickOnce(k)`: the pre-tick pass
answers the login (§10.7), and idle passes stop at it. Closed in step A, the replay's client would
wait out the read timeout for the answer and close first, and the server would never write it. So the
driver closes it in step C of tick k, once it has read up to where the recording's client closed:
the server sees the close between ticks k and k + 1 instead of before tick k. A connection with no
player cannot tell the two apart; a refused login's own close (`channel.close()` after the answer,
LoginPacketHandler.java:545-547) races the client's in the recording too, and the driver does not
check which came first. The driver tells the answer from the session ID and config blocks before it
by framing the connection's output up to the close (`FrameIndex`), and needs the LOGIN in the group
before tick k. Every other close is made in step A.

**Why the read is by length.**
- In practice the end fence of a player's segment is the 248 frame that ends its bundle: the
  recording says how many bytes that is.
- Reading by length never hangs and works on ISAAC streams and pre-login bytes alike. A target that
  writes more or less diverges at the first differing byte.
- Part of tick k's output may already have been read in step A, to satisfy a barrier. The comparator
  compares the concatenated segment.

**Recording the target.** The driver also writes what it read as a `.rrec`: the target's OUT and its
digests, with the same inputs, and the SAVED records `saved()` returned (META `replay.saved` true).
Two recordings can then be compared offline (§5): `rrec diff` compares SAVED unless a side is a
replay's output without them.

**What `rrec verify` prints.** One line per file: status, file, then for a clean replay the ticks, the
mode (determinism or differential), and `SAVED compared (n characters)` or `SAVED not compared
(<why>)`: the target has no `saved()` returning `byte[]`, or the recording did not end by
`recordTo(null)`. After the totals, a warning counts the replays that compared no SAVED.

**Memory.** `rrec verify` reads each file twice, a chunk at a time, decoding a record when it is
needed.
- A scan first: META, INIT, END, SAVED and the host calls that refuse a file.
- Then the replay, which reads the file one tick ahead of the target. Both sides hold the last 11
  ticks: the report's context of 5 ticks either side of a divergence, and the inputs of the 3 ticks
  before it. Each connection keeps its bytes from the first segment those ticks need. A divergence
  reads 5 more ticks of the file for the report.
- A record due before a tick that has already run fails the replay. The writer never puts one there
  (§10.3), and a replay that streams cannot go back to it.

`rrec diff` and `rrec info` stream the same way.

### 4.2 Several worlds

- **Independent worlds** cover every lease today. Sweeps hold several leases at once, but those
  servers never talk to each other: upstream has no cross-world path (design §2). Each recording
  replays on its own, in parallel with the others.
- **Linked worlds** come later, with design §8. Their recording is a set: one header listing the
  worlds, each world on its own tick axis, and XW records (message, sending world and tick, consuming
  world and tick).
  - A step runs A for every world in world order, then B (`tickOnce`) on every world in parallel,
    since worlds share nothing (design §5), then C for every world in world order.
  - A cross-world message is an input to the receiver, delivered in A through a contract call. It is
    an output of the sender, compared in C.
  - Delivery is deterministic because of the transport's rule that a message applies at a tick
    boundary (design §8, Timing).

### 4.3 Login determinism: what a replayed login needs

Every corpus client speaks the bot's custom protocol. The only authentic-client IT,
IT/AuthenticClientsIT.java:44, is `@WallClock` and so excluded. One connection runs like this:

1. **Connect.** The session-ID thread fires, with `timer=0` in the ITs (IT/EmbeddedServers.java:66). It
   writes 4 bytes, `Functions.random(0, MAX-1)` (S/net/RSCSessionIdSender.java:26-44).
   - It is a raw `new Thread` (S/net/RSCConnectionHandler.java:43), which does not inherit the
     ThreadLocal RNG binding (S/util/rsc/DataConversions.java:48). The value therefore comes from the
     static, unseeded `new Random()` (:46): **different every run, and outside the digest's draw
     count.**
   - The bot waits for these 4 bytes before it writes anything (B/core/…/session/BotSession.java:441-447;
     B/rsc-map-renderer/game-client/…/PreLoginConfigsClient.java:46-51). So whether they are sent is
     deterministic; their value is not.
2. **Login packet**, custom path (S/net/rsc/LoginPacketHandler.java:467-572).
   - The password travels in a textbook-RSA block, `modPow` (S/net/rsc/Crypto.java:89-92), under the
     embedded jar's committed dev pair (`server/dev-keys/`). The private key is static per class
     loader (:129). Decryption is deterministic given the same key.
   - No ISAAC, no nonces, and the session ID is ignored. `uid` is 0
     (B/core/src/test/…/login/LoginPacketTest.java).
3. **LoginExecutor.** It runs every 50 ms on the wall clock (S/LoginExecutor.java:100).
   - It validates and auto-creates the account; `createAutoPlayer` stamps it with `now()`
     (S/database/GameDatabase.java:410-420).
   - It writes the response byte from the login thread (S/net/rsc/LoginPacketHandler.java:539-547),
     loads the player, then defers the join to the next tick. Held joins go in username order
     (S/LockstepGate.java:391-410).
   - A host-exclusive tick waits for `LoginExecutor.idle()` (:208), but only for bytes already
     handled. `wrote()` cannot name a pre-login connection, because it looks up a player
     (:101-109). **So today, whether a login joins on tick k or k+1 races the IO thread against
     `tickOnce`.** The recording captures the outcome (JOIN). The replay has to force it, with
     `wroteOn`.
4. **Join.** The ImmediateEvent "Login Player" (S/login/LoginRequest.java:145-160) runs
   `loadingComplete`: `sendServerConfigs`, then `sendLogin`. That output flushes with the tick.

**Authentic clients, later:**
- **235** (S/net/rsc/LoginPacketHandler.java:145-233).
  - The ISAAC keys are the client's own, inside the RSA block (:156-158), so replayed bytes decode the
    same way.
  - The nonces go into a UNIQUE column (S/login/LoginRequest.java:282-285). That is fine on a fresh
    in-memory database per boot. It would refuse an identical second login within one lease, which
    does not happen: clients draw fresh nonces.
- **93–204** (:316-402).
  - The client echoes the server's session ID inside each RSA block, and a mismatch fails the login
    (:336-342). Replayed bytes carry the recorded ID, so **the replay server must send the same ID.**
  - 203/204 also pick 4 or 8 bytes depending on whether opcode 32 was read first
    (S/net/RSCConnectionHandler.java:77-93). With `timer=0` that races the session-ID thread.

**What must be seeded or tick-anchored:**

| Item | Today | Needed |
|---|---|---|
| RSA private key | Committed dev pair | The same pair in every target: fastrsc loads `server/dev-keys/server.pem` |
| Session ID value | Unseeded static `Random` | The keyed stream `session-id` per connection ordinal, from the world seed. Recorded in SESSION_ID |
| Session ID width, and whether it is sent | Thread race: 0 ms in the ITs, 640 ms upstream | Decided at a defined point. With timer 0, at `channelActive`, before any read can exist: deterministic, always 4 bytes on the custom client. Upstream-faithful alternative: at the first tick start at least `timer` after the connect, from what has been read by then (design §2). See Q1 |
| Connection ordinal | Accept order | The driver connects one at a time and waits on `awaitAccepted` (one IO worker; inferred) |
| ISAAC keys, nonces | Chosen by the client | Nothing; a fresh database per boot |
| Login completion | Login thread every 50 ms; `idle()` gates only host-exclusive ticks | Input gated per connection (`wroteOn`). In the reference, logins pumped between ticks in input order (design §2: login queue → order of the input log) |
| Join tick | `deferJoin` → the next `ticked()`, username order | As is |
| Order of auto-created DB ids | `ConcurrentHashMap` key-set order (S/LoginExecutor.java:44-46) | Input order |
| Account timestamps | `now()` = clock origin + tick × `GAME_TICK`, and the clock origin is the hour the server booted (S/Server.java:139) | The clock origin replayed. It reaches the wire: the "days since" fields of `SEND_WELCOME_INFO` (S/net/rsc/ActionSender.java:1115) |

### 4.4 Server contract

This is the minimum the driver relies on, for the reference and for fastrsc alike.

| # | Call or behaviour | Reference today |
|---|---|---|
| C1 | `init(dataRoot, logDir)` and `start(conf, overrides) → handle`. Overrides take every recorded setting, plus `boot_seed` (seeds every stream before the world loads) and `clock_origin` (epoch ms of tick 0) | `start` exists. `boot_seed` and `clock_origin` are new: boot draws are unseeded (S/EmbeddedServer.java:211-216) |
| C2 | `port()` | Exists |
| C3 | `hostExclusive(true)`, and `tickOnce(timeoutMs) → boolean`: runs exactly one tick, not before every reported input has been handled and every completion that input caused has landed. Returns once the tick's output, fences included, is queued to the sockets | Exists (S/LockstepGate.java:289-306), but its gate counts players only |
| C4 | `awaitAccepted(clientPort, timeoutMs) → ordinal`, `wroteOn(clientPort, totalBytes)`, `closedOn(clientPort)`. `tickOnce` waits on all three. A client port is a connection to the game port; fastrsc forgets it once the server has let go of a connection `closedOn` named, so a later connection the system hands the port to is waited for, not taken for the one before (`Transport.forget`) | New. Replaces `wrote(username)`, which misses pre-login connections |
| C5 | In lockstep, one empty 248 frame after a tick's bundles, to each player | Exists (S/…/Player.java:2588-2591) |
| C6 | `initDigest()`; `digest() → byte[]`, the §1.4 encoding for the last finished tick; `dump() → String`, JSON with the same fields. Optional: `saved() → byte[]`, the saved characters' digests (§10.8) | Today only a positions-only log line |
| C7 | `seed(long)` within a lease | Exists |
| C8 | `stop()` | `close()` exists |
| C9 | Determinism: the same META and the same inputs at the same ticks give the same bytes per connection per tick, and the same digests | The point of Phase 0 |
| C10 | The RSA dev pair; the session ID per §4.3 | The key, yes. The session ID, no |
| C11 | The rest of the IT wire interface (design §5): `::testreset`, `::setcachekey`, frames 79 and 248 | Exists |

The replay does not need `bundlesSent`, `players`, `holdings`, `groundItems`, `ack`, `hostDrive`,
`beforeTick`, `now`, `bundleNow`, `tickLength`, `pause` or `resume`.

## 5. Comparator and divergence report

**Checks for tick k, in this order.** The first failing check names the divergence; everything else
for that tick is still collected.

1. **Control:** `tickOnce` ran. SERVER_CLOSE comes at the same outbound offset. The JOIN tick and
   server index match. The LOGIN response matches.
2. **Bytes:** per connection, in ordinal order, segment k: the `pre` part, then the in-tick part.
3. **Digest:** the mask and hashes, and the RNG count per stream.

**At the end**, after the tail's bytes: each saved character's digest, by username: the target's
`saved()` in a replay, the other file's SAVED records offline. A difference names the username and
the categories whose hashes differ, or the side that lacks the character.

A digest divergence with identical bytes is reported as **"not yet visible"**: the state differs, but
no player has seen it yet.

**Decoding.**
- **Frames.**
  - Custom protocol: a u16 length (payload + 3), then the opcode (S/net/RSCProtocolEncoderMain.java:42;
    the bot's reader is B/rsc-map-renderer/game-client/…/net/Connection.java:179-185).
  - Authentic: a 1–2 byte length and an ISAAC-encoded opcode. The cipher runs forward from the LOGIN
    keys, starting at the first frame after login.
  - Pre-login bytes stay raw: session ID, response byte, config block.
- **Names and fields.** Opcode names come from the server's OpcodeOut for that client family. Fields
  come from the bot's decoders where there is one: `PacketDispatcher`, and the lossless field codec
  for 79, 191 and 234. Anything else is shown as hex.

**What the report contains** (JSON, plus one screen of text):
- **Where:** tick; world (label, `server_name`, test, seed).
- **Which connection:** ordinal, username, client version, server index.
- **Which bytes:**
  - the segment part (`pre` or in-tick) and the frame index within it;
  - the opcode, as number and name;
  - the byte offset within the frame, the segment and the stream;
  - ±32 bytes of hex from each side, and the decoded fields from each side.
- **RNG:** draws per stream on both sides at k, and the last tick at which every stream agreed.
- **Digest:** which categories differ. From `dump()`: the entity, the field and both values.
- **Context:**
  - the inputs delivered this tick, as decoded opcodes, and that player's inputs for the 3 ticks
    before;
  - HOST, MARK and ASYNC records within ±5 ticks. An ASYNC near the divergence is the first suspect.

An illustrative report:

```
DIVERGENCE at tick 1843 — uranium, embedded3, lease "CookerIT#… seed=…"
conn #2  bot_cook  custom 10010  index 1
bytes    in-tick, frame 5/9, opcode 234, byte 17 of the frame (stream offset 1204377)
         expected … 00 03 [12] 40 …
         actual   … 00 03 [0e] 40 …
rng      global 51203 / 51207 — agreed up to tick 1841
digest   players.inv: bot_cook slot 3  (349, 1) / (350, 1)
inputs   bot_cook: tick 1843 → 2 packets […]; tick 1842 → […]
nearby   ASYNC login-late at tick 1839 (conn #3)
```

**Normalisation hook** (empty by default):

```java
interface Normaliser {
    String reason();                    // why the client cannot see the difference
    boolean appliesTo(FrameContext c);  // world, conn, client version, opcode, segment part
    void normalise(Frame f);            // in place, on both sides
}
```

Each entry lands with its reason and a test (design §4). Digest normalisers use the same interface,
over the fields of `dump()`.

## 6. How the ITs produce recordings

- **Flag.** `-Dopenrsc.it.record=<dir>`, read in EmbeddedServers beside `LOG_DIR_PROP` (:48).
  - When it is set, `api()` sets `-Dopenrsc.record=true` before it creates the first class loader
    (:674-695). That is what turns on `Recorder.ON`.
  - `Api` looks up `recordTo(String, String)` optionally. A jar without it, with the flag set, fails
    fast.
- **One file per lease.**
  - `Lease.describe` (B/integration-tests/…/ServerPool.java:316-321) calls
    `recordTo(<dir>/<run>/<label>.<seq>.rrec.zst, label)`. The label is JSON: test, world, kind,
    seed, bot sha.
  - Sweeps have no `describe`, so `embeddedLease` (:144-155) does it, with
    `LeaseTimings.callingTest()`.
  - `release` (IT/EmbeddedServers.java:604-652) calls `recordTo(null, outcome)` before `reset`.
    `ServerHarness.afterEach` hands the lease the test outcome first
    (`ExtensionContext#getExecutionException`).
  - The recorder buffers from boot, and the boot happened at the previous lease's release. So every
    file starts with the META and INIT of a fresh boot.
- **`@WallClock` is skipped.** `mode(port, false)` (IT/EmbeddedServers.java:445-457) calls
  `recordTo(null, skipped)`: no file, one index line.
- **Index.** `<dir>/<run>/index.jsonl`, one line per lease: file, test, world, kind, sequence, ticks,
  connections, bytes in and out, flags (client-paced ticks, ASYNC count), outcome, sha256.
- **Corpus pass, on the reference jar** (not the submodule):

  ```sh
  flock /tmp/headless-bot-java-build.lock ./gradlew :integration-tests:integrationTest \
      --rerun --no-configuration-cache \
      -Dopenrsc.it.serverJar=<fastrsc-reference>/server/build/embedded/openrsc-server-embedded.jar \
      -Dopenrsc.it.record=<corpus>/<ref-sha>-<bot-sha> \
      -Dopenrsc.test.failFast=false
  ```

  - `--rerun`, because the ITs are build-cached.
  - `--no-configuration-cache`, because a changed `-D` value is not part of the key (memory: build
    and CI).
  - A failing IT still leaves a valid recording, since the server's behaviour is what is recorded.
    The index marks it.
- **Determinism pass.** `rrec verify <corpus> --target <reference jar>` replays every file into a
  fresh reference, several at once with one class loader each (R8). Then it runs again in a fresh
  JVM, in another order (R7).
- **Where the corpus lives.** Outside `target/`, which builds clean. One immutable directory per
  (reference sha, bot sha), never regenerated in place (R18).
- **Compressing.** `rrec recompress --out <corpus>.zst <corpus>` rewrites every file with zstd 19
  into a sibling directory with the same layout.
  - Each `index.jsonl` there gets the new file's `sha256`, `bytes` and `file`. The recorder's
    `sha256` and `bytes` stay as `rawSha256` and `rawBytes`.
  - A line whose `sha256` is not the file's fails the command.

## 7. Risks

| # | Risk | Where | Effect | Mitigation |
|---|---|---|---|---|
| R1 | **Login and logout completions float.**<ul><li>Logins run on the login thread every 50 ms of wall clock.</li><li>Logout removal also runs there (S/login/PlayerSaveRequest.java:59-72). It takes the player out of the region and world lists, and alerts friends through *their* outgoing queues.</li><li>`idle()` ignores `saveRequests` (S/LoginExecutor.java:65-67), so even a host-exclusive tick does not wait for the removal.</li></ul> | Every IT ends in logouts | Recordings are faithful up to the first logout. A replay cannot place a removal inside a tick, so divergences appear at teardown | Reference: pump save and login completions on the game thread between ticks, in input order (design §2), and make `idle()` cover saves. Count them as ASYNC |
| R2 | **Unseeded boot.** `seed()` comes after the boot, and boot draws are unseeded (S/EmbeddedServer.java:211-216). `pidShuffler.init` runs at boot on the host thread (S/Server.java:423) | Every lease | INIT differs from boot to boot | The `boot_seed` override (C1) |
| R3 | **Clock origin and the calendar.**<ul><li>The origin is the wall-clock hour the server booted (S/Server.java:139). It reaches the wire (S/net/rsc/ActionSender.java:1115).</li><li>Calendar reads: P/authentic/npcs/varrock/ThessaliasClothes.java:162, 282, 294; P/custom/minigames/Santa.java:42; P/custom/minigames/micetomeetyou/EakTheMouse.java:132; P/authentic/commands/Event.java:856-857.</li><li>`PRIDE_MONTH` (S/ServerConfiguration.java:838); `getDaysSinceTime` (S/util/rsc/DataConversions.java:238-241).</li></ul> | Any lease | A replay at another hour or on another day differs | The `clock_origin` override. In the reference, calendar reads go through `now()` |
| R4 | **Wall clock in game logic.**<ul><li>`lastClientActivity` (S/…/Player.java:257, 2377) drives the 30 s activity time-out logout (S/GameStateUpdater.java:116-119) and logout gating (Player.java:827, 838).</li><li>Market clean-up (S/content/market/Market.java:104, 147).</li></ul> | Slow or paused runs | A replay paused in a debugger, or an early, slow fastrsc, logs a player out. A slow tick in the recording does the same | Tick clock in the reference. Until then the driver warns on wall gaps over 5 s |
| R5 | **Session ID:** an unseeded value, and a race over its width | §4.3 | The first bytes of every connection differ | The keyed stream, and a deterministic decision point (Q1) |
| R6 | **Pre-login input is not gated:** `wrote` is keyed by username (S/LockstepGate.java:101-109) | Login | Whether a login joins on k or k+1 is a race. The recording captures the outcome; a replay must force it | C4 |
| R7 | **Hash and identity order.**<ul><li>Mob UUIDs (S/model/entity/Mob.java:167) break damage-map ties.</li><li>GameTickEvent UUIDs (S/event/rsc/GameTickEvent.java:36).</li><li>`PluginHandler`'s `HashMultimap` differs per JVM (S/plugins/handler/PluginHandler.java:44).</li></ul> | Combat, events, plugins | The reference can match itself within one JVM and fail across JVMs | Verify both in a fresh JVM and in a reused one; design §2's resolutions |
| R8 | **Statics shared per class loader** (one loader per `TestWorld`).<ul><li>Server names must be unique per loader (S/Server.java:400-402), and the name is on the wire (S/net/rsc/ActionSender.java:809, 2070).</li><li>Plugin threads carry the name, and `PluginTask.tasksMap` is static (S/event/rsc/PluginTask.java:28).</li><li>The RSA key is static (S/net/rsc/Crypto.java:129).</li><li>`embedded<N>` follows the JVM's boot order (IT/EmbeddedServers.java:358).</li></ul> | Parallel replays | Replays that keep their recorded name cannot run side by side in one loader. State can leak from earlier servers | One loader per concurrent replay, or key `serversList` by an internal id (Q6) |
| R9 | **`@WallClock` leases:** 6 annotations, on AuthenticClientsIT, SessionProxyClientsIT, SessionProxyRestartIT, LiveViewerIT and ShantayPlutoniumIT, and on one method of HolidayItemsSwarmIT. `tickLength` rescales the tick counter, and the wall clock decides ticks | — | Not replayable | Excluded (§6). That leaves the only authentic-client IT outside the corpus |
| R10 | **Client-paced ticks:** the sweeps, and the teardown of every lease (`releaseWorld`).<ul><li>The login and IO threads draw from the same RNG as the tick (S/util/CountingRandom.java:13-17).</li><li>A 1 s stall cap and a 128 ms idle tick run on the wall clock (S/LockstepGate.java:54-60, 236-249).</li></ul> | Sweeps, teardown | Inputs are still recorded exactly, but ASYNC is common | Flag client-paced ticks in the index. Seed the sweeps and drive teardown from the host (Q2) |
| R11 | **Arrivals inside a tick:** heartbeats on the wall clock (B/rsc-map-renderer/game-client/…/net/Connection.java:147-174), or any write outside a bot's turn | Any | The drain stamp records them exactly. But the `PACKET_LIMIT` drop (100, S/ServerConfiguration.java:533) is checked outside the lock (S/…/Player.java:2411), so a timing-dependent drop cannot be reproduced | ASYNC on a drop. Rare |
| R12 | **A close or a pre-login packet inside a client-paced tick** | Sweeps, teardown | A replay delivers only between ticks | ASYNC. Host-exclusive leases are unaffected: bots act between ticks |
| R13 | **Lab fork versus reference:** a lab-fork recording encodes lab-fork behaviour (design §3) | Corpus | It is no spec for fastrsc | Record on the reference jar. ITs tuned to lab timings may fail there; their recordings stay valid |
| R14 | **The stop is not recorded:** the file ends at `recordTo(null)`, before `stop` (S/EmbeddedServer.java:361-365) | End of lease | Final saves of players still online are never compared, so design §2's "same rows after a save" goes untested | Q4 |
| R15 | **Packet filter on the wall clock** (S/net/RSCPacketFilter.java), with the ITs' raised limits (IT/EmbeddedServers.java:61-64) | Replay | Replay bursts are denser in wall time, which could cause spurious rejections | Replay with the recorded limits. Measure limits in ticks in the reference (design §2) |
| R16 | **Data and build drift:** a recording only holds for its reference sha and data | Corpus | Invalid replays | The META check refuses them. Re-record after behaviour patches. Check perf patches against the old corpus (design §3.3) |
| R17 | **TCP chunking differs on replay:** one write per connection per tick | Decoder | Decoders are chunking-insensitive: they reset the reader index on short frames (S/net/RSCProtocolDecoder.java:116-160; inferred) | Low |
| R18 | **The bot is nondeterministic** (heartbeats, launch timing), so every corpus pass differs | Corpus | — | The corpus is a set of snapshots: version it, never regenerate it in place |
| R19 | **A sweep lease spans many cases** on one world (`testreset` is account-scoped) | Sweeps | One case cannot be cut out and replayed alone | Replay the whole lease from boot |

## 8. Open questions for the lead

1. **Session-ID decision point.**
   - At `channelActive` with timer 0: deterministic, and the bot harness stays as it is.
   - Upstream-faithful, at a tick start at least 640 ms after the connect: this costs a tick per
     login, and stalls `TickedWorld`'s 5 s launch wait (IT/TickedWorld.java:138-143) unless the
     harness changes.

   Which one?
2. **Teardown and sweeps.** Should teardown be host-driven, with `TickedWorld` stepping on through the
   logouts, and the sweeps get a seed and a stepped world, so the whole corpus is host-exclusive? Or
   do we accept client-paced tails, flagged ASYNC?
3. **Extending the IT interface** (design §5) with `awaitAccepted`, `wroteOn`, `closedOn`, `digest`,
   `dump`, `boot_seed` and `clock_origin`. Moving the bot's `TickedWorld` to `wroteOn` would also fix
   R6 in today's IT runs. Agreed?
4. **Saved state at the end of a lease.** Add a schema-neutral digest of each saved character, with a
   forced save at `recordTo(null)`, given that fastrsc has its own schema (design §7)?
5. **Digest granularity.** Category hashes every tick plus a dump on divergence (proposed), or hashes
   per player every tick? The latter costs about 8 B per player per category per tick, but blames
   without a second replay.
6. **Build the recorder on the lab fork first**, to measure its ASYNC list now, or wait for the port
   onto `273e630b6`?
7. **A temporary normaliser** for the session-ID value on custom clients until R5 is patched: allowed,
   or patch first?
8. **Corpus home and retention.** Immutable per (reference sha, bot sha)? On which volume?
9. **Live shadow** (design §4, first bullet). Tee the recorder's stream into an in-process fastrsc
   driver running a tick behind, or offline replays only at first?
10. **Should fastrsc implement the recorder too**, for fastrsc-against-itself determinism and for
    regression bisects from its own recordings?

## 9. Lead decisions

1. **Session ID.** Follow the config. With `session_id_sender_timer` 0 (the ITs), decide at
   `channelActive`: no read can exist yet, so it is always 4 bytes. Otherwise, decide at the first tick
   start at least `timer` after the connect, from the bytes read by then; that is live's 640 ms. The
   value comes from the keyed stream `session-id` per connection ordinal. The harness stays as it is.
2. **Teardown is host-driven.** `TickedWorld` steps on through the logouts, so every lease is
   host-exclusive to the end. The sweeps (TransportEntryIT, CombatCampSweepIT) stay out of the first
   corpus; we revisit them once fast-suite leases replay clean.
3. **IT interface: yes.** Add `awaitAccepted`, `wroteOn`, `closedOn`, `digest`, `dump`, `boot_seed` and
   `clock_origin`. Move `TickedWorld` to `wroteOn`. The bot-side changes live on the local worktree
   branch only.
4. **Saved state: yes.** Force a save at `recordTo(null)`, then record a schema-neutral digest of every
   saved character.
5. **Digest granularity: as proposed.** Category hashes every tick, and a dump on divergence through a
   second replay.
6. **Recorder: wait for the port onto `273e630b6`.** Build nothing on the lab fork.
7. **Session-ID normaliser: no.** Patch R5 first.
8. **Corpus home:** `~/projects/openrsc/fastrsc-corpus/<ref-sha>-<bot-sha>/`, immutable. The root
   volume is 97% full (38 GB free): report the real size after the first pass.
9. **Live shadow: no.** Offline replays only at first.
10. **fastrsc implements the recorder too:** same format, and the same digest definition.

**Correction to §4.3 / R1.** Pumped logins go in a SEEDED order for each tick's batch, not input order.
Upstream's batch order is effectively random (`ConcurrentHashMap` key sets); see the design doc §2 and
`2026-11-13-audit-order-and-threads.md` H3. **Correction to R7:** damage-map ties are not
UUID-random. Players' UUIDs come from the username hash (audit H2, corrected).
11. **Codec per chunk.** A u8 codec byte at the start of each chunk: 0 = none, 1 = zstd. The reference
    compiles as Java 8 against `server/lib` jars, so it writes codec 0 and takes on no new dependency.
    fastrsc's `rrec recompress` rewrites a file with codec 1 at level 19. Readers accept both.

## 10. Implementation notes (recorder)

The recorder as built in the reference, branch `recorder` (`server/src/com/openrsc/server/record/`).
Where this section and §1–§4 disagree, this section describes the files that exist.

### 10.1 Switches

- `-Dopenrsc.record=true`: `Recorder.ON`, a `static final`, read once per class loader. Every hook
  is `if (Recorder.ON)`. When off, no pipeline handler is added and the RNG hook is never set.
- `-Dopenrsc.record.digest=true`: `Recorder.DIGEST` without recording. It keeps the scenery running
  sum and a digest per tick, for `digest()` and `dump()`. Recording implies it.
- The IT harness sets `openrsc.record` itself when `-Dopenrsc.it.record=<dir>` is given.

### 10.2 File layout

All fixed-width integers are big-endian.

| Part | Bytes | Content |
|---|---|---|
| Header | 16 | `52 52 43 01` ("RRC\1"), u16 format version (3; readers take 1 to 3), u16 flags, 8 zero bytes |
| Chunk | 13 + n | u8 codec (0 = none, 1 = zstd), u32 raw length, u32 stored length n, u32 CRC-32 of the raw bytes, n stored bytes |
| … | | more chunks |
| Footer | 16 | u64 file offset of the last chunk (the one holding END), u32 chunk count (END's chunk included), `52 52 43 01` |

- **Flags** (header and END): bit 0 wall clock (a tick ran with lockstep off), bit 1 client-paced
  ticks present (a tick ran while the host did not hold the world), bit 2 truncated (records from
  before the file was opened were dropped). The header's flags are patched when the file closes; a
  file without a footer has flags 0 in its header.
- **Codec 0** stores the raw bytes. The reference writes only codec 0.
- **A file without a footer** (a killed JVM) is read chunk by chunk until a chunk's stored length
  runs past the end of the file. Every whole chunk is valid on its own (CRC).
- **Chunks** close after 1,000 TICK_ENDs, or when the raw bytes reach 8 MiB at a record boundary,
  whichever comes first. A chunk normally ends right after a TICK_END. The 8 MiB rule can split a tick.
- **File name** `<Class>#<method>[<world>].<seq>.rrec` (no `.zst`: codec is per chunk). `<seq>` is
  the IT JVM's lease sequence.

### 10.3 Record encoding

A record is u8 type, uvarint payload length, payload.

- **uvarint**: unsigned LEB128 of 64 bits. **svarint**: zigzag (`(v << 1) ^ (v >> 63)`) then uvarint.
- **string**: uvarint byte length, UTF-8. **bytes**: uvarint length, raw. **bool**: one byte 0/1.
  **u64**: 8 bytes, big-endian.
- **tick** fields are svarint deltas from the chunk's *base*: 0 at the start of each chunk, then the
  k of the last TICK_START read in that chunk. TICK_START's own k is an absolute uvarint.
- **hashes**: uvarint category mask (bit i = category i present), then one u64 per set bit, in
  ascending category order.

| Type | Name | Payload |
|---|---|---|
| 0x01 | META | string: JSON (10.5) |
| 0x02 | INIT | tick, svarint `nowMs`, hashes (all 16), RNG part (rows): the streams drawn during the boot |
| 0x03 | TICK_START | uvarint k (absolute) |
| 0x04 | TICK_END | tick k, svarint `nowMs`, hashes (the categories that changed since the previous TICK_END or INIT in the same chunk; the first TICK_END of a chunk carries all 16), RNG part (groups): the streams drawn since the previous TICK_END or INIT (between-tick draws, such as `seed`'s PID redraw or a session id at accept, count into the next tick's) |
| 0x10 | CONN_OPEN | uvarint conn, uvarint client port, tick, bool in-tick |
| 0x11 | IN | uvarint conn, uvarint `outSeen`, bytes |
| 0x12 | OUT | uvarint conn, bytes |
| 0x13 | OUT_FENCE | uvarint conn, tick k, u8 kind (0 `pre`, 1 `end`), uvarint outbound offset |
| 0x14 | DELIVER | uvarint conn, tick k, uvarint inbound offset |
| 0x15 | CLIENT_CLOSE | uvarint conn, tick k |
| 0x16 | SERVER_CLOSE | uvarint conn, uvarint outbound offset, tick, bool in-tick |
| 0x17 | PEER_CLOSE | uvarint conn, tick, bool in-tick |
| 0x18 | ADMIT | uvarint conn, tick k |
| 0x20 | LOGIN | uvarint conn, string username, svarint client version, svarint response, bool has-keys, [uvarint count (4), svarint key × count] |
| 0x21 | JOIN | uvarint conn, tick k, uvarint server index |
| 0x22 | LOGOUT | string username, bool has-unregister-tick, [tick of the unregister], tick of the removal, string thread, bool in-tick |
| 0x23 | SESSION_ID | uvarint conn, svarint value, uvarint width (0, 4 or 8) |
| 0x30 | HOST | string call, uvarint argc, per arg: u8 kind (0 svarint, 1 bool, 2 string, 3 null) and its value; tick, bool in-tick, string thread |
| 0x31 | HOOK | tick |
| 0x32 | MARK | string text |
| 0x40 | ASYNC | string kind, tick, string detail |
| 0x50 | SAVED | string username, hashes (10.6) |
| 0x7F | END | string reason, svarint last TICK_END's k (-1 if none), string outcome JSON, uvarint flags, uvarint chunk count, per chunk: svarint first TICK_START k in it (-1 if none), uvarint file offset |

- **conn** is the accept ordinal on this server boot, from 0 (`ConnectionAttachment.ordinal`,
  assigned in `channelRegistered`). It is also what `awaitAccepted` returns.
- **RNG rows** in INIT and TICK_END (10.10): one row (purpose, owner, counter) per stream drawn in
  the span, the counter as it stands at the end of the span; sorted by purpose (`String.compareTo`),
  then owner (signed); grouped by purpose: uvarint group count; per group the purpose (string), a
  uvarint row count, and per row the owner as an svarint delta from the previous row's owner in the
  group (the first from 0), then the counter (uvarint). Every chunk decodes alone: nothing is a delta
  from an earlier record.
- **The RNG part** of INIT and TICK_END. Format 3 starts it with a u8 form:
  - 0, **rows**: the RNG rows as above. The reference writes INIT this way, and a replay's `--out` every digest
    (the target's `digest()` has the rows);
  - 1, **groups**: a uvarint group count; per purpose drawn in the span, in purpose order, the purpose (string), a
    uvarint row count and a u64, the sum mod 2^64 of its rows' terms of category 13 (XXH64 under seed 13 of the
    row's canonical bytes, 10.6). The groups' sums add up to category 13's hash. The reference writes every TICK_END
    this way.

  Format 2 has no form byte: its INIT and TICK_END hold the rows. A draw is SipHash of (purpose, owner, counter)
  under the world's key (10.10), so the rows are all there is to a span's draws, and a group's sum tells two sets of
  rows apart as category 13 does: a stream drawn once more or once less moves its counter, and its purpose's sum, at
  that tick. A replay compares the target's rows with a recording's groups by summarising them the same way; the
  report names the tick and the purpose. Which stream, and its first differing draw, takes the rows on both sides:
  replay the file into its reference and into the target, each with `--out`, and `rrec diff` the two outputs.
  On a Uranium tick of U193 the rows were about 3,200 (97% of a recording's bytes); the groups are two or three.
  `rrec recompress --rng-groups` rewrites a format 2 file as format 3 with its TICK_ENDs summarised, the rest as it
  was: what the reference's recorder writes for the same run, but for META's `reference`.
- **Stamps.** INIT's tick is absolute (base 0). A record's tick is the recorder's own: k from TICK_START(k) to TICK_END(k) with
  in-tick true; after TICK_END(k), k+1 with in-tick false. So a between-ticks record is stamped with
  the tick it comes before.
- **The outbound offset of a fence is explicit** (an addition to §3): a reader can seek to a chunk
  without summing OUT from the start. Fences are recorded only when the offset moved since the
  connection's last fence. The fence offset for (k, kind) is the last fence at or before it. A
  connection that closed is fenced once more (the tap still sees a fence written to a closed channel)
  and then no longer.
- **`outSeen`**: the total bytes of OUT on that connection when the IN arrived. It counts bytes
  written into the channel, which may still have been in the socket buffer.
- **The writer's guarantees**: records stamped k lie before TICK_END(k); the end fences of tick k
  lie before TICK_END(k) (the game thread waits for them, up to 5 s, else ASYNC `fence-timeout`);
  every IN lies before any DELIVER that covers it. OUT records carry no tick: place them by offset
  against the fences.
- **Order of a file**: META, INIT, then everything since the boot (HOST `resume`, `seed`, MARK…),
  then the ticks; SAVED records, then END. The META is written when the file is opened, so it is
  first although the recorder buffered from the boot.

### 10.4 When each record is written

| Record | Written by | When |
|---|---|---|
| INIT | host thread | end of `Server.start()`, the world loaded, before any tick |
| TICK_START(k) | game thread | after the between-ticks pass (lockstep: `Market.process`, the pre-login pass (10.7), `LoginExecutor.runBetweenTicks`) and `LockstepGate.ticked()`, which queued the held joins; then a `pre` fence goes to every connection. So what the between-ticks pass writes (session ids, configs, login answers, logout updates) lies before tick k's `pre` fence |
| TICK_END(k) | game thread | after cleanup, `dailyShutdownEvent` and `resetEvent`, before `advanceTicks(1)`: the `end` fences are issued and awaited, the digest is computed, then TICK_END. `tickOnce` cannot return before it |
| CONN_OPEN, IN, OUT, OUT_FENCE, SERVER_CLOSE, PEER_CLOSE | IO thread | the tap, first in the pipeline. IN is the raw read before any decoder; OUT is what reaches the head after the encoders. A write processed after the channel closed is not OUT: it never reached the socket |
| DELIVER, logged-in | game thread | `Player.processIncomingPackets`, under the packet-queue lock, when the end of the last packet queued for that player moved since the last DELIVER. Dropped packets (`PACKET_LIMIT`) move it too, and add ASYNC `packet-drop` |
| DELIVER, pre-login | game thread | at TICK_START(k) for every connection whose pre-login bytes (config 19, login, ignored frames) moved past the last DELIVER, unless a login request on it has not been answered yet. In lockstep these bytes are handled between ticks k−1 and k (10.7), so DELIVER(k) is exact. A login is handled and answered in the pass right before tick k and joins in tick k, so its bytes are delivered at k, its JOIN tick. A login dropped unanswered past `max_logins_per_server_per_tick` leaves its bytes undelivered |
| ADMIT(k) | game thread | lockstep: the pre-login pass between ticks k−1 and k took the connection in; its session id is decided from here (10.7) |
| CLIENT_CLOSE(k) | game thread | at TICK_START(k), for every PEER_CLOSE since the previous tick start |
| LOGIN | game thread between ticks (lockstep), else the login thread | right after the response byte was written (`LoginRequest.processInternal`) |
| JOIN(k) | game thread | in the "Login Player" event, after `loadingComplete` registered the player |
| LOGOUT | game thread between ticks (lockstep), else the login thread | `PlayerSaveRequest.logoutSaveSuccess`, after the player left the world; carries the tick `World.unregisterPlayer` ran in |
| SESSION_ID | game thread (lockstep), else upstream's session-id thread | when the session id was sent or skipped (10.7) |
| HOST | caller's thread | `seed`, `lockstep`, `tickLength`, `hostExclusive`, `hostDrive`, `step`, `pause`, `resume`, `beforeTick` (arg: whether a hook is set), `tickOnce`, `awaitAccepted` (args: port, ordinal), `closedOn`. Not recorded: `wrote`, `wroteOn`, `ack` (every client every tick), the read-only calls |
| HOOK | game thread | `LockstepGate.prepare`, when a before-tick hook is set and about to run |
| MARK | caller's thread | `EmbeddedServer.mark` |
| SAVED | game thread between ticks (lockstep), else host thread | `recordTo(null, …)`: every player online is saved, then every row of the players table, by username, is loaded into an offline player and digested (`SavedCharacters.saveAndDigest`, which `saved()` shares, 10.8). In lockstep this runs as `saved()` does (`Server.callBetweenTicks`), from the tail below to END's queueing, so a host thread that ends the file while another steps the world waits for the tick in progress and no tick starts before END. When the game thread has not taken it within 120 s, the host thread runs it, and `save-in-tick` says whether a tick was running |
| DELIVER, CLIENT_CLOSE (tail) | as SAVED | `recordTo(null, …)`, before SAVED: pre-login bytes handled after the last tick start (a config request answered after the last tick) and peer closes seen since, for the tick after the last TICK_END, which never runs |
| END | writer thread | after SAVED; or reason `server stopped` when the server stops with the file open |

**ASYNC kinds** (detail in brackets):

| Kind | Meaning |
|---|---|
| `client-paced` | A tick ran that the host did not ask for (lockstep without host-exclusive; [wall clock] when lockstep was off). Sets the flags |
| `connect-in-tick` | Off lockstep: a connection was accepted while a tick ran [conn]. In lockstep the server takes it in between ticks (ADMIT) |
| `prelogin-in-tick` | A pre-login packet was handled while a tick ran [conn]; off lockstep only, since lockstep handles them between ticks |
| `login-in-tick` | A login was answered while a tick ran [username]; off lockstep only, since lockstep answers between ticks |
| `join-before-deliver` | A JOIN came before its login bytes were delivered (should not happen in lockstep) |
| `join-outside-tick` | A JOIN between ticks (should not happen) |
| `close-in-tick` | The peer closed while a tick ran, before its logout phase [conn] |
| `logout-removal-in-tick` | A logged-out player was taken out of the world while a tick ran [username on thread]; off lockstep only |
| `packet-drop` | `PACKET_LIMIT` dropped a packet [conn at offset] |
| `rng-off-thread` | One of the server's streams was drawn while a tick ran from a thread other than the game thread, a plugin thread, or the event pool's (which runs while the game thread waits, one thread unless `want_threading__break_pid_priority`); once per thread per tick [thread] |
| `rng-unbound` | A thread bound to no server drew through `DataConversions.getRandom()`, from `Rng`'s own set (10.10). It goes to the recording of the server that thread works for; an unattributed one to every live recording in the class loader; once per thread per tick [thread]. Upstream's session-id thread draws its stream directly, so it is not one |
| `session-id-race` | Wall clock only: the session-id thread decided after a read had arrived [width] |
| `host-call-in-tick` | `seed`, `lockstep` or `tickLength` while a tick ran |
| `stall-cap` | A client-paced tick went ahead without a lagging client [laggards] |
| `fence-timeout` | The end fences were not all through the IO thread within 5 s |
| `save-in-tick`, `save-failed`, `saved-list-failed`, `saved-load-failed` | `recordTo(null)` trouble. In lockstep `save-in-tick` only follows a game thread that did not take the file's end within 120 s |
| `stack-overflow` | A thread of the server hit a `StackOverflowError` [thread: what]: a plugin's trigger threw one (H17; [thread: plugin], e.g. `LegendsQuestUngadulu.ungaduluTalkToDialogue` recursing through Ungadulu's menus, LegendsQuestUngadulu.java:504, :551, :606), or log4j caught one inside its own logging and went on ([thread: in log4j]: log4j-api's `AbstractLogger.handleLogMessageException` warns, log4j-core's appender error handler reports three and then one per 5 minutes of quiet; a status listener at WARN hears both). How deep a stack gets before it overflows depends on frame sizes and JIT state, so no replay reproduces the tick it happens in: the lease is outside the contract from that tick on. Once per thread per tick; a log4j report goes to the recording of the server the thread is bound to, else to every live one |
| `buffer-overflow` | More than 32 MiB buffered before the file was opened; all but INIT dropped (flag truncated) |

**Reading the end of a lease.**
- IN bytes that no DELIVER covers were read by the server but never consumed by a tick (packets
  queued for a player after the lease's last tick, or for a player already gone). A replay need not
  send them.
- OUT after the last `end` fence was written between the last tick and the release: login answers,
  configs, the session id of a late connection.
- A CONN_OPEN with no ADMIT was accepted after the last pre-login pass of the lease.
- The IT harness steps a recorded lease's end until `loggingOut()` is 0 (10.9), so every player whose
  client went has its LOGOUT. The players still in the world at `recordTo(null)` are the summary's
  `online`; SAVED covers every character either way.

### 10.5 META

One JSON object: `format`, `recorder` {`chunkTicks`, `chunkBytes`, `digestVersion`}, `reference` {`git`
(commit of the jar's build, `-dirty` if `server/` had changes; from `openrsc-reference.properties` in
the jar), `jar`, `jarSha256`}, `dataRoot` {`path`, `sha256`}, `conf` {`base`, `sha256`}, `confs`,
`overrides`, `confsSha256`, `settings` (every resolved key → string value, sorted, overrides
applied: the outcome of `confs` and `overrides`, for reading, not for booting), `serverName`,
`bootSeed`, `clockOrigin`, `gameTick`, `durationTick`, `lockstep`, `rsaModulusSha256` (sha256 of the
modulus in lowercase hex ASCII), `jdk` {`version`, `vendor`}, `zone`, `locale`, `digestCategories`
(the 16 names), `lease` (the host's label JSON; the ITs give `test`, `world`, `kind`, `seed`,
`sequence`, `botSha`).

- **`confs`**: every conf file the server read at boot, in load order: `connections.conf`, then the
  base conf (a stock server: `connections.conf`, then `local.conf` or its default file). Each is
  {`name` as given to the reader, `path` as resolved at boot, `sha256` of its bytes, `text`: the
  bytes as UTF-8, which the reader requires}. The bytes are kept when the file is read, so a file
  changed after the boot does not change the recording. The base conf is the entry whose `name` is
  `conf.base`. A Coleslaw lease's base conf is an absolute path outside the data root (the bot
  checkout's `rsccoleslaw.conf`); `confs` is what makes the recording carry it.
- **`overrides`**: the overrides laid over the confs, sorted by key. On an embedded server these are
  `EmbeddedServer.start`'s: the host's overrides plus `server_port`, `io_threads`, `server_name`,
  `db_type`, `sqlite_in_memory` and `want_feature_websockets` (EmbeddedServer.java `start`). After a
  `reset`, `server_port` is the port the first boot bound.
- **`confsSha256`**: sha256 over, per conf in load order, its lowercase hex sha256 and LF; then, per
  override in key order, key, NUL, value, LF, leaving out `boot_seed`, `clock_origin` and
  `server_port`. Paths are not in it, so a replay booted from these texts in another place, with
  these overrides and its own port, reproduces it. `conf.sha256` is the base conf's as read at boot.
- **`zone`**, **`locale`**: `ZoneId.systemDefault().getId()` and `Locale.getDefault().toLanguageTag()`
  of the recording JVM. The calendar reads the zone (`World.today()`, the June check for
  `pride_month`, the days in the welcome packet, date formats), so a replay in another zone can
  diverge.

- **`dataRoot.sha256`**: sha256 over every regular file under the data root (links followed), sorted
  by relative path with `/` separators: path, NUL, the file's lowercase hex sha256, LF.
- **`bootSeed`** is the `boot_seed` setting, or, when recording without one, a seed drawn from
  `SecureRandom`; either way the streams were keyed from it before the world loaded (10.10). Replay
  passes it back as `boot_seed`, and `clockOrigin` as `clock_origin`.

### 10.6 Digest v2

**Hash.** XXH64 (input read little-endian), seed = the category id 0–15. A category is the sum mod
2^64 of `XXH64(category, canonical bytes)` over its entities; no entities hash to 0. Categories 11,
12 and 14 are single values.

**Canonical bytes.** The key fields, then the other fields, in the order below; no names or
separators.
- Integer (every int or long field, list count, string length): zigzag on 64 bits, then unsigned
  LEB128 (0 → `00`, −1 → `01`, 1 → `02`, 64 → `80 01`).
- Bool: one byte. String: UTF-8 length, then the bytes (Java `getBytes(UTF_8)`). Nullable string: a
  bool "present", then the string if present.
- List: the count, then each element's fields; elements have no framing.
- Mob reference: `kind` (0 none, 1 player, 2 NPC), then `index` (server index, −1 for none).
- Worked examples: the NPC (key 0, id 401, x 413, y 11, hits 142, removed false, opponent (0, −1),
  direction 0) is `00 a2 06 ba 06 16 9c 02 00 00 01 00`, XXH64 seed 9 `2deee8d2554c0762`. The RNG
  row (`npc-roam`, owner 1358, counter 42) is `10 6e 70 63 2d 72 6f 61 6d 9c 15 54`, seed 13
  `9041c777f6ce8848`.

Players are every entry of `world.getPlayers()`; their key is `getUsername()`.

| # | Name | Key | Fields, in order |
|---|---|---|---|
| 0 | `players.pos` | username | `index`; `x`, `y`; `direction` (the mob sprite: 0–7 facing, 8/9 fighting) |
| 1 | `players.stats` | username | `skills`: list over skill ids 0..n−1 of {`current`, `max`, `xp`} |
| 2 | `players.vitals` | username | `fatigue`; `combatStyle`; `prayers` (bit i = prayer i on); `skullMs` = max(0, skull event's ticks before run) × `GAME_TICK`, 0 when unskulled; `poison` (the running poison event's power, 0 when none) |
| 3 | `players.inv` | username | `slots`: list in inventory order of {`id`, `amount`, `noted` bool, `wielded` bool} |
| 4 | `players.worn` | username | Equipment-tab worlds only (else the hash is 0). `slots`: 14 in slot order of {`id` (−1 empty), `amount` (0 empty)} |
| 5 | `players.bank` | username | `slots`: list in bank order of {`id`, `amount`}; then, on bank-preset worlds only, `presets`: 2 of {`inventory`: 30 of {`id`, `amount`, `noted`}; `equipment`: 14 of the same}; an empty preset slot is (−1, 0, false) |
| 6 | `players.progress` | username | `quests`: {`id`, `stage`} sorted by id (−1 = complete); `questPoints` (stored); `kills`: {`id`, `count`} sorted by NPC id |
| 7 | `players.cache` | username | `cache`: sorted by key (`String.compareTo`) of {`key` string, `type`, `value`}: type 0 Integer (int), 1 String (string), 2 Boolean (bool), 3 Long (int), 4 other (`toString()` string) |
| 8 | `players.interaction` | username | `busy`; `inCombat`; opponent (kind, index); `bank` open; `shop` open (bool); `trade` active; `tradePartner` index or −1; `duel` active; `duelPartner` index or −1; `menu`: list of nullable strings, the open menu's options (empty when none); `sleeping`; following (kind, index) |
| 9 | `npcs` | server index | every entry of `world.getNpcs()`, respawn-waiters included: `id`; `x`, `y`; `hits` (current); `removed` (dead, awaiting respawn); opponent (kind, index); `direction` |
| 10 | `ground` | `x`, `y` | one entity per tile with items. `items`: list in the tile's placement order of {`id`; `amount`; `noted`; `owner` (username hash, 0 none); `public` = owner 0 or `now() − spawnedTime > scaledGameMs(64000)`} |
| 11 | `scenery` | — | Σ `sceneryTerm` over objects registered minus over objects unregistered since boot. `sceneryTerm` = XXH64(11, x, y (the GameObjectLoc's), type (0 object, 1 wall), id, direction) |
| 12 | `pid` | — | XXH64(12, the PID processing order as a list: count, then all 2,000 entries), whether or not shuffling is on |
| 13 | `rng` | `purpose`, `owner` | one entity per stream drawn in the digest's span (since the previous digest; INIT's is the boot), whatever drew it: `counter`, its draws so far (10.10) |
| 14 | `counts` | — | one keyless entity: `players`, `npcs` (respawn-waiters included), `ground` (items over all tiles), `scenery` (net registered) |
| 15 | `market` | auction id | `id` (catalog), `amountLeft`, `price`, `seller` (nullable name); 0 without an auction house |

**Saved character** (`SAVED`): an offline player loaded from the database; one value per category,
not a sum. [0] = XXH64(0, username, x, y); [2] = XXH64(2, username, fatigue, combatStyle);
[1], [3], [4] (equipment-tab worlds only), [5], [6], [7] = that player's entity hash as online; the
rest 0, so absent from the record's mask.

**Dump.** `{"version":2,"tick":…,"categories":{"<name>":[{…},…],…}}`: one array per category in
category order, each entity an object with the field names above in encoding order, sorted by key
(players by username, NPCs by index, tiles by x then y, RNG rows by purpose then owner, listings by
id); `scenery` as `[{"sum":"<16 hex>"}]`, `pid` as `[{"order":[…]}]`. `rng` lists the rows of the
last digest (the last finished tick's, or INIT's), not the streams drawn since.

**Against the table in §1.4:** `ground` items carry `noted`; skull time is ms (ticks × `GAME_TICK`);
the shop is a bool (no id means the same in fastrsc); the menu is the option strings, not a hash;
trade and duel "open" are `isTradeActive`/`isDuelActive`; `market` leaves out hours left (wall clock,
MarketItem.java:64), the seller's database id, the original amount and the buyers; "visible to all"
is only the owner/64 s rule. Cost: 0.8–1.9 ms of CPU per tick on Uranium (3,609 NPCs, 1,600 regions)
on a loaded box; walking every region for ground items is about 0.4 ms of it.

### 10.7 Pre-login and the session id (§9.1)

Lockstep only (`LOCKSTEP` read at accept and at each read); off lockstep upstream runs as before.

**Pre-login pass** (`LockstepPreLogin`). The event loop does not handle a lockstep connection's
accept, nor its packets while it has no player: it queues them (the bytes count as handled for
`wroteOn` when queued). The game thread takes them between ticks, never during one:
- connections in accept-ordinal order; for each, its admission first (ADMIT, then the session id
  below), then its packets in arrival order, each handled as upstream's `channelRead` would
  (RSCConnectionHandler.java:65-122), with the player the connection had when the packet was read.
  A packet read before the join takes the pre-login path (ignored, or a config request, or a login)
  even if the player joined before the pass handles it, as upstream's handler and its decoder (no
  ISAAC cipher yet) treat it. Lockstep moves only when a packet is handled, never which path it
  takes;
- an idle pass whenever the game thread is between ticks with something queued (ticking or not,
  paused included), so a config request or a session id needs no tick;
- the pass before each tick (after `Market.process`, before `LoginExecutor.runBetweenTicks`). Only
  this pass hands a login to the login handler (a packet `channelRead` would pass to
  `processLogin`, RSCConnectionHandler.java:96, :105-106), so the executor gets the logins in ordinal
  order; an idle pass stops at a connection's first login;
- a packet read while packets of its connection still wait queues behind them, so none overtakes
  another; one read with a player is then handled as that player's (queued for the next tick).
- In the file, the pre-login DELIVERs are those in the run of DELIVER and CLIENT_CLOSE records right
  after TICK_START(k) (written under one lock). One for a connection whose JOIN came earlier covers
  packets read before the join.

**Session id.**
- `session_id_sender_timer` 0: decided at admission, before any of the connection's packets is
  handled, so always 4 bytes (what upstream's thread, sleeping 0 ms, nearly always sends).
- Otherwise: at the first tick start (after the held joins, after TICK_START) where
  `now() − now()-at-admission ≥ timer`, in ordinal order: 8 bytes after a 203/204 session-id
  request, 4 if nothing was handled, none otherwise.
- The value is draw 0 of the stream (`session-id`, accept ordinal), `nextInt(Integer.MAX_VALUE)`:
  upstream's `Functions.random(0, Integer.MAX_VALUE - 1)` (RSCSessionIdSender.java:28), uniform on
  [0, 2^31 − 2]. Off lockstep, upstream's session-id thread draws the same stream.
- SESSION_ID records value and width.

### 10.8 The IT contract as built

| Call | Notes |
|---|---|
| `start(conf, overrides)` | `boot_seed` (long): the streams are keyed from it in the `Server` constructor (10.10), and `start()` binds the booting thread, so NPC placement and the first PID order replay. `clock_origin` (epoch ms): game time at tick 0. Recording without `boot_seed` draws one (META `bootSeed`). Two boots with the same `boot_seed` give the same INIT and the same per-tick digests. `conf` may be an absolute path, which bypasses the data root: that is how a replay boots from META's `confs` (10.5) |
| `awaitAccepted(int clientPort, long timeoutMs) → int` | The accept ordinal (= `conn`), −1 on timeout. Lockstep only |
| `wroteOn(int clientPort, long totalBytes)` | Total bytes the client wrote. A host-exclusive tick waits until that connection is accepted and has that many bytes handled (`bytesHandled` counts whole decoded packets), or it has closed. A port never accepted blocks the tick |
| `closedOn(int clientPort)` | A host-exclusive tick waits until `channelUnregistered` has run for it (the player's unregister request is queued). Then the port is forgotten |
| `tickOnce` | Also waits on the two above |
| `initDigest()` | Throws unless `-Dopenrsc.record.digest=true` or recording: the scenery running sum must exist from boot |
| `seed(long)` | Keys the streams from the seed as `boot_seed` does; every stream starts over at counter 0. Then redraws the PID order (`pid-shuffle`, counter 0 on). Draws made between INIT and the `seed` belong to the old key and appear in no digest's rows; only their effects on state and bytes are compared |
| `digest() → byte[]` | The last finished tick's digest (computed at H9): u8 version 2, uvarint tick, svarint `nowMs`, u8 16, 16 × u64, then the RNG rows of its span, encoded as in INIT and TICK_END (10.3). The reference computes INIT at boot, so before tick 0 this is INIT |
| `dump() → String` | 10.6 |
| `saved() → byte[]` | What `recordTo(null)` does at the end of a recording, without one: every player online saved, then every saved character digested in username order (10.6). A uvarint count, then per character the payload of its SAVED record (10.3): string username, uvarint category mask, one u64 per category in the mask. On the game thread between ticks (`Server.callBetweenTicks`: the next pass runs it after its pre-login work, before any tick, paused included), never mid-tick; throws when that has not happened within 120 s. Embedded only. Trouble a recording would note as ASYNC (`save-failed`, `saved-list-failed`, `saved-load-failed`) goes to the server log, and the character is left out or digested as last saved. fastrsc's `Embedded.saved()` returns the same encoding. A replay calls it where `recordTo(null)` ran (4.1 E). Reference branch `saved-contract` |
| `recordTo(String path, String json) → String` | `path` non-null: start writing (returns null). `path` null: end; returns a JSON summary (`file`, `reason`, `bytes`, `sha256`, `ticks`, `firstTick`, `lastTick`, `connections`, `bytesIn`, `bytesOut`, `clientPaced`, `wallClock`, `truncated`, `async`, `asyncKinds`, `unscoped`: draws with no scope or context since the key was last set (the boot, or the lease's `seed`), `unscopedSites`: {call site: draws} over the same span, sorted (10.10), `online`: the usernames still in the world, sorted), or null when no path was ever given (the buffer is dropped and nothing is saved). After it, the server records nothing until `reset` |
| Replaying a recording | Boot from META, not from files on disk: write the `confs` entry named `conf.base` to a file of your own (its `text`, which must hash to its `sha256`). Check that the data root's `connections.conf` hashes to the first entry's `sha256`: it is read by name through the data root, which `dataRoot.sha256` already covers. Call `start(<that file's absolute path>, overrides)`, where `overrides` is META `overrides`, with `boot_seed` = `bootSeed` and `clock_origin` = `clockOrigin` added if absent and `server_port` = 0 (or a free port). Do not pass META `settings` as overrides: they would hide a conf difference rather than reproduce the boot. The replay's META then has the same `confsSha256`; its `conf.base` and `confs[].path` name your file. Run the replay JVM in META's `zone` and `locale` (`-Duser.timezone`, `-Duser.language`/`-Duser.country`), or refuse when they differ. A recording without `confs` (made before this) can only boot from `conf.base` on disk with `settings`, and its conf is not covered |
| `loggingOut() → int` | Players on their way out (an unregister requested or under way, waiting for combat included, or the connection gone) plus the saves queued. Between ticks |

### 10.9 The IT harness (headless-bot-java, branch `fastrsc-reference-it`)

- `-Dopenrsc.it.record=<dir>` sets `openrsc.record` before the first server class loader, and needs a
  jar with `recordTo`. Files go to `<dir>/<yyyyMMdd-HHmmss-pid>/`, with `index.jsonl`: one line per
  recorded lease (`name`, `lease` label, `outcome`, `recording` summary) and one per skipped lease
  (`skipped`, `world`).
- `ServerHarness` records each lease right after `describe` (seed, mark), before `step`; `@WallClock`
  leases are skipped in `mode(port, false)`; leases from `ServerPool.acquire(TestWorld)` and
  `tryAcquire` are skipped. The sweeps (TransportEntryIT, CombatCampSweepIT; branch
  `fastrsc-sweeps-it`) take theirs with `ServerPool.tryAcquireStepped`, which describes, records and
  steps the lease as `ServerHarness` does: one file per pooled lease, `<Sweep>#lease<n>`, spanning
  many cases, so it replays only whole, from boot (R19); failed when a case on it failed. The outcome is `{"status":"passed"|"failed"|"aborted",
  "error":…}` from `ExtensionContext#getExecutionException`, and `recordTo(null, outcome)` runs first
  thing in `release`, before `reset`.
- `TickedWorld` reports every connection, not every player: a metered socket (`MeteredSocketFactory`,
  which every game and config connection uses) announces itself on `SocketTap` with its client port,
  a written-bytes counter and its closed state; before each tick `wroteOn` goes out for every open
  one and `closedOn` once for each that closed.
- The launch wait before each tick (up to 5 s while a swarm launches accounts) now ends as soon as
  every launch in flight has sent its login and waits for the answer (`LockstepAcks.loginSent` /
  `loginAnswered`, `SwarmRunner.launchCount`): a login is answered between ticks, so waiting for it
  to complete would always run out the 5 s.
- Teardown is host-driven: `releaseWorld` no longer hands the world back to the clients, so the
  closing bots' pacing steps `TickedWorld` through the logouts, and the lease stays host-exclusive
  until `release`. Before `recordTo(null)` a recorded lease is stepped until `loggingOut()` is 0, at
  most 250 ticks (a gone connection times out after 30 s of game time, combat holds a logout a
  minute more).
- On a lockstep lease the bot heartbeats on game time: `Connection.heartbeatOn(clock)` with the
  server's bundle clock (`LockstepAcks.clock`), and `heartbeatIfIdle()` at the end of each of its
  turns, before it acks the tick: a heartbeat when it sent nothing for 5 s of game time. So the
  heartbeat is part of what the bot writes for a tick. Live and wall-clock servers keep the 5 s
  wall-clock task.

### 10.10 Keyed streams

Every random decision draws from a keyed stream (`2026-11-14-rng-streams.md`, which this section
does not repeat): draw `i` of stream (purpose, owner) is SipHash-2-4 under the world's key of
`utf8(purpose) ‖ 0x00 ‖ be64(owner) ‖ be64(i)`. The reference implements it in
`com.openrsc.server.util.rng`:

- **`StreamSet`**, one per server (`ServerConfiguration.streams()`): the key and every stream drawn
  under it, each with its counter. The `Server` constructor keys it from the boot seed when there is
  one (`k0`, `k1` = SplitMix64's first two outputs from it); otherwise it keeps 16 `SecureRandom`
  bytes. `EmbeddedServer.seed(s)` keys it from `s`, and every stream starts over.
- **`Stream`**, a `java.util.Random` that overrides only `next(bits)`, one draw per call.
- **`Rng`**: each server binds its set to its threads (`ServerAwareThreadFactory`, and the booting
  thread for `Server.start()`), with a stack per thread of explicit scopes and dispatch contexts.
  `DataConversions.getRandom()` is one generator whose every `next` takes the stream of the
  innermost frame, else (`unscoped`, 0). A thread bound to no server draws from a set of `Rng`'s
  own (ASYNC `rng-unbound` while recording).
- **`Streams`**, the registry of every purpose (the spec's §6 is generated from it).

Some sites draw from their stream directly, with no scope:

| Stream | Owner | Draw |
|---|---|---|
| `session-id` | accept ordinal | draw 0, `nextInt(Integer.MAX_VALUE)` (10.7); the stream is not kept |
| `captcha-font` | font index, fonts sorted by file name | draw 0, size `25 + nextInt(11)`, upstream's `DataConversions.random(25, 35)` (CaptchaGenerator.java:382); a lockstep or embedded server sizes its fonts on its first colourful sleep word after its latest key (boot or `seed`), and the stream is not kept. Other servers keep the class-load sizes, drawn from a `Random` of their own |
| `pid-shuffle` | world | 1,999 `nextInt(i)` per shuffle |
| `plugin-order` | world | one `nextInt(Integer.MAX_VALUE)` per plugin instance, at boot |
| `login-order` | world | a `Collections.shuffle` per login executor queue per lockstep pass |

**What the digest and the recording see.** While digests are kept (`Recorder.DIGEST`), each stream
notes the first draw of each digest span, and the digest at the end of the span takes those streams
as rows (purpose, owner, counter): category 13 (10.6), `digest()` (10.8), and INIT and TICK_END
(10.3). A Uranium tick draws about 2,900 `npc-roam-start` and 360 `npc-roam` streams, about 9 KB of rows a tick,
which a TICK_END keeps as one summary per purpose (10.3). Each draw
also runs the recorder's off-thread check (ASYNC `rng-off-thread`).

**Unscoped draws.** In lockstep or embedded mode a draw with no scope or context counts its call
site: the first frame outside the RNG classes, `java.*` and the random helpers, then two callers.
The recording's summary carries the total and the sites since the key was last set (`unscoped`,
`unscopedSites`, 10.8), so a lease that seeds reports its own, and the server logs a site once per
key (`Unscoped RNG draw at …`).

### 10.11 A deployment's recording

One recording per server (§1–§10) covers every lease the reference records: upstream has no cross-world path (design
§2), so the reference cannot record one. A deployment's worlds (design §8) are recorded by fastrsc against itself, from
the host's side, and replayed by the harness's `rrec verify-deployment`. `rrec verify` and its files are unchanged.

**Layout.** A directory: `deployment.json` (the manifest) and one ordinary `.rrec` per world, `world<n>.rrec`. Each
world's file is a recording of that world alone, in format 3, every digest with its rows: its META boots it (`confs` with their texts, `overrides`
with `boot_seed` and `clock_origin`, `confsSha256`, `dataRoot`, `zone`, `locale`; `reference.git` is
`fastrsc-deployment`, `lease.kind` `deployment`, `lease.deployment` {`manifest`, `world`}), then INIT, CONN_OPEN, IN,
DELIVER, CLIENT_CLOSE, OUT, OUT_FENCE, SERVER_CLOSE, TICK_START, TICK_END, SAVED and END as §10.3 has them, plus one
record type:

| Type | Name | Payload |
|---|---|---|
| 0x60 | BUS | tick k, bytes: what the world posted on the bus in tick k, in posting order (below) |

A reader that does not know 0x60 keeps it as an unknown record (§10.3), so every older tool still reads a world's
file; `rrec dump` shows its size, `rrec diff` compares it.

**The BUS payload** is the deployment contract's encoding of the messages one world posted since the last bus step, a
store's account messages written inside its own transaction among them: a uvarint count, then per message its
addressee (uvarint, 0 for every world), kind (uvarint), whether it is keyed (u8), and if so its key and epoch (zigzag
uvarints) and retire flag (u8), then its body (uvarint length, bytes). The bus's ids and the sender are left out: the
sender is the file's world, and the ids follow from the order. A tick in which the world posted nothing has no BUS
record.

**The manifest**, JSON: `format` 1, `kind` `fastrsc-deployment`, `label`, `bus` (`memory` or `postgres`), `order`
(the step order below, as text), `realms`, `worlds` (each `number`, `name`, `realm`, `file`, `storeLanes`), `ticks`,
and `rows`: per table of the deployment's schema but `schema_migrations`, its row count and the SHA-256 of its rows,
each row's columns but its timestamps (the database's own clock: heartbeats, claim, save and posting times) and the
website's public handles of users and session tokens (its random draws, which no world reads) as text,
tab-separated with `\N` for null, the rows sorted by every column in order, each ended by LF. `rows` is taken after
every world's SAVED.

**One tick axis.** Every world boots in number order, then each step k is, every world in number order each time:

1. between ticks: the world's connects, inputs (DELIVER k) and client closes;
2. the world's tick k;
3. the bus: each world's flush (what changed in its players' presence, then everything it posted written), then each
   world's catch-up (what is on the bus for it, to apply at its next tick boundary), each on that world's game thread;
4. in the world's file TICK_START k, BUS k, the world's output of the tick read to its fences, TICK_END k with its
   digest.

What a world posts in tick k applies on every other world at the start of tick k+1 (design §8, Timing), on either bus.
At the end each world's SAVED, in number order, then `rows`.

**The host's fences.** The host is every client, so it knows what it wrote and when: everything written before step k
is DELIVER k, each write an IN with the bytes read so far as `outSeen`. What it reads it attributes by the world's
fences: fastrsc's contract call `fences(clientPort) → long[3]` gives the bytes handed to the connection's writer when
the last tick started (after the between-ticks pass, where the reference writes TICK_START) and when it ended, and 1
when the server had asked to close the connection. The host reads to the end fence; a closing connection to its end of
stream, which is SERVER_CLOSE at the bytes read. A fence is written only when its offset moved (§10.3).

**The deployment contract** (`fastrsc.backbone.embed.EmbeddedDeployment`, named by the deployment jar's manifest as
`Deployment-Contract`; only `java.*` types cross): `init(dataRoot, logDir)`; `start(Map<String,String> spec)` with
`database.url`, `.user`, `.password`, `.pool`, `bus`, `realms`, `worlds`, and per world `world.<n>.name`, `.realm`,
`.conf`, `.store_lanes` and `world.<n>.override.<key>`, every world booted with `test_capability` and `lockstep` on,
its bus stepped, no heartbeat and an instance up for a day; `worlds() → int[]`; `world(n)`, the world under the server
contract (§10.8; `fastrsc.server.embed.Embedded`); `exchange() → List<byte[]>`, step 3 and what each world posted;
`rows() → String`, the JSON of `rows`; `close()`, each world's final saves, last first, then its instance down. The
database must be empty: the rows replay only from an empty schema.

**Replay** (`rrec verify-deployment --target <deployment jar> --data-root <dir> <manifest or its directory>`, on an
embedded Postgres of its own unless `--database` names one). Each world's file is scanned and refused as `rrec verify`
refuses one, its boot planned from META (§10.8, `Boot`), and every world started at once through the contract on a
fresh database. Each world's replay is §4.1's, one step at a time (`ReplayDriver.stepped`), in the order above: A for
every world, B for every world, the bus's step, C for every world with its BUS compared byte for byte (a difference is
a control finding naming the first differing message), then D and E per world, then `rows` against the manifest's,
table by table. The first divergence on any world stops the replay. `--out` writes each world's replay `.rrec` (BUS
records in it) and the replay's manifest with its own `rows`, so two replays compare with `rrec diff` per world and
their manifests' `rows`.

**Checked by** `DeploymentReplayTest` (harness; `-Pfastrsc.dataRoot`, `-Pfastrsc.deploymentJar`,
`-Pfastrsc.testHeap=1536m`), on either bus: two Uranium worlds of one realm, players on each befriend each other (each
sees the other online on the other world, 4, with its world's name), exchange private messages, one blocks private
messages and lifts it (offline, then online again, to the other), and one hops: its logout on world 1 and its login on
world 2 in one step, world 2 answering "already logged in" (4) until world 1's final save has committed at its next tick
boundary, then the login again, both now here (6), a private message on world 2, both logged out. Recorded once, then
replayed in the test's JVM and in a fresh one (`rrec verify-deployment` in a child process): both clean on every world
(bytes, digests, BUS, SAVED with both characters) and on the rows, and the two replays the same under `rrec diff` and
in their BUS records and rows.

# The engine skeleton

A booted world that the replay harness drives: boot, idle ticks, and a first login. Module `server`,
packages `fastrsc.server.*`, on top of the `world` module's config and image (`world-image.md`).
Upstream references are `File.java:line` at `273e630b6`, in `server/src`; the reference is
`fastrsc-reference` at `e3d94fbab` (worktree `.worktrees/rng-streams`), the commit the corpus
`e3d94fbab-9988c65ba-shakeout` was recorded with.

## Milestones

Each counts only when `rrec verify --target <fastrsc jar>` passes on the named files: bytes, digest
and RNG rows.

| | What | Files |
|---|---|---|
| M1 | INIT: the booted world's digest, all 16 categories and the boot's RNG rows | every file's INIT, Coleslaw and Uranium |
| M2 | A custom-client config request answered before any tick | `ColeslawSmokeIT#each_world_serves_its_own_conf[uranium].6`, `[coleslaw].114` |
| M3 | Idle ticks: every tick with nobody logged in | the ticks before each file's first login |
| M4 | A login, an idle player, logout and the final save | `TestResetWornIT#two_items_for_one_slot_fail_the_fixture[uranium].63`: clean, SAVED compared |

## Module layout

| Package | Holds |
|---|---|
| `fastrsc.server` | `GameServer`: boot, the game thread, the tick. `WorldHost`: what a world boots on, its store and its socials' backbone (`onItsOwn()`: a world on its own, the backbone module's Postgres store and `LocalBackbone`; a deployment's in `backbone`). `Settings`: the flags the engine reads besides `ServerConfig`. `Handoff`: how work off the game thread comes back to it |
| `fastrsc.server.tick` | `LiveTicks`, the live driver (`Server.run`); a lockstep world ticks on the host's `tickOnce` instead. `TickTimes`, the live ticks' durations. `TickEvent`, a tick and its phases for a flight recording (`docs/performance.md`) |
| `fastrsc.server.rng` | `SipHash`, `Stream`, `Streams` (the world's key and every stream), `Purpose` (the registry's names) |
| `fastrsc.server.digest` | `Canon`, `Xxh64`, `Digest` (the 16 categories, §10.6 of the record/replay doc), `DumpJson` |
| `fastrsc.server.model` | The world model: `Mob` (what players and NPCs share: tile, sprite, busy, following, combat, poison), `Npc`, `Regions` (intrusive per-region lists), `GroundItems`, `SceneryLedger`, `PidOrder`, `Shop` (upstream's `Shop`: stock, restock, prices); `player.ConcurrentHashOrder` (a `ConcurrentHashMap`'s key order, for the quest stages) |
| `fastrsc.server.action` | `WalkToAction` (to a mob, an object, a point), `Reach` (`PathValidation.checkAdjacentDistance`, `checkPath`, `Mob.atObject`), `Movement` (a mob's queue as interactions see it), `Following` (`Mob.setFollowing`), `Actions` (`Player.resetAll` and the rest), `Triggers` (the interactions' plugin seam), `CoreTriggers` (the core defaults behind it) |
| `fastrsc.server.npc` | `NpcAi` (`Npc.updatePosition` and `NpcBehavior`: roam, aggro, chase, combat, retreat), `Pathing` (`Path.addStep`, `PathValidation.checkAdjacent`), `NpcStatRestore`, `NpcDeath` (`Npc.killedBy`: the kill trigger, the experience split, the drop pass) |
| `fastrsc.server.combat` | `Combat` (`Mob.startCombat`, `CombatEvent`, `inflictDamage`, the reset, the hit-debug line, `Mob.damage`, a PvP kill's experience, a dragon's breath at a shooter, the ring of life), `CombatFormula` (melee and ranged), `OsrsCombatFormula` (`OSRSCombatFormula`), `Projectiles` (`ProjectileEvent`), `CombatScripts` (the scripts in upstream's order), `DragonBreath` (`DragonFireBreath`), `NpcRetreats` (`Retreats.npcData`), `Poison` (`PoisonEvent`, `startPoisonEvent`, `cure`) |
| `fastrsc.server.event` | `EventStore` (`GameTickEventStore`): events by de-duplication key in insertion order, a player's by username hash, an NPC's or none's in the event phase; `GameEvent` (an exception is logged and stops the event, as `GameTickEvent.call` does; an `Error` is logged and the event runs again at the next pass, as the pool's future keeps it, GameEventHandler.java:84-91), `PluginEvent` (a plugin's action as its `PluginTickEvent`), `WorldEvent` (`SingleEvent`) |
| `fastrsc.server.net` | `Transport` and its virtual-thread implementation; `Connection`: inbound frames, outbound bytes; `FrameDecoder` (`RSCProtocolDecoder`: a connection not known yet, a custom client's, a 235 client's) |
| `fastrsc.server.protocol` | `Outbound`: the outbound packets as records; `Outbox`: a player's frames for the tick, bit access included, in the custom or the 235 framing; `ServerConfigs`; `ChatCipher`: the chat prefix code; `Isaac` (`ISAACCipher`); `rev235`: `Parser`, `Generator`, `Validity`, `LoginBlock`, `Limits` (The 235 client) |
| `fastrsc.server.view` | `ViewUpdater` (`GameStateUpdater.sendUpdatePackets`) and `PlayerView`, the player's local sets |
| `fastrsc.server.player` | `PlayerTick` (`processTick`, `processLogout`, the "Unregister Player" event), `Packets` (inbound handlers), `Equip` (`ItemEquip`, `ItemUnequip`), `Trades` (`PlayerTradeHandler`), `Duels` (`PlayerDuelHandler`, `Duel.dropOnDeath`), `Parties` (`handleParty`, `Party`, `PartyInvite`), `Interactions` (the walk-to handlers, the item uses on a player, an NPC and objects, `checkAttack`, `GroundItemTake`), `Ranged` (`AttackHandler`'s ranged branch, `RangeEvent`, `ThrowingEvent`), `Magic` (`SpellHandler`), `Sleep` (`sendEnterSleep`, `startSleepEvent`, `SleepHandler`, `sendWakeUp`), `Captcha` (`CaptchaGenerator`), `ItemActions` (`ItemActionHandler`, `ItemDropHandler`), `NewPlayer` (`PlayerAppearanceUpdater`, the tutorial skip), `Items` (the containers, `Player.groundItemTake`), `Chat` (`ChatHandler`), `GlobalChat` (private messages to `Global$`, the global-message phase), `Clans` (`handleClan`, `Clan`, `ClanInvite`, `ClanManager`'s attach), `Friends` (`FriendHandler`, `Social`, private messages, the friend and ignore lists), `Mutes`, `Walking` (the walking queue, `Player.teleport`, `Mob.walk`, `displayTeleportBubble`), `Batch` (a plugin batch and its progress bar), `Commands`, `TestSetup`, `Experience` (`incExp`, `Skills.addExperience`, `Skills.setLevel`), `Prayers` (`PrayerHandler`, the drain), `Skulls`, `Death` (`Player.killedBy`, `Inventory.dropOnDeath`), `Shops` (`InterfaceShopHandler`, `showShop`, `setAccessingShop`), `Crowns` (the crown of mimicry, `CarriedItems.shatter`) |
| `fastrsc.server.login` | `PreLogin` (the pass, the session id), `LoginRequest` (the custom login packet), `RegisterRequest` (2 REGISTER_ACCOUNT), `ExecutorRequest` (what the login executor batches), `GenericRequest` and `BankPins` (the executor's bank PIN check and change), `Logins` (the login executor: its passes, validation, registration, the answer, held joins, the saves, the generic requests), `BCrypt` (upstream's jBCrypt), `RsaKeys`, `SkillTable` |
| `fastrsc.server.persist` | `CharacterStore`, `WorldStore` (one that is the `AuctionStore` too) and `ClanTables` (a world's own clans, upstream's `clan` and `clan_players`), which the backbone module implements on Postgres (`PgCharacterStore`, `PgClanTables`) |
| `fastrsc.server.market` | `Market` (content/market: the pass between ticks and its tasks), `AuctionTables` (the tables on the game thread), `AuctionStore`, `Listing` |
| `fastrsc.server.social` | `Backbone` (what socials read and reach beyond one world), `Peer` (an online player as another's socials read it), `Notice` (what reaches a player elsewhere, as data), `LocalBackbone` (one world in one JVM); `ClanState`, `ClanOp`, `ClanBook` (the clans a world's players see), `LocalClanBook` (a world's own, kept in its database) |
| `fastrsc.server.embed` | `Embedded`: the server contract the harness drives |

The jar is one fat jar, `server/build/libs/fastrsc-server.jar`, holding `world`, the content, the
backbone module (a world on its own's Postgres store, without the importer's source drivers) and the
dependencies. Live and test runs are the same artifact. Its manifest names the contract class
(`Embedded-Contract: fastrsc.server.embed.Embedded`), which the harness reflects on, and the store its
worlds keep their rows in (`Embedded-Store: postgres`), for which the harness starts a Postgres.

## Checked results

A method whose result says whether it did what it was asked (an item added, removed or moved, a countdown started, a
store's write) carries `fastrsc.server.CheckResult`, and its callers read the result as upstream's counterpart does.
Where the call cannot fail, or upstream drops the same result, the caller holds it in `var _ = …`, with the reason where
the code beside it does not show one. No overload picks a default its caller should decide (an amount, notedness, a
world, an update flag, a source): the caller names it. `CheckResultTest` (`tools/deviations`) reads the compiled main
classes of `server`, `world`, `content-api`, `content` (the plugins) and `backbone`, and fails on any call that drops a
marked result, a method reference made into an interface that returns nothing among them. The facade's container
methods are marked (`CarriedItems.remove`, `Inventory.add` and `remove`, `Bank.add` and `remove`, `Equipment`'s), so
every plugin line that drops an item's answer holds it in `var _` or reads it. A plugin's check made before a wait does
not cover a removal after it, nor does the trigger's own item at the plugin's first run (`content-port.md` §2.6,
U178). A result that only says whether a set-like add or remove changed anything (`EventStore.add`'s
de-duplication, `Set.add`), or whether a plugin took a trigger, is not marked.

## Threads

- **One game thread per world** owns the world model: NPCs, regions, ground items, players, events,
  streams, the digest. No locks, atomics or concurrent maps in the model.
- **Network.** One virtual thread accepts per port. The game port's plain TCP connections are dealt
  among at most four platform threads, each with a selector, shared by every world in the JVM: a
  connection's thread reads it, framing bytes into packets for the world's inbound queue, and writes
  the byte arrays the game thread hands it, in order. A WebSocket connection has a virtual thread that
  reads and one that writes. Nothing on these threads touches the model.
- **Database and crypto.** The store's lanes run `CharacterStore` work; bcrypt runs on two platform threads
  per JVM (`Hashing`), the login's RSA on virtual threads. How their results come back is the world's
  `Handoff`: in lockstep and test mode the game thread waits for each where it asked, so a load or a save
  lands at the tick boundary it was asked at (design §7); live, each completion goes onto the world's
  inbound queue and applies between ticks. Either way a failure reaches its completion as live hands it
  over; waiting, a not-built refusal is first contained (`NotBuilt`), which in stop mode stops the tick
  there. Live, nothing on the game thread waits on the store or a hash (The live path).
- **The host** (the harness, through `Embedded`) never touches the model either: `seed`, `tickOnce`,
  `digest` and `dump` are commands the game thread runs between ticks, and the host waits for them.

The inbound queue is the one concurrent structure, and it sits outside the model: the game thread
drains it only at the between-ticks phase.

## The tick

`now() = clock origin + tick × GAME_TICK`. The tick counter is the tick being run; nothing reads the
wall clock for a game decision. The live driver only decides when a tick starts.

**`want_custom_walking_speed`.** Upstream then skips every step in the tick and moves mobs on each poll
of `Server.run` that runs no tick (Server.java:782-791): each player in world-list order its position (a
step once `walking_tick` ms have passed since its last, Mob.java:679-687) and its walk-to action, then each
NPC its interaction or behaviour and the same gated step. Live, the game thread polls every 10 ms
(Server.java:344) and a tick takes one poll in every game tick, so `(game_tick - 1) / 10` polls fall between
two ticks: 42 at Cabbage's and Coleslaw's 430 ms, 63 at 640. fastrsc runs exactly that many passes as each
tick comes due, before the between-ticks phase, as the reference branch `custom-walk` does in lockstep
(reference `Server.customWalkPolls`, `c53fed371`; the reference's `main` polls as often as its host lets it).
Game time stands still between ticks, so the first pass steps whoever is due and the rest run the behaviours
and the walk-to actions, as a live server's later polls do; with `walking_tick` equal to the game tick, as
every conf has it, that is upstream's live step rate. An exception ends its pass, logged, as `run()`'s catch
ends the poll it is thrown in. Only the Cabbage family (`rsccabbage.conf`, `rsccoleslaw.conf`) changes
`walking_tick`, to its own tick length; no conf turns the flag on. Live it is the same passes at the boundary.

Phases, mirroring the reference's `Server.run` (upstream `Server.java:695-770`):

| # | Phase | Upstream | Skeleton |
|---|---|---|---|
| 0 | Between ticks: the auction house, the pre-login pass, the login executor's completions, the held joins | lockstep only: reference `Server.java:940-947` | pre-login pass, logins |
| 1 | Non-player events, in insertion order | `GameEventHandler.processNonPlayerEvents` | NPC stat restore, then the store's world and NPC events (the fixture's ack, combat events); the rest of boot's events do nothing observable while idle (shop restocks of untouched shops) |
| 2 | World update | `World.run`, empty (`World.java:1102`) | — |
| 3 | NPCs in index order: unregister, then AI and one step, under the `npc-ai` context | `GameStateUpdater.processNpcs` (`:1303-1319`) | the interaction a player holds the NPC in, else its behaviour (roam, aggro, chase, combat, retreat), then the step |
| 4 | Players in PID order: `processTick`; then the PID reshuffle when `tick % interval == 0` | `Server.java:708-722` | players' packets (heartbeat, walk, logout, privacy, game settings, combat style, commands, equip, chat, messages to `Global$`, trades, the walk-to packets, the ground-item take, ranged attacks, every spell, item commands, drops, the sleep word, the appearance screen and the tutorial skip), the walk-to action, the player's events (follows among them, Player.java:2417-2418), the step and `updatePosition`'s tail (facing the NPC talked to, a follow's end on arrival), the appearance id, the trade offers (`processMessageQueue`) |
| 5 | Pidless catching | `GameStateUpdater.executePidlessCatching` | with `pidless_catching`, each player's PvP attack walk-to tried again, in world-list order |
| 6 | Global messages | `World.processGlobalMessageQueue` | each queued global line to every player in world-list order |
| 7 | Logouts | `Player.processLogout` | the unregister request decided; the logout confirm straight to the socket, which closes; the save queued |
| 8 | Update packets, per player in world-list order | `Player.sendUpdates` | the view (damage among the appearance updates, NPC damage in 104), `updateTimeouts`, then the player's outbox to the writer, with the lockstep 248 when it held an NPC update |
| 9 | Cleanup: `resetAfterUpdate`, event removal | `GameStateUpdater.doCleanup`, `cleanupEvents` | players' and NPCs' move, sprite, teleport and appearance flags and the chat line reset; stopped events leave the store |
| 10 | The combat "vacuum" | `Server.java:741-756` | an NPC whose combat event stopped while it kept an opponent has its combat reset, one at 0 hits killed by that opponent first |
| 11 | Digest, then the tick advances | reference `Recorder.tickEnd` | digest |

Each player's tick output goes into its `Outbox` and is handed to the writer once, at phase 8,
followed in lockstep by the empty 248 frame when the bundle held an NPC update (reference
Player.java:2585-2620). Bytes that upstream writes outside the tick (the session id, the config block,
the login response) are handed over between ticks, when they are written. The logout confirm goes
straight to the socket, as upstream's `writeAndFlush(...).addListener(CLOSE)` does: what the tick
queued for that player never goes out.

A login's join is upstream's "Login Player" event (`LoginRequest.java:154-170`), queued behind every
event already in the store, so it runs in phase 1 after the NPCs' stat restoration. The joins held
for a tick go in by lower-cased username (reference `LockstepGate.java:437-474`), not in the login
batch's shuffled order, so two logins in one tick take their server indices by name.

**The digest before the first tick.** The reference computes INIT at the end of its boot
(reference `Recorder.booted`), so `digest()` returns INIT until tick 0 ends, and the boot's draws are
INIT's span; a host's `seed` before tick 0 counts into tick 0's span. fastrsc does the same.

## The contract mapping

`Embedded` implements the calls `TargetServer` reflects on (record/replay §10.8):

| Call | fastrsc |
|---|---|
| `init(dataRoot, logDir)` | The data root is upstream's working directory: `conf/server`, the confs, `plugins.jar` |
| `start(conf, overrides)` | Settings as the reference's embedded boot lays them: `server_port 0`, `io_threads 1`, a `server_name`, the overrides, then upstream's `db_type` as SQLite and no websockets. The rows go to a scratch database of the world's own on the Postgres server the host names (`fastrsc.store.host`, `fastrsc.store.user`), dropped at `stop`. A relative conf is under the data root; an absolute one is read where it is. Turns the test capability on |
| `port()` | The bound port |
| `hostExclusive(on)` | Recorded only: fastrsc never ticks in lockstep unless asked |
| `tickOnce(ms)` | Waits until every `wroteOn` connection is accepted with that many bytes handled (or closed), and every `closedOn` port has been let go; then runs one tick and returns once its output is handed to the writers |
| `awaitAccepted(port, ms)` | The accept ordinal of the connection from that client port |
| `wroteOn`, `closedOn` | As the reference's (`LockstepGate`) |
| `initDigest`, `digest`, `dump` | §10.6. The digest of the last finished tick, or the world as it stands before the first |
| `seed(s)` | Re-keys the streams from `s`, every stream from counter 0, then redraws the PID order |
| `stop`/`close` | Final saves of everyone online, then shut down |
| `fences(port)` | fastrsc's own, for a host that records its fences (record/replay §10.11): the bytes handed to the connection's writer as the last tick started (after the between-ticks pass) and as it ended, and whether the server asked to close it |
| `Embedded.of(server)` | The contract over a world a host booted itself under the test capability, a deployment's (`EmbeddedDeployment`) |

**Test capability.** One flag, `test_capability` (off by default; the embedded `start` turns it
on), gates the lockstep driver, `boot_seed` and `clock_origin`, the digest and dump, and the
embedded API. The test commands also need it, and an admin issuer, as the reference's
`TestSetup.blockCommand` asks (embedded and admin). Without it nothing of the digest runs: no
per-tick digest, no RNG rows listed per draw (`Streams.untracked`), no scenery ledger hashed at boot or
per change (`SceneryLedger.off`), and the transport keeps no connection by client port, letting each go
once it ends. `digest`, `dump`, `saved`, `seed`, `tickOnce`, `awaitAccepted`, `wroteOn` and `closedOn`
throw. The reference's hit-debug line needs it too.

**The test commands** (`fastrsc.server.player.TestSetup`, reference
`plugins/.../commands/TestSetup.java`): `::testreset` and `::setcachekey`. `::testreset` parses its JSON
the way `org.json` keeps an object, a `HashMap` filled in document order, so per-key loops (`skills`,
`cur`, `quests`, `cache`) run in the reference's hash order. Built: the clean slate (inventory,
equipment, bank, fatigue, combat timers, quest stages in the stage map's own order, cache flags),
`tp`, `stats`, `skills`, `xp` (`Skills.setExperience`), `cur`, `bank`, `quests`, `cache`, `worn`
(equipped as the equip packet does, requirements and refusal lines included), `inv`, `fatigue`,
`spawnNpc` (at the lowest free index, gone after its minutes as `Npc.remove` takes a spawn that does
not respawn), `removeNpc`, `removeNpcId`, `addScenery`, `removeScenery` (with their collision),
`group`, and the ack line one tick later. The clean slate ends a fight (`resetCombatEvent`, reference
TestSetup.java:188), and `tp` is `Player.teleport`, which ends one too. The commands run as `TestSetup`'s plugin event
(`TestSetup.onCommand`), in the player's event pass after the tick's packets, so a second fixture
in one tick does nothing. `group` never goes above the issuer's group: upstream's `::setgroup` refuses that
(Event.java:1036-1041), and so does the fixture, failing it like an unknown group. `done` runs each
quest's `handleReward` through `sendQuestComplete`, which is content, and refuses to run.

## Randomness

`2026-11-14-rng-streams.md`, exactly: SipHash-2-4 per (purpose, owner) under the world's key, keyed
from the boot seed by SplitMix64, or from `SecureRandom` live. `Stream` implements the
`java.util.Random` algorithms over `next(bits)` itself (`nextInt(n)` with its rejection loop,
`nextDouble` with two calls), so draw counts match. Every site names its stream explicitly; there are
no thread-bound contexts. A stream holds the digest epoch it was last listed in, so the digest's RNG
rows are the streams drawn since the previous digest.

The boot's draws:
- `pid-shuffle`, world: 1,999 `nextInt(i)` (`PidShuffler.java:20-22`).
- `plugin-order`, world: one `nextInt(Integer.MAX_VALUE)` per plugin instance, in load order
  (reference `PluginHandler.java:125-126`). fastrsc has no plugins yet, so it counts the instances the
  reference would make from the data root's `plugins.jar`: every top-level class, in jar entry order,
  whose type hierarchy reaches `com.openrsc.server.plugins.triggers`, except the first
  `DefaultHandler` (`PluginHandler.java:76-133`). Hierarchies are read from the class files; the one
  supertype outside the jar that implements triggers is `AbstractShop` (`AbstractShop.java:12`).

## Persistence

```java
interface CharacterStore {
    CompletableFuture<Optional<CharacterRow>> load(String username);
    CompletableFuture<CharacterRow> create(NewCharacter c);
    CompletableFuture<Void> save(CharacterRow row);
}
```

- Postgres is the only store (design §7), on our own schema (`docs/backbone.md`, The schema): `characters` (with
  the players table's `kills`, `deaths` and `npc_kills` as `pk_kills`, `pk_deaths` and `npc_kills`,
  PlayerService.java:186-188), `character_skills`,
  `character_items` (inventory, equipment and bank by container and slot), `character_cache`,
  `character_progress` (quests and kill counts), `character_settings` (the players table's four privacy
  settings and three game settings, absent for the column defaults), `character_ironman` (upstream's
  `ironman` table: written and read only on a world with `spawn_iron_man_npcs`, replaced, never deleted; a
  character with none reads 0 for each, MySqlGameDatabase.java:593-597, :1578-1590), the identity's
  `identity_friends` and `identity_ignores` (upstream's `friends` and `ignores`: a friend's hash, name and former
  name, the global friend never stored; the ignore list in its order, duplicates kept, with each former name's
  hash), and the auction house's `auctions` and `auction_claims` (upstream's `auctions` and
  `expired_auctions`). The schema's migrations bring a database up to date as a world opens it.
- A login loads the privacy settings before the cache, as `setPrivacySetting` takes them
  (PlayerService.java:196-199): each block-all cache key written, and a stored block-private tells the
  player's online friends (their friend update reads it offline) with the loading player's index as
  upstream's default 0, so a friend at index 0 is not told. OpenPK points live in the cache's
  `openpk_points`, written at every save and logout (PlayerService.java:431-434, Player.java:1017-1019).
- A world on its own (`WorldHost.onItsOwn()`, the backbone module's `OneWorld`) names its database, `store_host` and
  `store_database` (with `store_user` and `store_password_file`), and a world without them refuses to boot. Under
  `test_capability`, `store_scratch` boots it on a scratch database of its own on that server instead, the
  schema's template cloned, dropped when it stops; every embedded world runs so (`Embedded.start`, on the
  server the host names in `fastrsc.store.host`). The driver is called directly, not through `DriverManager`,
  which looks drivers up by the context class loader, the host's in an embedded server.
- Work runs on the store's lanes (`docs/backbone.md`, The store). In lockstep the between-ticks pass waits there for the result,
  so a login's load lands before the tick it joins in, as the reference pumps the login executor
  (`LoginExecutor.runBetweenTicks`): saves first, then logins, each batch sorted and shuffled on
  `login-order` (reference LoginExecutor.java:111-128). Live, the same pass runs every 50 ms and at each
  tick's start, and nothing in it waits (The live path).
- **What a store must keep:** calls about one character take effect in the order they were asked for. A
  load asked for after a save reads what the save wrote, and two saves land in order. The live login relies
  on it for a login after a logout save; `PgCharacterStore` runs a character's calls on one lane, picked by its
  username hash.
- A save writes, in one transaction with the session check, only what changed since the store last read or
  wrote that character (design §7): the characters row when a column moved, each changed skill, each
  inventory, equipment or bank slot changed, added or gone, each cache key, kill count and quest stage, and
  the settings, iron man row, friends and ignores when they changed. Quest stages keep the stage map's order,
  in which a login rebuilds the map, so a change to which quests there are or to their order rewrites them
  all in order; a changed stage alone is written in place. The store keeps the image of each character it
  holds a session for, taken at the claim and at each save. What is saved and when stays upstream's: the
  autosave interval, the forced saves (a trade, a duel), the cast timer and the rest of the cache, all through
  `toRow` as before. `SaveRoundTripTest` checks random changes to every container, several saves between
  loads, from the store and from the database opened again, and by each row's writing transaction that an
  unchanged save writes nothing and a changed slot or stage writes that row alone. A logout save, once
  written, takes the player out of its region and the world list (reference PlayerSaveRequest.java:63-79), so
  the tick after a logout no longer has it in lockstep.
- **SAVED.** `Embedded.saved()` saves everyone online, loads every stored character as an offline
  player and returns record/replay §10.6's saved-character digest per username, which `rrec verify`
  compares with the file's SAVED records. The offline load is the reference's `loadSaved`
  (reference PlayerService.java:88-104): the rows alone, without what a login adds (the
  `preferredLanguage` the login writes back into the cache, which a fixture's clean slate removes).
  Bank presets are digested empty, as the reference's in-memory SQLite gives them back: its save writes
  them, but its load reads none (`docs/upstream-bugs.md` U121), so every SAVED record holds empty presets.
  fastrsc's store reads them back, as upstream's MySQL store does (`docs/backbone.md`, The store); a preset
  is compared only within a session, in the bytes and the per-tick digests.
- `stop`/`close` save everyone online first (upstream's shutdown unregisters each, World.java:449-453).
- **Auto-created accounts** (the reference's `auto_create_accounts`, a test capability): created at
  first login with every skill at its minimum level, hits experience 4,000 (`GameDatabase.java:388-390`),
  in `auto_create_group_id` at `auto_create_x`, `auto_create_y`, the password kept plain. Their last
  login is game time at creation (see the open points).
- **Registration** (2 REGISTER_ACCOUNT, custom client), in the login executor's batch with the logins:
  `CharacterCreateRequest`'s tests in its order and its codes (the lengths, the disallowed names, the
  email, the throttle of `registration_limit_count` accounts per creation IP over the last hour of
  wall time with 127.0.0.1 exempt, upstream's minute multiplied by 60 twice (GameDatabase.java:404,
  MySqlGameDatabase.java:485), a taken name); the password hashed with upstream's bcrypt, its salt
  four draws on (`bcrypt-salt`, the name's hash); the account at the players table's defaults (group 10,
  at 216, 451, last login 0). At login a bcrypt password is checked as one. `World.registerPlayer`
  stamps the login time and IP on the account (World.java:690).
- **The first login** (last login 0): the tutorial landing at 216, 744, or the respawn point with
  `arrive_lumbridge`; the appearance screen after the unlocked colours, the starter items,
  `setting_block_global` 3 and the tutorial's welcome box. The appearance packet (235) is taken while
  the screen is open; the tutorial skip (84) teleports to the respawn point and starts
  "TellAboutGlobalChat", fifteen seconds on.

## The world model

- **Coordinates** are packed ints, `y << 10 | x` (`WorldArea.pack`).
- **NPCs** are indexed by server index, the spawn order from 0 (`EntityList.java:45-59`), in flat
  arrays of their fields; behaviour state per NPC alongside.
- **Regions** (48 × 48) keep an intrusive doubly linked list per kind, in last-move order: a move,
  within a region or across, takes the entity out and appends it, as upstream's
  `LinkedHashMultimap` does (`Region.java:173-196`). "The first NPC on a tile" is the first in that
  list on the tile (`Region.java:261-266`).
- **Collision** reads the image's `Landscape` through the world's `Collision` overlay
  (`world-image.md`, Overlays): a region is copied the first time it is written, one cell for a
  region upstream collapsed to a shared tile, so a write changes all of it. `SceneryChanges`
  registers and unregisters scenery and boundaries as `World.registerGameObject` and
  `unregisterGameObject` do: region list, the digest's ledger, walls, full blocks and projectile
  clips.
- **Ground items** per tile, in placement order. An item lies in its region from its making
  (`GroundItem.trySetLocation`), unless `restrict_item_id` keeps it out, and `World.registerItem`
  schedules a dropped item's removal 200 ticks on (World.java:641-658). A world spawn taken comes back
  as a new item after its respawn time, in unscaled seconds (GroundItem.java:132-145). Another player
  sees an owned item once it is older than 64 s of game time, scaled to the tick, and never one above
  its client's highest item id.
  **Scenery** is the image's standing objects; the digest's running sum starts from them.

## Player events and timeouts

`PlayerEvents`, on game time:
- **At login** (`setLoggedIn`, as the login is answered, before the join): a `poisoned` key's poison
  event at its saved power, the prayer drain, then the stat restoration, as player events. **At the
  join**: `registerPlayer` restarts a skull or charge carried over a logout for its saved time, before
  `sendLogin`'s packets; after them the desert heat (`want_fixed_broken_mechanics`, a non-elevated player)
  runs every tick of the player's own. In the desert its counter starts at the gear's delay (140 ticks,
  more for the desert clothes, less for other armour), the water carried evaporating; at zero a water
  skin loses a mouthful, or thirst takes U[1, 10] hits on (`desert-heat`, player). Out of it the counter
  and the thirst line are forgotten.
- **Poison** (`Poison`, `PoisonEvent`): every 32 ticks of its owner's own (a player's in its tick, an
  NPC's in the event phase) a tenth of the power lost and the power down by two, a player told and its
  `poisoned` key kept; under 10 the mob is cured. Sources: a poisoned weapon's hit on an NPC
  (`want_poison_npcs`, 1 in 50 on `poison-proc` drawn last; at a player the poison lands and the cast to
  `Npc` throws, which stops the combat event with nothing reset, as upstream's does), `PlayerPoisonScript`
  (1 in 4 drawn first on every PvP hit, then the poisoned gear, power 48) and `NpcPoisonPlayerScript`
  (the poisonous NPCs, `nextInt(100) >= 90` drawn last, power 38 or 68), neither against an antidote's
  protection. A death, the fixture's reset and a kill by no one cure; an NPC poisoned to death outside a
  fight is cured and lives on, as `Npc.killedBy(null)` leaves it (Npc.java:297-301).
- **`PlayerStatRestore`** (`StatRestorationEvent`), every tick: a stat away from its maximum moves one
  level towards it once 100 ticks have passed since the last restoration, in its `HashMap`'s order
  (by bucket, then insertion; 16 buckets, 32 past twelve entries), with "Your … ability has returned
  to normal."; hits on their own cycle; prayer only on a world that lacks prayers. `Skills.setLevel`
  outside the event resyncs the cycle while nothing restores, and sets the prayer points for prayer.
  Rapid restore halves the stats' cycle and rapid heal the hits' (StatRestorationEvent.java:59-99). A
  party member's restored hits set its HP update, which goes to everyone who sees it as update type 9 of
  234 after the appearances (counted in the total, but never sent alone, GameStateUpdater.java:678-703,
  :1025-1034), and send the party list.
- **The prayer drain** (`PrayerDrainEvent`), every tick: the active prayers' drain rates, slowed by the
  worn prayer bonus, off the prayer points; the level follows them down, and at none every prayer goes
  off, "You have run out of prayer points…", then the level to 0.
- **The skull** (`Player.setSkulledOn`, `addSkull`): an attack on a player skulls the attacker unless
  the victim attacked it within twenty minutes, as the "Player Add Skull" event 1,875 ticks long at 640
  ms (twenty unscaled minutes), with `skull_remaining` and `last_skull` in the cache; the event's ticks
  left are the digest's skull time and, at logout, `skull_remaining`. A skull carried over a logout
  refuses at the next login.
- **The charge** (the Charge spell, `Player.addCharge`): the "Charge Spell Removal" event six unscaled
  minutes on, which takes the charge and `charge_remaining` off with "@red@Your magic charge fades"; a
  second cast restarts its count; at logout `charge_remaining` becomes its ticks left, as the skull's.
- **`updateTimeouts`** at the end of the player's update: the autosave every `auto_save` ms (activity
  +5, a save between ticks unless one is queued), the custom quests' timed event (`TimedEvent` through the
  seam: the default does nothing, ABoneToPick is content's), the 30 s client-activity unregister, the idle
  warning after `idle_timer`, and a minute later the movement time-out's forced unregister unless the
  player is elevated or fighting a duel (GameStateUpdater.java:121-127). `lastMoved` is every step and
  teleport.
- **`guardPlayer`** (Server.java:673-685) around each player's tick: a packet the parser throws on (a short
  or unknown 199 option, a malformed party option; `Packets.MalformedPacket`) skips the rest of that
  player's tick, the packets behind it left for the next; three such ticks in a row unregister the
  player once any fight ends.
- **The logout save's success** stops every event of the player; they leave at the next cleanup.
- **An unregister that waits out a fight** (`UnregisterForcefulness.WAIT_UNTIL_COMBAT_ENDS`: a closed
  channel, the client-activity time-out, a malformed packet) starts the "Unregister Player" event once a
  session (UnregisterRequest.java:52-71): every tick of the player's own it forces the unregister once
  the player could log out, or a minute on. `canLogout` refuses in combat.

## Plugin seams

Where a core handler hands a trigger to `PluginHandler.handlePlugin`, fastrsc does what upstream does
when no plugin blocks it: the default handler's action, queued as its `PluginTickEvent`
(`PluginEvent`, named `Default.on<Trigger>`, one per player and name, no delay). It runs in the
player's event pass of the same tick, after every packet of that tick, and leaves the store at the
tick's cleanup, so a second trigger of the same kind in one tick is refused (the reference retires a
finished plugin on its own tick in lockstep, reference PluginTickEvent.java). A plugin that would
block the trigger throws `UnsupportedOperationException` ("needs content") instead of running the
default. Only plugins that finish without pausing are modelled.

| Handler | Trigger | Default | Blocking plugins (refused) |
|---|---|---|---|
| `ItemEquip` 169, 172 | `WearObj` | `Equipment.equipItem(request)`, with the click | none |
| `ItemUnequip` 170, 168, 173 | `RemoveObj` | `Equipment.unequipItem(request)`, with the click | `Tourist_Trap_Mechanism`: the slave robes in its cave before the quest is done |
| `CommandHandler` 38 | `Command` | none (`Default.onCommand` does nothing) | `TestSetup` blocks `::testreset` and `::setcachekey` (built, as `TestSetup.onCommand`); every other command plugin (`::b` and the rest) needs content and is logged |
| `NpcTalkTo` 153, `NpcCommand` 202/203, `GameObjectAction` 136/79, `GameObjectWallAction` 14/127 | `TalkNpc`, `OpNpc`, `OpLoc`, `OpBound`, through `Triggers` | not run | every one needs content: logged, taken as blocked |
| `AttackHandler` 190 | `AttackNpc` | `Default.onAttackNpc`: `startCombat` | every NPC a blocking plugin names (`CoreTriggers.ATTACK_BLOCKED`), and any target of a player with the tutorial cache key, needs content |
| `AttackHandler` 171 | `AttackPlayer` | `Default.onAttackPlayer`: Kolodion's floor, then `startCombat` | none; PK mode's tests refuse |
| `Npc.killedBy` | `KillNpc` | `Default.onKillNpc`, nothing | every NPC a blocking plugin names (`CoreTriggers.KILL_BLOCKED`), and any kill by a player with a Combat Odyssey task on a world with it, needs content; the death goes on either way, as `killedBy` ignores the result |
| `WalkRequest`'s retreat | `EscapeNpc` | `Default.onEscapeNpc`, nothing | ShiloVillage's Nazastarool and the Legends Quest NPCs need content |
| `RangeEvent`, `ThrowingEvent` | `PlayerRangeNpc`, `PlayerRangePlayer` | nothing | every NPC a blocking plugin names (`CoreTriggers.RANGE_BLOCKED`); PK mode's `RangePlayer` refuses |
| `GroundItemTake` 247 | `TakeObj` | `Default.onTakeObj`: `Player.groundItemTake` | every item a blocking plugin names, anywhere or on its one tile (`CoreTriggers.TAKE_BLOCKED`, `TAKE_BLOCKED_AT`), needs content |
| `SpellHandler` 50 | `SpellNpc` | `Default.onSpellNpc`, nothing | every NPC a blocking plugin names (`CoreTriggers.SPELL_BLOCKED`), and any target of a player with the tutorial cache key, needs content |
| `SpellHandler` 229 | `SpellPlayer` | `Default.onSpellPlayer`, nothing | `MagePlayer` in PK mode needs content |
| `SpellHandler` 4 | `SpellInv` | `Default.onSpellInv`, nothing | `EnchantDragonstoneJewellery`: the fifth enchantment of a dragonstone ring or crown on a tab world, needs content |
| `SpellHandler` 99 | `SpellLoc` (the object and the spell's `SpellDef`) | `Default.onSpellLoc`, nothing | `LegendsQuestDarkMetalGate`'s gate needs content (TransportEntryIT `lease3[coleslaw]` stops there, tick 98) |
| `ItemActionHandler` 90 | `OpInv` | not run (`Default.onOpInv` is a line) | `Sleeping` takes the sleeping bag: its action, which is core, stands in as `Sleeping.onOpInv`; every other item needs content |
| `ItemDropHandler` 246, `WalkingQueue.reset` | `DropObj` | `Default.onDropObj`: `DropObject.batchDrop`'s first pass, the ground item 300 ticks; from the equipment tab the whole worn item, its sprite reset | every item a blocking plugin names (`CoreTriggers.DROP_BLOCKED`), and a batch of several (its later passes wait a tick each, content's `DropObject`), need content |
| `ItemUseOnPlayer` 113 | `UsePlayer` | `Default.onUsePlayer`: "Nothing interesting happens" | every item a blocking plugin names (`CoreTriggers.USE_PLAYER_BLOCKED`: the crackers, the present, the gnome ball, Fluffs, Eak, Biggum Flodrot, the Arrav items between iron men) needs content |
| `ItemUseOnObject` 115, 161 | `UseLoc`, `UseBound` | not run (the defaults try `DoorAction`'s item uses first, content) | every one needs content: logged, taken as blocked |
| `ItemUseOnNpc` 135 | `UseNpc` | not run (`Default.onUseNpc` is a line) | every one needs content: logged, taken as blocked |
| `ItemUseOnGroundItem` 53 | `UseObj` | `Default.onUseObj`: "Nothing interesting happens" | every item a blocking plugin uses (`CoreTriggers.USE_OBJ_BLOCKED`: the tinderbox of Firemaking and Eak, Gertrude's cat's milk, sardine and kittens, the Clock Tower's bucket of water, PotFlour's pot) needs content |
| `Player.incrementActivity`: every 50 of a step's 2 and a periodic save's 5 | `CatGrowth` | `Default.onCatGrowth`, nothing | `KittenToCat` while a kitten is carried needs content |

**`Triggers`** is the walk-to handlers' seam: `handle(trigger, player, data…)` is `handlePlugin` with its
walk-to action, true when a plugin blocked the default. The core decides everything before the call
(the packet's checks, the follow, the walk-to action and its arrival test, `resetAll`, the NPC's
busy test and the interaction flags) and after it (the restored sprite of an `OpLoc`, the members
line of a talk). `Triggers.none` logs each call as needing content; `CoreTriggers`, what the server
runs until the content port's registry replaces it, runs the core defaults above when no plugin
names the target, as the default's plugin event, and hands everything else to `none`. With the
content jar, the registry takes `Command`, `WearObj`, `RemoveObj`, `TimedEvent`, `TalkNpc`, `OpNpc`,
`OpLoc` and `OpBound` (content-port §7); the rows above stand for the others.

**`Batch`** (`fastrsc.server.player.Batch`) is upstream's plugin batch and its progress bar (134: shown
with `batch_progression` and more than one repetition, moved per count, closed by the server event
"Close Batch Bar" three ticks after the stop; a player off the batch's tile stops it). Content's
`startbatch` makes one, sets it on `Player.batch` and on its script, and stops a showing bar when the
script context resets (ScriptContext.java:437-442); `ifinterrupted` reads the script's interrupt flag,
which the engine sets through `Actions.interruptPlugins`.

**What content builds on.** Beyond the triggers, `Content.Engine` hands content these engine parts:

- **Events.** `GameEvent` is upstream's `GameTickEvent` for content's ports to extend: its `running`
  field is the one upstream's events set themselves, and its `(owner, dedup, delay)` constructor names
  the event by its runtime class, as `GameTickKey.resolveName` does (GameTickEventStore.java:183-189),
  so each anonymous class is its own key. `EventStore.tracked`, `ofType` and `hasType` are
  `getTrackedEvents`, `getEvents(type)` and `hasEvent(type)`: by exact class, in insertion order. A
  `DelayedEvent`'s milliseconds become ticks rounded up (DelayedEvent.java:15-17); the reference scales
  them only where it calls `scaledGameMs`. Content's queries by an upstream class the engine implements
  itself (the engine's poison, combat or restore events) find nothing: those are not content's classes.
- **Spells.** `Content.Engine.spells`: `spellDef(Spells name)`, `checkAndRemoveRunes(p, spell, cape)` (null
  for the two-argument form) and `finalizeSpell(p, spell, message, giveExp)`.
- **Equipment.** `Items.equipmentAdd` (the slot or -1), `equipmentRemove` and `updateWornItems`.
- **NPCs as objects.** `GameWorld.newNpc(loc)` is `new Npc(world, loc)`, out of the list at index -1;
  `addNpc(n)` is `World.registerNpc`, the lowest free index; `registerNpc(loc)` does both.
- **Shops.** `Content.Engine.shops`, as the Shops section says.
- **From the content branch** (content-port §7.1, "The engine's side, on this branch"): `GameEvent.invoke`, the
  hook around a run where content binds its events' draw streams; `Player.cannonEvent`, which every reset
  stops; `Projectiles.fire` with a de-duplication (the cannon's allows several in flight); a gnome baller's
  tackle check in the roam (the tackle itself is the engine's, Combat); Rowdy's aggro and start script; `inventoryAdd`'s
  notice to an event-rank player of an item past `restrict_item_id`; `PluginCensus` listing the trigger-less
  minigames, quests and registrars too, with no hash drawn for them (`Content.Plugin.drawn`).

## Walk-to actions and following

A packet that names a mob or an object sets the player's walk-to action, and for a mob usually a
follow first (`setFollowing(npc, 1, false, true)` for a talk). `PlayerTick` tests the action right
after the player's packets (`executeWalkToActions`, GameStateUpdater.java:1293-1301) and runs it the
first tick it passes; a new action replaces it and `resetAll` clears it.
- **To a mob** (`WalkToMobAction.shouldExecuteInternal`, WalkToMobAction.java:36-51): within the
  radius, measured from the tile the next step leads to (`WalkingQueue.getNextMovement`), with the
  first step towards the mob open by `checkAdjacentDistance` (no diagonal walls, projectiles ignored).
- **To an object**: `Mob.atObject` (Mob.java:197-282), its quirks kept: `canReach` never looks north,
  the diagonal reach only once the path is done, the runecraft altars' wider reach, and the nested
  braces that leave the altars from 1228 on unreachable that way.
- **The follow request** (165, `PlayerFollowRequest`): a player by index, nothing in combat or a duel's
  fight, a busy player's path reset, nothing at a player within its retreat immunity, then `resetAll`, a
  follow at radius 1 that a walk interrupts, and "Following …".
- **A follow** is the follower's event "Mob Following Mob" (Mob.java:427-477), delay 0 then 1, which
  walks one path towards the target whenever the last is done, stops short when the next step would
  land on it, and gives up out of view. `resetFollowing` takes the event out of the store at once and
  resets the path. A follow that stops at the end is ended after the follower's step, in range and
  with the first step open, once the event has run.

An item used on a ground item (53, `ItemUseOnGroundItem`): the inventory slot's item and the ground item in
the player's region it can see, neither noted, then a walk onto the tile for a tinderbox, else next to it;
on arrival, the item still there and reachable and the members test, `UseObj`.

An item used on a player (113) follows it and walks to it (ten tiles for a gnome ball), then with
the item still carried (`Inventory.contains`: any of the id, noted or not, or worn on a tab world) and
the player reachable hands over `UsePlayer`. One used on an NPC (135) follows it the same way and sets
the interaction; a note goes only to the bankers and the certers. An item used on scenery (115) or a boundary (161) walks
to it; scenery 226 and 232 take it from two tiles off with no walk first (`Entity.withinRange` of a
`GameObject`: its closest covered tile by the sum of the axes). A range test between two entities
(`Entity.withinRange`, Entity.java:58-66) is on both axes, a point's (`Point.withinRange`, the view
range's) the truncated distance; the two agree only to two tiles.

A talk to an NPC whose menu another player has held open for twenty seconds of game time takes it:
the holder's `multiEndedEarly` (on the engine's player), its menu reset, the NPC free (reference
NpcTalkTo.java:49-58).

**Blocking.** `npc_blocking 1` blocks a walker whose combat level is under twice the NPC's plus one, at an
aggressive NPC (PathValidation.java:672-675). An NPC of the world's spawns is blocked by every such NPC whatever
`npc_blocking` says, and waits behind one or steps around it (U230). `player_blocking 1` ends a walk to a point short of a player
it can see on the target once either axis is one off it (Path.java:91-99); `player_blocking 2` makes every
player solid (PathValidation.java:625-635). Either keeps the tile it tested as the last clicked, and when
the walk runs dry a player not busy faces another it can see there within a tile, then forgets it
(`handlePlayerFinishedWalking`, WalkingQueue.java:28-61).

**Rings.** A ring put on or taken off goes through `updateWornItems`' ring slot: a morph's appearance
enters the morph, anything else leaves one (`exitMorph` rebuilds the shown slots from what is worn);
while a ring with an appearance is worn, the shown slots do not change.

## Trade

`PlayerTradeHandler` for the custom client: the request (142) with its iron-man, busy, privacy, range
(4) and `checkPath` tests; the request line to the sender (INVENTORY) and the receiver (TRADE, from the
sender's name, the name twice as recorded); both windows when the two point at each other; the offer
(46: up to twelve items as `ItemContainer.add` keeps them, each refused as upstream refuses it, an
amount past what the inventory holds resetting the trade); the first accept (55) to the other side;
the second screen (20) when both have; decline (230); and on both second accepts (104) the transfer:
the slot test both ways, the initiator's offer out of its inventory first, each item found as
`Inventory.get` finds it and removed as `Inventory.remove` does (a stack from the last stacks of it, a
single item as that very one), then each side's offer into the other's inventory, a save queued for
each (`Player.save`, the autosave's), "Trade completed successfully" to both, and both reset. The
offers go out (97) at the end of each player's tick whose side changed (`processMessageQueue`), so a
player earlier in PID order sees the other's change a tick later. `Trade.resetAll` keeps its quirk: a
recipient who is following someone keeps this side's link. The client's highest item id comes from
the login packet (`ClientLimitations.maxItemId`, LoginPacketHandler.java:506-533). Refused: a worn
item traded away on a world without the equipment tab, a certificate opt-out, `no_confirm_trades`.

## Interface options (199)

`InterfaceOptionHandler` (InterfaceOptionHandler.java:36-1010) as `PayloadCustomParser` reads 199
(PayloadCustomParser.java:875-1020); nothing in combat. 0 and 1 the certificate and note swaps; 2 to 5,
with `want_custom_banks`, `Bank.swap` (both slots sent again), `Bank.insert` (the bank sent again), and
the inventory's, crossed as upstream crosses them: option 4 (insert) swaps, sending the inventory on a
swap, and option 5 (swap) inserts and sends it either way; 6 cancels a batch; 7, on a world with
`spawn_iron_man_npcs`, the iron man mode: on tutorial island set outright, off it only dropped (or a
dropped one made regular again) through a free Iron Man in view (`ironman_delete` and
`ironman_mode_new` for its talk script, which is content's, started as `Npc.initializeTalkScript`'s
"Init Talk Script" event), and the deactivation setting only on the island, a bank PIN choice through an
Iron Man too (`ironman_pin`); 8, with `want_bank_pins` or `tolerate_bank_pins`, the PIN entered (four
characters) or cancelled, as `bank_pin_entered` for content's bank PIN plugin to read; 10 the auction
house; 11 clans on a world with `want_clans` (`Clans`, Socials below); 12 parties. 13 (OpenPK points)
refuses, as does 11 on a world without clans. An option or action the parser cannot read throws
(`guardPlayer`).

**The security packets** (`SecuritySettingsHandler`): 197 when no duel is open asks for the recovery
screen (224) two seconds of game time after the login, 247 of a byte or none for the contact details
screen (232), 208 (`SET_RECOVERY`), 253 (`SET_DETAILS`), 25 (`CHANGE_PASS`) and 196 (cancel a recovery
change), each as The live path's security settings' requests run it.

**OpenPK points** (`want_openpk_points`): experience earned becomes points (148, the count), a party
member's share too; a level gained says and sounds nothing; the starter kit is OpenPK's
(Constants.java:51); the points survive in the cache. The 199 points option, OpenPK's shops, spells and
drop tables (content and the image) are not built.

## The auction house

On a world with `spawn_auction_npcs`, `Market` (content/market) runs first in each tick's between-ticks
pass and once more at shutdown: the expiry check once a game minute (`TIME_LIMIT` is
`Integer.MAX_VALUE`, so nothing expires), the queued tasks each behind its own guard (new, buy, cancel,
collect, the login's collectible notice, a moderator's delete), the listing cache reloaded when the
active count changed, then the open requests (132: a clear, then chunks of 200). The tables live on the
game thread (`AuctionTables`, ids in AUTOINCREMENT order), written behind to the store
(`AuctionStore`) and loaded at boot. 199's auction options (9 and 10: buy, create, abort, refresh, close,
delete) are taken behind the `auctionhouse` attribute, with the iron-man refusal, the 100 total levels,
the three-second exchange waits in unscaled game ms and `ah_refresh`'s five, and the last exchange time
stamped after any action, refused or not. The login says what waits to be collected; `resetAll` closes
the screen. The `market` digest category lists each listing (key, id, amount left, price, seller).
Content's seam: `GameWorld.market`, with `addRequestOpenAuctionHouseTask` behind
`ActionSender.sendOpenAuctionHouse` and `addPlayerCollectItemsTask` behind the bank's quick feature.

## Duels

`PlayerDuelHandler` and `Duel` for the custom client: the request (103) with its range, path, privacy,
iron-man and members tests; both windows (SEND_DUEL_WINDOW, 176) when the two point at each other; the
options (8: no retreat, magic, prayer or weapons) sent to both (30); the stake (33: up to twelve,
`ItemContainer.add`'s refusals) shown to the other (6); the first screen's accept (176), told to both (210,
253), and once both have the confirm screen (172); its accept (77), then the second accept's checks, the
gear and prayers the options forbid taken off, and the walk to the opponent. The
fight opens by combat level, or by one `nextInt(2)` on (`duel-first`, the pair) at equal levels, and runs
two-tick rounds (CombatEvent.java:45); the stake goes to the winner and both are saved
(`Duel.dropOnDeath`, its tab-world quirk with a worn stake kept). 197 declines only with its decline
flag. Every duel test upstream makes elsewhere is in: retreat, prayer, magic and its casts, the
projectile's skull, the poison script, the ring of life, logout and the unregister wait, the equip
check, the bank, the trade and drop windows, the handlers' returns while dueling, `checkAttack`. No
recording holds a duel packet.

## Parties

On a world with `want_parties` (Coleslaw), 199's party options (12, `handleParty`,
InterfaceOptionHandler.java:507-735): make one, leave, invite by index or by name (making a party when
there is none), accept, decline, kick, rank (a rank of 1 passes the lead), the three settings and the
party list. Parties live in memory only (`PartyManager`'s store calls are commented out), at most five
members, the first the leader with every setting 1. An invite runs the ironman, size, ignore, block,
pending and membership tests, tells the invited of the party's members and lasts 60 s of game time (a
"Party Invite" event with no owner). The party list (116, 0) goes to every member still attached on a
hit, a kill, a projectile, a skull put on or taken off, a retreat and a death; members cannot attack
each other; a member who logs out is dropped from it. Loot sharing is never switched on (nothing calls
its setter). A malformed party option throws in the parser: `guardPlayer` skips the rest of the player's
tick. A member's restored hits are its HP update (Player events and timeouts). With
`want_party_xp_share` (Player.java:1826-1918) the experience a member earns is shared with the members in
range (`party_share_infinite_range`, or the same floor within `party_share_max_x` and `_y`), on another IP
unless `party_share_with_same_ip`, and not iron men unless `party_iron_man_can_share`: raised by the party
size and lowered by each one's distance (linear or exponential), each compound assignment truncating as
upstream's int-times-double does; the earner keeps what is left.

## Shops

`Shop` is upstream's (model/Shop.java): the base stock and rates, the stock as it stands (the base items
in their order, then anything sold to it), the players looking. `GameWorld.registerShop` is what
`PluginHandler.initPlugins` does for each shop plugin's shops (PluginHandler.java:108-113): into
`world.shops`, and its "Shop Restock Event", a world event every `respawnRate` ms rounded up to ticks,
which moves each base item one towards its base amount and each sold item one down (gone at none, the
removal skipping the next item in that pass). `Shops` is the screen and the packets: `setAccessingShop`
(the shop kept, the player a viewer), `show` (101 SEND_SHOP_OPEN: the items up to `restrict_item_id`, each
id, amount and base amount, the placeholder past the client's highest id), the reset (137, in
`resetAll`'s `resetAllExceptTradeOrDuel`), and `InterfaceShopHandler`'s 166 close, 236 buy and 221 sell:
the buy and sell prices of `calcItemBuyPrice` and `calcItemSellPrice` per unit (the modifier plus the
stock offset, at least 10, of the default price in hundredths; with retro stock sensitivity the world's
price is charged and the receipt says so), the iron man's over-stock refusal, the coins and slots tests,
a stack bought or sold at once and single items one by one, the shop's stock moved and every viewer
shown it again, the receipt with `show_receipts`, the coins sound. Content's `Shop` and `AbstractShop` are
the seam (content-port §7): its shops wrap the engine's, its loader calls `registerShop`, and its
`setAccessingShop` and `showShop` call `Shops` (`Content.Engine.shops`).

## Combat

Melee, against NPCs both ways and between players:
- **The attack** (190, `AttackHandler`): the busy and retreat-immunity tests (a retreating NPC still
  moving is out of reach a tick longer), a follow at radius 0, and a walk-to action to the mob within
  `pvm_catching_distance` measured from the next step; on arrival `AttackNpc`, whose default queues
  `startCombat` as its plugin event, so the fight starts in the attacker's event pass.
- **`startCombat`** (Mob.java:726-822): both paths reset, the sprites (9 for the attacker, 8 for the
  victim; the other way round when an NPC attacks), opponents and combat timers set, the attacker set
  onto the victim's tile (a move within one tile, a teleport beyond), an NPC attacker's interaction
  with its victim, then the `CombatEvent` and "You are under attack!" with its sound.
- **`CombatEvent`**: no mob's event, so it runs in the event phase from the tick after. The attacker
  swings on even rounds and waits three ticks, the defender on odd ones and waits one; two each when
  an NPC attacks a player. A round: the poison test (a poisoned weapon refuses), the NPC's retreat at
  its `Retreats` hits once the target has swung three times, `doMeleeDamage` (accuracy on
  `melee-accuracy`, two draws; damage on `melee-damage`, drawn on a miss too), then the damage: hits
  made, the side-effect and combat scripts' tests, paralyze monster stopping an NPC's swing, the hits
  taken and the damage update (2), the NPC's damager map (`HashMap<UUID(0, usernameHash)>`), the combat
  sounds, then the death test. The reference's hit-debug line goes to an embedded player whose cache
  holds `hit_debug` (reference CombatEvent.java:308-360), with the game tick.
- **The retreat** (`WalkRequest`): refused before the opponent's third swing; then both sides'
  states and timers as upstream sets them, the combat reset, `EscapeNpc`, and the walk.
- **NPC behaviour** (`NpcBehavior`): the aggro scan once the NPC's combat timer allows (players in its
  view in region order, within the aggro radius, `canAggro`: in its box plus four, out of combat,
  past their combat timeout, under twice its level plus one or both in the wilderness; the login
  test always passes, as upstream compares seconds with ms); the chase (a path to the target, the
  fight when the next step is within one tile); an UndeadOne or a Rowdy Guard hunts from 4 tiles a player who has
  just become one it may hunt that near, its hunt holding no walk off, and the guard catches over two turns (U231);
  the return to roaming; the retreat to a random tile
  of its box on `npc-retreat`. An NPC a player is talking to or attacking skips its behaviour; one talked to
  on the talker's own tile steps off it (`moveToAdjacentTile`, with `Npc.canWalk`'s own blocking test).
- **The view**: a mob in combat is removed and sent anew every tick (GameStateUpdater.java:218-223,
  :398-400), and a teleported one in combat is still added.
- **The gnome baller's tackle** (NpcBehavior.java:283-377): once the check puts a gnome in its tackle
  state, a target gone, busy, fighting or out of its box and four sends it roaming, which forgets the
  target, so the tackle then throws on it and the NPC's turn is logged as an error, as upstream's is.
  Otherwise, unless another gnome holds the ball or the player shoots at goal: "the gnome trys to tackle
  you", then on (`gnome-tackle`, the gnome) either a push-away ("grrrrr" yelled, agility experience of
  7, 10, 15 or 20 on the same stream) or the ball taken (`gnomeball_npc`), the player knocked down for a
  twentieth of its hits rounded up, saying "ouch", and "yeah" yelled. Each yell is an "NPC Yell" event
  (`Functions.npcYell`). Then the tackle's retreat: the fight reset and a walk to a random tile of the box
  on `npc-retreat`.

- **PvP** (171, `AttackHandler` for a player): the reattack immunity (`pvp_reattack_timer` ticks after
  a retreat), the both-moving distance test (`max_pvp_melee_attack_distance`, one more when pidless
  catching puts the attacker later in PID order, against the distance truncated to whole tiles as
  `getDistancePythagoras` returns it, Point.java:408-410), a follow at radius 0, the walk-to at
  `pvp_catching_distance`, then `checkAttack` (both in the wilderness, within its level of each other)
  and `Default.onAttackPlayer`. `startCombat` skulls the attacker. The rounds go 2/2 when the attacker
  comes first in PID order, else 3/1 (CombatEvent.java:47-73). A retreat from a player tells the one
  left behind and makes both immune. Pidless catching (phase 5) runs a PvP walk-to that now reaches.
- **The combat start scripts** run in their `HashMap<String>` order of class names: Silverlight,
  Salarin, DragonFireBreath, SkeletonMage, the shadow spider's drain, Bandit, Elvarg's drain, Rowdy, the
  KBD's drain, MonkZamorak, each on (`combat-script:<name>`, attacker). Built: the breath (an NPC called
  a dragon that opens on the player, or Elvarg and the KBD whoever opens; the gear's reductions, a baby
  blue's share of the player's hits, its draws only with the shield) and the three prayer drains. A script
  that throws (the breath's draw when the gear takes its max hit to 0 or below) is logged and ends the loop,
  and the fight starts without the scripts after it (CombatScriptLoader.java:65-75). The side effects go
  PlayerPoisonScript, then NpcPoisonPlayerScript.
- **Prayers** (60, 254): the level and points tests, the exclusive sets, all fourteen sent; paralyze
  monster stops an NPC's swing on a player after its hit is counted.
- **An NPC's death** (`Npc.killedBy`, `NpcDeath`): the `KillNpc` trigger (the default's plugin event, or
  content), the NPCs a plugin removes itself, `can_range_again`, the last NPC killed; the experience
  split over the melee damagers in `HashMap<UUID(0, usernameHash)>` order (combat level from the NPC's
  maximum stats, hits counting half; each online damager its share by style, with fatigue and the
  experience rate; the loot to the most damage, a tie to the first in that order); "victory", the kill
  count and the kill cache (`npc_kill_logging`, the kill-count line), SEND_NPC_KILLS; then the drops on
  (`npc-drop`, the NPC): the KBD's custom rare table on custom-sprites worlds, bones (the occult crown
  on the killer's stream), the table's weight-0 items, then `rollItem` with its fall-through (an item
  skipped passes the hit to the next entry), bad-luck mitigation's raised threshold, the ring of
  wealth's second roll, the tables of only tables; a non-noted item drops one ground item per unit (the
  herbalist crown per herb). Each drop is a ground item of the loot owner's, visible to others after 64
  s of game time and gone after 200 ticks. A loot owner who left gets them as an offline player.
  `Npc.remove` ends the combat on the next event pass and puts the NPC out of its region until the
  "Respawn NPC" event (the respawn time × the multiplier, scaled) puts it back at its start, a teleport
  facing north, combat timer four ticks back, stats full, its heal cycle resynced.

- **A player's death** (`Death`, `Player.killedBy`, Player.java:2194-2328), from melee, a projectile or
  `Mob.damage` (the breath, poison, the desert): the death sound, the bank hidden (203) and SEND_DEATH
  (83); `last_death` and the attackers forgotten; to a player killer "You have defeated …!" and victory,
  and in the wilderness the kill feed (118, `want_kill_feed`, the weapon's id, 16, -1 or -2) and the PK
  counts; bones on the tile, the killer's or no one's. A player without elevated privileges then loses
  what `Inventory.dropOnDeath` does not keep: the worn items on a tab world and the inventory, by default
  price high to low (a stack or a note at -1), each price by id then amount; three kept unless skulled or
  an ultimate iron man, a fourth with Protect Items, each count stopped by an item whose definition stacks
  (a note of one that does not can be kept); each lost item taken as `CarriedItems.remove` takes it (the
  last inventory slot while the inventory holds enough, else the worn one) and laid down for a thousand
  ticks: an untradable one to its owner; after a death to an NPC or nothing to the world, marked
  `killedByMob`; after a PvP death to the killer (the dead player for an iron man killer), marked
  `playerKill` and `killerHash`, which the killer sees at once. Family Crest's gauntlets come back. Then the
  fight reset, the respawn point as a teleport, world info, equipment stats, inventory, the path reset,
  the cure, every level to its maximum (prayer's points with it) and the stats, the update flags cleared,
  the skull taken off, and "Reset Killed" five ticks on. A death by `Mob.damage` still shows its hit.
  A PvP kill gives the killer the dead player's combat level plus ten by combat style, hits one share.
  On tutorial island a death to Peter Skippin skips the tutorial instead (the fight ended, the hits
  full, `skipTutorial`), and one with no opponent throws as upstream's `mob.isNpc()` does
  (Player.java:2203-2213). A hardcore iron man's death makes it a plain iron man, sent
  (`updateHCIronman`); the live feed's row is the logging database's. In a duel the stake goes to the
  winner. A `death_location_x` or `_y` key (which nothing in upstream sets) is where the player respawns,
  read as `Cache.getInt` reads it: a missing one throws inside the event that killed the player.
- **The ring of life** (`checkRingOfLife`, Player.java:3887-3907), after a hit that leaves a tenth of the
  hits or less, out of the wilderness or up to its level 30, not in a duel: both fights and shootings
  ended, the wearer at the respawn point, "Your ring of Life shines brightly", the ring shattered.
- **Invisible and invulnerable players** (the cache's keys, `isInvisibleTo`, `isInvulnerableTo`,
  Player.java:3667-3713): above any NPC and below any lower group id. An NPC does not aggro them, an
  attack on one is refused, the view leaves an invisible one out for lower ranks, and an NPC's step does
  not see an invisible one on a tile (`isMobBlocking`, PathValidation.java:687-690), though the NPC
  step-off's blocking test does (Npc.java:1028-1042).
- **The crown of mimicry** (NpcBehavior.java:225-231): as a chasing NPC reaches a player who wears it,
  whose batch runs, one U[1, 99] on (`crown-mimicry`, wearer) of 30 or under dodges: the target's combat
  timer five ticks ahead, the NPC three tiles off on each axis on `npc-retreat`, the crown's charge counted
  in `mimicrycrown` and the crown shattered at its twentieth.
- **Ranged** (190 or 171 with a bow or a throwing weapon wielded, `AttackHandler`'s ranged branch): the
  projectile radius (4 for short bows and crossbows, else 5), a follow, and a walk-to that re-targets a
  running shooting or starts a new one. `RangeEvent` and `ThrowingEvent` run on the shooter's own ticks:
  `can_range_again`, the reach and clear-shot tests, the ammunition from the quiver or the inventory in
  upstream's order, the ranged cape on `cape-ranged`, accuracy on `ranged-accuracy` and damage on
  `ranged-damage` only on a hit, `ranged-xp`'s rounding, the dragons' breath at the first shot,
  `ammo-drop`'s six in seven onto a stack the shooter can see, the poison procs (`RangeUtils.applyPoison`:
  a player 1 in 8 at power 20 with no antidote test, an NPC under 10 poison 1 in 50 at power 60). `PlayerRangeNpc` and `PlayerRangePlayer` go through the seam.
- **`ProjectileEvent`**: the projectile in the view (update type 3 at an NPC, 4 at a player) the tick it is fired,
  the damage on the caster's next tick of its own, one in flight per caster; between players the skull
  and the warning; the NPC's range or mage damager map; the NPC turns on the caster unless the cast
  says otherwise. The NPC's death gives the ranged damagers four times the melee share less what each
  hit gave, and counts magic damage towards the loot.
- **Magic** (`SpellHandler`, custom client), every opcode. Every cast: the cast timer
  (`milliseconds_between_casts`), no cast on an inventory item behind a trade window, the level and
  members tests, the teleports' `canTeleport` (wilderness past 20, the Fisher King's realm, the Grand
  Tree's ground, the moderators' room, Ardougne and Watchtower learnt), then the failure roll on
  `spell-fail` (twenty seconds of game time locked out after one). Runes go in the order upstream's
  `HashSet` of them iterates, an elemental staff sparing its rune, the magic cape on `cape-magic`.
  - On oneself (137): the teleports (Karamja's rum and a plague sample left behind, `Player.teleport` with
    its bubble), Bones to Bananas, Charge (outside the Mage Arena only with a god spell learnt and none
    half learnt, not on a tile with an object, "Charge Spell Removal" six unscaled minutes on,
    `charge_remaining` in the cache). On the ground (158) the same but the teleports; on a boundary
    (180) upstream's "not yet implemented" line.
  - On an NPC (50) or a player (229): `SpellNpc` or `SpellPlayer`, a clear shot, at a player in a PvP
    zone neither side within its reattack immunity, the walk to four tiles with the shot open, the
    dragons' breath at every cast; then the combat spells (damage U[0, max] on `magic-damage`, the
    chaos gauntlets' bolt), the stat curses (a custom projectile whose landing sets the stat it fixed at
    the cast), Crumble Undead (its damage drawn before the rune check), Iban Blast (Underground Pass, the
    staff and its charges), the god spells (their staff, a hundred casts outside the arena, their object
    for two ticks where no scenery stands, the drain, on a player told so).
  - On an inventory item (4): a note does nothing; `SpellInv`; the five enchantment tiers (crowns and
    rings on tab worlds), Curse and Enfeeble on a talisman with runecraft, low and high alchemy,
    Superheat (iron without its coal, the smithing cape on `cape-smithing`).
  - On scenery (99): `SpellLoc`, then the four orbs. On a ground item (249): a walk to four tiles, then
    Telekinetic Grab's tests, its bubbles and the item.
  Lucien: no spell after Temple of Ikov; without the pendant of Armadyl his refusal as Jagex's server
  paces it, where upstream's `mes` throws off a plugin task and logs the caster out (U175): the talk's
  interaction, his two lines three ticks apart, then the two game messages three and two ticks on, the
  caster busy until the last and staying. Chronozon notes each element's blast (`chronoz_<element>`). A strike
  at Salarin hits 9 to 12, he shouts, and a second hit of U[0, n) drawn at the cast on `magic-damage`
  lands a tick later on the caster's own tick, with no sound and no experience. In the Mage Arena a spell
  at Kolodion or a battle mage does not make it chase and marks `maged_kolodion`, and each god spell cast
  counts towards its hundred. Flames of Zamorak on an NPC only resyncs its stat restoration: an NPC's magic
  is its minimum level over a maximum of 0 (Skills.java:45-47, :330-341).
  Refused: a teleport holding Ana, Death's pumpkin, a cast leaving its item wielded, OpenPK's god spells
  and alchemy.
- **Sleep** (`Sleep`, `Captcha`): `sendEnterSleep` marks the player asleep, then draws the word on
  (`sleepword`, player): an index over the prerendered images when the data root has them, else a line
  of `words.list` over one more than it holds, which runs off the list and throws with chance 1/(n+1),
  leaving the player asleep with no screen, as upstream's does. A generated word is rendered as
  `makeColourfulRSCLCaptcha` renders it: per letter a colour, a font, the baseline and the gap; the
  fonts, in file-name order, sized `25 + nextInt(11)` from draw 0 of (`captcha-font`, i) at the first
  word under each key. The PNG is the JDK's own `ImageIO` writer, headless: on JDK 27 its bytes equal the
  recordings'. `startSleepEvent` (behind `addOrUpdate`, one per player) lowers the screen's fatigue by
  8,400 a tick in a bag, 42,000 in a bed. The answer (45): "-null-" asks for another word; a generated
  word is never checked, a prerendered one whose name gives it is; a right or unchecked answer wakes the
  player with the screen's fatigue, a wrong one counts and brings a new word a second per count later.
  An attack wakes a sleeper, its fatigue kept.
- **Item commands and drops** (`ItemActions`): 90's tests, then `OpInv`. A drop (246) waits for the walk:
  upstream's walking queue tells a path set but walked to its end, reset at the next step (which runs the
  waiting drop), from no path at all (`Player.pathSet`); every `resetPath` runs a waiting drop, and
  `resetAll` forgets it.

Built: the combat scripts MonkZamorak, SkeletonMage and SalarinTheTwistedDrain, as the aggro and the start
script (their NPC's line straight onto its flags, the player weakened). Refused: Silverlight's effect, PK
mode. Built: the occult and herbalist crowns' choice (Npc.java:396-417, :640-656): the `bone_conf`
or `herb_conf` bit of the drop's tier (default 7, every tier) destroys it for the experience (a bone's
prayer experience halved, or thirded with old prayer experience, in both prayers on divided worlds; a
herb's Herblaw), and on custom-sprite worlds a counted charge, cleared at its fifth use. The OSRS
formulas behind `osrs_combat_melee` and `osrs_combat_ranged` (OSRSCombatFormula.java), on the RSC
formula's streams: the hit as `hitChance >= U[0, 1)`, the damage U[0, max hit], drawn on a melee miss
too; an NPC under 5 strength never rolls; in melee no hit is tracked against its source and the
defense cape never rolls; the melee chance's lower branch is one minus the usual, so a weaker attacker
hits more often; the ranged defence is the plain (defense + 9) × 64. The ring of recoil
in melee and against a projectile (CombatEvent.java:191-211, ProjectileEvent.java:77-108), and every
skill cape the engine rolls: attack, strength and defense in melee with the hits tracked per source and
the defense cape's blocked line (CombatFormula.java:154-191), ranged, magic and smithing. The other
capes' rolls sit in plugins. The rings of splendor and avarice on an NPC's drops (Npc.java:597-600,
DropTable.java:241-264).

## The live driver

`Main` boots a world and starts `LiveTicks`, upstream's `Server.run` (Server.java:694-787): polled every 10 ms
on `System.nanoTime`, a tick runs once a tick's length has passed since the last one's anchor, and the
anchor moves on by one. A poll that finds the server behind by whole ticks, after that one's length,
skips them once the tick has run (`monitorTickPerformance`, `advanceTicks`, Server.java:938-963,
:1167-1169): the tick count, and the game time with it, jump past ticks that never run, so tick countdowns
pause while tick counters and game-time timers move on, as audit-randomness-and-time §3 lays out. A tick
is logged late, and counted (`late` in the summary, `fastrsc_ticks_late_total`), when the next one starts more
than a tenth of a tick after it was due, with that slip and how long it ran; upstream logs every tick longer than
its length (:938-963), which a tick a little over, after which the next still starts on time, is not here. A tick that throws is logged and the count advances regardless, as
upstream's catch does (:757-770). The clock only schedules; decisions read the tick count and game time.
`Main`'s world is anchored where it starts, as upstream's is (:574). The worlds one JVM of a deployment runs
(`Worlds`) share its cores, so each is anchored instead at the first instant from its start that is its place
among them, in even fractions of a tick, on from a whole number of ticks on the clock: their ticks start evenly
apart within a tick, wherever their boots happened to finish, and not on top of one another. The first tick
still comes no sooner than a tick's length after the start.

The live driver's timing is not content: no player sees which instant within a tick a world's tick starts, nor a
tick that starts a few milliseconds early or late. So the driver may move it to spread the load of the box's cores
(the user's rule): a world's phase, as the slots above; and, rarely, one tick's start or length, as when it runs long
and the next catches up, or a world steps aside from another's burst. Most ticks run on the anchor's grid, and the
long-run rate is exactly one tick a tick's length: an anchor moved by a whole tick only where upstream's skip moves
it. Decisions read the tick count and the game time, never the clock. `lockstep` picks the driver: a lockstep world refuses `startLiveTicks` and ticks on the host's `tickOnce`.
A live world needs its `store_file`. Checked by `LiveTicksTest` on a fake clock and by a three-second boot
on Uranium's conf (five ticks).

`java -jar fastrsc-server.jar <dataRoot> <conf> [--overrides <file>]... [key=value]...`: the overrides
replace what the confs set, each file in order (a conf read on its own, its lines under the confs'
rules), then each `key=value`. `store_file` and the like need no conf edit. `Settings.read` checks them as
it checks any conf, so the test keys still need `test_capability`.

**A live boot refuses a world under test.** Both live entry points, this `Main` and the deployment's
(`fastrsc.backbone.Main`), read each world's settings as `GameServer.boot` will (`GameServer.confs`) before
any world boots, and exit 2 naming the world when one has `test_capability` on or `not_built=stop`
(`LiveCheck`), or a setting the boot itself refuses. Hosts that drive worlds (`Embedded`,
`EmbeddedDeployment`, the harness and the tests) call `GameServer.boot` and are not checked. Checked by
`LiveCheckTest` and `backbone`'s `MainTest` (the deployment's `Main` in a child JVM, refusing before it
opens its database). How a live deployment is run is `docs/deploy.md`.

**The data root** is upstream's working directory: `connections.conf`, the confs, `plugins.jar` (counted
for `plugin-order`), and the login RSA pair, `client.pem` (public, X.509 PEM) and `server.pem` (private,
PKCS#8 PEM). The custom client's password block is textbook RSA under the pair and the config frame
carries its exponent and modulus, so a client must be built for the pair its world uses. Upstream makes a
512-bit pair in its working directory when either file is missing (Crypto.java:94-119); fastrsc refuses to
boot and names the missing file.

## The live path

A world neither in lockstep nor under the test capability never waits on the store or a hash on its game
thread. `Handoff.queued` runs the store's calls on the store's lanes, bcrypt on `Hashing`'s threads and RSA on
virtual threads, and queues each completion to the world's inbound queue, which the game thread drains between ticks; in
lockstep and test mode `Handoff.waiting` completes each where it was asked, which is exactly what ran before.
The login executor (`Logins`) is upstream's (LoginExecutor.java:57-74), on the game thread:

- **Its passes.** One every 50 ms between ticks (a scheduled thread queues it, LoginExecutor.java:84), and
  one at each tick's start: saves first, then the generic requests (below), then the logins and registrations, each
  batch sorted and shuffled on `login-order`. A request past `max_logins_per_server_per_tick` in the tick is dropped unanswered, the
  count reset after each tick (Server.java:772-773).
- **One request at a time.** The admitted requests go in pass order, each once the one before it has been
  answered, as upstream's one login thread takes them: a registration's throttle and taken-name tests see
  the registrations before it, and a login sees an account registered ahead of it. A login reads the row,
  then runs every test but the password's on the game thread (version, unknown account, world full, already
  online, in upstream's order), then checks the password off it; a success loads the player and holds its
  join for the next tick. Its joins go in the order they were answered, as upstream queues its "Login Player"
  events (LoginRequest.java:144); lockstep keeps the reference's by-name order. The password block's RSA is
  decrypted off the thread before the request joins the queue, as upstream decodes it on the IO thread.
- **A login after a logout.** The logout save's completion takes the player out, so until it lands the
  account is online and a login of it is refused (ACCOUNT_LOGGEDIN), as upstream's is until its login thread
  has saved. A login whose row was read before a save of the same account was asked for starts over, so it
  never takes a row older than the last save.
- **Saves.** A pass takes each save's row from the player on the game thread and hands it to the store; the
  completion clears `saving` and, for a logout, removes the player at the next boundary, where upstream
  removes it from the login thread mid-tick (PlayerSaveRequest.java:60-73). A failed save leaves the player
  as it was, its flags cleared, as upstream's catch does (:51-57); a failed load answers 0, a failed
  registration 5.
- **What differs from upstream live** is only when: a login is answered a pass or a store round trip later
  than the login thread would, a removal lands at a boundary, and a world in which the store is slow answers
  later rather than ticking later.

- **Generic requests** (LoginExecutor.java:49-63): the bank PIN's check and change (`BankPins`, which the world holds as
  `GameWorld.bankPins`), all of a pass's, by arrival (their sort key is "", reference LoginExecutor.java:206-220) and
  shuffled on `login-order`, in the lane ahead of the pass's logins. Each runs as `BankPinVerifyRequest` and
  `BankPinChangeRequest` do (BankPinVerifyRequest.java:43-77, BankPinChangeRequest.java:44-121): its tests and their
  lines on the game thread, the bcrypt check or hash off it live (the new PIN's salt four draws on `bcrypt-salt` under
  the player's hash, as the reference draws it), its messages, the cache's `bank_pin` and the `bankpin` attribute set as
  it completes, then `processed()`. In lockstep it completes at the boundary, as the reference's pass runs there. Each
  first takes the IP's login rate (below), and reads the account's legacy salt, which the check and the hash take (below). Checked by `BankPinLaneTest` (a live world:
  a PIN set, checked wrong and right, a wrong old PIN, a second set refused, changed, removed).
- **The security settings' requests** (SecuritySettingsHandler.java:26-104, `Logins` as `GameWorld.security`), with the
  store's security rows (`CharacterStore.password`, `changePassword`, `setPassword`, `recovery`, `addRecovery`,
  `cancelRecoveryChange`, `addRecoveryAttempt`; `identity_recovery` and `identity_recovery_attempts` in `V2__security`,
  the identity's as its password is):
  - **25 `CHANGE_PASS`**, two lines: the IP's login attempt counted (its answer unread), then a `PasswordChangeRequest` in
    the lane (PasswordChangeRequest.java:69-113): the current password as stored now checked, the new one's length
    (4-20), then hashed with a salt drawn on (`bcrypt-salt`, the player's hash), written, the old one kept as the
    questions' previous password and that one as the earlier, an update that touches nothing without questions.
  - **208 `SET_RECOVERY`**, only after the recovery screen (else a suspicious player's line): five questions and five
    answers `normalize`d to 50, the attempt counted, then a `RecoveryChangeRequest` (RecoveryChangeRequest.java:69-158):
    with questions already set a change only once no pending one younger than fourteen days stands, every field
    filled, the five answers hashed with five salts drawn in order, the questions inserted or the change. Upstream's
    insert of a change where an old one stands fails on its primary key and sends nothing; so here.
  - **196 `CANCEL_RECOVERY_REQUEST`** and **197's recovery screen** read the pending change between ticks (upstream on the
    game thread): a recent one cancelled, or the screen withheld ("You have pending recovery questions to get applied").
  - **Before a login**, an inauthentic client's **4 `FORGOT_PASSWORD`** (past the packet filter; a 1 and the questions,
    each its length plus one and its text with a newline, or 0; then the close; LoginPacketHandler.java:801-856) and
    **8 `RECOVERY_ATTEMPT`**, a `RecoveryAttemptRequest` in the lane sorted by its username (reference
    LoginExecutor.java:224-238; RecoveryAttemptRequest.java:90-174): its IP is the channel's `"/host:port"`, so its
    guess and its login attempt count under a key no login's IP is; the "online" test is `World.getPlayer(pid)`, by server
    index with the account's id (an id past the list throws to the same 0); a point for the old password matching either
    earlier one and one per answer, the attempt kept, and from four a new password of 4 to 20 set (1), else 0.
  - **247's contact details screen** reads the account's details where upstream reads them on the game thread: none, or
    details a day of game time old, send the screen (232); else "You have modified your details within 24 hours".
  - **253 `SET_DETAILS`**, only after that screen (else a suspicious player's line): four lines as read, untrimmed. The
    email cut to 255 and, unless blank, checked against `isValidEmailAddress`'s stricter pattern ("Could not set details,
    invalid email!"); then, with no details yet, the row inserted (the name and country trimmed and cut to 100, the
    postcode to 10, the email trimmed, game seconds, the player's IP; "Your contact details were successfully set!"), or
    each field shorter than two characters taken from the stored row (`updateIfEmpty`) and the row updated ("…successfully
    updated!"). The store's rows: `identity_contact_details` (`V3__contact_details`), the identity's.
  - **The legacy salt** (DataConversions.java:133-163): an account from before bcrypt keeps `players.salt`, and every
    password it checks or hashes is `sha512(salt + md5(password))` first, in lower-case hex: the login, a password change,
    a recovery's old password, answers and new password, the recovery questions' answers, and the bank PIN's check and
    change, each reading the account's login data (`CharacterStore.loginData`: password, salt, ban) as upstream reads
    `getPlayerLoginData`. A stored password outside bcrypt's `$2y$10$` is compared as that salted text. The salt is the
    identity's `password_salt`, which only an import sets.
  - Checked by `SecurityLaneTest` (a live world through its packets: both refusals and a change, questions set, a change
    submitted, refused while pending, cancelled, a second password change keeping the first as the previous; logged out,
    the questions asked for and a recovery that sets a password the next login takes; and in a data root of the test's own,
    the bans and the salt below, an IP mute, the contact details refused before the screen and for a bad email, set,
    refused within the day, then updated with the short fields kept) and `LoginsTest` (the salted text against Python's
    `hashlib`).
- **The packet filter** (`net.PacketFilter`, `RSCPacketFilter` on game time as the reference's lockstep patches read
  `getServer().now()`, RSCPacketFilter.java:344-680): every rate counts the events of its host (a connection's for packets)
  less than a second of game time old, five minutes for password guesses; game time stands still within a tick, so a
  window covers this tick's events and the last tick's at 640 ms. 127.0.0.1 is exempt from the connection limits, the
  guesses, the players per IP and every ban, a host an admin logged in from from every limit but the guesses' own
  exemption of admins.
  - **The two files** (RSCPacketFilter.java:89-343): `ipbans.txt` and `ipmutes.txt` in the data root are read at boot, each
    line a host banned or muted for good; a missing one is made, empty (as the reference's boot makes them in every
    recorded data root). `ipBanHost` and `ipMuteHost`, which content's staff commands call (`::ipban`, `::ipmute`), rewrite
    their file through `ipbans.temp` or `ipmutes.temp` moved over it: a ban for good (-1) of a host not banned, or banned
    with 0, is appended; a lift (0) of a host banned with anything but 0 writes the file again without it; a ban for good of
    a host already banned for a while stays out of the file, as upstream's test has it. Never for 127.0.0.1 or an admin's
    host. `reloadIpBans` and `reloadIpMutes` forget and read again. The file work is on the calling thread, as upstream's.
    That is a world on its own; a deployment's worlds keep the list in the store instead and share every change
    (`PacketFilter.loadShared`, D-ip-sanctions-shared, `docs/backbone.md`).
  - **An IP mute at a login** (the "Login Player" event's last step, LoginRequest.java:150-156): a player whose
    `mute_expires` is 0 and whose current or last IP is muted takes that mute's end (the current IP's first) into
    `mute_expires` and `global_mute`, as `setMuteExpires` stores both.
  - **An account's ban** (LoginRequest.java:254-263), after the players per IP and before the password: `banned` -1 answers
    12 (`ACCOUNT_PERM_DISABLED`), a ban whose end is still a millisecond or more of game time away 11. Admins are not
    exempt. The store reads the identity's `sanctions`: -1 if a ban for good holds in the deployment or this realm, else
    the latest end of one that does. `CharacterStore.ban`, for content's `banPlayer`, sets or lifts one (a staff ban is
    this realm's).
  - **A connection's admission** (channelRegistered, RSCConnectionHandler.java:125-133): counted per host and per second;
    past `max_connections_per_ip` or `max_connections_per_second` it is closed with no session id and its host banned for
    `network_flood_ip_ban_minutes`. Its close takes it off the count.
  - **Packets**: a config request (19) past `max_packets_per_second` on its connection closes it; a player's packet past it
    is dropped, its connection closed and its host banned (RSCConnectionHandler.java:94-115).
  - **Logins** (LoginRequest.java:172-289): first the login rate (`max_logins_per_second`, 7), once per request; then
    `max_password_guesses_per_five_minutes` reached from the IP (7), the IP banned (11), the client version, an unknown
    account (a guess, 3), the world full, already online or pending its join (4), `max_players_per_ip` (6), the account's ban (12, 11), the password
    (a wrong one a guess, 3); an
    admin's right password makes the IP an admin's; a success counts the player against its IP until its logout's
    unregister (World.java:893) and its save (PlayerSaveRequest.java:63). A custom client's registration goes to the
    executor only while the IP's login rate allows, else it is dropped unanswered (LoginPacketHandler.java:739-742); the
    bank PIN requests refuse with their lines past it.
  - Checked by `LoginLimitsTest` (a live world, each rule from a loopback address of its own: ten bad passwords then 7 while
    127.0.0.1 guesses freely, one player per IP then 6, a packet burst closing the connection and the IP then banned (11),
    the twenty-first connection held at once refused with no session id and its IP banned, and three logins in one second
    against a rate of two: 3, 3, 7).
- **A second login of an account** with a login validated and not yet joined, or already joined, is refused with
  `ACCOUNT_LOGGEDIN` (4) at the online test's position (LoginRequest.java:244), nothing loaded or started for it: a
  deliberate deviation (design §2), where upstream answers both and drops the second at its join (World.java:672-673).
  The stores' claims refuse it too, on this world or another (`docs/backbone.md`, Sessions). Checked by
  `DuplicateLoginTest` and `ClaimTest`.

`PreLogin`'s idle passes hand logins over live, as upstream's IO thread does as it reads them.

**Measured** (`LiveLoadTest`, a Uranium world on this box with the full-suite recording running beside it):
150 bcrypt accounts on a store file, each logging in over a socket, heartbeating for 4 to 12 s, logging out
and in again for 60 s, autosaving every 2 s, the game thread's stack sampled every millisecond:

| | Logins | Answered in | Tick mean | p50 | p99 | Max | Game thread in the store, bcrypt or a wait |
|---|---|---|---|---|---|---|---|
| Before (`043b77a`) | 341 | 785 ms | 452 ms | 430 ms | 1,658 ms | 2,292 ms | 46,746 of 71,023 samples |
| Off the thread, saves whole | 284 | 1,204 ms | 4.8 ms | 4.2 ms | 12.2 ms | 14.6 ms | 0 of 71,731 |
| And only what changed, WAL | 469 | 134 ms | 5.7 ms | 4.9 ms | 26.2 ms | 29.9 ms | 0 of 68,310 |
| The round's fat jar, content's registry in | 468 | 143 ms | 6.0 ms | 5.3 ms | 20.1 ms | 24.2 ms | 0 of 67,901 |

The logins answered at all are bounded by the executor's cap of five a tick, which drops the rest
unanswered as upstream does (the clients retry after 4 s); with the saves rewritten whole the store's one
thread was saturated by 75 saves a second and the answers waited behind them. Run it with
`-Pfastrsc.dataRoot=<data root> -Pfastrsc.testHeap=1g` (and `-Pfastrsc.load.accounts`, `.seconds`, `.out`).

**Two worlds of one realm on the deployment** (`DeploymentSmokeTest`, `:backbone:test`, two Uranium worlds in one JVM on
embedded Postgres and its bus, live, on this box): Bob logs into world 2; Alice logs into
world 1, adds Bob and sees him online on world 2 (status 4, "Two"), sends him a private message that world 2 delivers,
then hops, her world 2 logins answered already logged in twelve times over 2.5 s until world 1's final save committed;
on world 2 she sees Bob online here (6); both stay 30 s and log out. Over the 39 s run:

| World | Ticks | Mean | p50 | p99 | Max |
|---|---|---|---|---|---|
| 1 | 61 | 2.4 ms | 1.7 ms | 7.5 ms | 7.5 ms |
| 2 | 61 | 2.8 ms | 2.0 ms | 17.6 ms | 17.6 ms |

Run it with `-Pfastrsc.dataRoot=<data root> -Pfastrsc.testHeap=1g -Pfastrsc.smoke.seconds=30`
(`-Pfastrsc.smoke.out=<file>` keeps the report).

## What is built, and how it is checked

`rrec verify --target server/build/libs/fastrsc-server.jar` on corpus
`e3d94fbab-9988c65ba-shakeout/20261114-020829-194594`:

- **M1, INIT**, on Uranium and Coleslaw: every category and the boot's rows (`pid-shuffle` 1,999,
  `plugin-order` 453), in every file replayed.
- **M2, config requests**: `ColeslawSmokeIT#each_world_serves_its_own_conf[uranium].6` and
  `[coleslaw].114` are clean: the session id, the 314-byte config frame, the server's close.
- **M3, idle ticks**: `SwarmScriptErrorIT#a_swarm_script_that_throws_every_tick_fails_the_wait_with_its_cause[uranium].57`
  (19 ticks, a host `seed`, a config request) and `KingBlackDragonSquadIT#live_soak[uranium].78` are
  clean. Beyond the corpus, 1,100 idle ticks per world against the reference's own per-tick
  `digest()` and `dump()` (reference `6698c15ee`, same settings and boot seed) agree tick for tick,
  the PID reshuffles at 0, 500 and 1,000 included.
- **M4, a login through logout**: `TestResetWornIT#two_items_for_one_slot_fail_the_fixture[uranium].63`
  replays clean, all seven ticks, bytes and digests: the login, all of `sendLogin` for a returning
  custom-client player (server configs, privacy settings, the welcome line, game settings, world info,
  the quest list from `WorldImage.quests()`, tutorial, welcome box, black hole, unlocked skin colours,
  inventory, stats, equipment stats and on tab worlds the equipment, prayers, fatigue, the view
  updates, stop-sleep, NPC kills, combat style, iron man, bank presets and the experience toggle
  where configured, the global friend, the ignore list), phase 8's own view update and the lockstep
  248; `::testreset` with its stats, bank and two items for one slot; the ack a tick later; a walk;
  the logout confirmed, the socket closed and the logout save between ticks; the saved character
  matches. `[coleslaw].166` is clean too, its logouts refused (SEND_CANT_LOGOUT) while the exchange
  cooldown runs, then a rowboat (136 OBJECT_COMMAND) through content.

**The view** (`ViewUpdater`, `GameStateUpdater.java:60-1273` for a custom client): players, appearances,
NPCs, scenery, boundaries, ground items over `RegionManager.getVisibleRegions`, each region's
entities in upstream's order (`Regions`: NPCs and players intrusive in last-move order, scenery and
ground items in registration order). A booted NPC stands as teleported until tick 0's cleanup
(Npc.java:129), so phase 8 of tick 0 removes and re-adds every NPC the login's own update added, as
the recordings show. Damage is (Combat), and so are projectiles (Combat) and chat lines that name a
recipient: an NPC's (104, type 1, with its recipient's index) and a plugin's quest chat (234, type 6,
with the plugin flag past a client's own echo). Players' action bubbles (update type 0) are. NPCs'
bubbles, skulls and wields (types 7, 5, 6 of 104) are written by `updateNpcAppearances`
(GameStateUpdater.java:460-554), but nothing in upstream ever sets them, so there is nothing to build.

**Chat.** `ChatHandler` deciphers the line (`ChatCipher`, `getEncryptedString`), filters it, strips
and cases it, and sets it as the player's chat line for the tick (a second replaces the first). Mutes
(the cache's `mute_expires`, on game time), tutorial island and baby mode mark it muted and skip the
filter. The appearance update (234) carries it before the appearances, as update type 1, or 7 when
muted: to the speaker (unless muted, for a non-elevated speaker), and to each player who sees the
speaker and does not block it (block-chat none, or a friend under non-friends; never an ignored one),
moderators always. `MessageFilter` runs with empty word lists, as the data root has no
`badwords.txt`, `goodwords.txt` or `alertwords.txt`: a format code is taken out and put back where it
was, and an empty line is "Cabbage". A data root with a word list refuses chat.

**Global chat** on a world with the global friend: a private message (218) to `Global$` checks the
sender's mutes, `say_delay` cooldown, total level, tutorial island, baby mode and the rules agreement,
and queues the line; phase 6 sends it as a QUEST line (`formatGlobalQuestMessage`) to the sender and to
every other player who reads global chat and does not block all private messages (block-private 2),
moderators' lines to everyone who reads global chat; a player with the cache's `private_message_global`
reads it as a private message from `Global$<sender>` and its sender is echoed one to `Global$`
(World.java:1089-1104). The line goes to every world of the deployment too (`GlobalChat.add`,
`Backbone.elsewhere`), which queues it at its next tick boundary and shows it in its own phase 6
(`docs/backbone.md`, Global chat and clans across worlds). No corpus file sends one yet.

## Socials

Friends, ignores and private messages as upstream has them within its one world, bug for bug, behind an
interface a deployment-wide backbone can implement (design §8). `Friends` (player) is the game side:
`FriendHandler` (195 add, 167 remove, 132 ignore, 241 unignore, 194 delayed ignore, and 218's private
message once `GlobalChat` has checked the tutorial, the mutes and filtered it), `Social`, the private
message of `processMessageQueue`, and the friend list, friend update and ignore list packets (149, 109)
for the custom client. Its quirks are upstream's: a name ignored twice is listed twice and unignored once;
unignoring forgets nothing of the former name; the delayed ignore's "Delayed ignore" event has no owner and
nothing stops it, so every 150 s for the world's life it unignores the name and sends that player object
the list again; the friend status of a block-private change spares the player at the changer's index, which
is upstream's default 0 for a player still loading; a muted player may still message an online elevated
player; a remove tells the other side in its own list's names. A private message waits in a queue of two
and goes one a tick, to the sender as sent (87) and to the recipient as received (120), the
deployment's message count advanced for each delivered (`Server.incrementPrivateMessagesSent`, which the
custom client is not sent).

`fastrsc.server.social` is the boundary. Everything there is data or a read-only view:

```java
interface Backbone {
    Account account(String username);   // getProperUsernameCapitalization: LOWER(username) = LOWER(?)
    Peer online(long usernameHash);     // World.getPlayer(hash), across the deployment; null when offline
    int nextPrivateMessage();           // Server.incrementPrivateMessagesSent
    void publish(Notice n);             // to every world: its players, in world-list order
    void send(long to, Notice n);       // to the world the player is on; nothing when offline
    record Account(String username, String formerName, int groupId) {}
}
interface Peer { long usernameHash(); String username(); String formerName(); int blockPrivate();
    boolean friendsWith(long h); boolean ignoring(long h); boolean isMod(); boolean hasElevatedPrivileges();
    int icon(); int index(); }
sealed interface Notice {   // applied by the receiving world's Notice.Receiver (everyone, one)
    LoggedIn(hash)                                   // World.registerPlayer's alertOfLogin
    LoggedOut(hash, username, formerName)            // PlayerSaveRequest.updateFriendsLists, once out of the list
    PrivateBlockChanged(hash, username, formerName, index)   // setPrivacySetting(block private)
    FriendUpdate(about, name, formerName)            // sendFriendUpdate; null names: the receiver's own list's
    PrivateMessage(from, fromName, fromIcon, message)        // sendPrivateMessageReceived
}
```

- **What a backbone must answer at once.** `account` and `online` are read while the world ticks, as
  upstream reads its database and its world list in the same tick (FriendHandler.java:40, :65;
  GameStateUpdater.java:1333, :1354). A cross-world backbone serves them from an in-memory view: the
  accounts (`LocalBackbone` loads them from the store at boot and follows every creation and save, so a
  group reads as last saved), and every online player's `Peer` as presence replicates it (privacy,
  friends, ignores, rank, icon).
- **What it delivers.** `publish` and `send` carry a `Notice`, which is all data. `LocalBackbone` hands it
  to its world's `Friends` at once, upstream's timing. Across worlds it goes into the outbox and applies at
  the receiving world's next tick boundary (design §8); the receiving world works out a friend's status from
  its own view of the `Peer`, as upstream's `sendFriendUpdate` does from the recipient's side.
- **The rule upstream breaks across worlds.** A friend's online status is 6 (online, same world) whenever
  it shows, and its world name is the viewer's `server_name` (ActionSender.java:620-632, the TODO there). A
  backbone that spans worlds has to decide the world number and name a friend elsewhere shows; nothing
  here does.
- **What stays per world.** The global-message queue (each world queues another's lines at its boundary), the
  delayed ignore's event, the private message queue of each sender, and a clan invitation with its time-out
  (on the invited's world).
- **Clans** (`Clans`, over a `ClanBook`): 199's option 11 (InterfaceOptionHandler.java:356-504), `Clan`'s adds,
  removals, ranks, chat and lists, `ClanInvite`, `ClanManager`'s attach at `registerPlayer` and unattach after
  the logout's save, and the clan tag in the appearance (GameStateUpdater.java:1010-1016). A world on its own keeps
  them in memory (`LocalClanBook`); a deployment's worlds share one set across every realm (`SharedClans`,
  `docs/backbone.md`). Content's clan commands are to call `Clans`' methods; content-api's facades are stubs.
  Checked by `ClansTest` (a live world over sockets).

Unverified by corpus: no recording adds a friend or sends a private message. Checked by `FriendsTest`
(the delivery and status decisions, the backbone, the cipher both ways against a recorded line).

## The short files

The 30 shortest files of corpus `e3d94fbab-9988c65ba-shakeout/20261114-020829-194594`, by tick count,
under `rrec verify` with SAVED compared. Twenty-three are clean. Every other one replays clean up to
the first input whose plugin is content, named below: the packet at its first diverging tick, or the
facade method content has not built. By cause: item commands 90 (4 files), a furnace (115), a cracker
(113) and a shop.

| Ticks | File | State |
|---|---|---|
| 0 | `ColeslawSmokeIT#each_world_serves_its_own_conf[coleslaw].114` | clean |
| 0 | `ColeslawSmokeIT#each_world_serves_its_own_conf[uranium].6` | clean |
| 0 | `KingBlackDragonSquadIT#live_soak[uranium].78` | clean |
| 7 | `TestResetWornIT#two_items_for_one_slot_fail_the_fixture[uranium].63` | clean |
| 8 | `TestResetWornIT#a_fixture_puts_gear_on_and_the_next_reset_takes_it_off[uranium].60` | clean |
| 9 | `ColeslawSmokeIT#fixture_bank_and_equipment_tab_work_on_coleslaw[coleslaw].110` | clean |
| 9 | `GuildBankChestsIT#a_bot_in_falador_west_banks_there_with_quick_bank[coleslaw].136` | clean |
| 9 | `TestResetWornIT#a_fixture_puts_gear_on_and_the_next_reset_takes_it_off[coleslaw].163` | clean |
| 9 | `TestResetWornIT#gear_the_player_could_not_wear_fails_the_fixture[coleslaw].168` | clean |
| 9 | `WornGearIT#a_bow_fires_its_arrows[uranium].27` | clean |
| 10 | `PlayerChatIT#listener_overhears_speakers_chat_and_speaker_does_not[uranium].29` | clean |
| 10 | `QuickBankIT#quick_bank_is_refused_while_the_progress_bar_setting_is_on[coleslaw].142` | clean |
| 10 | `SleepIT#use_sleeping_bag_triggers_full_sleep_cycle[uranium].53` | clean |
| 10 | `UseItemIT#useItem_eats_bread_and_wields_iron_2h[uranium].68` | tick 4: 90 ITEM_COMMAND (eat) |
| 10 | `WornGearIT#takes_off_what_the_kit_does_not_wear[uranium].33` | clean |
| 11 | `ColeslawBankTradeIT#a_shop_opens_by_right_click_trade_on_coleslaw[coleslaw].101` | tick 5: refused in content (`Player.getTotalLevel` not built), the trade's shop |
| 11 | `ColeslawShantayJailRecoveryIT#unjailedPlayerStillWalksThroughTheDoor[coleslaw].148` | clean |
| 11 | `GracefulShutdownIT#not_ready_script_winds_down_before_logout[uranium].14` | clean |
| 11 | `GuildBankChestsIT#a_bot_in_the_crafting_guild_banks_at_its_chest[coleslaw].160` | clean |
| 11 | `ShantayJailRecoveryIT#unjailedPlayerStillWalksThroughTheDoor[uranium].56` | clean |
| 11 | `WornGearIT#rubs_a_worn_amulet[uranium].25` | tick 5: 90 ITEM_COMMAND (rub the amulet), after the equip |
| 13 | `ColeslawBankTradeIT#a_manifest_banks_all_worn_gear_and_withdraws_cargo_in_one_tick[coleslaw].103` | clean |
| 13 | `SharkBotEatsCakeIT#it_eats_the_most_eaten_cake_stage_first[uranium].44` | tick 4: 90 ITEM_COMMAND (eat), after 29 COMBAT_STYLE_CHANGED |
| 13 | `TestResetWornIT#two_items_for_one_slot_fail_the_fixture[coleslaw].166` | clean |
| 14 | `DestroyedSceneryLiveViewIT#a_destroyed_gate_stops_blocking_the_walker[uranium].15` | clean |
| 14 | `FaladorSmeltIT#smelts_mithril_bar_at_the_falador_furnace[uranium].12` | tick 4: 115 USE_ITEM_ON_SCENERY (furnace) |
| 14 | `WornGearIT#rubs_a_worn_amulet[coleslaw].171` | tick 5: 90 ITEM_COMMAND (rub the amulet), after the equip |
| 15 | `BankUncertIT#a_bank_stop_banks_its_certificates_as_potions_and_withdraws_from_them[coleslaw].85` | clean |
| 15 | `ColeslawNotedPullIT#three_hundred_ore_arrive_as_notes_in_one_window_and_bank_as_ore[coleslaw].100` | clean |
| 15 | `UseOnPlayerIT#christmas_cracker_keeps_both_rewards_in_the_pair[uranium].74` | tick 8: 113 PLAYER_USE_ITEM (cracker) |

**Past the 30**, 67 more are clean, among them the longest,
`QuestItemSourcesIT#a_lit_candle_off_the_ground[coleslaw].203` (2,475 ticks), two quest item runs
through content's quests (`…a_skavid_map_from_the_city_guard[coleslaw].205`, 483, and
`…a_shiny_key_past_the_fear_room_in_lucians_pendant[coleslaw].209`, 482), and a thieving cape bought and
worn (`CombatTrainerThievingCapeIT` .111 and .125, 272 and 228).

**The whole corpus** on main after this round (a deployment's lockstep recording and replay, `be179dd`, `a45fc6b`,
`6ae8886`; the packet filter and the security settings' requests, `cfcdb96`, `e8b999c`; one sweep per corpus after each
group, SAVED compared on every file, each group's jar 210/210 and 226/226), as after the rounds before it:

| Corpus | Files | Clean | Diverged | Refused |
|---|---|---|---|---|
| `e3d94fbab-9988c65ba-shakeout/20261114-020829-194594` | 210 | 210 | 0 | 0 |
| `ce5a5ce4c-78edf7901-exit.zst` (the short run and both sweep runs) | 226 | 226 | 0 | 0 |

Before the merge, main alone stood at 202 of 210 in each short corpus, every refusal content's facade
(the auction house's open, the holiday drops, the cannon, the amulet rub), with the sweep leases stopping
at facade stubs too.

**`want_custom_walking_speed`**, corpus `c53fed371-custom-walk`. No IT records with the flag (the bot's
harness boots with fixed settings), so six Coleslaw sessions of the exit corpus were driven open loop into
the reference's `custom-walk` jar (`c53fed371`, `jars/c53fed371.jar`) booted with the flag on, and the
reference recorded each run itself (`EmbeddedServer.recordTo`): the client's bytes go in at their recorded
ticks and the server's are read and dropped, so the bot does not react to what the flag changes, but the
sessions still log in, walk, talk, pickpocket and fight.

| Session (`[coleslaw]`) | Ticks | Players | Reference, twice | fastrsc |
|---|---|---|---|---|
| `ColeslawSmokeIT#logs_in_on_coleslaw_sees_its_rules_and_walks` | 30 | 1 | clean, clean | clean |
| `AuburyCrowdColeslawIT#twenty_players_enter_the_mine_without_queueing_for_a_conversation` | 128 | 20 | clean, clean | clean |
| `BatchingIT#pickpocket_restarts_the_batch_every_attempt` | 48 | 1 | clean, clean | clean |
| `CombatOdysseyIT#walks_the_intro_to_a_task_and_hands_a_finished_one_back` | 701 | 1 | clean, clean | clean |
| `NecromancerKillIT#a_camp_fights_off_the_summoned_zombies_and_kills_the_necromancer` | 446 | 1 | clean, clean | clean |
| `KingBlackDragonSquadIT#an_odyssey_bot_on_the_dragon_fights_as_one_of_the_squad` | 372 | 3 | clean, clean | clean |

SAVED is compared on every file, and no recording has an ASYNC record. Every tick of all six matched at
once; the saved characters did not until the logout kept the player's path: upstream's `logout` clears it
only through a follow's reset (`resetAllExceptTradeOrDuel`, Mob.java:661), so the polls before the logout
save still step a player who logged out walking, where fastrsc had reset the path. Two of the sessions recorded the
same way by the reference's `main` jar with the flag on diverge against that same jar at tick 0: the NPCs'
positions and the `npc-roam` counters differ (137 and 257 streams), as the number of polls before the first
tick differed between the recording and the replay.

## Next

1. **Content on the engine's seams** (the content port): the auction house's open, the facade stubs the sweeps
   stop at (`DataConversions.getRandom`, `Functions.mez`, `Npc.getBehavior`, `Player.setCurePoisonProtection`,
   `Player.isCannonEventActive`, `GameTickEvent()` for the holiday drops, `Player.updateWornItems` and the
   equipment tab's slots for the amulet rub), and these hooks for what the engine added last round. Content's
   `Entity` attributes are the engine mob's `attributes` map, so what the engine sets there content reads as is.
   - **Iron man** (199 option 7, `Packets.ironManMode`): off tutorial island the engine sets `ironman_delete`
     (true) and `ironman_mode_new` (the mode, an Integer), or `ironman_pin` (true), then queues the free Iron
     Man's "Init Talk Script" world event, which sets the talk interaction and hands `TalkNpc` to the registry,
     so content's `IronMan` (authentic/npcs/tutorial) runs as upstream's does. Its stubs: `Player.setIronMan(i)`
     is `engine.ironMan = i` and `setIronManRestriction(i)` is `engine.ironManRestriction = i` (both saved, in
     `character_ironman`, on a world with `spawn_iron_man_npcs`); `ActionSender.sendIronManMode` is
     `send(new Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction))` (ActionSender.java:2473-2480),
     `sendIronManInterface` is `Outbound.IronMan(2, 1, 0, 0)` (:2482-2487), `sendHideIronManInterface`
     `(2, 2, 0, 0)` (:2489-2494).
   - **Bank PIN** (199 option 8): the engine puts the four characters entered, or `cancel`, in
     `bank_pin_entered` (InterfaceOptionHandler.java:247-257), and every `resetAll` family reset now puts
     `cancel` there (Player.java:2620), so `Functions.showbankpin` (Functions.java:738-751) can set it to "" and
     wait on it a tick at a time. Its screen is opcode 135 with one byte, 1 open and 0 closed
     (`SEND_BANK_PIN_INTERFACE`, PayloadCustomGenerator.java:78, :621-624): `Outbound.Built(135, new byte[]
     {1})`. The requests after it are built (The live path, generic requests): `new BankPinVerifyRequest(server,
     player, pin)` added to the executor is `world.bankPins.verifyBankPin(p, pin)`, and `new BankPinChangeRequest(
     server, player, oldPin, newPin)` is `world.bankPins.changeBankPin(p, oldPin, newPin)`; each returns a
     `GenericRequest` whose `processed()` is `isProcessed()`, so `validatebankpin`, `setbankpin`, `changebankpin`
     and `removebankpin` (Functions.java:868-985) wait `while (!r.processed()) delay(script)`. The `bankpin`
     attribute is `p.attributes.get("bankpin")` (a Boolean), the PIN's hash the cache's `bank_pin`. Upstream's
     `== "cancel"` tests in `BankPinChangeRequest` never hold, as `showbankpin` returns null for a cancel.
   - **An NPC's experience:** `Npc.xp`, per skill the experience of its minimum level (Skills.java:45-47), backs
     `Npc.getSkills()`'s `getExperience` and `setExperience` (the facade's NPC `Skills` has no `exps` yet);
     `ViewUpdater.combatLevel(world, npc.maxLevel)` is `Npc.getCombatLevel()`.
   - **A party member's HP update:** `UpdateFlags.setHpUpdate(new HpUpdate(player, 0))` (Eating.java:227) is
     `p.hpUpdate = p.index`, as the engine's stat restoration sets it; the engine writes it as update type 9 of
     234 and resets it at cleanup. `player.getParty()` is `p.party`, and `Party.sendParty()` is
     `Parties.update(world, p)`. The facade's `HpUpdate` and `setHpUpdate` still throw "parties are not built".
   - **Socials:** `Friends.addGlobalFriend(p, green)` (now public) backs `Social.addGlobalFriend`, and
     `becameEligibleForGlobalChat(p)` the level-up notice; `Player.privateMessages`, `friends`,
     `friendFormerNames`, `ignores`, `ignoreFormerHashes` and `formerName` back `getSocial()`;
     `Player.openPkPoints` backs `getOpenPkPoints` (still a stub).
   - The facade's `getDeaths` comment is stale: `pkDeaths` has been saved and loaded since `74398fd`.
2. **The security settings' rest:** the authentic clients' FORGOT_PASSWORD and RECOVERY_ATTEMPT (their RSA blocks and
   the session id echoed in each, LoginPacketHandler.java:746-800, :857-951), with their encoders. Content's facade for
   the staff commands: `getPacketFilter()` is the world's `PacketFilter` (`ipBanHost`, `ipMuteHost`, `isHostIpBanned`,
   `isHostIpMuted`, `getIpMutes()` as `ipMutes()`, `reloadIpBans`, `reloadIpMutes`; `Server.now()` for their ends), and
   `getDatabase().banPlayer(name, by, minutes)` is `CharacterStore.ban(name, -1 | 0 | now + minutes × 60,000)` with
   upstream's reply lines (MySqlGameDatabase.java:225-251). A login by a former name is built (fixes4,
   `Logins.process`): a name an inappropriate or released change took leads to its account
   (`queryFormerNameInvoluntaryChange`, LoginRequest.java:176-185), and a wrong password is tried against the account
   whose name was released to this one (`$`-prefixed former names, :186-199), each with its explanation at the join
   (ActionSender.java:2171-2182). Renames themselves (`UsernameChange`) wait.
3. **The deployment** (`docs/backbone.md`): the engine boots on the backbone (`WorldHost`, `DeploymentHost`,
   `fastrsc.backbone.Main`), and a deployment's worlds record and replay in lockstep (record/replay §10.11,
   `rrec verify-deployment`). Global chat and clans span the deployment; what remains is listed there (staff groups and
   auction rows on import).
4. **Engine gaps that refuse:** PK mode, OpenPK's points option, a hide-status privacy setting.
5. **The authentic clients:** every family but 38 is built (The 235 client, The 196 to 203 clients, The 69 to 177
   clients, below); 38 is surveyed under The other authentic revisions.
6. **`want_custom_walking_speed`:** the reference branch `custom-walk` (`c53fed371`) is unmerged. Recordings
   of the bot with the flag on want the bot's harness to take an override (its `EmbeddedServers.SETTINGS`
   are fixed); this round's are the reference's own recordings of existing sessions' inputs driven open
   loop (corpus `c53fed371-custom-walk`, under What is built).
7. **Live gaps:** a failed logout save leaves its player in the world, as upstream's does (one refused with
   `SessionLost` lets it go, `docs/backbone.md`).
8. **Performance** (`docs/performance.md`): its Next.

## The 235 client

A client of 233 to 235 (`Player.rev235()`, Player.java:4004-4006) is served as upstream serves it, from the login
on: `fastrsc.server.protocol.rev235` holds the protocol, and the engine takes upstream's 235 side of every branch on
the client kind.

- **The connection.** `FrameDecoder` is `RSCProtocolDecoder` with its three states: not known (a frame read whole in
  the authentic framing, or the custom sniff, RSCProtocolDecoder.java:38-146; a first frame the sniff cannot place,
  a login with fewer than 38 bytes after its opcode, a registration with 80 or more, a RELOGIN, leaves it not known),
  custom, and 235 from the join (:147-238): the one- or two-byte length, the payload's last byte before the opcode
  below 160, the opcode off the inbound `Isaac` (`ISAACCipher`), a one-byte-length frame retried up to 256 times
  until `Validity` (`isPossiblyValid` for 235 or 175) passes. `Frame.length` is `Packet.getLength`, which counts
  the opcode's byte for a one-byte length.
- **The login** (`Logins.submitAuthentic`, LoginPacketHandler.java:84-233): a connection not marked custom takes it.
  `LoginBlock` reads the version, the RSA block (check byte, the four ISAAC keys, the password, six nonces) and the
  XTEA block (six more, the username); the nonces go into the store's `logins` table under its unique index, a reuse
  refused as INVALID_CREDENTIALS (LoginRequest.java:270-273). A read that throws closes the connection. Versions
  177 and below, and the others past 204 but 233 to 235 (which upstream would serve the custom payloads on the
  authentic framing), are logged as not built and left unanswered. The join installs both ciphers
  (`Connection.authentic`, `Outbox.authentic`) and sends no config frame.
- **Inbound** (`Parser`, Payload235Parser.java:308-731): each packet becomes the custom payload `PayloadCustomParser`
  reads into the same struct (the opcodes are the custom client's), the 235 client's missing fields at the struct's
  defaults, or, where no custom payload gives the struct (commands, socials, the sleep word, the RSA security
  blocks), its fields. An opcode outside the map, or a payload too short, throws as the parser does.
- **Outbound** (`Generator`, Payload235Generator.java:106-689): each `Outbound` record as the 235 generator writes
  it, nothing for an opcode outside its map (the custom client's own packets), `Outbox` framing and encoding the
  opcode at the take. The callers build what `ActionSender` builds for a 235 client: the full quest list on a
  completion, `SEND_EXPERIENCE` for a stat, a menu past five options as messages, `Item.getSafeItemId` (a note as the
  desert pass, an id past 1289 as bronze arrows or an iron mace), privacy settings as 0 or 1, game settings without
  the custom options, sleep words as the `asleep` RLE.
- **The view** (`ViewUpdater`): 5-bit offsets and the 15-tile range, NPC indices modulo 5000, enciphered chat, no
  projectiles, the 235 appearance layout, the appearance keepalive (213) while the screen is open, scenery within
  four grid squares without directions, no boundary removals, ground items without the noted byte.
- **The engine's branches** (each cites its upstream line): bank withdraw adds to the inventory before the bank
  (Bank.java:509-527) and a noted placeholder deposit's message (:541-543); drops and item commands from the
  equipment slot only for a custom client (ItemDropHandler.java, ItemActionHandler.java:45); a boundary cast never
  checked (SpellHandler.java:369-380); an item on a boundary from the equipment slot refused
  (ItemUseOnObject.java:113-124); trades and duels shown safe ids and the noted-item messages; the shop's ids.

**Jagex's differences** (`docs/authentic-replays.md` §5.2, catalogue §8) are upstream's bytes, each at one place:
P1 scenery unloads by id 60000 and no boundary removal (`ViewUpdater`, scenery and boundaries); P2 one bubble a
packet, P6 a colour code left in the text, P7 seconds converted (`Generator`); P3 and P4 the player update grouped by
type with the viewer's appearance id, P5 NPC chat before damage (`ViewUpdater`); P8 0 or 6 with this world's name
(`Friends.sendFriendUpdate`).

**How it is checked.** `:server:differentialTest -Pserver.referenceJar=<jar>` loads the reference jar in a class loader
of its own: every opcode 0 to 255 through `Payload235Parser` and `Parser` (then `PayloadCustomParser`) under the
eight combinations of the flags the custom parser reads, about 160,000 payloads; every outbound record over its
edge values, about 3,100, framed and encoded against `Payload235Generator` and `RSCProtocolEncoder` on an embedded
channel, one by one and as one tick; `RSCProtocolDecoder` against `FrameDecoder` on the same chunks, from a
connection not known through a join; ISAAC, XTEA and RSA against `ISAACCipher` and `Crypto`. The same test task reads
`-Pserver.replays` recordings of Jagex's servers (`replays.root`) and puts every client packet through both parsers,
reporting counts only. The 235 corpus (`b62470c93-rev235`, recorded by the reference) replays clean.

**Not built:** the authentic registration, forgotten password and recovery attempt before a login; a prerendered
sleep word; the welcome screen's days since the recovery questions were set (always none); PK mode's settings.

## The 196 to 203 clients

Upstream's six families from 196 to 203 (196; 197 and 198; 199; 200 and 201; 202; 203) share `Payload203Parser`'s
reads and `Payload203Generator`'s writes, each under its own opcode maps, with `Payload201Parser`'s bank reads for 196
to 201 and `Payload202Generator`'s friend packets for 196 to 202. `fastrsc.server.protocol.rev203` holds them:
`Revision` (the six maps and what tells the families apart), `Parser`, `Generator`, `ViewGenerator`, `LoginBlock`;
`ChatCompression` is `StringUtil`'s chat code.

- **The connection.** As 235's from the join, each family's `isPossiblyValid` the retry check
  (RSCProtocolDecoder.java:189-204). Before the login the client asks for a long session id: opcode 32 of one byte,
  the username hash's bits 16 to 20 (RSCConnectionHandler.java:76-93), and is sent 8 bytes (RSCSessionIdSender.java:30-35)
  when `PreLogin` decides the id.
- **The login** (`rev203.LoginBlock`, LoginPacketHandler.java:234-315): the reconnect byte, a 0 and the version, a short
  skipped, one RSA block: a check byte, the four ISAAC keys, a uid, the username and the password to newlines. No
  nonces and no session id checked. The code is `translateNewToOld`'s (success 0, a reconnect 1, the codes these
  clients know as they are, any other 100), the connection closed past 1 but for 25, the player loaded on 0, 1 or a
  code with 0x40 (LoginRequest.java:133-135, :293-296). Only opcode 19 reconnects: the player is answered 1 and not
  counted on the host (LoginRequest.java:286-290).
- **Inbound** (`rev203.Parser`): nothing throws, an unmapped opcode or a short payload parses to null
  (Payload203Parser.java:54, :476-483). Names are username hashes, chat and private messages `ChatCompression`'s code,
  commands and sleep words newline strings, a report's reason with its 32 bit set, a shop packet one item, and the client's
  known players (`KNOWN_PLAYERS`) kept on the player for the added-player bit.
- **Outbound** (`rev203.Generator`): non-terminated strings, amounts as `writeUnsignedByteInt`, the server message's
  text alone with `@que@` before a quest line, the trade request as an INVENTORY line, the friend list in one packet
  with 99 or 255 for this world (203 adds 9 to another's), the global friend's lines from `Global$` and the sender,
  hashes for trade and duel partners, ignores and private messages, a shop's stock as a byte off its base, and no
  stock sensitivity. The tick end (248) follows a bundle holding a wire 79, as the reference counts it
  (reference Player.java:2591-2612): every tick for 203, the login's for 196, an equipment change's for 198, a wrong
  sleep word's for 199, never for 201 and 202.
- **The view** (`rev203.ViewGenerator`): 235's, but an added player's known-player bit (GameStateUpdater.java:441-443),
  each appearance named by its player's hash, chat compressed after its length with no icon, and no appearance
  keepalive.

**How it is checked.** The differential tests run each family against the reference's `Payload<version>Parser` and
`Payload<version>Generator`: every opcode 0 to 255 with each op's shapes and `isPossiblyValid` for every length; every
outbound record of `GeneratorCases` as `ActionSender` fills it for that version; the mob, handler and clear packets;
`RSCProtocolDecoder` from the session request through a join; `ChatCompression` against `StringUtil`. Each family's
corpus (`b62470c93-rev196` to `-rev203`, 49 files each, recorded by the reference) replays clean.

## The 69 to 177 clients

Upstream's 115, 140 and 177 families share nearly the same reads and writes under nearly the same maps
(`fastrsc.server.protocol.rev177`: `Revision`, `Parser`, `Generator`, `LoginBlock`, `Chat115`); 69's are its own
(`protocol.rev69`). The view is 203's generator under a `Layout` per family.

- **The connection.** 115 to 177 frame as 203 does with the opcodes in the clear (RSCProtocolDecoder.java:239-306,
  RSCProtocolEncoderMain.java:101-140), and are sent 4 bytes of session id unasked; 69 frames by a u16 length counting
  the opcode and payload both ways (RSCProtocolDecoder.java:307-324, RSCProtocolEncoderMain.java:141-151), its login
  the custom sniff leaves to the authentic path (a login under 38 bytes, RSCProtocolDecoder.java:115-131), and wants
  no session id: one sent first would be its stream's first bytes.
- **The login.** 93 to 177 (`rev177.LoginBlock`, LoginPacketHandler.java:316-402): the version as a short, past 135 a
  refer id, the name's hash, three RSA blocks of seven characters each held to the session id, `00` before the code;
  a bad block is 100 and a close. Below 93 (`rev69.LoginBlock`, :403-465): the name's hash, 20 bytes of password and
  the protocol short through `getVersion`, `00 00` before the code from the table below 93. Both close on any code
  but 0 and 1.
- **Inbound.** Neither family catches: an unmapped opcode or a short payload throws, and the rest of the player's tick
  goes. 115 decodes chat in its word code by the data root's `wordsJag.txt` and censors it by `badwordsJag.txt`
  (`JagWords`); 115 and 140 read a class after the appearance. 69 reads chat as text with `/` and `::` lines as
  commands, a spell by its book and index (`Inbound.Spell.RETRO`), a shop's price, the trade acceptance's flag, the
  appearance's PK mode and the privacy settings' hidden status.
- **Outbound.** 115 sends sixteen skills and two game settings and codes chat in its generator's own 4,229 words; 140
  an inventory id past 736 as 0; 177 Global's lines in brackets. 69 sends sixteen skills' levels without experience,
  the PK mode and its changes, the logout confirmation as the message `@sys@k`, SEND_INVENTORY_SIZE before every
  inventory and the inventory as upstream writes it: the world's first 35 item ids whatever the player holds.
- **What the engine carries.** The hidden status and the PK mode for 69's settings packets; the profile's
  `inventorySlotUpdates`, the whole inventory for a slot's change to 38 and 69, and `skillUpdatePacket`'s whole stats
  for a stat's change; a retro spell, stopped at its missing definition. An item past the client's items drops to the
  ground as upstream's does (Inventory.java:115-122), which 115 and 140 meet at once. The logout confirmation is a
  packet of its own, 38's and 69's logout (Logout.java:12-21). Below 157 a depleted rock shows as the rock it replaced,
  `GameObjectLoc.perm_id` (GameStateUpdater.java:1110-1122). Below 205 a shop expects its retro price
  (Shop.java:177-211), and a buyer short of coins on a modern world is told the actual cost
  (InterfaceShopHandler.java:208-213). Below 106 a trade has no confirm screen: the first acceptance carries a flag,
  and two such clients trade at once (PlayerTradeHandler.java:183-219).

**How it is checked.** As 196 to 203: each family against its `Payload<version>Parser` (about 21,000 payloads each, 115's
chat code against `make115ChatMessage` too) and `Payload<version>Generator` (3,340 records each, 69's inventory from
item definitions given both sides), the view's packets, `RSCProtocolDecoder` from the login through a join. Each
family's corpus, `b62470c93-rev69`, `-rev115`, `-rev140` and `-rev177` (49 files each), replays clean.

## The 38 to 40 clients

Upstream's family of 38, 39 and 40 reads as 69's does and logs in as 69's, and writes and views its own
(`fastrsc.server.protocol.rev38`: `Revision`, `Generator`, `ViewGenerator`; the profile's `retroView`).

- **The connection and the login.** 69's (`rev69.Parser`, `rev69.LoginBlock`, u16 frames): Payload38Parser.java repeats
  Payload69Parser.java, and the login's protocol short of 5 or 6 is 38 or 39 by `getVersion` (LoginPacketHandler.java:971-1001).
  Below 61 the player's version is the one `::setversion` stored, when it stored one from 14 to 60 (:455, :1004-1016):
  `Logins.playerVersion` takes it for 38 to 40, and the join refuses any other as not modelled.
- **Outbound** (`rev38.Generator`, Payload38Generator.java:72-366): 69's but for four packets, and with no
  SEND_INVENTORY_SIZE. The inventory is the player's own, each item its id with the wielded flag in bit 15 and its
  amount; the stats nineteen skills by their retro names as `sendStats` fills them by the world's skill names
  (ActionSender.java:1382-1657): attack to ranged, thieving, influence from the quest points (DataConversions.java:63-66),
  the good and evil prayers each the prayer level (0 when drained where the world has prayers), the good and evil
  magics each the magic level at least 1, cooking, tailoring at 1, woodcutting, firemaking, crafting, smithing, mining,
  herblaw; no experience and no quest points. The equipment stats end with the hiding points, always 1
  (Player.java:1645-1650); the world info has no server index.
- **The view** (`ViewUpdater`'s retro branches, `rev38.ViewGenerator`; GameStateUpdater.java:147-198, :303-382,
  :687-1043). Every player and NPC shown is sent whole each tick, a short of its index above six bits and its offsets,
  a byte of the rest and its sprite, an NPC's id in a byte; the viewer's own index and tile in shorts first. A known
  player that moved, fought, teleported or is logging out leaves the view and is added again the same tick, its
  appearance sent again with it; a fighting NPC likewise, and the adding loop passes over a teleporting NPC that is not
  fighting. Each mob dropped is cleared by its index in SEND_REMOVE_WORLD_PLAYER or SEND_REMOVE_WORLD_NPC before the
  positions, but a player that fights or moved within range and an NPC fighting the viewer. An NPC goes by its index
  as it is, not modulo 1000. Neither NPC loop asks whether the NPC is invisible to the viewer. The player updates are
  two packets: SEND_UPDATE_PLAYERS without the appearances, chat as type 1 with "@que@" before a quest line, and
  SEND_UPDATE_PLAYERS_RETRO (251) with them, each the index twice and the username hash, the worn sprites through
  `AppearanceRetroConverter`, the colours, the PK mode, the combat level and the skull. NPC updates, scenery,
  boundaries, ground items and location clears are 69's.

**How it is checked.** 38 against `Payload38Parser` (69's parser test, run on both, 21,114 payloads each),
`Payload38Generator` (3,412 records and the opcode map, the stats' prayer and magic edges with and without prayers among
them; the influence against `questPointsToInfluence`), the view's mob, clear, handler and location-clear packets and `AppearanceRetroConverter` for every id, and
`RSCProtocolDecoder` from a login of protocol 5 or 6 through a join. The corpus `b62470c93-rev38` (49 files) replays
clean.

## The other authentic revisions

A survey of upstream's other parser and generator pairs (net/rsc/parsers/impl, generators/impl), every family since
built (above):

- **Who gets which.** By the version the login packet carries: 38 to 40, 69, 115, 140, 177, 196, 197 and
  198, 199, 200 and 201, 202, 203 (a Jagex 204 reports 203), 233 to 235; 10001 to 19999 and anything else
  custom (Player.java:3956-4010), so 61, 74 and 178 to 195 fall to the custom pair. The parser and
  generator are picked per packet (Player.java:2487-2513, ActionSender.java:57-86); the decoder sniffs a
  custom client's first frame (RSCProtocolDecoder.java:32-146).
- **What they need beyond the custom client.** The login (LoginPacketHandler.java:145-466): above 204 an
  RSA block with four ISAAC keys, then XTEA for the name; 178 to 204 one RSA block; 93 to 177 three, each
  echoing the session id; 38 to 92 plain text; none gets the config frame. The frame: a one- or two-byte
  length with the payload's last byte before the opcode (RSCProtocolEncoderMain.java:47-140), the opcode
  ISAAC-encoded from 183, with a 256-try resync on input (RSCProtocolDecoder.java:180-214). The session id
  after `session_id_sender_timer`, 8 bytes once opcode 32 came first (203, 204). The payloads: 235 and
  203 use the custom client's opcode numbers; 196 to 202 shuffle them. Chat: 235 the same cipher as custom,
  177 and 203 the nibble code, 115 its own, 38 plain. The view: 5-bit offsets, no NPC extras, scenery
  within four grid squares, no boundary removals, a keepalive while the appearance screen is open.
  `ClientLimitations` per version (item 1289, bank 192, friends 200, ignores 100 for 177 to 235). About
  235 behaviour branches outside the net layer, most quest points for 38 and limits; the ones a player
  sees include `SEND_EXPERIENCE` for a stat, no quest stages, a menu past five options as messages, the
  input box as messages, sleep words in RLE, and for 204 and below retro shop prices and chat echo.
- **Size.** 13,242 lines of parsers and generators (custom 2,083), and about 600 more in the login and
  codec, folding into about five: 38 and 69 (identical), 115, 140 and 177, 196 to 203 as opcode tables,
  and 235.
- **Why no recording has one.** `AuthenticClientsIT` is `@WallClock`: its clients block on raw sockets
  the harness's taps never see, so the lockstep gate cannot wait on them; it waits on the wall clock,
  goes through the session proxy, and keys ISAAC from `SecureRandom`. `@WallClock` records nothing. The
  bot speaks only 235.

**What 38 needed** is in The 38 to 40 clients, above: 69's parser and login, its own generator, and the retro view
that `GameStateUpdater` gives 38 to 40 alone (:147, :303, :687).

**What the 235 work gives them.** The decoder's states, the authentic framing, ISAAC, the login dispatch and the
pattern of a parser into the custom structs carry over; 203 uses the custom opcode numbers as 235 does, 196 to 202
need opcode tables in `Parser`'s place. Their generators differ from 235's in layout, not only numbering (the
appearance and NPC updates, the stats, the friend and message packets), so each needs its own `Generator`; their
logins below 205 are other blocks (one RSA block from 178, three echoing the session id from 93, plain text below),
and 204 and below add retro shop prices and chat echo. The differential tests take a new parser or generator as
they take 235's. A corpus per family wants a lockstep driver of that revision, as 235's came from translated custom
sessions.

## What is stubbed

- The login equipment check with something worn, invisible players.
- Inbound packets other than heartbeat, walk to point, logout, privacy settings, game settings (111;
  the authentic clients' refuse), combat style (29), admin commands, the equip packets, chat, private
  messages and the friend and ignore packets, trades, the bank's, the walk-to packets, the follow
  request, the ground-item take, the attack packets, every spell packet, the item command and drop,
  sleep's answer, an item used on a player, an NPC, scenery or a boundary, the appearance and the tutorial
  skip, 199's options but OpenPK points, the recovery and contact details requests; commands other than
  the test fixtures; the test fixture fields listed above as not built. Refused: 199's points (13), a
  hide-status privacy setting (the custom client never sends one).
- PK mode (`uses_pk_mode`): `checkAttack`'s PK branch (both players' PK mode, Lumbridge's starting chunk,
  a banker within five tiles, the combat and stat gaps, Player.java:891-906), the first appearance's PK
  mode and its changes left, the game settings' PK fields (`getPkChanges` writes its cache key when
  read, Player.java:566-579), and content's `AttackPlayer`, `RangePlayer` and `MagePlayer` blocks.
- OpenPK's 199 points option (InterfaceOptionHandler.java:738-1010), its shops, spells and drops.
- Plugins and content, combat beyond what Combat lists.
- The abuse report (ReportHandler.java) and the chat snapshots it reads (`World.addEntryToSnapshots`, which public chat,
  private messages and content's commands add to: ChatHandler.java:84, FriendHandler.java:190-195); content's adds
  keep nothing.
- WebSockets.

## Unverified by corpus

Ported from upstream with citations and unit tests where the logic stands alone (`DeathTest`,
`ShopTest`, `ConcurrentHashOrderTest`), but reached by no corpus file yet, because every file stops at
content first: a player's death and its drop (no file's player dies before a content stop), PvP kill
experience, poison and its sources (melee, the scripts, the ranged and thrown procs, a poisoned login),
the desert heat, a skull or charge carried over a logout, the crown of mimicry, Lucien, Chronozon,
Salarin's second strike, the Mage Arena's casts, Flames of Zamorak on an NPC, the item used on a ground
item (53), the drop from the equipment tab, the shops (no content reaches `Shops` yet), the ring of
recoil, the attack, strength and defense capes, the rings of splendor and avarice, and the bandit's yell.
Nor by any conf or recording: duels (no file holds a duel packet), parties (none opens one), the
occult and herbalist crowns, `npc_blocking 1`, `player_blocking` 1 and 2, the OSRS formulas (off in
every conf), a death on tutorial island or a hardcore iron man's, and the auction house's expiry,
cancel and moderator delete. Nor these, ported with citations and checked where they stand alone
(`FriendsTest`, `ContainerMoveTest`, `MainTest`, `PartyTest`): friends, ignores and private messages,
`private_message_global`, the privacy and game settings and the iron man row kept over a logout, the
follow request, the recovery and contact details screens, the movement time-out, a `death_location` key,
tutorial island's fishing cap (set to 200, then the experience added on top, Player.java:1818-1824), the
party's experience share and HP update, rapid restore and rapid heal, 199's bank and inventory moves,
iron man mode and bank PIN, `guardPlayer`, the gnome baller's tackle, OpenPK points, becoming eligible for
global chat on a level, and a new maximum written at once on a level. `want_custom_walking_speed` is
checked by the reference's own recordings in `c53fed371-custom-walk` (What is built). The live path is in
no recording, as every recording is lockstep: `LiveLoadTest` checks it. The three auction files replay clean
only with content's `sendOpenAuctionHouse` patched in (a scratch facade, SAVED compared).

Verified by the sweeps: invisible players are not seen by an NPC's step (TransportEntryIT, every lease
past its first fixture), the quest stages' order past a resize and the fixture's fight reset
(CombatCampSweepIT, all four leases), the ring of life's test while worn above a tenth of the hits
(CombatCampSweepIT `lease2[coleslaw]`, from tick 352; its firing is in no recording), the bandit
camp's aggro radius (both `lease1`s pass it as the reference does), a busy player's equip in a fight
(the necromancer camp), and a killed fixture NPC's index of -1 as its killer's opponent (BatchingIT's
pickpocket, NecromancerKillIT). No bandit aggroes in any recording.

## Open points found while building

- **Upstream quirks the sweeps found.** An NPC builds its `NpcBehavior` before it sets its id
  (Npc.java:127-128), so the behaviour's id switch sees 0: every NPC aggroes at `aggro_range` (the
  bandit's 2, the black knight's 10 and the undead one's 3 never apply) and no skeleton is Draynor
  Manor's (NpcBehavior.java:47-66); the recordings agree but for UndeadOnes and Rowdy Guards (U231). `EntityList.remove` sets an unregistered NPC's index to -1
  (EntityList.java:116-120), which its killer reads as its opponent's until the "Remove Combat Event"
  runs. `ItemEquip.passCheck` lets a busy player in combat equip and unequip (ItemEquip.java:84-93).
  Netty closes a connection at its peer's end of stream and drops what was still to be written, as no
  half-closure is set (Server.java:508-511); the transport's writer ends with it.
- **Plugin exceptions the full corpus replays.** Two plugins throw in files that replay clean, and the reference
  throws the same way at the same triggers (checked against `jars/7ef722825.jar` with `rrec verify --log-dir`):
  `DigsiteDigAreas.trowelOnSite` gives the training area's `NOTHING` and `NOTHING_INTEREST` (-1, -2) as items, its
  test `selectedItem != -1 || selectedItem != -2` always true (DigsiteDigAreas.java:208, ItemId.java:12-13), and
  `Functions.give` throws on their null definition (Functions.java:546), each three ticks after its trigger (the
  Digsite files: 5, 7 and 34 a file, the same on both). `DemonSlayer`'s Captain Rovin reads `choices.get(-1)` when the
  menu returns no choice (DemonSlayer.java:211), the tick after the menu opens (`ShopStockParityIT…227`, 10 on both).
  Upstream's own bugs, kept. So is `::clankick`: it asks `Clan.isAllowed(3)` of three settings (RegularPlayer.java:565,
  Clan.java:18), which throws for any clan member, so nobody is kicked.
- **A respawn is not yet replayed.** `Npc.remove`'s "Respawn NPC" event is built as upstream has it,
  but no clean file lives long enough after a kill to see one: the chicken in
  `PostKillDropTimingIT…[uranium].30` would come back 99 ticks after its death, past the file's end.
- **`RetreatUnlockIT#a_dragon_breathes_on_us_as_we_open_on_it[uranium].54`** has no breath:
  `DragonFireBreath` breathes on a baby blue only when it opens (DragonFireBreath.java:30), and the
  recording agrees.
- **The drop streams.** Audit §1.4 keys the drop roll and the KBD table's access apart; the registry
  (rng-streams §6) draws both on (`npc-drop`, the NPC), as fastrsc does.

- **A wall-clock read in the reference's auto-created accounts.** `querySetUpAutoCreatedPlayer` sets
  `login_date` from `System.currentTimeMillis()` (reference `MySqlGameDatabase.java:486`), and that
  reaches the wire as the days since the last login in `SEND_WELCOME_INFO` (`ActionSender.java:1111-1120`,
  `Player.java:1263-1266`). The recordings show 0. A replay run 24 hours or more after its
  recording's clock origin, against the reference itself too, gets −1 there. fastrsc stamps game
  time, which gives the recorded 0 always.
- **A conf outside the data root.** The Coleslaw recordings' base conf is an absolute path into the
  bot's worktree (`…/fastrsc-reference-it/openrsc/server/rsccoleslaw.conf`), which the data-root
  digest does not cover.
- **`digest()` before the first tick** (record/replay §10.8 says "the world as it stands with the rows
  drawn since boot"): with digests on, the reference always computes INIT at boot, so `digest()` before
  tick 0 is INIT, not the world as it stands.
- **The plugin order.** fastrsc reproduces only the count of `plugin-order` draws. Once it has
  plugins, each trigger's try order has to follow Guava's `HashMultimap` over those drawn hashes.
- **A spawned NPC's stat restoration** runs with the boot NPCs' in index order (`NpcStatRestore`),
  where upstream's event sits behind every event queued before the spawn. Unobservable until a
  spawned NPC's stats move (combat).
- **An exception inside an event** (a fixture's `removeNpc` past the NPC capacity, say) is caught and
  logged upstream, and the event stopped (`GameTickEvent.call`, GameTickEvent.java:57-65); fastrsc does
  the same, except for `UnsupportedOperationException`, its "not modelled", which still fails the tick.
- **A fixture's group above the issuer's.** The reference's `::testreset` sets any group that exists;
  fastrsc refuses one above the issuer's, as `::setgroup` would. No recording asks for one, so the
  difference is never on the wire.
- **Quirks kept in the projectile and take paths.** `Mob.nextStep` tests `myYBlocked` again where
  `newYBlocked` would be expected (Mob.java:339). `RangeUtils.POISONED_ITEMS` holds of the poisoned
  arrows and bolts only the dragon ones (RangeUtils.java:107-141). `GroundItemTake`'s
  `Region.getPlayer(x, y, player, true)` finds only the player itself (Region.java:228-235), out of
  combat by then, so it never widens the walk; and the take looks the item up in the player's own
  region (GroundItemTake.java:64-66), so an item over a region edge, reached from the next tile, is
  never taken. A world spawn's respawn time is wall-clock seconds the tick length does not scale.
- **The magic paths not yet replayed.** No clean file reaches a god spell or a bolt yet:
  `KingBlackDragonSquadIT…casting[uranium].18` is clean through the Charge casts and its sleep to tick
  34, where an eat (90) needs content; the teleports, the curses and casts on a player, scenery or a
  ground item are in no recording.
- **The prerendered sleep words** load in `File.listFiles` order, the file system's, as upstream's do
  (CaptchaGenerator.java:148), so one data root can index them differently on two boxes. No data
  root in use has them.
- **A pausing plugin's walk-to context.** Upstream's plugin event dies when the player's last executed
  walk-to action is no longer the one it came from (PluginTickEvent.java:29); the core defaults never
  pause, so only content's `ScriptEvent` keeps this, from `Player.runningWalkToAction`, null for the two
  scenery that take an item with no walk.
- **Hash orders the fixtures depend on.** `org.json` objects are `HashMap`s, so a fixture's per-key
  loops run in hash order; fastrsc parses into a `HashMap` too. The quest stage map is a
  `ConcurrentHashMap` (Player.java:113) that is only ever put into; `ConcurrentHashOrder` keeps its
  table as the JDK does (16 bins, doubled at three quarters, each bin split by `transfer` with the nodes
  before its last run reversed), checked against the JDK's own map. A save writes the stages in that
  order and a login puts them back in it (GameDatabase.java:998-1011, PlayerService.java:359-366), so the
  next session's map is built the same way. A bin of eight (`treeifyBin`) refuses.
- **PK kills and deaths** are saved with the NPC kills, but the SAVED digest has no field for them,
  so no replay compares them.
- **The reference's auction tables.** The recordings' data root's `core.sqlite` has no `auctions` or
  `expired_auctions` table, yet the reference's auction house works in the recordings; where its tables
  come from is not yet found. fastrsc makes its own.
- **Party quirks kept.** `Party.addPlayer`'s join line compares the two names by reference
  (Party.java:41), the same string, so it is never sent. A party made by INIT has no name: an invite from
  it throws in the generator's `writeString`, and `sendParties`' in-place sort by name (PartyManager.java:18-27)
  throws for two of them. A member logging out is already unregistering, so it is dropped from the party
  untold and keeps its reference to it (Party.java:61-67). The invited hears of the members as
  `Player.toString` writes them.
- **`player_blocking 2` blocks the walker on its own tile.** `isPlayerBlocking` asks
  `Region.getPlayer(x, y, observer, false)`, which filters no one out (Region.java:228-235), and
  `checkBlocking` tests the walker's own tile first (PathValidation.java:625-635), so every step it
  tests from its tile is blocked. No conf sets mode 2.

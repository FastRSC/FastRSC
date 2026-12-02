# Port review: live-behaviour changes in `273e630b6..main -- server`

Reviewer: independent code review, read-only. Tree: `fastrsc-reference` at `main` = `375f57c74`.
Scope: the whole `git diff 273e630b6 main -- server` (143 files, 44 commits), read hunk by hunk.
Commit messages and comments were not trusted. Every gate was traced to its default and to all 8 stock confs.

"Live" means a stock conf (`uranium`, `rsccoleslaw`, `rsccabbage`, `preservation`, `openpk`, `2001scape`, `default`, plus `connections.conf`), with `lockstep` off, not embedded, and no test overrides.
None of the new keys (`lockstep`, `duration_tick`, `io_threads`, `sqlite_in_memory`, `auto_create_*`) appears in any stock conf. `SystemUtil.isEmbedded()` is set only by `EmbeddedServer`. `LOCKSTEP` and `DURATION_TICK` are written at runtime only by `EmbeddedServer`.

Line numbers are on `main`.

---

## Findings

Six findings: 1 wire-visible, 4 outcome-visible, 1 internal-only.

### F1. Legends' Quest: the dead Yommi sapling never reverts, and the event throws an NPE. Outcome-visible.

`plugins/.../legendsquest/obstacles/LegendsQuestGameObjects.java:960` (commit `5ee07a105`)

```diff
-							addloc(obj.getWorld(), obj.getLoc(), 60000);
+							addloc(obj.getWorld(), obj.getLoc(), (int) config().scaledGameMs(60000));
```

**Why it breaks:**
- This line sits inside `SingleEvent.action()`. The event is created at `:952` and runs on the `"<world> : EventHandler"` pool (`GameEventHandler.java:43`), not on a plugin thread.
- `Functions.config()` (`Functions.java:1878`) calls `PluginTask.getContextPluginTask().getScriptContext()`.
- `getContextPluginTask()` (`PluginTask.java:30`) looks up `tasksMap` by thread name, so it returns `null` on an event thread, and the call throws an NPE.
- `GameTickEvent.call()` (`:57-64`) logs the NPE and stops the event, so `addloc` is never scheduled.

**Concrete scenario (any world with Legends' Quest):**
1. A player plants a germinated Yommi seed. That is a 50% success roll.
2. They fail to water it within 15 s.
3. They see "The Sapling dies." and `DEAD_YOMMI_TREE` is registered (`:956`).

- **Before:** after 60 s the original location respawns and the tree is gone.
- **Now:** the dead tree stays until someone chops it with a rune axe (`:880-886`) or the server restarts, and every occurrence leaves an ERROR stack trace in the log.

**Notes:**
- The sibling at `:907`, the watered branch with the same shape, was left as a literal `60000`, so the two branches now differ.
- A brace-depth scan of all 56 plugin `config().scaledGameMs` sites shows this is the **only** one inside an event body. All the others run on a plugin thread that has a context player.
- **Fix:** use `obj.getWorld().getServer().getConfig().scaledGameMs(...)`, or keep the literal.

### F2. `::testreset` lets any Admin make themselves Owner, persistently. Outcome-visible (security).

`plugins/.../authentic/commands/TestSetup.java:86-89, 138, 269` (new plugin; the `group` field came in `c846932ee`)

```java
return player.isAdmin() && (command.equalsIgnoreCase("testreset") || ...);   // :87
if (group >= 0 && Group.GROUP_NAMES.get(group) == null) { ...fail... }      // :138, only checks that the id exists
player.setGroupID(group);                                                   // :269
```

**Why it matters:**
- `TestSetup` is compiled into `plugins.jar` by the unchanged ant `compile_plugins`, so it is loaded on every live world.
- An Admin (group 1) who sends `::testreset {"reset":false,"group":0}` becomes Owner (group 0).
- `querySavePlayerData` persists the change (`GameDatabase.java:845 playerData.groupId = player.getGroupID()`).
- The existing `::setgroup` path refuses exactly this: `Event.java:1037`, `player.getGroupID() >= newGroup`.

**Other live-reachable effects of the same command:**
- **No StaffLog entry.** `::testreset` writes none; only the generic Discord staff-command log fires, and only if Discord is enabled.
- **Destructive default.** `"reset"` defaults to true, so a bare `::testreset {}` wipes the admin's own inventory, worn items, bank, quest stages and cache flags.
- **World edits.** `removeNpc`, `removeNpcId` and `removeScenery` (`:611`, `:630`, `:663`) unregister NPCs and scenery for everyone.

### F3. Combat and cast debug chat lines can now reach ordinary players on live. Wire-visible (opt-in by staff).

- `src/.../combat/CombatEvent.java:231` → `notifyHitDebug` at `:300`, gated at `:311` on `cache.hasKey("hit_debug")`.
- `src/.../handlers/SpellHandler.java:1810` (commit `f975330f8`).

**What it does:** a player whose cache holds `hit_debug` gets these messages:
- `hitdebug {...}` (role, tick, round, damage, style, weapon, aim, power, prayers, opponent) on every melee round, as attacker and as defender;
- `castdebug {...}` on every damage spell.

**Why "no effect on stock" is wrong:** the comment says the hook has "zero effect on stock behavior", but the key can be set on live through:
- the **existing** `::setcache` (any SuperMod, on any lower-ranked player: `SuperModerator.java:38, 51`);
- the new `::setcachekey` (Admin).

**Consequences once the key is set:**
- It persists in `player_cache` and keeps emitting chat packets on every subsequent login.
- With the key set and no equipment tab, each melee round takes the inventory monitor on the event thread (`CombatEvent.java`, the `synchronized (inventory.getItems())` block).

### F4. New admin commands, and a per-tick hook in `Player.processTick`, on every world. Outcome-visible (admin-only).

| Command | Where | Effect |
|---|---|---|
| `::follow <name>` | `Admins.java:250, 287` (`b47dae2d8`); hook `Player.java:2419, 2429` | Every tick, `processTick` first teleports the admin onto the target whenever they are on different tiles. The command's reply says "teleporting when >10 tiles away", but the code teleports on **any** tile difference. |
| `::setbank <player> <item> <amt>` | `custom/misc/SetBank.java:25` (`dc017d515` "wip") | Sets an exact bank count on any online player, and messages that player. Not gated on any world flag, so it is active on authentic worlds too. |
| `::setcachekey <k…>` | `TestSetup.java:94` | Stores boolean cache keys on self (see F3). |
| `::testreset {json}` | `TestSetup.java` | See F2. |

**Before:** an admin who typed any of these got no effect.
The per-tick cost for non-followers is one attribute lookup per player.

### F5. Multi-world launches now boot instead of exiting. Internal-only for any single-world launch.

`src/.../constants/Skill.java:86`

```diff
-		if (nameMap.size() > 1)
-			throw new RuntimeException("Skill enum already initialized");
+		if (nameMap.size() > 1) { if (sameMapping(mapSkills)) return; throw ...; }
```

**What changed:** `Server.main` accepts several confs (`-Dconf=a,b` or several args), and the `Server` constructor builds `Constants` → `Skills` → `Skill.init`.
- **Before:** the second world always threw here, so `startServer` failed and the process ran `SystemUtil.exit(1)`.
- **Now:** a second world with the same skill set boots. For example, `preservation,openpk` now runs both worlds.

**Why it matters:** the switch from static to per-server for `PidShuffler`, the RNG and the word lists only matters in this newly reachable mode.
**Caveat:** `Quest`'s table is still one static map, so in a multi-world JVM the last world to load its plugins defines every world's quest ids and rewards (see Unsure).

### F6. Gradle build replaced: `./gradlew run` is no longer the old server. Outcome-visible, Gradle launch path only.

`server/build.gradle` (deleted) → `server/build.gradle.kts`

**What changed for `./gradlew run`:**
- **Libraries.** Old `run` used Maven coordinates, for example `netty-all:4.1.107`, `xstream:1.4.9`, `guice:5.0.1`. New `run` uses `lib/*.jar`, for example netty 4.1.33 and xstream 1.4.18.
- **Plugins.** Old `run` `dependsOn compile_plugins`, through `ant.importBuild("build.xml")`, and had `plugins/` on the main classpath. New `run` neither builds `plugins.jar` nor puts plugin classes on the classpath, so it runs whatever `plugins.jar` is lying around, or none.
- **Ant targets.** The imported ant targets (`./gradlew runserver`, `compile_core`, …) no longer exist.

**Who is not affected:** the stock launch scripts (`run_server.sh` → `ant_launcher.sh` → `ant runserver`/`runserverzgc`, `compile_server.sh`, `Makefile`) use ant. `build.xml`'s live targets and `lib/` are unchanged, so a stock ant-built server is not affected.

Low priority. Flag it to whoever might launch with Gradle.

---

## Checked and fine

### Clock (`System.currentTimeMillis` → `world.now()` / `server.now()`), about 150 sites

Covered sites: combat and logout timers, cast spacing, stat restoration, NPC behaviour and heal timers, ground-item spawn time, mutes and bans (login, `CharacterCreateRequest`, `GameDatabase`, `PlayerModerator`, `SuperModerator`, `RSCPacketFilter`), rate limits (bank, AH, commands, trade/duel, reports, `::say`/`::g`), Daily/Hourly/Wilderness/FinitePeriodic events, cache timestamps in plugins, and DB timestamps (creation, recovery, contact, exp-cap, expired auction).

Why they are all identical live:
- `Server.now()` (`Server.java:1368`) is `LOCKSTEP ? … : System.currentTimeMillis()`. `LOCKSTEP` defaults to false (`ServerConfiguration.java:515`), and only `EmbeddedServer` writes it. `bundleNow()` has the same shape.
- **Replacements of other clock reads:**
  - `Instant.now().getEpochSecond()` → `now()/1000`: the same floor for positive epochs (Thieving and the five Ardougne merchants).
  - `Calendar.getInstance().getTimeInMillis()` is the same wall clock (`Player.getDaysSince*`, `ActionSender` welcome).
- **Connection liveness stays on the wall clock:** `lastClientActivity` and the 30 s heartbeat (`GameStateUpdater`, `Player.canLogout`/`hasSatisfiedCooldown`).
- **Field initialisers that call `getWorld().now()`:** `Mob.lastMovement`, five `Player` fields and `StatRestorationEvent` (two fields). They run after `Entity(World)` / `GameTickEvent(...)` assign `world`. I found no `new Npc/Player/GroundItem/StatRestorationEvent(null, …)`.

### `scaledGameMs` (about 70 sites in core and plugins)

**Exact identity live:**
- `ServerConfiguration.java:58` computes `x * GAME_TICK / DURATION_TICK`, and `DURATION_TICK` defaults to `GAME_TICK` (`:485`). That includes the 430 ms ticks on coleslaw and cabbage.
- The arithmetic is long, with no overflow: the largest product is about 3e5 × 640.
- The `(int)` casts give back the original int literals.

**Overloads and types:**
- `DelayedEvent` has only `long` constructors, so the int → long widening (`ShopRestockEvent`) picks no different overload.
- The NPC respawn delay was already `long`.
- `SingleEvent` is `int`, and its arguments are cast back to int.

**Arithmetic rewrites:**
- `secondsUntillPool`: `90000/1000 - elapsed/1000 ≡ 90 - elapsed/1000`.
- `hasNoTradeConfirm`, `setSpellFail`, `canUsePool`, `GroundItem` 64 s, `Menu` 19.5 s, `NpcTalkTo`/`multi` 20 s, and the logout cooldowns are all identity.

**Thread context:** every plugin `config()` site except F1 runs on a plugin thread with a context player. I checked this by brace-scanning all 56 sites and by checking the callers of `openGatey`, `cutJungle`, `handleXmasHarvesting`, `stallThieving` and `handleChestThieving`.

### RNG reroutes, each draw's distribution unchanged

- **Replacements:**
  - `Math.random()` (it is `nextDouble()` on a private `java.util.Random`) → `randomDouble()` = `getRandom().nextDouble()`, also [0,1).
  - `new Random().nextDouble()` (Crafting) → the same.
  - `rand.nextInt(n)` and `rand.nextDouble()` in `DataConversions.random(int,int)` / `random(double,double)` → the same calls on `getRandom()`.
  - `random(int range)` keeps `(int)(u*(range+1))`.
  - `PidShuffler` keeps the identical Fisher–Yates over `nextInt(i)`.
  - `RandomUsername`, `World.getRandomPlayer`, fishing, woodcutting, Tourist Trap, Watchtower chest, `CombatFormula`/`OSRSCombatFormula`, `DragonFireBreath` and the `::pair` token: each draw keeps the same bounds.
- **`CountingRandom`** overrides only `next(int)`, to count draws (`LongAdder`) before `super.next`. It does not touch `setSeed`, `nextDouble` or `nextInt`. It is seeded by `Random()`'s default constructor, the same as before.
- **No `setSeed` anywhere** outside `EmbeddedServer`.
- **Thread binding:**
  - Every server thread is bound, through `ServerAwareThreadFactory`/`NamedThreadFactory`: game, event, plugin, login, SQL and netty threads.
  - Unbound threads fall back to the old static `rand`.
  - `java.util.Random` is thread-safe (CAS), so concurrent draws are not corrupted.

### Tick loop and scheduling

- **Scheduling:** when `!LOCKSTEP`, the server still uses `scheduleAtFixedRate(this, 0, 10ms)`. `spinScheduled` stays false, so it never parks.
- **Pause:** `pausedAtNanos` stays -1; only `EmbeddedServer` calls `pauseTicking`.
- **Due and catch-up:** the `due`/`timeLate` computation is identical, including the `-= GAME_TICK*1e6` catch-up. The `else` branch for custom walk speed is unchanged.
- **Tick order:** events, world, NPCs, PID-ordered players, walk-to, global messages, logout and `sendUpdates` keep the same order. The new `bundleTick` store is only a volatile write.
- **Lockstep calls:** `lockstepGate.ticked()/tickDone()/prepare()/await()`, the digest and the 248 tick-end frame are all behind `lockstep`.
- **Other:** `lastTickTimestamp` is now volatile, which is a visibility change only.

### Login, events, net

**Login and events:**
- **Join event:** `LoginRequest.java:144/161`. `loginQueued`/`loginJoined` are atomic counters, `signal()` does nothing unless `LOCKSTEP`, and `deferJoin` returns false, so the same `ImmediateEvent` is added at the same point.
- **Auto-create** is gated on `auto_create_accounts`, default false.
- **Flags:** the `LoginExecutor.processing` and `Market.processing` flags, and `PluginTask.ending`, are only read by `LockstepGate`. `PluginTickEvent.awaitFinishing` is gated on `LOCKSTEP`.

**Net:**
- **Decoder:** `RSCProtocolDecoder.decode` now wraps `decodeFrame` and only counts bytes. Buffer consumption and `out` are unchanged, so the `ByteToMessageDecoder` loop semantics hold.
- **Counters:** `RSCConnectionHandler` adds to a counter and calls `signal()` (no-op). `Player.processOutgoingPackets` counts opcode 79 and writes opcode 248 only under `LOCKSTEP`.
- **Netty:** `IO_THREADS` defaults to 0, the old literal passed to `NioEventLoopGroup`. `pinBoundPort` only acts when `server_port == 0`.
- **Shutdown:** `stop()`'s non-embedded netty shutdown order is unchanged, and the pre-drain is embedded-only.

### Embedded-only caches and paths

- **Paths:** with `ServerFiles` root unset, `path()` and `file()` equal `Paths.get(...)` / `new File(...)`. This covers the `user.dir`-absolute → cwd-relative change in `StringUtil`/`CaptchaGenerator`: same file.
- **JSON:** `ServerFiles.json` parses fresh when not embedded. It now decodes UTF-8 instead of the platform default, but all 43 stock JSON defs are pure ASCII.
- **Embedded gates:** the shares in `PersistenceManager`, `WorldPopulator` (scenery), `WorldLoader` (terrain and sectors), `JContent` and `PluginJarLoader` are all behind `isEmbedded()`. Their live branches reproduce the old code. `PersistenceManager` now buffers and closes its stream, with the same XStream result.
- **Process exit:** `SystemUtil.exit` is unchanged when not embedded.
- **Daemon threads:** `setDaemon(false)` equals the old default, because Guava falls back to `Executors.defaultThreadFactory()`, which forces non-daemon threads.
- **Logging:** `LogUtil` keeps the same config file, the async selector and stdout/stderr capture. The `InitThread` rename only happens when the embedded property is absent.

### Definitions, statics, config, build

**Definitions and statics:**
- **Rate tables:** `EntityHandler`'s `calculateFishRates`/`calculateWoodRates` moved into a load initialiser. They are pure functions of each def, run over the same values exactly once per boot, and do not depend on the files loaded after them.
- **Word lists:** `MessageFilter` and `StringUtil` now build locally and publish at the end, with the same contents.
- **Quest table:** `Quest` builds a fresh map and publishes it. Contents and `of()` semantics are the same for the uppercase `Quests.*` keys, and the constructors never touch `nameMap`, so the static-init order is safe.
- **Maps:** `HashMap` → `ConcurrentHashMap` in `SheepHerder` and `LegendsQuestHolyWater` is safe: keys and values are never null, and neither map is iterated.

**Config and storage:**
- **Config parsing:** the `ServerConfiguration.parseConfig()` split keeps the order. `YMLReader.override` is used only by the embedded constructor.
- **SQLite:** `Class.forName("org.sqlite.JDBC")` is harmless, and the JDBC path string is the same.
- **Crypto:** `writeNewKeyPair` is an extract-method refactor. `dev-keys/` is used only by `embeddedJar`.
- **Plugin jar URL:** `jar:file:./plugins.jar!/` became `jar:<absolute URI>!/`, which is the same file.

**Build:** `build.xml`'s live targets are unchanged; only the `embedded` target was added. `lib/` is untouched.

---

## Unsure

- **RNG independence (not distribution).** Every draw now comes from one LCG stream per server. Before, `Math.random()`, `DataConversions.rand`, `PidShuffler` and each `::pair` token's fresh `new Random()` were separate streams. The marginals are identical. However, the Discord pair token (`RegularPlayer.java:1206`) now shares state with game rolls and PID order, which in principle makes it predictable from observed outputs. This is probably acceptable; flagging it for a decision.
- **Second wall-clock read.** `GameStateUpdater.updateTimeouts` now reads the clock twice: once in `now()`, once for the heartbeat. `hasSatisfiedCooldown` mixes one cached and one fresh read. This can flip a comparison only at an exact millisecond boundary. Immaterial.
- **Malformed data files only:**
  - `WorldPopulator.loadGameObjLocs`: the old code kept the entries parsed before a bad one; the new code keeps none.
  - A missing `ObjectFishing.xml`/`ObjectWoodcutting.xml` no longer NPEs inside `EntityHandler.load`, because the initialiser is skipped on null. Boot fails later instead.
- **Owner-supplied non-ASCII JSON** defs on a JVM whose default charset is not UTF-8 (JDK ≤ 17 with a non-UTF-8 locale) would now decode differently. Stock data is unaffected.
- **Plugin jar path.** The absolute `jar:` URL in `PluginJarLoader` would break if the working-directory path contains `!/`. The old relative URL did not include the working directory. This is exotic.
- **Path strictness.** `ServerFiles` goes through `Paths.get`, which throws `InvalidPathException` on names that `java.io.File` accepted (NUL, Windows-illegal characters). All stock paths are fine.
- **Multi-world JVM (reachable only after F5).** The `Quest` table and the `MessageFilter`/`StringUtil` lists are process-wide, and the last writer wins. If two worlds with different quest sets share a JVM, the first world's quest ids and rewards come from the second world's registrar.

## Lead resolutions

Fixed on reference `main` in `4208c6686`:
- **Finding 1, Legends sapling:** the inner `config()` now goes through `obj.getWorld().getServer().getConfig()`.
- **Findings 2–4, test-only features:** they now exist only on embedded servers (`SystemUtil.isEmbedded()`). That covers `::testreset`, `::setcachekey`, `::setbank`, `::follow` with its per-tick teleport, and the `hit_debug` combat and spell output. No live world has them.

Accepted as they are:
- **Finding 5, several worlds in one JVM:** this is wanted. Upstream could not run them at all.
- **Finding 6, the Gradle build:** it is not player-facing. The reference runs embedded or through ant.
- **RNG independence:** the `::pair` token moves to a stream of its own with the keyed-streams step.
  Until then the marginals are unchanged, which is all the contract asks for.

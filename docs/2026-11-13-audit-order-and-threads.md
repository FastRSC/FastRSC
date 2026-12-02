# fastrsc: audit of iteration order, threads, statics and plugin overlap

Scope: upstream `server/src` and `server/plugins` at **`273e630b6`** (branch `develop`, HEAD confirmed),
measured against the contract in `2026-11-13-design.md` §2 and the multi-world packing in §8. The lab
fork is `refs/remotes/lab/main` in `fastrsc-reference`; its merge-base with upstream is `870517abc`, so
it predates `273e630b6` and its line numbers differ.

Conventions:
- `File.java:N` points into `server/src/com/openrsc/server/…` or `server/plugins/com/openrsc/server/plugins/…`
  at `273e630b6`. A directory is added where a name is ambiguous.
- `lab/main:File.java:N` points into the fork.
- **(inf)** marks a claim that was inferred rather than read or run.
- "Visible" means it can change the bytes some player is sent, or the rows a save leaves.

## Summary

| Section | Items | Visible | Most serious |
|---|---|---|---|
| 1. Hash and identity order | 11 hazards, 20 checked and cleared | 10 | Plugin registry order (H1); loot ties on random UUIDs (H2); login batch order and the silent over-cap drop (H3) |
| 2. Cross-thread handoffs | 18 paths | 15 | Logout removal and friend alerts run on the login thread mid-tick (T6); the session-ID thread draws from the game RNG on the wall clock (T4); auction tasks mutate inventories off-thread (T11) |
| 3. Static mutable state | 29 that matter, about 200 harmless | 19 | `Skill.nameMap` throws on a second server in a JVM; one RNG per JVM; `StringEncryption.chatBuffer` |
| 4. Plugin block overlap | 34 trigger interfaces, about 900 registrations (instance × trigger) | 13 overlap families can change bytes; about 25 more pairs are order-invisible | Map pieces in Dragon Slayer (authentic F2P, every world); Combat Odyssey against 9 quest plugins on KillNpc (Coleslaw, Cabbage) |

**Verdict on plugin order:** it is a live hazard, narrow but real.

Overlaps whose order can change bytes:

| Who can hit it | Count | Overlaps |
|---|---|---|
| Any player, authentic content | 6 | UseInv map pieces (Dragon Slayer); OpLoc 691 Investigate; OpLoc 555 Mine; OpInv Bury on Zadimus' corpse; OpInv Drink on the Gujuo potion; OpInv Inspect on the red crystal |
| Custom content | 4 | KillNpc with Combat Odyssey; OpInv glass of milk; OpInv potion of Saradomin; UseInv Eak and fishing cape against the any-partner tools |
| Staff, or one named account | 3 | the reset crystal on UseLoc and on UseNpc; `::bank` for the account "shar" |

- Every other trigger has no overlap, or both sides of its overlaps produce the same bytes in either
  order.
- The login, logout, startup and death triggers never fire more than one plugin.

So the design's fallback, "an order shuffled once per boot from the seed", is needed.

---

## 1. Iteration order that can reach player-visible output

### 1.1 Where hash order comes from

| Fact | Evidence | Consequence |
|---|---|---|
| `Mob`, `Player` and `Npc` override `equals` but not `hashCode`; both `hashCode` bodies are commented out | `Mob.java:1266-1278`, `Player.java:1032-1045` | Any hash container of players or NPCs iterates in identity-hash order, which changes on every run |
| Every NPC gets `UUID.randomUUID()` (`Mob.java:167`); a Player's `getUUID()` is overridden to `new UUID(0, usernameHash)` (`Player.java:452,4049`) | `Mob.java:167` | Maps keyed by NPC UUID iterate in random order; maps keyed by player UUID in a deterministic, username-dependent order |
| Every event gets `UUID.randomUUID()` | `GameTickEvent.java:36` | Key-only: the event store is insertion-ordered (`GameTickEventStore.java:33-48`), so UUIDs never order events |
| Plugin instances have identity hashes; no plugin overrides `hashCode` | The only overrides are `PlayerSaveRequest`, `GameTickEventStore.GameTickKey`, `Player` (commented), `Mob` (commented), `Point` and `Region` | `HashMultimap` order of plugins is random per JVM |
| Enum keys hash by identity | `Constants.java:232` (`spellMap`), `SpellDamages.java:19,34,73`, the opcode maps in `net/rsc/generators/impl/*` | Random order, but every one of these is a lookup or a unique-value search (1.3) |
| `String`, `Integer`, `Long` and `Point` hashes are deterministic (`Point.java:236-238`: `(x<<16)\|y`) | — | `HashMap` order is then a fixed function of capacity and insertion history. "Deterministic but arbitrary": keep it exactly |
| `LinkedHashSet`/`LinkedHashMultimap` are used for every per-player view and region list | `Player.java:125-129`, `Region.java:29-44`, `RegionManager.java:51,69,81,103,134,172`, `StatefulEntityCollection.java:27-35` (the `HashSet` branch is behind a private constructor only ever called with `true`) | View order is insertion order: no hazard |

### 1.2 Hazards

| # | Collection | What can differ between runs | Visible? | Distribution-faithful resolution | Fork |
|---|---|---|---|---|---|
| H1 | **Plugin registry** `HashMultimap<Class, Object>` `PluginHandler.java:44`, iterated in `handlePlugin` `:199-217` | When 2 or more plugins block the same input:<br>- the order their `block*` side effects run (e.g. `Thieving.java:322-340` messages inside the block);<br>- the order their `on*` `PluginTickEvent`s are queued (`:276-294`), and so the order of their first-tick output.<br>Every blocking plugin runs, not only the first (§4.1). | Yes, for the overlaps in §4 | Identity order is effectively a uniform random permutation, fixed for the life of one boot (the set is rebuilt only by `initPlugins`, at boot or on a plugin reload, `PluginHandler.java:149-183`). So: **one seeded order per boot**, iterated by both servers.<br>- The most faithful form gives each plugin instance a seeded random 31-bit "identity hash" at boot. That is what HotSpot hands out: a random value from a thread-local xorshift **(inf)**.<br>- Each trigger's set is then iterated in emulated `HashSet` order: spread `h ^ h>>>16`, bucket by that set's capacity.<br>- This keeps upstream's correlation between triggers. A plain permutation per trigger (`plugin-order/<trigger>`) is close enough unless one class pair overlaps in two triggers. Only staff-only pairs do: ResetCrystal with Panning and with SheepHerder, on both UseLoc and UseNpc.<br>Only the order of the overlap pairs in §4.3-4.4 is observable, so fastrsc may store just those pairs' relative order. | unchanged (`lab/main:PluginHandler.java:44`) |
| H2 | **NPC damage maps** `HashMap<UUID, Pair<Integer,Long>>` `Npc.java:73,77,81`; key lists `:213-214,248-249,271-272`; loops in `handleXpDistribution` `:716-791` | Loot owner on a tie. The comparisons are strict `>` (`:720`, `:759`, `:782`), so the winner is:<br>- the first, in hash order, among those tied at the maximum;<br>- within the earliest category that reaches the maximum (melee, then ranged, then magic);<br>- the killer if nobody did damage (`:670-672`).<br>XP grants also run in hash order, but each goes to its own player (per-player bytes unchanged **(inf)**). The early-return branch for `WANTS_KILL_STEALING` (`:674-712`) has no tie. | Yes: who owns the drop, and so who sees it first | **Correction (lead review): not random.** Only Players are ever added (`Npc.java:146,160,174` take `Player`), and `Player.getUUID()` (`Player.java:4049`) returns `new UUID(0, usernameHash)` (`:452`), not `Mob`'s random UUID. The order is therefore `HashMap` iteration order over those keys: deterministic for a given set of usernames, though arbitrary. **Reproduce it exactly** (bucket index from `UUID.hashCode`, table growth, insertion order within a bucket). Category precedence and the killer default stay as they are. | unchanged |
| H3 | **Login executor** `ConcurrentHashMap.newKeySet()` ×3 `LoginExecutor.java:41-43`, drained by `processAndClearSet` `:131-138` | Elements hash by identity: `LoginRequest` has no override, and `PlayerSaveRequest.hashCode` is `Objects.hash(player, logout)` with an identity-hashed `Player` (`PlayerSaveRequest.java:95-98`). Within one 50 ms pass, three things vary:<br>1. **Login order.** It decides the order the "Login Player" events are queued (`LoginRequest.java:144`). That decides each player's index: the smallest free one goes first (`EntityList.java:55`). The index sets PID and everything ordered by PID.<br>2. **Who is dropped.** Over `MAX_LOGINS_PER_SERVER_PER_TICK` (default 5, `ServerConfiguration.java:430`), the iterator still calls `remove()` (`:136`) on requests it skipped (`:65-68`). Those logins are discarded and never answered **(inf: the client hangs until its own timeout)**.<br>3. **Save order.** Several logouts in one pass change the order of the friend-list "logged out" packets that a third player is sent (`PlayerSaveRequest.java:75-79`). | Yes: player indices, PIDs, who gets in, friend-update order | Upstream is random within a pass, and with lockstep a whole tick's logins fall into one pass. So: **take each tick's batch in a seeded permutation** (`login-order`). Process saves, then generic requests, then logins, as `:62-64` does. Apply the cap of 5 in that order and **drop the rest unanswered**, which is upstream's quirk. The design's "order of the input log" and the fork's username sort (`lab/main:LockstepGate.java:372-410`) are both fixed rules: they bias low indices toward early arrivals or early names. | joins sorted by username; the set type and drop unchanged |
| H4 | **Stat restoration** `HashMap<Integer,Integer>` `StatRestorationEvent.java:24`, iterated `:87-112` | Deterministic. The bucket is `skill & (cap-1)`. Cap is 16 until the map has ever held 13 keys, then 32 (`HashMap` never shrinks). Within a bucket, keys are in insertion order. Keys are inserted in ascending skill id each tick (`:49-54`) and removed at `:103-104`. In authentic worlds agility (16) and thieving (17) share buckets with attack (0) and defense (1), so their relative order is whichever entered first. | Yes: the order of stat packets and of "Your X ability has returned to normal." lines within a tick | **Keep `java.util.HashMap` order exactly**: use a real `HashMap`, or emulate cap, bucket and per-bucket insertion order. The 64 s timer moves to the tick clock (design §2). | timers moved to `now()`; order unchanged |
| H5 | **Combat scripts** `HashMap<String, …>` ×4 `CombatScriptLoader.java:22-25`, iterated `:58,67,78,87,98` | Deterministic, keyed by class name. Order within a bucket depends on load order, which comes from `loadClasses` (`PluginJarLoader.java:52-111`), a directory or jar listing. Two pairs co-fire:<br>- the KBD: `DragonFireBreath` (any NPC whose name contains "dragon", `DragonFireBreath.java:144`) and `KingBlackDragonPrayerDrain` (`:12-21`);<br>- Elvarg (`NpcId.DRAGON`): `DragonFireBreath` and `ElvargPrayerDrain`. | Yes: the order of messages, prayer drain and dragonfire at combat start | Computed on JDK 27 with 16 buckets, for both insertion orders:<br>- **OnCombatStart:** Silverlight [b3], SalarinTheTwistedDrain [b4], {DragonFireBreath, SkeletonMage} [b5], ShadowSpiderPrayerDrain [b7], Bandit [b9], {ElvargPrayerDrain, Rowdy} [b12], KingBlackDragonPrayerDrain [b14], MonkZamorak [b15].<br>- **Aggro:** Salarin, SkeletonMage, Bandit, {BlackKnight, Rowdy}, MonkZamorak.<br>- **SideEffect:** PlayerPoisonScript, NpcPoisonPlayerScript.<br>The co-firing pairs sit in different buckets, so **DragonFireBreath always runs before either prayer drain**. The pairs that share a bucket never co-fire **(inf)**. Keep this order. | unchanged |
| H6 | **Rune removal** `HashSet<SimpleEntry<Integer,Integer>>` `SpellHandler.java:115`, filled `:116-148`, consumed `:160-163`, built from `SpellDef.requiredRunes` `HashMap` (`SpellDef.java:25,67-68`) | Deterministic: `SimpleEntry.hashCode = runeId ^ amount`, and within a bucket the order is `requiredRunes`' own `HashMap` order. Staff-free runes are skipped first, so the set differs by equipment. | Yes: the order of inventory-remove packets. When two stacks empty, the slot indices in the packets differ | **Keep the `HashSet` order**: emulate it at runtime, or precompute per (spell, set of runes not skipped). | unchanged |
| H7 | **Bad-luck mitigation** `HashMap<Integer,Integer>` `BadLuckMitigation.java:34-39`; table at `NpcDrops.java:1765-1777` (custom KBD, dragon 2h) | Deterministic, verified on JDK 27: the order is `[2000, 4000, MAX, 2500, 4500, 3000, 5000, 3500]`, and the first key ≥ kills wins. The effective table is: ≤2000 → 0, 2001-4000 → 101, >4000 → 3320. The 2500/3000/3500/4500/5000 tiers are unreachable. | Yes: drop odds on custom KBD | **Quirk: keep this order** (hard-code the effective three-step table). | unchanged |
| H8 | **Plugin registration order**: jar entry order (`PluginJarLoader.java:39-47` into an `ArrayList`) used by `initPlugins` `PluginHandler.java:70-120` | Not hash order, but build-arbitrary. The local `plugins.jar` is untracked and **not sorted** (the first out-of-order entry is `authentic/misc/MagicalPool.class`, 70th of 472). It decides:<br>- the world quest list (`World.java:701-718` → the quest packet, `ActionSender.java:1160-1173`);<br>- the minigame list;<br>- the shop list and the order `ShopRestockEvent`s are inserted (`PluginHandler.java:107-114`);<br>- `AbstractRegistrar` init order (`:84-88`);<br>- which `DefaultHandler` wins (`:71`; there is only one). | Yes: quest-list order in the custom client. Authentic arrays are indexed by quest id (`ActionSender.java:1173`), so they are unaffected **(inf)** | **Pin one order for both servers: sorted by binary class name.** That is a reference patch, and fastrsc builds the same list. | the classes are shared per JVM (`lab/main:PluginJarLoader.java:38-53`), order still jar order |
| H9 | **Random player** `World.getRandomPlayer` `World.java:320-327`: `CHM` keys (`EntityList.java:24,135-141`) plus `Math.random()` | CHM key order depends on table history, and the draw is unseeded | Admin `::pr`/Lain possession only (`Mob.java:572-584`, `Event.java:554`) | Seeded uniform choice over online players. List order is then irrelevant; use ascending index. | the draw moved to `getRandom()` (fork C2) |
| H10 | **Admin and player listings in hash order**:<br>- IP bans/mutes `HashMap<String,Long>`: `SuperModerator.java:484-496,680-693`, `Admins.java:786-815,826-855`;<br>- `::kills`/`::kc` `HashMap<Integer,Integer>` kill cache: `RegularPlayer.java:98,1148,1164`, `Player.java:111`;<br>- `Group.GROUP_NAMES` (keys 0-10, so ascending): `RegularPlayer.java:1035`, `Event.java:1023`;<br>- event profiling: `GameEventHandler.java:147-198` (wall-clock values anyway);<br>- `::droptest` output: `Development.java:1047` | Deterministic given the same history. The IP maps are read unsynchronised while the IO threads write them (§2 T2) | Yes: message order (`::kills` for any player when `NPC_KILL_LIST` is on) | **Keep `java.util.HashMap` order.** The kill cache is filled in DB load order, then in first-kill order **(inf: DB row order)**. | unchanged |
| H11 | **Saved-row order**:<br>- `questStages` CHM `Player.java:113` → `GameDatabase.java:982`;<br>- `killCache` → `GameDatabase.java:1028-1032`;<br>- the cache and attribute maps. | Deterministic (Integer and String keys) | Only if rows are compared in insert order, or ids auto-increment **(inf)** | Compare saved rows as sets keyed by natural key. Nothing to pin. | unchanged |

### 1.3 Checked and cleared

Each of these is a lookup only, or iterates in a way that cannot change output.

| Collection | Why it is safe |
|---|---|
| `PluginHandler.triggerTypes` `HashSet<Class>` `:45`; `explodeClassTree` `:136-147` | `contains` only; the method has no callers |
| `RSCPacketFilter` maps `:77-86` | Synchronised lookups. The iterations are `cleanIdleConnections` (disabled by `if (true) return 0`, `:519-523`) and `recalculateLoggedInCounts` (count only, `:744-772`). The hazard is the wall clock (§2 T2) |
| `Player.trackedDamageFromMob` `HashMap<UUID>` `Player.java:385,4525-4549` | get, put, remove |
| `Player.knownPlayersAppearanceIDs` `Player.java:123,669-688` | linear search for a unique key |
| `PlayerSettings.attackedBy/attackedBy2` `PlayerSettings.java:31-32,120-141` | get, put, clear (`Player.java:2219`) |
| `World.playerUnderAttackMap/npcUnderAttackMap` (identity-keyed CHM) `World.java:115-116,986-994` | lookups |
| `World.sceneryLocs` `World.java:112,1066-1070`; `RegionManager.regions` `RegionManager.java:21,186-195` | Lookups. The one iteration is `HourlyResetEvent.java:35-43`: each region's objects are replaced in that region's own insertion order, and viewers rescan regions in fixed order, so the cross-region order does not reach bytes **(inf)** |
| `MessageFilter` goodword restore `HashMap<Integer,String>` `MessageFilter.java:183-243` | restores disjoint ranges, so the result does not depend on order **(inf)** |
| `Constants.spellMap` (enum keys, identity hash) `Constants.java:232,283-295` | search by value; the values are unique |
| `Certer.certToItemIds` searched by value, last match wins (`CustomCerter.java:118-122,196-200`) | the values are unique (checked `Certer.java:70-140`) |
| `EntityHandler.objectFishing/objectWoodcutting` `EntityHandler.java:215-224` | each boot-time rate calculation is independent |
| `RangeUtils` sets and map `RangeUtils.java:33-90,229-230` | `ImmutableSet`/`ImmutableMap`, used for `contains` only |
| `GameNotifyEvent` maps, `GameStateEvent.tasks`, `PluginTask.tasksMap`, `Areas.areas`, `Cache.storage`, `Entity.attributes`, `Item.attributes` | no iteration found (grep for `keySet`/`entrySet`/`values` over `src` and `plugins`) |
| `ItemWieldableDef.getStatsRequired` `:81-83` | no callers |
| Agility obstacle sets `AgilityUtils.java:12-36` | membership only |
| `Quest.nameMap`, `Skill.nameMap` init loops `Quest.java:142`, `Skill.java:89` | ids are explicit, so insertion order does not matter |
| `SheepHerder.npcEventMap`, `LegendsQuestHolyWater.playerEventMap` (identity keys) | get, put, remove (statics, §3 F3/F4) |
| `Region.equals` compares `regionY` with itself (`Region.java:292`) | Never reached inside `HashMap`: the full spread hash is compared first, and `(x<<16)\|y` is injective in range **(inf: regionY < 65536)**. A latent bug only |
| `EntityList` indices | allocated smallest-free from a `PriorityQueue` (`EntityList.java:38-40,55`), iterated in index order (`:101-107`) |
| `FishingTrawler` `parallelStream` `FishingTrawler.java:134` | its one subscriber is `World` (`World.java:68,979-983`) |
| `Mob.startCombat` UUID compare `Mob.java:727` | chooses a lock only |

---

## 2. Cross-thread handoffs

### 2.1 Thread inventory

| Thread | Created at | Period | Bound to the server's RNG in the fork? |
|---|---|---|---|
| GameThread (scheduled executor) | `Server.java:338-344` | polls every 10 ms; a tick is due when the wall clock says so (`:699-702`) | yes |
| EventHandler pool | `GameEventHandler.java:43-44` | per tick (`invokeAll`, `:87,111`) | yes (`NamedThreadFactory` extends `ServerAwareThreadFactory`, `lab/main:NamedThreadFactory.java:7`) |
| PluginThread pool (cached) | `PluginHandler.java:154,306-308` | per plugin task | yes |
| LoginThread | `LoginExecutor.java:76-86` | 50 ms | yes |
| AuctionHouseThread | `Market.java:170-181` | 50 ms | yes |
| DiscordServiceThread, plus JDA's own threads | `DiscordService.java:739-747`, `:102-112` | 50 ms; JDA callbacks whenever they arrive | the service thread yes; **JDA threads no (inf)** |
| SqlThread, SqlLoggingThread, OnlineMonitorThread | `Server.java:296-313` | on submit | yes |
| DbKeepAliveThread | `Server.java:361-375` | 10 min | yes |
| MySqlGameLogger, PcapLoggerService | `MySqlGameLogger.java:53-59`, `PcapLoggerService.java:38-44` | 50 ms | yes |
| Netty boss and worker (TCP, WS) | `Server.java:458-473` | IO | yes |
| **Session-ID thread, one per connection** | `RSCConnectionHandler.java:43-44` (`new Thread`) | one shot after 640 ms | **no**: it falls back to the shared unseeded `rand` (`lab/main:DataConversions.java:46-48,431`) |
| `::droptest` thread | `Development.java:793-796` | one shot | no |
| Main/Init thread | `Server.java:231-240` | `checkShutdown` on every server once a second | n/a |

### 2.2 Handoffs

| # | What crosses | How the landing tick varies | Data race | Tick-anchored rule | Fork's gate waits? |
|---|---|---|---|---|---|
| T1 | **Netty → game: in-game packets.**<br>- `RSCConnectionHandler.java:110-117` → `Player.addToPacketQueue` `Player.java:2401-2411`;<br>- drained at the player's own PID slot in `processTick` (`:2413-2414`, `:2473-2538`). | A packet decoded before the player's slot in tick T lands in T, otherwise in T+1. The outcome depends on wall-clock arrival **and** on the player's PID position. | `incomingPackets.size()` is read outside the lock (`:2405`), and over `PACKET_LIMIT` = 100 (`ServerConfiguration.java:455`) packets are **silently dropped**. `updateClientActivity` writes `lastClientActivity` from the IO thread (`:2370-2372`). | The input log gives each frame's tick. Frames are held off-thread and appended to the queue **before phase 1 of that tick**, never mid-tick. The drop limit counts what one tick received. | **Yes**: every byte up to each client's acknowledged count must be read and queued (`lab/main:LockstepGate.java:262-271,325`; counter at `lab/main:RSCConnectionHandler.java:121`). A client that never acks is not waited for. |
| T2 | **Netty: connection control and the packet filter.**<br>- `channelRegistered`: rate and count limits, and `ipBanHost` on violation (`RSCConnectionHandler.java:125-134`, `RSCPacketFilter.java:381-420`);<br>- PPS check on every packet (`:110-115`, `RSCPacketFilter.java:345-379`), which closes the channel;<br>- `channelUnregistered`: `player.unregister(…)` (`RSCConnectionHandler.java:137-151`). | All windows are wall clock (`currentTimeMillis`, `RSCPacketFilter.java:444-690`). The unregister request is picked up by whichever tick's logout phase runs next (`Player.java:2453-2465`, `Server.java:731-733`). | `unregister` is a non-atomic check-then-set (`Player.java:972-978`) on a non-volatile field (`:374`), racing game-thread calls. `getIpBans()`/`getIpMutes()` hand out the live `HashMap`, which commands iterate unlocked (H10). | Connects, disconnects and closes are input-log events applied at a tick boundary. Rate limits count ticks, not milliseconds (design §2). | No; the filter moved to `now()` (`lab/main:RSCPacketFilter.java`, 62 lines changed) |
| T3 | **Netty pre-login: login decode and server configs.**<br>- `processLogin` runs on the IO thread: RSA decrypt, builds a `LoginRequest`, `LoginExecutor.add` (`RSCConnectionHandler.java:105-107`, `LoginPacketHandler.java:196-233`);<br>- opcode 19 writes the configs straight to the channel (`RSCConnectionHandler.java:96-103`, `ActionSender.java:689ff`);<br>- opcode 32 sets the long-session flag (`:77-93`). | The configs are sent before any tick and read config only, so their content is deterministic. The login lands as in T5. | none found beyond T2 and T4 | Treat each as an input event at its tick. Configs are written at that boundary. | partly (bytes handled, T1) |
| T4 | **Session-ID thread.**<br>- Sleeps `SESSION_ID_SENDER_TIMER` = 640 ms of wall clock (`RSCSessionIdSender.java:26`, `ServerConfiguration.java:437`);<br>- draws from the **game's static RNG** (`:28` → `Functions.java:1471` → `DataConversions.java:46,493-494`);<br>- writes 4 or 8 bytes straight to the channel (`:30-44`), or nothing if the client already sent (`RSCConnectionHandler.java:67`). | Whether the bytes are sent at all depends on the client's first bytes beating a 640 ms wall timer. When they are sent, they land at an arbitrary moment relative to ticks. | In upstream, the draw shifts the game's shared RNG at an arbitrary point mid-tick, so every later roll changes. There is also a check-then-act race between `:30`/`:37` and `canSendSessionId.set(false)` at `RSCConnectionHandler.java:67`. | Connect at tick T. At the boundary of tick T+⌈640/tick⌉, send the ID only if no inbound bytes landed in between. Use 8 bytes if packet 32 landed first. Draw the ID from a keyed stream (`session-id/<connection>`). | **No.** Unchanged (`lab/main:RSCSessionIdSender.java:26-28`). In the fork the thread is unbound, so the ID comes from the unseeded fallback and the 4 or 8 wire bytes differ on every run. |
| T5 | **LoginThread: logins.**<br>- `validateLogin` reads world state from the login thread: player count (`LoginRequest.java:240`), already-logged-in (`:244`), packet filter (`:172`).<br>- Writes the response byte from the login thread (`:136` → `LoginPacketHandler.java:198-205`).<br>- `loadPlayer` builds the `Player`, whose UUID comes from its username hash (`Player.java:452`) (`:139`).<br>- `setLoggedIn(true)` off-thread (`:140`).<br>- Queues "Login Player" (`:144-158`). That event runs in the next tick's phase 1: it sets ISAAC and `attachment.player`, fires `PlayerLoginTrigger` and calls `sendLogin`, which registers the player (`LoginPacketHandler.java:208-231`, `ActionSender.java:2068`, `World.java:672-676`). | The join tick depends on the 50 ms pass phase relative to the tick, so it is the first or a later tick after arrival. Over the 5-per-tick cap, a login is dropped (H3). Bytes the client sends between the response and the join tick are decoded **without ISAAC** (`RSCProtocolDecoder.java:163-164`, attached at `LoginPacketHandler.java:209-213`) and take the `player == null` branch (`RSCConnectionHandler.java:94-108`). | `PlayerList.playerHashIndex` is a plain `HashMap` (`PlayerList.java:9`): the login thread reads it while the game thread adds and removes. Two logins for one account in different passes before the first join both pass `:244` **(inf: a second `Player` is loaded; `registerPlayer`'s `contains` (`World.java:673`) skips it, but its attachment is already set)**. | Each tick's batch is validated at the boundary against the world as it stands there, in the seeded order of H3. The response is written in that tick's flush. The join is queued for the next tick's phase 1. Inbound bytes after the response are held until the join and decoded with ISAAC. | **Yes, in host-exclusive mode**: `loginExecutor.idle()` = nothing queued or processing in logins **or generic requests** (`lab/main:LoginExecutor.java:65-67`, `lab/main:LockstepGate.java:208`). `loginsInFlight` only keeps an empty world ticking (`:233-235`). In client-paced mode the login thread is not waited for (`:225-249`). |
| T6 | **LoginThread: saves and logout removal.**<br>- `Player.save` → `PlayerSaveRequest` (`Player.java:2705-2716`), processed first in each pass (`LoginExecutor.java:62`).<br>- `savePlayer` reads the live player on the login thread (`PlayerSaveRequest.java:43`).<br>- On logout, `logoutSaveSuccess` (`:60-73`) stops the player's events, removes the player from the region and the list (`:65-67`), and calls `setLoggedIn(false)`. It then alerts **every other player's** friend list (`:75-79`, packets queued into their outgoing lists) and detaches clan and party (`:81-82`). All of it runs off-thread, mid-tick. | Removal happens whenever the DB write finishes. That can be between two PID slots or during `sendUpdates`, so a player can vanish partway through a tick's update phase **(inf)**. Friend "offline" packets land in whichever flush follows. | The save snapshot is torn, because the game thread keeps mutating inventory, bank and stats during the write. The event store is locked, but region and list removal race game-thread iteration (the `EntityList` iterator takes a snapshot, `EntityList.java:101-107`; `PlayerList`'s map does not). | Snapshot the player **on the game thread** at a tick boundary and write it async. Apply removal, alerts and clan/party detach at the first boundary after the commit. In test mode the tick waits for the commit. Matches design §2 ("Logout removal … lands at a tick boundary"). | **No**: `idle()` leaves out `saveRequests` (`lab/main:LoginExecutor.java:65-67`); `logoutSaveSuccess` is unchanged (`lab/main:PlayerSaveRequest.java:60-66`) |
| T7 | **LoginThread: generic requests** (bank PIN set/change/verify, password change, recovery).<br>- The plugin polls `while (!request.isProcessed()) delay();` (`Functions.java:884-889,910-915,948-953,977-982`); `processed` is non-volatile (`LoginExecutorProcess.java:4-9`).<br>- `BankPinVerifyRequest` sends messages and sets the `bankpin` attribute from the login thread (`BankPinVerifyRequest.java:46-72`).<br>- Callers: `SecuritySettingsHandler.java:35-97`. | The plugin resumes on the first tick after the pass, and the messages land in the next flush, whichever tick that is. | There is no happens-before between the login thread's write of `processed` and the plugin thread's read; only the pause and resume handoff orders them **(inf)**. | Complete at a boundary; the plugin resumes the tick after; test mode waits. | **Yes** (host-exclusive), through `genericRequests` in `idle()` |
| T8 | **SqlThread.**<br>- `::alts` posts its replies as `ImmediateEvent`s (`PlayerModerator.java:119-200`);<br>- DB keepalive (`Server.java:366-375`), no game effect. | The replies land on the first tick after the query returns. | none (the replies go through the event store) | Completions land at a boundary; test mode waits. | No |
| T9 | **SqlLoggingThread and MySqlGameLogger.**<br>- Drop logs `Npc.java:523,602,621` capture `owner`/`this` and read them when they run;<br>- the game-logger queue is an `ArrayBlockingQueue(10000)` (`MySqlGameLogger.java:37`) whose `add` throws into game code when full (design §7). | No way back into the game | The rows may reflect state from after the drop **(inf)** | A bounded writer that never throws; DB-only. | No (not needed) |
| T10 | **OnlineMonitorThread.**<br>- Every tick, `checkAndRespondToServerNotHavingAccessToInternet` (`Server.java:729,799-860`) submits a reachability probe and reads the non-volatile `onlineReachable`.<br>- If it reads false, the **game thread blocks in a loop** (`:826-834`) and unloads every player after 10 s of wall clock.<br>- Active only with `MONITOR_ONLINE` set and `MONITOR_IP` other than `localhost`. | arbitrary | the `onlineReachable` read/write | Off in test mode. In fastrsc, a monitor outage is an operator event at a boundary. | No |
| T11 | **AuctionHouseThread.**<br>- The game thread queues tasks (`Market.java:46-73`).<br>- The market thread runs them every 50 ms (`:142-152`). `BuyMarketItemTask` and the others **mutate the inventory and bank and send boxes and messages from the market thread** (`BuyMarketItemTask.java:55-91`; `NewMarketItemTask.java:54-75`).<br>- Expiry runs on a 60 s wall timer and messages sellers (`:75-107,145`).<br>- `auctionItems` is cleared and replaced (`:131-140`) while the game thread and the JDA thread read it (`DiscordService.java:158`). | A task runs up to 50 ms after it is queued, which can be in the same tick it was queued or later. Its packets land in the next flush. | Inventory and bank are mutated concurrently with the tick: a real data race. `auctionItems` is swapped without publication. | Drain market tasks on the game thread at a fixed phase. Or compute them async against a snapshot and apply them at the boundary. Test mode waits. Expiry runs on the tick clock. | **Partly**: `Market.idle()` (`lab/main:Market.java:163`) must hold before a tick starts, for up to 1 s (`lab/main:LockstepGate.java:211-223,245`). A task still runs **concurrently with the tick it was queued in** **(inf from the 50 ms schedule)**. |
| T12 | **Discord JDA listener** (`DiscordService.java:115-345`).<br>- Cross-chat sends GLOBAL_CHAT to every player from the JDA thread (`:331-338`, via `Player.write`'s queue, `Player.java:694-700`).<br>- `!pair` writes the player's cache (`:140-145`, store at `:144`).<br>- `!auctions` reads `auctionItems` (`:157-158`).<br>- The service thread (`:707-736`) only sends out. | Lands in each player's next flush; the order against in-game global chat varies. | cache and market reads and writes; packet building off-thread (see T15) | An inbound Discord message is an input event applied at a boundary. It is cross-world traffic, so it goes on the §8 message bus. | No |
| T13 | **PluginThreads.**<br>- Content runs off the game thread under a spin handoff: `PluginTickEvent.run` waits with `sleep(1)` until the task pauses or completes (`PluginTickEvent.java:27-58`).<br>- `PluginTask.pause` uses `wait()` (`PluginTask.java:89-94`). | Serial in practice. The **linger race**: the thread can deregister before its `Future` is done, so the event survives one tick and rejects the next same-key click (`:43-58`, design §2). | The `Future`-done flag against the thread-running flag | Continuations on the game thread (design §5). The linger outcome is pinned once (design §10). | No (outside its scope) |
| T14 | **EventHandler pool** (`GameEventHandler.java:33-45`). | Serial while `WANT_THREADING__BREAK_PID_PRIORITY` is off (`:35-42`). With it on, events run in parallel, which is nondeterministic. | only with the option on | Keep the option off (design §5 drops it). | n/a |
| T15 | **Writes and encoding off the game thread.**<br>- `Player.write` from any thread appends to `outgoingPackets` (`Player.java:694-700`). The flush happens at `sendUpdates` (`:2540-2567`).<br>- Direct `writeAndFlush` calls skip the queue: the login response (`LoginPacketHandler.java:201`), the session ID (`RSCSessionIdSender.java:32-41`), the configs.<br>- The ISAAC opcode is encoded on the IO thread at encode time (`RSCProtocolEncoderMain.java:65,89,95`).<br>- Chat strings are enciphered through the static `StringEncryption.chatBuffer` (`StringEncryption.java:63`, §3 A3). | A packet appended from another thread joins whichever tick's flush comes next, in submission order across threads. | ISAAC advances once per encoded packet, so a different interleaving changes every later opcode byte. Concurrent enciphering garbles chat **(inf: depends on whether the off-thread path enciphers)**. | Only the game thread builds packets. Off-thread work posts results to be applied at a boundary. One flush per player per tick (design §5). | No |
| T16 | **GameThread timing itself.**<br>- The tick is due by the wall clock (`Server.java:699-702`).<br>- The tick number is derived from timestamps (`:1163-1165`), and late ticks are **skipped** (`:955-960`), so `tick % SHUFFLE_PID_ORDER_INTERVAL` (`:717`) can be stepped over.<br>- An hourly SSL refresh runs on the same executor (`:484-491`) and can delay a tick.<br>- The main thread runs `checkShutdown` on every server once a second (`:231-240`). | Wall clock | — | The tick number is a counter with no skipping (fork: lockstep tick). The SSL refresh moves off the game executor. | yes (the fork's lockstep loop, `lab/main:Server.java:775-896`) |
| T17 | **`::droptest` thread** (`Development.java:793-796,974-1070`) draws rolls from the shared RNG and messages the admin from that thread. | arbitrary | RNG stream shift in upstream | Run it on its own keyed stream; post the output at a boundary. | No |
| T18 | **`FishingTrawler` `parallelStream`** (`FishingTrawler.java:134`) | It may run its single subscriber on a ForkJoin thread **(inf)** | `World.fishingTrawler` is a CHM, so this is benign | Plain loop. | n/a |

### 2.3 What the fork's LockstepGate waits for

What it waits for, or holds, before a tick:

| Condition | Mode | Where |
|---|---|---|
| Every inbound byte the client says it wrote has been read and queued (T1) | host-exclusive | `lab/main:LockstepGate.java:208,262-271` |
| Every following client has acknowledged the last bundle and its bytes are handled; stall cap 1 s | client-paced | `:244-249,309-331`; cap `:54,236-243` |
| Logins and generic requests idle, saves excluded (T5, T7) | host-exclusive only | `:208`; `lab/main:LoginExecutor.java:65-67` |
| Market queue empty and no task running, for at most 1 s (T11) | both | `:211-223,245`; `lab/main:Market.java:163` |
| An empty world holds still until a login is in flight | client-paced, no before-tick hook | `:228-235` |
| Joins are held for the next tick and queued in username order | both | `:372-410` |

What it does not wait for:
- the session-ID thread (T4);
- saves and logout removal (T6);
- SqlThread replies (T8);
- Discord/JDA (T12), OnlineMonitor (T10) and `::droptest` (T17);
- a market task that runs during the tick it was queued in (T11);
- the login thread in client-paced mode (T5).

### 2.4 The rule, stated once

Every off-thread result is posted to a per-world inbox and applied **only at a tick boundary**, before
phase 1, in the order the inbox defines. The orders are:
- input-log order for network events;
- a seeded permutation where upstream is random (H3);
- completion order for DB results.

In test mode, the tick at that boundary waits until every result posted for it has completed: saves,
logins, generic requests, SQL replies, market tasks and session IDs. Only the game thread builds and
encodes packets.

---

## 3. Static mutable state

How the candidates were found:
- A script listed every static field that is not a `final` primitive, String or Logger: 421 candidates (215 non-final, 206 `static final` of a mutable type).
- A second pass found every write to each one: 99 have writers.
- Each of those 99 was read.

Lists: `docs/data/statics.txt` and `docs/data/static_writes.txt`.

**Plugin statics are per server in upstream, but JVM-wide in the fork.**
- Upstream builds a fresh `URLClassLoader` over `plugins.jar` in every `PluginHandler` (`PluginJarLoader.java:35-47`; the jar is built apart from the server, `build.xml:14-30`). So each `Server` has its own plugin classes **(inf: only while the plugin classes are not also on the parent classpath, since delegation is parent-first)**.
- The fork shares one set of plugin classes per JVM (`lab/main:PluginJarLoader.java:38-53`). Group F below is therefore JVM-wide in the fork, and per server in upstream. Everything under `src` is JVM-wide in both.

### A. Mutable shared game state

| # | Field | Holds / writers | If two worlds share it | Visible | Fix | Fork |
|---|---|---|---|---|---|---|
| A1 | `Server.serversList` `Server.java:75` | name → Server; put at boot, removed at unload; duplicate names rejected `:348` | `closeProcess` (`:169-194`), from `::shutdown` (`Admins.java:918`) and `DailyShutdownEvent.java:30`, shuts down **every** server. The event-pool size divides by `serversList.size()` (`GameEventHandler.java:38`). | yes | registry per deployment; scope `closeProcess` to one world | unchanged |
| A2 | `PidShuffler.pidProcessingOrder` and `random` `PidShuffler.java:6,8` | PID order; `init()` at each boot (`Server.java:389`); shuffled every interval (`:718`) and by `::shufflepid` (`Event.java:1424`) | Each world's PID order depends on the other worlds' boots, ticks and commands. Read at `Server.java:711`, `CombatEvent.java:48`, `Player.java:4579`. | yes: who acts first | per-world instance on a keyed stream | **fixed**: instance per server, drawn from the server RNG (`lab/main:PidShuffler.java`, `lab/main:Server.java:97,423,837`) |
| A3 | `StringEncryption.chatBuffer` `StringEncryption.java:63` (one static instance, `DataConversions.java:32`) | scratch `char[5096]` behind every `encipher` (`PacketBuilder.java:301-303`; `Payload235Generator.java:532,538,641`) | concurrent enciphering garbles chat and PM bytes; also inside one world (T15) | yes | buffer per call | unchanged |
| A4 | `BZState.rb` `BZState.java:4` | BZip2 work buffer (`BZLib.java:48,148,180-181`; `JContent.java:22`) | two worlds loading JAG maps at once corrupt the terrain **(inf)** | yes | buffer per call | unchanged; the fork's `TERRAIN` cache narrows it to concurrent cold boots |
| A5 | `MessageFilter.badwords/goodwords/alertwords` `MessageFilter.java:23-25` | reloaded at each Server construction (`Server.java:314`); edited by mod commands (`Moderator.java:227-409`, `Development.java:143-168`) | one world's edit filters all worlds; an unsynchronised `ArrayList` edit can throw CME | yes | filter per realm | **partly**: published through volatile (`lab/main:MessageFilter.java:23-32`); edits still unsynchronised |
| A6 | `StringUtil.badwordsJag/goodwordsJag` `StringUtil.java:19-20` | refilled in place at each boot (`:410-435`) | race only | rare | publish immutably | **fixed** |
| A7 | `DataConversions.timeFormatter/dateFormatter` (`SimpleDateFormat`) `DataConversions.java:43-44` | used by `RegularPlayer.java:593,599` and `GameReport.java:46` | concurrent formatting can garble a date | yes | `DateTimeFormatter` | unchanged |
| A8 | `PluginTask.tasksMap` `PluginTask.java:26` | thread name → task | keyed by `"<server> : PluginThread-N"` (`PluginHandler.java:55`), and names are unique (`Server.java:348`) | no | goes away with continuations | unchanged |
| A9 | `SystemUtil.exit` (19 call sites) | exits the JVM | one world's failure kills every world | yes | throw to the world's owner | **fixed for embedded**: `lab/main:SystemUtil.java:12` |
| A10 | Shared working-directory files: word lists, `words.list`, `client.pem`/`server.pem`, `ipbans.txt`/`ipmutes.txt` (`RSCPacketFilter.java:70-73`), `<SERVER_NAME>.tok` (`DiscordService.java:74`) | edited by mod commands and IP bans | one world's ban or edit reaches another at its next boot | yes | data directory per world | still shared: one `ServerFiles.root` per JVM |

### B. Config-dependent tables loaded once per JVM

| # | Field | Holds / writers | If shared | Visible | Fix | Fork |
|---|---|---|---|---|---|---|
| B1 | **`Skill.nameMap`** `Skill.java:7`; `init` `:86-100` | skill name → index. The set depends on `INFLUENCE_INSTEAD_QP`, `WANT_RUNECRAFT` and `WANT_HARVESTING` (`Skills.java:205-257`); built at each `new Constants` (`Server.java:262`) | **Upstream cannot build a second Server in a JVM**: `Skill.java:87-88` throws "Skill enum already initialized" | yes: stat indices in every stats packet | skill table per realm, held by the world | **partly**: an identical set is accepted, a different one still throws (`lab/main:Skill.java:122-128`). So authentic and Cabbage worlds cannot share a JVM. |
| B2 | `CaptchaGenerator.prerenderedSleepwords(Special)` and the `using…` flags `CaptchaGenerator.java:29-34` | append-only loads at boot (`:90-190`; `Server.java:391-400`) | A world configured without prerendered images serves them anyway. Each boot doubles the list, which changes `random(0, size-1)` → image (`:65`). | yes: sleep image bytes | built per realm, then immutable | paths only |
| B3 | `CaptchaGenerator.words/colors/loadedFonts` `:23-28` | static init; each font size is a `random(25,35)` draw at **class-init time** (`:382`) | the first world to touch the class loses N RNG draws mid-run | yes: RNG divergence | build at realm load on its own stream | unchanged |
| B4 | `Crypto.publicKey/privateKey` `Crypto.java:43-44` | RSA pair, loaded or generated at each boot (`:49-52,95-120`; `Server.java:453`) | two first boots can write mismatched key files, and logins then fail **(inf)** | yes | key per realm | paths only |

### C. RNGs

| # | Source | Effect when shared | Fix | Fork |
|---|---|---|---|---|
| C1 | `DataConversions.rand` `DataConversions.java:46` (`random` `:487,494`, `getRandom` `:420`; about 330 call sites) | one unseeded stream for the whole JVM; draws from every world and thread interleave | keyed streams per world, purpose and owner | **per server**: a `CountingRandom` (`lab/main:ServerConfiguration.java:91-94`) bound per thread (`lab/main:DataConversions.java:46-48,431`). An unbound thread falls back to the shared `rand`: the session-ID thread (T4), and JDA's threads **(inf)**. Each server still has **one** stream shared by its game, login, Netty and plugin threads, not keyed streams. |
| C2 | `Math.random()` at 15 sites (`CombatFormula.java:117`, `OSRSCombatFormula.java:21`, `DragonFireBreath.java:85`, `ObjectFishingDef.java:68`, `DataConversions.java:425`, `RandomUsername.java:13,19,40`, `World.java:323`, `Tourist_Trap_Mechanism.java:267,280`, `WatchTowerObstacles.java:503`, `Fishing.java:407`, `Woodcutting.java:179`) | same as C1 | keyed streams | **fixed**: all moved to `getRandom()` |
| C3 | `new Random()` per call (`Crafting.java:1245`, `RegularPlayer.java:1206`) | unseeded | keyed stream | **fixed** |
| C4 | `PidShuffler.random` `PidShuffler.java:6,19` | see A2 | keyed stream per world | **fixed** |
| C5 | `DataConversions.secureRandom` `:47,125`; `BCrypt.java:697` | salts only | leave | unchanged |
| C6 | `UUID.randomUUID()` (`Mob.java:167`, `GameTickEvent.java:36`) | orders the hash maps of §1 H2 | resolve H2; the UUIDs can then stay | unchanged |

### D. Counters and IDs

| # | Field | Effect | Fix | Fork |
|---|---|---|---|---|
| D1 | `Packet.nextPacketNumber` `Packet.java:9,29,228-230` | unsynchronised `++` from Netty and game threads; `getPacketNumber()` has no callers | delete | unchanged |
| D2 | fork-only `EmbeddedServer.SEQUENCE` `lab/main:EmbeddedServer.java:34,99` | names servers `embedded<N>` in JVM boot order. `SERVER_NAME` reaches the custom client in the configs packet (`ActionSender.java:809`) and in friend world names (`:633`), so these bytes change with test order | derive the name from the world id | fork-introduced |

### E. Harmless if immutable after load

No writer was found after class init or boot.

| Fields | Note |
|---|---|
| Id enums' `byId`/`byName` (`ItemId.java:1663-1664`, `NpcId.java:843-844`, `SceneryId.java:1319`, `BoundaryId.java:225`, `AppearanceId.java:293`, `AppearanceId38.java:130`); `*Options.byId`; `DatabaseType.byType`; `UsernameChangeType.byId`; `Gauntlets.byId`; `PreferredLanguage.byLocale`; `MessageType.map` | filled from enum constants |
| `Constants.reportReasons/reportDiscordColours/spellMap` (`Constants.java:146,189,232`); `Group.GROUP_NAMES`; `Areas.areas`; `Point.wildernessLocations`; `RangeUtils.*`; `FastMath` tables; `PacketBuilder.BIT_MASK_OUT`; `StringUtil.characterLookupTable`; `StringEncryption` dictionaries | static init. Several are `public` and mutable: make them unmodifiable. |
| Parser and generator opcode maps; `PayloadValidator`; `ReverseOpcodeLookup`; `AppearanceRetroConverter` | static init |
| `PayloadProcessorManager.payloadProcessors` `:18` | one handler instance per opcode per JVM; the handlers have no instance fields |
| `SpellHandler.staffs/elementalRunes` `:52,58` | read only **(inf)** |
| `QueriesManager.QUERIES`, `AvatarGenerator.*`, `PersistenceManager.xstream`, `NamedParameterQuery.OBJECT_MAPPER`, digest instances (use synchronised at `DataConversions.java:96-116`) | thread-safe in use |
| Loggers, `Duel.LOGGER`, `PathValidation.DEBUG*` | harmless |

### F. Plugin statics

Per server in upstream, JVM-wide in the fork.

| # | Field | Holds / writers | If shared | Visible | Fix | Fork |
|---|---|---|---|---|---|---|
| F1 | `Quest.nameMap` `shared/constants/Quest.java:13` | quest → (id, reward). Cleared and refilled from `QuestRewardRegistrar.init` (`:20-432`). The rewards depend on `DIVIDED_GOOD_EVIL` and `INFLUENCE_INSTEAD_QP`. | The last world to init sets every world's rewards, and a reader that races the clear sees NONE. | yes | per realm | **partly**: published whole (`lab/main:Quest.java:18,137,143`); the last init still wins |
| F2 | `HerosQuest.gripReturnEvent` `HerosQuest.java:38` | one `AtomicReference`, set `:673-682`, cleared `:731-736` | One slot for every world. One world's Grip kill loses another world's event reference. | yes (rare) | per world | unchanged |
| F3 | `SheepHerder.npcEventMap` `SheepHerder.java:42` | `HashMap<Npc,…>` | two game threads mutating it corrupt the map | rare | an NPC attribute | **fixed**: CHM (`lab/main:SheepHerder.java:44`) |
| F4 | `LegendsQuestHolyWater.playerEventMap` `:21` | `HashMap<Player,…>` | same as F3 | rare | a player attribute | **fixed** (`lab/main:…:23`) |
| F5 | `Tourist_Trap_Mechanism.protoDartSmithRates/FletchRates` `:35-36` | lazily built; `defineSuccessRates` (`:284-299`) publishes the array **before** filling it | another world reads zeros, so the smith or fletch fails | yes (rare) | build, then publish | unchanged |
| F6 | `Development.abortFlag` `:44` | dev cycle abort | one world's abort stops another's cycle | dev | per player | unchanged |
| F7 | `messagePrefix`/`badSyntaxPrefix` in 7 command classes (e.g. `Admins.java:60-61,92-97`) | set by whichever world first runs a command | no conf sets them (`ServerConfiguration.java:34-35`) | no | make final | unchanged |
| F8 | about 160 more: `GnomeField.instance`, `Present` tables, `Death` points, non-final plugin "constants" (e.g. `TouristTrap.java:43-58`, `WatchTowerObstacles.java:31-58`, `Bankers.java:24`, agility obstacle sets), `Certer` tables | never written after init | harmless | no | make final or unmodifiable | unchanged |

### Statics the fork introduced

| Field (`lab/main`) | Risk |
|---|---|
| `ServerFiles.root`, `JSON_CACHE` (`ServerFiles.java:24,27`) | one data root per JVM (A10); the parsed JSON is safe only while every caller just reads it **(inf)** |
| `PersistenceManager.DEFINITIONS` `:40` | safe while no world writes a definition (not checked type by type) |
| `WorldLoader.TERRAIN`/`SECTOR_BYTES` (`:591,597`), `JContent.OPENED` `:39`, `WorldPopulator.SCENERY_LOCS` `:421` | copied per world. Keyed by `BASED_MAP_DATA`/`MEMBER_WORLD`/`WANT_CUSTOM_LANDSCAPE`, so they leak if any other setting shapes terrain **(inf)** |
| `PluginJarLoader.sharedClasses` `:38` | makes every group F static JVM-wide |
| `EmbeddedServer.SEQUENCE` | D2 |
| `DataConversions.BOUND` plus the shared fallback `rand` | C1 |

### Totals

| Group | Items | Visible if shared | Fixed in fork | Partly fixed | Unfixed |
|---|---|---|---|---|---|
| A | 10 | 6 | 3 (A2, A6, A9 embedded-only) | 1 | 6 |
| B | 4 | 4 | 0 | 1 | 3 |
| C | 6 | 5 | 3 | 1 | 2 |
| D | 2 (one fork-only) | 1 | — | — | 2 |
| E | about 40 fields | 0 | n/a | n/a | n/a |
| F | 7 that matter, about 160 harmless | 3 | 2 | 1 | 4 |

The five most serious:
1. `Skill.nameMap` (B1).
2. The RNG leak (C1). In the fork it comes from the unbound session-ID and JDA threads, plus one stream per server instead of keyed streams.
3. `StringEncryption.chatBuffer` (A3).
4. The `CaptchaGenerator` statics (B2, B3).
5. The plugin statics the fork made JVM-wide (F1, F2, F5).

`PidShuffler` (A2) would top the list, but the fork has fixed it.

---

## 4. Plugin block overlap

### 4.1 Dispatch semantics

- `handlePlugin` (`PluginHandler.java:185-230`) calls `block<X>` on **every** registered instance of the trigger, in `HashMultimap` order (H1).
- **Every** instance that returns true gets its `on<X>` queued as its own `PluginTickEvent` (`:209-213`, `:276-294`). The default handler runs only if none blocked (`:220-223`).
- Events are keyed by `Class.onX` plus owner (`PluginTickEvent.java:20`, `GameTickEventStore.java:50-69,172-226`), so two plugins never de-duplicate each other.
- They run in the same tick in insertion order, each up to its first pause (`PluginTickEvent.java:27-58`). Their first-tick output therefore interleaves in hash order.
- If both open a menu, there is one menu slot per player: the later `multi` replaces the earlier one, and both poll the same reply (`Functions.java:348-363`) **(inf: not run)**.
- No dispatch site short-circuits between plugins. The return value only suppresses the default message (`NpcUseItem.java:39`, `ItemUseOnObject.java:36,51`, `GameObjectAction.java:74`, …).
- A block method that throws counts as not blocking and is logged (`PluginHandler.java:214-216`). For example, `Thieving.java:291` calls `Stall.valueOf("STALL")` on object 30, which throws.
- Some block methods have side effects: messages (`Thieving.java:291,322-340,553`) and a cache write (`TempleOfIkov.java:674`). Each is the only blocker for its input, so this is not an ordering hazard.
- Not registered: `Default`, the one `DefaultHandler` (`PluginHandler.java:71-73`, `Default.java:23`), and the dead `TaskPlugin` (`TaskPlugin.java:58,63`). `AchievementSystem.load` is commented out (`Server.java:427-429`), so `loadedAchievements` is empty (`AchievementSystem.java:24`) and `TaskPlugin`'s block is always false.

**Method.**
- Every `block*` body was extracted (to a scratch directory's `blocks/<Trigger>.txt`, by an `extract_blocks.py` beside it).
- Ids were resolved to numbers through `NpcId`, `ItemId`, `SceneryId`, `BoundaryId` and class fields.
- Command and name conditions were evaluated against `GameObjectDef.xml`, `DoorDef.xml`, the NPC defs, the `Object*.xml` skill defs, `CombatOdyssey.json` and the `NpcLocs`/`BoundaryLocs` spawn files.
- Every key shared by two classes, and every category block, was then read by hand, `block` and `on*` both.

### 4.2 Per trigger

| Trigger | Registered | Overlaps | Visible to ordinary players |
|---|---|---|---|
| TalkNpc | 282 | none | — |
| OpNpc | 91 (80 inherited from `AbstractShop`) | 1 pair (580/581 pickpocket) | no (one side silent) |
| UseNpc | 44 | 2 families (ResetCrystal, EakTheMouse) | no (ResetCrystal is staff-only; Eak is silent) |
| AttackNpc | 22 | none outside an admin-spawned NPC in the tutorial rat zone | — |
| KillNpc | 35 | **9 pairs with CombatOdyssey** | **yes** (Coleslaw, Cabbage) |
| EscapeNpc | 7 | none | — |
| PlayerRangeNpc | 13 | none | — |
| SpellNpc | 17 | none (same caveat as AttackNpc) | — |
| OpLoc | 112 | **2 visible** (691, 555) and 1 identical-output (290) | **yes** |
| UseLoc | 65 | ResetCrystal × 18 any-item blocks | staff only |
| OpBound | 38 | none | — |
| UseBound | 11 | none | — |
| SpellLoc | 1 | none | — |
| OpInv | 53 | **5 visible**, 2 invisible | **yes** (3 of the 5 in authentic content) |
| UseInv | 40 | **1 authentic** (map pieces), 2 custom families, about 12 invisible pairs | **yes** |
| UseObj | 5 | none | — |
| TakeObj | 28 | none | — |
| DropObj | 11 | none | — |
| UsePlayer | 8 | none | — |
| Command | 7 (every block tests rank only) | 1 visible (`bank`, one account), 2 invisible | no |
| RemoveObj, SpellInv, SpellPlayer, PlayerRangePlayer, CatGrowth, WineFerment, TimedEvent | 1 each | none | — |
| WearObj, AttackPlayer | 0 (the default always runs) | none | — |
| PlayerLogin, PlayerLogout, Startup | 1 each, and each block returns false | none: only the empty default runs | — |
| PlayerDeath | 2, never dispatched | dead | — |
| PlayerKilledPlayer | 0, never dispatched | dead | — |

### 4.3 Overlapping pairs: NPC and Loc/Bound triggers

| Trigger | Key | A | B | Both block when | Effect of order |
|---|---|---|---|---|---|
| OpLoc | object 691 "Bridge Blockade", command `investigate` | `AgilityShortcuts.java:55` (691 at `:28`, any command) | `ShiloVillageObjects.java:48` (691 at `:29` and "Investigate" at `:51`) | any player clicks Investigate on the Shilo bridge fence | **Visible.** Shilo sends 2 messages at once (`:291-294`). Agility sends the level-32 message, or a `mes` sequence and a Yes/No `multi` (`AgilityShortcuts.java:90-120`). The first-tick message order and the menu outcome follow hash order. |
| OpLoc | object 555 "Rocks" (Volencia moss), command `mine` | `Mining.java:330`: **any** object with `mine`/`prospect`, except 588 and 1227 | `Jungle_Potion.java:1107` (555 at `:1244`, any command) | any player clicks Mine on it | **Visible.** Mining sends a pickaxe or no-ore message (`:46-48,186-199`). Jungle Potion sends "Small amounts of herb moss…" and spawns an item at stage 4, else "You find nothing of interest." (`:1174-1185`). |
| OpLoc | object 290 crate at (557,614) and (557,615) | `BioHazard.java:1096` (290 anywhere) | `TribalTotem.java:348` (those tiles) | any click | Order-invariant: both send "The crate is empty" (`BioHazard.java:1180-1181`, `TribalTotem.java:359-361`), so the player sees it twice in either order. |
| UseLoc | item 978 reset crystal on any of 18 objects | `ResetCrystal.java:55` (`hasElevatedPriveledges`, `Player.java:2022-2031`) | the any-item blocks: `EventPartyChest:17`, `SeersPartyChest:18`, `SpinningWheel:17`, `Cannon:255`, `Panning:36`, `BlackKnightsFortress:225`, `DemonSlayer:59`, `DragonSlayer:490`, `FishingContest:75`, `MerlinsCrystal:221`, `PlagueCity:792`, `SheepHerder:726`, `DigsiteDigAreas:326`, `DigsiteObjects:219`, `LegendsQuestGameObjects:777`, `ShiloVillageTombDolmen:168`, `Smelting:404`, `Smithing:31` | a staff member uses the crystal on one of them | Visible to staff: "Scenery id: N" and a reset/cancel `multi` (`ResetCrystal.java:44-51`) racing the partner's output or menu |
| UseNpc | item 978 on any-item NPC blocks | `ResetCrystal.java:72` | `Santa:232` (819), `MonksFriend:242` (357), `SheepHerder:263` (430-433), `DigsiteExpert:112` (728), `Yanni:87` (624), `Panning:100` (726), `WatchTowerObstacles:603` (677), `WatchTowerMechanism:68` (672), `ScorpionCatcher:444` (302-304), `Bankers:188` (bankers, with `RIGHT_CLICK_BANK`) | staff use | Visible to staff: 3 messages and a Smite/Cancel `multi` (`ResetCrystal.java:60`) against the partner's output |
| UseNpc | item 1495 Eak the Mouse on the same NPCs | `EakTheMouse.java:329` (any NPC) | the same list | the player holds the event item | Not visible: `EakTheMouse.onUseNpc` (`:198-300`) does nothing for those NPCs |
| OpNpc | 580 Blurberry barman, 581 Gnome waiter, command `pickpocket` | `Thieving.java:322` (`MEMBER_WORLD`, `:332`) | `BlurberryBarman.java:36` / `GnomeWaiter.java:45`, through `AbstractShop.java:44-46` (any command) | pickpocket on a members world | Not visible **(inf)**: `AbstractShop.onOpNpc` (`:21-41`) acts only on "Trade" |
| KillNpc | the current Odyssey task NPCs | `CombatOdyssey.java:320` (`WANT_COMBAT_ODYSSEY`: `rsccoleslaw.conf:239`, `rsccabbage.conf:239`; tasks loaded at `World.java:424-426`) | see the table below | the player's task lists the NPC | Odyssey's `on*` (`:300-317`) only writes a cache counter, except on the **task-completing kill**: then it sends "@gre@You hear Biggum…" and a `thinkbubble` |

KillNpc partners of `CombatOdyssey`:

| NPC ids (task) | Partner block → `on*` | Effect of order on the completing kill |
|---|---|---|
| 177-182, 192 | `DragonSlayer.java:405` → `:394` | none: the ground item reaches the client in the update phase |
| 29 | `WitchesPotion.java:494` → `:499` | none: ground item only |
| 25 Jonny the Beard ("Men" task, `CombatOdyssey.json:119-125`) | `ShieldOfArrav.java:654` → `:518` | **visible**: `sendQuestInfo` (`Player.java:2856`) against Odyssey's message |
| 495 | `BioHazard.java:1238` → `:1243` | **visible**: "you search the mourner" against Odyssey |
| 669 | `TouristTrap.java:2919` → `:2924` | **visible**: "You kill the captain!" |
| 658 | `UndergroundPassIbanDisciple.java:19` → `:24` | **visible**: `mes` or 2 ground items |
| 632, 633 | `UndergroundPassPaladin.java:81` → `:86` | **visible**: "the paladin slumps…" |
| 358 | `Necromancer.java:101` → `:94` | probably visible **(inf)**: zombie spawn and `startCombat` |
| 473 | `CombatInstructor.java:99` → `:145` | unreachable in practice **(inf)**: needs a tutorial player with an Odyssey task |

Disjoint by condition (NPC and Loc/Bound), in brief:

| Key | Pair | Separated by |
|---|---|---|
| NPCs 48, 54, 56/130, 58, 793; shopkeepers 51, 55, 82, 83, 185, 186 | `HorvikTheArmourer`/`…OpenPk`, `AuburysRunes`/`…OpenPk` (TalkNpc and `:102` OpNpc), `VarrockSwords`/`…OpenPk`, `LowesArchery`/`…OpenPk`, `Lundail`/`LundailOpenPk`, `GeneralStore`/`PointsStore` | `WANT_OPENPK_POINTS` false vs true |
| NPC 187 Oziach | `DragonSlayer.java:81` / `OziachsRunePlateShop.java:22` | quest stage `!= -1` vs `== -1` |
| UseNpc 672 / 700 / 778 / bankers | `WatchTowerMechanism`/`WatchTowerDialogues`; `TouristTrap`/`Tourist_Trap_Mechanism`; `Certer`/`SidneySmith`; `Bankers`/crackers | item (fingernails, dart vs plans, `!= SIDNEY_SMITH`, noted vs "cracker") |
| AttackNpc/SpellNpc | `CombatInstructor.java:122,140` (any NPC but chicken, inside the tutorial rat zone `Point.java:260`) | location: no other plugin's NPC spawns within x 210-250, y 710-755 |
| objects 155/157, 371, 916 | `CaptainBarnaby`/`PortSarimSailor`; `ClockTower`/`FightArena`; `ShantayPassNpcs`/`TouristTrap` | fixed tiles, and `player.getY()` < 735 vs ≥ 735 |
| objects 1155/1166 | `MagicalPool`/`MagicalPoolCustom` | `WANT_OPENPK_POINTS` |
| Fishing, Mining, Woodcutting against quest objects (351-354, 588, 1227, 245, jungle trees) | — | the skill excludes the id, or has no def for it |
| objects 1162, 296 | `Sleeping`/`LegendsQuestGameObjects`; `Prayer`/`MerlinsCrystal` | the command string (`rest` vs `search`, `recharge at` vs `search`) |
| UseLoc furnace 118, lava forge 1284, ranges, fire 97, fountain 86 | `Smelting`/`Crafting`/`LeatherTanning`; `ObjectCooking`/`GnomeCooking`/`GnomeBartending`; `Refill`/`ErnestTheChicken` | item sets (`Crafting.java:41-47`, `ObjectCooking.java:369-374`) |
| OpBound 30 | `ErnestTheChicken.java:520` / `WormBrain.java:20` | the tile, and `WANT_BARTER_WORMBRAINS` |

Category blocks were checked against every other block of their trigger. None collides beyond the rows above.

| Trigger | Category blocks |
|---|---|
| OpLoc | `Pick:14`, `Sleeping:34`, `Fishing:417`, `Mining:330`, `Prayer:46`, `Thieving:291`, `Woodcutting:25`, `Harvesting:488`, `ExitPortal:42`, `Hopper:33`, `Runecraft:196` |
| AttackNpc / SpellNpc | `CombatInstructor:122,140` |

### 4.4 Overlapping pairs: item, command and player triggers

How the keys were enumerated:
- **OpInv:** the command string comes from the item def (`ItemActionHandler.java:91`). Every (id, command) pair in `ItemDefs.json`/`ItemDefsCustom.json` was checked against all 53 predicates. It was checked again with the `ItemDefsPatch18.json` overlay (`BASED_CONFIG_DATA < 85`, `EntityHandler.java:444-459`).
- **UseInv:** each block was written as unordered pairs plus "any partner" wildcards, then intersected. Members items are refused on F2P worlds before dispatch (`ItemUseOnItem.java:50-55`).
- **Command:** the names each `onCommand` handles were intersected across classes.

Category and wildcard blocks:

| Trigger | Class | Blocks |
|---|---|---|
| OpInv | `Drinkables.java:20-22` | any "drink" except runecraft potions |
| OpInv | `Eating` | any edible |
| OpInv | `Bones.java:20-23` | any "bury" except Rashiliya's corpse |
| OpInv | `BabyBlueDragonCrystal.java:16` | any "inspect" |
| UseInv | `InvItemPoisoning:15` | weapon poison 572 with any partner |
| UseInv | `Crafting.java:1648-1659` | needle 39, ball of wool 207 or glassblowing pipe 621 with any partner |
| UseInv | `Herblaw.java:343-346` | pestle 468 or vial 464 with any partner |
| UseInv | `InvCooking` | cake tin 338 with any partner |
| UseInv | `EakTheMouse:570` | item 1495 with any partner |
| UseInv | `FishingCape:134` | item 1380 with any partner |

| Trigger | Key | A | B | Both block when | Effect of order |
|---|---|---|---|---|---|
| **UseInv** | any two different map pieces (MAP_PIECE_1/2/3) | `DragonSlayer.java:468-471` | `InvUseOnItem.java:362-364` | always: **authentic F2P, every world** | **Visible** when all three pieces are held. DragonSlayer first: it silently swaps the pieces for MAP (`DragonSlayer.java:474-484`), then InvUseOnItem says "You still need one more piece of map" (`InvUseOnItem.java:274-276`). InvUseOnItem first: "You put all the pieces of map together" (`:277-279`), and DragonSlayer finds nothing to do. With two full sets, two maps are made **(inf)**. |
| **OpInv** | Zadimus' corpse 962, "Bury" | `Bones.java:21-22` | `ShiloVillageUtils.java:295-298` | always (authentic members) | **Visible, with a state effect.** On tick T, "you dig a hole in the ground" (`Bones.java:51`) and "You feel an uneartly compunction…" (`ShiloVillageUtils.java:95`) go out in hash order. On T+1, Bones destroys the corpse (`Bones.java:53-55`) and says "Nothing interesting happens" (`:104`). Shilo's reward at the tomb (`:120-124`) does not depend on order. |
| **OpInv** | Gujuo potion 1253, "Drink" | `Drinkables.java:20-22` | `LegendsQuestInvAction.java:24-29` | always (authentic members) | **Visible.** Drinkables has no branch for the potion and says "Nothing interesting happens" (`Drinkables.java:252`). That line falls before or after Legends' "Are you sure you want to drink this?" and its menu (`LegendsQuestInvAction.java:35-39`). |
| **OpInv** | A red crystal 1222, "Inspect" | `BabyBlueDragonCrystal.java:16` | `LegendsQuestInvAction.java:24` | always; both produce output only with `want_pets: false`, which every shipped conf sets (e.g. `default.conf:205`) | **Visible.** "Nothing interesting happens" (`BabyBlueDragonCrystal.java:27-30`) against "As the crystal touches your hands…" (`LegendsQuestInvAction.java:128-131`) |
| OpInv | glass of milk 1335, "drink" | `Drinkables.java:20` | `GlassMilk.java:19-25` | always (custom item) | **Visible.** GlassMilk removes the item at once (`:37`). If it runs first on the last milk, Drinkables re-reads the slot (`Drinkables.java:31-33`), gets null and throws, so it sends nothing. Otherwise its "Nothing interesting happens" comes before or after "You drink the cold milk". |
| OpInv | potion of Saradomin 1471-1473, "drink" | `Drinkables.java:20` | `SaradominPotion.java:19` | always (custom item) | **Visible**, the same pattern (the dose is removed at `:54`, unless `WAIT_TO_REBOOST` stops it at `:50-52`) |
| OpInv | Yommi seeds 1182/1254, gilded totem 1265, "Inspect" | `BabyBlueDragonCrystal.java:16` | `LegendsQuestInvAction.java:24` | always | invisible: BabyBlue only prints to stdout (`:23`) |
| OpInv | spade 211, "Dig" | `DigsiteDigAreas.java:373` (inside (5,492)-(42,545), `:126-128`) | `InvAction.java:20` | in the dig site | invisible: InvAction's spade branch is empty (`:168-170`); the pair is gone under Patch18 |
| UseInv | Eak 1495 × needle / pestle / weapon poison | `EakTheMouse.java:570` | `Crafting.java:1635` / `Herblaw.java:337` / `InvItemPoisoning.java:15` | always (custom item) | **Visible:** Eak's "wow thanks, but i have no idea…" (`EakTheMouse.java:565`) against "Nothing interesting happens" (`Crafting.java:1367-1368`, `Herblaw.java:803-805`, `InvItemPoisoning.java:62`) |
| UseInv | fishing cape 1380 × needle / pestle / weapon poison / Eak | `FishingCape.java:134` | as above | when the cape is full, including its first use (`FishingCape.java:88-95`) | **Visible** |
| UseInv | needle × pestle, needle × poison, pestle × poison | `Crafting` / `Herblaw` / `InvItemPoisoning` | — | always | invisible: identical "Nothing interesting happens" |
| UseInv | wool with kitten 1096 or cat 1119 (`KittenToCat.java:275`), Gertrude's cat 1093 (`Fluffs.java:120`) or superchisel 306 (`Superchisel.java:320`); vial with bat bones 604 (`WatchTowerMechanism.java:50`); any other two wildcards where one is wool, pipe, vial or cake tin | — | — | always | invisible: wool, pipe, vial and cake tin are silent on a partner they cannot use (`Crafting.java:1164-1165,1540-1541`, `Herblaw.java:436-437`, `InvCooking.java:23,52`) |
| Command | `::bank` | `Event.java:177` (only `!isAdmin` and username "shar") | `Moderator.java:70` (`queryPlayerBank`, `:925-933`) | the account "shar" at Mod or SuperMod rank | **Visible:** a bank-open packet (`Event.java:179-180`) against the query's messages; one named account only |
| Command | `::coords`, `::rename` | `Development.java:83` / `Moderator.java:96-102` | `RegularPlayer.java:148` / `:181` | dev or mod | invisible: RegularPlayer returns early for those ranks (`RegularPlayer.java:238,1322`) |

**Command dispatch, in detail.**
- All 7 command classes block on rank alone (`Admins.java:86`, `Development.java:40`, `Event.java:124`, `Moderator.java:49`, `PlayerModerator.java:40`, `RegularPlayer.java:46`, `SuperModerator.java:37`), and the ranks nest (`Player.java:1998-2020`).
- So an admin on a `PLAYER_COMMANDS` world queues **7 `onCommand` events for every `::` command**.
- None of them has an unknown-command branch, so only names that two classes both handle matter.
- `quickbank` is split by `isAdmin` vs `!isAdmin` (`Admins.java:151`, `Event.java:177`).

Disjoint by condition:
- `Drinkables` vs `RunecraftPotion` (explicit exclusion, `Drinkables.java:21`);
- `Bones` vs Shilo on Rashiliya's corpse (`Bones.java:22`);
- `Firemaking` vs `EakTheMouse` on UseObj (different ground items, `Firemaking.java:34`, `EakTheMouse.java:603`);
- every tool shared across UseInv classes (knife, chisel, tinderbox, bonecrusher, dyes, potion combining) is shared on different partner items.

Upstream fixes these overlaps one at a time, with explicit exclusions; Zadimus' corpse and the Gujuo potion were missed.

**No overlaps** in UseObj, TakeObj, DropObj, UsePlayer, RemoveObj, WearObj, SpellInv, SpellPlayer,
AttackPlayer, PlayerRangePlayer, CatGrowth, WineFerment or TimedEvent.

Block methods with side effects that run on every evaluation:
- messages: `ClockTower.java:416` (TakeObj), and `AttackPlayer.attackPrevented` from `MagePlayer.java:14` and `RangePlayer.java:12`;
- a wall-clock read: `ABoneToPick.java:614` (TimedEvent).

Each of these is the only blocker for its input.

### 4.5 Triggers that were expected to fire every plugin

| Trigger | Dispatch | Registered blocks | Result |
|---|---|---|---|
| PlayerLogin | `LoginPacketHandler.java:229,311,393,460,569` | `shared/PlayerLogin.java:13`, which returns **false**. `BabyBlueDragonCrystal.blockPlayerLogin` returns true, but its `implements` is commented out (`BabyBlueDragonCrystal.java:11,49`), so it is not registered | only the empty default runs |
| PlayerLogout | `handlers/Logout.java:14` | `shared/PlayerLogout.java:13` returns false | default only |
| Startup | `Server.java:513,557` (no owner, at boot) | `shared/ServerStartup.java:12` returns false | default only |
| PlayerDeath | **never dispatched** (no `handlePlugin(PlayerDeathTrigger…)` in `src`) | `shared/PlayerDeath.java:13`, `MageArena.java:827` | dead |
| PlayerKilledPlayer | **never dispatched**: the String-named calls at `CombatEvent.java:89,94` sit inside a comment block (`:86-99`), and that overload does not exist (`IPluginHandler.java:6-20`) | none | dead |

So none of these fires more than one plugin, and their order cannot show.

### 4.6 Verdict and resolution

1. **Plugin order is a live hazard.**
   - **6 overlaps in authentic content reach any player:** the map pieces (F2P), 691, 555, Zadimus' corpse, the Gujuo potion and the red crystal.
   - **4 more are in custom content:** Combat Odyssey kills, glass of milk, potion of Saradomin, and Eak or the fishing cape against the any-partner tools.
   - **3 are staff-only or one-account.**
   - About 25 more pairs both block, but their order cannot be observed.
2. Upstream's order is the identity-hash order of one `HashSet` per trigger, fixed for the life of a boot (H1). The faithful resolution is therefore **seeded per-instance hashes drawn once per boot, with each trigger's set iterated in emulated `HashSet` order**, or more simply a seeded permutation per trigger. Both servers iterate in it.
   - Only the relative order inside the overlap sets above is observable. So fastrsc's typed registry may keep its own order for everything else and consult the permutation only for the keys listed in §4.3-4.4.
   - Upstream fixes overlaps by adding explicit exclusions (`Drinkables.java:21`, `Bones.java:22`), so an upstream bump can remove or add pairs. This audit is valid at `273e630b6` only.
3. Until the reference runs on such a permutation, a byte comparison must avoid these keys, or the comparator must accept either order for them. Per design §4, each such allowance is added one case at a time.
4. A cheaper check for regressions: a boot-time assertion that enumerates (trigger, key) over the defs, as this audit did, and lists every key with more than one blocking class.

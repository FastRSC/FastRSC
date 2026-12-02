# Keyed RNG streams

The spec both servers implement. Players see only what each random decision produces, so the
reference and fastrsc may restructure randomness freely, as long as each decision keeps its
distribution and its draw count (design §2). This document fixes one structure, so fastrsc's draws
can be compared to the reference's stream by stream. The sites are listed in
`2026-11-13-audit-randomness-and-time.md`. The reference implements it in
`com.openrsc.server.util.rng` (branch `rng-streams`).

## 1. Model

- A **stream** is a pair (purpose, owner):
  - purpose is a string from the registry (§6);
  - owner is a 64-bit integer (§3).
- A stream's only state is its draw counter `i`, starting at 0. A stream lives as long as its world
  and its key: it is never dropped, so a player who logs out and back in continues his streams. The
  exception is a key that is drawn from once and never asked for again under one `K`: (`session-id`,
  accept ordinal) and (`captcha-font`, font index) (§5). The reference makes that stream for the
  draw and does not keep it. Its draws still count, and a digest kept over the draw still lists its
  row (`session-id`, ordinal, 1).
- Draw `i` of stream (p, o) is
  `SipHash-2-4(K, utf8(p) ‖ 0x00 ‖ be64(o) ‖ be64(i))`, a 64-bit value.
- `K` is the world's 128-bit key, SipHash's two key words `k0` and `k1` (the 16 key bytes are
  `le64(k0) ‖ le64(k1)`, as SipHash reads them):
  - With a boot seed `s` (tests, lockstep), `k0 = mix64(s + γ)` and `k1 = mix64(s + 2γ)`. Here `γ`
    is `0x9e3779b97f4a7c15` and `mix64` is SplitMix64's finalizer
    (`z = (z ^ z>>>30) * 0xbf58476d1ce4e5b9; z = (z ^ z>>>27) * 0x94d049bb133111eb; z ^ z>>>31`).
    These are SplitMix64's first two outputs from `s`: `new SplittableRandom(s).nextLong()`, twice.
  - With no seed (live), `K` is 16 bytes from `SecureRandom`. It is never logged, sent or stored.
- A test host's `seed(s)` (the reference's `EmbeddedServer.seed`) sets `K` from `s` as above, and
  every stream starts over at counter 0. It then redraws the PID order.

### Why a PRF

SipHash with a secret key is a PRF, so no number of outputs reveals `K` or any other stream.
`SplittableRandom` would not do:
- its steps are invertible bijections with public constants;
- a client receives about 31 bits of its session-id stream at every login;
- so two session ids pin the 64-bit world seed after roughly 2³³ trials, and then every drop,
  roll and shuffle on the world can be predicted.

Design §2 already requires live servers to use "a generator that cannot be predicted from its
outputs, with a secret seed". The cost is about 30 ns per draw, against a few thousand draws a
tick.

## 2. The generator a site sees

A stream is presented as a `java.util.Random` subclass that overrides only `next(bits)`:
`next(bits) = (int) (draw >>> (64 - bits))`, consuming one draw.

Every derived method (`nextInt()`, `nextInt(n)`, `nextDouble()`, `nextBoolean()`) is therefore
exactly the algorithm the `java.util.Random` Javadoc specifies, on a uniform source. So:
- distributions are those of upstream's `Random`;
- the number of `next` calls per method call matches too, including `nextInt(n)`'s rejection loop
  and `nextDouble()`'s two calls;
- helper quirks (`random(double,double)`, U[1,99] capes, the `<=` on a double) stay in the helpers,
  which are unchanged.

Upstream's surface is only `nextInt(n)`, `nextInt()`, `nextDouble()`, `nextBoolean()` and
`Math.random()` (no `nextGaussian`, `Collections.shuffle`, `ThreadLocalRandom` or commons-lang).
`Math.random()` becomes `nextDouble()` on the site's stream: same 53-bit uniform double.
`new Random()` per call (G4) becomes the site's stream. The reference's own determinism patches
add `Collections.shuffle` (`login-order`) and `nextBytes` (`bcrypt-salt`), which also take their
`next` calls as the Javadoc specifies. The reference's `StreamTest` replays the Javadoc's
algorithms on raw draws and checks every value and counter.

`DataConversions.getRandom()` returns one generator for every caller; each of its `next` calls
resolves the stream (§4) on the calling thread at that moment, so a site that keeps the reference
still draws from the stream of the frame it runs in.

## 3. Owners

| Owner | Key |
|---|---|
| player | `usernameHash` (`DataConversions.usernameToHash`). It is stable across logins, and it is not the PID, which is shuffled |
| NPC | server index, as sent on the wire |
| world | 0 |
| connection | the accept ordinal (§10.7 of the record/replay doc) |
| other | whatever the registry entry names: the font index (`captcha-font`), the boat (`fishing-trawler`: 0 west, 1 east), a pair (`duel-first`: `lo · 0x9e3779b97f4a7c15 + hi` of the two `usernameHash`es, `lo` the smaller, wrapping) |

A `usernameHash` can be as small as an NPC index (base 37: one- to three-letter names). So where a
purpose's owner may be either a player or an NPC (owner "player or NPC" in §6), an NPC's stream has
the purpose `<purpose>@npc`: `melee-accuracy@npc`, `event:CombatEvent@npc`,
`plugin:…@npc`. A player's keeps the bare purpose.

## 4. Which stream a draw uses

`DataConversions.getRandom()`, and everything that draws through it, resolves the stream in this
order:

1. **An explicit scope** at the site: `try (Scope s = Rng.scope(purpose, owner)) { … }`. Core sites
   use these where the dispatch context's owner is too coarse: combat per attacker, drops per NPC,
   roaming and retreat per NPC, capes and crowns per wearer, and every other site in `server/src`
   that the audit gives a key (§6). A few sites, the PID shuffle among them, draw from their stream
   object directly, with no scope (§6, use "direct").
2. **The dispatch context**, set by whatever runs the code:

   | Dispatcher | Purpose | Owner |
   |---|---|---|
   | a plugin: its `block` call, and its invocation (the whole task, across its pauses) | `plugin:` + the plugin class name after `com.openrsc.server.plugins.` | its player, else the first NPC among the trigger's arguments, else the world |
   | an event constructed while the innermost dispatch context on the stack is a plugin context | that plugin context, captured at construction | as captured |
   | any other event | `event:` + the event class's simple name; for an anonymous class, its descriptor (`event:Respawn NPC`), or its superclass's simple name when the descriptor is null | the event's owner, else the world |
   | a packet handler | `packet:` + the opcode's `OpcodeIn` name | the player |
   | a walk-to action | the dispatch context it was created in (the packet that asked for it), captured when it is constructed; `walk-to` if it was made outside any | as captured; the player |
   | NPC AI and its step | `npc-ai` | the NPC |
   | the login executor (login thread, or between ticks in lockstep): logins and registrations, saves | `login`; `save`, or `logout` for a save that logs out | the player (the request's `usernameHash`) |
   | the login executor's other requests (password, PIN, recovery) | `request:` + the request's simple class name | the player |
   | the logout phase of a tick (`Player.processLogout`) | `logout` | the player |
   | other between-tick work | `tick:` + a fixed name: `tick:market` (the auction house pass) | the world |

   The default handler is a plugin like any other, `plugin:authentic.defaults.Default`: the Black
   Hole ladder's draws (`Ladders.java:228-229`, through `Default.onOpLoc`) use it.

   A plugin context is the one kind carried into an event, and the capture is transitive: an event
   that runs under a plugin context it captured has that context innermost, so an event constructed
   inside it captures it in turn. An event constructed with no plugin context innermost (inside an
   event running under its own `event:` context, a packet handler or NPC AI) gets its own `event:`
   context. Any dispatch context is carried into a walk-to action.

3. **Nothing:** the draw uses (`unscoped`, 0). In lockstep or embedded mode it also records the call
   site, so a shake-out finds every such draw: the first frame outside the RNG classes, `java.*`,
   and the helpers `DataConversions.random`/`getRandom`/`randomDouble` and `Functions.random`, then
   its two callers. A recording's summary lists the sites and their draws (record/replay §10.8). The
   target is zero, and the fast suite has none.

Scopes and contexts nest as a stack per thread, and each server binds its own stack to the threads
it runs (and to the thread that boots it, for the boot). A thread bound to no server, such as a raw
`new Thread`, draws from a set of its own under a secret key; a recording reports it as ASYNC
`rng-unbound`. A key may never depend on identity hashes, thread names, anonymous-class numbering
(`Foo$3`), wall-clock time or iteration over identity-hashed collections. fastrsc has to compute
every key from game state alone.

## 5. Other sources

- **bcrypt salts (G5):**
  - In lockstep or embedded mode, the 16 salt bytes are `Random.nextBytes` on (`bcrypt-salt`, the
    player): four `nextInt()`, so four draws per hash, in the order the request hashes (a recovery
    change hashes five answers, twenty draws). Saved rows match run to run.
  - Live keeps `SecureRandom`.
- **UUIDs (G5):** left alone. They are compared for equality or used as insertion-ordered keys
  (audit §1.13). None reaches a byte, a row or a decided order.
- **`::pair`'s token** (`RegularPlayer.java:1199`) draws from its plugin context like any other
  plugin (`plugin:authentic.commands.RegularPlayer`). With a secret `K` it is unpredictable.
- **Session id:** draw 0 of (`session-id`, accept ordinal), `nextInt(Integer.MAX_VALUE)`, upstream's
  `Functions.random(0, Integer.MAX_VALUE − 1)` (`RSCSessionIdSender.java:28`). Both paths draw it:
  the lockstep decision between ticks (record/replay §10.7) and upstream's per-connection thread.
  Ordinals are never reused, so the stream is not kept (§1).
- **Captcha fonts:** in lockstep or embedded mode, draw 0 of (`captcha-font`, font index), fonts
  sorted by file name, `25 + nextInt(11)` (`CaptchaGenerator.java:382`). The sizes are drawn at the
  first sleep word generated after the server's latest key was set, at boot or by `seed`, and kept
  until the key changes again. Each font is drawn once per key, so its stream is not kept (§1).
  Other servers keep the sizes drawn at class load, from a `Random` of the class's own.
- **The reference's own orders:** the plugin registry's per-boot hashes come from
  (`plugin-order`, 0), the lockstep login batches from (`login-order`, 0).

## 6. Registry

`com.openrsc.server.util.rng.Streams` in the reference lists every purpose, and this table is
generated from it (`Streams.main`); fastrsc copies it. Each entry gives:
- the purpose (`…` marks a family: the prefix and a name);
- its owner kind;
- how a draw reaches it: an explicit scope at the site, a dispatch context, or the stream object
  drawn from directly;
- the sites or dispatcher that use it, at upstream `273e630b6` (`S/` is `src/com/openrsc/server/`,
  `P/` is `plugins/com/openrsc/server/plugins/`);
- notes on draw counts that depend on state (audit §1.15).

64 entries: 58 purposes and 6 families. 48 are reached by explicit scopes (45 scope sites in 28
files), 10 by dispatch contexts (9 dispatcher sites) and 6 directly.

| Purpose | Owner | Use | Sites | Draw-count notes |
|---|---|---|---|---|
| `melee-accuracy` | player or NPC | scope | `S/event/rsc/impl/combat/CombatFormula.java:117` via `:131`; `OSRSCombatFormula.java:21` | two `next` per roll (`nextDouble()` for upstream's `Math.random()`); the attack cape rerolls a miss, one roll per pass of `CombatFormula.java:175-177` |
| `ranged-accuracy` | player or NPC | scope | `CombatFormula.java:117` via `:143`; `OSRSCombatFormula.java:21` |  |
| `melee-damage` | player or NPC | scope | `CombatFormula.java:34`; `OSRSCombatFormula.java:28` (melee) | drawn on a miss too (`:157`); none when the max roll is 0 or less; OSRS: none for an NPC with strength under 5 (`:147`) |
| `ranged-damage` | player or NPC | scope | `CombatFormula.java:49`, `:209`; `OSRSCombatFormula.java:28` (ranged) | only on a hit (`:205`) |
| `magic-damage` | player | scope | `CombatFormula.java:61` ← `S/net/rsc/handlers/SpellHandler.java:1622`, `:1652`, `:1718`, `:1732`, `:1803`; Salarin's second hit `:1751-1760` | crumble undead draws before the rune check (`:1623`) |
| `spell-fail` | player | scope | `S/util/rsc/Formulae.java:228` ← `SpellHandler.java:230` | 0 or 1 draw by level difference (`Formulae.java:212-227`) |
| `cannon-damage` | player | scope | `S/event/rsc/impl/projectile/FireCannonEvent.java:85` |  |
| `duel-first` | the pair: `lo * 0x9e3779b97f4a7c15 + hi` of the two `usernameHash`es, `lo` the smaller, wrapping | scope | `S/net/rsc/handlers/PlayerDuelHandler.java:290` | only at equal combat levels |
| `poison-proc` | player or NPC | scope | `S/event/rsc/impl/combat/CombatEvent.java:170`; `S/event/rsc/impl/projectile/RangeUtils.java:214`, `:221`; `ThrowingEvent.java:202`, `:210` | `CombatEvent.java:170` draws last in its `&&` chain |
| `combat-script:…` | player or NPC | scope | each script of `S/event/rsc/impl/combat/scripts/CombatScriptLoader.java:57-83`, by simple class name, owned by the attacker: `PlayerPoisonScript.java:26`, `NpcPoisonPlayerScript.java:26`, `DragonFireBreath.java:85`, `:86`, `:93` | `PlayerPoisonScript` draws first in its chain, on every PvP hit; `NpcPoisonPlayerScript` last; the scripts run in `HashMap<String>` order (audit §1.15 #17) |
| `ranged-xp` | player | scope | `Formulae.java:270`, `:272` ← `S/event/rsc/impl/projectile/RangeEvent.java:156`, `ThrowingEvent.java:184` | 0 or 1 draw by damage mod 12 |
| `ammo-drop` | player | scope | `Formulae.java:652` ← `RangeUtils.java:186`, `RangeEventNpc.java:90`, `ThrowingEvent.java:187` |  |
| `cape-attack` | player | scope | `S/content/SkillCapes.java:77-85` ← `CombatFormula.java:175`, `OSRSCombatFormula.java:158` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); only on a miss; once per pass of the reroll loop |
| `cape-thieving` | player | scope | `SkillCapes.java:87-95` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); only on a failed pick |
| `cape-strength` | player | scope | `SkillCapes.java:121-127` ← `CombatFormula.java:182`, `OSRSCombatFormula.java:166` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); draws before testing the hit; reached only when the damage is at least half the max |
| `cape-mining` | player | scope | `SkillCapes.java:97-103` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-fletching` | player | scope | `SkillCapes.java:105-111` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-magic` | player | scope | `SkillCapes.java:113-119` ← `SpellHandler.java:111` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); only when the cast may roll it |
| `cape-smithing` | player | scope | `SkillCapes.java:177-183` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-defense` | player | scope | `SkillCapes.java:129-135` ← `CombatFormula.java:166` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); drawn on a hit against a player, before the damage test |
| `cape-herblaw` | player | scope | `SkillCapes.java:137-143` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-prayer` | player | scope | `SkillCapes.java:145-151` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); always true, still one roll |
| `cape-woodcutting` | player | scope | `SkillCapes.java:153-159` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-ranged` | player | scope | `SkillCapes.java:161-167` ← `RangeEvent.java:146`, `ThrowingEvent.java:172` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`); every shot |
| `cape-harvesting` | player | scope | `SkillCapes.java:169-175` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `cape-hits` | player | scope | `SkillCapes.java:185-196` | one U[1,99] roll, two `next` (`SkillCapes.java:198-200`) |
| `crown-dew` | player | scope | `S/content/EnchantedCrowns.java:144-150` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`) |
| `crown-mimicry` | player | scope | `EnchantedCrowns.java:152-158` ← `S/model/entity/npc/NpcBehavior.java:225` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`) |
| `crown-artisan` | player | scope | `EnchantedCrowns.java:160-166` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`) |
| `crown-items` | player | scope | `EnchantedCrowns.java:168-174` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`) |
| `crown-herbalist` | player | scope | `EnchantedCrowns.java:176-183` ← `S/model/entity/npc/Npc.java:642` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`); draws before the charge test; once per herb item in the drop loop (`Npc.java:635-642`) |
| `crown-occult` | player | scope | `EnchantedCrowns.java:185-192` ← `Npc.java:400` | one U[1,99] roll, two `next` (`EnchantedCrowns.java:194-196`); draws before the charge test; once per bones drop |
| `npc-roam` | NPC | scope | `Npc.java:1126`, `:1127` | the target only when `npc-roam-start` starts a walk; upstream's coin at `S/model/entity/npc/NpcBehavior.java:160` is gone (U193) |
| `npc-roam-start` | NPC | scope | in place of `S/model/entity/npc/NpcBehavior.java:160` (U193; the reference draws it in lockstep only) | one `nextInt(8 × tickFactor)` each tick the roam is due and the path is done, an idle walk is under way (U193) or waiting on a mob (U230), drawn even when busy or removed; a walk on 0 |
| `npc-retreat` | NPC | scope | `NpcBehavior.java:358`, `:359`, `:361`, `:362`, `:374`, `:375` |  |
| `gnome-tackle` | NPC | scope | `NpcBehavior.java:307`, `:311` | the XP index only on a push-away |
| `npc-drop` | NPC | scope | `Npc.java` drop pass: `S/content/DropTable.java:141`, `:318` and their helpers | recursion by outcome and ring of wealth (`DropTable.java:157`, `:190`, `:200`); the crowns draw on the killer's own streams |
| `random-player` | world | scope | `S/model/world/World.java:323` ← `S/model/entity/Mob.java:576`, `P/authentic/commands/Event.java:553` | `Mob.java:575` retries up to 30 times |
| `sleepword` | player | scope | `S/util/rsc/CaptchaGenerator.java:65`, `:83`, `:345-348` | per character of a generated word: colour, font, height, gap |
| `tongues` | player | scope | `S/util/rsc/DataConversions.java:305-331` ← `S/net/rsc/handlers/ChatHandler.java:50`, `FriendHandler.java:184`, `P/authentic/commands/PlayerModerator.java:1313` | per character, nested and outcome-dependent |
| `desert-heat` | player | scope | `S/event/rsc/impl/DesertHeatEvent.java:152` |  |
| `underground-pass-messages` | player | scope | `S/event/custom/UndergroundPassMessages.java:25` |  |
| `holiday-drop` | world | scope | `S/event/custom/HolidayDropEvent.java:57`, `:66`, `:69` | a walk whose length depends on its own draws |
| `npc-loot-event` | world | scope | `S/event/custom/NpcLootEvent.java:86` |  |
| `fishing-trawler` | the boat: 0 west, 1 east | scope | `S/content/minigame/fishingtrawler/FishingTrawler.java:229-461` | two per leak tile, kept after a `break` or `continue` (`:381-395`) |
| `random-username` | world | scope | `S/util/RandomUsername.java:13`, `:19`, `:40` | retry loops against the database |
| `bcrypt-salt` | player | scope | `S/util/rsc/DataConversions.java:139` → `S/util/BCrypt.java:670-674`, from `S/login/*Request.java` | lockstep or embedded only (live keeps `SecureRandom`): `Random.nextBytes`, four `nextInt()` per 16-byte salt |
| `mining-gem` | player | scope | in place of `P/authentic/skills/mining/Mining.java:240`, `:339` (fastrsc U232; the reference draws it in lockstep only) | one `nextInt(256)` each swing past the fatigue test, whatever the level; on the gem table one `nextInt(128)` for which gem or a slip, and the ore's roll on the plugin's stream not drawn |
| `pid-shuffle` | world | direct | `S/util/PidShuffler.java:20-22` ← boot `S/Server.java:389`, every `shuffle_pid_order_interval` ticks (`:717-719`), `P/authentic/commands/Event.java:1424` | 1,999 `nextInt(i)` per shuffle, whatever the player count |
| `session-id` | connection | direct | `S/net/RSCSessionIdSender.java:28`; lockstep: `LockstepSessionIds` | one `nextInt(Integer.MAX_VALUE)` per connection, at counter 0; the stream is not kept |
| `captcha-font` | the font's index, fonts sorted by file name | direct | `CaptchaGenerator.java:382` | lockstep or embedded only: `25 + nextInt(11)` per font, at counter 0, at the first sleep word generated under each key; the stream is not kept |
| `plugin-order` | world | direct | the reference's plugin registry hash (`S/plugins/handler/PluginHandler.java:44,199` order) | one `nextInt(Integer.MAX_VALUE)` per plugin instance, in load order, at boot |
| `login-order` | world | direct | the reference's seeded batch order for `S/LoginExecutor.java:62-68` | lockstep only: a `Collections.shuffle` per queue per pass, none for fewer than two requests |
| `plugin:…` | player or NPC | context | a plugin's `block` call and its whole task, across its pauses: the class name after `com.openrsc.server.plugins.` | owned by its player, else the first NPC among its arguments, else the world |
| `event:…` | player or NPC | context | an event constructed with no plugin context innermost: its class's simple name, or for an anonymous class its descriptor, else its superclass's simple name | owned by the event's owner, else the world. An event constructed with a plugin context innermost keeps that context, and passes it on to the events it constructs |
| `packet:…` | player | context | a packet handler (`PayloadProcessorManager.processed`): the opcode's `OpcodeIn` name |  |
| `npc-ai` | NPC | context | NPC AI and its step (`S/GameStateUpdater.java:1303-1323`, AI at `S/model/entity/npc/Npc.java:975`) |  |
| `walk-to` | player | context | a walk-to action made outside any dispatch context; one made inside keeps that context |  |
| `login` | player | context | `LoginRequest`, `CharacterCreateRequest` (login thread, or between ticks in lockstep) |  |
| `logout` | player | context | the logout phase (`Player.processLogout`), and a `PlayerSaveRequest` that logs out |  |
| `save` | player | context | a `PlayerSaveRequest` that does not log out |  |
| `request:…` | player | context | the login executor's other requests: the request's simple class name |  |
| `tick:…` | world | context | other work between ticks, by a fixed name: `tick:market` (the auction house pass) |  |
| `unscoped` | world | direct | a draw with no scope and no context; lockstep or embedded mode records its call site | the target is none |

Every plugin and quest site of audit §1.5 to §1.9 draws from its plugin context, and so do the
`RuneScript` helpers and the Formulae helpers they call; `Point.java:557` (`::tp` furthest tile)
draws from the admin command's.

## 7. Digest

The rng category of the per-tick digest hashes the streams drawn in its span as rows (purpose,
owner, counter after the span), sorted by purpose (`String.compareTo`; every purpose is ASCII, so
this is byte order), then owner (signed). A row's canonical bytes are the purpose (string), the
owner, then the counter (record/replay §10.6). The span of a tick's digest is everything drawn since
the previous digest: between-tick draws (a login, a session id, a host's `seed` and its PID redraw)
count into the next tick's. INIT's span is the boot. A stream drawn twice in a span is one row.

Order within a tick across streams is free; counts within a stream are not. `dump()` lists the rows
of the last digest. In `digest()` and the recording's INIT and TICK_END, the rows are grouped by
purpose: a uvarint group count; per group the purpose (string), a uvarint row count, and per row the
owner as an svarint delta from the previous row's in the group (the first from 0), then the counter
(uvarint). The divergence report shows the first stream whose counter differs. A recording's TICK_END in format 3
keeps a summary per purpose instead (record/replay §10.3): its row count and the sum of its rows' category-13 terms,
which a draw's being a function of (purpose, owner, counter) makes enough to catch any difference in its draws; the
report then shows the first purpose that differs.

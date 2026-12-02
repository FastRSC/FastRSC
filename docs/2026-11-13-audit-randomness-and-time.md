# Audit: randomness and wall-clock time in upstream

Upstream `openrsc-upstream`, branch `develop`, HEAD `273e630b6ab0e875878038ea4cf60d5c7c89a839` (checked: `git rev-parse HEAD`, clean tree).
Fork compared: `refs/remotes/lab/main` = `5c83e9107` in `fastrsc-reference`.

Conventions:
- Paths are relative to `server/`. Abbreviations: `S/` = `src/com/openrsc/server/`, `P/` = `plugins/com/openrsc/server/plugins/`, `M/` = `P/authentic/quests/members/`.
- `U[a,b]` = uniform integer, both ends inclusive.
- `(inferred)` = a conclusion I did not read directly in code.
- Threads:
  - **GT**: `<name> : GameThread` (`S/Server.java:338-344`, fired every 10 ms).
  - **EH**: `<name> : EventHandler`. One thread unless `want_threading__break_pid_priority` (`S/event/rsc/handler/GameEventHandler.java:35-43`). GT blocks in `invokeAll` (`:87`, `:111`).
  - **PT**: plugin pool thread (`S/plugins/handler/PluginHandler.java:55,154`). It runs in lockstep: EH spins until the plugin pauses (`S/event/rsc/PluginTickEvent.java:43-50`).
  - **LT**: login thread (`S/LoginExecutor.java:78-84`).
  - **SID**: one raw `new Thread` per connection (`S/net/RSCConnectionHandler.java:43`).
  - **BT**: the thread that calls `Server.start()`.
- Tick phases, in order (`S/Server.java:695-770`):
  1. non-player events on EH. `CombatEvent` has owner `null` (`S/event/rsc/impl/combat/CombatEvent.java:33`), so **every melee round runs here**.
  2. `processNpcs`: NPC AI and a step, on GT (`S/GameStateUpdater.java:1303-1323`, AI at `S/model/entity/npc/Npc.java:975`).
  3. Each player in PID order: packets, walk-to actions, that player's events on EH, movement (`S/model/entity/player/Player.java:2413-2423`).
  4. PID reshuffle.
  5. logouts.
  6. `sendUpdates`.

## 0. Generators and primitive helpers

| id | generator | where | seeding / sharing |
|---|---|---|---|
| G1 | `java.util.Random rand` | `S/util/rsc/DataConversions.java:46` | static, unseeded, one per JVM: **shared by every Server in the JVM and every thread** |
| G2 | `Math.random()` | JVM-global `Random` | unseeded, shared JVM-wide, separate from G1 |
| G3 | `PidShuffler.random` | `S/util/PidShuffler.java:6,19` | static, unseeded, created lazily on the first shuffle; the order array `:8` is static too |
| G4 | `new Random()` per call | `P/authentic/skills/crafting/Crafting.java:1245`, `P/authentic/commands/RegularPlayer.java:1206` | fresh time-seeded instance per call |
| G5 | `SecureRandom` | `S/util/rsc/DataConversions.java:47`; `S/util/BCrypt.java:697` (`new SecureRandom()`); `UUID.randomUUID()` (`S/model/entity/Mob.java:167`, `S/event/rsc/GameTickEvent.java:36`) | OS entropy |

| helper | exact behaviour | primitive consumed |
|---|---|---|
| `DataConversions.random(int low,int high)` `:493-495` | `low + rand.nextInt(high-low+1)` = U[low,high]. Throws `IllegalArgumentException` if high<low | G1 `nextInt(n)` |
| `Functions.random(int,int)` `S/plugins/Functions.java:1471` | delegates to the above | G1 |
| `DataConversions.random(double low,double high)` `:486-488` | `high - nextDouble()*low`: range (high-low, high], not [low,high]. **No callers** (scan of every `random(` call by argument count, src and plugins) | G1 `nextDouble` |
| `DataConversions.random(int range)` `:424-427` | `(int)(Math.random()*(range+1))` = U[0,range]. **No callers** | G2 |
| `DataConversions.getRandom()` `:420` | returns G1 | G1 |
| `Formulae.calcGatheringSuccessfulLegacy(req,lvl[,bonus])` `S/util/rsc/Formulae.java:332-343` | rolls `random(1,128)` **before** the level check. Success iff lvl≥req && roll ≤ clamp(lvl+bonus+40−⌊1.5·req⌋, 1, 127). Max P = 127/128 | 1×G1, always |
| `Formulae.calcProductionSuccessfulLegacy(req,lvl,stops,stopLvl[,minFail=1])` `:349-360` | rolls `random(1,256)` **before** the level check. T = min(stops?256:256−minFail, ⌊64+(lvl−1)·19200/(stopLvl·98)⌋) | 1×G1, always |
| `Formulae.failCalculation(p,skill,req)` `:318-323` | diff<0: false, no draw. diff≥20: true, no draw. Else `random(0,diff+1)!=0`: P=(diff+1)/(diff+2) | 0–1×G1 |
| `Formulae.castSpell` `:209-229` | returns early with no draw for the equipment/level shortcuts and for diff<0 / diff≥10. Else `random(0,2(diff+2))!=0`: P=1−1/(2diff+5) | 0–1×G1 |
| `Formulae.weightedRandomChoice` `:689-706` | 1 draw `random(0,Σw−1)`, then a cumulative scan | 1×G1 |
| `Formulae.calculateGemDrop` `:713-718` | weighted over 128 (63 nothing, 32 sapphire, 16 emerald, 8 ruby, 4 diamond, 2 loop half, 2 tooth half, 1 reroll). On the reroll, a second weighted draw: 124 nothing / 4 left half shield (`:33-37`) | 1–2×G1 |
| `Formulae.calculateHerbDrop` `:724` | weights 33/25/19/14/11/8/6/5/4/3 (=128) (`:25-29`) | 1×G1 |
| `Formulae.cutWeb` `:310` | `random(0,4)<=1`: P=2/5 (comment says ~50%) | 1×G1 |
| `Formulae.cutCacti` `:465` | `random(0,100)>75`: P(fail)=25/101 (comment says 75% success) | 1×G1 |
| `Formulae.loseArrow(damage)` `:651` | `random(0,6)!=0`: P(ammo dropped on the ground)=6/7. **`damage` is ignored** | 1×G1 |
| `Formulae.rangedHitExperience` `:256-276` | base=⌊16d/3⌋, rem=(16d)%**12** (mismatched modulus). rem=0: no draw. rem≤6: +1 with P 1/3. rem>6: +1 with P 2/3 | 0–1×G1 |
| `SkillCapes.rand1to100` `S/content/SkillCapes.java:198-200` | `(int)(nextDouble()*99)+1` = U[1,**99**]. So "≤k%" is k/99 | G1 `nextDouble` |
| `EnchantedCrowns.rand1to100` `S/content/EnchantedCrowns.java:194-196` | same, U[1,99] | G1 `nextDouble` |
| `RuneScript.ifrandom(p)` `S/plugins/RuneScript.java:170-176` | `p >= random(1,255)`. Doc says 256 is certain; 255 already is | 1×G1 |
| `RuneScript.ifstatrandom` `:400-411` | lerp(base,top,stat/100), then `>= random(1,255)` | 1×G1 |
| `RuneScript.pause(min,max)` / `modpause` `:137-163` | U[min,max] ticks. `modpause` scales by 60/players if players>60 | 1×G1 |
| `RuneScript.randomvar(v)` `:687-698` | `random(0,v-1)`. The guard `v > VAR_MIN+1` reads like a typo | 1×G1 |

java.util.Random note: `nextInt(n)` is one `next(31)` except a rejection loop for non-power-of-two n. The loop rejects with P<n/2³¹, so it is negligible except near 2³¹. `nextDouble` and `Math.random` are two `next()` calls. The fork's `CountingRandom` counts `next()` calls (`S/util/CountingRandom.java:21-24` on lab/main). **Its draw count is call-shape-weighted, not a count of decisions.**

## 1. Every source of randomness, by purpose

Totals:
- `server/src`: 102 call sites (the tables in §1.1–§1.4, §1.8 and §1.10–§1.14, plus `S/external/ObjectFishingDef.java:68`), plus 11 helper bodies.
- quests: 106 sites (sub-agent sweep of all 110 files).
- other plugins: 218 sites (214 live, 4 dead): G1 208, G2 7 (2 direct, 5 through helpers), G4 2.

Generator use:
- G1 dominates.
- G2: 8 sites in src (plus the uncalled helper `DataConversions.java:425`), 3 in quests, 2 in other plugins.
- G3: 1 site (1,999 draws per shuffle).
- G4: 2 sites.
- G5: 5 sites (not player-facing, except password hashes in DB rows).

### 1.1 Combat accuracy and damage: 22 sites (+5 magic-damage callers)

| site | primitive → distribution, quirks | decides | owner | thread / phase | player-facing | key |
|---|---|---|---|---|---|---|
| `S/event/rsc/impl/combat/CombatFormula.java:117` (via `:131` melee, `:143` ranged) | G2 `r=Math.random()`, hit iff `r <= hitChance`. hitChance = acc>def ? 1−(def+2)/(2(acc+1)) : acc/(2(def+1)) (`:111-115`). The `<=` on a double means P(hit)=hitChance+2⁻⁵³ | melee/ranged hit | attacker | melee: EH, non-player events. ranged: EH, shooter's player events | yes | (melee-accuracy, attacker) / (ranged-accuracy, attacker) |
| `CombatFormula.java:34` | maxRoll≤0 → 0 with **no draw**. Else `(nextInt(maxRoll)+320)/640`. maxRoll=(⌊str·prayer⌋+8·isPlayer+style)·(weaponPower+64) (`:222-231`). **Drawn on misses too** (`:157`, before `isHit` is used) | melee damage | attacker | EH | yes | (melee-damage, attacker) |
| `CombatFormula.java:49` | `(nextInt(maxRoll)+320)/640`. **Only on hit** (`:205` returns first). maxRoll=(lvl+8·isPlayer)·(power+65); 0 → `nextInt(0)` throws (inferred unreachable: NPCs never range through here) | ranged damage | shooter | EH | yes | (ranged-damage, attacker) |
| `CombatFormula.java:209` | ranged cape: `nextInt(2·maxHit)` with maxHit=(maxRoll+320)/640 → U[0,2maxHit−1] (**never reaches 2×max**) | ranged damage with cape | shooter | EH | yes (custom-sprite worlds) | (ranged-damage, attacker) |
| `CombatFormula.java:61` | `nextInt(⌊power⌋+1)` = U[0,⌊power⌋]. No accuracy roll for magic | spell damage | caster | GT (packet) | yes | (magic-damage, caster) |
| ↳ callers | `S/net/rsc/handlers/SpellHandler.java:1622`: crumble undead, **drawn before the rune check**, so it draws even when the cast is refused at `:1623`. `:1652`: Iban 15. `:1718`: god spells 18/25 (`CombatFormula.java:86`). `:1732`: Iban/wind bolt R. `:1803`: default | | | GT | | |
| `S/event/rsc/impl/combat/OSRSCombatFormula.java:21` | G2, hit iff `hitChance >= r` | melee/ranged hit, OSRS mode | attacker | EH | `osrs_combat_*`: false in all 4 main confs | (melee-accuracy, attacker) |
| `OSRSCombatFormula.java:28` | `random(0,maxHit)`. Melee always drawn after `:147` (an NPC with str<5 returns 0 with **no draws**). Ranged only on hit (`:258`), max×2 with cape | damage | attacker | EH | same | (melee-damage, attacker) |
| `SpellHandler.java:1751/1754/1757/1760` | `nextInt(5/4/3/2)`: Salarin's second hit for fire/earth/water/wind strike | damage | caster | GT | yes | (magic-damage, caster) |
| `S/event/rsc/impl/projectile/FireCannonEvent.java:85` | `random(0, maxRanged/3+2)`. No accuracy roll | cannon damage | cannon owner (player) | EH | yes | (cannon-damage, owner) |
| `S/net/rsc/handlers/PlayerDuelHandler.java:290` | `random(0,1)`. **Only when the combat levels are equal** | who strikes first in a duel | the duel pair | GT | yes | (duel-first, pair) |
| `S/util/rsc/Formulae.java:228` ← `SpellHandler.java:230` | castSpell (§0). 0 or 1 draw | spell fails, 20 s lockout | caster | GT | yes | (spell-fail, caster) |
| Attack cape **LOOP**: `CombatFormula.java:175-177`, `OSRSCombatFormula.java:158-160` | `while (shouldActivate(ATTACK_CAPE,isHit)) isHit=accuracy()`. Each pass while missed: 1 G1 (≤35/99), and if it procs, 1 G2. Unbounded, geometric | reroll a miss | attacker | EH | custom-sprite worlds (Coleslaw/Cabbage/OpenPK) | (cape-attack, wearer) + (melee-accuracy, attacker) |
| Strength cape: `CombatFormula.java:182`, `OSRSCombatFormula.java:166` | short-circuit: drawn only if damage ≥ ½max. Inside, it **draws before** testing `isHit` (`SkillCapes.java:121-127`), 35/99 | +20% max | attacker | EH | same | (cape-strength, wearer) |
| Defense cape: `CombatFormula.java:166` | drawn only on a hit against a player. Draws **before** the `damageToPlayer > 0` test, 35/99 | halve damage | victim | EH | same | (cape-defense, wearer) |
| Ranged cape: `S/event/rsc/impl/projectile/RangeEvent.java:146`, `ThrowingEvent.java:172` | 10/99, every shot | double shot (delay 1) | shooter | EH | same | (cape-ranged, wearer) |
| Magic cape: `SpellHandler.java:111` | only if `rollMagicCape`, 10/99 | no runes used | caster | GT | same | (cape-magic, wearer) |

### 1.2 Combat side effects: 13 sites

| site | distribution, quirks | decides | owner | thread | key |
|---|---|---|---|---|---|
| `S/event/rsc/impl/combat/CombatEvent.java:170` | chain: hitter is player && `want_poison_npcs` && poisoned weapon && target poison<10 && `random(1,50)==1` (1/50). **No `target.isNpc()` test**: in PvP `:173` casts the target to `Npc`, throwing `ClassCastException` after the poison is applied. `GameTickEvent.call` then stops the combat event (`GameTickEvent.java:60-63`) (inferred consequence) | poison NPC | hitter | EH | (poison-proc, hitter) |
| `S/event/rsc/impl/combat/scripts/all/PlayerPoisonScript.java:26` | `random(1,4)==1` drawn on **every** PvP hit, before the poisoned-gear check | poison player | attacker | EH | (poison-proc, attacker) |
| `.../NpcPoisonPlayerScript.java:26` | name check first, then `nextInt(100)>=90` (10/100) | NPC poisons player | NPC | EH | (poison-proc, npc) |
| `S/event/rsc/impl/projectile/RangeUtils.java:214`, `ThrowingEvent.java:202` | `random(1,8)==1` vs a player with poisoned ammo | poison | shooter | EH | (poison-proc, shooter) |
| `RangeUtils.java:221`, `ThrowingEvent.java:210` | `random(1,50)==1` vs an NPC with poison<10 (`want_poison_npcs`) | poison | shooter | EH | (poison-proc, shooter) |
| `.../scripts/all/DragonFireBreath.java:85` | G2 `Math.random() < reduction`, only for a baby blue dragon with reduction≤0.25. **G2 and G1 in one decision** | breath lands | dragon | EH | (dragonfire, npc) |
| `DragonFireBreath.java:86` | `random(1,maxHit)`, nested in `:85` | breath damage | dragon | EH | (dragonfire, npc) |
| `DragonFireBreath.java:93` | min(curHits, `random(0,maxHit)`), maxHit=⌈max·reduction⌉ | breath damage | dragon | EH | (dragonfire, npc) |
| `Formulae.java:270/272` ← `RangeEvent.java:156`, `ThrowingEvent.java:184` | §0. Only if damage>0 and (target is a player or `ranged_gives_xp_hit`) | +1 xp rounding | shooter | EH | (ranged-xp, shooter) |
| `Formulae.java:652` ← `RangeUtils.java:186`, `S/event/rsc/impl/projectile/RangeEventNpc.java:90`, `ThrowingEvent.java:187` | 6/7 | ammo dropped vs lost | shooter | EH | (ammo-drop, shooter) |
| `S/model/entity/npc/NpcBehavior.java:225` → `EnchantedCrowns.java:152-158` | chain: target is a player && crown worn && `custom_sprites`, then 30/99, then && batch active | dodge an NPC attack | target player | GT (NPC AI) | (crown-mimicry, wearer) |

Combat scripts are iterated in `HashMap<String,…>` order keyed by class name (`S/event/rsc/impl/combat/scripts/CombatScriptLoader.java:22-25,57-83`). That order is deterministic (String hashes) but arbitrary, and it fixes the draw order of poison versus dragonfire within one hit.

### 1.3 NPC roaming, retreat, aggression: 11 sites (+2 admin)

| site | distribution, quirks | decides | owner | thread | key |
|---|---|---|---|---|---|
| `S/model/entity/npc/NpcBehavior.java:160` | `random(0,1)`, P(move)=1/2. Drawn once each time the **wall-clock** roam timer is due and the path is finished (`:158`). It is drawn even when the NPC is busy, removed or respawning (those are tested after the draw, `:163`) | roam this window | NPC | GT | (npc-roam, npc) |
| `S/model/entity/npc/Npc.java:1126`, `:1127` | x then y: U[max(minX,x−8), min(maxX,x+8)]. A target in the gnome-course box (680..696, 491..511) means stay put. Drawn only when `:160`=1 and not busy/removed/respawning. Throws if the NPC is more than 8 tiles outside its box (inferred: it can be teleported) | roam target | NPC | GT | (npc-roam, npc) |
| `NpcBehavior.java:358`, `:359` | U over the box x, then y | retreat target | NPC | EH (called from `CombatEvent.java:178`) | (npc-retreat, npc) |
| `NpcBehavior.java:361`, `:362` | x+`random(−1,1)`·time, y likewise. Used with time=−3 by the crown of mimicry (`:230`) | dodge step | NPC | GT | (npc-retreat, npc) |
| `NpcBehavior.java:374`, `:375` | U over the box | gnome-ball tackle retreat | NPC | GT | (npc-retreat, npc) |
| `NpcBehavior.java:307` | `random(0,1)==0`, P(push away)=1/2 | tackle outcome | NPC (gnome baller) | GT | (gnome-tackle, npc) |
| `NpcBehavior.java:311` | `TACKLING_XP[random(0,3)]` = {7,10,15,20}. Only on push-away | xp | NPC | GT | (gnome-tackle, npc) |
| admin: `S/model/entity/Mob.java:576` → `S/model/world/World.java:323` | G2 index into `players.indices()`. **LOOP** up to 30 retries while it picks itself or null | "lain" possession event | world | EH | (admin, world) |
| admin: `S/model/Point.java:557` ← `P/authentic/commands/Event.java:423` | `random(0,3)` start direction | furthest walkable tile | admin | PT | (admin, player) |

Aggression has **no draws**. The target is the first in-range player in `getPlayersInView()` order (`NpcBehavior.java:109-133`).

### 1.4 Drops: 4 sites + weighted helpers

| site | distribution, quirks | decides | owner | thread | key |
|---|---|---|---|---|---|
| `S/content/DropTable.java:141` | `hit = random(0, W−1)`. Takes the first entry with cumulative sum > hit. **Fall-through quirks:** (a) a members-only item on a free world, an unholy mould the player opted out of, or a weight-0 entry hits `continue` (`:162-170`), so the hit goes to the **next listed entry**, which inherits that weight; (b) bad-luck mitigation raises only that entry's threshold, not the running sum (`:147-150`), which steals probability from the entries after it | main roll | NPC | wherever `killedBy` runs: EH (melee, projectiles), PT, GT (`S/Server.java:741-757` stuck-NPC vacuum) | (drop-roll, npc) |
| ↳ recursion | NOTHING with a ring of wealth: one more `rollItem(false)` (`:156-158`). TABLE: a nested roll (`:190`). A table of only tables rolls each subtable (`:197-201`). **Draw count depends on outcomes and gear** | | | | |
| `DropTable.java:318` | `random(1,den) ≤ num`. Ring of wealth rescales num/den (`:316-317`). KBD custom table only (`S/model/entity/npc/Npc.java:516`) | rare-table access | NPC | as above | (drop-access, npc) |
| `Npc.java:400` → `EnchantedCrowns.java:185-191` | occult crown 4/99 on each bones drop. Draws before the cache-key check | destroy bones for xp | killer | as above | (crown-occult, wearer) |
| `Npc.java:642` | herbalist crown 4/99. Drawn **once per herb item in the drop loop** (`:635-642`) | destroy herb | killer | as above | (crown-herbalist, wearer) |

Loot owner (not RNG, acts like it):
- `Npc.handleXpDistribution` iterates `HashMap<UUID,…>` (`Npc.java:73-81`, `:716-787`) with a strict `>`. A tie goes to the first entry in iteration order.
- Categories go melee, then ranged, then magic.
- Keys are **player UUIDs `new UUID(0, usernameHash)`** (`S/model/entity/player/Player.java:452,477,4049`), **not random**.
- So the tie-break is deterministic, set by HashMap bucket order of the username hashes (and table capacity).
- `docs/2026-11-13-design.md` §2 row 3 ("random UUIDs") is wrong on the cause. The NPC's own UUID is random but is only compared for equality.

### 1.5 Skilling success

218 non-quest plugin sites (214 live, 4 dead) from a sub-agent sweep of `P/` outside quests. I spot-checked these lines: `Thieving.java:409`, `SeersPartyChest.java:55-63`, `PkBot.java:27,59`, `WildernessAgilityCourse.java:36,191`.
- All run on PT unless marked **EH** (an event body) or **raw** (a `new Thread`).
- Owner is the player unless stated.
- All are player-facing except the dev and admin commands.
- Shorthand:
  - **G(req,lvl,b)** = `calcGatheringSuccessfulLegacy`.
  - **Pd(req,lvl,stop,lsf[,mf])** = `calcProductionSuccessfulLegacy`.
  - **W(…)** = `weightedRandomChoice`.
  - **R99** = U[1,99] cape/crown roll (§0).
- Key default: (skill-success:<skill>, player).

| site | expression → distribution | decides | draw-count note |
|---|---|---|---|
| `P/authentic/skills/fishing/Fishing.java:35` → `S/external/ObjectFishingDef.java:68` | **G2** one U[0,1) roll. Takes the first fish with `rate(level) > roll`. The rates are cumulative (cascade=1), so P(i)=rate_i−rate_{i−1}. Rate is 0 below the requirement | catch and which fish | 1 per attempt (callers `Fishing.java:202`, `:292`, `Development.java:835`). Level ≥143 throws AIOOBE **after** drawing. The batch also draws the crown and depletion; it ends on repeat count, interrupt, spot gone, bait, fatigue |
| `Fishing.java:397-407` big net (callers `:229`, `:157`) | **G2** independent Bernoulli per fish with req ≤ level; mackerel twice | each fish | **LOOP** up to 9 draws, count set by level |
| `P/authentic/skills/woodcutting/Woodcutting.java:178-180` (callers `:102`, `Development.java:950`) | **G2** `getRate(lvl,axe) > roll` | log | only when `!isOldWoodcut`; AIOOBE at ≥143 after the draw |
| `Woodcutting.java:103` | G1 `chopLogs` = Pd(1,lvl,true,60) | old normal log | **the generator (G1 or G2) depends on config and tree** |
| `P/authentic/skills/woodcutting/WoodcutJungle.java:186-187` ← `:104` | G(50,lvl,axe bonus 0–16) | hack jungle | `force` skips the draw (`:55`) |
| `P/authentic/skills/mining/Mining.java:383-384` ← `:239` | G(req,lvl,b), b>0 only with batch progression | ore | draws before the level `&&`. **LOOP**: with `!mining_rocks_extended` every success depletes, so the batch is roll-until-success |
| `Mining.java:177`; `P/authentic/skills/mining/GemMining.java:84` | `can_prospect_fail && (random(0,3)!=1 \|\| reqlvl>lvl)`: P(fail)=3/4 | prospect | draws before the level test; `reqlvl` is the **pickaxe's** requirement |
| `GemMining.java:234-235` ← `:142` | G(40,lvl,0) | gem | as Mining |
| `P/authentic/skills/thieving/Thieving.java:41-42` ← `:386` | G(req,lvl,40) | pickpocket | the batch ends on the first fail |
| `Thieving.java:387` | R99≤15, only on a failed pick with the cape | fail→success | key (cape-thieving, wearer) |
| `Thieving.java:34-38` ← `:683`, `M/legendsquest/obstacles/LegendsQuestGameObjects.java:494` | G(req, lvl+10 with lockpick) | lock | **LOOP**: retry until success or the batch runs out |
| `Thieving.java:53` | `60 > random(0,100)`: 60/101 | tea stall caught | drawn before the null and level checks |
| `P/authentic/skills/agility/AgilityShortcuts.java:609`, `:646` | `random(1,100)>10 \|\| cape`: 90/100 | stepping stones | draws even with the cape |
| `AgilityShortcuts.java:687`, `:724` | Pd(19, agi−48, false, 58, 26) \|\| cape; caps at 230/256 | lava stones | draws even with the cape |
| `AgilityShortcuts.java:784-786` ← `:114`, `:157`, `:440`, `:476`/`:491`, `:759` | cape → true with **no draw**; else Pd(req,lvl,false,req+30) | shortcut | 0–1 |
| `AgilityShortcuts.java:789-791` ← `:272`, `:294`, `:317`, `:340` | cape → no draw; else Pd(req,lvl,true,stop) | shortcut | 0–1 |
| `P/authentic/skills/agility/BarbarianAgilityCourse.java:168-169` ← `:71` | Pd(35,lvl,false,50,4) | obstacle | drawn for NET and HANDHOLDS too, which ignore it |
| `P/authentic/skills/agility/WildernessAgilityCourse.java:191-192` ← `:36` | `random(1,5)`: gate fails on 1–2 (2/5, **level-independent**); the value also picks the pit tile | gate | drawn on **every** obstacle click before the level check |
| `WildernessAgilityCourse.java:187-188` ← `:90` | Pd(52,lvl,false,77,4) | obstacle | drawn for the pipe and vine too, which ignore it |
| `P/authentic/skills/cooking/ObjectCooking.java:194` | `!burnFood(..) \|\| lava eel \|\| pitta≥58`. burn = 1−Pd(req, lvl+gauntlet bonus, true, perfect-def req or req+35) (`S/util/rsc/Formulae.java:170-184`) | burn | always draws, even when forced; 1 per raw item |
| `P/authentic/skills/cooking/InvCooking.java:81`; `:182` | goodWine Pd(35,lvl,true,70); tasty kebab `random(0,31)<1` 1/32 | wine; dodgy kebab | 1 |
| `P/custom/misc/GrapeEmpowerment.java:162` | Pd(70,lvl,true,105) | powerful wine | 1 per wine |
| `P/authentic/skills/crafting/Crafting.java:1087`; `:1331` | crackPot 1−Pd(req,lvl,true,req+8); smashGem 1−Pd(req,lvl,true,req+89) for opal/jade/topaz only | pot cracks; gem smashed | 1 per item |
| `P/authentic/skills/smithing/Smithing.java:237`; `P/authentic/skills/smithing/Smelting.java:331` | breakGoldenItem 1−Pd(50,lvl,true,80); iron `random(0,1)==1` 1/2 impure | bowl; iron | 1 per item |
| `P/authentic/skills/firemaking/Firemaking.java:87`, `:181` | lightLogs Pd(1,lvl,true,60); lightCustomLogs Pd(req,lvl,true,req+59) | fire lit | **LOOP**: retry the same log on failure |
| `P/custom/skills/harvesting/Harvesting.java:548-549` ← `:177`, `:272`, `:399` | G(req,lvl,0). `:177` is hard-coded (1,99), so 127/128 | produce | `:399` skipped on the no-tool damage roll or NEGLECTED |
| `Harvesting.java:395` | `tool==NOTHING && random(0,1)==1` | bare-hand damage | no tool only |
| `Harvesting.java:493-506` ← `:343` | `random(1,7)==1` water (1/7), else `random(1,5)==1` soil (6/35) | care event | 1–2 at the start of every iteration |
| `P/authentic/itemactions/Cactus.java:37` | cutCacti 25/101 fail | waterskin | 1 |

### 1.6 Skilling yields and depletion

Key: (node-deplete, object) for depletion; (skill-yield:<skill>, player) for the rest. Capes and crowns: (cape-<x>, wearer), (crown-<x>, wearer).

| site | expression → distribution | decides | draw-count note |
|---|---|---|---|
| `Fishing.java:376-377` ← `:357`, `:288` | `fishing_spots_depletable && random(1,250)<=depletion` | spot depletes (object) | config on (Coleslaw, Cabbage), after a catch |
| `Fishing.java:349`; `Woodcutting.java:115`; `Mining.java:278`; `GemMining.java:151`; `Harvesting.java:290`, `:423` | crown of the items R99≤8 | extra yield | on success |
| `Woodcutting.java:124` | `random(1,100)<=fell && !cape` | tree falls (object) | every successful swing, even if the tree is already gone |
| `Woodcutting.java:203-204` | cape R99≤35 | stop the fall | only when the fell roll hit |
| `WoodcutJungle.java:122` | `random(0,10)==8`: 1/11 | bonus log | on success |
| `Mining.java:240` → `:338-339` | `random(1,200) <= (dragonstone ammy ? 2 : 1)`, then `random(0,100)`: diamond 10, ruby 20, emerald 30, sapphire **41** (/101) | gem instead of ore | the gem ends the batch with no depletion |
| `Mining.java:253`; `:257`, `:268` | mining cape R99≤8 double; clay + crown of dew R99≤60 | double / soft clay | branch |
| `Mining.java:291`; `GemMining.java:161` | `!extended \|\| random(1,100)<=depletion` / `<=39` | rock depletes (object) | draws only when extended |
| `GemMining.java:241-244` ← `:143` | W(64,32,16,8,3,3,2), or with dragonstone ammy W(60,30,15,9,5,5,4) (/128) | which gem | drawn before the rock-exists check |
| `Thieving.java:105` | U[1,100] against cumulative chances: gem stall 65/20/10/5; other stalls fixed | stall loot | drawn before the fatigue check, so it can be wasted |
| `Thieving.java:244` | U[1,100]; every chest chance is 100 | chest loot | 1 **wasted** draw per chest |
| `Thieving.java:409` | `random(0,total)` **inclusive** → a phantom extra outcome: 1/129 Workman, 1/104 Rogue, 1/101 gnomes, 1/96 Hero (Hero sums to 95) | pickpocket loot | 1 per success |
| `P/authentic/skills/herblaw/Herblaw.java:843` | U[min,max] fish-oil yield (e.g. raw shark [2,3]; [1,1] still draws; 0 adds an amount-0 item) | grind yield | 1 per item |
| `Herblaw.java:478`, `:572`, `:690` | herblaw cape R99≤10 | ingredient saved | 1 per potion |
| `Crafting.java:1245` | **G4** 5 × `new Random().nextDouble()*99 > 91.66667−lvl/1.32` → 1+Binomial(5,P) vials | vial count | 5 fresh **time-seeded** generators (`want_custom_quests`) |
| `Smelting.java:302` | smithing cape R99≤25 | half coal | 1 per bar |
| `P/authentic/skills/fletching/Fletching.java:273`, `:555` | fletching cape R99≤20 | double set | 1 per set |
| `Firemaking.java:92`, `:189` | firemaking cape `return true` | duration | **0 draws** |
| `P/authentic/misc/Bones.java:59` | prayer cape R99≤100 | bonus | always true, still 1 draw |
| `Harvesting.java:187`; `:255`; `:256` | 1/10 Christmas tree depletes; seaweed 1/4 (before the fatigue/level checks); `calculateHerbDrop` /128 | yield | branch |
| `Harvesting.java:283`, `:416` | harvesting cape R99≤20 | double | on success |
| `Harvesting.java:297` → `:303` | `random(1,100) <= (herb ? 10 : 20)`, then respawn `random(60,240)·1000` ms (→ ticks) | depletion and respawn (object) | nested |
| `Harvesting.java:409`; `:430`; `:453` | 1/15 bonus (drawn on every success); exhaust/100; 1/21 skip depletion (drawn whatever the event) | yield/deplete | wasted draws |

### 1.7 Item actions and consumables

Key: (item-action:<item>, player). Crackers: (cracker, puller).

| site | expression → distribution | decides | draw-count note |
|---|---|---|---|
| `P/authentic/itemactions/Eating.java:245`; `:269` | fish oil 1/2 heals 1; sweetened fruit U[1,2] | heal | only if HP<max |
| `Eating.java:291` ← `:68` → `:299`, `:309`, `:326` | kebab U[0,31]: dodgy 1/32, amazing 1/32, heal 10–20 7/32, 10% 20/32, nothing 3/32; then nested U[2,4]/U[1,3]/U[10,20] | kebab | nested |
| `Eating.java:350` ← `:72` | U[0,2] | tasty kebab line | 1 |
| `Eating.java:461-462` ← `:213` | hits cape R99: ≥75 +6, ≥50 +4, ≥25 +2, else 0 (25/25/25/24 of 99) | extra heal | cape only |
| `P/authentic/itemactions/Drinkables.java:529` | `random(0,25000)==0` | half-full jug | every wine drink, even when the result is forced |
| `Drinkables.java:710`, `:714` | U[0,5] chalice effect; U[0,1] −1/−3 HP | effect | nested |
| `P/authentic/itemactions/InvAction.java:175` ← `:42` | 1/11 | oyster pearl | 1 |
| `P/authentic/itemactions/PotFlour.java:50`; `:51` | hopper && crown of dew R99≤60; `dough_conf` cached or U[0,3] | dough | branch |
| `P/authentic/misc/Casket.java:23` → `:37`, `:68` | U[0,1081]: coins 586, sapphire 274, emerald 131, ruby 57, diamond 17, key 17 (/1082; comments say /1081); then U[0,6] coin tier / U[0,1] key half | loot | drawn **before** the casket is removed |
| `P/authentic/misc/ChristmasCracker.java:80`/`:82`, `:130`/`:132`; `:85`, `:135`; `:89` | W(phats) /128 (/138 with a custom black phat); W(prizes) /128; U[0,1] who gets both | prizes | the pair |
| `P/authentic/misc/HalloweenCracker.java:150`, `:215`; `:173` → `:182`; `:156` | W(16 masks) /256; W(… REROLL4 48) /188, and on REROLL4 W(5 junk) /256; U[0,1] | prizes | 1–2. **`:176`, `:178`, `:180` dead** |
| `P/authentic/misc/CrystalChest.java:49` | U[0,10000] over 12 bands (dragonstone 1673, spinach 3969, …, rune legs 26) | loot | 1 |
| `P/authentic/itemactions/SeersPartyChest.java:52` → `:59-60`; `P/authentic/itemactions/EventPartyChest.java:54` → `:60` | U[1000,5000] ms (→ ticks), then **EH** `while(true)` tile reroll: `nextInt(11)+490`, `nextInt(8)+…`; event chest `x+nextInt(R)`, `y+nextInt(R)` (+x/+y quadrant only; **R≤0 throws on EH**) | drop tile (world) | **LOOP**, unbounded, 2 draws per try |
| `P/custom/misc/Present.java:446`, `:511` (← `:398`/`:415`, `:400`/`:418`); `:461` | `DropTable.rollItem(false, recipient)` (nested, ≈2 draws, inferred); coal taunt U[0,8] | present | nested |
| `P/custom/misc/AgilityCape.java:39` | `ifrandom(2)`: 2/255 | trip | 1 |

### 1.8 Minigames

`S/content/minigame/fishingtrawler/FishingTrawler.java`. The event has owner null, so it runs on EH in the non-player phase. Owner world: one instance per boat.

| site | distribution | decides | draw-count note |
|---|---|---|---|
| `:229` | U[min,max] leaks. 1 player: [1,5]. 2: [2,6]. Else [4, 5+n] | new leaks | each time the leak timer is due |
| `:245` | U[min,max]·640/GAME_TICK (floor). 1p [15,24], 2p [8,15], else [5−n/2, 10] | ticks to the next leak | same |
| `:276` | `random(0,1)==0` | catch this cycle | short-circuit after `!isNetBroken()` |
| `:277` | U[0, n+3] | fish caught | nested in `:276` |
| `:282` | `random(0,100)>=75`, P=26/101 | net breaks | every leak cycle, broken or not |
| `:298`, `:302` | U over Murphy's lines | chat | by stage |
| `:336` | U[5,12]·60000/GAME_TICK (floor) | game length in ticks | at start |
| `:386-387`, `:389-390` | x U[minX+1,maxX−1], side `random(0,1)` | leak tile | **LOOP** `:381`: 2 draws per leak. `break` when there is no free slot, `continue` when the tile is taken, both **after** drawing |
| `:458`, `:461` | U[1,3] / U[2,4] | water bailed | PT (bail plugin) |

Gnome-ball tackle: see §1.3. Plugin minigames: see below.

**Plugin minigames.** Owner is the player unless stated. Key: (minigame:<name>, owner).

| site | expression → distribution | decides | thread / draw-count note |
|---|---|---|---|
| `P/authentic/minigames/mage_arena/MageArena.java:232` | 1/2 | battle mage spares you | **EH** `DelayedEvent` every 3 ticks |
| `MageArena.java:320` | `random(1,100)!=1 && !recentMaged`: 1/100 per tick | Kolodion attacks on his own (npc) | **EH**: **one draw every tick** in range, so the draw count equals ticks |
| `MageArena.java:323`/`:325`; `:348`; `:371` | 1/2 then nextBoolean; god spell U[0, 1+(stage≥2)]; nextBoolean behind a short-circuit | Kolodion turn/spell/message (npc) | **EH**; bound depends on form |
| `MageArena.java:409` | U[7,15] | spawn blast | PT |
| `P/authentic/minigames/gnomeball/GnomeBall.java:114`, `:149`; `:126`, `:161`; `:180-182` | U[0,4]<2(+2), U[0,9]<4(+2) (outer/inner); U[0,2]<2 \|\| outer (always drawn on a miss); U[0,2] cheer (npc) | goal; message | PT |
| `P/authentic/minigames/gnomeball/GnomeNpcs.java:307`, `:313` | 1/2 tackle; XP index U[0,1] | tackle | PT (cf. core `NpcBehavior.java:307-311`, which uses U[0,3] over 4 XP values) |
| `P/authentic/minigames/gnomerestaurant/GnomeRestaurant.java:157-158` ← `:148`, `:446`; `P/authentic/minigames/gnomebar/GnomeBar.java:146-147` ← `:137`, `:311` | U[0,8] / U[0,4] order | order (npc) | always drawn and spoken; stored only if no job is cached |
| `P/authentic/minigames/gnomerestaurant/GnomeCooking.java:335-336` ← `:199`; `P/authentic/minigames/gnomerestaurant/SwampToads.java:41` | burnFood; 8/11 toad escapes | | PT |
| `P/authentic/minigames/kittencare/KittenToCat.java:209`, `:210`; `:323` | U[4,6] ×2; 1/10 | hunger/loneliness; eats rat | PT |
| `P/authentic/minigames/fishingtrawler/TrawlerCatch.java:53`; `:103` | 1/2 fish vs junk; junk U[0,11] | reward | **LOOP** over fishCaught (×1.5 with the cape) |
| `TrawlerCatch.java:146-147` ← `:56`…`:91` | G(req,lvl,18) per tier, else-if cascade manta→sardine | which fish | **1–8 draws per fish**: each tier draws before its level test |
| `P/authentic/minigames/fishingtrawler/InspectNet.java:36`; `Murphy.java:246` | 1/2 net fixed; U[0,2] line (npc) | | PT |
| `P/custom/minigames/CombatOdyssey.java:731`, `:745` ← `:421`, `:717` (and quests, §1.9) | U[0, n−1] | new task | **LOOP**: rerolls duplicates inside `while(alreadyComplete)`; **throws if n==0** |
| `P/custom/minigames/ABoneToPick.java:80`; `:384` | U[1,3]; U[stage≥3 ? 1 : 4, 10] | lines (npc) | bound depends on state |
| `P/custom/minigames/ALumbridgeCarol.java:393`; `P/custom/minigames/estersbunnies/Duck.java:46`; `P/custom/minigames/micetomeetyou/EakTheMouse.java:465` | U[0,3] cape colour (drawn before accepting); U[0,9]; U[0,5] (2 and 5 share `default`) | lines | PT |
| `P/custom/minigames/pets/AceArcher.java:50`, `BabyBlueDragon.java:50` | `random(0,4)!=0`: 4/5 | capture | `npc.getRandom()` at `:31` is inside `/* */` (no such method) |

**NPC dialogue and flavour** (PT; key (npc-chat, npc)):
- `P/authentic/npcs/Man.java:25` (nextInt(20)), `:26` (nextBoolean, drawn every talk, used only on line 13), `:74` (nextInt(3)).
- `P/authentic/npcs/Pirate.java:20` (25).
- `P/authentic/npcs/grandtree/Gnomes.java:24`, `:52`, `:89`, `:131`, `:193` (4/5/6/9/9).
- `P/authentic/npcs/barbarian/Barbarians.java:22` (U[0,11]; 2 starts a fight).
- `P/authentic/npcs/barbarian/Oracle.java:63` (U[0,7]).
- `P/authentic/npcs/ardougne/west/Citizens.java:121-122` (tomato 3×3).
- `P/authentic/npcs/falador/Barmaid.java:52`, `P/authentic/npcs/varrock/Bartender.java:97` (nextInt(2)+1 damage).
- `P/authentic/npcs/varrock/Apothecary.java:176` (2/3).
- `P/authentic/npcs/alkharid/ShantayPassNpcs.java:154` (`random(0,25)==0` = **1/26**; the comment says 1/25).

**Misc plugins** (PT unless marked):
- `P/authentic/defaults/Ladders.java:228-229`: U[0,4]−2 per axis.
- `P/authentic/misc/ExitPortal.java:120`, `:124`, `:128`: U over 5/8/12.
- `P/authentic/misc/StrangeBarrels.java:109`: U[0,4] outcome.
- `StrangeBarrels.java:115-116`: **EH**, respawn tile U 10×16, no reroll.
- `StrangeBarrels.java:150`, `:156`, `:161`, `:167`, `:183`, `:193`: nested.
- `StrangeBarrels.java:208`: the bound comes from the previous draw.
- `P/authentic/misc/Panning.java:150`, `:162`: nothing 41/101.
- `P/authentic/misc/Sheep.java:36`: 4/5. **LOOP** until the first fail.
- `P/authentic/misc/CutWeb.java:38`, `:85`: cutWeb.
- `Thieving.java:473`: U[0,8] trap damage.
- `P/custom/npcs/PkBot.java:59`, `:61`: `random(1,100) < 25` = **24/100**; gold U[100,1000].

**Admin, mod and dev commands** (PT; not player-facing except to the target):
- `P/authentic/commands/Admins.java:65-82`: dead.
- `Admins.java:572`, `:595`: loops to stdout.
- `Admins.java:1046`, `:1059`: lemons.
- `Admins.java:545` → `S/event/custom/HolidayDropEvent.java`; `:2320`, `:2388` → `NpcLootEvent`: EH.
- `P/authentic/commands/Moderator.java:1379-1382`: 4 per online player; w or h ≤0 throws mid-loop.
- `P/authentic/commands/PlayerModerator.java:1291`: 12 × U[124,180].
- `PlayerModerator.java:1313`: tongues.
- `P/authentic/commands/RegularPlayer.java:1206-1219`: **G4** Discord token, 10 characters × 2–3 draws.
- `P/authentic/commands/Event.java:423`, `:554`, `:1424`: §1.3, §1.10.
- `P/authentic/commands/Development.java:835`, `:853`, `:884-885`, `:950`: G2 simulators, loops.
- `Development.java:794`, `:1020`, `:1036` (`droptest`): **raw `new Thread`** drawing G1 off every server thread.

### 1.9 Quests: 106 sites (all on PT except 4 on EH)

Generators: G1 103 (63 `random`, 2 `Functions.random`, 21 `nextInt`, 7 `nextBoolean`, 10 Formulae wrappers); G2 3. Owner is the player unless stated. A row that lists several lines counts one site per line.

| site | distribution | decides | draw-count note |
|---|---|---|---|
| `M/ClockTower.java:247` | cutWeb 2/5 | rat-cage gate | custom-mechanics branch only |
| `M/DwarfCannon.java:477` | nextInt(2) | chat (npc) | dead: the NPC has no spawn |
| `M/DwarfCannon.java:608` ← `:507`; `:512` | `random(0,100)>75`: 25/101; then U[2,3] damage | railing | fail branch |
| `M/DwarfCannon.java:612` ← `:689`, `:708`, `:727`, `:746`, `:765` | `random(0,100)>60`: 40/101 | cannon inspect/fix | 1–2 draws per inspect |
| `M/FightArena.java:289` | nextBoolean | greeting (npc) | branch |
| `M/FishingContest.java:234` | U[0,100]: 80/101, 15/101, 6/101 | announced winner (npc) | branch |
| `M/GertrudesCat.java:386`; `M/SeaSlug.java:627`; `M/SeaSlug.java:652` | nextInt(2)+1; nextInt(8)+1; **nextInt(1)+7 (always 7, still draws)** | damage | fixed / branch |
| `M/Jungle_Potion.java:384`; `M/MurderMystery.java:812`; `M/grandtree/GrandTree.java:745`, `:1094`; `M/TheHolyGrail.java:339` | nextInt(3); U[0,4]; nextInt(14); nextBoolean; nextBoolean | chat (npc) | branch |
| `M/LostCity.java:102` | 661+U[0,10]−5 | leprechaun walk y (npc) | after `delay()` |
| `M/MurderMystery.java:311` | U[1,6] | murderer (saved to cache) | once |
| `M/Observatory.java:698` ← `:564`, `:583`, `:619` | U[0,11] | constellation and reward | stored in **plugin field `selectedNumber` `:27`**, shared by every player on the server |
| `M/Waterfall_Quest.java:329`, `:340`, `:457`; `:488` | U[4,10]; U[1,10] | damage | branch |
| `M/WitchesHouse.java:279` / `:281`; `:435` | nextInt(9)+1 / nextInt(14)+1, one by current HITS; 1/4 | shock damage; shapeshifter weakens (npc) | branch |
| `M/digsite/DigsiteDigAreas.java:188`, `:205`, `:251`, `:311`, `:316`; `M/digsite/DigsiteObjects.java:138` | U over item arrays (11/7/11/19); coins 5 or 10; U[0,8] | finds | `:209` `!= -1 \|\| != -2` is always true, so `give(-1/-2)` happens on 2/7 of rolls |
| `M/grandtree/GrandTree.java:417` | nextBoolean | own line spelling | branch |
| `M/shilovillage/ShiloVillageUtils.java:79` ← `ShiloVillageObjects:102`, `:223`, `:261`, `:310`, `:414` (inverted: true = fall), `LegendsQuestWallObjects:109` | draws U[1,100] **before** the checks. diff<0: **true**. 0..14: (30+diff)/100. ≥15: 90/100 (the `→80` assignment is dead) | agility | always 1 draw |
| `M/watchtower/WatchTowerDialogues.java:82` | U[0,3] | skavid phrase = correct answer (npc) | fixed. The "Ar" option is never correct |
| `M/watchtower/WatchTowerObstacles.java:503` ← `:317` | **G2** `(int)(Math.random()*8)` | chest result (spawn or item) | fixed |
| `M/legendsquest/mechanism/LegendsQuestBullRoarer.java:54` | nextInt(4): 0 nothing, 1–2 Gujuo, 3 attack | bull-roarer | **LOOP**: on 3 with no native within 5 it recurses (`:82`), so effective 1/3 : 2/3 |
| `.../LegendsQuestBullRoarer.java:106` | U[0,3] | farewell (npc) | **EH** `DelayedEvent`, 150 s. 0–1 draws |
| `.../LegendsQuestHolyWater.java:40`, `:63` | U[1,15] | bowl charges (cache) | only when the key is absent |
| `.../LegendsQuestInvAction.java:112`; `.../npcs/LegendsQuestEchnedZekin.java:85` | 1/2 | dagger hits 14 (npc) | branch |
| `.../LegendsQuestEchnedZekin.java:425` | U[8,15] | damage (npc) | branch |
| `.../LegendsQuestMapJungle.java:62`; `:162` | 1/2; U[0,100]: 30/21/20/20/10 of 101 (comments say %) | message; mapping | branch |
| `.../npcs/LegendsQuestGujuo.java:235`, `:1194` | nextBoolean; U[0,3] | chat (npc) | 0 prints two lines (unchained `if`) |
| `.../LegendsQuestGujuo.java:1156` | failCalculation(PRAYER,42) | bless bowl | **LOOP**, menu-gated: a fail costs 5 prayer, which changes the bound |
| `.../obstacles/LegendsQuestCaveAgility.java:190` ← `:40`, `:79`, `:107`, `:135`, `:163` | calcProduction(50, L, false, 80) | balance | `:40` has no level gate: it always fails below 50 but still draws |
| `LegendsQuestCaveAgility.java:47` → `:52` / `:56` / `:60` / `:64` / `:68`; `:95`, `:123`, `:151`, `:179` | U[0,10] severity, then a nested damage band; U[2,3] | fall damage | nested |
| `.../LegendsQuestGameObjects.java:235` → `:243` | U[0,4], then U[10,15] | rope fall | nested |
| `LegendsQuestGameObjects.java:371`, `:421`, `:646` | failCalculation(STR/MINING/AGILITY, 50) | gates/boulder/crevice | a fail lowers the stat and changes the next bound. `:421` is reachable by fall-through |
| `LegendsQuestGameObjects.java:494` → `P/authentic/skills/thieving/Thieving.java:35` | calcGathering, lockpick +10 | pick lock | 1 |
| `LegendsQuestGameObjects.java:943` | 1/2 | yommi seed grows | fixed |
| `.../LegendsQuestWallObjects.java:139`; `:185` → `:189` / `:194` / `:201`; `:402` | U[0,9]≤3 (2/5); U[0,5] band, then U[3,7]/U[8,17]/U[18,37]; U[1,5] | burns | nested |
| `M/undergroundpass/mechanism/UndergroundPassMechanismMap1.java:75` | nextInt(5)==1 | arrow misses | branch |
| `.../npcs/UndergroundPassIbanDisciple.java:51`; `.../UndergroundPassPaladin.java:29` | nextInt(4); nextInt(2) | chat (npc) | branch |
| `.../obstacles/UndergroundPassAgilityObstacles.java:127` ← `:36`, `:87`, `:107`; `UndergroundPassObstaclesMap1.java:297`, `:336` | calcProduction(1, L, false, 71) | crossings | `:297` draws before the null test |
| `UndergroundPassAgilityObstacles.java:122`; `UndergroundPassObstaclesMap1.java:418` | U[5,25]·GAME_TICK ms, U[3,15]·GAME_TICK ms | message-event delay | then `S/event/custom/UndergroundPassMessages.java:25` nextInt(6) on EH |
| `UndergroundPassObstaclesMap1.java:281` ← `:249` | U[1,100] first. diff<0: **true**. (40+diff)/100. ≥15: 80/100 | trip wire | always 1 |
| `UndergroundPassObstaclesMap2.java:114`, `:173`; `UndergroundPassOrbs.java:89`, `:132` | nextInt(10)≤1; nextInt(5)==4; nextInt(20)≤2; nextInt(10)≤2 | slips | branch |
| `UndergroundPassObstaclesMap3.java:163` | ⌊HITS/10⌋+4+U[−1,1] | Iban bolt | branch |
| `UndergroundPassObstaclesMap3.java:193`, `:194`, `:198` | U[796,799], U[3467,3471]; ⌊HITS/10⌋+4+U[−1,1] | blast tile/damage | **EH LOOP**, unbounded, every ⌈640/GT⌉ ticks until a **wall-clock 120 s** timeout (`:167-174`) or exit |
| `M/touristtrap/TouristTrap.java:512`, `:2012` | U[0,3] | guard confiscates key(s) | always drawn |
| `TouristTrap.java:549`, `:3054`, `:3144` | nextInt(5) over `desertTPPoints` | dump point | branch |
| `TouristTrap.java:1213` / `:1224` | 1/2, then a 1/2 retry | lock-pick | ≤2 |
| `TouristTrap.java:3092` → `:3122`, `:3124`, `:3137` (U[4,7]), `:3144` | U[0,3], then a fixed chain | punishment | nested |
| `TouristTrap.java:3328`, `:3355` | 1/2 | bend the bars | **LOOP**, menu-gated recursion (`:3336`, `:3363`) |
| `TouristTrap.java:3385`; `Tourist_Trap_Mechanism.java:250` | nextInt(5)∉{3,4}: 3/5 | bluff/climb/cart | 1 |
| `Tourist_Trap_Mechanism.java:267`, `:280` | **G2** `Math.random() < interp(61,245/254,L)` | forge tip/feathers | array index by level (≤137) |
| `Tourist_Trap_Mechanism.java:890` | 1/2 | driver calls guards | **NPE** after the draw when no guard is near (`:895` inverted null check) |

Quest agility helpers return **true when under-levelled** (ShiloVillageUtils `:82`, UPMap1 `:281`).

### 1.10 PID shuffle: 1 site

| site | distribution | cadence | owner | thread | key |
|---|---|---|---|---|---|
| `S/util/PidShuffler.java:20-22` | Fisher–Yates, `swap(i−1, nextInt(i))` for i=2000..2. Uniform over 2000! orders, **1,999 draws per shuffle**, constant whatever the player count | boot `S/Server.java:389`. After the player loop when `getCurrentTick() % shuffle_pid_order_interval(500) == 0` (`S/Server.java:717-719`). Admin `P/authentic/commands/Event.java:1424`. Interval mutable at runtime (`P/authentic/commands/Admins.java:358`) | world | GT (BT at boot) | (pid-shuffle, world) |

Quirks:
- G3 and the order array are **static** (`PidShuffler.java:6,8`), so all servers in one JVM share one order and one generator.
- The order is also read for PvP 2-2 vs 3-1 (`S/event/rsc/impl/combat/CombatEvent.java:47-59`) and at `S/model/entity/player/Player.java:4577-4579`.
- A **skipped tick that is a multiple of 500 skips that reshuffle** (§3).

### 1.11 Boot-time placement: 0 sites in upstream

- NPCs spawn at `NPCLoc.start` (`S/model/entity/npc/Npc.java:129`). Ground items spawn at `ItemLoc`. No draw happens when they are placed.
- Roaming starts at the first tick (§1.3). The fork seeds later (`EmbeddedServer.seed`, lab/main `S/EmbeddedServer.java:210-226`), so NPC positions at seed time are unseeded. The fork's own comment says so.
- Boot-time draws that feed player bytes:
  - Captcha font sizes `random(25,35)` (`S/util/rsc/CaptchaGenerator.java:382`, BT).
  - Sleepword images and fonts load in `File.listFiles()`/`list()` order, which is filesystem order and unsorted (`CaptchaGenerator.java:101-125`, `:378`). The sleepword index (§1.12) indexes that list.
  - The `pride_month` byte is set from the wall-clock month at boot (§2.3).

### 1.12 Login, session, sleep: 11 sites

| site | distribution | decides | owner | thread | player-facing | key |
|---|---|---|---|---|---|---|
| `S/net/RSCSessionIdSender.java:28` | `Functions.random(0, Integer.MAX_VALUE−1)` | server session id. Written to the socket as 4 or 8 bytes (`:31-41`), and goes into the client's login block / ISAAC seed (inferred) | connection | **SID** (raw thread) | **yes: wire bytes** | (session-id, connection#) |
| `S/util/rsc/CaptchaGenerator.java:65` | U[0, n−1] over prerendered sleepwords | sleep image and answer | player | GT/EH (`S/net/rsc/ActionSender.java:425`) (inferred) | yes | (sleepword, player) |
| `CaptchaGenerator.java:83` | `words.get(random(0, words.size()))`: **off by one, throws `IndexOutOfBounds` with P=1/(n+1)** | generated word (custom client, no prerendered words) | player | same | yes | (sleepword, player) |
| `CaptchaGenerator.java:345`, `:346`, `:347`, `:348` | per character: colour, font, y U[25,35], gap U[5,10] | PNG bytes | player | same | yes | (sleepword, player) |
| `CaptchaGenerator.java:382` | U[25,35] per font | font sizes | world | BT | yes (PNG) | (boot, world) |
| `S/util/RandomUsername.java:13`, `:19`, `:40` | G2. **LOOP**: up to 256 tries against the DB, then `while(true)` | placeholder name (mod rename) | admin | PT | mods only | (admin, world) |

### 1.13 Crypto and identity: 5 sites (G5)

| site | use | player-facing |
|---|---|---|
| `S/util/rsc/DataConversions.java:139` → `S/util/BCrypt.java:670-674` | 16-byte bcrypt salt: register (`S/login/CharacterCreateRequest.java:202,296`), password/PIN/recovery changes (`S/login/PasswordChangeRequest.java:92`, `BankPinChangeRequest.java:100`, `RecoveryAttemptRequest.java:145`, `RecoveryChangeRequest.java:118`). LT | no. But the **DB rows differ every run**, so a row comparator must normalise hashes or salt from a stream |
| `DataConversions.java:125` `generateSalt` | legacy, **no callers** | no |
| `S/util/BCrypt.java:697` | `gensalt(int)`; unused (grep: the only `gensalt` caller is `DataConversions.java:139`) | no |
| `S/model/entity/Mob.java:167` | NPC UUID, and a wasted one per Player (Player shadows it, `Player.java:4049`). Used for equality, lookup and a lock-order choice (`Mob.java:727`) | no (inferred: never iterated as a hash key) |
| `S/event/rsc/GameTickEvent.java:36` | event-store dedup key. The store is a `LinkedHashMap` (`S/event/rsc/handler/GameTickEventStore.java:33,43`), so its order is insertion order | no |

### 1.14 Miscellaneous

| site | distribution | decides | owner | thread | key |
|---|---|---|---|---|---|
| `S/util/rsc/DataConversions.java:305` (nested `random(0, random(7,13))`), `:315`, `:322`, `:326`, `:327`, `:330`, `:331` | per char: P(apostrophe)=avg 1/(k+1), k∈U[7,13]. Vowel U over 5. Consonant: P(replace)=1/6, then U['A'..'Z'] / U['a'..'z']. **Draw count varies per char and outcome** | "tongues" chat (`S/net/rsc/handlers/ChatHandler.java:50`, `FriendHandler.java:184`, `P/authentic/commands/PlayerModerator.java:1313`) | speaker | GT/PT | (tongues, speaker) |
| `S/event/rsc/impl/DesertHeatEvent.java:152` | nextInt(10)+1 = U[1,10] | thirst damage | player | EH | (desert-heat, player) |
| `S/event/custom/UndergroundPassMessages.java:25` | nextInt(6). 2–4 need stage≥4. **5 and the fall-through both just stop** | message | player | EH | (quest-flavour, player) |
| `S/event/custom/HolidayDropEvent.java:57`, `:66`, `:69` | item U over list; x += U[14,28]; y += U[2,5]. **Draw count depends on its own draws** (it walks the map) | admin holiday drop | world | EH | (holiday, world) |
| `S/event/custom/NpcLootEvent.java:86` | U[0, n−1] | which spawned NPC holds the prize | world | EH | (admin-event, world) |
| `S/plugins/RuneScript.java:142`, `:157`, `:173`, `:408`, `:697` | §0 | script pause/branch | player | PT | (script, player) |

### 1.15 Sites where the number of draws depends on state

Rule for keyed streams: draw order only has to agree within a stream, but **within** a stream the draw count of each decision is part of the contract. Every wasted draw below must be reproduced.

| # | site | dependence |
|---|---|---|
| 1 | Attack-cape **LOOP** `CombatFormula.java:175`, `OSRSCombatFormula.java:158` | unbounded geometric number of reroll passes; G1 and G2 interleaved |
| 2 | `CombatFormula.java:157` vs `:205` | melee damage is drawn on misses, ranged damage only on hits. `:34` draws nothing at maxRoll≤0 |
| 3 | `OSRSCombatFormula.java:147` | no draws for NPCs with str<5 |
| 4 | `Formulae.java:212-228` castSpell; `:318-322` failCalculation | 0 or 1 by level difference |
| 5 | `Formulae.java:333`, `:350` | **always draw, even when the level gate forces the outcome** (wasted draw) |
| 6 | Strength/defense/occult/herbalist crowns and capes (§1.1, §1.4) | short-circuit order: some draw before their other test, some after |
| 7 | `CombatEvent.java:170`; `NpcPoisonPlayerScript.java:26`; `PlayerPoisonScript.java:26` | `&&` chains: the draw comes last, last, and **first** respectively |
| 8 | `DropTable.java:157`, `:190`, `:200` | recursion by outcome and ring of wealth |
| 9 | `NpcBehavior.java:158-160` | the number of roam coins per NPC is set by a **wall-clock** timer. `Npc.java:1126-1127` only on heads |
| 10 | `PidShuffler.java:20` | 1,999 per shuffle. A skipped tick drops a shuffle (§3) |
| 11 | `DataConversions.java:305-331` | per character, nested, outcome-dependent |
| 12 | `FishingTrawler.java:381-395` | 2 per leak, then break or continue after drawing |
| 13 | `HolidayDropEvent.java:54-70` | self-dependent walk |
| 14 | `RandomUsername.java:12-44`, `Mob.java:575` | retry-until loops on DB / world state |
| 15 | `Formulae.java:267-273` | 0 or 1 by damage mod 12 |
| 16 | `Npc.java:635-642` | once per dropped herb item |
| 17 | `CombatScriptLoader.java:57-83` | which scripts draw, in HashMap<String> order |
| 18 | `UndergroundPassObstaclesMap3.java:167-199` | an EH loop bounded by **wall-clock** 120 s |
| 19 | quests: BullRoarer `:54`; Gujuo `:1156`; TouristTrap `:3328`, `:3355`; GameObjects `:371`, `:421`, `:646`; DwarfCannon `:689+` | recursion or menu loops; bounds move with stats |
| 20 | skilling batches: `Mining.java:239-291`, `GemMining.java:142-161` (roll until success when `!mining_rocks_extended`); `Firemaking.java:87`, `:181` (retry the same log); `Thieving.java:683` (retry the lock); `P/authentic/misc/Sheep.java:36` (until the first fail) | **LOOP**: draws per action = attempts to success or the batch cap (`Formulae.getRepeatTimes`, `S/util/rsc/Formulae.java:655-680`) |
| 21 | `Fishing.java:397-407` big net; `TrawlerCatch.java:56-91` | draws per action set by level (else-if cascade: each tier draws before its level test) |
| 22 | wasted draws on forced outcomes: `WildernessAgilityCourse.java:36` (every obstacle); `BarbarianAgilityCourse.java:71` (NET, HANDHOLDS); `ObjectCooking.java:194` (lava eel, pitta); `Drinkables.java:529`; `Thieving.java:53`, `:105`, `:244`; `Bones.java:59` (always true); `AgilityShortcuts.java:609`, `:646`, `:687`, `:724` (draw with the cape on); `Man.java:26`; `Harvesting.java:409`, `:453` | a draw is taken although the outcome is already fixed. Conversely, `AgilityShortcuts.java:784-791` **skip** the draw with the cape on |
| 23 | `SeersPartyChest.java:57-63`, `EventPartyChest.java:60`; `CombatOdyssey.java:731-745` | unbounded **EH** tile rerolls; duplicate-task rejection loop |
| 24 | `MageArena.java:320` | one draw per tick in range: the stream advances with time, not with actions |
| 25 | `Fishing.java:35` vs `Woodcutting.java:103`/`:179` | the generator itself (G1 or G2) changes with config and tree type |

### 1.16 Hash and order nondeterminism that acts like randomness

| site | nature | resolution |
|---|---|---|
| `S/plugins/handler/PluginHandler.java:44` `HashMultimap<Class<?>,Object>` | identity-hash order of plugin instances, per JVM | design §2 already |
| `Npc.java:716-787` loot tie | deterministic `HashMap<UUID(0,hash)>` order (§1.4) | replicate the HashMap order, or resolve with a seeded choice |
| `CombatScriptLoader.java:22-25` | deterministic String-hash order | replicate |
| `CaptchaGenerator.java:101`, `:378` | filesystem listing order of sleepwords and fonts | sort, or fix the list in the fixture |
| `S/plugins/Functions.java:341,353` + `S/net/rsc/handlers/NpcTalkTo.java:53-54` | `npc.multiTimeout = start(ms)`. A steal is detected by `> start`. Two players opening a menu with one NPC **in the same ms** do not see each other. Live this is common (inferred: same-tick packets are µs apart). **A tick clock makes it certain** | pick the live majority outcome |
| `S/model/entity/GroundItem.java:85-91` `equals(Entity)` compares `spawnedTime` | an overload, not reached by collections (`contains` uses identity, `S/GameStateUpdater.java:1157`) (inferred) | none |

### 1.17 What the fork's CountingRandom covers

Fork mechanism (lab/main):
- One `CountingRandom` per server (`S/ServerConfiguration.java:91-95`), bound per thread through `ServerAwareThreadFactory` (`S/util/ServerAwareThreadFactory.java:23`).
- `getRandom()` returns the bound RNG, or the static `rand` when none is bound (`S/util/rsc/DataConversions.java:431-434`).
- `random(int)`, `random(int,int)` and `random(double,double)` all route through it (`:437-512`).
- Seeded by `EmbeddedServer.seed` (`S/EmbeddedServer.java:210-226`).

| source | fork status |
|---|---|
| G1 through DataConversions/Functions/Formulae/RuneScript/SkillCapes/EnchantedCrowns | **covered** on GT, EH, PT, LT, netty and SQL threads (all are `ServerAwareThreadFactory`/`NamedThreadFactory`, lab/main `S/Server.java:346-506`, `S/plugins/handler/PluginHandler.java:55`, `S/event/rsc/handler/GameEventHandler.java:43`) |
| G2: all 13 direct `Math.random()` sites | **covered**: rewritten to `DataConversions.randomDouble()` (`CombatFormula.java:117`, `OSRSCombatFormula.java:21`, `DragonFireBreath.java:85`, `ObjectFishingDef.java:68`, `World.java:323`, `RandomUsername.java:13,19,40`, `Tourist_Trap_Mechanism.java:267,280`, `WatchTowerObstacles.java:503`, `Fishing.java:407`, `Woodcutting.java:179`). `DataConversions.random(int)` too (lab/main `:441-443`) |
| G3 PID shuffle | **covered**: per server, draws `getRandom()` (lab/main `S/util/PidShuffler.java:11-34`) |
| G4 `new Random()` | **covered** (`Crafting.java:1245`, `RegularPlayer.java:1206` → `getRandom()`) |
| `RSCSessionIdSender.java:28` on SID | **MISSED**: raw `new Thread` (lab/main `S/net/RSCConnectionHandler.java:43`), unbound, so it falls back to the static unseeded `rand`. **These are wire bytes** |
| BT draws (captcha font sizes `:382`; `PidShuffler.init` at boot) | **MISSED** for standalone boot (BT unbound). The fork re-inits PID order in `seed()`. Roaming draws between boot and `seed()` come before the seed |
| G5 (bcrypt salt, UUIDs) | not covered (UUIDs harmless; salts change DB rows) |
| static `rand` fallback | still present, so any new unbound thread silently goes unseeded |
| `Development.java:794-1036` `droptest` | **MISSED**: raw `new Thread(new DropTest)`, unbound. Dev only |
| keying | **none**: one shared stream per server, so cross-purpose draw order must match exactly. Per-stream draw counts do not exist; there is one `draws()` total, used in the digest at lab/main `S/Server.java:737` |
| hash orders (§1.16) | not addressed |

## 2. Wall-clock reads that can influence behaviour

Clock model:
- `getCurrentTick()` = (lastTickTimestamp − start)/GT (`S/Server.java:1163-1165`). It is anchored to `nanoTime` and **advances over skipped ticks** (§3).
- `GameTickEvent` countdowns are processed ticks (`S/event/rsc/GameTickEvent.java:68-91`).
- `DelayedEvent(ms)` converts once to ⌈ms/GT⌉ ticks (`S/event/DelayedEvent.java:16`), so it is a tick countdown, not a clock read (§2.4).
- Everything below reads `System.currentTimeMillis()` or `Instant`/`Calendar`/`LocalDate`/`Date` directly.

Tick-equivalent convention: under a tick clock, elapsed = k·GT. For `e >= D` the timer passes at k=⌈D/GT⌉; for `e > D`, at k=⌊D/GT⌋+1; for `e < D`, it stays blocked while k·GT<D. Cells read **@640 / @430**. `tf` = tickFactor = ⌈640/GT⌉ = 1 / 2 (`S/model/entity/npc/NpcBehavior.java:44`).

**Live** (wall clock), each check compares against a stamp taken at some phase of an earlier tick. The 10 ms scheduler jitter plus the phase offset can move the pass by ±1 tick (inferred). "Fork" = converted to `now()` on lab/main (`S/Server.java:1302-1306`: `clockOrigin + tick·GT` under `LOCKSTEP`).

### 2.1 Player-facing: combat and NPC AI

| site | times | op, ms | ticks @640 / @430 | mixing with tick countdowns | fork |
|---|---|---|---|---|---|
| `NpcBehavior.java:105` | NPC may aggro after its last combat | ≥ GT·5·tf = 3200 / 4300 | 5 / 10 | the combat timer is set at combat start/end (`S/model/entity/Mob.java:760,804`, `CombatEvent.java:324,338`), retreat (`NpcBehavior.java:339`), player run-away (`S/net/rsc/handlers/WalkRequest.java:52`); combat rounds themselves are tick countdowns (`CombatEvent.java:151-162`) | yes |
| `NpcBehavior.java:78` | retreat ends | ≥ GT·15·tf = 9600 / 12900 | 15 / 30 | also needs `finishedPath()` (ticks) | yes |
| `NpcBehavior.java:119` | forget last opponent | ≥ GT·15·tf | 15 / 30 | | yes |
| `NpcBehavior.java:139` | gnome tackle cooldown | > GT·5 = 3200 / 2150 | 6 / 6 | | yes |
| `NpcBehavior.java:140` | tackle needs no recent combat | ≥ GT·5 (**no tf**) | 5 / 5 | other AI gates use tf; this one doesn't | yes |
| `NpcBehavior.java:158-159` | roam window (lastMovement and combat) | ≥ GT·5·tf | 5 / 10 | sets **how many roam draws** happen (§1.15 #9) | yes |
| `NpcBehavior.java:211-213` | chase step allowed | target RUNNING: ≥ GT·5·tf (5 / 10), else ≥ GT·⌈640/GT⌉ = 640 / 860 | 1 / 2 | `lastMovement` is re-stamped every chase tick (`:211`) | yes |
| `NpcBehavior.java:264` | COMBAT → AGGRO/ROAM | ≥ GT·5·tf | 5 / 10 | | yes |
| `NpcBehavior.java:394` | post-login aggro grace | ≥ GT·5 against `getLastLogin()`, which is **epoch seconds** (`S/database/impl/mysql/queries/Query.java:15`, `S/service/PlayerService.java:180`) | **always true: dead** | | yes (still dead) |
| `NpcBehavior.java:396-398` | target's combat timeout | RUNNING ≥ GT·5 (**no tf**), else ≥ GT·(⌈640/GT⌉−1) | RUNNING 5 / 5; else 0 (always) / 1 | | yes |
| `NpcBehavior.java:229` | mimicry dodge | sets target combatTimer = now+GT·5 | | puts the timer in the future | yes |
| `S/model/entity/npc/Npc.java:850` | respawn grace | combatTimer = now − GT·4 | aggro after 1 / **6** ticks (the comment `:846-847` says a 1-tick pause) | respawn itself is `DelayedEvent` ⌈respawn·mult·1000/GT⌉ (`:840`) | yes |
| `S/net/rsc/handlers/NpcTalkTo.java:49` | NPC busy after combat | < GT·5 | blocked for k<5 / 5 | | yes |
| `NpcTalkTo.java:54` | steal a stuck NPC dialogue | ≥ 20000 | 32 / 47 | | yes |
| `S/event/rsc/impl/StatRestorationEvent.java:67-68`, `:100` | player HP / stat restore step | > 100·GT (50 with rapid heal/restore) = 64000 / 43000 | 101 (51) / 101 (51) | after firing it **re-stamps to now**. Tick-clock period is 101 ticks. Live it is 100 or 101 by jitter (inferred) | yes |
| `StatRestorationEvent.java:79-83` | NPC HP restore | fires when ⌊((now−last) mod 100GT)/GT⌋ == 1, a fixed wall grid from the (re)spawn stamp (`:189`) | tick k ≡ 1 mod 100 | live, **0 or 2 ticks can land in the 1-GT window** (inferred), so a heal is missed or doubled | yes |
| `S/model/entity/GroundItem.java:165` (via `isInvisibleTo` `:146`) | dropped item private to owner | ≤ 64000 → private | public from 101 / 149 | despawn is `DelayedEvent` GT·200 = 200 ticks (`S/model/world/World.java:642`), so items go public at 101/200 and 149/200 | yes |
| `S/model/entity/player/Player.java:843` | spell spacing | > `milliseconds_between_casts`, default GT·3−20 = 1900 / 1270 (`S/ServerConfiguration.java:410`) | 3 / 3 | the 20 ms margin is smaller than jitter (inferred: live can need 4) | yes |
| `Player.java:2903` | spell failure lockout | lastSpellCast = now+20000, then `:843` | 35 / 50 | | yes |
| `Player.java:2062`, `:2821-2833` | antidote 360000 / cure 180000 | < D protected | lapses at 563 / 838; 282 / 419 | | yes |
| `Player.java:2893-2896` | re-skull if not attacked in 20 min | > 1200000 | 1876 / 2791 | the skull itself is `DelayedEvent` 1200000 → 1875 / 2791 (`:740-753`). On logout the remaining time is saved as `timeTillNextRun()` = wall + ticks·GT (`S/event/rsc/GameTickEvent.java:93-95`, `Player.java:995-1000`) | yes |
| `S/model/entity/player/PlayerSettings.java:120,123` | attackedBy stamps | (feeds `:2893`) | | | yes |
| `Player.java:4553`, `S/net/rsc/handlers/AttackHandler.java:68`, `RangeEvent.java:57,70,168`, `ThrowingEvent.java:50,78,218`, `Npc.java:333` | PvP re-attack (`pvp_reattack_timer`=5), `can_range_again` | `getCurrentTick()` | 5 | tick **counter**: counts skipped ticks (§3) | n/a |

### 2.2 Player-facing: session, interface, plugins

| site | times | op, ms | @640 / @430 | fork |
|---|---|---|---|---|
| `S/GameStateUpdater.java:105-109` | autosave (changes **DB rows**) | ≥ `auto_save`: Uranium 300000, Coleslaw 240000, Cabbage 60000, Preservation 120000 | Uranium 469, Preservation 188 / Coleslaw 559, Cabbage 140 | yes |
| `GameStateUpdater.java:111-114` | custom `TimedEventTrigger` (Coleslaw/Cabbage) | ≥ `timed_event_interval` 30000 | 47 / 70 | yes |
| `GameStateUpdater.java:116-118` | client-activity logout | ≥ 30000 since the last packet | 47 / 70 | **no** (wall, by design; lab/main `:117`) |
| `GameStateUpdater.java:120-133` | idle warn / kick | ≥ `idle_timer` (Uranium 300000, Coleslaw 600000), kick at +60000 | warn 469 / 1396, kick 563 / 1535 | yes |
| `Player.java:822` | deny logout while active | < 30000 | 47 / 70 | no (wall) |
| `Player.java:832-834` | logout cooldown | (activity > 30000 ‖ combat > 10000) && `last_shot` > 10000 (**never set**: always true) && exchange > 3000 | combat 16 / 24, exchange 5 / 7 | combat yes, activity no |
| `S/model/entity/UnregisterRequest.java:54-61` | forced logout when stuck in combat | > 60000; > 600000 in a duel. Polled by `DelayedEvent(500)` = 1 / 2 ticks | 94 / 140; 938 / 1396 | yes |
| `Player.java:838` | report spacing | > 60000 | 94 / 140 | yes |
| `Player.java:1580` | no-trade-confirm window | < (5−m)·60000 | | yes |
| `Player.java:2996-3001` | trade/duel request throttle | > 1000 | 2 / 3 | yes |
| `Player.java:3653-3657` | magical pool after death | > 90000 | 141 / 210 | yes |
| `Player.java:4459`, `P/authentic/commands/RegularPlayer.java:703` | global chat cooldown | < `global_message_cooldown` (default 0) | | yes |
| `Player.java:2127`, `:2133`, `:1347` | mute expiry (epoch ms in player cache) | | | yes |
| `Player.java:2382-2397` | still-mouse flag | ≥ 30 actions and ≥ 60000 since the mouse moved: mods are messaged and the player is flagged | | yes |
| `Player.java:3173-3182` | elixir expiry (epoch s) | | | yes |
| `S/plugins/Functions.java:330-386`, `S/plugins/RuneScript.java:286-320` | multi-menu timeout | > `normalizeTicks(500)`·GT = 320000 / 320350 | 501 / 746 | yes |
| same, `:381` | menu cancelled because another player wants the NPC | ≥ 20000 | 32 / 47 | yes |
| `S/plugins/menu/Menu.java:66-67` | `Menu.showMenu` wait | ≤ 19500 keep waiting | ends at 31 / 46 | yes |
| `S/net/rsc/handlers/BankHandler.java:123` | bank preset spacing | < 2000 | 4 / 5 | yes |
| `S/net/rsc/handlers/InterfaceOptionHandler.java:311,323,332` | auction buy/create/cancel spacing | < 3000 | 5 / 7 | yes |
| `InterfaceOptionHandler.java:340-345` | auction refresh | < 5000 | 8 / 12 | yes |
| `InterfaceOptionHandler.java:978`, `:1005` | stat-change gate | < 10000 since combat | 16 / 24 | yes |
| `S/net/rsc/handlers/CommandHandler.java:13` | command spacing | < 1000 | 2 / 3 | yes |
| `S/net/rsc/handlers/SecuritySettingsHandler.java:63` | recovery screen after login | ≤ 2000 | 4 / 5 | yes |
| `S/net/rsc/handlers/PlayerTradeHandler.java:150,163` | minutes shown in the no-confirm message | | | yes |
| `S/net/rsc/handlers/ReportHandler.java:43` | chat snapshot age | > 60000 against `S/model/snapshot/Snapshot.java:10` | | no (both wall) |
| `S/event/rsc/FinitePeriodicEvent.java:15-35` → `S/Server.java:991,1022,1048` | system-update countdown seconds **in packets** | wall | | yes |
| `S/model/entity/Mob.java:680-686` | `want_custom_walking_speed` (default false; absent from all confs) between-tick movement | wall | | yes |
| `S/content/market/Market.java:103,145`, `MarketItem.java:64`, `task/BuyMarketItemTask.java:96-97`, `task/PlayerCollectItemsTask.java:49` | auction expiry and cleanup (scheduled every 50 ms, `Market.java:178`) | 60000 cleanup; expiry in seconds | | **no** |
| `P/authentic/skills/thieving/Thieving.java:134-144` → `P/authentic/npcs/ardougne/east/{Fur,Gem,Silk,Silver,Spice}Merchant.java:19-25` | stall-theft grudge | `Instant` epoch **seconds** < stolen+1200 | ≈1875 / ≈2791 (whole-second resolution) | yes |
| `P/authentic/npcs/varrock/Apothecary.java:203-220` | elixir purchase once per 24 h | < 86400000 | | yes |
| `P/authentic/quests/free/PiratesTreasure.java:132-134` | wait for Wyson to attack | > 2000 busy-wait with `delay()` | 4 / 5 | yes |
| `M/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java:167-174` | Iban chamber timeout (bounds an RNG loop) | > 120000 | 188 / 280 | yes |
| `P/custom/misc/MagicalPoolCustom.java:25-32` | wilderness pool: stand still / out of combat | < 10000 | 16 / 24 | yes |
| `P/custom/skills/harvesting/Harvesting.java:494,544` | watering/soil care expiry | now+180000 | 282 / 419 | yes |
| `P/custom/minigames/ABoneToPick.java:579-588`, `:614` | Halloween event spacing; combat gate | 285000; < 10000 | | yes |
| `P/authentic/npcs/falador/MakeOverMage.java:29` | pride cape stamp | | | yes |
| `P/authentic/commands/*` (Moderator, PlayerModerator, SuperModerator, Admins, RegularPlayer) | ban/mute durations, "last moved", time played | | | yes (except uptime `PlayerModerator.java:1345`) |

### 2.3 Calendar- and date-dependent behaviour

These need a fixed epoch: `clockOrigin` must come from config, not from boot time.

| site | reads | effect | player-facing | fork |
|---|---|---|---|---|
| `S/net/rsc/ActionSender.java:1111-1118` + `Player.java:1252-1264` | `Calendar` days since last login and since the recovery change | **welcome packet bytes**. `:1116` compares days-since with days-since-epoch (bug) | yes | yes (`now()`) |
| `S/ServerConfiguration.java:756` + `S/util/SystemUtil.java:16-18` | `LocalDate` month == June at boot | `pride_month` byte 86 in the config packet (`ActionSender.java:894`), Make-over mage (`P/authentic/npcs/falador/MakeOverMage.java:18`) | yes (if `pride_month: true`) | **no** (lab/main `SystemUtil.java:35`) |
| `P/authentic/npcs/varrock/ThessaliasClothes.java:162` | `new Date()` in a 2021 window | Uranium holiday items (dead after 2021-11-14) | yes | **no** |
| `ThessaliasClothes.java:282,294`; `P/custom/minigames/Santa.java:42` | `LocalDate` year | stores the year a holiday item was claimed | yes | **no** |
| `P/custom/minigames/micetomeetyou/EakTheMouse.java:132` | `new Date()` < 2022-01-08 | dialogue branch | yes | **no** |
| `P/authentic/commands/Event.java:856-857` | `LocalDate` Oct 31 / Nov 1 | event-chest sprite | admin | **no** |
| `S/event/custom/HourlyEvent.java:27-43`, `DailyEvent.java:27-43` | epoch hour/day alignment, polled every ⌈1000/GT⌉ ticks | hourly scenery reset (`want_reset_event`), daily shutdown (`want_auto_server_shutdown`), holiday drops, NPC loot events | yes when enabled (off in all 4 confs; admin-started events) | yes |
| `S/event/custom/WildernessCycleEvent.java:33,138` | epoch s | **never constructed** (dead) | no | yes |
| `S/util/rsc/DataConversions.java:228`, `:526` | days since, time since | `:228` gates recovery-question and contact-detail changes (`S/login/RecoveryChangeRequest.java:100`, `S/net/rsc/handlers/SecuritySettingsHandler.java:51,67,77`), so it is not only display; the reference passes it `now()`. `:526` `timeSince` has no callers | yes | **no** |
| `S/model/Skills.java:222` | xp-cap epoch s in DB | DB row | rows | yes |

### 2.4 Ms-denominated delays converted to ticks (not clock reads; listed because tick counts differ by world)

These are all `DelayedEvent`/`SingleEvent`/`MiniEvent`: ⌈ms/GT⌉ ticks at construction (`S/event/DelayedEvent.java:16`). They stretch under lag (§3).
- NPC respawn `Npc.java:840` (`respawn·npc_respawn_multiplier·1000`; Coleslaw ×0.7).
- `addnpc` lifetimes (`S/plugins/Functions.java:485-528`; quest values such as `TimeUnit.SECONDS.toMillis(500)` in Legends Quest, 1000 s in Fight Arena).
- `delayedSpawnObject`/`delayedRemoveObject` (`S/model/world/World.java:178-202`: firemaking fire length, Harvesting regrow `random(60,240)·1000` at `P/custom/skills/harvesting/Harvesting.java:303`).
- Event-chest delay `random(1000,5000)` (`P/authentic/itemactions/EventPartyChest.java:54`, `SeersPartyChest.java:52`).
- Ground-item despawn GT·200 (`World.java:642`).
- Skull 1200000 / charge 360000 (`S/net/rsc/handlers/SpellHandler.java:751`).
- The Trawler uses its own floor conversion (`FishingTrawler.java:245`, `:337`).
- `UnregisterRequest` poll 500 (`S/model/entity/UnregisterRequest.java:56`).

Plugin `delay(n)`/`pause` are tick counts. `normalizeTicks` (`S/plugins/Functions.java:127-135`) scales 640-based tick counts up by ⌈640/GT·n⌉ at 430.

### 2.5 Ops-only wall-clock reads (no game effect)

**Corrections.** Re-checked against the reference, several entries this section listed as ops-only
reach bytes or rows. The database stamps are the clearest case: rows are stamped with the wall clock
and read back against `now()`. The reference's branch `wallclock-meta` stamps each with `now()`,
which is the wall clock on a stock server.

| site (upstream `273e630b6`) | stamps | reaches |
|---|---|---|
| `S/database/impl/mysql/queries/Query.java:15` | every `Query`'s `time` | `login_date` on every login: `PlayerOnlineFlagQuery` from `World.java:678`. That is the welcome packet's days since the last login (`Player.java:1252`, `S/net/rsc/ActionSender.java:1114`) and the first-login gate `getLastLogin() == 0` (`S/net/rsc/LoginPacketHandler.java:219`, `:301`). Also every log row (chat, PM, trade, generic, event, death, staff, security, live feed, game reports) |
| `MySqlGameDatabase.java:471` (`queryCreatePlayer`) | `creation_date` (the `creationDate` argument the callers pass is ignored) | the registration throttle `queryRecentlyRegistered` (`:485`, itself a wall read), and so the register response |
| `MySqlGameDatabase.java:239` (`queryBanPlayer`) | a ban's expiry | compared at login with the clock (`S/login/LoginRequest.java:254-259`): the login response |
| `MySqlGameDatabase.java:2843` (`queryInsertFormerName`) | `former_names.time` | a row |
| `S/database/impl/mysql/queries/logging/LoginLog.java:16` | `logins.time` | a row |
| `S/database/patches/JDBCPatchApplier.java:54` | `db_patches.run_date` (`LocalDate.now()`) | a row, written at every embedded boot (the patches run against a fresh in-memory store) |
| `P/authentic/commands/PlayerModerator.java:1345` | uptime | the moderator's message |
| DB-only date columns: `S/login/CharacterCreateRequest.java:203,297`, `RecoveryAttemptRequest.java:135`, `RecoveryChangeRequest.java:131`, `S/net/rsc/handlers/SecuritySettingsHandler.java:144,162` | creation, recovery and contact-detail dates | not DB-only. The recovery date is the welcome packet's days since the recovery change (`Player.java:1261`, `ActionSender.java:1116-1117`). The recovery and contact dates gate the next change (`RecoveryChangeRequest.java:100`, `SecuritySettingsHandler.java:51,67,77`). The reference already stamps these with `now()` |
| `S/Server.java:942`, `:965-971`; `S/event/rsc/handler/GameEventHandler.java:142` via `P/authentic/commands/Development.java:209-212` | tick benchmarks, memory and thread counts | bytes, but only with `debug: true` (a late tick is messaged to dev players) or a developer's profiling command. They are host measurements with no game-time equivalent. `debug` is off in every conf, and the ITs use neither |

The reference also had its own `MySqlGameDatabase.querySetUpAutoCreatedPlayer` (auto-created test
accounts), which stamped `login_date` with the wall clock as well; it is fixed with the rest.

Still ops-only after the re-check: the benchmark logs, `WorldLoader`, `AStarPathfinder` (stamps never
read), pcap and log file names, `PcapLogger`, `DiscordService`, `PatchApplier`'s own logging, and the
executors and the online monitor below. MySQL's `ts timestamp DEFAULT current_timestamp()` in the
`droplogs` and `experience` tables (`server/database/mysql/core.sql:64`) stamps on the database side.
It is never read back, and embedded servers use SQLite, whose schemas have no clock defaults.

The original list follows:

- **Benchmarks and logging:**
  - `S/Server.java:157,162,688-690`
  - `S/io/WorldLoader.java:453,555`
  - `S/model/AStarPathfinder.java:144,149` (stamps never read)
  - `S/net/rsc/LoginPacketHandler.java:54-58` (pcap/log file names)
  - `S/net/PcapLogger.java`, `S/service/PcapLoggerService.java`
  - `S/net/DiscordService.java`
  - `S/database/**` timestamps (`queries/Query.java:15`, `MySqlGameDatabase.java`, `GameDatabase.java`, `MySqlGameLogger.java`, `queries/logging/LoginLog.java`, `GameReport.java`): **not ops-only**, see above
  - `S/database/patches/JDBCPatchApplier.java`, `PatchApplier.java`: `run_date` is a row, see above
  - DB-only date columns: `S/login/CharacterCreateRequest.java:203,297`, `RecoveryAttemptRequest.java:135`, `RecoveryChangeRequest.java:131`, `S/net/rsc/handlers/SecuritySettingsHandler.java:144,162`: **not DB-only**, see above
  - `P/authentic/commands/PlayerModerator.java:1345` (uptime): **reaches the moderator's message**, see above
- **Executors on wall timers:**
  - `S/Server.java:344`: 10 ms tick poll (§3).
  - `S/Server.java:366`: DB keepalive.
  - `S/Server.java:484`: hourly SSL refresh.
  - `S/LoginExecutor.java:84`: 50 ms login poll. Login results land asynchronously; design §2 covers this.
  - `S/content/market/Market.java:178`: 50 ms.
  - `S/net/RSCSessionIdSender.java:26`: `Thread.sleep(session_id_sender_timer=640)` in **every** conf, including the 430 ms worlds. Its bytes are player-facing.
  - `S/event/rsc/PluginTickEvent.java:46`: `Thread.sleep(1)` spin.
- **Network guards** (player-facing only as kicks/bans): `S/net/RSCPacketFilter.java:331-675`, with 1000 ms windows (packets 100/s, connections 20/s, logins 2/s), 5-min password window, ban of `network_flood_ip_ban_minutes`. Also `S/net/RSCConnectionHandler.java:131`, `Player.java:2190`. Design §2 says to measure these in ticks.
- **Online monitor:** `S/Server.java:799-861`. With `monitor_online`, it **blocks the game thread** while unreachable and unloads all players after 10000 ms.

### 2.6 Fork `now()` coverage, summary

- Converted (lab/main, 205 `now()` call lines): every player-facing timer in §2.1 and §2.2 except those listed below.
- Kept on wall clock:
  - `lastClientActivity` (lab/main `S/GameStateUpdater.java:117`, `S/model/entity/player/Player.java:257,827,838,2377`)
  - Market (all)
  - `ReportHandler`/`Snapshot`
  - the date reads in §2.3 marked "no"
  - `DataConversions.java:239,543`
  - `RSCSessionIdSender` sleep
- Converted and worth knowing: `RSCPacketFilter` rate limits now run on `now()`, so they are on the tick clock under lockstep, as design §2 asks.
- **Fork hazards:**
  - `clockOrigin` = boot time floored to the hour (lab/main `S/Server.java:139-144`). Calendar-day logic (welcome packet days, `getDaysSinceTime`) and any epoch-second value persisted in fixtures (stall grudges, elixir, mutes, `last_death`) still depend on when the run starts.
  - `scaledGameMs` (lab/main `S/ServerConfiguration.java:58`) rescales 640-era ms constants by GT/`DURATION_TICK`. That is a behaviour change, which design §3 forbids in the reference.

## 3. Tick skipping and lag

Mechanism, in `S/Server.java`:
- `:344`: `run()` is polled every 10 ms.
- `:699-701`: `timeLate = nanoTime − lastTickTimestamp`. A tick runs only if timeLate ≥ GT, and then timeLate −= GT.
- `:938-963`, after the tick: `ticksLate = ⌊timeLate_ms/GT⌋`. If ≥1, `advanceTicks(ticksLate)` (`:1167-1169`) moves `lastTickTimestamp` forward and **those ticks never run**.
- `:770`: then `advanceTicks(1)`.
- `getCurrentTick()` is derived from `lastTickTimestamp` (`:1163-1165`), so it **jumps** by ticksLate+1.
- A tick whose processing exceeds GT is logged (`:942-955`). With `debug`, dev players are messaged.

| timer class | behaviour across a skip of s ticks | examples |
|---|---|---|
| tick countdowns (`GameTickEvent.ticksBeforeRun`, plugin `delay`, `DelayedEvent`(ms→ticks)) | **pause**: they fire s·GT ms later in wall time and at the same processed-tick count | combat rounds `CombatEvent.java:151-162`; respawn `Npc.java:840`; skull/charge; item despawn `World.java:642`; plugin pauses `PluginTask.java:89-100`; Trawler counters `FishingTrawler.java:219,249` |
| `getCurrentTick()` counters | **advance by s** without processing, so they count skipped ticks like wall time | PvP re-attack `Player.java:4553`; `can_range_again` `RangeEvent.java:57-70,168`; `ranAwayTimer` `Mob.java:1138`; PID reshuffle `Server.java:717` |
| wall-clock timers (§2.1/§2.2) | **advance by s·GT** with no processed ticks, so after a skip they expire in fewer processed ticks than nominal | NPC aggro/roam/retreat gates (`NpcBehavior.java:449-451`); stat restore; ground-item visibility; logout cooldowns; cast spacing; menu timeouts |

Consequences:
1. **Wall timers drift against tick countdowns.** The fixed ratios in §2.1 (public at 101/200 of despawn; aggro 5 ticks against 4-tick combat rounds) hold only at zero lag. A skip of s moves wall-timer expiry s ticks earlier relative to every countdown. Example: a ground item goes public at processed tick 101−s.
2. **PID reshuffle can be skipped.** The test is `getCurrentTick() % 500 == 0` (`Server.java:717`) on the tick being processed. If that tick number is jumped over, no reshuffle happens until the next multiple, 1000 ticks after the last one. It also removes 1,999 draws from the PID stream.
3. **The NPC heal grid is missed.** `StatRestorationEvent.java:80` needs a processed tick inside a 1-GT window. A skip over the window loses that heal cycle (inferred).
4. **Roam draws per NPC** are set by the wall timer `NpcBehavior.java:158`. A skip shortens the processed-tick gap to the next roam coin, so lag changes the NPC-roam stream's draw sequence relative to ticks.
5. **Wall loops bounded in ms keep running while ticks are skipped.** Examples: Iban chamber `UndergroundPassObstaclesMap3.java:174`; menu 19.5 s `Menu.java:67`; 5-min multi `Functions.java:378`. They end after fewer processed ticks.
6. **Session id**: `RSCSessionIdSender.java:26` sleeps 640 ms of wall time regardless of ticks or skips. The bytes arrive on no particular tick (design §2 already).
7. **Jitter without skips.** Ticks start 0–10 ms after their anchor plus processing time (`Server.java:344,699`). A wall stamp set in a late phase (EH events, PT) and read in an early phase of a later tick (NPC AI on GT) gives elapsed < k·GT. So `>=` thresholds that are exact multiples of GT (`NpcBehavior.java:450`) usually pass one tick late live; `>` thresholds such as stat restore `:68` sit on a coin flip (inferred). A tick clock makes elapsed exactly k·GT. The reference must choose per timer which live outcome to keep (design §2, "pick the outcome live usually shows"). Measure per timer before choosing.
8. **Under the fork's lockstep**, `timeLate=0` (lab/main `S/Server.java:807-809`), so it never skips. Lockstep therefore cannot reproduce live behaviour under lag; record lag-sensitive cases separately.

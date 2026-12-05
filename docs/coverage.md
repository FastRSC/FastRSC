# Coverage of the reference by the corpus

fastrsc is checked only by replaying recordings, so reference code that no recording runs is
unverified in fastrsc. This measures how much of the reference (`ce5a5ce4c`) the exit corpus runs,
what the rest is, and the cheapest ways to reach it. The per-file numbers are in `coverage.csv`
beside this file.

## Summary

- **The exit corpus** (`ce5a5ce4c-78edf7901-exit.zst`: 226 files, 459,882 ticks, the fast suite and
  the four sweep classes on both worlds) runs:
  - **core** (`server/src`): **46.4% of lines, 33.0% of branches**;
  - **content** (`server/plugins`): **21.8% of lines, 17.2% of branches**;
  - all: 32.9% of 125,676 lines.
- **Of the 456 content files with trigger handlers, 281 never ran one.** 263 of their 867 `on*`
  handlers ran.
- **The biggest gaps:**
  - quests: 48% of the uncovered content lines, at 16.6% coverage;
  - NPC dialogue and shops, 14%;
  - staff and player commands, 12%;
  - minigames and events, 10%;
  - in core, the 12 legacy client protocols: 6,705 lines at 0%, 22% of the uncovered core lines.
    Every recording speaks the custom protocol.
- **A sample of ten non-fast classes** (seven quests, the Mage Arena, a Coleslaw event, crafting)
  was recorded on the reference: 115 leases, 72,990 ticks, 7.5 minutes of wall time. It replays
  115/115 CLEAN.
  - It raises content to 26.4% (+3,170 lines) and core to 46.7% (+202).
  - A quest IT class takes its quest's main plugin file from 10–20% to 36–63%.
- **The rest of the IT suite:** 300 classes and 1,015 test runs that are neither in the fast suite
  nor among the sweeps, about 0.35–0.5 M ticks.
  - Recording it costs about 1–3 hours of wall time in batches, a 4 GB test heap (6.5 GB with the
    Gradle daemon), and about 0.5 GB compressed.
  - It would take content to roughly 35–42%. **Recommended.**
- **The whole suite, recorded** on reference `7ef722825` (`7ef722825-8c2855b8b-full.zst`: 1,078 files,
  820,387 ticks, 927 MB). With the exit corpus it runs **44.1% of content lines** (quests 50.3%) and
  48.7% of core lines. 1,076 files replay CLEAN; one diverges from reference nondeterminism (a stack
  overflow in Legends' Ungadulu dialogue), one from a replay gap at a client close. See "The whole
  suite, recorded".
- **For the rest, the cheapest route is a scripted explorer** that drives every trigger from
  `::testreset` fixtures on all six confs. New ITs only for multi-step flows (duels, clans and
  parties, the Fishing Trawler, Gnome Restaurant). Not recordings of real play, for now. See
  "Reaching the rest".
- **The explorer is built and recorded** on Uranium and Coleslaw (bot `11c1ad703`, corpus
  `b62470c93-b5794460b-explorer.zst/`: every chunk of both worlds' plans, 178 files, 48,141 cases,
  761,952 ticks, 646 MB). Every file replays CLEAN against `b62470c93.jar`, SAVED compared. With the
  earlier corpora it takes **content to 71.5% of lines** (from 44.1%; 60.3% with its first 40 chunks)
  and core to 51.0% (from 48.3%). fastrsc replays 143 of the 178 clean (`content-port.md` §7.5). See
  "The explorer".
- **Round three** (bot `7c00a2508`, corpus `b62470c93-7c00a2508-explorer3.zst/`: 287 files, 958,553 ticks,
  838 MB) runs the explorer's whole plan on Preservation and Cabbage, the user's live rulesets, part of it on
  OpenPK, two new sections (`kill`, `stats`) on all five confs, and 15 multi-client flows on each (trades, duels,
  friends and chat, clans, parties, PvP, the cannon, a depleting spot, the auction house, the hourly events,
  OpenPK's points, commands naming another player). Every file replays CLEAN twice on the reference. It takes
  **core to 55.8% of lines** (from 51.0%) and content to 72.9% (from 71.5%); fastrsc replays 242 of the 287 clean
  (`content-port.md` §7.5, "Round three"). See "Round three".
- **Round four** (bot `6886bd7ff`, corpus `b62470c93-6886bd7ff-explorer4/`: 48 files, 47,666 ticks) ranks what is
  left by who can reach it (a player on a live conf: 8,271 core lines; staff only: 736; nobody on a live conf:
  16,115) and records 12 flows of one player's reach on Uranium, Preservation, Coleslaw and Cabbage: every spell on
  every target, shops, the bank and its PIN, ironmen, deaths, the skull across a logout, prayers and ranged combat,
  the game settings, the desert, staff commands on an ordinary player. Every file replays CLEAN twice on the
  reference. It takes **core to 58.7% of lines** (from 55.8%) and 47.0% of branches (from 42.8%); content to 73.1%.
  The player-reachable remainder is 6,719 lines. fastrsc replays 34 of the 48 clean (`content-port.md` §7.5, "Round four"). See "Round four".
- **Round five** (bot `29618c24e`, corpus `b62470c93-29618c24e-explorer5/`: 126 files, 863,666 ticks) ranks the
  content left by who can reach it (a player on a live conf: 14,171 lines; Coleslaw's seasonal events: 1,173; staff
  only: 2,656; nobody on a live conf: 559) and records four flows on the four live confs (the 16 unrun methods, the
  gnome jobs and cocktails, the Mage Arena, Coleslaw's custom content) and five plan sections: on Preservation and
  Cabbage quest stages with every slice of their items, menus walked to 16 and 40 runs, NPCs with items and item
  commands by index, on Uranium and Coleslaw doors from their far side. Every file replays CLEAN twice on the
  reference. It takes **content to 77.3% of lines** (from 73.1%) and 62.9% of branches (from 58.8%); core to
  59.7%. The player-reachable remainder is 11,344 lines. fastrsc replays 118 of the 126 clean (`content-port.md`
  §7.5, "Round five"). See "Round five".

- **Round five, clients** (fastrsc branch `explorer235`, corpora `b62470c93-0cec610-explorer-rev235` and `-435879b-explorer-rev203`)
  translates the explorer's 213 Uranium and Preservation files into 235 and 203 sessions and has the reference record
  them: 426 files, each CLEAN on the reference twice. fastrsc replays the 235 files 213/213 and the 203 files 211/213
  (one cause). They take the reference's `Payload235Parser` from 56.0% to 71.6% of lines, `Payload203Parser` from 60.8%
  to 73.0%, both generators to 93%; fastrsc's `protocol.rev235` from 73.2% to 84.6% and `protocol.rev203` from 85.3% to
  93.0%. Counting the translated corpora, which this summary's other figures leave out, the reference's core is 69.5%
  of lines before the round and 70.1% after. See "Round five (clients)".
- **Round six** (bot `3b0acdf92`, corpus `b62470c93-3b0acdf92-explorer6/`: 77 files, 368,635 ticks) aims the
  explorer at the conditions the player-reachable content lines sit under (quest stages, cache keys, items held and
  worn, skill levels, tiles, ids: 49 chunks on Preservation and Cabbage), turns Coleslaw's seasonal events on under
  a conf overlay, and records six flows on the four live confs (the Combat Odyssey in order, kicks, bans and
  trades and duels left by a logout, the Fishing Trawler and gnome ball with two players, the login protocol's
  registration and recovery requests, the clan, party and auction house refusals). Every file replays CLEAN twice
  on the reference. It takes **content to 81.4% of lines** (from 77.3%) and 65.7% of branches; core to 60.1%. The
  player-reachable content left is 8,794 lines (from 11,377 ranked again). fastrsc replays 73 of the 77 clean, the
  other four by design (`content-port.md` §7.5, "Round six"). See "Round six".
- **Round seven** (bot `bb2851eef`, corpus `b62470c93-bb2851eef-explorer7/`: 118 files, 1,115,730 ticks) has the
  explorer answer menus several deep, stand inside the tile bounds and places the conditions read, and fire each
  row by the handler of its id's kind, on Preservation and Cabbage; plays Coleslaw's seasonal events again with
  their stage helpers read; and brings Fishing Trawler trips home on the four live confs. Every file replays CLEAN
  on the reference under JaCoCo and plain (one known flake, a reference race). It takes **content to 83.4% of
  lines** (from 81.4%) and 67.5% of branches; core to 60.2%. The player-reachable content left is 7,669 lines.
  fastrsc's `main` replays 109 of the 118 clean, the other nine by design (`content-port.md` §7.5, "Round seven").
  See "Round seven".
- **Round eight** (bot `5e5c7a8b1`, corpora `11159a03b-5e5c7a8b1-explorer8/` and `c00cb1d4e-5e5c7a8b1-season8/`: 54
  files, 257,010 ticks) has the explorer fire the fights a quest takes over (a retreat, a ranged attack, a spell),
  unequips, the target's own id test, the items a use's body picks by id and the place helpers, on Preservation and
  Cabbage, and plays Coleslaw's seasonal events on a reference with U155's fix. Every file replays CLEAN on its
  reference under JaCoCo and plain. It takes **content to 84.5% of lines** (from 83.4%) and 68.5% of branches; core
  to 60.3%. The player-reachable content left is 6,963 lines. fastrsc's `main` replays 49 of the 54 clean, the other
  five by design (`content-port.md` §7.5, "Round eight"). See "Round eight".
- **Round nine** (bot `7acaa9b0d`, corpus `e02c2be99-7acaa9b0d-explorer9/`: 53 files, 316,038 ticks, all on `upfixes`
  `e02c2be99`, which carries U155's fix) has the explorer reach:
  - early returns whose bodies hold blocks (Ana's talk with the robes worn);
  - the heroes' kills at Legends Quest's stage 8;
  - uses on boundaries and beside an item the predicate names (the flame and ancient walls, the dig site's trowel);
  - a start inside a row's bounds (the robes taken off in the cave);
  - the gems a plugin puts down;
  - Death's door by its predicate's tile.

  It also records OpenPK's `loc` to `cachestage` sections. Every file replays CLEAN on its reference under JaCoCo
  and plain. It takes **content to 85.2% of lines** (from 84.5%) and 69.2% of branches; core stays at 60.3%. The
  player-reachable content left is 6,528 lines (6,940 by this round's classifier before it). fastrsc's `main`
  replays 48 of the 53 clean, the other five by design (`content-port.md` §7.5, "Round nine"). See "Round nine".
- **Round ten** (bot `60634cda0`, corpus `e02c2be99-60634cda0-explorer10/`: 29 files, 446,103 ticks, on `e02c2be99`)
  aims the explorer at Legends Quest, Tourist Trap and the Dig Site:
  - the cave's scenery by its arrays and sums, each fired by its predicate's command (the bed searched, the boulders
    smashed);
  - Gujuo at the stages his options are reached from, 35 of his lines found dead (options no call enters);
  - the slaves and the gate mercenary met inside Tourist Trap's cave, the mercenaries' random search repeated;
  - an NPC wanted near the player (the holy water thrown at Ungadulu);
  - the students given their own rocks, and the scenery a plugin makes by changeloc put down by the case.

  Every file replays CLEAN on its reference under JaCoCo and plain. It takes **content to 85.5% of lines** (from
  85.2%) and 69.5% of branches; core stays at 60.3%. The player-reachable content left is 6,300 lines (6,493 by this
  round's classifier before it). fastrsc's `main` replays 26 of the 29 clean, the other three by design (U38,
  `content-port.md` §7.5, "Round ten"). 2001scape stops at the analysis: the IT harness, the reference (U87) and
  fastrsc each want work first. See "Round ten" and "2001scape".

## How it was measured

- **Replay under JaCoCo.** `rrec verify --jobs 1` replayed every exit-corpus file into
  `fastrsc-corpus/jars/ce5a5ce4c.jar`, with JaCoCo 0.8.16's agent on the verify JVM
  (`includes=com.openrsc.*`).
  - The agent instruments each class as the harness's loader defines it, and the plugin classes as
    the reference's `PluginJarLoader` defines them from the data root's `plugins.jar`.
  - All 226 files replayed CLEAN, in 1 h 46 min under the agent.
- **Report.** `jacococli report` over the `.exec`, once per scope:
  - core: the jar's `com/openrsc/**` classes, with `server/src` at `ce5a5ce4c`;
  - content: `plugins.jar`'s classes, with `server/plugins` at `ce5a5ce4c`.

  No class id mismatched, so the numbers count the bytes that ran.
- **A replay runs what the recording ran.** It feeds the recorded inbound bytes on the recorded
  ticks into a fresh boot, and every file came back CLEAN. The exceptions are not game code:
  - the recorder itself is off in a replay, so `record.Recorder` shows 2.5%;
  - `ce5a5ce4c.jar` predates `saved()`, so the end-of-lease save and load of every character did not
    run (logout saves did).
- **"No handler ran"** counts content files that declare `on*` trigger handlers none of which ran.
  - Every plugin is constructed at boot, so its constructor always counts as covered.
  - Every plugin's `block*` predicates are asked on each dispatch of their trigger kind.
  - Neither says that the plugin did anything.

## Coverage

### Exit corpus

| Scope | Lines | Line coverage | Branches | Branch coverage | Methods covered | Files where nothing ran but construction and `block*` |
|---|---:|---:|---:|---:|---:|---:|
| core (`server/src`) | 56,658 | 46.4% (26,277) | 26,825 | 33.0% (8,841) | 55.3% | 258 of 662 |
| content (`server/plugins`) | 69,018 | 21.8% (15,021) | 44,305 | 17.2% (7,613) | 51.5% | 187 of 473 |
| all | 125,676 | 32.9% (41,298) | 71,130 | 23.1% (16,454) | 53.8% | 445 of 1135 |

- Content: 456 files declare `on*` trigger handlers (867 handlers). In 281 of those files no handler
  ever ran, and 263 of the 867 handlers ran (30.3%).

### Exit corpus plus the sample

| Scope | Lines | Line coverage | Branches | Branch coverage | Methods covered | Files where nothing ran but construction and `block*` |
|---|---:|---:|---:|---:|---:|---:|
| core (`server/src`) | 56,658 | 46.7% (26,479) | 26,825 | 33.5% (8,987) | 55.8% | 252 of 662 |
| content (`server/plugins`) | 69,018 | 26.4% (18,191) | 44,305 | 20.2% (8,959) | 53.9% | 175 of 473 |
| all | 125,676 | 35.5% (44,670) | 71,130 | 25.2% (17,946) | 55.0% | 427 of 1135 |

- Content: in 256 of the 456 files no handler ever ran, and 308 of the 867 handlers ran (35.5%).

## What the uncovered code is

### Content

| Category | Files | Lines | Uncovered | Share of uncovered content | Line cov. | + sample | Files where no handler ran |
|---|---:|---:|---:|---:|---:|---:|---:|
| quests (authentic and custom) | 112 | 31,217 | 26,038 | 48.2% | 16.6% | 23.2% | 41 |
| NPC dialogue and shops (`npcs`) | 191 | 10,151 | 7,610 | 14.1% | 25.0% | 28.9% | 147 |
| staff and player commands (`commands`) | 8 | 7,323 | 6,473 | 12.0% | 11.6% | 11.6% | 0 |
| minigames and events (`minigames`) | 41 | 6,090 | 5,238 | 9.7% | 14.0% | 20.0% | 30 |
| skills | 28 | 6,672 | 4,071 | 7.5% | 39.0% | 43.2% | 8 |
| misc and defaults (doors, ladders, banks) | 54 | 4,573 | 2,449 | 4.5% | 46.4% | 46.8% | 26 |
| item actions (`itemactions`) | 24 | 2,508 | 2,032 | 3.8% | 19.0% | 20.9% | 21 |
| shared | 14 | 470 | 73 | 0.1% | 84.5% | 84.5% | 7 |
| retro tasks | 1 | 14 | 13 | 0.0% | 7.1% | 7.1% | 1 |

- **Content is trigger-shaped.** The plugins implement 775 triggers: TalkNpc 201, OpLoc 113,
  UseLoc 66, OpInv 55, UseNpc 45, UseInv 41, OpBound 39, KillNpc 36, TakeObj 29, and the rest.
  - Their 863 `block*` predicates name about 1,900 (plugin, id) pairs. That is a lower bound: some
    predicates test id arrays declared elsewhere.
- **The branches are on player state,** almost all of which `::testreset` can set in one tick
  (`TestSetup.java`: quest stages, `done`, cache keys, inventory, worn items, bank, levels, xp,
  fatigue, spawned NPCs, scenery). The plugins hold:
  - 1,059 quest-stage reads, 1,684 cache reads, 1,421 item checks, 259 skill-level checks;
  - 1,579 menus with about 4,100 options, and 13,777 dialogue and message calls;
  - only 256 random draws.
- **The commands** (`Admins`, `Moderator`, `Event`, `RegularPlayer`, `PlayerModerator`,
  `SuperModerator`, `Development`) are 7,323 lines at 11.6%. Each is a `::name args` string sent at a
  rank, the easiest input there is.
- **Code behind flags that are off on both recorded worlds.** 24 flags that plugins read are off on
  Uranium and Coleslaw but on in another stock conf, at 131 read sites (the embedded server's forced
  `want_feature_websockets: false` left out).
  - By conf: 2001scape 87 reads (`INFLUENCE_INSTEAD_QP`, `GATHER_TOOL_ON_SCENERY`, `OLD_SKILL_DEFS`,
    `WAIT_TO_REBOOST`, `OLD_QUEST_MECHANICS`, `COIN_BANK`, `SHARED_GATHERING_RESOURCES`, ...), OpenPK
    33 (`WANT_OPENPK_POINTS`, `WANT_GLOBAL_CHAT`), Preservation 15 (the global-chat level and
    cooldown), Cabbage 3.
  - fastrsc must match all six confs, but the bot knows only Uranium and Coleslaw (`TestWorld`), so
    no IT can reach this code.

### Core

| What it is | Files | Lines | Uncovered | Share of uncovered core | Line cov. |
|---|---:|---:|---:|---:|---:|
| the 12 legacy client protocols (`Payload{38,69,115,140,177,196,198,199,201,202,203,235}` parsers and generators) | 24 | 6,705 | 6,705 | 22.1% | 0.0% |
| the custom client's codec (`PayloadCustom*`) | 2 | 1,312 | 448 | 1.5% | 65.9% |
| ops outside the game: Discord, avatars, pcap, websocket and HTTP handlers, the MySQL connection, BZLib, debug | 12 | 2,674 | 2,669 | 8.8% | 0.2% |
| the game database (MySQL code SQLite shares) | 72 | 3,840 | 1,974 | 6.5% | 48.6% |
| the recorder and digest (the harness) | 7 | 1,717 | 1,167 | 3.8% | 32.0% |
| social: clans, parties, friends, PMs, global chat | 15 | 1,253 | 1,091 | 3.6% | 12.9% |
| the content API (`RuneScript`, `Functions`) | 2 | 1,567 | 1,062 | 3.5% | 32.2% |
| spells (`SpellHandler`) | 1 | 1,193 | 891 | 2.9% | 25.3% |
| interface options, settings, reports | 4 | 928 | 826 | 2.7% | 11.0% |
| accounts: password, recovery, bank PIN, security settings, ISAAC, character creation | 11 | 821 | 744 | 2.4% | 9.4% |
| the Fishing Trawler and achievement engines | 5 | 506 | 490 | 1.6% | 3.2% |
| duels (`PlayerDuelHandler`, `Duel`) | 2 | 395 | 366 | 1.2% | 7.3% |
| timed world events (hourly, daily, wilderness cycle, NPC loot) | 10 | 379 | 299 | 1.0% | 21.1% |
| the rest of the engine | 495 | 33,368 | 11,649 | 38.3% | 65.1% |

- **The engine proper is 65% covered.** The core total is held down by protocol code that no
  recording speaks, and by ops code that is not part of the contract.
- **The legacy protocols** are the largest single gap, and no IT can close it: the bot speaks only
  the custom protocol. Whether fastrsc has to speak them, byte for byte, is a scope decision for the
  lead. If it does, each needs sessions in its own protocol (see below).
- **What players can do that no recording does:**
  - duel (0.3% of `PlayerDuelHandler`);
  - send a PM or global chat (`PrivateMessage`, `GlobalMessage`: 0%);
  - use friends (2%), clans (0–17%) or parties (0–29%);
  - change a password, recover an account or set a bank PIN (0%);
  - most interface options (7%);
  - three quarters of the spell handler.
- **Time-based world events** (hourly, daily, the wilderness cycle) need a lease that crosses an hour
  or a day of game time, or a `clock_origin` just before one.

## The full IT suite

Bot `8c2855b8b`, worktree `fastrsc-reference-it`, from a static count of the test sources. A test
run is one method on one world; parameterized methods count once.

| | Classes | Test runs |
|---|---:|---:|
| concrete `*IT` classes | 403 | |
| `FastIntegrationTests` (in the exit corpus) | 84 | 241 |
| outside it | 319 | |
| · `@Disabled` as a class | 8 | |
| · opt-in by system property (`BlackDragonVariantsIT`, `ShantayPlutoniumIT`) | 2 | |
| · every test `@Disabled` | 5 | |
| · the four sweep classes (in the exit corpus) | 4 | |
| **the rest, which run** | **300** | **1,015** |

- **Recordable:** all but `SessionProxyRestartIT` (`@WallClock`) take their leases through
  `ServerHarness`, so they record.
  - 37 more methods are `@Disabled` inside classes that run.
  - Classes run 10 at a time (`openrsc.java.gradle.kts`: classes concurrent, parallelism 10); methods
    run one after another within a class.
- **The annotations give only an upper bound.**
  - The default is 600 s per test (`junit-platform.properties`), and 73 methods set their own
    `@Timeout`, from 10 minutes to 6 hours. Their sum is 206 hours.
  - Five from-scratch quest runs carry 2–6 hour timeouts: `LegendsQuestV2IT` 360 min, `DigsiteV2IT`
    180, `TouristTrapV2IT` and `WatchtowerV2IT` 120, `DigsiteV2SwarmIT` 90. A stuck one sets the
    wall time.
- **Timing data:** `target/it-timings.csv` (test, wall ms, ticks, CPU ms per lease) in the bot's
  worktrees, appended across runs. Taking each method's last row:
  - 217 of the 300 classes have one: 529 methods, 196,295 ticks, a median of 130 ticks and a mean of
    371 per method;
  - most come from a run of 2026-09-21 on the lab fork;
  - the other 83 classes (425 test runs, mostly the V2 quest ITs) have none.

  The same rule gives the fast suite 42,973 ticks, against 42,040 in the exit corpus.

### The sample

Ten non-fast classes whose content the exit corpus barely touches. Recorded on a copy of
`ce5a5ce4c.jar`, with `-Dopenrsc.test.failFast=false`, into
`fastrsc-corpus/ce5a5ce4c-8c2855b8b-coverage/`. Verified 115/115 CLEAN under JaCoCo, then
recompressed in place.

| Class | Content | Leases | Worlds | Ticks | Raw MB | Stored MB | Failed | Class time (s) |
|---|---|---:|---|---:|---:|---:|---:|---:|
| TreeGnomeVillageIT | quest | 12 | uranium 11, coleslaw 1 | 22,959 | 50.8 | 28.4 | 3 | 431 |
| ShiloVillageIT | quest | 13 | uranium 13 | 11,976 | 26.0 | 13.4 | 0 | 256 |
| MiceToMeetYouV2IT | custom event (Coleslaw) | 17 | coleslaw 17 | 7,948 | 9.2 | 2.9 | 0 | 178 |
| BiohazardIT | quest | 13 | uranium 13 | 7,799 | 16.4 | 8.4 | 0 | 194 |
| FamilyCrestIT | quest | 13 | uranium 11, coleslaw 2 | 7,737 | 14.9 | 7.1 | 1 | 191 |
| GrandTreeIT | quest | 18 | uranium 18 | 4,325 | 8.2 | 4.2 | 0 | 131 |
| DwarfCannonIT | quest, cannon | 8 | uranium 8 | 4,289 | 8.7 | 4.5 | 0 | 129 |
| MerlinsCrystalIT | quest | 9 | uranium 9 | 3,405 | 7.0 | 3.5 | 0 | 108 |
| MageArenaIT | minigame | 5 | uranium 5 | 2,070 | 4.3 | 2.2 | 0 | 75 |
| DiamondAmuletChainIT | crafting, smithing, gems | 7 | uranium 7 | 482 | 1.1 | 0.5 | 0 | 32 |
| total | | 115 | | 72,990 | 146.7 | 75.2 | 4 | 1,725 |

- **The run:** 125 JUnit tests, of which 4 failed (three in TreeGnomeVillageIT, one in FamilyCrestIT
  on Coleslaw) and 10 were `@Disabled`.
  - 7 min 30 s for the whole Gradle run; classes ran about four at a time.
  - The test JVM peaked at 5.1 GB RSS with the default 4 GB heap.
  - The index shows no async, unscoped, client-paced or truncated lease. A failing test still records
    what the server did, and its file replays like any other.
- **Its cost:** 22.9 ms of lease time per tick; 2.0 KB a tick raw, 1.0 KB compressed. Replay under
  JaCoCo at `--jobs 2`: 14 minutes.
- **The prior runs under-predicted it:** they gave 55k ticks for these classes, against 73k, because
  failing tests run on to their budgets.
- **The gain:**

  | | Core lines | Core branches | Content lines | Content branches | Content files where no handler ran |
  |---|---:|---:|---:|---:|---:|
  | exit corpus | 46.4% | 33.0% | 21.8% | 17.2% | 281 |
  | + sample | 46.7% | 33.5% | 26.4% | 20.2% | 256 |
  | the sample alone | 41.2% | 26.4% | 15.4% | 10.3% | 381 |

  - 3,170 content lines in 57 files. Each class's own quest file went from 10–20% to 36–63%:
    GrandTree 20→58%, DwarfCannon 10→63%, BioHazard 14→53%, MerlinsCrystal 10→52%,
    TreeGnomeVillage 13→44%, FamilyCrest 10→37%. The Shilo Village files went 1–43% → 18–75%.
  - Along the way: Betty's shop (6→72%), Witches' Potion (4→50%), Firemaking (4→45%), Crafting
    (16→29%).
  - Core gained 202 lines, the most in `RuneScript` (50), `ItemUseOnGroundItem` (28),
    `SpellHandler` (23) and `Functions` (15).

### The whole suite: estimate

- **Ticks.** The 217 timed classes, scaled to their test count, give about 220k; the 83 untimed
  classes add 425 runs at 130–371 ticks. That is 275k–375k ticks. Scaled by the sample's 1.33 for
  failures, **about 0.35–0.5 M ticks**, as much again as the exit corpus.
- **Wall time.** At the sample's 23.6 ms of class time per tick, that is 2.3–3.3 hours of class
  time. Four classes at a time makes 35–50 minutes if nothing hangs.
  - The from-scratch runs with 2–6 hour timeouts set the critical path when they get stuck. Budget
    **1–3 hours**.
  - Run it in 3–4 batches of `-Dit.test` classes, the long from-scratch runs in the last, so the
    shared build lock is released between them.
- **Memory.** The test JVM's default 4 GB heap (5.1 GB RSS), plus a Gradle daemon of about 1.3 GB:
  about 6.5 GB of the 10 GiB cgroup, so it runs alone. `-Dopenrsc.it.heap=3g
  -Dopenrsc.it.parallelism=6` would trim it.
- **Disk.** 0.7–1.0 GB raw, **0.35–0.5 GB after `rrec recompress`**.
- **Replay cost.** It roughly doubles every full corpus pass (the exit corpus takes 1 h 46 min at
  `--jobs 1` under JaCoCo): another 1.5–2 hours at `--jobs 1`, 1–1.5 hours at `--jobs 2`.
- **Expected gain.** 46 quests outside the sample have an IT class (their files: 27,370 lines, 19.5%
  covered). At the sample's 40–60% per quest that is +6.1k to +11.1k lines, which takes content to
  **about 35–42%**, more with the non-quest classes. Core moves little: no IT duels, sends a PM,
  uses a clan, or speaks a legacy protocol.
- **Recommendation: record it.** It is a few hours of machine time and half a gigabyte. It is the
  only way to check fastrsc on the quest scripts the bot already has, and its failures need no
  fixing to be useful. Re-record it with the next reference re-record (the sleep-word order fix in `plan.md`).

### The whole suite, recorded

Reference `7ef722825` (`fastrsc-corpus/jars/7ef722825.jar`, sha256 `b55eedab…c517582a`), bot
`8c2855b8b`, with `-Dopenrsc.test.failFast=false -Dopenrsc.it.heap=3g`, in four batches of
`-Dit.test` classes, the five long from-scratch quests last. Corpus
`fastrsc-corpus/7ef722825-8c2855b8b-full.zst/`, one run directory per batch, recompressed; the raw
copies are deleted. It supersedes the ten-class sample.

| World | Files | Ticks | Raw MB | Stored MB |
|---|---:|---:|---:|---:|
| uranium | 876 | 644,545 | 1,688.6 | 841.8 |
| coleslaw | 202 | 175,842 | 257.4 | 85.4 |
| total | 1,078 | 820,387 | 1,946.0 | 927.2 |

| Batch (run directory) | Classes | Leases | Ticks | Raw MB | Stored MB | Gradle wall time |
|---|---:|---:|---:|---:|---:|---:|
| 1 `20261114-111718-549899` | 99 | 287 | 188,586 | 400.8 | 174.4 | 12 min |
| 2 `20261114-114632-563476` | 99 | 323 | 156,802 | 370.2 | 166.1 | 12 min |
| 3 `20261114-122556-585172` | 99 | 402 | 238,809 | 556.1 | 238.5 | 20 min |
| 4 `20261114-124713-608082`, the long quests | 5 | 66 | 236,190 | 618.9 | 348.2 | 51 min |

- **The run:** 300 classes ran a test, as counted above. 1,080 test runs: 1,003 passed and 77 failed;
  22 more are `@Disabled`. 248 classes passed every test. Every failure is bot-side: no route, a
  stalled or timed-out script, a swarm expectation, seed luck, or an expectation another world meets
  (`ShopStockParityIT` wants the skillcape shops, which Uranium's conf leaves off).
  - One lease per test run, but for `SessionProxyRestartIT` (`@WallClock`, skipped) and
    `DruidicGuardedDoorIT` (an offline pathfinder test, no server).
  - The test JVM peaked at 4.1–4.6 GB RSS.
  - The estimate's 0.35–0.5 M ticks was low by half: failing tests run on to their budgets, and the
    swarm and long quest classes run long.
- **The index:** nothing unscoped, client-paced, wall-clock or truncated; confs in every META. One
  ASYNC record: `LumbridgeCarolV2SwarmIT#five_board_seats_complete_and_bank_their_sweaters[coleslaw].204`,
  `save-in-tick`. JUnit's 600 s timeout fired; the bots' close threads then stepped the world each on
  its own (one `tickOnce` is recorded in-tick), and `recordTo(null)` ran during the last one's tick.
  The race is in the bot's teardown. The file replays CLEAN, SAVED compared.
- **Verify:** `rrec verify --jobs 1` on the compressed copies (batch 1 on the raw ones too): **1,076 of
  1,078 CLEAN**, SAVED compared, confs covered. Two diverge:
  - `LegendsQuestV2IT#completes_from_scratch[uranium].16`, **reference nondeterminism.** The bot loops
    through Ungadulu's menus in one conversation from tick 5,429 to past 99,946. Each answer recurses:
    `ungaduluTalkToDialogue` calls itself at `LegendsQuestUngadulu.java:504`, `:551` and `:606`, so
    the plugin thread's stack runs out after about 4,000 menus.
    - Where it runs out depends on frame sizes (JIT tier, instrumentation), not on the inputs.
    - log4j swallows an overflow inside a log call (`AbstractLogger.handleLogMessageException`), so
      the task dies at the first overflow outside one.
    - The recording's task was alive at tick 99,946. A plain replay's died between 99,911 and 99,946;
      one under JaCoCo, between 75,934 and 75,956. RNG and digests agree up to there; the divergence
      is the next menu, missing (`players.interaction`).
    - fastrsc cannot reproduce an overflow point either, so the file is outside the contract.
  - `GrandTreeDeliberateStrandIT#logout_and_socket_drop_during_the_cutscene[uranium].156`, **a replay
    gap at a client close.** While the stranded player is still in the world, the bot retries its
    login. Twice (conns 4 and 8) it read the `04` rejection and closed during the pre-tick pass,
    after the answer and before TICK_START.
    - The driver closes a client before the tick (`ReplayDriver.betweenTicks`), once it has read the
      bytes the recording saw before the close. Those bytes come only from the next tick's pass
      (record/replay §10.7), so the wait runs out, the close comes first, and the pass drops the
      login.
    - Only the two `04` bytes are missing; digests and RNG agree. Harness `6ae8886` gives the same.
- **Cost:** 95 minutes of Gradle wall time. Verify runs at about 14 ms a tick (21 ms under JaCoCo):
  3.2 hours for the corpus at `--jobs 1`, 4.7 under JaCoCo.

**Coverage.** JaCoCo on the compressed copies' verify, as in "How it was measured", against
`7ef722825`'s classes. `plugins.jar` is byte-identical to `ce5a5ce4c`'s, so content merges with the
exit corpus exactly. In core, 20 class files differ between the jars or are new (`Server`,
`EmbeddedServer`, the recorder, `SavedCharacters`); only the suite's data counts for those. The two
diverged files count up to their divergence. `coverage.csv` has the merged counts in its `full_*`
columns.

| | Core lines | Core branches | Content lines | Content branches | Content handlers that ran | Content files where no handler ran |
|---|---:|---:|---:|---:|---:|---:|
| exit corpus | 46.4% | 33.0% | 21.8% | 17.2% | 263 of 867 | 281 of 456 |
| the suite alone | 46.2% | 33.2% | 40.7% | 30.7% | 518 of 867 | 150 of 456 |
| exit corpus + the suite | 48.7% (27,620 of 56,699) | 36.0% | **44.1%** (30,458 of 69,018) | 34.0% | 543 of 867 | 132 of 456 |

| Content category | Lines | Exit corpus | + the suite |
|---|---:|---:|---:|
| quests | 31,217 | 16.6% | 50.3% |
| NPC dialogue and shops | 10,151 | 25.0% | 42.4% |
| commands | 7,323 | 11.6% | 12.3% |
| skills | 6,672 | 39.0% | 58.4% |
| minigames and events | 6,090 | 14.0% | 33.9% |
| misc and defaults | 4,573 | 46.4% | 53.7% |
| item actions | 2,508 | 19.0% | 29.0% |

- The estimate was 35–42%. The non-quest classes added more than it assumed.

## The explorer

### The explorer as built

`CoverageExplorerIT` (Uranium) and `ColeslawCoverageExplorerIT` in the bot's integration tests,
worktree `fastrsc-reference-it`. Three classes beside them:

- **`ExplorerSources`** reads the content plugins' sources as text (the submodule's `server/plugins`,
  in path order), against the id constants in `server/src/.../constants` (`ItemId`, `NpcId`,
  `SceneryId`, `BoundaryId`, `Quests`). For each trigger a plugin implements it takes the `block*`
  predicate's body, with the fields and same-file helpers it reads, three calls deep, and collects:
  - the ids it tests, split into items and NPCs/scenery/boundaries by the accessor they are compared
    with (`getCatalogId()` or `getID()`), or by their constant's type;
  - pairs for the use triggers: two ids from two mentions in one clause (`compareItemsIds(a, b)`, an
    item against a list, a list against a list), capped at 48 per clause;
  - per quest it reads, the stages compared against on a line that reads that quest's stage (or a
    variable holding it), plus the labels of a switch on it, plus -1 and 0;
  - the items, cache keys (and how they are read: flag, int, long) and tiles (`getX() == x &&
    getY() == y`, `Point.location(x, y)`) the file names;
  - for command plugins, each `::name`, the lowest rank the plugin's `blockCommand` admits, and the
    usage lines its handler prints (`command.toUpperCase() + " [player] [x] [y]"`), from the block
    the name's test guards and the same-file methods it calls, two deep;
  - per cache key read as an int, the values it is compared with (directly, through a variable
    holding it, a switch's labels) and the literals stored in it.

  It is a heuristic over-approximation: an id no predicate accepts costs a case, nothing else.
- **`ExplorerPlan`** turns those and the world's data (`ServerData`: spawns, scenery and boundary
  locs, item, object and door definitions, the skill tables) into cases, in a fixed order, cut into
  chunks of about 6,000 estimated ticks, one lease each.
- **`ExplorerDriver`** runs a case on one bot from the test thread, between the ticks it steps itself
  (`EmbeddedServers.pace`), so what reaches the server, and on which tick, follows from what the
  server sent and nothing else.

**A case** is a `::testreset` (reset, teleport to the first tile the collision map engages the
target from, every skill at 99 or at 1, quest stages, a pack, cache keys `invisible` and
`invulnerable` plus the case's own, and the target NPC spawned beside the player when the world has
no spawn of it), then the trigger's packet, then the menu walk.

- NPC cases find the nearest NPC of the id in view, and teleport again onto an engage tile if it
  wandered out of reach.
- **The menu walk** is a depth-first search over menu paths. A run follows its path's options and
  takes the first option past it; each new menu pushes its other options as paths, deepest first. A
  menu whose options repeat one already answered on the path is cancelled (any non-answer packet
  drops a menu) and not walked again. Depth at most 10; runs per case capped (12 for the base
  sections, 2 for the quest-stage talk cases, 1 for the rest).
- **A run ends** when no menu waits and nothing the bot sees has changed (messages, NPC chat, the
  pack, the position, a shop or bank) for the world's dialogue gap (`Dialog.inDialogGap`: 7 ticks on
  Uranium, 9 on Coleslaw), or 5 ticks when no NPC has spoken; 150 ticks at most. A shop or bank that
  opens is closed.
- **Commands** are sent one per tick (the server runs one per player per tick); the player steps to a
  neighbouring tile every 40 commands, or the server kicks it for standing still.

**Sections, in order** (one chunk per lease, a fresh account each):

| Section | Cases |
|---|---|
| `cmd-g<rank>` | every command at Admin with nine argument shapes (none, the account, a name nobody has, numbers in the shapes the commands parse); then at each group below Admin (2, 3, 5, 7, 8, 9, 10) with three |
| `talk` | every NPC id with a spawn, plus those a `blockTalkNpc` names (spawned) |
| `opnpc` | both NPC commands of every NPC an `OpNpc` predicate names |
| `loc`, `bound` | every scenery and boundary id with a verb, both verbs, at its first spawn and at every tile a plugin compares against; verbs that check a skill also at stats 1 |
| `inv` | every item with a verb, at stats 99 and 1; wear and drop for the items those predicates name |
| `use` | the item-on-item, -scenery, -NPC and -boundary pairs the predicates name, every item and entity at least once; and the pairs the skills read from data (herb in water, secondaries, knife on logs, string on bows, chisel on gems, food on a range and a fire, ore in a furnace, bars on an anvil), at stats 99 and 1 |
| `quest` | for each plugin that reads a quest's stage: every target its predicates name at each stage, the other quests it reads complete, the pack holding every item the file names; its NPCs once more with every cache key the file reads set |
| `args` | every command again at Admin, with values for the placeholders of its usage lines: a skill name, a tile beside the park, Jagex coordinates, an item, NPC or quest id, on and off, true and false; once with every optional placeholder, once with the required ones only, once with each placeholder's second value; lines `cmd-g1` already sent left out |
| `craft` | Crafting's recipes with what they need beside the material: every mould and gem at the furnace, each mould alone and with each gem, the family crest bar, silver with its moulds, sand beside soda ash, ten soft clay at the wheel and ten of each unfired item at the oven, the pipe on molten glass, needle and thread on leather and both dragon scales, the teddy, wool on each unstrung amulet and symbol, water on clay, the lens mould at three Observatory stages, a chisel on ten of each uncut gem; at stats 99 and 1 |
| `cachestage` | for each plugin that talks to an NPC and reads an int cache key, its NPCs at every value of that key, the file's other int keys unset and then at their highest value, with the file's items in the pack and with an empty one: the Gnome Restaurant's and Bar's tutorial steps and jobs, the tutorial, the cannon's stages, the miniquests |

**Ranks.** The test account is created an Admin (`auto_create_group_id: 1`); a rank chunk drops it
with `::testreset`'s `group` to one of the groups an Admin may give another player with upstream's
`::setgroup` (those above its own id, `Event.java:1037` at `273e630b6`), never Owner. The plan
refuses a group below Admin's.

**Never sent:** commands that stop the server or its world, end the session the lease runs on, write
into the data root every later boot reads (the word filter's lists, IP bans and mutes), or report
the host's own timings (`::serverstats`). Commands that act on the player they name are sent only
naming nobody, and in `args` so are the renames (`::rp`, `::rn`, `::ren`, `::renameuser`,
`::renamechar`, `::releasename`, `::removeformername`).

**Plan, per world:** 89 chunks on each of Uranium and Coleslaw, numbered in plan order: `cmd` 0–8,
`talk` 9–19, `opnpc` 20, `loc` 21–25, `bound` 26, `inv` 27–29, `use` 30–39, `quest` 40–82 (43 chunks,
11,977 cases on Uranium), `args` 83, `craft` 84, `cachestage` 85–88. The last three were added after
`quest`, so every earlier chunk keeps its cases: both worlds' plans were compared case by case before
and after (`-Dexplorer.plan=true` writes them to `integration-tests/target/explorer/<world>-plan.tsv`).

### Recorded

Reference `b62470c93` (`jars/b62470c93.jar`), the bot's `openrsc` submodule moved there (bot
`10d04becd`). Corpus `fastrsc-corpus/b62470c93-b5794460b-explorer.zst/` (README beside the files): one
run directory per world per Gradle run, recompressed; `cases-*.tsv` holds one line per case. Every chunk
of both worlds' plans is recorded.

| Section | Uranium chunks | cases | ticks | stored MB | Coleslaw chunks | cases | ticks | stored MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `cmd-g1` to `cmd-g10` | 9 | 6,630 | 19,817 | 23.3 | 9 | 6,630 | 20,171 | 8.5 |
| `talk` | 11 | 778 | 51,339 | 63.1 | 11 | 780 | 44,245 | 20.5 |
| `opnpc` | 1 | 58 | 569 | 0.6 | 1 | 58 | 666 | 0.2 |
| `loc` | 5 | 993 | 16,331 | 19.8 | 5 | 1,096 | 22,288 | 10.5 |
| `bound` | 1 | 195 | 2,422 | 2.9 | 1 | 195 | 2,730 | 1.2 |
| `inv` | 3 | 838 | 9,484 | 11.2 | 3 | 838 | 10,227 | 4.4 |
| `use` | 10 | 1,665 | 21,626 | 25.2 | 10 | 1,667 | 24,191 | 10.0 |
| `quest` | 43 | 11,977 | 226,656 | 282.3 | 43 | 12,003 | 230,128 | 112.3 |
| `args` | 1 | 250 | 1,016 | 1.1 | 1 | 250 | 1,014 | 0.4 |
| `craft` | 1 | 134 | 4,246 | 5.1 | 1 | 134 | 9,592 | 5.0 |
| `cachestage` | 4 | 486 | 23,402 | 29.4 | 4 | 486 | 19,792 | 9.4 |
| total | 89 | 24,004 | 376,908 | 464.0 (858.8 raw) | 89 | 24,137 | 385,044 | 182.4 (500.5 raw) |

- **Runs:** 26,255 on Uranium, 4,269 menus walked; 25,985 and 3,233 on Coleslaw. Of the 48,141 cases
  47,322 ended quiet, 578 found no target (`absent`: an NPC not in view, an item the fixture would not
  give), 194 at a repeated menu, 40 at the 150-tick cap, 7 could not follow their menu path.
- **Run time:** about 20 ms of lease time per tick, as before, with a lease of each world at once
  (`ServerPool` leases two, the two world classes run concurrently): this round's 140 leases took 21 Gradle
  runs of 5 to 14 minutes each, about four and a half hours with the waits for the build lock.
- **The group 5 and 7 stall,** found from the server log's positions: `::blink` (Event.java:690-694 at
  `273e630b6`) toggles a `blink` attribute and is sent three times at the ranks below Admin, so it stays on;
  a blinking player's walk teleports it to the path's last point only when a point is left after the first
  (WalkingQueue.java:81-87), so the explorer's one-tile step every 40 commands never moved it, and at the
  ranks warned for standing still (`GameStateUpdater.java:120-134`) the server logged it out at tick 1,450.
  The step now walks two tiles where it can (bot `aa5082b2a`); `cmd-g5-001` and `cmd-g7-001` were
  re-recorded and run all their 661 cases (1,806 and 1,726 ticks). Ranks 1 to 3 stood still too, but
  staff are never warned.
- **On Uranium** six `craft` cases find no item: the dragon scales and the teddy's parts are past
  `restrict_item_id`, so the fixture refuses them.

**Self-replay against `b62470c93.jar` itself:** all 178 files CLEAN, SAVED compared, no ASYNC, unscoped,
wall-clock or truncated record in any index. This round's 140 on their raw copies under JaCoCo, two or three
at a time in one verify JVM (about 40 ms a tick under the agent). Two causes of nondeterminism found and fixed
in the explorer, the chunks re-recorded:

- **`::serverstats`** (`Development.java:205` at `273e630b6`) sends the host's own tick and phase
  timings and its memory (`GameEventHandler.java:142`, which also runs `System.gc()`). Its box
  differed from tick 2,649 of `cmd-g1-001` and tick 530 of `cmd-g5-001` (`222 SEND_BOX`, byte 25).
  Outside the contract, like the rest of "not worth reaching"; the explorer never sends it.
- **Commands that write into the data root:** the word filter's add, remove and sync commands
  (`MessageFilter.java:406-424` at `273e630b6`) write `badwords.txt`, `goodwords.txt` and
  `alertwords.txt` into the extracted data root that every later boot, recording and replay, reads
  from (`/tmp/openrsc-server-embedded-user/<jar sha>/`), so its digest no longer matched the
  recordings' and `rrec verify` refused them. The explorer never sends those, nor the IP ban and
  mute commands (`RSCPacketFilter.java:215-232` and `:279`). After each run, a new file in that
  directory means a command wrote one.

None of this round's 140 needed it: no file diverged from itself.

### Coverage

JaCoCo on every explorer file as recorded (batch A's `.exec`, with its own command chunks, and this
round's), against `b62470c93`'s classes, merged line by line with the exit corpus and the whole suite,
whose reports are against `7ef722825`'s classes. 21 core class files and `SheepHerder.class` differ in
bytes between the two jars though their sources are the same, apart from `Server`, `PluginHandler`,
`Recorder` and `StackOverflows`, so JaCoCo's class ids do not match and its `.exec` files cannot be
merged: a line counts as covered when either report covers it, a line's branches as the most either
covers, and the four changed files count the explorer's data alone.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| exit corpus + the whole suite | 48.3% (27,447 of 56,798) | 35.6% | 44.1% (30,458 of 69,018) | 34.0% |
| + the explorer's Uranium chunks 0–39 | 50.4% (28,616) | 37.5% | 60.3% (41,584) | 47.7% |
| + the rest of both plans, the three coverage-guided sections left out | 50.7% (28,821) | 37.9% | 69.3% (47,816) | 55.7% |
| + the whole explorer, both worlds | **51.0%** (28,993) | 38.2% | **71.5%** (49,327) | 57.1% |

| Content category | Lines | Before the explorer | + Uranium 0–39 | + the whole explorer |
|---|---:|---:|---:|---:|
| quests | 31,217 | 50.3% | 63.3% | 75.9% |
| NPC dialogue and shops | 10,151 | 42.4% | 61.7% | 70.7% |
| commands | 7,323 | 12.3% | 43.5% | 55.8% |
| skills | 6,672 | 58.4% | 67.8% | 77.7% |
| minigames and events | 6,090 | 33.9% | 46.4% | 58.8% |
| misc and defaults | 4,573 | 53.7% | 66.4% | 70.5% |
| item actions | 2,508 | 29.0% | 63.0% | 79.7% |

- **The coverage-guided sections** (`args`, `craft`, `cachestage`) add 1,511 content lines and 172 core ones.
  By file: Crafting 56.3% to 89.4% (333 lines), the Gnome Restaurant 13.8% to 72.0% (254), `Admins` 50.7% to
  61.4% (246), the Gnome Bar 14.5% to 79.8% (216), `Event` 56.3% to 64.1%, the Mage Arena 38.1% to 51.0%, and the
  tutorial's instructors and the miniquests through `cachestage` (Mum 52.6% to 97.9%, the mining, fatigue and
  cooking instructors to 96–100%). By category: commands 51.1% to 55.8%, skills 72.7% to 77.7%, minigames 48.2%
  to 58.8%. Measured by replaying, on their own, the 15 other files of the five batches that held them.
- **By file**, the lines still not run (and how much of the file runs, against the explorer's first 40
  chunks): `Admins` 889 (61.4%, from 47.1%), `TouristTrap` 737 (65.6%, from 51.1%), `PlayerModerator`
  541 (31.1%), `Moderator` 515 (46.6%), `MurderMystery` 383 (65.1%), `EakTheMouse` 356 (17.4%),
  `SuperModerator` 333 (29.0%), `Event` 333 (64.1%), `Development` 311 (51.9%), `RegularPlayer` 297
  (66.6%), `PrinceAliRescue` 296, `Jungle_Potion` 268, `LegendsQuestGujuo` 264 (60.6%, from 33.6%),
  `MageArena` 256, `DemonSlayer` 253, `DoorAction` 250.
- **The commands left** want what one account on one server cannot give them: an online target other than
  oneself, a staff member to act on, a database's other rows (`::check`, the logs), Discord, a party or a
  clan, or a name that exists offline. The coverage-guided `args` covers the shapes the usage lines name.
- **Core** barely moves: the explorer runs the plugins through the same handlers the suite already ran;
  what core lacks is the legacy protocols, the other confs and the multi-player flows ("Reaching the rest").

**fastrsc** replays the corpus in `content-port.md` §7.5: 143 of 178 files clean at `bf6b950`'s jar, every other
file triaged by its first stop.

### Round three: the live confs, and more than one player

Round three takes the explorer to the user's live rulesets and past what one account can reach. Bot commits
`354b887d0` to `7c00a2508` on the worktree's branch; corpus
`fastrsc-corpus/b62470c93-7c00a2508-explorer3.zst/` (README beside the files).

**Built:**

- **Other confs on a world's data.** A lease boots a `ServerKind`: a conf, an overlay of keys, and the world
  whose data the bots plan on. `@ExplorerConf("preservation")` runs a class's plan on Uranium's data with
  `preservation.conf`, at that conf's own experience rates (the embedded settings' 25 would otherwise
  override them): `PreservationCoverageExplorerIT` (Uranium's data, rates 1), `CabbageCoverageExplorerIT`
  (Coleslaw's, rates 5), `OpenPkCoverageExplorerIT` (Uranium's, rates 15). OpenPK turns on addons whose tables
  only the custom database has, so a kind boots on the custom data root when its conf turns on clans, bank
  presets, the auction house, the equipment tab or kill counters; the server's classes are loaded once per data
  root and skill set, since the `Skill` enum keeps one set for good (Skills.java:210-263 and Skill.java:88 at
  `273e630b6`; the reference lets servers that agree share it).
- **The plans are the worlds' own.** Preservation's plan equals Uranium's case for case, and Cabbage's
  Coleslaw's: the conf switches between them are not ids or spawns but behaviour (the kill list and its
  messages, the global chat's level and cooldown, crackers on oneself, nature rune protection, player
  blocking, the PvP melee distance, Santa's presents, the Easter duck, the kill feed, pcap logging and the
  packet register, the enforced client version, the rates). OpenPK's plan is Uranium's too: its locs add six
  NPCs of ids Uranium spawns and three PK bots.
- **Two sections for what those switches gate:** `kill` fights every NPC a `KillNpc` or `AttackNpc` predicate
  names to its death, with the kill count's messages on (75 + 18 cases); `stats` uses every item a stat-effect
  plugin acts on with every skill drained to 50 and then boosted to 118 (100 cases).
- **Multi-client flows** (`MultiClientExplorerIT`, one class per conf): two or three bots in one stepped,
  recorded lease (`Room`), driven from the test thread between the ticks it steps, every send following from
  what the server sent that bot. A step waits on what a bot sees for a bounded number of ticks and notes
  whether it came. 15 flows:

  | Flow | Steps |
  |---|---|
  | `trade` | complete, the offer changed after an accept, a third player refused; declined on each screen; the receiver's pack too full; untradeable, noted and over-carried offers; too far, an obstacle, oneself; a worn sword; walking away; privacy and the ignore list, as an ordinary player |
  | `duel` | staked, rules changed after an accept, fought to the death, the stakes picked up; declined on each screen; no weapons, an even fight, a retreat; no retreat (a walk refused mid-fight); no weapons with a full pack; refused stakes; too far, in the wilderness, while trading |
  | `social` | friends and messages both ways; an unknown, an empty and an offline name; private messages blocked from non-friends and from all; ignores of a player, an unknown name, a staff member; public chat and its block; global chat through `Global$` and `::g` at the level and cooldown limits; abuse reports; a delayed ignore that lifts; a logout |
  | `clan` | names and tags refused, a clan made; invites to nobody, accepted, declined; ranks and settings by the leader and a member; clan chat and the clan commands; kicks, leaving |
  | `party`, `partykick` | a party by invite, by name and index; ranks and settings; party chat, loot and experience share over a kill; members cannot fight; kicks and leaving; an invite to a party made with the create option |
  | `pvp` | following, walking onto a player, an attack outside the wilderness, a fight there to the death and its loot, an opponent out of range, magic and a bow, a retreat |
  | `items` | the crackers, the present, the gnome ball, Gertrude's cat, Eak, Biggum, both Arrav shield halves and a lobster used on b; the crackers and the present again as an ordinary player |
  | `cannon` | set up part by part, loaded, fired to the end of its 20 rounds; fired again and stopped by a walk; no creature in range, no ammunition; picked up whole and by its base |
  | `fishing` | a net fished from an empty pack until the spot depletes, then its respawn (`fishing_spots_depletable`, Coleslaw and Cabbage) |
  | `auction` | a lists two items, refreshes too soon, cancels one; b buys some, then more than are left; a collects (`spawn_auction_npcs`) |
  | `hourly` | an NPC loot event and a holiday drop, run past the next hour (HourlyEvent.java:22-44) |
  | `points` | every OpenPK points option through each refusal, then an amount whose experience wraps an int, and sub-options the parser has no case for |
  | `other-1`, `other-2` | every command at Admin that names a player, naming b online, an ordinary player beside a (kick and ban left out; `::unban` logs b out all the same) |

  The bot gained the packets the flows send: ignores (add, remove, delayed), abuse reports, and the clan, party
  and points interface options, framed as `PayloadCustomParser` reads them.
- **`::mip` and its aliases are never sent.** The online monitor pings on a thread while the game thread waits
  for it (Server.java:799-838, Admins.java:270-277 at `273e630b6`), which hung a Preservation lease on the
  host's network. Round two's `cmd-g1-001` files contain `::mip 1`; they replayed clean, but a replay on a host
  without its network could hang the same way.

### Round three, recorded

Reference `b62470c93`, as round two. 287 files, 958,553 ticks, 838 MB stored (1,736 MB raw):

| Section | Preservation files | cases | ticks | stored MB | Cabbage files | cases | ticks | stored MB | OpenPK files | cases | ticks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `cmd-g1` to `cmd-g10` | 8 | 6,540 | 19,653 | 23.0 | 8 | 6,540 | 19,914 | 8.4 | 8 | 6,540 | 19,725 |
| `talk` | 11 | 778 | 50,753 | 62.3 | 11 | 780 | 44,277 | 20.7 | 11 | 778 | 43,921 |
| `opnpc` | 1 | 58 | 595 | 0.6 | 1 | 58 | 648 | 0.2 | 1 | 58 | 586 |
| `loc` | 5 | 993 | 15,922 | 19.2 | 5 | 1,096 | 22,339 | 10.5 | | | |
| `bound` | 1 | 195 | 2,417 | 2.9 | 1 | 195 | 2,683 | 1.2 | | | |
| `inv` | 3 | 838 | 9,478 | 11.1 | 3 | 838 | 10,224 | 4.4 | | | |
| `use` | 10 | 1,665 | 21,580 | 25.1 | 10 | 1,667 | 23,226 | 9.5 | | | |
| `quest` | 43 | 11,977 | 224,648 | 279.4 | 43 | 12,003 | 226,240 | 110.1 | | | |
| `args` | 1 | 250 | 1,013 | 1.1 | 1 | 250 | 1,012 | 0.4 | 1 | 250 | 983 |
| `craft` | 1 | 134 | 4,249 | 5.1 | 1 | 134 | 9,607 | 5.0 | | | |
| `cachestage` | 4 | 486 | 23,417 | 29.4 | 4 | 486 | 21,172 | 10.2 | | | |
| `kill` | 2 | 93 | 11,414 | 14.3 | 2 | 93 | 12,239 | 6.1 | 2 | 93 | 11,716 |
| `stats` | 1 | 100 | 1,248 | 1.4 | 1 | 100 | 1,272 | 0.5 | 1 | 100 | 1,248 |
| flows | 15 | | 12,499 | 14.5 | 15 | | 18,071 | 8.0 | 15 | | 12,580 |
| total | 106 | 24,107 | 398,886 | 489.5 | 106 | 24,240 | 412,924 | 195.1 | 39 | 7,819 | 90,759 (109.2 MB) |

Uranium and Coleslaw add their `kill` and `stats` chunks and the 15 flows: 18 files each, 25,143 and 30,841
ticks, 30.2 and 14.4 MB.

- **Case ends:** Preservation 23,499 quiet, 494 absent, 109 at a repeated menu, 5 at the cap: Uranium's, as the
  plan is. Cabbage 24,037 quiet, 82 absent, 82 repeated, 32 capped, 7 off their menu path. OpenPK 7,812 quiet.
- **Flow checks** (84 a conf, 88 on Coleslaw and Cabbage): every check of `trade`, `duel`, `social`, `pvp` and `points` came on all
  five confs. The rest missed only where the conf turns the feature off: clans on Uranium and Preservation,
  parties on those and OpenPK, a depleting spot and the auctioneer outside Coleslaw and Cabbage. On OpenPK the
  cannon refuses its base though the fixture sets Dwarf Cannon complete.
- **Run time:** the Preservation and Cabbage plans took 9 runs of 9 to 26 minutes, a lease of each conf at once,
  about 2 h 25 min; the sections and flows of the other confs about 50 minutes more, beside them.

**Self-replay against `b62470c93.jar` itself:** all 287 files CLEAN twice, SAVED compared, determinism mode:
once under JaCoCo and once with `--no-dump`, on their raw copies, `--jobs 3`, one run per batch of chunks (no run
mixes OpenPK with Cabbage or Coleslaw, below). No index line has an ASYNC, unscoped, client-paced, wall-clock or
truncated record; ten end with `explorer1` still online (six OpenPK and four Cabbage `talk` chunks) and compare
clean all the same. No file diverged from itself, so nothing was re-recorded for nondeterminism. Two harness
findings:

- **One skill set per load of the server.** OpenPK has neither Runecraft nor Harvesting, and shares the custom
  data root with Cabbage and Coleslaw, which have both; the reference's `Skill` refuses a second set in one class
  loader (Skill.java:92 at `b62470c93`), as fastrsc's skill table does. The IT harness keys its loaders by data root
  and skill set (`7c00a2508`); `rrec verify` keys them by data root, so a run over the whole corpus needs
  `--fresh-loaders`.
- **The index's `botSha` is the worktree's HEAD when the test JVM started**, not the code it ran. These runs ran
  from a copy of the classpath taken at a commit, so a commit made while they ran could not change their
  classes; the README maps each run directory to the code it ran.

### Round three, coverage

JaCoCo on every file's first self-replay, merged as round two's were: against `b62470c93`'s classes, line by line
with the exit corpus, the whole suite and round two's explorer.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: exit corpus, whole suite, round two | 51.0% (28,993 of 56,798) | 38.2% | 71.5% (49,327 of 69,018) | 57.1% |
| + round three | **55.8%** (31,676) | 42.8% | **72.9%** (50,335) | 58.6% |

| Content category | Lines | Before | After |
|---|---:|---:|---:|
| quests | 31,217 | 75.9% | 76.5% |
| NPC dialogue and shops | 10,151 | 70.7% | 72.9% |
| commands | 7,323 | 55.8% | 60.0% |
| skills | 6,672 | 77.7% | 77.9% |
| minigames and events | 6,090 | 58.8% | 61.4% |
| misc and defaults | 4,573 | 70.5% | 72.3% |
| item actions | 2,508 | 79.7% | 80.1% |

What each part adds over the baseline, alone (lines no earlier report covers; the parts overlap):

- **The flows** (75 files): 2,645 core lines and 405 content lines; they are most of the round. By file, core:
  `InterfaceOptionHandler` 7.1% to 68.5% (+405; the clan, party, points and auction options), `ActionSender`
  57.7% to 74.7%, `PlayerDuelHandler` 0.3% to 75.5%, `Clan` 0% to 87.7%, `Party` 0% to 75.7%, `FriendHandler` 2.4%
  to 77.6%, `ReportHandler` 3.6% to 66.1%, `ClanManager` 17.9% to 66.7%, `Duel` 32.9% to 78.8%, `Social` 51.4% to
  78.0%, `PlayerTradeHandler` 61.5% to 73.9%, `PayloadCustomParser` 64.7% to 83.6%, `PayloadCustomGenerator` 74.3%
  to 94.1%; content: the commands naming another online player (`RegularPlayer` 66.6% to 75.9%, `PlayerModerator`
  31.1% to 40.3%, `Event` 64.1% to 71.7%, `Admins`, `Moderator`), the cannon (63.6% to 71.7%), the NPC loot event
  (`HourlyNpcLootEvent` 31.0% to 72.4%), the crackers, the present and Fluffs' cat.
- **Preservation's and Cabbage's plans** (182 files): 273 content lines and 136 core ones. The plans are the worlds'
  own, so what they add is the conf branches: `ABoneToPick`, Man's and the gnomes' dialogue, the Restless Ghost,
  and in core the pcap logger (0% to 88.8%) and the login's client-version check. Their worth is the replay: every
  one of their chunks replays clean in fastrsc (`content-port.md` §7.5).
- **OpenPK** (24 chunks): 383 content lines and 249 core ones: the points store (19.0% to 77.6%) and OpenPK's own
  shops (Aubury's, Lowe's, Horvik's, the Varrock sword shop), the tutorial's community instructor.
- **`kill` and `stats`** (five confs, 15 files): 173 content lines and 137 core: the Mage Arena's fights (51.0% to
  63.2% with the rest), `Zamorak`, Legends' Nezikchened and Ungadulu, the PK bots.

`content-port.md` §7.6's leftovers the round reaches, each replaying clean in fastrsc: the auction house's listing,
purchase and collection (`auction`, Coleslaw and Cabbage), the cannon past its first volley to its 20-round end and
the reset by a walk (`cannon`, four confs), `HourlyEvent` past the next hour (`hourly`, five) and a depleting fishing
spot (`fishing`, Coleslaw and Cabbage). The auction house's lines were already run by the suite's auction ITs.

**fastrsc** replays the corpus in `content-port.md` §7.5, "Round three": 242 of 287 clean at `4f53fb2`'s jar, every one of Preservation's and Cabbage's 182 plan chunks among them; the 45 others are flows and OpenPK chunks, triaged by first stop to ten causes.

**Skipped:**

- **2001scape.** It enforces `client_version` 20010000, which the server reads as a legacy client
  (`isUsingCustomClient` is 10000 < v < 20000, Player.java:4008-4010 at `273e630b6`), so a session needs the retro protocol's encoder; its world is
  `based_map_data` 14, which the harness's data root does not carry, and it is not a members world. The
  explorer would need a retro login and packet encoder and map-14 landscape and locs in the data root.
- **OpenPK's other sections** (`loc`, `bound`, `inv`, `use`, `quest`, `craft`, `cachestage`): its content is
  Uranium's, so they were left for the budget. On OpenPK the cannon refuses its base though the fixture sets
  Dwarf Cannon complete, so `cannon` stops at its first step; clans run, parties do not (`want_parties`).
- **`GameStateEvent`** stays at 55.3% of its lines: its one content user is Sheep Herder's (SheepHerder.java), whose
  sheep the explorer does not herd. Nothing that needs days of ticks was tried.

### Round four: what one player reaches

Round four ranks what is still unrun by who can reach it, and writes flows for the largest part a player on a live
conf reaches: spells, shops, the bank and its PIN, ironmen, deaths, the skull, prayers and ranged combat, the game
settings, the desert and staff commands acting on an ordinary player. Bot commits `899802e20` to `6886bd7ff` on the
worktree's branch; corpus `fastrsc-corpus/b62470c93-6886bd7ff-explorer4/` (README beside the files).

**Ranked.** Each uncovered core line of the baseline (the exit corpus, the whole suite, rounds two and three: 55.8%,
31,676 of 56,798 lines) is sorted by its file and enclosing method, by rules a script applies (`classify.py`, in the
corpus's `tools/`):

- **(a)** reachable by a player on a live conf (Uranium, Preservation, Coleslaw, Cabbage): 8,271 lines, and 3,463
  missed branches on covered lines;
- **(b)** reachable only by staff: 736;
- **(c)** unreachable on the live confs: 16,115. The legacy protocols (8,438), the avatar generator, the recorder,
  Discord, the RuneScript API no plugin calls, BZip, the server's boot and monitors, the MySQL backend's
  connection, data loading, the lockstep harness, achievements, and 364 lines of methods nothing calls upstream
  (no call site in `server/src` or `server/plugins` at `273e630b6`, or only from other such methods).

Two harness facts bound (a): the embedded settings set `auto_save` to a day, so the periodic save never runs in a
lease; and every IT account is created an Admin, so an ordinary player's refusals need `nonAdmin()` on a fresh
account.

**Built:**

- **The bot's packets** for the inventory drag (swap and insert), the ironman options and the bank PIN options
  (interface options 7 and 8), and wielding from the bank (opcode 172), framed as `PayloadCustomParser` reads them.
- **`PlayerFlows`**, 12 flows `MultiClientExplorerIT` and its conf subclasses run as round three's are (`Room`, one
  stepped lease each). `explorera` and `explorerb` are Admins; the deaths, the desert and the tutorial use fresh
  accounts made ordinary (`explorerv<n>`, `explorerh1` to `-3`, `explorert0` and `-1`).

  | Flow | Steps |
  |---|---|
  | `magic` | refused at too low a level and without runes; two casts inside the spell timer; every teleport, Ardougne's and the Watchtower's before and after their quests, one past level 20 of the wilderness, a plague sample lost; bones to bananas with and without bones; charge outside the arena and on scenery; the enchants on their jewellery, the wrong item and a worn amulet; alchemy on coins, a note, a sword and a worn sword; superheat on every ore with and without its coal, at smithing 99 and 1; curse and enfeeble on talismans; telekinetic grab on a dropped item, the present, the wizard's hat, the cat and coins; every combat spell and curse on a cow, each curse twice, crumble undead; wind strike at magic 1 until it fails, and again inside the failure's wait; Iban blast and the god spells with and without their staffs, on Delrith, out of reach, and charged in the Mage Arena; a dragon with and without the anti-dragon shield; the orb spells at every obelisk, the wrong one, with no orb |
  | `magic-pvp` | a cast refused outside the wilderness; every combat spell and curse on b, the god spells and Iban blast; b out of level range; a duel without magic (a cast on b, on another player, an item spell); an item spell during a trade |
  | `shop` | the general store's buys, sales and every refusal; too few coins, a full pack; the receipts setting; the store filled until it is full; a specialist; a buy with no shop open |
  | `bank` | deposits and withdrawals of more than held; a stack at the int limit; withdrawals into a full pack; a full bank; deposit all, worn items, swaps and inserts; presets saved, loaded twice, out of range; wielding from the bank, refused by stats; the pack dragged; a banker and Gundai spoken to outside a bank, who walk back to their spawns; a deposit with the bank closed |
  | `bankpin` | a PIN set, the bank opened with a wrong one and the right one, a wrong length, the screen cancelled, a set refused while one is set; changed and deleted with a wrong PIN and the right one; opted out of and back into; the bank after a logout |
  | `ironman` | every option refused off the island; each mode and setting on it; an ultimate ironman refused the bank and protect items; b's drop, grab and trade refused; leaving the mode beside the Iron Men and away from them; a hardcore ironman killed |
  | `death` | ordinary players killed outside the wilderness and at its levels 2, 12, 25 and 45; skulled, attacking first; protect items, until its points run out; untradeables, stacks and notes; Family Crest's gauntlets; a ring of life worn in and out of the wilderness |
  | `skull` | a charged in the Mage Arena, skulled by attacking b, logged out skulled and charged and back in, the skull worn off |
  | `combat` | every prayer on and off with its exclusive pairs, at prayer 1, with no points; a duel without prayer; every style; thrown darts and knives; bows with arrows in the pack and the quiver, poisoned, the wrong ammunition, none left; a dragon in melee and ranged with and without the shield; a ring of recoil; a kill's experience shared and stolen; the King Black Dragon and chaos druids with the occult and herbalist crowns (custom sprites); an NPC retreating and chased out of range; an aggressive NPC outrun; a PvP chase; darts and a poisoned dagger on b |
  | `settings` | every game setting from 0 to 45 at 0, 1 and 2 (not 3, below) and index 100; every equipment refusal at stats 1 and 99 with no quests done; an ordinary player's chat, sleep (the "-null-" answers), drops and a full pack |
  | `desert` | ordinary players in the desert with water, waterskins and nothing worn; desert clothes and one jug, bowl and bucket; armour; heat checked every 100 ticks |
  | `staff` | b jailed twice, released twice, a staff member refused; muted and unmuted, muted from global chat; b's appearance screen with a valid look and values out of range; b put to sleep and answering wrongly; b possessed, followed, an NPC, a random player, the next possessed, the serial watcher; b following a, a's logouts denied and allowed, b killed by command; Tutorial Island skipped by its button and by command |

**Left out:**

- **Game setting 3.** From a custom client it indexes past the three game settings (GameSettingHandler.java:117,
  PlayerSettings.java:34 and :108 at `273e630b6`); `PayloadProcessorManager` swallows the exception and the player is
  unregistered for a "Malformed packet!" (PayloadProcessorManager.java:167-168, Player.java:2518-2525). The bot's
  reconnect that follows draws a new session id, which is what diverged on replay in the Ana case below.
- **A teleport holding Ana** (Tourist Trap): `mes()` called from the spell's packet handler, off a plugin thread,
  throws (SpellHandler.java:1833, Functions.java:197) and logs the player out the same way, and the reconnect
  diverged on Preservation's first recording.
- **Registration, recovery and password changes** (the login protocol's other requests, 793 (a) lines), the in-game
  security screens (`SecuritySettingsHandler`, 101) and the MySQL backend's own queries: the bot sends none of
  their packets, and the embedded server runs SQLite in memory (EmbeddedServer.java:104-105 at `b62470c93`).

### Round four, recorded

Reference `b62470c93`, as rounds two and three. 48 files, 47,666 ticks, 76.4 MB raw, 33.1 MB stored:

| Flow | Uranium ticks | Preservation | Coleslaw | Cabbage |
|---|---:|---:|---:|---:|
| `magic` | 1,871 | 1,876 | 1,943 | 1,892 |
| `magic-pvp` | 600 | 605 | 563 | 541 |
| `shop` | 384 | 384 | 426 | 426 |
| `bank` | 336 | 338 | 340 | 370 |
| `bankpin` | 361 | 369 | 369 | 360 |
| `ironman` | 194 | 190 | 710 | 709 |
| `death` | 396 | 339 | 1,072 | 912 |
| `skull` | 2,097 | 2,097 | 3,105 | 3,105 |
| `combat` | 1,250 | 1,199 | 1,774 | 1,884 |
| `settings` | 172 | 173 | 182 | 182 |
| `desert` | 2,552 | 2,553 | 2,562 | 2,562 |
| `staff` | 336 | 332 | 336 | 337 |
| total | 10,549 | 10,455 | 13,382 | 13,280 |

- **Checks** (a step's waits on what a bot sees): 36 of 36 came on Uranium and Preservation. Coleslaw missed 2 of
  37 and Cabbage 3 of 38: the hardcore ironman's fight with the black knight never starts, the ring of life's victim
  does not die, and Cabbage's full-bank fixture leaves the bank shut. `settings`, `desert` and `staff` wait on
  nothing they name. On Uranium and Preservation the ironman options do nothing (`spawn_iron_man_npcs` is false,
  InterfaceOptionHandler.java:74 at `273e630b6`), so their `ironman` files are its refusals and an ordinary death.
- **The flows' own sequence numbers** follow the run: the files of one conf come from three runs of the test JVM
  (all flows, then `magic`, `settings` and `staff` again, then `ironman`), each run's superseded files dropped; the
  README maps them.

**Self-replay against `b62470c93.jar` itself:** all 48 CLEAN twice, SAVED compared, determinism mode: once under
JaCoCo and once with `--no-dump`, two at a time. No index line has an ASYNC, unscoped, client-paced, wall-clock or
truncated record; Coleslaw's and Cabbage's `ironman` end with `explorera` still online and compare clean all the
same.

### Round four, coverage

JaCoCo on every file's first self-replay, unioned line by line with the baseline as round three's was.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: exit corpus, whole suite, rounds two and three | 55.8% (31,676 of 56,798) | 42.8% | 72.9% (50,335 of 69,018) | 58.6% |
| + round four | **58.7%** (33,344) | 47.0% | **73.1%** (50,459) | 58.8% |

By core package (those that gained):

| Package | Lines | Before | After | Gained |
|---|---:|---:|---:|---:|
| `net/rsc/handlers` | 4,413 | 57.7% | 71.7% | +616 |
| `model` | 1,722 | 65.7% | 80.1% | +248 |
| `model/entity/player` | 2,852 | 70.5% | 76.7% | +177 |
| `model/container` | 1,771 | 61.6% | 70.4% | +156 |
| `event/rsc/impl/projectile` | 693 | 58.6% | 71.7% | +91 |
| `event/rsc/impl` | 273 | 59.7% | 91.2% | +86 |
| `model/entity` | 963 | 76.1% | 83.7% | +73 |
| `login` | 905 | 25.6% | 32.6% | +63 |
| `plugins` | 1,660 | 47.5% | 50.3% | +47 |
| `event/rsc/impl/combat` | 489 | 60.5% | 64.6% | +20 |
| `net/rsc/parsers/impl` | 4,181 | 12.1% | 12.6% | +20 |
| `model/world` | 604 | 83.4% | 85.9% | +15 |
| `content` | 522 | 31.8% | 34.3% | +13 |
| `util` | 1,469 | 35.2% | 35.8% | +9 |
| `external` | 1,136 | 76.3% | 76.9% | +7 |
| `(root)` | 2,785 | 64.2% | 64.4% | +7 |
| `net/rsc` | 2,747 | 60.8% | 61.0% | +5 |
| `event/rsc/impl/combat/scripts/all` | 280 | 73.9% | 75.7% | +5 |
| `database` | 788 | 74.9% | 75.5% | +5 |
| 2 others | 2,446 | | | +5 |

The files that gained most: `SpellHandler` 40.7% to 63.8% (+276 lines), `AStarPathfinder` 0% to 76.0% (+193, the
banker and Gundai walking back), `Player` 68.9% to 76.9% (+177), `InterfaceOptionHandler` 68.5% to 83.2% (+97, the
ironman and PIN options), `DesertHeatEvent` 15.7% to 90.4%, `InterfaceShopHandler` 41.6% to 78.5%, `ThrowingEvent` 0%
to 62.1%, `Mob` 71.3% to 82.9%, `GameSettingHandler` 22.4% to 86.7%, `Bank` 56.8% to 71.1%, `Shop` 58.6% to 84.2%,
`PrayerHandler` 36.5% to 96.8%, `BankPinChangeRequest` and `BankPinVerifyRequest` 0% to 68.4% and 66.7%. In content,
the staff commands (`Moderator` 49.7% to 55.2%, `Event` 71.7% to 77.2%) and the bankers.

**What (a) has left**, by theme (uncovered lines, and missed branches on covered lines):

| # | Theme | Lines before | after | Branches before | after | Largest files left |
|---:|---|---:|---:|---:|---:|---|
| 1 | engine edges | 1,411 | 1,365 | 1,065 | 1,038 | ActionSender 229, DataConversions 157, Point 97, PayloadCustomParser 79, Formulae 74 |
| 2 | login, registration, recovery | 793 | 790 | 156 | 154 | LoginPacketHandler 284, CharacterCreateRequest 134, RecoveryAttemptRequest 82, RecoveryChangeRequest 72, PasswordChangeRequest 48 |
| 3 | magic | 596 | 325 | 227 | 230 | SpellHandler 321, SpellDamages 4 |
| 4 | bank, PIN, presets | 587 | 387 | 139 | 161 | Functions 130, Bank 110, BankPreset 57, Equipment 26, BankHandler 24 |
| 5 | persistence of player flows | 559 | 554 | 61 | 62 | MySqlGameDatabase 373, GameDatabase 100, PlayerService 62, PlayerSaveRequest 10, SqliteGameDatabase 9 |
| 6 | NPC behaviour, death and drops | 478 | 270 | 103 | 171 | Npc 119, NpcBehavior 80, AStarPathfinder 61, WildernessLocation 5, Point 5 |
| 7 | clans, parties, auction | 432 | 432 | 209 | 209 | InterfaceOptionHandler 75, ClanManager 52, PartyInvite 44, Party 34, Market 31 |
| 8 | ranged, throwing, projectiles | 350 | 254 | 112 | 144 | ThrowingEvent 44, RangeEventNpc 43, RangeEvent 37, RangeUtils 32, ProjectileEvent 28 |
| 9 | inventory edges | 321 | 258 | 88 | 99 | ItemContainer 116, Inventory 83, Item 32, CarriedItems 24, ItemStatus 3 |
| 10 | combat, prayers, drops | 316 | 246 | 215 | 189 | DropTable 45, CombatFormula 42, CombatEvent 33, AttackHandler 21, CombatScriptLoader 19 |
| 11 | chat and social | 310 | 285 | 119 | 116 | MessageFilter 150, Player 33, FriendHandler 28, Social 24, ReportHandler 19 |
| 12 | skill capes and crowns (Coleslaw, Cabbage) | 242 | 229 | 5 | 31 | EnchantedCrowns 120, SkillCapes 109 |
| 13 | shops | 214 | 83 | 55 | 67 | InterfaceShopHandler 46, Shop 32, AbstractShop 5 |
| 14 | settings, appearance, security | 207 | 139 | 50 | 32 | SecuritySettingsHandler 101, PlayerAppearanceUpdater 17, GameSettingHandler 13, PlayerAppearance 8 |
| 15 | combat, wilderness, death | 197 | 108 | 81 | 88 | Player 108 |
| 16 | content API edges | 186 | 184 | 112 | 112 | ScriptContext 87, Functions 72, PluginTask 10, ScriptEndedException 6, PluginInterruptedException 4 |
| 17 | equipment | 150 | 95 | 149 | 116 | Equipment 73, ItemEquip 14, ItemUnequip 8 |
| 18 | player state edges | 146 | 100 | 152 | 116 | Player 81, PlayerSettings 19 |
| 19 | events | 136 | 136 | 22 | 22 | GameStateEvent 38, GameNotifyEvent 35, NpcLootEvent 33, FinitePeriodicEvent 15, HourlyNpcLootEvent 8 |
| 20 | desert heat | 97 | 11 | 4 | 18 | DesertHeatEvent 11 |
| 21 | trade | 96 | 90 | 88 | 86 | PlayerTradeHandler 72, ActionSender 13, Trade 5 |
| 22 | duel | 94 | 94 | 105 | 105 | PlayerDuelHandler 76, Duel 18 |
| 23 | sleep | 71 | 64 | 29 | 28 | SleepHandler 31, CaptchaGenerator 26, PrerenderedSleepword 7 |
| 24 | ironman | 68 | 19 | 0 | 11 | InterfaceOptionHandler 19 |
| 25 | experience | 68 | 68 | 21 | 21 | Player 68 |
| 26 | Fishing Trawler | 63 | 63 | 27 | 27 | FishingTrawler 63 |
| 27 | combat, following, pathing | 37 | 24 | 61 | 61 | Mob 24 |
| 28 | timed world events | 33 | 33 | 0 | 0 | HourlyResetEvent 33 |
| 29 | server tick edges | 13 | 13 | 8 | 8 | Server 13 |

- The largest (a) themes left are the ones no flow touched: the login protocol's other requests (no bot packets),
  the MySQL backend's queries (the harness runs SQLite), clans, parties and the auction house past round three's
  flows, and the engine's helpers, spread thin over `ActionSender`, `DataConversions` and `Point`.
- `SpellHandler`'s 321 left are mostly in the walk-to actions of casts on ground items and on NPCs and players
  (a target gone or out of sight on arrival), the curses' effects on a player, and the enchants' and alchemy's
  refusals of items the flows did not offer.
- `MessageFilter` (150) filters chat only when its word lists exist; the harness's data root has none
  (MessageFilter.java:54-92).
- The crowns' effects roll 4% a kill and need a charge count in the cache, which the flow's fixture did not set
  (EnchantedCrowns.java:176-192).
- (b) is 656 lines (from 736): the staff database commands (425, MySQL) and auction moderation are left.

**The methods no recording ran.** The list asked about names 137 Entity, Mob, Npc and Player methods that rounds
two and three never ran; 15 of them the exit corpus or the whole suite had run (the mage damage of an NPC killed by
spells, the King Black Dragon's custom drop, the charge's add and update, the spell timer and its failure, the
tutorial skip, `willBeProcessedBefore` and seven more). Of the other 122, round four runs 26: possession, `::lain`
and its reset, the A* walk back to a spawn (`walkToRespawn`, both `walkToEntityAStar`), the five equipped-slot
getters, the sleep's tries and wrong answers, the mute timer and the shadow mute, jailing (the return point, its
reset, release), the charge's removal, the skull and charge timers set again at a login (World.java:686-693), the throwing
event, and the denied logouts; its own replays run 37 of the 41 now run. Of the 96 left, 56 have no caller upstream (or only callers that
never run, or only name matches of another class's method), 20 are (c) (clients up to 235, OpenPK,
`want_achievements`, `skip_tutorial_gives_items`, `want_custom_walk_speed`, the harness's saves and sleepwords), 4
are staff morphs and a test command, and 16 are (a): the crowns' tiers, the Shilo furnace's facing check, the party
experience share's floor, the hide-online privacy option, the security screens' four flags, the unholy symbol
mould's drop roll, the crown of mimicry's dodge, an NPC held in another player's dialogue for 20 seconds of wall
clock, a PIN talk's custom-client line, the worn-items overload only a morph's load reaches, and the hardcore
ironman's demotion at death (the options are off on Uranium and Preservation, and the flow's fight on Coleslaw and
Cabbage never starts). The table, with
each method's verdict and call sites, is the corpus's `methods.tsv`.

**fastrsc** replays the corpus in `content-port.md` §7.5, "Round four": 34 of 48 clean at `7cead06`'s jar; the 14 others
stop at four causes (`::jail`, a banker walking back to its spawn, the online list's order, an item spell on a worn
item).

### Round five: the content a player reaches

Round five ranks the content left unrun (the plugins) by who can reach it, as round four did the core, and adds plan
sections and flows for the largest part a player on a live conf reaches: quest stages with the items past the first
pack, menus walked further, NPCs holding the items they ask about, item commands, doors from their far side, the
Gnome Restaurant's and Bar's jobs, the Mage Arena and Coleslaw's custom content; and it settles the 16 methods round
four left unrun that a player reaches. Bot commits `165f226e4` and `29618c24e` on the worktree's branch; corpus
`fastrsc-corpus/b62470c93-29618c24e-explorer5/` (README beside the files).

**Ranked.** Each uncovered content line of the baseline (round four's union: 73.1%, 50,459 of 69,018 lines, 18,559
uncovered), and each missed branch of a covered line, is sorted by rules a script applies (`classify5.py`, in the
corpus's `tools/`, with `gates.py` and `confs.py`): a path rule (the staff command plugins, OpenPK's, the pets, the
2001scape plugins, the harness's `TestSetup`); else a dated holiday window long past; else the conditions enclosing
the line, and those of every call site of a private method it is in, evaluated three-valued over each live conf's
boolean flags and the staff checks (`config().FLAG`, `isAdmin()` and the like; anything else unknown); else the
`block*` predicate of its `on*` handler; else a method nothing names (dead).

- **(a)** reachable by a player on a live conf: 14,171 lines, and 8,901 missed branches on covered lines;
- **(a-seasonal)** Coleslaw's events, reachable on Coleslaw and Cabbage only with a flag every shipped conf has off
  (Mice to Meet You, A Bone to Pick, Army of Obscurity, Ester's bunnies, A Lumbridge Carol): 1,173 and 354;
- **(b)** staff only: 2,656 and 775 (the staff command plugins 2,591);
- **(c)** nobody on a live conf: 559 and 158 (flags off on all four 158, 2001scape 94, Thessalia's 2021 holiday
  windows 90, OpenPK 79, `MagicalPoolCustom`'s predicate 56, pets 35, no call site 27, the harness 20).

| Theme of (a) | Lines | Branches | Largest files and quests |
|---|---:|---:|---|
| quest stages and branches | 7,271 | 4,742 | Legends Quest 1,254, Tourist Trap 939, the Dig Site 390, Murder Mystery 377, the Watchtower 313, Prince Ali Rescue 276 |
| NPC dialogue and shops | 2,321 | 1,200 | Ardougne's NPCs 246, `Certer` 152, `Bankers` 134, `IronMan` 131, `SidneySmith` 131, `ShantayPassNpcs` 109 |
| Coleslaw and Cabbage custom content | 1,225 | 520 | `CombatOdyssey` 176, `Harvesting` 139, `GrapeEmpowerment` 130, `Present` 109, `NewCookingRecipes` 104, `Superchisel` 98 |
| skills' rare branches | 1,104 | 1,039 | `AgilityShortcuts` 124, `Smithing` 118, `Herblaw` 110, `Crafting` 107, `Smelting` 78, `Fishing` 72 |
| minigames | 1,040 | 365 | `MageArena` 192, `GnomeRestaurant` 120, `GnomeBall` 111, `TrawlerCatch` 79, `GnomeBar` 65, `GnomeNpcs` 63 |
| doors, ladders, banks and other defaults | 710 | 701 | `DoorAction` 246, `Cannon` 52, `Default` 47, `Ladders` 30, `StrangeBarrels` 28, `Bones` 26 |
| item actions | 318 | 198 | `InvAction` 61, `Eating` 57, `InvItemPoisoning` 35, `SeersPartyChest` 34, `ArravInvUseOnPlayer` 28 |
| player commands | 182 | 136 | `RegularPlayer` 182 |

**Why (a) was left.** Reading the plan against what stayed unrun: a quest section's pack was the file's first 28
items, so a branch on an item past them never had it; a talk case at a quest stage walked its menus two runs,
which on Preservation left 3,083 paths in 1,011 cases; `bound` engaged each boundary from its first engage tile
only, the near side of every door; the bot's item command packet always sent command 0; and the use pairs that
live in enums (`DrinkMix`, `GnomeCook`) were never extracted, so the gnome cocktails and dishes had no cases.

**Built:**

- **The bot's packets** for the in-game security screens (the password change, opcode 25; the recovery questions
  and contact details screens, 197 and 247; their sets, 208 and 253; cancel, 196), framed as
  `PayloadCustomParser` reads them, and an item command by its index (opcode 90 with its index).
- **Five plan sections**, appended after the round-three plan so its chunks keep their numbers:

  | Section | Cases (Uranium data / Coleslaw data) | Chunks | What |
  |---|---:|---:|---|
  | `deep` | 4,565 / 4,572 | 20 | the 126 plugins with 30 or more (a) lines that read a quest stage: at each stage, their NPCs, NPC commands, scenery and boundaries with an empty pack, and with each further slice of the file's items |
  | `deeptalk` | 1,011 / 782 | 28 / 22 | the talk cases round three's live-conf recordings cut short with paths left (by label, from its TSVs), walked again to 16 runs, those of the `talk` section to 40 |
  | `npcitems` | 181 | 5 | every NPC of a talk plugin that reads no quest stage, with each slice of its file's items, 16 runs |
  | `invcmd` | 42 | 1 | each command of every item listing more than one, by index, with no cache keys and with those of the plugins naming the item |
  | `sides` | 470 | 2 | every boundary with a verb from each engage tile but the first, at stats 99 and 1 |

- **`ContentFlows`**, four flows `MultiClientExplorerIT` and its conf subclasses run as round four's are:

  | Flow | Steps |
  |---|---|
  | `methods` | a banker's menu held past its timeout, then b talks to the banker; the security screens: a password changed wrong and right and back, the recovery questions set, the contact details set with a bad email, set, and refused within 24 hours; both furnaces (Shilo's and the one nearest Lumbridge) used from every tile within three; on the custom-sprite confs, chaos druids killed wearing the herbalist's crown and then the crown of the occult with their charge counts, until the last charge; a batch of fish netted wearing the crown of mimicry with an aggressive bat spawned beside the fisher; on the ironman confs, a hardcore ironman killed by a black knight |
  | `gnome` | Aluft's nine jobs and Blurberry's five past their tutorials, each delivered with its items, the last of each past 250 jobs done; every cocktail by its guide's steps, the oven included; a wrong step, a second cocktail started, a pour with no glass and with an empty shaker; every dish by Aluft's book; dough moulded at cooking 1, and holding an unfinished dish |
  | `magearena` | Kolodion at magic 1, then his menus walked to the duel; the human form fought until it casts, b refused its fight; each later form continued from the cache; the battle mages attacked and cast at before and after the duel; through the gate in training beside each battle mage; the barrier both ways, permitted and not, with and without a weapon; each god's stone before a cape, with one and after; a cape dropped and taken again holding another |
  | `custom` | presents used on b (no equipment tab) or opened by an ironman (two packs); grapes blessed and cursed in each monastery and outside both, below the level, without the robes and without prayer; blessed and cursed grapes made into wine at cooking 1 and 99; every harvesting spot clipped at harvesting 99 and 1, with the cape and the crown of the items |

- **The ironman flow** cancels a bank PIN screen its option opens. Round four's left the screen open:
  `showbankpin` waits for `bank_pin_entered` (Functions.java:739-754 at `273e630b6`), the script holds the player
  busy for good, and every later action of that player is dropped: an attack (AttackHandler.java:37), a walk
  with no menu open (WalkRequest.java:24), a logout (Player.java:818-828). So the hardcore ironman's attack on the
  black knight never reached the knight, and the fight never started.

**The 16 methods** round four left unrun and judged (a) (the corpus's `methods.tsv` has each with its lines). Ten now
run: the crowns' bone and herb tiers and the unholy symbol mould's roll (chaos druids killed wearing the herbalist's
crown and the crown of the occult with their charge counts, Coleslaw and Cabbage); the crown of mimicry's dodge
(`getBatch`, an aggressive bat beside a player netting fish in a batch); the hardcore ironman's demotion at death
(Coleslaw and Cabbage, now that the ironman flow cancels the PIN screen); the four security-screen flags, on all four
confs; and `setMultiEndedEarly` (b talking to a banker whose menu a has held past its timeout). Six do not:

- `withinRange90Deg`, both overloads: unreachable. The furnace checks call it only after `withinRange(obj, r)` fails
  (Crafting.java:183, :188; Smelting.java:179, :184), and that overload measures from the furnace's closest tile
  (Entity.java:54-55), while a use runs only from a tile beside the footprint (Mob.java:197-213). The flow used
  Shilo's furnace and the one nearest Lumbridge from every tile within three.
- `normalizeFloor`: (c), the party experience share, with `want_party_xp_share` off on all four (Player.java:1833,
  :1844).
- `setHideOnline`: (c) for the custom client, whose privacy packet has no hide-online byte
  (PayloadCustomParser.java:833-839, PrivacySettingHandler.java:17, PlayerSettings.java:45-47 and :63-66).
- `isUsingAndroidClient`: (c). It is past "Err, are you sure?" in the PIN opt-out, which only the bankers offer, and
  only with bank PINs on and custom sprites off (Bankers.java:144, Functions.java:992-1011); no live conf has both.
- `updateWornItems(int, AppearanceId)`: (b), reached only by the moderators' `::morph` (PlayerModerator.java:40-41,
  :73, :1256-1278); round four's table named the wrong callers.

**Left out:**

- The login protocol's registration and recovery requests, still without bot packets (round four's theme 2; the
  in-game security screens now have theirs).
- Coleslaw's seasonal events, (a-seasonal): their flags are off in every shipped conf, so they need a conf overlay.
- `deep` revisits only the 126 plugins with 30 or more (a) lines, and `deeptalk` only the talk cases round three's
  live-conf recordings left with paths.

### Round five, recorded

Reference `b62470c93`, as rounds two to four. 126 files, 863,666 ticks, 1,531.9 MB raw, 793.1 MB stored. The plan
sections ran on the live conf of each world's data that round three recorded (Preservation for Uranium's data,
Cabbage for Coleslaw's), `deep` on both, `sides` on Uranium and Coleslaw. Ticks, and files in brackets:

| | Uranium | Preservation | Coleslaw | Cabbage |
|---|---:|---:|---:|---:|
| `ironman` | 186 (1) | 187 (1) | 258 (1) | 256 (1) |
| `methods` | 778 (1) | 772 (1) | 4,695 (1) | 4,809 (1) |
| `gnome` | 1,376 (1) | 1,385 (1) | 1,270 (1) | 1,269 (1) |
| `magearena` | 1,760 (1) | 1,760 (1) | 1,546 (1) | 1,546 (1) |
| `custom` | 610 (1) | 596 (1) | 893 (1) | 1,000 (1) |
| `deep` | – | 95,500 (20) | – | 105,000 (20) |
| `deeptalk` | – | 304,460 (28) | – | 275,060 (22) |
| `npcitems` | – | 21,821 (5) | – | 21,724 (5) |
| `invcmd` | – | 340 (1) | – | 1,732 (1) |
| `sides` | 5,480 (2) | – | 5,597 (2) | – |
| total | 10,190 (7) | 426,821 (59) | 14,259 (7) | 412,396 (53) |

- **Checks:** 14 of 14 came: the hardcore ironman dies, in `ironman` on all four confs and in `methods` on Coleslaw
  and Cabbage. `gnome`, `magearena` and `custom` wait on nothing they name.
- **Three plan chunks lost their connection** when the shared machine stalled a tick past the bot's read timeout
  (Cabbage's `deep-011` and `deep-017`, Preservation's `deeptalk-004`; "3 cases in a row failed", the bot
  OFFLINE). Each was recorded again in a JVM of its own and its partial file dropped. No other case failed.
- **Runs and code** (the README maps each run directory to its classpath copy): the plan sections ran from a copy
  taken before `sides` was added, whose plan is a prefix of `165f226e4`'s (the plan dumps compared); the first run
  of the flows from `165f226e4`'s tree before its last two `ContentFlows` changes; Coleslaw's and Cabbage's
  `methods` and `gnome` again from `29618c24e`. That commit moves the bot, keeping its state, to the closest engage
  tile of an NPC out of reach, as the driver does: Blurberry had wandered behind his bar, and the talk's own walk
  stopped at the counter. And it nets fish for the crown of mimicry, the bat spawned beside the fisher: the aggro
  range is 1 on every live conf (NpcBehavior.java:62), and a tree falls after one log, ending the batch. The first
  run's files of those two flows on those two confs are dropped.

**Self-replay against `b62470c93.jar` itself:** all 126 CLEAN twice, SAVED compared, determinism mode: once under
JaCoCo and once with `--no-dump`, on the raw copies, two at a time. No index line has an ASYNC, unscoped,
client-paced, wall-clock or truncated record; Cabbage's `npcitems-001` ends with `explorer1` still online and
compares clean all the same.

### Round five, coverage

JaCoCo on every file's self-replay, unioned line by line with round four's union, as before.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round four's union | 58.7% (33,344 of 56,798) | 47.0% | 73.1% (50,459 of 69,018) | 58.8% |
| + round five | **59.7%** (33,895) | 47.8% | **77.3%** (53,369) | 62.9% |

Round five alone runs 43.3% of core and 34.8% of content. Of the 2,910 content lines it adds, the flows alone add
726, `sides` alone 54, and the other four sections alone 2,176 (the parts overlap a little). By theme of (a)
(uncovered lines, and missed branches on covered lines):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 7,271 | 5,882 | 4,742 | 4,591 | Legends Quest 979, Tourist Trap 858, the Dig Site 354, the Watchtower 242, Murder Mystery 236 |
| NPC dialogue and shops | 2,321 | 1,712 | 1,200 | 1,219 | Ardougne's NPCs 165, `Bankers` 132, `IronMan` 112, `SidneySmith` 112, `ShantayPassNpcs` 109 |
| skills' rare branches | 1,104 | 1,101 | 1,039 | 1,038 | `AgilityShortcuts` 124, `Smithing` 118, `Herblaw` 110, `Crafting` 106, `Smelting` 78 |
| Coleslaw and Cabbage custom content | 1,225 | 893 | 520 | 523 | `CombatOdyssey` 176, `NewCookingRecipes` 104, `Superchisel` 98, `Harvesting` 83, `Santa` 78 |
| doors, ladders, banks and other defaults | 710 | 682 | 701 | 701 | `DoorAction` 218, `Cannon` 52, `Default` 47, `Ladders` 30, `StrangeBarrels` 28 |
| minigames | 1,040 | 574 | 365 | 391 | `GnomeBall` 111, `TrawlerCatch` 79, `GnomeNpcs` 55, `KittenMessageSolver` 50, `MageArena` 50 |
| item actions | 318 | 318 | 198 | 198 | `InvAction` 61, `Eating` 57, `InvItemPoisoning` 35, `SeersPartyChest` 34, `ArravInvUseOnPlayer` 28 |
| player commands | 182 | 182 | 136 | 136 | `RegularPlayer` 182 |
| (a) in all | 14,171 | **11,344** | 8,901 | 8,797 | |

(a-seasonal) went from 1,173 to 1,144, (b) from 2,656 to 2,645 and (c) from 559 to 516. Those runs say where the
rules are loose: 43 of the (c) lines were 2001scape's `retro/npcs/Guide.java`, whose talk predicate names the
guides with no conf check (Guide.java:419-420), so it is (a) on every conf; 29 seasonal ones were A Bone to Pick's
heckle at a kill and Mice to Meet You's `Death`, which a path rule calls seasonal and which run without the
events' flags; 11 were staff branches (`CombatOdyssey`'s `isAdmin()` path, `Reldo`'s), run by Admin test
accounts.

The files that gained most: `MageArena` 63.2% to 90.4% (+142 lines), `MurderMystery` +141, `GrapeEmpowerment` 4.4%
to 94.9% (+123), `LegendsQuestGujuo` +120, `GnomeRestaurant` 72.5% to 98.4% (+113), `PrinceAliRescue` +99,
`DemonSlayer` +91, `Present` +83, `TouristTrap` and `Jungle_Potion` +81 each, `LegendsQuestUngadulu` +72,
`ItemDurability` 43.1% to 100% (+70, the item commands), `WatchTowerDialogues` +66, `Harvesting` +56, `Certer`
+54, `Apothecary` 71.6% to 95.8%; the gnome bar's `GnomeBar`, `DrinkMixing`, `GnomeCooking` and `GnomeBartending`
to 96% and more. In core, the security screens' requests (`SecuritySettingsHandler` 1.9% to 65.0%,
`PasswordChangeRequest` 0% to 83.3%, `RecoveryChangeRequest` 0% to 75.0%, `SecurityChangeLog` 0% to 73.5%, and
their queries in `MySqlGameDatabase`, +79), `EnchantedCrowns` 12.4% to 59.1% and `NpcBehavior` 66.8% to 88.8%.

**What (a) has left:**

- Quests, 5,882 lines, half of it: Legends Quest's files 979, Tourist Trap's 858, the Dig Site's 354, the
  Watchtower's 242, Murder Mystery 236. Which state each of their branches reads is not yet sorted out.
- The skills' rare branches (1,101) and the item actions (318) moved by three lines and none: no section aims at
  them.
- `RegularPlayer` (182): the kill list's query (27 lines), the client version and language commands (20 and 15),
  the party and clan messages, the events' and the minigame log's queries.
- `CombatOdyssey` (176): Sir Radimus's dialogue by intro stage (73), the way to a tier master (22) and the rewards
  (12), the odyssey from its start to its end, a flow of its own; and its developer options (33), staff only
  (`isMod()` and `isDev()`, CombatOdyssey.java:390-391, :515), which the ranking's staff checks miss.
- `DoorAction` (218): the wall doors 132, the gates 37, the object doors 23; `sides` took it from 246.

**The methods no recording ran:** 86 of the 96 round four left (the corpus's `methods-unrun-after.txt`); the ten
above are the difference.

**fastrsc** replays the corpus in `content-port.md` §7.5, "Round five": 118 of 126 clean at `130854e`'s jar; the 8
others stop at three things not built (the god spells' scenery event, the skill cape rolls, the ironman screen).

### Round five (clients): the explorer as authentic clients

Every recording before this round but the 49 to 131 translated IT sessions of each authentic family speaks the custom
protocol, so the authentic families' parsers, generators and view generators were proven on what those IT sessions do.
Round five translates the explorer's Uranium and Preservation files, the worlds authentic clients play, into what a
client of revision 235 and of 203 sends (`tools/rerecord`, as the `b62470c93-rev<N>` corpora were made), and has the
reference record them at `session_id_sender_timer` 640. fastrsc branch `explorer235`; corpora
`fastrsc-corpus/b62470c93-0cec610-explorer-rev235/` and `b62470c93-435879b-explorer-rev203/` (READMEs beside the files).

- **Sources:** round two's 89 Uranium chunks; round three's 91 Preservation chunks, Uranium's and Preservation's `kill`
  and `stats` chunks and both confs' 15 flows: 213 files, 800,937 ticks. Round four's flows are not among them.
- **Dropped,** counted per file (each corpus's README): the config request (19, before the login, 253), the custom
  client's interface options (199, the clan, party and points flows, 256), its second NPC command (203, `opnpc-001`,
  60), its delayed ignore (194, 2), and for 235 the `social` flow's empty friend name, which 235's first decode refuses
  (2). Every command translates, `::testreset` among them: both families have the command opcode, and the handlers read
  the client only to answer it.
- **Followed:** `tools/rerecord`'s `Cases` splits each connection into the explorer's runs (a `::testreset` each, or a
  command in a command chunk) and `Reach` counts each run's menus and server messages against its source's. As 235,
  48,193 of the plan's 48,304 cases reached the world and 48,190 followed their source; 51 were lost in translation
  (the second NPC command) and the source sent nothing for 60 (`::b`). As 203, 47,853 followed: the player joins two
  ticks after its source (below). No chunk wanted splitting: each case starts from a `::testreset`, so a run that
  differs does not carry into the next.
- **The 203 login waits two ticks** for its session id. `tools/rerecord` now holds the rest of the session to its
  source's ticks (`435879b`): moving the whole session two ticks, as `-rev203` was made, put every packet two ticks
  late against the world (an NPC's walk, a dialogue's delays), and of `cachestage-001`'s 209 runs 22 differed from
  their source, 8 now; the two ticks the player joins late still move the world's draws against its own. In `social`
  they also put explorerc's logout 3 ticks after its load, inside upstream's 3 s after a load (Player.java:135,
  :831-834): the reference refuses it, and c's relogin is answered 4.

**Replayed** (`rrec verify --fresh-loaders --jobs 2`; a run stopped by the harness's 10 s tick watchdog on the
saturated box was run once more at `--tick-timeout 60000`):

| Corpus | Reference, JaCoCo | Reference again | fastrsc `main` `9b2e089` |
|---|---:|---:|---:|
| `-explorer-rev235` | 213/213 (4 on the retry) | 213/213, the recompressed files (4 on the retry) | 213/213 |
| `-explorer-rev203` | 213/213 | 213/213, the recompressed files | 211/213 (`social` on both confs) |

Every clean file SAVED compared. fastrsc replays every 235 file clean, the flows among them. Both 203 `social` files
stop at tick 40: a private message the server refuses, from a client of 204 or below, is answered "@cya@<name> is offline
or has privacy mode enabled" (GameStateUpdater.java:1345-1346, :1359-1363), which fastrsc does not send
(`content-port.md` §7.5, "Round five, the 235 and 203 clients").

**Upstream met:** a 233-to-235 client in the appearance screen is sent only the keepalive and skips `updateTimeouts`
(GameStateUpdater.java:63-76), so it is never logged out for standing still or for silence, nor autosaved
(:105-134). In `other-2` the custom-client b is timed out at tick 1012 and its relogin joins; the 235 b stays and
its relogin is answered 4. fastrsc reproduces it; it is player handling, so to be fixed (upstream-bugs U122).

### Round five (clients), coverage

JaCoCo on the first reference replay (`com.openrsc.*`, against `b62470c93`'s classes) and on the fastrsc replay
(`fastrsc.server.*`, against `9b2e089`'s fat jar), beside a baseline of the 677 files of the translated corpora before
this round (`-rev38` to `-rev235` and `-rev235-stock`), replayed the same way on the same jars.

| | Lines, baseline | + 235 | Branches, baseline | + 235 |
|---|---:|---:|---:|---:|
| reference `Payload235Generator` | 78.9% (363 of 460) | 92.6% (426) | 69.0% | 80.4% |
| reference `Payload235Parser` | 56.0% (290 of 518) | 71.6% (371) | 41.5% | 56.6% |
| fastrsc `protocol.rev235` | 73.2% (443 of 605) | 84.6% (512) | 56.8% | 69.5% |
| fastrsc `protocol` (shared layer) | 83.6% (883 of 1,056) | 86.2% (910) | 77.1% | 78.7% |

| | Lines, baseline | + 203 | Branches, baseline | + 203 |
|---|---:|---:|---:|---:|
| reference `Payload203Generator` | 81.5% (357 of 438) | 93.6% (410) | 68.6% | 81.1% |
| reference `Payload203Parser` | 60.8% (259 of 426) | 73.0% (311) | 38.0% | 53.0% |
| fastrsc `protocol.rev203` | 85.3% (707 of 829) | 93.0% (771) | 65.0% | 78.7% |
| fastrsc `protocol` (shared layer), with 235 and 203 | 83.6% (883 of 1,056) | 86.5% (913) | 77.1% | 79.0% |

- By fastrsc class: `rev235.Generator` 73.7% to 86.4%, `ViewGenerator` 83.4% to 98.3%, `Validity` 61.5% to 73.1%,
  `Parser` 54.5% to 63.6%; `rev203.Generator` 78.6% to 88.8%, `ViewGenerator` 83.5% to 97.9%, `Parser` 60.2% to 74.8%.
- The 235 files alone run 92.2% of `Payload235Generator` but only 56.0% of `Payload235Parser`, the same share as the IT
  sessions: their parser cases (the bank, spells, equipment, prayers, shop buys) and the explorer's (duels, friends,
  ignores, private messages, abuse reports, items on NPCs, the second boundary command) are mostly apart.
- **The reference's whole core,** as round four's line union of every custom-protocol corpus: 58.7% of lines
  (33,344 of 56,798); with the translated corpora before this round 69.5% (39,484), the legacy generators and parsers
  (`net/rsc/generators/impl` 17.4% to 85.5%, `parsers/impl` 12.6% to 62.0%) and the logins (`login` 32.6% to 52.4%);
  with the 235 files 69.9% (39,707); with the 203 files too 70.1% (39,828), 344 lines over the translated corpora:
  `generators/impl` 85.5% to 88.6%, `parsers/impl` 62.0% to 65.2%, and the core they call (`(root)`, `net/rsc`,
  `util/rsc`).
- The 203 files alone run 92.5% of `Payload203Generator` and 61.3% of `Payload203Parser`. 196 to 202 share 203's layer
  in fastrsc; their own reference classes hold only their maps and the cases they change, which no file of the round
  runs.

**Left open:** 177 (115 to 177's layer) and 69. `tools/rerecord`'s `Survey` translates the same 213 sources with no
server: 177 drops what 203 does (571), and 69 drops 369 more, the packets 69's map lacks (the NPC command 202, the bank close 212,
the sleep word 45, the duel's packets, the second trade acceptance 104, the abuse report 206, spells of no 69 book).
The surveys are in the 235 corpus's `tools/`.

### Round six: aimed at the conditions, and more than one player

Round six aims the explorer at the conditions round five's unrun content lines sit under, plays the Combat
Odyssey's tiers in order, has staff end other players' sessions and leaves trades and duels by a logout, plays the
Fishing Trawler and gnome ball with two players, sends the login protocol's registration, forgotten-password and
recovery requests, walks the clan, party and auction house refusals, and turns Coleslaw's seasonal events on under
a conf overlay. Bot commits `d99f98fec`, `1b8b9263a`, `bf894aa98`, `012c2bc4e`, `1847d0aad` and `3b0acdf92` on the
worktree's branch; corpus `fastrsc-corpus/b62470c93-3b0acdf92-explorer6/` (README beside the files).

**Ranked again.** `classify6.py` (the corpus's `tools/`) sorts round five's union as `classify5.py` did, with three
corrections to `gates.py`, which reads the conditions: a statement after a `case` label keeps its switch's condition
and a new label starts its guards afresh; an `if` block that ends in a `return` is a guard (it was only when the
return was its whole body); string literals keep their text, cache keys among them. 2001scape's `Guide.java` is (a),
as round five found. (a) is 11,377 lines and 8,809 missed branches on covered lines; (a-seasonal) 1,144 and 352,
(b) 2,645 and 774, (c) 483 and 120.

**Built:**

- **The aim section** (`ExplorerPlan`, after round five's sections, so their chunks keep their numbers).
  `aim6.py` (offline, in the corpus's `tools/`) reads, for each (a) line, the conditions enclosing it and those of
  every call site of its private method, and turns what they compare into a fixture: quest stages, cache keys (of
  the type they are read as), items held and their count, items worn, skill levels, fatigue, the player's or the
  target's tile, a repeat where a random draw decides, and the NPC, scenery or item ids the conditions or the call
  sites name. One row per plugin handler and fixture, weighted by the lines it aims at: 4,768 rows over 22,638
  weighted lines; the 1,998 with a fixture and two lines or more are the resource `explorer-aim.tsv`. A row fires
  its handler (talk, the NPC commands, attack and kill, the scenery and boundary verbs and uses, item uses and
  commands, wear, drop, take) on the ids it names, or on 16 of those its predicate names; a talk walks its menus to
  12 runs, and a row that compares tiles adds four more engage tiles. `DoorAction` and `Ladders`, not plugins, are
  reached through the scenery and boundary handlers. Preservation 25 chunks and 3,834 cases, Cabbage 24 and 3,628.
- **The take trigger** (`TakeObj`), which the explorer had none of: the player put on a ground spawn of an item the
  predicate names, and the item taken when it lies there.
- **The season section,** for `SeasonalCoverageExplorerIT`: Cabbage with `a_bone_to_pick`, `a_lumbridge_carol`,
  `army_of_obscurity`, `esters_bunnies` and `mice_to_meet_you` on (`@ExplorerConf(overlay = …)`). Each event
  plugin's targets with an empty pack and with each slice of its items, at each value its int cache keys are
  compared with, and 160 aim rows for (a-seasonal), made from what the round's other files left unrun: the events
  keep their stages in int cache keys compared with another class's constants (`MiceQuestStates`), so `aim6.py
  --season` resolves the plugins' unique constants and reads the conditions of lines a path rule sorted. 4
  chunks, 475 cases.
- **`ReachFlows`**, six flows `MultiClientExplorerIT` and its conf subclasses run:

  | Flow | Steps |
  |---|---|
  | `odyssey` | Radimus before the odyssey; the Legends' Guild stairs that bring Biggum; each of the 14 tiers from its master in turn, Biggum asked, one kill completing its last task (the earlier ones set in the cache, which holds the odyssey's whole state); Radimus's reward, then the odyssey again; Biggum dropped, and recovered at Radimus and on the stairs (Coleslaw and Cabbage) |
  | `sessions` | an ordinary player kicked, then kicks naming nobody and oneself; banned for 5 minutes, for good and by default, each refused at login, unbanned and back in; a staff member of a higher rank refused a ban and a kick; a trade left by a logout on each screen, a staked duel on each screen and in its fight |
  | `trawler` | Murphy's menus; a trip with both players aboard, one filling leaks, both bailing and inspecting the net; a trip left to sink, b logging out aboard; the catch inspected at fishing levels around each fish's and, where the conf has it, with the fishing cape |
  | `gnomeball` | throws from across the pitch and from the inner zones until goals come, five in a row; a ball taken from the ground holding one and none; a pass to b; the pitch's gate |
  | `login` | the custom protocol's registration (login opcode 2): a name taken, too short, too long, reserved, a bad password, a bad e-mail, two good ones; recovery questions set in game; forgotten-password requests (4) and recovery attempts (8) refused: for nobody, for an account without questions, with wrong answers, with a short password; then, last, the questions of an account that has them for a forgotten password and recoveries that succeed, the first with the account online |
  | `social2` | the clan and party invitations' refusals (pending, in another clan or party, blocking, oneself, the wilderness, ignored either way); the auction house's: coins, an untradeable, a price and an amount of 0, more than held, one's own lot, none, more than left, too few coins; a lot bought into a full pack, cancelled by another player and by its seller with a full pack (Coleslaw and Cabbage) |

- **The harness:** a fixture the server refuses (an item the conf will not let the bot wear) fails its case but no
  longer counts toward the three failures in a row that end a chunk as a lost connection.

**Left out:** a trawler trip brought home: both trips sink, the second on purpose, since the bots fill only the
leaks beside the tile Murphy puts them on (round seven walks them to the rest and brings two trips home); the
catch's own code (`TrawlerCatch`) runs from its cache key. And the recovery questions' paths past a recovery that
succeeds, which fastrsc does not have (below).

### Round six, recorded

Reference `b62470c93`, as rounds two to five. 77 files, 368,635 ticks, 636.2 MB raw, 314.8 MB stored. Ticks, and
files in brackets:

| | Uranium | Preservation | Coleslaw | Cabbage |
|---|---:|---:|---:|---:|
| `odyssey` | 0 (1) | 0 (1) | 4,183 (1) | 4,160 (1) |
| `sessions` | 611 (1) | 611 (1) | 620 (1) | 617 (1) |
| `trawler` | 1,245 (1) | 1,243 (1) | 1,170 (1) | 1,179 (1) |
| `gnomeball` | 2,282 (1) | 2,279 (1) | 3,862 (1) | 2,497 (1) |
| `login` | 216 (1) | 217 (1) | 218 (1) | 218 (1) |
| `social2` | 0 (1) | 0 (1) | 234 (1) | 234 (1) |
| `aim` | – | 162,306 (25) | – | 151,786 (24) |
| `season` | – | – | – | 26,647 (4) |
| total | 4,354 (6) | 166,656 (31) | 10,287 (6) | 187,338 (34) |

- **Checks:** 26 of 26 came: `sessions`' trade and duel screens on all four confs, `social2`'s auction house on
  Coleslaw and Cabbage. `odyssey` and `social2` find their flags off on Uranium and Preservation and stop at once.
- **Recorded again:** three of Preservation's `aim` chunks, which three refused fixtures in a row had ended (worn
  items only Coleslaw's data has), after the harness change above; Uranium's and Preservation's `trawler`, whose
  fishing cape `restrict_item_id` 1289 refuses (`bf894aa98` leaves it out there); and `season`, once its aim rows
  set the events' stages (`012c2bc4e`; the first run's three chunks are superseded); and `login` on all four confs,
  with what only an account with recovery questions is answered moved after the refusals, so that fastrsc, which
  recovers no password, checks the refusals before it stops (`3b0acdf92`). The partial and superseded files are
  dropped.
- **Self-replay against `b62470c93.jar` itself:** all 77 CLEAN twice, SAVED compared, determinism mode: once under
  JaCoCo and once with `--no-dump`, on the raw copies, with `--fresh-loaders`, two at a time. No index line has an
  ASYNC, unscoped, client-paced, wall-clock or truncated record.
- **Upstream exceptions** the reference logged (`exc6.py`): U150 in every `gnomeball` (4 to 37 a game), U151 in
  every `login`, U152 in two `aim` chunks, U132's Ungadulu NPE in `aim` chunks on both confs, and "bound must be
  positive" from a City Guard's roam in Cabbage's `aim-004` (as round five's: the harness's teleport dragged the
  guard, fighting, out of its roam area). U153 logs nothing: every `login` shows it as a recovery that succeeds.

### Round six, coverage

JaCoCo on every file's self-replay, unioned line by line with round five's union, as before.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round five's union | 59.7% (33,895 of 56,798) | 47.8% | 77.3% (53,369 of 69,018) | 62.9% |
| + round six | **60.1%** (34,153) | 48.2% | **81.4%** (56,154) | 65.7% |

Round six alone runs 45.4% of core and 32.3% of content. Over round five's union, `aim` alone adds 2,188 content
lines, the flows 446 (and 245 of the 258 core lines) and `season` 186; together 2,785. By theme (uncovered lines,
and missed branches on covered lines):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 5,882 | 4,256 | 4,591 | 4,540 | Tourist Trap 744, Legends Quest 685, the Dig Site 334, Jungle Potion 187, Murder Mystery 162 |
| NPC dialogue and shops | 1,745 | 1,499 | 1,231 | 1,211 | `Bankers` 132, `IronMan` 112, `SidneySmith` 112, Ardougne's NPCs 102, `Certer` 98 |
| skills' rare branches | 1,101 | 958 | 1,038 | 993 | `Smithing` 118, `Crafting` 103, `Herblaw` 94, `Smelting` 78, `Fishing` 72 |
| Coleslaw and Cabbage custom content | 893 | 708 | 523 | 528 | `NewCookingRecipes` 96, `Superchisel` 93, `Harvesting` 83, `CombatOdyssey` 74, `Santa` 64 |
| doors, ladders, banks and other defaults | 682 | 550 | 701 | 680 | `DoorAction` 135, `Default` 47, `Cannon` 46, `StrangeBarrels` 28, `Bones` 26 |
| minigames | 574 | 330 | 391 | 354 | `KittenMessageSolver` 50, `MageArena` 50, `KittenToCat` 49, `GnomeNpcs` 31, `KittenIndicator` 24 |
| item actions | 318 | 314 | 198 | 192 | `Eating` 57, `InvAction` 57, `InvItemPoisoning` 35, `SeersPartyChest` 34, `ArravInvUseOnPlayer` 28 |
| player commands | 182 | 179 | 136 | 136 | `RegularPlayer` 179 |
| (a) in all | 11,377 | **8,794** | 8,809 | 8,634 | |

(a-seasonal) went from 1,144 to 963 (Ester 129 to 70, Witches' Potion's event lines 34 to 6; Eak the Mouse 353 to
321), (b) from 2,645 to 2,624 (`Moderator`'s kick and ban, 432 to 411) and (c) stayed 483.

The files that gained most: `HazeelCult` 72.5% to 91.1% (+151 lines), `GnomeBall` 24.0% to 93.8% (+102),
`CombatOdyssey` 50.7% to 74.1% (+102), `PeelingTheOnion` +86, `DemonSlayer` +85, `DoorAction` 75.2% to 84.5%
(+83), `TrawlerCatch` 21.8% to 100% (+79), `AgilityShortcuts` +77, `LegendsQuestEchnedZekin` +75,
`MurderMystery` +74, `Tourist_Trap_Mechanism` and `LegendsQuestUngadulu` +63 each, `Ester` +59. In core,
`RecoveryAttemptRequest` 0% to 93.9% (+77), `LoginPacketHandler` 19.7% to 26.8% (+42) and its queries in
`MySqlGameDatabase` (+31), `CharacterCreateRequest` +18, `FishingTrawler` 79.8% to 84.6%, `PartyInvite` and
`ClanInvite` +12 and +8, `SecurityChangeLog` 73.5% to 97.1%.

**What (a) has left:**

- Quests, 4,256 lines: Tourist Trap's files 744 (`TouristTrap` alone 567), Legends Quest's 685, the Dig Site's
  334. What they read is past what `aim6.py` turns into a fixture: menu choices several deep (`cID`, `menu` and
  their kin, the locals `multi` returns), places (`inTouristTrapCave()`, `getY() >= 735`), equipment by slot, and
  a fight the plugin handles (`tryToAttackMercenarys`).
- The skills (958) and the item actions (314): ranges of level and of count, and items the conditions name only
  through a helper.
- `RegularPlayer` (179) as round five left it; `CombatOdyssey` (74), 33 of them its developer options, staff only
  (round five).
- `DoorAction` (135): the wall doors 67, the object doors 23, the gates 21, whose branches read which side the player
  stands on (`getX()` and `getY()` against a bound), then a quest stage or an item.
- Eak the Mouse (321, a-seasonal): his uses on items and NPCs at each stage of Mice to Meet You; the rows set the
  stage but not the item each use compares with.

**fastrsc** replays the corpus in `content-port.md` §7.5, "Round six": 73 of 77 clean at `2612b6e`'s jar; the 4
others are `login`, which stops by design where the reference answers a forgotten password with the account's
recovery questions (no password recovery, design §2), after every refusal. At `9cd57d6` (`main`, after `upfixes`)
66 of 77: seven more stop where `upfixes`' fixes change what the player is sent, by design: U132's flame wall in
Preservation's `aim-001` and `aim-002` and Cabbage's `aim-003`, `aim-012` and `aim-021`, and U72's party join line
in `social2` on Coleslaw and Cabbage. At `4a25f3e` (after `upfixes2`) 63 of 77: `aim-021` on Preservation too
(U152's take) and `season-002` and `season-004` on Cabbage (U155's stage), by design (`content-port.md` §7.5).

### Round seven: menus, places, the events' uses, and a trawler trip home

Round seven aims the explorer at what round six's (a) lines still sat under: menu choices several deep, the
player's place, and the seasonal events' uses on items and NPCs; and brings Fishing Trawler trips home. Bot commits
`e0e4e368b`, `7dda6a1c2` and `bb2851eef` on the worktree's branch; corpus
`fastrsc-corpus/b62470c93-bb2851eef-explorer7/` (README beside the files).

**Built:**

- **`aim7.py`** (the corpus's `tools/`), `aim6.py` reading more:
  - a menu choice: a local a `multi(...)` call assigns, compared with an index or switched on, becomes the text of
    that option (letters and digits, lower case), which the driver answers first, past the walk's path (the path's
    own options, and option 0 where neither names one, as before);
  - a dialogue method's parameter compared with a constant (Tourist Trap's `cID == Mercenary.PLACE_START` and its
    kin) takes the conditions, menus included, of the call that passes that constant, up to three calls up;
  - the player's x or y against a bound, and `Point`'s named areas (`inTouristTrapCave()`, `onTutorialIsland()` and
    the rest, by their first `inBounds`), become bounds on the player's tile;
  - a switch on `ItemId.getById(...)` names its labels' items; a helper of one player parameter that returns an
    int cache key (`getStage(player)`) is read as that key; `DoorAction.blockWallObjectAction` is reached through
    the boundary handler;
  - the season mode's constant resolution, redeclared locals and cache-key placeholders, for every row.

  Each fixture's answer sets are packed into at most three rows, one answer per menu. 4,396 rows over 17,364
  weighted lines; the resource `explorer-aim7.tsv` holds the 2,685 that aim at Tourist Trap, Legends Quest, the Dig
  Site or `DoorAction`, or at two lines or more, and 130 season rows.
- **The `aim7` and `season7` sections** (`ExplorerPlan`, after `season`, so every earlier chunk keeps its number
  and its cases: Cabbage's plan dump through `season` is byte for byte round six's). A row's answers go into the
  fixture's `Extra`; its bounds move each case to up to five of its target's engage tiles inside them, or, for an
  item or a target with none inside, to the walkable tile nearest the bounds; a use row whose items the
  predicate's pairs leave out (Eak the Mouse, used on anything, his body picking by the other's id) is made of the
  plugin's item used on each item or NPC the row names. Preservation 49 chunks and 7,946 cases (176 to 224),
  Cabbage 49 and 7,943 (169 to 217); `season7` 2 chunks (218 and 219), under `SeasonalCoverageExplorerIT`.
- **The `aim7b` section,** after `season7`: `aim7.py`, as `aim6.py` before it, fired a line reached from two
  handlers through whichever came first, so 50 of Tourist Trap's mercenary rows opened scenery instead of talking to
  the mercenary. `aim7b.py` picks the handler by the kind of id the row's conditions compare (an `NpcId`,
  `SceneryId`, `BoundaryId` or `ItemId` constant, or a receiver named for one), allows eight answer rows a fixture,
  and also reads the conditions of the enclosing blocks, the target's own id test among them, which the ranking's
  conditions leave out. 501 rows for Tourist Trap, Legends Quest, the Dig Site and `DoorAction`, made from what `aim7`
  left: Preservation 7 chunks and 506 cases (227 to 233), Cabbage 7 and 510 (220 to 226).
- **`trawlerhome`** (`ReachFlows`), two trips on each conf: alone, then with two aboard. Each bot fills the nearest
  leak no other bot has taken this tick, walking to it first, bails when none is left, and, alone, inspects the
  net every 30 ticks it has nothing to fill; the harness tops up swamp paste and rope. Then the catch is inspected
  at the net and Murphy talked to.

**Why round six's trips sank.** The server fills a leak only from beside it, and its bots never walked: they
filled the leaks within reach of the tile Murphy put them on. On the deck the walkways are the two rows the leaks
open in, and barrels block most of the middle row (Uranium's data: tiles 272, 274 and 275 of row 742 on the first
boat, 247, 249 and 250 of row 729 on the second), so the flow paths along the leak rows on the collision map,
around the leaks in view. More hands do not keep a boat afloat: the leaks per hand go up with the crew. Alone they
come one to five every 15 to 24 ticks; with two, two to six every 8 to 15; from three, four to `5 + players` every
`5 - players / 2` to 10 (`FishingTrawler.java:219-245`). In trials a crew of one kept the first boat afloat, two
sank it and came home in the second, and four sank both.

### Round seven, recorded

Reference `b62470c93`, as rounds two to six. 118 files, 1,115,730 ticks, 1,902.3 MB raw, 994.5 MB stored. Ticks,
and files in brackets:

| | Uranium | Preservation | Coleslaw | Cabbage |
|---|---:|---:|---:|---:|
| `trawlerhome` | 1,937 (1) | 1,374 (1) | 3,595 (1) | 4,152 (1) |
| `aim7` | – | 349,670 (49) | – | 403,208 (49) |
| `season7` | – | – | – | 14,559 (2) |
| `aim7b` | – | 143,037 (7) | – | 194,198 (7) |
| total | 1,937 (1) | 494,081 (57) | 3,595 (1) | 616,117 (59) |

- **The trips** (the corpus's `cases/trawlerhome.tsv`): alone, every conf's comes home, after 543 to 1,378 ticks
  (Coleslaw and Cabbage tick every 430 ms, so their 5 to 12 minutes are more ticks), the first boat afloat but on
  Preservation, where it sank 421 ticks in and the second came home. With two aboard, Uranium's and Preservation's
  first boat sinks and the second comes home (1,039 and 584 ticks). On Coleslaw and Cabbage the first boat stayed
  afloat, but the net tore and was never mended (the solo trip's tender alone inspects it), and the trip ended
  with no fish: the reference then leaves the crew aboard with no word (U154), and
  the flow stops at its 2,500 ticks.
- **Recorded again:** `season7`, once `aim7.py` read the events' stage helpers (`7dda6a1c2`; the first run's two
  chunks, from `e0e4e368b`'s rows, are superseded). Its plan's chunks 0 to 217 are the earlier plan's, byte for byte,
  as `bb2851eef`'s are through each conf's last recorded chunk.
- **Self-replay against `b62470c93.jar` itself:** all 118 CLEAN under JaCoCo and with `--no-dump`, SAVED
  compared, with `--fresh-loaders`. One known flake: Preservation's `aim7-013` talks to the Mercenary Captain at
  tick 5799 and again at 5800, while the first talk's `TouristTrap.onTalkNpc` still runs on another plugin thread
  (`PluginThread-2`, then `PluginThread-1`); one of its three plain replays diverged at 5800 on the
  `players.interaction` digest (not yet visible), the other two, its JaCoCo replay and fastrsc's are clean. The fix
  is the reference's (plan.md, "Reference fixes found by fastrsc").
- **Upstream exceptions** the reference logged (`exc6.py`): U155 twice in `season7-001` (filed this round); U76's
  roam ("bound must be positive", 292 times in four of Cabbage's `aim7` chunks, after the harness's teleport dragged
  fighting NPCs out of their roam areas) and its guard at `MageArena.java:808`; U12 (the Community Instructor's and
  Captain Rovin's menus left unanswered, 4); U131's levers (2); U132's flame wall (5); U152's staff (2).
  In `aim7b`, Tourist Trap's `mercenary_bet` read four times after the next case's reset had cleared it, while the
  bet's dialogue still ran its delays (`TouristTrap.java:393`, `:446`): the harness's, not filed. Two more come from
  states only the fixture makes and are not filed: an Auctioneer the fixture spawned on Preservation,
  which has no market (`ActionSender.java:2296`), and Eak the Mouse held without the event's key (he is untradable,
  and only the event gives him; `EakTheMouse.java:607`).

### Round seven, coverage

JaCoCo on every file's self-replay (the superseded `season7` run left out), unioned line by line with round six's
union, as before.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round six's union | 60.1% (34,153 of 56,798) | 48.2% | 81.4% (56,154 of 69,018) | 65.7% |
| + round seven | **60.2%** (34,168) | 48.3% | **83.4%** (57,566) | 67.5% |

Round seven alone runs 40.9% of core and 37.7% of content. Over round six's union, `aim7` alone adds 922 content
lines, `aim7b` 328, `season7` 287 and `trawlerhome` 9 (and 13 of the 15 core lines); together 1,412, of which
`aim7b` adds 194 over the other three. By theme (uncovered lines, and missed branches on covered lines):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 4,256 | 3,458 | 4,540 | 4,449 | Legends Quest 598, Tourist Trap 383, the Dig Site 306, Jungle Potion 187, the Grand Tree 142 |
| NPC dialogue and shops | 1,499 | 1,374 | 1,211 | 1,192 | `Bankers` 130, `IronMan` 112, `SidneySmith` 112, Ardougne's NPCs 99, `Certer` 98 |
| skills' rare branches | 958 | 909 | 993 | 973 | `Smithing` 118, `Crafting` 93, `Herblaw` 80, `Smelting` 78, `Fishing` 72 |
| Coleslaw and Cabbage custom content | 708 | 664 | 528 | 517 | `NewCookingRecipes` 96, `Superchisel` 91, `Harvesting` 83, `CombatOdyssey` 65, `Santa` 64 |
| doors, ladders, banks and other defaults | 550 | 513 | 680 | 674 | `DoorAction` 135, `Default` 47, `Cannon` 40, `Bones` 26, `HalloweenCracker` 26 |
| minigames | 330 | 301 | 354 | 349 | `KittenMessageSolver` 50, `MageArena` 50, `KittenToCat` 49, `GnomeNpcs` 31, `KittenIndicator` 24 |
| item actions | 314 | 271 | 192 | 192 | `Eating` 57, `InvItemPoisoning` 35, `SeersPartyChest` 34, `ArravInvUseOnPlayer` 28, `EventPartyChest` 26 |
| player commands | 179 | 179 | 136 | 136 | `RegularPlayer` 179 |
| (a) in all | 8,794 | **7,669** | 8,634 | 8,482 | |

(a-seasonal) went from 963 to 676 (Eak the Mouse 321 to 89, A Lumbridge Carol 79 to 54, Army of Obscurity 97 to
84, A Bone to Pick 79 to 69); (b) stayed 2,624 and (c) 483.

The files that gained most: `EakTheMouse` +232 lines, `TouristTrap` 567 to 350 (+217), `Tourist_Trap_Mechanism` 177
to 33 (+144), `PrinceAliRescue` +85, `InvAction` 57 to 14 (+43), `LegendsQuestGujuo` +38, `Guide` +31, `HazeelCult`
+26, `ShantayPassNpcs`, `InvCooking` and `ALumbridgeCarol` +25 each, `MurderMystery` +22, `DigsiteExaminer` 25 to 4.
In core, `FishingTrawler` 84.6% to 88.5% (+12: the trips home, the catch, the empty net's branch) and
`ItemActionHandler` +2.

**What (a) has left:**

- Quests, 3,458 lines. Legends Quest's 598 are mostly handlers the aim tools fire no fixture for: kills
  (`onKillNpc`, San Tojalon, Irvig Senay and Ranalph Devere at stage 8), running from a fight (`onEscapeNpc`,
  Nezikchened and the three), ranged attacks and spells on NPCs (`onPlayerRangeNpc`, `onSpellNpc`) and takes
  (`onTakeObj`); then Gujuo's menus past what a row packs (`cID == -1` with `menu` and `opt4`). The Dig Site's 306:
  items used on the Archaeological Expert (85 lines, under a switch on the item that the conditions leave out) and
  the dig areas' trowel and rock pick, which read a place helper (`getLevel1Digsite(player)` and its kin) and the
  gloves and boots worn. Tourist Trap's 383: Ana's barrel (111, `anaDialogue`), the mercenaries' fight the plugin
  handles (`tryToAttackMercenarys`, 50), and the mercenaries' and slaves' deeper menus.
- `DoorAction` (135), unchanged: its remaining branches sit under the target door's own id test, which the
  ranking's conditions leave out, so the rows cannot name the door ("Next").
- The skills (909) and the item actions (271): ranges of level and of count, and items a helper names.
- `RegularPlayer` (179), `CombatOdyssey` (65, staff options mostly) as round five left them.
- Coleslaw's seasonal events (676): Eak the Mouse's 89 are his talk once the event is over (a dated Christmas
  branch among it), two Eaks used together, a tinderbox used on him dropped, the branches where the item he is
  given is gone by the time he eats it, and his side quest's later stages, which U155's throw stops on the
  reference; then Army of Obscurity 84, Death 79, Aggie 75, Ester's bunny and Ester 70 each.

### Round eight: the fights a quest takes over, the doors by id, and the side quest past U155

Round eight aims the explorer at what round seven's (a) lines still sat under: the handlers the aim tools fired no
fixture for (a retreat from a fight, a ranged attack, a spell on an NPC, an unequip), the target's own id test,
items a use's body picks by id, the place helpers, and the seasonal events' stage locals; and records the seasonal
events on a reference with U155's fix, so Mice to Meet You's side quest plays past its first stage. Bot commits
`5755b98aa`, `ce391f0fe`, `5e5c7a8b1` and `e12bbeccd` on the worktree's branch; corpora
`fastrsc-corpus/11159a03b-5e5c7a8b1-explorer8/` and `c00cb1d4e-5e5c7a8b1-season8/` (READMEs beside the files; two
files of the first are from `e12bbeccd`, "Round eight, recorded").

**The reference.** The bot's `openrsc` submodule moved to fastrsc-reference `upfixes` (`11159a03b`, `b62470c93` with
the lockstep patches for U45, U48, U49, U53, U72, U81, U82, U103, U104 and U160), whose jar records `aim8`. `season8`
is recorded on fastrsc-reference `u155` (`c00cb1d4e`, on `upfixes`): the side quest's five stage writes keep an
`Integer` under `LOCKSTEP` (`set`, where upstream's `store` keeps a `Long` that its `getInt` throws on), each on its
own line so the two files keep their line numbers; off lockstep nothing changes (`jars/c00cb1d4e.jar`, built as
`upstream-tracking.md` §3.2 step 6 says; it differs from `11159a03b.jar` in the two plugin classes and the commit
stamp only). The plugin sources of both are `b62470c93`'s line for line, so the content union is by line as before;
five core files differ (`upfixes`' patches), whose lines union by number all the same.

**Built:**

- **`aim8.py`** (the corpus's `tools/`), `aim7b.py` reading more:
  - the fights a handler takes over are handlers too: `onEscapeNpc`, `onPlayerRangeNpc`, `onSpellNpc`, and the
    unequip trigger `onRemoveObj`;
  - every row's conditions are its enclosing blocks, the target's own id test among them, and the ranking's `why`
    together (`aim7b.py --blocks` kept the first and dropped the second, and with it a private method's call sites);
  - a method reached only from another file's static call takes that call site's conditions (Legends Quest's
    `demonFight`, from the three heroes' kills at stage 8);
  - a boolean helper of one player parameter whose body is one return is inlined (the dig site's
    `getLevel1Digsite(player)` and its kin, `inBounds` alternatives), and a local assigned an int cache key besides
    constants reads as that key (Ester's `stage`);
  - a switch on `BoundaryId.getById`, `SceneryId.getById` or `NpcId.getById` names its labels' ids of that kind, as
    `ItemId.getById`'s did (`DoorAction`'s doors: `aim7b.py` resolved every label as an item, so its rows named no
    door);
  - a method of an anonymous class or a lambda with no caller of its own (a delayed event's `run`) is reached through
    the method around it; a named area of `Point` is read off any receiver.

  5,373 rows over 19,930 weighted lines from round seven's ranking; the resource `explorer-aim8.tsv` holds the 1,322
  live rows no earlier resource has (a use row naming ids and a bounded row kept, since this round fires them
  otherwise) that aim at Tourist Trap, Legends Quest, the Dig Site or `DoorAction`, or at two lines or more, and all
  176 season rows (`select8.py`).
- **The driver's new kinds** (`ExplorerDriver`, `ExplorerPlan.Kind`): `ESCAPE_NPC` attacks, lets the fight run past
  the three rounds a retreat waits for (`WalkRequest.java:38`), with attack and strength at 1 so the NPC lasts them,
  then walks a tile away each tick until out of combat; `RANGE_NPC` attacks wielding a shortbow (the trigger comes
  before the ammunition is looked for, `RangeEvent.java:124-129`); `SPELL_NPC` casts Wind Strike with its runes;
  `UNEQUIP` takes off a worn item (the equipment tab's packet where the conf has it).
- **The `aim8` and `season8` sections** (`ExplorerPlan`, after `aim7b`; every earlier chunk keeps its number and its
  cases: the plan dumps of Preservation and Cabbage through `aim7b` are round seven's byte for byte). From this round
  a use whose predicate names its NPC or scenery but no item fires each item the row names on it (the Archaeological
  Expert's 34 rows, the dig site's soil), and a scenery case bounded to tiles its own spawn has no engage tile in moves
  to the spawns of its id that do (the dig site's levels, each its own soil). Preservation 25 chunks and 4,543 cases
  (234 to 258), Cabbage 26 and 4,732 (227 to 252); `season8` 3 chunks and 195 cases (253 to 255), under
  `SeasonalCoverageExplorerIT`.

**Not built:** the `TAKE_OBJ` rows for items only a plugin puts down (Legends Quest's gems, whose cache keys the rows
name only by a computed suffix), and the skills' level and count ranges against a definition's value and items a
helper names (`getAxe(player)`, `Smelt.X.getID()`): `aim8.py` sets such a level to 1 or 99 by the comparison, as
`aim7.py` did, and names no item through a helper.

### Round eight, recorded

`aim8` on `11159a03b`, `season8` on `c00cb1d4e`: 54 files, 257,010 ticks, 427 MB raw, 198 MB stored. Ticks, and
files in brackets:

| | Preservation | Cabbage |
|---|---:|---:|
| `aim8` | 105,150 (25) | 131,337 (26) |
| `season8` | – | 20,523 (3) |
| total | 105,150 (25) | 151,860 (29) |

- **The new kinds came:** the reference's log has `onEscapeNpc` from San Tojalon, Irvig Senay, Ranalph Devere,
  Nezikchened, Ungadulu and Nazastarool; `onPlayerRangeNpc` and `onSpellNpc` from Ungadulu, the three heroes, Viyeldi,
  Nazastarool, the gnome ballers, Tourist Trap's mercenaries, Temple of Ikov's NPCs, and the `Zamorak`, `MageArena`
  and `SalarinTheTwistedMageAI` handlers; the unequips reached only `Default`'s handler (the robes' case started outside the cave, below). The Archaeological Expert was given each
  find, and the dig site's soil the rock pick at each level.
- **Recorded again:** `aim8-010` on both confs (bot `e12bbeccd`, `-Dexplorer.skip`), whose first recording used the
  Reset Crystal on Santa (a row for `Santa.java:180`): the crystal's own plugin takes any NPC's use by staff and
  prints the NPC's UUID (`ResetCrystal.java:63`, `:72-74`), which upstream draws with `UUID.randomUUID` as the NPC is
  made (`Mob.java:167`), so not even the reference's own replay reproduces it (Preservation tick 389, Cabbage 3,683).
  The first recordings are dropped. Preservation's `aim8-010` and `aim8-004` end `failed` with the recording whole:
  twelve cases of the first put on the dwarven ring (1320), and one of the second items 1497 and 1498, past
  Preservation's `restrict_item_id` (1289), so the fixture refused them and the cases stopped there.
- **Self-replay against each file's own jar:** all 54 CLEAN under JaCoCo and with `--no-dump`, SAVED compared, with
  `--fresh-loaders`. No index line has an ASYNC, unscoped, client-paced, wall-clock or truncated record.
- **Upstream exceptions** the reference logged (`exc6.py`): U132's flame wall NPE (5); the roam's "bound must be
  positive" (328, not filed: the harness's teleport dragging fighting NPCs out of their roam areas); U76's Kolodion form
  summoned for no one, asked by a spell (`MageArena.java:614`, 10: the explorer's spawned Kolodion); Eak held without
  the event's key (`EakTheMouse.java:607`, 4, the fixture's). None new.

### Round eight, coverage

JaCoCo on every file's self-replay (the dropped `aim8-010` recordings' replays included: each stops at the crystal,
and the cases it ran before are the new recording's too), unioned line by line with round seven's union, as before.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round seven's union | 60.2% (34,168 of 56,798) | 48.3% | 83.4% (57,566 of 69,018) | 67.5% |
| + round eight | **60.3%** (34,239) | 48.4% | **84.5%** (58,326) | 68.5% |

Round eight alone runs 40.3% of core and 20.9% of content. Over round seven's union `aim8` adds 706 content lines and
`season8` 54 more, which `aim8` does not reach (Ester 27, A Lumbridge Carol 12, Betty 6, A Bone to Pick 5, the Duke 3,
Witches' Potion 1); the core's 71 new lines are all `aim8`'s. By theme (uncovered lines, and missed branches on covered lines):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 3,458 | 2,938 | 4,449 | 4,389 | Legends Quest 451, Tourist Trap 337, Jungle Potion 187, the Dig Site 176, the Grand Tree 142 |
| NPC dialogue and shops | 1,374 | 1,330 | 1,192 | 1,192 | `Bankers` 130, `IronMan` 112, `SidneySmith` 112, Ardougne's NPCs 99, `Certer` 98 |
| skills' rare branches | 909 | 881 | 973 | 953 | `Smithing` 109, `Crafting` 93, `Herblaw` 80, `Smelting` 78, `Fishing` 71 |
| Coleslaw and Cabbage custom content | 664 | 621 | 517 | 511 | `NewCookingRecipes` 96, `Superchisel` 91, `Harvesting` 83, `CombatOdyssey` 65, `TeleportStone` 57 |
| doors, ladders, banks and other defaults | 513 | 464 | 674 | 664 | `DoorAction` 133, `Default` 47, `Cannon` 40, `Bones` 26, `HalloweenCracker` 26 |
| minigames | 301 | 281 | 349 | 341 | `KittenMessageSolver` 50, `MageArena` 50, `KittenToCat` 49, `KittenIndicator` 24, `Chamber_Guardian` 17 |
| item actions | 271 | 269 | 192 | 192 | `Eating` 57, `InvItemPoisoning` 35, `SeersPartyChest` 34, `ArravInvUseOnPlayer` 28, `EventPartyChest` 26 |
| player commands | 179 | 179 | 136 | 136 | `RegularPlayer` 179 |
| (a) in all | 7,669 | **6,963** | 8,482 | 8,378 | |

(a-seasonal) went from 676 to 622 (Ester 70 to 43, A Lumbridge Carol 54 to 42); (b) stayed 2,624 and (c) 483.

The files that gained most: `DigsiteExpert` 101 to 5 (+96), `TouristTrap` 350 to 304 (+46: the mercenaries' fight
the plugin handles, `tryToAttackMercenarys`, 50 to 8), `LegendsQuestUngadulu` 58 to 17 (+41: the ranged attack, the
spell and the retreat), `Yanni` and `Santa` +38 each, `ShieldOfArrav` +34, `DigsiteDigAreas` 114 to 80 (+34),
`Ester` +27, `PrinceAliRescue`, `TempleOfIkov` and `LegendsQuestNezikchened` +21 each, `Panning` and `SheepHerder`
+20, the three heroes' files (`LegendsQuestSanTojalon`, `IrvigSenay`, `RanalphDevere`) +17 each: their retreats and
the spell and ranged lines.

**What (a) has left:**

- Quests, 2,938 lines. Legends Quest's 451: Gujuo's menus past what a row packs (70), the cave's scenery and its
  delayed events (89), the ancient wall's runes used on it (31), the gems taken back (20, no fixture puts a gem down),
  and the three heroes' kills at stage 8 (11 each) with Nezikchened's `demonFight` (19) behind them: each hero's own
  attack trigger takes the kill case's attack while the player holds no lump of crystal and lacks the
  `cavernous_opening` key (`LegendsQuestIrvigSenay.java:18-20` and its kin), greets and sets the hero chasing, and the
  case's 134 to 144 ticks ended with no kill trigger in the reference's log; the kill rows want the attack
  predicate's conditions too. Tourist Trap's 337: Ana's barrel (111), the mercenaries' and slaves' deeper menus (121),
  and the slaves' robes taken off in the cave (18): an unequip has no target tile, so the plan moves its start to the
  walkable tile nearest the bounds' corner, and none lies within 8 tiles of (95, 3647); the case started at the
  default tile and met no mercenary. The Dig Site's 176: the trowel at each level (56), whose
  rows name it, but the predicate takes any item on the soil and names only the rock pick, for the rock
  (`DigsiteDigAreas.java:326-328`), so the plan used the rock pick on the soil: `usesOnNamed` adds a row's items only
  where a predicate names none; the site's scenery, used and operated
  (58); the students given items (23). Legends Quest's flame wall given the golden bowl and its kin (31) is a use on a
  boundary whose body picks the item, which `usesOnNamed` does not cover.
- `DoorAction` (133): the rows now name their doors (94 rows), but much of what is left is out of reach: a door a
  quest plugin takes first (the Black Knights' Fortress door at 271,441 went to `BlackKnightsFortress.onOpBound` in
  all five cases, so `DoorAction.java:753-763` did not run), the tutorial doors' id and tile tests, which the name
  test before them always wins (every tutorial door is named "Door", `DoorAction.java:24-28`, so lines 33-57 are dead
  code the classifier sorts as (a)), and the Ultimate Ironman's bank-door lines, which want an ironman fixture.
- The skills (881) and the item actions (269): as before, ranges of level and of count against a definition's value,
  and items a helper names.
- Coleslaw's seasonal events (622). Mice to Meet You's 168: Eak's dialogue after the event (the flag off, his key
  kept: `EakTheMouse.java:126-173`) and his uses on items the rows name no stage for (89); Death's door, whose
  predicate names it by a static `Point` (`Death.java:116-120`) no aim tool reads, and his talk by the player's death
  count (`player.getDeaths()`, which no fixture sets) (79). U155's fix let the side quest's stages play on (`season8`'s
  three files replay clean on the reference and on fastrsc), but round seven's fixtures had already set each
  stage as an `Integer`, which the reads accept, so it adds no line to Eak or Death. Army of Obscurity 84, Aggie 75
  and Ester's bunny 70 are as round seven left them.

### Round nine: Ana and the robes, the heroes' kills, the walls' uses, the gems, the trowel and Death's door

Round nine aims the explorer at what round eight's (a) and (a-seasonal) lines still sat under: an early return whose
body has blocks of its own (Ana's robes), a kill a quest's attack trigger takes over (the heroes at Legends Quest's
stage 8), a target named only by its predicate's tile (Death's door), uses on boundaries and beside an item the
predicate names (the flame and ancient walls, the dig site's trowel), a start inside a row's bounds (the slaves'
robes taken off in the cave), items only a plugin puts down (the Legends Quest gems), and menus past three answer
sets a key (Gujuo, Tourist Trap's mercenaries and slaves); and records OpenPK's plan sections `loc` to
`cachestage` but `quest`. Every file is recorded on fastrsc-reference `upfixes` `e02c2be99`, which now carries
U155's fix (`c00cb1d4e` is its parent; plan.md, "Reference fixes found by fastrsc"), so the seasonal events need no
branch of their own. Bot commits `a36de0047` (the `openrsc` submodule at `e02c2be99`), `6bdc91145`, `9fec7246a` and
`7acaa9b0d` on the worktree's branch.

**OpenPK's cannon** (round three's `cannon` flow, "Round three, recorded") is refused for every player, by design of
the conf: where `want_openpk_points` is on, `Player.updateQuestStage` returns without setting the stage
(`Player.java:2851-2854` at `273e630b6`, and `:2859-2862` for its other overload), and so do `setQuestStage`
(`:2844-2847`) and `sendQuestComplete` (`:2770-2773`). So no quest stage ever moves on OpenPK, the fixture's
included: Dwarf Cannon is never complete, and the base's handler refuses it ("...you need to complete the dwarf
cannon quest", `Cannon.java:94-98`). Authentic for that conf, not a bug. For the same reason the
`quest` section's 43 chunks were not recorded on OpenPK (the lead's cut): every case there plays Uranium's content at
stage 0.

**The reference.** `jars/e02c2be99.jar`, `upfixes`: `b62470c93` with the lockstep patches for U45, U48, U49, U53, U72,
U81, U82, U103, U104, U155 and U160 and the plugin tasks a stop waits for. Its plugin sources are `b62470c93`'s line
for line but for five lines of `Death` and `EakTheMouse` changed in place (U155), so the content union is by line as
before; of the core, seven files differ (round eight's five, and `PluginTask` and `PluginTickEvent`), whose lines
union by number all the same.

**Built:**

- **`aim9.py`** (the corpus's `tools/`), `aim8.py` reading more:
  - an if whose body has blocks of its own and ends in a return is an early return (`gates.py`), so the lines after
    it take its negation: Ana's talk with both slave robes worn (`TouristTrap.java:2252-2275`); 1,199 (a) lines'
    conditions changed, none's group;
  - a file's static `Point` constants, assigned where declared or in a static block (`new Point` or
    `Point.location`), read off `NAME.getX()`, `NAME.getY()` and `getLocation().equals(NAME)`;
  - a row whose conditions name no target id and no target tile takes its trigger predicate's conditions, a
    `return` over several lines read whole: Death's door, named by its tile only (`Death.java:116-120`);
  - a kill row takes the negation of its plugin's attack predicate for that NPC, less the NPC's own id test, so the
    fight is the default one and the kill comes: the three heroes at stage 8 with the `cavernous_opening` key or a
    lump of crystal held (`LegendsQuestIrvigSenay.java:18-20` and its kin), which also reaches Nezikchened's
    `demonFight` and the summons, called from another file;
  - an enum constant's getter reads the constructor argument its field is assigned from (`Smelt.COAL.getID()`,
    `getRequiredLevel()`), and `countId` of any id expression that resolves sets that item's count;
  - the case's own item counted against a value (`countId(item.getCatalogId()) < def.getRequiredBars()`) becomes
    `n<count>`, the fewest the comparison allows, else 10 past a definition's value;
  - an item a helper of one player parameter names (`Mining.getAxe(player)`): the last entry of the array its return
    indexes, the tool any level may use (`Formulae.java:30-32`);
  - up to 16 rows of menu answers a key (`--buckets 16`, from 3): Gujuo's menus and Tourist Trap's mercenaries and
    slaves, 513 weighted lines past round eight's three rows a key, 4 now;
  - `--hand` rows: the seven Legends Quest gems, each its `legends_attach_<n>` key and the tile the take predicate
    names (`LegendsQuestGameObjects.java:68-110`; the source builds the key by concatenation);
  - in season mode, an event's line true only with its flag off goes to live Cabbage (`coleslaw`), where a player
    keeps what an earlier event gave: Eak after the event (`EakTheMouse.java:127-174`).

  - a conjunct met twice (a block's early return both among the line's enclosing blocks and in the ranking's
    conditions) is taken once, so its alternatives are not crossed with themselves (two pairs of gloves worn at once
    for the trowel, `DigsiteDigAreas.java:212-219`, which the fixture refuses; found in a trial recording, which was
    dropped).

  5,454 rows over 20,744 weighted lines from round eight's ranking (with the new guards), 182 season rows;
  `select9.py` keeps the 1,157 live rows no earlier resource has (a use naming ids, a bounded row with no target, a
  take at a tile and a row with a count kept, since this round fires them otherwise) that aim at Tourist Trap,
  Legends Quest, the Dig Site, `DoorAction` or Death, or at two lines or more, and 43 season rows:
  `explorer-aim9.tsv`.
- **The plan** (`ExplorerPlan`, `ExplorerDriver`):
  - a use whose predicate names its targets fires the items the row names on boundaries too (the flame wall given
    the golden bowl and its water, the ancient wall its runes: `LegendsQuestWallObjects.java:231-237`), and beside an
    item the predicate names for another target, the row's items it does not name (the trowel on the soil, whose
    predicate names only the rock pick, for the rock: `DigsiteDigAreas.java:326-328`);
  - a case with no target to engage whose bounds' nearest corner lies in no walkable ground starts on the nearest
    open tile inside them (the robes taken off in the cave, `Tourist_Trap_Mechanism.java:39-41`, `Point.java:460-462`);
  - `DROP_TAKE`: a take whose item only a plugin puts down drops the item on the tile the take predicate names and
    picks it up again (the gems);
  - `n<count>` sets the amount of the item the case fires.
- **The `aim9` and `season9` sections** (after `season8`; every earlier chunk keeps its number and its cases: the plan
  dumps of Preservation, Cabbage and the seasonal Cabbage through `season8` are round eight's byte for byte).
  Preservation 14 chunks and 2,472 cases (262 to 275), Cabbage 14 and 2,524 (256 to 269); `season9` 1 chunk and 26
  cases (270), under `SeasonalCoverageExplorerIT`; OpenPK's `loc`, `bound`, `inv`, `use`, `craft` and `cachestage`, 24
  chunks (20 to 38, 83, 84 to 87 of its plan, which is Uranium's).
- **The classifier** (`classify9.py`):
  - `DoorAction`'s dead cases are (c), "dead code: an earlier test or another plugin always takes it":
    - a tutorial door's id test that the name test before it always takes, by the door's definition
      (`DoorAction.java:23-57`, every tutorial door named "Door" in `DoorDef.xml`);
    - a door whose every spawn another plugin's `blockOpBound` takes for any player, by its id and tile
      (`BlackKnightsFortress.java:271-279`: the Black Knights' Fortress doors), since `Default`'s handler runs only
      when no plugin blocks (`PluginHandler.java:197-226`);
  - a bare upper bound on the date long past, not negated, is (c) "dated", as a window was: Eak's Christmas 2021
    lines (`EakTheMouse.java:132-163`).

  On round eight's union these take (a) from 6,963 to 6,940 lines (`DoorAction` 23) and (a-seasonal) from 622 to 594
  (Eak 28); (c) 483 to 534.

### Round nine, recorded

Every file on `e02c2be99`, from the classpath copy `snap.sh p2` at bot `7acaa9b0d`, in corpus
`e02c2be99-7acaa9b0d-explorer9/`: 53 files, 316,038 ticks, 581 MB raw, 299 MB stored. Ticks, and files in brackets:

| | Preservation | Cabbage | OpenPK |
|---|---:|---:|---:|
| `aim9` | 103,486 (14) | 130,687 (14) | – |
| `season9` | – | 3,895 (1) | – |
| `loc`, `bound`, `inv`, `use`, `craft`, `cachestage` | – | – | 77,970 (24) |
| total | 103,486 (14) | 134,582 (15) | 77,970 (24) |

- **The new paths came.** The reference's log shows each of these handlers run:
  - the heroes' kills at stage 8: `onKillNpc` of Irvig Senay (3), San Tojalon (2) and Ranalph Devere (1), then
    Nezikchened's `demonFight` and its summons;
  - Ana's talk with both robes worn (`TouristTrap.java:2278-2481`);
  - the robes taken off in the cave (`Tourist_Trap_Mechanism.onRemoveObj`, 4: the mercenary's challenge);
  - the flame wall given the pure water and the ancient wall its runes (`LegendsQuestWallObjects.onUseBound`, 101);
  - all seven gems taken (`LegendsQuestGameObjects.onTakeObj`, 21);
  - the trowel on the soil at each level (`DigsiteDigAreas.onUseLoc`, 1,322);
  - Death's door at each stage of the side quest (`Death.onOpBound`, 6, in `season9`).
- **Recorded again:** `aim9-007` on both confs, with `-Dexplorer.skip='^use npc 819 item 978 '`, as round eight's
  `aim8-010`. Its first recordings used the Reset Crystal on Santa, whose UUID line no replay reproduces
  (`ResetCrystal.java:63`, `Mob.java:167`). The reference's own replays stop there (Preservation tick 2,353, Cabbage
  4,739). The first recordings are dropped.
- **A trial dropped:** the first half of `aim9`, recorded from an earlier resource (`snap.sh p1`), failed 96 cases of
  `aim9-003` on each conf at the fixture. The early-return guard on the gloves (`DigsiteDigAreas.java:212-219`) sat
  both among a line's enclosing blocks and in the ranking's `why`. So `dnf` crossed its alternatives with
  themselves: two pairs of gloves worn at once, which the fixture refuses. `aim9.py` now takes a conjunct met twice
  once. The resource was made again and `aim9` was recorded whole from `p2`. The trial replayed into fastrsc 10 of 11
  clean; the one stop was U152's Staff of Armadyl.
- **`failed`, with the recording whole:** Preservation's `aim9-004` and `aim9-005` (the ring of forging, 1316) and
  `aim9-007` (the dwarven ring, 1320) put on items past Preservation's `restrict_item_id` (1289). The fixture refused
  those cases and they stopped there, as in round eight.
- **Self-replay against `e02c2be99.jar`:** all 53 CLEAN under JaCoCo and with `--no-dump`, SAVED compared, with
  `--fresh-loaders`. No index line has an ASYNC, unscoped, client-paced, wall-clock or truncated record.
- **Upstream exceptions** the reference logged (`exc6.py`), none new:
  - the roam's "bound must be positive" (64; not filed, as in rounds six and eight);
  - U11's trowel rolls (13);
  - Eak held without the event's key (`EakTheMouse.java:608`, 4, also through Santa's `onUseNpc`; only the fixture
    gives him so);
  - U76's `kolodion_stage` read unset (4), Kolodion forms summoned for no one (2) and Ernest's levers read unset (6;
    U131 in fastrsc);
  - U12's menu left unanswered (`CommunityInstructor.java:55`, 4);
  - U152's Temple of Ikov take check (3);
  - U13's sleep word drawn past its list (1, the crude bed: "Round nine, coverage").

### Round nine, coverage

JaCoCo on every file's self-replay is unioned line by line with round eight's union, as before. The dropped
`aim9-007` recordings' replays are included: each stops at the crystal, and the new recording ran the same cases
before it.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round eight's union | 60.3% (34,239 of 56,798) | 48.4% (13,024 of 26,895) | 84.5% (58,326 of 69,018) | 68.5% (30,331 of 44,305) |
| + round nine | **60.3%** (34,255) | 48.5% (13,033) | **85.2%** (58,817) | 69.2% (30,652) |

Round nine alone runs 40.2% of core and 32.1% of content. Over round eight's union:
- `aim9` adds 413 content lines: all in (a) but one of Eak's.
- `season9` adds 38: Death 32 and Army of Obscurity 6.
- OpenPK adds 40, all `MagicalPoolCustom`'s (c): its trigger predicate is off on every live conf.
- The core gains 16 lines.

By theme (uncovered lines, and missed branches on covered lines; the themes that moved):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 2,938 | 2,549 | 4,389 | 4,340 | Legends Quest 320, Tourist Trap 197, Jungle Potion 187, the Grand Tree 142, Murder Mystery 140 |
| skills' rare branches | 881 | 858 | 953 | 944 | `Smithing` 109, `Crafting` 93, `Herblaw` 80, `Fishing` 71, `Mining` 61 |
| (a) in all | 6,940 | **6,528** | 8,318 | 8,252 | |

The "before" column is round eight's union sorted by this round's classifier ("Round nine": 6,963 by round eight's
own). (a-seasonal) went from 594 to 555 (Death 79 to 47, Army of Obscurity 84 to 78); (c) from 534 to 494
(`MagicalPoolCustom` 56 to 16, OpenPK's); (b) stayed at 2,624.

The files that gained most:
- `TouristTrap` 304 to 185 (+119: Ana's talk with the robes worn, `anaDialogue`);
- `DigsiteDigAreas` 80 to 11 (+69: the trowel at each level);
- `LegendsQuestWallObjects` 42 to 9 (+33: the flame wall's water and the ancient wall's runes);
- `LegendsQuestNezikchened` 43 to 11 (+32: `demonFight` and the summons);
- `PrinceAliRescue` +25;
- `Smelting` 78 to 55 (+23: the enum getters and the bar counts);
- `Tourist_Trap_Mechanism` 33 to 12 (+21: the robes taken off in the cave);
- `LegendsQuestGameObjects` +20 (the gems);
- `UndergroundPassOrbs` +17;
- the three heroes' files 11 to 0 each (their kills).

**What (a) has left:**

- Quests, 2,549 lines.
  - **Legends Quest's 320:**
    - **The cave's scenery (90 in `LegendsQuestGameObjects`).** 21 rows of its `onOpLoc` named no scenery of their
      own, and `variants` gave them all the crude bed (1162). Of the block predicate's alternatives
      (`LegendsQuestGameObjects.java:114-118`), only the bed's is an `==` that `aim9.py` reads; the others are
      `inArray`. The bed's command test (Search) is not carried either, so the cases used its first command, Rest.
      229 Preservation cases rested in the bed and `Sleeping` took them. The boulders (`:393-450`), the beams and the
      carved rock never ran.
    - **Gujuo's 70.** His deeper lines sit under `switch (cID)` cases. The talk reaches them by calling itself from
      inside a `switch` on the quest stage (`LegendsQuestGujuo.java:26-160`). The rows carry the menu answers but
      not the stage, which the aim tools do not read from a `switch` label. So 4 of each conf's 11 Gujuo cases met
      him at no stage (8 ticks, no menu), and the 7 at stage 10 walked one menu.
    - The bull roarer (29), the holy water (27), Echned Zekin (19) and Ungadulu (17).
  - **Tourist Trap's 197:**
    - the mercenaries' random branches (`rand == 0`);
    - the slaves inside the cave (`slaveDialogue`);
    - `necessaryStuffSlave` without the desert clothes;
    - the escape gates' mercenary met in the cave without the robes.
  - **The Dig Site's 107:** the site's scenery (`DigsiteObjects` 58), the students given items (29), and the trowel's
    last 11 (U11's rolls among them).
- `DoorAction` (110): unchanged, its rows already in earlier resources.
- The skills (858) and the item actions (269): `Smelting` came by the enum getters and the counts. The level ranges
  of `Smithing`, `Crafting` and `Herblaw` are each a definition's value, as before.
- Coleslaw's seasonal events (555): Army of Obscurity (78), Aggie (75), Ester's bunny (70), A Bone to Pick (64),
  Eak (60) and Death (47, the side quest's other doors and stages).

### Round ten: the cave's scenery, Gujuo's stages, the cave's NPCs, the students' rocks and the opened chests

Round ten aims the explorer at the quest lines round nine left ("Round nine, coverage", "What (a) has left"): Legends
Quest, Tourist Trap and the Dig Site. Every file is recorded on fastrsc-reference `upfixes` `e02c2be99`, as round nine.
Bot commits `f39a86595` and `60634cda0` on the worktree's branch `explorer10` (from `7acaa9b0d`).

**Built:**

- **`aim10.py`** (the corpus's `tools/`), `aim9.py` reading more:
  - **Arrays and sums.** A file's int arrays (`SMASH_BOULDERS`, `LegendsQuestGameObjects.java:56`) are read by
    `inArray(x.getID(), ARRAY)` and `ARRAY[i]`, and `inArray` of listed ids too; an id plus or minus a number
    (`WOODEN_BEAM + 1`) resolves. The cave's rows now name their own scenery: the boulders, with a pickaxe
    (`Mining.getAxe`, round nine) and the Mining level against 52, and the beam with its rope.
  - **A predicate's command test.** `command.equalsIgnoreCase("search")` (`LegendsQuestGameObjects.java:114-118`)
    becomes `k:<command>`, its negation `k!<command>`, and the case fires only that command. The crude bed is
    searched, no longer rested in.
  - **Gujuo's stages.** A dialogue's parameter compared in a switch label (`switch (cID) { case Gujuo.X: }`) is
    followed breadth first through the calls that pass each value. The search ends at a call made under no value of it:
    the handler's, or the stage switch's (`LegendsQuestGujuo.java:26-160`). Up to three paths are kept, each with the
    switch labels its calls sit under. When that resolves, the ranking's `why` (the OR of every call of the method) is
    left out.
  - **Dead options.** No path may reach a value from outside a private method whose every call passes a constant.
    Such a line is dead (`--dead`): Gujuo's `WHO_IS_VIYELDI`, `DO_YOU_KNOW_MORE_ABOUT_CAVES` and
    `I_FOUND_WAY_INTO_CAVES` are passed only from each other's cases (`LegendsQuestGujuo.java:275-336`), 35 lines.
  - **Random draws compared.** A compare of a random draw (`rand == 0`, its local substituted) repeats the case six
    times. Round nine's rule read only a bare `random(`, never one inside a comparison (the mercenaries' search,
    `TouristTrap.java:512-517`).
  - **NPCs wanted near.** `ifnearvisnpc(...) != null` puts the player at that NPC's first spawn inside the row's bounds:
    the forester outside the jungle (`LegendsQuestBullRoarer.java:44-49`), a native inside it (`:75`), Ungadulu for
    the holy water (`LegendsQuestHolyWater.java:95`).
  - **Ternaries.** A local given a ternary in each branch is read at its last assignment before the line, in a block
    around it, as `((C) && A == V) || (!(C) && B == V)`. The arms' constants are folded, and the alternatives with a
    false arm dropped before the cap: the students' progress (`DigsiteStudents.java:361-362`, `:383-384`).
  - **A stage already set** satisfies a later comparison it meets (`stage != -1` after `stage < 3`), where round nine
    set the stage again and dropped the alternative.
  - **Ids of two kinds** in one row's conditions give a row for each kind's handler: the mercenary's search, reached
    from the iron gate's `onOpLoc` too (`TouristTrap.java:2704-2724`).
  - **Scenery with no spawn.** An id the file makes from another by `changeloc` gets `P<x>,<z>`, that other id's first
    spawn: the beam with its rope (`LegendsQuestGameObjects.java:261`), the dig site's opened barrel and chests
    (`DigsiteObjects.java:176-254`).
  - `--bind`, not used for the resource, binds a public static method's parameters to another file's call's
    arguments, for the seasonal events ("What (a) has left").

  889 live rows from round nine's ranking over the three quests' files, and 167 season rows. `select10.py` keeps 500
  live rows and 4 season rows: those no earlier resource has, or that round ten fires otherwise (a command named, a
  scenery put down, a talk bounded to a place, a repeat). That is `explorer-aim10.tsv`. Its 33 use rows naming two ids
  (less the dig site's soil, which `aim10` fires on its own pairs) are `explorer-aim10b.tsv`.
- **The plan** (`ExplorerPlan`, `ExplorerDriver`):
  - `k:` and `k!` keep only the scenery or boundary cases of that command;
  - `P<x>,<z>`: the case puts the scenery down on the free tile nearest the point, before its trigger
    (`::cobject <id> <x> <y>`; an Admin is a Dev, `Player.java:2025-2027`, `Development.java:68-70`). It then fires
    each of the scenery's commands, or the row's items used on it, from a tile it is engaged from. A case's own
    command, which only command cases had, carries the put;
  - an NPC case whose first spawn has no engage tile inside the row's bounds starts at the spawns of its id inside
    them, up to five. The mining slaves and the gate mercenary inside Tourist Trap's cave are met so: their first
    spawns are outside it (`Point.java:460-462`);
  - `aim10b`: a use whose row names both an item and an entity its predicate names fires every such pair. The
    predicate's own pairs cover only one entity beside each item (`usePairs`), so the students were given each
    other's rock samples (`DigsiteStudents.java:25-30`).
- **The `aim10`, `season10` and `aim10b` sections** (after `season9`). Every earlier chunk keeps its number and its
  cases: the plan dumps of Preservation, Cabbage and the seasonal Cabbage through `season9` are round nine's byte for
  byte, and through `season10` `aim10`'s.
  - Preservation: `aim10` 13 chunks and 2,006 cases (277 to 289), `aim10b` 1 and 78 (291).
  - Cabbage: `aim10` 13 and 1,886 (271 to 283), `aim10b` 1 and 76 (285).
  - `season10`: 1 chunk and 6 cases (284 on Cabbage's plan), under `SeasonalCoverageExplorerIT`.
- **`RetroScapeProbeIT`** logs in on `2001scape.conf` at the version it enforces ("2001scape", below).
- **The classifier** (`classify10.py`): the lines `aim10.py --dead` lists are (c), "dead code: options no call
  enters". On round nine's union that takes (a) from 6,528 to 6,493 and (c) from 494 to 529.

### Round ten, recorded

Every file on `e02c2be99`, in corpus `e02c2be99-60634cda0-explorer10/`: 29 files, 446,103 ticks, 757 MB raw,
411 MB stored. `aim10` and `season10` ran from the classpath copy `snap.sh p1`, taken from the worktree at
`f39a86595`'s code (that commit only reformats it), and `aim10b` from `p3` at `60634cda0`. Ticks, and files in brackets:

| | Preservation | Cabbage |
|---|---:|---:|
| `aim10` | 186,940 (13) | 241,558 (13) |
| `aim10b` | 7,971 (1) | 9,552 (1) |
| `season10` | – | 82 (1) |
| total | 194,911 (14) | 251,192 (15) |

- **The new paths came.** The reference's log shows each of these handlers run:
  - the beam's rope placed and climbed, or snapped, at each stage (`LegendsQuestGameObjects.onOpLoc`);
  - the crude bed searched, and the boulders smashed and climbed out of;
  - Gujuo at his stages;
  - the holy water thrown at Ungadulu (on Cabbage);
  - the mining slaves and the gate mercenary talked to inside the cave (`slaveDialogue`, `mercenaryInsideDialogue`);
  - the students given their own rock samples (`aim10b`);
  - the dig site's opened barrel and chests, placed.
- **Case ends:** Preservation `aim10` 1,982 quiet and 24 at a repeated menu; Cabbage 1,842 quiet, 23 repeated and 21
  at the cap. `aim10b` 73 and 72 quiet, the rest repeated, one capped and one off its menu path. Every file is
  `finished` with no case failed.
- **`aim10-001` on Preservation** was recorded first, alone, as a trial of the placing and the new starts, and is
  kept: the same classpath copy, the same chunk.
- **Self-replay against `e02c2be99.jar`:** all 29 CLEAN under JaCoCo and with `--no-dump`, SAVED compared, with
  `--fresh-loaders`. The JaCoCo replays ran here, the plain ones on builders.
- **Exceptions** the reference logged (`exc6.py`):
  - the roam's "bound must be positive" (11, not filed, as before);
  - **U187, new:** Ana's cart driver calls the guards with no mercenary within 15 tiles, and `driverCallGuards`
    throws on the null guard (`Tourist_Trap_Mechanism.java:895-901` at `273e630b6`: the test is inverted). Once, in
    Cabbage's `aim10-001` at tick 21,778. `upstream-bugs.md` U187; fastrsc fixes it;
  - the placed totem pole's owner read as null (`LegendsQuestGameObjects.java:760`, 4). Only a staff's `::cobject`
    puts one down without an owner: the plugin's own changeloc names the player (`:823`). The fixture's doing, not
    filed.

### Round ten, coverage

JaCoCo on every file's self-replay, unioned line by line with round nine's union, as before.

| | Core lines | Core branches | Content lines | Content branches |
|---|---:|---:|---:|---:|
| before: round nine's union | 60.3% (34,255 of 56,798) | 48.5% (13,033 of 26,895) | 85.2% (58,817 of 69,018) | 69.2% (30,652 of 44,305) |
| + round ten | **60.3%** (34,257) | 48.5% (13,033) | **85.5%** (59,025) | 69.5% (30,778) |

Round ten alone runs 37.1% of core and 13.8% of content. Over round nine's union it adds 208 content lines, 195 of
them (a) and 13 Eak's (a-seasonal), and 2 core lines.

By theme (uncovered lines, and missed branches on covered lines; the themes that moved):

| Theme | Lines before | after | Branches before | after | Largest left |
|---|---:|---:|---:|---:|---|
| quest stages and branches | 2,514 | 2,321 | 4,340 | 4,308 | Jungle Potion 187, Legends Quest 187, the Grand Tree 142, Murder Mystery 140, Tourist Trap 135 |
| (a) in all | 6,493 | **6,300** | 8,252 | 8,220 | |

The "before" column is round nine's union sorted by this round's classifier (6,528 by round nine's own: the 35 dead
lines are (c) now). (a-seasonal) went from 555 to 542 (Eak 60 to 47); (b) 2,624 to 2,622; (c) stayed at 529.

The files that gained most:
- `TouristTrap` 185 to 123 (+62: the slaves and the gate mercenary inside the cave, the mercenaries' search);
- `LegendsQuestGameObjects` 90 to 51 (+39: the boulders, the beam's rope, the bed searched);
- `LegendsQuestHolyWater` 27 to 4 (+23: the vial thrown at Ungadulu);
- `DigsiteStudents` 29 to 14 (+15: their own rocks given back);
- `LegendsQuestUngadulu` 17 to 2 (+15);
- `EakTheMouse` 60 to 47 (+13, `season10`);
- `LegendsQuestGujuo` 35 to 23 (+12; 70 before the dead cycle was taken out);
- `DigsiteObjects` 58 to 48 (+10: the opened barrel and chests);
- `LegendsQuestBullRoarer` 29 to 23 (+6: the forester outside the jungle, a native inside it).

By quest, Legends Quest went from 285 (a) lines to 187, Tourist Trap from 197 to 135 and the Dig Site from 107 to 74.

**What (a) has left:**

- Quests, 2,321 lines.
  - **Legends Quest's 187:**
    - `LegendsQuestGameObjects` (51): the yommi tree's axe stages, run in a walk's action on trees a case must grow
      first (`:828-886`); the carved rocks' gems (`:325-330`, `:1077-1087`); the lava furnace; the totem pole's
      second form.
    - Gujuo (23) and the bull roarer (23). The bull roarer's 13 are its removal of Gujuo 150 seconds later
      (`LegendsQuestBullRoarer.java:87-131`), past a case's quiet.
    - Echned Zekin's prayer test in the demon's fight (19), `LegendsQuestInvAction` (15), Nezikchened (11), the guild
      guard (11).
  - **Tourist Trap's 135:**
    - `necessaryStuffSlave` (24): the slave's answers for each set of desert clothes held;
    - `mercenaryDialogue` (24): deep menus and the other draws;
    - the iron gate (15) and `playerArmed` (10): each worn weapon and shield.
  - **The Dig Site's 74:** `DigsiteObjects` (48: the barrels used with their items, the specimen tray, the brick's
    ignition, the sacks), the students (14), the trowel's last 6 (U11's rolls).
- The rest of (a) is as round nine left it: `DoorAction` (110), the skills (858), the item actions (269).
- Coleslaw's seasonal events (542): Army of Obscurity (78), Aggie (75), Ester's bunny (70), A Bone to Pick (64), Death
  (47) and Eak (47). Of the 167 season rows `aim10.py` made, 163 are earlier rounds' and were run. They do not reach
  the event plugins' public static dialogues, whose stage is the argument another file's call passes (Reldo's
  `ArmyOfObscurity.reldoDialogue(player, npc, stage)`, `Reldo.java:41`; the bookcase's
  `ArmyOfObscurity.searchBookcase(player, stage)`, `ShieldOfArrav.java:118-124`). `--bind` reads those arguments,
  but its rows are round eight's fixtures less a menu answer. The bookcase at stage 2 ran in `season8` (19 ticks,
  quiet) and never reached `ArmyOfObscurity.java:61`: why is the next thing to look at.

### 2001scape

"Next", item 1, asked for a retro login and packet encoder in the bot and map-14 data in the harness's data root
("Round three", skipped). Both are small. The probe found four larger things: the IT harness boots 2001scape on the
wrong database, the reference forces a 2001scape player out at the first NPC in view (U87) and then cannot save or
release them, the bot's planner has no map 14, and fastrsc does not boot the conf. So the round stops at the
analysis, as the brief allowed, and records no 2001scape corpus.

**What a 2001scape session speaks.** `2001scape.conf` sets `client_version` 20010000 and enforces it
(`LoginRequest.java:218-222` at `273e630b6`). No retro parser or generator is chosen for that version: both chains
fall through their `isUsing<N>CompatibleClient` tests to the custom one (`Player.java:2486-2512`,
`ActionSender.java:56-84`). So the session speaks the custom protocol both ways, as the bot already does. Its login
takes any client version (`BotSession.Builder.clientVersion`, `TestBot.loginAs`). The "retro login and packet
encoder" is the version alone. `RetroScapeProbeIT` (bot `f39a86595`) logs in with it and stands where the account
starts.

**Map 14.** `based_map_data` 14 reads `maps14.jag`, `NpcLocs14.json`, `SceneryLocs14.json`, `BoundaryLocs14.json` and
`GroundItems14.json`. The reference's embedded data root and fastrsc's template data root (`scratch/dataroot/root`)
carry them already. The bot's planner data does not: the explorer's plan reads Uranium's or Coleslaw's map and locs
(`ServerData`), so a 2001scape plan needs map 14 and `based_config_data` 18 in the bot's `game-data` first.

**The probe, on `e02c2be99`** (one lease; its reference log's first 600 lines are kept in the scratch,
`logs/probe10-reference-head.log`):
- **The harness's database has no retro columns.** The embedded SQLite server builds its schema from `core.sqlite`
  (the reference's `SqliteGameDatabaseConnection`, a harness patch). `2001scape.conf` turns on the retro skills,
  whose `influence` column only `retro.sqlite` and `retro.sql` define. The first login fails in `validateLogin`
  ("no such column: influence") and answers 0. The second is accepted (64) but loads no inventory, so `sendLogin` and
  the login triggers throw on a null inventory.
- **U87 seen.** The first update after the login throws `ArithmeticException: / by zero`: 20010000 is not custom by
  `isUsingCustomClient` (`Player.java:4008-4010`), `ClientLimitations` sets no `maxServerId` for it (only the 38 to
  40 case and the 1xx and 2xx ones set it, `ClientLimitations.java:31-60` and below), and every NPC coming into view
  takes `npcIndex % maxServerId` (`GameStateUpdater.java:137-139`, from `:268`). `sendUpdatePackets` catches it and
  unregisters the player, FORCED (`:88-90`). U87 was filed from source; this is its first sighting.
- **The player is never released.** The forced logout's save fails on the null inventory, so the player stays in the
  world. Every tick throws again: 171,675 times in three and a half minutes, 1.2 GB of log. Every later login is
  refused as already logged in (code 4). The server's ticks then took over 10 s, the lease never closed, and the
  probe was killed. Its recording holds only its header (16 bytes).

With the retro schema, a session would log in, be forced out at the first NPC in view, and, its inventory loaded,
be saved and released. That is all the reference can record on 2001scape until U87 is fixed.

**fastrsc does not boot it.** A world on `2001scape.conf` refuses at boot (`short_max_stacks`, `Items.java:37-39`;
`no_confirm_trades`, `Trades.java:41-43`) and throws in play for the rest: `docs/unbuilt.md` B13 to B16, E7, E9 and
E11 (PK mode, classes, good and evil magic, the retro skills, kill stealing, short stacks, trades without a second
screen), open as ASK 5. So no 2001scape file could replay past its boot, and the probe has none to replay.

**The cost, for the user's decision:**
- **The IT harness** (bot): a data root whose SQLite schema is `retro.sqlite` for a conf with the retro skills, as
  `EmbeddedServers.customData` builds one for the custom addons. Small.
- **The reference:** U87 fixed under lockstep (20010000 read as custom in `safeNPCIndex`, or a default
  `maxServerId`), so a session can last past its first NPC. Small, but it is a reference patch that changes what the
  recordings show, against upstream's live behaviour; the user's call.
- **The bot's planner:** map 14 and config 18 in `game-data`, and a 2001scape world profile, so the explorer can plan
  there. Medium.
- **fastrsc:** the seven `unbuilt.md` rows, L each (ASK 5), before any 2001scape file replays past its boot.

### The earlier rounds on `main`

Rounds three to five's 143 flow files ("Next", item 6) replayed on `main`'s jar at `b5d6898d` (the corpus's `item6/`):
122 clean. Every flow of round four and of round five is clean now; of
round three's, `social` is clean, and the rest stop as below. Each stop is by design (a register row) or unbuilt
(`unbuilt.md`):

| Flow (round three) | Stop then (`4f53fb2`) | Stop at `b5d6898d` | Cause |
|---|---:|---:|---|
| `clan`, Coleslaw, Cabbage, OpenPK | 29 | 162 | U16 (`::clankick` by a member) |
| `party`, Coleslaw, Cabbage | 9 | 18 | U72 (the join line) |
| `partykick`, Coleslaw, Cabbage | 6 | 11 | U15 (the unnamed party's invite) |
| `hourly`, Coleslaw, Cabbage, OpenPK | clean | 8, 8, 7 | U44 (the loot event's lifetime) |
| `other-1`, all five | 1,169 to 1,183 | 1,098 to 1,112 | `::resetevent explorerb` answered "That command is not supported on this server." (`unbuilt.md` A3, the hourly scenery reset); at `upfixes`' pass it stopped at 2,092 to 2,108 (U99), and the guards' unsupported commands moved it here |
| `other-2`, all five | 296 | 296 | U43 (`::unban` of a player online) |
| `points`, OpenPK | 133 | 133 | U4 (the points mint), by design |

### Next

1. **2001scape** ("2001scape"): the cost is the user's to weigh. A retro database in the IT harness (small), U87 fixed
   in the reference under lockstep (small, a patch that changes what the recordings show), map 14 and config 18 in the
   bot's planner (medium), and fastrsc's seven unbuilt rows (ASK 5, L each). Until then, a 2001scape session lasts to
   its first NPC in view.
2. **The content (a) left** ("Round ten, coverage"), 6,300 lines. The quests first:
   - **Legends Quest, 187:**
     - the yommi tree's axe stages (`LegendsQuestGameObjects.java:828-886`): the trees must be grown first, or put
       down as round ten put the beam's rope, and the cut runs in a walk's action;
     - the carved rocks' gems (`:325-330`, `:1077-1087`), the lava furnace, the totem pole's second form;
     - Gujuo's last 23 and the bull roarer's removal of Gujuo 150 seconds on (`LegendsQuestBullRoarer.java:87-131`):
       a case would have to wait past its quiet;
     - Echned Zekin's prayer test in the demon's fight (19), `LegendsQuestInvAction` (15), Nezikchened (11), the
       guild guard (11).
   - **Tourist Trap, 135:** `necessaryStuffSlave`'s sets of desert clothes (24), `mercenaryDialogue`'s deep menus and
     draws (24), the iron gate (15) and `playerArmed`'s weapons and shields (10).
   - **The Dig Site, 74:** the barrels used with their items, the specimen tray, the brick's ignition and the sacks
     (`DigsiteObjects`, 48); the students (14).

   `DoorAction`'s 110 and the skills' level ranges against a definition's value are as round eight left them.
3. **Coleslaw's seasonal events,** 542 lines left: Army of Obscurity (78), Aggie (75), Ester's bunny (70), A Bone to
   Pick (64), Death (47) and Eak (47). The event dialogues' stage is the argument another file's call passes; `aim10.py
   --bind` reads it. Army of Obscurity's bookcase at stage 2 ran in `season8` and never reached its first line
   (`ArmyOfObscurity.java:61`): that case wants a look before more rows.
4. **OpenPK** is done as far as its conf allows ("Round nine").
5. **The reference's lockstep** should serialise a player's plugin tasks across ticks (plan.md, "Reference fixes
   found by fastrsc"): Preservation's `aim7-013` flaked once in a plain self-replay. The Reset Crystal's NPC UUID
   (`ResetCrystal.java:63`) is left out by `-Dexplorer.skip`; a staff item, so nothing more is planned.
6. **Past the first stops:** rounds three to five replayed on `b5d6898d` ("The earlier rounds on `main`"): round
   three's flows stop by design except `other-1`, which waits on `unbuilt.md` A3 (the hourly scenery reset) and
   should be replayed once it is built. Rounds six to ten's stops are by design (`login`, the password recovery;
   `upfixes`' fixes; round nine's U38, U13 and U131; round ten's U38).

### Commands

Recording, in the bot worktree, a lease of each world at once, one Gradle run per batch of chunks.
`record3.sh` (in the scratch below) is the loop: before each run it leaves the shared build lock free for
two minutes and then until `lslocks` shows nobody holding or waiting for it, since `flock` does not
queue in order and a run taken straight after the last would win it again.

```sh
cd ~/projects/openrsc/headless-bot-java/.worktrees/fastrsc-reference-it
cp ~/projects/openrsc/fastrsc-corpus/jars/b62470c93.jar <scratch>/b62470c93.jar
flock /tmp/headless-bot-java-build.lock ./gradlew :integration-tests:integrationTest --rerun \
    --no-configuration-cache -q -Dopenrsc.it.serverJar=<scratch>/b62470c93.jar \
    -Dopenrsc.it.record=<scratch>/rec/both -Dopenrsc.test.failFast=false \
    -Dit.test=CoverageExplorerIT,ColeslawCoverageExplorerIT -Dopenrsc.it.heap=3g \
    -Dopenrsc.it.embedded.max=2 -Dopenrsc.it.parallelism=2 \
    -Dexplorer.chunks.uranium=40..42 -Dexplorer.chunks.coleslaw=0..3
# then split.py <scratch>/rec/both/<run> <scratch>/rec: each world's files and index lines to rec/<world>/<run>
```

- Each run exits 1 (the `FastIntegrationTests` suite finds nothing under the filter); its verdict is
  `integration-tests/target/test-results/integrationTest/TEST-openrsc.it.<class>.xml`, the cases
  `integration-tests/target/explorer/<world>.tsv` (appended across runs).
- Three Uranium quest chunks and four Coleslaw ones keep a run near ten minutes. `-Dexplorer.chunks=<from>..<to>`
  sets both worlds' range, `.uranium` or `.coleslaw` one world's, `none` none of its chunks.
- Each class runs its chunks one after another (the parameterized method is `SAME_THREAD`); the two classes
  run concurrently. Every chunk is its own lease, seeded by its name, so only the files' sequence suffixes
  depend on what ran beside it.
- `-Dexplorer.only=<regex on chunk names>` and `-Dexplorer.sample=<n>` cut a run down;
  `-Dexplorer.runs`, `-Dexplorer.stageRuns` and `-Dexplorer.chunkTicks` tune the plan (changing them
  renumbers chunks). `-Dexplorer.plan=true` writes both plans and runs no lease, for checking that a change
  leaves the recorded chunks' cases alone.

Replay, coverage and recompression, in `explorer2`:

```sh
cd ~/projects/openrsc/fastrsc/.worktrees/explorer2
J=<scratch>/cov/jacoco/lib    # JaCoCo 0.8.16's agent and CLI
JAVA_HOME=~/.asdf/installs/java/temurin-27.0.1+100000004 \
RREC_OPTS="-Xmx4g -javaagent:$J/jacocoagent.jar=destfile=<out>/<batch>.exec,includes=com.openrsc.*,inclnolocationclasses=true,append=false" \
harness/build/install/rrec/bin/rrec verify --target ~/projects/openrsc/fastrsc-corpus/jars/b62470c93.jar \
    --jobs 3 --log-dir <out>/logs <scratch>/rec/<world>/<run>...
# cov/final.sh <name> <exec>...: merges them, reports core and content against b62470c93's classes
# (core from the jar, plugins from its data/plugins.jar, sources from
# git -C ~/projects/openrsc/fastrsc-reference archive b62470c93 server/src server/plugins) and unions each
# with the exit corpus's and the whole suite's reports line by line
harness/build/install/rrec/bin/rrec recompress \
    --out ~/projects/openrsc/fastrsc-corpus/b62470c93-b5794460b-explorer.zst/<world> <scratch>/rec/<world>
# fastrsc: build, then replay with the reference beside it for the dumps
flock /tmp/headless-bot-java-build.lock ./gradlew :server:fatJar :harness:installDist
JAVA_HOME=~/.asdf/installs/java/temurin-27.0.1+100000004 RREC_OPTS=-Xmx1536m harness/build/install/rrec/bin/rrec verify \
    --target server/build/libs/fastrsc-server.jar --reference ~/projects/openrsc/fastrsc-corpus/jars/b62470c93.jar \
    --jobs 4 --log-dir <out>/logs ~/projects/openrsc/fastrsc-corpus/b62470c93-b5794460b-explorer.zst/<world>
```

- The scratch, `~/projects/openrsc/fastrsc-data/scratch/explorer/`, keeps the tooling:
  `record3.sh` and `split.py` (recording), `replay2.sh` and `cov/jverify.sh` (the self-replay under JaCoCo,
  each batch once its marker in `rec/done/` is complete), `freplay2.sh` and `fverify.sh` (fastrsc),
  `cov/` (the classes and sources at `b62470c93`, `report.sh`, `final.sh`, `union.py`, `summary.py`, every
  batch's `.exec`), `plan.sh` and `compare-plans.py` (the plan dumps), `stats.py` (the tables above),
  `triage2.py` and `stubsites.py` (a non-clean file's first stop, the case it stopped in, and the plugin frame
  under each stub). The raw recordings are deleted.

Round three ran the IT classes outside Gradle, so the build lock was held only to build: an init script's
`:integration-tests:writeItClasspath` (under the lock) writes the test classpath, a copy of its worktree entries is
taken, and a JUnit launcher runs the classes from the copy with the system properties `integrationTest` passes, at
`nice -n 10`. A commit made while a run goes on cannot change its classes. The properties, as a Gradle run would
take them:

```sh
-Dopenrsc.it.serverJar=<scratch>/b62470c93.jar -Dopenrsc.it.record=<scratch>/rec/run -Dopenrsc.it.lockstep=true \
    -Dopenrsc.it.gameTick=128 -Dopenrsc.it.embedded.max=2 -Dopenrsc.test.failFast=false
# the two live confs' plans, ten chunks of each at a time
-Dit.test=PreservationCoverageExplorerIT,CabbageCoverageExplorerIT \
    -Dexplorer.chunks.preservation=0..9 -Dexplorer.chunks.cabbage=0..9
# the flows (-Dexplorer.flows=<regex> picks some) and OpenPK's part of the plan
-Dit.test=PreservationMultiClientExplorerIT,CabbageMultiClientExplorerIT,OpenPkMultiClientExplorerIT,OpenPkCoverageExplorerIT \
    '-Dexplorer.only=^(cmd|talk|opnpc|args|kill|stats)-'
```

- `@ExplorerConf("<conf>")` on a subclass of `CoverageExplorerIT` or `MultiClientExplorerIT` runs it on that conf;
  `-Dexplorer.chunks.<conf>` sets its range. Flow checks go to `target/explorer/<conf>-flows.tsv`.
- The replays are as round two's, with `--fresh-loaders` for a run that mixes OpenPK with Cabbage or Coleslaw.
- The corpus keeps the round's tooling in `tools/` (its paths name the deleted scratch): the launcher and its
  scripts, `split.py`, the verify loops, `stats3.py` (the tables above), `triage3.py` and `lastin.py` (a non-clean
  file's first stop, the case or flow step it stopped in, and the packets before it), `reach.py` (what a report
  adds over others). `coverage/` holds the merged `.exec` and both reports, against `b62470c93`'s classes; the
  baseline was round two's `scratch/explorer/cov/out/all/`.

Round six's runs (the corpus's `tools/rec6-*.sh`, each through the shared `slot.sh`: four slots, `--jobs 2` each):
`-Dexplorer.chunks.preservation=147..171` and `-Dexplorer.chunks.cabbage=141..164` for `aim`;
`SeasonalCoverageExplorerIT` with `-Dexplorer.chunks.cabbage=165..168` for `season`; and
`-Dexplorer.flows=^(odyssey|sessions|trawler|gnomeball|login|social2)$` on `MultiClientExplorerIT` and its three
conf subclasses (`^login$` and `^trawler$` alone for the files recorded again). `aim6.py <gaps.tsv> <out.tsv>
[--group a-seasonal --season]` makes the aim rows from a ranking.

Round seven's (the corpus's `tools/rec7-aim.sh`, `rec7-flows.sh` and `rec7b.sh`):
`-Dexplorer.chunks.preservation=176..224` and `-Dexplorer.chunks.cabbage=169..217` for `aim7`;
`SeasonalCoverageExplorerIT` with `-Dexplorer.chunks.cabbage=218..219` for `season7`; `-Dexplorer.chunks.preservation=227..233` and
`-Dexplorer.chunks.cabbage=220..226` for `aim7b`; and `-Dexplorer.flows=^trawlerhome$` on `MultiClientExplorerIT` and
its three conf subclasses (`-Dexplorer.trawlerCrews=1,2`, the default, sets the trips). `aim7.py <gaps.tsv> <out.tsv>
[--group a-seasonal --season] [--skip <rows.tsv>]` and `aim7b.py ... [--only <regex>] [--blocks] [--buckets <n>]`
make the rows.

Round eight's (the corpus's `tools/rec8.sh`, from the classpath copy `snap.sh p2` made at `5e5c7a8b1`):
`-Dexplorer.chunks.preservation=234..258` and `-Dexplorer.chunks.cabbage=227..252` for `aim8` on `11159a03b.jar`, each
conf in two halves so the slots free up between them; `SeasonalCoverageExplorerIT` with
`-Dexplorer.chunks.cabbage=253..255` for `season8` on `c00cb1d4e.jar` (`REF=c00cb1d4e`, which `run-it.sh` and
`verify.sh` read). `aim8.py <gaps.tsv> <out.tsv> [--group a-seasonal --season]` makes the rows and `select8.py <out>
<live> <season> --skip <resource>...` the resource; `plan8.sh <snap>` dumps the three plans from a classpath copy
without a lease, and `compare8.py` checks them against round seven's. `rec8b.sh` records `aim8-010` again from
`snap.sh p3` (`e12bbeccd`) with `-Dexplorer.skip='^use npc 819 item 978 '`; `selfrep8.sh <label> <cov|plain>` and
`frep8.sh <label>` replay a batch into its own jar and into fastrsc's; `report8.sh <name> <exec>...` merges, reports
and unions; `assemble8.sh` moves the kept runs out and recompresses them into the two corpora, and `readme8.py`
fills their READMEs.

Round nine's tools are in the corpus's `tools/`. Every file was recorded on `e02c2be99.jar`, from the classpath copy
`snap.sh p2` made at `7acaa9b0d`.
- **Recording:**
  - `rec5.sh p2 PreservationCoverageExplorerIT aim9-pres-a -Dexplorer.chunks.preservation=262..268`, and Cabbage's
    `256..262`, as `rec9.sh`'s first half;
  - `rec9rest.sh p2`: `269..275` and `263..269`, then `season9` (`SeasonalCoverageExplorerIT`, `270..270`), then
    `rec9pk.sh p2 20 87`. That is `OpenPkCoverageExplorerIT` with
    `'-Dexplorer.only=^(loc|bound|inv|use|craft|cachestage)-'`;
  - `rec9b.sh`: `aim9-007` again with `-Dexplorer.skip='^use npc 819 item 978 '`.

  Each start waits while the scratch's `HOLD` file exists (`held.sh`).
- **The rows:**
  - `classify9.py <union-content.json> <plugins.xml> <gaps.tsv>` ranks and sorts;
  - `aim9.py <gaps.tsv> <out.tsv> [--group a-seasonal --season] [--buckets 16] [--hand hand9.tsv]` makes the rows;
  - `select9.py <out> <live> <season> --skip <resource>...` makes the resource;
  - `plan9.sh <snap>` dumps the four plans, and `compare9.py` checks them against round eight's.
- **Replay:**
  - `replay9.sh <label>...` replays each batch once its marker is in `rec/done/`: into its own jar under JaCoCo and
    plain (`selfrep9.sh`), then into fastrsc's (`frep9.sh`);
  - `report9.sh <name> <exec>...` merges, reports and unions with round eight's union;
  - `assemble9.sh` moves the runs out, sets the dropped `aim9-007` recordings aside and recompresses into the
    corpus;
  - `readme9.py` fills its README.

Round ten's tools are in the corpus's `tools/` (scratch `fastrsc-data/scratch/coverage10`). Every file was recorded on
`e02c2be99.jar`.
- **The rows:**
  - `aim10.py <gaps.tsv> <out.tsv> --buckets 16 --only 'legendsquest|touristtrap|digsite' --dead <dead.tsv>` and
    `aim10.py <gaps.tsv> <out.tsv> --group a-seasonal --season --buckets 16` make the rows, from round nine's
    `gaps-after.tsv`, each with `<out>.lines` (every line a row aims at);
  - `select10.py <out> <live> <season> --skip <resource>...` makes `explorer-aim10.tsv`; its use rows naming two ids,
    less `DigsiteDigAreas`'s, are `explorer-aim10b.tsv`;
  - `classify10.py <union-content.json> <plugins.xml> <gaps.tsv> --dead <dead.tsv>` ranks and sorts;
  - `plan10.sh <snap>` dumps the three plans, and `compare9.py` checks them against the last.
- **Recording** (`rec5.sh`, one session at a time):
  - `rec5.sh p1 PreservationCoverageExplorerIT trial-pres-277 -Dexplorer.chunks.preservation=277..277`, the trial;
  - `rec10.sh p1`: Preservation `278..289`, Cabbage `271..283`, then `season10` (`SeasonalCoverageExplorerIT`,
    `284..284`);
  - `aim10b`: `rec5.sh p3 PreservationCoverageExplorerIT aim10b-pres -Dexplorer.chunks.preservation=291..291`, and
    Cabbage's `285..285`;
  - `rec5.sh p2 RetroScapeProbeIT probe10`, the 2001scape probe (killed; "2001scape").
- **Replay:**
  - `replay10.sh <label>...` replays each batch once its marker is in `rec/done/`: into its own jar under JaCoCo here
    and plain on a builder (`selfrep9.sh`, `verify.sh`), then into fastrsc `main`'s on a builder (`frep9.sh`,
    `fverify.sh`). `slot.sh` sends an `rrec verify` to a builder only when its first argument is the `rrec` binary,
    so the round-nine scripts' `nice -n 10` before it kept every replay here;
  - `report10.sh <name> <exec>...` merges, reports and unions with round nine's union;
  - `assemble10.sh` moves the runs out and recompresses them into the corpus;
  - `readme9.py` fills its README.

## Reaching the rest

After the whole suite, 38.6k content lines and 29.1k core lines are still unrun. By kind:

| Uncovered code | New ITs | Scripted explorer | Real play |
|---|---|---|---|
| quest dialogue and stage branches (26k content lines before the suite) | one bot script per quest; the suite already has most, and they follow one path each | each NPC and object at each stage the quest switches on, every menu option | the common paths only; much of the live population is the bot swarm running the IT-tested scripts |
| NPC dialogue and shops (7.6k) | not worth a bot feature each | talk to every NPC, walk every menu | the common NPCs only |
| commands (6.5k) | trivial but pointless as ITs | every `::name` with generated arguments at each rank | staff only, rare |
| item actions, misc, skills (8.5k) | per skill, where a bot job exists | every OpInv, UseInv, UseLoc and UseNpc pair the `block*` predicates name, with levels and items set | the popular skills only |
| minigames with state over time (Fishing Trawler, Gnome Restaurant and ball, Kitten care, events) | yes: multi-step flows the bot would have to learn | entry and each step, not a whole game | yes, if anyone plays them |
| multi-player flows (duels, clans, parties, friends, PMs, global chat, trade edges, PvP) | yes, with two or more bots | scripted two-client sequences | the main source of real interleavings |
| account flows (password, recovery, bank PIN) | small ITs | scripted, they are a few packets each | yes, but they carry passwords |
| code behind other confs (OpenPK, 2001scape, Preservation, Cabbage) | no: the bot knows two worlds | yes: it needs no world knowledge beyond the data | only if those worlds are recorded |
| the 12 legacy client protocols (6.7k core) | no: the bot speaks the custom protocol | yes, with a small per-version encoder for the few inbound packets it sends | yes, if players use those clients |
| timed world events (hourly, daily) | a long lease or a `clock_origin` near the boundary | the same | yes |

- **New ITs** are the most expensive per line: each needs bot logic, and each follows one path.
  Worth it only for multi-step flows that an explorer cannot reach without a script: minigames,
  duels, clans and parties.
- **A scripted explorer** is the cheapest route for most of the rest: quests' branches, NPC dialogue,
  commands, item actions, other confs and protocols.
  - **Where:** a sweep class in the bot repo, beside `TransportEntryIT`. It is recordable today
    (`ServerPool.tryAcquireStepped`: one pooled, stepped lease spans many cases, each on a clean
    account).
  - **Inputs:** each case is a `::testreset` (teleport beside the target; the stage, items, levels
    and cache keys the branch reads), then the trigger's packet, then a depth-first walk of the menus
    it opens, replaying the prefix for each unexplored option.
  - **Targets:** taken from the data (every NPC and object spawn, every item), pruned by the ids the
    `block*` predicates name.
  - **Size:** about 2,000 triggers × a few stages × 2.6 options per menu is 10–30k short cases at
    30–60 ticks, 0.3–1.8 M ticks per conf. At 1 KB a tick compressed, that is 0.3–1.8 GB, replayed
    at sweep speed (11–16 ms a tick).
  - **Coverage as its own guide:** run under the JaCoCo agent, add cases for what stays red.
  - It needs no bot planning, is deterministic by construction, and runs unchanged on all six confs.
- **Recordings of real play** are not worth it now:
  - The live servers run the lab fork, not the reference, so the recorder would have to run on a
    reference deployed live.
  - Live ticks run off lockstep and on the wall clock, so files would carry `wallClock` and in-tick
    ASYNC records. Today such a lease cannot replay (`plan.md`: `@WallClock` leases are excluded).
  - Login packets carry passwords and chat carries private text, so they need the redaction design
    `plan.md` asks for.
  - Much of the live population is the bot swarm, running the scripts the ITs already test, so what
    real play adds is mostly multi-player interleavings.

  Worth revisiting once fastrsc runs live (design §5's opt-in regression recorder) and for load and
  interleaving, not for coverage.
- **Not worth reaching** (about 3,800 core lines): Discord, the avatar generator, pcap, the
  websocket and HTTP handlers, the MySQL connection, and the recorder itself. They are not part of
  the contract. The game database's SQLite path is covered where the game uses it.

**Order:**
1. Record the rest of the suite (done: "The whole suite, recorded").
2. Build the explorer for talk, object, item and command triggers on Uranium and Coleslaw, then on
   the other four confs (built, and both worlds recorded: "The explorer"; Preservation, Cabbage and part of
   OpenPK: "Round three"; 2001scape wants the retro protocol).
3. Decide whether fastrsc speaks the legacy protocols; if it does, give the explorer their encoders.
4. Write new ITs only for duels, clans and parties, and the stateful minigames (the duels, trades, clans,
   parties and social flows are built as the explorer's multi-client flows: "Round three").

## Tables

The last column adds the sample. Packages are under `com.openrsc.server`.

### Core packages (all 71)

| Package | Lines | Uncovered | Line cov. | Branch cov. | Line cov. + sample |
|---|---:|---:|---:|---:|---:|
| `net.rsc.parsers.impl` | 4,181 | 3,817 | 8.7% | 7.8% | 8.9% |
| `net.rsc.generators.impl` | 3,836 | 3,336 | 13.0% | 12.3% | 13.0% |
| `net.rsc.handlers` | 4,413 | 2,983 | 32.4% | 25.9% | 33.7% |
| `database.impl.mysql` | 2,375 | 1,502 | 36.8% | 29.7% | 36.8% |
| `net.rsc` | 2,747 | 1,444 | 47.4% | 44.0% | 47.4% |
| `net` | 2,055 | 1,418 | 31.0% | 24.4% | 31.0% |
| `model.entity.player` | 2,852 | 1,324 | 53.6% | 39.2% | 53.9% |
| `avatargenerator` | 1,258 | 1,258 | 0.0% | 0.0% | 0.0% |
| `record` | 1,717 | 1,167 | 32.0% | 25.5% | 32.0% |
| `plugins` | 1,660 | 1,098 | 33.9% | 28.6% | 38.0% |
| (root) | 2,756 | 1,090 | 60.4% | 41.7% | 60.5% |
| `util` | 1,469 | 997 | 32.1% | 23.8% | 32.1% |
| `util.rsc` | 1,612 | 938 | 41.8% | 28.9% | 42.1% |
| `model` | 1,722 | 810 | 53.0% | 46.4% | 53.0% |
| `model.container` | 1,771 | 785 | 55.7% | 46.6% | 55.7% |
| `login` | 905 | 676 | 25.3% | 22.0% | 25.3% |
| `event.rsc.impl.projectile` | 693 | 408 | 41.1% | 25.1% | 41.3% |
| `external` | 1,136 | 361 | 68.2% | 58.0% | 70.1% |
| `content.clan` | 384 | 358 | 6.8% | 6.2% | 6.8% |
| `content` | 522 | 356 | 31.8% | 21.2% | 31.8% |
| `content.party` | 347 | 333 | 4.0% | 1.2% | 4.0% |
| `content.minigame.fishingtrawler` | 312 | 306 | 1.9% | 0.0% | 1.9% |
| `event.custom` | 379 | 299 | 21.1% | 27.9% | 21.1% |
| `model.entity` | 963 | 265 | 72.5% | 54.1% | 72.6% |
| `constants` | 6,273 | 262 | 95.8% | 56.3% | 95.8% |
| `database` | 788 | 254 | 67.8% | 59.9% | 68.0% |
| `model.entity.npc` | 834 | 236 | 71.7% | 59.7% | 72.4% |
| `event.rsc.impl.combat` | 489 | 215 | 56.0% | 50.0% | 56.0% |
| `model.world` | 604 | 198 | 67.2% | 55.5% | 67.9% |
| `content.achievement` | 194 | 184 | 5.2% | 2.0% | 5.2% |
| `io` | 534 | 169 | 68.4% | 63.0% | 68.4% |
| `event.rsc` | 351 | 163 | 53.6% | 57.3% | 55.6% |
| `database.impl.mysql.queries.logging` | 252 | 160 | 36.5% | 14.3% | 36.5% |
| `service` | 340 | 123 | 63.8% | 41.0% | 63.8% |
| `event.rsc.impl` | 273 | 122 | 55.3% | 45.6% | 56.0% |
| `event.rsc.impl.combat.scripts.all` | 280 | 108 | 61.4% | 61.9% | 61.4% |
| `content.market.task` | 310 | 108 | 65.2% | 53.1% | 65.2% |
| `util.rng` | 456 | 93 | 79.6% | 51.2% | 79.6% |
| `event.rsc.handler` | 229 | 92 | 59.8% | 43.2% | 59.8% |
| `model.entity.update` | 187 | 83 | 55.6% | 72.2% | 55.6% |
| `net.rsc.struct.outgoing` | 166 | 50 | 69.9% | 11.1% | 69.9% |
| `plugins.handler` | 186 | 45 | 75.8% | 65.6% | 78.5% |
| `content.market` | 145 | 41 | 71.7% | 50.0% | 71.7% |
| `database.impl.sqlite` | 201 | 40 | 80.1% | 77.1% | 80.1% |
| `model.world.region` | 267 | 38 | 85.8% | 76.6% | 85.8% |
| `plugins.menu` | 37 | 37 | 0.0% | 0.0% | 0.0% |
| `database.patches` | 95 | 32 | 66.3% | 60.0% | 66.3% |
| `util.languages` | 87 | 28 | 67.8% | 40.0% | 67.8% |
| `database.builder` | 24 | 24 | 0.0% | 0.0% | 0.0% |
| `plugins.io` | 85 | 23 | 72.9% | 61.9% | 72.9% |
| `event.rsc.impl.combat.scripts` | 78 | 19 | 75.6% | 83.3% | 75.6% |
| `database.struct` | 63 | 19 | 69.8% | 75.0% | 69.8% |
| `database.queries` | 96 | 18 | 81.2% | 75.0% | 81.2% |
| `model.snapshot` | 25 | 14 | 44.0% | - | 44.0% |
| `database.queries.xmldto` | 16 | 13 | 18.8% | - | 18.8% |
| `net.rsc.struct.incoming` | 38 | 8 | 78.9% | - | 81.6% |
| `constants.custom` | 113 | 8 | 92.9% | 75.0% | 92.9% |
| `content.minigame.combatodyssey` | 82 | 7 | 91.5% | 100.0% | 91.5% |
| `event` | 18 | 6 | 66.7% | - | 66.7% |
| `model.states` | 71 | 3 | 95.8% | 75.0% | 95.8% |
| `model.struct` | 30 | 3 | 90.0% | 25.0% | 90.0% |
| `model.action` | 49 | 2 | 95.9% | 82.1% | 95.9% |
| `database.impl.mysql.queries` | 6 | 2 | 66.7% | - | 66.7% |
| `database.impl.mysql.queries.player.login` | 19 | 1 | 94.7% | 100.0% | 94.7% |
| `database.utils` | 2 | 1 | 50.0% | - | 50.0% |
| `net.rsc.struct` | 3 | 0 | 100.0% | - | 100.0% |
| `util.checked` | 0 | 0 | - | - | - |
| `plugins.triggers` | 0 | 0 | - | - | - |
| `net.rsc.parsers` | 0 | 0 | - | - | - |
| `net.rsc.enums` | 197 | 0 | 100.0% | - | 100.0% |
| `net.rsc.generators` | 0 | 0 | - | - | - |

### Content packages, 40 most uncovered of 87

| Package | Lines | Uncovered | Line cov. | Branch cov. | Line cov. + sample |
|---|---:|---:|---:|---:|---:|
| `plugins.authentic.quests.members` | 11,523 | 9,992 | 13.3% | 13.4% | 22.7% |
| `plugins.authentic.commands` | 7,323 | 6,473 | 11.6% | 15.5% | 11.6% |
| `plugins.authentic.quests.free` | 4,345 | 3,766 | 13.3% | 12.6% | 16.0% |
| `plugins.authentic.quests.members.touristtrap` | 2,936 | 2,558 | 12.9% | 12.5% | 12.9% |
| `plugins.authentic.quests.members.legendsquest.npcs` | 2,286 | 2,185 | 4.4% | 4.0% | 4.4% |
| `plugins.authentic.itemactions` | 1,883 | 1,517 | 19.4% | 19.4% | 21.9% |
| `plugins.custom.minigames` | 1,731 | 1,491 | 13.9% | 12.2% | 13.9% |
| `plugins.authentic.npcs.varrock` | 1,758 | 1,271 | 27.7% | 18.4% | 30.9% |
| `plugins.authentic.quests.members.digsite` | 1,427 | 1,237 | 13.3% | 12.4% | 13.3% |
| `plugins.authentic.quests.members.shilovillage` | 1,464 | 1,140 | 22.1% | 15.6% | 51.7% |
| `plugins.authentic.quests.members.watchtower` | 1,431 | 1,137 | 20.5% | 19.4% | 20.5% |
| `plugins.authentic.quests.members.legendsquest.obstacles` | 1,406 | 1,014 | 27.9% | 21.7% | 27.9% |
| `plugins.authentic.quests.members.grandtree` | 1,291 | 944 | 26.9% | 20.1% | 61.0% |
| `plugins.custom.misc` | 1,415 | 907 | 35.9% | 21.4% | 35.9% |
| `plugins.authentic.misc` | 1,883 | 901 | 52.2% | 36.4% | 52.2% |
| `plugins.authentic.skills.crafting` | 1,067 | 880 | 17.5% | 13.2% | 29.1% |
| `plugins.custom.minigames.micetomeetyou` | 767 | 711 | 7.3% | 8.6% | 35.5% |
| `plugins.authentic.minigames.gnomerestaurant` | 877 | 665 | 24.2% | 4.6% | 24.2% |
| `plugins.authentic.npcs` | 848 | 609 | 28.2% | 15.3% | 28.8% |
| `plugins.authentic.defaults` | 1,226 | 600 | 51.1% | 45.0% | 52.1% |
| `plugins.authentic.minigames.mage_arena` | 665 | 570 | 14.3% | 9.9% | 36.2% |
| `plugins.authentic.npcs.ardougne.west` | 588 | 561 | 4.6% | 4.0% | 4.6% |
| `plugins.authentic.npcs.portsarim` | 927 | 549 | 40.8% | 15.5% | 54.4% |
| `plugins.authentic.npcs.tutorial` | 584 | 514 | 12.0% | 5.5% | 12.0% |
| `plugins.custom.itemactions` | 597 | 493 | 17.4% | 8.8% | 17.6% |
| `plugins.authentic.quests.members.undergroundpass.npcs` | 628 | 480 | 23.6% | 20.2% | 23.6% |
| `plugins.authentic.quests.members.undergroundpass.obstacles` | 1,239 | 478 | 61.4% | 52.9% | 61.4% |
| `plugins.authentic.quests.members.legendsquest.mechanism` | 470 | 448 | 4.7% | 2.4% | 4.7% |
| `plugins.authentic.minigames.gnomebar` | 554 | 437 | 21.1% | 4.1% | 21.1% |
| `plugins.custom.quests.free` | 429 | 425 | 0.9% | 0.0% | 1.4% |
| `plugins.authentic.skills.herblaw` | 585 | 414 | 29.2% | 21.7% | 29.2% |
| `plugins.custom.npcs` | 632 | 410 | 35.1% | 19.8% | 35.1% |
| `plugins.authentic.npcs.draynor` | 402 | 398 | 1.0% | 0.9% | 11.2% |
| `plugins.authentic.skills.smithing` | 676 | 385 | 43.0% | 28.5% | 47.0% |
| `plugins.authentic.npcs.alkharid` | 580 | 361 | 37.8% | 26.6% | 41.6% |
| `plugins.authentic.npcs.shilo` | 506 | 356 | 29.6% | 18.2% | 31.2% |
| `plugins.authentic.npcs.yanille` | 408 | 350 | 14.2% | 6.3% | 14.2% |
| `plugins.authentic.minigames.gnomeball` | 389 | 347 | 10.8% | 10.3% | 10.8% |
| `plugins.authentic.skills.fletching` | 383 | 332 | 13.3% | 4.9% | 13.6% |
| `plugins.custom.minigames.estersbunnies` | 320 | 298 | 6.9% | 1.5% | 6.9% |

### Core files, 30 most uncovered

| # | File | Lines | Uncovered | Line cov. | Branch cov. | Line cov. + sample |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `database.impl.mysql/MySqlGameDatabase.java` | 1,919 | 1,359 | 29.2% | 28.4% | 29.2% |
| 2 | `model.entity.player/Player.java` | 2,205 | 1,001 | 54.6% | 41.5% | 55.1% |
| 3 | `avatargenerator/AvatarGenerator.java` | 951 | 951 | 0.0% | 0.0% | 0.0% |
| 4 | `record/Recorder.java` | 917 | 894 | 2.5% | 1.8% | 2.5% |
| 5 | `net.rsc.handlers/SpellHandler.java` | 1,193 | 891 | 25.3% | 21.6% | 27.2% |
| 6 | `net.rsc/ActionSender.java` | 1,653 | 761 | 54.0% | 54.0% | 54.0% |
| 7 | `net/DiscordService.java` | 673 | 673 | 0.0% | 0.0% | 0.0% |
| 8 | `net.rsc.handlers/InterfaceOptionHandler.java` | 660 | 613 | 7.1% | 5.0% | 7.1% |
| 9 | `plugins/RuneScript.java` | 736 | 604 | 17.9% | 13.4% | 24.7% |
| 10 | `net.rsc.parsers.impl/Payload115Parser.java` | 553 | 553 | 0.0% | 0.0% | 0.0% |
| 11 | `net.rsc.parsers.impl/Payload235Parser.java` | 518 | 518 | 0.0% | 0.0% | 0.0% |
| 12 | `net.rsc/LoginPacketHandler.java` | 594 | 496 | 16.5% | 9.1% | 16.5% |
| 13 | `net.rsc.parsers.impl/Payload140Parser.java` | 471 | 471 | 0.0% | 0.0% | 0.0% |
| 14 | `net.rsc.generators.impl/Payload115Generator.java` | 462 | 462 | 0.0% | 0.0% | 0.0% |
| 15 | `net.rsc.generators.impl/Payload235Generator.java` | 459 | 459 | 0.0% | 0.0% | 0.0% |
| 16 | `plugins/Functions.java` | 831 | 458 | 44.9% | 38.8% | 46.7% |
| 17 | `net.rsc.generators.impl/Payload140Generator.java` | 453 | 453 | 0.0% | 0.0% | 0.0% |
| 18 | `com.openrsc.server/Server.java` | 917 | 442 | 51.8% | 33.6% | 51.8% |
| 19 | `net.rsc.generators.impl/Payload203Generator.java` | 437 | 437 | 0.0% | 0.0% | 0.0% |
| 20 | `net.rsc.parsers.impl/Payload177Parser.java` | 429 | 429 | 0.0% | 0.0% | 0.0% |
| 21 | `net.rsc.parsers.impl/Payload203Parser.java` | 426 | 426 | 0.0% | 0.0% | 0.0% |
| 22 | `net.rsc.generators.impl/Payload177Generator.java` | 424 | 424 | 0.0% | 0.0% | 0.0% |
| 23 | `util/BZLib.java` | 408 | 408 | 0.0% | 0.0% | 0.0% |
| 24 | `net.rsc.parsers.impl/Payload69Parser.java` | 386 | 386 | 0.0% | 0.0% | 0.0% |
| 25 | `net.rsc.parsers.impl/Payload38Parser.java` | 386 | 386 | 0.0% | 0.0% | 0.0% |
| 26 | `com.openrsc.server/GameStateUpdater.java` | 870 | 354 | 59.3% | 46.6% | 59.4% |
| 27 | `net.rsc.handlers/PlayerDuelHandler.java` | 310 | 309 | 0.3% | 0.0% | 0.3% |
| 28 | `avatargenerator/AvatarFormat.java` | 307 | 307 | 0.0% | 0.0% | 0.0% |
| 29 | `content.minigame.fishingtrawler/FishingTrawler.java` | 312 | 306 | 1.9% | 0.0% | 1.9% |
| 30 | `net.rsc.generators.impl/Payload69Generator.java` | 286 | 286 | 0.0% | 0.0% | 0.0% |

### Content files, 50 most uncovered

| # | File | Lines | Uncovered | Line cov. | Branch cov. | Line cov. + sample |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `plugins.authentic.commands/Admins.java` | 2,302 | 2,125 | 7.7% | 15.1% | 7.7% |
| 2 | `plugins.authentic.quests.members.touristtrap/TouristTrap.java` | 2,142 | 1,858 | 13.3% | 12.6% | 13.3% |
| 3 | `plugins.authentic.quests.members/MurderMystery.java` | 1,097 | 1,062 | 3.2% | 3.0% | 3.2% |
| 4 | `plugins.authentic.quests.members.grandtree/GrandTree.java` | 1,160 | 930 | 19.8% | 17.2% | 57.8% |
| 5 | `plugins.authentic.commands/Moderator.java` | 965 | 908 | 5.9% | 11.4% | 5.9% |
| 6 | `plugins.authentic.skills.crafting/Crafting.java` | 1,007 | 844 | 16.2% | 13.1% | 28.5% |
| 7 | `plugins.authentic.commands/Event.java` | 927 | 809 | 12.7% | 12.0% | 12.7% |
| 8 | `plugins.authentic.commands/RegularPlayer.java` | 888 | 809 | 8.9% | 12.9% | 8.9% |
| 9 | `plugins.authentic.quests.members/HazeelCult.java` | 810 | 780 | 3.7% | 2.3% | 3.7% |
| 10 | `plugins.authentic.commands/PlayerModerator.java` | 785 | 758 | 3.4% | 5.9% | 3.4% |
| 11 | `plugins.authentic.quests.members.legendsquest.obstacles/LegendsQuestGameObjects.java` | 935 | 700 | 25.1% | 19.8% | 25.1% |
| 12 | `plugins.authentic.quests.members.touristtrap/Tourist_Trap_Mechanism.java` | 794 | 700 | 11.8% | 12.4% | 11.8% |
| 13 | `plugins.authentic.quests.members.legendsquest.npcs/LegendsQuestGujuo.java` | 670 | 666 | 0.6% | 0.4% | 0.6% |
| 14 | `plugins.authentic.quests.free/DemonSlayer.java` | 707 | 664 | 6.1% | 5.4% | 6.1% |
| 15 | `plugins.authentic.quests.members/BioHazard.java` | 735 | 633 | 13.9% | 12.5% | 52.9% |
| 16 | `plugins.authentic.quests.free/PrinceAliRescue.java` | 643 | 617 | 4.0% | 3.8% | 4.0% |
| 17 | `plugins.authentic.quests.members.watchtower/WatchTowerDialogues.java` | 644 | 613 | 4.8% | 4.2% | 4.8% |
| 18 | `plugins.authentic.quests.members/Jungle_Potion.java` | 609 | 599 | 1.6% | 1.3% | 9.2% |
| 19 | `plugins.authentic.commands/Development.java` | 647 | 594 | 8.2% | 15.9% | 8.2% |
| 20 | `plugins.authentic.quests.members.legendsquest.npcs/LegendsQuestUngadulu.java` | 533 | 525 | 1.5% | 2.8% | 1.5% |
| 21 | `plugins.authentic.quests.members/TreeGnomeVillage.java` | 580 | 505 | 12.9% | 16.6% | 43.6% |
| 22 | `plugins.authentic.itemactions/InvAction.java` | 512 | 497 | 2.9% | 0.0% | 10.2% |
| 23 | `plugins.authentic.quests.members/DwarfCannon.java` | 543 | 489 | 9.9% | 17.5% | 63.4% |
| 24 | `plugins.authentic.defaults/DoorAction.java` | 896 | 465 | 48.1% | 40.6% | 49.6% |
| 25 | `plugins.authentic.minigames.mage_arena/MageArena.java` | 522 | 444 | 14.9% | 11.3% | 34.1% |
| 26 | `plugins.authentic.commands/SuperModerator.java` | 469 | 442 | 5.8% | 9.1% | 5.8% |
| 27 | `plugins.authentic.quests.members/SheepHerder.java` | 472 | 440 | 6.8% | 7.3% | 6.8% |
| 28 | `plugins.authentic.quests.members/FamilyCrest.java` | 480 | 431 | 10.2% | 12.3% | 36.5% |
| 29 | `plugins.authentic.minigames.gnomerestaurant/GnomeRestaurant.java` | 436 | 430 | 1.4% | 1.0% | 1.4% |
| 30 | `plugins.custom.minigames.micetomeetyou/EakTheMouse.java` | 431 | 426 | 1.2% | 3.6% | 14.4% |
| 31 | `plugins.custom.quests.free/PeelingTheOnion.java` | 429 | 425 | 0.9% | 0.0% | 1.4% |
| 32 | `plugins.authentic.quests.members/PlagueCity.java` | 483 | 419 | 13.3% | 13.3% | 13.3% |
| 33 | `plugins.authentic.skills.herblaw/Herblaw.java` | 585 | 414 | 29.2% | 21.7% | 29.2% |
| 34 | `plugins.custom.minigames/ABoneToPick.java` | 395 | 388 | 1.8% | 3.2% | 2.0% |
| 35 | `plugins.authentic.quests.members/FishingContest.java` | 448 | 386 | 13.8% | 13.0% | 13.8% |
| 36 | `plugins.authentic.quests.free/ErnestTheChicken.java` | 441 | 384 | 12.9% | 11.1% | 12.9% |
| 37 | `plugins.authentic.itemactions/Drinkables.java` | 454 | 382 | 15.9% | 21.5% | 15.9% |
| 38 | `plugins.authentic.quests.members/Observatory.java` | 414 | 377 | 8.9% | 11.9% | 8.9% |
| 39 | `plugins.authentic.quests.members/Waterfall_Quest.java` | 592 | 371 | 37.3% | 35.4% | 37.3% |
| 40 | `plugins.authentic.quests.members/FightArena.java` | 388 | 370 | 4.6% | 4.2% | 4.6% |
| 41 | `plugins.custom.minigames/ALumbridgeCarol.java` | 410 | 362 | 11.7% | 7.1% | 11.7% |
| 42 | `plugins.authentic.quests.members/SeaSlug.java` | 435 | 354 | 18.6% | 23.5% | 18.6% |
| 43 | `plugins.authentic.quests.members.shilovillage/ShiloVillageUtils.java` | 359 | 341 | 5.0% | 6.2% | 35.7% |
| 44 | `plugins.authentic.skills.fletching/Fletching.java` | 383 | 332 | 13.3% | 4.9% | 13.6% |
| 45 | `plugins.authentic.quests.members/MerlinsCrystal.java` | 365 | 330 | 9.6% | 11.6% | 51.8% |
| 46 | `plugins.authentic.quests.members/HerosQuest.java` | 446 | 329 | 26.2% | 21.3% | 26.2% |
| 47 | `plugins.authentic.quests.members.shilovillage/ShiloVillageObjects.java` | 570 | 326 | 42.8% | 28.2% | 69.5% |
| 48 | `plugins.authentic.minigames.gnomebar/GnomeBar.java` | 331 | 325 | 1.8% | 1.5% | 1.8% |
| 49 | `plugins.custom.minigames/ArmyOfObscurity.java` | 318 | 314 | 1.3% | 1.8% | 1.3% |
| 50 | `plugins.authentic.quests.members/TempleOfIkov.java` | 390 | 314 | 19.5% | 14.0% | 19.5% |

## Reproducing

JaCoCo 0.8.16 (`org.jacoco:jacoco:0.8.16` from Maven Central), JDK 27.

```sh
# coverage of a corpus: replay it under the agent
JAVA_HOME=~/.asdf/installs/java/temurin-27.0.1+100000004 \
RREC_OPTS="-Xmx1536m -javaagent:<jacoco>/lib/jacocoagent.jar=destfile=<out>/exit.exec,includes=com.openrsc.*,inclnolocationclasses=true,append=false" \
harness/build/install/rrec/bin/rrec verify --target ~/projects/openrsc/fastrsc-corpus/jars/ce5a5ce4c.jar \
    --jobs 1 --log-dir <out>/logs ~/projects/openrsc/fastrsc-corpus/ce5a5ce4c-78edf7901-exit.zst

# classes and sources at ce5a5ce4c
git -C ~/projects/openrsc/fastrsc-reference archive ce5a5ce4c server/src server/plugins | tar -x -C <src>
unzip -q ce5a5ce4c.jar 'com/openrsc/*' -d <classes-core>
unzip -q <data root>/plugins.jar 'com/openrsc/*' -d <classes-plugins>   # the jar's data/plugins.jar

# one report per scope; jacococli merge combines .exec files
java -jar <jacoco>/lib/jacococli.jar report exit.exec --classfiles <classes-core> \
    --sourcefiles <src>/server/src --xml core.xml --csv core.csv --html core-html
java -jar <jacoco>/lib/jacococli.jar report exit.exec --classfiles <classes-plugins> \
    --sourcefiles <src>/server/plugins --xml plugins.xml --csv plugins.csv --html plugins-html

# recording more of the suite (bot worktree fastrsc-reference-it)
flock /tmp/headless-bot-java-build.lock ./gradlew :integration-tests:integrationTest --rerun \
    --no-configuration-cache -Dopenrsc.it.serverJar=<copy of ce5a5ce4c.jar> \
    -Dopenrsc.it.record=~/projects/openrsc/fastrsc-corpus/ce5a5ce4c-8c2855b8b-coverage \
    -Dopenrsc.test.failFast=false -Dit.test=ShiloVillageIT,TreeGnomeVillageIT,...
```

- The run exits 1 whenever `-Dit.test` names classes, because the `FastIntegrationTests` suite
  under that filter finds nothing; read the per-class XMLs.
- `coverage.csv`, one row per source file: `scope` (core or content), `package`, `file`, `lines`,
  then the exit corpus's `line_missed`, `line_covered`, `branch_missed`, `branch_covered`,
  `method_missed` and `method_covered`; `methods_besides_construction` and `of_them_ran` (neither
  `<init>`, `<clinit>` nor `block*`); `on_handlers` and `on_handlers_ran`; then `sample_*` (exit
  corpus plus sample) for lines and branches; then `full_*` (exit corpus plus the whole suite, against
  `7ef722825`'s classes) for lines, branches and handlers that ran. `SavedCharacters.java`, new in
  `7ef722825`, has only `lines` and `full_*`.

## fastrsc's own coverage

Every round above measures the reference: which of upstream's lines a recording ran. A line of fastrsc is proven only
where a replay that matches the reference byte for byte runs it. This measures fastrsc's own lines under the corpora:
the facade the codemod's plugins call (`content-api`), the engine (`server`, `world`), the connections and logins
(`net`, `prelogin`), the backbone, and the content itself (`content`). What no clean replay runs is sorted, set beside the upstream lines it ports, and cut into the
reviewers' work list. The tools are `tools/fcov/`; each run's output goes to `fastrsc-data/scratch/fcov/<label>/`.

### Method

- **On GitHub's runners** (`run.sh <worktree> <label>`): the worktree's committed `HEAD` goes to the replay workflow as
  a lab branch, `gh-replays run --branch --coverage` (`replay-checks.md` §5), which builds it, replays the set (the full
  tier, or `--tier quick`, `--files`) under the agent, and brings everything back age-encrypted; the fetch decrypts it
  into `fastrsc-data/scratch/fcov/<label>/`.
- **One build, read by every report:** the workflow's build job runs `split.sh` over the tree it built: the jar's
  `fastrsc/**` classes are split by the module whose compile output holds the same bytes (`classes/<module>`), kept
  with the modules' sources as built (`src/<module>`), the commit (`commit.txt`) and the live confs' settings
  (`confs.json`). Every report reads those classes, so a class whose bytes differ from what ran counts nothing
  (`classes.log` names any the split could not place, and `report.sh` prints how many differ: none in the trial).
  Builds of one tree compile the same bytes wherever they run.
- **Replays under the agent:** each shard's `rrec verify --no-dump` at 6 jobs (`tools/replays/gh-shard.sh`, as a plain
  run's), with JaCoCo 0.8.16's agent in `RREC_OPTS`: `includes=fastrsc.*,excludes=fastrsc.harness.*`. The agent
  instruments each class as each replay's loader defines it; the harness's classes, which the application loader holds,
  stay out. `--tick-timeout 60000` instead of the default 10 s: the agent slows class loading, and a tick that times out
  says nothing of the code. Each replay's server runs its world feed (`-Drrec.worldFeed=true`), listening on a port of
  its own that nothing reads: the feed's recorder runs every tick, and its HTTP side only opens.
- **A line counts as proven only from a file that replays CLEAN.** The probes are per class, and several files replay
  at once in one JVM, so one run's `.exec` cannot be split by file. Each shard runs in passes instead, each its own
  JVM and `.exec` (`runs/shard-<n>/`):
  - `clean`: the files the set's expected verdicts (`expected.txt`) have CLEAN;
  - `rest`: the other files. What they would add is reported apart, never as proof;
  - `late`: the files `rest` found CLEAN, run again on their own.

  A pass with any file not CLEAN is renamed `<pass>-<k>` and is not proof; its CLEAN files run again, at most three
  times. The proof is every `clean.exec` and `late.exec`; `passes.tsv` gives each file's last verdict, its pass and
  whether that is proof. The expected verdicts only predict the split; the verdicts under the agent decide it. The cost
  is one replay of the set, and a second pass only where the prediction misses.
- **The agent changes no verdict.** Each file's last verdict under the agent is set beside the expected one, as any run's
  is: the run prints what moved and exits 1. For a branch whose verdicts move on purpose, a plain run of the same
  commit (`gh-replays run --branch`) and `compare-verdicts.py` on the two `report.txt` set them side by side.
- **Four tiers** (`report.sh <label>`, one JaCoCo report per module and tier):
  - `proof`, the clean replays;
  - `replays`, the proof with what the files that are not CLEAN add;
  - `diff`, `:server:differentialTest` under the agent (`tests.sh <worktree> <label> diff`, through
    `fcov.init.gradle.kts`): fastrsc's protocol beside the reference jar's parsers, generators and ciphers. The second
    tier of proof against upstream, labelled apart;
  - `tests`, every module's unit and live tests (`tests.sh ... tests`). It says a test runs the line, not that the line
    matches upstream.

  Both test tiers run on GitHub's runners in one `tools/checks/gh-check run --coverage` of the worktree's committed
  `HEAD` (`docs/checks.md`), dealt out to `FCOV_SHARDS` runners (8): the workflow downloads the agent's jar, pinned by
  its SHA-256 as the replays' is, and runs every test task under the tree's `fcov.init.gradle.kts`, each shard writing
  its share of a task's `.exec` into its encrypted results. `tests.sh` fetches them into `tests/check/` and merges each
  task's shards into `tests/<project>-<task>.exec` (`jacococli merge`). A runner runs several test JVMs per task, all
  writing the task's one `.exec`, so the agent appends (`append=true`, each JVM its own session under the agent's file
  lock) to a file emptied first: with `append=false` each JVM's write replaces the one before. The tasks never come
  from the build cache, which would write no `.exec`.
- **Sorting what the proof leaves** (`classify.py <run dir>`): every uncovered line and every missed branch of a
  covered line, first match wins, after `classify6.py`'s rules for the reference:
  - (c) **by path**: the harness (the embedding contract, the replay digest, the test fixtures), ops outside the game
    (metrics, the audit log, the boot's checks and tools, the admin API, the importer), the confs no live world runs
    (2001scape's `retro`, OpenPK's NPCs, pets), and the unsupported staff commands' answer;
  - (c) **by statement**: an `Unreachable` guard's throw, and a facade or engine refusal, from `throw` to its `;`;
  - (c) **by condition**: the enclosing conditions, with a private method's callers', false on both live confs
    (`deploy/radium.conf` and `deploy/kimchi.conf`, as `ConfigParser` reads them, `ConfDump.java`). This takes in
    the settings a live boot refuses (`UnsupportedSettings`), which both confs leave off, and lockstep and the test
    capability, which a live boot has off; a dated window long past; an `on*` handler whose `block*` predicate is false
    on both; a method no main source names; and a legacy family's line whose method has a twin of the same text in another
    family, the twin's line run by a clean replay;
  - (b): the staff commands' files, the stop countdown, staff orders across worlds, and a line whose conditions are
    false for an ordinary player (`isMod()` and the other rank tests);
  - (a-seasonal): Coleslaw's seasonal events, whose flags both live confs have off and an operator turns on for a
    season;
  - (a): the rest. A live player reaches it, whether or not a replay can (TLS and the websocket never are: the harness
    connects over plain sockets).
- **The counterpart** of each (a) and (b) range, at `273e630b6`:
  - the content, line for line: a diff of the codemod's output against upstream's plugin;
  - the facade: the same-named methods of the upstream file it mirrors (`citations.mirror`), and the method's
    citations;
  - the runtime, the engine and the backbone: the `File.java:line` citations in the enclosing method and its Javadoc
    (`tools/upstream/citations.py`), or none.

  Whether the reference ran it: round eight's union (every custom-protocol corpus, at `11159a03b`) with the
  translated corpora's ("Round five (clients), coverage"), upstream's lines followed to `11159a03b` through the
  reference's diff. A line the reference patched counts as neither. `upstream_ran` marks the most suspicious set,
  fastrsc's line run by no clean replay where upstream's counterpart ran: `line:<n>` for the content, where n of the
  range's lines have their own counterpart run; `method` for the facade and the engine, where some line of the cited
  counterpart ran.
- **Calls, for the content.** The reviewers do not read the codemod's text. Each content range lists the facade and
  engine members its bytecode invokes, from `javap`'s line tables, each marked `[unrun]` or `[partly]` by its own proof
  coverage.
- **The work list** (`worklist.tsv`, one row per (a) or (b) range): slice, area, module, file, method, lines, kind
  (`line`, or `branch` for missed branches of covered lines), uncovered lines, missed branches, category, why (the
  rule and the condition), upstream (`S/` the core's root, `P/` the plugins'), where it came from, `ref_covered` (k of
  the counterpart's n code lines the union ran), `upstream_ran`, the calls, and how many of the range's lines the
  non-clean replays, the differential tests and the unit and live tests run. Eight slices (`slices/NN.tsv`,
  `slices.txt`) cut the rows, sorted facade, engine, backbone, then content by primitive, at file boundaries, so that
  the heaviest slice is as light as it can be. A slice's weight is its uncovered lines plus missed branches. Content
  is filed under the primitive it calls most that no clean replay ran, else the one it calls most that one ran in part,
  else the one it calls most.
- **What a clean file proves.** The lines it runs whose effect reaches the bytes or the saved characters the replay
  compares. A line whose output nothing compares (a log line, a metric, the teardown) counts as run all the same; most
  of those are (c). A file that is not CLEAN gives nothing, not even its ticks before the divergence: the `.exec` has
  no ticks.

### The trial

`b62470c93-d0be457-facade` (14 files) and `d34afa26b-rev38` (49) on `fcov` at `aa38ab12`, in
`fastrsc-data/scratch/fcov/trial/`.

- **Verdicts.** Under the agent the facade corpus is 12 CLEAN and 2 DIVERGED, as `ms1`'s plain run. `d34afa26b-rev38`
  is 39 CLEAN and 10 DIVERGED. The newest plain report of it, which `run.sh` took for its prediction, has 49 CLEAN, but
  the corpus is retired (`plan.md`, "The verify list": its ten reordered player updates diverge by design), so the
  first `clean` pass missed and its 39 ran again. `plain.sh` on the same jar: the same verdicts, file for file, at the
  same ticks, on both corpora.
- **Cost.** The agent takes each file's replay time 1.23 times (`d34afa26b-rev38`) and 1.35 times (the facade).
- **The test tiers.** The differential tests pass, 146 of 146. Of the 907 unit and live tests one failed under the agent:
  `AnaTeleportLiveTest` counts wall-clock ticks between two lines and saw 6 for 7 on a loaded box. The tier only marks
  the lines a test runs.
- **Coverage** (`summary.tsv`). Lines; branches in brackets.

| | Lines | proof | + not clean | diff | tests | any tier |
|---|---:|---:|---:|---:|---:|---:|
| `content-api` | 12,100 | 55.9% (24.5%) | +122 | – | 56.8% | 66.9% (36.7%) |
| `server` | 27,757 | 40.0% (28.8%) | +232 | 13.7% | 66.5% | 76.2% (61.5%) |
| `content` | 68,914 | 9.4% (6.4%) | +138 | – | 8.7% | 11.5% (8.3%) |
| `world` | 2,210 | 77.4% (59.6%) | – | – | 83.2% | 83.5% (67.3%) |
| `backbone` | 7,631 | 23.0% (15.1%) | – | – | 92.0% | 92.0% (81.4%) |
| all | 118,612 | 23.4% (14.8%) | +492 | 3.2% | 33.9% | 38.8% (28.8%) |

  The facade's 55.9% is mostly the codemod's id tables (`constants`, 4,168 lines run whole at class load); without
  them the proof runs 33.9% of its lines (2,691 of 7,932) and 24.2% of its branches.
- **The sort** (`classify.txt`), uncovered lines and missed branches of the proof tier:

| | (a) | (a-seasonal) | (b) | (c) |
|---|---:|---:|---:|---:|
| `content-api` | 5,114 / 3,197 | – | 27 / 4 | 196 / 70 |
| `server` | 14,574 / 12,607 | 4 / 2 | 199 / 147 | 1,888 / 1,107 |
| `content` | 53,886 / 36,574 | 2,117 / 1,009 | 5,921 / 3,546 | 509 / 299 |
| `world` | 471 / 483 | 3 / 0 | – | 25 / 14 |
| `backbone` | 3,316 / 1,739 | – | – | 2,558 / 1,337 |
| all | 77,361 / 54,600 | 2,124 / 1,011 | 6,147 / 3,697 | 5,176 / 2,827 |

  (c)'s largest parts: the admin API and the importer 2,104 lines, metrics and the audit log 940, the boot's tools 648,
  conditions false on both live confs 303, methods no main source names 263, the harness 476, OpenPK 137, `Unreachable`
  guards 83, legacy twins 34.
- **Upstream ran, fastrsc's proof did not:** 65,067 of the 85,632 (a) and (b) lines; content 51,443 lines whose own
  counterpart ran, the facade 4,081 and the engine 9,157 by method (1,826 and 1,981 where every counterpart line ran).
  Two corpora against the union of every round: the set means something only after the full run.
- **No counterpart found:** 9,170 lines, mostly the engine's methods without a citation (5,048) and the backbone's
  (2,973), which has none upstream.
- **Slices:** eight of about 18,000 each (uncovered lines plus missed branches). With two corpora the content is seven tenths
  of the weight.

### At milestone 2

`all.sh` runs the steps in order over the set the replay workflow replays (`tools/replays/full-set.corpora`); a corpus
outside it is measured once it is published into the set (`publish-recordings`, `replay-checks.md` §6).

```sh
W=~/projects/openrsc/fastrsc/.worktrees/<checkout>; F=$W/tools/fcov
$F/all.sh $W ms2                  # [--tier quick | --files <corpus>...], as gh-replays run takes them
# the same, by step:
$F/run.sh $W ms2                  # on GitHub: the build, its classes by module, the sources, confs.json; each shard's
                                  # clean, rest and late passes, runs/shard-<n>/passes.tsv
$F/tests.sh $W ms2 both           # the differential tests and every module's tests under the agent, on GitHub
$F/report.sh ms2                  # the four tiers' reports per module, reports/html, summary.tsv
python3 -I $F/classify.py ~/projects/openrsc/fastrsc-data/scratch/fcov/ms2 --worktree $W
```

- **Time,** from the trial's factor over `ms1`'s per-file times (19,122 s over the 31 corpora at `--jobs 2`): the
  replays about 3.5 to 4 hours in one slot, the tests about 50 minutes (the backbone's suites take most), the
  reports and the sort minutes: about 4.5 hours in all.
- **On the build pool, before the replays moved to GitHub,** three corpora (`cda2d0c3c-hostile`, `b62470c93-85b8b88-staff`, `d34afa26b-hostile`, 53 files) at
  `5eaf0629`: the build 1 minute, the replays 4 (3 here: so few files do not pay for each pass's shipping), the differential tests 1, the unit and live tests 3 (28 here), the
  reports and the sort 1. The first differential run on a stage stamp a week old or none also stages
  `authentic-replays` (2.2 GB, `-Preplays.root`), which took 53 minutes. The same run here, `BUILD_POOL=off`:
  the same classes, byte for byte; the same `diff` tier, line for line; the same `proof` but for a line and a branch of
  the audit log's writer and sync threads and the socket's write interest, which run as the threads happen to meet and
  differ as much between two runs on the pool; the `tests` tier 25 lines apart, in tests whose RNG and wall clock
  decide what they run (`NpcDeath`'s drops, the view's offsets, `PgBus`).
- **The test tiers on GitHub's runners** (`tests.sh`, one `gh-check run --coverage` on 8 runners), over the full set's
  coverage run at `042c36e89` (`fastrsc-data/scratch/fcov/gh-tests/`): 1,949 tests, none failed, 2 skipped by their
  own conditions; 7.5 minutes from sending the tree to the merged `.exec` files, and every class's bytes those of the
  replays' build. `diff` 2.9% of all lines (3,897; `ms3` on the pool, 3,814 at `e41ba03`, before `net` and `prelogin`
  left `server`), `tests` 44.3% (59,649 of 134,587; `ms3` 37.0% of 119,967), any tier 84.1%. `classify.py` stops on
  that tree: it looks a `fastrsc.server` class's source up in the `server` module, and `net` and `prelogin` now hold
  some (`protocol/rev235/LoginBlock.java`).

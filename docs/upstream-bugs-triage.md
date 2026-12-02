# Upstream bugs: fix, keep or ask

A triage of every bug in `docs/upstream-bugs.md` that fastrsc still reproduces: each one whose fastrsc column says
it keeps upstream's behaviour, or says n/a where fastrsc has the code path. It covers `main`'s U11–U107 and the
unmerged branches' U108–U120: `ops` holds U108, `notbuilt1` U109–U115, `notbuilt2` U116–U120. Those are the numbers
`notbuilt1`'s `2218f7c` settles.

**The policy** (design §2, the user): *"our intent is not to carry over such obvious bugs surrounding player
handling, duping, etc. However, what is critical to carry over are gameplay quirks that are 'authentic'."* On U42:
*"Bug fixes like that are desired, this is clearly not an authentic quirk of the game, just an implementation bug of
upstream."*

**The classes.**
- **FIX: an implementation bug.** Something Jagex's game would not have done and no player would expect: an
  exception, a wrong index, an off-by-one, a race, a leak, a command that can never work, an overflow, a stuck state, a
  logout caused by a server exception. A FIX can have no visible effect. Its player-impact column says how much it
  matters.
- **KEEP: authentic, intended, or already decided.** This includes code that is wrong but has no observable effect
  on any conf, because there is nothing to fix.
- **ASK: gameplay or balance.** Clearly unintended, but players may have learned it, or the fix changes balance.

**Method.**
- Every upstream line below was re-read at `273e630b6` in `~/projects/openrsc/openrsc-upstream`.
- Confs are upstream's: `uranium.conf`, `preservation.conf`, `rsccoleslaw.conf`, `rsccabbage.conf`, and
  `openpk.conf` where it matters.
- Families: Coleslaw and Cabbage take only the custom client. `custom_sprites` refuses every client below 10000
  (`LoginRequest.java:218-227`). Uranium and Preservation take every family.
- "Recordings" names the corpus files a fix would make diverge, which they would by design, as OpenPK's `points` file
  does.
  - Sources: `docs/content-port.md` §7.5, `docs/plan.md`, the corpora's READMEs and triage files.
  - Also a scan of 2,898 recordings in the 25 current corpora (every corpus under `fastrsc-corpus` but the four
    oldest shakeouts) for the command text players send and the message text the server sends. The scan was
    read-only, with a scratch script that is not committed.
  - "None" means no file reaches the bug, or the fix changes no byte there.

## For the user

1. **U34.** Should poisoned arrows and bolts below dragon poison players, as poisoned darts, knives and dragon arrows
   do? Recommend **fix**: the items exist only to poison, and the change is PvP-only.
2. **U35.** Should bandits, black knights and undead ones aggro from 2, 10 and 3 tiles, as upstream's code intends,
   instead of everyone's 1? Recommend **keep**, unless the rscplus archive shows Jagex's radii.
3. **U36.** Should a player get upstream's intended 5-tick aggression grace after logging in? Recommend **keep**:
   there is no evidence of the grace, and upstream's players never had it.
4. **U40.** Should the custom KBD's bad-luck tiers apply in key order? That would cut the dragon 2h mitigation for
   players at 2,001–3,500 and 4,001–5,000 kills. Recommend **keep**: the fix is a nerf on the live Coleslaw and
   Cabbage economy.
5. **U46** (already in plan.md's "Waiting on you"). Should 196–203 clients get the system-update countdown in
   Jagex's remaining ticks, as 235 does (P7)? Recommend **extend P7**: it is the same truncation.
6. **U68.** Should the ranged skill cape's roll reach twice the max hit (0 to 2·max, not 2·max − 1)? Recommend
   **fix**: it adds one value at the top.
7. **U69.** On Coleslaw and Cabbage, should a respawned NPC wait 1 tick before it aggroes, as upstream's comment says,
   instead of 6? Recommend **keep**: players and the bot have learned the timing, and a 430 ms tick has no authentic
   target.
8. **U103** (P3, decided before the real-client test showed it). Should a player who comes into view and speaks in
   the same tick have a name on the chat line? Recommend **fix narrowly**: write that speaker's appearance ahead of
   its chat in the packet.

One FIX went against a line in design §2: **U28**, where the resolution table said "The over-cap drop stays". That
was the lead's call from the order audit (H3), not the user's. Upstream's own conf comment documents the intent as
waiting, not dropping, and the table now says logins over the cap wait.

## Where the fixes stand (`upfixes`, `upfixes2`)

- **Fixed**, each a design §2 deviation ("Implementation bugs of upstream's, fixed", and the countdown entry for U46)
  with a test that fails without it: U11, U12, U13, U15, U16, U17, U28, U29, U33, U38, U43, U44, U46, U48, U49, U50,
  U53, U55, U56, U64, U65, U70, U72, U74, U75 (one arrow no one owns for a lost one, the lead's decision), U76's guards,
  U78, U79, U80, U81, U82, U86, U89, U90, U93, U94, U99, U100, U103 (for 235), U104, U105, U109, U112, U115, U117 (the
  event before runs out the tick it is superseded in), U118, U119, U122 (filed by `explorer235`), U131 and U132 (filed
  by `coverage5`), U150 and U152 (filed by `coverage6`), U155 (filed by `coverage7`), and those filed with
  `docs/unbuilt.md`'s rows: U161 (a join that throws closes its session; E2), U162 (a ring with no appearance loads as
  wielded; E4), U163 (an authentic registration with no name or no password, refused; P1), U164 (a stack past 2^31-1
  is filled before its rest drops, and the rest stays noted; B8), U165 (a ban or a mute of a staff member of equal or
  higher rank is refused wherever the target is; S10), U166 (a queued sleep word that accepts any answer, on a world
  with special sleep words only; S7) and U167 (the login gear check's last drop is given a slot it can unbox; E1).
  U131 replaces U76's guard at Ernest the Chicken's levers: a player reaches it, not only a fixture, and a lever never
  pulled now reads up where the guard said nothing. Each fix in the plugins, codemod output, carries the marker "a deliberate deviation (design §2,
  Unn)" and a row of `content-port.md` §5.6 (54 sites), which `HandEditsTest` checks; a re-run of the codemod checks
  each row (§5.3).
- **`upfixes2`** added U150 and U33's two sites in `ItemUseOnGroundItem` (`:48`, `:67`, below), both in core code,
  and U80's commands that parse a number from a name, each ending where its parse throws: `::unhash`, also with no
  argument, `::item`'s amount, the NPC commands `::getnpcstats`, `::strpotnpc`, `::combatstylenpc` and
  `::setnpcstats`, `::cycleclothing`, the levels and trials of `::fishingrate`, `::protodarts` and `::lograte`,
  `::points` and `::droptest`. `::fakecrystalchest`'s parse (`Admins.java:565`) needs none: no command reaches it
  (`:270-272` is commented out). `::setwildernessrule`'s second parses (`:2444-2452`) cannot throw: the same arguments
  are parsed in a `try` just before. And U152, as the archives show (below), under the user's rule: upstream's code
  should not throw; where Jagex's recordings show it working better, the recordings decide; where there is no
  evidence and no throw, upstream's stays. U155 (it throws), and U105's refusal paced as the archives show, two ticks
  between Ana's lines (below).
- **U152 against the archives** (`docs/upstream-bugs.md` U152, `docs/upstream-inauthentic.md` G8): followed click by
  click (`tools/authentic-replays`, the NPCs placed from their coordinates packets), the six recordings with the three
  lines hold 70 clicks on the staff. Upstream's code, once its take check runs, matches them but in one case. Both
  refusals come with guardians beside the staff and no guardian line ("I shouldn't steal this" 10 times at the temple,
  "I already have one of those" 3 times), so each comes before the guardian's; "That is not thine to take" (28) comes
  with a guardian about four tiles or nearer, 15 times followed by "You are under attack!"; and the staff goes into the
  pack with no guardian nearer than about four. The case the code as written still gets wrong: a player sided with the
  guardians drops the staff in Lucien's house, far from any guardian, and each of 12 takes is answered "I shouldn't
  steal this", where the code's guardian gate would let it through, so fastrsc's check also blocks at stage 2 or done,
  past upstream's intended code. No recording shows a player holding a staff away from the guardians, nor which refusal
  comes first for a player at stage 2 or done who holds one: there upstream's code decides. The NPC positions are read
  at the click, a tick or more before the take, so the radius is not resolved closer than about a tile.
- **Not fixed:**
  - U76's roam: kept as upstream, the lead's decision. Quest scripts move NPCs far from their walk boxes, and the
    throw on every roam keeps them standing where the quest put them (U76's entry names them).
  - U130 (the Mage Arena's battle mages never strike): kept as upstream, decided by the user. `Detached.ifnearvisnpc`
    throws as upstream's does.
  - U84: fastrsc has no code path. It refuses a 204 login, and 196–203 agree with each other.
  - U51: the two 115 word lists agree on every word the encoder can match. They differ in eight emoticon entries the
    encoder cannot match (about indices 4,038 to 4,047, where the `;` is dropped) and in six words only the inline
    list has (`kokki33`, `fake`, `dice`, `cookery`, `cocktail`, `assault`). This triage and `upstream-bugs.md` also
    disagree on which list is upstream's. Without a 115 client to show which list it decodes with, a change would be
    a guess.
- **Recordings that diverge by design**, each from the first tick its fix reaches (`rrec verify` of each corpus on
  the branch's jar and on `main`'s, `main`'s harness for both; every other file replays as on `main`):
  - `b62470c93-rev69`: all 49, at the login's inventory (U48): 48 at tick 0, `FirstLoginIT…rev69[uranium].33` at
    tick 2.
  - `b62470c93-rev38`: 42 of 49, from the first tick an NPC of index 1,000 or more is in view (U53): 36 at tick 1, the
    others at ticks 2, 8, 23, 28, 31 and 81.
  - `b62470c93-d0be457-facade`: `Facade#retro` (uranium), a 69 client, at its login's inventory on tick 4 (U48), where
    `main` stops at tick 14 on a "not built".
  - `b62470c93-hostile`: `Hostile#settings` (uranium and coleslaw) at tick 17, game setting 3 refused where the
    recording has the logout (U104).
  - `b62470c93-rev235`: none (U103). No file has a player come into view as it speaks; the entry's broader reading,
    any speaker whose appearance is in the packet, changed 21 of the 131 at their first player update with both.
  - None of the 196 to 203 files diverge, against U55's entry above: U55 changes a known bit only for a player a
    known-players packet listed who then comes into view, and these files reach none.
  - The bot's corpora: the files, ticks and fixes are listed in `plan.md`'s entry for `upfixes`.
- **The corpora kept as oracles:** so that 38, 69 and the scripted sessions still have a reference to replay against,
  fastrsc-reference branch `upfixes` makes a lockstep server do what fastrsc's fixes do, one commit per fix, each gated
  on `LOCKSTEP` so a live server is upstream's: U48 and U49 (`Payload69Generator`), U53 and U82, U81
  (`GameStateUpdater`'s retro branches), U104 (`GameSettingHandler`). Its jar is `jars/d34afa26b.jar`; the corpora
  rerecorded on it, as their `b62470c93` namesakes were made, are `d34afa26b-rev69`, `d34afa26b-rev38`,
  `d34afa26b-hostile` and `d34afa26b-d0be457-facade`. Each is CLEAN twice on that jar, SAVED compared, and CLEAN on
  `upfixes` but for the eleven facade files that reach a member only `notbuilt2` builds (each README has the runs). The patched jar replays the
  `b62470c93` namesakes as `upfixes` does, file by file, at the same tick, connection and offset; its other corpora,
  115 to 198, replay CLEAN but a few files that differ at a session-id frame, which `jars/b62470c93.jar` does the same on
  this box under load (the session-id sender's wall-clock timer).
- **Read differently from the entries above:**
  - U72: `equals` alone never sends the line either: the party member's name is the joining player's own
    (`Party.java:31`, `:41`). The fix announces a player who joins a party that already has a leader, which is the
    line's evident intent.
  - U50: the signed length does not throw. `readString` of a negative length reads nothing (`Packet.java:189-195`),
    so the message reads as empty.
  - U33: the same lookup in the taker's region is in `ItemUseOnGroundItem.java:48`, `:67` (an item used on a ground
    item over a region edge). `upfixes2` adds both to the catalogue's entry and fixes them.
  - The recordings named under U29, U76 and U89 are short of what the replays show. U29: round three's
    `MultiClientExplorerIT#other-2[openpk]` renames `explorerb` with `::offensivename` and logs it in again by the
    former name, so `::maxplayersperip` counts 2 where fastrsc counts 1 (tick 1,695). U76's guards: the explorer's
    `quest-004` and `quest-005` set `arrav_gang` to `true`, which `getInt` throws on (`Cache.java:97-99`), in `ShieldOfArrav`. U89: round
    three's `CoverageExplorerIT#talk-003[openpk]` opens a shop with an item past the client's limit (tick 107).
  - U103: only a speaker new to the view moves, its first appearance to the viewer, as the user's decision words it
    ("a speaker who comes into view in the same tick"); the entry's broader "a chat's speaker also has an appearance"
    would also reorder a known speaker's changed appearance, which the client already names. Only 235's order changes,
    the client the nameless line was seen on (`docs/real-client.md` §4.2). The custom client and 69 to 203 write the
    same order (chats, then appearances); whether their clients show the line nameless is not known. Superseded by
    every appearance first to every authentic family, Jagex's order (design §2, the user's decision of 2026-11-16).
  - U53: the clear names the NPC modulo the client's too. Upstream clears by the index as it is (`:159`), which past
    999 names no NPC the client was told of once positions use the modulo.
  - U76: `arrav_gang` is read by predicates many scripts call (`ShieldOfArrav.java:81`, `:86`), so no script can end
    where the throw did. A stored value that is no number reads as neither gang.

## Summary

Impact is to a well-behaved player on the four live confs: none, low, med or high. A fix's size is 1 line, a few
lines, or small (one method or two).

| U | Bug | Class | Live confs | Impact | Fix |
|---|---|---|---|---|---|
| U11 | Digsite trowel `!= -1 \|\| != -2` throws | FIX | all four | none | 1 line |
| U12 | An unanswered menu indexes -1 (Rovin, Community Instructor) | FIX | all four | none | few lines |
| U13 | Custom sleep word drawn one past the list | FIX | all four (custom client) | low | few lines |
| U15 | An invite from an unnamed party logs the inviter out | FIX | Coleslaw, Cabbage | high | few lines |
| U16 | `::clankick` reads `clanSetting[3]` | FIX | Coleslaw, Cabbage | med | 1 line |
| U17 | Party and clan commands throw on a null party or clan | FIX | all four | none | few lines |
| U28 | Logins past five a pass dropped unanswered | FIX | all four | high | small |
| U29 | A former name's login leaks a per-IP count | FIX | all four | med | 1 line |
| U33 | A ground item over a region edge cannot be taken | FIX | all four | low | 1 line |
| U34 | Poisoned arrows and bolts below dragon never poison | ASK | all four | med | 1 line |
| U35 | Every NPC aggroes at `aggro_range` | ASK | all four | med | 1 line |
| U36 | Post-login aggression grace compares ms with s | ASK | all four | low | few lines |
| U37 | `Mob.nextStep` tests `myYBlocked` | KEEP | all four | none | none |
| U38 | `CatGrowthTrigger` without a kitten clears NPC interactions | FIX | all four | med | 1 line |
| U40 | Bad-luck tiers in `HashMap` order | ASK | Coleslaw, Cabbage | med | 1 line |
| U41 | A logging-out party member is not told | KEEP | Coleslaw, Cabbage | none | none |
| U43 | `::unban` of an online player logs it out | FIX | all four (staff) | low | 1 line |
| U44 | NPC loot event lifetime multiplied twice | FIX | all four (staff) | med | 1 line |
| U46 | 196–203 countdown drifts | ASK | Uranium, Preservation | low | 1 line |
| U47 | A magic of 0 shows as 1 | KEEP | all four | none | none |
| U48 | 69: the inventory is always items 0–34 | FIX | Uranium, Preservation (69) | high for 69 | few lines |
| U49 | 69: player chat sent without text | FIX | Uranium, Preservation (69) | high for 69 | few lines |
| U50 | 69: a private message's length is signed | FIX | Uranium, Preservation (69) | low | 1 line |
| U51 | 115: chat coded with two word lists | FIX | Uranium, Preservation (115) | med for 115 | few lines |
| U52 | 115: appearance limit is 140's | KEEP | none | none | none |
| U53 | 38: NPC index past 1023 loses bits | FIX | Uranium, Preservation (38) | med for 38 | 1 line |
| U54 | 233–235: the viewer's appearance id in every entry (P4) | KEEP | Uranium, Preservation | none | none |
| U55 | 196–204: known players stored as appearance ids | FIX | Uranium, Preservation | low | 1 line |
| U56 | Skin colour clamped with the wrong player's limit | FIX | Uranium, Preservation | low | 1 line |
| U64 | A short custom forgot-password gets no answer | FIX | all four (custom) | low | few lines |
| U65 | An authentic registration gets no answer | FIX | Uranium, Preservation | low | few lines |
| U66 | Stock conf refuses client 10010 | KEEP | conf choice | none | none |
| U67 | PvP catch distance truncated to an int | KEEP | all four | none | none |
| U68 | Ranged skill cape never rolls twice the max | ASK | Coleslaw, Cabbage | low | 1 line |
| U69 | Respawned NPC waits 6 ticks to aggro at 430 ms | ASK | Coleslaw, Cabbage | low | 1 line |
| U70 | Tutorial fishing cap set, then exceeded | FIX | all four | none | few lines |
| U71 | `BallProjectileEvent` never clears its attributes | KEEP | all four | none | none |
| U72 | Party join line compared by reference, never sent | FIX | Coleslaw, Cabbage | low | 1 line |
| U73 | A party leave sends `SEND_EXPSHARED` twice | KEEP | Coleslaw, Cabbage | none | none |
| U74 | `player_blocking 2` blocks the walker on its own tile | FIX | none | none | 1 line |
| U75 | `RangeEventNpc` never shoots | FIX | all four (staff) | low | small |
| U76 | Plugins throwing on fixture-only states | FIX (the guards); KEEP (the roam, the lead's decision) | all four (staff, fixtures, quest NPCs) | low | few lines |
| U78 | `::becomenpc` leaks an NPC and its event | FIX | all four (staff) | none | 1 line |
| U79 | `::shootme`, `::npcrangeevent` wrong arguments | FIX | all four (staff) | low | few lines |
| U80 | Staff commands throw on missing arguments | FIX | all four (staff) | none | few lines |
| U81 | 38: a moving player's appearance re-sent every tick | FIX | Uranium, Preservation (38) | none | few lines |
| U82 | 38: retro NPC loops ignore invisibility | FIX | none | none | 1 line |
| U83 | Appearance limits never apply (byte cast) | KEEP | none | none | none |
| U84 | 204: friend world number differs between packets | FIX | Uranium, Preservation (204) | low | 1 line |
| U85 | WebSocket text echoed upper-cased | KEEP | all four | none | none |
| U86 | `KNOWN_PLAYERS` over 500 logs the sender out | FIX | Uranium, Preservation (modified) | none | 1 line |
| U89 | `showShop` ignores a custom client's item limit | FIX | none | none | 1 line |
| U90 | Sleep words and fonts in `listFiles()` order | FIX | operator | none | 1 line |
| U93 | Event profile counted and cleared in one pass | FIX | developer | none | few lines |
| U94 | Discord monitoring limit is 3.6 s | FIX | operator | none | 1 line |
| U96 | `Region.equals`, `includeSelf` inverted | KEEP | none | none | none |
| U97 | `Mob` has `equals` without `hashCode` | KEEP | none | none | none |
| U98 | `random(double, double)` is `high - r*low` | KEEP | none | none | none |
| U99 | A group teleport reaches each player twice | FIX | all four (staff) | low | 1 line |
| U100 | OpenPK points Hits floor sets the current level | FIX | none (OpenPK) | none | 1 line |
| U103 | Nameless chat line for a speaker entering view (P3) | ASK | Uranium, Preservation (235) | low | small |
| U104 | Game setting 3 logs the sender out | FIX | all four (modified custom) | none | 1 line |
| U105 | A teleport holding Ana logs the player out | FIX | all four | high | few lines |
| U107 | Family Crest gauntlets duplicated by death | KEEP | all four | none | none |
| U109 | `::ipmute <ip> 0` unmutes every player online | FIX | all four (staff) | med | 1 line |
| U111 | Ban and unban match names with `LIKE` | KEEP | none | none | none |
| U112 | A ban's staff log names the staff member twice | FIX | all four (staff log) | none | 1 line |
| U115 | `::serverstats` lists no events (U93's twin) | FIX | developer | none | few lines |
| U117 | Each possession adds an event, none stopped | FIX | all four (staff) | low | 1 line |
| U118 | A Lain that stops itself stays Lain | FIX | all four (staff) | low | 1 line |
| U119 | `::weird` casts what Lain possesses to a player | FIX | all four (staff) | none | 1 line |
| U130 | The Mage Arena's battle mages never strike (an NPE stops their event) | KEEP (the user's decision) | all four | med | none |
| U131 | Inspecting a Draynor Manor lever before any pull shows nothing | FIX | all four | low | 1 line |
| U132 | The Legends Quest flame wall hands its dialogue a null Ungadulu | FIX | all four | low | 1 line |
| U150 | A gnome baller whose tackle is called off stands still a tick (an NPE) | FIX | all four | low | 1 line |
| U152 | The Staff of Armadyl is taken as any ground item (the take check throws) | FIX | all four | med | few lines |
| U154 | A Fishing Trawler trip that ends with an empty net leaves its crew aboard | KEEP | all four | med | none |
| U155 | Mice to Meet You's side quest keeps its stage as a long; every later read throws | FIX | Coleslaw and Cabbage | med | 5 lines |
| U160 | A member of a loot-sharing party sees and takes every player's private drop | FIX (the user) | Coleslaw, Cabbage | high | few lines |
| U161 | A login whose join throws leaves the player in the world half logged in | FIX (the lead) | all four (a cache value staff set) | low | few lines |
| U162 | A ring with no appearance wielded in the inventory fails the character's load | FIX (the lead) | Uranium, Preservation (rings only staff make) | med | few lines |
| U163 | An authentic registration with no name or no password makes an account | FIX (the lead) | where `want_packet_register` is on | medium | few lines |
| U164 | A stack past 2^31-1: a full inventory loses what would fill it, a noted rest is un-noted | FIX (the lead) | all four | medium | few lines |
| U165 | A ban or a mute tests the target's rank only while the target is online | FIX (the lead) | all four (staff) | medium | few lines |
| U166 | A queued sleep word that accepts any answer throws on a world with special sleep words only | FIX (the lead) | where the data root holds special sleep words and no ordinary ones | medium | few lines |
| U167 | The login gear check's drop of an item that fits nowhere throws; the item stays worn | FIX (the lead) | Coleslaw, Cabbage | low | one line |

Counts: FIX 60, KEEP 18, ASK 8; 86 in all.
U130 to U132 came from coverage round five: U130 is KEEP, the user's decision; U131 and U132 are FIX. Of U150 to
U153, from coverage round six, U150 and U152 are FIX; U151 and U153 are in password recovery, which fastrsc does
not have (design §2). U154 and U155 came from coverage round seven, triaged by the user's rule for content bugs: a
throw is fixed, and so is what the authentic recordings show working better than upstream; with neither, it is kept
and logged, as it may be authentic jank. U155 throws, so FIX; U154 neither throws nor has evidence, so KEEP. U160, from the
upstream-tracking dry run (`docs/upstream-tracking.md` §5.2), is FIX, the user's decision. U161 to U167 came from building
the pieces of `docs/unbuilt.md`; each throws, loses an item or lets an account be made or a rank be passed over, so each
is FIX, the lead's call under the user's rule.

**Not triaged.**
- Fixed or designed differently: U1–U10, U14, U19 (design §2 now removes the NPC once), U20–U22, U24, U25, U27,
  U30–U32, U39, U42, U45, U46 for 235, U57–U59, U61–U63, U91, U92, U101, U102, U106, U108, U110, U113, U114, U116,
  U120, U151 and U153 (no password recovery).
- No code path in fastrsc:
  - U18: no online monitor; `::mip` only sets a field.
  - U23: `notbuilt1`'s game-log writer is a bounded queue that never throws into the game.
  - U26: no `System.gc()` on a late tick; `ops` calls it only inside `::serverstats`, as upstream's
    `buildProfilingDebugInformation` does.
  - U60, U77, U87, U88, U95.

## FIX

### U11. Digsite trowel: the "nothing" rolls throw

- **Upstream:** `DigsiteDigAreas.java:208` (`selectedItem != -1 || selectedItem != -2`, always true), then
  `give(player, -1 or -2, 1)` throws on a null definition (`Functions.java:545-546`). The level 1 and level 3 digs test
  `!= -1` only, which is right for their tables (`:191`, `:314`).
- **Who:** any player digging the training area with a trowel. All families, all four confs (members).
- **Fix:** `&&` at `:208`.
- **A player sees:** nothing new. The throw is the script's last statement, after "You find nothing", so only the
  server log changes. A plugin's exception ends its task as a normal return does (`PluginHandler.java:257-272`,
  `PluginTask.java:53-62`).
- **Recordings:** none. Three full-suite files reach it, `DigsiteV2IT#completes_from_scratch[uranium].11`,
  `#the_explosive_opens_the_altar[uranium].33` and `DigsiteV2SwarmIT#five_bots_through_the_explosive[uranium].3`,
  and replay the same bytes.

### U12. An unanswered menu indexes a list at -1

- **Upstream:**
  - Captain Rovin: `DemonSlayer.java:211` (`choices.get(choice)`; `:191` tests -1 first).
  - The Community Instructor: `CommunityInstructor.java:55`, `:79`, `:132` (`options.get(menu)`).
- **Who:** a player who lets the menu time out or walks away. All families, all four confs.
- **Fix:** `if (choice == -1) return;` before `:211`, and the same for `menu` before each lookup.
- **A player sees:** nothing new. After the chain comes `switch (cID)` with `cID == -1` (`DemonSlayer.java:220`) or
  the method's end, so returning ends the dialogue where the throw did.
- **Recordings:** none. `ShopStockParityIT#every_shop_catalogue_matches_shop_index[uranium].227` throws 10 times, and
  the explorer's `quest-005` and `talk-001` (Rovin), `cachestage-002` and `talk-007` (the instructor) reach the menus.
  None changes a byte.

### U13. Custom-client sleep word drawn one past the list

- **Upstream:** `CaptchaGenerator.java:83`, `words.get(random(0, words.size()))`, and `random` is inclusive
  (`DataConversions.java:493-494`).
  - `sendEnterSleep` sets the player sleeping first (`ActionSender.java:423`), so the throw leaves the player flagged
    asleep with no sleep screen sent.
  - The bed or sleeping bag skips `startSleepEvent` (`Sleeping.java:25-29`, `:42-43`).
  - With 6,561 words (`conf/server/words.list`), that is one sleep in 6,562.
- **Who:** custom-client players on a data root with no prerendered sleep words, on all four confs. Authentic clients
  get the fixed "asleep" image (`:78-81`). It matters most on Uranium and Preservation, where `want_fatigue` is on.
- **Fix:** draw again while the index equals the size, on the same `sleepword` stream (fastrsc's `Captcha.java:83`).
  Every draw that does not run off the list keeps its word. `random(0, words.size() - 1)` would change every
  generated word.
- **A player sees:** the sleep always opens.
- **Recordings:** none with the redraw. A file changes only if it drew the 6,562nd index. Round four's `settings` and
  `staff` flows on Coleslaw and Cabbage reach the draw.

### U15. An invite from an unnamed party logs the inviter out

- **Upstream:**
  - The create option makes a party with no name (`InterfaceOptionHandler.java:522-524`; the name setters are
    commented out).
  - `PartyInvite.java:142` passes the null name to `sendPartyInvitationGUI` (`ActionSender.java:2429-2434`).
  - `writeString` calls `string.getBytes()` on it (`PacketBuilder.java:166-167`). `processed` returns false
    (`PayloadProcessorManager.java:167-168`), and the inviter is asked to leave, "Malformed packet!"
    (`Player.java:2523-2524`).
  - Two unnamed parties with equal points also make the sort throw (`PartyManager.java:20-21`).
- **Who:** every party leader who invites a player not in combat or the wilderness. That is the normal flow. Custom
  client; Coleslaw and Cabbage.
- **Fix:** write `""` for a null party name in `sendPartyInvitationGUI`, and compare null names as equal in the sort.
- **A player sees:** the invitation opens for the invitee, with an empty party name, and the inviter stays.
- **Recordings:** round three's `MultiClientExplorerIT#party` and `#partykick` on Coleslaw and Cabbage.

### U16. `::clankick` reads index 3 of a three-entry array

- **Upstream:** `RegularPlayer.java:565` (`isAllowed(3, player)`), `Clan.java:18` (`int[3]`), `:219`.
- **Who:** any clan member using the command. Custom; Coleslaw and Cabbage (and OpenPK).
- **Fix:** `isAllowed(0, player)`, the kick setting the interface's kick tests (`InterfaceOptionHandler.java:437`).
- **A player sees:** `::clankick` kicks, or answers "You are not allowed to kick that player."
- **Recordings:** round three's `MultiClientExplorerIT#clan` on Coleslaw, Cabbage and OpenPK, and Cabbage's
  `#other-2` (`::clankick` at tick 1,002). The explorer's command chunks are not in a clan and stop at "You are not
  in a clan." (`RegularPlayer.java:557-560`).

### U17. Party and clan commands throw on a null party or clan, or no argument

- **Upstream:** `::leaveparty` (`RegularPlayer.java:83`), `::shareloot` (`:779`), `::shareexp` (`:796`),
  `::claninvite` outside a clan (`:537`), `::joinclan` with no name (`:768`), `::g` with no text on a
  `want_global_friend` world (`:669`; all four live confs set it).
- **Who:** any player. All families, all four confs.
- **Fix:** return silently where each throws: test the party or clan for null and `args.length` first. Upstream says
  nothing in these cases, so a silent return keeps the bytes. A message ("You are not in a party") would be a small
  visible change, if wanted.
- **A player sees:** nothing new.
- **Recordings:** none. The explorer's command chunks on every conf reach each command.

### U28. Logins past five a pass are dropped unanswered

- **Upstream:** `LoginExecutor.java:64-69` skips a request past `MAX_LOGINS_PER_SERVER_PER_TICK`, and `:131-137`
  removes it anyway. Every conf's comment on the key says "before making others in the queue wait for the next tick"
  (`preservation.conf:30`).
- **Who:** every player logging in during a storm: a restart, a crash, a world opening, a bot swarm. The client waits
  out its own timeout and tries again. All families, all four confs.
- **Fix:** remove only the requests processed, so the rest wait for the next pass. Drop a waiting request whose
  connection has closed. The cap per pass stays.
- **A player sees:** a login a few ticks late instead of a hang and a retry.
- **Recordings:** none. The bot's ITs set the cap to 1000 (`EmbeddedServers.java:71` in headless-bot-java's
  integration tests), so no corpus file meets it.

### U29. A former name's login is counted per IP and never taken back

- **Upstream:** `LoginRequest.java:289` adds the typed name's hash. `PlayerSaveRequest.java:63` removes the
  account's. The swap is at `:182`, `:196`.
- **Who:** the owner of a renamed account who logs in by the former name. Each such login leaks one count until a
  restart, and the IP is then refused (6). `max_players_per_ip` is 3 on Preservation and Cabbage, 10 on Uranium and
  20 on Coleslaw. All families, all four confs.
- **Fix:** add the account's hash at `:289`. fastrsc already tests the account it logs in (design §2); the count
  should follow.
- **A player sees:** no lockout of the IP.
- **Recordings:** none. No corpus logs in by a former name; the rename flows log in by the new one.

### U33. A ground item over a region edge cannot be taken

- **Upstream:** `GroundItemTake.java:65` looks the item up in the taker's region. The walk stops one tile short when
  a mob stands on the item (`:56-57`).
- **Who:** a player taking an item on the far side of a region boundary, standing next to it. All families, all four
  confs.
- **Fix:** look it up in the item's region (`getRegionManager().getRegion(item.getLocation())`).
- **A player sees:** the item picked up.
- **Recordings:** none found.

### U38. `CatGrowthTrigger` fires without a kitten and clears the player's NPC interaction

- **Upstream:**
  - `Player.java:1950-1958` fires the trigger every 50 activity, about every 25 steps. Without a kitten,
    `KittenToCat.blockCatGrowth` is false (`KittenToCat.java:195-196`), so `Default.onCatGrowth` runs, as a no-op.
  - Its script's end clears the player's NPC interaction (`ScriptContext.java:411-429`).
  - So the Sheep Herder player stops facing the sheep, and Digsite's pickpocketed workman is let go.
  - On every live conf: `restrict_item_id` 1289 is above the cat's 1119, so the gate at `:1951` passes.
- **Who:** every player. All families, all four confs.
- **Fix:** fire the trigger only when the player carries a kitten.
- **A player sees:** an NPC interaction is no longer dropped every 25 steps.
- **Recordings:** the full suite's three Sheep Herder files and one Digsite file named in plan.md, "The last three
  engine divergences".

### U43. `::unban` of an online player logs it out as banned

- **Upstream:** `Moderator.java:1196` bans for 0 minutes. `GameDatabase.java:467-469` unregisters an online target,
  forced, before the time is tested (`:471`).
- **Who:** a moderator unbanning a player who is online. All four confs.
- **Fix:** skip the unregister when `bannedForMinutes == 0`.
- **A player sees:** an unban leaves them playing.
- **Recordings:** round three's `MultiClientExplorerIT#other-2` on all five confs (tick 296).

### U44. NPC loot events: a lifetime in ms multiplied again as minutes

- **Upstream:**
  - `HourlyNpcLootEvent.java:46` passes `lifetime * 60 * 1000`, and `NpcLootEvent.java:156`, `:170` multiply by 60,000
    again in `int`.
  - `::chickenevent`'s default of 10 minutes (`Admins.java:2377`) becomes 1,640,261,632 ms, about 19 days. Other
    lifetimes wrap negative: 1, 2 and 15 minutes are removed at once.
  - The stop event's `stop()` (`:174`) stops itself. That is harmless: the loot event is a `SingleEvent` that has
    already run.
- **Who:** event staff's chicken invasions, and every player in Lumbridge while one lasts. All four confs.
- **Fix:** pass the minutes at `HourlyNpcLootEvent.java:46`.
- **A player sees:** the invasion's chickens and its prize leave after their lifetime.
- **Recordings:** round three's `MultiClientExplorerIT#hourly` on Coleslaw, Cabbage and OpenPK, only if a file runs
  10 minutes past the invasion. `::npcevent` passes minutes and is unaffected.

### U48. 69: the inventory packet is always item ids 0 to 34

- **Upstream:** `Payload69Generator.java:229-238` writes ids 0–34 with fixed amounts. The real loop is commented out
  at `:239-251`.
- **Who:** a 69 client, on Uranium and Preservation. It cannot see its own inventory.
- **Fix:** restore the commented loop, checked against a 69 client.
- **A player sees:** their inventory.
- **Recordings:** every file of the `rev69` corpus (49).

### U49. 69: player chat sent without its text

- **Upstream:** `GameStateUpdater.java:796` adds chat as an `RSCString`, and `Payload69Generator.java:311-324` has no
  case for it.
- **Who:** a 69 client, on Uranium and Preservation.
- **Fix:** an `RSCString` case that writes the text as the retro NPC chat does (`GameStateUpdater.java:516-518`).
- **A player sees:** other players' chat.
- **Recordings:** the `rev69` files with public chat.

### U50. 69: a private message's length is a signed byte

- **Upstream:** `Payload69Parser.java:272-273`, and `Payload38Parser.java:272-273` for 38. A message over 127 bytes
  reads a negative length, and `readString` of it reads nothing (`Packet.java:189-195`): the message reads as empty.
- **Who:** a 69 client, on Uranium and Preservation.
- **Fix:** `readUnsignedByte()`.
- **A player sees:** long private messages sent.
- **Recordings:** none.

### U51. 115: chat encoded with a different word list from the one it is decoded with

- **Upstream:** the parser decodes with `StringUtil.getGoodWords()` (`Payload115Parser.java:685-688`), and the
  generator encodes with its own inline 4,229 words (`Payload115Generator.java:550-554`).
- **Who:** a 115 client, on Uranium and Preservation. Words come out as other words.
- **Fix:** one list both ways, the one the 115 client itself uses (the inline list is the candidate), checked
  against a 115 client.
- **A player sees:** chat as it was typed.
- **Recordings:** the `rev115` files with chat.

### U53. 38: an NPC past index 1023 loses bits

- **Upstream:** `GameStateUpdater.java:167`, `:187` pack `index << 6` into a short. `:513`, `:527` send
  `safeNPCIndex`, the index modulo 1000.
- **Who:** a 38 client on a world with more than 1,024 NPCs, which Uranium and Preservation have.
- **Fix:** `safeNPCIndex` in the position packet too. Collisions modulo 1000 stay: the 38 client cannot name more.
- **A player sees:** the right NPC where indices pass 1023.
- **Recordings:** the `rev38` files with such an NPC in view.

### U55. 196–204: the known-players packet stores appearance ids as indices

- **Upstream:** `KnownPlayersHandler.java:13` copies `playerServerAppearanceId[i]` into `knownPlayerPids`.
  `isKnownPlayer` compares it with a server index (`Player.java:4096-4103`) for the known bit
  (`GameStateUpdater.java:441-443`).
- **Who:** 196–204 clients, on Uranium and Preservation. The bit is mostly 0, and wrong when an appearance id equals
  an index.
- **Fix:** `payload.playerServerIndex[i]`.
- **A player sees:** little: fewer appearance requests, and no stale clothes on the rare collision.
- **Recordings:** the files of `rev196`–`rev203` that log in more than once (13 of 49 each), where a second player is
  in view.

### U56. The skin colour is clamped to the described player's limit, not the viewer's

- **Upstream:** `GameStateUpdater.java:997`, `:1005`.
- **Who:** an authentic viewer of a custom-client player with a skin colour past the authentic range, on Uranium and
  Preservation.
- **Fix:** `player.getClientLimitations().maxSkinColor`.
- **A player sees:** a skin colour in range, not an out-of-range value.
- **Recordings:** none.

### U64. A custom forgot-password request with a short username gets no answer

- **Upstream:** `RSCConnectionHandler.java:105`: pre-login packets of 10 bytes or fewer reach no handler, except
  opcode 4 over 8 bytes.
- **Who:** a custom client with a short username. All four confs.
- **Fix:** gate on each opcode's own minimum. fastrsc answers every recovery with the refusal (design §2,
  "No password recovery"), so the short ones should get it too.
- **A player sees:** the refusal, not a hang.
- **Recordings:** none.

### U65. An authentic registration gets no answer

- **Upstream:** `LoginPacketHandler.java:622` (204 and above) and `:672` (177 and below) leave 178–203 unhandled.
  fastrsc builds no authentic registration (`docs/live-readiness.md` A2, the user's Q3), so every family's goes
  unanswered there.
- **Who:** an authentic client trying to register, on Uranium and Preservation.
- **Fix:** answer `UNSUCCESSFUL` and close (as `:669-670` does) for every authentic registration fastrsc does not build.
- **A player sees:** a refusal, not a hang.
- **Recordings:** none.
- **Since:** the authentic registration is built as upstream's (`docs/unbuilt.md` P1), gated on
  `want_packet_register` alone; 178–203 stays refused, with the key on or off.

### U70. Tutorial island's 200 fishing experience cap is set, then exceeded

- **Upstream:** `Player.java:1818-1824` sets 200, and the catch's experience is added after. Its test takes the catch
  before the skilling rate (`:1924`): at Coleslaw's 2, catches run 0, 80, 160, then 240.
- **Who:** new players. All four confs.
- **Fix:** add only `200 - current`, the catch tested as multiplied, so the cap holds at any rate.
- **A player sees:** 200 fishing experience at most on the island, which is the same level.
- **Recordings:** any file that fishes on Tutorial Island past 200 (none identified).

### U72. A party's join line compares names by reference, so it is never sent

- **Upstream:** `Party.java:41` (`!=` on two references to one string).
- **Who:** party members on Coleslaw and Cabbage.
- **Fix:** `equals`.
- **A player sees:** "X has joined the party!" in party chat, a line upstream never sends.
- **Recordings:** round three's `party` and `partykick` flows on Coleslaw and Cabbage.

### U74. `player_blocking 2` blocks the walker on its own tile

- **Upstream:** `Region.java:232` (`includeSelf` false filters no one), `PathValidation.java:631-632`.
- **Who:** no shipped conf. Uranium, Coleslaw and Cabbage use 0, Preservation 1.
- **Fix:** exclude the walker.
- **A player sees:** nothing on the live confs.
- **Recordings:** none.

### U75. `RangeEventNpc` never shoots

- **Upstream:** `RangeEventNpc.java:88` damages through `getPlayerOwner()`, null for an NPC, which throws in
  `RangeUtils.java:233-234`. `:54`, `:61` cast the victim to `Player`. `:65` repeats `:58`'s test.
- **Who:** staff's `::npcrangeevent`. All four confs.
- **Fix:** take the owner as a `Mob`, and test the victim's type.
- **A player sees:** a staff-made NPC archer that shoots.
- **Recordings:** the explorer `args-001` files that run `::npcrangeevent` (Uranium's at tick 212).

### U76. Plugins that throw on states only a test fixture or staff makes

- **Upstream:**
  - An NPC more than eight tiles outside its walk box throws on every roam: `Npc.java:1126-1127`, `random(low, high)`
    with low above high. A chase turns back at the box plus four (`NpcBehavior.java:189-199`), but quest scripts
    teleport NPCs far from their boxes, and staff move them: it is player-reachable, not staff-only.
  - `MageArena.java:75`, `:808`; `ErnestTheChicken.java:216`; `ShieldOfArrav.java:81`; `MagicInstructor.java:80`.
- **Who:** the guards, fixtures and staff; the roam, quest NPCs too. All four confs.
- **Fix:** guard each cache read with `hasKey`, ending the script where the throw did. The roam is KEEP (the lead's
  decision): its throw is what keeps a quest NPC standing where its quest put it.
- **Why the roam is kept:** in round five's player flows (`b62470c93-29618c24e-explorer5`) quest scripts leave City
  Guards (691) at (650, 3554), boxes near (635, 793); the khazard warlord (410) at (655, 447), box 667–673 × 590–599;
  a Mourner (495) at (618, 589), box 627–637 × 1509–1519; and General Khazard (383) at (620, 700), box 607–625 ×
  1651–1669, each throwing on every roam, up to 254 times a session. A clamp to the walk box sent them roaming back
  towards boxes on other planes mid-quest, and `deep-005` cabbage, `deep-011` cabbage and preservation, `deep-018`
  cabbage, `deep-019` cabbage and `deeptalk-004` preservation diverged from tick 200 on.
- **Recordings:** the guards change none.

### U78. `::becomenpc` leaks an NPC and its stat restoration event per use

- **Upstream:** `PlayerModerator.java:1202` makes an `Npc` only for its definition. It stays in the region at (0, 0),
  and its restoration event (`Npc.java:137`) runs for good.
- **Who:** moderators. All four confs.
- **Fix:** `EntityHandler.getNpcDef(id)`.
- **A player sees:** nothing; nobody views (0, 0).
- **Recordings:** none expected. The explorer's `cmd-g1-001` files, `Facade#morph` and round four's `staff` flows
  reach it.

### U79. `::shootme` and `::npcrangeevent` read the wrong arguments and test late

- **Upstream:**
  - `::shootme` reads `args[2]` and `args[3]` under `length >= 2` and `>= 3` (`Admins.java:2539-2554`), and refuses
    unless an NPC 11 stands near, which it never uses (`:2529-2533`).
  - `::npcrangeevent` reads `n.getX()` (`:2581`) before the null test (`:2582`).
- **Who:** admins. All four confs.
- **Fix:** `args[1]`, `args[2]`; drop the NPC 11 lookup; test `n` first.
- **A player sees:** the commands work.
- **Recordings:** the explorer `args-001` files where `::shootme` was refused for want of an NPC 11.

### U80. Staff commands that throw on missing or wrong arguments

- **Upstream:** `RegularPlayer.java:467`; `PlayerModerator.java:840`, `:954`; `Development.java:765`, `:834`;
  `Admins.java:1199`, `:2612`; `Auctioneers.java:58`, `:106`, `:123`.
- **Who:** staff. All four confs.
- **Fix:** `return` after each usage line, and test lengths and nulls, silently.
- **A player sees:** nothing new; the usage line is already the last thing sent.
- **Recordings:** none.

### U81. 38: a moving player's appearance is sent again every tick

- **Upstream:** `GameStateUpdater.java:320-328` drops a moved player and forgets its appearance (`:328`), so it is
  new again.
- **Who:** a 38 client on Uranium and Preservation, watching another player move.
- The 38 client keeps each player by server index (mudclient38-deob `mudclient.java:2042-2064`). It asks for the
  appearances it lacks with opcode 254 and the id it holds (`:2088-2099`), so the re-send only costs bandwidth.
- **Fix:** keep the known appearance across the same-tick removal.
- **A player sees:** nothing.
- **Recordings:** the `rev38` files with a second, moving player in view.

### U82. 38: the retro NPC loops ignore NPC invisibility

- **Upstream:** `GameStateUpdater.java:156`, `:176-178`.
- **Who:** none live. Invisible NPCs are on only on Coleslaw and Cabbage, which refuse every client below 10000.
- **Fix:** add `isInvisibleTo` as the modern loop has it (`:211`).
- **Recordings:** none.

### U84. The friend list's same-world number differs between the list and an update

- **Upstream:** `ActionSender.java:512` (`< 203 ? 99 : 255`) and `:604` (`== 203 ? 255 : 99`) disagree for 204 only.
- **Who:** a client reporting 204, on Uranium and Preservation.
- **Fix:** one test in both places. Which value 204 takes needs a 204 client.
- **A player sees:** a friend on the same world shown the same way by both packets.
- **Recordings:** none (no 204 corpus).

### U86. `KNOWN_PLAYERS` with more than 500 entries throws

- **Upstream:** `KnownPlayersHandler.java:11-14` writes into 500-long arrays (`Player.java:158-159`).
- **Who:** a modified 38, 69 or 196–203 client, on Uranium and Preservation; "Malformed packet!" (hardening.md C4).
- **Fix:** `Math.min(payload.playerCount, knownPlayerPids.length)`.
- **A player sees:** nothing; a real client never sends 500.
- **Recordings:** none.

### U89. `showShop` ignores a custom client's own item limit

- **Upstream:** `ActionSender.java:1945-1947`. A custom client's limit is taken as `NOTHING` (-1), which compares as
  the unsigned maximum, so the world's limit always wins.
- **Who:** a custom client older than the world's items. None of the live clients is.
- **Fix:** the client's `maxItemId` when it has one.
- **Recordings:** none.

### U90. Sleep words and fonts load in `listFiles()` order

- **Upstream:** `CaptchaGenerator.java:96`, `:148`, `:377`.
- **Who:** the operator. One data root indexes its words differently on two filesystems.
- **Fix:** sort the lists. plan.md already holds this for the next re-record.
- **Recordings:** none on the same filesystem; the next re-record takes it.

### U93 and U115. The event profile is counted and cleared in the same pass

- **Upstream:** `GameEventHandler.java:73-82`, every tick from `Server.java:739`, so `buildProfilingDebugInformation`
  (`:147`) lists no events. U115 is the same bug as U93, found again on `notbuilt1`.
- **Who:** developers' `::serverstats`, which on upstream says "Events: 0" and lists none.
- **Fix:** clear the counts at the start of the pass, and list the store's events by name.
- **Decided:** FIX. fastrsc counts the store's events by name when `::serverstats` asks, and lists them
  (`GameEventHandler`, `ServerStatsLiveTest`).
- **Recordings:** none (no corpus runs `::serverstats`).

### U94. Discord monitoring's hourly limit is 3.6 s

- **Upstream:** `DiscordService.java:555` (`+ 3600` on milliseconds).
- **Who:** the operator of a conf with `want_discord_monitoring_updates`. Uranium's conf turns it on; the
  deployment's confs want no webhook.
- **Fix:** `+ 3600 * 1000`.
- **Decided:** FIX. fastrsc's limit is an hour (`DiscordWebhooks`,
  `DiscordWebhooksTest#the_monitoring_line_goes_at_most_once_an_hour`).
- **Recordings:** none.

### U99. A group teleport reaches each player it moves twice

- **Upstream:** `Event.java:1327-1350` walks the region's live player list (`Region.java:29`, `:102-104`). A teleport
  within the region puts the player at the end, so it is moved and told twice.
- **Who:** players gathered by staff. All four confs.
- **Fix:** iterate a copy of the region's players.
- **A player sees:** one "You have been teleported to …" line.
- **Recordings:** round three's `MultiClientExplorerIT#other-1` on all five confs.

### U100. The OpenPK points' Hits floor sets the current level, not the maximum

- **Upstream:** `InterfaceOptionHandler.java:754-756`; `Skills.java:100-104` is `model/Skills.java`, since there are two
  files of that name.
- **Who:** OpenPK only.
- **Fix:** `setExperience(HITS, 4616)`.
- **Recordings:** OpenPK's `points` flow, already outside the contract at tick 133 by U4's refusal.

### U104. Game setting 3 logs its sender out

- **Upstream:** `GameSettingHandler.java:117` stores a custom client's setting into a three-entry array
  (`PlayerSettings.java:35`, `:108`). The exception is the "Malformed packet!" logout.
- **Who:** a modified custom client. The shipped custom client sends indexes 0–2, 9, 11 and 16–46, never 3 (Client_Base
  `mudclient.java`, every `newPacket(111)`). All four confs.
- **Fix:** refuse an index past the array, as `:15-18` refuses one past 99.
- **A player sees:** nothing.
- **Recordings:** none (round four's `settings` flow leaves 3 out).

### U105. A teleport while holding Ana in a barrel logs the player out

- **Upstream:** `SpellHandler.java:1832-1837` calls `mes()` and `delay()` from the spell's packet handler. `mes`
  dereferences the thread's plugin task, null off a plugin thread (`Functions.java:197`). The packet fails, and the
  player is asked to leave, "Malformed packet!".
- **Who:** any player in Tourist Trap who casts a teleport carrying Ana, an obvious thing to try in the mine. All
  families, all four confs.
- **Fix:** `player.message` for both lines, as the branches beside it do (`:1824-1825`), and refuse.
- **A player sees:** "You can't teleport while holding Ana," and "It's just too difficult to concentrate.", in one
  tick instead of three apart, and stays logged in.
- **Decided:** FIX as the archives show, under the user's rule (where a fix is made, follow the recordings): the
  second line two ticks after the first, both game messages, the caster busy between, as all 7 casts in the rscplus
  archives' 2 recordings have it (R-36f7cd79 at 1:22:48.08 and 1:22:49.32, server packets 18099 and 18104), and a
  cast between the lines has no answer, as the one seen there. The wilderness refusal beside it stays in one tick, as
  in each of the archives' 13 (`docs/upstream-bugs.md` U105).
- **Recordings:** none in the corpora.

### U109. `::ipmute <ip> 0` lifts the mute of every player online

- **Upstream:** `SuperModerator.java:666-668` sets `setMuteExpires(0)` on every player of the world.
- **Who:** every muted player online when a super moderator lifts one IP's mute. All four confs.
- **Fix:** only the players whose `getCurrentIP()` is the IP.
- **A player sees:** other players' mutes stay.
- **Recordings:** `Facade#ipban` in the facade corpus (`ipmute 10.1.2.9 0`).

### U112. A ban's staff log names the banning staff member twice

- **Upstream:** `GameDatabase.java:472`, `:474` ("<staff> was banned by <staff>").
- **Who:** whoever reads the staff log.
- **Fix:** the banned name first.
- **Recordings:** the staff corpus's `Hostile#staff-ban`, only where game-log rows are compared.

### U117. Each possession adds a possession event; none before it is stopped

- **Upstream:** `Mob.java:486-525` makes a new `ALLOW_MULTIPLE` event and overwrites `possessionEvent`. A re-find of
  a relogged possessee calls `setPossessing` from inside the event (`:503`), adding another.
- **Who:** event staff. All four confs.
- **Fix:** stop the previous `possessionEvent` before making the new one.
- **Recordings:** `Facade#possess`, `Facade#lain`, round four's `MultiClientExplorerIT#staff` on all four confs.

### U118. A Lain that stops itself leaves `isLain` true

- **Upstream:** `Mob.java:559`, `:580` stop the event and keep `LAINEvent`. `isLain` is `LAINEvent != null`
  (`:1016-1018`). The player stays Lain (`PlayerModerator.java:1284-1286`, `Event.java:634`, `:652`).
- **Who:** event staff. All four confs.
- **Fix:** `LAINEvent = null` beside each `stop()`.
- **Recordings:** `Facade#lain` and round four's `staff` flows ("Commencing extended observation").

### U119. `::weird` casts what Lain possesses to a player

- **Upstream:** `Event.java:654` (`(Player) player.getPossessing()`), null after U118 or an NPC after `::pnpc`.
- **Who:** event staff. All four confs.
- **Fix:** test `instanceof Player`.
- **Recordings:** none known.

### U130. The Mage Arena's battle mages never strike

- **Upstream:** the arena's learn-spell event finds the battle mage with `ifnearvisnpc` (`MageArena.java:244`), a
  plugin-thread function, from the event thread; the NPE stops the event (`Functions.java:609`,
  `GameTickEvent.java:60-62`). It has set attack and strength to 0 just before (`:236-243`), so a player who casts at
  a battle mage is drained once and never struck.
- **Authentic RSC:** the battle mages strike. The rscplus archives have 21 "feel the wrath of Saradomin" and 27 "feel
  the wrath of guthix" lines from the mages in four and three recordings: R-f83be680 at 0:02:37.30 (server packet
  661), R-a414a9ac at 0:10:36.76 (packet 3243), and R-e53633bf at 0:21:25.60 (packet 5642). The mage of
  the player's own god says "hail <god>" instead (20 Zamorak lines, one Saradomin, the same recordings), a line
  upstream does not have.
- **The drain, authentic:** attack and strength go to 0 as the player passes the barrier inward (R-a414a9ac at
  0:05:56.86 and 0:10:22.72, 1.3 s after "the barrier is checking your person for weapons") and back to their
  maximum on the way out (0:04:00.36, with "you pass through the mystical barrier"). Inside, they come back a level
  a minute, and a strike does not drain them: in R-a414a9ac the mages strike at 0:03:02.40 and 0:03:44.82 with
  both at 2 and 3, and both go on rising (3 at 0:03:13.34) until the player leaves. Upstream drains in Kolodion's
  talk and duel (`:73-74`, `:200-201`) and in this event, before each strike (`:236-243`); its barrier drains
  nothing.
- **Decided:** KEEP, the user's decision. The fix alone would drain a player at every strike, which neither upstream
  nor Jagex does, and the authentic arena (the drain at the barrier, no drain at a strike, "hail") was not chosen
  either; bots that train the arena on upstream today have never met a strike. The barrier drain and the "hail"
  line stay inauthentic differences for `docs/upstream-inauthentic.md`.
- **Who:** any player training the god spells, all four confs.
- **A player sees:** after the fix, the mage beside them strike with its god spell and its line, 2 damage or 8% of
  their hits.
- **Recordings:** round five's `magearena[cabbage]` (the only file that reaches it).

### U131. Inspecting a Draynor Manor lever before any pull shows nothing

- **Upstream:** "inspect" reads a cache key that only the first pull stores and the ladder out removes
  (`ErnestTheChicken.java:199-217`, `:220-226`, `:149-160`); the NoSuchElementException ends the action
  (`PluginHandler.java:261-266`).
- **On upstream today:** the click does nothing: no message, nothing else changed.
- **Meant:** "The lever is up". The first pull sets all six to up before it moves one (`:220-226`), and the archives'
  first pulls say "You pull lever A down".
- **Proposed:** FIX, `hasKey(leverName) && getBoolean(leverName)`.
- **Who:** any player in the basement, all four confs. **Recordings:** round five's `deep-001` on Preservation and
  Cabbage.

### U132. The Legends Quest flame wall hands its dialogue a null Ungadulu

- **Upstream:** with no Ungadulu within eight tiles, both branches spawn one for five minutes and drop the NPC
  `addnpc` returns (`LegendsQuestWallObjects.java:204-208`, `:213-218`); the dialogue throws at `n.getID()`
  (`LegendsQuestUngadulu.java:681`).
- **On upstream today:** "You see a white clad figure in the midst of the flames..." and the action ends; Ungadulu
  stands in the flames for five minutes, and the next investigate starts his dialogue.
- **Meant:** the spawned Ungadulu speaks at once, as when he is already there.
- **Proposed:** FIX, `ungadulu = addnpc(...)` at both sites.
- **Who:** any player at the wall without Ungadulu near, all four confs. **Recordings:** round five's `deep-015` on
  Preservation and Cabbage.

### U150. A gnome baller whose tackle is called off stands still a tick

- **Upstream:** `handleTackle` sends the gnome back to roaming, which forgets the target, then tests
  `target.isPlayer()` (`NpcBehavior.java:285-293`, `:457-461`); the NPE skips the NPC's step that tick
  (`GameStateUpdater.java:1318-1320`, `Npc.java:975-977`).
- **On upstream today:** a gnome that gives up a tackle (the ball carrier busy, fighting, gone or out of its box)
  stands still one tick, then roams.
- **Meant:** it roams at once, as every other way out of `TACKLE` does.
- **Proposed:** FIX, `else if (target.isPlayer())`. A gnome's walk moves by a tick; the tackle's own odds and
  messages, which the archives show ("the gnome trys to tackle you" 525 times in 17 recordings), do not change.
- **Who:** any player on the pitch, all four confs. **Recordings:** round six's `gnomeball` on all four, 4 to 37
  times a game (98 in all on main's jar), which replay clean on the fix: a gnome baller's 3x3 box leaves it no step
  pending when a tackle is called off there (`docs/upstream-bugs.md` U150).

### U152. The Staff of Armadyl is taken as any ground item

- **Upstream:** the take's `block` predicate calls `ifnearvisnpc` on the game thread (`TempleOfIkov.java:542-547`),
  which throws for want of a script context (`Functions.java:630`); the handler then runs `Default`'s take
  (`PluginHandler.java:209-222`), never the plugin's (`TempleOfIkov.java:569-583`).
- **On upstream today:** the staff goes into the pack at any stage, with one already held, and with a guardian
  beside it; no guardian speaks or chases.
- **Authentic RSC:** the rscplus archives have the guardians' "That is not thine to take" 28 times in 3 recordings,
  "I shouldn't steal this" 23 times in 4 and "I already have one of those" 3 times in 1.
- **Proposed:** FIX, the guardian found over the view area without the script context. Lucien's side of the quest
  then meets the guardians as Jagex's did.
- **Decided:** FIX as the archives show, the user's decision: the guardian found over the view area, and the check
  also blocking at stage 2 or done wherever the staff lies, past upstream's intended code. Followed click by click, the
  archives agree with the code as written but at Lucien's house, where a player at stage 2 is refused with no guardian
  near ("Where the fixes stand" above; `docs/upstream-bugs.md` U152; `docs/upstream-inauthentic.md` G8).
- **Who:** any player in the Temple of Ikov, all four confs. **Recordings:** round six's `aim-021` on Cabbage and on
  Preservation, the only files that click the staff (their inbound bytes; not `aim-025`, as first filed), which
  diverge at the take, ticks 312 and 5225.

### U155. Mice to Meet You's side quest keeps its stage as a long

- **Upstream:** the five writes of `restore_friends_sidequest` call `store(key, n)` on an int, which resolves to
  `store(String, long)` (`EakTheMouse.java:231`, `:312`; `Death.java:390`, `:396`, `:406`; `Cache.java:74-76`); the
  three reads call `getInt`, which throws for a `Long` (`EakTheMouse.java:211`, `:249`; `Death.java:382`;
  `Cache.java:87-100`).
- **On upstream today:** once the side quest starts, Death's farm dialogue ends after its greeting and Eak's uses on
  rats and on Ester do nothing; the side quest cannot be finished.
- **Proposed:** FIX (it throws), `set(key, n)` at the five writes.
- **Decided:** FIX (it throws), `set(key, n)` at the five writes (`content-port.md` §5.6).
- **Who:** players holding Eak the Mouse, Coleslaw and Cabbage, the event on or off: the plugin runs either way, and
  Death's branch with the event off writes the stage too (`Death.java:392-397`). **Recordings:** round seven's
  `season7-001` on Cabbage, `mice_to_meet_you` on (two throws), which diverges on the fix at the stage's first write
  (tick 2459, the players' cache digest). So do eight more on all four confs, where the explorer's `::testreset` sets
  the stage and puts the player beside Death (spawned where custom quests are off), whose event-off branch writes it:
  `season-002` and `season-004` (Cabbage), `deeptalk-022` (Cabbage), `deeptalk-028` (Preservation) and
  `cachestage-004` (Coleslaw, Uranium, Cabbage, Preservation); the event being off does not keep a file clean
  (`docs/upstream-bugs.md` U155).

### U160. A member of a loot-sharing party sees and takes every player's private drop

- **Upstream:** `belongsTo` returns true for any member of a party of two or more whose leader shares loot, without
  looking at the item's owner (`GroundItem.java:107-117`). The item is then visible at once (`:147-149`) and the take
  is not refused (`GroundItemTake.java:61`, `ViewArea.java:78`).
- **On upstream today:** two players form a party and the leader turns loot sharing on with `::shareloot`. Either
  member sees any other player's drop from its first tick and can take it during the owner's private minute; the
  party clause also lifts an iron man's refusal of other players' loot.
- **Meant:** upstream's own fix, `dc246fad1` on `perf/ground-item-crowds` (not yet on `develop`): a member shares only
  an item whose owner is online and in the same party, the leader sharing loot.
- **Decided:** FIX, by the user, as a design §2 deviation that matches `dc246fad1`, so the bump that brings it in
  retires the deviation. Fixed (`LootShareLiveTest`).
- **Who:** any player near a loot-sharing party, Coleslaw and Cabbage (`want_parties`). **Recordings:** none of the
  corpora forms a party with a second member. The dry run's `share-loot` scenario (`docs/upstream-tracking.md` §5.2)
  shows both halves on the reference: on `b62470c93` the member is sent the coins and takes them; with `dc246fad1`
  neither.

### U161. A login whose join throws leaves the player in the world half logged in

- **Upstream:** `sendLogin` registers the player and catches what the rest of it throws (`ActionSender.java:2067`,
  `:2166-2168`); the "Login Player" event's own catch takes the rest (`LoginRequest.java:144-158`,
  `GameTickEvent.java:57-64`). A stored `openpk_points` that is not a Long throws in `sendLogin` (`:2116`), so the player
  is in the world without the update packets, the wake-up or the friends and ignore lists.
- **Who:** on the four confs, a player a super moderator gave an `openpk_points` with `::setcache`, which stores an int
  (`SuperModerator.java:127-128`), at every login after; in fastrsc, any join that throws.
- **Fix:** close that session at the tick's logout, its queued packets sent and its character saved; the tick and the
  other joins run on.
- **A player sees:** the connection closed, where upstream leaves a half-drawn login.
- **Recordings:** none.

### U162. A ring with no appearance wielded in the inventory fails the character's load

- **Upstream:** the inventory's load wears each wielded item (`Inventory.java:45-60`); a slot-13 ring with no appearance
  goes to `exitMorph` (`Player.java:3037-3040`), which reads the inventory not yet set (`:4078`,
  `PlayerService.java:226-228`): the load throws and fails (`PlayerService.java:72-78`), at every login.
- **Who:** a player wielding a ring of recoil to a dwarven ring (1314 to 1320) in the inventory, on Uranium or
  Preservation, where only staff can make one.
- **Fix:** load the ring as wielded and leave what is shown, as leaving a morph the player is not in would.
- **A player sees:** a login, where upstream's never completes.
- **Recordings:** none.

### U163. An authentic registration with no name or no password makes an account

- **Upstream:** `validateRegister` tests no length of name or password (`CharacterCreateRequest.java:222-297`), so a
  name's hash of 0 or a blank password makes an account (`LoginPacketHandler.java:589-591`, `:623-654`, `:673-708`).
- **Who:** a hand-made packet, on a world with `want_packet_register` on.
- **Fix:** refuse it with `UNSUCCESSFUL` and close.
- **A player sees:** nothing; no client sends one.
- **Recordings:** none.

### U164. A stack past 2^31-1: a full inventory loses what would fill it, a noted rest is un-noted

- **Upstream:** with no slot for the second stack `Inventory.add` drops the rest and returns before filling the first
  (`Inventory.java:201-211`, `:214`); the rest is made un-noted (`:199`).
- **Who:** a player holding a stack within an add of 2,147,483,647, coins in practice; any of the four worlds.
- **Fix:** fill the first stack, then drop the rest; keep the rest noted.
- **A player sees:** all of what was added, in the stack and at their feet, where upstream's stack stays short; a noted
  rest as notes.
- **Recordings:** none.

### U165. A ban or a mute tests the target's rank only while the target is online

- **Upstream:** `::ban`, `::mute`, `::gmute`, `::ipban` and `::ipmute` refuse a staff member of equal or greater rank
  only inside `targetPlayer != null` (`Moderator.java:1240-1245`, `PlayerModerator.java:405-412`,
  `SuperModerator.java:555-558`, `:657-660`); an offline target is never tested.
- **Who:** a moderator or super moderator, of a higher-ranked staff member who is logged out; any of the four worlds.
  In a deployment, of one playing on another world, whom the ban then logs out.
- **Fix:** make the test on the stored group when the target is not online here, before anything is written.
- **A player sees:** nothing; the staff member is told upstream's refusal.

### U166. A queued sleep word that accepts any answer throws on a world with special sleep words only

- **Upstream:** the answer to an unknown word is logged with the ordinary word at the player's drawn index
  (`SleepHandler.java:59`); on a world with special words and no ordinary ones that list is empty and the read throws,
  so a queued `!ACCEPTANY!` word (`Moderator.java:1130-1135`) can never be answered and the player stays asleep.
- **Who:** a player a moderator queued such a word for, where the data root holds `specialsleepwords/` only.
- **Fix:** log the queued file's name and accept the answer, as the mark intends.
- **A player sees:** the wake up, where upstream's leaves the sleep screen up.

### U167. The login gear check's drop of an item that fits nowhere throws; the item stays worn

- **Upstream:** with the inventory and the bank full the login check gives the drop trigger a null inventory slot
  (`Player.java:1105-1111`), which `Default.onDropObj` unboxes (`Default.java:148-154`): it throws and nothing drops.
- **Who:** a player on Cabbage or Coleslaw logging in with worn gear below its levels and no room for it.
- **Fix:** pass the slot -1, which a worn item's drop never reads (`DropObject.java:60-77`).
- **A player sees:** the item on the ground under them, their own, where upstream leaves it worn.
- **Recordings:** none.

## KEEP

### U37. `Mob.nextStep` tests `myYBlocked` for a straight step

**Not a bug.** On a straight vertical step `newX == myX`, so `myYBlocked` (`Mob.java:308`, `:311`) and `newYBlocked`
(`:330`, `:333`) test the same tile with the same bit. The term at `:339` is also already caught at `:317`. The report's
reproduction, a wall on the current tile's side, does not happen. No conf sees a difference.

### U41. A party member logging out is not told and keeps its party reference

**No effect.** `Player.java:2751-2752` removes the member while it is unregistering, so `Party.java:61-67` skips only
the leaver's own packets. The other members still get the leave line (`:70`), and the dead `Player` is never used
again.

### U47. Stats: a magic of 0 shows as 1

**Decided by the user.** plan.md: "the stats' getters, fixed in every family (your call)", meaning fastrsc copies
`StatInfoStruct.java:35-55`, `:144-188`.

### U52 and U83. Appearance-byte limits never apply

**No effect.** Every generator casts to `byte` before `writeAppearanceByte` (`Payload115Generator.java:494`,
`PacketBuilder.java:326-333`). Every limit (`AppearanceId.java:326-337`: 144, 175, 229, or none) is above 127, so no
value is ever replaced. Passing the int would start replacing sprites above an authentic client's limit, which no
item on Uranium or Preservation has.

### U54. The viewer's appearance id in every 233–235 entry (P4)

**Invisible and decided.** The user's call was "test with a real 235 client". Jagex's client reads the id and drops
it (`docs/real-client.md` §4.1). The same holds for 196–203 (`GameStateUpdater.java:856`).

### U66. The stock config refuses client 10010

**A conf choice.** The default is `ServerConfiguration.java:414`. Each live conf sets `client_version` itself:
10009 on Uranium and Coleslaw, 10010 on Preservation and Cabbage. The deployment's confs decide.

### U67. The PvP melee catch distance is truncated to an int

**Intended gameplay.** `Point.java:408-410`, `AttackHandler.java:101-106`. Upstream's comment there cites a video of
the original game for "more than a couple tiles away". The truncation is how `max_pvp_melee_attack_distance` (3 on
Preservation, Coleslaw and Cabbage; the default 2 on Uranium) works, and PK players catch by it. The full suite's 16
`PkInterceptIT` files are built on it.

### U71. `BallProjectileEvent` never clears the benign-projectile attributes

**No effect.** Nothing reads `"benignprojectile"` (only `BenignProjectileEvent.java:24-25`, `:38-39` touch it).

### U73. A party leave sends `SEND_EXPSHARED` twice

**No effect for a player.** `Party.java:65-66` and `Player.java:3136-3139` send the same value twice, and the client
shows one state. Changing it would only move bytes.

### U85. WebSocket text frames are echoed upper-cased

**Decided.** It is design §2's list of quirks that must survive.

### U96, U97, U98. `Region.equals`, `getPlayer`'s `includeSelf`, `Mob` without `hashCode`, `random(double, double)`

**No effect.**
- `Region.java:292`: the hash differs first.
- `:232`: every caller passes the value that works, except U74's unshipped mode.
- `Mob.java:1265-1278`: fastrsc reproduces the identity-hash order where it decides anything (design §2 table).
- `DataConversions.java:486-487`: no caller.

### U107. Dying with the Family Crest gauntlets duplicates them

**Upstream calls it authentic.** `Inventory.java:540-541`: "This authentically duplicates them if they were just
dropped on death". Worth nothing on the live confs: untradeable, and `can_offer_untradeables` is false on all four.

### U111. A timed ban or an unban matches its name with `LIKE`

**Unreachable.** `MySqlQueries.java:168-169`. The one caller, `::ban`, passes the name through the username hash
(`Moderator.java:1205-1206`), which keeps no `%` or `_`.

### U154. A Fishing Trawler trip that ends with an empty net leaves its crew aboard

- **Upstream:** `endGame` moves the crew ashore, counts the trip and hides the interface only in the branch with fish
  (`FishingTrawler.java:309-329`); with `fishCaught == 0` it clears the trip and leaves them on the boat (`:310-311`,
  an empty branch; `:330-332`).
- **On upstream today:** a trip whose net tears early and is never mended can end with no message and the crew still
  aboard, the interface frozen; the barrel (`ExitBarrel.java:17-25`) or Murphy's "I insist murphy, take me back"
  (`Murphy.java:223-238`) gets them off.
- **Authentic RSC:** the rscplus archives have six trips home ("murphy turns the boat towards shore", 6 in 2
  recordings) and nine lost at sea (9 in 5); none ends with an empty net. The RuneScape Classic wiki calls the
  Trawler intentionally buggy.
- **Kept:** nothing throws, the archives show no empty-net trip, and upstream's code has no intent to restore (the
  branch is empty). Logged for the upstream report.
- **Who:** any player on the Fishing Trawler, all four confs. **Recordings:** round seven's `trawlerhome` on Coleslaw
  and Cabbage (the trip with two aboard), clean on fastrsc.

## ASK

### U34. Poisoned arrows and bolts below dragon never poison

- **Upstream:**
  - `RangeUtils.java:107-141` lists every poisoned dart, spear, dagger and knife, but of the ammunition only the dragon
    arrows and bolts.
  - Missing: `POISON_BRONZE_ARROWS`, `POISON_IRON_ARROWS` to `POISON_RUNE_ARROWS`, and `POISON_CROSSBOW_BOLTS`. Each is
    fired at `:46-55`.
  - `applyPoison` poisons only a player, 1 in 8 (`:211-216`), so the gap is PvP-only.
- **Who:** PvP rangers on all four confs; all families.
- **The case for fixing:** the items' only purpose is poison, darts and knives of the same metals already poison, and
  Jagex sold weapon poison for arrows and bolts.
- **The case for keeping:** upstream's players have never had it. It changes the wilderness balance.
- **Recommendation:** fix. Add the six ids.
- **Recordings if fixed:** any file where a player fires such ammunition at a player (none identified).

### U35. Every NPC aggroes at `aggro_range`

- **Upstream:** `Npc.java:127-128` builds `NpcBehavior` before `setID`, so the switch (`NpcBehavior.java:51-63`) sees
  id 0.
  - Bandits' 2, black knights' 10 and undead ones' 3 never apply; every conf has `aggro_range: 1`.
  - `draynorManorSkeleton` (`:47-49`) is never true, so those skeletons aggro as any aggressive NPC.
  - `blackKnightsFortress` (`:45-46`) reads the spawn, not the id, and works.
- **Who:** all four confs; the bandit camp, the Black Knights' Fortress, Rashiliyia's tomb.
- **The case for fixing:** upstream clearly meant the radii.
- **The case for keeping:** it is a large gameplay change. A black knight fighting from 10 tiles would change Black
  Knights' Fortress and the bot's combat camps, and upstream's players have learned radius 1. The rscplus archive can
  show how far Jagex's bandits and black knights reached.
- **Recommendation:** keep, unless rscplus shows Jagex's radii.
- **Recordings if fixed:** the exit corpus's sweeps, which diverged on it until fastrsc copied it (plan.md, engine
  part 5), and any file near those NPCs.

### U36. The post-login aggression grace compares milliseconds with seconds

- **Upstream:** `NpcBehavior.java:394` passes `getLastLogin()`, epoch seconds of the previous login
  (`PlayerService.java:180`), to the millisecond timer test. It is always past, so NPCs may attack on the login tick.
- **Who:** anyone logging in beside an aggressive NPC, on all four confs.
- **The case for fixing:** the grace was meant.
- **The case for keeping:** a 5-tick immunity at every login is new gameplay. No evidence shows Jagex had one.
- **Recommendation:** keep.
- **Recordings if fixed:** files where a player logs in within an aggressive NPC's reach.

### U40. Bad-luck mitigation's tiers in `HashMap` order

- **Upstream:** `BadLuckMitigation.java:34-39` takes the first key at or above the kills in `HashMap` order, over the
  table at `NpcDrops.java:1767-1777`.
  - 0 up to 2,000 kills, as designed.
  - 101 from 2,001 to 4,000, where the design gives 2, 9, 31 and 101.
  - 3,320 from 4,001, where it gives 326, 1,041 and then 3,320.
  - Only with `want_custom_quests` (`NpcDrops.java:62-66`): Coleslaw and Cabbage.
- **The case for fixing:** it is a coding error.
- **The case for keeping:** the bug makes mitigation stronger than designed, so the fix is a nerf to an item the
  live economy prices.
- **Recommendation:** keep.
- **Recordings if fixed:** none (no file reaches 2,001 kills).

### U46. The system-update countdown for 196–203

- **Upstream:** `Server.java:991` truncates to whole seconds every 10 ticks, and `Payload203Generator.java:162`
  converts them. 235's is fixed (P7).
- **Who:** 196–203 clients during a `::shutdown` or `::update`, on Uranium and Preservation.
- **Recommendation:** extend P7. It is the same coding error, and no recording shows otherwise.
- **Recordings if fixed:** none.

### U68. The ranged skill cape's damage never reaches twice the max

- **Upstream:** `CombatFormula.java:209`, `nextInt(maxHit * 2)` gives 0 to 2·max − 1.
- **Who:** cape wearers on Coleslaw and Cabbage (skill capes need custom sprites, `DemonSlayer.java:192`).
- **Recommendation:** fix, `nextInt(maxHit * 2 + 1)`, which is one more value at the top. It is balance, though tiny.
- **Recordings if fixed:** files where the cape's roll lands (none identified).

### U69. Off a 640 ms tick, a respawned NPC waits 6 ticks to aggro

- **Upstream:** `Npc.java:846-850` sets the combat timer 4 ticks back for "a 1 tick pause". The aggro test waits
  `5 * tickFactor` (`NpcBehavior.java:105`), and at 430 ms the tick factor is 2 (`:44`), so the pause is 6 ticks.
- **Who:** everyone at an aggressive respawn on Coleslaw and Cabbage.
- **The case for keeping:** players and the bot time their attacks into that window, and a 430 ms tick has no
  authentic target.
- **Recommendation:** keep.
- **Recordings if fixed:** Coleslaw and Cabbage files with an aggressive NPC respawning near a player (KBD squads,
  combat camps).

### U103. A player who comes into view and speaks in the same tick has no name on the chat line

- **Upstream:** chats are written before appearances (`GameStateUpdater.java:722`, `:831`). The user kept P3's order
  for its bytes, before `docs/real-client.md` showed it on Jagex's 235 client (twice in a crowd session).
- **Who:** 235 players on Uranium and Preservation.
- **Recommendation:** fix narrowly. When a chat's speaker also has an appearance in the same packet, write the
  appearance first. Only those packets change. Jagex's full order (P3) would change every update with both.
- **Recordings if fixed:** `rev235` files where a speaker enters view as it speaks, with the narrow fix.

## Corrections to `upstream-bugs.md`

- **U37** is not a behaviour bug (above).
- **U104:** the shipped custom client never sends index 3, so only a modified client reaches it. By the report's
  own rule that is low, not high.
- **U41** has no visible effect: the member is removed, unregistering, from `Player.java:2752`.
- **U115** is U93.
- **U40's** order makes mitigation stronger than designed, not weaker.
- **U34** is PvP-only: `applyPoison` poisons only players (`RangeUtils.java:213`).
- **U28:** upstream's conf comment says the rest "wait for the next tick" (`preservation.conf:30`).
- **U44:** the default `::chickenevent` lifetime of 10 minutes becomes about 19 days.
- **U13** leaves the player flagged asleep with no sleep screen and no sleep event.
- **Citations:** "Each file name is unique within `server/`" is not quite true. `Skills.java` (`constants/` and
  `model/`) and `Quests.java` have two each. The report's `Skills.java` lines are `model/Skills.java`'s.

# Where upstream is inauthentic

Every place found where OpenRSC upstream (`273e630b6`) differs from what Jagex's own RuneScape
Classic servers did, as recordings of those servers prove: protocol bytes, game text, message
types, and the gameplay the recordings pin down. It is a report for upstream. fastrsc keeps
upstream's behaviour and text (design §2, user decision), except the system-update timer (P7)
and the Temple of Ikov guardians (G8), which follow Jagex.

This file is generated: `:authentic-replays:report` builds it from the verdicts reviewed by hand
(`tools/authentic-replays/review/verdicts-*.tsv`) and the evidence the other tasks extract, through
`review/upstream-inauthentic.md.in`. Every entry is also a row of `upstream-inauthentic.tsv` beside
this file.

## 0. How to read it

- **The recordings.** 10,034 rscplus recordings of Jagex's servers, client revision 235, recorded
  2018-05-26 to 2018-08-06, 2,499 hours, from the public archives `Open-RSC/rscplus-replays` and
  `RSCPlus/rscplus-supplemental-replays`. `docs/authentic-replays.md` describes them and the
  reader.
- **Proof.** Each entry gives how often the recordings show it and in how many recordings, and up
  to three of them: the archive, the recording's path as published there, the time from the
  recording's start and the index of the packet in the recording's decoded server stream (the
  login response is packet 0). `:authentic-replays:dump -Preplay=<dir>` prints a recording with
  both, e.g. `S1206` for server packet 1206.
- **Full outputs.** The tasks' complete outputs, too big for this file, are in
  `~/projects/openrsc/fastrsc-data/authentic-report/`: `dialogue.tsv` (every text with
  its class and proof), `dialogue-review.tsv` (each text not matched verbatim, with upstream's call
  sites and the context), `dialogue-types.tsv` and `message-types.tsv` (§6), `protocol.md`,
  `shops.md` and `experience.md` with their TSVs.
- **Upstream lines** are at `273e630b6`: `S/` is `server/src/com/openrsc/server/`, `P/` is
  `server/plugins/com/openrsc/server/plugins/`, `conf/` is `server/conf/server/`.
- **Verdicts.** *Clear*: Jagex consistently does X, upstream's code on that path does Y. *Probable*:
  strong evidence, with the caveat stated. *Can't tell*: the note says why.
- **Categories.** Protocol; text (case, spacing, punctuation, wording, colour); missing message
  (upstream sends nothing there); channel (the same words, but said by someone else or sent as a
  message instead of chat); message type (the type byte of a server message); gameplay.
- **Kinds of text.** NPC chat and player dialogue are SEND_UPDATE_NPC and SEND_UPDATE_PLAYERS
  chat; a server message is SEND_SERVER_MESSAGE, type 0 GAME or 3 QUEST; a message box is
  SEND_BOX; a menu option is an SEND_OPTIONS_MENU_OPEN entry. A leading `@xxx@` is a colour code;
  in a message box `%` is a line break.
- **Privacy.** Only game text is quoted: NPC lines, the player character's scripted lines, server
  messages, boxes and menus. Nothing a player typed. Recording paths are cited as the archives
  publish them.

## 1. Summary

| Section | Category | Clear | Probable | Can't tell |
|---|---|---|---|---|
| §2 protocol | | 8 | 0 | 0 |
| §3 text | case | 33 | 1 | 1 |
| §3 text | colour | 1 | 0 | 0 |
| §3 text | punctuation | 36 | 0 | 0 |
| §3 text | spacing | 35 | 0 | 0 |
| §3 text | wording | 96 | 13 | 1 |
| §4 missing message | | 109 | 16 | 0 |
| §5 message channel | | 6 | 0 | 0 |
| §6 message type | reviewed one by one | 1 | 0 | 0 |
| §6 message type | by rule | 1989 | 78 | 110 |
| §7 gameplay | | 11 | 0 | 0 |

Reviewed and dropped (§8): 53, all where upstream sends exactly Jagex's text.


The candidates came from `docs/authentic-replays.md` §7.1 (69 near matches, 47 template-near
matches, 203 missing texts and 10 message-type differences) and from four checks added for this
report: texts the old classifier accepted as a template but no single upstream call site produces
(63); texts it called exact only because a custom plugin or a command has the words (7); texts it
called exact although a variant differing only in case, spacing or punctuation sits in another
authentic handler (560, §9); and the type of every server message against the helper upstream
sends it with (§6). §8 lists the candidates that dropped out and why.

### The ten most clear-cut

Clear entries outside the protocol, by how often the recordings show them:

- **T1** Jagex server message `You dig a hole in the ground`, upstream `you dig a hole in the ground` (161,238 times)
- **G1** Kill experience: the NPC's level counts magic and prayer (22,114 kills)
- **G2** Kill experience: a sole killer loses 1 to floating point (16,600 kills)
- **T2** Jagex server message `You make an unholy symbol of Zamorak`, upstream `You make a Unholy Symbol of Zamorak` (641 times)
- **T3** Jagex server message `Your strength ability has returned to normal`, upstream `Your strength ability has returned to normal.` (621 times)
- **T4** Jagex server message `You eat some more of the cake`, upstream `You eat some more of the  cake` (537 times)
- **T5** Jagex server message `You eat part of the cake`, upstream `You eat part of the  cake` (534 times)
- **T6** Jagex server message `Your attack ability has returned to normal`, upstream `Your attack ability has returned to normal.` (439 times)
- **M1** Jagex server message `The doors swing open`, upstream nothing (231 times)
- **M2** Jagex server message `The doors creak shut`, upstream nothing (219 times)


## 2. Protocol

Each is a byte difference a 235 client receives; none breaks the client. `docs/authentic-replays.md`
§5.2 has the analysis behind each.

#### P1. Scenery and boundaries are unloaded by 8x8 sector

- **Verdict:** clear, protocol
- **Jagex:** In SEND_SCENERY_HANDLER (48) and SEND_BOUNDARY_HANDLER (91), three-byte entries `255, dx, dy` that clear the 8x8 sector holding that offset, interleaved with the additions; id-60000 removals for scenery only, never for boundaries.
- **Upstream:** Removes each scenery object that leaves the view with an id-60000 entry at its tile, or with SEND_REMOVE_WORLD_ENTITY past ±128 tiles; sends a 235 client no boundary removal at all, and never a 255 entry. (`S/GameStateUpdater.java:1053-1074`, `S/GameStateUpdater.java:1180-1215`, `S/GameStateUpdater.java:1260-1272`)
- **Proof:** P1 scenery sector clear (255, dx, dy): 173,618 packets in 9,779 recordings; R-a4f173a7 at 0:00:00.32, server packet 17. P1 boundary sector clear (255, dx, dy): 61,826 packets in 9,200 recordings; R-a4f173a7 at 0:00:00.36, server packet 19. P1 scenery removal (id 60000): 21,150 packets in 486 recordings; R-acc093e9 at 0:06:54.76, server packet 1675. P1 boundary removal (id 60000): 0 packets in 0 recordings
- **Note:** Upstream's own comments say Jagex unloads only by region and that boundary 255 entries never remove anything (S/GameStateUpdater.java:1053-1056, :1186-1213). Jagex's 255 entries in 63% of scenery and 89% of boundary packets step by 8 as the view moves. fastrsc keeps upstream's bytes (user decision).

#### P2. Teleport bubbles are batched

- **Verdict:** clear, protocol
- **Jagex:** SEND_BUBBLE (36) carries 1 to 10 three-byte entries: the bubbles of one tick batched.
- **Upstream:** One bubble per SEND_BUBBLE packet. (`S/net/rsc/ActionSender.java:1658-1663`, `S/net/rsc/generators/impl/Payload235Generator.java:277-282`)
- **Proof:** P2 bubble packet with two or more entries: 1,481 packets in 119 recordings; R-4a249eb0 at 0:30:38.64, server packet 6679; R-5a1e83cd at 1:40:30.40, server packet 22616; R-b57fa286 at 0:17:44.94, server packet 5298
- **Note:** Of 15,884 bubble packets, 1,481 carry 2 to 10 entries (2: 1,015; 10: 199; the rest 3 to 9). fastrsc keeps upstream's bytes (user decision).

#### P3. Player updates are not grouped by type

- **Verdict:** clear, protocol
- **Jagex:** SEND_UPDATE_PLAYERS (234) entries in the order the updates arose.
- **Upstream:** Writes SEND_UPDATE_PLAYERS as all bubbles, then chat, damage, projectiles, appearances. (`S/GameStateUpdater.java:715-860`)
- **Proof:** P3 player update out of upstream's type order: 128,166 packets in 1,401 recordings; R-a4f173a7 at 0:08:22.30, server packet 2225; R-64f3612a at 0:00:30.70, server packet 341; R-cb253519 at 0:01:12.68, server packet 549
- **Note:** 9.1% of Jagex's 1,406,463 player-update packets are in another order (an appearance before a chat, quest chat before damage, damage and projectile interleaved). The order is the client's display order. fastrsc keeps upstream's bytes (user decision).

#### P4. Each appearance carries its own player's appearance id

- **Verdict:** clear, protocol
- **Jagex:** Each type-5 (appearance) entry carries the appearance id of the player it describes.
- **Upstream:** Writes the viewer's own appearance id ('player.getAppearanceID()') in every type-5 entry. (`S/GameStateUpdater.java:844`)
- **Proof:** P4 appearance entries with differing appearance ids: 58,118 packets in 1,827 recordings; R-866c2f26 at 0:00:00.28, server packet 15; R-423ae332 at 0:00:00.30, server packet 15; R-a749b67c at 0:00:00.28, server packet 15
- **Note:** Of Jagex's 58,224 player-update packets with two or more appearance entries, 58,118 carry differing ids. fastrsc keeps upstream's bytes (user decision).

#### P5. NPC updates are not grouped either

- **Verdict:** clear, protocol
- **Jagex:** SEND_UPDATE_NPC (104) entries in the order they arose.
- **Upstream:** Writes SEND_UPDATE_NPC as all NPC chat, then all damage. (`S/GameStateUpdater.java:511-531`)
- **Proof:** P5 npc update with damage before chat: 243 packets in 100 recordings; R-768dbe69 at 3:19:00.90, server packet 45672; R-73c712cd at 3:32:18.38, server packet 46867; R-c2178128 at 1:44:45.52, server packet 24512
- **Note:** 243 of Jagex's 972,274 NPC-update packets put damage first. fastrsc keeps upstream's bytes (user decision).

#### P6. A message's colour travels in the colour field

- **Verdict:** clear, protocol
- **Jagex:** A message's leading colour travels as the colour string with info bit 2 set; never inline.
- **Upstream:** Inlines the colour code at the start of the text and sends info 0, e.g. the fatigue warning and the idle warning; only 'mez' message-file entries with a colour use the colour field. (`S/net/rsc/ActionSender.java:1241-1262`, `S/model/entity/player/Player.java:1737`, `S/GameStateUpdater.java:131`, `S/plugins/Functions.java:214-247`)
- **Proof:** P6 message with its colour in the colour field (info bit 2): 16,995 packets in 1,678 recordings; R-a4f173a7 at 0:08:03.20, server packet 2140; R-cb253519 at 0:01:30.84, server packet 635; R-6caaa432 at 0:08:41.74, server packet 2038. P6 message with a leading colour code inline and info 0: 0 packets in 0 recordings
- **Note:** Colours seen in the field: @gre@ 11,799 (level-ups, the fatigue warning), @cya@ 2,002, @yel@ 1,909 (Kolodion, the kitten, the battle mages), @red@ 808, @gr3@ 458 (poison), @whi@ 19. No Jagex message starts with an inline colour code. fastrsc keeps upstream's bytes (user decision).

#### P7. The system-update timer counts ticks

- **Verdict:** clear, protocol
- **Jagex:** SEND_SYSTEM_UPDATE (52) carries the ticks remaining, falling by exactly 10 each time.
- **Upstream:** Sends '(int) (seconds / 32D * 50)' of the truncated whole seconds left, so the values drift: 300, 289, 279, 268. (`S/net/rsc/generators/impl/Payload235Generator.java:159-161`, `S/Server.java:990-996`)
- **Proof:** P7 system-update timer step of 10 in 10 ticks: 572 packets in 26 recordings; R-6caaa432 at 0:58:44.18, server packet 15251; R-4a3dc9d9 at 0:00:06.72, server packet 239; R-186b6d95 at 0:26:09.72, server packet 7810. P7 system-update timer step other than 10: 26 packets in 4 recordings; R-4a3dc9d9 at 0:00:12.52, server packet 263; R-f62e47f4 at 0:01:29.98, server packet 607; R-681f4083 at 0:03:02.84, server packet 766
- **Note:** Both resend every 10 ticks. Of Jagex's 598 steps, 572 fall by 10 in 10 ticks and the other 26 by 10 in 7 to 12 ticks (network jitter); series such as 300, 290, 280, ... 50 in the Mage Arena and shutdown recordings. fastrsc follows Jagex here (user decision).

#### P8. Friend status spans worlds and games

- **Verdict:** clear, protocol
- **Jagex:** SEND_FRIEND_UPDATE (149) status 4 with the friend's world name for a friend online elsewhere (another Classic world or another Jagex game), 6 with "Classic N" on the same world, and 1 added when the friend was renamed.
- **Upstream:** Knows one world: status 6 with its SERVER_NAME ("Runescape" by default) for an online friend, else 0. (`S/net/rsc/ActionSender.java:576-634`, `S/ServerConfiguration.java:403`)
- **Proof:** P8 friend status 4 (online, another world): 62,370 packets in 8,758 recordings; R-a4f173a7 at 0:00:06.54, server packet 49; R-3e02ae97 at 0:00:02.88, server packet 48; R-866c2f26 at 0:00:02.90, server packet 49. P8 friend status 6 (online, this world): 14,804 packets in 3,931 recordings; R-64f3612a at 0:00:04.66, server packet 137; R-6caaa432 at 0:54:42.22, server packet 13902; R-d5cc6ea8 at 0:00:02.60, server packet 37. P8 friend status 5 (online elsewhere, renamed): 11 packets in 11 recordings; R-2bd565b8 at 0:21:53.36, server packet 5212; R-d73772f6 at 1:28:26.50, server packet 28123; R-a23400c2 at 0:05:40.60, server packet 1184
- **Note:** World names seen with status 4: "Classic N" 26,815, "Old School N" 23,037, "RuneScape N" 8,949, "Lobby N" 2,914, "OldSchool N" 655; with 6 always "Classic N". A single upstream world cannot send 4 or 5, and its name is not "Classic N". fastrsc keeps upstream's bytes (user decision; cross-world friends are design §8).



## 3. Text: case, spacing, punctuation, wording, colour

#### T1. server message: `You dig a hole in the ground`

- **Verdict:** clear, case
- **Jagex:** `You dig a hole in the ground` (type 0 and 3)
- **Upstream:** `you dig a hole in the ground` (`P/authentic/misc/Bones.java:52`)
- **Proof:** 161,238 times in 391 recordings; R-cb253519 at 0:32:00.06, server packet 9068; R-a749b67c at 0:58:37.08, server packet 13146 (session 1); R-19351951 at 1:03:34.12, server packet 14902
- **Note:** Burying bones. Jagex capitalises the line for ordinary bones (158,948 of its 161,238 follow burying bones, id 20) and sends it in lower case, as upstream does for every bone, for big, dragon and other bones (33,386). The classifier took Pirate's Treasure's capitalised line (P/authentic/quests/free/PiratesTreasure.java:144) for a match.

#### T2. server message: `You make an unholy symbol of Zamorak`

- **Verdict:** clear, wording
- **Jagex:** `You make an unholy symbol of Zamorak` (type 3)
- **Upstream:** `You make a Unholy Symbol of Zamorak` (`P/authentic/skills/crafting/Crafting.java:883`, `P/authentic/skills/crafting/Crafting.java:928`, `conf/defs/ItemDefs.json:23626`)
- **Proof:** 641 times in 7 recordings; R-2bd565b8 at 0:28:23.88, server packet 6582; R-54274692 at 0:19:06.66, server packet 4433; R-9eb04f52 at 0:11:58.22, server packet 2825
- **Note:** upstream uses article 'a' and item name 'Unholy Symbol of Zamorak'; Jagex 'an unholy symbol of Zamorak' (article and case); same call site as 'You make a Holy symbol of Saradomin'

#### T3. server message: `Your strength ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your strength ability has returned to normal` (type 0)
- **Upstream:** `Your strength ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:233`)
- **Proof:** 621 times in 339 recordings; R-cb253519 at 0:21:11.28, server packet 6121; R-aa863aba at 0:28:24.60, server packet 6707; R-b1a71d24 at 6:31:43.74, server packet 91677
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T4. server message: `You eat some more of the cake`

- **Verdict:** clear, spacing
- **Jagex:** `You eat some more of the cake` (type 3)
- **Upstream:** `You eat some more of the  cake` (`P/authentic/itemactions/Eating.java:167-198`, `P/authentic/itemactions/Eating.java:191`, `conf/defs/ItemDefs.json id 333`)
- **Proof:** 537 times in 164 recordings; R-1fa192fa at 0:34:30.02, server packet 8024; R-1ef4fe83 at 0:48:58.28, server packet 10701; R-62c3a0e0 at 0:24:18.58, server packet 6980
- **Note:** The non-chocolate branch inserts " " after "the ", so upstream has two spaces before "cake".

#### T5. server message: `You eat part of the cake`

- **Verdict:** clear, spacing
- **Jagex:** `You eat part of the cake` (type 3)
- **Upstream:** `You eat part of the  cake` (`P/authentic/itemactions/Eating.java:167-198`, `P/authentic/itemactions/Eating.java:193`, `conf/defs/ItemDefs.json id 330`)
- **Proof:** 534 times in 158 recordings; R-1fa192fa at 0:34:28.68, server packet 8015; R-1ef4fe83 at 0:38:22.06, server packet 8342; R-62c3a0e0 at 0:14:39.40, server packet 4241
- **Note:** The non-chocolate branch inserts " " after "the ", so upstream has two spaces before "cake".

#### T6. server message: `Your attack ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your attack ability has returned to normal` (type 0)
- **Upstream:** `Your attack ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:231`)
- **Proof:** 439 times in 300 recordings; R-cb253519 at 0:20:07.68, server packet 5824; R-f2edada3 at 0:02:07.90, server packet 541; R-b1a71d24 at 6:35:59.96, server packet 92754
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T7. server message: `the seaweed burns to ashes`

- **Verdict:** clear, case
- **Jagex:** `the seaweed burns to ashes` (type 3)
- **Upstream:** `The seaweed burns to ashes` (`P/authentic/skills/cooking/ObjectCooking.java:109-110`)
- **Proof:** 204 times in 17 recordings; R-2bd565b8 at 0:50:51.72, server packet 11682; R-b5db910c at 0:06:52.70, server packet 2162; R-d7311191 at 0:00:05.00, server packet 109

#### T8. server message: `Your defence ability has returned to normal`

- **Verdict:** clear, wording
- **Jagex:** `Your defence ability has returned to normal` (type 0)
- **Upstream:** `Your defense ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:232`)
- **Proof:** 178 times in 129 recordings; R-b1a71d24 at 6:31:43.70, server packet 91675; R-34c71b76 at 1:48:21.60, server packet 25122; R-bbc281ba at 0:26:35.14, server packet 6344
- **Note:** upstream skill name 'Defense' lowercases to 'defense' (Jagex 'defence') and adds a full stop; shared call site for every skill

#### T9. server message: `Commencing duel!`

- **Verdict:** clear, case
- **Jagex:** `Commencing duel!` (type 0)
- **Upstream:** `Commencing Duel!` (`S/net/rsc/handlers/PlayerDuelHandler.java:178-179`)
- **Proof:** 177 times in 68 recordings; R-ded04e15 at 1:36:09.96, server packet 21163; R-aecbb94f at 2:11:38.46, server packet 39450; R-918bc4c9 at 0:14:07.08, server packet 4209

#### T10. server message: `You make an orb`

- **Verdict:** clear, wording
- **Jagex:** `You make an orb` (type 3)
- **Upstream:** `You make a Unpowered orb` (`P/authentic/skills/crafting/Crafting.java:1169-1194`, `P/authentic/skills/crafting/Crafting.java:1237`, `P/authentic/skills/crafting/Crafting.java:1257`, `conf/defs/ItemDefs.json id 611`)
- **Proof:** 170 times in 18 recordings; R-2bd565b8 at 0:52:40.06, server packet 12096; R-00ddcda2 at 0:05:10.16, server packet 1476; R-cfefbb27 at 0:04:51.84, server packet 1217
- **Note:** Upstream builds "You make a " + item name ("Unpowered orb"); Jagex says "You make an orb".

#### T11. server message: `and begin to lower yourself down the waterfall`

- **Verdict:** clear, wording
- **Jagex:** `and begin to lower yourself down the waterfall` (type 0)
- **Upstream:** `you tie the other end into a loop / and throw it towards the other dead tree` (`P/authentic/quests/members/Waterfall_Quest.java:747`, `P/authentic/quests/members/Waterfall_Quest.java:752`, `P/authentic/quests/members/Waterfall_Quest.java:754`, `P/authentic/quests/members/Waterfall_Quest.java:772`, `P/authentic/quests/members/Waterfall_Quest.java:773`)
- **Proof:** 119 times in 95 recordings; R-ac9b8efe at 0:18:59.60, server packet 4593; R-e984056f at 0:05:20.26, server packet 1363; R-41649b63 at 0:25:25.12, server packet 6044
- **Note:** Tree 482: Jagex 'you tie one end of the rope around the tree' / this line / 'you gently drop to the rock below'; upstream reuses the 462/463 loop+throw lines. Jagex GAME, upstream mes() QUEST

#### T12. server message: `You unlock the door`

- **Verdict:** clear, case
- **Jagex:** `You unlock the door` (type 0 and 3)
- **Upstream:** `you unlock the door` (`P/authentic/defaults/DoorAction.java:1013-1035`, `P/authentic/defaults/DoorAction.java:1093`)
- **Proof:** 107 times in 37 recordings; R-4205ff35 at 0:16:48.20, server packet 3701; R-c33c0fb4 at 0:01:28.64, server packet 526; R-9e05b534 at 1:36:05.96, server packet 22465
- **Note:** Keyed doors (the Witch's House front door, Draynor Manor's closet, the brass-key and shiny-key doors): upstream's shared keyed-door code sends the lower case; Jagex capitalises it there, and sends the lower case at Melzar's maze. The classifier took another handler's capitalised line for a match.

#### T13. server message: `the souless bites into your arm`

- **Verdict:** clear, wording
- **Jagex:** `the souless bites into your arm` (type 0)
- **Upstream:** `but the souless bieng bites into your arm` (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java:61`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java:91`)
- **Proof:** 99 times in 5 recordings; R-5a1e83cd at 0:57:50.28, server packet 13638; R-f3f89915 at 0:30:29.54, server packet 7317; R-0dd6d2d0 at 1:02:50.24, server packet 14310
- **Note:** Jagex sends this shorter line when Klank's gauntlets are worn (count = 'klanks gaunlett protects you'), 'but the souless bieng...' otherwise; upstream always the latter

#### T14. server message: `you tumble down the water fall`

- **Verdict:** clear, wording
- **Jagex:** `you tumble down the water fall` (type 0)
- **Upstream:** `you tumble over the water fall` (`P/authentic/quests/members/Waterfall_Quest.java:336`, `P/authentic/quests/members/Waterfall_Quest.java:342`)
- **Proof:** 96 times in 85 recordings; R-ac9b8efe at 1:39:07.74, server packet 24618; R-78592604 at 0:18:16.86, server packet 5534; R-34a8baef at 0:29:11.26, server packet 9097
- **Note:** Waterfall 469 jump off: Jagex 'down', upstream 'over' (Jagex GAME, upstream mes() QUEST)

#### T15. server message: `You open the gates and make your way through into `

- **Verdict:** clear, spacing
- **Jagex:** `You open the gates and make your way through into ` (type 0)
- **Upstream:** `You open the gates and make your way through into` (`P/authentic/defaults/DoorAction.java:1272`)
- **Proof:** 81 times in 33 recordings; R-8914699a at 0:13:22.52, server packet 4361; R-f7921b02 at 2:59:23.52, server packet 49307; R-dc1a1dc2 at 0:40:30.70, server packet 12653
- **Note:** Shilo Village gate; Jagex ends the line with a space before 'the village.'.

#### T16. menu option: `What is an ore exchange stall?`

- **Verdict:** clear, wording
- **Jagex:** `What is an ore exchange stall?`
- **Upstream:** `What is a ore exchange stall?` (`P/authentic/npcs/Certer.java:166-176`, `server/conf/defs/extras/NpcCerters.xml:3-5`, `125-127`)
- **Proof:** 63 times in 9 recordings; R-9272bbd8 at 0:01:46.16, server packet 884; R-175a3b2c at 1:02:11.44, server packet 22420; R-9029c57a at 0:03:10.80, server packet 951
- **Note:** Upstream builds "What is a " + type + " exchange stall?" with type "ore" for Giles (225) and Jinno (466), giving "a ore"; Jagex says "an ore". Other certer types (bar, fish, log, potion, bone) are unaffected.

#### T17. server message: `You don't have enough money!`

- **Verdict:** clear, wording
- **Jagex:** `You don't have enough money!` (type 0)
- **Upstream:** `You don't have enough coins` (`S/net/rsc/handlers/InterfaceShopHandler.java:211`)
- **Proof:** 63 times in 33 recordings; R-b1a71d24 at 0:01:09.12, server packet 314; R-36f7cd79 at 0:21:03.08, server packet 4533; R-4d4d1fd7 at 2:30:14.40, server packet 34343
- **Note:** Buying from a shop without the coins.

#### T18. server message: `Your mining ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your mining ability has returned to normal` (type 0)
- **Upstream:** `Your mining ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:245`)
- **Proof:** 57 times in 28 recordings; R-aa863aba at 0:31:35.62, server packet 7467; R-34c71b76 at 2:05:05.14, server packet 29287; R-70eafd0a at 0:20:17.56, server packet 4676
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T19. server message: `I need to speak to the captain before boarding the ship`

- **Verdict:** clear, punctuation
- **Jagex:** `I need to speak to the captain before boarding the ship` (type 3)
- **Upstream:** `I need to speak to the captain before boarding the ship.` (`P/authentic/npcs/ardougne/east/CaptainBarnaby.java:79`, `P/authentic/npcs/portsarim/PortSarimSailor.java:73`)
- **Proof:** 46 times in 7 recordings; R-828a0c47 at 2:04:33.28, server packet 27914 (session 1); R-daf60646 at 0:01:41.56, server packet 399; R-ded04e15 at 0:38:44.70, server packet 8357
- **Note:** Upstream adds a full stop.

#### T20. server message: `You use the cut reed plant to syphon some water from the pool`

- **Verdict:** clear, punctuation
- **Jagex:** `You use the cut reed plant to syphon some water from the pool` (type 0)
- **Upstream:** `You use the cut reed plant to syphon some water from the pool.` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1170`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1189`)
- **Proof:** 45 times in 11 recordings; R-a5ddab69 at 0:04:23.42, server packet 1180; R-837f9f64 at 0:20:00.40, server packet 4639; R-de87ae66 at 0:42:12.92, server packet 9636

#### T21. server message: `You complete fletching the darts.`

- **Verdict:** clear, wording
- **Jagex:** `You complete fletching the darts.` (type 0)
- **Upstream:** `You attach feathers to some of your Mithril dart tips` (`P/authentic/skills/fletching/Fletching.java:169`, `P/authentic/skills/fletching/Fletching.java:186`)
- **Proof:** 44 times in 1 recording; R-ab1cc575 at 2:29:28.78, server packet 49467
- **Note:** Upstream reuses the arrow-shaft line for darts (name not lowercased); Jagex sends 'You complete fletching the darts.' per batch and no attach line

#### T22. server message: `Your herblaw ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your herblaw ability has returned to normal` (type 0)
- **Upstream:** `Your herblaw ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:246`)
- **Proof:** 44 times in 20 recordings; R-aa863aba at 0:35:51.40, server packet 8480; R-34c71b76 at 1:45:06.86, server packet 24373; R-1987c58a at 0:12:33.02, server packet 2977
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T23. server message: `@red@Join us...join us...embrace the mysery`

- **Verdict:** clear, case
- **Jagex:** `@red@Join us...join us...embrace the mysery` (type 0)
- **Upstream:** `@red@join us...join us...embrace the mysery` (`S/event/custom/UndergroundPassMessages.java:29`)
- **Proof:** 43 times in 9 recordings; R-566de4d2 at 1:40:47.00, server packet 24192; R-5a1e83cd at 0:16:17.00, server packet 4009; R-79ae6080 at 0:28:07.36, server packet 6472

#### T24. server message: `Your smithing ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your smithing ability has returned to normal` (type 0)
- **Upstream:** `Your smithing ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:244`)
- **Proof:** 43 times in 17 recordings; R-aa863aba at 0:27:21.36, server packet 6462; R-34c71b76 at 2:05:05.10, server packet 29285; R-1987c58a at 0:20:08.00, server packet 4788
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T25. server message: `You walk into the darkness of the cavern.`

- **Verdict:** clear, wording
- **Jagex:** `You walk into the darkness of the cavern.` (type 0)
- **Upstream:** `You walk into the dark of the cavern...` (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:26`, `P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:376`, `P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:398`)
- **Proof:** 32 times in 7 recordings; R-73c712cd at 6:13:31.64, server packet 83469; R-36f7cd79 at 1:38:00.04, server packet 21378; R-58245752 at 0:33:20.98, server packet 7910
- **Note:** 'dark' vs 'darkness', '...' vs '.'; upstream also sends QUEST (Functions.mes) where Jagex sends GAME; same text at :398 for cave 963

#### T26. server message: `there are four pebble size indents on the pillar`

- **Verdict:** clear, wording
- **Jagex:** `there are four pebble size indents on the pillar` (type 0)
- **Upstream:** `on top are four pebble size indents` (`P/authentic/quests/members/grandtree/GrandTree.java:1779`, `P/authentic/quests/members/grandtree/GrandTree.java:1781`)
- **Proof:** 31 times in 6 recordings; R-daf60646 at 0:43:07.96, server packet 10104; R-1fa192fa at 0:54:28.16, server packet 12525; R-2a914c77 at 1:04:32.08, server packet 14051
- **Note:** Jagex: first pebble of a set 'on top are four...', later pebbles 'there are four pebble size indents on the pillar'; upstream always the first

#### T27. server message: `you step into the pool of sparkling water`

- **Verdict:** clear, wording
- **Jagex:** `you step into the pool of sparkling water` (type 0)
- **Upstream:** `you step into the sparkling water` (`P/authentic/misc/MagicalPool.java:18-35`)
- **Proof:** 29 times in 9 recordings; R-e53633bf at 0:16:45.18, server packet 4631; R-3bbd5b41 at 0:25:29.44, server packet 7662; R-df1982d7 at 0:16:01.04, server packet 4946
- **Note:** Jagex: "pool of sparkling water". Jagex also sends it (plus the energy line) at pool 1155 before "teleported further under ground"; upstream does not. Upstream mes is QUEST, Jagex GAME.

#### T28. NPC chat: `Hello again, do you have the bronze yet ?`

- **Verdict:** clear, spacing
- **Jagex:** `Hello again, do you have the bronze yet ?`
- **Upstream:** ` Hello again, do you have the bronze yet ?` (`P/authentic/quests/members/Observatory.java:300`)
- **Proof:** 28 times in 14 recordings; R-a749b67c at 0:01:22.24, server packet 408; R-c5b440c6 at 0:00:14.06, server packet 140; R-6761042f at 0:23:58.36, server packet 5259
- **Note:** Upstream adds a leading space.

#### T29. server message: `out of the Kharazi jungle.`

- **Verdict:** clear, wording
- **Jagex:** `out of the Kharazi jungle.` (type 0)
- **Upstream:** `out of the Khazari jungle.` (`P/authentic/skills/woodcutting/WoodcutJungle.java:52`, `P/authentic/skills/woodcutting/WoodcutJungle.java:54`)
- **Proof:** 26 times in 9 recordings; R-2e243c55 at 0:15:04.44, server packet 3701; R-a9d27923 at 0:06:07.12, server packet 1611; R-43b1dd3a at 0:32:16.44, server packet 7936
- **Note:** Misspelt 'Khazari'; also upstream reaches it only on full fatigue (STOP_SKILLING_FATIGUED), Jagex sends it in non-fatigue exits too

#### T30. menu option: `What sort of business`

- **Verdict:** clear, punctuation
- **Jagex:** `What sort of business`
- **Upstream:** `What sort of business?` (`P/authentic/quests/free/ShieldOfArrav.java:335`)
- **Proof:** 20 times in 5 recordings; R-28f33a17 at 1:06:53.84, server packet 13836; R-97fd1560 at 0:11:21.98, server packet 2330; R-7bbfbbf5 at 0:02:35.42, server packet 532
- **Note:** Katrine.

#### T31. server message: `The wall is reduced to rubble`

- **Verdict:** clear, wording
- **Jagex:** `The wall is reduced to rubble` (type 0)
- **Upstream:** `The wall is reduced to` (`P/authentic/quests/members/TreeGnomeVillage.java:934-939`)
- **Proof:** 20 times in 5 recordings; R-19351951 at 0:16:48.46, server packet 3942; R-c2178128 at 2:59:56.12, server packet 42643; R-6c16253c at 0:12:40.92, server packet 2847
- **Note:** Before the orb is found Jagex sends "The wall is reduced to rubble" + "You manage to climb over"; upstream always sends the later split pair. Upstream mes is QUEST, Jagex GAME.

#### T32. server message: `You manage to climb over`

- **Verdict:** clear, case
- **Jagex:** `You manage to climb over` (type 0)
- **Upstream:** `you manage to climb over` (`P/authentic/quests/members/TreeGnomeVillage.java:965`)
- **Proof:** 20 times in 5 recordings; R-19351951 at 0:16:48.48, server packet 3943; R-c2178128 at 2:59:56.14, server packet 42644; R-6c16253c at 0:12:40.94, server packet 2848

#### T33. server message: `Your ranged ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your ranged ability has returned to normal` (type 0)
- **Upstream:** `Your ranged ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:235`)
- **Proof:** 20 times in 18 recordings; R-aa863aba at 0:16:39.04, server packet 3952; R-f7921b02 at 1:21:13.58, server packet 20605; R-b9b000ee at 2:39:54.70, server packet 46572
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T34. server message: `Nothing seems to happen...`

- **Verdict:** clear, wording
- **Jagex:** `Nothing seems to happen...` (type 0)
- **Upstream:** `but nothing happens...` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1089`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1125`)
- **Proof:** 19 times in 1 recording; R-de87ae66 at 0:07:01.22, server packet 1928
- **Note:** Jagex says this while the Book of binding is carried (gem works right after dropping it); upstream sends 'but nothing happens...' for both that and a wrong gem

#### T35. player dialogue: `what do you mean`

- **Verdict:** clear, punctuation
- **Jagex:** `what do you mean`
- **Upstream:** `what do you mean?` (`P/authentic/quests/members/grandtree/GrandTree.java:556`)
- **Proof:** 19 times in 10 recordings; R-828a0c47 at 1:10:43.46, server packet 15747 (session 1); R-daf60646 at 0:34:58.20, server packet 8256; R-f0645adb at 0:42:00.36, server packet 9744
- **Note:** Glough.

#### T36. server message: `Your magic ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your magic ability has returned to normal` (type 0)
- **Upstream:** `Your magic ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:237`)
- **Proof:** 18 times in 17 recordings; R-23cf6c65 at 0:05:18.16, server packet 1259; R-aa863aba at 0:29:27.98, server packet 6958; R-1987c58a at 0:21:12.84, server packet 5036
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T37. server message: `Your fishing ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your fishing ability has returned to normal` (type 0)
- **Upstream:** `Your fishing ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:241`)
- **Proof:** 16 times in 12 recordings; R-aa863aba at 0:20:55.56, server packet 4981; R-a2dea1fc at 0:21:48.00, server packet 4903; R-34c71b76 at 2:28:34.84, server packet 35502
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T38. message box: `@yel@A = @red@:v  @yel@B = @red@x:   @yel@C = @red@za% %@yel@D = @red@qe  @yel@E = @red@:::   @yel@F = @red@hb% %@yel@G = @red@qa  @yel@H = @red@x   @yel@I = @red@xa% %@yel@J = @red@ve  @yel@K = @red@vo   @yel@L = @red@va% %@yel@M = @red@ql  @yel@N = @red@ha   @yel@O = @red@ho% %@yel@P = @red@ni  @yel@Q = @red@na   @yel@R = @red@qi% %@yel@S = @red@sol  @yel@T = @red@lat   @yel@U = @red@z% %@yel@V = @red@::  @yel@W = @red@h:   @yel@X = @red@:i:% %@yel@Y = @red@im  @yel@Z = @red@dim`

- **Verdict:** clear, spacing
- **Jagex:** `@yel@A = @red@:v  @yel@B = @red@x:   @yel@C = @red@za% %@yel@D = @red@qe  @yel@E = @red@:::   @yel@F = @red@hb% %@yel@G = @red@qa  @yel@H = @red@x   @yel@I = @red@xa% %@yel@J = @red@ve  @yel@K = @red@vo   @yel@L = @red@va% %@yel@M = @red@ql  @yel@N = @red@ha   @yel@O = @red@ho% %@yel@P = @red@ni  @yel@Q = @red@na   @yel@R = @red@qi% %@yel@S = @red@sol  @yel@T = @red@lat   @yel@U = @red@z% %@yel@V = @red@::  @yel@W = @red@h:   @yel@X = @red@:i:% %@yel@Y = @red@im  @yel@Z = @red@dim`
- **Upstream:** `...red@:i:% %@yel@Y = @red@im  @yel@Z = @red@dim% %` (`P/authentic/itemactions/InvAction.java:56-57`, `P/authentic/itemactions/InvAction.java:301-316`)
- **Proof:** 15 times in 10 recordings; R-828a0c47 at 0:31:00.34, server packet 6823 (session 1); R-daf60646 at 0:34:38.78, server packet 8187; R-1fa192fa at 0:09:28.02, server packet 2265
- **Note:** Alphabet table identical; upstream appends a trailing '% %' (two extra line breaks) after '@red@dim' that Jagex's box does not have.

#### T39. server message: `@red@Iban will save you....he'll save us all`

- **Verdict:** clear, case
- **Jagex:** `@red@Iban will save you....he'll save us all` (type 0)
- **Upstream:** `@red@iban will save you....he'll save us all` (`S/event/custom/UndergroundPassMessages.java:27`)
- **Proof:** 15 times in 6 recordings; R-566de4d2 at 1:40:44.42, server packet 24183; R-5a1e83cd at 3:57:45.58, server packet 53227; R-5738e2ef at 4:02:57.18, server packet 57021

#### T40. server message: `Do you want to follow the technical plans?`

- **Verdict:** clear, spacing
- **Jagex:** `Do you want to follow the technical plans?` (type 0)
- **Upstream:** `Do you want to follow the technical plans ?` (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:180`)
- **Proof:** 15 times in 3 recordings; R-52a5a171 at 0:14:03.02, server packet 3171; R-9c8c4007 at 1:37:28.10, server packet 22486; R-ded04e82 at 3:14:30.32, server packet 46091

#### T41. server message: `What sort of dough do you wish to make?`

- **Verdict:** clear, wording
- **Jagex:** `What sort of dough do you wish to make?` (type 3)
- **Upstream:** `What would you like to make?` (`P/authentic/skills/cooking/InvCooking.java:92`, `P/authentic/skills/cooking/InvCooking.java:96`)
- **Proof:** 15 times in 6 recordings; R-5eacb8b6 at 0:04:54.58, server packet 1215; R-2d1ba734 at 1:40:49.48, server packet 23511; R-93e0f3d1 at 0:09:22.04, server packet 2015
- **Note:** Flour + water dough prompt; Jagex QUEST, upstream GAME

#### T42. server message: `You find some pottery`

- **Verdict:** clear, wording
- **Jagex:** `You find some pottery` (type 0)
- **Upstream:** `You find some old pottery` (`P/authentic/quests/members/digsite/DigsiteObjects.java:140`, `P/authentic/quests/members/digsite/DigsiteDigAreas.java:103`)
- **Proof:** 15 times in 4 recordings; R-7eef4259 at 0:03:59.92, server packet 1036; R-f9beb17c at 1:25:11.98, server packet 19527; R-83a7b7a5 at 0:27:18.88, server packet 5951
- **Note:** Specimen tray reuses the dig-area helper; Jagex tray says 'some pottery' (dig areas keep 'old pottery')

#### T43. server message: `but it heals some health`

- **Verdict:** clear, wording
- **Jagex:** `but it heals some health` (type 3)
- **Upstream:** `It heals some health` (`P/authentic/itemactions/Eating.java:94`, `P/authentic/itemactions/Eating.java:151`, `P/authentic/itemactions/Eating.java:223`)
- **Proof:** 15 times in 5 recordings; R-56b9d34d at 1:08:40.44, server packet 15644; R-5738e2ef at 2:22:22.48, server packet 33218; R-0dd6d2d0 at 0:12:11.78, server packet 3037
- **Note:** upstream's generic heal line lacks Jagex's lead-in 'but' (and capitalises 'It') after worm hole/toad batta/worm batta; shared generic call site

#### T44. server message: `@whi@Once you finish the tutorial, typing here sends messages to nearby players`

- **Verdict:** clear, colour
- **Jagex:** `@whi@Once you finish the tutorial, typing here sends messages to nearby players` (type 0)
- **Upstream:** `Once you finish the tutorial, typing here sends messages to nearby players` (`S/net/rsc/handlers/ChatHandler.java:28`)
- **Proof:** 14 times in 5 recordings; R-a8987ee4 at 0:00:04.34, server packet 41; R-b2cfe49d at 0:03:50.52, server packet 798; R-d4c3cf86 at 0:12:49.26, server packet 2854
- **Note:** Jagex sends the colour @whi@ (in the colour field); upstream none.

#### T45. server message: `You eat the toads legs`

- **Verdict:** clear, wording
- **Jagex:** `You eat the toads legs` (type 3)
- **Upstream:** `You eat the toad legs` (`P/authentic/itemactions/Eating.java:206`)
- **Proof:** 14 times in 4 recordings; R-e8e57fb5 at 0:44:17.10, server packet 9590; R-128846ca at 0:43:36.24, server packet 10348; R-ed052ab5 at 0:22:41.78, server packet 5458
- **Note:** Generic 'You eat the ' + lowercased name 'Toad legs'; Jagex 'toads legs'

#### T46. server message: `you twist the stone tile to one side`

- **Verdict:** clear, case
- **Jagex:** `you twist the stone tile to one side` (type 0)
- **Upstream:** `You twist the stone tile to one side` (`P/authentic/misc/RandomObjects.java:107`)
- **Proof:** 14 times in 9 recordings; R-828a0c47 at 0:21:22.84, server packet 4719 (session 1); R-daf60646 at 0:20:53.98, server packet 5077; R-f0645adb at 0:09:47.96, server packet 2627

#### T47. NPC chat: `Oi get away from there`

- **Verdict:** clear, punctuation
- **Jagex:** `Oi get away from there`
- **Upstream:** `Oi get away from there!` (`conf/languages/AuthenticMessages_en_UK.properties:4`, `P/authentic/quests/members/MerlinsCrystal.java:84`)
- **Proof:** 14 times in 7 recordings; R-4fc2e808 at 0:59:35.18, server packet 12220; R-c52318c2 at 0:34:54.22, server packet 8030; R-6a57ee58 at 0:01:12.70, server packet 483
- **Note:** Arhein's line; upstream's message file adds '!'.

#### T48. player dialogue: `So where can I find this dragon`

- **Verdict:** clear, punctuation
- **Jagex:** `So where can I find this dragon`
- **Upstream:** `So where can I find this dragon?` (`P/authentic/quests/free/DragonSlayer.java:91`, `P/authentic/quests/free/DragonSlayer.java:147`, `P/authentic/quests/free/DragonSlayer.java:167`, `S/plugins/Functions.java:361`)
- **Proof:** 14 times in 3 recordings; R-b1a71d24 at 2:33:16.92, server packet 34449; R-373c62c6 at 0:08:36.32, server packet 2042; R-c1306d32 at 0:24:03.72, server packet 5622
- **Note:** Jagex's menu shows the '?' but the player says the line without it; upstream's multi says the option verbatim.

#### T49. message box: `@red@*** Shantay Disclaimer*** % % @gre@The Desert is a VERY Dangerous place.% %@red@Do not enter if you're scared of dying.% %@gre@Beware of high temperatures, sand storms, and slavers.% % @red@No responsibility is taken by Shantay % % @gre@If anything bad happens to you under any circumstances.% %`

- **Verdict:** clear, punctuation
- **Jagex:** `@red@*** Shantay Disclaimer*** % % @gre@The Desert is a VERY Dangerous place.% %@red@Do not enter if you're scared of dying.% %@gre@Beware of high temperatures, sand storms, and slavers.% % @red@No responsibility is taken by Shantay % % @gre@If anything bad happens to you under any circumstances.% %`
- **Upstream:** `@red@*** Shantay Disclaimer***% %@gre@The Desert is a VERY Dangerous place.% %@red@Do not enter if you're scared of dying.% %@gre@Beware of high temperatures, sand storms, and slavers% %@red@No responsibility is taken by Shantay% %@gre@If anything bad happens to you under any circumstances.` (`P/authentic/itemactions/InvAction.java:95-96`, `P/authentic/itemactions/InvAction.java:604-611`, `P/authentic/npcs/alkharid/ShantayPassNpcs.java:582-584`)
- **Proof:** 13 times in 9 recordings; R-73c712cd at 0:34:05.98, server packet 7712; R-5abe29fd at 0:17:12.02, server packet 3708; R-e933787c at 0:00:02.54, server packet 27
- **Note:** Both paths (read item; pick up + "Yes, I'll read it now!") send the same string. Jagex 'slavers.' vs upstream 'slavers'; Jagex '*** % % @gre@', 'slavers.% % @red@', 'Shantay % % @gre@' vs '***% %@gre@', 'slavers% %@red@', 'Shantay% %@gre@'; Jagex ends with '% %', upstream doesn't.

#### T50. message box: `@red@While I sense the soft beating of a good heart I will not open% %@red@Feed me three crests of the blessed warriors, and the @red@creatures @red@remains% %@red@Throw them to me as an offering, a gift of hatred, a token% %@red@Then finally rejoice as all goodness dies in my flames`

- **Verdict:** clear, spacing
- **Jagex:** `@red@While I sense the soft beating of a good heart I will not open% %@red@Feed me three crests of the blessed warriors, and the @red@creatures @red@remains% %@red@Throw them to me as an offering, a gift of hatred, a token% %@red@Then finally rejoice as all goodness dies in my flames`
- **Upstream:** `... of the blessed warriors, and the%@red@creatures remains% %@red@Throw them to me as an offering, a gift of hatred, a token% %@red@Then finally rejoice...` (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java:246-251`)
- **Proof:** 13 times in 5 recordings; R-566de4d2 at 0:12:33.56, server packet 3184; R-5738e2ef at 2:30:57.00, server packet 35299; R-0dd6d2d0 at 0:12:35.60, server packet 3123
- **Note:** Jagex 'and the @red@creatures @red@remains' vs upstream 'and the%@red@creatures remains': upstream starts a new line ('%') where Jagex has a space, and drops the second (same-colour) '@red@' before 'remains'. Rest identical.

#### T51. server message: `and it heals some health`

- **Verdict:** clear, wording
- **Jagex:** `and it heals some health` (type 3)
- **Upstream:** `It heals some health` (`P/authentic/itemactions/Eating.java:88`, `P/authentic/itemactions/Eating.java:223`)
- **Proof:** 13 times in 8 recordings; R-566de4d2 at 2:38:08.04, server packet 37312; R-56b9d34d at 1:17:50.98, server packet 18101; R-79ae6080 at 0:23:36.20, server packet 5488
- **Note:** Jagex 'and it heals some health' after the choc bomb; upstream sends the generic 'It heals some health' (no 'and', capital I); shared call site with 'but it heals some health'

#### T52. server message: `You are too tired to jump the wall`

- **Verdict:** clear, case
- **Jagex:** `You are too tired to jump the wall` (type 3)
- **Upstream:** `you are too tired to jump the wall` (`P/authentic/skills/agility/BarbarianAgilityCourse.java:157`)
- **Proof:** 12 times in 4 recordings; R-99dbd882 at 0:18:39.10, server packet 4713; R-647a75fd at 0:40:45.28, server packet 9155; R-cf02d7b5 at 0:29:37.56, server packet 7946 (session 2)

#### T53. server message: `You find a cracked rock`

- **Verdict:** clear, wording
- **Jagex:** `You find a cracked rock` (type 0)
- **Upstream:** `You find a broken rock sample` (`P/authentic/quests/members/digsite/DigsiteObjects.java:140`, `P/authentic/quests/members/digsite/DigsiteDigAreas.java:73`)
- **Proof:** 12 times in 4 recordings; R-f2edada3 at 1:39:14.22, server packet 21827; R-7eef4259 at 0:02:15.92, server packet 665; R-83a7b7a5 at 0:27:51.50, server packet 6099
- **Note:** Specimen tray reuses the dig-area helper; Jagex tray says 'a cracked rock'

#### T54. server message: `You make the clay into a bowl`

- **Verdict:** clear, case
- **Jagex:** `You make the clay into a bowl` (type 3)
- **Upstream:** `you make the clay into a bowl` (`P/authentic/skills/crafting/Crafting.java:974`, `P/authentic/skills/crafting/Crafting.java:1013`, `P/authentic/skills/crafting/Crafting.java:1616`, `conf/defs/ItemDefs.json:7825`)
- **Proof:** 12 times in 9 recordings; R-b1a71d24 at 0:14:14.14, server packet 3151; R-2bd565b8 at 0:38:55.84, server packet 8922; R-43b1dd3a at 0:21:09.32, server packet 5292
- **Note:** upstream starts with lowercase 'you'; Jagex 'You'

#### T55. server message: `You need to talk to the customs officer before you can board the ship`

- **Verdict:** clear, wording
- **Jagex:** `You need to talk to the customs officer before you can board the ship` (type 0)
- **Upstream:** `I need to speak to the customs official before boarding the ship.` (`P/authentic/npcs/brimhaven/BoatFromBrimhaven.java:78`, `P/authentic/npcs/brimhaven/BoatFromBrimhaven.java:82`)
- **Proof:** 12 times in 7 recordings; R-878dc239 at 0:58:32.12, server packet 12982; R-c39f5b22 at 0:31:17.78, server packet 7590; R-a226c346 at 0:09:47.16, server packet 2146
- **Note:** Upstream sends this only with no official within 5 tiles; with one near it goes straight to the search dialogue with no message. Jagex sends its line, then the dialogue

#### T56. server message: `kardia doesn't seem interested in talking`

- **Verdict:** clear, wording
- **Jagex:** `kardia doesn't seem interested in talking` (type 0)
- **Upstream:** `The Kardia the Witch does not appear interested in talking` (`P/authentic/defaults/Default.java:79`)
- **Proof:** 11 times in 6 recordings; R-566de4d2 at 3:05:43.60, server packet 43759; R-5a1e83cd at 4:27:08.56, server packet 60286; R-79ae6080 at 0:46:01.98, server packet 10679 (session 1)
- **Note:** No talk handler for NPC 643; default fallback

#### T57. message box: `@red@I came to cleanse these mountain passes of the dark forces%@red@that dwell here, I knew my journey would be treacherous.% %@red@I have deposited Spheres of Light in some of the tunnels%@red@These spheres are a beacon of saftey for all who come.%@red@I still feel iban relentlessly tugging at my weak soul.% %@red@The spheres were created by Saradominist mages.%@red@When held they boost faith and courage%@red@bringing out any innate goodness to ones heart%@red@illuminating the dark caverns with the light of saradomin%@red@bringing fear and pain to all who embrace the dark side.% %@red@My men are still repelled by 'ibans well', it seems as if%@red@there pure hearts bar them from entering%@red@ibans realm%@red@my turn has come, I dare not admit it to my loyal men%@red@But I fear for my soul`

- **Verdict:** clear, wording
- **Jagex:** `@red@I came to cleanse these mountain passes of the dark forces%@red@that dwell here, I knew my journey would be treacherous.% %@red@I have deposited Spheres of Light in some of the tunnels%@red@These spheres are a beacon of saftey for all who come.%@red@I still feel iban relentlessly tugging at my weak soul.% %@red@The spheres were created by Saradominist mages.%@red@When held they boost faith and courage%@red@bringing out any innate goodness to ones heart%@red@illuminating the dark caverns with the light of saradomin%@red@bringing fear and pain to all who embrace the dark side.% %@red@My men are still repelled by 'ibans well', it seems as if%@red@there pure hearts bar them from entering%@red@ibans realm%@red@my turn has come, I dare not admit it to my loyal men%@red@But I fear for my soul`
- **Upstream:** `...@red@These spheres are a beacon of safety for all who come.%@red@I still feel iban relentlessly tugging at my weak soul.% %@red@The spheres were creat...` (`P/authentic/itemactions/InvAction.java:104-105`, `P/authentic/itemactions/InvAction.java:634-653`)
- **Proof:** 10 times in 6 recordings; R-4d4d1fd7 at 1:28:14.72, server packet 19797; R-5738e2ef at 1:31:30.80, server packet 21285; R-b705d63a at 0:44:08.72, server packet 9994
- **Note:** Only difference: Jagex spells 'saftey'; upstream corrected it to 'safety' (InvAction.java:642).

#### T58. menu option: `Why are you called boot`

- **Verdict:** clear, punctuation
- **Jagex:** `Why are you called boot`
- **Upstream:** `Why are you called boot?` (`P/authentic/npcs/dwarvenmine/Boot.java:23`)
- **Proof:** 10 times in 5 recordings; R-6b0026e4 at 0:04:59.26, server packet 1323; R-3e6784a4 at 1:23:15.96, server packet 19880; R-6a61b64f at 0:28:24.10, server packet 7307

#### T59. server message: `Johnny the beard is not interested in talking`

- **Verdict:** clear, wording
- **Jagex:** `Johnny the beard is not interested in talking` (type 3)
- **Upstream:** `The Jonny the beard does not appear interested in talking` (`P/authentic/defaults/Default.java:79`, `P/authentic/quests/free/ShieldOfArrav.java:92`)
- **Proof:** 10 times in 7 recordings; R-28f33a17 at 0:13:52.18, server packet 3029; R-8416e390 at 0:09:13.52, server packet 2048; R-f23559de at 0:11:46.54, server packet 2860
- **Note:** No talk handler for NPC 25 (Shield of Arrav only blocks Katrine); default fallback, GAME where Jagex uses QUEST

#### T60. server message: `You carefully try to pick you way down the rocks.`

- **Verdict:** clear, wording
- **Jagex:** `You carefully try to pick you way down the rocks.` (type 0)
- **Upstream:** `You carefully pick your way through the rocks.` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:81`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:100`)
- **Proof:** 10 times in 4 recordings; R-da513179 at 0:24:32.12, server packet 5895; R-8a007df5 at 2:10:51.56, server packet 32490; R-72bf1669 at 2:16:18.30, server packet 34662
- **Note:** Jagex uses this line for climbing down and upstream's line only for climbing up; upstream sends one line for both directions

#### T61. server message: `Your Orange key has gone!`

- **Verdict:** clear, case
- **Jagex:** `Your Orange key has gone!` (type 0)
- **Upstream:** `Your orange key has gone!` (`P/authentic/defaults/DoorAction.java:1047`, `P/authentic/defaults/DoorAction.java:1097`, `conf/defs/ItemDefs.json:8998`)
- **Proof:** 10 times in 3 recordings; R-b1a71d24 at 2:50:09.00, server packet 38513; R-373c62c6 at 0:15:20.56, server packet 3652; R-c1306d32 at 0:38:24.68, server packet 9011
- **Note:** upstream lowercases the item name; Jagex capitalises the colour ('Orange key'); same call site as 'Your Yellow key has gone!', 'Your Black key has gone!'

#### T62. server message: `Your Yellow key has gone!`

- **Verdict:** clear, case
- **Jagex:** `Your Yellow key has gone!` (type 0)
- **Upstream:** `Your yellow key has gone!` (`P/authentic/defaults/DoorAction.java:1052`, `P/authentic/defaults/DoorAction.java:1097`, `conf/defs/ItemDefs.json:9021`)
- **Proof:** 10 times in 3 recordings; R-b1a71d24 at 2:58:51.64, server packet 40690; R-373c62c6 at 0:16:07.64, server packet 3853; R-c1306d32 at 0:39:15.96, server packet 9256
- **Note:** upstream lowercases the item name; Jagex 'Yellow key'; same call site as 'Your Orange key has gone!', 'Your Black key has gone!'

#### T63. server message: `and find a small amulet`

- **Verdict:** clear, wording
- **Jagex:** `and find a small amulet` (type 0)
- **Upstream:** `inside you find a small amulet` (`P/authentic/quests/members/Waterfall_Quest.java:431`, `P/authentic/quests/members/Waterfall_Quest.java:435`)
- **Proof:** 10 times in 6 recordings; R-ac9b8efe at 1:08:18.96, server packet 16667; R-e984056f at 1:12:51.30, server packet 18840; R-41649b63 at 0:27:11.88, server packet 6464
- **Note:** Jagex: first find 'inside you find...', repeat finds (after dropping the amulet) 'and find a small amulet'; upstream always the first

#### T64. server message: `there are buckets in the crate`

- **Verdict:** clear, wording
- **Jagex:** `there are buckets in the crate` (type 3)
- **Upstream:** `there are buckets in this crate` (`P/authentic/quests/members/MerlinsCrystal.java:99`, `conf/languages/AuthenticMessages_en_UK.properties:10`)
- **Proof:** 10 times in 4 recordings; R-1ef4fe83 at 0:39:28.40, server packet 8590; R-6a57ee58 at 0:01:26.82, server packet 529; R-7080e0c8 at 0:00:04.38, server packet 33
- **Note:** 'this crate' vs Jagex 'the crate'; upstream also sends type 0 GAME where Jagex sends type 3 QUEST

#### T65. NPC chat: `No, I'm not`

- **Verdict:** clear, case
- **Jagex:** `No, I'm not`
- **Upstream:** `No, i'm not` (`P/authentic/quests/free/CooksAssistant.java:62`)
- **Proof:** 10 times in 5 recordings; R-2fa9cdaa at 0:00:41.42, server packet 208; R-c849931c at 0:00:21.40, server packet 94; R-4d6545d1 at 0:01:01.04, server packet 241

#### T66. message box: `       Volatile chemicals - Notes on experimental chemistry.                                                                                                                                             In order to ease the mining Process, my colleagues and I decided we needed something stronger than picks to delve under the digsite. As I already had an intermediate knowledge of herblaw, I experimented on certain chemicals, and invented a compound of tremendous power, which, if subjected to a spark would literally explode. We used vials of this compound with great results, as it enabled us to reach further than ever before.             Here is what I have left of the compound's recipe:                                                                                                                                                                 1 measure of ammonium nitrate powder,                                                        1 measure of nitroglycerin,                                                                            1 measure of ground charcoal.                                                                        1 measure of  ?                                    Unfortunately the last ingredient was not written down, but we understand that a certain root grows around these parts that was used to very good effect...`

- **Verdict:** clear, spacing
- **Jagex:** `       Volatile chemicals - Notes on experimental chemistry.                                                                                                                                             In order to ease the mining Process, my colleagues and I decided we needed something stronger than picks to delve under the digsite. As I already had an intermediate knowledge of herblaw, I experimented on certain chemicals, and invented a compound of tremendous power, which, if subjected to a spark would literally explode. We used vials of this compound with great results, as it enabled us to reach further than ever before.             Here is what I have left of the compound's recipe:                                                                                                                                                                 1 measure of ammonium nitrate powder,                                                        1 measure of nitroglycerin,                                                                            1 measure of ground charcoal.                                                                        1 measure of  ?                                    Unfortunately the last ingredient was not written down, but we understand that a certain root grows around these parts that was used to very good effect...`
- **Upstream:** `Volatile chemicals - Notes on experimental chemistry. % %In order to ease the mining Process, my colleagues and I decided we needed something stronger...` (`P/authentic/itemactions/InvAction.java:119-120`, `P/authentic/itemactions/InvAction.java:717-733`)
- **Proof:** 9 times in 5 recordings; R-f2edada3 at 1:07:02.34, server packet 14809; R-138c147d at 0:01:56.18, server packet 610; R-5d73fb94 at 0:05:14.08, server packet 1277
- **Note:** Same words, but Jagex lays the page out with space runs and no '%': 7 leading spaces; 141 spaces after the title where upstream has ' % %'; 13 spaces before 'Here is' (upstream 1); 56-161-space runs between recipe lines where upstream has '% '; Jagex 'measure of  ?' (2 spaces).

#### T67. message box: `% %@red@Crumbling some of the dove's bones onto the doll, I cast @red@my mind's eye onto Iban's body. My ritual was complete, @red@soon he would be coming to life. I, Kardia, had resurrected @red@the legendary Iban, the most powerful evil being ever to @red@take human form. And I alone knew that the same @red@process that I had used to create him, was also capable @red@of destroying him.% %@red@But now I was exhausted. As I closed my eyes to sleep, I @red@was settled by a strange feeling of contentment @red@anticipation of the evil that Iban would soon unleash.`

- **Verdict:** clear, spacing
- **Jagex:** `% %@red@Crumbling some of the dove's bones onto the doll, I cast @red@my mind's eye onto Iban's body. My ritual was complete, @red@soon he would be coming to life. I, Kardia, had resurrected @red@the legendary Iban, the most powerful evil being ever to @red@take human form. And I alone knew that the same @red@process that I had used to create him, was also capable @red@of destroying him.% %@red@But now I was exhausted. As I closed my eyes to sleep, I @red@was settled by a strange feeling of contentment @red@anticipation of the evil that Iban would soon unleash.`
- **Upstream:** `...s bones onto the doll, I cast%@red@my mind's eye onto Iban's body. My ritual was complete,%@red@soon he would be coming to life. I, Kardia, had resurr...` (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java:53`, `124-125`, `P/authentic/itemactions/InvAction.java:854-865`)
- **Proof:** 9 times in 6 recordings; R-566de4d2 at 3:08:23.60, server packet 44315; R-5a1e83cd at 0:54:13.20, server packet 12944; R-79ae6080 at 0:15:35.86, server packet 3638
- **Note:** Rock 922: same words, but at all 8 inner line starts Jagex has ' @red@' where upstream has '%@red@' (forced line break). Old journal: upstream's 'conscience' page has no 'continue reading', so this page is never sent there (missing on that path).

#### T68. message box: `Bervirius, son of King Danthalas, was killed in battle.% % His devout Mother Rashiliyia was so heartbroken that she swore fealty to Zamorak if he would return her son to her. % % Bervirius returned as an undead creature and terrorized the King and Queen. Many guards died fighting the Undead Berverious, eventually the undead Bervirius was set on fire and soon only the bones remained. % % His remains were taken far to the South, and then towards the setting sun to a tomb that is surrounded by and level with the sea. The only remedy for containing the spirits of witches and undead.`

- **Verdict:** clear, wording
- **Jagex:** `Bervirius, son of King Danthalas, was killed in battle.% % His devout Mother Rashiliyia was so heartbroken that she swore fealty to Zamorak if he would return her son to her. % % Bervirius returned as an undead creature and terrorized the King and Queen. Many guards died fighting the Undead Berverious, eventually the undead Bervirius was set on fire and soon only the bones remained. % % His remains were taken far to the South, and then towards the setting sun to a tomb that is surrounded by and level with the sea. The only remedy for containing the spirits of witches and undead.`
- **Upstream:** `Bervirius, song of King Danthalas, was killed in battle.% %His devout Mother Rashiliyia was so heartbroken that she% swore fealty to Zamorak if he wou...` (`P/authentic/quests/members/shilovillage/ShiloVillageUtils.java:396-413`)
- **Proof:** 9 times in 5 recordings; R-6858bee9 at 0:13:50.88, server packet 3418; R-2975caf3 at 0:07:18.02, server packet 1844; R-8a007df5 at 0:43:05.08, server packet 10941
- **Note:** Upstream typo 'song of King' vs Jagex 'son of King'. Also spacing: Jagex '% % His', 'her. % % Bervirius', 'remained. % % His' vs '% %His', 'her.% %Bervirius', 'remained.% %His'; upstream breaks 'she% swore' where Jagex has 'she swore'.

#### T69. server message: `..some damaged armour`

- **Verdict:** clear, case
- **Jagex:** `..some damaged armour` (type 0)
- **Upstream:** `..some Damaged armour` (`P/authentic/minigames/fishingtrawler/TrawlerCatch.java:19`, `P/authentic/minigames/fishingtrawler/TrawlerCatch.java:119`, `conf/defs/ItemDefs.json:26616`)
- **Proof:** 9 times in 2 recordings; R-acc093e9 at 0:35:18.44, server packet 7959; R-eb83a55f at 0:39:48.14, server packet 9264
- **Note:** item name not lowercased ('Damaged' vs 'damaged'); upstream also sends QUEST (Functions.mes) where Jagex sends GAME

#### T70. server message: `You hammer the Bronze Bar and make some bronze wire `

- **Verdict:** clear, spacing
- **Jagex:** `You hammer the Bronze Bar and make some bronze wire ` (type 3)
- **Upstream:** `You hammer the Bronze Bar and make some bronze wire` (`P/authentic/skills/smithing/Smithing.java:567`)
- **Proof:** 9 times in 5 recordings; R-54cf5d39 at 0:16:06.74, server packet 3718; R-6a61b64f at 0:27:27.40, server packet 7073; R-6fd59146 at 0:06:49.38, server packet 1653
- **Note:** Jagex ends with a space.

#### T71. server message: `the dwarf gives you a new cannon part`

- **Verdict:** clear, wording
- **Jagex:** `the dwarf gives you a new cannon part` (type 0)
- **Upstream:** `the dwarf gives you a new cannon` (`P/authentic/quests/members/DwarfCannon.java:214`, `P/authentic/quests/members/DwarfCannon.java:219-240`)
- **Proof:** 9 times in 4 recordings; R-ca567e92 at 0:02:29.56, server packet 573; R-5dc1bd05 at 0:01:22.82, server packet 335; R-b43b6568 at 0:02:32.38, server packet 556
- **Note:** Jagex says "new cannon part" when replacing a lone base (stage 1, 9x); upstream says "new cannon" at every stage. Upstream mes is QUEST, Jagex GAME.

#### T72. server message: `you need some sand to make glass`

- **Verdict:** clear, case
- **Jagex:** `you need some sand to make glass` (type 3)
- **Upstream:** `You need some sand to make glass` (`P/authentic/skills/crafting/Crafting.java:198`)
- **Proof:** 9 times in 5 recordings; R-b6badaba at 0:00:11.70, server packet 65; R-89ce9cf5 at 0:00:06.24, server packet 114; R-35511290 at 0:02:26.52, server packet 820

#### T73. menu option: `If it's hidden how are you planning to find it?`

- **Verdict:** clear, punctuation
- **Jagex:** `If it's hidden how are you planning to find it?`
- **Upstream:** `If it's hidden how are you planning to find it` (`P/authentic/quests/members/LostCity.java:362`)
- **Proof:** 8 times in 4 recordings; R-2422793c at 0:14:12.68, server packet 3102; R-1e1401c1 at 0:11:33.20, server packet 2676; R-48658148 at 0:06:57.54, server packet 1664
- **Note:** Upstream drops the '?'.

#### T74. menu option: `Where can I find Silverlight`

- **Verdict:** clear, punctuation
- **Jagex:** `Where can I find Silverlight`
- **Upstream:** `Where can I find Silverlight?` (`P/authentic/quests/free/DemonSlayer.java:868`, `P/authentic/quests/free/DemonSlayer.java:1121`)
- **Proof:** 8 times in 7 recordings; R-06abbc6b at 0:04:22.80, server packet 1004; R-aa2b342d at 0:17:55.32, server packet 3982; R-3cc5e887 at 0:08:36.98, server packet 1831
- **Note:** Gypsy, in both menus.

#### T75. server message: `You can only attack players within 1 level of your own here`

- **Verdict:** clear, wording
- **Jagex:** `You can only attack players within 1 level of your own here` (type 0)
- **Upstream:** `You can only attack players within 1 levels of your own here` (`S/model/entity/player/Player.java:917-926`)
- **Proof:** 8 times in 3 recordings; R-76697292 at 1:15:30.62, server packet 24399; R-27346bc9 at 0:02:22.36, server packet 924; R-6a1622bf at 0:12:20.94, server packet 2780
- **Note:** Upstream always writes "levels"; Jagex writes "1 level" at wilderness level 1.

#### T76. server message: `You make a Holy symbol of Saradomin`

- **Verdict:** clear, case
- **Jagex:** `You make a Holy symbol of Saradomin` (type 3)
- **Upstream:** `You make a Holy Symbol of saradomin` (`P/authentic/skills/crafting/Crafting.java:882`, `P/authentic/skills/crafting/Crafting.java:928`, `conf/defs/ItemDefs.json:1017`)
- **Proof:** 8 times in 3 recordings; R-2bd565b8 at 0:28:13.82, server packet 6541; R-25cc3f13 at 0:00:08.78, server packet 111; R-7370bdb7 at 0:00:06.32, server packet 103
- **Note:** item name case: upstream 'Holy Symbol of saradomin', Jagex 'Holy symbol of Saradomin'; same call site as 'You make an unholy symbol of Zamorak'

#### T77. server message: `Your crafting ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your crafting ability has returned to normal` (type 0)
- **Upstream:** `Your crafting ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:243`)
- **Proof:** 8 times in 6 recordings; R-aa863aba at 0:29:28.02, server packet 6960; R-8903512c at 0:19:02.44, server packet 4428; R-123a3138 at 0:54:05.64, server packet 13417
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T78. server message: `you have already placed an earth rune here`

- **Verdict:** clear, spacing
- **Jagex:** `you have already placed an earth rune here` (type 0)
- **Upstream:** `you have already placed anEarth-Rune here` (`P/authentic/quests/members/Waterfall_Quest.java:794`, `P/authentic/quests/members/Waterfall_Quest.java:844`, `conf/defs/ItemDefs.json:787`)
- **Proof:** 8 times in 4 recordings; R-ac9b8efe at 1:44:26.32, server packet 26010; R-41649b63 at 0:43:37.84, server packet 10701; R-bf4fdb54 at 2:19:02.84, server packet 35099
- **Note:** article() returns 'an' with no space, giving 'anEarth-Rune'; also raw name 'Earth-Rune' (capital, hyphen) vs Jagex 'earth rune'

#### T79. NPC chat: `And the winner is..`

- **Verdict:** clear, punctuation
- **Jagex:** `And the winner is..`
- **Upstream:** `And the winner is...` (`P/authentic/quests/members/FishingContest.java:235`)
- **Proof:** 8 times in 3 recordings; R-a2dea1fc at 0:39:03.00, server packet 8808; R-ef703163 at 0:34:19.34, server packet 7442; R-3742cd16 at 0:59:42.16, server packet 14630
- **Note:** Jagex two dots, upstream three.

#### T80. message box: `                                   THE TALE OF SCORPIUS:                                                         A HISTORY OF ASTROLOGY IN RUNESCAPE.                      At the start of the Fourth age, A learned man by the name of Scorpius, known well for his powers of vision and magic, sought communion with the gods of the world. After many years of study he developed a machine infused with magical power, that had the ability to pierce into the very heavens itself, a huge eye that gave the user sight like never before. As Time passed Scorpius grew adept at his skill, and followed the star movements themselves which he mapped and named, and are still used to this very day. Before long Scorpius used his knowledge for predicting the future and gaining dark knowledge. Years after his death, the plans of Scorpius were uncovered at an ancient Zamorakian worship site, and the heavenly eye was again constructed. Since then many have learned the ways of the Astrologer. Some claim his ghost still wanders ever seeking his master Zamorak, and will grant those adept in the arts of the Astrologer a blessing of power. Here ends the tale of how Astrology entered the known world.`

- **Verdict:** clear, spacing
- **Jagex:** `                                   THE TALE OF SCORPIUS:                                                         A HISTORY OF ASTROLOGY IN RUNESCAPE.                      At the start of the Fourth age, A learned man by the name of Scorpius, known well for his powers of vision and magic, sought communion with the gods of the world. After many years of study he developed a machine infused with magical power, that had the ability to pierce into the very heavens itself, a huge eye that gave the user sight like never before. As Time passed Scorpius grew adept at his skill, and followed the star movements themselves which he mapped and named, and are still used to this very day. Before long Scorpius used his knowledge for predicting the future and gaining dark knowledge. Years after his death, the plans of Scorpius were uncovered at an ancient Zamorakian worship site, and the heavenly eye was again constructed. Since then many have learned the ways of the Astrologer. Some claim his ghost still wanders ever seeking his master Zamorak, and will grant those adept in the arts of the Astrologer a blessing of power. Here ends the tale of how Astrology entered the known world.`
- **Upstream:** `THE TALE OF SCORPIUS: %A HISTORY OF ASTROLOGY IN RUNESCAPE. %At the start of the Fourth age, A learned man by the name of Scorpius, known well for his...` (`P/authentic/itemactions/InvAction.java:47-48`, `P/authentic/itemactions/InvAction.java:199-219`)
- **Proof:** 7 times in 6 recordings; R-6761042f at 0:11:07.40, server packet 2432; R-dad30bb3 at 0:14:16.30, server packet 3190; R-80d6b24f at 0:23:32.78, server packet 5249
- **Note:** Same words; Jagex centres the headings with spaces and has no '%': 35 leading spaces, 57 spaces after 'SCORPIUS:' and 22 after 'RUNESCAPE.' where upstream has ' %' (line breaks). Body identical.

#### T81. message box: `@red@The migration failed% %After spending half a century hiding underground you would think that the great migration would have improved life on runescape for tree gnomes. However, rather than the great liberation promised to us by king Healthorg at the end of the last age, we have been forced to live in hiding ,up trees or in the gnome maze, laughed at and mocked by man. Living in constant fear of human aggression, we are in a no better situation now then when we lived in the caves% %Change must come soon`

- **Verdict:** clear, spacing
- **Jagex:** `@red@The migration failed% %After spending half a century hiding underground you would think that the great migration would have improved life on runescape for tree gnomes. However, rather than the great liberation promised to us by king Healthorg at the end of the last age, we have been forced to live in hiding ,up trees or in the gnome maze, laughed at and mocked by man. Living in constant fear of human aggression, we are in a no better situation now then when we lived in the caves% %Change must come soon`
- **Upstream:** `@red@The migration failed % %After spending half a century hiding underground you would think that the great migration would have improved life on run...` (`P/authentic/itemactions/InvAction.java:59-60`, `P/authentic/itemactions/InvAction.java:319-325`)
- **Proof:** 7 times in 7 recordings; R-828a0c47 at 1:30:58.14, server packet 20200 (session 1); R-1fa192fa at 0:22:56.08, server packet 5336; R-2a914c77 at 0:41:25.92, server packet 8812
- **Note:** Only difference: upstream '@red@The migration failed % %' (space before the break, from " %" + " %") vs Jagex 'failed% %'.

#### T82. message box: `@red@They must be stopped% %Today I heard of three more gnomes slain by Khazard's human troops for fun, I cannot control my anger% %Humanity seems to have aquired a level of arrogance comparable to that of zamorak, killing and pillaging at will. We are small and at heart not warriors, but something must be done, we will pick up arms and go forth into the human world. We will defend ourselves and we will pursue justice for all gnomes who fell at the hands of humans`

- **Verdict:** clear, spacing
- **Jagex:** `@red@They must be stopped% %Today I heard of three more gnomes slain by Khazard's human troops for fun, I cannot control my anger% %Humanity seems to have aquired a level of arrogance comparable to that of zamorak, killing and pillaging at will. We are small and at heart not warriors, but something must be done, we will pick up arms and go forth into the human world. We will defend ourselves and we will pursue justice for all gnomes who fell at the hands of humans`
- **Upstream:** `@red@They must be stopped % %Today I heard of three more gnomes slain by Khazard's human troops for fun, I cannot control my anger % %Humanity seems t...` (`P/authentic/itemactions/InvAction.java:59-60`, `P/authentic/itemactions/InvAction.java:319-329`)
- **Proof:** 7 times in 7 recordings; R-828a0c47 at 1:31:16.40, server packet 20261 (session 1); R-1fa192fa at 0:23:10.26, server packet 5383; R-2a914c77 at 0:41:54.22, server packet 8909
- **Note:** Upstream 'stopped % %Today' and 'anger % %Humanity' (extra space before each break) vs Jagex 'stopped% %Today', 'anger% %Humanity'; upstream 'pickup arms' vs Jagex 'pick up arms'. Both keep 'aquired'.

#### T83. message box: `@red@gaining support% %Some of the local gnomes seem strangly deluded about humans, many actually believe that humans are not all naturally evil but instead vary from person to person% %This sort of talk could be the end for the tree gnomes and i must continue to convince my fellow gnome folk the cold truth about these human creatures, how they will not stop until all gnome life is destroyed - unless  we can destroy them first`

- **Verdict:** clear, spacing
- **Jagex:** `@red@gaining support% %Some of the local gnomes seem strangly deluded about humans, many actually believe that humans are not all naturally evil but instead vary from person to person% %This sort of talk could be the end for the tree gnomes and i must continue to convince my fellow gnome folk the cold truth about these human creatures, how they will not stop until all gnome life is destroyed - unless  we can destroy them first`
- **Upstream:** `@red@gaining support % %Some of the local gnomes seem strangly deluded about humans, many actually believe that humans are not all naturally evil but ...` (`P/authentic/itemactions/InvAction.java:59-60`, `P/authentic/itemactions/InvAction.java:319-333`)
- **Proof:** 7 times in 7 recordings; R-828a0c47 at 1:31:23.94, server packet 20288 (session 1); R-1fa192fa at 0:23:26.98, server packet 5438; R-2a914c77 at 0:42:15.52, server packet 8980
- **Note:** Upstream 'gaining support % %Some' and 'person % %This' (extra space before each break) vs Jagex 'support% %Some', 'person% %This'. Words identical.

#### T84. message box: `@yel@Ode to eternity % %@yel@A short piece written by Baxtorian himself% %What care I for this mortal coil, where treasures are yet so frail, for it is you that is my life blood, the wine to my holy grail% %and if i see the judgement day, when the gods fill the air with dust, i'll happily choke on your memory, as my kingdom turns to rust.`

- **Verdict:** clear, case
- **Jagex:** `@yel@Ode to eternity % %@yel@A short piece written by Baxtorian himself% %What care I for this mortal coil, where treasures are yet so frail, for it is you that is my life blood, the wine to my holy grail% %and if i see the judgement day, when the gods fill the air with dust, i'll happily choke on your memory, as my kingdom turns to rust.`
- **Upstream:** `@yel@Ode to Eternity@whi@% %@yel@A Short Piece Written by Baxtorian himself@whi@% % What care I for this mortal coil, where treasures are yet so frail...` (`P/authentic/quests/members/Waterfall_Quest.java:875-886`, `P/authentic/quests/members/Waterfall_Quest.java:927-935`)
- **Proof:** 7 times in 6 recordings; R-ac9b8efe at 0:32:34.30, server packet 7979; R-d8c16111 at 0:06:14.58, server packet 1537; R-50af74d5 at 0:48:54.84, server packet 11989
- **Note:** Upstream 'Ode to Eternity@whi@', 'A Short Piece Written', 'if I see', "I'll" vs Jagex 'Ode to eternity ', 'A short piece written', 'if i see', "i'll". Upstream adds '@whi@' x2, '% % What' (Jagex '% %What'), and breaks 'frail,%for', 'with% dust' where Jagex has spaces.

#### T85. server message: `They heal some health`

- **Verdict:** clear, wording
- **Jagex:** `They heal some health` (type 3)
- **Upstream:** `It heals some health` (`P/authentic/itemactions/Eating.java:223`)
- **Proof:** 7 times in 3 recordings; R-56b9d34d at 1:33:22.76, server packet 21462; R-2690bf61 at 0:41:33.46, server packet 9356; R-ded04e82 at 3:00:50.32, server packet 42931
- **Note:** upstream always says 'It'; Jagex uses 'They' for plural foods (dwellberries, choc crunchies, pineapple chunks)

#### T86. server message: `you close the cupboard`

- **Verdict:** clear, case
- **Jagex:** `you close the cupboard` (type 0)
- **Upstream:** `You close the cupboard` (`S/plugins/Functions.java:1541`, `P/authentic/quests/members/PlagueCity.java:887`)
- **Proof:** 7 times in 2 recordings; R-20741796 at 0:08:18.18, server packet 1846; R-afece1d1 at 1:46:28.06, server packet 25249

#### T87. NPC chat: `I should think it is probably because`

- **Verdict:** clear, spacing
- **Jagex:** `I should think it is probably because`
- **Upstream:** `I should think it is probably because ` (`P/authentic/quests/free/TheRestlessGhost.java:192`, `P/authentic/quests/free/TheRestlessGhost.java:280`)
- **Proof:** 7 times in 4 recordings; R-bd578f3c at 0:27:49.76, server packet 6269; R-8289e0cd at 0:08:55.02, server packet 1884; R-2407ee1a at 0:14:37.18, server packet 3374
- **Note:** Upstream adds a trailing space.

#### T88. message box: `...Rashiliyia did so love objects of beauty. Her tomb was adorned with crystals that glowed brightly when near to each other.`

- **Verdict:** clear, wording
- **Jagex:** `...Rashiliyia did so love objects of beauty. Her tomb was adorned with crystals that glowed brightly when near to each other.`
- **Upstream:** `...Rashiliyia did so love objects of beauty. Her tomb was adnorned with crystals that glowed brightly when near to each other.` (`P/authentic/quests/members/shilovillage/ShiloVillageUtils.java:344-366`)
- **Proof:** 6 times in 5 recordings; R-6858bee9 at 1:06:46.46, server packet 14840; R-2975caf3 at 0:07:02.98, server packet 1787; R-8a007df5 at 1:01:54.64, server packet 15388
- **Note:** Only difference: upstream misspells 'adnorned' where Jagex has 'adorned'.

#### T89. message box: `@red@invasion% %Troops board three fleets at karamja% %Fleet one attacks misthalin from south% %Fleet two groups at crandor and attacks Asgarnia fom west coast% %Fleet three sails north attack Kandarin from south rienforced by gnome foot soldiers leaving gnome stronghold% %All prisoners to be slain`

- **Verdict:** clear, wording
- **Jagex:** `@red@invasion% %Troops board three fleets at karamja% %Fleet one attacks misthalin from south% %Fleet two groups at crandor and attacks Asgarnia fom west coast% %Fleet three sails north attack Kandarin from south rienforced by gnome foot soldiers leaving gnome stronghold% %All prisoners to be slain`
- **Upstream:** `@red@invasion % %Troops board three fleets at karamja % %Fleet one attacks misthalin from south % %Fleet two groups at crandor and attacks Asgarnia fr...` (`P/authentic/itemactions/InvAction.java:65-66`, `P/authentic/itemactions/InvAction.java:351-368`)
- **Proof:** 6 times in 5 recordings; R-daf60646 at 0:34:06.14, server packet 8077; R-2a914c77 at 1:01:18.50, server packet 13303; R-5251f39a at 0:17:12.54, server packet 4034
- **Note:** Jagex typo 'Asgarnia fom west coast'; upstream corrected it to 'from'. Spacing: upstream puts a space before each of the 6 '% %' breaks ('invasion % %', 'karamja % %', ...) where Jagex has 'invasion% %'.

#### T90. server message: `A few lumps of uninteresting rock break off`

- **Verdict:** clear, wording
- **Jagex:** `A few lumps of uninteresting rock break off` (type 3)
- **Upstream:** `There is currently no ore available in this rock` (`P/authentic/skills/mining/Mining.java:193`, `P/authentic/skills/mining/Mining.java:199`)
- **Proof:** 6 times in 3 recordings; R-7ca7bde0 at 1:25:52.60, server packet 21615; R-b8d3e261 at 0:38:17.94, server packet 7922; R-6fd59146 at 0:02:19.64, server packet 570
- **Note:** rock 99 (ROCK_GENERIC2) has no mining def, so upstream treats it like a depleted rock: 'You swing your pick at the rock...' then this line

#### T91. server message: `One set of footprints seems lighter than the others. `

- **Verdict:** clear, spacing
- **Jagex:** `One set of footprints seems lighter than the others. ` (type 0)
- **Upstream:** `One set of footprints seems lighter than the others.` (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:331`)
- **Proof:** 6 times in 4 recordings; R-73c712cd at 0:49:11.82, server packet 10950; R-17a4a8b4 at 0:40:00.10, server packet 8860; R-177d548e at 0:00:22.52, server packet 297
- **Note:** Jagex ends with a space.

#### T92. server message: `The feather points north`

- **Verdict:** clear, case
- **Jagex:** `The feather points north` (type 3)
- **Upstream:** `the feather points north` (`P/authentic/quests/members/TheHolyGrail.java:367`)
- **Proof:** 6 times in 4 recordings; R-8894ff28 at 1:52:41.62, server packet 24873; R-aab3f139 at 1:45:05.96, server packet 24948; R-7d2c5a52 at 0:50:04.20, server packet 11725

#### T93. server message: `The writing seems to have been scracthed...`

- **Verdict:** clear, case
- **Jagex:** `The writing seems to have been scracthed...` (type 0)
- **Upstream:** `the writing seems to have been scracthed...` (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java:110`)
- **Proof:** 6 times in 5 recordings; R-4d4d1fd7 at 1:23:00.94, server packet 18609; R-5738e2ef at 1:07:46.00, server packet 15599; R-b705d63a at 0:58:51.02, server packet 13442

#### T94. server message: `Your cooking ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your cooking ability has returned to normal` (type 0)
- **Upstream:** `Your cooking ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:238`)
- **Proof:** 6 times in 5 recordings; R-aa863aba at 0:40:05.98, server packet 9451; R-1987c58a at 0:11:28.06, server packet 2719; R-8903512c at 0:14:46.84, server packet 3539
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T95. server message: `Your firemaking ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your firemaking ability has returned to normal` (type 0)
- **Upstream:** `Your firemaking ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:242`)
- **Proof:** 6 times in 5 recordings; R-aa863aba at 0:23:03.92, server packet 5478; R-1987c58a at 0:09:17.56, server packet 2206; R-8903512c at 0:11:36.76, server packet 2777
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T96. server message: `Your fletching ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your fletching ability has returned to normal` (type 0)
- **Upstream:** `Your fletching ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:240`)
- **Proof:** 6 times in 5 recordings; R-aa863aba at 0:20:55.52, server packet 4979; R-1987c58a at 0:08:12.44, server packet 1952; R-8903512c at 0:11:36.70, server packet 2774
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T97. server message: `Your thieving ability has returned to normal`

- **Verdict:** clear, punctuation
- **Jagex:** `Your thieving ability has returned to normal` (type 0)
- **Upstream:** `Your thieving ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:248`)
- **Proof:** 6 times in 3 recordings; R-123a3138 at 0:41:12.20, server packet 10108; R-b7cf7f7d at 1:29:32.64, server packet 25409; R-5738e2ef at 2:47:35.74, server packet 39218
- **Note:** upstream adds a full stop; one call site for every skill (skill short name lowercased)

#### T98. server message: `Your woodcutting ability has returned to normal`

- **Verdict:** clear, wording
- **Jagex:** `Your woodcutting ability has returned to normal` (type 0)
- **Upstream:** `Your woodcut ability has returned to normal.` (`S/event/rsc/impl/StatRestorationEvent.java:107`, `S/event/rsc/impl/StatRestorationEvent.java:108`, `S/constants/Skills.java:266`, `S/constants/Skills.java:239`)
- **Proof:** 6 times in 5 recordings; R-aa863aba at 0:23:03.88, server packet 5476; R-1987c58a at 0:10:22.90, server packet 2466; R-8903512c at 0:12:40.02, server packet 3046
- **Note:** getSkillName returns the short name 'Woodcut', giving 'woodcut' (Jagex 'woodcutting'); also adds a full stop; shared call site

#### T99. server message: `you take a bucket`

- **Verdict:** clear, punctuation
- **Jagex:** `you take a bucket` (type 3)
- **Upstream:** `you take a bucket.` (`conf/languages/AuthenticMessages_en_UK.properties:14`, `P/authentic/quests/members/MerlinsCrystal.java:104`)
- **Proof:** 6 times in 3 recordings; R-1ef4fe83 at 0:39:30.28, server packet 8599; R-6a57ee58 at 0:01:30.06, server packet 542; R-7080e0c8 at 0:00:06.86, server packet 44
- **Note:** Also the type: upstream's entry is 0 (GAME), Jagex sends 3 (QUEST).

#### T100. NPC chat: `I'll run ahead`

- **Verdict:** clear, spacing
- **Jagex:** `I'll run ahead`
- **Upstream:** ` I'll run ahead` (`P/authentic/quests/members/FightArena.java:616`)
- **Proof:** 6 times in 6 recordings; R-837a1842 at 0:56:15.16, server packet 13112; R-d3254570 at 0:07:01.36, server packet 1511; R-989f5bd3 at 1:16:02.44, server packet 16772
- **Note:** Upstream adds a leading space.

#### T101. NPC chat: `well  really you shouldn't be on the pitch`

- **Verdict:** clear, spacing
- **Jagex:** `well  really you shouldn't be on the pitch`
- **Upstream:** `well really you shouldn't be on the pitch` (`P/authentic/minigames/gnomeball/GnomeNpcs.java:153`)
- **Proof:** 6 times in 4 recordings; R-7a79521f at 0:00:35.26, server packet 345; R-e8e57fb5 at 0:49:27.52, server packet 10630; R-fba89ccb at 0:02:23.30, server packet 735
- **Note:** Jagex has two spaces after 'well'.

#### T102. message box: `@yel@The power of nature%Glarial and Baxtorian were masters of nature. Trees would grow, mountains form and rivers flood all to there command. Baxtorian in particular had perfected rune lore. It was said that he could use the stones to control water, earth and air.`

- **Verdict:** clear, wording
- **Jagex:** `@yel@The power of nature%Glarial and Baxtorian were masters of nature. Trees would grow, mountains form and rivers flood all to there command. Baxtorian in particular had perfected rune lore. It was said that he could use the stones to control water, earth and air.`
- **Upstream:** `@yel@The Power of Nature@whi@%Glarial and Baxtorian were masters of nature. Trees would grow,%mountains form and rivers flood all to their command. Ba...` (`P/authentic/quests/members/Waterfall_Quest.java:883-886`, `P/authentic/quests/members/Waterfall_Quest.java:917-925`)
- **Proof:** 5 times in 5 recordings; R-ac9b8efe at 0:32:27.40, server packet 7953; R-d8c16111 at 0:06:00.70, server packet 1489; R-41649b63 at 0:06:14.12, server packet 1542
- **Note:** Upstream 'their command' and 'control the water' vs Jagex 'there command' and 'control water'. Also case 'Power of Nature' vs 'power of nature', upstream '@whi@' after the title, and 3 '%' line breaks where Jagex has spaces.

#### T103. message box: `@yel@The sonnet of Baxtorian% %The love between Baxtorian and Glarial was said to have lasted over a century. They lived a peaceful life learning and teaching the laws of nature.% %When Baxtorian's kingdom was invaded by the dark forces he left on a five year campaign. He returned to find his people slaughtered and his wife taken by the enemy.% %After years of searching for his love he finally gave up, he returned to the home he made for himself and Glarial under the baxtorian waterfall. Once he entered he never returned.% %Only glarial had the power to also enter the waterfall. Since Baxtorian entered no one but her can follow him in, it's as if the powers of nature still work to protect him.`

- **Verdict:** clear, case
- **Jagex:** `@yel@The sonnet of Baxtorian% %The love between Baxtorian and Glarial was said to have lasted over a century. They lived a peaceful life learning and teaching the laws of nature.% %When Baxtorian's kingdom was invaded by the dark forces he left on a five year campaign. He returned to find his people slaughtered and his wife taken by the enemy.% %After years of searching for his love he finally gave up, he returned to the home he made for himself and Glarial under the baxtorian waterfall. Once he entered he never returned.% %Only glarial had the power to also enter the waterfall. Since Baxtorian entered no one but her can follow him in, it's as if the powers of nature still work to protect him.`
- **Upstream:** `@yel@The Sonnet of Baxtorian@whi@% %The love between Baxtorian and Glarial was said to have lasted%over a century. They lived a peaceful life learning...` (`P/authentic/quests/members/Waterfall_Quest.java:883-886`, `P/authentic/quests/members/Waterfall_Quest.java:901-915`)
- **Proof:** 5 times in 5 recordings; R-ac9b8efe at 0:32:19.26, server packet 7923; R-d8c16111 at 0:05:42.44, server packet 1427; R-41649b63 at 0:06:09.12, server packet 1522
- **Note:** Upstream 'The Sonnet of Baxtorian@whi@' and 'Only Glarial' vs Jagex 'The sonnet of Baxtorian' and 'Only glarial'. Upstream adds '@whi@', '% % Only' and 7 '%' line breaks (incl. 'teaching %the', 'the % baxtorian') where Jagex has plain spaces.

#### T104. server message: `You don't need to grow another Yommi tree.`

- **Verdict:** clear, wording
- **Jagex:** `You don't need to grow another Yommi tree.` (type 0)
- **Upstream:** `the tree when it starts growing.` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:921`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:923`)
- **Proof:** 5 times in 1 recording; R-ea37d020 at 0:39:11.56, server packet 8970
- **Note:** second line of the same sacred-water hint sent instead of Jagex's 'already made the Totem Pole' pair

#### T105. server message: `You eat the Edible seaweed`

- **Verdict:** clear, case
- **Jagex:** `You eat the Edible seaweed` (type 3)
- **Upstream:** `You eat the edible seaweed` (`P/authentic/itemactions/Eating.java:206`, `conf/defs/ItemDefs.json id 1245`)
- **Proof:** 5 times in 4 recordings; R-acc093e9 at 0:45:28.68, server packet 10315; R-eb83a55f at 2:11:46.80, server packet 29512; R-ac3de207 at 0:08:29.58, server packet 2393
- **Note:** The generic branch lower-cases the whole name; Jagex keeps "Edible" capitalised.

#### T106. server message: `You grind the chocolate to dust`

- **Verdict:** clear, wording
- **Jagex:** `You grind the chocolate to dust` (type 3)
- **Upstream:** `You grind the Chocolate Bar to dust` (`P/authentic/skills/herblaw/Herblaw.java:790`, `P/authentic/skills/herblaw/Herblaw.java:836`)
- **Proof:** 5 times in 3 recordings; R-a5ddab69 at 0:25:10.66, server packet 5685; R-c62b73d2 at 0:00:04.86, server packet 116; R-504afc05 at 1:13:49.58, server packet 16476
- **Note:** upstream inserts the item name 'Chocolate Bar'; Jagex says 'chocolate'

#### T107. server message: `You have already made the Totem Pole.`

- **Verdict:** clear, wording
- **Jagex:** `You have already made the Totem Pole.` (type 0)
- **Upstream:** `You'll need some sacred water to feed` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:921`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:922`)
- **Proof:** 5 times in 1 recording; R-ea37d020 at 0:39:10.30, server packet 8965
- **Note:** after the totem pole (stage >=10 or done) upstream fails the stage!=8 check and sends the sacred-water hint (note trailing space) instead

#### T108. server message: `Your Black key has gone!`

- **Verdict:** clear, case
- **Jagex:** `Your Black key has gone!` (type 0)
- **Upstream:** `Your black key has gone!` (`P/authentic/defaults/DoorAction.java:1067`, `P/authentic/defaults/DoorAction.java:1097`, `conf/defs/ItemDefs.json:9090`)
- **Proof:** 5 times in 3 recordings; R-b1a71d24 at 3:23:41.96, server packet 47000; R-373c62c6 at 0:24:12.06, server packet 6022; R-c1306d32 at 0:42:04.56, server packet 10158
- **Note:** upstream lowercases the item name; Jagex 'Black key'; same call site as 'Your Orange key has gone!', 'Your Yellow key has gone!'

#### T109. server message: `you can't pick up this cannon...`

- **Verdict:** clear, wording
- **Jagex:** `you can't pick up this cannon...` (type 0)
- **Upstream:** `you can't pick that up, the owners still around` (`P/authentic/misc/Cannon.java:220`, `P/authentic/misc/Cannon.java:222`)
- **Proof:** 5 times in 2 recordings; R-4a2187df at 0:00:03.82, server packet 91; R-4f484bf6 at 0:14:00.26, server packet 4266
- **Note:** refusal for another player's cannon part; Jagex '...' form mirrors upstream's fire refusal at :224 ('...it doesn't belong to you')

#### T110. server message: `you close the coffin`

- **Verdict:** clear, wording
- **Jagex:** `you close the coffin` (type 0)
- **Upstream:** `you take the amulet and close the coffin` (`P/authentic/quests/members/Waterfall_Quest.java:437`)
- **Proof:** 5 times in 4 recordings; R-e984056f at 1:13:00.64, server packet 18877; R-41649b63 at 0:27:08.10, server packet 6447; R-bf4fdb54 at 1:48:25.18, server packet 27378
- **Note:** Glarial's tomb; Jagex closes the coffin in its own line, upstream folds it into the amulet line.

#### T111. server message: `you go through the door and you find yourself somewhere else`

- **Verdict:** clear, wording
- **Jagex:** `you go through the door and you find yourself somewhere else` (type 3)
- **Upstream:** `you go through the door and find yourself somewhere else` (`P/authentic/quests/members/LostCity.java:455`)
- **Proof:** 5 times in 5 recordings; R-2422793c at 0:52:24.68, server packet 11686; R-1e1401c1 at 0:21:23.80, server packet 5021; R-e984056f at 1:32:22.30, server packet 23957
- **Note:** upstream lacks 'you' before 'find' (and sends GAME, Jagex QUEST)

#### T112. server message: `you need some soda ash to make glass`

- **Verdict:** clear, case
- **Jagex:** `you need some soda ash to make glass` (type 3)
- **Upstream:** `You need some soda ash to make glass` (`P/authentic/skills/crafting/Crafting.java:195`)
- **Proof:** 5 times in 5 recordings; R-b5db910c at 0:06:05.10, server packet 1992; R-161b67c8 at 0:00:06.28, server packet 111; R-7a2c2e79 at 0:00:03.80, server packet 93

#### T113. NPC chat: `sob..sob`

- **Verdict:** clear, spacing
- **Jagex:** `sob..sob`
- **Upstream:** ` sob..sob` (`P/authentic/quests/members/FightArena.java:452`)
- **Proof:** 5 times in 5 recordings; R-837a1842 at 0:07:19.88, server packet 1707; R-9709b59f at 0:47:23.48, server packet 9533; R-673bab58 at 0:24:24.66, server packet 8163
- **Note:** Upstream adds a leading space.

#### T114. message box: `@red@Order% %30 karamja battleships to be constructed in karamja% %Timber needed - 2000 tons% %Troops to be carried - 300`

- **Verdict:** clear, spacing
- **Jagex:** `@red@Order% %30 karamja battleships to be constructed in karamja% %Timber needed - 2000 tons% %Troops to be carried - 300`
- **Upstream:** `@red@Order % %30 karamja battleships to be constructed in karamja % %Timber needed - 2000 tons % %Troops to be carried - 300` (`P/authentic/itemactions/InvAction.java:62-63`, `P/authentic/itemactions/InvAction.java:337-348`)
- **Proof:** 4 times in 4 recordings; R-daf60646 at 0:00:27.48, server packet 158; R-1fa192fa at 0:31:52.82, server packet 7381; R-ff7b5ec7 at 0:10:34.08, server packet 2602
- **Note:** Upstream puts a space before each '% %' ('Order % %', 'karamja % %', 'tons % %') where Jagex has 'Order% %', 'karamja% %', 'tons% %'. Words identical.

#### T115. menu option: `You're a little full of yourself aren't you`

- **Verdict:** clear, punctuation
- **Jagex:** `You're a little full of yourself aren't you`
- **Upstream:** `You're a little full of yourself aren't you?` (`P/authentic/quests/members/MerlinsCrystal.java:617`, `P/authentic/quests/members/MerlinsCrystal.java:625`)
- **Proof:** 4 times in 3 recordings; R-1b18fad6 at 0:02:05.36, server packet 431; R-aab3f139 at 0:07:49.48, server packet 1744; R-6d8f292d at 0:48:08.02, server packet 10673
- **Note:** Sir Lancelot; upstream's option and the line the player then says both add '?'.

#### T116. server message: `The dead man's chest- completed`

- **Verdict:** clear, spacing
- **Jagex:** `The dead man's chest- completed` (type 0)
- **Upstream:** `The dead man's chest - completed` (`P/authentic/itemactions/InvAction.java:245`)
- **Proof:** 4 times in 3 recordings; R-1987c58a at 0:09:54.38, server packet 2357; R-7e268f68 at 0:50:50.08, server packet 11316; R-7b49c7d5 at 0:38:42.22, server packet 9675
- **Note:** Jagex has no space before the hyphen for this bar

#### T117. server message: `Thromac gives you a cage`

- **Verdict:** clear, wording
- **Jagex:** `Thromac gives you a cage` (type 0)
- **Upstream:** `Thormac gives you a cage` (`P/authentic/quests/members/ScorpionCatcher.java:393`)
- **Proof:** 4 times in 4 recordings; R-0494d0d8 at 0:21:16.86, server packet 6074; R-7d4d34c9 at 0:00:28.48, server packet 126; R-2b4026ab at 0:00:36.60, server packet 348
- **Note:** Jagex typo 'Thromac'; upstream spells 'Thormac' (and mes() QUEST vs Jagex GAME)

#### T118. server message: `You are too tired to climb the netting`

- **Verdict:** clear, wording
- **Jagex:** `You are too tired to climb the netting` (type 3)
- **Upstream:** `you are too tired to train` (`P/authentic/skills/agility/BarbarianAgilityCourse.java:64`, `P/authentic/skills/agility/BarbarianAgilityCourse.java:67`)
- **Proof:** 4 times in 2 recordings; R-99dbd882 at 0:19:35.84, server packet 4902; R-cf02d7b5 at 0:36:43.14, server packet 10150 (session 2)
- **Note:** net 677 fatigue refusal is the generic course line (GAME; default fatigue config); Jagex has an obstacle-specific QUEST line

#### T119. server message: `You need a Holy symbol mould to make a holy symbol!`

- **Verdict:** clear, wording
- **Jagex:** `You need a Holy symbol mould to make a holy symbol!` (type 3)
- **Upstream:** `You need a Holy symbol mould to make a Holy Symbol of Saradomin!` (`P/authentic/skills/crafting/Crafting.java:867`, `P/authentic/skills/crafting/Crafting.java:879`, `P/authentic/skills/crafting/Crafting.java:886`)
- **Proof:** 4 times in 2 recordings; R-54274692 at 0:19:11.18, server packet 4455; R-27f902a5 at 1:47:47.88, server packet 25885
- **Note:** Upstream names the product by the menu option chosen; Jagex says 'a holy symbol'. Also the type: Jagex QUEST, upstream GAME.

#### T120. server message: `the grill is to secure`

- **Verdict:** clear, wording
- **Jagex:** `the grill is to secure` (type 0)
- **Upstream:** `the grill is too secure` (`P/authentic/quests/members/PlagueCity.java:920`)
- **Proof:** 4 times in 2 recordings; R-20741796 at 0:25:21.20, server packet 5531; R-504afc05 at 0:03:28.44, server packet 956
- **Note:** Jagex typo 'to'; upstream corrected to 'too'

#### T121. NPC chat: `Don't you know it`

- **Verdict:** clear, spacing
- **Jagex:** `Don't you know it`
- **Upstream:** ` Don't you know it` (`P/authentic/quests/members/FishingContest.java:394`, `P/authentic/quests/members/FishingContest.java:399`)
- **Proof:** 4 times in 3 recordings; R-a2dea1fc at 0:07:06.68, server packet 1638; R-cfd5412d at 0:01:21.68, server packet 398; R-3742cd16 at 0:42:10.48, server packet 10668
- **Note:** Upstream adds a leading space in both branches.

#### T122. NPC chat: `I'm not so sure`

- **Verdict:** clear, punctuation
- **Jagex:** `I'm not so sure`
- **Upstream:** `I'm not so sure.` (`P/authentic/quests/free/ShieldOfArrav.java:439`)
- **Proof:** 4 times in 4 recordings; R-28f33a17 at 1:13:41.02, server packet 15264; R-97fd1560 at 0:12:08.98, server packet 2503; R-7bbfbbf5 at 0:03:49.38, server packet 794
- **Note:** Katrine; upstream adds a full stop.

#### T123. NPC chat: `That's awful! That's not Tenti pineapple, `

- **Verdict:** clear, spacing
- **Jagex:** `That's awful! That's not Tenti pineapple, `
- **Upstream:** `That's awful! That's not Tenti pineapple,` (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:124`)
- **Proof:** 4 times in 1 recording; R-ded04e82 at 2:45:32.92, server packet 39221
- **Note:** Jagex ends with a space; one recording.

#### T124. NPC chat: `fair enough, take care traveller`

- **Verdict:** clear, spacing
- **Jagex:** `fair enough, take care traveller`
- **Upstream:** ` fair enough, take care traveller` (`P/authentic/quests/members/DwarfCannon.java:373`)
- **Proof:** 4 times in 4 recordings; R-6783c365 at 0:36:50.90, server packet 8309; R-e982b756 at 0:17:30.62, server packet 4142; R-772db10b at 0:31:10.16, server packet 7079
- **Note:** Upstream adds a leading space.

#### T125. player dialogue: `What is this place`

- **Verdict:** clear, punctuation
- **Jagex:** `What is this place`
- **Upstream:** `What is this place?` (`P/authentic/npcs/Bankers.java:49`, `P/authentic/npcs/Bankers.java:55`, `P/authentic/npcs/Bankers.java:60`, `P/authentic/npcs/Bankers.java:65`, `S/plugins/Functions.java:361`)
- **Proof:** 4 times in 4 recordings; R-828a0c47 at 0:51:50.00, server packet 11648 (session 1); R-f9ebeda2 at 0:00:32.82, server packet 334; R-d8ef3b0d at 0:35:42.10, server packet 8553
- **Note:** Gnome banker; as above.

#### T126. player dialogue: `Where is the second piece of map`

- **Verdict:** clear, punctuation
- **Jagex:** `Where is the second piece of map`
- **Upstream:** `Where is the second piece of map?` (`P/authentic/quests/free/DragonSlayer.java:212`, `P/authentic/quests/free/DragonSlayer.java:238`, `S/plugins/Functions.java:361`)
- **Proof:** 4 times in 3 recordings; R-b1a71d24 at 2:35:42.30, server packet 34983; R-373c62c6 at 0:09:36.04, server packet 2255; R-c1306d32 at 0:25:01.76, server packet 5833
- **Note:** As above: Jagex says the option without its '?'.

#### T127. player dialogue: `Where is the third piece of map`

- **Verdict:** clear, punctuation
- **Jagex:** `Where is the third piece of map`
- **Upstream:** `Where is the third piece of map?` (`P/authentic/quests/free/DragonSlayer.java:213`, `P/authentic/quests/free/DragonSlayer.java:239`, `S/plugins/Functions.java:361`)
- **Proof:** 4 times in 3 recordings; R-b1a71d24 at 2:35:48.54, server packet 35006; R-373c62c6 at 0:10:01.12, server packet 2340; R-c1306d32 at 0:25:08.70, server packet 5858
- **Note:** As above.

#### T128. message box: `@red@Dwarf cannon warrenty% %If your cannon is stolen or lost, after or during being set up, the dwarf engineer will happily replace the parts% % However cannon parts that were given away or dropped will not be replaced for free% %It is only possible to operate one cannon at a time% % % % % %by order of the dwarwven black guard`

- **Verdict:** clear, spacing
- **Jagex:** `@red@Dwarf cannon warrenty% %If your cannon is stolen or lost, after or during being set up, the dwarf engineer will happily replace the parts% % However cannon parts that were given away or dropped will not be replaced for free% %It is only possible to operate one cannon at a time% % % % % %by order of the dwarwven black guard`
- **Upstream:** `...l happily replace the parts% %However cannon parts that were given away or dropped will not be replaced for free% %It is only possible to operate one ...` (`P/authentic/itemactions/InvAction.java:53-54`, `P/authentic/itemactions/InvAction.java:292-297`)
- **Proof:** 3 times in 3 recordings; R-6783c365 at 0:59:54.08, server packet 13573; R-ef8087e2 at 1:27:53.38, server packet 35040; R-44096efe at 0:00:50.08, server packet 193
- **Note:** Only difference: Jagex '% % However' vs upstream '% %However'.

#### T129. message box: `@yel@The missing relics% %Many artifacts of elven history were lost after the second age. The greatest loss to our collections of elf history were the hidden treasures of Baxtorian.% %Some believe these treasures are still unclaimed, but it is more commonly believed that dwarf miners recovered the treasure at the beginning of the third age.% %Another great loss was Glarial's pebble, a key which allowed her ancestors to visit her tomb. The stone was stolen by a gnome family over a century ago.% %It is believed that the gnomes ancestor Gorlie still has the stone hidden in the caves under the gnome tree village.`

- **Verdict:** clear, wording
- **Jagex:** `@yel@The missing relics% %Many artifacts of elven history were lost after the second age. The greatest loss to our collections of elf history were the hidden treasures of Baxtorian.% %Some believe these treasures are still unclaimed, but it is more commonly believed that dwarf miners recovered the treasure at the beginning of the third age.% %Another great loss was Glarial's pebble, a key which allowed her ancestors to visit her tomb. The stone was stolen by a gnome family over a century ago.% %It is believed that the gnomes ancestor Gorlie still has the stone hidden in the caves under the gnome tree village.`
- **Upstream:** `@yel@The Missing Relics@whi@% %Many artifacts of elven history were lost after the second age. % The greatest loss to our collection of elf history we...` (`P/authentic/quests/members/Waterfall_Quest.java:883-886`, `P/authentic/quests/members/Waterfall_Quest.java:887-900`)
- **Proof:** 3 times in 3 recordings; R-ac9b8efe at 0:31:46.68, server packet 7813; R-bf4fdb54 at 1:24:05.82, server packet 21364; R-f122eab6 at 0:19:11.92, server packet 4600
- **Note:** Upstream 'collection' / 'Glorie' / 'stonehidden in the caves of' vs Jagex 'collections' / 'Gorlie' / 'stone hidden in the caves under'; Jagex 'pebble, a key'. Also case 'Missing Relics' vs 'missing relics', '@whi@', 'age. % The', 'age. % %', '% % It' and 5 '%' breaks.

#### T130. message box: `Constructing the cannon% %To construct the cannon, firstly set down Dwarf cannon base on the ground.% %Next add the Dwarf cannon stand to the Dwarf cannon base.% %Then add the the Dwarf cannon barrels (this can be tiring work).% %Last of all add the Dwarf cannon furnace which powers the cannon.% %You should now have a fully set up dwarf multi cannon ready to splat some nasty creatures.% % % %@red@WARNING: You should be well rested before attempting to @red@lift the heavy cannon`

- **Verdict:** clear, wording
- **Jagex:** `Constructing the cannon% %To construct the cannon, firstly set down Dwarf cannon base on the ground.% %Next add the Dwarf cannon stand to the Dwarf cannon base.% %Then add the the Dwarf cannon barrels (this can be tiring work).% %Last of all add the Dwarf cannon furnace which powers the cannon.% %You should now have a fully set up dwarf multi cannon ready to splat some nasty creatures.% % % %@red@WARNING: You should be well rested before attempting to @red@lift the heavy cannon`
- **Upstream:** `...e Dwarf cannon base.% %Then add the Dwarf cannon barrels (this can be tiring work).% %Last of all add the Dwarf cannon furnace which powers the cannon...` (`P/authentic/itemactions/InvAction.java:53-54`, `P/authentic/itemactions/InvAction.java:254-272`)
- **Proof:** 3 times in 3 recordings; R-6783c365 at 0:59:32.98, server packet 13498; R-ef8087e2 at 1:27:02.92, server packet 34868; R-44096efe at 0:00:11.56, server packet 62
- **Note:** Jagex 'Then add the the Dwarf cannon barrels' (doubled 'the') vs upstream 'Then add the Dwarf cannon barrels'; Jagex 'ready to splat' vs upstream 'ready to go splat'.

#### T131. message box: `Firing the cannon% %The cannon will only fire when monsters are available to target.% %If you are carrying enough ammo the multi cannon will fire up to 20 rounds before stopping.% %The cannon will automatically target non friendly creatures.% %@red@ Warning - firing the cannon is exhausting work and can @red@leave adventurers too fatigued to carry the cannon, so @red@rest well before using`

- **Verdict:** clear, spacing
- **Jagex:** `Firing the cannon% %The cannon will only fire when monsters are available to target.% %If you are carrying enough ammo the multi cannon will fire up to 20 rounds before stopping.% %The cannon will automatically target non friendly creatures.% %@red@ Warning - firing the cannon is exhausting work and can @red@leave adventurers too fatigued to carry the cannon, so @red@rest well before using`
- **Upstream:** `...n friendly creatures.% %@red@Warning - firing the cannon is exhausting work and can @red@leave adventurers too fatigued to carry the cannon, so @red@r...` (`P/authentic/itemactions/InvAction.java:53-54`, `P/authentic/itemactions/InvAction.java:284-289`)
- **Proof:** 3 times in 3 recordings; R-6783c365 at 0:59:46.40, server packet 13546; R-ef8087e2 at 1:27:21.20, server packet 34932; R-44096efe at 0:00:36.78, server packet 148
- **Note:** Only difference: Jagex '@red@ Warning' (space after the colour code) vs upstream '@red@Warning'.

#### T132. message box: `Making ammo% %The ammo for the cannon is made from steel bars.% %Firstly you must heat up a steel bar in a furnace% %Then pour the molten steel into a cannon ammo mould% %You should now have a ready to fire multi cannon ball`

- **Verdict:** clear, spacing
- **Jagex:** `Making ammo% %The ammo for the cannon is made from steel bars.% %Firstly you must heat up a steel bar in a furnace% %Then pour the molten steel into a cannon ammo mould% %You should now have a ready to fire multi cannon ball`
- **Upstream:** `... a ready to fire multi cannon ball% %` (`P/authentic/itemactions/InvAction.java:53-54`, `P/authentic/itemactions/InvAction.java:276-281`)
- **Proof:** 3 times in 3 recordings; R-6783c365 at 0:59:40.02, server packet 13523; R-ef8087e2 at 1:27:13.62, server packet 34905; R-44096efe at 0:00:26.06, server packet 111
- **Note:** Words identical; upstream appends a trailing '% %' after 'multi cannon ball' that Jagex's box lacks.

#### T133. message box: `Rashiliyia's rage went unchecked.%  % She killed without mercy for revenge of her sons life. % % Like a spectre through the night she entered houses and one by one quietly strangled life from the occupants. % % It is said that only a handful survived, protected by necklace wards to keep the Witch Queen at bay.`

- **Verdict:** clear, spacing
- **Jagex:** `Rashiliyia's rage went unchecked.%  % She killed without mercy for revenge of her sons life. % % Like a spectre through the night she entered houses and one by one quietly strangled life from the occupants. % % It is said that only a handful survived, protected by necklace wards to keep the Witch Queen at bay.`
- **Upstream:** `Rashiliyia's rage went unchecked.% %She killed without mercy for revenge of her sons life.% %Like a spectre through the night she entered houses and o...` (`P/authentic/quests/members/shilovillage/ShiloVillageUtils.java:378-391`)
- **Proof:** 3 times in 3 recordings; R-709ced7a at 0:32:56.04, server packet 7558; R-8a007df5 at 0:41:22.28, server packet 10560; R-72bf1669 at 1:24:21.64, server packet 22007
- **Note:** Same words; Jagex 'unchecked.%  % She', 'life. % % Like', 'occupants. % % It' vs upstream 'unchecked.% %She', 'life.% %Like', 'occupants.% %It'.

#### T134. menu option: `I have an item that I need help with.`

- **Verdict:** clear, wording
- **Jagex:** `I have an item that I need help with.`
- **Upstream:** `I have some items that I need help with.` (`P/authentic/quests/members/Jungle_Potion.java:443-447`)
- **Proof:** 3 times in 2 recordings; R-8a007df5 at 0:54:19.48, server packet 13681; R-fc43f093 at 1:02:59.64, server packet 15459
- **Note:** Jagex sent this in the same menu packet as "I have just buried Zadimus's corpse." = upstream's Shilo stage 4/5 menu, whose first option is "I have some items that I need help with.". The stage 3 menu (:450) matches Jagex.

#### T135. server message: `The anchovies are now nicely cooked`

- **Verdict:** clear, wording
- **Jagex:** `The anchovies are now nicely cooked` (type 3)
- **Upstream:** `The anchovies is now nicely cooked` (`P/authentic/skills/cooking/ObjectCooking.java:297 P/authentic/skills/cooking/ObjectCooking.java:198`)
- **Proof:** 3 times in 3 recordings; R-0821333e at 0:05:21.86, server packet 1114; R-84ccbb6e at 0:01:01.00, server packet 435; R-57f7c49c at 0:21:27.60, server packet 5634
- **Note:** generic 'The <name> is now nicely cooked' gives 'is' not 'are'; also sent as GAME, Jagex QUEST

#### T136. server message: `This gate takes a key,`

- **Verdict:** clear, wording
- **Jagex:** `This gate takes a key,` (type 0)
- **Upstream:** `You need a key to unlock this door,` (`P/authentic/quests/members/touristtrap/TouristTrap.java:3307`, `P/authentic/quests/members/touristtrap/TouristTrap.java:3312`)
- **Proof:** 3 times in 3 recordings; R-73c712cd at 6:29:52.32, server packet 87587; R-9c8c4007 at 2:02:21.78, server packet 28589; R-ded04e82 at 3:43:43.70, server packet 53357
- **Note:** locked sturdy iron gate 200 without the wrought iron key; upstream says 'door' (then 'And you don't seem to have one that fits.')

#### T137. server message: `This rock contains unknown ores...`

- **Verdict:** clear, wording
- **Jagex:** `This rock contains unknown ores...` (type 3)
- **Upstream:** `This rock contains Rocks` (`P/authentic/skills/mining/Mining.java:180`, `conf/defs/extras/ObjectMining.xml:233`, `conf/defs/ItemDefs.json:22683`)
- **Proof:** 3 times in 2 recordings; R-73c712cd at 6:15:26.94, server packet 83971; R-ded04e82 at 3:27:57.06, server packet 49475
- **Note:** prospecting the Tourist Trap jail rock (1030) names its ore item 'Rocks'; Jagex says 'unknown ores...'

#### T138. server message: `Thrander gives you an Iron plate mail top`

- **Verdict:** clear, wording
- **Jagex:** `Thrander gives you an Iron plate mail top` (type 0)
- **Upstream:** `Thrander gives you a iron plate mail top` (`P/authentic/npcs/varrock/Thrander.java:44`, `P/authentic/npcs/varrock/Thrander.java:48`, `P/authentic/npcs/varrock/Thrander.java:64`, `P/authentic/npcs/varrock/Thrander.java:118`, `conf/defs/ItemDefs.json:7181`)
- **Proof:** 3 times in 2 recordings; R-e8989fb5 at 0:26:33.14, server packet 7666; R-20af4498 at 0:00:25.10, server packet 120
- **Note:** upstream 'a iron' (lowercase, wrong article); Jagex 'an Iron'; same call site as 'Thrander gives you an Iron plate mail body'

#### T139. server message: `Wow that was an amazing!!`

- **Verdict:** clear, wording
- **Jagex:** `Wow that was an amazing!!` (type 3)
- **Upstream:** `Wow that was an amazing!! You feel really invigorated` (`P/authentic/itemactions/Drinkables.java:737`)
- **Proof:** 3 times in 2 recordings; R-123a3138 at 0:56:27.54, server packet 13972; R-b7cf7f7d at 1:28:26.64, server packet 25113
- **Note:** upstream joins Jagex's two QUEST lines into one GAME message

#### T140. server message: `You add the cheese to the pizza`

- **Verdict:** clear, wording
- **Jagex:** `You add the cheese to the pizza` (type 3)
- **Upstream:** `You add cheese to the pizza` (`P/authentic/skills/cooking/InvCooking.java:267 P/authentic/skills/cooking/InvCooking.java:191`)
- **Proof:** 3 times in 2 recordings; R-69e19f55 at 0:11:51.08, server packet 2995; R-57f7c49c at 0:04:46.14, server packet 1544
- **Note:** upstream lacks 'the'; one-message combine is sent as GAME, Jagex QUEST

#### T141. server message: `You add the tomato to the pizza`

- **Verdict:** clear, wording
- **Jagex:** `You add the tomato to the pizza` (type 3)
- **Upstream:** `You add tomato to the pizza` (`P/authentic/skills/cooking/InvCooking.java:265 P/authentic/skills/cooking/InvCooking.java:191`)
- **Proof:** 3 times in 2 recordings; R-69e19f55 at 0:09:16.74, server packet 2369; R-57f7c49c at 0:04:42.92, server packet 1526
- **Note:** upstream lacks 'the'; one-message combine is sent as GAME, Jagex QUEST

#### T142. server message: `You cook the Ugthanki meat in the fire...`

- **Verdict:** clear, wording
- **Jagex:** `You cook the Ugthanki meat in the fire...` (type 3)
- **Upstream:** `You cook the ugthanki meat on the fire` (`P/authentic/skills/cooking/ObjectCooking.java:285 P/authentic/skills/cooking/ObjectCooking.java:156`)
- **Proof:** 3 times in 2 recordings; R-c39f5b22 at 1:42:21.56, server packet 24561 (session 1); R-ded04e82 at 7:05:06.66, server packet 102985
- **Note:** generic cookingOnMessage: lowercase 'ugthanki', 'on' not 'in', no '...' (not general meat); GAME vs QUEST

#### T143. server message: `You cook the Ugthanki meat perfectly.`

- **Verdict:** clear, wording
- **Jagex:** `You cook the Ugthanki meat perfectly.` (type 0)
- **Upstream:** `The cooked ugthanki meat is now nicely cooked` (`P/authentic/skills/cooking/ObjectCooking.java:297 P/authentic/skills/cooking/ObjectCooking.java:198 P/authentic/skills/cooking/ObjectCooking.java:207`)
- **Proof:** 3 times in 2 recordings; R-c39f5b22 at 1:42:21.60, server packet 24563 (session 1); R-ded04e82 at 7:05:06.70, server packet 102987
- **Note:** generic cooked message; on a burn roll upstream says 'You accidentally burn the cooked ugthanki meat' (burnedId = cookedId 1103)

#### T144. server message: `You cook the stew on the range...`

- **Verdict:** clear, wording
- **Jagex:** `You cook the stew on the range...` (type 3)
- **Upstream:** `You cook the stew on the stove` (`P/authentic/skills/cooking/ObjectCooking.java:156`, `P/authentic/skills/cooking/ObjectCooking.java:277-292`, `conf/defs/ItemDefs.json id 345`)
- **Proof:** 3 times in 2 recordings; R-69e19f55 at 0:29:42.38, server packet 6933; R-afece1d1 at 0:19:29.00, server packet 4612
- **Note:** Upstream says "on the stove" with no "..." for any range; Jagex says "on the range..." for stew. Upstream is GAME, Jagex QUEST.

#### T145. server message: `You eat the cooked Ugthanki meat`

- **Verdict:** clear, case
- **Jagex:** `You eat the cooked Ugthanki meat` (type 3)
- **Upstream:** `You eat the cooked ugthanki meat` (`P/authentic/itemactions/Eating.java:206`, `conf/defs/ItemDefs.json id 1103`)
- **Proof:** 3 times in 2 recordings; R-c39f5b22 at 1:53:21.16, server packet 27235 (session 1); R-ded04e82 at 7:08:42.66, server packet 103924
- **Note:** The generic branch lower-cases the whole name; Jagex keeps "Ugthanki" capitalised.

#### T146. server message: `You feel really invigorated`

- **Verdict:** clear, wording
- **Jagex:** `You feel really invigorated` (type 3)
- **Upstream:** `Wow that was an amazing!! You feel really invigorated` (`P/authentic/itemactions/Drinkables.java:737`)
- **Proof:** 3 times in 2 recordings; R-123a3138 at 0:56:29.36, server packet 13979; R-b7cf7f7d at 1:28:28.48, server packet 25120
- **Note:** upstream joins Jagex's two QUEST lines into one GAME message

#### T147. server message: `You give Thrander an Iron plate mail body`

- **Verdict:** clear, wording
- **Jagex:** `You give Thrander an Iron plate mail body` (type 0)
- **Upstream:** `You give Thrander a iron plate mail body` (`P/authentic/npcs/varrock/Thrander.java:43`, `P/authentic/npcs/varrock/Thrander.java:48`, `P/authentic/npcs/varrock/Thrander.java:60`, `conf/defs/ItemDefs.json:189`)
- **Proof:** 3 times in 2 recordings; R-e8989fb5 at 0:26:30.38, server packet 7652; R-20af4498 at 0:00:21.30, server packet 106
- **Note:** upstream 'a iron' (lowercase, wrong article); Jagex 'an Iron'; upstream capitalises only steel

#### T148. server message: `You hammer the metal and make some throwing knives.`

- **Verdict:** clear, wording
- **Jagex:** `You hammer the metal and make some throwing knives.` (type 3)
- **Upstream:** `You hammer the metal and make a bronze throwing knife` (`P/authentic/skills/smithing/Smithing.java:330`, `P/authentic/skills/smithing/Smithing.java:331`, `conf/defs/extras/ItemSmithingDef.xml:12`, `conf/defs/ItemDefs.json:24753`)
- **Proof:** 3 times in 2 recordings; R-6b682257 at 0:42:05.44, server packet 12430; R-ef8087e2 at 1:18:21.90, server packet 31118
- **Note:** throwing knives are unstackable upstream, so singular 'a <metal> throwing knife' (metal varies); Jagex 'some throwing knives.' with no metal and a full stop

#### T149. server message: `You need a  mining level of 50 to clear the rockslide`

- **Verdict:** clear, spacing
- **Jagex:** `You need a  mining level of 50 to clear the rockslide` (type 3)
- **Upstream:** `You need a mining level of 50 to clear the rockslide` (`P/authentic/skills/mining/Mining.java:66`)
- **Proof:** 3 times in 2 recordings; R-34c71b76 at 2:03:54.22, server packet 28953; R-48893558 at 0:57:07.34, server packet 12766
- **Note:** Jagex has two spaces after 'a'.

#### T150. server message: `and you don't seem to have one that fits!`

- **Verdict:** clear, case
- **Jagex:** `and you don't seem to have one that fits!` (type 0)
- **Upstream:** `And you don't seem to have one that fits.` (`P/authentic/quests/members/touristtrap/TouristTrap.java:3244`, `P/authentic/quests/members/touristtrap/TouristTrap.java:3314`)
- **Proof:** 3 times in 3 recordings; R-73c712cd at 6:29:53.58, server packet 87592; R-9c8c4007 at 2:02:23.08, server packet 28597; R-ded04e82 at 3:43:44.96, server packet 53362
- **Note:** Case and end punctuation both differ.

#### T151. server message: `speedy keith is not interested in talking`

- **Verdict:** clear, wording
- **Jagex:** `speedy keith is not interested in talking` (type 3)
- **Upstream:** `The Speedy Keith does not appear interested in talking` (`P/authentic/defaults/Default.java:78-82`, `conf/defs/NpcDefs.json id 238`)
- **Proof:** 3 times in 2 recordings; R-4072fca1 at 0:23:57.56, server packet 5549; R-fac2ea38 at 0:00:08.26, server packet 108
- **Note:** Speedy Keith has no plugin, so the Default generic line is used. Jagex: "speedy keith is not interested in talking" (lower case, no "The").

#### T152. player dialogue: `I'll give it a miss`

- **Verdict:** clear, wording
- **Jagex:** `I'll give it a miss`
- **Upstream:** `I'll give it a miss I think` (`P/authentic/npcs/yanille/BartenderDragonInn.java:21-26`, `S/plugins/Functions.java:358-361`)
- **Proof:** 3 times in 3 recordings; R-ac3de207 at 0:31:33.64, server packet 7638; R-a881b0bb at 0:49:55.16, server packet 10605; R-9fa4eb58 at 0:00:13.56, server packet 166
- **Note:** Menu option is "I'll give it a miss I think" in both; upstream multi(player, n, ...) makes the player say the option verbatim, while Jagex's player line is the shorter "I'll give it a miss".

#### T153. server message: `..a rusty sword`

- **Verdict:** clear, case
- **Jagex:** `..a rusty sword` (type 0)
- **Upstream:** `..a Rusty sword` (`P/authentic/minigames/fishingtrawler/TrawlerCatch.java:129`)
- **Proof:** 2 times in 1 recording; R-acc093e9 at 0:58:52.98, server packet 13366
- **Note:** '..a ' + item def name 'Rusty sword' keeps the capital R; sent via mes (QUEST), Jagex GAME

#### T154. server message: `But they heal some health`

- **Verdict:** clear, wording
- **Jagex:** `But they heal some health` (type 3)
- **Upstream:** `It heals some health` (`P/authentic/itemactions/Eating.java:166 P/authentic/itemactions/Eating.java:223`)
- **Proof:** 2 times in 2 recordings; R-56b9d34d at 2:19:29.28, server packet 31869; R-fd0d45db at 1:25:40.76, server packet 19960
- **Note:** toad crunchies use the generic heal line, not 'But they heal some health'

#### T155. server message: `Would you like to read the message on the wall again?.`

- **Verdict:** clear, wording
- **Jagex:** `Would you like to read the message on the wall again?.` (type 0)
- **Upstream:** `Would you like to read it.` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:89`)
- **Proof:** 2 times in 2 recordings; R-9cfe4c43 at 0:33:53.28, server packet 8342; R-850aa140 at 0:21:33.54, server packet 5344
- **Note:** unfinished-wall search always asks this; no 'read the message on the wall again' variant

#### T156. server message: `You are too tired to fish here`

- **Verdict:** clear, wording
- **Jagex:** `You are too tired to fish here` (type 3)
- **Upstream:** `You are too tired to catch this fish` (`P/authentic/skills/fishing/Fishing.java:470`)
- **Proof:** 2 times in 2 recordings; R-a6814ba4 at 0:22:44.44, server packet 5826; R-377db192 at 0:39:01.22, server packet 10218
- **Note:** single fatigue text for every spot; also config-gated (WANT_FATIGUE, STOP_SKILLING_FATIGUED>=1)

#### T157. server message: `You give Thrander some Iron plate mail legs`

- **Verdict:** clear, case
- **Jagex:** `You give Thrander some Iron plate mail legs` (type 0)
- **Upstream:** `You give Thrander some iron plate mail legs` (`P/authentic/npcs/varrock/Thrander.java:43`, `P/authentic/npcs/varrock/Thrander.java:48`, `P/authentic/npcs/varrock/Thrander.java:72`, `conf/defs/ItemDefs.json:212`)
- **Proof:** 2 times in 2 recordings; R-e8989fb5 at 0:26:56.28, server packet 7785; R-20af4498 at 0:02:00.90, server packet 478
- **Note:** upstream lowercase 'iron'; Jagex 'Iron'

#### T158. server message: `You need a mining of level 60 to enter`

- **Verdict:** clear, wording
- **Jagex:** `You need a mining of level 60 to enter` (type 0)
- **Upstream:** `You need a mining level of 60 to enter` (`P/authentic/defaults/Ladders.java:210 P/authentic/defaults/Ladders.java:217`)
- **Proof:** 2 times in 2 recordings; R-14b4fe94 at 0:29:31.86, server packet 7038; R-b6622ccd at 0:04:02.48, server packet 1037
- **Note:** word order: Jagex 'a mining of level 60', upstream 'a mining level of 60'

#### T159. server message: `You need an agility level of 67 to climb the rubble`

- **Verdict:** clear, wording
- **Jagex:** `You need an agility level of 67 to climb the rubble` (type 0)
- **Upstream:** `You need an agility level of 67 to attempt to climb up the rubble` (`P/authentic/skills/agility/AgilityShortcuts.java:360 P/authentic/skills/agility/AgilityShortcuts.java:361`)
- **Proof:** 2 times in 1 recording; R-91b4cab3 at 0:00:27.16, server packet 187
- **Note:** upstream 'to attempt to climb up the rubble' vs Jagex 'to climb the rubble'

#### T160. server message: `You need an oily fishing rod to bait these fish`

- **Verdict:** clear, wording
- **Jagex:** `You need an oily fishing rod to bait these fish` (type 3)
- **Upstream:** `You need a oily fishing rod to bait these fish` (`P/authentic/skills/fishing/Fishing.java:116 P/authentic/skills/fishing/Fishing.java:117`)
- **Proof:** 2 times in 1 recording; R-377db192 at 0:37:16.06, server packet 9701
- **Note:** 'You need a ' + lowercased net name: article is always 'a', Jagex 'an'

#### T161. server message: `You poison some crossbow bolts`

- **Verdict:** clear, wording
- **Jagex:** `You poison some crossbow bolts` (type 3)
- **Upstream:** `You poison some bolts!` (`P/authentic/itemactions/InvItemPoisoning.java:31-58`, `conf/defs/ItemDefs.json id 190`)
- **Proof:** 2 times in 1 recording; R-a1beaeca at 0:00:12.56, server packet 159
- **Note:** Stackable bolts collapse to "some bolts!"; Jagex says "some crossbow bolts" with no "!". Upstream is GAME, Jagex QUEST.

#### T162. server message: `you place the lime slices on the edge of the glass bo`

- **Verdict:** clear, wording
- **Jagex:** `you place the lime slices on the edge of the glass bo` (type 0)
- **Upstream:** `you place the lime slices on the edge of the glass` (`P/authentic/minigames/gnomebar/DrinkMixing.java:50`, `P/authentic/minigames/gnomebar/DrinkMixing.java:142-143`)
- **Proof:** 2 times in 1 recording; R-74375116 at 0:04:21.00, server packet 1023
- **Note:** Jagex adds " bo" when the lime finishes a wizard blizzard (plain text when it made an odd cocktail); upstream has one plain line. Upstream mes is QUEST, Jagex GAME.

#### T163. NPC chat: `well, ok then, i'll have to find someone else`

- **Verdict:** clear, spacing
- **Jagex:** `well, ok then, i'll have to find someone else`
- **Upstream:** ` well, ok then, i'll have to find someone else` (`P/authentic/quests/members/GertrudesCat.java:119`, `P/authentic/quests/members/GertrudesCat.java:123`)
- **Proof:** 2 times in 2 recordings; R-4f0ae0f8 at 0:04:29.24, server packet 1059; R-ac2be828 at 0:01:34.60, server packet 546
- **Note:** Upstream adds a leading space.

#### T164. player dialogue: `Not very busy in here today is it`

- **Verdict:** clear, punctuation
- **Jagex:** `Not very busy in here today is it`
- **Upstream:** `Not very busy in here today is it?` (`P/authentic/npcs/portsarim/Bartender.java:28`, `S/plugins/Functions.java:361`)
- **Proof:** 2 times in 2 recordings; R-d7fde405 at 0:08:57.56, server packet 2094; R-d82fa867 at 0:00:35.30, server packet 340
- **Note:** As above.

#### T165. player dialogue: `That's right`

- **Verdict:** clear, punctuation
- **Jagex:** `That's right`
- **Upstream:** `That's right.` (`P/authentic/quests/members/BioHazard.java:746`, `P/authentic/quests/members/BioHazard.java:759`, `P/authentic/quests/members/BioHazard.java:772`)
- **Proof:** 2 times in 1 recording; R-ca44b588 at 4:03:03.76, server packet 57632
- **Note:** Biohazard, after handing over a vial; the classifier took a custom plugin's 'That's right' for a match.

#### T166. player dialogue: `What is an ore exchange store?`

- **Verdict:** clear, wording
- **Jagex:** `What is an ore exchange store?`
- **Upstream:** `What is a ore exchange store?` (`P/authentic/npcs/Certer.java:320-338`)
- **Proof:** 2 times in 2 recordings; R-ba97a9ce at 0:50:46.88, server packet 12338; R-9e4630f7 at 0:06:12.70, server packet 1606
- **Note:** infMenu says "What is a " + type + " exchange store?" with type "ore", giving "a ore"; Jagex "an ore". (Menu says "stall", spoken line "store" in both.)

#### T167. message box: `@gre@*** Delicious Ugthanki Kebab *** % %            Ingredients : Cooked Ugthanki meat %  Flour%     Water %    Onion %     Tomato% %@yel@The Ugthanki meat should be nicely grilled.%@yel@ Next take the flour and water and make some Pitta Bread.%@yel@ You'll need a range to do this. % %@yel@ Take an onion and chop it into a bowl.%@yel@ Take a tomato and chop it into the onion mixture.%@yel@ Chop the meat into the Onion and Tomato mixture. %@yel@ Finally fill the pitta bread with the Ugthanki, Onion and % @yel@ Tomato mixture to make your delicious Ugthanki Kebab.`

- **Verdict:** clear, spacing
- **Jagex:** `@gre@*** Delicious Ugthanki Kebab *** % %            Ingredients : Cooked Ugthanki meat %  Flour%     Water %    Onion %     Tomato% %@yel@The Ugthanki meat should be nicely grilled.%@yel@ Next take the flour and water and make some Pitta Bread.%@yel@ You'll need a range to do this. % %@yel@ Take an onion and chop it into a bowl.%@yel@ Take a tomato and chop it into the onion mixture.%@yel@ Chop the meat into the Onion and Tomato mixture. %@yel@ Finally fill the pitta bread with the Ugthanki, Onion and % @yel@ Tomato mixture to make your delicious Ugthanki Kebab.`
- **Upstream:** `...elicious Ugthanki Kebab *** % %Ingredients : Cooked Ugthanki meat %Flour %Water %Onion %Tomato % %@yel@The Ugthanki meat should be nicely grilled. %@y...` (`P/authentic/itemactions/InvAction.java:44-45`, `P/authentic/itemactions/InvAction.java:184-196`)
- **Proof:** 1 times in 1 recording; R-07946d12 at 0:00:03.80, server packet 93
- **Note:** Same words; Jagex pads the ingredient list ('% %            Ingredients', 'meat %  Flour%     Water %    Onion %     Tomato% %') and puts the space after the colour code ('.%@yel@ Next', 'and % @yel@ Tomato'), where upstream has '. %@yel@Next', 'and %@yel@Tomato'.

#### T168. server message: `@red@You feel invisible hands choking you...`

- **Verdict:** clear, wording
- **Jagex:** `@red@You feel invisible hands choking you...` (type 0)
- **Upstream:** `@red@You feel invisible hands starting to choke you...` (`P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:207`, `P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:88`)
- **Proof:** 1 times in 1 recording; R-72bf1669 at 3:19:40.28, server packet 50806
- **Note:** Spell on Nazastarool without Beads of the dead calls choke(); 'starting to choke you' vs Jagex 'choking you'; mes() QUEST vs GAME

#### T169. server message: `Although it is about the right size, `

- **Verdict:** clear, spacing
- **Jagex:** `Although it is about the right size, ` (type 0)
- **Upstream:** `Although it isabout the right size,` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:680`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:683`)
- **Proof:** 1 times in 1 recording; R-fc43f093 at 1:26:29.66, server packet 21051
- **Note:** Bone shard on Hillside Entrance: missing space in 'isabout' and no trailing space after the comma

#### T170. server message: `Black Heather is not interested in talking`

- **Verdict:** clear, wording
- **Jagex:** `Black Heather is not interested in talking` (type 3)
- **Upstream:** `The Black Heather does not appear interested in talking` (`P/authentic/defaults/Default.java:78-82`, `conf/defs/NpcDefs.json id 237`)
- **Proof:** 1 times in 1 recording; R-e32afc94 at 0:00:11.96, server packet 120
- **Note:** Black Heather has no plugin, so the Default generic line is used. Jagex: "Black Heather is not interested in talking".

#### T171. server message: `But They heal some health`

- **Verdict:** clear, wording
- **Jagex:** `But They heal some health` (type 3)
- **Upstream:** `It heals some health` (`P/authentic/itemactions/Eating.java:163`, `P/authentic/itemactions/Eating.java:166`, `P/authentic/itemactions/Eating.java:223`)
- **Proof:** 1 times in 1 recording; R-56b9d34d at 1:33:42.68, server packet 21556
- **Note:** Worm crunchies: 'You eat the worm crunchies', 'they're a bit chewy', then the generic heal line; Jagex 'But They heal some health'

#### T172. server message: `Donny the lad is not interested in talking`

- **Verdict:** clear, wording
- **Jagex:** `Donny the lad is not interested in talking` (type 3)
- **Upstream:** `The Donny the lad does not appear interested in talking` (`P/authentic/defaults/Default.java:78-82`, `conf/defs/NpcDefs.json id 236`)
- **Proof:** 1 times in 1 recording; R-4072fca1 at 0:19:04.68, server packet 4393
- **Note:** Donny the lad has no plugin, so the Default generic line is used. Jagex: "Donny the lad is not interested in talking".

#### T173. server message: `Ok, now choose your second skill.`

- **Verdict:** clear, wording
- **Jagex:** `Ok, now choose your second skill.` (type 0)
- **Upstream:** `Ok, now choose your second skil.` (`P/authentic/quests/members/touristtrap/TouristTrap.java:352`)
- **Proof:** 1 times in 1 recording; R-36f7cd79 at 1:50:53.28, server packet 24157
- **Note:** upstream typo 'skil' (missing l); upstream also sends QUEST (Functions.mes) where Jagex sends GAME

#### T174. server message: `Perhaps I should try talking to him first`

- **Verdict:** clear, wording
- **Jagex:** `Perhaps I should try talking to him first` (type 0)
- **Upstream:** `Perhaps I should speak to him first` (`P/authentic/quests/members/digsite/DigsiteStudents.java:386`, `P/authentic/quests/members/digsite/DigsiteStudents.java:395`, `P/authentic/quests/members/digsite/DigsiteStudents.java:400`)
- **Proof:** 1 times in 1 recording; R-9eb04f52 at 0:29:21.90, server packet 6810
- **Note:** Orange rock sample on green student (725) before his help was requested; 'speak to' vs Jagex 'try talking to'; mes() QUEST vs Jagex GAME

#### T175. server message: `The barrel is empty`

- **Verdict:** clear, case
- **Jagex:** `The barrel is empty` (type 3)
- **Upstream:** `the barrel is empty` (`P/authentic/quests/members/PlagueCity.java:925`, `P/authentic/quests/members/PlagueCity.java:932`)
- **Proof:** 1 times in 1 recording; R-504afc05 at 1:45:44.24, server packet 23734

#### T176. server message: `The feather points south`

- **Verdict:** clear, case
- **Jagex:** `The feather points south` (type 3)
- **Upstream:** `the feather points south` (`P/authentic/quests/members/TheHolyGrail.java:361`)
- **Proof:** 1 times in 1 recording; R-aab3f139 at 1:42:12.84, server packet 24273

#### T177. server message: `This is not your Yommi tree.`

- **Verdict:** clear, case
- **Jagex:** `This is not your Yommi tree.` (type 0)
- **Upstream:** `This is not your Yommi Tree.` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:833`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:854`)
- **Proof:** 1 times in 1 recording; R-a84c510a at 0:26:27.80, server packet 6559

#### T178. server message: `Thrander gives you an Iron plate mail body`

- **Verdict:** clear, wording
- **Jagex:** `Thrander gives you an Iron plate mail body` (type 0)
- **Upstream:** `Thrander gives you a iron plate mail body` (`P/authentic/npcs/varrock/Thrander.java:44`, `P/authentic/npcs/varrock/Thrander.java:48`, `P/authentic/npcs/varrock/Thrander.java:64`, `P/authentic/npcs/varrock/Thrander.java:97`, `conf/defs/ItemDefs.json:189`)
- **Proof:** 1 times in 1 recording; R-20af4498 at 0:01:13.72, server packet 304
- **Note:** upstream 'a iron' (lowercase, wrong article); Jagex 'an Iron'; same call site as 'Thrander gives you an Iron plate mail top'

#### T179. server message: `Thrander gives you an adamantite plate mail top`

- **Verdict:** clear, wording
- **Jagex:** `Thrander gives you an adamantite plate mail top` (type 0)
- **Upstream:** `Thrander gives you a adamantite plate mail top` (`P/authentic/npcs/varrock/Thrander.java:44`, `P/authentic/npcs/varrock/Thrander.java:64`, `conf/defs/ItemDefs.json id 311`)
- **Proof:** 1 times in 1 recording; R-70d72170 at 0:13:19.68, server packet 2755
- **Note:** The article is fixed at "a"; Jagex says "an adamantite".

#### T180. server message: `You are too tired to mine the rock`

- **Verdict:** clear, wording
- **Jagex:** `You are too tired to mine the rock` (type 3)
- **Upstream:** `You are too tired to mine this rock` (`P/authentic/skills/mining/Mining.java:202`, `P/authentic/skills/mining/Mining.java:206`)
- **Proof:** 1 times in 1 recording; R-bad5e80d at 0:10:36.96, server packet 2569 (session 1)
- **Note:** Clay rock 114 at full fatigue (STOP_SKILLING_FATIGUED): 'this rock' vs Jagex 'the rock'

#### T181. server message: `You cannot tie Keli up until you have all equipment and disabled the guard!`

- **Verdict:** clear, punctuation
- **Jagex:** `You cannot tie Keli up until you have all equipment and disabled the guard!` (type 0)
- **Upstream:** `You cannot tie Keli up until you have all equipment and disabled the guard` (`P/authentic/quests/free/PrinceAliRescue.java:972`)
- **Proof:** 1 times in 1 recording; R-ff7b5ec7 at 2:01:15.70, server packet 29491

#### T182. server message: `You drink the grog`

- **Verdict:** clear, case
- **Jagex:** `You drink the grog` (type 3)
- **Upstream:** `You drink the Grog` (`P/authentic/itemactions/Drinkables.java:689`)
- **Proof:** 1 times in 1 recording; R-6d8f292d at 1:54:34.08, server packet 26380

#### T183. server message: `You eat the chocolate crunchies`

- **Verdict:** clear, wording
- **Jagex:** `You eat the chocolate crunchies` (type 3)
- **Upstream:** `You eat the choc crunchies` (`P/authentic/itemactions/Eating.java:159-162`, `conf/defs/ItemDefs.json id 954`)
- **Proof:** 1 times in 1 recording; R-56b9d34d at 1:36:30.94, server packet 22279
- **Note:** The message takes the item name "Choc crunchies"; Jagex says "chocolate crunchies".

#### T184. server message: `You give Thrander an Iron plate mail top`

- **Verdict:** clear, wording
- **Jagex:** `You give Thrander an Iron plate mail top` (type 0)
- **Upstream:** `You give Thrander a iron plate mail top` (`P/authentic/npcs/varrock/Thrander.java:43`, `P/authentic/npcs/varrock/Thrander.java:48`, `P/authentic/npcs/varrock/Thrander.java:60`, `conf/defs/ItemDefs.json:7181`)
- **Proof:** 1 times in 1 recording; R-20af4498 at 0:01:09.94, server packet 290
- **Note:** upstream 'a iron' (lowercase, wrong article); Jagex 'an Iron'; same call site as 'You give Thrander an Iron plate mail body'

#### T185. server message: `You give Thrander an adamantite plate mail body`

- **Verdict:** clear, wording
- **Jagex:** `You give Thrander an adamantite plate mail body` (type 0)
- **Upstream:** `You give Thrander a adamantite plate mail body` (`P/authentic/npcs/varrock/Thrander.java:43-60`, `conf/defs/ItemDefs.json id 120`)
- **Proof:** 1 times in 1 recording; R-70d72170 at 0:13:15.92, server packet 2741
- **Note:** The article is fixed at "a"; Jagex says "an adamantite".

#### T186. server message: `You mix some milk, flour and egg together into a cake mixture`

- **Verdict:** clear, punctuation
- **Jagex:** `You mix some milk, flour and egg together into a cake mixture` (type 3)
- **Upstream:** `You mix some milk, flour, and egg together into a cake mixture` (`P/authentic/skills/cooking/InvCooking.java:41`)
- **Proof:** 1 times in 1 recording; R-69e19f55 at 0:19:59.48, server packet 4825
- **Note:** upstream has an extra comma after 'flour'

#### T187. server message: `You need a Unholy symbol mould to make an unholy symbol!`

- **Verdict:** clear, wording
- **Jagex:** `You need a Unholy symbol mould to make an unholy symbol!` (type 3)
- **Upstream:** `You need a Unholy Symbol mould to make a Unholy symbol of Zamorak!` (`P/authentic/skills/crafting/Crafting.java:871`, `P/authentic/skills/crafting/Crafting.java:879`, `P/authentic/skills/crafting/Crafting.java:886`, `conf/defs/ItemDefs.json:23603`)
- **Proof:** 1 times in 1 recording; R-0de681f7 at 0:00:10.72, server packet 117
- **Note:** As the holy symbol: upstream names the product by the menu option and the mould by its item name 'Unholy Symbol mould'; Jagex 'Unholy symbol mould' and 'an unholy symbol'.

#### T188. server message: `You need a cooking level of 35 to make pizza`

- **Verdict:** clear, wording
- **Jagex:** `You need a cooking level of 35 to make pizza` (type 3)
- **Upstream:** `You need level 35 cooking to do this` (`P/authentic/skills/cooking/InvCooking.java:166-167`, `P/authentic/skills/cooking/InvCooking.java:264-265`)
- **Proof:** 1 times in 1 recording; R-4072fca1 at 0:33:47.94, server packet 7659
- **Note:** Upstream uses one generic level line for all combines; Jagex: "You need a cooking level of 35 to make pizza".

#### T189. server message: `You poison an adamantite spear.`

- **Verdict:** clear, wording
- **Jagex:** `You poison an adamantite spear.` (type 3)
- **Upstream:** `You poison a adamantite spear.` (`P/authentic/itemactions/InvItemPoisoning.java:31-58`, `conf/defs/ItemDefs.json id 1091`)
- **Proof:** 1 times in 1 recording; R-9c442d25 at 0:00:05.04, server packet 132
- **Note:** The article is fixed at "a" for non-stackables; Jagex says "an adamantite spear.". Upstream is GAME, Jagex QUEST.

#### T190. server message: `You poison an iron spear.`

- **Verdict:** clear, wording
- **Jagex:** `You poison an iron spear.` (type 3)
- **Upstream:** `You poison a iron spear.` (`P/authentic/itemactions/InvItemPoisoning.java:31-58`, `conf/defs/ItemDefs.json id 1088`)
- **Proof:** 1 times in 1 recording; R-405e5015 at 0:00:04.62, server packet 132
- **Note:** The article is fixed at "a" for non-stackables; Jagex says "an iron spear.". Upstream is GAME, Jagex QUEST.

#### T191. server message: `You poison the rune throwing knife`

- **Verdict:** clear, wording
- **Jagex:** `You poison the rune throwing knife` (type 3)
- **Upstream:** `You poison a rune throwing knife.` (`P/authentic/itemactions/InvItemPoisoning.java:31-58`, `conf/defs/ItemDefs.json id 1080`)
- **Proof:** 1 times in 1 recording; R-e79af064 at 0:07:09.68, server packet 2363
- **Note:** The non-stackable form is "a <name>."; Jagex says "You poison the rune throwing knife" (no period). Upstream is GAME, Jagex QUEST.

#### T192. server message: `it quickly eat's it up and licks its paws`

- **Verdict:** clear, wording
- **Jagex:** `it quickly eat's it up and licks its paws` (type 0)
- **Upstream:** `it quickly eat's them up and licks its paws` (`P/authentic/minigames/kittencare/KittenToCat.java:161`, `P/authentic/minigames/kittencare/KittenToCat.java:162`)
- **Proof:** 1 times in 1 recording; R-fca462f7 at 0:04:39.28, server packet 1267
- **Note:** Fish fed to a grown cat: 'them' vs Jagex 'it'; mes() QUEST vs Jagex GAME

#### T193. server message: `it was feeling lonely`

- **Verdict:** clear, wording
- **Jagex:** `it was feeling lonely` (type 0)
- **Upstream:** `your kitten was feeling lonely` (`P/authentic/minigames/kittencare/KittenIndicator.java:16`, `P/authentic/minigames/kittencare/KittenToCat.java:237`)
- **Proof:** 1 times in 1 recording; R-ff551f14 at 0:10:03.50, server packet 2485
- **Note:** Second line of the loneliness run-off: upstream 'your kitten was feeling lonely' vs Jagex 'it was feeling lonely'

#### T194. server message: `the kitten has ran off`

- **Verdict:** clear, wording
- **Jagex:** `the kitten has ran off` (type 0)
- **Upstream:** `your kitten has ran off` (`P/authentic/minigames/kittencare/KittenIndicator.java:15`, `P/authentic/minigames/kittencare/KittenToCat.java:237`)
- **Proof:** 1 times in 1 recording; R-ff551f14 at 0:10:03.46, server packet 2483
- **Note:** Kitten runs off from loneliness (timed CatGrowth event, action unrelated): 'your kitten' vs Jagex 'the kitten'

#### T195. server message: `you fill your pie with cooking apple`

- **Verdict:** clear, wording
- **Jagex:** `you fill your pie with cooking apple` (type 3)
- **Upstream:** `You fill your pie with apples` (`P/authentic/skills/cooking/InvCooking.java:256`, `P/authentic/skills/cooking/InvCooking.java:257`, `P/authentic/skills/cooking/InvCooking.java:191`)
- **Proof:** 1 times in 1 recording; R-2d1ba734 at 1:41:33.64, server packet 23676
- **Note:** Upstream 'You fill your pie with apples' (capital Y, plural) vs Jagex 'you fill your pie with cooking apple'

#### T196. server message: `you mix the cream into the drink`

- **Verdict:** clear, wording
- **Jagex:** `you mix the cream into the drink` (type 0)
- **Upstream:** `you pour the thick cream into the drink` (`P/authentic/minigames/gnomebar/DrinkMixing.java:135`, `P/authentic/minigames/gnomebar/DrinkMixing.java:136`, `P/authentic/minigames/gnomebar/DrinkMixing.java:50`)
- **Proof:** 1 times in 1 recording; R-085a0837 at 1:57:31.78, server packet 30270
- **Note:** Cream on full cocktail glass (854): CREAM_INTO_DRINK text, sent via Functions.mes (QUEST) where Jagex sent GAME

#### T197. server message: `you need some way to pull yourself across`

- **Verdict:** clear, spacing
- **Jagex:** `you need some way to pull yourself across` (type 0)
- **Upstream:** `you need someway to pull yourself across` (`P/authentic/quests/members/Waterfall_Quest.java:320`, `P/authentic/quests/members/Waterfall_Quest.java:323`)
- **Proof:** 1 times in 1 recording; R-f122eab6 at 1:46:11.72, server packet 25716
- **Note:** 'jump to next' on leafless tree 463: 'someway' vs Jagex 'some way'

#### T198. server message: `you need to have a crafting of level 4 or higher to make pie dishes`

- **Verdict:** clear, case
- **Jagex:** `you need to have a crafting of level 4 or higher to make pie dishes` (type 3)
- **Upstream:** `You need to have a crafting of level 4 or higher to make pie dishes` (`P/authentic/skills/crafting/Crafting.java:970`, `P/authentic/skills/crafting/Crafting.java:972`, `P/authentic/skills/crafting/Crafting.java:1000`)
- **Proof:** 1 times in 1 recording; R-ded04e15 at 0:06:47.38, server packet 1528
- **Note:** upstream capital 'You'; Jagex lowercase 'you'

#### T199. NPC chat: `but perhaps you need to make a thorough `

- **Verdict:** clear, spacing
- **Jagex:** `but perhaps you need to make a thorough `
- **Upstream:** `but perhaps you need to make a thorough` (`P/authentic/quests/members/Jungle_Potion.java:490`)
- **Proof:** 1 times in 1 recording; R-fc43f093 at 1:11:58.92, server packet 17646
- **Note:** Trufitus; Jagex ends with a space; seen once.

#### T200. NPC chat: `would you like to buy something`

- **Verdict:** clear, punctuation
- **Jagex:** `would you like to buy something`
- **Upstream:** `would you like to buy something?` (`P/authentic/npcs/gnomevillage/BolkoyGeneralStore.java:37`, `P/authentic/npcs/gnomevillage/BolkoyGeneralStore.java:45`)
- **Proof:** 1 times in 1 recording; R-19351951 at 0:25:33.54, server packet 5999
- **Note:** Both of Bolkoy's branches add '?'; seen once.

#### T201. player dialogue: `I am just being nosy`

- **Verdict:** clear, punctuation
- **Jagex:** `I am just being nosy`
- **Upstream:** `I am just being nosy.` (`P/authentic/quests/free/PrinceAliRescue.java:1058`, `S/plugins/Functions.java:361`)
- **Proof:** 1 times in 1 recording; R-17a4a8b4 at 0:18:24.42, server packet 3961
- **Note:** Osman; Jagex says the option without its full stop; seen once.

#### T202. server message: `Welcome to RuneScape!`

- **Verdict:** probable, case
- **Jagex:** `Welcome to RuneScape!` (type 3)
- **Upstream:** `Welcome to Runescape!` (`S/net/rsc/ActionSender.java:2070`, `S/ServerConfiguration.java:403`)
- **Proof:** 9,907 times in 9,803 recordings; R-a4f173a7 at 0:00:00.02, server packet 2; R-3e02ae97 at 0:00:00.04, server packet 2; R-866c2f26 at 0:00:00.02, server packet 2
- **Note:** Built from server_name; upstream's default and default.conf give 'Runescape', so a world must set server_name to 'RuneScape' to match.

#### T203. server message: `you can't get a clear shot through the cage`

- **Verdict:** probable, wording
- **Jagex:** `you can't get a clear shot through the cage` (type 0)
- **Upstream:** `I can't get a clear shot from here` (`S/net/rsc/handlers/SpellHandler.java:1343`, `S/net/rsc/handlers/SpellHandler.java:1381`, `S/event/rsc/impl/projectile/RangeEvent.java:101`, `S/event/rsc/impl/projectile/ProjectileFailureReason.java:15`)
- **Proof:** 7 times in 2 recordings; R-4d4d1fd7 at 3:09:52.14, server packet 43342; R-5738e2ef at 3:15:54.58, server packet 45852
- **Note:** no cage-specific text upstream; generic line-of-sight failure (QUEST for spells, GAME for ranged). Caveat: assumes upstream collision blocks the shot into the cage

#### T204. server message: `you can't plant a tree in here`

- **Verdict:** probable, wording
- **Jagex:** `you can't plant a tree in here` (type 0)
- **Upstream:** `you can't plant a tree here` (`P/authentic/quests/members/Waterfall_Quest.java:863`, `P/authentic/quests/members/Waterfall_Quest.java:864`)
- **Proof:** 7 times in 6 recordings; R-4d1ccfc6 at 0:35:12.50, server packet 7775; R-9287385e at 0:50:38.42, server packet 12356; R-edc0267f at 0:02:19.58, server packet 723
- **Note:** upstream's only refusal (scenery on the tile) says 'here'; Jagex 'in here' may be a separate indoor check (contexts at bankers/shops) where upstream would plant

#### T205. server message: `This guard doesn't appear interested in talking to you.`

- **Verdict:** probable, wording
- **Jagex:** `This guard doesn't appear interested in talking to you.` (type 0)
- **Upstream:** `Move along now..we've had enough of your sort!` (`P/authentic/quests/members/touristtrap/TouristTrap.java:2488`, `P/authentic/quests/members/touristtrap/TouristTrap.java:386`, `P/authentic/quests/members/touristtrap/TouristTrap.java:496`, `P/authentic/quests/members/touristtrap/TouristTrap.java:499`)
- **Proof:** 5 times in 3 recordings; R-73c712cd at 1:05:49.02, server packet 14514; R-36f7cd79 at 0:04:13.80, server packet 997; R-ded04e82 at 0:28:47.16, server packet 6773
- **Note:** Mercenary 668 always gets npc dialogue upstream (stage-dependent: this line, 'Yeah, what do you want?' or 'What're you looking at?'); never this GAME line. Branch uncertain

#### T206. server message: `The guards rough you up a little on the way to the cell.`

- **Verdict:** probable, wording
- **Jagex:** `The guards rough you up a little on the way to the cell.` (type 0)
- **Upstream:** `You are roughed up a bit by the guards as you're manhandlded to a cell.` (`P/authentic/quests/members/touristtrap/TouristTrap.java:523`, `P/authentic/quests/members/touristtrap/TouristTrap.java:3033`, `P/authentic/quests/members/touristtrap/TouristTrap.java:2681`, `P/authentic/quests/members/touristtrap/TouristTrap.java:2796`)
- **Proof:** 4 times in 2 recordings; R-4444a0a5 at 0:37:21.64, server packet 9203; R-ded04e82 at 1:28:32.86, server packet 20592
- **Note:** the contexts' jail paths (caught at gate/doors, attacking 670) all send this line; caveat: several handlers, Jagex sequence not fully known

#### T207. server message: `it reveals a ladder heading down`

- **Verdict:** probable, wording
- **Jagex:** `it reveals a ladder heading down` (type 0)
- **Upstream:** `It reveals a ladder, you climb down` (`P/authentic/misc/RandomObjects.java:108 P/authentic/misc/RandomObjects.java:110`)
- **Proof:** 3 times in 3 recordings; R-ed052ab5 at 0:09:14.50, server packet 2284; R-f2e93250 at 0:16:08.56, server packet 4059; R-c52fe809 at 0:15:27.90, server packet 3988
- **Note:** upstream text differs; only when Grand Tree is complete, otherwise 'but nothing happens' (113); Jagex quest-stage condition unknown

#### T208. server message: `the chemist is busy`

- **Verdict:** probable, wording
- **Jagex:** `the chemist is busy` (type 0)
- **Upstream:** `The chemist is busy at the moment` (`P/authentic/quests/members/BioHazard.java:658 P/authentic/quests/members/BioHazard.java:718`)
- **Proof:** 3 times in 1 recording; R-ca44b588 at 5:32:57.30, server packet 78586 (session 1)
- **Note:** else branch (Biohazard stage not 7 and not 6-with-items); caveat: player's quest stage unknown

#### T209. server message: `Other player has cancelled`

- **Verdict:** probable, wording
- **Jagex:** `Other player has cancelled` (type 0)
- **Upstream:** `Other player left duel screen` (`S/net/rsc/handlers/PlayerDuelHandler.java:317 S/net/rsc/handlers/PlayerTradeHandler.java:318`)
- **Proof:** 2 times in 2 recordings; R-3b3c5938 at 0:10:25.86, server packet 3149; R-ca44b588 at 2:55:39.66, server packet 41868
- **Note:** assumes a duel decline (context PLAYER_DUEL); a trade decline gives 'Other player has declined trade'

#### T210. server message: `You need a hammer to work metal on an anvil.`

- **Verdict:** probable, wording
- **Jagex:** `You need a hammer to work metal on an anvil.` (type 0)
- **Upstream:** `You need a hammer to work the metal with.` (`P/authentic/skills/smithing/Smithing.java:133 P/authentic/skills/smithing/Smithing.java:127`)
- **Proof:** 2 times in 2 recordings; R-44897d61 at 0:40:52.38, server packet 9104; R-a67c5400 at 0:35:24.42, server packet 7779
- **Note:** upstream hammer text differs (QUEST); caveat: below 50 smithing a gold bar gets 'You need at least level 50 smithing to work gold...' first

#### T211. server message: `when the corridor floods`

- **Verdict:** probable, wording
- **Jagex:** `when the corridor floods` (type 0)
- **Upstream:** `suddenly the corridor floods` (`P/authentic/quests/members/Waterfall_Quest.java:447 P/authentic/quests/members/Waterfall_Quest.java:452`)
- **Proof:** 2 times in 2 recordings; R-e984056f at 0:05:42.46, server packet 1452; R-bf4fdb54 at 2:05:55.84, server packet 31624
- **Note:** no-Glarial's-amulet branch; caveat: Jagex's surrounding lines are unseen

#### T212. server message: `@red@Try as you might you cannot go any further.`

- **Verdict:** probable, wording
- **Jagex:** `@red@Try as you might you cannot go any further.` (type 0)
- **Upstream:** `@red@You simply cannot concentrate enough to climb {down|up} the rocks.` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:81`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:89`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:92`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:96`)
- **Proof:** 1 times in 1 recording; R-8a007df5 at 1:48:43.98, server packet 26812
- **Note:** Rocks 719 without Beads of the dead give the 'cannot concentrate' line; Jagex's choke sequence presumably covers that case (the bead condition is inferred)

#### T213. server message: `That tasted very dodgy`

- **Verdict:** probable, wording
- **Jagex:** `That tasted very dodgy` (type 3)
- **Upstream:** `That tasted a bit dodgy. You feel a bit ill` (`P/authentic/itemactions/Drinkables.java:713`, `P/authentic/itemactions/Drinkables.java:715`)
- **Proof:** 1 times in 1 recording; R-5738e2ef at 2:46:30.28, server packet 38927
- **Note:** Poison chalice case 0 (-1 or -3 hits) sends one merged GAME line; Jagex sends 'very dodgy' + 'very ill' as two QUEST lines, probably its bigger-loss outcome

#### T214. server message: `The wizard has already seen the fingernails`

- **Verdict:** probable, wording
- **Jagex:** `The wizard has already seen the fingernails` (type 0)
- **Upstream:** `The wizard has no need for more evidence` (`P/authentic/quests/members/watchtower/WatchTowerDialogues.java:1134`, `P/authentic/quests/members/watchtower/WatchTowerDialogues.java:607`, `P/authentic/quests/members/watchtower/WatchTowerDialogues.java:631`)
- **Proof:** 1 times in 1 recording; R-a881b0bb at 0:11:42.02, server packet 2585
- **Note:** Outside stage 1 upstream always says 'no need for more evidence'; at stage 1 it replays the dialogue; Jagex's stage for 'already seen the fingernails' unknown

#### T215. server message: `You feel very ill`

- **Verdict:** probable, wording
- **Jagex:** `You feel very ill` (type 3)
- **Upstream:** `That tasted a bit dodgy. You feel a bit ill` (`P/authentic/itemactions/Drinkables.java:713`, `P/authentic/itemactions/Drinkables.java:715`)
- **Proof:** 1 times in 1 recording; R-5738e2ef at 2:46:32.10, server packet 38934
- **Note:** Second half of the same chalice outcome; upstream has no separate 'You feel very ill' line, only the merged 'a bit' GAME message

#### T216. server message: `Invalid name - please try again.`

- **Verdict:** can't tell, wording
- **Jagex:** `Invalid name - please try again.` (type 0)
- **Upstream:** `` (`S/net/rsc/handlers/FriendHandler.java:69`, `S/net/rsc/handlers/FriendHandler.java:131`, `S/net/rsc/handlers/ReportHandler.java:70`)
- **Proof:** 1 times in 1 recording; R-c7966e2b at 2:03:02.40, server packet 54547
- **Note:** Context (Man/Banker) is unrelated, so the triggering social/report packet is unknown; candidates: 'Unable to add friend - unknown player.', 'Invalid player name.'

#### T217. NPC chat: `Oh dear, oh dear`

- **Verdict:** can't tell, case
- **Jagex:** `Oh dear, oh dear`
- **Upstream:** `` (`oh dear`, `oh dear  (Brother Cedric`, `P/authentic/quests/members/MonksFriend.java:198)`)
- **Proof:** 1 times in 1 recording; R-97a16f88 at 0:04:34.34, server packet 1206
- **Note:** Seen once, Romeo speaking to another player; upstream's Romeo has no such line, and Brother Cedric's is the only near one.



## 4. Missing messages

Texts Jagex sends where upstream's handler for the same action sends nothing, often because the
handler lacks the branch (a failure, a state check) the text belongs to.

#### M1. server message: `The doors swing open`

- **Verdict:** clear, missing
- **Jagex:** `The doors swing open` (type 3)
- **Upstream:** (nothing) (`P/authentic/defaults/DoorAction.java:1158`, `P/authentic/defaults/DoorAction.java:1166`, `P/authentic/defaults/DoorAction.java:1465`)
- **Proof:** 231 times in 157 recordings; R-828a0c47 at 0:00:29.52, server packet 159; R-4fc2e808 at 0:57:39.22, server packet 11784; R-20741796 at 0:32:43.78, server packet 7175
- **Note:** Bank doors 64 open through the silent replaceGameObject(newID,...) helper (sound only); the notifying helper at 1474 ('The door swings open') is not used for 63/64

#### M2. server message: `The doors creak shut`

- **Verdict:** clear, missing
- **Jagex:** `The doors creak shut` (type 3)
- **Upstream:** (nothing) (`P/authentic/defaults/DoorAction.java:1154`, `P/authentic/defaults/DoorAction.java:1155`, `P/authentic/defaults/DoorAction.java:1465`)
- **Proof:** 219 times in 148 recordings; R-828a0c47 at 0:43:14.16, server packet 9676 (session 1); R-4fc2e808 at 0:57:34.22, server packet 11765; R-ac9b8efe at 0:48:09.14, server packet 11780
- **Note:** Bank doors 63 close through the silent helper (sound only); Jagex sends 'The doors creak shut' (QUEST)

#### M3. server message: `the doors close behind you`

- **Verdict:** clear, missing
- **Jagex:** `the doors close behind you` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:444`, `P/authentic/quests/members/Waterfall_Quest.java:445`, `P/authentic/quests/members/Waterfall_Quest.java:449`)
- **Proof:** 108 times in 92 recordings; R-ac9b8efe at 1:29:57.36, server packet 22114; R-e984056f at 0:12:31.16, server packet 2858; R-41649b63 at 0:36:27.02, server packet 8513
- **Note:** Doors 471 with Glarial's amulet: upstream 'the doors begin to open' / 'You go through the door' and stops; Jagex adds 'the doors close behind you'

#### M4. server message: `and walk outside`

- **Verdict:** clear, missing
- **Jagex:** `and walk outside` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:444`, `P/authentic/quests/members/Waterfall_Quest.java:445`, `P/authentic/quests/members/Waterfall_Quest.java:449`)
- **Proof:** 95 times in 85 recordings; R-ac9b8efe at 1:52:06.96, server packet 27916; R-78592604 at 0:18:15.62, server packet 5529; R-34a8baef at 0:29:11.24, server packet 9096
- **Note:** Leaving the dungeon through doors 471 Jagex sends 'you open the door' / 'You go through the door' / 'and walk outside'; upstream's single side-agnostic branch sends 'the doors begin to open' / 'You go through the door' (or floods)

#### M5. server message: `You slip and fail to hit the rock`

- **Verdict:** clear, missing
- **Jagex:** `You slip and fail to hit the rock` (type 3)
- **Upstream:** `You only succeed in scratching the rock` (`P/authentic/skills/mining/Mining.java:286`, `P/authentic/skills/mining/Mining.java:302`)
- **Proof:** 51 times in 28 recordings; R-73c712cd at 7:30:26.52, server packet 102177; R-ef8087e2 at 0:57:50.64, server packet 23744; R-a9b00343 at 2:00:52.92, server packet 28453
- **Note:** Upstream has no mining "slip" line; every failed swing says scratching. Jagex (51 vs 15003 scratching) sent it on a repeat swing after 1-2 scratches, ending the repeat; trigger unproven.

#### M6. server message: `You drink the strange green liquid`

- **Verdict:** clear, missing
- **Jagex:** `You drink the strange green liquid` (type 3)
- **Upstream:** (nothing) (`P/authentic/itemactions/Drinkables.java:93`, `P/authentic/itemactions/Drinkables.java:708`, `P/authentic/itemactions/Drinkables.java:715`)
- **Proof:** 48 times in 3 recordings; R-123a3138 at 0:40:08.62, server packet 9854; R-b7cf7f7d at 1:28:26.60, server packet 25111; R-5738e2ef at 2:46:18.32, server packet 38868
- **Note:** handlePoisonChalice sends only the effect line (Drinkables:452 is handleSpirits). Upstream also joins Jagex's two-line effects, e.g. 'That tasted a bit dodgy. You feel a bit ill'

#### M7. server message: `This jungle is far too thick, you'll need a special map to go further.`

- **Verdict:** clear, missing
- **Jagex:** `This jungle is far too thick, you'll need a special map to go further.` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/woodcutting/WoodcutJungle.java:60`, `P/authentic/skills/woodcutting/WoodcutJungle.java:65`, `P/authentic/skills/woodcutting/WoodcutJungle.java:70`)
- **Proof:** 44 times in 7 recordings; R-2e243c55 at 0:15:15.28, server packet 3741; R-a9d27923 at 0:00:19.78, server packet 311; R-e42860a8 at 0:20:37.78, server packet 4750
- **Note:** The no-map check (same text) is commented out; upstream goes on to the level/machette/axe checks and lets the player cut through

#### M8. server message: `@yel@kolodion: claws grab you from below`

- **Verdict:** clear, missing
- **Jagex:** `@yel@kolodion: claws grab you from below` (type 0)
- **Upstream:** `claws grab you from below` (`P/authentic/minigames/mage_arena/MageArena.java:364-382`)
- **Proof:** 40 times in 6 recordings; R-6caaa432 at 0:08:43.66, server packet 2052; R-79a85579 at 0:10:25.16, server packet 2642; R-3bbd5b41 at 0:16:58.26, server packet 4039
- **Note:** Jagex prefixes the claws line with "@yel@kolodion: " during the ogre form (other forms plain, 143x); upstream sends the plain line in every form.

#### M9. server message: `you walk over the wooden planks`

- **Verdict:** clear, missing
- **Jagex:** `you walk over the wooden planks` (type 0)
- **Upstream:** `you walk down the passage way / you step on a pressure trigger / it's a trap` (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java:44`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java:181`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java:188`)
- **Proof:** 34 times in 4 recordings; R-5738e2ef at 1:25:53.42, server packet 19969; R-2ecc620e at 0:25:22.52, server packet 6180; R-83587341 at 0:39:56.12, server packet 9550
- **Note:** Jagex: once planks are laid, 'walk here' on the passage just gives this line; upstream's plank object 827 lasts 5 ticks and passages 825/828/829/873 always spring the trap

#### M10. server message: `You find a specimen brush`

- **Verdict:** clear, missing
- **Jagex:** `You find a specimen brush` (type 0)
- **Upstream:** `(none: loot added silently after "You pick the workman's pocket")` (`P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`, `P/authentic/skills/thieving/Thieving.java:730`, `P/authentic/skills/thieving/Thieving.java:735`)
- **Proof:** 33 times in 7 recordings; R-f2edada3 at 0:18:36.24, server packet 4064; R-093d9c63 at 0:32:45.42, server packet 8157; R-628d8d05 at 0:27:38.92, server packet 5751
- **Note:** upstream pickpocket never announces the loot item; Jagex sends 'You find a specimen brush' (GAME) for the Workman's brush

#### M11. server message: `the kitten purrs`

- **Verdict:** clear, missing
- **Jagex:** `the kitten purrs` (type 0)
- **Upstream:** (nothing) (`P/authentic/minigames/kittencare/KittenToCat.java:158`, `P/authentic/minigames/kittencare/KittenToCat.java:159`)
- **Proof:** 32 times in 11 recordings; R-4f0ae0f8 at 0:55:03.24, server packet 12030; R-698610ed at 0:30:59.30, server packet 6845; R-145b9aff at 0:05:04.48, server packet 1393
- **Note:** After 'you give the kitten the X' / 'the kitten quickly eats it up then licks his paws' Jagex adds 'the kitten purrs'; upstream stops

#### M12. server message: `You steal a bucket`

- **Verdict:** clear, missing
- **Jagex:** `You steal a bucket` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:730-738`, `P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`)
- **Proof:** 31 times in 7 recordings; R-f2edada3 at 0:18:31.72, server packet 4046; R-093d9c63 at 0:26:41.98, server packet 6702; R-628d8d05 at 0:30:02.90, server packet 6331
- **Note:** Workman pickpocket loot: upstream adds it silently after 'You pick the workman's pocket'. The classifier took it for the stall-thieving line 'You steal a ' + name (P/authentic/skills/thieving/Thieving.java:128), which is another handler.

#### M13. server message: `You steal some rope`

- **Verdict:** clear, missing
- **Jagex:** `You steal some rope` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`, `P/authentic/skills/thieving/Thieving.java:734`)
- **Proof:** 30 times in 7 recordings; R-f2edada3 at 0:20:55.24, server packet 4701; R-093d9c63 at 0:27:58.44, server packet 6985; R-628d8d05 at 0:28:13.70, server packet 5898
- **Note:** Workman pickpocket: 'You pick the workman's pocket' then the loot (rope) is added silently; Jagex names the loot

#### M14. server message: `You steal a rock sample`

- **Verdict:** clear, missing
- **Jagex:** `You steal a rock sample` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:730-738`, `P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`)
- **Proof:** 28 times in 9 recordings; R-f2edada3 at 0:18:45.18, server packet 4112; R-093d9c63 at 0:26:55.42, server packet 6753; R-628d8d05 at 0:28:45.88, server packet 6045
- **Note:** Workman pickpocket loot: upstream adds it silently after 'You pick the workman's pocket'. The classifier took it for the stall-thieving line 'You steal a ' + name (P/authentic/skills/thieving/Thieving.java:128), which is another handler.

#### M15. server message: `You steal a pair of gloves`

- **Verdict:** clear, missing
- **Jagex:** `You steal a pair of gloves` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`, `P/authentic/skills/thieving/Thieving.java:737`)
- **Proof:** 27 times in 6 recordings; R-093d9c63 at 0:28:29.46, server packet 7112; R-628d8d05 at 0:30:11.92, server packet 6368; R-cc3d121c at 0:21:36.08, server packet 4504
- **Note:** Workman pickpocket: leather gloves added silently; 'You steal a {…}' (Thieving:128) is the stall path only

#### M16. server message: `You steal a spade`

- **Verdict:** clear, missing
- **Jagex:** `You steal a spade` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:730-738`, `P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`)
- **Proof:** 27 times in 9 recordings; R-f2edada3 at 0:19:40.98, server packet 4357; R-093d9c63 at 0:27:02.56, server packet 6779; R-628d8d05 at 0:28:20.80, server packet 5927
- **Note:** Workman pickpocket loot: upstream adds it silently after 'You pick the workman's pocket'. The classifier took it for the stall-thieving line 'You steal a ' + name (P/authentic/skills/thieving/Thieving.java:128), which is another handler.

#### M17. server message: `The trees spring back into place and hide the doors again`

- **Verdict:** clear, missing
- **Jagex:** `The trees spring back into place and hide the doors again` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:206`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:218`)
- **Proof:** 23 times in 4 recordings; R-da513179 at 0:18:30.90, server packet 4119; R-8a007df5 at 1:17:31.30, server packet 18976; R-72bf1669 at 2:10:13.80, server packet 32896
- **Note:** The revealed doorway reverts after 15 s via addloc with no message

#### M18. server message: `@yel@zamorak mage: hail zamarok`

- **Verdict:** clear, missing
- **Jagex:** `@yel@zamorak mage: hail zamarok` (type 0)
- **Upstream:** `@yel@zamorak mage: feel the wrath of zamarok` (`P/authentic/minigames/mage_arena/MageArena.java:247`, `P/authentic/minigames/mage_arena/MageArena.java:257`)
- **Proof:** 20 times in 2 recordings; R-e53633bf at 0:21:20.42, server packet 5616; R-a414a9ac at 0:10:37.40, server packet 3248
- **Note:** Upstream's battle mages only use the 'feel the wrath' chant; Jagex mages sometimes say 'hail <god>' instead (also 'hail Saradomin', 'hail guthix'), condition unknown

#### M19. server message: `You steal some money`

- **Verdict:** clear, missing
- **Jagex:** `You steal some money` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/thieving/Thieving.java:402`, `P/authentic/skills/thieving/Thieving.java:429`, `P/authentic/skills/thieving/Thieving.java:731`)
- **Proof:** 20 times in 6 recordings; R-093d9c63 at 0:32:47.98, server packet 8170; R-628d8d05 at 0:30:43.36, server packet 6509; R-cc3d121c at 1:03:10.60, server packet 13304
- **Note:** Workman pickpocket: 10 coins added silently

#### M20. server message: `You take the ball`

- **Verdict:** clear, missing
- **Jagex:** `You take the ball` (type 0)
- **Upstream:** `(none: default pickup sends no message)` (`P/authentic/quests/members/WitchesHouse.java:417-440`, `P/authentic/defaults/Default.java:212-215`, `S/model/entity/player/Player.java:3864-3884`)
- **Proof:** 19 times in 6 recordings; R-bbc281ba at 0:25:25.82, server packet 6044; R-b9376786 at 0:05:50.08, server packet 1520; R-1e1401c1 at 0:03:56.88, server packet 1002
- **Note:** Once the shapeshifter is dead, Jagex sends "You take the ball" on pickup. Upstream does not block the pickup, so Default takes the ball silently.

#### M21. server message: `Perhaps you should identify the herb first ?`

- **Verdict:** clear, missing
- **Jagex:** `Perhaps you should identify the herb first ?` (type 0)
- **Upstream:** (nothing) (`P/authentic/skills/herblaw/Herblaw.java:174`, `P/authentic/skills/herblaw/Herblaw.java:435`, `P/authentic/skills/herblaw/Herblaw.java:437`)
- **Proof:** 16 times in 12 recordings; R-60de50e3 at 4:47:29.10, server packet 65868; R-f92440c1 at 0:04:51.60, server packet 1604; R-e584fc23 at 0:07:33.00, server packet 2291
- **Note:** Unidentified herb on vial: getItemHerbDef(unidentified id) is null, so it returns silently

#### M22. server message: `A green thick mist rises from the ground and starts choking you.`

- **Verdict:** clear, missing
- **Jagex:** `A green thick mist rises from the ground and starts choking you.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java:12`, `S/model/Point.java:344`)
- **Proof:** 13 times in 3 recordings; R-fa04b419 at 0:21:51.56, server packet 4712; R-8a007df5 at 2:05:38.50, server packet 31045; R-fe9b7135 at 0:19:03.38, server packet 4911
- **Note:** Rashiliyia's mist attack inside Shilo Village is an unimplemented TODO; inShiloVillage() is unused

#### M23. server message: `You feel a wave of nausia coming over you...!`

- **Verdict:** clear, missing
- **Jagex:** `You feel a wave of nausia coming over you...!` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java:12`, `S/model/Point.java:344`)
- **Proof:** 13 times in 3 recordings; R-fa04b419 at 0:21:53.44, server packet 4722; R-8a007df5 at 2:05:40.38, server packet 31057; R-fe9b7135 at 0:19:05.28, server packet 4923
- **Note:** Same unimplemented Shilo mist sequence (3rd line)

#### M24. server message: `You feel your energy being drained away!`

- **Verdict:** clear, missing
- **Jagex:** `You feel your energy being drained away!` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java:12`, `S/model/Point.java:344`)
- **Proof:** 13 times in 3 recordings; R-fa04b419 at 0:21:52.20, server packet 4716; R-8a007df5 at 2:05:39.10, server packet 31049; R-fe9b7135 at 0:19:04.04, server packet 4916
- **Note:** Same unimplemented Shilo mist sequence (2nd line)

#### M25. server message: `the unicorn was killed by the bolder`

- **Verdict:** clear, missing
- **Jagex:** `the unicorn was killed by the bolder` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java:211`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java:212`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java:216`)
- **Proof:** 13 times in 5 recordings; R-20250e94 at 0:18:39.44, server packet 4486; R-5738e2ef at 3:18:55.52, server packet 46531; R-0dd6d2d0 at 0:06:49.40, server packet 1693
- **Note:** Upstream has a bare delay(3) where Jagex sends this line, before 'all that remains is a damaged horn' / 'nothing remains'

#### M26. server message: `the gnome was tackled`

- **Verdict:** clear, missing
- **Jagex:** `the gnome was tackled` (type 0)
- **Upstream:** (nothing) (`P/authentic/minigames/gnomeball/GnomeNpcs.java:257`, `P/authentic/minigames/gnomeball/GnomeNpcs.java:273`, `P/authentic/minigames/gnomeball/GnomeNpcs.java:280`)
- **Proof:** 12 times in 9 recordings; R-769eb257 at 0:02:24.68, server packet 1049; R-8b1d0a02 at 0:04:56.28, server packet 2130; R-df6b452c at 0:02:11.78, server packet 1027
- **Note:** The long pass always comes back ('the gnome throws you a long ball'); Jagex can have the receiver tackled, then the ref throws the ball up again

#### M27. server message: `There are no tall reeds left in this area.`

- **Verdict:** clear, missing
- **Jagex:** `There are no tall reeds left in this area.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1134`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:1135`)
- **Proof:** 9 times in 1 recording; R-a5ddab69 at 0:07:44.48, server packet 1878
- **Note:** Tall reeds never deplete upstream; machette always gives a reed

#### M28. server message: `You feel getting taking more than one holy grail might be greedy`

- **Verdict:** clear, missing
- **Jagex:** `You feel getting taking more than one holy grail might be greedy` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/TheHolyGrail.java:414`, `P/authentic/quests/members/TheHolyGrail.java:424`)
- **Proof:** 9 times in 3 recordings; R-878dc239 at 1:33:21.94, server packet 20775; R-8894ff28 at 2:01:46.78, server packet 26878; R-aab3f139 at 1:51:52.54, server packet 26530
- **Note:** Only the grail at 418,1924 is blocked; others (e.g. 514,1924) fall to the default pick-up with no check for one already carried

#### M29. server message: `You scratch through the papyrus destroying it completely.`

- **Verdict:** clear, missing
- **Jagex:** `You scratch through the papyrus destroying it completely.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java:161`, `P/authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java:200`)
- **Proof:** 9 times in 2 recordings; R-c39f5b22 at 0:10:49.68, server packet 2717; R-3e3040e2 at 0:08:05.02, server packet 2147
- **Note:** mapArea has 1 success + 4 failure lines; Jagex has this extra failure outcome

#### M30. server message: `you are washed downstream`

- **Verdict:** clear, missing
- **Jagex:** `you are washed downstream` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:756`, `P/authentic/quests/members/Waterfall_Quest.java:759`, `P/authentic/quests/members/Waterfall_Quest.java:762`, `P/authentic/quests/members/Waterfall_Quest.java:770`)
- **Proof:** 9 times in 1 recording; R-bf4fdb54 at 1:59:48.88, server packet 30291
- **Note:** Jagex lowering into the stream can fail ('but your can't hold onto the rope' / 'the strong current pulls you down the waterfall' / this / 'maybe you should try again!'); upstream always succeeds

#### M31. server message: `You pay the mage 3000 coins`

- **Verdict:** clear, missing
- **Jagex:** `You pay the mage 3000 coins` (type 0)
- **Upstream:** (nothing) (`P/authentic/npcs/falador/MakeOverMage.java:56`, `P/authentic/npcs/falador/MakeOverMage.java:57`)
- **Proof:** 8 times in 6 recordings; R-b23b0105 at 0:54:14.50, server packet 14975; R-57f7c49c at 0:33:23.74, server packet 8244; R-4c81da54 at 0:00:29.88, server packet 205
- **Note:** upstream removes the 3000 coins and opens the appearance screen silently; no payment message

#### M32. server message: `but your can't hold onto the rope`

- **Verdict:** clear, missing
- **Jagex:** `but your can't hold onto the rope` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:747`, `P/authentic/quests/members/Waterfall_Quest.java:756`, `P/authentic/quests/members/Waterfall_Quest.java:764`)
- **Proof:** 8 times in 1 recording; R-bf4fdb54 at 1:59:42.62, server packet 30263
- **Note:** rope on dead tree 462/463 always succeeds upstream ('the rope loops around the tree' ... 'you manage to pull yourself over'); no failure branch

#### M33. server message: `maybe you should try again!`

- **Verdict:** clear, missing
- **Jagex:** `maybe you should try again!` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:747-778`)
- **Proof:** 8 times in 1 recording; R-bf4fdb54 at 1:59:50.12, server packet 30296
- **Note:** Waterfall quest: Jagex's rope throw at the dead trees can miss; upstream's always succeeds, so it has no miss messages.

#### M34. server message: `the rope missis the tree`

- **Verdict:** clear, missing
- **Jagex:** `the rope missis the tree` (type 0)
- **Upstream:** `the rope loops around the tree` (`P/authentic/quests/members/Waterfall_Quest.java:756`, `P/authentic/quests/members/Waterfall_Quest.java:757`, `P/authentic/quests/members/Waterfall_Quest.java:765`)
- **Proof:** 8 times in 7 recordings; R-ac9b8efe at 0:18:25.50, server packet 4458; R-41649b63 at 0:35:06.10, server packet 8203; R-f3f4ec12 at 0:07:18.14, server packet 2185
- **Note:** The rope throw at 462/463 never misses upstream

#### M35. server message: `the strong current pulls you down the waterfall`

- **Verdict:** clear, missing
- **Jagex:** `the strong current pulls you down the waterfall` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:747`, `P/authentic/quests/members/Waterfall_Quest.java:756`, `P/authentic/quests/members/Waterfall_Quest.java:764`)
- **Proof:** 8 times in 1 recording; R-bf4fdb54 at 1:59:44.50, server packet 30270
- **Note:** second line of the missing rope-crossing failure; upstream never washes you down the waterfall from the rope

#### M36. server message: `you pull it back in`

- **Verdict:** clear, missing
- **Jagex:** `you pull it back in` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:756`, `P/authentic/quests/members/Waterfall_Quest.java:757`, `P/authentic/quests/members/Waterfall_Quest.java:765`)
- **Proof:** 8 times in 7 recordings; R-ac9b8efe at 0:18:27.36, server packet 4465; R-41649b63 at 0:35:08.04, server packet 8210; R-f3f4ec12 at 0:07:20.04, server packet 2192
- **Note:** Follows the miss 'the rope missis the tree'; no miss branch upstream

#### M37. server message: `An altar to the evil God Zamorak`

- **Verdict:** clear, missing
- **Jagex:** `An altar to the evil God Zamorak` (type 3)
- **Upstream:** (nothing) (`P/authentic/quests/members/MerlinsCrystal.java:73`, `P/authentic/quests/members/MerlinsCrystal.java:107`, `conf/languages/AuthenticMessages_en_UK.properties:15`)
- **Proof:** 7 times in 5 recordings; R-db1ca4d0 at 0:02:39.28, server packet 956; R-57615e89 at 0:02:56.88, server packet 1060; R-59a4cf77 at 0:01:16.40, server packet 577
- **Note:** Search on the only altar 296 (116,366) goes straight to 'You find a small inscription at the bottom of the altar'; the altar description line is never sent

#### M38. server message: `the raft is not yet sea worthy`

- **Verdict:** clear, missing
- **Jagex:** `the raft is not yet sea worthy` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:291`, `P/authentic/quests/members/Waterfall_Quest.java:292`)
- **Proof:** 7 times in 5 recordings; R-ac9b8efe at 0:13:28.86, server packet 3394; R-bf4fdb54 at 1:21:24.76, server packet 20773; R-90afc8e0 at 0:07:10.38, server packet 1804
- **Note:** log raft 464 has no seaworthiness/quest-stage check upstream; it always sends 'you board the small raft' and floats you downstream

#### M39. server message: `@yel@guthix mage: hail guthix`

- **Verdict:** clear, missing
- **Jagex:** `@yel@guthix mage: hail guthix` (type 0)
- **Upstream:** (nothing) (`S/net/rsc/handlers/SpellHandler.java:1655`, `P/authentic/minigames/mage_arena/MageArena.java:247`)
- **Proof:** 6 times in 1 recording; R-603b8069 at 0:30:17.88, server packet 9762
- **Note:** no battle-mage 'hail <god>' chant upstream when you cast Claws of Guthix at other mages; only the 'feel the wrath of guthix' retaliation line exists

#### M40. server message: `But you're exhausted and cut to ribbons on the sharp rocks.`

- **Verdict:** clear, missing
- **Jagex:** `But you're exhausted and cut to ribbons on the sharp rocks.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:406`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:407`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:408`)
- **Proof:** 6 times in 3 recordings; R-229810a3 at 0:03:23.10, server packet 1062; R-0fde36a8 at 0:19:47.54, server packet 5029; R-de87ae66 at 0:20:16.56, server packet 4934
- **Note:** choosing 'Yes, I'll climb out.' just loops damage+teleport silently (no messages); none of the three climb-out lines is sent; damage is dealt silently

#### M41. server message: `Eventually, after some considerable time...`

- **Verdict:** clear, missing
- **Jagex:** `Eventually, after some considerable time...` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:406`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:407`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:408`)
- **Proof:** 6 times in 3 recordings; R-229810a3 at 0:03:16.88, server packet 1035; R-0fde36a8 at 0:19:41.32, server packet 5002; R-de87ae66 at 0:20:10.26, server packet 4906
- **Note:** choosing 'Yes, I'll climb out.' just loops damage+teleport silently (no messages); none of the three climb-out lines is sent

#### M42. server message: `You manage to climb out...`

- **Verdict:** clear, missing
- **Jagex:** `You manage to climb out...` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:406`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:407`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:408`)
- **Proof:** 6 times in 3 recordings; R-229810a3 at 0:03:20.00, server packet 1048; R-0fde36a8 at 0:19:44.40, server packet 5015; R-de87ae66 at 0:20:13.44, server packet 4919
- **Note:** choosing 'Yes, I'll climb out.' just loops damage+teleport silently (no messages); none of the three climb-out lines is sent

#### M43. message box: `% %@red@Locked inside a old wooden cage sat a beautiful white @red@dove. A symbol of freedom and hope, but oblivious to the @red@darkness of the world- just like a newborn child. Taking it @red@from the cage, I cradled the creature in my hands, @red@stroking its downy feathers. With Iban's resurrection @red@almost complete, I looked into the bird's innocent blue @red@eyes. Placing a gentle kiss upon its head, I then strangled @red@the bird- extinguishing its life between my pustulating @red@fingers. Truly this dead dove would now be Iban's @red@conscience: a mind that started with the innocence of @red@every other living creature, but chose to follow evil.`

- **Verdict:** clear, missing
- **Jagex:** `% %@red@Locked inside a old wooden cage sat a beautiful white @red@dove. A symbol of freedom and hope, but oblivious to the @red@darkness of the world- just like a newborn child. Taking it @red@from the cage, I cradled the creature in my hands, @red@stroking its downy feathers. With Iban's resurrection @red@almost complete, I looked into the bird's innocent blue @red@eyes. Placing a gentle kiss upon its head, I then strangled @red@the bird- extinguishing its life between my pustulating @red@fingers. Truly this dead dove would now be Iban's @red@conscience: a mind that started with the innocence of @red@every other living creature, but chose to follow evil.`
- **Upstream:** (nothing) (`P/authentic/itemactions/InvAction.java:778-801`, `P/authentic/itemactions/InvAction.java:854-865`, `P/authentic/itemactions/InvAction.java:818`)
- **Proof:** 5 times in 5 recordings; R-566de4d2 at 3:08:16.50, server packet 44291; R-79ae6080 at 0:15:16.18, server packet 3574; R-0dd6d2d0 at 0:52:20.06, server packet 11929
- **Note:** Second page of the Old journal's 'conscience' chapter, reached in Jagex via 'continue reading' (followed by the 'Crumbling...' page). Upstream's conscience page (:856) has no 'continue reading' (only 'iban' has one, :818), so it is never sent; text is not in upstream at all.

#### M44. server message: `@whi@Please finish the tutorial before trading with other players`

- **Verdict:** clear, missing
- **Jagex:** `@whi@Please finish the tutorial before trading with other players` (type 0)
- **Upstream:** (nothing) (`S/net/rsc/handlers/PlayerTradeHandler.java:55`)
- **Proof:** 5 times in 2 recordings; R-b6f4df12 at 0:42:22.74, server packet 12372; R-e781f738 at 0:02:41.30, server packet 677
- **Note:** trade request handler has no tutorial-island restriction at all

#### M45. server message: `I see no reason to do that`

- **Verdict:** clear, missing
- **Jagex:** `I see no reason to do that` (type 3)
- **Upstream:** (nothing) (`P/authentic/quests/free/PiratesTreasure.java:70`, `P/authentic/quests/free/PiratesTreasure.java:93`, `P/authentic/quests/free/PiratesTreasure.java:95`)
- **Proof:** 5 times in 4 recordings; R-a9b00343 at 0:26:36.02, server packet 6014; R-75d6ca2b at 0:00:31.68, server packet 234; R-b91bd2b4 at 0:00:19.40, server packet 186
- **Note:** rum on crate 182 without the banana job (or at stage 0/-1) is blocked but silent; only the banana branch has 'I have no reason to do that'

#### M46. server message: `Some red thread. Not enough to be worth taking.`

- **Verdict:** clear, missing
- **Jagex:** `Some red thread. Not enough to be worth taking.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/MurderMystery.java:1222`, `P/authentic/defaults/Default.java:214`)
- **Proof:** 5 times in 2 recordings; R-1db87b44 at 1:24:27.80, server packet 18197; R-3742cd16 at 1:53:35.46, server packet 26791
- **Note:** no take handler for red thread 1200 (blockTakeObj covers only dagger/pot); upstream silently picks the ground item up

#### M47. server message: `The guards throw you back into the arena`

- **Verdict:** clear, missing
- **Jagex:** `The guards throw you back into the arena` (type 0)
- **Upstream:** (nothing) (`P/authentic/defaults/DoorAction.java:643`, `P/authentic/defaults/DoorAction.java:644`)
- **Proof:** 5 times in 2 recordings; R-989f5bd3 at 1:26:09.72, server packet 19132; R-4693a8f9 at 1:01:14.24, server packet 15111
- **Note:** Fight Arena door 115 (615,711) just opens via doDoor; upstream never stops you leaving the arena

#### M48. server message: `You fill the waterskin up from the bowl.`

- **Verdict:** clear, missing
- **Jagex:** `You fill the waterskin up from the bowl.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:182-183`, `P/authentic/itemactions/Cactus.java:28-49`, `conf/defs/ItemDefs.json id 342`)
- **Proof:** 5 times in 2 recordings; R-ded04e82 at 1:51:17.30, server packet 25979; R-61cfe699 at 0:06:52.84, server packet 1608
- **Note:** No upstream handler fills a waterskin from a bowl of water (only the cactus does), so Default replies. Jagex fills it: "...up from the bowl."

#### M49. server message: `You give the guide the tea`

- **Verdict:** clear, missing
- **Jagex:** `You give the guide the tea` (type 3)
- **Upstream:** `(none: goes straight to the guide saying "Ah! Lovely!")` (`P/authentic/misc/Panning.java:121-131`)
- **Proof:** 5 times in 5 recordings; R-f2edada3 at 0:26:26.60, server packet 5958; R-628d8d05 at 0:35:58.06, server packet 7625; R-f9beb17c at 0:33:11.92, server packet 7889
- **Note:** Jagex sends "You give the guide the tea" (QUEST) before the guide replies; upstream has no such line.

#### M50. server message: `there a bit chewy`

- **Verdict:** clear, missing
- **Jagex:** `there a bit chewy` (type 3)
- **Upstream:** (nothing) (`P/authentic/itemactions/Eating.java:206`, `P/authentic/itemactions/Eating.java:223`)
- **Proof:** 5 times in 1 recording; R-ed052ab5 at 0:22:41.80, server packet 5459
- **Note:** toad legs 896 take the default branch ('You eat the toad legs' + 'It heals some health'); upstream's 'they're a bit chewy' is only for worm/toad crunchies

#### M51. server message: `you close the book`

- **Verdict:** clear, missing
- **Jagex:** `you close the book` (type 0)
- **Upstream:** (nothing) (`P/authentic/itemactions/InvAction.java:818`)
- **Proof:** 5 times in 3 recordings; R-566de4d2 at 3:08:39.64, server packet 44376; R-79ae6080 at 0:13:39.34, server packet 3234; R-83587341 at 1:48:30.50, server packet 26149
- **Note:** choosing 'close book' in the old journal ('iban' chapter) ends silently upstream

#### M52. server message: `@yel@Kardia: for ibans sake where's that cat?`

- **Verdict:** clear, missing
- **Jagex:** `@yel@Kardia: for ibans sake where's that cat?` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:37`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:38`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:40`)
- **Proof:** 4 times in 4 recordings; R-566de4d2 at 2:36:07.64, server packet 36888; R-79ae6080 at 0:00:49.96, server packet 402; R-0dd6d2d0 at 0:33:27.22, server packet 7702
- **Note:** 'look through' railings 172 always sends only 'inside you see Kardia the witch' + 'her appearence make's you feel quite ill'; no witch-activity lines at all (no @yel@Kardia: chatter)

#### M53. server message: `@yel@Kardia: here pimkum, where's my little pimkum?`

- **Verdict:** clear, missing
- **Jagex:** `@yel@Kardia: here pimkum, where's my little pimkum?` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:37`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:38`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:40`)
- **Proof:** 4 times in 4 recordings; R-566de4d2 at 2:36:06.38, server packet 36883; R-79ae6080 at 0:00:48.66, server packet 397; R-0dd6d2d0 at 0:33:25.98, server packet 7697
- **Note:** 'look through' railings 172 always sends only 'inside you see Kardia the witch' + 'her appearence make's you feel quite ill'; no witch-activity lines at all (no @yel@Kardia: chatter)

#### M54. server message: `But it heals some health`

- **Verdict:** clear, missing
- **Jagex:** `But it heals some health` (type 3)
- **Upstream:** `(none: handleWine heals silently)` (`P/authentic/itemactions/Drinkables.java:63`, `P/authentic/itemactions/Drinkables.java:521`, `P/authentic/itemactions/Drinkables.java:524`, `P/authentic/itemactions/Drinkables.java:538`)
- **Proof:** 4 times in 3 recordings; R-c39f5b22 at 1:44:38.18, server packet 25116 (session 1); R-f52f72de at 0:17:41.50, server packet 4985; R-9a2df65e at 0:20:03.88, server packet 5215
- **Note:** upstream wine sends 'You drink the wine' / 'It makes you feel a bit dizzy' and no heal line; Jagex adds 'But it heals some health' (QUEST)

#### M55. server message: `she seems to be looking for something`

- **Verdict:** clear, missing
- **Jagex:** `she seems to be looking for something` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:37`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:38`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:40`)
- **Proof:** 4 times in 4 recordings; R-566de4d2 at 2:36:05.08, server packet 36878; R-79ae6080 at 0:00:47.88, server packet 392; R-0dd6d2d0 at 0:33:24.72, server packet 7692
- **Note:** 'look through' railings 172 always sends only 'inside you see Kardia the witch' + 'her appearence make's you feel quite ill'; no witch-activity lines at all

#### M56. server message: `she seems to be quite upset`

- **Verdict:** clear, missing
- **Jagex:** `she seems to be quite upset` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:37`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:38`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:40`)
- **Proof:** 4 times in 4 recordings; R-566de4d2 at 2:36:08.88, server packet 36893; R-79ae6080 at 0:00:51.14, server packet 407; R-0dd6d2d0 at 0:33:28.48, server packet 7707
- **Note:** 'look through' railings 172 always sends only 'inside you see Kardia the witch' + 'her appearence make's you feel quite ill'; no witch-activity lines at all

#### M57. server message: `Although the key fits the lock, fear prevents you from opening the gates.`

- **Verdict:** clear, missing
- **Jagex:** `Although the key fits the lock, fear prevents you from opening the gates.` (type 0)
- **Upstream:** `As soon as you push the key into the lock.` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:660 P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:663`)
- **Proof:** 3 times in 2 recordings; R-8a007df5 at 1:41:51.18, server packet 25050; R-fc43f093 at 1:27:13.24, server packet 21216
- **Note:** no fear-refusal branch: upstream always opens the gates

#### M58. server message: `Without your mining ability reduced, you'll have to climb your way out.`

- **Verdict:** clear, missing
- **Jagex:** `Without your mining ability reduced, you'll have to climb your way out.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:406 P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:408`)
- **Proof:** 3 times in 1 recording; R-229810a3 at 0:03:14.16, server packet 1022
- **Note:** after 'Yes, I'll climb out.' upstream only damages and teleports in a loop, no message

#### M59. server message: `You feel a great sense of dread as you put the key in the lock.`

- **Verdict:** clear, missing
- **Jagex:** `You feel a great sense of dread as you put the key in the lock.` (type 0)
- **Upstream:** `You try the key with the lock.` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:660 P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:661`)
- **Proof:** 3 times in 2 recordings; R-8a007df5 at 1:41:49.92, server packet 25045; R-fc43f093 at 1:27:12.00, server packet 21211
- **Note:** bone key on Hillside Entrance always opens and teleports; no dread/fear refusal branch

#### M60. server message: `You have already searched this chest`

- **Verdict:** clear, missing
- **Jagex:** `You have already searched this chest` (type 3)
- **Upstream:** `You open the chest` (`P/authentic/quests/members/watchtower/WatchTowerObstacles.java:316 P/authentic/quests/members/watchtower/WatchTowerObstacles.java:499`)
- **Proof:** 3 times in 1 recording; R-60de50e3 at 3:30:40.12, server packet 47628
- **Note:** chest 1003 always reopens with a random reward (randomizedChest); no already-searched state or message

#### M61. server message: `You place the orb in the well`

- **Verdict:** clear, missing
- **Jagex:** `You place the orb in the well` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:51`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassWell.java:16`)
- **Proof:** 3 times in 2 recordings; R-4d4d1fd7 at 2:17:20.64, server packet 31313; R-83587341 at 0:39:16.60, server packet 9388
- **Note:** no handler for orb of light on well 814 (UndergroundPassWell is OpLoc only); falls to Default

#### M62. server message: `You sense no heat from the magical flames.`

- **Verdict:** clear, missing
- **Jagex:** `You sense no heat from the magical flames.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:238 P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:267`)
- **Proof:** 3 times in 3 recordings; R-a3abbcf2 at 0:14:31.20, server packet 3825; R-f97f3368 at 0:36:41.36, server packet 8820; R-daa7a863 at 0:28:46.54, server packet 7110
- **Note:** MAGICAL_FIRE_PASS on flamewall 210 has no case in onUseBound and falls to default

#### M63. server message: `You walk through the flames without any problems.`

- **Verdict:** clear, missing
- **Jagex:** `You walk through the flames without any problems.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:238 P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:267`)
- **Proof:** 3 times in 3 recordings; R-a3abbcf2 at 0:14:31.24, server packet 3827; R-f97f3368 at 0:36:41.40, server packet 8822; R-daa7a863 at 0:28:46.58, server packet 7112
- **Note:** use pass on flamewall falls to default; walking through with the pass only exists on click (line 133, other text)

#### M64. server message: `a mystical forces blasts the orb back out`

- **Verdict:** clear, missing
- **Jagex:** `a mystical forces blasts the orb back out` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:51`, `P/authentic/quests/members/undergroundpass/obstacles/UndergroundPassWell.java:38`)
- **Proof:** 3 times in 2 recordings; R-4d4d1fd7 at 2:17:21.90, server packet 31318; R-83587341 at 0:39:17.88, server packet 9393
- **Note:** orb on well falls to Default; upstream's 'mystical force' line exists only for climbing in

#### M65. server message: `she seems to be playing with the cat`

- **Verdict:** clear, missing
- **Jagex:** `she seems to be playing with the cat` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:37`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:38`, `P/authentic/quests/members/undergroundpass/npcs/UndergroundPassKardiaTheWitch.java:40`)
- **Proof:** 3 times in 2 recordings; R-566de4d2 at 3:04:44.52, server packet 43559; R-79ae6080 at 0:03:48.56, server packet 1111
- **Note:** even after 'kardia_cat' the railings send the same two lines; upstream's cat-state lines are only at the witch's door (:49, :124)

#### M66. server message: `the glider swoops down`

- **Verdict:** clear, missing
- **Jagex:** `the glider swoops down` (type 0)
- **Upstream:** `only the gnomes can fly these` (`P/authentic/quests/members/grandtree/GnomeGlider.java:23`)
- **Proof:** 3 times in 3 recordings; R-e21b95fa at 0:00:06.52, server packet 228; R-ecc96caf at 0:01:14.34, server packet 542; R-30725c06 at 0:00:01.26, server packet 21
- **Note:** any click on glider 618 gives only this QUEST line; no swoop message

#### M67. server message: `you need to inspect the cannon first`

- **Verdict:** clear, missing
- **Jagex:** `you need to inspect the cannon first` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:51`, `P/authentic/quests/members/DwarfCannon.java:671`)
- **Proof:** 3 times in 3 recordings; R-6783c365 at 0:38:43.00, server packet 8759; R-d272e41d at 0:00:51.04, server packet 390; R-149c91b4 at 1:12:56.44, server packet 18349
- **Note:** no use-item handler for tool kit on multicannon 994 (only 'inspect' OpLoc); falls to Default

#### M68. server message: `@yel@kolodion: this is your end`

- **Verdict:** clear, missing
- **Jagex:** `@yel@kolodion: this is your end` (type 0)
- **Upstream:** `@yel@kolodion: die you foolish mortal` (`P/authentic/minigames/mage_arena/MageArena.java:325 P/authentic/minigames/mage_arena/MageArena.java:366`)
- **Proof:** 2 times in 2 recordings; R-79a85579 at 0:09:23.90, server packet 2388; R-603b8069 at 0:04:42.82, server packet 1279
- **Note:** upstream taunts are only 'die you foolish mortal'/'the bigger the better' plus spell lines; no 'this is your end'

#### M69. server message: `But it's very, very juicy!`

- **Verdict:** clear, missing
- **Jagex:** `But it's very, very juicy!` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:183`)
- **Proof:** 2 times in 2 recordings; R-73c712cd at 6:03:07.68, server packet 80874; R-ded04e82 at 3:18:06.14, server packet 46916
- **Note:** no knife + Tenti Pineapple handler; default reply

#### M70. server message: `It looks as if something has been cut from this stone.`

- **Verdict:** clear, missing
- **Jagex:** `It looks as if something has been cut from this stone.` (type 0)
- **Upstream:** `This stone seems to have strange markings on it` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:585 P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:587 P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:590`)
- **Proof:** 2 times in 1 recording; R-fc43f093 at 0:21:47.26, server packet 5111
- **Note:** stone 674 has no state for 'plaque already cut', so it always gives the markings text

#### M71. server message: `Nazastarool grabs the 'Beads of the Dead'`

- **Verdict:** clear, missing
- **Jagex:** `Nazastarool grabs the 'Beads of the Dead'` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:59 P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:110`)
- **Proof:** 2 times in 1 recording; R-72bf1669 at 4:24:18.56, server packet 67640
- **Note:** no beads-grab event anywhere; upstream only chokes when beads aren't worn

#### M72. server message: `Talk to the fishing instructor to get one`

- **Verdict:** clear, missing
- **Jagex:** `Talk to the fishing instructor to get one` (type 0)
- **Upstream:** `You need a net to catch these fish` (`P/authentic/skills/fishing/Fishing.java:78 P/authentic/skills/fishing/Fishing.java:116`)
- **Proof:** 2 times in 2 recordings; R-a8987ee4 at 0:05:26.84, server packet 1258; R-d4c3cf86 at 0:08:42.62, server packet 1897
- **Note:** tutorial fish 493 without a net gets only the generic need-a-net line; no pointer to the instructor

#### M73. server message: `The crystal starts fading..`

- **Verdict:** clear, missing
- **Jagex:** `The crystal starts fading..` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/mechanism/LegendsQuestOnDrop.java:33 P/authentic/quests/members/legendsquest/mechanism/LegendsQuestOnDrop.java:35`)
- **Proof:** 2 times in 1 recording; R-f97f3368 at 1:14:24.68, server packet 18169
- **Note:** dropping the glowing red crystal just removes it silently

#### M74. server message: `This pineapple is too small to cut up into rings.`

- **Verdict:** clear, missing
- **Jagex:** `This pineapple is too small to cut up into rings.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:183`)
- **Proof:** 2 times in 2 recordings; R-73c712cd at 6:03:07.66, server packet 80873; R-ded04e82 at 3:18:06.12, server packet 46915
- **Note:** no knife + Tenti Pineapple handler (GnomeSlice only covers normal/fresh pineapple); default reply

#### M75. server message: `You are too tired to balance on the ridge`

- **Verdict:** clear, missing
- **Jagex:** `You are too tired to balance on the ridge` (type 3)
- **Upstream:** `You go through the gate and try to edge over the ridge` (`P/authentic/skills/agility/WildernessAgilityCourse.java:37 P/authentic/skills/agility/WildernessAgilityCourse.java:42 P/authentic/skills/agility/WildernessAgilityCourse.java:83`)
- **Proof:** 2 times in 1 recording; R-05599fae at 1:52:34.96, server packet 26732
- **Note:** gate 703 returns before the fatigue check; the check (config) only covers later obstacles, saying 'you are too tired to train'

#### M76. server message: `You can't sell silk here, try selling it in Varrock or Lumbridge`

- **Verdict:** clear, missing
- **Jagex:** `You can't sell silk here, try selling it in Varrock or Lumbridge` (type 0)
- **Upstream:** (nothing) (`S/net/rsc/handlers/InterfaceShopHandler.java:227 S/model/Shop.java:276 P/authentic/npcs/GeneralStore.java:59`)
- **Proof:** 2 times in 1 recording; R-085a0837 at 1:24:42.58, server packet 22985
- **Note:** general stores accept any item; Al Kharid store (87) buys silk normally (only an optional receipt)

#### M77. server message: `You fill the waterskin up from the jug.`

- **Verdict:** clear, missing
- **Jagex:** `You fill the waterskin up from the jug.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:182-183`, `conf/defs/ItemDefs.json id 141`)
- **Proof:** 2 times in 2 recordings; R-ded04e82 at 1:47:35.48, server packet 25163; R-dc2957e7 at 0:01:22.42, server packet 420
- **Note:** No upstream handler fills a waterskin from a jug of water, so Default replies. Jagex fills it: "...up from the jug."

#### M78. server message: `You find the letters 'SM' marked on the wall and three slight depressions.`

- **Verdict:** clear, missing
- **Jagex:** `You find the letters 'SM' marked on the wall and three slight depressions.` (type 0)
- **Upstream:** `You find five slightly round depressions and some strange markings..` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:68 P/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java:83`)
- **Proof:** 2 times in 2 recordings; R-9cfe4c43 at 0:33:52.04, server packet 8337; R-850aa140 at 0:21:32.28, server packet 5339
- **Note:** search only has done (5 runes) or not-done text; no partial-progress line showing the letters placed so far

#### M79. server message: `You have no empty waterskins.`

- **Verdict:** clear, missing
- **Jagex:** `You have no empty waterskins.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:183`)
- **Proof:** 2 times in 1 recording; R-ded04e82 at 2:06:50.34, server packet 29567
- **Note:** no handler for full water skin + bowl of water (no water pouring into skins); default reply

#### M80. server message: `necklace and rips it from your neck.`

- **Verdict:** clear, missing
- **Jagex:** `necklace and rips it from your neck.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:59 P/authentic/quests/members/shilovillage/ShiloVillageNazastarool.java:110`)
- **Proof:** 2 times in 1 recording; R-72bf1669 at 4:24:19.86, server packet 67648
- **Note:** second half of the missing beads-grab message; upstream never removes the beads in this fight

#### M81. server message: `the gnome doesn't seem interested in talking`

- **Verdict:** clear, missing
- **Jagex:** `the gnome doesn't seem interested in talking` (type 0)
- **Upstream:** `hello again` (`P/authentic/quests/members/grandtree/GnomeGlider.java:34 P/authentic/quests/members/grandtree/GnomeGlider.java:41`)
- **Proof:** 2 times in 2 recordings; R-48893558 at 0:52:52.96, server packet 11901; R-9709b59f at 1:21:38.60, server packet 17290
- **Note:** 570 always crash dialogue ('hello again'...); 572 says 'hello'/'hello traveller' or offers a flight; no not-interested line

#### M82. server message: `you have activated a trap on the lock`

- **Verdict:** clear, missing
- **Jagex:** `you have activated a trap on the lock` (type 3)
- **Upstream:** `You fail to pick the lock` (`P/authentic/skills/thieving/Thieving.java:603 P/authentic/skills/thieving/Thieving.java:689`)
- **Proof:** 2 times in 2 recordings; R-b939caed at 0:47:09.32, server packet 12761; R-98c58b63 at 0:12:47.40, server packet 3498
- **Note:** door 96 picklock has only succeed/fail; no trap-on-the-lock outcome

#### M83. server message: `@yel@Saradomin mage: hail Saradomin`

- **Verdict:** clear, missing
- **Jagex:** `@yel@Saradomin mage: hail Saradomin` (type 0)
- **Upstream:** `(none)` (`P/authentic/minigames/mage_arena/MageArena.java:247`, `P/authentic/minigames/mage_arena/MageArena.java:658`)
- **Proof:** 1 times in 1 recording; R-a414a9ac at 0:06:59.88, server packet 2408
- **Note:** no 'hail <god>' battle-mage line exists upstream; the only Saradomin mage line is the attack text '...feel the wrath of Saradomin'

#### M84. server message: `Before summoning a powerful demon`

- **Verdict:** clear, missing
- **Jagex:** `Before summoning a powerful demon` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/MerlinsCrystal.java:352`, `P/authentic/quests/members/MerlinsCrystal.java:353`)
- **Proof:** 1 times in 1 recording; R-0da86d3b at 0:11:13.72, server packet 2332
- **Note:** First line of the same warning ('Before summoning a powerful demon'); upstream has no branch for dropping the bones without the magic words

#### M85. server message: `But you take no damage...`

- **Verdict:** clear, missing
- **Jagex:** `But you take no damage...` (type 0)
- **Upstream:** `...you take some damage...` (`P/authentic/misc/StrangeBarrels.java:146`, `P/authentic/misc/StrangeBarrels.java:148`, `P/authentic/misc/StrangeBarrels.java:150`)
- **Proof:** 1 times in 1 recording; R-2b71451f at 0:44:37.70, server packet 11428
- **Note:** Exploding barrel always says '...you take some damage...' and then deals random 0-14; there is no zero-damage branch

#### M86. server message: `I think I'd better learn the words of binding`

- **Verdict:** clear, missing
- **Jagex:** `I think I'd better learn the words of binding` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/MerlinsCrystal.java:352`, `P/authentic/quests/members/MerlinsCrystal.java:353`)
- **Proof:** 1 times in 1 recording; R-0da86d3b at 0:11:13.70, server packet 2331
- **Note:** Bat bones dropped at 448,435 are blocked only with magic_words and a lit black candle; otherwise a plain silent drop. No 'learn the words of binding' warning

#### M87. server message: `Maybe I should open it first`

- **Verdict:** clear, missing
- **Jagex:** `Maybe I should open it first` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/quests/free/TheRestlessGhost.java:371`, `P/authentic/defaults/Default.java:51`)
- **Proof:** 1 times in 1 recording; R-70f9c5b1 at 0:06:11.40, server packet 1620
- **Note:** Skull use is blocked only on the open coffin (40); on the closed coffin 39 it falls to the default reply

#### M88. server message: `Sidney writes you out a certificate.`

- **Verdict:** clear, missing
- **Jagex:** `Sidney writes you out a certificate.` (type 0)
- **Upstream:** (nothing) (`P/authentic/npcs/yanille/SidneySmith.java:363`, `P/authentic/npcs/yanille/SidneySmith.java:398`, `P/authentic/npcs/yanille/SidneySmith.java:405`)
- **Proof:** 1 times in 1 recording; R-45e66e1a at 0:11:36.38, server packet 2933
- **Note:** After 'Five' upstream only has npcsay 'Ok, that's your {…} certificated.' and the player's 'Ok thanks.'; no 'Sidney writes you out a certificate.' message

#### M89. server message: `Something drops out of Shantay's pockets onto the floor.`

- **Verdict:** clear, missing
- **Jagex:** `Something drops out of Shantay's pockets onto the floor.` (type 0)
- **Upstream:** (nothing) (`P/authentic/npcs/alkharid/ShantayPassNpcs.java:154`, `P/authentic/npcs/alkharid/ShantayPassNpcs.java:155`)
- **Proof:** 1 times in 1 recording; R-432d3f6d at 0:00:04.38, server packet 91
- **Note:** 1-in-26 talk roll silently registers the scrumpled paper under Shantay; no announcement message

#### M90. server message: `The remaining water spills on the floor.`

- **Verdict:** clear, missing
- **Jagex:** `The remaining water spills on the floor.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:183`)
- **Proof:** 1 times in 1 recording; R-ded04e82 at 2:06:44.66, server packet 29543
- **Note:** No handler for a water skin with a bowl of water (water skins only in Cactus/TouristTrap); default UseInv reply; Jagex fills the skin and spills the rest

#### M91. server message: `This cactus is totally dry....`

- **Verdict:** clear, missing
- **Jagex:** `This cactus is totally dry....` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/itemactions/Cactus.java:20`, `P/authentic/defaults/Default.java:51`)
- **Proof:** 1 times in 1 recording; R-ded04e82 at 3:33:01.02, server packet 50638
- **Note:** Cactus only blocks knife on healthy cactus 35; dried cactus 1028 falls to the default UseLoc reply

#### M92. server message: `This spell can only be used with items on the ground`

- **Verdict:** clear, missing
- **Jagex:** `This spell can only be used with items on the ground` (type 3)
- **Upstream:** (nothing) (`S/net/rsc/handlers/SpellHandler.java:346`, `S/net/rsc/handlers/SpellHandler.java:366`, `S/net/rsc/handlers/SpellHandler.java:760`)
- **Proof:** 1 times in 1 recording; R-4efdf446 at 0:23:41.98, server packet 6184
- **Note:** Telekinetic grab (type 3) on an inventory item reaches handleItemCast(Item), which has no TELEKINETIC_GRAB case, so it is silent

#### M93. server message: `You are eaten alive by fleas in the middle of the night.`

- **Verdict:** clear, missing
- **Jagex:** `You are eaten alive by fleas in the middle of the night.` (type 0)
- **Upstream:** (nothing) (`P/authentic/misc/Sleeping.java:24`, `P/authentic/misc/Sleeping.java:26`)
- **Proof:** 1 times in 1 recording; R-3314d88d at 0:24:16.84, server packet 5797
- **Note:** Resting in crude bed 1162 just starts a sleeping-bag-style sleep; there is no flea message

#### M94. server message: `You fill the waterskin up from the water bucket.`

- **Verdict:** clear, missing
- **Jagex:** `You fill the waterskin up from the water bucket.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:182-183`, `conf/defs/ItemDefs.json id 50`)
- **Proof:** 1 times in 1 recording; R-ded04e82 at 0:48:48.42, server packet 11141
- **Note:** No upstream handler fills a waterskin from a bucket of water, so Default replies. Jagex fills it: "...up from the water bucket."

#### M95. server message: `You hand over 4 balls of wool`

- **Verdict:** clear, missing
- **Jagex:** `You hand over 4 balls of wool` (type 0)
- **Upstream:** `(none: after "Sure I can." the wool is removed and the rope added silently)` (`P/authentic/npcs/draynor/Ned.java:133-140`)
- **Proof:** 1 times in 1 recording; R-ff7b5ec7 at 1:42:12.90, server packet 25323
- **Note:** Jagex sends "You hand over 4 balls of wool" then "Ned gives you a coil of rope"; upstream sends neither line.

#### M96. server message: `You need to cook the anchovies`

- **Verdict:** clear, missing
- **Jagex:** `You need to cook the anchovies` (type 3)
- **Upstream:** `Nothing interesting happens` (`P/authentic/defaults/Default.java:182-183`, `P/authentic/skills/cooking/InvCooking.java:216-226`, `P/authentic/skills/cooking/InvCooking.java:270-271`, `conf/defs/ItemDefs.json id 351`)
- **Proof:** 1 times in 1 recording; R-57f7c49c at 0:21:23.06, server packet 5615
- **Note:** The anchovy recipe takes only cooked anchovies (352), so raw ones on a plain pizza fall to Default. Jagex: "You need to cook the anchovies".

#### M97. server message: `You unlock the doors with the key`

- **Verdict:** clear, missing
- **Jagex:** `You unlock the doors with the key` (type 0)
- **Upstream:** `You insert the key into the lock and it merges with the door.` (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:644-658`)
- **Proof:** 1 times in 1 recording; R-8a007df5 at 2:09:23.56, server packet 32074
- **Note:** On a mid-quest exit Jagex sent "You unlock the doors with the key" and the player kept the key; on 2 end-of-quest exits it merged and removed the key. Upstream always merges and never removes it.

#### M98. server message: `You'll need some Papyrus to complete this map.`

- **Verdict:** clear, missing
- **Jagex:** `You'll need some Papyrus to complete this map.` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java:15`, `P/authentic/defaults/Default.java:183`, `P/authentic/quests/members/legendsquest/mechanism/LegendsQuestMapJungle.java:113`)
- **Proof:** 1 times in 1 recording; R-a1ad75db at 0:31:37.38, server packet 7480
- **Note:** Scrolls are OpInv only (no UseInv), so use-with-charcoal gets the default; the OpInv mapping path says 'You'll need some additional Papyrus to complete this map.'

#### M99. server message: `and drop to the lake below`

- **Verdict:** clear, missing
- **Jagex:** `and drop to the lake below` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:773`, `P/authentic/quests/members/Waterfall_Quest.java:775`)
- **Proof:** 1 times in 1 recording; R-bf4fdb54 at 2:04:20.90, server packet 31270
- **Note:** Same missing failure branch for rope on 482; the nearest upstream line, in the success path, is 'you gently drop to the rock below'

#### M100. server message: `it looks like a piece of paper.`

- **Verdict:** clear, missing
- **Jagex:** `it looks like a piece of paper.` (type 0)
- **Upstream:** (nothing) (`P/authentic/npcs/alkharid/ShantayPassNpcs.java:154`, `P/authentic/npcs/alkharid/ShantayPassNpcs.java:155`)
- **Proof:** 1 times in 1 recording; R-432d3f6d at 0:00:04.50, server packet 97
- **Note:** Second line of the same pocket-drop announcement; upstream sends nothing

#### M101. server message: `keep trying and you will get some ore`

- **Verdict:** clear, missing
- **Jagex:** `keep trying and you will get some ore` (type 3)
- **Upstream:** (nothing) (`P/authentic/skills/mining/Mining.java:299`, `P/authentic/skills/mining/Mining.java:300`)
- **Proof:** 1 times in 1 recording; R-b6f4df12 at 0:19:17.62, server packet 5680
- **Note:** Failing on tutorial rock 496 sends only 'You fail to make any real impact on the rock'; no follow-up encouragement line

#### M102. server message: `the feather doesn't work here`

- **Verdict:** clear, missing
- **Jagex:** `the feather doesn't work here` (type 3)
- **Upstream:** `the feather points south` (`P/authentic/quests/members/TheHolyGrail.java:351`, `P/authentic/quests/members/TheHolyGrail.java:360`, `P/authentic/quests/members/TheHolyGrail.java:361`)
- **Proof:** 1 times in 1 recording; R-8894ff28 at 1:52:37.22, server packet 24853
- **Note:** The feather has no location check; at the Fisher King (~419,34) it computes a direction to 328,446 and says 'south' (GAME)

#### M103. server message: `this potion will have no effect in the mage arena`

- **Verdict:** clear, missing
- **Jagex:** `this potion will have no effect in the mage arena` (type 0)
- **Upstream:** `You drink some of your {…}` (`P/authentic/itemactions/Drinkables.java:117`, `P/authentic/itemactions/Drinkables.java:433`)
- **Proof:** 1 times in 1 recording; R-ca60ce34 at 0:03:58.80, server packet 974
- **Note:** No mage-arena check on stat restoration potions; it is drunk normally (only Odyssey config bans melee potions at the arena entry)

#### M104. server message: `you can hear kittens purring close by`

- **Verdict:** clear, missing
- **Jagex:** `you can hear kittens purring close by` (type 0)
- **Upstream:** (nothing) (`P/authentic/defaults/Ladders.java:276`, `P/authentic/defaults/Ladders.java:281`)
- **Proof:** 1 times in 1 recording; R-ac2be828 at 0:15:39.22, server packet 3512
- **Note:** Generic ladder 6 at 60,2328 only says 'You climb down the ladder'; upstream's only kitten-purring hint is on picking up Fluffs (GertrudesCat.java:404)

#### M105. server message: `you can't hold onto the rope`

- **Verdict:** clear, missing
- **Jagex:** `you can't hold onto the rope` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/Waterfall_Quest.java:747`, `P/authentic/quests/members/Waterfall_Quest.java:750`, `P/authentic/quests/members/Waterfall_Quest.java:773`)
- **Proof:** 1 times in 1 recording; R-bf4fdb54 at 2:04:19.02, server packet 31263
- **Note:** Rope on tree 482 has no failure branch: always tie/loop/throw, then 'you gently drop to the rock below' and teleport under the waterfall; Jagex's failure condition unknown

#### M106. server message: `you carefully wedge the trap open with the planks`

- **Verdict:** clear, missing
- **Jagex:** `you carefully wedge the trap open with the planks` (type 0)
- **Upstream:** `Nothing interesting happens` (`P/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java:28`, `P/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java:49`, `P/authentic/defaults/Default.java:51`)
- **Proof:** 1 times in 1 recording; R-2ecc620e at 0:25:15.04, server packet 6147
- **Note:** Plank handler covers passage 873 only, so 874 (at 733,3489) gets the default; on 873 upstream says 'you carefully place the planks over the pressure triggers'

#### M107. server message: `you hear the gushing of water`

- **Verdict:** clear, missing
- **Jagex:** `you hear the gushing of water` (type 0)
- **Upstream:** `you hear a loud rumble beneath you` (`P/authentic/quests/members/Waterfall_Quest.java:797-819`)
- **Proof:** 1 times in 1 recording; R-f122eab6 at 1:30:07.48, server packet 21804
- **Note:** Jagex flooded the cavern here ("you hear the gushing of water", then washed out). Upstream has no flood path, and its check loop (799-805) never runs, so the ground always rises.

#### M108. NPC chat: `Rahhhhh! OOoohhhhhh!`

- **Verdict:** clear, missing
- **Jagex:** `Rahhhhh! OOoohhhhhh!`
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:43`, `81-123`, `S/model/entity/npc/NpcBehavior.java:58-59`, `P/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java:11-14`)
- **Proof:** 1 times in 1 recording; R-72bf1669 at 2:16:28.44, server packet 34719
- **Note:** Undead One (542) chat in Rashiliyia's tomb (rocks 719). Upstream has no text for Undead Ones anywhere: the rocks handler sends none, and NpcBehavior only sets their aggro radius. MosolRei.java carries a TODO about Undead One messages.

#### M109. NPC chat: `You cannot escape me, prepare to die.`

- **Verdict:** clear, missing
- **Jagex:** `You cannot escape me, prepare to die.`
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:39`, `173-186`, `S/model/entity/npc/NpcBehavior.java:58-59`)
- **Proof:** 1 times in 1 recording; R-72bf1669 at 4:01:15.02, server packet 61721
- **Note:** Undead One (542) chat near Rashiliyia's tomb exit door (583). The door handler sends only the player's own lines, and no upstream code makes an Undead One speak; the text exists nowhere upstream.

#### M110. server message: `The door opens`

- **Verdict:** probable, missing
- **Jagex:** `The door opens` (type 3)
- **Upstream:** (nothing) (`P/authentic/defaults/DoorAction.java:273`)
- **Proof:** 12 times in 7 recordings; R-cbac8a72 at 0:04:56.22, server packet 1176; R-2a095755 at 0:06:04.44, server packet 1439; R-aa2b342d at 0:07:59.22, server packet 1762
- **Note:** Upstream's only 'The door opens.' is the Shantay jail door; Jagex's comes from the Black Knights' guard door (38), whose upstream handler sends nothing then (P/authentic/defaults/DoorAction.java:752-764).

#### M111. server message: `You can see plenty of barrels, but not the one with ana in it.`

- **Verdict:** probable, missing
- **Jagex:** `You can see plenty of barrels, but not the one with ana in it.` (type 0)
- **Upstream:** `This barrel is quite big, but you may be able to carry one.  / Would you like to take one?` (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:449`, `P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:479`, `P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:481`)
- **Proof:** 9 times in 2 recordings; R-9c8c4007 at 2:41:35.94, server packet 38074; R-ded04e82 at 4:39:58.64, server packet 67226
- **Note:** No surface-barrel or Ana-not-here branch; upstream offers a barrel (first line ends with a space; preceded by 'You search for Ana, but cannot find her.' if ana_lift). Jagex state inferred

#### M112. server message: `You see a small herb plant growing here..`

- **Verdict:** probable, missing
- **Jagex:** `You see a small herb plant growing here..` (type 0)
- **Upstream:** `You find nothing of interest this time, sorry! (palm) / Yep, it looks like a vine... (vine)` (`P/authentic/quests/members/Jungle_Potion.java:1140`, `P/authentic/quests/members/Jungle_Potion.java:1159`, `P/authentic/quests/members/Jungle_Potion.java:1138`)
- **Proof:** 7 times in 2 recordings; R-f97f3368 at 0:40:05.32, server packet 9622; R-daa7a863 at 0:43:44.64, server packet 10684
- **Note:** no branch of the palm 553 / vine 564 search sends this; caveat: Jagex branch unknown (success lines also differ, e.g. 'You find a herb plant growing at the base of the palm')

#### M113. server message: `you need to be nearer the goal!`

- **Verdict:** probable, missing
- **Jagex:** `you need to be nearer the goal!` (type 0)
- **Upstream:** (nothing) (`P/authentic/minigames/gnomeball/GnomeBall.java:84`, `P/authentic/minigames/gnomeball/GnomeField.java:75`)
- **Proof:** 7 times in 7 recordings; R-f7921b02 at 0:02:01.26, server packet 652; R-0c72e609 at 0:00:55.00, server packet 431; R-fba89ccb at 0:01:57.80, server packet 584
- **Note:** shooting the ball away from the pitch (ZONE_OUTSIDE_KEEP) does nothing upstream. Caveat: position unknown; near zones send pass/throw/miss lines instead

#### M114. server message: `Some blue thread. Not enough to be worth taking.`

- **Verdict:** probable, missing
- **Jagex:** `Some blue thread. Not enough to be worth taking.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/MurderMystery.java:1221`)
- **Proof:** 3 times in 1 recording; R-f1e5e65a at 0:00:07.58, server packet 122
- **Note:** no take handler for blue thread 1202 (only dagger/pot blocked) and no ground spawn in upstream locs; default take just picks it up

#### M115. server message: `Without a pickaxe, you'll have to climb your way out.`

- **Verdict:** probable, missing
- **Jagex:** `Without a pickaxe, you'll have to climb your way out.` (type 0)
- **Upstream:** `You'll need a pickaxe to smash your way through these boulders.` (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:394 P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:448`)
- **Proof:** 3 times in 3 recordings; R-229810a3 at 0:08:07.62, server packet 2223; R-0fde36a8 at 0:19:38.22, server packet 4989; R-de87ae66 at 0:20:07.14, server packet 4892
- **Note:** no-pickaxe branch has no inside/outside split and no climb-out offer; caveat: Jagex line likely only on the inner side

#### M116. server message: `they sink`

- **Verdict:** probable, missing
- **Jagex:** `they sink` (type 0)
- **Upstream:** `you throw the rocks onto the swamp` (`P/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java:117 P/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java:118`)
- **Proof:** 2 times in 1 recording; R-83587341 at 0:23:41.68, server packet 5605
- **Note:** rocks on any swamp 754 tile always make the crossing; no sinking outcome; caveat: which swamp tile Jagex used is unknown

#### M117. server message: `you hear a creak as the panal moves`

- **Verdict:** probable, missing
- **Jagex:** `you hear a creak as the panal moves` (type 0)
- **Upstream:** `You twist the stone tile to one side` (`P/authentic/misc/RandomObjects.java:103 P/authentic/misc/RandomObjects.java:107`)
- **Proof:** 2 times in 2 recordings; R-f2e93250 at 0:16:06.66, server packet 4052; R-c52fe809 at 0:15:25.98, server packet 3981
- **Note:** no creak/panel line on stone tile 643; caveat: Grand Tree stage condition differs (upstream lets you down only when it's complete)

#### M118. server message: `@red@You just manage to crawl back through the gates...`

- **Verdict:** probable, missing
- **Jagex:** `@red@You just manage to crawl back through the gates...` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:89`, `P/authentic/quests/members/shilovillage/ShiloVillageObjects.java:149`)
- **Proof:** 1 times in 1 recording; R-8a007df5 at 1:48:44.00, server packet 26813
- **Note:** Rocks 719 path has no crawl-back line; upstream's similar '@red@You can barely manage to crawl back through the gates...' is only on gate 577

#### M119. server message: `@yel@Kittens: purrr...purrr`

- **Verdict:** probable, missing
- **Jagex:** `@yel@Kittens: purrr...purrr` (type 0)
- **Upstream:** (nothing) (`P/authentic/defaults/Ladders.java:276`, `P/authentic/defaults/Ladders.java:281`)
- **Proof:** 1 times in 1 recording; R-ac2be828 at 0:15:37.94, server packet 3507
- **Note:** Lumber-yard ladder 6 (60,2328) is a generic climb that only says 'You climb down the ladder'; no kitten line anywhere. May be an item/timed message, not the ladder

#### M120. server message: `The guards takes the plans from you.`

- **Verdict:** probable, missing
- **Jagex:** `The guards takes the plans from you.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:87 P/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java:91`)
- **Proof:** 1 times in 1 recording; R-36f7cd79 at 1:06:26.36, server packet 14588
- **Note:** stage>7/done: guard says 'we'll take those plans' but upstream neither takes them nor messages; caveat: player's stage assumed

#### M121. server message: `There is not enough material to craft anything else `

- **Verdict:** probable, missing
- **Jagex:** `There is not enough material to craft anything else ` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/shilovillage/ShiloVillageUtils.java:472`, `P/authentic/quests/members/shilovillage/ShiloVillageUtils.java:477`)
- **Proof:** 1 times in 1 recording; R-72bf1669 at 4:37:05.88, server packet 70852
- **Note:** Chisel on pommel has no 'not enough material' branch: always crafts beads ('You prepare the ivory pommel...') and removes the pommel; Jagex's condition (e.g. already crafted) unknown

#### M122. server message: `You feel quite ill.`

- **Verdict:** probable, missing
- **Jagex:** `You feel quite ill.` (type 0)
- **Upstream:** (nothing) (`P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:559`, `P/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java:560`)
- **Proof:** 1 times in 1 recording; R-3314d88d at 0:24:18.12, server packet 5802
- **Note:** Crude bed search: 'You search the flea infested rags..' plus notes or 'You cannot find anything else in here.'; no illness line. May belong to the rest/fleas sequence instead

#### M123. server message: `You need to talk to the dwarf first`

- **Verdict:** probable, missing
- **Jagex:** `You need to talk to the dwarf first` (type 3)
- **Upstream:** (nothing) (`P/authentic/quests/members/FishingContest.java:709`, `P/authentic/quests/members/FishingContest.java:719`, `P/authentic/quests/members/FishingContest.java:722`)
- **Proof:** 1 times in 1 recording; R-1ef4fe83 at 0:30:41.18, server packet 6673
- **Note:** Stairs 359 before quest done: a non-busy Mountain Dwarf within 25 starts dialogue, else silent; upstream never sends this; Jagex's exact condition (dwarf busy/absent or stage) unknown

#### M124. server message: `the player already has a ball`

- **Verdict:** probable, missing
- **Jagex:** `the player already has a ball` (type 0)
- **Upstream:** (nothing) (`P/authentic/minigames/gnomeball/GnomeBall.java:52`, `P/authentic/minigames/gnomeball/GnomeBall.java:60`, `P/authentic/minigames/gnomeball/GnomeBall.java:65`)
- **Proof:** 1 times in 1 recording; R-4ca7a819 at 0:01:39.86, server packet 676
- **Note:** Gnome ball on a player never checks whether the target already holds a ball; it always throws ('you throw the ball'). The context (sleeping bag) doesn't show the use-on-player action

#### M125. server message: `they can only carry one at a time`

- **Verdict:** probable, missing
- **Jagex:** `they can only carry one at a time` (type 0)
- **Upstream:** (nothing) (`P/authentic/minigames/gnomeball/GnomeBall.java:52`, `P/authentic/minigames/gnomeball/GnomeBall.java:60`)
- **Proof:** 1 times in 1 recording; R-4ca7a819 at 0:01:40.98, server packet 682
- **Note:** Second line of the same refusal; upstream's only one-ball limit is on picking up a ground ball ('you can only carry one ball at a time', :244)



## 5. Channel

The same words, sent another way: Jagex has an NPC say what upstream sends as a message, or the
player say what upstream gives the NPC.

#### C1. player dialogue: `that's unfortunate...but don't worry, i can sort you out`

- **Verdict:** clear, channel
- **Jagex:** `that's unfortunate...but don't worry, i can sort you out`
- **Upstream:** `that's unfortunate...but don't worry, i can sort you out (said by the engineer)` (`P/authentic/quests/members/DwarfCannon.java:206`, `P/authentic/quests/members/DwarfCannon.java:250`)
- **Proof:** 18 times in 13 recordings; R-6783c365 at 0:55:40.16, server packet 12668; R-ef8087e2 at 1:08:58.48, server packet 28617; R-7addfca2 at 0:03:59.52, server packet 1138
- **Note:** After 'i've lost my cannon' Jagex has the player say the engineer's line; upstream gives it to the engineer.

#### C2. server message: `Grip hands you a key`

- **Verdict:** clear, channel
- **Jagex:** `Grip hands you a key` (type 0)
- **Upstream:** `Grip hands you a key (said by the player)` (`P/authentic/quests/members/HerosQuest.java:111`, `P/authentic/quests/members/HerosQuest.java:149`)
- **Proof:** 10 times in 7 recordings; R-34c71b76 at 1:11:11.56, server packet 16696; R-4846db5a at 0:06:48.26, server packet 1615; R-7ad9ac7a at 0:27:17.08, server packet 6469
- **Note:** Jagex sends it as a server message; upstream has the player say it.

#### C3. NPC chat: `The guards grab you and rough you up a bit.`

- **Verdict:** clear, channel
- **Jagex:** `The guards grab you and rough you up a bit.`
- **Upstream:** `The guards grab you and rough you up a bit. (a QUEST message)` (`P/authentic/quests/members/touristtrap/TouristTrap.java:3134`)
- **Proof:** 4 times in 4 recordings; R-73c712cd at 1:25:00.72, server packet 18677; R-9c8c4007 at 0:34:35.46, server packet 7832; R-ded04e82 at 0:50:23.70, server packet 11496
- **Note:** Jagex has the mercenary say it; upstream sends it as a message.

#### C4. NPC chat: `You need a fishing level of 68 to enter`

- **Verdict:** clear, channel
- **Jagex:** `You need a fishing level of 68 to enter`
- **Upstream:** `You need a fishing level of 68 to enter (a GAME message)` (`P/authentic/defaults/DoorAction.java:659`)
- **Proof:** 3 times in 3 recordings; R-2690bf61 at 1:35:57.78, server packet 22296; R-149c91b4 at 1:10:42.84, server packet 17827; R-1e1a35c5 at 1:53:28.90, server packet 26378
- **Note:** Fishing Guild door; Jagex has the master fisher say it, upstream sends it as a message.

#### C5. player dialogue: `hmmm.. i did notice`

- **Verdict:** clear, channel
- **Jagex:** `hmmm.. i did notice`
- **Upstream:** `hmmm.. i did notice (said by Lundail)` (`P/authentic/minigames/mage_arena/Lundail.java:43`)
- **Proof:** 3 times in 3 recordings; R-c5369b90 at 0:18:35.00, server packet 4707; R-77f3254e at 0:00:22.12, server packet 169; R-3bbd5b41 at 0:03:50.76, server packet 891
- **Note:** Jagex has the player say it after Lundail's description; upstream gives it to Lundail.

#### C6. server message: `the Cannon engineer gives you another mould`

- **Verdict:** clear, channel
- **Jagex:** `the Cannon engineer gives you another mould` (type 0)
- **Upstream:** `the Cannon engineer gives you another mould (said by the player)` (`P/authentic/quests/members/DwarfCannon.java:123`)
- **Proof:** 1 times in 1 recording; R-6783c365 at 0:45:59.98, server packet 10457
- **Note:** Jagex sends it as a server message; upstream has the player say it.



## 6. Message type

Upstream's helpers fix the type byte of a server message: `Functions.mes` sends QUEST (3),
`RuneScript.mes`, `mes(npc, ...)` and `Player.message` send GAME (0), `playerServerMessage` sends
its argument (`S/plugins/Functions.java:173-205`, `S/plugins/RuneScript.java:213-233`,
`S/model/entity/player/Player.java:2350-2358`). In the 235 client the type decides the chat tab a
message is filed under.

**The finding behind most of this section:** 357 of the 389 authentic plugin files import `Functions.*` and send
their script messages through `Functions.mes`, so as QUEST, but Jagex sends almost all of those
lines as GAME. By helper, for the texts whose upstream literals all go through one helper:

| Upstream helper (type it sends) | Texts | Jagex sends GAME | Jagex sends QUEST | Jagex sends both | Jagex sends another |
|---|---|---|---|---|---|
| `mes (QUEST)` | 1,886 | 1,829 | 56 | 1 | 0 |
| `message (GAME)` | 1,862 | 1,696 | 155 | 11 | 0 |
| `playerServerMessage (QUEST)` | 173 | 1 | 169 | 3 | 0 |
| `mes (GAME)` | 83 | 83 | 0 | 0 | 0 |
| `mez (GAME)` | 8 | 7 | 1 | 0 | 0 |
| `sendMessage (GAME)` | 3 | 3 | 0 | 0 | 0 |
| `closeGenericObject (GAME)` | 2 | 2 | 0 | 0 | 0 |
| `openGenericObject (GAME)` | 2 | 2 | 0 | 0 | 0 |
| `sendMessage (INVENTORY)` | 2 | 0 | 0 | 0 | 2 |


So `Functions.mes` would agree with Jagex far more often sending GAME, as `RuneScript.mes` does;
the few QUEST lines Jagex does send would then be the differences to fix one by one. The
remaining differences are `player.message` lines Jagex sends as QUEST.

Reviewed one by one, where the type came up with a text:

#### Y1. server message: `Once you finish the tutorial, this lets you send messages to your friends`

- **Verdict:** clear, type
- **Jagex:** `Once you finish the tutorial, this lets you send messages to your friends` (type 1)
- **Upstream:** `@cya@Once you finish the tutorial, this lets you send messages to your friends` (`S/net/rsc/handlers/FriendHandler.java:160`)
- **Proof:** 2 times in 2 recordings; R-a8987ee4 at 0:03:56.30, server packet 921; R-b6f4df12 at 0:44:46.62, server packet 13142
- **Note:** Jagex sends it as message type 1 with no colour code; upstream as type 0 with @cya@ inline.



By rule, every server message:

Every server message whose exact upstream literal sits in a call with a known type was compared
(`DialogueReview`). These are not reviewed one by one; the verdict is a rule. *Clear*: Jagex sent
one type every time, every upstream literal of the text routes to one other type, and no literal of
it sits where its route is unknown. *Probable*: the types differ, but Jagex varied, a literal's
route is unknown, or upstream builds the text by concatenation. *Can't tell*: the types overlap.
The full listing, `~/projects/openrsc/fastrsc-data/authentic-report/message-types.tsv`,
has every difference with its upstream sites and proof, the clear ones numbered R1, R2, ... by
frequency, and the agreement counts at its head. The 25 most frequent clear ones are below and in
the TSV beside this file.

| Verdict | Jagex type | Upstream type | Upstream helper | Texts | Occurrences |
|---|---|---|---|---|---|
| clear | GAME (0) | QUEST (3) | mes | 1,828 | 33,150 |
| clear | QUEST (3) | GAME (0) | message | 153 | 23,012 |
| can't tell | GAME (0) | GAME (0) or QUEST (3) | mes, message | 63 | 8,446 |
| can't tell | QUEST (3) | GAME (0) or QUEST (3) | message, playerServerMessage | 8 | 6,495 |
| can't tell | GAME (0) and QUEST (3) | GAME (0) or QUEST (3) | mes, message, playerServerMessage | 2 | 4,685 |
| can't tell | GAME (0) and QUEST (3) | GAME (0) | message | 11 | 4,259 |
| can't tell | QUEST (3) | GAME (0) or QUEST (3) | mes, message | 5 | 3,454 |
| can't tell | GAME (0) | GAME (0) or QUEST (3) | message, playerServerMessage | 3 | 2,476 |
| can't tell | QUEST (3) | GAME (0) or QUEST (3) | mes, message, mez | 1 | 1,995 |
| probable | QUEST (3) | GAME (0) | message | 31 | 1,047 |
| probable | GAME (0) and QUEST (3) | GAME (0) | message | 1 | 499 |
| probable | QUEST (3) | GAME (0) | mes, message | 8 | 283 |
| can't tell | GAME (0) and QUEST (3) | QUEST (3) | playerServerMessage | 4 | 180 |
| probable | GAME (0) | QUEST (3) | mes | 37 | 146 |
| can't tell | GAME (0) and QUEST (3) | QUEST (3) | mes, playerServerMessage | 2 | 79 |
| can't tell | GAME (0) and QUEST (3) | GAME (0) | closeGenericObject, message | 1 | 52 |
| can't tell | GAME (0) | GAME (0) or QUEST (3) | mes | 3 | 40 |
| probable | GAME (0) | QUEST (3) | mes, playerServerMessage | 1 | 37 |
| can't tell | GAME (0) and QUEST (3) | GAME (0) | mes, message | 1 | 35 |
| can't tell | GAME (0) | GAME (0) or QUEST (3) | mes, message, multi | 3 | 32 |
| can't tell | GAME (0) and QUEST (3) | QUEST (3) | mes | 1 | 26 |
| can't tell | QUEST (3) | GAME (0) or QUEST (3) | message, mez | 1 | 21 |
| clear | GAME (0) | QUEST (3) | playerServerMessage | 1 | 20 |
| can't tell | GAME (0) | GAME (0) or QUEST (3) | mes, message, mez | 1 | 16 |
| clear | GAME (0) | QUEST (3) | mes, npcsay | 1 | 12 |
| clear | GAME (0) | QUEST (3) | mes, multi | 3 | 10 |
| clear | QUEST (3) | GAME (0) | mez | 1 | 10 |
| clear | GAME (0) | QUEST (3) | mes, say | 1 | 5 |
| clear | GAME (0) | QUEST (3) | mes, multi, npcsay, say | 1 | 3 |

The most frequent clear ones:

| # | Text | Jagex | Upstream | Site | Proof |
|---|---|---|---|---|---|
| R1 | `You jump over the wall` | QUEST (3) | GAME (0) | `P/authentic/skills/agility/BarbarianAgilityCourse.java:161` | 12,639 times in 26 recordings; R-99dbd882 at 0:00:50.20, server packet 266 |
| R2 | `you go through the gate` | QUEST (3) | GAME (0) | `P/authentic/defaults/DoorAction.java:1456` | 1,012 times in 304 recordings; R-a749b67c at 0:13:15.10, server packet 3210 |
| R3 | `You try to destroy the web...` | GAME (0) | QUEST (3) | `P/authentic/misc/CutWeb.java:36` | 770 times in 101 recordings; R-6caaa432 at 0:00:22.82, server packet 155 |
| R4 | `You skillfully balance across the hole` | QUEST (3) | GAME (0) | `P/authentic/skills/agility/AgilityShortcuts.java:324` | 618 times in 18 recordings; R-a4f173a7 at 0:00:34.54, server packet 345 |
| R5 | `Choose a type of armour to make` | QUEST (3) | GAME (0) | `P/authentic/skills/smithing/Smithing.java:459` | 612 times in 28 recordings; R-8b4c6a06 at 0:01:20.82, server packet 347 |
| R6 | `You go up the stairs` | QUEST (3) | GAME (0) | `P/authentic/defaults/Ladders.java:56` | 551 times in 216 recordings; R-a4f173a7 at 0:01:36.12, server packet 567 |
| R7 | `the gnome trys to tackle you` | QUEST (3) | GAME (0) | `S/model/entity/npc/NpcBehavior.java:306` | 525 times in 17 recordings; R-7a79521f at 0:05:32.18, server packet 1339 |
| R8 | `You go down the stairs` | QUEST (3) | GAME (0) | `P/authentic/quests/members/FishingContest.java:711` | 510 times in 203 recordings; R-a4f173a7 at 0:00:26.34, server packet 313 |
| R9 | `You climb up the netting` | QUEST (3) | GAME (0) | `P/authentic/skills/agility/BarbarianAgilityCourse.java:114` | 469 times in 11 recordings; R-99dbd882 at 0:00:37.00, server packet 202 |
| R10 | `You hack your way through the jungle.` | GAME (0) | QUEST (3) | `P/authentic/skills/woodcutting/WoodcutJungle.java:112` | 392 times in 37 recordings; R-e42860a8 at 0:39:06.52, server packet 8958 |
| R11 | `you tie one end of the rope around the tree` | GAME (0) | QUEST (3) | `P/authentic/quests/members/Waterfall_Quest.java:750` | 378 times in 96 recordings; R-ac9b8efe at 0:18:19.84, server packet 4435 |
| R12 | `You board the ship` | GAME (0) | QUEST (3) | `P/authentic/misc/RandomObjects.java:124` | 354 times in 135 recordings; R-aa863aba at 0:33:26.00, server packet 7885 |
| R13 | `you heat the steel bar into a liquid state` | GAME (0) | QUEST (3) | `P/authentic/skills/smithing/Smelting.java:99` | 345 times in 6 recordings; R-f7921b02 at 1:28:01.32, server packet 22206 |
| R14 | `and pour it into your cannon ball mould` | GAME (0) | QUEST (3) | `P/authentic/skills/smithing/Smelting.java:101` | 345 times in 6 recordings; R-f7921b02 at 1:28:03.22, server packet 22214 |
| R15 | `you then leave it to cool for a short while` | GAME (0) | QUEST (3) | `P/authentic/skills/smithing/Smelting.java:103` | 345 times in 6 recordings; R-f7921b02 at 1:28:05.10, server packet 22221 |
| R16 | `you attempt to tackle the gnome` | GAME (0) | QUEST (3) | `P/authentic/minigames/gnomeball/GnomeNpcs.java:305` | 338 times in 16 recordings; R-7a79521f at 0:06:30.48, server packet 1541 |
| R17 | `You squeeze through the pipe` | QUEST (3) | GAME (0) | `P/authentic/skills/agility/AgilityShortcuts.java:386` | 322 times in 27 recordings; R-a4f173a7 at 0:05:43.46, server packet 1519 |
| R18 | `What sort of armour do you want to make?` | QUEST (3) | GAME (0) | `P/authentic/skills/smithing/Smithing.java:656` | 314 times in 16 recordings; R-8b4c6a06 at 0:03:26.16, server packet 819 |
| R19 | `You climb up the cliff` | QUEST (3) | GAME (0) | `P/authentic/skills/agility/WildernessAgilityCourse.java:174` | 293 times in 7 recordings; R-2222a54d at 0:08:12.00, server packet 2124 |
| R20 | `what sort of certificate do you wish to trade in?` | QUEST (3) | GAME (0) | `P/authentic/npcs/Certer.java:192` | 288 times in 33 recordings; R-dc1a1dc2 at 2:53:24.34, server packet 49533 |
| R21 | `You pay 30 gold` | GAME (0) | QUEST (3) | `P/authentic/npcs/ardougne/east/CaptainBarnaby.java:47` | 275 times in 115 recordings; R-aa863aba at 0:33:24.04, server packet 7877 |
| R22 | `How many certificates do you wish to trade in?` | QUEST (3) | GAME (0) | `P/authentic/npcs/Certer.java:204` | 274 times in 28 recordings; R-dc1a1dc2 at 2:53:27.50, server packet 49545 |
| R23 | `What sort of shield do you want to make?` | QUEST (3) | GAME (0) | `P/authentic/skills/smithing/Smithing.java:647` | 269 times in 17 recordings; R-8b4c6a06 at 0:03:02.14, server packet 727 |
| R24 | `you tie the other end into a loop` | GAME (0) | QUEST (3) | `P/authentic/quests/members/Waterfall_Quest.java:752` | 259 times in 96 recordings; R-ac9b8efe at 0:18:21.72, server packet 4442 |
| R25 | `and throw it towards the other dead tree` | GAME (0) | QUEST (3) | `P/authentic/quests/members/Waterfall_Quest.java:754` | 259 times in 96 recordings; R-ac9b8efe at 0:18:23.60, server packet 4450 |


## 7. Gameplay

#### G1. Kill experience: the NPC's level counts magic and prayer

- **Verdict:** clear, gameplay
- **Jagex:** The combat experience of a kill is `2 * level + 20` per combat skill share, the NPC's level being `floor((2 * (att + str) + 2 * def + hits) / 7)`.
- **Upstream:** The level adds '(prayer + magic) / 8' for the NPC's prayer and magic, which stay at their minimum of 1, so 0.25: 'floor((2 * (att + str) + 2 * def + hits) / 7 + 0.25)'. Whenever the fraction is 0.75 or more the level is one higher, and every combat skill gets 2 more experience per kill. (`S/util/rsc/Formulae.java:400-416`, `S/util/rsc/Formulae.java:424-444`, `S/util/rsc/Formulae.java:236-242`, `S/model/entity/npc/Npc.java:669`)
- **Proof:** Gunthor the Brave (NPC 78): 12,499 kills in 2 recordings; R-4424de6a at 0:53:06.70, server packet 12325. Dark Warrior (NPC 199): 6,761 kills in 13 recordings; R-085a0837 at 0:11:44.52, server packet 3076. Bandit (NPC 234): 1,771 kills in 3 recordings; R-4072fca1 at 0:20:47.20, server packet 4831. Black Unicorn (NPC 296): 389 kills in 10 recordings; R-4072fca1 at 2:54:41.44, server packet 37819. skeleton (NPC 45): 221 kills in 21 recordings; R-b1a71d24 at 2:57:31.84, server packet 40335. Black Knight (NPC 66): 100 kills in 48 recordings; R-aa2b342d at 0:28:25.78, server packet 6411. Unicorn (NPC 0): 83 kills in 34 recordings; R-43ceb87d at 0:20:02.82, server packet 4585. Imp (NPC 114): 76 kills in 39 recordings; R-f45ceaf3 at 0:27:42.38, server packet 5922. Black Knight (NPC 189): 50 kills in 12 recordings; R-0bbdd53b at 1:15:51.06, server packet 17456. Rat (NPC 29): 37 kills in 21 recordings; R-1ef4fe83 at 1:34:08.80, server packet 21447. White Knight (NPC 102): 27 kills in 12 recordings; R-ef8087e2 at 1:50:42.68, server packet 41903. Jailer (NPC 265): 27 kills in 8 recordings; R-0494d0d8 at 0:03:40.70, server packet 1091. Ice spider (NPC 263): 14 kills in 6 recordings; R-de00bb67 at 0:47:17.44, server packet 10548. Shadow Warrior (NPC 787): 11 kills in 3 recordings; R-9e317f50 at 0:08:08.32, server packet 2411. skeleton (NPC 179): 10 kills in 3 recordings; R-b1a71d24 at 2:58:23.40, server packet 40583. Highwayman (NPC 89): 9 kills in 6 recordings; R-5f82ad00 at 0:37:01.88, server packet 9164. Knight (NPC 322): 9 kills in 2 recordings; R-afece1d1 at 0:01:01.72, server packet 505. Bandit (NPC 232): 7 kills in 2 recordings; R-4072fca1 at 0:11:48.74, server packet 2719. Black Knight titan (NPC 401): 7 kills in 4 recordings; R-878dc239 at 0:43:58.32, server packet 9888. Bouncer (NPC 388): 3 kills in 3 recordings; R-989f5bd3 at 1:29:22.96, server packet 19998. khazard warlord (NPC 410): 3 kills in 3 recordings; R-c2178128 at 0:08:21.38, server packet 2090
- **Note:** Upstream's own comment gives the OG formula without the term (S/util/rsc/Formulae.java:425). Over all 168,349 kills seen, Jagex's experience is `2 * level + 20` with the level computed without it for 168,307 (the rest are quest NPCs and stage-dependent forms); upstream's formula gives Jagex's value for 142,092. 21 NPC types are affected, 22,114 kills, among them the Dark Warrior (6,761 kills: Jagex 62, upstream 64), the bandit (1,771: 78 against 80), Gunthor the Brave (12,499: 94 against 96, also hit by the next entry), the black unicorn, skeleton 45, the black and white knights, the unicorn and the imp.

#### G2. Kill experience: a sole killer loses 1 to floating point

- **Verdict:** clear, gameplay
- **Jagex:** A player who dealt all of an NPC's hits gets the whole combat experience: the giant gives 94 per skill share.
- **Upstream:** '(int) (((double) totalCombatXP / (double) getDef().hits) * (double) damageDoneByPlayer)': for a player who did all of the NPC's hits in damage the quotient and product are not exact in floating point, and the cast truncates 94 to 93. (`S/model/entity/npc/Npc.java:731`)
- **Proof:** Gunthor the Brave (NPC 78): 12,499 kills in 2 recordings; R-4424de6a at 0:53:06.70, server packet 12325. Giant (NPC 61): 2,013 kills in 32 recordings; R-19351951 at 0:01:07.74, server packet 280. Fire Giant (NPC 344): 2,012 kills in 496 recordings; R-05599fae at 1:21:34.06, server packet 18841. Shadow spider (NPC 343): 61 kills in 27 recordings; R-ac9b8efe at 1:30:38.88, server packet 22333. Hero (NPC 324): 5 kills in 4 recordings; R-c39f5b22 at 1:59:18.50, server packet 28696 (session 1). Black Dragon (NPC 291): 4 kills in 2 recordings; R-521ab032 at 0:08:52.84, server packet 2268. Doomion (NPC 646): 3 kills in 3 recordings; R-911b376e at 0:12:52.32, server packet 2968. Dragon (NPC 196): 3 kills in 3 recordings; R-b1a71d24 at 6:23:13.08, server packet 89516
- **Note:** 8 NPC types, 16,600 kills lose 1 experience per skill: the giant (2,013 kills: Jagex 94, upstream 93), the fire giant (2,012: 238 against 237), Gunthor the Brave (12,499), the shadow spider, hero, black dragon, Doomion and dragon. Multiplying before dividing, or rounding, gives Jagex's value.

#### G3. Gerrant's fishing shop: stock sensitivity 2, not 3

- **Verdict:** clear, gameplay
- **Jagex:** Gerrant's fishing shop (Port Sarim) opens with stock sensitivity 2.
- **Upstream:** Stock sensitivity 3: 'new Shop(false, 12000, 100, 70, 3, ...)'. (`P/authentic/npcs/portsarim/GerrantsFishingGear.java:20`)
- **Proof:** 136 packets in 41 recordings; R-b1a71d24 at 2:07:06.02, server packet 28586; R-34c71b76 at 0:10:46.86, server packet 2569; R-4846db5a at 0:01:49.16, server packet 477
- **Note:** The sensitivity is how far a price moves per item over or under the base stock, so upstream's prices move half as fast again as Jagex's.

#### G4. Helemos's shop is a general store

- **Verdict:** clear, gameplay
- **Jagex:** Helemos's shop (Heroes' Guild) opens as a general store (general flag 1), with the dragon axe at base stock 1.
- **Upstream:** A specialist shop: 'new Shop(false, 60000, 100, 55, 3, new Item(ItemId.DRAGON_AXE.id(), 1))'. (`P/authentic/npcs/taverly/HelemosShop.java:17`)
- **Proof:** 11 packets in 8 recordings; R-4846db5a at 0:37:51.40, server packet 8895; R-0695eb1d at 0:44:51.92, server packet 10050; R-ad998784 at 0:00:19.64, server packet 185
- **Note:** As a general store Jagex's Helemos buys any item.

#### G5. The Dwarven Mine shop buys at 30%, not 40%

- **Verdict:** clear, gameplay
- **Jagex:** The Dwarven Mine general store opens with sell modifier 30.
- **Upstream:** Sell modifier 40: the Dwarven Mine shop is 'new Shop(true, 12400, 130, 40, 3, ...)'. (`P/authentic/npcs/GeneralStore.java:26`)
- **Proof:** 6 packets in 2 recordings; R-6a61b64f at 0:29:18.22, server packet 7498; R-885e9ef7 at 0:00:31.88, server packet 328
- **Note:** The two one-item sales seen there paid what a modifier of 30 gives (18 coins for a bronze chain mail body, 50 for an iron square shield) where upstream pays 24 and 67.

#### G6. The Chamber Guardian's shop: not a general store, staffs in another order

- **Verdict:** clear, gameplay
- **Jagex:** The Chamber Guardian's shop (Mage Arena) is not a general store, and lists the staffs of Saradomin, Guthix, Zamorak in that order.
- **Upstream:** A general store, staffs in the order Zamorak, Saradomin, Guthix: 'new Shop(true, 60000 * 5, 100, 60, 2, ...)'. (`P/authentic/minigames/mage_arena/Chamber_Guardian.java:19-20`)
- **Proof:** general store: Jagex false, upstream true: 15 packets in 4 recordings; R-3bbd5b41 at 0:29:34.06, server packet 8561; R-e425ceaa at 0:02:15.98, server packet 554; R-603b8069 at 0:18:44.66, server packet 6256. item order: Jagex [1218, 1217, 1216], upstream [1216, 1218, 1217]: 15 packets in 4 recordings; R-3bbd5b41 at 0:29:34.06, server packet 8561; R-e425ceaa at 0:02:15.98, server packet 554; R-603b8069 at 0:18:44.66, server packet 6256

#### G7. Waterfall Quest: the rope throw can miss

- **Verdict:** clear, gameplay
- **Jagex:** Using a rope on the dead trees can fail.
- **Upstream:** The rope always loops round the tree: no failure branch. (`P/authentic/quests/members/Waterfall_Quest.java:747-778`)
- **Proof:** `the rope missis the tree`: 8 times in 7 recordings; R-ac9b8efe at 0:18:25.50, server packet 4458; R-41649b63 at 0:35:06.10, server packet 8203; R-f3f4ec12 at 0:07:18.14, server packet 2185. `the strong current pulls you down the waterfall`: 8 times in 1 recording; R-bf4fdb54 at 1:59:44.50, server packet 30270
- **Note:** Jagex's throw at the dead trees (462, 463) can miss and wash the player down the waterfall; the texts are the missing entries 'the rope missis the tree', 'maybe you should try again!', 'but your can't hold onto the rope', 'the strong current pulls you down the waterfall', 'you are washed downstream'. A success rate needs statistics; this entry is only that the branch exists.

#### G8. Temple of Ikov: the guardians keep the Staff of Armadyl

- **Verdict:** clear, gameplay
- **Jagex:** A guardian of Armadyl about four tiles or nearer keeps the staff: 'That is not thine to take', then an attack. A player who has sided with the guardians or finished the quest is told 'I shouldn't steal this' wherever the staff lies, and one holding a staff beside the guardians 'I already have one of those'.
- **Upstream:** The staff is always taken as any ground item: the take check calls ifnearvisnpc on the game thread, which throws for want of a script context; the throw counts as not blocking, so the default take runs, and the plugin's own take, with its refusals and the guardian, never runs. (`P/authentic/quests/members/TempleOfIkov.java:542-547`, `P/authentic/quests/members/TempleOfIkov.java:569-583`, `S/plugins/Functions.java:630`, `S/plugins/handler/PluginHandler.java:209-222`)
- **Proof:** `That is not thine to take`: 28 times in 3 recordings; R-6218d9f9 at 0:38:12.86, server packet 9490 (session 1); R-2f272af3 at 0:29:52.26, server packet 7117; R-3bbd5b41 at 1:14:11.46, server packet 19032. `I shouldn't steal this`: 23 times in 4 recordings; R-6218d9f9 at 1:41:08.20, server packet 25514 (session 1); R-160e5fcc at 0:37:35.82, server packet 9675; R-cfefbb27 at 0:40:40.58, server packet 9441. `I already have one of those`: 3 times in 1 recording; R-6218d9f9 at 0:56:44.02, server packet 14317 (session 1)
- **Note:** docs/upstream-bugs.md U152. Followed click by click (each NPC placed from its coordinates packets), the six recordings with these lines hold 70 clicks on the staff. Upstream's code, once its check runs, matches them but in one case. At the temple both refusals come with guardians 1 to 4 tiles from the staff and no guardian line ('I shouldn't steal this' 10 times in 4 recordings, 'I already have one of those' 3 times in 1), so each comes before the guardian's; 'That is not thine to take' comes with a guardian about four tiles or nearer (28 times in 3), 15 times followed by 'You are under attack!'; the staff goes into the pack with no guardian nearer than about four (5 times at the temple in 3 recordings, 3 times elsewhere). The one case upstream's intended code would still get wrong, as it refuses only beside a guardian: in recording R-de089340, from 0:49:08.68 (server packet 11112) to 0:51:38.38 (server packet 11668), a player who has sided with the guardians drops the staff in Lucien's house, far from any guardian, and each of 12 takes is answered 'I shouldn't steal this'. Blocking at quest stage 2, -1 or -2 before the guardian test gives that. No recording shows a player holding a staff away from the guardians, or one at stage 2 or done who also holds one (which refusal comes first). The positions are read at the click, a tick or more before the take, so the radius is not resolved closer than about a tile. fastrsc follows Jagex here (design §2, U152): the check runs, and blocks at stage 2 or done wherever the staff lies.

#### G9. Tourist Trap: the amulet holding Ana refuses before its menu

- **Verdict:** clear, gameplay
- **Jagex:** Rubbing the amulet holding Ana refuses at once, with no menu: her two lines two ticks apart, as game messages.
- **Upstream:** Rubbing a dragonstone amulet says 'You rub the amulet', asks 'Where would you like to teleport to?' and opens the menu of five places; only once a place is chosen is a player holding Ana refused, with her two lines as quest messages three ticks apart. (`P/authentic/misc/DragonstoneAmulet.java:34`, `P/authentic/misc/DragonstoneAmulet.java:45-48`, `P/authentic/misc/DragonstoneAmulet.java:59-64`)
- **Proof:** see the note
- **Note:** In R-ded04e82 the rub holding Ana opens no menu: 'You can't teleport while holding Ana,' comes the tick after 'You rub the amulet' (server packet 62973), at 4:23:27.00, server packet 62976, and 'It's just too difficult to concentrate.' two ticks after it (server packet 62981), both game messages; the same at 5:40:45.26, server packet 81800. No charge is used. The archives' other 372 rubs, none holding Ana, show the menu. No throw here, so upstream's stays (the user's rule, 2026-11-16; the lead's decision).

#### G10. Digsite: the trowel's dig line is a game message, its result five ticks on

- **Verdict:** clear, gameplay
- **Jagex:** The dig line is a game message, and the result comes five ticks after it.
- **Upstream:** 'You dig with the trowel...' is a quest message (mes), and the result comes three ticks after it (delay(3)). (`P/authentic/quests/members/digsite/DigsiteDigAreas.java:203-204`)
- **Proof:** see the note
- **Note:** All 51 trowel digs in the archives (4 recordings) send 'You dig with the trowel...' as a game message (type 0), and the result comes five ticks after it in 50 of them (four in the other): R-d9a5ec58 at 0:49:41.88, server packet 12039 ('You find nothing of interest', five ticks after the dig line at server packet 12027); R-5d73fb94 at 0:13:46.60, server packet 3013 ('You find nothing', after the dig line at server packet 3001). No throw here, so upstream's stays (the user's rule, 2026-11-16; the lead's decision).

#### G11. Attacked mid-conversation: the attacker speaks the rest of the dialogue

- **Verdict:** clear, gameplay
- **Jagex:** After the player's menu answer, the NPC attacking the player says the talking NPC's remaining lines.
- **Upstream:** A conversation whose player is attacked goes on with its own NPC: every later npcsay names the script's NPC, so the talking NPC says its remaining lines, after a menu answer too; the attack only releases it (resetAll) and makes the attacker the player's interacting NPC, which no script reads for the speaker. (`S/model/entity/Mob.java:767`, `S/model/entity/Mob.java:806-809`, `S/plugins/Functions.java:657-678`, `P/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java:95`, `P/authentic/quests/members/MurderMystery.java:920`, `P/authentic/quests/members/DwarfCannon.java:269`)
- **Proof:** see the note
- **Note:** In all 20 of the archives' conversations where the player, attacked mid-conversation, answered a menu and the talking NPC had a line to follow, the attacker sent it: R-72bf1669 at 0:02:19.20, server packet 863 (Mosol's 'I am Mosol Rei, a jungle warrior. ' from NPC 382, the UndeadOne being fought); R-00fc0b6c at 3:40:37.46, server packet 54711 (the Poison Salesman's 'Well, Peter Potters Patented Multi Purpose Poison' from NPC 3474, the Highwayman); R-149c91b4 at 0:56:36.48, server packet 14520 (the Dwarf commander's 'ok then, we'll have find someone else' from NPC 1919, the Giant bat). Before the answer the talking NPC still speaks its own lines, and the menu still opens. No throw here, so upstream's stays (the user's rule, 2026-11-16; the lead's decision).



Checked and agreeing, so not entries:

- **Shops** (`Shops`): 89 of the 93 distinct shops seen (by the NPC talked to and the base items)
  match their upstream definition in general flag, sell and buy modifiers, stock sensitivity,
  items, order and base stock. 1,172 of the 1,174 one-item trades cost or paid what upstream's
  price formula gives for that item at that stock (`S/model/Shop.java:213-224`, `:259-273`,
  `:329-357`); the other two are the Dwarven Mine sell modifier above.
- **Experience per action** (`Experience`): every (skill, item gained or lost) pair seen at least
  three times that an upstream definition names agrees: 163 pairs, 65,208 gains (woodcutting,
  mining, fishing, cooking, smelting, crafting, herblaw, fletching). Pickpocketing and stall
  thieving give the experience of upstream's `Pickpocket` and `Stall` tables
  (`P/authentic/skills/thieving/Thieving.java:723-844`), the workman none in both. Experience
  written in plugin code elsewhere was not compared (§10).
- **Kill experience** agrees for all but the NPCs of the two entries above: the formula without
  the magic-and-prayer term and the truncation gives Jagex's value for 168,307 of 168,349 kills.
- **Timing:** the gathering latencies (woodcutting, mining, prospecting, fishing, pickpocketing)
  and both combat rhythms match upstream's delays (`docs/authentic-replays.md` §7.2); fly fishing
  at 3 ticks in three recordings from two nights is a lead, not a rule.

## 8. Candidates that dropped out

- **Upstream sends exactly Jagex's text there** (53): `You fill the vial from the fountain` (Item and scenery names are lower-cased: identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `@red@join us...join us...embrace the mysery` (Underground Pass ambient line, exact; its colour travels inline (P6)); `@red@iban will save you....he'll save us all` (Underground Pass ambient line, exact; its colour travels inline (P6)); `Gold bar` (A certer's option; upstream's certer table has it verbatim); `Steel bar` (A certer's option; upstream's certer table has it verbatim); `good day to you sir` (Gnome banker and gem trader; upstream's male message file has it); `Raw bass` (A certer's option; upstream's certer table has it verbatim); `Raw shark` (A certer's option; upstream's certer table has it verbatim); `You spin the sheeps wool into a nice ball of wool` (Literal pieces (verb, "sheeps wool", "nice ball of wool") give identical text; GAME on both); `Coal` (A certer's option; upstream's certer table has it verbatim); `Your defence has been reduced by the spell!` (String.format with 'defence' for Claws of Guthix on a player gives the exact text. Caveat: if the source was Curse/Vulnerability upstream says 'Your defense has been reduced by a curse spell!' (:1569)); `You fill the bucket from the sink` ("Bucket"/"Sink" are lower-cased: identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `Raw swordfish` (A certer's option; upstream's certer table has it verbatim); `@red@I see you adventurer...you can't hide` (Underground Pass ambient line, exact; its colour travels inline (P6)); `@red@Death is only the beginning` (Underground Pass ambient line, exact; its colour travels inline (P6)); `Hello young man` (Grandpa Jack; upstream's male message file has it); `Raw lobster` (A certer's option; upstream's certer table has it verbatim); `@red@Come taste the pleasure of evil` (Underground Pass ambient line, exact; its colour travels inline (P6)); `@yel@goal 2` (showScoreWindow sends "@yel@goal" + " " + goalNum; the 2nd goal gives exactly "@yel@goal 2" (the classifier missed the int concatenation)); `..some ceramic remains` ('..some ' + item 1169 name 'ceramic remains' is exact (channel differs: upstream mes() QUEST, Jagex GAME)); `@yel@goal 3` (showScoreWindow sends "@yel@goal" + " " + goalNum; the 3rd goal gives exactly "@yel@goal 3"); `@yel@goal 5% %Well Done% %@red@Agility Bonus` (For goalNum 5 upstream appends "% %Well Done% %@red@Agility Bonus" (:235) to "@yel@goal 5": byte-identical to Jagex); `You fill the bucket from the well` ("Bucket"/"Well" are lower-cased: identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `@yel@goal 4` (showScoreWindow sends "@yel@goal" + " " + goalNum; the 4th goal gives exactly "@yel@goal 4"); `..an Old boot` ('..an ' + item 1155 name 'Old boot' is exact (channel differs: upstream mes() QUEST, Jagex GAME)); `Well Ma'am, ` (The "How do I get in here?" reply uses key LegendsQuestGuildGuardHowDoIGetInHereWell = "Well Ma'am,&nbsp;" for female players; getText turns &nbsp; into a space, giving exactly "Well Ma'am, ". (Classifier compared it to a different key.)); `You eat the pineapple ring` (The generic branch lower-cases "Pineapple ring": identical bytes, QUEST on both); `You fill the bucket from the fountain` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You fill the jug from the sink` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You fill the bowl from the fountain` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `..a broken arrow` ('..a ' + item 1165 name 'broken arrow'; note upstream mes() sends QUEST, Jagex sent GAME); `..some Broken glass` ('..some ' + item 1170 name 'Broken glass'; upstream mes() QUEST vs Jagex GAME); `..some buttons` ('..some ' + item 1166 name 'buttons'; upstream mes() QUEST vs Jagex GAME); `..a broken staff` ('..a ' + item 1167 name 'broken staff'; upstream mes() QUEST vs Jagex GAME); `You eat the chocolate bar` (The generic branch lower-cases "Chocolate Bar": identical bytes, QUEST on both); `You fill the vial from the sink` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `i have a cat..look!` (Upstream appends '!' on path 1); `You eat the toad crunchies` (Both ids are named "Toad crunchies", lower-cased: identical bytes, QUEST on both); `You fill the bowl from the sink` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You steal a piece of silver` ("piece of " + lower-cased "Silver": identical bytes, GAME on both); `You fill the jug from the fountain` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You give Thrander a Steel plate mail body` (steel name is recapitalised, giving exactly Jagex's text); `Thrander gives you a Steel plate mail top` (steel name is recapitalised, giving exactly Jagex's text); `Your magic has been reduced by the spell!` (String.format('Your %s has been reduced by the spell!', 'magic') for Flames of Zamorak on a player gives exactly Jagex's text); `You make the flax into a bow string` (Literal pieces give identical text; GAME on both); `You eat the spice crunchies` (Lower-cased "Spice crunchies": identical bytes, QUEST on both); `You eat the worm crunchies` (Lower-cased "Worm crunchies": identical bytes, QUEST on both); `You give Thrander a black plate mail body` (Lower-cased "Black Plate Mail Body" after "a": identical bytes, GAME on both); `You steal a piece of silk` ("piece of " + "silk": identical bytes, GAME on both); `You poison a rune spear.` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You poison a steel spear.` (Identical bytes. Type differs: upstream player.message is GAME, Jagex QUEST); `You give Thrander a Steel plate mail top` (steel name is recapitalised, giving exactly Jagex's text); `Thrander gives you a Steel plate mail body` (steel name is recapitalised, giving exactly Jagex's text)


## 9. Method and limits

- **Finding candidates.** `Dialogue` collects every distinct text of the five kinds and classes it
  against every string literal in upstream (§7.1 of `docs/authentic-replays.md`). `Sources` then
  reads upstream's Java as call sites: each literal with the text call it is an argument of and the
  channel and type that call sends, concatenations and `String.format`s as shapes with holes, the
  message files and the certers' table. `DialogueReview` writes, for every text not matched
  verbatim, what upstream's call sites say about it and what the player was doing (`Context`: the
  last client action with its target's name, the last NPC to speak, the menu option chosen).
- **Exact matches that prove nothing.** A text matched only by a literal in a custom plugin, an
  admin command or the 115 generator's word list, or only by an item or NPC name, does not show
  that the authentic code path sends it; those were reviewed like the near matches. One such:
  Jagex's player says "That's right" in Biohazard where upstream's line is "That's right.", hidden
  by a custom plugin's "That's right".
- **Exact matches on another path.** 560 texts have an exact upstream literal and also a variant
  differing only in case, spacing or punctuation in another authentic handler; the code path taken
  may be the variant's. They were triaged, not reviewed one by one: an NPC line or menu whose
  speaker's NPC the exact literal's file handles (1,040 of 1,259 with an NPC) was taken as on the
  exact path, and the server messages were checked against the action before them. Two turned out
  to be on the variant's path: burying ordinary bones (161,238 times, the most frequent text entry)
  and the keyed doors.
- **Reviewing.** Every near, template-near, missing and unverified template text was traced to the
  upstream handler its context points to (the object, NPC or item id), the code read, and the bytes
  upstream sends there compared. The near matches and the channel differences were reviewed by the
  author of this report; the rest by review agents briefed with the same evidence, each verdict
  with its references and note, and spot-checked.
- **Limits.** The recordings are ten weeks of 2018: content Jagex changed earlier, or never
  recorded, is not covered. A text seen once is cited as seen once. A "missing" message means
  upstream's handler for that context sends nothing; the context comes from the last client action
  within 30 seconds and is occasionally unrelated, which is why some are probable. NPC chat
  includes NPCs talking to other players.

## 10. Next round

- **Gameplay that needs statistics**, from `docs/authentic-replays.md` §6 and §8 item 4: drop
  tables and respawn times (the bot sessions hold tens of thousands of kills of one NPC type),
  gathering and thieving success rates, hit chance and damage, fatigue per action, ground-item
  lifetimes, NPC roaming and retreat. Each needs its sample size and a test before it can be an
  entry. The missing failure branches of §4 (the Waterfall rope, the jungle map, the tall reeds,
  the gnome ball pass) are where a rate is known to differ, being zero upstream.
- **Experience written in plugin code** rather than definitions (agility obstacles, pickpocketing,
  bone burying, spells, quest rewards) is listed by message in `experience.md` (§0, full
  outputs) but was compared only where §7 says.
- **Template matches made by another handler.** A text the old classifier accepted because some
  shape matches it was not reviewed unless the shape came from another file. The workman's loot
  (§4) shows the gap: it matched the stall-thieving line. Checking each shape's handler against the
  text's context would find more of these.
- **The reverse direction.** This report starts from what Jagex sent. Messages upstream sends
  where Jagex sends nothing (its empty message after the Shantay jail door,
  `P/authentic/defaults/DoorAction.java:274`, say) need a corpus of upstream's own output for the
  same actions, which the record/replay harness can produce.
- **Dialogue order:** consecutive lines of one conversation against the order of the literals in
  the plugin's control flow.
- **The message types** decided by rule (§6): the probable and can't-tell ones by hand, and the
  QUEST lines Jagex does send through what upstream has as `mes`.
- **The archives' 98 packed files** (zip, 7z, tar.gz; `docs/authentic-replays.md` §2.1), not read
  yet.

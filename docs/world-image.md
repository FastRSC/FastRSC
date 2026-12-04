# The world image

Everything a world loads before any player connects: the config, the definitions, the landscape with
its base collision, the spawns, the quest list and the NPC drop tables. Module `world`, packages
`fastrsc.world.*`. Upstream references are `File.java:line` at `273e630b6`, in `server/src`.

## What is built, and from what

`ConfSettings` reads the `.conf` files, `ConfigParser` turns them into a `ServerConfig`, and
`WorldImage.build(serverDir, config)` loads the rest in `Server.start`'s order (`Server.java:403-422`):

| Part | Upstream | fastrsc |
|---|---|---|
| Settings | `YMLReader`, `ServerConfiguration.initConfig` (`ServerConfiguration.java:376-762`) | `ConfSettings`, `ConfigParser`, `ServerConfig` |
| Definitions | `EntityHandler.load` (`EntityHandler.java:156-224`) | `DefinitionLoader`, `Definitions` |
| Landscape | `WorldLoader.loadWorld` (`WorldLoader.java:452-556`) | `LandscapeLoader`, `JagArchive`, `TileStore` |
| Spawns and collision | `WorldPopulator.populateWorld` (`WorldPopulator.java:45-186`), `World.registerGameObject` (`World.java:489-570`) | `LocLoader`, `Population` |
| Quests | `PluginHandler.initPlugins` (`PluginHandler.java:70-82`), `World.registerQuest` (`World.java:701-718`) | `QuestList`, from a committed table |
| Drop tables | `NpcDrops.load` (`constants/NpcDrops.java:46-68`), from `World.load` (`World.java:418`) | `NpcDrops`, from a committed table |

The JSON files are read with `org.json` 20190722 and the bzip2 maps with `commons-compress` 1.18,
the versions in upstream's `server/lib`, so number coercion and stream edge cases come for free. The
XML definitions are read by `DefsXml`, which reproduces what XStream 1.4.18 does with them (see below).

**Realms.** `ImageKey` holds the settings the loaders read. Worlds whose configs agree on all of them
share one image, read only. Of the six configs: Preservation and Uranium share one; Cabbage and
Coleslaw share one; OpenPK and 2001scape each have their own.

## Layout

**Config.** `ServerConfig` is a record of eleven section records (`Database`, `Game`, `Client`,
`Retro`, `Custom`, `Party`, `Discord`, `Bank`, `Kills`, `Checks`, `Events`), one per block of
`initConfig`. There is one component per field upstream assigns, named after the field, so 307
components and the config file's name. No record has more than 93 parameter slots, well under the
JVM's 255. Fields no key sets (`DEBUG`, `CONFIG_DIR`, the message prefixes, and so on) are not there.

**Definitions.** One record type per upstream definition class, with components named after
upstream's fields. Items and NPCs are lists in load order; the id maps are lookups.

**Tiles.** `Landscape` is region-indirect:

- Per region (21 × 84 regions of 48 × 48 tiles): the index of its first cell, or -1 for a region
  upstream never makes. A region upstream never makes reads as one made fresh: fully blocked
  (`0x70`), everything else zero.
- A *shared* region, one that upstream collapsed to a single `TileValue` (`Region.java:270-283`), has
  one cell, and all 2,304 of its tiles answer from it.
- Any other region has 2,304 cells, at `(x % 48) * 48 + y % 48`, the index upstream uses.
- Per cell, the eight fields of `TileValue`, in flat arrays:
  - `traversalMask` (`byte[]`);
  - `projectileAllowed` and `originalProjectileAllowed`, as two bits of a `byte[]`;
  - `overlay`, `elevation` and the horizontal and vertical wall ids (`byte[]`);
  - the diagonal wall id (`short[]`).

The coordinate space is upstream's, 1008 × 4032. Plane `p` is the band of rows from `p × 944`. Regions
do not line up with planes (944 is not a multiple of 48), so region row 19, for one, holds the end of
plane 0 and the start of plane 1. A shared region can therefore share across a plane boundary, which
is why there is one coordinate space here and not an array per plane. Packed coordinates are
`y << 10 | x` (`WorldArea.pack`).

**Spawns.** Each spawn list is a list of records in upstream's order:

- every scenery and boundary location read;
- the objects standing after registration;
- every NPC location read;
- the NPCs registered, by index;
- every ground item location read;
- the ground items placed.

The scenery-id-per-tile map is sorted `int` arrays.

**Overlays.** Only `traversalMask` and `projectileAllowed` change after boot: `World.java:194,
524-566, 596-640`, and nothing else in `src` or `plugins` writes a `TileValue` field. A world's
overlay copies those two arrays, about 1.9 MB per world for the Radium realm, and shares the
region table and the terrain. A write goes through the same cell lookup, so a write into a shared
region changes every tile of it, as upstream's does. A region the image never made becomes a fresh
region of 2,304 cells in the overlay the first time it is written.

## The quest list

`WorldImage.quests()` is a `QuestList`: `World.getQuests()`, the list the quest list packet sends
(`ActionSender.java:1158-1178`), quest points are summed over (`Player.java:1401-1410`) and
`World.getQuest` searches (`World.java:352-359`). Each `Quest` is the four values of its
`QuestInterface` (id, name, members, quest points) and the plugin class it comes from.

- `QuestList.registered(config)` is what `World.registerQuest` keeps on a world of `config`.
- `QuestList.get(id)` is `World.getQuest`: the first with that id, else `IllegalArgumentException`.

**The table.** `world/src/main/resources/fastrsc/world/quests/quest-plugins.tsv` holds all 52 quest
plugins in registration order, extracted from the reference (git `e3d94fbab`) by
`./gradlew :world:extractQuests -Pworld.referenceJar=<jar>`. That boots Uranium with
`want_custom_quests` on, reads `World.getQuests()`, and fails unless the list is every
`QuestInterface` class the plugin loop met, in its order. The file's header names the commit and the
jar's sha256. The build reads only the table, so it never needs the reference jar. The list depends on
`want_custom_quests` alone, which is already in `ImageKey`.

**Result.** Preservation, Uranium, OpenPK and 2001scape register 50 quests; Cabbage and Coleslaw 52.
The custom-client packet built from the table for a character with every stage 0 is byte for byte the
frame the reference sent at world entry in `TestResetWornIT#two_items_for_one_slot_fail_the_fixture`,
`[uranium].63` (1,469 bytes) and `[coleslaw].166` (1,528 bytes), tick 0, frame 6. Both frames are
committed as test fixtures.

## The drop tables

`WorldImage.drops()` is an `NpcDrops`: upstream's `NpcDrops` once `load()` has run, which builds every
table in code. It holds each NPC id's `DropTable`, the five bone classes (boneless, bat, big, dragon,
ashes), the shared tables (herb, mega rare, rare, ultra rare; OpenPK's rune, dragon and arrows-and-runes;
the custom KBD rare table) and bad-luck mitigation. A `DropTable` keeps what the drop pass reads: its
entries in the order they were added (nothing, an item with amount, weight and noted, or another
table), its accessors, its description, its drop-table id, whether it is rare, and its total weight as
the table holds it.

- **Sharing is kept.** One table serves several NPCs (the goblins, the men and farmers), and a table
  entry refers to the very table it was given (the rare table's mega rare). Upstream clones a table
  before each roll (`Npc.java:427`, `DropTable.java:178`), and a clone loses its drop-table id and
  accessors (`DropTable.java:74-88`), so only an original's id can meet bad-luck mitigation: the KBD
  table's, `kbdrdt`. A table of only tables rolls its originals (`:197-201`).
- **Bad-luck mitigation** keeps each item's modifiers in the iteration order of the `HashMap` upstream
  fills, which `getRollModifier`'s first match walks (`BadLuckMitigation.java:35-39`). For the KBD's
  dragon two-hander that order is 2000, 4000, then `Integer.MAX_VALUE`, before 2500 to 5000, so a kill
  count from 2001 to 4000 gets 101 and the bounds between never apply.
- **What it depends on:** `want_openpk_points` and `want_custom_quests` alone (`NpcDrops.java:53, 62`
  and the OpenPK amounts inside), both in `ImageKey`.

**The table.** `world/src/main/resources/fastrsc/world/drops/npc-drops.tsv` holds one section per pair
of the two settings, 382 tables over the four, extracted from the reference (git `e3d94fbab`) by
`./gradlew :world:extractDrops -Pworld.referenceJar=<jar>`. That boots Uranium once per pair, reads
`World.npcDrops` by reflection (`ReferenceDrops`) and writes it (`NpcDropsFormat`): tables numbered in
the order a walk first meets them (the shared tables, then each NPC's by id, each table before those it
names), so two equal sets of tables write the same text. The header names the commit and the jar's
sha256. The build reads only the table.

**Differential test.** `NpcDropsDifferentialTest`, in the differential task, boots each of the six
configs and compares the reference's `World.npcDrops` after its whole boot with `NpcDrops.forConfig`,
written the same way: every table, entry, accessor, total, sharing, bone class and modifier in order.
All six match: Preservation, Uranium and 2001scape 117 NPC tables, Cabbage and Coleslaw 118 (the
custom quests' balrog), OpenPK 117. `NpcDropsFormatTest` checks that each section reads back as
written, the chicken's table, the sharing and the bad-luck order.

## Memory per realm

Live heap of an image held alone, measured as the class histogram's total with the image and without
it. JDK 27, no compact object headers.

| Realm | Configs | Image | of which tiles | Regions made / shared | Cells |
|---|---|---|---|---|---|
| authentic | Preservation, Uranium | 11.0 MB | 7.5 MB | 1600 / 1193 | 938,921 |
| Cabbage | Cabbage, Coleslaw | 12.0 MB | 9.2 MB | 1679 / 1183 | 1,143,967 |
| OpenPK | OpenPK | 11.0 MB | 7.5 MB | 1600 / 1193 | 938,921 |
| 2001scape | 2001scape | 3.6 MB | 2.1 MB | 1600 / 1489 | 257,233 |

The rest of an image is about 1 MB of definitions and 2 to 3 MB of spawn records. Upstream holds about
940,000 `TileValue` objects per world for the same tiles. The whole reference server, booted on
Uranium and idle, is 136 MB of live heap.

## Boot time

Measured in the differential test's JVM (JDK 27, 1.5 GB heap), each config in a JVM of its own. The
reference's times are its own log lines ("Loading Game Definitions" to "World Completed"). fastrsc's
"cold" time is the first build in that JVM, after the reference's boot; "warm" is a second build.

| Config | Reference: definitions + world | fastrsc cold | fastrsc warm |
|---|---|---|---|
| Uranium | 176 + 695 ms | 579 ms | 369 ms |
| Preservation | 199 + 732 ms | 608 ms | 312 ms |
| Cabbage | 178 + 814 ms | 727 ms | 344 ms |
| Coleslaw | 205 + 795 ms | 715 ms | 356 ms |
| OpenPK | 194 + 659 ms | 610 ms | 343 ms |
| 2001scape | 221 + 263 ms | 364 ms | 182 ms |

The reference's world load also covers the clan, party and market start (`World.java:409-430`), which
are not in the image, and the NPC drop tables, which are, read from their table.

## Differential tests

`./gradlew :world:differentialTest` (`-Pworld.referenceJar=<jar>`, README "Building") boots the reference jar in a class
loader of its own, through the harness's `TargetServer`. It runs lockstep and host-exclusive, so no
tick runs. Each config gets a JVM of its own, with a heap of 1.5 GB at most. The data root is the
jar's own `data/`, plus the five world configs the jar leaves out, copied from upstream (the same
files). The reference's state is read by reflection, with no reference patch, and compared field by
field with fastrsc's:

- **The raw settings map** of its `YMLReader`.
- **Every `ServerConfiguration` field** upstream declares, its names taken from upstream's source. The
  reference's own additions (`LOCKSTEP` and the like) are not compared.
- **Every `EntityHandler` field.** Each object becomes a map of field name to value; every number
  compares as a long or a double.
- **The order of the required-rune maps.**
- **Every region.** Whether it exists, whether it is shared, and all eight `TileValue` fields of all
  2,304 tiles: 7.4 million collision values and 22 million terrain values per world.
- **`WorldPopulator`'s three location lists.**
- **The NPC list by index.**
- **Each region's objects, ground items and NPCs**, in their order.
- **`World.sceneryLocs`.**

**Result:** all six configs match, OpenPK and 2001scape included, with no differences. No NPC,
object, ground item or tile is added or changed at boot by anything but the population: the reference
is compared after its whole boot, plugins and startup triggers included.

A mutation run confirms the test bites: dropping the one-tile rule from the projectile check makes
6,131 tiles differ on Uranium.

**Quests.** `QuestListDifferentialTest`, in the same task, compares the reference's
`World.getQuests()` after its whole boot with `QuestList.registered`, in order, every quest's five
values. All six configs match. Moving the custom-quest cutoff from 49 to 50 makes Uranium fail, 51
quests against 50.

Unit tests (`./gradlew :world:test`) cover the quirks the data never reaches: config parsing, writes
into shared regions, XStream conversions, and the JAG entry bug. They also check the quest list
packet against the two recorded frames.

## Quirks reproduced

### Config

1. **Line rules** (`YMLReader.java:29-82`):
   - A line whose `#` split leaves fewer than two parts is skipped whole, so `key: value #` sets
     nothing.
   - So is a line whose first `#` comes before its first `:`.
   - The first value of a key wins, but a `null` value, and a line of three `:` parts, always replace.
   - Four parts set nothing, so a URL with a port is dropped.
2. **`local.conf` wins:** when it exists, the world's own conf is not read at all
   (`ServerConfiguration.java:764-780`). `connections.conf` is read first, so its keys win over the
   conf's.
3. **Keys the confs set that nothing reads:**
   - `milliseconds_between_spells`: the code reads `milliseconds_between_casts`
     (`ServerConfiguration.java:410`), whose default is `game_tick × 3 − 20`.
   - `timed_events_interval`: the code reads `timed_event_interval` (`:649`).
4. **Keys read into a field of another name:**

   | Key | Field | Line |
   |---|---|---|
   | `want_custom_walking_speed` | `WANT_CUSTOM_WALK_SPEED` | 411 |
   | `double_exp` | `IS_DOUBLE_EXP` | 451 |
   | `client_fps` | `FPS` | 524 |
   | `custom_sprites` | `WANT_CUSTOM_SPRITES` | 574 |
   | `custom_landscape` | `WANT_CUSTOM_LANDSCAPE` | 621 |
   | `esters_bunnies` | `ESTERS_BUNNIES_EVENT` | 751 |
   | `mice_to_meet_you` | `MICE_TO_MEET_YOU_EVENT` | 753 |
   | `mice_to_meet_you_no_rats` | `WANT_MICE_TO_MEET_YOU_NO_RATS` | 754 |

5. **`based_map_data`** defaults to 100 when the key is missing (`:481`), not to the field's
   initialiser of 64 (`:294`).
6. **Malformed values stop the server** (`:797-849`):
   - ints are `Integer.parseInt`: no hex, no decimals, an empty value fatal, `+5` accepted;
   - booleans are `true` or `false` in any case;
   - doubles are `Double.parseDouble`, so `1e3`, `2f` and `NaN` pass;
   - keys are read in upstream's order, so the first malformed one is the one reported.
7. **Locals read and dropped:** `suspicious_player_ip_ban_minutes`, `server_location`,
   `connection_limit` and `connection_timeout` (`:433-434, 460-461`). Only a malformed value matters.
8. **`cross_chat_channel`** is a long field read as an int (`:679`): a real Discord channel id stops
   the server.
9. **Derived settings:**
   - websockets go off when their port is the game port (`:419-425`);
   - `tolerate_bank_pins` goes off with `want_bank_pins` (`:710-713`);
   - each Discord flag needs its URL to be other than `"null"` (`:680-703`);
   - `valuable_drop_items` is split on commas, trailing empty items dropped (`:735`).
10. **`pride_month`** is ANDed with "the month is June" at parse time (`:756`). fastrsc keeps the key
    as set, and the June check belongs to the boot, which owns the clock. The reference makes the
    check on its game clock.
11. **`db_type`:** a name in any case, else a type number, where any number other than 1 is MySQL;
    else SQLite (`DatabaseType.java:22-43`).

### Definitions

12. **Lookup by position:** items and NPCs are looked up by their position in the load order, not by
    their `id` (`EntityHandler.java:834-912`). The NPC JSON's `id` is never read (`:250-281`).
13. **Partial files:** a JSON file that fails part-way keeps the entries read before the failure
    (`:285-287, 405-407`).
14. **Empty commands:** an item command of `""` becomes null; `","` stays an empty array
    (`:399-401`).
15. **Per-config edits:**
    - with `right_click_trade` and `want_runecraft`, commands are changed by position (`:346-367`);
    - two guards always get "pickpocket";
    - with `want_equipment_tab` and `custom_sprites`, 299 item edits are made in upstream's order
      (`:462-730`).
16. **Patches** for configs older than 85 (2001scape), applied by `Functions.patchObject`
    (`plugins/Functions.java:1202-1232`):
    - a zero or false in the patch keeps the base value, and `ZERO_RESERVED` means zero, so a patch
      can never turn a flag off;
    - patches apply by position;
    - NPC flags are `Boolean` objects, so the patch's always win, false included;
    - the patch's `sprites` is the twelve zeros of the field initialiser, which runs in the builder's
      constructor, and replaces the base's;
    - NPC names come from the patch list (`EntityHandler.java:337-344`).
17. **XStream** (`util/PersistenceManager.java`):
    - objects are built without a constructor, so a field the XML leaves out is zero or null, never
      its initialiser;
    - an unknown element fails the boot;
    - ints are `Long.decode`, accepted up to `0xFFFFFFFF` and wrapped; shorts up to `0xFFFF`;
    - a boolean is true only for `true` in any case;
    - a repeated map key keeps its last value;
    - a spell's required runes keep the `HashMap`'s iteration order (bucket order, not file order),
      which decides which missing rune a player is told about.
18. **Rate tables:**
    - fishing and woodcutting rates come from `Formulae.interp` and `cascadeInterp`, with the same
      arithmetic, bit for bit (`ObjectFishingDef.java:80-111`, `ObjectWoodcuttingDef.java:215-266`,
      `Formulae.java:369-395`);
    - a cascading spot takes each catch's chance from what the catches before it leave.
19. **Retro files:** `old_skill_defs` reads `extras/retro/` where a file exists, `.gz` included
    (`EntityHandler.java:226-243`). `lacks_prayers` reads `SpellDefRetro.xml` (`:183-188`).

### Landscape

20. **Plane spill:** a plane is 944 rows, but its sectors load as twenty rows of 48, 960 rows
    (`WorldLoader.java:524-535`). Each plane's last sector row writes 16 rows into the next plane.
    The next plane's first sectors overwrite them where they exist; where none exists, the spill and
    the wall bits it set stay. Live in Cabbage and Coleslaw: rows 3776-3791, past the fourth plane,
    hold plane 3's terrain, 16,128 tiles.
21. **Neighbour bits:** a wall sets bits on the tile north or west of it, in whatever sector that tile
    is in, and they survive unless a later sector rewrites the tile (`:390-417`).
22. **Overlay 250:** the tile keeps 250 (byte −6), but the checks after it read 2 (`:380-386`).
23. **Diagonal walls:**
    - the projectile check reads the low byte of the raw value, the 12,000 offset included, not the
      wall id (`:425, 436`);
    - a `.loc` diagonal (48,000 and up) wraps negative as a `short` and is ignored (`:223, 323`).
24. **Water and overlay 11** allow projectiles (`:442-445`).
25. **Collapse:**
    - only regions 0-19 across and 0-79 down are checked (`:546-553`), so the column from x 960 and the
      rows from y 3840 never collapse;
    - a region collapses when all eight fields of every tile are equal (`TileValue.java:29-38`);
    - a collapsed region shares one `TileValue` (`Region.java:250-251`), so a write to one tile changes
      the whole region, across a plane boundary if the region straddles one.

    No boot-time write lands in a shared region in any of the six worlds. Runtime spawns and removals
    can: a removal ANDs bits out of all 2,304 tiles at once (`World.java:771-831`).
26. **JAG decoding:**
    - in bzip2 mode, an entry is decompressed from byte 2 of the archive, over which `BZh1` has been
      written: the first entry's hash (`JContent.java:19-30`). So a compressed entry reads as missing
      and the first entry becomes unfindable. Latent: map archives 28 and up are compressed whole with
      their entries stored;
    - the run-length decoders carry `lastVal` from one block to the next (`WorldLoader.java:63, 183,
      236-241`);
    - the maps archive is read without a null check (`:65`).

### Spawns and collision

27. **Load order:** authentic boundaries, then scenery, then custom boundaries, then custom scenery
    (`WorldPopulator.java:69-72`); then NPCs, then ground items.
28. **Ground items:** a later item on a tile removes every earlier one there, and goes to the end
    (`:379-384`), within one file too.
29. **NPCs:**
    - the "one per start tile" check does nothing (`:349-355`);
    - all bunnies read so far move to Ester's house, authentic ones too (`:270-281`);
    - the event removals apply only to NPCs read so far (`:284-303`).
30. **Members filter:** for scenery it reads the scenery definition of the id, boundaries included
    (`:79-83`).
31. **Replacement:** registering an object replaces scenery on its tile (any direction), or a
    boundary on its tile facing the same way (`World.java:489-498`). The replaced one's
    `unregisterGameObject` clears the bits it would have set, whoever set them; it does not skip id
    1147, and it reads neighbours without a null check (`:771-831`). The replacement goes to the end
    of its region's order.
32. **Id 1147** is registered with no collision (`:501-503`).
33. **Projectile neighbour:** a boundary picks it by scenery directions, so a boundary facing north
    (0) opens the tile to its west (`:595-615`).
34. **Projectile clip:** any one-tile scenery that is not a tree or a chest passes projectiles, and so
    does anything named in `Constants.objectsProjectileClipAllowed` ("fence" is listed twice)
    (`World.java:573-593`).
35. **`restrict_item_id`:** a ground item over it is made but never placed in a region
    (`GroundItem.java:96-101`), so it does not exist for players.
36. **Members areas:** the third `P2P_LOCS` box has an empty y range and never matches
    (`Formulae.java:85`).
37. **`World.sceneryLocs`** keeps the last scenery id registered on each tile, replaced ones included
    (`WorldPopulator.java:88-90`).
38. **NPC indexes** are spawn order from 0, the lowest free index (`EntityList.java:45-59`), with a
    capacity of 4000 (`World.java:126`). The "Broken Npc" check reads `overlay & 64` and only logs
    (`World.java:660-665`).

### Quests

39. **Order is the jar's, not the ids':** the plugin loop walks `plugins.jar` in entry order
    (`PluginHandler.java:70-82`, `PluginJarLoader.java:39-46`).
    - The reference's jar is Gradle-built with reproducible order, so entries are sorted by path. Ant
      1.10.17 sorted a scratch tree the same way for upstream's `<jar basedir>` (`build.xml:30`).
    - So the list runs through the free quests by class name, then the members classes, then the
      members subpackages (`digsite`, `grandtree`, `legendsquest`, ...), then the custom quests. The ids
      go 0, 1, 2, 3, 16, 6, 5, ...; Peeling the Onion (51) comes before Rune mysteries (50).
    - The class name decides the place, not the quest name. `KnightsSword` ("The Knight's sword") is
      ninth and `TheRestlessGhost` fifteenth. Legend's Quest is registered by
      `LegendsQuestSirRadimusErkle`, Digsite by `DigsiteExpert`.
40. **Custom quests** are ids above Legends' Quest (49): Rune mysteries (50) and Peeling the Onion
    (51) (`constants/Quests.java:53-55`). They are dropped without `want_custom_quests`
    (`World.java:713-715`).
41. **Registration checks** run before that filter: a name over 40 characters, and an id already kept
    (`World.java:702-711`). The id check sees only the quests kept so far. All 52 pass.
42. **Names** are the plugins' literals: free quests carry no suffix, members quests end
    ` (members)`, with capitals and punctuation as written: "Dwarf Cannon (members)" beside "Clock
    tower (members)", "Romeo & Juliet".
43. **The custom packet** is the update flag 0, the count as one byte, then per quest an int id, an
    int stage and the name with a line feed (`PayloadCustomGenerator.java:335-345`). The name bytes are
    `String.getBytes()` in the default charset (`PacketBuilder.java:166-170`); every name is ASCII.
    The frame is a short of its whole length, the 3 header bytes included, then opcode 5
    (`RSCProtocolEncoderMain.java:37-45`). A quest the player has no stage for sends 0
    (`Player.java:1419-1424`).
44. **`questCompleted`** is indexed by quest id but sized by the count (`ActionSender.java:1167,
    1173`). Every world's ids run from 0 to the count less one, so it never overflows. Only authentic
    clients read it (`Payload235Generator.java:252-257`).
45. **Quest points** come from `QuestRewardRegistrar`'s table, the same on every config
    (`plugins/QuestRewardRegistrar.java:36-426`). The sum runs over the registered quests only.
46. **OpenPK** registers all 50 and sends the list. `want_openpk_points` only turns the stage writes
    and quest completion into no-ops (`Player.java:2770-2862`).

### Not reproduced exactly

- **Old-mode decoder** (maps before 28): upstream's own bzip2 decoder (`util/BZLib.java`) is replaced
  by a stream decoder fed `BZh1` and the stream. That is the same on a well-formed stream, which is
  all 2001scape has (it matches).
- **A whole-compressed archive in the old mode** would make upstream start decoding at the header
  (`JContent.java:50`). No archive is like that, and fastrsc leaves such an archive zeroed.
- **Fatal data:** where upstream dereferences a null on bad data (a missing definition, a wall at
  x = 0), fastrsc throws. Upstream fails differently, depending on where: `World.load` catches and
  logs, leaving a half-loaded world (`World.java:427-429`); `populateWorld` exits (`:182-185`).

## For the next slices

- **Login.**
  - The reference's embedded boot overrides settings before parsing:
    - `server_port 0` (then writes the bound port into `SERVER_PORT`: reference `Server.java:689-690`);
    - `io_threads 1`, `server_name embeddedN`;
    - SQLite in memory, websockets off.
  - fastrsc's config takes the same overrides through `ConfSettings.override`.
  - `pride_month` needs the game clock at boot.
  - The keys login reads: `client_version`, `enforce_custom_client_version`,
    `max_logins_per_server_per_tick` (5), `session_id_sender_timer`, `max_players_per_ip`,
    `max_password_guesses_per_five_minutes`, and the `char_name_*` rules.
- **Persistence.**
  - `populateWorld` ends by loading the in-use item ids from the database (`WorldPopulator.java:176-180`).
  - `Server.start` reads the highest item id after the plugins (`maxItemId`).
  - The patch applier runs before any of it. These are the persistence slice's to provide at boot,
    before logins open.
- **Idle world.**
  - NPC index `i` is spawn `i`, at its start tile.
  - Each region holds its NPCs, objects and items in spawn order filtered to the region, which is the
    order views are built in.
  - Every `Npc` constructor adds a stat-restoration event (`Npc.java:137`), so the event list starts
    with one per NPC, in index order.
  - A spawned ground item stamps `spawnedTime` with the wall clock (`GroundItem.java:81`): that is the
    tick clock's job in fastrsc.
  - `World.load` also starts the clan and party managers and the market, and loads Combat Odyssey
    (`World.java:409-430`); none of it is in the image. The NPC drop tables it loads are.
  - Startup plugins changed no spawn and no tile in any of the six worlds.
- **Build-time image and AOT.**
  - An image is 4 to 12 MB live, and builds in 0.2 to 0.4 s warm.
  - Most of the bytes are the tile cells (seven flat arrays) and the spawn records; both serialise
    directly.
  - The definitions are small records.

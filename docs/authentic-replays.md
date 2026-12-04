# Authentic replays: the rscplus archives as an oracle

How fastrsc uses recordings of Jagex's own RuneScape Classic servers to check "authentic" (design §2,
"What carries over and what doesn't"): what the archives hold, how they are read, what they say about
upstream's protocol-235 encoders, and how gameplay can be checked against them when it cannot be
replayed.

**Line references** are to upstream `273e630b6`: `S/…` is `server/src/com/openrsc/server/…`,
`P/…` is `server/plugins/com/openrsc/server/plugins/…`. The numbers come from
`tools/authentic-replays` (§4); its reports are regenerated, not committed.

## 0. Summary

- **Data.** 10,034 distinct recordings, 2,499 hours, all client revision 235, recorded between
  2018-05-26 and 2018-08-06 on Jagex's Classic worlds. 40.5 M server and 5.3 M client packets decode
  with no unknown opcode outside 22 damaged streams.
- **Reader.** `tools/authentic-replays` (`:authentic-replays`) decodes a replay into timestamped,
  opcode-named packets, both directions, reconnects included, and repairs the recorder's own damage.
- **Protocol.** Every client packet Jagex's client sent fits upstream's 235 parser and passes its
  length check. Every server opcode Jagex sent is in upstream's 235 map, and every server packet
  fits upstream's layout but for three authentic shapes and seven packets cut by stream ends. Eight
  differences between Jagex's packets and what upstream's code emits (§5.2), none fatal to the
  client, every one a byte difference.
- **Gameplay.** Two checks run end to end. Text: 99.3% of distinct NPC lines, 99.6% of player
  dialogue lines and 99.1% of menu options are upstream literals verbatim; the rest are catalogued,
  among them 69 texts that differ from an upstream literal only in case, spacing, colour or end
  punctuation. Timing: woodcutting, mining, prospecting, fishing and pickpocketing latencies and
  the 3-1 and 2-2 combat rhythms match upstream's delays.
- **Recommendation** (§8). Build fastrsc's 235 encoder to upstream's bytes; verify it against the
  reference by differential replay, against these recordings by layout and by shape statistics, and
  with the recordings' own ISAAC keys; and leave each authentic difference to a per-case decision.

## 1. The archives

| Archive | Upstream | Size cloned | Directories with `keys.bin` |
|---|---|---|---|
| `rscplus-replays` | `Open-RSC/rscplus-replays` at `a1af032` | 1.5 GB | 4,866 |
| `rscplus-supplemental-replays` | `RSCPlus/rscplus-supplemental-replays` at `4b87f20` | 0.7 GB | 5,861 |

- **Location.** Each is a shallow clone in its own directory under
  `~/projects/openrsc/fastrsc-data/authentic-replays/`; `~/projects/openrsc/authentic-replays`
  is a symlink to it. rscminus's source (`RSCPlus/rscminus`, read for its scraper) sits beside them
  in `rscminus/`. Nothing in those directories is executed: the tools only read files.
- **What they are.** The first holds every rscplus recording known to survive in its original form.
  The second holds recordings that rscminus re-exported with private chat removed: its in.bin
  trailers carry sanitising flag 2 (5,483 replays) or 3 (175), and its format-3 checksums no longer
  match (537 of 555).
- **Privacy.** The recordings hold real players' chat, names and, in some directory names, account
  names and e-mail addresses. This document quotes only game text (NPC dialogue, server messages,
  menus) and aggregates. The tools never print chat: public chat, private messages and names show as
  their length, and a server message that names any player the replay showed is dropped.
- **Recording IDs.** A doc, a commit or a test cites a recording only by its ID, never by its path:
  `R-` and the first eight hex digits of the SHA-256 of its `keys.bin` (`Recordings`). A recording's keys
  are four random ints per login, so equal keys mean one recording, and every copy of it (§2.1) has the
  same ID. The 10,034 recordings have 10,034 IDs; seven digits would already be unique, six would not.
  A packet is cited as its recording's ID, its time from the recording's start and its index in the
  decoded server stream: "R-a414a9ac at 0:10:36.76, server packet 3243". `:authentic-replays:recording
  -Pid=<ID>` resolves an ID to the directories on this machine, for local use only; `dump` takes an ID
  in place of a directory.

## 2. Inventory

### 2.1 Structure

Both archives are organised by contributor at the top level, then by the contributor's own folders.
Directory names are the only activity labels: rscplus names a recording `MM-dd-yyyy HH.mm.ss` and
contributors append descriptions ("dragon-slayer", "killing barbarians for 23 hours"). Only
contributor 8 adds metadata files (`info.json`, an author name and notes).

Copies are common. A recording's `keys.bin` is four random ints per login, so equal files mean one
recording: the supplemental archive's re-exports of originals, its bundled copies under
`bot204/dist`, and converted twins of pre-release replays. The tools keep one copy of each (the
original archive first, then the higher format): the 10,723 directories with keys and a server
stream are 10,034 recordings.

Contributors are numbered, not named: the folder names are real people's handles. `Inventory` numbers
them by their recordings' hours in both archives together, most first, one number for one contributor
in both archives.

| Archive / contributor | Recordings | Hours |
|---|---|---|
| rscplus-replays / 1 | 136 | 1,098.6 |
| rscplus-replays / 2 | 599 | 287.6 |
| rscplus-replays / 3 | 2,857 | 164.3 |
| rscplus-replays / 4 | 360 | 126.0 |
| rscplus-replays / 5 | 132 | 125.8 |
| rscplus-replays / 6 | 101 | 95.9 |
| rscplus-replays / 7 | 28 | 42.1 |
| rscplus-replays / 8 | 43 | 28.2 |
| rscplus-replays / 9 | 2 | 0.6 |
| rscplus-replays / 10 | 40 | 16.6 |
| rscplus-replays / 11 | 25 | 12.4 |
| rscplus-replays / 12 | 13 | 8.2 |
| rscplus-replays / 13 | 20 | 6.4 |
| rscplus-replays / 14 | 10 | 4.1 |
| rscplus-replays / 15 (a folder of several contributors with few recordings each) | 10 | 1.2 |
| rscplus-supplemental-replays / 1 | 5,483 | 454.5 |
| rscplus-supplemental-replays / 9 | 175 | 25.6 |

- **Contributor 3** is thousands of short, single-purpose captures named by subject ("dialogue- cook-",
  "iteminfo- bones- despawn", "itemspawn-", "scenery-", NPC dialogue folders): a ready index for
  dialogue, item and spawn checks.
- **Contributors 4, 5 and 8** are quest walkthroughs, mostly one quest per recording, plus
  skilling-requirement captures.
- **Contributor 1** is mostly long bot sessions (combat training for 9 to 262 hours on one NPC type),
  with accounts' everyday play in the supplemental archive. It holds 1,553 of the 2,499 hours.
- **Not read yet:** 78 zip, 7 7z and 13 tar.gz files (41 MB). The ones sampled are packed copies of
  directories beside them; a later pass can unpack each into its own scratch directory and dedupe it
  by `keys.bin`.

### 2.2 Versions, dates, lengths

| | |
|---|---|
| Client revision (`version.bin`) | 235 in every recording |
| Recording format | 0: 7,723; 1: 790; 2: 3; 3: 1,475; no `version.bin`: 43 (format 0 assumed) |
| Start (directory timestamp, else save time less length) | 2018-05: 915; 2018-06: 6,804; 2018-07: 1,509; 2018-08: 806 |
| Length | under 1 min: 2,556; 1-10 min: 5,902; 10-60 min: 1,195; 1-3 h: 272; over 3 h: 109 |
| | median 103 s, 90th percentile 1,169 s, longest 262 h |
| Logins | 10,170 (a few recordings span reconnects) |
| Failed logins (one-byte recordings) | response 3: 101, 4: 41, 10: 40, 15: 19, 6: 6, 21: 3 |
| Other responses, mid-recording after a disconnect | 0: 18, 1: 14, 5: 7, 4: 4; the reader does not yet follow what comes after them |

### 2.3 Decoding health

| | Recordings |
|---|---|
| Server stream decoded to its end | 10,010 |
| ... stopped: no key opens a login | 9 |
| ... stopped: a packet cut off at the end | 15 |
| Client stream decoded to its end | 10,015 (3 more logins than keys, 9 cut off, 7 without out.bin) |
| Format-3 in.bin checksum matches (originals) | 910 of 920 (10 have none: cut off) |
| Client stream with opcodes the recorder zeroed (§3.5) | 247 recordings, 1,405 packets |
| Client stream left out of the protocol check (packets that fit no layout after repair) | 11, all in contributor 1's folders: 5 supplemental re-exports with 537 to 4,971 such packets, 6 originals with 1 to 3 |

### 2.4 Activities

From the packets: experience from SEND_STATS, SEND_STAT and SEND_EXPERIENCE; quests from
SEND_QUESTS flipping to complete; position from SEND_PLAYER_COORDS every tick.

| Skill | XP gained (protocol units) | Recordings |
|---|---|---|
| attack / defense / strength / hits | 14.2 M / 16.7 M / 21.3 M / 16.7 M | 467 / 717 / 1,493 / 2,169 |
| ranged / prayer / magic | 4.2 M / 9.1 M / 6.1 M | 3,803 / 3,424 / 712 |
| cooking / woodcutting / fletching / fishing / firemaking | 1.4 M / 0.9 M / 0.6 M / 2.0 M / 0.3 M | 61 / 140 / 59 / 60 / 37 |
| crafting / smithing / mining / herblaw / agility / thieving | 0.9 M / 1.0 M / 1.6 M / 1.4 M / 1.7 M / 1.4 M | 142 / 149 / 229 / 802 / 264 / 160 |

- **Quests completed on camera:** 48 of the 50, 2 to 14 times each (Observatory Quest 14, The Hazeel
  Cult 7, Tourist Trap 7). Clock Tower and The Grand Tree are not seen completing, though The Grand
  Tree has four walkthrough parts by name.
- **Areas, hours:** wilderness 350, Barbarian Village 309, Edgeville 161, Draynor 114, Karamja 87,
  Al Kharid 80, Shilo Village 79, Varrock 69, Ardougne 68; underground areas (dungeons, mines) 237
  among the top 40.
- **Interactions:** 568 k NPC attacks, 407 k item pickups, 154 k scenery actions, 40 k NPC talks,
  36 k option menus, 23 k spell casts, 8.5 k bank visits, 8.3 k sleeps, 5.6 k shop visits, 1.6 k
  trades, 234 duels, 267 deaths.

## 3. The format

rscplus records the client's raw socket reads and writes. Its own reader is
`src/Replay/scraper/ReplayReader.java` and `ReplayEditor.java` in `RSCPlus/rscplus`; rscminus
(`RSCPlus/rscminus`, `src/rscminus/scraper/`) has the same pair plus a scraper that decodes most
server packets (`ScraperProcessor.java`). The recorder is rscplus `src/Game/Replay.java`.

### 3.1 Files

| File | Content |
|---|---|
| `version.bin` | two big-endian ints: the recording format (0 to 5) and the client revision |
| `keys.bin` | four ints per login attempt: the ISAAC keys the client put in its login block |
| `in.bin.gz`, `out.bin.gz` (or plain `.bin`) | what the client read and wrote, as records |
| `metadata.bin` | int length in frames, long save time in epoch ms; in longer files (later rscplus, and rscminus's re-exports) also the server's address (four ints, IPv4 mapped), a conversion byte, a user field whose top bit means free-to-play, a server-extension string |
| `keyboard.bin.gz`, `mouse.bin.gz` | input events, not used here |

A record is `int frame, int length, length bytes`, ended by a frame of -1. The frame counter runs at
50 a second (20 ms), so a 640 ms tick is 32 frames. From format 1 a length of -1 marks a disconnect.
From format 3 the end marker is followed by the SHA-256 of every record and the marker; rscminus
appends one byte of sanitising flags (1 public chat, 2 private chat, 4 friends and ignores, 8
version) in every format it writes.

### 3.2 Framing and ISAAC

The bytes of the records are concatenated and framed again, the 235 way, which upstream writes in
`S/net/RSCProtocolEncoderMain.java:47-100`:

- The length counts the opcode: one byte below 160, else two, `(b0 - 160) * 256 + b1`.
- Below 160, the payload's last byte travels before the opcode.
- The opcode is `(opcode + isaac.next()) & 0xFF`. Both directions seed their own ISAAC from the same
  four keys (`S/net/rsc/LoginPacketHandler.java:209-213`) and spend one value per packet.
- The server stream starts with one login-response byte; bit 64 means logged in, and failures are
  the whole recording.
- The client stream starts with the login packet, opcode 0 in clear: the reconnect flag, int 235,
  then the encrypted block, which the recorder zeroes.

### 3.3 Timestamps

A server packet gets the frame of the read that completed it: that is when the client could act on
it. Packets that arrive together share a frame, so tick boundaries show as frame gaps of about 32,
blurred by network jitter. A client packet gets the frame of its write.

### 3.4 Reconnects

rscplus finds reconnects in in.bin by shape, not by the disconnect records: a login response, then
privacy settings (opcode 51) and the "Welcome to RuneScape!" message, matched byte by byte with the
opcodes skipped. It then tries each next key until one decodes 51 and then 131 or 59. The reader
takes the union of those shapes and the format-1 disconnect records, at a packet boundary or up to two
bytes after it, and accepts one only when the next key decodes that pair. rscplus also skews
timestamps after a reconnect for playback; the reader does not.

### 3.5 What the recorder damages

- **Zeroed opcodes.** To blank the login block, the recorder scans bytes 5 to 14 of every write for
  a 235 with a 0 five bytes before and a 0 or 1 four bytes before, and zeroes the rest of the write.
  Ordinary writes match too: an NPC action on NPC index 235 right after a walk, say. The opcode is lost
  but ISAAC still advanced. The reader finds these writes, marks the packet `SCRUBBED`, and spends the
  ISAAC value. Where the zeroing covers a length byte, it skips the run and searches up to 64 values
  ahead for a skip under which the next four packets fit their layouts.
- **What is left.** 11 client streams still have packets that fit no layout after that, all in
  contributor 1's folders. Five are rscminus re-exports: re-framing one packet per record hides the
  writes the reader needs to see the damage. Their server streams are intact.
- **A final one-byte read** can frame as a packet of unknown opcode at the very end of a stream.

## 4. The reader

`tools/authentic-replays`, Gradle project `:authentic-replays`, package `fastrsc.tools.authentic`.
It has no dependencies, is separate from the record/replay harness, and reads all 10,034 recordings
in about a minute on four threads.

| Class | Does |
|---|---|
| `Replay` | reads a replay directory: version, keys, metadata, both streams decoded into `Packet`s, stream health (`Stream`) |
| `Packet` | direction, frame, session, opcode (or `CONNECT`, `SCRUBBED`), payload with its last byte back in place |
| `Isaac` | the cipher, with the state copy the client-stream repair needs |
| `Opcodes` | the 235 names upstream uses for both directions |
| `Payload` | a cursor with the 235 field types: smart and short-int amounts, quoted strings, enciphered chat, bits |
| `ChatText` | the chat cipher's decoder |
| `Layouts` | upstream's 235 layout of every server and client opcode as a decoder, and upstream's client length check |
| `Archive` | finds and dedupes replays, reads them on a pool |
| `Dump` | one replay as text, one line per packet: frame, seconds, S/C with the packet's index in its stream, session, opcode, name, length, the fields |
| `Inventory`, `Shapes`, `Dialogue`, `Cadence` | §2, §5, §7 |
| `Sources` | upstream's Java as call sites: each literal with the text call it feeds and the channel and type that call sends; concatenations and formats as shapes |
| `Context` | what the player was doing before a server packet: the last action with its target's name, the last NPC to speak, the menu option chosen |
| `DialogueReview` | the texts `Dialogue` could not match verbatim, with what `Sources` and `Context` say of each; the type and channel differences |
| `Proof` | where in the archives a finding was seen: counts, recordings, the first examples by recording ID, time and packet index |
| `Recordings` | a recording's ID from its keys; an ID's directories on this machine; a text's citations by path rewritten as IDs |
| `Timeline` | every recording as a searchable timeline by ID: game text, menus and answers, the player's actions with their targets named, inventory and experience changes; no chat or names |
| `Crowds` | Jagex's player view: the most players in view, player-update sizes, appearance names, a new speaker's order (`docs/deviations.md` U45, U101 to U103) |
| `UpdateOrder` | the order of the entries in Jagex's player updates, by type and by player, against upstream's (§5.2 item 3) |
| `Protocol`, `Shops`, `Experience` | the §5.2 differences counted with examples; shops and one-item prices against upstream's definitions; experience per action and per kill |
| `Report` | `docs/upstream-inauthentic.md` and `.tsv`, from the reviewed verdicts in `review/` and the other tasks' evidence |

Tasks (all but `dump`, `recording` and `cite-ids` write their report to `-Pout=<dir>`; the archive
root defaults to the data volume, `-Preplays.root` overrides it):

```
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:dump -Preplay=<dir or ID> [-Pdump.out=<file>]
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:recording -Pid=<ID>[,<ID>...]
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:cite-ids -Pin=<file> -Pout=<file>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:timeline -Pout=<dir> [-Ptimeline.npcs]
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:crowds -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:update-order -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:inventory -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:shapes -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:dialogue -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:cadence -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:protocol -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:shops -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:experience -Pout=<dir>
flock /tmp/headless-bot-java-build.lock ./gradlew :authentic-replays:report -Pevidence=<dir> [-Plisting=<dir>]
```

`report` reads `dialogue.tsv`, `dialogue-types.tsv`, `protocol.tsv`, `shops.tsv` and
`experience.tsv` from one evidence directory.

`ReplayTest` frames and decodes a synthetic replay (a two-byte length, a payload split across reads,
both directions), and reads one recording from each archive when they are cloned.

Checked on samples from both archives and every format present (0, 1, 2, 3, none). The only
revision present is 235.

## 5. Protocol oracle

### 5.1 Method and result

`Shapes` reads every packet of every recording with upstream's 235 layout: the server's as
`Payload235Generator.generate` writes it (`S/net/rsc/generators/impl/Payload235Generator.java:106-688`)
with what `GameStateUpdater` puts in the mob, appearance and location structs, the client's as
`Payload235Parser.parse` reads it (`S/net/rsc/parsers/impl/Payload235Parser.java:309-730`). A layout
must read the payload exactly; bit-packed packets must leave under 8 bits of zero padding. Client
packets also go through `Payload235Parser.isPossiblyValid`, the length check upstream's decoder
applies before it accepts a packet (`S/net/RSCProtocolDecoder.java:188-208`).

- **Client.** All 5,056,364 packets in the 10,023 undamaged client streams fit upstream's parser,
  and none fails its length check: upstream would read every input Jagex's client sent. This
  matters because on a failed check upstream's decoder decodes the same bytes with the next ISAAC
  value, up to 256 times (`S/net/RSCProtocolDecoder.java:181-214`): one rejected authentic packet
  would desynchronise the session. Never seen: register, change password, the recovery and details
  packets, blink, cast on land, cast on boundary.
- **Server.** Every opcode Jagex sent is in upstream's 235 map (never seen: 189, 224, 232). Every
  packet fits upstream's layout except: SEND_BUBBLE with more than one entry (1,481 packets);
  SEND_SCENERY_HANDLER and SEND_BOUNDARY_HANDLER holding 255-entries (136,886 and 61,017); six
  empty packets at the ends of cut-off streams, and one SEND_QUESTS with a reconnect inside it.

So layouts agree: upstream reads Jagex's bytes. The differences are in what upstream chooses to
send. `Shapes` counts the authentic shapes directly.

### 5.2 Differences

Each is a byte difference a 235 client receives; none breaks the client.

1. **Scenery and boundaries are unloaded by sector.** In SEND_SCENERY_HANDLER (48) and
   SEND_BOUNDARY_HANDLER (91), an entry starting 255 is three bytes, `255, dx, dy`, which the client
   reads as "drop the objects of that kind in the 8x8 sector holding that tile" (as rsc-c's port of
   the 204 client does, `src/packet-handler.c:511-541`, `:976-1006`). Jagex's offsets step by 8 as
   the view moves, interleaved with the additions: 817,557 entries in 63% of scenery packets,
   133,017 in 89% of boundary packets. Upstream never writes them. It removes each scenery object
   that leaves the view with id 60000 at its tile, or past ±128 tiles through
   SEND_REMOVE_WORLD_ENTITY, and its own comment records that Jagex unloads only by region
   (`S/GameStateUpdater.java:1054-1070`, `:1260-1272`). It sends a 235 client no boundary removal at
   all, deliberately: its authors found Jagex's boundary 255 entries never remove a boundary, and
   that removals and additions are intertwined (`S/GameStateUpdater.java:1186-1215`). Jagex does use
   60000 for scenery (22,788 entries), never for boundaries.
2. **Teleport bubbles are batched.** SEND_BUBBLE (36) carries 1 to 10 entries of three bytes; 9% of
   Jagex's packets carry more than one. Upstream sends one per packet
   (`S/net/rsc/ActionSender.java:1659-1664`, `Payload235Generator.java:277-282`).
3. **Player updates are not grouped by type.** Upstream writes SEND_UPDATE_PLAYERS (234) as all
   bubbles, then chat, damage, projectiles, appearances (`S/GameStateUpdater.java:715-860`). 9.1% of
   Jagex's packets (128,166) are in another order, e.g. an appearance before a chat, quest chat
   before damage, damage and projectile interleaved: Jagex writes updates in the order they arose.
   The order is the client's display order.
4. **Each appearance carries its own player's appearance id.** Upstream writes the viewer's id in
   every type-5 entry (`S/GameStateUpdater.java:844`, `player.getAppearanceID()`, not
   `playerNeedingAppearanceUpdate`'s). Of Jagex's 58,224 packets with two or more appearance entries,
   58,118 have differing ids.
5. **NPC updates are not grouped either.** Upstream writes all NPC chat, then all damage
   (`S/GameStateUpdater.java:511-531`); 243 of Jagex's SEND_UPDATE_NPC packets have damage first.
6. **A message's colour travels in the colour field.** Jagex sends a leading colour code as the
   message's colour string with info bit 2: 16,995 messages ("@gre@" for level-ups and the fatigue
   warning, "@yel@" for Kolodion and the kitten, "@gr3@" for poison). It never inlines one. Upstream
   inlines it in the text with info 0 (`S/net/rsc/ActionSender.java:1241-1262`; e.g.
   `S/model/entity/player/Player.java:1737`, `S/GameStateUpdater.java:131`).
7. **The system-update timer counts ticks.** Both resend every 10 ticks (`S/Server.java:990-996`).
   Jagex's value is the remaining ticks, falling by exactly 10 each time (300, 290, ...; 572 of 597
   steps fall 10 in 10 ticks, the rest 10 in 8 to 12, network jitter). Upstream converts truncated
   whole seconds (`Payload235Generator.java:161`, `seconds / 32 * 50`), so its values drift: 300,
   289, 279, 268.
8. **Friend status spans worlds and games.** Jagex sends status 4 with the friend's world name for
   a friend online elsewhere ("Classic 1" to "Classic 5", and other Jagex games' "Old School N",
   "RuneScape N", "Lobby N"), 6 with "Classic N" for the same world, and adds 1 when the friend was
   renamed. Upstream knows one world: 6 with its `SERVER_NAME`, or 0
   (`S/net/rsc/ActionSender.java:576-634`). This is the spec for fastrsc's cross-world friends
   (design §8).
9. **Login responses.** Jagex answers 64 to a plain account, as upstream does
   (`S/util/rsc/LoginResponse.java:53`). Failures seen are 3, 4, 6, 10, 15 and 21; 15 is a free
   account on a members' world, as the folder names say, and upstream's `NEED_MEMBERS_ACCOUNT`
   (`S/util/rsc/LoginResponse.java:19`). The others are not labelled in the archive. Not a
   difference.
10. **Ground items.** Shapes agree: `255, dx, dy` clears a sector (585,965 entries), id + 32768
    removes one item. Upstream uses the sector form for an item leaving its view
    (`S/GameStateUpdater.java:1124-1140`); how often each form appears depends on view logic the
    replays alone cannot pin down. Not counted as a difference yet.

Found while reading, not seen in the replays: with `WANT_INVISIBLE_NPCS` on, an NPC that turns
invisible gets a removal entry and then falls through to the range check, which can add a second
entry for it or call `remove()` twice (`S/GameStateUpdater.java:211-226`). Off in authentic
configs.

## 6. Gameplay oracle: method

The recordings cannot be replayed: Jagex's RNG, the world's state and other players are unknown.
So each check compares what the recordings show with upstream's behaviour as a property or a
distribution, conditioned on what the packets do reveal (levels, equipment, position, what the
player clicked). Each runs the same way: extract events from the recordings, extract the
corresponding constant or behaviour from upstream (its code, or the reference's corpus), compare,
catalogue the differences for the user.

| Check | From the recordings | Against upstream |
|---|---|---|
| Dialogue and message text, done (§7.1) | NPC chat, player quest chat, messages, boxes, menus | plugin literals, message files, item and NPC names |
| Dialogue order | consecutive lines in one conversation | the literals' order in one plugin's control flow |
| Message type | Jagex's type per text (0 game, 3 quest, 6 trade, 7 inventory) | the `MessageType` argument at the literal |
| Action latency, done (§7.2) | ticks from attempt message to outcome | the plugin's `delay(n)` |
| Combat rhythm, done (§7.2) | ticks between hits on the NPC and on the player | `CombatEvent` round delays |
| XP per action | XP deltas around one outcome message | skill definitions, exact |
| Success rates | successes and failures per attempt against current level and tool | `Formulae` gathering and thieving chances |
| Hit chance and damage | damage values against the attacker's levels, bonuses (SEND_EQUIPMENT_STATS), prayers | combat formulas, as distributions (KS test) |
| Drop tables | ground items appearing at a dead NPC's tile within ticks of its removal, owner-visible | each NPC's drop table, binomial bounds per item; the bot sessions hold tens of thousands of kills of one NPC type |
| Respawn times | an NPC's removal at death to the same index or id reappearing at its spawn | `NpcDefs` respawn times |
| Roaming and retreat | NPC steps from SEND_NPC_COORDS: step rate, distance from spawn, retreat at low hit points | the NPC AI's rates and limits |
| Shops | SEND_SHOP_OPEN: items, stock, base stock, buy and sell modifiers, sensitivity; stock over time | shop definitions; restock cadence |
| Fatigue | SEND_FATIGUE per action | fatigue per XP |
| Ground-item lifetimes | add to removal on the ground | the item timers |
| Movement | one tile per tick, path shapes | the walk queue |

Two cautions. The bot sessions dominate the hours: weight by recording when a check could be biased
by one long session. And Jagex changed the game over those ten weeks; a difference confined to a few
days is a lead, not a rule (§7.2 has one).

## 7. Prototype findings

### 7.1 Text

`Dialogue` collects each distinct text and classes it: **exact** (some upstream literal is the text),
**near** (equal once case, runs of spaces, colour codes and end punctuation are ignored, so the bytes
differ), **template** (literals of one file, with item, NPC and skill names, cover at least 60% of it
with gaps of at most 24 characters, as a concatenated value would), **template-near** (the same once
folded), **missing**. The literals are every Java string in upstream's server and plugin trees, the
English `AuthenticMessages` files (`server/conf/server/languages`) and the item and NPC names.

| Kind | Distinct | Exact | Near | Template | Template-near | Missing |
|---|---|---|---|---|---|---|
| NPC chat | 10,196 | 10,124 | 16 | 52 | 1 | 2 |
| Player dialogue | 3,602 | 3,586 | 8 | 6 | 0 | 2 |
| Server message | 5,454 | 4,229 | 33 | 969 | 44 | 178 |
| Message box | 94 | 50 | 0 | 22 | 2 | 19 |
| Menu option | 2,260 | 2,239 | 12 | 7 | 0 | 2 |

Upstream's authentic content is close to verbatim: Gujuo, the Watchtower wizard, Ungadulu, King
Narnode Shareen and the Examiner match all of their 93 to 204 distinct lines, Trufitus 394 of 395.

Near matches are real byte differences in upstream's strings, e.g.:

- a leading or trailing space upstream adds: " Hello again, do you have the bronze yet ?"
  (`P/authentic/quests/members/Observatory.java:300`), " I'll run ahead", " sob..sob"
  (`P/authentic/quests/members/FightArena.java:616`, `:452`), "I should think it is probably
  because " (`P/authentic/quests/free/TheRestlessGhost.java:192`);
- case: Jagex "No, I'm not", upstream "No, i'm not" (`P/authentic/quests/free/CooksAssistant.java:62`);
  Jagex "the seaweed burns to ashes", upstream "The seaweed burns to ashes"
  (`P/authentic/skills/cooking/ObjectCooking.java:110`); Jagex "Commencing duel!", upstream
  "Commencing Duel!" (`S/net/rsc/handlers/PlayerDuelHandler.java:178`);
- spacing: Jagex "well  really you shouldn't be on the pitch", upstream one space
  (`P/authentic/minigames/gnomeball/GnomeNpcs.java:153`); Jagex "You need a  mining level of 50 to
  clear the rockslide", upstream one space (`P/authentic/skills/mining/Mining.java:66`);
- punctuation: Jagex "Oi get away from there", upstream "Oi get away from there!"
  (`AuthenticMessages_en_UK.properties`, `MerlinsCrystalArheinOiGetAwayFromThere`); Jagex "Your
  strength ability has returned to normal", upstream adds a full stop
  (`S/event/rsc/impl/StatRestorationEvent.java:107-108`); Jagex "So where can I find this dragon",
  upstream "...dragon?" (`P/authentic/quests/free/DragonSlayer.java:91`).

Missing texts are leads: some are dynamic in ways the matcher cannot see, some are content upstream
lacks or words differently. Most frequent: "The doors swing open" (231), "The doors creak shut" (219),
"and begin to lower yourself down the waterfall" (119), "the souless bites into your arm" (99),
"You steal some rope" (30; upstream's stall message is "You steal a " + prefix + loot,
`P/authentic/skills/thieving/Thieving.java:128`), "Your defence has been reduced by the spell!" (47),
the Legends Guild guard's "Well Ma'am, " (9).

Message types: of 190 texts upstream sends from a literal with an explicit `MessageType`, 180 agree
with Jagex's type and 10 differ (e.g. "You have a swing at the rock!" is type 0 for Jagex, `QUEST`
at `P/authentic/skills/mining/GemMining.java:131`). The literal found is not always the code path
taken, so each needs a look.

### 7.2 Timing

`Cadence` measures, in ticks (32 frames, rounded), the time from an attempt's message to its outcome,
and the rhythm of a fight with one NPC: ticks from a hit on the NPC (the player's round) to the next
hit on the player (the NPC's round) and back. A fight is the player's when an NPC_ATTACK on that NPC
came in the 10 s before its first hit.

| Activity | Upstream waits | Jagex, ticks (count) |
|---|---|---|
| woodcutting | 3 (`P/authentic/skills/woodcutting/Woodcutting.java:85`) | 3: 7,607; 2: 115; others 72 |
| mining | 3 (`P/authentic/skills/mining/Mining.java:227`) | 3: 16,809; 2: 764; others 171 |
| prospecting | 3 (`P/authentic/skills/mining/Mining.java:159`) | 3: 130; others 8 |
| fishing | 4 (`P/authentic/skills/fishing/Fishing.java:187`) | 4: 9,893; 3: 3,074; others 106 |
| pickpocketing | 1 (`P/authentic/skills/thieving/Thieving.java:385`) | 1: 23,317; others 283 |

| Fight | Upstream (`S/event/rsc/impl/combat/CombatEvent.java:141-161`) | Jagex, ticks (count) |
|---|---|---|
| player opened (116,288 fights), NPC hit → player hit | 3 | 3: 312,555; 2: 39,965; others 4,735 |
| player opened, player hit → NPC hit | 1 | 1: 243,372; 2: 11,890; others 2,607 |
| NPC opened (24,577 fights), both steps | 2 | 2: 150,998 of 167,238 |

- **Agreement.** Upstream's delays are Jagex's: the gathering latencies, and both combat rhythms,
  which upstream's comment states as RSC's rule; these measurements confirm them.
- **Fishing at 3 ticks** is not spread across the archive: 2,994 of the 3,074 are fly fishing
  (trout and salmon) in three recordings, two from one night (2018-06-06, 00:27 to 04:22) and one
  from 2018-05-27. All other fly fishing, before and after, takes 4. A lead, not a rule.
- **A 2-1-2 rhythm** opens 4,288 player-opened fights, likely fights the NPC opened in the same
  moment the player clicked; the detection does not separate them yet.

## 8. Recommendation

1. **Encode to upstream's bytes first.** fastrsc's contract is upstream (design §2); its 235 encoder
   ports `Payload235Generator` and the 235 branches of `GameStateUpdater` and `ActionSender` as they
   are, differences of §5.2 included. Each difference becomes a catalogue entry (below) the user
   decides; an adopted one joins design §2's deliberate deviations, and the corpus comparison with
   the reference then leaves it out.
2. **Verify four ways.**
   - The reference, byte for byte: record corpus sessions with a 235 client (none exists today) and
     replay them into fastrsc, as the custom-protocol corpus is replayed now.
   - These recordings, by layout: every real packet must decode with fastrsc's 235 decoders, and a
     packet whose content is fully determined (messages, stats, inventory, bank, shop, menus, world
     info, welcome) must re-encode to Jagex's bytes. `Layouts` is the executable form of upstream's
     layout to start from.
   - These recordings, by shape: run `Shapes`' probes over fastrsc's 235 output on the corpus and
     compare the distributions (sector clears, bubble batching, update order, colour field) with
     Jagex's.
   - ISAAC and framing: fastrsc's ISAAC must decode all 10,034 recordings with no unknown opcode; it
     is a known-answer test of 40 M values.
3. **Feed the client packets to fastrsc's parser.** The 5 M real client packets are realistic input:
   each must parse to the same struct as upstream's `Payload235Parser` (run from the reference jar)
   and pass the same length check. `AuthenticRecordingsDifferentialTest` does it over a sample
   (`:server:differentialTest --tests '*AuthenticRecordingsDifferentialTest'`, `-Pserver.replays=<how many>`),
   with the reference jar and this root: `-Pserver.referenceJar` and `-Preplays.root`, else their defaults
   (README, "Building"). One that is named and missing fails the task; a default that is absent skips the test.
   The replay workflow runs it nightly (`docs/replay-checks.md` §6).
4. **Grow the gameplay checks by value.** Next: drop tables and respawn times (the bot sessions
   give large samples per NPC), shop definitions, XP per action, then success-rate and hit-chance
   distributions. Each check's report is a list of differences for the user.

### Catalogue for decision

| # | Difference | Upstream | Jagex | Decision |
|---|---|---|---|---|
| P1 | Scenery and boundary unload | id 60000 per scenery object, region clear packet, no boundary removal | 255 sector clears interleaved with additions; 60000 for scenery only | |
| P2 | Teleport bubbles | one per packet | batched, up to 10 | |
| P3 | Player-update order | by type | as they arose | |
| P4 | Appearance id in type 5 | viewer's | each player's | test with a real 235 client: it drops the id (`docs/real-client.md`) |
| P5 | NPC-update order | chat, then damage | as they arose | |
| P6 | Message colour | inline in the text | colour field, info bit 2 | |
| P7 | System-update timer | truncated seconds converted | remaining ticks | |
| P8 | Friend status | 0 or 6 with server name | 4, 5, 6 with "Classic N" | design §8 |
| T1 | NPC and player lines with case, spacing or punctuation slips | `docs/upstream-inauthentic.md` §3 | the same | upstream's text (design §2) |
| T2 | Messages and lines upstream lacks or words differently | `docs/upstream-inauthentic.md` §3-§5 | the same | upstream's text (design §2) |
| T3 | Message types that differ | `docs/upstream-inauthentic.md` §6 | the same | upstream's text (design §2) |

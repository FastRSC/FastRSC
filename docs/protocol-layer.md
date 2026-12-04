# fastrsc: the protocol layer

How fastrsc speaks every protocol upstream speaks, over TCP and WebSocket, with a core that never tests the
protocol (design §5, "Network and protocol"). Upstream claims cite `File.java:line` at `273e630b6`; paths are under
`server/src/com/openrsc/server/` unless they start with `plugins/`. The appendices are in
`protocol-layer-appendices.md`.

## 1. The requirement

User, 2026-11-14: *"Its important our internal design is protocol agnostic. We will need to support all openrsc
protocols, including websocket."*

- **Inbound:** each protocol's decoder turns frames into typed messages, upstream's structs as records. Handlers read
  only those.
- **Outbound:** the engine emits protocol-neutral messages, view updates included, and each protocol's generator
  encodes them.
- **Client differences** in upstream's game logic go through a client profile, a set of capabilities chosen at login.
  The engine never tests the protocol.
- **Adding a revision** means a decoder, a generator, a login and a profile, with no engine change.

## 2. The 13 families

Upstream picks a parser per packet (`model/entity/player/Player.java:2486-2512`) and a generator per send
(`net/rsc/ActionSender.java:56-85`) from the player's client version (`Player.java:3952-4010`):

| Family | Client versions | Parser | Generator |
|---|---|---|---|
| custom | 10000 < v < 20000 (config default 10009, the custom client 10010) | `PayloadCustomParser` | `PayloadCustomGenerator` |
| 38 | 38, 39, 40 | `Payload38Parser` | `Payload38Generator` |
| 69 | 69 | `Payload69Parser` | `Payload69Generator` |
| 115 | 115 | `Payload115Parser` | `Payload115Generator` |
| 140 | 140 | `Payload140Parser` | `Payload140Generator` |
| 177 | 177 | `Payload177Parser` | `Payload177Generator` |
| 196 | 196 | its map, then `Payload201Parser`'s cases, then `Payload203Parser`'s | its map, then `Payload202Generator`'s cases, then `Payload203Generator`'s |
| 198 | 197, 198 | as 196 | as 196 |
| 199 | 199 | as 196 | as 196 |
| 201 | 200, 201 | `Payload201Parser`, then 203's | as 196 |
| 202 | 202 | its map, then `Payload203Parser` | `Payload202Generator`, then 203's |
| 203 | 203 | `Payload203Parser` | `Payload203Generator` |
| 235 | 233, 234, 235 | `Payload235Parser` | `Payload235Generator` |

The 196 to 202 parsers hand a case they lack down the chain: `Payload201Parser.java:42`, :70, and
`Payload202Generator.java:101`, :136. So 196 to 201 read the bank withdraw without the magic number that 202 and 203
read (`Payload201Parser.java:56-57`).

Any other version falls through to the custom parser and generator (`Player.java:2511-2513`,
`ActionSender.java:82-84`). fastrsc has every family (§9).

## 3. Inbound: typed messages

### 3.1 The model

`fastrsc.server.protocol.Inbound`, a sealed interface. Each record is one of upstream's incoming structs
(`net/rsc/struct/incoming/*.java`) with the same field names and defaults, and carries the `Inbound.Op` it was parsed
as, an enum with `OpcodeIn`'s constants (`net/rsc/enums/OpcodeIn.java`). Keeping the struct's field names lets the
differential test compare a record with the reference's struct field by field.

| Record | Fields (struct defaults in brackets) | Ops |
|---|---|---|
| `Bank` | `catalogID, amount, noted, magicNumber, presetSlot` | `BANK_*` |
| `Chat` | `message` (deciphered) | `CHAT_MESSAGE` |
| `CombatStyle` | `style` | `COMBAT_STYLE_CHANGED` |
| `Command` | `command` | `COMMAND` |
| `DebugInfo` | `infoString` | `SEND_DEBUG_INFO` |
| `Equip` | `slotIndex` | `ITEM_EQUIP_*`, `ITEM_UNEQUIP_*`, `ITEM_REMOVE_TO_BANK` |
| `Friend` | `player, message` (deciphered, null but for a private message) | `SOCIAL_*` |
| `GameSetting` | `index, value, cameraModeAuto, playerKiller, mouseButtonOne, soundDisabled` | `GAME_SETTINGS_CHANGED` |
| `ItemCommand` | `index, amount [1], realIndex, commandIndex` | `ITEM_COMMAND`, `ITEM_DROP` |
| `ItemOnGroundItem` | `groundItemCoord, slotIndex, groundItemId` | `GROUND_ITEM_USE_ITEM` |
| `ItemOnItem` | `slotIndex1, slotIndex2` | `ITEM_USE_ITEM` |
| `ItemOnMob` | `serverIndex, slotIndex` | `NPC_USE_ITEM`, `PLAYER_USE_ITEM` |
| `ItemOnObject` | `coordObject, direction [0], slotID, itemID` | `USE_WITH_BOUNDARY`, `USE_ITEM_ON_SCENERY` |
| `KnownPlayers` | `playerCount, playerServerIndex[], playerServerAppearanceId[]` | `KNOWN_PLAYERS` |
| `MenuOption` | `option` | `QUESTION_DIALOG_ANSWER` |
| `NoPayload` | none | `HEARTBEAT`, `LOGOUT`, `CONFIRM_LOGOUT`, `SKIP_TUTORIAL`, `ON_BLACK_HOLE`, ... |
| `Options` | `index, value, value2, value3, slot, to, pin, id, amount, price, name, tag, player` | `INTERFACE_OPTIONS` |
| `PlayerAppearance` | `headRestrictions, headType, bodyType, mustEqual2, hairColour, topColour, trouserColour, skinColour, chosenClass, pkMode, ironmanMode [-1], isOneXp [-1]` | `PLAYER_APPEARANCE_CHANGE` |
| `PlayerDuel` | `targetPlayerID, duelCount, duelCatalogIDs[], duelAmounts[], duelNoted[], disallowRetreat, disallowMagic, disallowPrayer, disallowWeapons` | `PLAYER_DUEL`, `DUEL_*` |
| `PlayerKiller` | `changedToKiller` | none: no parser builds it |
| `PlayerTrade` | `targetPlayerID, tradeCount, tradeCatalogIDs[], tradeAmounts[], tradeNoted[], tradeAccepted` | `PLAYER_*_TRADE*` |
| `Prayer` | `prayerID` | `PRAYER_ACTIVATED`, `PRAYER_DEACTIVATED` |
| `PrivacySettings` | `hideStatus, blockChat, blockPrivate, blockTrade, blockDuel` | `PRIVACY_SETTINGS_CHANGED` |
| `Report` | `targetPlayerName, reason, suggestsOrMutes` | `REPORT_ABUSE` |
| `SecuritySettings` | `passwords[], questions[], answers[], details[]` (null when the parser failed them) | `CHANGE_PASS`, `SET_RECOVERY`, `SET_DETAILS`, `*_REQUEST` |
| `Shop` | `catalogID, stockAmount, price, amount` | `SHOP_*` |
| `Sleep` | `sleepDelay, sleepWord` | `SLEEPWORD_ENTERED` |
| `Spell` | `spell` (the id as sent), `targetIndex, targetCoord, direction` | `CAST_ON_*`, `PLAYER_CAST_PVP` |
| `TargetMob` | `serverIndex` | `NPC_TALK_TO`, `NPC_COMMAND*`, `NPC_ATTACK`, `PLAYER_ATTACK`, `PLAYER_FOLLOW` |
| `TargetObject` | `coordObject, direction [0]` | `OBJECT_COMMAND*`, `INTERACT_WITH_BOUNDARY*` |
| `TargetPosition` | `coordinate, itemId` | `BLINK`, `GROUND_ITEM_TAKE` |
| `Walk` | `firstStep, steps` | `WALK_TO_POINT`, `WALK_TO_ENTITY` |

`Point` is a record `(x, y)`. `Spell` keeps the id rather than `Spells`: `Constants.spellToEnum` gives null for an
unknown id (`constants/Constants.java:283-297`) and `SpellHandler` acts on that null (`net/rsc/handlers/SpellHandler.java:192`,
:268-445), so the handler does that lookup. `chosenClass` and `pkMode` are filled only by the retro parsers
(`Payload38Parser.java:235-236`, `Payload69Parser.java:235-236`, `Payload115Parser.java:294`, `Payload140Parser.java:319`).

### 3.2 The decoder's contract

- `Decoder.decode(Frame, ParseContext)` returns a record, or null when upstream's parse returns null, or throws
  `MalformedPacket` where upstream's parse throws.
- It runs on the game thread when the player's packets are processed, not on the reader, because upstream parses then
  (`Player.java:2486-2514`) and three conflicts are resolved by state at that moment:
  - opcode 4 and 8 by `isLoggedIn` (`PayloadCustomParser.java:312-325`);
  - 197 by whether a duel can be declined (`PayloadCustomParser.java:326-334`);
  - 247 by `Packet.getLength` (`PayloadCustomParser.java:335-341`), which the frame carries.
- `ParseContext` gives the decoder only what upstream's parsers read: `loggedIn`, `duelDeclinable`, the world flags
  `WANT_BANK_NOTES`, `WANT_DROP_X`, `WANT_EQUIPMENT_TAB`, and the RSA decryption of the 235 security blocks.
- **Null** (nothing processed, the menu left alone): the custom parser's `isPossiblyValid` fails
  (`PayloadCustomParser.java:475-478`), or the op has no parse case in the family (`LOGIN` everywhere; also
  `REGISTER_ACCOUNT`, `FORGOT_PASSWORD`, `RECOVERY_ATTEMPT`, `SEND_DEBUG_INFO`, `NPC_DEFINITION_REQUEST` in some,
  per Appendix A). Then nothing runs: the `if (res != null)` at `Player.java:2515`.
- **Throws** (the rest of the player's tick skipped, `guardPlayer` at `Server.java:673-685`): a read past the payload,
  an unmapped opcode (the custom parser's `switch (opcode)` on a null enum, `PayloadCustomParser.java:347-348`; the
  235 parser's at `Payload235Parser.java:314`), an unknown interface option (`PayloadCustomParser.java:878-879`).
  fastrsc also drops the connection at the third such tick in a row, a candidate deviation (`docs/hardening.md`, B1).
- **Handler failure** (a different path): an exception in a handler makes `processed` return false and asks the
  player to leave, "Malformed packet!" (`net/rsc/PayloadProcessorManager.java:155-170`, `Player.java:2516-2525`).
- **Menu:** every op but the eight at `PayloadProcessorManager.java:175-188` cancels the menu handler, after the parse
  and only for a non-null result.

### 3.3 What changes in fastrsc

fastrsc's inbound path:

1. `protocol/Inbound.java`: the records above.
2. `protocol/custom/Parser.java`: `PayloadCustomParser` as it is (`toOpcodeEnum`, `resolveOpcode`,
   `isPossiblyValid`, `parse`), with the length checks the handlers once held.
3. `protocol/rev235/Parser.java`: `Payload235Parser.parse` straight into the records.
4. `Packets.handle(Player, Inbound)`: dispatch on the op as `PayloadProcessorManager` binds them
   (`PayloadProcessorManager.java:22-134`); every handler takes its record.
5. `ParserDifferentialTest` and `BothParsers` compare the records with the reference's structs, for both parsers,
   every opcode, every flag combination.

Three places where fastrsc's custom path differed from upstream, which the custom parser fixed; none is in a corpus:

- `handleCustom` cancels the menu before the length check (`Packets.java:277-279`); upstream's invalid packet parses
  to null and cancels nothing (`PayloadCustomParser.java:475-478`, `Player.java:2515`).
- An opcode outside the custom map is logged and dropped (`Packets.java:381-385`); upstream throws in
  `isPossiblyValid` (`PayloadCustomParser.java:347-348`), which skips the rest of the tick.
- Chat and private messages are deciphered inside the handler, after the mute messages (`Chat.java:27-42`,
  `GlobalChat.java:62-63`); upstream deciphers in the parser (`PayloadCustomParser.java:508-511`, :526-528). Not
  observable, since `getEncryptedString` never throws (`util/rsc/DataConversions.java:350-363`).

### 3.4 Every parser case, per family

Appendix A maps every case of every parser to its op and record. Every case maps; the flags there are upstream's own
oddities.

## 4. Outbound: neutral messages and view updates

### 4.1 Messages

- One message per `OpcodeOut` (`net/rsc/enums/OpcodeOut.java`), carrying its outgoing struct's fields
  (`net/rsc/PayloadValidator.java:14-118` pairs them).
- fastrsc's `protocol/Outbound` records are these, finer in places: `Quests` and `QuestUpdate` share
  `SEND_QUESTS`; the server-message records share `SEND_SERVER_MESSAGE`. They are data: a record's `opcode()` names
  its `OpcodeOut` by the custom generator's number, and its comment gives the custom layout.
- `protocol/Generator` is a family's encoding of them (upstream's `PayloadGenerator`): `opcode(message)`, -1 for
  none, and `write(message, outbox)`, false for nothing after all. `custom/Generator` and `rev235/Generator` are
  the two built; `Codecs.generator(family, world)` picks one, and the player's `Outbox` holds it from login.
- `Outbound.TickEnd` (248) is the reference's lockstep marker, sent to every client; it has no `OpcodeOut`.
- `Outbound.Built` is a payload every family writes as it is: the bare packets (no payload) and the sleep screen's
  image.

A generator's contract, from upstream's:

- An `OpcodeOut` the family does not map sends nothing: `generate` returns null (`PayloadCustomGenerator.java:1010`)
  and `tryFinalizeAndSendPacket` writes nothing (`ActionSender.java:93-111`).
- A mapped one whose struct is the wrong class, or that has no case, still sends the bare opcode
  (`PayloadCustomGenerator.java:135-137`, :1010).
- Some sends bypass the family's generator:
  - `SEND_SERVER_CONFIGS` is always custom-encoded (`ActionSender.java:799`, :902).
  - 38, 39, 40 and 69 have no `SEND_LOGOUT_REQUEST_CONFIRM`. They get `SEND_SERVER_MESSAGE "@sys@k"` and a close
    instead (`ActionSender.java:1133-1143`), so `LogoutConfirm` becomes that message in their generators.

9 `OpcodeOut`s have no fastrsc record yet. All are retro-only or custom features fastrsc has not built:
`SEND_ELIXIR`, `SEND_FRIEND_LIST`, `SEND_FISHING_TRAWLER`, `SEND_BANK_PIN_INTERFACE`,
`SEND_ONLINE_LIST`, `SEND_OPENPK_POINTS_TO_GP_RATIO`,
`SEND_UPDATE_IGNORE_LIST_BECAUSE_NAME_CHANGE`, `SEND_YOPTIN` and `SEND_INVENTORY_SIZE`.
Five more have none and need none, as upstream numbers them and never sends them: `SEND_INPUT_BOX`, `SEND_LOGOUT`,
`SEND_28_BYTES_UNUSED`, `SEND_UPDATE_STAT` and `RUNESCAPE_UPDATED` (no caller of `sendInputBox`, `sendLogout` or the
three opcodes outside the generators).
`SEND_UPDATE_PLAYERS_RETRO`, `SEND_REMOVE_WORLD_NPC` and `SEND_REMOVE_WORLD_PLAYER` are 38's view packets, written by
its view generator as the other view packets are (§4.3).

### 4.2 Where a message's content differs by client

Upstream's `ActionSender` sometimes builds a different struct, or a different packet, for a client. These are the
WIRE branches of Appendix B.2. Each moves into the generators, which read the viewer's profile. Examples:

- the friend list in one packet for clients up to 204 (`ActionSender.java:511`);
- the whole quest list resent for one stage (`ActionSender.java:1184`);
- the 0/1 privacy values (`:122-126`);
- `@que@` before a quest message for clients up to 204 (`:1255`);
- a whole inventory resend where a client has no per-slot update (`:1330`, :1826).

Where the difference is game logic rather than an encoding, it is a capability (§5).

### 4.3 View updates

Upstream's view structs are not neutral. `GameStateUpdater` already encodes for the viewer:

- `MobsUpdateStruct.mobs` is a list of (value, bit width) pairs, bit-packed by every generator but 38's
  (`GameStateUpdater.java:144-286`, :289-457);
- `AppearanceUpdateStruct.info` is a list of bytes, shorts, strings and chars (`:460-571`, :671-1042);
- 65 lines of `GameStateUpdater` read the client version: retro layouts, index widths, 5- or 6-bit offsets, the
  index modulo, what an authentic client is never sent.

So fastrsc's neutral model sits above those structs. Per viewer per tick, the engine says what changed:

| Neutral update | Content | Upstream struct and sender |
|---|---|---|
| Players in view | for each known player in order: kept, moved (direction), turned (sprite) or removed; then the added ones (index, position, sprite) | `MobsUpdateStruct`, `ClearMobsStruct` (retro) via `updatePlayers` (:289) |
| NPCs in view | the same, with each added NPC's type | the same via `updateNpcs` (:144) |
| Player updates | per player: bubble, chat (text, muted, private echo), damage, projectiles, the full appearance | `AppearanceUpdateStruct`, main and retro, via `issuePlayerAppearanceUpdatePacket` (:671) |
| NPC updates | per NPC: chat, damage, projectiles, and the custom client's skull, wield and bubble | `AppearanceUpdateStruct` via `updateNpcAppearances` (:460) |
| Scenery, boundaries | added (id, position, direction) and removed | `GameObjectsUpdateStruct` via `updateGameObjects` (:1048), `updateWallObjects` (:1173) |
| Ground items | added (id, position, noted), removed, out of range | `GroundItemsUpdateStruct` via `updateGroundItems` (:1124) |
| Cleared regions | the regions to forget | `ClearLocationsStruct` via `sendClearLocations` (:1260) |
| Appearance screen open | 235 only: the keepalive instead of the updates (:63-65) | `SEND_APPEARANCE_KEEPALIVE` |

- **The engine decides who is in view.** The range is a capability (`maxViewRadius`, §5), and so is the NPC index
  the client is told (`npcIndexModulo`). 38 to 40 are decided by rules of their own (`GameStateUpdater.java:147`,
  :303, :687), and so is that: `retroView`.
- **The generator decides the bits.** Offset widths, index widths, retro byte layouts, the skipped ids past a 38 or
  69 client's range (`Payload38Generator.java:306`, :319, :333), the 235 client's missing noted byte
  (`Payload235Generator.java:665-676`), and the custom client's scenery direction byte
  (`PayloadCustomGenerator.java:845`) are all the generator's.

In fastrsc:

- `view/ViewUpdater` decides, for every client alike, who and what is in view and what changed, with the range,
  the NPC index (`ClientProfile.npcIndex`), the scenery grid range, the own-chat echo and the appearance-screen
  keepalive from the profile. A retro view (`retroView`, 38 to 40) takes upstream's other branch for its mobs:
  every mob shown is sent whole each tick, a known player that moved, fought, teleported or is logging out leaves the
  view and is added again in the same tick, a fighting NPC likewise, and the mobs dropped are cleared by index first
  (`ViewGenerator.retroPlayersBegin`, `mobsCleared`; `GameStateUpdater.java:148-198`, :306-382).
- `protocol/ViewGenerator` is the family's encoding, one per world and family (`ViewGenerators`,
  `Codecs.viewGenerator`): a method per entry (`playerAdded`, `kept`, `moved`, `turned`, `removed`, `npcAdded`,
  `sceneryAdded`, `boundaryRemoved`, `itemOutOfRange`, ...) between a packet's `begin` and `end`, and one per update
  packet (`playerUpdates`, `npcUpdates`) over the lists the engine collects. Each writes its frame straight into the
  viewer's outbox: no packet is built and copied.
- What a generator encodes for one viewer it may keep for the next (`protocol/Encoded`, by entity index) while the
  world's `viewEpoch` stands. The epoch moves before each run of view updates and before any plugin runs between
  two viewers (`PlayerEvents.updateTimeouts`), so only state no viewer's update changes is kept. The custom
  generator keeps each appearance block and chat entry; the 235 one each appearance's tail and usernames (the
  viewer's appearance id leads every block, catalogue P4) and each chat entry, enciphered once.
- The scenery and boundary passes are skipped while the viewer's 8-tile cell, its visible regions and the object
  change counts (`Regions.objectChanges`) of the regions they touch all stand: such a pass finds nothing to add or
  remove.

Upstream oddities the generators keep, each in its own family:

- A 69 client gets NPC chat in the retro layout but player chat in the modern one, from the two retro sets
  (`GameStateUpdater.java:516`, `ActionSender.java:115`).
- The type-5 appearance block for 61..235 writes the viewer's own appearance id for every player
  (`GameStateUpdater.java:844`, :856).
- 115's generator uses 140's appearance-byte table (`Payload115Generator.java:480`).

A 69 client is sent player chat with its text, as the retro NPC chat is written (`GameStateUpdater.java:516-518`), where
upstream's appearance loop has no `RSCString` case (`GameStateUpdater.java:796`, `Payload69Generator.java:311`): a
deliberate deviation (design §2, U49).
- Every family's stats but 69's show a magic of 0 or less as 1, a max prayer or magic of 0 as 1, and a prayer of 0 or less
  as 0 where the world has prayers, else 1: the generators write them through `StatInfoStruct`'s getters, whose good
  and evil fields stand at 1 (`StatInfoStruct.java:35-55`, :144-188). 69 writes the fields (`Payload69Generator.java:121-122`,
  :139-140). fastrsc's generators write `Outbound.Stats.shownCurrent` and `shownMax`, or the levels for 69.
- A 38 client is told an NPC by its index modulo 1000 in the position packet and the clear, as in the NPC update packet
  (:513, :527), a deliberate deviation (design §2, U53): upstream packs the index as it is into a short above six bits,
  which drops everything past 1023 (`GameStateUpdater.java:167`, :187), and clears by it (:159).
- A 38 client is sent a moving player's appearance once, a deliberate deviation (design §2, U81): upstream's player
  leaves the view each tick it moves, and its known appearance with it (`GameStateUpdater.java:320-328`), so it is new
  to the view again (`Player.java:669-681`). fastrsc keeps the known appearance through that same pass's re-add.
- An NPC unregistered in the tick, a spawned one killed, is cleared from a 38 client's view as index -1, which the
  list's removal set before the update (`GameStateUpdater.java:159`, :1309-1311, `EntityList.java:116-120`).

### 4.4 Every generator case, per family

Appendix A maps every case of every generator to its `OpcodeOut`, its struct and the fastrsc record that carries it.

## 5. The client profile

### 5.1 The model

`fastrsc.server.protocol.ClientProfile`, an immutable record built once at login from the family, the version, the
custom client's login-packet limits (`net/rsc/LoginPacketHandler.java:509-535`) and the transport, and kept on the
player. The engine and content read capabilities only.

- `family` picks the decoder and generator. Only the protocol layer reads it.
- `version` stays, for the logs and the `logins` row, and as `contentEra` (§5.4).
- An unknown version gets no profile. Upstream silently gives it the custom codec both ways (`ActionSender.java:83`,
  `Player.java:2511`); fastrsc refuses the login instead, on the custom login's framing and on the authentic one: the
  answer is `CLIENT_UPDATED` (5), after whatever the handler writes before its answer, and the connection is closed
  (`login/Logins.java`, design §2, U63).

Upstream's branches are 644 in all: 187 WIRE, 201 LIMIT, 166 LOGIC and 90 LOGIN. Appendix B lists every one. The
WIRE branches choose a packet or an encoding outside the codecs; they move into the generators and parsers, not the
profile (Appendix B.2). The rest become the capabilities below.

### 5.2 Values per family

"login" means the custom client sends the value in its login packet; without limits it stays 0
(`LoginPacketHandler.java:509-535`). The authentic values are `ClientLimitations.setKnownLimitations`'s
(`net/rsc/ClientLimitations.java:31-205`).

| Capability | custom | 38 | 69 | 115 | 140 | 177 | 196 | 198 | 199 | 201 | 202 | 203 | 235 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `notedItems` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `customPrivacyOptions` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `bankPinInterface` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `customClientDialogue` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `customSleepCaptcha` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `dropX` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `equipmentTab` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `playerUnlockedAppearances` | T (≥ 10009) | F | F | F | F | F | F | F | F | F | F | F | F |
| `bankWithdrawInventoryFirst` | F | T | T | T | T | T | T | T | T | T | T | T | T |
| `npcIndexModulo` | none | 1000 | 1000 | 1500 | 2500 | 5000 | 5000 | 5000 | 5000 | 5000 | 5000 | 5000 | 5000 |
| `maxViewRadius` | `VIEW_DISTANCE` | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 | 15 |
| `maxMenuOptions` | unbounded | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| `bankDisplayLimit` | none | 48 free, 192 members | same | same | same | same | same | same | same | same | same | same | same |
| `questPoints` | T | F (38), T (39, 40) | T | T | T | T | T | T | T | T | T | T | T |
| `retroShopPrices` | F | T | T | T | T | T | T | T | T | T | T | T | F |
| `shopMultiBuy` | T | F | F | F | F | F | F | F | F | F | F | F | T |
| `legacyPrivateMessageFeedback` | F | T | T | T | T | T | T | T | T | T | T | T | F |
| `friendRenames` | T | F | F | F | F | F | F | F | F | F | F | F | T |
| `oldPasswordOnChange` | T | F | F | T | T | T | T | T | T | T | T | T | T |
| `retroAppearanceIds` | F | T | F | F | F | F | F | F | F | F | F | F | F |
| `retroWorldLayout` | F | T | T | F | F | F | F | F | F | F | F | F | F |
| `depletedRockScenery` | T | F | F | F | F | T | T | T | T | T | T | T | T |
| `maxItemId` | login | 306 | 382 | 581 | 736 | 1289 | 1289 | 1289 | 1289 | 1289 | 1289 | 1289 | 1289 |
| `maxNpcId` | login | 157 | 173 | 249 | 371 | 793 | 793 | 793 | 793 | 793 | 793 | 793 | 793 |
| `maxSceneryId` | login | 179 | 194 | 260 | 381 | 1188 | 1188 | 1188 | 1188 | 1188 | 1188 | 1188 | 1188 |
| `maxBoundaryId` | login | 46 | 47 | 73 | 112 | 213 | 213 | 213 | 213 | 213 | 213 | 213 | 213 |
| `maxAnimationId` | login | 115 | 122 | 122 | 174 | 228 | 228 | 228 | 228 | 228 | 228 | 228 | 228 |
| `maxSkinColor` | login | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 |
| `maxFriends` | 200 | 50 | 50 | 100 | 100 | 100 | 200 | 200 | 200 | 200 | 200 | 200 | 200 |
| `maxIgnore` | 100 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | 50 | 100 | 100 | 100 | 100 |
| `skillUpdatePacket` | T | F | F | T | T | T | T | T | T | T | T | T | T |
| `messageBox` | T | F | F | F | T | T | T | T | T | T | T | T | T |
| `systemUpdateTimer` | T | F | F | F | F | F | T | T | T | T | T | T | T |
| `tradeConfirmScreen` | T | F | F | T | T | T | T | T | T | T | T | T | T |
| `itemBank` | T | F | F | T | T | T | T | T | T | T | T | T | T |
| `clickMine`, `clickFish`, `clickWoodcut` | T | F | F | F | T | T | T | T | T | T | T | T | T |
| `typedPickaxes` | T | F | F | F | F | T | T | T | T | T | T | T | T |
| `androidClient` | login | F | F | F | F | F | F | F | F | F | F | F | F |
| `loginResponseCodes` | modern | retro | retro | legacy | legacy | legacy | legacy | legacy | legacy | legacy | legacy | legacy | modern |
| `enforceClientVersion` | custom | sprites | sprites | sprites | sprites | sprites | sprites | sprites | sprites | sprites | sprites | sprites | sprites |
| `guessedClientVersion` | F | T | T | F | F | F | F | F | F | F | F | F | F |
| `authenticGameSettings` | F | T | T | T | T | T | T | T | T | T | T | T | T |
| `wholeBankAfterUpdate` | T (10009, 10010) | F | F | F | F | F | F | F | F | F | F | F | F |
| `shopMaxItemId` | its `maxItemId`, any without one | `maxItemId` | same | same | same | same | same | same | same | same | same | same | same |
| `spellChecksFirst` | T | F | F | F | F | F | F | F | F | F | F | F | F |
| `sceneryGridRange` | `VIEW_DISTANCE` | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 | 4 |
| `appearanceKeepalive` | F | F | F | F | F | F | F | F | F | F | F | F | T |
| `echoesOwnChat` | F | F | F | T | T | T | T | T | T | T | T | T | F |
| `inventorySlotUpdates` | T | F | F | T | T | T | T | T | T | T | T | T | T |
| `retroView` | F | T | F | F | F | F | F | F | F | F | F | F | F |
| `maxPacketLength` | 30,000 | 5,000 | 5,000* | 5,000* | 5,000* | 5,000 | 5,000* | 5,000* | 5,000* | 5,000* | 5,000* | 5,000 | 5,000 |
| `contentEra` | the version | 38..40 | 69 | 115 | 140 | 177 | 196 | 197, 198 | 199 | 200, 201 | 202 | 203 | 233..235 |

`enforceClientVersion` names the setting that rejects a version other than `client_version`: custom is
`enforce_custom_client_version`, sprites is `want_custom_sprites`. `webSocket` is per connection, not per family.
`maxPacketLength`'s sources are in §5.3; a * marks a family whose client is not at hand, taken as its neighbours'.

### 5.3 What each capability means

The `File.java:line` list each one replaces is in Appendix B.1.

- **Custom-client features.**
  - `notedItems`: the client draws notes. Otherwise a note is shown as a Shantay pass and a noted offer is spelt out in
    chat.
  - `customPrivacyOptions`: privacy settings are the custom 0..2, not the authentic flag mapped through the block-all
    caches (`model/entity/player/PlayerSettings.java:70-71`).
  - `bankPinInterface`: the PIN keypad. Otherwise PINs go through five-option menus.
  - `customClientDialogue`: the PIN opt-out banter (`plugins/Functions.java:1009`).
  - `customSleepCaptcha`: a random sleep word. Otherwise always "asleep".
  - `dropX`, `equipmentTab`: the drop amount and the slot -1 equipment actions are honoured.
  - `playerUnlockedAppearances`: the unlocked-appearances packet and the skin colours past 4.
  - `bankWithdrawInventoryFirst`: a withdraw adds to the inventory before it takes from the bank
    (`model/container/Bank.java:499`).
- **Limits of the authentic encodings that game logic reads.**
  - `npcIndexModulo`: NPC indices are sent modulo it (`GameStateUpdater.java:137-139`).
  - `maxViewRadius`: the furthest a mob is shown, when `VIEW_DISTANCE` > 2 (`model/entity/Mob.java:377-379`).
  - `maxMenuOptions`: options shown (`ActionSender.java:1212`).
  - `bankDisplayLimit`: the "Unable to display all items" warning past 48 slots, or 192 on a members world, for every
    authentic client (`ActionSender.java:1886-1890`, :1915). `ClientLimitations.maxBankItems` is not read.
- **Era features.**
  - `questPoints`: quest points; 14..38 have none (`Player.java:3956-3957`).
  - `retroShopPrices`: the pre-205 shop price model (`model/Shop.java:179`).
  - `shopMultiBuy`: a buy or sell of more than one.
  - `legacyPrivateMessageFeedback`: "is offline or has privacy mode enabled".
  - `friendRenames`: the client applies a rename itself.
  - `oldPasswordOnChange`: the current password is asked for (`login/PasswordChangeRequest.java:80`).
  - `retroAppearanceIds`, `retroWorldLayout`: commands only.
  - `depletedRockScenery`: a depleted rock is shown as one; before 157 as its permanent id
    (`GameStateUpdater.java:1111-1116`).
- **`ClientLimitations` fields.**
  - The id limits gate what the client is sent. An item past `maxItemId` becomes a placeholder
    (`model/container/Item.java:154-162`).
  - `skillUpdatePacket`, `messageBox`, `systemUpdateTimer`, `tradeConfirmScreen`, `itemBank`, the `click*` gathering
    and `typedPickaxes` are `supports*`'s.
  - `integerStacks` is never read. Neither are `maxPrayerId`, `maxSpellId`, `maxSkillId`, `maxRoofId`,
    `maxTextureId`, `maxTileId`, `maxTeleBubbleId`, `maxProjectileSprite`, `maxHairColor`, `maxClothingColor`,
    `maxQuestId`, `mapHash`, `numberOfSounds`, `supportsModSprites` or `maxBankItems` (only `toString`,
    `ClientLimitations.java:210`). content-api's `ClientLimitations` keeps them for `::clientlimitations`.
- **Login.**
  - `loginResponseCodes`: the code table. Retro is below 93, legacy 93..204 through `translateNewToOld`, modern the
    0x40-bit codes.
  - `enforceClientVersion`: which setting rejects a version other than `client_version`
    (`login/LoginRequest.java:218-224`).
  - `guessedClientVersion`: the version was guessed and `::setversion` may change it
    (`plugins/.../commands/RegularPlayer.java:1276-1296`).
- **Upstream's other client tests in game logic.**
  - `authenticGameSettings`: the game setting indices are the authentic 0 camera, 1 PK mode, 2 mouse, 3 sound
    (`net/rsc/handlers/GameSettingHandler.java:101-114`, upstream's `getClientVersion() <= 235`).
  - `wholeBankAfterUpdate`: a bank slot's update is followed by the whole bank on a custom-bank world, for 10009 and
    10010 only (`ActionSender.java:2007`).
  - `shopMaxItemId`: the highest item a shop lists. A custom client's is its own limit, which upstream ignores
    (`ActionSender.java:1945`), a deliberate deviation (design §2, U89).
  - `spellChecksFirst`: a spell's checks run before its kind is looked at (`SpellHandler.java:261`, :369-380,
    :441-447).
  - `sceneryGridRange`: the cells within which scenery is added to the view (`GameStateUpdater.java:1084-1090`).
  - `appearanceKeepalive`: while the appearance screen is open, the view is the keepalive alone and the time-outs
    wait; upstream's `isUsing233CompatibleClient` (`GameStateUpdater.java:63-76`).
  - `echoesOwnChat`: the client shows its own public chat, so it is sent back only when a plugin said it; versions
    92..204 (`GameStateUpdater.java:603-614`).
  - `inventorySlotUpdates`: a slot's change or removal goes as its own packet; 38..40 and 69 are sent the whole
    inventory instead (`ActionSender.isRetroClient`, `ActionSender.java:113-116`, :1329-1337, :1825-1829). Likewise
    `skillUpdatePacket` false sends every stat for one's change (`Skills.java:299-308`); a direct `sendStat` sends a
    client without it nothing (`ProjectileEvent.java:142`, `Mob.java:923`, `Npc.java:708`, :772).
  - `retroView`: the mobs in view are decided and sent by the retro branch of `updateNpcs`, `updatePlayers` and the
    appearance packet, which only 38..40 take (`GameStateUpdater.java:147`, :303, :687), the first of §5.5's retro
    sets: §4.3.
  - `maxPacketLength`: the longest packet, opcode and payload, the client's read buffer holds; a longer one crashes it.
    Upstream bounds none. fastrsc keeps every player update within it (design §2, "A player update fits the client's
    buffer"). The custom client reads into `packetsIncoming`, 30,000 bytes (Client_Base `PacketHandler.java:33`, read by
    `Network_Base.java:97-104`). Every Jagex client at hand reads into 5,000: 38's `pdata` (mudclient38-deob
    `GameConnection.java:20`), 177's `incomingBytes` (mudclient177-deob `GameConnection.java:715`), rsc-c's port of 204,
    built for 177, 203 or 204 (`packet-stream.h:47`), and 235's `client.mg = new ja(5000)` (rsclassic-1091943135.jar),
    whose crash reads "buffer length == 5000" (`docs/real-client.md` §5.1). No 69, 115, 140 or 196 to 202 client is at
    hand: theirs are taken as 5,000, the clients' on either side; a larger real buffer would only defer more than it needs.

content-api's `Player` keeps upstream's names, since content is ported verbatim. `getClientLimitations()` and
`isUsingCustomClient()` read the profile, and `getClientVersion()` its version.

### 5.4 Content-era tests

These ask whether content was out by client N, not what the client can do, so they read `contentEra`, the version
number. A custom client passes every one.

- Fluffs at 174 (`plugins/.../custom/misc/Superchisel.java:43`, :179, :184).
- The Bank of Varrock rename at 119 (`plugins/.../npcs/Bankers.java:98`).
- Dragon Slayer's start at 73 (`plugins/.../npcs/varrock/Guildmaster.java:25`).
- The Al Kharid toll gate at 56 (`plugins/.../quests/free/PrinceAliRescue.java:1267`).

The id-limit content tests (`ResetCrystal.java:24`, `Drinkables.java:258`, `Admins.java:1232`, :1238) read the id
limits as they are.

### 5.5 Upstream oddities the profile keeps

- Privacy is decided by the other player's client kind (`ActionSender.java:580`, `model/entity/player/Social.java:122`,
  `model/world/World.java:1096`), and saved through that mapping (`database/GameDatabase.java:828-831`).
- The appearance packet sends the viewer's own appearance id for every player (`GameStateUpdater.java:844`, `:856`).
- Three different "retro" sets:
  - 38..40 in `GameStateUpdater` (`:147`, `:303`, `:687`);
  - 38..40 and 69 in `ActionSender.isRetroClient` (`ActionSender.java:113-115`);
  - 14..38 for quest points.
- The friend list's same-world number is `< 203 ? 99 : 255` in the bulk list (`ActionSender.java:512`) but
  `== 203 ? 255 : 99` in an update (`:604`).
- `sendWholeBank` tests exactly 10009 and 10010 (`ActionSender.java:2007`).
- `::setversion` changes the version mid-session (`RegularPlayer.java:1293`), and the codec is chosen per packet. In
  fastrsc the profile, codec included, is fixed at login; a changed version moves only `contentEra` and
  `guessedClientVersion`'s reads. This is a deliberate difference, and only `::setversion` can show it.
- 2001scape (20010000) counts as custom for version enforcement (`LoginRequest.java:219`) but not for
  `isUsingCustomClient`. Its `maxServerId` is 0, so `GameStateUpdater.java:139` would divide by zero. It is not one
  of the 13 families.

Two are fixed instead, deliberate deviations (design §2): the skin-colour clamp reads the viewer's limit, where
upstream reads the described player's (`GameStateUpdater.java:997`, `:1005`, U56), and a custom client's shop lists
up to its own item limit, which upstream ignores (`ActionSender.java:1945`, U89).

### 5.6 fastrsc today

Appendix C maps each of fastrsc's 194 client tests to the upstream line it ports and the capability that replaces it.
All of them now read the profile. The family is read only by the protocol layer (`Codecs`, `ViewGenerators`) and the
login, which recognizes it. Where fastrsc still differs:

- `login/Logins.java` (`nonces`): only a 235 login writes a `logins` row. Upstream writes one for every login, a
  custom one with null nonces (`login/LoginRequest.java:271`). `PgCharacterStore.insertLoginAttempt` also skips a
  null nonce (`backbone/store/PgCharacterStore.java:593-595`), so the fix is in both.
- `GameServer.enterWorld` chooses ISAAC and the server configs by whether the login carried ISAAC keys, which is the
  login path that ran, as upstream decides (`LoginPacketHandler.java:145`, :557).
- A login of 204 and below whose code translates to 100 loads the player upstream, on a connection it closes
  (`LoginRequest.java:133-140`, :293-296). The two 100s upstream can send these clients are a database failure
  (:281-283) and the refusal while the server restarts or shuts down (:168-170, :230-233). fastrsc has no row to load on
  a database failure, and has no shutdown refusal for any client, so neither loads a player.
- The system-update countdown sent to 196 to 203 is upstream's, the whole seconds over 32 times 50
  (`Payload203Generator.java:160-163`): P7's ticks (design §2) were decided for 235. 69 to 177 map no
  system-update packet.
- A 93-to-177 login's blocks are held to the connection's session id as the handler reads it when the packet comes,
  the timer's draw or, before the draw, the first block's (`LoginPacketHandler.java:328-342`); the player keeps that id
  for its security blocks (:389).
- 69's game settings carry the PK mode and the changes left as `getPkMode` and `getPkChanges` read the cache
  (`Player.java:554-579`). With `uses_pk_mode` on and no count stored, upstream's first read stores 2; fastrsc sends 2
  without the store, PK mode not being modelled (a change of it is refused).
- A retro book's spell (38, 69) is `Inbound.Spell.RETRO` plus its place in the books, past any id a short carries. A
  world without its definition stops the cast there, as upstream's does (`SpellHandler.java:189-194`); one with it is
  refused as not modelled, as is the null spell an index past a book gives (an NPE upstream).
- An item past the client's `maxItemId` drops at its feet for 150 ticks, the player told so (`Inventory.java:115-122`),
  in the engine's add and content-api's; 115 and 140 meet it at once.
- `retroShopPrices`, `depletedRockScenery` and `tradeConfirmScreen` are read where upstream reads the version: the
  price a client expects and the actual cost line (`Shop.java:177-211`, `InterfaceShopHandler.java:208-213`), a
  depleted rock as its `perm_id` (`GameStateUpdater.java:1110-1122`), the first acceptance's flag and a trade done at
  once (`PlayerTradeHandler.java:183-219`) with the reminders at the window's opening (:125-170). No corpus trades a
  client with the screen against one without, or says `::oldtrade`.
- The logout confirmation (`Logout.java:12-21`) is handled, 38's and 69's logout.
- A login below 61 is of the version `::setversion` stored, when the cache holds one from 14 to 60
  (`LoginPacketHandler.java:455`, :1004-1016): of 38, 39 or 40 its profile is that version's
  (`Logins.playerVersion`); any other is refused at the join as not modelled (`WorldEntry.send`), as upstream would
  serve it the custom payloads on the u16 frames (`Player.java:2511-2513`). Only an imported cache holds the key, since
  `::setversion` is not built.

## 6. Login, per family

Five login paths serve the 13 families. Appendix D has the detail with citations: the first-frame classification,
the pre-login dispatch, the request's life, the framing after login, and the first packets per family.

| Family | Framing before / after login | Before the login packet | Login packet (opcode 0, relogin 19) | Credentials | Response (raw bytes) | After login |
|---|---|---|---|---|---|---|
| custom | u16 length (C→S counts opcode and payload, S→C counts its own two bytes too) both sides, no ISAAC; custom from the first frame | a separate connection: `00 01 13`, the configs (opcode 19, the RSA key among them), close | `u8` reconnect (unused), `i32` version, user line; a password line below 10010 or at 10069, else a `u8` mode (plain, two RSA blocks, none); `i64` uid; the limits; an Android byte | none or RSA | the code; close unless bit 0x40 | `SEND_SERVER_CONFIGS` first; the custom-only packets |
| 38, 69 | u16 both ways; classified at login | none: the login must come within 640 ms | `u64` name hash, 20-byte password, `i16` protocol (5 for 38, 6 for 39, 69 for 69); a 30- or 34-byte payload | none | `00 00`, then the code (the below-93 table); close unless 0 or 1 | the retro generators; logout confirm as `@sys@k` |
| 115, 140, 177 | RSC frames (1- or 2-byte length, the last payload byte before the opcode), clear opcodes | an unasked 4-byte session id at 640 ms | `u16` version, (140, 177: `i16` refer id), `u64` hash, three RSA blocks of 7 characters each carrying the session id, `i32` | RSA | `00`, then the code (the 93+ table); a bad block is 100 and a close | the session id kept on the player |
| 196, 198, 199, 201, 202, 203 | RSC frames; ISAAC after login, with the family's own retry table | opcode 32 `[02][hb][20]` asks for an 8-byte session id | `u8` reconnect, `u16` version, two skipped bytes, one RSA block: `10`, four ISAAC seed ints, `i32` uid, user and password lines | RSA | the code (93+ table); close if above 1 and not 25 | ISAAC both ways |
| 235 | RSC frames; ISAAC after login, retry table 235 and 175 | none | `u8` reconnect, `u32` version, `u16` + RSA block (keys, password, nonces), `u16` + XTEA block (nonces, username) | RSA and XTEA, nonce replay check | the code untranslated; close unless bit 0x40 | ISAAC; friends as one update each |

What is shared:

- **Session id.** It is drawn and stored for every connection (`net/RSCSessionIdSender.java:26-44`). A silent client
  gets 4 bytes; one whose first packet is opcode 32 gets 8; any other first packet suppresses it
  (`net/RSCConnectionHandler.java:37-46`, :67-93). Over WebSocket it goes as a binary frame (:31-42). If the HTTP
  upgrade has not arrived by then, it goes unframed, since `isWebSocket` is set at the first bytes
  (`RSCMultiPortDecoder.java:34-38`).
- **The pre-login gate.** A packet reaches `processLogin` only if `getLength() > 10`, or it is opcode 4 and above 8
  (`RSCConnectionHandler.java:105-107`).
- **The family.** The login path picks it from the first-frame classification, then the version in the packet
  (`LoginPacketHandler.java:82-141`). After the response, `loadingComplete` installs the framing that
  `authenticClient` selects: 183 and up is ISAAC, 93..182 RSC frames, 14..92 u16, -1 custom.

Upstream quirks on this path:

1. For 204 and below, the translated code 100 has bit 0x40 set, so a refused login still loads the player
   (`LoginRequest.java:138`, :293-296). That includes a banned 38 or 69 account.
2. Logins past the five per tick are dropped with no answer (`LoginExecutor.java:64-69`, :131-137).
3. A custom forgot-password with a username under 8 characters gets no answer (`RSCConnectionHandler.java:105`).
4. An authentic register from 178..203 gets no answer (`LoginPacketHandler.java:622`, :672).
5. The 178+ reconnect byte and the custom one are ignored; only opcode 19 is a reconnect (`LoginPacketHandler.java:133`,
   :196, :277, :473).
6. An outgoing wire opcode 19 is custom-framed in every family (`net/RSCProtocolEncoderMain.java:12-19`, :37).
7. The current custom client (10010) is refused as "client updated" under the stock config, whose `client_version`
   is 10009 with the version enforced (`ServerConfiguration.java:414-415`).

## 7. Transports

A transport moves frames only: it hands the game thread the bytes it read, in order, and writes what the game thread
gives it. `FrameDecoder` does all framing, for every transport.

The connection layer is a module of its own, `:net` (`net/src/main/java/fastrsc/server/net/`, the server's package
kept), which the server and the launcher (`docs/launcher-tunnel.md` §4) share: `Transport` and `SocketTransport` (the
accept, the TCP shards and the blocking path), `Connection` (the ordered outbound queue, its 4 MiB bound and the slow
peer's drop, U7, `close` and `closeAfterWrites`), `Wire`, `WebSocketWire`, `Tls`, `ProxyHeader`, `FrameDecoder`,
`Frame` and `NetEvent`. It depends on `:prelogin` alone (`FrameReader`, `Isaac`), on Java 26, the launcher's. What is
the game's stays in `:server`: the packet filter, `PreLoginGate`, the bot transport, and `ClientAddresses`, the
deployment's address rules, which the transport asks through `TrustedPeers` (`TrustedPeers.NONE` trusts no peer). A
TCP port may take an `Opener`, which reads what comes before the game's stream on a thread of the connection's own
before the host is told of it: the launcher's tells HTTP from the game there. Its tests are `:net`'s
(`SocketTransportTest`, `WebSocketWireTest`, `WebSocketInflateBoundTest`, `ProxyHeaderTest`, `TlsTest`); the test
client and certificate are its test fixtures (`WebSocketClient`, `NetFixtures`), which the server's tests take too.

### 7.1 TCP

`net/SocketTransport`: the game port's connections on non-blocking channels, read and written by a few platform threads
shared by every transport in the JVM (its shards); every other port's on blocking sockets, a reader and a writer per
connection on virtual threads. Upstream: `server_port` (default 43594), `TCP_NODELAY`, no keep-alive
(`Server.java:496-516`, `ServerConfiguration.java:416`).

### 7.2 WebSocket, as upstream serves it

- **Port:** `ws_server_port`, default 43494, when `want_feature_websockets` (default true); off when it equals
  `server_port` (`ServerConfiguration.java:416-425`). Every connection on it is a WebSocket one
  (`net/RSCMultiPortDecoder.java:35-38`, `Server.java:544-561`). fastrsc's `ConfigParser` reads the three already.
- **Pipeline** (`RSCMultiPortDecoder.java:54-67`): `OptionalSslHandler`, `HttpServerCodec`,
  `HttpObjectAggregator(65536)`, `HttpRequestHandler("/")`, `WebSocketServerCompressionHandler`,
  `WebSocketServerProtocolHandler("/", "binary", true)`, `WebSocketFrameHandler`, then the same `RSCProtocolDecoder`
  as TCP and `RSCProtocolWebEncoder`.
- **TLS:** optional per connection. `OptionalSslHandler` looks at the first five bytes and adds an `SslHandler` only for
  a TLS record (Netty 4.1.33), so `ws://` and `wss://` share the port. Its context is
  `SslContextBuilder.forServer(cert, key)` over `ssl_server_cert_path` and `ssl_server_key_path`, PEM X.509 and a PKCS#8
  key (`Server.java:1375-1391`), reloaded hourly when either file's mtime changed (`Server.java:477-490`, :1342-1373).
  Without both paths there is no context, and `new OptionalSslHandler(null)` throws `NullPointerException` at the first
  bytes of every connection, which closes it (`Server.java:491-493` only warns). So upstream's WebSocket port works only
  with a certificate.
- **HTTP:** the URI must equal `/`, ignoring case. Any other gets `200 OK`, no body, and the connection closes
  (`net/HttpRequestHandler.java:18-28`). Netty's handshaker answers a non-GET with 403, a version other than 13 with
  426, and a request without `Sec-WebSocket-Key` with 400.
- **Subprotocol** `binary`, selected when the client offers it; browser clients do
  (`orsc-teavm-client` `WebSocketConn.java:46`, `mudclient177-deob-teavm` `Socket.java:41`).
- **Compression** (`WebSocketServerCompressionHandler`, Netty 4.1.33): `permessage-deflate` or `deflate-frame`,
  whichever the client offers first.
  - permessage-deflate is level 6 with a client window of 15.
  - It grants `server_max_window_bits` of 8 to 15, since the JDK zlib reports window support.
  - It declines `server_no_context_takeover` and any unknown parameter, and takes `client_no_context_takeover` as
    false.
  - A server window under 15 needs JZlib, which is not in `server/lib`, so that connection fails at its first
    compressed frame. Browsers do not ask for one.
- **Frames:** maximum payload 65536. Ping, pong and close are the protocol handler's. A binary frame's payload goes to
  the decoder as stream bytes, so frame boundaries carry nothing. A text frame is echoed back upper-cased. Any other
  frame (a continuation) throws, which closes the connection (`net/WebSocketFrameHandler.java:27-39`).
- **Outbound:** one binary frame per packet (`net/RSCProtocolWebEncoder.java:16-20`). fastrsc writes one buffer per
  player per tick, so it sends one frame per flush. Both web clients join frames into one stream
  (`WebSocketConn.java:72-80`, :82-88), so they cannot tell the difference.

### 7.3 WebSocket in fastrsc

- `net/SocketTransport` listens on any number of ports, each with its `net/Wire`: `Wire.TCP` on `server_port`, and
  `net/WebSocketWire` on `ws_server_port`. A connection on either is the same `Connection`, with the same reader,
  writer, ordinals and `FrameDecoder`; `Connection.webSocket()` is the only difference above the wire.
- `WebSocketWire`, between the socket and `FrameDecoder`:
  - the TLS sniff on the first five bytes, then `SSLSocketFactory.createSocket(socket, consumed, true)` for a TLS
    record;
  - the HTTP upgrade and Netty's refusals (200 and close off `/`, 403, 426, 400), the `binary` subprotocol;
  - permessage-deflate and deflate-frame as Netty negotiates them, `Deflater`/`Inflater` with `nowrap`, level 6, context
    kept both ways; a server window under 15 fails at the first compressed frame;
  - frames: masking required (else close 1002), ping answered, close echoed, text echoed upper-cased (invalid UTF-8
    closes with 1007), a continuation ends the connection; out, one binary frame per flush.
- `net/Tls`: the PEM chain and PKCS#8 key, the first certificate's validity checked, reloaded on the hour when either
  file's modification time moved, the old context kept when a reload fails.
- No certificate: the listener does not start, and the log says which setting is missing (§9).
- Tests: `WebSocketWireTest` (the upgrade, refusals, stream framing, ping, close, a close after writes, compression,
  TLS and plain on one port) and `WebSocketLoginTest` (live, with `-Dfastrsc.dataRoot`: a custom client's join over TCP, `ws://` and
  `wss://` is the same packets in the same order; a 235 client logs in over all three). The test certificate is
  self-signed for `localhost`.

## 8. What a new revision needs

Five parts, none of them in the engine. Every one of upstream's families is built; these are what each one took.

1. **A decoder** (`protocol/revN/Parser`): its opcode map to `Inbound.Op`, its reads into the records (§3),
   upstream's null and throw cases exactly, and for an ISAAC family the possibly-valid table the frame decoder retries
   with. The differential test runs it against upstream's parser for every opcode and flag.
2. **A generator** (`protocol/revN/Generator`, a `protocol.Generator`): its `OpcodeOut` map (`opcode`, -1 for
   none) and the encoding of each message (`write`). That includes the WIRE branches upstream makes outside its
   codecs for this family (Appendix B.2), the bare-opcode cases (§4.1), and for 204 and below `@que@` before a quest
   message (`ActionSender.java:1255`). Its frame layout and cipher go in `Outbox`'s framing.
3. **A view generator** (`protocol/revN/ViewGenerator`, a `protocol.ViewGenerator`): the neutral view update's
   bytes (§4.3): offset and index widths, the retro byte layouts, the skipped ids past the client's range, the
   update packets' kinds and counts. Both generators and the decoder go in `Codecs`' switches.
4. **A login** (`login/revN`):
   - **Recognition:** where its first bytes fall in the first-frame classification (Appendix D §1.3), without
     tripping the custom rules (the size limits).
   - **Session id:** none, 4 bytes after silence, or the opcode 32 request and 8 bytes. Say whether the login checks
     it.
   - **The login packet:** its layout, how its version is found without colliding with the other layouts
     (`LoginPacketHandler.java:117-141`), and the credential crypto (plain, RSA blocks bound to the session id, one
     RSA block with ISAAC seeds, RSA with XTEA and nonces). Also the reconnect rule.
   - **The response:** the bytes before the code (`00 00`, `00` or none), the code table, the close rule, and the
     version gate.
   - **Account packets,** if it has them: register, forgot password, recovery. Their layouts, answers and closes.
   - **The handover:** the framing it switches to (u16, RSC, RSC with ISAAC), and the first packets in `sendLogin`'s
     order (Appendix D §4), each mapped or deliberately dropped by its generator.
5. **A profile:** its column of §5.2, built at login, with the client's limits where the client sends them.

Nothing else changes, but where upstream's game logic or view decides by the client and not only encodes: then the
decision is a capability, and the engine takes it from the profile, as 69's whole inventory for a slot's change
(`inventorySlotUpdates`) and 38's retro view (`retroView`, with `ViewGenerator.retroPlayersBegin` and `mobsCleared` for
its packets). The transports carry any family, and only a session id needs framing over WebSocket. A generator that
reads the world's data or settings takes the world (`Codecs.generator(family, world)`: 69's inventory, refused a null world),
and a family's framing is `Codecs.framing`. A corpus for a login bound to the session id (93 to 177) needs a driver that reads the
id first: `tools/rerecord` reads it off the socket and writes the login under it, every block drawn to the modulus'
length so the login's length, and the deliveries' offsets, hold for any id.

## 9. Hand-off

Phases A and B are done on branch `protocol2`.

**Phase A**
- `c916ebf`: P7, the 235 countdown as the ticks left (design §2), `SystemUpdateTest`.
- `02e5e46`: typed inbound messages (§3): `Inbound`, the custom parser (which takes over the handlers' length checks,
  fixing §3.3's three gaps), the 235 parser into records, the handlers on records. `ParserDifferentialTest` puts
  197,536 custom and 168,112 235 payloads through both reference parsers: no differences.
- `6f82c82`: `ClientProfile` (§5), chosen at login, replacing every client test outside the protocol layer, and
  backing content-api's `getClientLimitations` and `isUsingCustomClient` (`ClientProfileTest`).
- `e1c62e7`: WebSocket (§7.3), `WebSocketWireTest` and the live `WebSocketLoginTest`.
- At `9ee29d6` (main merged): `:server:test` 132, `:content-api:test` 21 and `:server:differentialTest` 11 pass
  (the live tests with the data root); shakeout 210/210, exit 226/226, 235 131/131.

**Phase B**
- `4e19b8a`: the messages as data, `protocol.Generator` per family (§4.1); `Outbox` frames with begin, end and
  cancel; `writeBits` through a long.
- `a403cc9`: the view (§4.3). `ViewUpdater` decides, `protocol.ViewGenerator` encodes straight into the
  outbox; appearance and chat blocks encoded once an epoch; the scenery and boundary passes skipped while nothing
  they read moved; the known appearances in `LocalPlayers` (`LongIntMap` gone); `appearanceKeepalive` and
  `echoesOwnChat` in the profile (§5.2). `ViewGeneratorDifferentialTest` checks the 235 mob, handler, clear and
  keepalive packets against `Payload235Generator`.
- At `a403cc9`: `:server:test` 132, `:content-api:test` 21, `:server:differentialTest` 15; shakeout 210/210, 235
  131/131, the full suite 1,077/1,078 (Legends `.16` at tick 100,106, the known one). At 1,000 clients the update
  phase is 20.6 and 21.9 ms against `main`'s 31.9 and 64.9 ms, the game thread's allocation 2.2 against 4.7 MB a
  tick (`docs/performance.md`, the protocol layer's pass).
- `0ce0d54`: `main` merged, Postgres the only store (`WebSocketLoginTest` boots on a scratch database). The tests
  133, 21 and 15 pass; on embedded Postgres, shakeout 210/210, 235 131/131, exit 226/226, the full suite
  1,077/1,078 (the same Legends file), the explorer 25/40 (the 15 others stop at the seven unbuilt facade methods, as
  on `main`).
- `46ed9af`: at most 255 players in a player's view (design §2): the cap tested before a player is added, the players
  past it unsent until there is room (`CrowdedViewTest`: 300 in one view). A player whose view update throws is
  logged and forced out and the tick goes on, as upstream's `sendUpdatePackets` catches it
  (`GameStateUpdater.java:88-91`). At `cf37692` (`main`'s design §2 merged): `:server:test` 134, `:content-api:test`
  21, `:server:differentialTest` 15; shakeout 210/210 and 235 131/131, unchanged, as no corpus reaches 256.

**Revisions 196 to 203** (branch `revisions`)
- `0e0ab1c`: the six families' shared layer, and 203 built. `protocol.rev203`: `Revision` (the six maps, the bank
  read without the magic number for 196 to 201, the friend world past 9 for 203), `Parser` (never throws: a short
  payload or an unmapped opcode is null), `Generator` (§4.2's branches for 204 and below: `@que@`, the trade request as
  an INVENTORY line, the friend list in one packet with 99 or 255 for this world, `Global$` and the sender),
  `ViewGenerator` (the known-player bit, appearances by hash, compressed chat), `LoginBlock`; `ChatCompression`,
  `StringUtil`'s chat code. The login of 178 to 204 (§6): `translateNewToOld`'s codes, the close and load rules,
  opcode 19's reconnect; the 8-byte session id after opcode 32; the client's known players. The harness names each
  family's opcodes by the login's version; `tools/rerecord` writes any of the six. The differential tests take each
  built family against its `Payload<version>Parser` and `Payload<version>Generator`: 20,622 payloads through the
  parser and `isPossiblyValid` at every length, 3,340 records and the opcode map, the view's mob, handler and clear
  packets, the decoder from the session request through a join; `ChatCompression` against `StringUtil`.
- `4efb755` (202), `8c8842e` (201: 200 and 201), `243ebbd` (199), `6a62ec9` (198: 197 and 198), `1c9bae6` (196):
  each family built in `Codecs`, with its corpus.
- Each family's corpus, `b62470c93-rev<version>` (its README): the same 49 of the 235 corpus' sources, 5,266 ticks,
  recorded by the reference at the stock `session_id_sender_timer` of 640, which the sources' 0 would break for these
  clients (the README's Boot). Each is CLEAN on the reference twice and on fastrsc's jar of `1c9bae6`, SAVED compared.
- At the stock timer for the other two families: `b62470c93-rev235-stock` and `b62470c93-custom-stock`, seven of the
  235 corpus' sessions each, rerecorded as 235 and kept custom (`tools/rerecord`'s client 10010, a source rerun under
  other settings). Both clients speak first, so the reference sends them no session id where the corpora at 0 send 4
  bytes. CLEAN on the reference twice and on fastrsc, SAVED compared.
- The branch's tests: `:server:test` 139, `:server:differentialTest` 77, `:harness:test` 92, `:rerecord:test` 12
  pass. The other corpora on `1c9bae6`'s jar: 235 131/131, shakeout 210/210, exit 226/226, the full suite
  1,077/1,078 (Legends `.16` at tick 100,106, the known one), the explorer 143/178 with the same 35 stops as at
  `bf6b950` (content-port §7.5).
- `834d527`, `main` merged (fixes3): the tests above, with `:server:test` at 143 and `:content-api:test` 29, pass; on
  its jar the six corpora 49/49 each, both stock corpora 7/7, 235 131/131, shakeout 210/210, exit 226/226, the full
  suite 1,077/1,078 (the same Legends file) and the explorer 174/178, its four stops fixes3's (content-port §7.5),
  SAVED compared on every clean file.
- For the lead to decide: whether 196 to 203's system-update countdown takes P7's ticks too; it is upstream's
  conversion (§5.6).

**Revisions 69 to 177** (branch `revisions2`)
- `327e905`: 115, 140 and 177 built. `protocol.rev177`: `Revision` (the three maps), `Parser` (throws on an unmapped
  opcode or a short payload, as upstream's, so the rest of the player's tick goes), `Generator` (sixteen skills and two
  game settings for 115, an inventory id past 736 as 0 for 140, 177's Global in brackets, 115's friend world 99 as 10),
  `LoginBlock` (93 to 177: the version short, the refer id past 135, three RSA blocks held to the session id),
  `Chat115` (115's word code: the parser's `wordsJag.txt` and `badwordsJag.txt` from the data root through `JagWords`,
  the generator's own 4,229 words); RSC frames with the opcode in the clear, 4 bytes of session id sent unasked; the
  view as 203's under a `Layout` per family.
- `ed6ab50`: 69 built. `protocol.rev69` (§2's u16 framing, the retro login through `getVersion`, the retro book's
  spells as `Inbound.Spell.RETRO`); the profile's `inventorySlotUpdates` and the whole stats for `skillUpdatePacket`
  false; the PK values and the hidden status the settings packets carry (§5.6).
- `cd90c24` (harness), `361bd74` and `c11cc3e` (`tools/rerecord`): the harness frames and names 38 to 177 by the
  login's version; the rerecord drives 69, 115, 140 and 177, reading a 93-to-177 connection's session id off the socket
  before it writes the login (§8).
- What the corpora met in the engine (§5.6): `5245a97` an item past the client's items drops to the ground; `c57a2a3`
  the logout confirmation; `4e554cb` a depleted rock as its rock before 157; `c5aeaf5` the shop price a client before
  205 expects and the actual cost line; `ebcdd9b` a trade without the confirm screen.
- The differential tests take each family against its `Payload<version>Parser` (115 20,692 payloads, 140 20,861, 177
  20,862, 69 21,114), its `Payload<version>Generator` (3,340 records and the opcode map each; 69's inventory from item
  definitions given both sides), the view's mob, handler and clear packets, and `RSCProtocolDecoder` from the login
  through a join; 115's chat code against `make115ChatMessage`.
- Each family's corpus, `b62470c93-rev69`, `-rev115`, `-rev140` and `-rev177` (its README): the 49 sources of the 196 to
  203 corpora, rerecorded by the reference at `session_id_sender_timer` 640. CLEAN on the reference twice and on
  fastrsc's jar of `ebcdd9b`, SAVED compared on every file.

  | corpus | ticks | connections | translated | dropped |
  |---|---:|---:|---:|---:|
  | `-rev177` | 5,266 | 64 (58 not opened) | 5,158 | 59: config requests 57, a packet before login 1, the tutorial skip (84) 1 |
  | `-rev140` | 5,266 | 64 (58) | 5,158 | 59: as 177's |
  | `-rev115` | 5,266 | 64 (58) | 5,125 | 92: 177's, the sleep word (45) 19 and the NPC command (202) 14 |
  | `-rev69` | 5,168 | 64 (58) | 5,012 | 205: 115's, the bank (22, 23, 212) 81, the spells (4, 50, 137, 229) 24, the second trade acceptance (104) 6, the prayers (60, 254) 2 |

- The branch's tests at `ebcdd9b`: `:server:test` 152, `:server:differentialTest` 114, `:harness:test` 97,
  `:rerecord:test` 16, `:content-api:test` 29. On its jar the four corpora 49/49 each, 196 to 203 49/49 each, both
  stock corpora 7/7, 235 131/131, exit 226/226 and the explorer 174/178 with fixes3's four stops (content-port §7.5),
  SAVED compared on every clean file.
- `cffbc66`, `main` merged (fixes4): `:server:test` 155, `:server:differentialTest` 115, `:harness:test` 97,
  `:rerecord:test` 16, `:content-api:test` 29 and `:backbone:test` 78 pass (the skips need a data root); on its jar
  the four corpora 49/49 each, 196 to 203 49/49 each, both stock corpora 7/7, 235 131/131, exit 226/226 and the
  explorer 178/178, SAVED compared on every file.
- Fixed as deliberate deviations (design §2): 69's inventory, which upstream writes as the world's first 35 item ids
  whatever the player holds (`Payload69Generator.java:226-252`, U48); 69's player chat, which upstream sends with no
  text, the generator having no case for its string (:307-325, U49); 69's private message length, a signed byte
  upstream (`Payload69Parser.java:264-275`, U50). The differential tests leave each out (69's inventory, the private
  messages of 128 bytes or more), and `rev69.InventoryTest`, `ChatTest` and `PrivateMessageTest` take them.
- Upstream's oddities kept: 69 has no logout
  request, bank, prayer or sleep word in its map; the 69 to 177 parsers throw where 196 to 203's return nothing; 69 to
  177 map no tick end (79) and no system update; a retro login's reads go on past the version's detection
  (`LoginPacketHandler.java:403-465`); 115 codes chat out in words the parser does not read in.
- For the lead to decide: a trade between a client with the confirm screen and one without, and `::oldtrade`, follow
  upstream (§5.6) but no corpus reaches them; a rerecord of 115 to 177 under three side-by-side jobs can time out
  waiting for a second connection's session id (#40 and #46 of `-rev177`, recorded alone at the second run).

**Revision 38** (branch `rev38`)
- `771e509`: 38 built (38, 39 and 40). `protocol.rev38`: `Revision` (Payload38Generator's map, 69's but
  SEND_INVENTORY_SIZE and SEND_YOPTIN), `Generator` (69's but the player's own inventory, nineteen retro skills by name
  with the influence from the quest points, the hiding points, the world info without the server index), `ViewGenerator`
  (the mobs as shorts and bytes, the clears by index, the appearances apart through `AppearanceRetroConverter`); the
  parser and login are 69's. What the engine carries, gated on the profile: `retroView` (§4.3, §5.3), the view's
  retro branches; `ViewGenerator.retroPlayersBegin` and `mobsCleared`; below 61 the version `::setversion` stored
  (§5.6). `Codecs.built` is gone.
- `6d4b408` (`tools/rerecord`): `Client69` serves 38 too, logging in with the protocol short 5.
- The differential tests take 38 against `Payload38Parser` (21,114 payloads, 69's test run on both parsers),
  `Payload38Generator` (3,412 records and the opcode map, the stats' prayer and magic edges among them; the influence
  against `questPointsToInfluence`), the
  view's mob, clear, handler and location-clear packets and `AppearanceRetroConverter` for every id, and
  `RSCProtocolDecoder` from a login of protocol 5 or 6 through a join.
- The corpus, `b62470c93-rev38` (its README): the 49 sources of `-rev69` at `session_id_sender_timer` 640, its client
  packets `-rev69`'s past the login's protocol short, and its drops `-rev69`'s. CLEAN on the reference twice and on
  fastrsc's jar, SAVED compared on every file. Three cooking files end sooner than their 69 twins: their items are
  past 38's 306 and drop to the ground (`Inventory.java:115-122`).

  | corpus | ticks | connections | translated | dropped |
  |---|---:|---:|---:|---:|
  | `-rev38` | 5,168 | 64 (58 not opened) | 5,012 | 205: as `-rev69`'s |

- At `18d9a9c` (`main` merged, the load module and docs): `:server:test` 155, `:server:differentialTest` 127,
  `:harness:test` 97, `:rerecord:test` 16, `:content-api:test` 29 and `:backbone:test` 78 pass (the skips need a data
  root). On its jar, whose classes are those of `771e509`'s: `-rev38`, `-rev69`, `-rev115`, `-rev140`, `-rev177` and
  `-rev203` 49/49 each, 235 131/131 and exit 226/226, SAVED compared on every file.
- Fixed as deliberate deviations (design §2): 38's NPC index modulo 1000 in the position packet (U53), a moving
  player's appearance sent once (U81), the retro NPC loops' invisibility test (U82).
- Upstream's oddities kept (§4.3): an NPC unregistered in the tick cleared as index -1; a fighting NPC of another player's
  cleared and shown again the same tick; `writeAppearanceByte`'s limit for 38 the modern
  scorpion's 144, which every signed byte passes (`AppearanceId.java:326-329`, `PacketBuilder.java:326-333`).
- The stats' getters, in every family. Every generator but 69's writes the prayer and the magic through
  `StatInfoStruct`'s getters (custom `PayloadCustomGenerator.java:221-222`, :247-248; 115, 140, 177, 203 for 196 to
  203, and 235 at their SEND_STATS cases), which mix in the good and evil prayers' and magics' fields at their default 1
  (`StatInfoStruct.java:35-55`, :144-188): a magic of 0 or less shows as 1, a max prayer or magic of 0 as 1, and a prayer
  of 0 or less as 0 where the world has prayers, else 1. 69 writes the fields (`Payload69Generator.java:121-122`,
  :139-140), so upstream differs between families there; 38 reads the good-and-evil getters, the same arithmetic. The
  experience getters change nothing (`MathUtil.java:5-7`). fastrsc wrote the levels as they are in every family; now
  `Outbound.Stats` carries the struct's `hasPrayDrain` and `computedInfluence` as `sendStats` fills them
  (`WorldEntry.stats`, `ActionSender.java:1648-1653`), with the getters' arithmetic (`shownCurrent`, `shownMax`), and
  each family's generator writes what upstream's does. `GeneratorCases` reaches the edges (a prayer and a magic of -1,
  0 and 1, their maxima of 0, with and without prayers), and `custom.StatsDifferentialTest` puts the custom generator's
  stats against `PayloadCustomGenerator`, with runecraft and harvesting too. No corpus had a level there. The appearance
  bytes' limits change nothing in any family, each above any signed byte (`PacketBuilder.java:326-333`). With it:
  `:server:test` 155, `:server:differentialTest` 128 (each family's generator test 72 cases more), `:harness:test` 97,
  `:rerecord:test` 16, `:content-api:test` 29, `:backbone:test` 78; on its jar `-rev38`, `-rev140` and `-rev177` 49/49
  each, 235 131/131 and exit 226/226, SAVED compared on every file.

**Next**
- The NPCs in view as an ordered set by index, as `LocalPlayers` is for players: `updateNpcs` walks a
  `LinkedHashSet` and tests `contains` for every candidate. An NPC's slot must not be reused while a view still
  holds the NPC; check that first.
- p99 at 1,000 on a quiet box: `protocol2`'s was above `main`'s first run both times (`docs/performance.md`).

**Decided by the lead**
- WebSocket framing out: one frame per flush, the design's one write per player per tick. No known client can tell.
- No certificate: the WebSocket listener refuses to start, with an error naming the missing setting. Upstream's
  listener accepts and then closes every connection at its first bytes, which no player can use either, and a
  misconfiguration should be loud.
- The text-frame echo (§7.2): copied, as upstream's.
- The three custom-path gaps (§3.3): fixed towards upstream. Matching upstream is the contract.
- Content-era tests (§5) stay a version number in the profile.

## Appendices

In `protocol-layer-appendices.md`:

- **A.** Every parser and generator case per family, each with its op or `OpcodeOut`, its struct and record, and
  the lines of its map entry and its case. Also the coverage counts, upstream's unreachable and shadowed cases, and the
  view updates per family.
- **B.** Each capability and every upstream branch it replaces, and the WIRE branches by packet. The 644 branches,
  one row each with condition, effect and class, are in `protocol-layer-branches.tsv`.
- **C.** fastrsc's 194 client tests: the upstream branch each ports, and the capability that replaces it.
- **D.** The login per family in full.

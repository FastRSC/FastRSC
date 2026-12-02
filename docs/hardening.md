# fastrsc: hardening against hostile clients

What a hostile or broken client can do to the server, on all 13 client families, over TCP and WebSocket, and what
fastrsc does about it. Upstream claims cite `File.java:line` at `273e630b6`; paths are under `server/src/com/openrsc/server/`
unless they start with `plugins/`. Netty claims are about the `netty-all-4.1.33.Final.jar` upstream ships in `server/lib`.

The user's policy (design §2): *"our intent is not to carry over such obvious bugs surrounding player handling, duping,
etc. However, what is critical to carry over are gameplay quirks that are 'authentic'."* So every finding is one of:

- **A. fastrsc failed where upstream does not:** fixed to upstream's failure mode exactly.
- **B. upstream itself harms the server or other players:** a minimal fix is proposed with its citation. It is
  implemented only where no well-behaved client can see it. B1 to B5 were decided by the lead on 2026-11-15 under the
  user's policy and are listed in design §2.
- **C. an upstream quirk a client can trigger that harms no one:** kept.

## 1. How it was checked

- **Parsers, malformed** (`server/src/test/java/fastrsc/server/protocol/MalformedDifferentialTest.java`, tag
  `differential`): every family's decoder, the one a player's packet goes through (`Codecs.decoder`), against the
  reference jar's parser of the same family, on 81,920 seeded mutations per family (every opcode, 160 each, under both
  settings of the world flags the parsers read): shapes every case reads (newline and zero-terminated strings, counted
  offers, shorts at their edges, walks, plain bytes) cut, extended, set to edge bytes and bit-flipped, each under the
  frame length the decoder gives upstream's parser. Each must come out null on both sides, the same record, or a throw on
  both. A throw of any `Exception` skips the rest of that player's tick on both sides (`Server.guardPlayer`,
  Server.java:673-685; `PlayerTick.guard`), so its class does not matter, but an `Error` would escape upstream's guard and
  end the whole tick (Server.java:758-759), so an `Error` from either side fails the test. Run with
  `:server:differentialTest -Pserver.referenceJar=.../b62470c93.jar`.
- **Handlers and sequences, against the reference** (`tools/rerecord`, `Hostile` and `Scenarios`): scripted custom clients
  drive the reference jar in lockstep and the reference records each session itself (`EmbeddedServer.recordTo`), so
  `rrec verify` holds fastrsc to the reference's bytes, digests and saved characters. Accounts come from the boot's
  `auto_create_accounts`; each player is set up with `::testreset` and then made an ordinary user (group 10). The
  scenarios send well-formed packets carrying hostile values and racing sequences (§4). A player the reference lets go
  (its handler threw) is logged in again and the scenario goes on. Each scenario is recorded on a Uranium world and a
  Coleslaw world (the custom features: equipment tab, notes, drop-X, custom banks, parties, clans, auction), from the
  explorer's boots. An `AUDIT` line per setup and per end gives every player's items, banked items and the ground's, to
  find dupes and losses. To record: `java -cp tools/rerecord/build/install/rerecord/lib/* fastrsc.tools.rerecord.Hostile
  <base.rrec> <reference.jar> <out dir> <log dir> [scenario...]`.
- **Transport and live behaviour**: unit tests (`FrameDecoderTest`, `SocketTransportTest`, `WebSocketWireTest`,
  `PacketFilterBoundsTest`) and live worlds (`HostilePacketsLiveTest`, with `-Pfastrsc.dataRoot`).
- **Nothing else moved**: with every fix in, the corpora replay clean: shakeout `e3d94fbab-9988c65ba-shakeout` 210/210,
  exit `ce5a5ce4c-78edf7901-exit.zst` 226/226, explorer `b62470c93-b5794460b-explorer.zst` 178/178, `b62470c93-rev235`
  131/131, `-rev203`, `-rev177`, `-rev69` and `-rev38` 49/49 each, and `b62470c93-hostile` 38/38.

## 2. Findings

| # | Class | Families | Input | Upstream | fastrsc before | fastrsc after | Test |
|---|---|---|---|---|---|---|---|
| A1 | A | all, TCP and WS | A read larger than the decoder's buffer after any frame was taken from it (e.g. a burst over 4 KiB) | Netty's cumulation grows to fit | `Arrays.copyOfRange(buf, start, n)` made the new buffer `start` bytes short: `ArrayIndexOutOfBoundsException` on the reader thread, the connection dropped | grows by the live bytes | `FrameDecoderTest.a_large_read_after_a_frame_grows_the_buffer_to_fit` |
| A2 | A | all, WS | A TLS record's first five bytes, then nothing | `SslHandler`'s 10 s handshake timeout from `handlerAdded`, which `OptionalSslHandler` calls at those bytes; the channel closes | the reader waited in `startHandshake` for good | the same 10 s deadline | `WebSocketWireTest.a_tls_handshake_that_never_finishes_is_closed_at_its_deadline` |
| A3 | A | all, WS | A connection the packet filter refuses (per IP, per second, banned) that is slow to send its upgrade | closed at once in `channelRegistered` (RSCConnectionHandler.java:125-133) | `closeAfterWrites` waited for the writer, which waited for the wire to open: a slow client kept refused connections, past every limit | a close before the wire opens closes the socket at once | `WebSocketWireTest.a_close_before_the_upgrade_ends_the_connection_at_once` |
| A4 | A | all | More than `packet_limit` packets waiting (100, 250 on Uranium and Coleslaw); an admin's host is exempt from `max_packets_per_second` | a packet that finds more than `packet_limit` waiting is dropped (Player.java:2401-2411) | `packet_limit` parsed and never read: the queue had no bound | the same test | `HostilePacketsLiveTest.past_packet_limit_waiting_a_packet_is_dropped` |
| A5 | A | all | A packet whose handler throws (e.g. a party invite of an index past 2000, KNOWN_PLAYERS with more than 500, any handler bug) | `PayloadProcessorManager.processed` catches it and answers false; the player is asked to leave, "Malformed packet!", and its next packets are handled (PayloadProcessorManager.java:151-171, Player.java:2515-2525) | only `MalformedPacket` and "not built" were caught: anything else ended the tick for every player (live: "exception in server tick", NPCs and updates unsent) | caught per packet, an `Error` too, which `Method.invoke` hands over as an exception (PayloadProcessorManager.java:165-168), the player asked to leave once any fight ends | `HostilePacketsLiveTest.a_handler_that_throws_asks_its_player_alone_to_leave_and_the_tick_goes_on`, `.a_handler_that_throws_an_error_asks_its_player_alone_to_leave_and_the_tick_goes_on`; `Hostile#targets`, `Hostile#magic`, `Hostile#settings` |
| A6 | A | all | What a player's walk-to action, step or logout throws | every stage guarded per player (`guardPlayer`, Server.java:673-685, :714, :731-733; pidless catching, GameStateUpdater.java:1406) | the tick's guard caught only `MalformedPacket` and "not built"; pidless catching and the logout phase were not guarded | every stage guarded | none: no known input throws there, the guard is defence; the hostile corpus runs through it |
| A7 | A | all | PLAYER_ATTACK, PLAYER_FOLLOW, PLAYER_USE_ITEM, PLAYER_INIT_TRADE_REQUEST, PLAYER_DUEL, PLAYER_CAST_PVP with an index below 0 or from 2000 | `World.getPlayer` indexes the list of 2000 and throws (World.java:263-265, EntityList.java:75-80): "Malformed packet!", the player leaves; the other clients' spell branch looks the player up before the spell's checks (SpellHandler.java:284-285) | treated as no player: a message or nothing, the player stays | indexed as upstream, at upstream's point in each handler | `Hostile#targets`, `Hostile#magic` |
| A8 | A | all | A spell index outside `spellMap` | `getSpellDef(null)` throws on `spellEnum.toString()` (EntityHandler.java:1044): "Malformed packet!" | a "not built" refusal: the replay stopped, live the player stayed | the same throw, contained as A5 | `Hostile#magic` |
| A9 | A | all | Any trade packet while a plugin runs and the player is not busy | `interruptPlugins` (PlayerTradeHandler.java:47) | not called | called | `Hostile#trade*` |
| A10 | A | all | A pre-login packet whose path throws | `channelRead` runs on the channel's IO thread; `exceptionCaught` closes that channel (RSCConnectionHandler.java:154-173) | the game thread's idle pass had no guard: the game thread would end | that connection is closed, the rest go on | none: no throwing path is known, the guard is defence |
| A11 | A | custom (Coleslaw) | Joining or leaving a party; creating, joining or leaving a clan | `Player.setParty` and `setClan` flag the appearance changed (Player.java:3622-3625, :3639-3642), so the player's appearance goes out again; a party leave sends SEND_EXPSHARED twice (Player.java:3136-3139, Party.java:65-66) | no appearance update; one SEND_EXPSHARED | the same flag at every `setParty` and `setClan` upstream makes, and the second packet | `Hostile#custom` (Coleslaw) |
| A12 | A | all | A menu answer of -1 to a plugin's open menu (`multi`) | `MenuReplyHandler` records -1 (MenuReplyHandler.java:18-21), and `Player.setOption(-1)` drops the menu handler (Player.java:1382-1387), so the plugin's poll finds none and cancels: the menu closes (a 252) and the conversation ends (Functions.java:364-366, :375-382) | the menu handler stayed: the menu stayed open and the plugin waited | the facade's `setOption` drops the handler at -1 | `Hostile#menus` |
| B1 | B | all | A packet the parser throws on, every tick (e.g. custom opcode 1), or a burst of them in one write, each tick's parse stopping at the first | `guardPlayer` clears the count after any stage that runs through (Server.java:675-676), and the logout stage runs for every player after the tick's (:731-733), so the three-tick kick (:680-682) never comes. The player's own events (prayer drain, poison, stat restoration, the wait to log out) are skipped for as long as it likes: prayers that never drain and boosts that never wear off while its fights, which are not its events, go on | the count cleared only by the tick's own stage; the third ask to leave waited for the fight to end, in an event the same failure skipped | the third such tick in a row also drops the connection, so the player's events run again and it leaves as a disconnected player does | `HostilePacketsLiveTest.three_ticks_of_packets_the_parser_throws_on_drop_the_connection`; `Hostile#parse-failures` diverges by design |
| B2 | B | all, TCP and WS | A stream whose head reads as a zero length (`00 00`, or `00` / `A0 00` on an authentic framing), then any amount of bytes | every framing waits for a length above zero (RSCProtocolDecoder.java:50, :120, :160, :252, :286, :314, :330) and never reads again; `ByteToMessageDecoder` keeps every byte that follows, without a bound, until the direct memory runs out | the same, on the heap | past the largest frame (65,537 bytes) such a stream's bytes are dropped; nothing more could ever be read from it, so no one can tell | `FrameDecoderTest.a_zero_length_head_is_stuck_for_good_and_what_follows_is_dropped`, `...an_authentic_zero_length_stalls...` |
| B3 | B | all, TCP and WS | A peer that keeps its connection and stops reading (sends heartbeats, so it is never idle) | Netty's outbound buffer fills to its high-water mark (64 KiB), the channel stops being writable, and from then on `processOutgoingPackets` returns before its `clear` (Player.java:2547-2549, :2565), so every later packet stays in the player's `outgoingPackets` (Player.java:695-699) on the heap, without a bound | the writer's queue, without a bound | past 4 MiB waiting (minutes of a crowded view's updates) the connection goes, as a dropped one does | `SocketTransportTest.a_peer_that_never_reads_is_dropped_past_the_queue_bound` |
| B4 | B | all | Connections that ask for the configs and close; connections from many addresses | `addPacket` keeps a closed connection's `Channel` in the filter's map until its player leaves (RSCPacketFilter.java:449-458, :464-472, World.java:907), so a config request's channel stays for good; every host's attempt lists stay once made (:438-447, :474-485, :562-571) | the same maps | a closed connection's packet times go with it; every 100 ticks the hosts whose attempts have aged out of their windows, and empty logged-in sets, are forgotten. No count changes | `PacketFilterBoundsTest` |
| B5 | B | all, WS | A `permessage-deflate` frame of 64 KiB that inflates to tens of MiB | Netty 4.1.33's `DeflateDecoder` has no `maxAllocation`: about 1,000:1 per frame | (already) a message past 65,536 bytes once inflated closes the connection, a deliberate deviation (design §2, U6) | kept; decided by the lead with B1 to B4 | `WebSocketWire.Deflate.decompress` |
| C1 | C | custom, 235, 38 to 177 | An opcode outside the family's map | the parser's `switch` on a null enum throws: the rest of the tick skipped (PayloadCustomParser.java:347-348, Payload235Parser.java:314) | the same | kept | `MalformedDifferentialTest` |
| C2 | C | 196 to 203 | Any malformed packet | the parsers never throw on any of 491,520 | the same | kept | `MalformedDifferentialTest` |
| C3 | C | all | Item, slot, NPC and object indices out of range, menu options past a menu, unknown prayers and settings, walks off the map or with hundreds of steps | refused with a "suspicious player" line, or a message, or nothing | the same | kept | `Hostile#items`, `#targets`, `#settings`, `#walks`, `#menus` |
| C4 | C | 196 to 203, 38, 69 | KNOWN_PLAYERS with more than 500 entries | `knownPlayerPids` is 500 long: the handler throws, "Malformed packet!" (KnownPlayersHandler.java:11-14, Player.java:158) | threw out of the tick (A5) | the first 500 kept (design §2, U86) | `KnownPlayersTest` |
| C5 | C | all, WS | A text frame | echoed upper-cased (WebSocketFrameHandler.java:28-31) | the same | kept (design §2) | `WebSocketWireTest` |

### Not found

The trade, duel, bank, shop and ground-item sequences in §4 came out the same on both sides, and their audits show no
dupe and no item lost that upstream's rules do not take: an offer is checked against the carried stack when made
(PlayerTradeHandler.java:290-297) and taken back at completion only by an item holding at least the amount offered
(Inventory.java:571-580, PlayerTradeHandler.java:376-381), so an offer of several of an unstackable as one entry is
refused there; drops, item spells and bank use are refused while a trade or duel screen is open (ItemDropHandler.java:23-26,
SpellHandler.java:253-257, PlayerTradeHandler.java:24-26).

### Not built, seen on the way

Not robustness findings, and left for the port: REPORT_ABUSE (`ReportHandler`), ON_BLACK_HOLE (`BlackHoleHandler`),
SEND_DEBUG_INFO (`ClientDebugHandler`) and interface option 13, the OpenPK points. All four are built in the fifth fixes
batch, as upstream answers each (`content-port.md` §7.5): the report's checks and replies (ReportHandler.java:19-86), the
black hole's teleport (BlackHoleHandler.java:15-34), nothing for the debug line (ClientDebugHandler.java:17-20), and the
points options (InterfaceOptionHandler.java:738-1026) with one deviation (design §2).

## 3. Outside this pass's files

Reported, not changed (the store's lane, `Logins`, `PgCharacterStore`):

- **Two saves of one character in one pass.** A trade's or duel's completion queues a save and a logout in the same tick
  queues the logout save; `Logins.runBetweenTicks` shuffles the pass's saves, so `saveAndRelease` can run first, and the
  other save is refused with `SessionLost` (`PgCharacterStore.held`). Live the refused save's player is already gone, so
  it is only a log line. In lockstep and test mode `Handoff.waiting` rethrows the failure on the game thread, so the tick
  fails: a replay of a trade completed and logged out of in one tick fails, depending on the shuffle's draw. Seen in a
  recording of `Hostile#trade-logout-same-tick` under another seed (`world 1 holds no session for character 1`).
- **Failures in waiting mode.** `Handoff.waiting` (design: "what fails throws there") turns any store or login-parse
  failure into an exception on the game thread, where live hands it to the callback, which closes the connection or lets
  the player go. A malformed authentic login replayed in lockstep would fail the tick, where live closes its connection.

## 4. The hostile scenarios

Each is a `Hostile#<name>.rrec` recorded on the reference (`b62470c93.jar`) from a Uranium boot
(`CoverageExplorerIT#quest-034[uranium].1`) and a Coleslaw boot (`CoverageExplorerIT#quest-019[coleslaw].3`) of the
explorer corpus, and verified with `rrec verify --target <fastrsc jar>`. All but `parse-failures` are kept as the corpus
`b62470c93-hostile/{uranium,coleslaw}` (38 recordings), which a fastrsc jar replays clean but `settings`, which reaches
U104 (design §2). `d34afa26b-hostile` holds the same scenarios recorded on the reference with U104's patch
(`jars/d34afa26b.jar`), all 38 clean. Ids and slots go through the edges
`-1, 0, 1, 29, 30, 31, 255, 1999, 2000, 4999, 5000, 32767, -32768`, amounts through
`0, -1, 1, 1000, 1001, 2^31-1, -2^31, 0x7FFFFC18`.

| Scenario | What it sends | Uranium | Coleslaw |
|---|---|---|---|
| `items` | item commands, use-with, equip and unequip, the equipment tab's and bank's slots, item on ground item, scenery, boundary, NPC, player and spell, drops, at every edge | CLEAN | CLEAN |
| `targets` | NPC talk, commands and attack; player attack, follow, trade and duel; scenery and boundary commands, ground-item takes and blinks; at edge indices and tiles off the map | CLEAN | CLEAN |
| `magic` | every cast packet with spells outside `spellMap` and at its edges, on targets that are not there; prayers on and off outside the list | CLEAN | CLEAN |
| `social` | chat of 0 to 4,000 noise bytes; friends, ignores and private messages to empty, own, absent, 300-character and markup names; a 3,000-byte private message; commands a user may not run, empty and 2,000 characters | CLEAN | CLEAN |
| `settings` | privacy and combat style at their edges; every game setting index and value; menu answers with no menu; appearance at its edges; recovery and details packets; every interface option | diverges by design at tick 17 (U104: game setting 3 refused, where upstream logs the player out) | the same |
| `bank` | withdraw and deposit at every id and amount edge (a bank of 2,147,483,000 coins), with the bank closed and open, deposit-all, presets at edge slots | CLEAN | CLEAN |
| `shop` | buy and sell with the shop closed and open, at edge ids, stocks and amounts | CLEAN | CLEAN |
| `trade` | offers empty, over-counted, of `2^31-1`, negative, zero, duplicated, of absent and unstackable items as a stack, of 13; accepts twice; completion into a full pack | CLEAN | CLEAN |
| `trade-races` | an offer changed in the tick of the other's accept, before and after it; a drop and an equip on the second screen; a trade with oneself | CLEAN | CLEAN |
| `trade-logout` | a logout between the two second accepts; a connection closed between them | CLEAN | CLEAN |
| `trade-logout-same-tick` | a logout in the tick of the completion (§3) | CLEAN | CLEAN |
| `duel` | rules at their edges, the same offers as `trade`, an offer changed after the first accepts, a logout once the duel starts | CLEAN | CLEAN |
| `duel-fight` | a staked duel fought to a death, the loser's connection closed mid-fight | CLEAN | CLEAN |
| `twice` | the same drop, take, equip, unequip, item command, withdraw and deposit twice in one tick; a withdraw after the bank closes; 60 heartbeats in a tick | CLEAN | CLEAN |
| `sleeping` | walks, drops, equips, chat and talk while asleep; sleep words empty, of 500 characters and wrong | CLEAN | CLEAN |
| `walks` | walks to tiles off the map and past its edges, with 200 steps, with an odd byte left over | CLEAN | CLEAN |
| `contested` | two players taking one stack in one tick; a drop and a take in one tick | CLEAN | CLEAN |
| `menus` | a shopkeeper's menu answered past its options, before them, with 30, and twice in one tick | CLEAN | CLEAN |
| `custom` | bank and inventory swaps and inserts at slot edges, the equipment tab, notes, drop-X at amount edges, and the party, clan and auction options with ids and names no client sends | CLEAN | CLEAN (after A11) |
| `parse-failures` | a packet the parser throws on, every tick, behind a prayer | DIVERGED by design (B1) | DIVERGED by design (B1) |

The same recorder's `staff-*` scenarios (`Staff`: moderation and the update countdown by staff of upstream's
groups) are the corpus `b62470c93-85b8b88-staff`, described in its README.

Each JVM of the recorder holds one reference at a time, and a reference booted after another in the same JVM can carry
NPCs over from it (a Coleslaw recording made after `custom` had 168 more NPCs at tick 0); each scenario above was
recorded in a JVM of its own or after scenarios that leave nothing behind, and its tick 0 agrees.

## 5. Upstream issues a player can trigger

For reporting upstream. None was run against a live server; each is read from the code at `273e630b6` and, where
marked, seen on the reference jar in lockstep. No dupe was found (§2, "Not found").

1. **A player's own events stop for as long as it likes** (B1; seen on the reference: `Hostile#parse-failures`, where
   the reference never lets the player go). Log in with the custom client, turn a prayer on, then send, every tick, one
   frame the parser throws on: opcode 1 with no payload (not in the custom map, so `isPossiblyValid`'s `switch`
   throws, PayloadCustomParser.java:347-348), or INTERFACE_OPTIONS (199) with option byte `ff`
   (PayloadCustomParser.java:878-879). `processIncomingPackets` throws, so `guardPlayer` skips the rest of
   `processTick` (Player.java:2413-2423): the walk-to actions, the player's events (prayer drain, stat restoration,
   poison), its movement and its chat. The logout stage then runs through and clears `failedTicks`
   (Server.java:675-676, :731-733), so the kick at three (:680-682) never comes. Packets sent ahead of the bad one in
   the same tick are still handled. The prayer points never fall and a potion's boost never wears off. The packets
   behind the bad one stay queued, so one write of 100 such frames (`packet_limit`) freezes 100 ticks. Every tick
   also logs an error with its stack trace.
2. **A stream that reads as length 0 is kept without a bound** (B2; no login). Open a TCP connection to the game
   port, send `00 00`, then send bytes without stopping. Every framing waits for a length above zero
   (RSCProtocolDecoder.java:50, :120, :160, :252, :286, :314, :330), and `ByteToMessageDecoder` keeps every byte that
   follows in direct memory, so a few such connections exhaust it for every channel. The same works inside
   WebSocket binary frames.
3. **A client that stops reading is buffered without a bound** (B3). Log in, keep sending heartbeats, and never read.
   Past Netty's 64 KiB high-water mark the channel is not writable, `processOutgoingPackets` returns before its
   `clear` (Player.java:2547-2549, :2565), and every later packet stays in `outgoingPackets` on the heap. The growth
   is about a view's updates per tick per account.
4. **The packet filter keeps what it has seen** (B4; no login). Open a connection, send the configuration request,
   close, and repeat. `addPacket` keeps the channel (RSCPacketFilter.java:449-458), and only a leaving player's
   channel is removed (:464-472, World.java:907). Each new address's connection, login and password attempt lists
   also stay for good (:438-447, :474-485, :562-571). The growth is slow: per connection and per address.
5. **A compressed WebSocket frame inflates without a bound** (B5; no login). Upgrade with
   `permessage-deflate` (RSCMultiPortDecoder.java:59), then send 64 KiB frames of compressed zeros. Netty 4.1.33's
   `PerMessageDeflateDecoder` has no `maxAllocation`, so each frame inflates in memory at about 1,000:1.

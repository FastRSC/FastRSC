# Upstream bugs found by fastrsc

Every bug in OpenRSC upstream that the fastrsc work found, for reporting upstream. Each one is listed once, with its
severity, who can trigger it, upstream's lines, a reproduction, a minimal fix in upstream's style, what fastrsc does
about it, and where it was found.

Where upstream's behaviour differs from Jagex's RSC, that is a separate list: `docs/upstream-inauthentic.md`, and the
protocol catalogue in `docs/authentic-replays.md` §8 (P1–P8, T1–T3). Those entries are not repeated here, except P4
and P7, which are also coding errors.

**Citations.** Every `File.java:line` is upstream at `273e630b6`, re-read in `~/projects/openrsc/openrsc-upstream` for
this report. Core files are under `server/src/com/openrsc/server/`, plugins under
`server/plugins/com/openrsc/server/plugins/`. Each file name is unique within `server/`; `World.java` is
`model/world/World.java`, not the client's. Where a fastrsc doc or commit cited another line, the line is corrected
here and the correction is listed under [Citations corrected](#citations-corrected).

**Reproductions.** Each says how far it was checked:
- *From source, not run live*: read from upstream's code only.
- *Seen on the reference*: it happened on the reference jar (upstream `273e630b6` plus lockstep and harness patches
  that are off on a stock server), in a recording, an IT or a bench. None of these ran against a live server.
- *Run in a differential test*: upstream's own parser or generator ran in fastrsc's `:server:differentialTest`.
- *Confirmed live*: it happened on live boots of the reference jar `b62470c93` and of stock upstream `273e630b6`
  (`com.openrsc.server.Server` with a stock conf, on localhost), driven by raw-socket clients. The lab, its
  scripts and its logs are in `~/projects/openrsc/tmp/confirm-u3-u19` (README.txt).

**Severity.**
- **critical:** a dupe, item loss, account takeover, or a server crash or hang that a player can trigger.
- **high:** a player-triggerable exception, a stuck state, or data loss on a crash.
- **medium:** wrong behaviour players see.
- **low:** a code smell, or unreachable on the shipped confs.

Three grading rules on top of those:
- An exception that only a modified client can cause, and that only ends the sender's own action or session, is
  graded low.
- A slow, unbounded memory leak is graded high. One that a client can grow fast is graded critical.
- A performance defect is graded high when it stalls every player's ticks or blocks logins at a realistic load,
  medium when it only costs capacity.

## Report these first

1. **U1. A second login of an online account leaves a copy whose poison death duplicates the inventory.** Log an
   account out while poisoned and at low hits. Log it in from two clients so both requests fall in one 50 ms login
   pass, or the second before the first's "Login Player" event runs. Both pass the online test (`LoginRequest.java:244`),
   both are loaded with their events started (`:139-140`, `Player.java:2077-2090`), and the second is dropped at its
   join (`World.java:672-673`). Its poison event keeps running under the shared username hash
   (`GameTickEventStore.java:125-135`) until the copy dies. The copy's inventory falls to the ground
   (`Player.java:2272-2281`), owned by the same hash, while the joined player still holds the same items. From source,
   not run live.
2. **U2. A login by a former name logs an online account in a second time, at will.** For an account whose name an
   inappropriate-name change or a released name took, log in with the former name and the account's password while
   the account is online. The lookup swaps in the account's name (`LoginRequest.java:182`, `:196`), but the online test
   keeps the typed name's hash (`:244-245`), so it passes. The account is loaded again and dropped at join, as in U1,
   with the same poison dupe and no race to win. From source, not run live.
3. **U3. A refused login from a client of revision 38 to 92 loads the named account without checking its password.**
   From one IP, send three retro logins (38, 39 or 69 protocol) naming any account within one second, with any
   password. The third the login thread validates is refused for the login rate (`LoginRequest.java:172`), before
   the password check (`:265`). The translated code is 100 (`RegisterLoginResponse.java:98-115`), whose 0x40 bit
   counts as success for clients up to 204 (`LoginRequest.java:293-296`). So the account is loaded and its events
   started (`:138-140`), and its "Login Player" event registers it (`ActionSender.java:2066-2068`) on the connection
   already closed (`LoginPacketHandler.java:438-441`). Where the rate limit is out of reach (Coleslaw's 40 a second
   against the login thread's 5 a tick, U28), ten wrong passwords from the IP, as custom-client logins, do it
   instead: every retro login from it for the next five minutes is refused for password guesses (`:208-210`) with
   the same 100.
   - If the owner is offline, a ghost holds the name, and the owner is refused "already logged in", for 30 s per
     attempt until the activity time-out (`GameStateUpdater.java:116-118`). Repeating locks the owner out.
   - The ghost stands where the owner logged out, so in the wilderness it can be killed for its items, which the
     logout save then loses.
   - If the owner is online, the copy is dropped at join with its events running: U1's dupe.
   - The same path takes in banned accounts and IP-banned hosts (`:212-215`, `:254-263`). Clients of 93 to 204 reach
     it during a restart or a shutdown's last 30 s (`:168-170`, `:230-233`), on worlds without `custom_sprites`:
     with it (Coleslaw, Cabbage) every client below 10000 is refused `CLIENT_UPDATED` first (`:218-227`).

   Found while writing this report, from `docs/protocol-layer.md` §6, quirk 1. Confirmed live (U3 below has the
   evidence): the ghost, the "already logged in" refusals, the 30 s and the lockout on Cabbage (rate) and Coleslaw
   (guesses), with 69 and 38 logins; the 93–204 path with a 203 login during a shutdown on Preservation.
4. **U4. OpenPK points mint coins.** On a world with `want_openpk_points`, ask a points reduce option for 536,870,912
   points. `amount * 4` wraps to a negative int (`InterfaceOptionHandler.java:747-748`; each option has the same
   line). The only amount check is for a negative amount (`:740`), and the wrapped value passes the experience and cap
   tests (`:965-990`). The player is granted 536,870,912 points (`:760`), the skill's experience wraps negative, and the
   Hits reduce adds 715,827,882 experience (`:752-753`). Converting the points gave the explorer 134,217,728 coins at
   OpenPK's ratio of 3 (`:930-961`). Seen on the reference (explorer round three, the `points` flow on OpenPK).
5. **U5. A connection that sends a zero length grows direct memory without a bound, no login needed.** Open a TCP
   connection to the game port, send `00 00`, then keep sending bytes. Every framing waits for a length above zero
   (`RSCProtocolDecoder.java:50`, `:120`, `:160`, `:252`, `:286`, `:314`, `:330`) and never consumes another byte, and
   Netty's `ByteToMessageDecoder` keeps all of them. A few such connections exhaust direct memory for every channel.
   It also works inside WebSocket binary frames. From source, not run live.
6. **U6. A compressed WebSocket frame inflates about 1,000:1, no login needed.** Upgrade to WebSocket with
   `permessage-deflate` (`RSCMultiPortDecoder.java:59`), then send 64 KiB frames of compressed zeros. Netty 4.1.33's
   `DeflateDecoder` has no `maxAllocation` (checked with `javap` on `server/lib/netty-all-4.1.33.Final.jar`), so each
   frame inflates to about 64 MB. From source, not run live.
7. **U7. A client that stops reading is buffered without a bound.** Log in, keep sending heartbeats so the player is
   never idle, and never read. Past Netty's 64 KiB high-water mark the channel is not writable, so
   `processOutgoingPackets` returns before its `clear` (`Player.java:2547-2549`, `:2565`). Every later packet then stays
   in `outgoingPackets` (`Player.java:694-699`), about one view's updates per tick per account. From source, not run
   live.
8. **U160. A member of a party that shares loot sees and takes every player's private drop.** On a world with parties
   (Cabbage, Coleslaw), form a party of two and have the leader send `::shareloot`. `belongsTo` then returns true for
   either member whatever the item's owner (`GroundItem.java:107-117`), so another player's drop shows from its first
   tick (`:147-149`) and the take is not refused (`GroundItemTake.java:61`). Upstream's fix, `dc246fad1`, is pending on
   `perf/ground-item-crowds`. Seen on the reference (the `share-loot` scenario of `docs/upstream-tracking.md` §5.2): a
   member took a third player's 100 coins in the dropper's private minute.
9. **U179. A plugin gives what a payment buys though it took nothing.** On a members world, in the Shield of Arrav's
   gang stages, hold a grey wolf fur and no fur and talk to Baraek: "Hello I am in search of a quest" and the wolf fur
   option both reach his fur purchase (`Baraek.java:38-41`, `:50-56`), which takes no fur and pays 12 coins
   (`:143-158`), as often as asked. The Khazard bartender's beer is free to a player with no coins
   (`KhazardBartender.java:26-28`): seen on fastrsc's live world (`KhazardBartenderLiveTest`); Baraek's from source.

## Summary

Area order within a severity: login and sessions, items and trades, combat, content and quests, commands, protocol
(per revision; "all" includes the transports), persistence and performance. "Corr." says whether a fastrsc doc's
citation was corrected.

| # | Bug | Sev | Area | Who | Upstream | Corr. | fastrsc |
|---|---|---|---|---|---|---|---|
| U1 | Double login: the dropped copy's poison death duplicates the inventory | critical | login | any player | `LoginRequest.java:244`, `:140`; `Player.java:2077-2090`, `:2272-2281`; `World.java:672-673`; `GameTickEventStore.java:125-135`; `PlayerSaveRequest.java:61` | no | fixes (design §2) |
| U2 | A login by a former name logs the online account in again | critical | login | owner of a renamed account | `LoginRequest.java:182`, `:196`, `:244-245` | no | fixes (design §2) |
| U3 | A refused retro login loads the account without its password | critical | login | a client of 38–92; 93–204 at shutdown without `custom_sprites` | `LoginRequest.java:172`, `:138-140`, `:293-296`; `RegisterLoginResponse.java:98-115` | no | does not load (no row on a refusal); design §2 |
| U4 | OpenPK points: `amount * 4` wraps, minting coins | critical | items | any player, OpenPK | `InterfaceOptionHandler.java:740`, `:747-753`, `:760`, `:930-961`, `:965-990`, `:1009-1016` | no | refuses it (design §2) |
| U5 | A zero-length frame head keeps every following byte | critical | protocol: all | anyone, no login | `RSCProtocolDecoder.java:50`, `:120`, `:160`, `:252`, `:286`, `:314`, `:330` | no | fixes (design §2, hardening B2) |
| U6 | `permessage-deflate` frames inflate without a bound | critical | protocol: WebSocket | anyone, no login | `RSCMultiPortDecoder.java:59` (Netty 4.1.33) | no | fixes (design §2, hardening B5) |
| U7 | A client that never reads is buffered without a bound | critical | protocol: all | any player | `Player.java:694-699`, `:2547-2549`, `:2565` | no | fixes (design §2, hardening B3) |
| U8 | One bad packet a tick freezes the sender's own events; the three-tick kick never fires | high | login | modified client | `Server.java:673-685`, `:731-733`; `PayloadCustomParser.java:347-348`, `:878-879` | claim corrected | fixes (design §2, hardening B1) |
| U9 | The packet filter keeps closed channels and every host's attempt lists | high | login | anyone, no login | `RSCPacketFilter.java:438-447`, `:449-458`, `:464-472`, `:474-485`, `:519-523`, `:562-571` | no | fixes (design §2, hardening B4) |
| U10 | Auction buys check and take coins off the game thread, not atomically | high | items | any player | `BuyMarketItemTask.java:55-77`; `Market.java:142-152` | no | keeps the work on the game thread (design §2 resolution) |
| U11 | Digsite trowel: `!= -1 \|\| != -2` is always true, 2 in 7 digs throw | high | content | any player | `DigsiteDigAreas.java:208`; `Functions.java:546` | yes | fixes (design §2) |
| U12 | A menu left unanswered indexes a list at -1 | high | content | any player | `DemonSlayer.java:211`; `CommunityInstructor.java:55`, `:79`, `:132` | no | fixes (design §2) |
| U13 | Custom-client sleep word drawn one past the list | high | content | any custom-client player | `CaptchaGenerator.java:83` | no | fixes (design §2) |
| U14 | A rank change naming the leader in another case leaves a leaderless clan | high | content | any clan leader | `InterfaceOptionHandler.java:455`, `:459-462`, `:476`; `Clan.java:82-116`, `:134-141`; `ClanManager.java:144-146` | no | fixes (design §2) |
| U15 | An invite from an unnamed party kicks the inviter | high | content | any party member, custom worlds | `InterfaceOptionHandler.java:511-527`; `PartyInvite.java:142`; `PacketBuilder.java:166-167`; `PartyManager.java:18-27` | no | fixes (design §2) |
| U16 | `::clankick` reads index 3 of a three-entry array | high | commands | any clan member | `RegularPlayer.java:565`; `Clan.java:18`, `:219` | no | fixes (design §2) |
| U17 | Party and clan commands throw outside a party or clan, or with no argument | high | commands | any player | `RegularPlayer.java:83`, `:537`, `:669`, `:768`, `:779`, `:796` | no | fixes (design §2) |
| U18 | The online monitor blocks the game thread; `::mip` sets its address to anything | high | commands | admin; operator | `Server.java:799-836`; `Admins.java:274-275` | no | n/a (no monitor) |
| U19 | With invisible NPCs on, an NPC removed twice in one pass forces the viewer out | high | protocol: all | any player, Coleslaw and Cabbage | `GameStateUpdater.java:211-227`, `:88-91` | no | fixes (design §2) |
| U20 | A save reads the live player on the login thread: torn rows on a crash | high | persistence | any player | `PlayerSaveRequest.java:43`; `PlayerService.java:88-101`; `LoginExecutor.java:62` | no | different design (rows built by the engine) |
| U21 | No shutdown hook: SIGTERM saves nobody | high | persistence | operator | `Server.java` (no `addShutdownHook` in `server/src`) | no | saves everyone on SIGTERM |
| U22 | Clan settings are written only at a clean shutdown | high | persistence | any clan leader | `World.java:439-443`; `InterfaceOptionHandler.java:497`; `ClanManager.java:159-182` | no | fixes (design §2) |
| U23 | A full game-log queue throws into game code | high | persistence | anyone, during a database stall | `MySqlGameLogger.java:37`, `:131`; `PlayerTradeHandler.java:461-469` | refined | n/a (own store) |
| U24 | One login thread: autosaves starve logins | high | persistence | operator (autosave), any player | `LoginExecutor.java:57-74`; `MySQLDatabaseConnection.java:116-126` | no | different design (store lanes) |
| U25 | Each login runs database round trips on the game's event thread | high | persistence | any player logging in | `World.java:678`; `MySqlGameLogger.java:135-137`; `LoginRequest.java:144-147` | no | none on the game thread |
| U26 | Every late tick runs `System.gc()` when any Discord feature is on | high | performance | operator | `Server.java:946-955`, `:976-977`; `DiscordService.java:548-549`; `GameEventHandler.java:216` | no | n/a |
| U27 | Chat snapshots for abuse reports grow until shutdown | high | performance | any player chatting | `World.java:166-167`, `:471`; `ChatHandler.java:84` | no | bounded when reports are built (lead) |
| U28 | Logins past five a tick are dropped unanswered | medium | login | any player | `LoginExecutor.java:64-69`, `:131-137` | no | fixes (design §2) |
| U29 | A former name's login is counted per IP and never taken back | medium | login | owner of a renamed account | `LoginRequest.java:289`; `PlayerSaveRequest.java:63` | yes | fixes (design §2) |
| U30 | The session id is sent by a raw thread per connection, racing the client | medium | login | operator (timer 0); 196–204 clients | `RSCConnectionHandler.java:43-44`, `:67`, `:77-93`; `RSCSessionIdSender.java:26-44` | no | tick-anchored (design §2 table) |
| U31 | The player hash index is a plain `HashMap` the login thread reads | medium | login | any player | `PlayerList.java:9`; `LoginRequest.java:244` | no | one thread |
| U32 | Logout removal, friend alerts and clan and party detach run on the login thread mid-tick | medium | login | any player | `PlayerSaveRequest.java:60-82` | no | at a tick boundary (design §2 table) |
| U33 | A ground item past a region edge cannot be taken | medium | items | any player | `GroundItemTake.java:64-65`; `ItemUseOnGroundItem.java:48`, `:67` | no | fixes (design §2) |
| U34 | Poisoned arrows and bolts below dragon never poison | medium | combat | any player | `RangeUtils.java:107-141`, `:212` | no | keeps |
| U35 | Every NPC aggroes at `aggro_range`: the behaviour is built before the id | medium | combat | any player | `Npc.java:127-128`; `NpcBehavior.java:47-63` | no | keeps |
| U36 | The post-login aggression grace compares milliseconds with seconds | medium | combat | any player | `NpcBehavior.java:394`; `PlayerService.java:180` | no | keeps |
| U37 | `Mob.nextStep` tests the current tile's Y block for a straight step | medium | combat | any mob | `Mob.java:339` | no | keeps |
| U38 | `CatGrowthTrigger` fires without a kitten and ends the player's NPC interaction | medium | content | any player | `Player.java:1950-1958`; `ScriptContext.java:411-430` | no | fixes (design §2) |
| U39 | Two plugins block one input; the order is per JVM | medium | content | any player | `PluginHandler.java:44`; `DragonSlayer.java:468-471`; `InvUseOnItem.java:362-364`; `Drinkables.java:31-33` | no | seeded order per boot (design §2 table) |
| U40 | Bad-luck mitigation's tiers in `HashMap` order: five unreachable | medium | content | any player, custom KBD | `BadLuckMitigation.java:34-39` | no | keeps |
| U41 | A party member logging out is dropped untold and keeps the party | medium | content | any party member | `Party.java:61-67` | no | keeps |
| U42 | Ungadulu's dialogue recurses until the plugin thread's stack overflows | medium | content | any player, Legends' Quest | `LegendsQuestUngadulu.java:504`, `:551`, `:606` | no | continuations (no overflow) |
| U43 | `::unban` of an online player logs it out as banned | medium | commands | moderator | `Moderator.java:1191-1196`; `GameDatabase.java:464-469` | no | fixes (design §2) |
| U44 | NPC loot events: a lifetime in ms multiplied again as minutes; the stop event stops itself | medium | commands | event staff | `HourlyNpcLootEvent.java:46`; `NpcLootEvent.java:156`, `:170-176` | no | fixes the lifetime (design §2); the self-stop, harmless, kept |
| U45 | Players in view pass 255 and the 8-bit count wraps | medium | protocol: all | any player in a crowd | `GameStateUpdater.java:374-376`, `:445-447` | no | fixes: 251 for an authentic client, 255 for the custom one (design §2) |
| U46 | System-update countdown drifts (truncated seconds) | medium | protocol: 235, 196–203 | operator (`::shutdown`) | `Payload235Generator.java:161`; `Payload203Generator.java:160-163`; `Server.java:991` | no | fixes (design §2, P7) |
| U47 | Stats: a magic of 0 shows as 1 (and prayer on worlds without prayers) | medium | protocol: all but 69 | any player | `StatInfoStruct.java:35-55`, `:144-188` | no | keeps |
| U48 | 69: the inventory packet is always item ids 0 to 34 | medium | protocol: 69 | a 69 client | `Payload69Generator.java:226-252` | no | fixes (design §2) |
| U49 | 69: player chat sent without its text | medium | protocol: 69 | a 69 client | `Payload69Generator.java:307-325`; `GameStateUpdater.java:796` | no | fixes (design §2) |
| U50 | 69: a private message's length is a signed byte | medium | protocol: 69 | a 69 client | `Payload69Parser.java:272-273` | no | fixes (design §2) |
| U51 | 115: chat encoded with another word list than it is decoded with | medium | protocol: 115 | a 115 client | `Payload115Generator.java:550-554`; `Payload115Parser.java:685-688` | no | keeps |
| U52 | 115: appearance bytes checked against 140's limit | medium | protocol: 115 | a 115 client | `Payload115Generator.java:494` | yes | keeps |
| U53 | 38: an NPC past index 1023 loses bits; its updates use the index modulo 1000 | medium | protocol: 38 | a 38 client | `GameStateUpdater.java:167`, `:187`, `:513`, `:527` | no | fixes (design §2) |
| U54 | 233–235: every appearance entry carries the viewer's appearance id (P4) | medium | protocol: 235 | a 235 client | `GameStateUpdater.java:844` | no | keeps (P4 waits on a real client) |
| U55 | 196–204: the known-players packet stores appearance ids as indices | medium | protocol: 196–203 | a 196–204 client | `KnownPlayersHandler.java:13` | no | fixes (design §2) |
| U56 | The skin colour is clamped to the described player's limit, not the viewer's | medium | protocol: all | custom players seen by authentic clients | `GameStateUpdater.java:997`, `:1005` | no | fixes (design §2) |
| U57 | WebSocket is on by default; without a certificate every connection fails | medium | protocol: WebSocket | operator | `ServerConfiguration.java:418`; `Server.java:491-493`; `RSCMultiPortDecoder.java:55` | no | refuses to start the listener (lead) |
| U58 | `requiresAppearanceUpdateFor` walks every known appearance for each player in view | medium | performance | any crowd | `Player.java:669-681` | no | a hashed lookup |
| U59 | The scenery in view is listed from the regions twice per viewer per tick | medium | performance | any player | `GameStateUpdater.java:1079`, `:1236` | no | rescans skipped while nothing changed |
| U60 | Three MySQL round trips per statement (`isValid` and `SELECT CURRENT_DATE`) | medium | performance | operator | `MySQLDatabaseConnection.java:91`, `:116-126` | no | n/a (Postgres) |
| U61 | bcrypt runs on the single login thread | medium | performance | any player logging in | `DataConversions.java:150-163`; `LoginRequest.java:189`, `:265` | no | off the thread (store branch) |
| U62 | A full world's shutdown save takes minutes | medium | performance | operator | `LoginExecutor.java:62` (one thread) | no | 10 s measured |
| U109 | `::ipmute <ip> 0` lifts the mute of every player online | medium | commands | super moderator | `SuperModerator.java:663-670` | no | fixes (design §2) |
| U110 | The statements only MySQL runs fail on SQLite: offline item removals, `::ipmute`'s lift, a mute-all's update | medium | commands | staff on an SQLite world | `MySqlQueries.java:112-113`, `:121`, `:170-173`; `MySqlGameDatabase.java:2792-2822` | no | runs them as MySQL does |
| U113 | A password change logs the old and new hashes | medium | persistence | anyone who reads the logs | `PasswordChangeRequest.java:105-106`; `RecoveryAttemptRequest.java:150-152` | no | fixes (design §2): audit rows without hashes |
| U63 | An unknown client version silently gets the custom codec | low | login | any client | `ActionSender.java:82-84`; `Player.java:2511-2513` | no | refuses the login |
| U64 | A custom forgot-password request with a short username gets no answer | low | login | custom client | `RSCConnectionHandler.java:105` | no | fixes (design §2) |
| U65 | An authentic registration from 178 to 203 gets no answer | low | login | a 178–203 client | `LoginPacketHandler.java:622`, `:672` | no | refuses it (design §2) |
| U66 | The stock config refuses the current custom client (10010) | low | login | operator | `ServerConfiguration.java:414-415`; `LoginRequest.java:218-222` | no | keeps |
| U67 | The PvP melee catch distance is truncated to an int | low | combat | any player | `Point.java:408-410`; `AttackHandler.java:103` | no | keeps |
| U68 | The ranged skill cape's damage never reaches twice the max | low | combat | any player | `CombatFormula.java:208-209` | no | keeps |
| U69 | Off a 640 ms tick, a respawned NPC waits 6 ticks to aggro where its comment says 1 | low | combat | any player, Coleslaw | `Npc.java:846-850`; `NpcBehavior.java:105` | no | keeps |
| U70 | Tutorial island's 200 fishing experience cap is set, then exceeded | low | content | new players | `Player.java:1818-1824` | no | fixes (design §2) |
| U71 | `BallProjectileEvent` never clears the benign-projectile attributes | low | content | any player | `BallProjectileEvent.java:13-17`; `BenignProjectileEvent.java:23-26`, `:36-41` | no | keeps |
| U72 | A party's join line compares names by reference, so it is never sent | low | content | party members | `Party.java:41` | no | fixes (design §2) |
| U73 | A party leave sends `SEND_EXPSHARED` twice | low | content | party members | `Party.java:65-66`; `Player.java:3136-3139` | no | keeps |
| U74 | `player_blocking 2` blocks the walker on its own tile | low | content | no shipped conf | `Region.java:228-235`; `PathValidation.java:631-632` | no | fixes (design §2) |
| U75 | `RangeEventNpc` never shoots | low | content | staff commands only | `RangeEventNpc.java:54`, `:61`, `:65-68`, `:88`; `RangeUtils.java:233-234` | no | fixes (design §2) |
| U76 | Plugins that throw on states only a test fixture makes | low | content | fixtures | `Npc.java:1126-1127`; `MageArena.java:75`, `:808`; `ErnestTheChicken.java:216`; `ShieldOfArrav.java:81`; `MagicInstructor.java:80` | no | fixes the guards (design §2); keeps the roam |
| U77 | `getPkChanges` writes a cache key when read | low | content | PK-mode worlds | `Player.java:566-579` | no | not modelled |
| U78 | `::becomenpc` leaks an NPC and its stat restoration event per use | low | commands | moderator | `PlayerModerator.java:1202`; `Npc.java:137` | yes | fixes (design §2) |
| U79 | `::shootme` and `::npcrangeevent` read the wrong arguments and test late | low | commands | admin | `Admins.java:2529-2554`, `:2580-2582` | yes | fixes (design §2) |
| U80 | Staff commands that throw on missing or wrong arguments | low | commands | staff | `RegularPlayer.java:467`; `PlayerModerator.java:840`, `:954`; `Development.java:765`, `:834`; `Admins.java:1199`, `:2612` | yes | fixes (design §2) |
| U81 | 38: a moving player's appearance is sent again every tick | low | protocol: 38 | a 38 client | `GameStateUpdater.java:320-328` | no | fixes (design §2) |
| U82 | 38: the retro NPC loops ignore NPC invisibility | low | protocol: 38 | a 38 client on Coleslaw or Cabbage | `GameStateUpdater.java:156`, `:178` | no | fixes (design §2) |
| U83 | Appearance-byte limits never apply: the value is cast to a byte first | low | protocol: all | none visible | `PacketBuilder.java:326-333`; `Payload38Generator.java:294` | no | keeps |
| U84 | The friend list's same-world number differs between the list and an update | low | protocol: 196–204 | a 204 client | `ActionSender.java:512`, `:604` | no | keeps |
| U85 | WebSocket text frames are echoed upper-cased | low | protocol: WebSocket | anyone | `WebSocketFrameHandler.java:28-31` | no | keeps (design §2 quirk) |
| U86 | `KNOWN_PLAYERS` with more than 500 entries throws | low | protocol: 38, 69, 196–203 | modified client | `KnownPlayersHandler.java:11-14`; `Player.java:158` | no | fixes (design §2) |
| U87 | 2001scape: the NPC index is taken modulo `maxServerId`, which can be 0 | low | protocol: 2001scape | 2001scape conf | `GameStateUpdater.java:137-139` | no | not a family |
| U88 | A `System.out.println` on every undecided frame | low | protocol: all | anyone | `RSCProtocolDecoder.java:49` | no | n/a |
| U89 | `showShop` ignores the custom client's item limit | low | protocol: custom | custom client | `ActionSender.java:1945-1947` | no | fixes (design §2) |
| U90 | Sleep words and fonts load in `listFiles()` order | low | persistence | operator | `CaptchaGenerator.java:96`, `:148`, `:377` | yes | fixes (design §2) |
| U91 | A skipped late tick skips its PID reshuffle; the SSL refresh runs on the game executor | low | performance | operator | `Server.java:717-719`, `:956-958`, `:484-490` | no | never skips (tick clock) |
| U92 | A finished plugin's event can live one more tick and swallow a click | low | performance | any player | `PluginTickEvent.java:43-58` | no | retires on its tick (design §2 table) |
| U93 | The event profile is counted and cleared in the same pass | low | performance | staff | `GameEventHandler.java:73-81` | no | fixes (design §2) |
| U94 | Discord monitoring's hourly limit is 3.6 s | low | performance | operator | `DiscordService.java:555` | no | fixes (design §2) |
| U95 | The chat cipher's scratch buffer is one static array | low | performance | multi-server JVMs | `StringEncryption.java:63` | no | n/a |
| U96 | `Region.equals` compares `regionY` with itself; `getPlayer`'s `includeSelf` is inverted | low | performance | none visible | `Region.java:292`, `:228-235` | no | keeps the behaviour |
| U97 | `Mob` overrides `equals` but not `hashCode` | low | performance | none visible | `Mob.java:1265-1278` | no | keeps the behaviour |
| U98 | `random(double low, double high)` returns `high - r * low` | low | performance | no caller | `DataConversions.java:486-487` | no | keeps |
| U99 | A group teleport reaches each player it moves twice | medium | commands | staff | `Event.java:1327-1350`; `Region.java:29`, `:102-104` | no | fixes (design §2) |
| U100 | The OpenPK points' Hits floor sets the current level, not the maximum | low | content | any player, OpenPK | `InterfaceOptionHandler.java:754-756`; `Skills.java:100-104` | no | fixes (design §2) |
| U101 | A player update over 5,000 bytes crashes the 235 client | high | protocol | any player of a 235 client, in a crowd | `GameStateUpdater.java:831-833` | no | fixes: each update within the client's buffer, appearances past it the next tick (design §2) |
| U102 | Other players' second names cut to one letter in a packet of 65 or more appearances | medium | protocol | any player of a 235 client, in a crowd | `GameStateUpdater.java:849-853` | no | fixes: full names (design §2) |
| U103 | A player who comes into view and speaks in the same tick has a nameless chat line | medium | protocol | any player of a 235 client | `GameStateUpdater.java:714-831` | no | fixes: every appearance first to every authentic family (design §2) |
| U104 | Game setting 3 overruns a three-entry array and logs the sender out | high | packets | any player of the custom client | `GameSettingHandler.java:117`, `PlayerSettings.java:108` | no | fixes (design §2) |
| U105 | A teleport while holding Ana in a barrel logs the player out | high | content | any player in Tourist Trap | `SpellHandler.java:1833`, `Functions.java:197` | no | fixes as the archives show (design §2) |
| U106 | A packet handler's exception, or an event's Error, is swallowed without a log line | medium | packets | operator | `PayloadProcessorManager.java:167-168`; `GameTickEvent.java:57-66`, `GameEventHandler.java:84-91` | no | logs it (`docs/hardening.md`) |
| U107 | Dying with the Family Crest gauntlets leaves a pair on the ground and gives back a new pair | medium | items | any player in Family Crest | `Inventory.java:504-510`, `:540-548` | no | keeps (upstream calls it authentic) |
| U108 | A baby-mode player who chats on a world with no Discord service is logged out | high | packets | any baby-mode player | `ChatHandler.java:40-44`; `PayloadProcessorManager.java:167-168`; `Player.java:2522-2524` | no | keeps the player, its line muted (design §2) |
| U111 | A timed ban or an unban matches its name with `LIKE`, unescaped | low | commands | none today | `MySqlQueries.java:168-169`; `MySqlGameDatabase.java:225-251`; `SQLUtils.java:4-6` | no | keeps |
| U112 | A ban's staff log names the banning staff member twice | low | commands | moderator | `GameDatabase.java:470-474` | no | fixes (design §2) |
| U114 | The daily shutdown's check logs a line and walks every event each tick | low | performance | operator | `Server.java:765`, `:900-920` | no | one check a tick, no line |
| U115 | `::serverstats` lists no events: their counts are cleared as they are made | low | commands | developer | `GameEventHandler.java:73-82`, `:147`; `Server.java:739` | no | fixes (design §2) |
| U116 | `::setversion` to a version of no family serves a retro client the custom protocol | high | protocol: 38–92 | any player on a retro client | `RegularPlayer.java:1276-1302`; `Player.java:2485-2513`, `:3948-3950`, `:3960-3964`; `PayloadCustomParser.java:346-348` | no | refuses the switch (design §2, lead) |
| U117 | Each possession adds a possession event; none before it is stopped | low | commands | event staff | `Mob.java:479-527`, `:542-588`, `:644-658` | no | fixes (design §2) |
| U118 | A Lain that stops itself leaves `isLain` true | low | commands | event staff | `Mob.java:559`, `:580`, `:1016-1018`; `PlayerModerator.java:1284-1286`; `Event.java:633-656` | no | fixes (design §2) |
| U119 | `::weird` casts what Lain possesses to a player | low | commands | event staff | `Event.java:651-656` | no | fixes (design §2) |
| U120 | `::reloadworld` clears every scenery and boundary block from the map | low | commands | admin | `Admins.java:263-265`; `WorldLoader.java:378`, `:452-555` | no | keeps the collision (design §2, user) |
| U121 | On SQLite, bank presets are saved as quoted text and never read back | medium | persistence | any player, SQLite with `want_bank_presets` | `JDBCDatabase.java:33-62`; `SqliteGameDatabase.java:147-187`; `bank_presets.xml:7-8`; `NamedParameterQuery.java:84-85` | no | reads them back, as upstream on MySQL does |
| U122 | A 233-to-235 client in the appearance screen is never timed out or autosaved | low | protocol | any player of a 233 to 235 client | `GameStateUpdater.java:63-76` | no | fixes (design §2) |
| U130 | The Mage Arena's battle mages never strike: their event calls a plugin-thread function and stops | high | content | any player training the god spells | `MageArena.java:211-244`; `Functions.java:609`; `GameTickEvent.java:60-62` | no | keeps it (the user's decision; not yet replayed) |
| U131 | Inspecting a Draynor Manor lever before any pull throws, and shows nothing | high | content | any player in Ernest the Chicken | `ErnestTheChicken.java:199-217`, `:220-226`, `:149-160` | no | fixes (design §2) |
| U132 | The Legends Quest flame wall spawns Ungadulu but hands its dialogue a null NPC | high | content | any player in Legends Quest | `LegendsQuestWallObjects.java:204-208`, `:213-218`; `LegendsQuestUngadulu.java:681` | no | fixes (design §2) |
| U150 | A gnome baller whose tackle is called off throws, and stands still that tick | high | content | any player on the gnome ball pitch | `NpcBehavior.java:285-293`, `:457-461`; `GameStateUpdater.java:1318-1320`; `Npc.java:975-977` | no | fixes (design §2) |
| U151 | A recovery attempt for a name with no account throws, and is refused as one without questions | high | login | anyone at the login screen | `RecoveryAttemptRequest.java:102-103`, `:169-172` | no | no password recovery (design §2) |
| U152 | The Staff of Armadyl is taken as any ground item: Temple of Ikov's take check throws | high | content | any player in the Temple of Ikov | `TempleOfIkov.java:542-547`, `:569-583`; `PluginHandler.java:209-222`; `Functions.java:630` | no | fixes as the archives show (design §2) |
| U153 | A recovery attempt's online check reads the account's database id as a world slot | high | login | anyone who recovers a password | `RecoveryAttemptRequest.java:112-122`; `World.java:263-265`; `EntityList.java:75-79` | no | no password recovery (design §2) |
| U154 | A Fishing Trawler trip that ends with an empty net leaves its crew aboard | medium | content | any player on the Fishing Trawler | `FishingTrawler.java:249-251`, `:309-332`, `:111-140`; `ExitBarrel.java:17-25`; `Murphy.java:223-238` | no | keeps (no throw, no evidence) |
| U155 | Mice to Meet You's side quest keeps its stage as a long, so every later read of it throws | medium | content | players holding Eak the Mouse, the event on or off | `EakTheMouse.java:211`, `:231`, `:249`, `:312`; `Death.java:382`, `:390`, `:396`, `:406`; `Cache.java:74-76`, `:87-100` | no | fixes (design §2) |
| U160 | A member of a party that shares loot sees and takes every player's private drop | critical | items | a party member on Cabbage or Coleslaw | `GroundItem.java:107-117`, `:147-149`; `GroundItemTake.java:61`, `:75`; `ViewArea.java:78` | no | fixes (design §2) |
| U178 | A plugin first runs after the rest of its tick: an item alched, dropped or used by then is still used, and taken for nothing | critical | items | any player who sends a second action in the tick of an item's use | `Player.java:2413-2423`; `ScriptContext.java:397-409`; `ItemDropHandler.java:24-27`, `:105-110`; `SpellHandler.java:241`, `:760-814`; `InvUseOnItem.java:297-305` | no | fixes (design §2) |
| U179 | A plugin gives what a payment buys though it took nothing: a payment gone by then, never checked or taken in part | critical | items | any player | `CarriedItems.java:93-124`; `ScriptContext.java:397-409`; `KhazardBartender.java:26-28`; `Baraek.java:38-41`, `:143-158`; `SwampToads.java:25-31`; `Certer.java:421-424` | no | fixes (design §2) |
| U161 | A login whose join throws leaves the player in the world half logged in | low | login | a player a super moderator gave an `openpk_points` with `::setcache`, on a world without OpenPK points | `LoginRequest.java:144-158`; `ActionSender.java:2067`, `:2116`, `:2166-2168`; `GameTickEvent.java:57-64`; `Cache.java:154-156` | yes | fixes (design §2) |
| U162 | A ring with no appearance wielded in the inventory fails the character's load | medium | login | a player wielding a ring of recoil to a dwarven ring in the inventory on Uranium or Preservation, where only staff make one | `Inventory.java:45-60`; `Player.java:3037-3040`, `:4061`, `:4078`; `PlayerService.java:72-78`, `:226-228` | no | fixes (design §2) |
| U163 | An authentic registration with no name or no password makes an account | medium | login | an authentic client, where `want_packet_register` is on | `CharacterCreateRequest.java:222-297`; `LoginPacketHandler.java:589-591`, `:623-654`, `:673-708` | no | refuses it (design §2) |
| U164 | A stack that passes 2^31-1 with a full inventory loses what would fill it; a noted stack's rest is un-noted | medium | items | any player holding a stack near 2^31-1 (coins, in practice) | `Inventory.java:194-224` (`:199`, `:201-211`, `:214`) | no | fixes (design §2) |
| U165 | A ban or a mute tests the target's rank only while the target is online | medium | commands | moderator | `Moderator.java:1240-1245`; `PlayerModerator.java:405-427`; `SuperModerator.java:511-524`, `:555-558`, `:614-627`, `:657-660` | no | tests the stored group (design §2) |
| U166 | A queued sleep word that accepts any answer throws on a world with special sleep words only | medium | sleep | a player a moderator queued a `!ACCEPTANY!` word for, where the data root holds `specialsleepwords/` and no `sleepwords/` | `SleepHandler.java:53-59`; `CaptchaGenerator.java:142-186`; `Moderator.java:1130-1135` | no | fixes (design §2) |
| U167 | The login gear check's drop of an item that fits nowhere throws, and the item stays worn | low | items | a player on Cabbage or Coleslaw wearing what its levels no longer meet, inventory and bank full | `Player.java:1105-1111`; `Default.java:148-154`; `DropObject.java:18`, `:60-77` | no | fixes (design §2) |
| U168 | An expired listing's claim is the amount first listed, not what is left | low | items | nobody: no listing expires (`TIME_LIMIT` at its maximum) | `Market.java:82-83`; `MarketItem.java:6` | no | fixes (design §2) |
| U169 | A sale the database refuses returns its items as new ones: notes un-noted, unstackables in one slot | medium | items | a seller on a world with the auction house whose listing the database refuses | `NewMarketItemTask.java:118-127` | no | fixes (design §2) |
| U170 | An auction house sale in a trade takes an offered item, and the trade's end then takes the other side's whole offer for nothing | high | items | a player on a world with the auction house trading with one who has the house open | `InterfaceOptionHandler.java:259-354`; `PlayerTradeHandler.java:375-415` | no | refuses it (design §2) |
| U171 | An auction house purchase or cancel of an item the client cannot show drops it to the ground | low | items | a player whose client knows fewer items than the world, buying or cancelling one past them | `BuyMarketItemTask.java:65-70`; `CancelMarketItemTask.java:44-52`; `Inventory.java:103-121` | no | fixes (design §2) |
| U172 | An auction house sale of more than two stacks' worth wraps its count and takes more than it lists | low | items | a seller holding a stack and more of one item, together past 2^31-1 | `NewMarketItemTask.java:83-103` | no | fixes (design §2) |
| U181 | A bank removal takes at most the last stack and says it took all: a withdrawal past a full stack gives more than it takes | low | items | a player banking more than 2^31-1 of an item (coins, in practice) | `Bank.java:148-182`; `Bankers.java:366-368`; `Certer.java:295-296` | no | fixes (design §2) |
| U180 | A gift to a player who has left the world is taken from the giver and given to nobody | low | items | a player whose cracker's partner, present's receiver or gnome ball's catcher logs out in the wait | `GnomeBall.java:63-74`; `ChristmasCracker.java:94-98`; `HalloweenCracker.java:141-167`; `Present.java:395-759`; `Inventory.java:112-114` | no | fixes (design §2) |
| U183 | Kaleb's pack of five dorm tickets is never sold: its option is tested as the sixth | low | content | any player at Shilo's hostel | `Kaleb.java:20-61` | no | fixes (design §2) |
| U184 | Glarial's amulet opens the Waterfall's statue with no runes placed: the check's loop never runs | low | content | any player in the Waterfall Quest | `Waterfall_Quest.java:798-818` | no | fixes (design §2) |
| U185 | With the Phoenix Gang question shown and only a grey wolf fur held, Baraek's quest and wolf fur options both sell a fur | low | content | a member in the Shield of Arrav's gang stages | `Baraek.java:24-58`, `:201-204` | no | fixes (design §2) |
| U187 | Ana's cart driver calls the guards with no mercenary near: the test is inverted, and the plugin throws on a null guard | high | content | any player in Tourist Trap's mining camp | `Tourist_Trap_Mechanism.java:889-909` | no | fixes (design §2) |
| U188 | The guards in Tourist Trap search anyone, take at most one key or the cell door key always or none, and the guards attacked never search | medium | content | any player in Tourist Trap jailed or sent to the desert by the guards | `TouristTrap.java:510-520`, `:1074-1079`, `:1236-1238`, `:2010-2020`, `:2263-2269`, `:2469-2471`, `:2682-2685`, `:3010-3082`; `Tourist_Trap_Mechanism.java:902-904` | no | fixes as the archives show (design §2) |
| U190 | The way to the desert is paced three ticks a line, and the mercenaries' never says the cart leaves | medium | content | any player sent to the desert by Tourist Trap's mercenaries | `TouristTrap.java:530-551`, `:3038-3055` | no | fixes as the archives show (design §2) |
| U192 | An attacked guard takes the player by which guard it is, not where it stands, and the cave's cell is a tile off | medium | content | any player in Tourist Trap who attacks a guard | `TouristTrap.java:3031-3056`, `:3082` | no | fixes as the archives show (design §2) |
| U191 | Captain Siad never attacks a player who comes for his plans | medium | content | any player in Tourist Trap who tells the captain it will take his plans | `TouristTrap.java:2108-2112` | no | fixes as the archives show (design §2) |
| U193 | An idle NPC starts a walk only when its own five-tick timer comes due, on a coin, and never in mid-walk | medium | combat | any player near a roaming NPC | `NpcBehavior.java:158-167` | no | fixes as the archives show (design §2) |
| U194 | Every NPC regains hits every 100 ticks; Jagex's demons and dragons regain them every 20, unicorns, imps, wolves, hounds and guards every 50, chickens every 150 | medium | combat | any player fighting a demon, a dragon, the King Black Dragon, a quest's demon, a unicorn, an imp, a wolf, a hellhound, a guard dog, the bouncer, a rowdy guard, a mercenary captain or a chicken | `StatRestorationEvent.java:60`, `:79-83` | no | fixes as the archives show (design §2) |
| U242 | A killed NPC comes back after its NpcDefs.json seconds, where Jagex's came back after its type's ticks, cut by the world's population: a man 96 ticks where Jagex's took 98, a chaos druid 138 where it took 98, a goblin 116 where it took 135 | medium | combat | any player killing NPCs on a world at Jagex's tick | `Npc.java:819`, `:836-860` | no | fixes as the archives show (design §2) |
| U228 | A dragon's breath at a fight's start draws its damage, drains no level, and shows a hit of 0 where Jagex's took a share and lowered levels | medium | combat | any player fighting a blue, black, baby blue or King Black Dragon, or Elvarg behind the shield | `DragonFireBreath.java:18-102`; `ElvargPrayerDrain.java:25-40`; `KingBlackDragonPrayerDrain.java:25-31` | no | fixes as the archives show (design §2) |
| U229 | The breath at a player casting at the King Black Dragon or Elvarg lowers ranged by a share of its maximum and nothing else, where Jagex's lowered more | medium | combat | any player casting or shooting at the King Black Dragon, or at Elvarg behind the shield | `RangeUtils.java:156-183`; `SpellHandler.java:1431-1458`; `Formulae.java:620-646` | no | fixes as the archives show (design §2) |
| U230 | An NPC walks onto a non-aggressive NPC's tile and past a mob beside a diagonal, and a blocked step drops its walk, where Jagex's NPCs never stepped onto one and waited behind it or stepped around | medium | combat | any player near NPCs that meet | `PathValidation.java:535-567`, `:671-686`; `WalkingQueue.java:93-96`; `Path.java:87-89`, `:112-122`; `NpcBehavior.java:78`, `:158` | no | fixes as the archives show (design §2) |
| U231 | An UndeadOne or a Rowdy Guard hunts only at `aggro_range` 1 but on every turn, and a Rowdy Guard catches in one turn with its line at the hunt's start, where Jagex's hunted a player who came within 4 tiles or whose fight ended there, and the guard caught in two turns, its line on each | medium | combat | any player near UndeadOnes or Rowdy Guards | `NpcBehavior.java:51-63`, `:105-131`, `:181-237`; `Npc.java:127-128`; `Rowdy.java:12-35` | no | fixes as the archives show (design §2) |
| U215 | `say` and `npcsay` wait 4 ticks for a line of 65 characters or more, where Jagex's waited 4 for a line enciphered in 39 bytes or more | medium | content | any player in a dialogue with a line of 65 characters or more under 305 bits, or one under 65 of 305 bits or more | `Functions.java:1148-1150`, used at `:267`, `:316`, `:676`; `RuneScript.java:252`, `:1322` | no | fixes as the archives show (design §2) |
| U216 | The free quests' messages wait a uniform 3 ticks, or none, where Jagex's waited 0, 3, 4, 5, 7, 8 or 15 by site, and some items move a tick off their lines | medium | content | any player at 37 scenes of 12 free quests | `BlackKnightsFortress.java:60-71`, `:193-199`; `CooksAssistant.java:86-87`; `DemonSlayer.java:273-274`, `:367-370`, `:390-392`, `:462-465`, `:706-715`, `:1113-1114`, `:1135-1136`, `:1291-1296`; `DragonSlayer.java:233-234`; `ErnestTheChicken.java:81-99`, `:111-112`, `:338-351`, `:501-502`; `ImpCatcher.java:79-89`; `KnightsSword.java:256-269`, `:329-331`; `PiratesTreasure.java:111-117`, `:202-203`, `:370-376`; `PrinceAliRescue.java:52-58`, `:301-315`, `:611-614`, `:752-753`, `:1257-1268`; `RomeoAndJuliet.java:116-118`, `:288-290`; `ShieldOfArrav.java:131-132`, `:156-159`, `:184-187`, `:372`, `:423`, `:483-510`; `VampireSlayer.java:164` | no | fixes as the archives show (design §2) |
| U217 | Leela, giving the key, ends the talk where Jagex's went on to the escape kit's | medium | content | any player in Prince Ali Rescue who holds the whole escape kit when Leela hands over the key | `PrinceAliRescue.java:750-756` | no | fixes as the archives show (design §2) |
| U220 | A Monk of Zamorak's curse waits a tick too long and takes a share of each maximum, where Jagex's took 1 + 6% of each current level | medium | content | any player who attacks a Monk of Zamorak or takes the wine near one | `Zamorak.java:73-93` | no | fixes as the archives show (design §2) |
| U221 | Bentnoze clicked leads the goblin generals' argument, where Jagex's Wartface always did | medium | content | any player who talks to General Bentnoze | `GoblinDiplomacy.java:61-164`, `:205-211` | no | fixes as the archives show (design §2) |
| U223 | With three beers the player tells Joe "it might be tough", where Jagex's said "must" | medium | content | any player in Prince Ali Rescue who gives Joe three beers | `PrinceAliRescue.java:300` | no | fixes as the archives show (design §2) |
| U224 | An emerald found while mining is "a emerald" | medium | content | any player who mines an emerald from an ordinary rock | `Mining.java:244` | no | fixes as the archives show (design §2) |
| U225 | Prospecting names the ore by its item, not in Jagex's words: "gold", "Silver", "Rocks" | medium | content | any player who prospects gold, mithril, adamantite, runite, silver or Tourist Trap's jail rocks | `Mining.java:180` | no | fixes as the archives show (design §2) |
| U226 | The anvil's line names the metal, where Jagex's never did | medium | content | any player who smiths at an anvil | `Smithing.java:325-331` | no | fixes as the archives show (design §2) |
| U210 | A swing at coal, mithril, adamantite, runite, gold, silver, copper, tin, clay or Tourist Trap's jail rocks gives ore at one linear chance for every ore, not Jagex's per ore | medium | content | any player mining | `Mining.java:383-385`; `Formulae.java:332-343` | no | fixes as the archives show (design §2) |
| U232 | A gem is drawn only on a swing that got the ore at the rock's level, 1 in 200, and splits 10, 20, 30 and 41 of 101, where Jagex's drew a gem table on every swing at any level, 1 in 256 (4 with the charged dragonstone amulet), mostly sapphires or a slip | medium | content | any player mining | `Mining.java:239-240`, `:338-349` | no | fixes as the archives show (design §2) |
| U234 | A click on scenery runs on the object of the click when the player gets there, whatever the tile holds by then: a rock emptied during the walk is mined, one back is not | medium | content | any player clicking scenery that changes before the player gets there | `GameObjectAction.java:55`, `:61-80`; `WalkToObjectAction.java:16-18`; `Mining.java:128`, `:193` | no | fixes as the archives show (design §2) |
| U235 | A rock stays empty for ObjectMining.xml's seconds, a fraction of Jagex's ticks: coal 41 ticks where Jagex's took 100, runite 1,408 where it took 2,400 | medium | content | any player mining | `Mining.java:293`; `ObjectMining.xml` | no | fixes as the archives show (design §2) |
| U236 | A swing at an empty rock shows the pickaxe, where Jagex's showed none | medium | content | any player who clicks an empty rock | `Mining.java:195-196` | no | fixes as the archives show (design §2) |
| U237 | A scenery changed twice before its respawn comes back on the first change's time and is registered again on the second's | medium | content | any player mining a rock, felling a tree or stealing from a stall another player takes in the same window | `Functions.java:533-535`, `:591-596`; `World.java:189-198`; `DelayedEvent.java:12` | no | fixes as the archives show (design §2) |
| U238 | Family Crest's gold rock gives perfect gold at any stage: its test before Boot compares the ore with the rock's id and never holds | medium | content | any player who mines Family Crest's gold rock before Boot tells of it | `Mining.java:193`; `Boot.java:27-33` | no | fixes as the archives show (design §2) |
| U239 | A taken ground-item spawn comes back after GroundItems.json's seconds, guessed per spawn, where Jagex's came back on its 2001 respawn class cut by the world's population | medium | content | any player taking a world spawn | `GroundItem.java:135-136`; `GroundItems.json` | no | fixes as the archives show (design §2) |
| U243 | A shop steps every item at once on its own rate and takes one of each sold item on every run, where Jagex's stepped each item on its own period on a world-wide 10-tick cycle and a sold item went one every 200 ticks | medium | content | any player who buys from or sells to a shop | `Shop.java:72-100`; `ShopRestockEvent.java:11-14`; `PluginHandler.java:107-114` | no | fixes as the archives show (design §2) |
| U211 | Lighting logs fails up to level 60, where Jagex's never failed from about 35 | medium | content | any player lighting logs | `Formulae.java:602-604`, `:349-360` | no | fixes as the archives show (design §2) |
| U200 | Prayer drains at a rounded rate and starts its fraction again at every level, off Jagex's 300 + 10 × bonus per point | medium | combat | any player using prayers | `PrayerDrainEvent.java:41`; `Skills.java:118-121`, `:351-353`; `Prayer.java:23`; `Admins.java:3276-3278`, `:3292-3294`, `:3436-3438`, `:3452-3454` | no | fixes as the archives show (design §2) |
| U201 | A hit after a stretch at full hits is healed on the next tick: the hits cycle stands still while hits are full | medium | combat | any player hit at full hits | `StatRestorationEvent.java:68`, `:113-115` | no | fixes as the archives show (design §2) |
| U202 | The movement timer runs on wall time, fights included: the warning 31 ticks early and the time-out 37 | medium | login | any player standing still | `GameStateUpdater.java:121`, `:129-133` | no | fixes as the archives show (design §2) |
| U204 | The chaos gauntlets add 1 to a bolt's maximum, where Jagex's added 1.5 | medium | combat | any player casting a bolt in the chaos gauntlets of Family Crest | `SpellHandler.java:1795-1800` | no | fixes as the archives show (design §2) |
| U203 | A spell whose maximum is a whole number hits it as often as any other value, where Jagex's hit it half as often | medium | combat | any player casting a strike, bolt, blast or wave of a whole-number maximum, or Crumble Undead | `CombatFormula.java:58-62` | no | fixes as the archives show (design §2) |
| U173 | A deposit into a full bank that holds none of the item takes it from the pack and banks nothing | medium | items | a player with a full bank at a banker's coin bank (a client below 72, or `coin_bank`), or at a certer's exchange into the bank (Cabbage) | `Bankers.java:379-381`; `CustomCerter.java:228-232`; `Bank.java:76-78` | no | refuses it (design §2) |
| U182 | A plugin advances a quest, opens a way or teaches for a payment it could not take | medium | content | any player | `CarriedItems.java:93-124`; `ScriptContext.java:397-409`; `ScotRuth.java:30-34`; `TeleportStone.java:99`; `DiskOfReturning.java:20`; `InspectNet.java:38` | no | fixes (design §2) |
| U174 | A player whose database id is 477 takes the King Black Dragon's breath behind the shield as a share of its hits | low | combat | the account of database id 477 | `DragonFireBreath.java:30`, `:73-76`; `Player.java:3610-3612` | no | fixes (design §2) |
| U175 | A combat spell at Lucien Edge without the Pendant of Armadyl logs the caster out | high | content | any player in Temple of Ikov | `SpellHandler.java:592-599`, `Functions.java:197` | no | fixes as the archives show (design §2) |
| U186 | An invitation accepted after its inviter left its clan as the last member joins the deleted clan | low | content | a player invited to a clan whose inviter logs out, logs in again and leaves it as its last member within the invitation's minute | `ClanInvite.java:99-108`; `ClanManager.java:53-56`, `:95-104`; `Clan.java:27-51`, `:76-77` | no | fixes (design §2) |
| U189 | `ifnearvisnpc` takes the last NPC in view order within `radius - 1`, where Jagex's took the lowest index within a wider reach | low | content | any player at the ten sites: Karamja's and Brimhaven's gangplanks, the Digsite's panning point, Tourist Trap's jail door, the Watchtower's ladder, bridge and north-west gate, the gnome course's second net and pipe, the tutorial's chicken | `Functions.java:609-627`; `BoatFromKaramja.java:79`; `BoatFromBrimhaven.java:78`; `Panning.java:61`; `TouristTrap.java:3283`; `WatchTowerObstacles.java:85`, `:342`; `WatchTowerGateObstacles.java:77`; `GnomeAgilityCourse.java:109`, `:128`; `MagicInstructor.java:46` | no | fixes as the archives show, at those sites (design §2) |
| U222 | The cook takes the egg first and the milk last, where Jagex's took the milk first and the egg last | low | content | any player who completes Cook's Assistant | `CooksAssistant.java:88-90` | no | fixes as the archives show (design §2) |
| U227 | At Grip's drinks cabinet the guard is the last in view order within 9 tiles, where Jagex's was the lowest index in the player's own zone | low | content | any player who opens or searches Grip's cupboard in the Heroes' Quest | `HerosQuest.java:655`; `Functions.java:609-627` | no | fixes as the archives show (design §2) |
| U233 | A login past the world list's 2,000 slots, an admin's or one validated while another waits for its join, is answered a success and left in no list, never saved or logged out | high | login | an admin, or any login from a host an admin logged in from, at a full world; any two logins validated before the next tick with one slot left | `LoginRequest.java:144`, `:202-205`, `:240-244`, `:289`; `EntityList.java:45-53`; `ActionSender.java:2068`, `:2166-2168`; `World.java:127`, `:676`; `Server.java:731-732` | no | refuses it (design §2) |
| U241 | An NPC roams upstream's box of its spawn, mostly five or ten tiles a side, its walks drawn within 8 tiles of where it stands, where Jagex's roamed its spawn tile plus or minus its type's one radius and drew over the whole square | medium | combat | any player near a roaming NPC: black knights, imps, unicorns, goblins, rats, guards, dark wizards and the rest of 88 types | `WorldPopulator.java:342-347`; `Npc.java:1122-1133`; `NpcBehavior.java:164-166` | no | fixes as the archives show (design §2) |
| U244 | An idle NPC walking at a tree, a rock or a wall's end on its diagonal stops there, where Jagex's stepped along it and walked on | medium | combat | any player near a roaming NPC among trees, rocks or fences: goblins, rats, unicorns, hobgoblins, scorpions, barbarians and the rest | `Path.java:110-123` | no | fixes as the archives show (design §2) |
| U245 | An NPC of 14 spawns roams upstream's box, stepping on 13 to 36% of its idle ticks, where Jagex's never stepped from the tile it stood on, 8 of them 1 to 3 tiles from upstream's start | low | combat | any player near Yohnus, the head wizard, Shilop and Wilough, Omart and Kilron, Gundai, the gnome pilot at 390,754 and the rest of 14 types | `WorldPopulator.java:342-347`; `Npc.java:1122-1133`; `NpcBehavior.java:164-166` | no | fixes as the archives show (design §2) |
| U246 | An NPC walks onto any floor, where Jagex's types restricted to outdoor or to indoor floor never stepped onto the other kind | medium | combat | any player near an NPC of 94 types at a building's edge: shopkeepers, bankers and barmaids at their doors, cows, sheep, camels, bears and bandits at barns, tents and fences, the Grand Tree's and West Ardougne's people | `WalkingQueue.java:66-112`; `NpcDefs.json` | no | fixes as the archives show (design §2) |
| U247 | An NPC at a spawn 2001 lacked roams upstream's box of it, mostly five or ten tiles a side, its walks drawn within 8 tiles of where it stands, where Jagex's roamed its start plus or minus its type's one radius and drew over the whole square | medium | combat | any player near a roaming NPC of 181 types at 1,277 spawns: goblins, rats, knights, imps, unicorns, bears and the rest | `WorldPopulator.java:342-347`; `Npc.java:1122-1133`; `NpcBehavior.java:164-166` | no | fixes as the archives show (design §2) |
| U248 | An NPC of 642 spawns starts and respawns 1 to 20 tiles from where Jagex's spawned, on a tile its NPC once stood on | medium | combat | any player near a moved spawn: barbarians, skeletons, thugs, goblins, guards, the Grand Tree's gnome locals, the Master Crafter and the rest of 223 types | `WorldPopulator.java:342-347`; `Npc.java:840-860`; `NpcLocs.json` | no | fixes as the archives show (design §2) |
| U249 | Eight spawns Jagex's world had are missing, a giant spider Jagex's lacked is there, and Ardougne's two farmers are the free farmer | low | combat | any player at a thug, barbarian, skeleton, bandit, goblin or dwarf spawn upstream lacks, in the wilderness at 272,299, or pickpocketing Ardougne's farmers | `WorldPopulator.java:342-347`; `World.java:672-682`; `NpcLocs.json` | no | fixes as the archives show (design §2) |
| U250 | An NPC of a type 2001 lacked roams upstream's box, where Jagex's of 37 such types kept a hard-edged range of their own, mostly smaller | medium | combat | any player near a banker, a gnome local or troop, a Khazard troop, an ogre, a fire giant, a thug or the rest of 34 types, at 450 spawns | `WorldPopulator.java:342-347`; `Npc.java:1122-1133`; `NpcLocs.json` | no | fixes as the archives show (design §2) |

Counts: critical 10, high 36, medium 95, low 63; 204 in all. U99 to U122, U130 to U132, U150 to U155, U160 to U175, U178
to U194, U200 to U204, U210, U211, U215 to U217, U220 to U239 and U241 to U250 came after the numbering by severity.

## Critical

### U1. Double login: the dropped copy's poison death duplicates the inventory

- **Who:** any player, with two clients on one account.
- **Upstream:** `LoginRequest.java:244` (the online test sees only the world list), `:139-140` (the copy is loaded and its
  events start), `Player.java:2077-2090` (poison, prayer drain and stat restoration started at `setLoggedIn(true)`),
  `World.java:672-673` (the second is not registered), `GameTickEventStore.java:125-135` (events by username hash),
  `Player.java:2272-2281` (the death drop), `PlayerSaveRequest.java:61` (the copy's events stop only at the joined
  player's logout save).
- **Reproduction** (from source, not run live): see "Report these first", item 1. The joined copy can pick the pile up,
  as the dead copy's drop is owned by the same hash.
- **Fix:** in `validateLogin`, refuse with `ACCOUNT_LOGGEDIN` while a login of the same hash is validated but not yet
  joined, and check the account's own hash, not the typed one; or start the login events only in `registerPlayer`
  once it returns true.
- **fastrsc:** fixes it (design §2, "A second login of an account already logging in or logged in"; user, 2026-11-14).
- **Found in:** plan.md "Decided by you"; design §2; backbone.md; commits `3904959`, `543f2b7`.

### U2. A login by a former name logs the online account in again

- **Who:** the owner of an account renamed for an inappropriate name, or whose released name another account took.
- **Upstream:** `LoginRequest.java:182` and `:196` swap `username` but leave `usernameHash` the typed name's
  (`LoginRequest.java:93-98`); `:244-245` tests that hash.
- **Reproduction** (from source, not run live): see "Report these first", item 2.
- **Fix:** after the swap, recompute the hash (`setUsernameHash(DataConversions.usernameToHash(username))`) at `:182`
  and `:196`, so the online test and the per-IP count (U29) use the account's.
- **fastrsc:** fixes it with U1's refusal, testing the account a name leads to (design §2, same entry; lead).
- **Found in:** content-port.md §7.5 (fourth batch); design §2; plan.md (fixes4); commits `60433ad`, `b302345`.

### U3. A refused retro login loads the account without its password

- **Who:** any client speaking the 38–92 login (38, 39, 40 or 69); clients of 93 to 204 during a restart or the last
  30 s of a shutdown, on worlds without `custom_sprites` (Preservation, not Coleslaw or Cabbage).
- **Upstream:** `LoginRequest.java:172` (login rate), `:208-210` (password guesses), `:212-215` (IP ban), `:254-263`
  (account ban), all before the password check at `:265`; `RegisterLoginResponse.java:98-115` (each translates to 100
  below 93); `LoginRequest.java:293-296` (100 has bit 0x40, so it counts as success up to 204); `:138-140` (loaded, events
  started); `ActionSender.java:2066-2068` (registered); `LoginPacketHandler.java:438-441` (the connection closed first).
  For 93–204: `LoginRequest.java:168-170`, `:230-233` give `WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS`, translated to 100 by
  `RegisterLoginResponse.java:72`.
- **Reproduction** (confirmed live on the reference jar and stock `273e630b6`, results in the lab's `results/`): see
  "Report these first", item 3. The ghost's connection was closed before `attachment.player` was set, so
  `channelUnregistered` never unregisters it (`RSCConnectionHandler.java:144-150`); the 30 s client-activity time-out
  does (`GameStateUpdater.java:116-118`, `Player.java:252`). What the runs showed:
  - Cabbage, from 127.0.0.2: three 69 logins naming an offline account, all with wrong passwords, are answered
    5, 5 and 100 (`00 00 64` on the wire). 5 is `CLIENT_UPDATED`: with `custom_sprites` every client below 10000 is
    refused at `:218-227` before its password is read, so a retro client cannot log in there at all, except this
    way. The server logs `Player Loaded: U3victim; Client Version: 69` and `response: 100`, then
    `Default.onPlayerLogin : [[Player:1:u3victim @ (125, 650)]]`. The same with 38 (protocol 5).
  - 0.4 s later an ordinary player beside the logout tile gets the friend update (online, status 6), sees `u3victim`
    enter view on that tile, and `::onlinelist` lists it. The ghost's timed events run (`Default.onTimedEvent` for
    it).
  - The owner's right password is answered 4, `ACCOUNT_LOGGEDIN` ("already logged in"), every 5 s. The ghost goes
    30.8 to 31.5 s after its refusal (`Requesting unregistration for u3victim: Client activity time-out`,
    `Removed player u3victim`); the owner's next try logs in. Three rounds of three logins kept the owner out 93 s
    (18 refusals). Cabbage counts no password guess for these logins, so the rounds can go on for ever.
  - Coleslaw (40 logins a second): one IP never trips `:172`, the login thread validating at most 5 logins a tick
    and dropping the rest (U28). Ten wrong-password custom logins from the IP (each answered 3), then one 69 login:
    answered 100 for password guesses (`:208-210`), loaded and registered the same way, the owner refused for 31 s.
  - Shutdown: an admin's `::shutdown 30`, then a 203 login and a 69 login with wrong passwords. On Preservation both
    are answered 100, loaded (`Player Loaded: u3victim; Client Version: 203`) and listed online, the owner is
    answered 24 from another host, and the shutdown saves both ghosts with the attacker's address as `login_ip`.
    On Cabbage both are answered 5 and nothing loads: `:218-227` comes before `:230-233`.
  - Not run: a banned account or an IP-banned host, an online owner (U1's dupe), a ghost killed in the wilderness.
- **Fix:** make `isLoginSuccessful` true only for 0 and 1 below 205, or test the untranslated code:
  `return (loginResponse & 0x40) != 0 && clientVersion > 204 || (loginResponse == 0 || loginResponse == 1) && clientVersion <= 204;`.
- **fastrsc:** loads nothing on a refusal, since every refusal is answered with no row (`Logins.java:1291-1294`);
  `protocol-layer.md` §5.6 notes only the database-failure and shutdown cases. Design §2, "A refused login loads
  nothing" (`docs/deviations.md`, U3).
- **Found in:** this report, from `protocol-layer.md` §6 (quirk 1) and §5.6.

### U4. OpenPK points: `amount * 4` wraps, minting coins

- **Who:** any player on a world with `want_openpk_points` (OpenPK; none of the four live confs).
- **Upstream:** `InterfaceOptionHandler.java:740` (only a negative amount refused), `:747-748` (the product, the same in
  each reduce and increase option), `:752-753`, `:760` (points granted), `:930-961` (points to coins), `:965-990` (the
  checks the wrapped value passes). An increase passes its checks on the wrapped value too (`:1009-1016`: the points
  needed are a quarter of a negative number, and the cap tests pass on it); it lowers the stat's experience and takes
  the points below zero, which buy no coins (`:945`).
- **Reproduction** (seen on the reference, explorer round three's `points` flow): see "Report these first", item 4.
- **Fix:** compute in `long` and refuse past the cap before any change:
  `long amountx1 = (long) amount1 * 4; if (amountx1 > Integer.MAX_VALUE) { player.message("Please enter a smaller number."); return; }`,
  in every option.
- **fastrsc:** refuses an amount of 2^29 or more for a stat option as a negative one is refused, a deviation decided
  by the lead under the user's dupe policy (design §2; `fixes5`, `0781144`). Points for coins keep upstream's `long`
  arithmetic and adjustment.
- **Found in:** content-port.md §7.5 (round three), §7.7.

### U5. A zero-length frame head keeps every following byte

- **Who:** anyone who can open a connection; no login.
- **Upstream:** `RSCProtocolDecoder.java:50`, `:120`, `:160`, `:252`, `:286`, `:314`, `:330` (each waits for
  `length > 0`).
- **Reproduction** (from source, not run live): see "Report these first", item 5.
- **Fix:** close the channel when a length of 0 is read, as no framing has an empty frame:
  `if (length == 0) { ctx.close(); return; }`.
- **fastrsc:** drops such a stream's bytes past the largest frame (design §2 on `hardening`, "What a hostile client can
  do to the server"; hardening.md B2).
- **Found in:** hardening.md §2 B2 and §5 item 2 (branch `hardening`).

### U6. `permessage-deflate` frames inflate without a bound

- **Who:** anyone; no login.
- **Upstream:** `RSCMultiPortDecoder.java:59` (`WebSocketServerCompressionHandler`); Netty 4.1.33's `DeflateDecoder` has
  only `DeflateDecoder(boolean noContext)`.
- **Reproduction** (from source, not run live): see "Report these first", item 6.
- **Fix:** upgrade Netty to a release whose `WebSocketServerCompressionHandler` takes a `maxAllocation`, and pass 65536;
  or drop the compression handler.
- **fastrsc:** closes a connection whose message inflates past 65,536 bytes (design §2 on `hardening`; hardening.md B5).
- **Found in:** hardening.md §2 B5, §5 item 5.

### U7. A client that never reads is buffered without a bound

- **Who:** any logged-in player.
- **Upstream:** `Player.java:694-699` (`write` queues while the channel is open), `:2547-2549` (returns while not
  writable), `:2565` (the `clear` it skips).
- **Reproduction** (from source, not run live): see "Report these first", item 7.
- **The same hold loses a slow client's logout.** A client more than the 64 KiB mark behind at its logout or kick has
  the confirm (`Player.java:2721`) and that tick's packets held. The login thread's save, within its 50 ms
  (`LoginExecutor.java:57-73`, `:84`), takes the player out of the world and clears `loggedIn`
  (`PlayerSaveRequest.java:60-68`), so no later tick writes them, and the close 2.5 s on (`World.java:895-916`,
  `Player.java:811-816`) drops what Netty still holds. The client never gets its last ticks or the confirm, and sees
  its connection lost.
- **Fix:** past a bound on `outgoingPackets` (a few MiB), unregister the player as a disconnect:
  `if (!channel.isWritable() && outgoingPackets.size() > MAX_QUEUED) { unregister(UnregisterForcefulness.WAIT_UNTIL_COMBAT_ENDS, "Client not reading"); }`.
  For the logout, write what is held before the player leaves the world, writable or not.
- **fastrsc:** hands each tick's bytes over as they are made, with no hold-back, so a logout's last ticks and confirm
  follow the backlog until the 2.5 s close; drops the connection past 4 MiB queued (design §2 on `hardening`;
  hardening.md B3).
- **Found in:** hardening.md §2 B3, §5 item 3.

### U160. A member of a party that shares loot sees and takes every player's private drop

- **Who:** any member of a party of two or more whose leader shares loot, on a world with parties (`want_parties`:
  Cabbage and Coleslaw).
- **Upstream:** `belongsTo` (`GroundItem.java:107-117`) walks every player in the world and returns true when one of
  them is in the player's party and the leader shares loot. The player is one of them, so the test never looks at the
  item's owner: every ground item belongs to such a player. `isInvisibleTo` returns false at once (`:147-149`), so
  another player's drop shows from its first tick, not after 64 seconds. The take handler refuses only an invisible item
  (`GroundItemTake.java:61`), and so does `getVisibleGroundItem` (`ViewArea.java:78`). The party clause also runs
  before the iron man's own-death-pile test (`GroundItem.java:119-126`), and it lifts the iron man's refusal of player
  kills' loot in the wilderness (`GroundItemTake.java:75`).
- **Reproduction** (seen on the reference, `Hostile`'s `share-loot` scenario on Coleslaw): two players form a party,
  and its leader turns loot sharing on with `::shareloot`. A third player, in no party, drops 100 coins on the second
  member's tile. Both members are sent the coins at once, and the second takes them during the dropper's private
  minute. On a reference with `dc246fad1` neither member is sent them and the take does nothing
  (`docs/upstream-tracking.md` §5.2).
- **Fix:** test the owner, not every player. Upstream's own fix, which is pending on the branch
  `perf/ground-item-crowds` (`dc246fad1`) and is not on `develop`, does that: the owner must be online and in the
  player's party.
- **fastrsc:** fixes it (`model/GroundItem.belongsTo`), a design §2 deviation the user decided, as `dc246fad1` has it:
  an item is a member's only while its owner is online and in the same party. The bump that brings that commit in
  retires the deviation. `LootShareLiveTest`; `cda2d0c3c-hostile`'s `Hostile#share-loot`.
- **Found in:** `docs/upstream-tracking.md`, the dry run of `perf/ground-item-crowds`.

### U178. A plugin first runs after the rest of its tick: an item alched, dropped or used by then is still used, and taken for nothing

- **Who:** any player who sends, in the tick of an item's use (on an item, scenery, a boundary, an NPC, a player or a
  ground item) or of an inventory option, a second action that takes the item: a spell on it, a drop of it sent first,
  another use of it. Two clicks in one tick, from any client.
- **Upstream:** a plugin first runs in its owner's event pass, after the player's later packets of the tick and the
  plugins queued before it (`Player.java:2413-2423`), and the owner is busy only from that run
  (`ScriptContext.java:397-409`), so the packet handlers' busy test lets the second action through
  (`ItemDropHandler.java:24-27`, `SpellHandler.java:241`). An item spell takes the item at once
  (`SpellHandler.java:760-814`, `:1064`, `:1103`); a drop queues its own plugin, which runs first
  (`ItemDropHandler.java:105-110`, `Mob.java:1228-1237`). The use's plugin runs anyway, and the 118 plugin lines that
  take their trigger's item without looking give their product for nothing: the cape dye takes the cape, ignores the
  answer and gives the dyed cape (`InvUseOnItem.java:297-305`), so one cape is alched for coins, or dropped, and dyed
  too. A dropped one is picked up again, and the trade repeats.
- **Reproduction:** seen on fastrsc's live world, as upstream's code is translated line for line:
  `SameTickTakenItemLiveTest` on `main` ends with the coins (or the cape on the ground) and a red cape.
- **Fix:** test the trigger's items again when the plugin starts, as the walk-to's check does.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): a plugin whose trigger's items are no
  longer carried, the very objects in the inventory or the equipment, never starts (`ScriptEvent`), as one whose
  walk-to action was replaced never does (`PluginTickEvent.java:27-35`). The question is asked once for a dispatch,
  when its first plugin first runs, since upstream runs each plugin that took the trigger, a later one after an earlier
  used the items (the map pieces: `DragonSlayer.java:470-484`, then `InvUseOnItem.java:271-282`); the default handler,
  which makes no item, runs whatever they have become. `SameTickTakenItemLiveTest`, `ScriptTest`. **Found in:** the
  second hygiene pass (dropped results in the plugins).

### U179. A plugin gives what a payment buys though it took nothing: a payment gone by then, never checked or taken in part

- **Who:** any player, at 204 places in 92 plugin files: an NPC's trade or quest step, a skill's product, an item's
  use. Baraek's needs no timing.
- **Upstream:** plugins take a payment with `CarriedItems.remove`, whose -1 says nothing was taken
  (`CarriedItems.java:93-124`), and give what it buys without reading it. The payment can be gone by then:
  - **after a wait.** A plugin checks the payment, talks or waits (`npcsay`, `delay`, a menu), then takes it. The owner
    is busy only from the plugin's first run (`ScriptContext.java:397-409`), so a drop or another plugin dispatched in
    the same tick runs beside it; a menu cancelled by another packet frees the player
    (`PayloadProcessorManager.java:174-188`); death drops the pack and does not end the plugin. Pulling a swamp toad's
    legs waits three ticks and takes the toad unchecked (`SwampToads.java:25-31`): a drop of the toad sent in the same
    tick leaves it on the ground and gives the legs.
  - **with no check.** The Khazard bartender gives the beer, then takes a coin without looking
    (`KhazardBartender.java:26-28`): a player with no coins drinks for nothing, as often as asked. Baraek's menu sends
    two other options to his fur purchase (U185), which takes no fur from a player holding none and pays 12 coins
    (`Baraek.java:143-158`), as often as asked.
  - **with a check the removal misses.** A worn pair of steel gauntlets named for the removal while the pack holds
    another pair is looked for in the pack only (`CarriedItems.java:101-112`), and Caleb gives the cooking gauntlets
    anyway (`Chef.java:46-56`). An inventory option on a note, which the server does not refuse (no noted check in
    `ItemActionHandler.java:21-93`, though a use of a note is refused, `ItemUseOnItem.java:42-45`), would pass a check
    of the item and fail the removal of an un-noted one; the one such site, the tray of gold nuggets
    (`Panning.java:186-189`), is out of reach, as the tray cannot be noted (`ItemDefinition.java:470`: untradable,
    `isNoteable` 0). No stock client offers a note's options (D-noted-inventory-option).
  - **taken in parts.** A payment of several items, checked before a wait, is taken one by one after it, and the plugin
    stops at the first missing, keeping what it took (`Certer.java:421-424`, `Aggie.java:461-465`,
    `PeelingTheOnion.java:567-574`, `FamilyCrest.java:244-266`); runes are taken before the jewel they enchant is
    looked for (`EnchantDragonstoneJewellery.java:55-58`).
- **Reproduction:** seen on fastrsc's live world, the plugins translated line for line: `PaymentAfterAWaitLiveTest` and
  `KhazardBartenderLiveTest` on `main` give the legs and the beer.
- **Fix:** read the removal before giving; check a payment again after the plugin's last wait; check a payment of
  several items whole before taking any. Refuse an inventory option on a note in `ItemActionHandler`, as
  `ItemUseOnItem.java:42-45` refuses a use of one: `if (tempitem.getNoted()) { player.message("Nothing interesting
  happens"); return; }` before the plugin dispatch at `:93`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"), each place's own edit
  (`content-port.md` §5.6): a payment gone gives nothing, and the plugin ends there; a payment of several items is taken
  whole or not at all, the items taken first coming back where waits part the removals. With the payment held, every
  path is upstream's. A payment that buys no item is U182, fixed the same way. The crafted inventory option on a note
  is refused at the packet with "Nothing interesting happens", before any plugin runs (D-noted-inventory-option,
  `NotedItemOptionLiveTest`). **Found in:** the second hygiene pass (dropped results in the plugins).

## High

### U170. An auction house sale in a trade takes an offered item, and the trade's end then takes the other side's whole offer for nothing

- **Who:** a player on a world with the auction house trading with one who has the house's screen open (a talk to an
  auctioneer before the trade, which the trade's request does not close).
- **Upstream:** the house's options test no trade or duel (`InterfaceOptionHandler.java:259-354`), so a player who has
  confirmed can list, by the house's packet, an item it offered. The other then confirms: the trade's end takes the
  confirming player's whole offer out of its inventory first, then finds the item missing from the lister's, resets the
  trade and returns (`PlayerTradeHandler.java:375-415`). What it took is given to nobody. A duel's stakes are an offer
  of items still in the inventory too (`Duel.java:27-31`).
- **Reproduction:** from source, not run live.
- **Fix:** refuse the house's buy, sale and cancel while a trade or a duel is open.
- **fastrsc:** refused at the packet and again when the task runs (design §2, "Implementation bugs of upstream's,
  fixed"): `Packets.auction`, `Market.trading`, `AuctionPacketsLiveTest`. **Found in:** the review of
  `docs/auction-house.md` (its §7).

### U8. One bad packet a tick freezes the sender's own events; the three-tick kick never fires

- **Who:** any player with a modified client.
- **Upstream:** `Server.java:673-685` (`guardPlayer`: the count is cleared after any stage that runs through, `:676`);
  `:731-733` (the logout stage, which runs through, clears it every tick); `Player.java:2413-2423` (the rest of
  `processTick` skipped). Triggers: an opcode outside the custom map (`PayloadCustomParser.java:347-348`), an interface
  option or sub-option with no case (`:878-879`, `:911-912`, `:934-935`, `:964-965`, `:1000-1001`), and any family's
  unmapped opcode (`Payload235Parser.java:314`).
- **Reproduction** (seen on the reference: `Hostile#parse-failures`, where the reference never lets the player go):
  turn a prayer on, then send opcode 1 with no payload every tick. Prayer points never fall, boosts never wear off,
  poison stops, and one write of 100 such frames freezes 100 ticks.
- **Fix:** clear `failedTicks` only in the tick-processing stage, not in the logout stage; for example give
  `guardPlayer` a `boolean resetsCount` and pass false at `:732`.
- **fastrsc:** drops the connection on the third such tick in a row (design §2 on `hardening`; hardening.md B1).
- **Found in:** hardening.md B1, §5 item 1; content-port.md §7.5 (round three) for the sub-options. Round three's text
  says three such ticks unregister the player; they do not, as above.

### U9. The packet filter keeps closed channels and every host's attempt lists

- **Who:** anyone; no login.
- **Upstream:** `RSCPacketFilter.java:449-458` (`addPacket` keeps the channel), `:464-472` and `World.java:907` (removed
  only for a leaving player), `:438-447`, `:474-485`, `:562-571` (per-host lists never pruned), `:519-523`
  (`cleanIdleConnections` disabled by `if (true) return 0`).
- **Reproduction** (from source, not run live): open a connection, send the config request (opcode 19), close; repeat
  from many addresses. The maps grow by a channel per connection and a list per address.
- **Fix:** remove a channel's packet times in `channelUnregistered`, and prune hosts whose attempt lists have aged out
  of their windows on a timer.
- **fastrsc:** forgets closed connections and aged-out hosts every 100 ticks (design §2 on `hardening`; hardening.md B4).
- **Found in:** hardening.md B4, §5 item 4.

### U10. Auction buys check and take coins off the game thread, not atomically

- **Who:** any player on a world with the auction house.
- **Upstream:** `Market.java:142-152` (tasks run on the auction thread every 50 ms); `BuyMarketItemTask.java:55` (the
  coins counted), `:68-70` (the item added), `:71` and `:77` (the coins removed), while the game thread can move the same
  coins.
- **Reproduction** (from source, not run live): queue a buy, and in the same tick deposit or trade away the coins. If the
  game thread moves them between `:55` and `:71`, the item is added and the coin removal fails. The window is narrow
  and was not hit.
- **Fix:** queue the task's result back to the game thread (`ImmediateEvent`) and do the count, the removal and the add
  there, removal first: add the item only if `getCarriedItems().remove(coins) != -1`.
- **fastrsc:** runs auction work on the game thread (design §2 resolution table; reference `e407fd68d` in lockstep).
- **Found in:** 2026-11-13-audit-order-and-threads.md §2.2 T11.

### U11. Digsite trowel: `!= -1 || != -2` is always true, 2 in 7 digs throw

- **Who:** any player digging the Digsite training area with a trowel.
- **Upstream:** `DigsiteDigAreas.java:208`; the item ids `NOTHING` and `NOTHING_INTEREST` are -1 and -2
  (`ItemId.java:12-13`); `give` throws on their null definition (`Functions.java:546`).
- **Reproduction** (seen on the reference: the Digsite files of the full-suite corpus, 5, 7 and 34 throws a file, three
  ticks after each dig): dig with a trowel in the training area until a "nothing" roll.
- **Fix:** `if (selectedItem != ItemId.NOTHING.id() && selectedItem != ItemId.NOTHING_INTEREST.id())`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** engine-skeleton.md "Open points"; plan.md (the last three engine divergences); commit `bdb6fb6`.

### U12. A menu left unanswered indexes a list at -1

- **Who:** any player: Captain Rovin (Demon Slayer), and the tutorial's community instructor.
- **Upstream:** `DemonSlayer.java:211` (`choices.get(choice)` with no -1 test; `:191` has one);
  `CommunityInstructor.java:55`, `:79`, `:132` (`options.get(menu)`). The other `options.get(option)` sites checked
  (`Gundai.java:43`, `GrandTree.java:1468`, `Mum.java:74`, `CustomCerter.java:108`) return on -1 first.
- **Reproduction** (DemonSlayer seen on the reference: `ShopStockParityIT…227`, 10 throws; CommunityInstructor from
  source, not run live): open the menu and walk away until it times out.
- **Fix:** `if (choice == -1) return;` (and `if (menu == -1) return;`) before the lookups.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** engine-skeleton.md "Open points"; content-port.md §7.5 (the tutorial's instructors); this report.

### U13. Custom-client sleep word drawn one past the list

- **Who:** any custom-client player who sleeps on a server without prerendered sleep words (the stock data root has
  none).
- **Upstream:** `CaptchaGenerator.java:83`: `words.get(DataConversions.random(0, words.size()))`, and `random` is
  inclusive (`DataConversions.java:493-494`), so one sleep in n + 1 throws `IndexOutOfBoundsException`.
- **Reproduction** (from source, not run live): sleep with a custom client repeatedly; with n words, about one sleep in
  n + 1 fails.
- **Fix:** `words.get(DataConversions.random(0, words.size() - 1))`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** 2026-11-13-audit-randomness-and-time.md §1.12; commit `145fbe5`.

### U14. A rank change naming the leader in another case leaves a leaderless clan

- **Who:** any clan leader.
- **Upstream:** `InterfaceOptionHandler.java:459-462` (the leader test is case-sensitive), `Clan.java:134-141` (the member
  lookup ignores case), `Clan.java:82-116` (`updateRankPlayer` demotes the member, who is the leader, and passes the lead
  to no one), `ClanManager.java:144-146` (the next boot finds no leader rank), `InterfaceOptionHandler.java:455`, `:476`
  (the next rank or settings change throws on the null leader).
- **Reproduction** (from source, not run live): as leader "Abc", give "abc" any rank but leader. After a reboot, every
  rank or settings change in that clan throws.
- **Fix:** `equalsIgnoreCase` at `InterfaceOptionHandler.java:459`.
- **fastrsc:** fixes it (design §2, "A rank change that names a clan's leader in another case"; lead).
- **Found in:** plan.md (clans, "Left open"); design §2; backbone.md.

### U15. An invite from an unnamed party kicks the inviter

- **Who:** any party member on a world with parties (Coleslaw, Cabbage).
- **Upstream:** `InterfaceOptionHandler.java:511-527` (the create option makes a party with no name), `PartyInvite.java:142`
  (the invitation packet takes that null name), `ActionSender.java:2429-2434`, `PacketBuilder.java:166-167`
  (`string.getBytes()` throws), `PayloadProcessorManager.java:167-168` (the handler fails), `Player.java:2523-2524`
  ("Malformed packet!"). Two unnamed parties with equal points also make the party list's sort throw
  (`PartyManager.java:18-27`).
- **Reproduction** (met in the reference's recordings of explorer round three, the `party` and `partykick` flows):
  create a party with the create option, then invite a player who is not in the wilderness or in combat.
- **Fix:** give a created party a name (the leader's, as the commented `setPartyName` at `:523` suggests), or write `""`
  for a null name in `sendPartyInvitationGUI`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** content-port.md §7.5 (round three), §7.7; engine-skeleton.md "Open points" (party quirks).

### U16. `::clankick` reads index 3 of a three-entry array

- **Who:** any clan member.
- **Upstream:** `RegularPlayer.java:565` asks `isAllowed(3, …)`; `Clan.java:18` declares `int[3]`; `Clan.java:219` reads
  `clanSetting[3]`.
- **Reproduction** (seen on the reference: round three's `clan` flow): `::clankick <member>`. Nobody can kick by
  command.
- **Fix:** `isAllowed(0, player)`, the kick setting (`Clan.java:201-207`), as the kick option does
  (`InterfaceOptionHandler.java:437`).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"); `ClanCommandsTest` kicks by command.
- **Found in:** engine-skeleton.md "Open points"; content-port.md §7.5 (round three); commit `bdb6fb6`.

### U17. Party and clan commands throw outside a party or clan, or with no argument

- **Who:** any player.
- **Upstream:** `::leaveparty` (`RegularPlayer.java:83`), `::shareloot` (`:779`) and `::shareexp` (`:796`) on a null
  party; `::claninvite` outside a clan (`:537`); `::joinclan` with no name (`:768`, `args[0]`); `::g` with no text
  (`:669`).
- **Reproduction** (seen on the reference: its logs over the explorer corpus): type any of them in that state. The
  plugin's exception is logged with a stack trace and the command ends.
- **Fix:** test `player.getParty() == null` / `player.getClan() == null` and `args.length` first, with the usual
  "not in a party" message.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** content-port.md §7.5 (round two).

### U18. The online monitor blocks the game thread; `::mip` sets its address to anything

- **Who:** an admin (`::mip`), or the operator's network, on a world with `monitor_online` and `monitor_ip` other than
  `localhost`.
- **Upstream:** `Server.java:729` calls `checkAndRespondToServerNotHavingAccessToInternet` in the tick; `:826-836` loops
  on the game thread, pinging, until the address answers, and unloads every player after 10 s (`:829-834`);
  `Admins.java:274-275` and `setDowntimeMonitorIp` store `args[0]` unchecked.
- **Reproduction** (seen on the reference: a Preservation explorer lease hung on the host's network at `::mip 1`):
  `::mip 1`. The game thread pings 1 and never returns; every player is unloaded.
- **Fix:** never wait on the game thread: let the monitor thread set `onlineReachable`, and have the tick only read it.
  Validate `::mip`'s address with `InetAddress.getByName` in a try.
- **fastrsc:** n/a (no online monitor).
- **Found in:** coverage.md (round two, "`::mip` and its aliases are never sent"); audit-order-and-threads.md T10.

### U19. With invisible NPCs on, an NPC removed twice in one pass forces the viewer out

- **Who:** any player on a world with `want_invisible_npcs` (Coleslaw and Cabbage set it, `rsccoleslaw.conf:240`,
  `rsccabbage.conf:240`); on those worlds, a player who has finished the combat odyssey once, at the Legends' Guild.
- **Upstream:** `GameStateUpdater.java:211-216` removes an NPC invisible to the viewer, then falls through to `:218-224`,
  which removes it again when it is also out of range, removed, teleporting, in combat or respawning: the iterator
  throws `IllegalStateException`, and `:88-91` unregisters the viewer, forced.
- **Reproduction** (confirmed live on Coleslaw, on the reference jar and stock `273e630b6`, with no staff command;
  fastrsc's `LocalNpcsTest` reproduces the set's throw): on Coleslaw and Cabbage the one NPC that can turn invisible
  is Biggum Flodrot, hidden from a non-admin who has no combat odyssey prestige or holds the Biggum item
  (`Npc.java:882-887`; `army_of_obscurity` is off). Take a player with `co_prestige` 1, the odyssey at "met Biggum"
  and no Biggum item, who sees him in the Legends' Guild courtyard. Sir Radimus Erkle in the guild hall hands Biggum
  back in the first tick of a talk (`LegendsQuestSirRadimusErkle.java:478-485`, `CombatOdyssey.java:51-55`). A talk
  fires when the next step is in reach (`WalkToMobAction.java:43-46`) and the plugin runs before that step is taken
  in the same turn (`Player.java:2413-2423`), so the give and the last step land in one tick. With Radimus at y 535
  or less and Biggum at y 550, walk up to Radimus from the south so that last step goes from 15 to 16 tiles north of
  Biggum: Biggum is invisible and out of range in one pass. The live runs (custom client 10010; stock: viewer
  (511,535) to (511,534), Radimus (511,535), Biggum (513,550)):
  - That tick the client gets "A small goblin scampers across the floor and jumps into your backpack", the item,
    its own position and the player updates, but no NPC packet: the pass threw before sending it, and the scenery,
    boundary and ground-item packets after it are skipped too. The server logs `Exception during GameStateUpdater
    sendUpdatePackets`, `IllegalStateException` at `LinkedHashMap$LinkedHashIterator.remove` from
    `GameStateUpdater.updateNpcs(GameStateUpdater.java:224)`, then `Requesting unregistration for u19view: Exception
    while updating player u19view`.
  - The next tick the client gets `SEND_LOGOUT_REQUEST_CONFIRM` (custom opcode 4) and the connection is closed: the
    player is logged out, not desynced.
  - The same with Biggum's own dialogue ("Biggum hops into your backpack", 10 ticks after "Are you ready to
    continue?") when a moderator's `::summon` of the player lands in the tick of the give. Without the summon, or
    on Radimus with the last step blocked by the hall's wall, Biggum is removed once and the player stays.
- **Fix:** `continue;` after the first removal block (after `:215`).
- **fastrsc:** removes the NPC once and sends the rest of the tick, the viewer staying (design §2;
  `InvisibleNpcLeavingTest` drives the live run's tiles). `LocalNpcs` itself still fails a second removal, as the set's
  iterator does (`LocalNpcsTest`).
- **Found in:** authentic-replays.md §5.2 (found while reading); commit `c6b420f`; this report (the live confs).

### U20. A save reads the live player on the login thread: torn rows on a crash

- **Who:** any player banking, trading or picking up while an autosave runs; it shows only if the server dies before the
  next save.
- **Upstream:** `LoginExecutor.java:62` (saves on the login thread); `PlayerSaveRequest.java:43`; `PlayerService.java:88-101`
  (inventory at `:90`, equipment, then bank at `:92`, each a round trip, read from the live player).
- **Reproduction** (from source, not run live): deposit an item while an autosave is between `:90` and `:92`; the save
  holds it in both containers. A withdrawal holds it in neither. Kill the server before the next save: the next login
  loads the duplicate or the loss. U5 to U7 give a player a way to kill the server.
- **Fix:** take the save's data on the game thread (copy the containers, stats and cache into a snapshot when the
  request is made) and write the snapshot on the login thread.
- **fastrsc:** a save is a row the engine builds and hands to the store (engine-skeleton.md, Persistence).
- **Found in:** audit-order-and-threads.md §2.2 T6.

### U21. No shutdown hook: SIGTERM saves nobody

- **Who:** the operator (a service manager's stop, a container stop).
- **Upstream:** no `Runtime.addShutdownHook` anywhere in `server/src`; the only stop that saves is `::shutdown`'s.
- **Reproduction** (measured on the reference: persistence-bench.md, The shutdown): send SIGTERM to a full world. Everyone
  loses what they did since their last autosave (5 minutes on Uranium's conf).
- **Fix:** register a hook in `Server` that runs the same unregister-and-save path as `::shutdown` and waits for the login
  executor to drain.
- **fastrsc:** saves every session on SIGTERM (10.4 s for a full world, persistence-bench.md).
- **Found in:** persistence-bench.md.

### U22. Clan settings are written only at a clean shutdown

- **Who:** any clan leader changing a setting.
- **Upstream:** the settings option sends packets only (`InterfaceOptionHandler.java:497`, `Clan.java:126-132`); the
  only write is `World.java:439-443`'s save of every clan at unload. A new clan is written with the table's default
  settings (`ClanManager.java:159-182`).
- **Reproduction** (from source, not run live): change a clan setting, then kill the server; it boots with the old
  setting.
- **Fix:** call `getWorld().getClanManager().saveClanChanges(clan)` after a settings change, as joins and leaves do
  (`Clan.java:45-47`).
- **fastrsc:** writes clan changes at once (design §2, "Clan changes on a deployment are written to the record at
  once"; user).
- **Found in:** design §2; backbone.md.

### U23. A full game-log queue throws into game code

- **Who:** anyone, once the logging thread falls 10,000 queries behind (a database stall).
- **Upstream:** `MySqlGameLogger.java:37` (`ArrayBlockingQueue(10000)`), `:131` (`queries.add`, which throws
  `IllegalStateException` when full). 84 call sites in game code, for example a completed trade:
  `PlayerTradeHandler.java:461` throws after the items moved, so the two forced saves and both trade resets
  (`:463-469`) are skipped.
- **Reproduction** (from source, not run live): stall the database (a lock on the log tables), let chat fill the queue,
  then complete a trade.
- **Fix:** `queries.offer(query)` and log what is dropped.
- **fastrsc:** n/a (its own store; logs are not on this path).
- **Found in:** audit-order-and-threads.md §2.2 T9 (which cites `:37`; the add is `:131`).

### U24. One login thread: autosaves starve logins

- **Who:** any player logging in, on a full world with a short autosave (`default.conf`'s 30 s).
- **Upstream:** `LoginExecutor.java:57-74` (each pass runs every save first, then the logins, on one thread);
  `MySQLDatabaseConnection.java:116-126` (one connection, synchronized).
- **Reproduction** (measured on the reference on MariaDB: persistence-bench.md, Saves a second, sustained): 2,000 players
  at a 30 s autosave ask 67 saves a second; the thread tops out at 22, and 20 logins were answered in 120 s.
- **Fix:** run saves on a pool of their own, or cap the saves a pass runs before it takes logins.
- **fastrsc:** saves and logins on separate store lanes (backbone.md, The store).
- **Found in:** persistence-bench.md.

### U25. Each login runs database round trips on the game's event thread

- **Who:** every login.
- **Upstream:** the "Login Player" event (`LoginRequest.java:144-147`) reaches `registerPlayer`, whose
  `PlayerOnlineFlagQuery` goes through `MySqlGameLogger.run` (`World.java:678`), which runs the query on the calling
  thread (`MySqlGameLogger.java:135-137`), inside the tick.
- **Reproduction** (measured on the reference: persistence-bench.md, Head to head): 1,339 logins held its ticks 4.3 s in
  all, 1.37 s in the worst tick.
- **Fix:** `addQuery` instead of `run` at `World.java:678`.
- **fastrsc:** no store call on the game thread (persistence-bench.md, "the tick blocked on the database: 0").
- **Found in:** persistence-bench.md.

### U26. Every late tick runs `System.gc()` when any Discord feature is on

- **Who:** the operator (any Discord feature makes the service, `Server.java:285`).
- **Upstream:** `Server.java:946-955` (a late tick calls `sendMonitoringWarning(message, true)`), `:976-977`,
  `DiscordService.java:548-549` (builds `buildProfilingDebugInformation` as an argument, before `:555` tests
  `WANT_DISCORD_MONITORING_UPDATES`), `GameEventHandler.java:216` (`System.gc()`).
- **Reproduction** (from source, not run live): turn on any Discord feature and load the world until a tick runs late;
  each late tick then stops for a full collection, which makes the next one later.
- **Fix:** test `WANT_DISCORD_MONITORING_UPDATES` before building the message, and drop the `System.gc()`.
- **fastrsc:** n/a.
- **Found in:** fastrsc-reference `perf` commit `9e33d4df8` (review fixes); this report.

### U27. Chat snapshots for abuse reports grow until shutdown

- **Who:** any player chatting; public, private and global chat each add one.
- **Upstream:** `World.java:166-167` (`offerFirst`, no bound), `:471` (cleared only at unload); writers
  `ChatHandler.java:84`, `FriendHandler.java:190-195`, `RegularPlayer.java:666`; readers `ReportHandler.java:38`,
  `GameReport.java:39`, which walk the whole deque.
- **Reproduction** (from source, not run live): heap dumps of a long-running world show one `Chatlog` per chat line
  since boot.
- **Fix:** trim to the window a report reads (`while (snapshots.size() > N) snapshots.pollLast();`), or by age.
- **fastrsc:** keeps nothing until reports are built, then a bounded window (plan.md, clans "Left open"; lead).
- **Found in:** plan.md; engine-skeleton.md "What is stubbed"; commit `bdb6fb6`.

### U101. A player update over 5,000 bytes crashes the 235 client

- **Who:** any player using a 235 client when about 150 or more players need an appearance in one tick: logging in or
  teleporting into a crowd of 200, closing the appearance screen there, or reconnecting.
- **Upstream:** every appearance a tick needs goes into one SEND_UPDATE_PLAYERS (`GameStateUpdater.java:831-833`)
  with no bound. The 235 client's packet buffer is 5,000 bytes. Every player who moves or fights is removed and added
  again each tick with its whole appearance (`GameStateUpdater.java:399-407`), which fills the update.
- **Reproduction** (seen with Jagex's own 235 client through rscplus, on the reference jar and on fastrsc before its
  cap; `docs/real-client.md`, evidence under `fastrsc-data/real-client/runs/evidence/`): log in among 200 players
  standing in one place. The update was 6,971 bytes on both servers; the client froze and had to be restarted, and
  crashed again at the next login while its player stayed in the crowd. Crashes were seen from 5,621 to 8,936 bytes.
  Jagex's own recordings (10,034 files, 1.4 million updates) never exceed 4,991 bytes and spread a crowded login's
  appearances over several ticks.
- **Fix:** bound each update to the client's buffer and carry the appearances that do not fit to the next tick.
- **fastrsc:** fixes it (design §2, decided by the user): every SEND_UPDATE_PLAYERS, and a 38 client's appearance
  packet, stays within the client profile's `maxPacketLength`, 5,000 bytes for every authentic family and 30,000 for
  the custom client. The appearances past it wait for the next update, first in it and in their order; the viewer's own
  and a new speaker's or bubble's never wait, and a tick's chat, bubbles and hits that would pass it go in a further
  packet of the same tick (`PlayerUpdateBoundTest`). The real 235 client logs in, teleports and closes its appearance
  screen among 200 and 255 without a crash (`docs/real-client.md` §5.4).
- **Found in:** `docs/real-client.md`.

### U104. Game setting 3 logs its sender out

- **Who:** any player of the custom client who sends game setting index 3.
- **Upstream:** `GameSettingHandler.java:117` stores the setting by its index into a three-entry array
  (`PlayerSettings.java:108`); index 3 throws, and the packet's exception makes the player leave with "Malformed
  packet!" (`PayloadProcessorManager.java:167-168`).
- **Reproduction** (from source; the round-four `settings` flow leaves it out): send GAME_SETTINGS with index 3.
- **Fix:** refuse an index past the array, as the other settings handlers do.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** `docs/content-port.md` §7.5, round four.

### U105. A teleport while holding Ana in a barrel logs the player out

- **Who:** any player in Tourist Trap carrying Ana in a barrel.
- **Upstream:** the teleport branch's refusal at `SpellHandler.java:1833` calls a plugin-thread function from the packet
  handler (`Functions.java:197`), which throws; the player leaves with "Malformed packet!".
- **Reproduction** (from source, round four): carry Ana in the barrel and cast any teleport.
- **Authentic:** the rscplus archives hold 7 such casts in 2 recordings, each answered "You can't teleport while holding
  Ana," and, two ticks later, "It's just too difficult to concentrate.", both game messages (type 0): in R-36f7cd79 at
  1:22:48.08 and 1:22:49.32 (server packets 18099 and 18104). The one cast sent between the two lines has no answer.
  Upstream's code means quest messages (`Functions.java:203`) three ticks apart (`SpellHandler.java:1834`). The
  wilderness refusal beside it, two `player.message` calls (`:1824-1825`), comes in one tick in each of the archives'
  13.
- **Fix:** send the refusal from the handler: the first line, the player busy for two ticks, then the second.
- **fastrsc:** fixes it as the archives show (design §2, "Implementation bugs of upstream's, fixed"): her first line,
  the player busy two ticks, her second, both game messages; no runes taken, no teleport, the caster stays
  (`AnaTeleportLiveTest`). No corpus file reaches it.
- **Found in:** `docs/content-port.md` §7.5, round four.

### U108. A baby-mode player who chats on a world with no Discord service is logged out

- **Who:** any player whose total level is under `baby_mode_level_threshold`, on a world with baby mode on (the conf
  key, or a moderator's `::babymode`) and no Discord feature on, which is upstream's default.
- **Upstream:** `ChatHandler.java:40-42` tells the player that new accounts may not speak, then `:43` calls
  `getDiscordService().reportBabyModeFilteredMessageToDiscord` without the null test every other caller makes
  (`Server.java:285` makes the service only when a Discord feature is on). The exception fails the packet
  (`PayloadProcessorManager.java:167-168`), and the player is asked to leave with "Malformed packet!"
  (`Player.java:2522-2524`); the line is never set (`:69-73`), so staff never see it either.
- **Reproduction** (from source, not run live): on a world with no Discord feature, `::babymode 100`, then speak in
  public chat from an account under 100 total level: the two lines, then the logout once out of combat.
- **Fix:** test `getDiscordService() != null` at `ChatHandler.java:43`, as `Moderator.java:174` does.
- **fastrsc:** keeps the player; its line is set muted, as upstream's path with a service sets it (design §2,
  `ChatTest`).
- **Found in:** `ops`, building Discord behind the event sink.

### U116. `::setversion` to a version of no family serves a retro client the custom protocol

- **Who:** any player on a client of 38 to 92 (the command is a regular player's).
- **Upstream:** `::setversion` takes any version from 15 to 92 (`RegularPlayer.java:1276-1302`) and only sets the number
  (`Player.java:3948-3950`). Each packet's parser and generator are chosen by it (`Player.java:2485-2513`), and only 38,
  39, 40 and 69 name a retro family (`:3960-3964`): any other number, 75 say, is parsed and answered as the custom client.
  The client's next packet has an opcode the custom map does not name, and `isPossiblyValid` switches on the null
  (`PayloadCustomParser.java:346-348`). `Server.guardPlayer` skips the player's tick (`Server.java:673-680`), every tick,
  and the client can no longer log out: each logout packet throws the same way.
- **Reproduction:** seen on the reference: a 69 client sent `::setversion 75`, then its logout confirmation; "Exception
  during tick processing for player Fretro", a NullPointerException at `PayloadCustomParser.java:348`, and its next login
  was refused as already logged in (the `Facade#retro` scenario before it was cut back to versions with a family).
- **Fix:** accept only the versions with a family (38, 39, 40, 69), or keep the login's parser and generator.
- **fastrsc:** refuses the switch (design §2, decided by the lead): the player keeps its version, is told the version
  is out of bounds (`RegularPlayer.java:1298`'s line), and nothing is stored for its next login
  (`SetClientVersionTest`). A version of no family that an imported character already holds is ignored at a login below
  61, where upstream reads it back (`LoginPacketHandler.java:971-1018`), and the login's version kept
  (`StoredVersionLoginLiveTest`). **Found in:** `notbuilt2`.

### U130. The Mage Arena's battle mages never strike: their event calls a plugin-thread function and stops

- **Who:** any player training the god spells in the Mage Arena (`mage_arena` 4), all four confs.
- **Upstream:** the gate starts `learnSpellEvent` (`MageArena.java:658-664`), a `DelayedEvent` every three ticks
  (`:211-213`). Once the player has cast at Kolodion or a battle mage in the arena (`maged_kolodion`,
  `SpellHandler.java:1462`), a run out of combat that passes its 50% roll (`:232-235`) sets attack and strength to 0
  (`:236-243`) and looks for a battle mage beside the player with `ifnearvisnpc` (`:244`). That dereferences the
  thread's plugin task, null on the event thread (`Functions.java:609`); the event's catch logs the exception and
  stops the event (`GameTickEvent.java:60-62`). The god spell and its damage (`:249-273`) never run, then or later.
- **Reproduction** (seen on the reference: round five's `magearena[cabbage]`, the gate in training): cast a god spell
  at a battle mage, out of combat, until the roll passes. Attack and strength drop to 0, the server log shows the
  exception, and no battle mage strikes.
- **Fix:** look the mage up in the owner's view area without the script context `ifnearvisnpc` needs, for example
  the same loop over `getOwner().getViewArea().getNpcsInView()`.
- **Authentic:** the rscplus archives show the mages striking, attack and strength drained at the barrier going in
  and restored going out, no drain at a strike, and "hail" from the mage of the player's own god
  (`docs/upstream-bugs-triage.md`). The bare fix would drain at every strike, which neither does.
- **fastrsc:** keeps it, the user's decision: `Detached.ifnearvisnpc` throws as upstream's does. No replay checks it yet: Cabbage's
  `magearena` stops at an `ObjectRemover` of Kolodion's, not built, before the gate (`docs/content-port.md` §7.5,
  round five).
- **Found in:** `docs/coverage.md`, round five.

### U131. Inspecting a Draynor Manor lever before any pull throws, and shows nothing

- **Who:** any player in Draynor Manor's basement (Ernest the Chicken), all four confs.
- **Upstream:** "inspect" reads `getCache().getBoolean("LeverA")` to `"LeverF"` (`ErnestTheChicken.java:199-217`),
  but only the first pull stores the six keys (`doLever`, `:220-226`), and climbing the ladder out removes them
  (`:149-160`). On a missing key `getBoolean` throws, `PluginHandler.java:261-266` logs it, and the action ends with
  no message.
- **Reproduction** (seen on the reference: round five's `deep-001` on Preservation and Cabbage): inspect any lever
  in the basement before pulling one.
- **Fix:** `player.getCache().hasKey(leverName) && player.getCache().getBoolean(leverName)`: an unpulled lever is up,
  as the first pull's defaults say.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): an unset lever reads up. Both
  `deep-001` files diverge at the inspect, by design. **Found in:** `docs/coverage.md`, round five.

### U132. The Legends Quest flame wall spawns Ungadulu but hands its dialogue a null NPC

- **Who:** any player in Legends Quest who investigates the flame wall with no Ungadulu within eight tiles, all four
  confs.
- **Upstream:** both branches (`LegendsQuestWallObjects.java:204-208`, `:213-218`) spawn Ungadulu for five minutes
  when `ifnearvisnpc` finds none (`addnpc`, `Functions.java:517`), drop the NPC it returns, and call
  `ungaduluWallDialogue(player, null, -1)`, which throws at `n.getID()` (`LegendsQuestUngadulu.java:681`).
- **Reproduction** (seen on the reference: round five's `deep-015` on Preservation and Cabbage): investigate the wall
  with Ungadulu away. The player sees "You see a white clad figure in the midst of the flames..." and nothing
  more; Ungadulu now stands in the flames, and the next investigate talks.
- **Fix:** `ungadulu = addnpc(...)` at both sites.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the spawned Ungadulu is the one
  talked to. Both `deep-015` files diverge at the investigate, by design. **Found in:** `docs/coverage.md`, round
  five.

### U150. A gnome baller whose tackle is called off throws, and stands still that tick

- **Who:** any player on the gnome ball pitch, all four confs.
- **Upstream:** a gnome baller beside a player who carries the ball goes to `TACKLE` with the player as its target
  (`NpcBehavior.java:138-154`). The next tick `handleTackle` sends it back to roaming when the target is gone, busy,
  fighting or more than four tiles out of its box (`:285-291`), and `setRoaming` forgets the target (`:457-461`); the
  test that follows, `target.isPlayer()` (`:293`), then throws on the null. `GameStateUpdater.java:1318-1320` logs
  "Error while updating" and goes on to the next NPC, so this NPC's step that tick (`Npc.java:977`, after its
  behaviour at `:975`) is skipped. It roams again from the next tick.
- **Reproduction** (seen on the reference: round six's `gnomeball` on all four confs, 4 to 37 times a game): carry
  the ball past a gnome baller while throwing or passing it (busy), or run out of its box.
- **What the player sees:** the gnome stands still for one tick as it gives up a tackle.
- **Fix:** `else if (target.isPlayer())`, or a return after either `setRoaming`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): a tackle called off returns, and the
  gnome takes its step that tick (`GnomeTackleTest`). Round six's four `gnomeball` files replay clean all the same: each
  gnome baller roams a 3x3 box (`NpcLocs.json`, 730..743, 445..456), so a roam walk is at most two tiles, none starts
  in the tick a tackle begins, and a tackle's retreat ends its walk before the gnome roams. No step was pending at any
  of the 98 tackles called off there (main's jar logs each throw, all twelve gnomes), and the fix changes no byte.
- **Found in:** `docs/coverage.md`, round six.

### U151. A recovery attempt for a name with no account throws, and is refused as one without questions

- **Who:** anyone at the login screen who sends recovery answers for a name no account has, all four confs.
- **Upstream:** `RecoveryAttemptRequest.processInternal` reads the account's login data and its id with no null test
  (`RecoveryAttemptRequest.java:102-103`). For an unknown name `getPlayerLoginData` returns null, the read throws,
  and the catch (`:169-172`) logs the exception, answers 0 and closes the connection.
- **Reproduction** (seen on the reference: round six's `login` on all four confs): a recovery attempt (login opcode
  8) for a name never registered.
- **What the player sees:** the 0 and the close an account without recovery questions gets (`:114-122`); only the
  server log differs.
- **Fix:** a null login data taken as "not found", the `!foundAndHasRecovery` branch.
- **fastrsc:** the same 0 and close: it recovers no password at all (design §2). The `login` files compare clean past
  this attempt.
- **Found in:** `docs/coverage.md`, round six.

### U152. The Staff of Armadyl is taken as any ground item: Temple of Ikov's take check throws

- **Who:** any player in the Temple of Ikov who takes the Staff of Armadyl, all four confs.
- **Upstream:** `TempleOfIkov.blockTakeObj` asks `ifnearvisnpc` for a guardian of Armadyl within five tiles
  (`TempleOfIkov.java:542-547`), but a `block*` predicate runs on the game thread (`PluginHandler.java:209`), where
  the context plugin task is null: `ifnearvisnpc` throws at its first line (`Functions.java:630`). The catch
  (`PluginHandler.java:214-216`) logs "Error while handling shouldBlockDefault plugin: TakeObjTrigger" and leaves the
  take unblocked, so `Default`'s take runs (`:221-222`). The plugin's own take of the staff (`TempleOfIkov.java:569-583`)
  never runs: not "I shouldn't steal this" (`:570-573`, quest stage 2 or done), not "I already have one of those"
  (`:574-577`), not the guardian's "That is not thine to take" and its chase (`:578-582`).
- **Reproduction** (seen on the reference: round six's `aim-021` on Cabbage and on Preservation): take the
  staff from the temple's floor, here at Temple of Ikov stage 2.
- **What the player sees:** the staff goes into the pack, whatever the stage, with one already held, and with a
  guardian beside it.
- **Authentic:** the rscplus archives have "That is not thine to take" from the guardians 28 times in 3 recordings, "I
  shouldn't steal this" 23 times in 4 and "I already have one of those" 3 times in 1. Followed click by click
  (`tools/authentic-replays`, each NPC placed from its coordinates packets), the six recordings with the lines hold 70
  clicks on the staff, and they agree with upstream's code but in one case:
  - at the temple, both refusals come with guardians 1 to 4 tiles from the staff and no guardian line ("I shouldn't
    steal this" 10 times in 4 recordings, "I already have one of those" 3 times in 1), so each comes before the
    guardian's;
  - "That is not thine to take" comes with a guardian about four tiles or nearer (28 times in 3 recordings), and 15
    times "You are under attack!" follows it;
  - the staff goes into the pack with no guardian nearer than about four tiles (5 times at the temple in 3 recordings,
    3 times elsewhere, twice in Lucien's house by players he had just asked for it);
  - not as upstream's code means: in recording R-de089340, of the quest's end (0:49:08.68, server packet 11112, to
    0:51:38.38, server packet 11668), a player who has sided with the guardians (the guardian's pendant given, Lucien's
    "I'm sure you don't want to attack me really") drops the staff in Lucien's house, far from any guardian, and each of
    12 takes of it is answered "I shouldn't steal this". Upstream's check, run, would let that take through, as it
    blocks only beside a guardian.

  The positions are read at the click, a tick or more before the take, so the radius is not resolved closer than about
  a tile. Two cases have no evidence: a player holding a staff away from the guardians (the 3 held takes are all
  beside them), and a player at stage 2 or done who also holds one, so which refusal comes first.
- **Fix:** look the guardian up without the script context, over `player.getViewArea().getNpcsInView()` as
  `ifnearvisnpc` does after its first line; and, on the archives' evidence, block at quest stage 2, -1 or -2 before the
  guardian test, so the take's own stage check (`:570-573`) refuses the staff wherever it lies. Where the archives say
  nothing, the code as written decides: a player holding a staff away from the guardians takes another, and the stage's
  refusal comes before the held one.
- **fastrsc:** fixes it as the archives show (design §2, "Implementation bugs of upstream's, fixed", under the user's
  rule: upstream's code should not throw, the recordings decide where they show it working better, and upstream's
  stays where there is no evidence and no throw). The take check finds the guardian over the view area without the
  script context, and blocks at stage 2, -1 or -2 wherever the staff lies, past upstream's intended code; the plugin's
  own take runs unchanged (`content-port.md` §5.6). Where the archives say nothing, upstream's code decides: a player
  holding a staff away from the guardians takes another, and the stage's refusal comes before the held one. Round six's
  `aim-021` on Cabbage and on Preservation diverge at the take, ticks 312 and 5225, by design. Jagex's guardians are
  `docs/upstream-inauthentic.md` G8.
- **Found in:** `docs/coverage.md`, round six.

### U153. A recovery attempt's online check reads the account's database id as a world slot

- **Who:** anyone who recovers a password at the login screen, all four confs.
- **Upstream:** to refuse a recovery for an account that is online, `RecoveryAttemptRequest.processInternal` asks
  `getWorld().getPlayer(pid)` with the account's database id (`RecoveryAttemptRequest.java:102-103`, `:112-122`). That
  overload takes a world slot (`World.java:263-265`), an index into the 2,000-slot player list (`World.java:127`,
  `EntityList.java:75-79`). So the attempt goes ahead for an account that is online; it is refused as "logged in" when
  some other player holds the slot of that number; and for a database id of 2,000 or more the index throws, the
  catch (`:169-172`) answers 0, and no such account can recover at all.
- **Reproduction** (seen on the reference: round six's `login` on all four confs): set recovery questions in game,
  stay logged in, and send a recovery attempt (login opcode 8) with the right answers from another connection. The
  log says "is successful with 5 correct guesses", the answer is 1, and the password is changed under the online
  player.
- **What the player sees:** a recovery that succeeds while the account plays; or "Sorry, recovery failed" for an
  offline account, at once, every time, on a world with 2,000 accounts or more.
- **Fix:** `getWorld().getPlayer(DataConversions.usernameToHash(getUsername()))`, the username-hash overload.
- **fastrsc:** recovers no password (design §2): every attempt gets the 0 an account without questions gets. The
  `login` files stop by design just before this attempt, at the questions the reference sends for a forgotten
  password.
- **Found in:** `docs/coverage.md`, round six.

### U233. A login past the world list's 2,000 slots is answered a success and left in no list

- **Who:** an admin, by its group or by logging in from a host an admin logged in from, at a full world; or any two
  players whose logins are validated before the next tick while one slot is left. Every shipped conf's `max_players`
  is the list's capacity, 2,000 (`ServerConfiguration.java:435`, `default.conf:34`, `World.java:127`).
- **Upstream:** `max_players` is tested on the world list alone and skipped for an admin (`LoginRequest.java:202-205`,
  `:240-242`, `:276-278`). A player joins the list only in its "Login Player" event at the next tick
  (`LoginRequest.java:144`, `LoginPacketHandler.java:570`, `ActionSender.java:2068`, `World.java:676`), so a login
  validated while another waits for its event does not count it. Either login is answered a success, the account loaded
  and its events started (`LoginRequest.java:136-140`, `Player.java:2077-2090`), and the list's add throws at its
  capacity (`EntityList.java:45-53`), which `sendLogin` catches and logs (`ActionSender.java:2166-2168`). The player is
  in no list: the logout stage walks the list (`Server.java:731-732`), so it is never logged out or saved, its host
  keeps the count `addLoggedInPlayer` gave it (`LoginRequest.java:289`) toward `max_players_per_ip`, and the online
  test reads the list (`:244`), so the account logs in again beside its stranded copy, as U1's dropped copy.
- **Reproduction:** from source, not run live. fastrsc before the fix (`FullWorldLiveTest`, 1,999 players and two logins
  sent together, then an admin) answered both racers 64 and the admin 86, and each join past the last slot threw
  `ArrayIndexOutOfBoundsException: Index 2000`; the tick ran on, but the player was in no list and its connection
  stayed open with nothing sent, as upstream's.
- **What the player sees:** a login answered as a success, then no world.
- **Fix:** count the logins validated and not yet joined against the capacity, and refuse `WORLD_IS_FULL` at the
  capacity whoever logs in.
- **fastrsc:** refuses such a login "world is full" (14), whoever logs in, once its other tests have passed and the list
  and the joins held for the next tick hold all 2,000 slots; below that `max_players` is upstream's (design §2, U233):
  `Logins.claim`, `FullWorldLiveTest`. **Found in:** a review of the world list's capacity against the admin's exemption.

### U175. A combat spell at Lucien Edge without the Pendant of Armadyl logs the caster out

- **Who:** any player in Temple of Ikov who casts a combat spell at Lucien without the Pendant of Armadyl worn.
- **Upstream:** the spell's refusal at `SpellHandler.java:592-599` calls `npcsay`, whose waits return at once off a
  plugin task (`Functions.java:160-163`), so his second line replaces the first, then `mes`, which throws there
  (`Functions.java:197`); the player leaves with "Malformed packet!".
- **Reproduction:** from source: cast any combat spell at Lucien during the quest without the pendant.
- **Authentic:** the rscplus archives hold 2 such casts, both in R-160e5fcc: Wind Strike at 0:45:05.44 (client packet
  1216) is answered by Lucien's "I'm sure you don't want to attack me really" at 0:45:06.04 (server packet 11463), his
  "I am your friend" three ticks later, then "You decide you don't want to attack Lucien really" three ticks after
  that and "He is your friend" two after that, both game messages (type 0); no rune is spent, and the player stays.
  The cast at 0:45:24.66 is answered the same. The plugin's refusal of an attack, the same four lines
  (`TempleOfIkov.java:662-667`), keeps the same spacing from his second line on, three ticks and then two, in all 7
  seen (3 recordings). Upstream's code means quest messages (`Functions.java:203`), each line three ticks after the one
  before.
- **Fix:** send the refusal from the handler: the first line, the second three ticks on, the messages three and two
  ticks after it, the player busy until the last.
- **fastrsc:** fixes it as the archives show (design §2, "Implementation bugs of upstream's, fixed"): his lines and
  the two game messages paced as the recordings pace them, the caster busy until the last; no runes taken, no spell,
  the caster stays (`LucienCastLiveTest`). No corpus file reaches it. **Found in:** milestone 2's review (slice 03).

### U187. Ana's cart driver calls the guards with no mercenary near: the test is inverted, and the plugin throws on a null guard

- **Who:** any player in Tourist Trap's mining camp who angers the cart driver (`Tourist_Trap_Mechanism.java:735`,
  `:753`, `:831`, `:863`).
- **Upstream:** `driverCallGuards` draws `succeed` from 0 to 1 and, on 0, looks for a mercenary within 15 tiles; it
  adds one at the player only when one is found (`if (mercenary != null)`, `Tourist_Trap_Mechanism.java:895-899`).
  With none found, `npcsay` takes the null NPC and `mercenary.startCombat(player)` throws a `NullPointerException`
  (`:900-901`), so the plugin stops: the search, the beating and the cell (`:902-909`) never come, and the player
  stays free.
- **Reproduction** (seen on the reference: round ten's `aim10-001` on Cabbage at tick 21,778, where "Some guards
  notice you and come over." has nothing after it; `docs/coverage.md`, "Round ten, recorded", names `aim10-003`): anger the cart driver with no mercenary within 15 tiles, until the draw is 0.
- **What the player sees:** "Guards! Guards!", "Some guards notice you and come over.", then nothing.
- **Authentic:** the archives hold 12 of the driver's calls of the guards, in 3 recordings (R-73c712cd 4, R-9c8c4007
  3, R-ded04e82 5); at each, mercenaries were in view, the nearest 2 to 5 tiles from the player, none with none near.
  8 were "You quickly slope away and hide from the guards." Three were noticed, all in R-ded04e82, and in each the
  mercenary that came was one already in view, the nearest to the player, with no NPC added: at 5:22:53.28 (server
  packet 77627) one 2 tiles away at the call says "Oi, what are you two doing?" in the same tick (77630), attacks
  (77633) and is moved onto the player's tile (77636); at 5:27:09.14 (78637) one 3 tiles away does the same (78640,
  78643, 78646); at 5:34:56.88 (80430) one 5 tiles away says it (80433) and does not attack. Each time the same
  mercenary says "Into the cell you go! I hope this teaches you a lesson." (77676, 78684, 80466), and the player is put
  at 89,801 (77684, 78692, 80472). The search's key lines are U188. One more call, at 1:21:39.64 (18819), came while
  the player in the cell was bending its bars: a mercenary 5 tiles away said "Oi" (18829) and "Into the cell" (18857),
  with none of the scene's messages and no move.
- **Fix:** `if (mercenary == null)`. It changes the case with a mercenary near too: that one comes, as the recordings
  show, with no mercenary added and no two-tick wait (`:897-898`).
- **fastrsc:** fixes it (design §2), under the user's rule that upstream's code does not throw (2026-11-22, "Fix
  it") and the user's that the recordings lead (2026-11-22): the mercenary near comes, as the recordings show, and
  with none near, which no recording shows, one is added at the player for 60 s as upstream's code means; the search,
  the attack and the cell follow (`CartDriverGuardsLiveTest`). The scene runs at Jagex's pacing, the user's "Follow
  the recordings" (2026-11-22): "Oi" in the notice's tick, the attack two ticks on, the search one after, and U188's
  from there. Which mercenary within 15 tiles `ifnearvisnpc` picks stays upstream's. **Found in:** `docs/coverage.md`,
  round ten.

## Medium

### U28. Logins past five a tick are dropped unanswered

- **Who:** any player when more than `max_logins_per_server_per_tick` (5) arrive in a pass.
- **Upstream:** `LoginExecutor.java:64-69` skips the request and `:131-137` removes it anyway.
- **Reproduction** (seen on the reference: the persistence bench's storm, 39,743 attempts unanswered): the client waits
  out its own timeout and tries again.
- **Fix:** remove a request from the set only when it was processed (`iterator.remove()` inside the `if`).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** design §2; audit-order-and-threads.md H3; persistence-bench.md.

### U29. A former name's login is counted per IP and never taken back

- **Who:** the owner of a renamed account (U2).
- **Upstream:** `LoginRequest.java:289` adds the typed name's hash; `PlayerSaveRequest.java:63` and `World.java:893`
  remove the account's.
- **Reproduction** (from source, not run live): log in by a former name and out, 10 times from one IP
  (`max_players_per_ip`, `ServerConfiguration.java:436`); the IP is then refused (6) until a restart.
- **Fix:** U2's fix (the hash recomputed after the swap).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** content-port.md §7.5 (fourth batch); commit `b302345`.

### U30. The session id is sent by a raw thread per connection, racing the client

- **Who:** the operator (`session_id_sender_timer: 0` breaks 196–204 logins); any client at the stock 640 ms, rarely.
- **Upstream:** `RSCConnectionHandler.java:43-44` (a new thread per connection), `RSCSessionIdSender.java:26-44` (sleeps,
  draws from the game's shared RNG at `:28`, writes 8 or 4 bytes), `RSCConnectionHandler.java:67` and `:77-93` (the first
  read and opcode 32 set the flags the thread tests at `:30` and `:37`, a check-then-act race).
- **Reproduction** (met while recording the 196–203 corpora: at a timer of 0 the 4 bytes beat a 203 client's opcode 32;
  plan.md): set the timer to 0 and log in with a 203 client.
- **Fix:** send the id from the connection handler's own event loop (`ctx.executor().schedule(...)`) with its own
  `SecureRandom`.
- **fastrsc:** tick-anchored, from a keyed stream (design §2 table).
- **Found in:** design §2; audit-order-and-threads.md T4; plan.md (revisions 196–203).

### U31. The player hash index is a plain `HashMap` the login thread reads

- **Who:** any player logging in while others join or leave.
- **Upstream:** `PlayerList.java:9`; read through `World.getPlayer(hash)` by the login thread at `LoginRequest.java:244`
  while the game thread adds and removes.
- **Reproduction** (from source, not run live): a concurrent resize can make the lookup miss an online player, so the
  online test passes (U1's state).
- **Fix:** `new ConcurrentHashMap<>()`.
- **fastrsc:** logins validate between ticks on the game thread.
- **Found in:** audit-order-and-threads.md T5.

### U32. Logout removal, friend alerts and clan and party detach run on the login thread mid-tick

- **Who:** any player logging out.
- **Upstream:** `PlayerSaveRequest.java:60-82`, run from the login thread's pass (`LoginExecutor.java:62`).
- **Reproduction** (from source, not run live): a player can vanish from regions and lists between two other players'
  updates in one tick; the friend "offline" packets land in whichever flush follows.
- **Fix:** queue `logoutSaveSuccess`'s body as an `ImmediateEvent` on the game thread.
- **fastrsc:** lands at a tick boundary (design §2 table).
- **Found in:** audit-order-and-threads.md T6; reference `perf` commit `3678b07e4`.

### U33. A ground item past a region edge cannot be taken

- **Who:** any player.
- **Upstream:** `GroundItemTake.java:64-65` looks the item up in the player's own region, so an item on the next region's
  tile, reached from this side, is never found. `ItemUseOnGroundItem.java:48` and `:67` look an item used on up the same
  way, at the click and on arrival: the click is refused as "item use on ground item null item" and the walk reset.
- **Reproduction** (from source, not run live): drop an item on a region's first row, step across the edge, and take it.
- **Fix:** look it up in the item's region: `getPlayer().getWorld().getRegionManager().getRegion(item.getLocation())`,
  at all three sites.
- **fastrsc:** fixes it at all three (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** engine-skeleton.md "Open points" (quirks in the take path).

### U34. Poisoned arrows and bolts below dragon never poison

- **Who:** any player ranging.
- **Upstream:** `RangeUtils.java:107-141` lists poisoned darts, spears, daggers and knives, but of arrows and bolts only
  the dragon ones; `:212` is the only test. Missing: `POISON_BRONZE_ARROWS` (574), `POISON_CROSSBOW_BOLTS` (592),
  `POISON_IRON_ARROWS` (639) to `POISON_RUNE_ARROWS` (647).
- **Reproduction** (from source, not run live): fire poison bronze arrows at an NPC.
- **Fix:** add the missing ids to the set.
- **fastrsc:** keeps it.
- **Found in:** engine-skeleton.md "Open points".

### U35. Every NPC aggroes at `aggro_range`: the behaviour is built before the id

- **Who:** any player near the bandits, black knights and undead ones.
- **Upstream:** `Npc.java:127-128` builds `NpcBehavior` before `setID`, so its switch (`NpcBehavior.java:51-63`) sees id
  0: the 2, 10 and 3 radii never apply, and `draynorManorSkeleton` (`:47-49`) is never true.
- **Reproduction** (seen on the reference: the exit corpus's sweeps diverged on it until fastrsc copied it; plan.md,
  engine part 5): stand three tiles from an aggressive bandit.
- **Fix:** swap the two lines.
- **Authentic:** the recordings agree with the radius of 1 that every NPC gets, those three included. With the NPC
  standing and the player arriving and then standing still for 10 ticks, the NPC opens a fight the next tick 80.5% of
  the time at one tile (1,666 of 2,069, aggressive types pooled), 3.3% at two (49 of 1,463), 0.3% at three and four;
  of the 22 aggressive types with 10 such arrivals or more at one tile and at two, none comes near its one-tile rate at
  two (0 to 0.125 against 0.12 to 1.00). Bandits: no fight opened from two tiles or more in 87 standing exposures at
  two and 712 at three or four; black knights 1 of 6 arrivals at two, 14 of 16 at one; undead ones none at two in 213.
  The 2 to 6 tiles of the rscsundae comparison (engine.md §2.1) were walk-backs that took in a wander step ending next to
  the player: a pirate stood four tiles from a still player for 11 ticks before it walked in (R-32ce9f19 at tick 31),
  where any reach of four would have started at once. The two exceptions are U231's: UndeadOnes and Rowdy Guards hunt a
  player who comes within 4 tiles, which counting hunt starts against a baseline shows, where fights alone did not.
- **fastrsc:** keeps it, as the recordings show, but for those two (U231).
- **Found in:** engine-skeleton.md "Open points"; plan.md (engine part 5).

### U36. The post-login aggression grace compares milliseconds with seconds

- **Who:** any player logging in among aggressive NPCs.
- **Upstream:** `NpcBehavior.java:394` tests `getLastLogin()` with the millisecond combat-timer test, but the field holds
  epoch seconds (`PlayerService.java:180`, `Player.java:1252-1254`), and the previous login's at that.
- **Reproduction** (from source, not run live): the test is always true, so NPCs may attack on the login tick.
- **Fix:** keep the current login's time in milliseconds (`Player.currentLogin`, set at `Player.java:2079`) and test
  that.
- **fastrsc:** keeps it.
- **Found in:** 2026-11-13-audit-randomness-and-time.md §2.1.

### U37. `Mob.nextStep` tests the current tile's Y block for a straight step

- **Who:** any mob stepping straight north or south.
- **Upstream:** `Mob.java:339`: `(myYBlocked && myX == newX)` where the X case beside it tests `newXBlocked`.
- **Reproduction** (from source, not run live): a straight vertical step is blocked by a wall on the current tile's Y
  side.
- **Fix:** `(newYBlocked && myX == newX)`, if the authentic behaviour does not say otherwise.
- **fastrsc:** keeps it.
- **Found in:** engine-skeleton.md "Open points".

### U38. `CatGrowthTrigger` fires without a kitten and ends the player's NPC interaction

- **Who:** any player: every 50 activity (2 a step, 5 a periodic save).
- **Upstream:** `Player.java:1950-1958` fires the trigger whether or not a kitten is carried; the default plugin ends its
  script, and `ScriptContext.java:411-430` clears the player's NPC interaction. So Sheep Herder's player stops facing the
  sheep (`Player.java:2425-2436`) and Digsite's pickpocketed workman roams (`Npc.java:945-975`).
- **Reproduction** (seen on the reference: three Sheep Herder files and one Digsite file of the full suite).
- **Fix:** fire the trigger only when the inventory holds a kitten, and skip `setInteractingNothing` for the default
  plugin.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md (the last three engine divergences); content-port.md §7.3.18.

### U39. Two plugins block one input; the order is per JVM

- **Who:** any player using the overlapping inputs.
- **Upstream:** `PluginHandler.java:44` (`HashMultimap` by identity hash), every blocking plugin run. For example the
  Dragon Slayer map pieces (`DragonSlayer.java:468-471` against `InvUseOnItem.java:362-364`), whose messages swap order;
  a glass of milk or a potion of Saradomin, where the custom plugin may remove the item before `Drinkables` re-reads its
  slot and throws (`Drinkables.java:31-33`). 13 such families (audit §4).
- **Reproduction** (from source, the order checked over boots: audit-order-and-threads.md §4): combine the three map
  pieces on two boots.
- **Fix:** register plugins in a `LinkedHashMultimap` in a fixed (sorted) order, and let the first blocking plugin win.
- **fastrsc:** an order shuffled once per boot from the seed (design §2 table).
- **Found in:** design §2; audit-order-and-threads.md §1 H1, §4.

### U40. Bad-luck mitigation's tiers in `HashMap` order: five unreachable

- **Who:** players killing the custom KBD for the dragon 2h.
- **Upstream:** `BadLuckMitigation.java:34-39` takes the first key at or above the kills in `HashMap` order, which is
  `[2000, 4000, MAX, 2500, 4500, 3000, 5000, 3500]`; the 2500, 3000, 3500, 4500 and 5000 tiers never apply.
- **Reproduction** (from source; the order computed on the JDK, audit §1.2 H7).
- **Fix:** a `TreeMap`, iterated in key order.
- **fastrsc:** keeps it.
- **Found in:** audit-order-and-threads.md H7.

### U41. A party member logging out is dropped untold and keeps the party

- **Who:** any party member logging out.
- **Upstream:** `Party.java:61-67` tells and detaches the member only if `isOnline()`, which is already false while it
  unregisters.
- **Reproduction** (from source, not run live): log out of a party; its player keeps the party reference, and is not
  sent the leave.
- **Fix:** detach whenever `member.getPlayerReference() != null`.
- **fastrsc:** keeps it.
- **Found in:** engine-skeleton.md "Open points" (party quirks).

### U42. Ungadulu's dialogue recurses until the plugin thread's stack overflows

- **Who:** any player in Legends' Quest who keeps choosing Ungadulu's menus in one conversation.
- **Upstream:** `LegendsQuestUngadulu.java:504`, `:551`, `:606` call `ungaduluTalkToDialogue` from inside itself.
- **Reproduction** (seen on the reference: `LegendsQuestV2IT…[uranium].16`, about 4,000 menus; the depth varies with JIT
  state, so the file does not replay).
- **Fix:** loop in the dialogue instead of recursing.
- **fastrsc:** continuations do not overflow; the reference flags the overflow as ASYNC (`b62470c93`).
- **Found in:** plan.md (full IT suite recorded); coverage.md; reference commit `b62470c93`.

### U43. `::unban` of an online player logs it out as banned

- **Who:** a moderator.
- **Upstream:** `Moderator.java:1191-1196` bans for 0 minutes; `GameDatabase.java:464-469` unregisters an online target,
  forced, "banned … for 0 minutes", before anything tests the time.
- **Reproduction** (seen on the reference: round three's `other-2` flow on all five confs).
- **Fix:** skip the unregister when `bannedForMinutes == 0`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** content-port.md §7.5 (round three).

### U44. NPC loot events: a lifetime in ms multiplied again as minutes; the stop event stops itself

- **Who:** event staff (`::chickenevent`, `::npcevent`).
- **Upstream:** `HourlyNpcLootEvent.java:46` passes `lifetime * 60 * 1000`; `NpcLootEvent.java:156` and `:170` multiply by
  60000 again in `int`, which overflows; the stop event's `stop()` at `:174` stops itself, not the loot event.
- **Reproduction** (seen in the reference's logs over the explorer corpus).
- **Fix:** pass minutes at `:46`; call `NpcLootEvent.this.stop()` at `:174`.
- **fastrsc:** fixes the lifetime (design §2, "Implementation bugs of upstream's, fixed"): the hourly event passes
  minutes. The stop event's `stop()` of itself is kept: it is harmless, the loot event being a `SingleEvent` that has
  already run (`docs/upstream-bugs-triage.md`, U44).
- **Found in:** content-port.md §7.5 (round two).

### U45. Players in view pass 255 and the 8-bit count wraps

- **Who:** any player in a crowd of more than 255.
- **Upstream:** `GameStateUpdater.java:445-446` adds the player and only then tests `size() >= 255`, so a full list grows
  by one a tick; the count goes out in 8 bits, 256 as 0.
- **Reproduction** (seen live by the bot, 297 bots on one tile): the client's list desyncs and never heals for players
  who stand still.
- **Fix:** test before adding: `if (playerToUpdate.getLocalPlayers().size() >= 255) break;` ahead of `:434`.
- **fastrsc:** fixes it: tests before adding, against the client's count, 251 for every authentic family as Jagex's
  server held it (no archive SEND_PLAYER_COORDS holds more; ten recordings plateau at exactly 251) and 255 for the
  custom client; players past it get no updates until there is room (design §2, "At most 251 players in an authentic
  client's view, 255 in the custom client's"; the user, 2026-11-15 and 2026-11-16). fastrsc-reference `appfirst` does
  the authentic cap in lockstep (`457cf923c`).
- **Found in:** design §2; plan.md (the protocol-agnostic core).

### U46. System-update countdown drifts (truncated seconds)

- **Who:** everyone, during `::shutdown` or `::update`.
- **Upstream:** `Server.java:991` truncates to whole seconds every 10 ticks; `Payload235Generator.java:161` and
  `Payload203Generator.java:162` convert `seconds / 32 * 50`, so 235 clients see 300, 289, 279, 268 where Jagex sent 300,
  290, 280, 270.
- **Reproduction** (from source, compared with 597 Jagex countdown steps: authentic-replays.md §5.2 item 7).
- **Fix:** send the remaining ticks: `builder.writeShort((int) (getTimeLeftMillis() / GAME_TICK))`.
- **fastrsc:** sends the remaining ticks to 196–203 and 235 (design §2, "The system-update countdown"; user, P7).
- **Found in:** authentic-replays.md §5.2; design §2.

### U47. Stats: a magic of 0 shows as 1 (and prayer on worlds without prayers)

- **Who:** any player with a drained magic, on every family but 69.
- **Upstream:** `StatInfoStruct.java:35-55` (the good and evil fields default to 1), `:144-188` (the getters take the
  maximum with them); 69 writes the plain fields (`Payload69Generator.java:121-122`, `:139-140`).
- **Reproduction** (run in a differential test: `GeneratorCases` at a magic of 0 against each upstream generator).
- **Fix:** default the retro fields to 0, or have the getters ignore them unless the world uses the retro skills.
- **fastrsc:** keeps upstream's arithmetic in every family (plan.md, the stats' getters; user).
- **Found in:** plan.md (client revision 38); protocol-layer.md §4.3, §9.

### U48. 69: the inventory packet is always item ids 0 to 34

- **Who:** a 69 client.
- **Upstream:** `Payload69Generator.java:229-238` writes ids 0 to 34 with fixed amounts; the real loop is commented out
  (`:239-251`).
- **Reproduction** (run in a differential test against `Payload69Generator`).
- **Fix:** restore the commented loop over `is.inventorySize`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md (revisions 69–177); protocol-layer.md §9.

### U49. 69: player chat sent without its text

- **Who:** a 69 client.
- **Upstream:** `GameStateUpdater.java:796` adds chat as an `RSCString`; `Payload69Generator.java:311-324` has no case
  for it. 69 also gets NPC chat in the retro layout (`GameStateUpdater.java:516-518`, from `ActionSender.java:113-116`'s
  set) but player chat in the modern one.
- **Reproduction** (run in a differential test against `Payload69Generator`).
- **Fix:** an `RSCString` case writing the text as the retro NPC chat does.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md; protocol-layer.md §4.3.

### U50. 69: a private message's length is a signed byte

- **Who:** a 69 client sending a message over 127 bytes.
- **Upstream:** `Payload69Parser.java:272-273` (`readByte`, then `readString(len)` with a negative length).
- **Reproduction** (run in a differential test against `Payload69Parser`).
- **Fix:** `packet.readUnsignedByte()`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md; protocol-layer.md §9.

### U51. 115: chat encoded with another word list than it is decoded with

- **Who:** a 115 client.
- **Upstream:** the parser decodes with `StringUtil.getGoodWords()` (`Payload115Parser.java:685-688`); the generator
  encodes with its own inline 4,229 words (`Payload115Generator.java:550-554`).
- **Reproduction** (run in a differential test: `make115ChatMessage` against fastrsc's `Chat115`).
- **Fix:** encode with `StringUtil.getGoodWords()` too.
- **fastrsc:** keeps it.
- **Found in:** plan.md; protocol-layer.md §9.

### U52. 115: appearance bytes checked against 140's limit

- **Who:** a 115 client.
- **Upstream:** `Payload115Generator.java:494`, `writeAppearanceByte(…, 140)`.
- **Reproduction** (run in a differential test against `Payload115Generator`).
- **Fix:** pass 115 (and add its limit to `AppearanceId.maximumAnimationSprite`).
- **fastrsc:** keeps it.
- **Found in:** protocol-layer.md §4.3 (which cites `:480`, the case label).

### U53. 38: an NPC past index 1023 loses bits; its updates use the index modulo 1000

- **Who:** a 38 client on a world with more than 1,024 NPCs.
- **Upstream:** `GameStateUpdater.java:167`, `:187` pack `index << 6` into a short; `:513`, `:527` send
  `safeNPCIndex`, the index modulo 1000.
- **Reproduction** (run in a differential test against `Payload38Generator`).
- **Fix:** use `safeNPCIndex` in the position packet too.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md (client revision 38); protocol-layer.md §4.3.

### U54. 233–235: every appearance entry carries the viewer's appearance id (P4)

- **Who:** a 235 client seeing two or more players' appearances in one packet.
- **Upstream:** `GameStateUpdater.java:844` writes `player.getAppearanceID()`, the viewer's, not
  `playerNeedingAppearanceUpdate`'s (`:856` likewise for 196–203).
- **Reproduction** (compared with Jagex: 58,118 of 58,224 packets with two or more entries have differing ids;
  authentic-replays.md §5.2 item 4).
- **Fix:** `playerNeedingAppearanceUpdate.getAppearanceID()` at `:844` and `:856`.
- **fastrsc:** keeps it until a real client says what it changes (plan.md, `realclient`).
- **Found in:** authentic-replays.md §5.2, catalogue P4.

### U55. 196–204: the known-players packet stores appearance ids as indices

- **Who:** a 196 to 204 client.
- **Upstream:** `KnownPlayersHandler.java:13` copies `playerServerAppearanceId[i]` into `knownPlayerPids`; `isKnownPlayer`
  compares that with a server index (`Player.java:4096-4103`), which sets the known-player bit
  (`GameStateUpdater.java:441-443`).
- **Reproduction** (from source, not run live).
- **Fix:** `player.knownPlayerPids[i] = payload.playerServerIndex[i];`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** this report.

### U56. The skin colour is clamped to the described player's limit, not the viewer's

- **Who:** an authentic viewer of a custom-client player with a skin colour past 4.
- **Upstream:** `GameStateUpdater.java:997`, `:1005` pass `playerNeedingAppearanceUpdate.getClientLimitations()`.
- **Reproduction** (from source, not run live).
- **Fix:** `player.getClientLimitations().maxSkinColor`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** protocol-layer.md §5.5.

### U57. WebSocket is on by default; without a certificate every connection fails

- **Who:** the operator.
- **Upstream:** `ServerConfiguration.java:418` (`want_feature_websockets` defaults to true); `Server.java:491-493` only
  warns when no certificate is set; `RSCMultiPortDecoder.java:55` makes `new OptionalSslHandler(null)`, which throws at
  every connection's first bytes.
- **Reproduction** (from source, not run live): boot without `ssl_server_cert_path` and connect to `ws_server_port`.
- **Fix:** do not open the WebSocket port without a certificate, and log why.
- **fastrsc:** refuses to start the listener, naming the missing setting (protocol-layer.md §9; lead).
- **Found in:** protocol-layer.md §7.2.

### U58. `requiresAppearanceUpdateFor` walks every known appearance for each player in view

- **Who:** any crowd.
- **Upstream:** `Player.java:669-681`: an `entrySet` scan of `knownPlayersAppearanceIDs`, a map, for each player in view.
- **Reproduction** (measured on the reference: 24–32% of the game thread at 2,000 players, performance.md).
- **Fix:** `Integer known = knownPlayersAppearanceIDs.get(player.getUsernameHash());`.
- **fastrsc:** a direct lookup.
- **Found in:** performance.md; plan.md (engine part 11).

### U59. The scenery in view is listed from the regions twice per viewer per tick

- **Who:** any player.
- **Upstream:** `GameStateUpdater.java:1079` and `:1236` each call `getViewArea().getGameObjectsInView()`.
- **Reproduction** (measured on the reference: 10% of the game thread at 2,000, performance.md).
- **Fix:** list once per viewer per tick and pass the list to both passes.
- **fastrsc:** skips both passes while nothing they read changed.
- **Found in:** performance.md.

### U60. Three MySQL round trips per statement (`isValid` and `SELECT CURRENT_DATE`)

- **Who:** the operator on MySQL or MariaDB.
- **Upstream:** `MySQLDatabaseConnection.java:116-126` (every `getConnection` calls `isValid(2)` and `checkConnection`),
  `:91` (`SELECT CURRENT_DATE`).
- **Reproduction** (measured on the reference: 37.5 of a save's 58.6 statements are these, persistence-bench.md).
- **Fix:** test the connection only after a failure, or on the keep-alive timer.
- **fastrsc:** n/a (Postgres).
- **Found in:** persistence-bench.md.

### U61. bcrypt runs on the single login thread

- **Who:** every login.
- **Upstream:** `DataConversions.java:150-163` (`BCrypt.checkpw`), from `validateLogin` on the login thread
  (`LoginRequest.java:189`, `:193`, `:265`).
- **Reproduction** (measured on the reference: 59% of its other threads' samples, performance.md).
- **Fix:** check passwords on a small pool and queue the rest of the login after.
- **fastrsc:** off the login lane (`store` branch, under way).
- **Found in:** performance.md.

### U62. A full world's shutdown save takes minutes

- **Who:** the operator.
- **Upstream:** the saves run one at a time on the login thread (`LoginExecutor.java:62`, U24, U60).
- **Reproduction** (measured on the reference: the last save 129 s after the 30 s countdown, persistence-bench.md).
- **Fix:** U24's and U60's.
- **fastrsc:** 10.4 s for the same world.
- **Found in:** persistence-bench.md.

### U99. A group teleport reaches each player it moves twice

- **Who:** staff (`::groupteleportto` and its aliases, `Event.java:197-198`).
- **Upstream:** the loop walks `player.getRegion().getPlayers()` (`Event.java:1327-1350`), a `LinkedHashMultimap`'s
  values (`Region.java:29`, `:102-104`), whose iterator checks for no change. A teleport within the region takes the
  player's entry out and puts it back at the end, so the walk reaches the player again: it is teleported a second
  time, told "You have been teleported to … from …" twice, and counted twice in the caller's reply.
- **Reproduction** (seen on the reference, explorer round three's `other-1` flow, all five confs): explorera's
  `::groupteleportto explorerb`, with explorerb and explorerc beside it, sends explorerc the line twice in the tick.
- **Fix:** copy the region's players before the loop: `for (Player targetPlayer : new ArrayList<>(player.getRegion().getPlayers()))`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the teleport walks a copy of the
  region's list.
- **Found in:** content-port.md §7.5 (the fifth batch).

### U102. Other players' second names cut to one letter in a big packet

- **Who:** any player using a 235 client who receives 65 or more appearances in one packet.
- **Upstream:** `GameStateUpdater.java:849-853` writes each other player's second name as its first character once a
  packet holds 65 or more appearances, to save bytes. The client keeps it as the player's second name, so rscplus's
  name labels read "w".
- **Reproduction** (seen with the real 235 client in a crowd of 200; `docs/real-client.md`, evidence
  `e1-crowd-200-one-letter-names.png`).
- **Fix:** send the whole name, once updates are bounded (U101).
- **fastrsc:** fixes it: every second name whole (design §2, decided by the user; `PlayerUpdateBoundTest`).
- **Found in:** `docs/real-client.md`.

### U103. A player who enters view and speaks in the same tick has no name on the chat line

- **Who:** any player using a 235 client.
- **Upstream:** a tick's chats are written before its appearances (`GameStateUpdater.java:722`, `:831`), so a speaker
  the client has not yet been told about shows a chat line with no sender. This is the update order of catalogue P3
  (`docs/authentic-replays.md` §5.2), which the user chose to keep as upstream's bytes.
- **Reproduction** (seen with the real 235 client, two lines in a crowd session; `docs/real-client.md`).
- **Fix:** write appearances before chats, or Jagex's order (P3).
- **fastrsc:** fixes it as Jagex's server did: every appearance before every other entry, to every authentic family,
  the others after them in upstream's grouping, and a 38 client's appearance packet before its other updates (design
  §2, "Every appearance first to an authentic client"; the user, 2026-11-16, superseding a narrower rule of
  2026-11-15). Jagex's recordings: 102,764 packets with both in 1,185 recordings, never the other way. The custom client
  keeps upstream's order. fastrsc-reference `appfirst` does the same in lockstep (`213450e93`).
- **Found in:** `docs/real-client.md`.

### U106. A packet handler's exception, or an event's Error, is swallowed

- **Who:** the operator.
- **Upstream:** `PayloadProcessorManager.java:167-168` catches every exception from a packet handler, returns false and
  logs nothing, so the "Malformed packet!" logouts of U104 and U105 leave no trace of their cause. An event's `Error`
  passes `GameTickEvent.call`'s catch of `Exception` (`GameTickEvent.java:57-66`) into the pool's future, which
  `invokeAll` keeps and nobody reads (`GameEventHandler.java:84-91`, `:109-115`): nothing is logged, and the event,
  not stopped, runs again the next pass.
- **Fix:** log the exception with the player and the opcode, and the event's `Error` with the event's name.
- **fastrsc:** logs both (contained, `docs/hardening.md`); the event runs again as upstream's does
  (`EventStoreTest`).
- **Found in:** `docs/content-port.md` §7.5, round four.

### U107. The Family Crest gauntlets are duplicated by a death

- **Who:** any player in Family Crest.
- **Upstream:** an untradeable item is dropped at the death tile for its owner for 1,000 ticks
  (`Inventory.java:504-510`), and the gauntlets are also given back new (`:540-548`; upstream's comment there calls it
  authentic). Walking back gives two pairs.
- **Reproduction** (the round-four `death` flow ran the give-back, not the walk back).
- **Impact:** none on the four live confs: the gauntlets are untradeable and `can_offer_untradeables` is false.
- **fastrsc:** keeps it.
- **Found in:** `docs/content-port.md` §7.5, round four.

### U109. `::ipmute <ip> 0` lifts the mute of every player online

- **Who:** a super moderator lifting an IP mute.
- **Upstream:** `SuperModerator.java:663-670`: the lift sets `setMuteExpires(0)` on every player of the world, not those
  of the IP.
- **Reproduction:** from source: mute a player (`::mute <name> 60`), then `::ipmute 10.9.8.7 0`; the player can talk.
- **Fix:** only the players whose `getCurrentIP()` is the IP.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** notbuilt1.

### U110. The statements only MySQL runs fail on SQLite

- **Who:** staff on a world whose database is SQLite (upstream's own default, and the reference).
- **Upstream:** `UPDATE … JOIN` and `DELETE i.*, i2.* … JOIN`, which SQLite cannot parse: `save_BankRemove` and
  `save_BankRemovePartialStack` (`MySqlQueries.java:112-113`), `save_InventoryRemove` (`:121`),
  `unmutePlayersByLoginIp` (`:170-173`) and `queryBatchUpdatePlayerMutes` (`MySqlGameDatabase.java:2792-2822`).
  `SqliteGameDatabase` overrides none of them.
- **Reproduction:** from source. An offline player's bank or inventory removal answers "Database Error! Check the
  logs."; `::ipmute <ip> 0` throws after lifting the IP's mute and every online player's (U109), so its reply is never
  sent; a mute-all with an offline account already muted answers "A database error occurred while muting related
  accounts."
- **Fix:** correlated subqueries (`UPDATE player_cache SET value = ? WHERE key = ? AND playerID IN (SELECT id FROM
  players WHERE …)`), or SQLite overrides.
- **fastrsc:** runs them as MySQL does, as upstream's live worlds run MySQL; the reference cannot show them, so they
  are checked by content-api's `EngineViewsTest` and backbone's `StaffRowsTest`. **Found in:** notbuilt1.

### U113. A password change logs the old and new hashes

- **Who:** anyone who can read `player_security_changes`.
- **Upstream:** `PasswordChangeRequest.java:105-106` logs "From: <old hash>, To: <new hash>";
  `RecoveryAttemptRequest.java:150-152` the same with "(@Recovery)". A legacy account's hash is salted SHA, cheap to
  attack.
- **Reproduction:** from source.
- **Fix:** log the event and the IP, not the hashes.
- **fastrsc:** writes a security change row at each point upstream does (`identity_security_changes`: the identity,
  the world, upstream's `eventAlias`, game seconds, the IP, a message), a password change's message "Password changed"
  with no hash; the other messages are upstream's, which hold none (`RecoveryChangeRequest.java:147-148`,
  `SecuritySettingsHandler.java:56`, `:169`). A recovery sets no password (password recovery is off), so it writes no
  row. Checked by backbone's `StoreTest` and server's `SecurityLaneTest`. **Found in:** notbuilt1.

### U121. On SQLite, bank presets are saved as quoted text and never read back

- **Who:** any player on a SQLite server with `want_bank_presets`; a MySQL server is not affected.
- **Upstream:** the load runs its query through `JDBCDatabase.executeQuery`, which closes the statement before the
  consumer reads its result set (`JDBCDatabase.java:33-62`); sqlite-jdbc 3.34.0's closed result set answers `next()`
  false, so `queryLoadPlayerBankPresets` returns no preset (`SqliteGameDatabase.java:168-187`). The save writes each
  preset's hex inside double quotes (`bank_presets.xml:7-8`) after the query's filling has put the string in
  apostrophes (`NamedParameterQuery.java:84-85`), so SQLite keeps the text `'…'`, apostrophes included, which
  `Hex.decodeHex` would refuse (`SqliteGameDatabase.java:153-162`, `:179-180`).
- **Reproduction:** seen on the reference: a preset saved in the bank, then a logout and the saved character loaded
  (the exit corpus's `ColeslawBankTradeIT#a_preset_wears_the_whole_kit_in_one_packet`): its SAVED digest holds empty
  presets. Both halves run in sqlite-jdbc 3.34.0 alone.
- **Impact:** every login loads empty presets, and the save after it writes them empty, so presets last one session.
- **Fix:** read the result set inside the statement's scope; bind the bytes as a parameter, as the MySQL save does
  (`MySqlGameDatabase.java:1722-1746`).
- **fastrsc:** reads them back, as upstream on MySQL does (`MySqlGameDatabase.java:746-788`), its live servers'
  store (design §7). The replays' SAVED digests digest presets empty, as the reference reads them back
  (`docs/engine-skeleton.md`, SAVED). The importer reads a SQLite server's text inside its apostrophes.
- **Found in:** `docs/backbone.md`, The store (bank presets).

### U154. A Fishing Trawler trip that ends with an empty net leaves its crew aboard

- **Who:** any player on the Fishing Trawler, all four confs.
- **Upstream:** when the trip's time runs out (`FishingTrawler.java:249-251`), `endGame` sends the crew home only when
  the net holds fish (`:309-329`): the box "you have trawled a full net", "murphy turns the boat towards shore", the
  move to the shore, the reward and the trip counted, the interface hidden. With `fishCaught == 0` it does none of it
  (`:310-311`, an empty branch) and goes straight to `players.clear()`, `resetGame()` and the cleanup stage
  (`:330-332`), whose only moves are of players a sinking boat failed to move (`:111-140`). The crew stays on the
  boat, no longer in the trip. The net catches only while whole (`:275-279`) and tears at about one wave in four
  (`:281-290`), so a trip whose net tears early and is never mended with a rope can come back empty.
- **Reproduction** (seen on the reference: round seven's `trawlerhome` on Coleslaw and Cabbage, the trip with two
  aboard; JaCoCo has the `fishCaught == 0` side of `:310` run there and not on Uranium or Preservation): board with
  two, fill the leaks and bail to the end, and never inspect the net.
- **What the player sees:** the trip's time runs out and nothing happens: no message, no move, the interface frozen
  at its last values; the leaks stop. The ways off are the floating barrel (`ExitBarrel.java:17-25`: three damage, put
  on the shore at 550,711) and Murphy aboard, whose "I insist murphy, take me back" sinks the boat for them ("you're
  lost at sea!", `Murphy.java:223-238`). A player who logs out aboard logs back in aboard.
- **Authentic:** the rscplus archives have six trips brought home ("murphy turns the boat towards shore", 6 in 2
  recordings) and nine lost at sea (9 in 5); none ends with an empty net. The RuneScape Classic wiki calls the
  Trawler intentionally buggy.
- **Fix:** send the crew home in both cases, the reward and the box only with fish.
- **fastrsc:** keeps it, by the user's rule for content bugs (no throw and no evidence: kept and logged, as it may be
  authentic jank): `trawlerhome` on Coleslaw and Cabbage replays clean. Logged for the upstream report.
- **Found in:** `docs/coverage.md`, round seven.

### U155. Mice to Meet You's side quest keeps its stage as a long, so every later read of it throws

- **Who:** players holding Eak the Mouse, Coleslaw and Cabbage, once they start its side quest of Eak's lost
  friends, with the Mice to Meet You event (`mice_to_meet_you`, off in every shipped conf) on or off: the plugins run
  either way, and Death's branch with the event off writes the stage too (`Death.java:392-397`).
- **Upstream:** the side quest's stage is written with `getCache().store(key, n)` on an int literal
  (`EakTheMouse.java:231`, `:312`; `Death.java:390`, `:396`, `:406`), which Java resolves to `store(String, long)`
  (`Cache.java:74-76`), so the cache holds a `Long`; every read is `getInt` (`EakTheMouse.java:211`, `:249`;
  `Death.java:382`), which throws "Object found, but not an Integer" for anything but an `Integer` or a `String`
  (`Cache.java:87-100`). The side quest starts with the first write: Eak used on Ester after Death Island (`:312`).
- **Reproduction** (seen on the reference: round seven's `season7-001` on Cabbage, twice): use Eak on a rat with the
  side quest at 1 or 2, which writes 3 (`EakTheMouse.java:231`), then use him on a rat again.
- **What the player sees:** after the side quest starts, Death's farm dialogue stops at "Hello, welcome to my farm"
  (`Death.java:379-382`): his side-quest lines and the menu after them (`:411`, his business, the pumpkin pie) never
  come; Eak used on a rat or on Ester does nothing. The side quest cannot be finished.
- **Fix:** write the stage with `set(key, n)`, which keeps an `Integer` (`Cache.java:41-43`), at the five writes.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the five writes call `set`, so the
  stage is an `Integer` (`content-port.md` §5.6; `EakTheMouseLiveTest`). Each corpus file that writes the stage
  diverges at its first write, by design, on the players' cache digest (an `Integer` where the reference keeps a
  `Long`), on every conf: the explorer's `::testreset` sets the stage and puts the player beside Death, spawning him
  where custom quests are off, and Death's branch with the event off writes it (`Death.java:396`, `:406`). They are
  round seven's `season7-001` on Cabbage (tick 2459); round six's `season-002` and `season-004` on Cabbage (3011,
  6513); round five's `deeptalk-022` on Cabbage (23) and `deeptalk-028` on Preservation (2847); and `cachestage-004`
  in the first explorer corpus, on Coleslaw (881) and Uranium (578), and in round three's, on Cabbage (894) and
  Preservation (682). A player meets Death only where custom quests load him, Coleslaw and Cabbage
  (`WorldPopulator.java:266-267`).
- **Found in:** `docs/coverage.md`, round seven.

### U162. A ring with no appearance wielded in the inventory fails the character's load

- **Who:** a player who wields, in the inventory, a ring of wear slot 13 with no appearance (the ring of recoil to the
  dwarven ring, items 1314 to 1320) on a world without the equipment tab (Uranium, Preservation), where the rings are
  custom items past `restrict_item_id` that only staff can make.
- **Upstream:** the inventory's load wields each wielded item again (`Inventory.java:45-60`). Such a ring takes
  `updateWornItems` to `exitMorph` (`Player.java:3037-3040`, `:4061`), which walks `getCarriedItems().getInventory()`
  (`:4078`) while that inventory is still being made and not yet set (`PlayerService.java:226-228`): a
  NullPointerException. The load logs it and returns no player (`PlayerService.java:72-78`), at every login of the
  character.
- **Reproduction:** from source, not run live.
- **Fix:** set the inventory before its wielded items are worn, or leave `exitMorph` out of the load.
- **fastrsc:** loads the ring as wielded and leaves what is shown (design §2, "Implementation bugs of upstream's,
  fixed"): `Logins.wear`, `MorphRingLoginLiveTest`. **Found in:** `docs/unbuilt.md`, E4.

### U163. An authentic registration with no name or no password makes an account

- **Who:** a hand-made authentic registration packet (no client's own screen sends one), on a world with
  `want_packet_register` on.
- **Upstream:** `validateRegister` (`CharacterCreateRequest.java:222-297`) tests no length of name or password; the
  custom client's branch does (`:154-170`). The name is the packet's hash decoded (`LoginPacketHandler.java:589-590`,
  `:623-624`, `:673-674`), so a hash of 0 is the empty name, and the password is its bytes trimmed (`:591`, `:652-654`,
  `:706-708`), so blanks are the empty password. Either makes an account: one with no name, or one anyone logs in to.
- **Reproduction:** from source, not run live.
- **Fix:** refuse an empty name or password with `UNSUCCESSFUL`.
- **fastrsc:** refuses it (design §2, "Implementation bugs of upstream's, fixed"): `Logins.registerAuthentic`,
  `AuthenticRegistrationTest`. **Found in:** `docs/unbuilt.md`, P1.

### U164. A stack that passes 2^31-1 with a full inventory loses what would fill it; a noted stack's rest is un-noted

- **Who:** any player whose stack is within an add of 2,147,483,647: coins in practice, from a shop sale, a trade, a
  withdrawal, alchemy or a plugin's give.
- **Upstream:** `Inventory.add` opens a second stack for what the first cannot hold (`Inventory.java:194-224`). With all
  30 slots taken it drops the rest at the player's tile and returns (`:201-211`) before the first stack is set to its
  limit (`:214`), so the part that would have filled the stack is gone. The rest is built with `new Item(id, amount)`
  (`:199`), which is never noted, so the rest of a noted stack is the item itself: one slot, or one ground item, holding
  many of an item that does not stack.
- **Reproduction:** from source, not run live.
- **Fix:** set the first stack to its limit before the full test, and build the rest with the stack's noted flag.
- **fastrsc:** fills the stack and keeps the rest noted (design §2, "Implementation bugs of upstream's, fixed"):
  `Items.inventoryAddOverflow`, `StackLimitTest`. **Found in:** `docs/unbuilt.md`, B8.

### U165. A ban or a mute tests the target's rank only while the target is online

- **Who:** a moderator (`::ban`, `::mute`, `::gmute`) or a super moderator (`::ipban`, `::ipmute` by name), of a staff
  member of their own rank or above who is logged out.
- **Upstream:** each command refuses "a staff member of equal or greater rank" inside `if (targetPlayer != null)`
  (`Moderator.java:1240-1245`, `PlayerModerator.java:405-412`, `SuperModerator.java:555-558`, `:657-660`). A target
  who is offline is looked up by name and the action goes on untested (`PlayerModerator.java:413-427`,
  `SuperModerator.java:511-524`, `:614-627`; `GameDatabase.java:464-482`), so a moderator bans or mutes an
  administrator by waiting for a logout. The related-IP forms do test the stored group
  (`PlayerModerator.java:563`, `SuperModerator.java:396`).
- **Reproduction:** from source, not run live.
- **Fix:** when the target is offline, read its `group_id` and make the same test.
- **fastrsc:** tests the stored group of a target not online on the staff member's world (design §2, "Implementation
  bugs of upstream's, fixed"): `StaffRank.protects`, `StaffAcrossWorldsLiveTest`. A deployment's other worlds make
  "offline here" common, and a ban from one of them logs the target out. **Found in:** `docs/unbuilt.md`, S10.

### U166. A queued sleep word that accepts any answer throws on a world with special sleep words only

- **Who:** a player for whom a moderator queued a special sleep word marked `!ACCEPTANY!` (`::queuesleepwordspecial`,
  `Moderator.java:1130-1135`), on a world whose data root holds `conf/server/data/specialsleepwords/` and no
  `conf/server/data/sleepwords/`.
- **Upstream:** an answer to a word whose file name marks it unknown is logged with the name of
  `CaptchaGenerator.prerenderedSleepwords.get(player.getPrerenderedSleepwordIndex())` (`SleepHandler.java:59`),
  the ordinary word at the player's last drawn index, whatever was queued. With no ordinary words that list is empty
  (`CaptchaGenerator.java:90-140`) and the read throws out of the handler: the player stays asleep, the queue keeps the
  word, and every later answer throws again. With ordinary words loaded the log names the wrong file and nothing else.
- **Reproduction:** from source, not run live.
- **Fix:** log `curSleepword.filename`.
- **fastrsc:** where no ordinary words are loaded, logs the queued file's name and accepts the answer (design §2,
  "Implementation bugs of upstream's, fixed"): `Sleep.sleepWord`,
  `PrerenderedSleepwordsLiveTest#anAcceptAnyWordWakesThePlayerOnAWorldOfSpecialWordsOnly`. With ordinary words loaded
  the log's file name stays upstream's. **Found in:** `docs/unbuilt.md`, S7.

### U169. A sale the database refuses returns its items as new ones: notes un-noted, unstackables in one slot

- **Who:** a seller on a world with the auction house, when the database refuses or cannot be reached for the listing's
  insert.
- **Upstream:** the task takes the items first (`NewMarketItemTask.java:109-111`). When `newAuction` throws it adds
  back `new Item(id, amount)` (`:118-127`): for a stackable, an add of one for each of the amount, so a stack of a
  billion is a billion adds; for anything else one unnoted item of the whole amount. Notes come back as the item itself,
  one slot holding many of an item that does not stack, and so do unstackables taken from several slots.
- **Reproduction:** from source, not run live.
- **Fix:** keep the items taken and add each back as it was.
- **fastrsc:** each item goes back as it was taken, noted or not, to its slot while the inventory has room, else the
  bank, else a claim at the auctioneer (design §2, "Implementation bugs of upstream's, fixed"; `D-auction-operations`):
  `Market.newAuction`, `SharedAuctionTest`. **Found in:** `docs/auction-house.md` §7.

### U173. A deposit into a full bank that holds none of the item takes it from the pack and banks nothing

- **Who:** a player whose bank is full and holds none of the item: at a banker's coin bank, which a client below 72
  gets on every world (`Bankers.java:85-89`, `ClientLimitations.java:168-170`) and every client with `coin_bank`; at
  Mortimer's or Randolph's exchange of certificates into the bank, with `want_certer_bank_exchange` (Cabbage).
- **Upstream:** the coin deposit takes the coins from the pack, then adds them to the bank without looking at the
  answer (`Bankers.java:379-381`); the certers' exchange takes every certificate of the item, then adds the items the
  same way and says they are in the bank (`CustomCerter.java:228-232`). A bank add of an item it holds no stack of is
  refused on a full bank (`Bank.java:76-78`), so the coins or the items are gone.
- **Reproduction:** from source, not run live.
- **Fix:** test the bank before taking anything, as the bank interface does (`Bank.java:569-571`) and the authentic
  certers' exchange does (`Certer.java:231-245`).
- **fastrsc:** refuses it (design §2, "Implementation bugs of upstream's, fixed"): the coins or certificates stay in
  the pack, with the bank interface's line for coins and the authentic certers' for certificates;
  `CoinBankLiveTest`, `CustomCerterCabbageLiveTest`. **Found in:** milestone 2's review (slice 06).

### U182. A plugin advances a quest, opens a way or teaches for a payment it could not take

- **Who:** any player, at 138 plugin sites.
- **Upstream:** the same shapes as U179's, where what the payment buys is no item: a quest stage or flag, experience, a
  passage, a release, a spell, a repair. A payment gone by then (after a wait, or never checked) is not taken, and the
  rest runs: Scot Ruth's way to the Chaos altar is opened for good without the 200,000 coins gone in his line
  (`ScotRuth.java:30-34`), a teleport stone or a noted disk of returning teleports and is kept (`TeleportStone.java:99`,
  `DiskOfReturning.java:20`), the trawler's net is mended without the rope, and the net's catch then grows
  (`InspectNet.java:38`). Some flags give an item later: a stage of Gertrude's Cat, Prince Ali Rescue or Ernest the
  Chicken set for a payment gone unlocks a reward, a key or a gauge, with no further payment. The noted disk is
  repeatable: the server takes an inventory option on a note (no noted check in `ItemActionHandler.java:21-93`), its
  removal of an un-noted disk takes nothing, and the note stays to be spun again. No stock client offers that option:
  each leaves a note's options out of its menu (D-noted-inventory-option), so a crafted packet sends it at will, and a
  stock client's only when the slot it clicked has shifted onto a note by a removal it had not yet been shown.
- **Reproduction:** seen on fastrsc's live world, the plugins translated line for line: on `main`,
  `ScotRuthCabbageLiveTest` opens the tunnel with the coins gone, `DiskOfReturningLiveTest` teleports a noted disk out
  of the black hole and keeps it, `InspectNetLiveTest` mends the net with the rope gone, `GoblinDiplomacyLiveTest` gives
  stage 3 with the orange armour gone, and `JoesBeersLiveTest` makes Joe drunk on one beer of three.
- **Fix:** refuse an inventory option on a note in `ItemActionHandler`, as `ItemUseOnItem.java:42-45` refuses a use of
  one: `if (tempitem.getNoted()) { player.message("Nothing interesting happens"); return; }` before the plugin
  dispatch at `:93`. Then, as U179's: read the removal before the service, or check the payment again after the plugin's last wait, and
  before the service where the service comes first (`TeleportStone.java:28-99`, `Klarense.java:104-108`); check a payment of
  several items whole before taking any, and give back the parts taken where waits part the removals
  (`PrinceAliRescue.java:303-321`, the reel's thread in `Crafting.java:1483-1496`).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"), each site's own edit
  (`content-port.md` §5.6), the 138 removals at 114 places: a payment gone gives nothing, and the plugin ends there; a
  payment of several items is taken whole or not at all, the items taken first coming back where waits part the
  removals. With the payment held, every path is upstream's. A sweep of every site's trigger found none that another
  plugin takes and uses the payment up on the ordinary path, as Bones does Zadimus's corpse (U179), so none keeps
  upstream's line. The crafted inventory option on a note is refused at the packet with "Nothing interesting
  happens", before any plugin runs (D-noted-inventory-option, `NotedItemOptionLiveTest`). **Found in:** the second
  hygiene pass.

### U188. The guards in Tourist Trap search anyone, take at most one key or the cell door key always or none, and the guards attacked never search

- **Who:** any player in Tourist Trap jailed or sent to the desert by the guards, holding the cell door key or the main
  gate key or neither.
- **Upstream:** every search says "The Guards search you!" whatever the player holds and waits three ticks. The
  mercenaries' and Captain Siad's then draw once, 0 to 3, and take the cell door key on 0 and the main gate key on 1
  (`TouristTrap.java:510-520`, `:2010-2020`), so never both; the guards who find a player without slave robes take the
  cell door key whenever it is held, the cave's after a three-tick wait (`:1074-1079`, `:2263-2269`); the guards who
  spot a lock picked, who overhear Ana and whom the cart driver calls take none (`:1236-1238`, `:2469-2471`,
  `Tourist_Trap_Mechanism.java:902-904`). The guards attacked (`:3010-3013`, `:3024-3055`, `:3067-3082`) and those who
  catch a slave escaping to the desert (`:2682-2685`) never search, and an attacked guard's attack waits out its
  "Guards! Guards!", three ticks. Each scene goes on a line every three ticks.
- **Reproduction:** from source: be searched holding both keys, or none; attack a guard holding a key.
- **Authentic:** 90 searches in 8 recordings, every one of a player holding a key. Each key's line comes 2 ticks after
  "The Guards search you!", in the tick of the next line (R-ded04e82 at 5:22:55.18, server packets 77638 to 77646).
  The cell door key was held at 60 and taken at 9, the main gate key held at 81 and taken at 20. With both held (51):
  neither 33, the main gate key alone 10, the cell door key alone 6, both 2 (R-ded04e82 at 3:00:18.98, server packets
  42789 to 42799; at 5:48:13.80, 83506 to 83514), which independent draws of 1 in 6 and 1 in 4 fit (31.9, 10.6, 6.4
  and 2.1 expected); a single draw never takes both, and 1 in 4 for the cell door key puts 9 or fewer of 60 at 0.045.
  No scene searches a player holding no key: 25 guards attacked by a player holding none (R-4444a0a5 at 0:09:35.18,
  server packet 2515), the mercenaries' way to the cell twice (R-73c712cd at 3:06:13.50, server packet 41014) and the
  guards with Ana three times (R-73c712cd at 6:57:35.34) go on with no search, the next line where the search would be;
  27 guards attacked by a player holding a key (R-4444a0a5 at 0:06:18.74, server packet 1671) and 4 slaves caught
  escaping to the desert (R-58245752 at 0:17:47.48, server packet 4309) are searched. The attacked guard attacks a tick
  after its "Guards! Guards!" in 43 of 53 attacks, the search two ticks after that in 26 of 27. From the search's next
  line, the scenes of a kind are paced alike: "More guards rush to catch you.", the beating 3 ticks on, the cell's line
  8, the cell 11 (the mercenaries' 18 times, R-4444a0a5 at 0:36:38.18, server packet 8975; the lock picked twice,
  R-dc2957e7 at 0:05:08.34, server packet 1258; the driver's 3 times; the escape gates' guard attacked 4 times,
  R-9c8c4007 at 0:58:17.84, server packet 13371); with Ana and in the cave, 2, 6 and 9 (the overheard 5 times,
  R-58245752 at 0:08:47.48, server packet 2324; the cave's guards attacked 6 times, R-58245752 at 0:22:04.14, server
  packet 5408; the mines' no slave once, R-ded04e82 at 3:47:07.82, server packets 54240 to 54278, a Mining Slave talked
  to, both keys held and neither taken); Captain Siad's, 2 and his guards' line at 6 with the cell (24, R-148528bf at
  0:05:40.54, server packet 1426). Ana's own no slave (`:2263`) is in no recording, and neither is the bribe refused
  (`:411`, `:424`, `:432`): no recording has "Well, you've killed our Captain.", its demand or its refusals, where the
  bet's collection is in 5.
- **Fix:** one search routine: only with a key held, the line, two ticks, one draw per key.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rules that the recordings lead and their
  decisions of 2026-11-22 ("Independent draws", "Follow the recordings"), relayed by the lead: every search, the guards
  attacked' and the slave escaping's added, is made only of a player holding a key, and takes each key held on a draw of
  its own, the cell door key on 1 in 6 and the main gate key on 1 in 4, each with its line, the cell door key's first;
  an attacked guard attacks a tick after its "Guards! Guards!"; the recorded scenes run at Jagex's pacing from the search
  (`CartDriverGuardsLiveTest`, `GuardSearchLiveTest`, `GuardAttackLiveTest`, `GuardScenesLiveTest`,
  `MinesAndCaptainLiveTest`). The bribe refused stays upstream's; Ana's no slave runs at its kind's pacing. Where the attacked guards send
  the player is U192. **Found in:** U187's check of the recordings.

### U190. The way to the desert is paced three ticks a line, and the mercenaries' never says the cart leaves

- **Who:** any player sent to the desert by Tourist Trap's mercenaries.
- **Upstream:** the mercenaries' way to the desert waits three ticks between its lines and teleports the player three
  ticks after "Sometime later you wake up in the desert." with no further line (`TouristTrap.java:530-551`); the
  attacked guards' copy says "The guards move off in the cart leaving you stranded in the desert." and waits three
  ticks more before the teleport (`:3038-3055`). Both take a bowl of water only, before the teleport, the line said by
  the guard left at the camp (`:543-548`, `:3046-3051`); the water skins the desert needs are kept (the TODO at
  `:542`).
- **Reproduction:** from source: be thrown out for want of five coins, or attack a mercenary at the gates.
- **Authentic:** 49 scenes of the desert in 7 recordings, each alike, in ticks after "Nearby guards quickly grab you
  and rough you up a bit.": the guard's line at 2, the cart at 5, waking at 7, the desert at 9, with the cart's line in
  its tick: from the guards attacked 42 (R-4444a0a5 at 0:07:46.24, server packet 2048), from a slave caught escaping 4
  (R-58245752 at 0:17:47.48, server packet 4309), from a player who could not pay 3 (R-73c712cd at 0:57:53.36, server
  packet 12817). The water, 4 scenes in 3 recordings, alike: in the teleport's tick every water skin with water in it
  is taken (five full skins at R-aa9380df 0:02:35.26; one with a mouthful left at R-148528bf 0:17:44.48), one empty
  skin given back (server packets 663 and 4225), and a Draft Mercenary Guard added at the player's tile says "You
  won't be needing that water any more!" (R-aa9380df server packet 666); "The guards throw your water away..." 5
  ticks on, the cart's line 2 after that, the guard leaving the view with it (R-4444a0a5 at 0:06:29.48, server
  packets 1734 to 1753). No recording holds a bowl of water there. Captain Siad's guards' way (`:3138-3145`), 20 scenes
  in 5 recordings, says "dumped" 2 ticks after the cart and teleports 2 after that, upstream's 3 and 6, with the cart's
  line in the teleport's tick (17 with no water, R-73c712cd at 1:23:50.26, server packet 18409) or after the water,
  taken as above in all 3 scenes holding some (R-148528bf at 0:01:27.34, server packets 419 to 440; R-ded04e82 at
  0:48:24.00, six full skins, and at 0:50:28.04).
- **Fix:** two ticks between the lines, the cart's line on both ways in the teleport's tick, and the water skins taken
  after the teleport.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead: Jagex's
  pacing, the cart's line on both ways, and the water as Jagex's took it, the bowl of water taken with the skins since
  no recording can say otherwise (`GuardAttackLiveTest`, `GuardScenesLiveTest`, `GuardDestinationsLiveTest`,
  `MinesAndCaptainLiveTest`), and the captain's guards' way so from its cart. Before it, on the user's call ("make kbd
  authentic and tourist trap too"), the guards' punishments for insulting the mercenary captain come in turn by the
  player's count of them, kept in its cache across logins, where upstream draws them (`:3092`, `:3122-3137`): three
  warnings, then the way to the desert, the first with "Guard: Ok, that does it!", "this person", the grab as a message
  and 4 damage with the cart 2 ticks on, the second with the grab said by the guard and 5 damage with the cart after its
  wait, the rest with "this man", the beating, 5 or 6 damage 2 ticks on and the cart 2 after that; the guard's first
  line 2 ticks after the sword's. In each of the four recordings with more than one punishment they came so
  (R-73c712cd at 1:20:37.66 to 1:31:10.84, R-9c8c4007, R-aa9380df, R-ded04e82), and R-148528bf's one, its session's
  first, was a beating, which a count reset at login cannot give. **Found in:** U187's check of the recordings.

### U191. Captain Siad never attacks a player who comes for his plans

- **Who:** any player in Tourist Trap who tells the captain "I'm here to take your plans, hand them over now or I'll
  kill you!".
- **Upstream:** the captain says "Don't be silly!", "I'm going to teach you a lesson!" and "Guards! Guards!", and his
  guards' punishment follows with no attack (`TouristTrap.java:2108-2112`, `:2009-2028`).
- **Reproduction:** from source: say it.
- **Authentic:** R-73c712cd at 3:01:55.30 (server packet 39915), R-9c8c4007 at 0:53:57.10 (12327) and R-ded04e82 at
  1:52:39.28 (26278): "You are under attack!" a tick after "The Guards search you!", the guards' help a tick after
  that, in all 3 punishments by the plans; none of the 17 by his other lines attacks (R-148528bf at 0:05:40.54, server
  packet 1426). The way decides it, not a draw.
- **Fix:** the captain's attack a tick after the search, on that way only.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`GuardScenesLiveTest`). **Found in:** U187's check of the recordings.

### U192. An attacked guard takes the player by which guard it is, not where it stands, and the cave's cell is a tile off

- **Who:** any player in Tourist Trap who attacks a guard.
- **Upstream:** a mercenary or the mercenaries' captain attacked sends the player to the desert, the escape gates' guard
  to the cell at 89,801, wherever they stand (`TouristTrap.java:3031-3056`); the lift's and jail door's guards in the
  cave send it to 74,3626 (`:3082`).
- **Reproduction:** from source: attack a mercenary in the cave.
- **Authentic:** 52 attacks in 7 recordings, each where its place puts it. Above ground at x 91 or less, the cell at
  89,801: the escape gates' guard 4 times (R-9c8c4007 at 0:58:17.84, server packet 13371), a mercenary once (R-ded04e82
  at 3:00:17.08, server packet 42777, x 86); at x 93 or more, the desert: a mercenary 27 times, the captain 13, the
  escape gates' guard twice (R-ded04e82 at 5:48:11.88, server packet 83498, x 94). In the cave, the cave's guards'
  scene: from its east end the escape gates' guard twice to 89,801 (R-73c712cd at 4:35:48.26, server packet 61377);
  from the rest, to 75,3625, a mercenary twice (R-58245752 at 0:22:04.14, server packet 5408), the lift's guard
  (R-ded04e82 at 6:21:28.86, 92010) and the jail door's (R-9c8c4007 at 1:50:09.20, 25611). The guards who find no
  slave at the mines (`:1085-1089`) send a player at stage 9 to 75,3625 too, once (R-ded04e82 at 3:47:14.82, server
  packet 54278), where upstream's is 74,3626.
- **Fix:** decide by the player's place.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`GuardDestinationsLiveTest`): in the cave, the cave's guards' scene to 89,801 from its east end (`Point.java:464-466`)
  and to 75,3625 from the rest; above ground, the cell at x 91 or less and the desert east of it. The line at x 91 is
  upstream's own for a slave caught escaping (`:2679`); the recordings put it between 90 and 93. Which cell the cave
  gives fits the east end's bounds and the guard alike, the escape gates' guard standing only there. The mines' scene
  from stage 9 goes to 75,3625; below it, in no recording, to upstream's 89,801. **Found in:**
  U187's check of the recordings.

### U215. `say` and `npcsay` wait 4 ticks for a line of 65 characters or more, where Jagex's waited 4 for a line enciphered in 39 bytes or more

- **Who:** any player in a dialogue, on NPC lines and its own: a line of 65 characters or more that enciphers in
  fewer than 305 bits waits a tick too long, a line under 65 characters of 305 bits or more a tick too short.
- **Upstream:** `calcDelay` is 4 for a line of 65 characters or more and 3 below (`Functions.java:1148-1150`); `say`,
  `npcsay` and their RuneScript copies wait it after each line (`Functions.java:267`, `:316`, `:676`;
  `RuneScript.java:252`, `:1322`).
- **Reproduction:** from source: Morgan's "Our little village has been dreadfully ravaged by an evil vampire" (65
  characters, 297 bits, `VampireSlayer.java:69`) waits 4 before his next line.
- **Authentic:** over the 2018 timelines, 39,006 gaps from an NPC's or the player's line of 40 characters or more, seen
  at least twice, to the next line or menu, of 3 or 4 ticks with no client packet between. Waiting 4 when the line's
  235 chat-cipher encoding (the code lengths of `StringEncryption.java:43-52`) is 305 bits or more fits 38,737
  (99.3%); upstream's 65 characters fits 37,331 (95.7%), always 3 fits 37,412. NPC lines fit 26,947 of 27,163 (upstream
  25,586), the player's 11,790 of 11,843 (11,745). Where the two rules disagree, 1,426 gaps, the encoding fits 1,416.
  The step is sharp: by each line's majority, every line of 280 to 304 bits waits 3, and every line of 305 to 330 bits
  but two waits 4. Delrith's "and thrusting Silverlight into Delrith, while he was newly summoned" (67 characters, 303
  bits) waits 3 in 9 of 9 (R-2b433617 at 0:05:32.00, server packet 1118); Lady Keli's "EVERYONE knows of Lady Keli and
  her prowess with the sword" (58, 305) waits 4 in 6 of 6 (R-fd0253fd at 0:11:47.26, server packet 2411); Morgan's line
  above waits 3 in 9 of 9 (R-399ce04f at 0:00:10.12, server packet 108). Of the 269 gaps the rule misses, 174 are one
  gap of a line whose other gaps fit, a tick late: about half are made up by a short gap after it (a packet held up on
  its way), the rest are a tick lost to lag. The other 95 are lines of four members' NPCs whose scripts wait 4 after
  every line, long or short, and after the player's lines to them: Docky (62 of 62 of his short lines; R-145b9aff at
  0:29:17.20), Brother Kojo (71 of 72; R-01a7a142 at 0:00:48.96), Viyeldi (50 of 51; R-c52f17e6 at 1:40:02.52) and
  Brother Cedric (64 of 83). Those waits are their scripts', not the rule's, and are left upstream's.
- **Fix:** `calcDelay` by the line's enciphered length: 4 at 305 bits (39 bytes) or more.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead. The length is
  the 235 encoding's, computed on the server (`ChatCipher.bitLength`) whichever client the world serves, so a world's
  pacing never depends on who is connected (`CalcDelayTest`, `LineWaitLiveTest`). **Found in:** the rscsundae
  comparison (N1).

### U216. The free quests' messages wait a uniform 3 ticks, or none, where Jagex's waited 0, 3, 4, 5, 7, 8 or 15 by site, and some items move a tick off their lines

- **Who:** any player at 37 scenes of 12 free quests.
- **Upstream:** a quest message is followed by `delay(3)` at most sites and by none at the rest, and an item handed
  over or given falls before or after that wait as the plugin's order has it: Traiborn's bones are taken one a tick,
  each before its line (`DemonSlayer.java:367-370`); the cook's hand-in waits 3 (`CooksAssistant.java:86-87`); the
  piranhas 3 and 3, the fish food taken last (`ErnestTheChicken.java:81-87`); Sir Prysin 3, 3 and 3, the keys taken
  before the sword is given (`DemonSlayer.java:706-715`); Rovin's, Oziach's and the other hand-overs' items come 3
  ticks after their lines (`DemonSlayer.java:273-274`, `DragonSlayer.java:233-234`); Sir Amik's reward comes in one
  tick (`BlackKnightsFortress.java:60-71`); Romeo and Juliet take their items and answer at once
  (`RomeoAndJuliet.java:116-118`, `:288-290`); the Shield of Arrav book waits 3 after every line
  (`ShieldOfArrav.java:483-510`).
- **Reproduction:** from source: give Traiborn three bones.
- **Authentic:** every recorded scene at the sites, from the 2018 timelines, each site's signature unanimous or all but
  one. Traiborn's bones, the line, 4 ticks, the bone: 125 of 125 in 11 hand-ins (R-06abbc6b at 0:24:52.96, server
  packet 5536; R-9df96783 at 0:15:28.06, 3622). The cook 5, 6 of 6 (R-2fa9cdaa at 0:12:14.32, 2792). The piranhas 7
  and 8, the food taken with its line, 4 of 4 whole scenes (R-12ecfe31 at 0:00:42.28, 249), the plain fish food alike
  2 of 2 (R-4205ff35 at 0:14:48.80, 3277). Sir Prysin 5 and 5, Silverlight given in the tick the keys are taken, 5 of 5
  (R-06abbc6b at 0:29:55.82, 6724; R-88a948e8 at 0:07:53.24, 1650). Oddenstein's machine 5 a line, the parts taken
  with its start, 4 of 4 (R-4205ff35 at 0:34:02.50, 7610). Mizgog 5, 3, 3, 5, the beads taken with the amulet, 2 of 2
  (R-4bad9103 at 0:05:40.14, 1384). The gypsy 15, 7 of 7 (R-06abbc6b at 0:04:29.86, 1029). The wrong incantation 3, 3,
  3 (R-4518f4be at 0:00:22.48, 122). Sir Amik's completion 3 after his line and the coins 3 after that, 5 of 5
  (R-2a095755 at 0:14:02.60, 3387). The cabbage 3, 5, 5, 3, 4 of 5, the fifth 3, 5, 5, 5 (R-2a095755 at 0:10:29.88,
  2560). Romeo and Juliet 5, 4 of 4 each (R-9d775234 at 0:29:00.32, 5921; R-27244ae9 at 0:00:13.26, 135). Katrine 3
  after she spits, 6 of 6 (R-501a91a0 at 0:05:06.12, 1175), and after she groans, 2 of 2 (R-28f33a17 at 1:09:47.18,
  14440). Dr Harlow 3, 5 of 5 (R-399ce04f at 0:04:32.42, 1066). The Arrav book 3, 3, 4, 4, 4, 4, 4, 3, 4, 3, 4, 3, 4,
  4 of 5 (R-28f33a17 at 0:48:50.86, 10062). The item with its line and no wait between: Rovin's key 9 of 9 (R-06abbc6b
  at 0:13:56.60, 3061), Traiborn's key 5 of 5 and his spinach roll's lines 3 of 3, Oziach's key and menu 4 of 4
  (R-373c62c6 at 0:09:30.86, 2235), the compost's key 6 of 6, Veronica's line 4 of 4, Thurgo's materials and sword 9
  of 9 and his pie 4 of 4 (R-5eacb8b6 at 2:36:15.10, 33769), Frank's key 3 of 3, the crate's rum 3 of 3 and the
  banana's menu 6 of 6 (R-0bd454ec at 0:00:07.62, 115), Hector's key taken with the last line 3 of 3 (R-538ab7d1 at
  0:00:04.38, 104), the chancellor's coins 3 of 3, Joe's beers 2 of 2 (R-bc27fbb6 at 0:40:54.34, 9036), Keli's key
  print 4 of 4, Leela's key 2 of 2, the prince's escape 2 of 2 (R-bc27fbb6 at 0:41:59.24, 9272), the Arrav book 8 of 8
  and the shield halves 22 of 22 (R-25812ae2 at 0:24:26.20, 5390).
- **Fix:** each site's recorded wait, the item with its recorded line; where nothing recorded follows, upstream's own
  wait after the scene's last statement.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`QuestMessageWaitsLiveTest`). An item moved past a wait is checked when it is taken: a bone, Hector's key or Romeo's
  message gone by then ends the scene with nothing given, as U179 and U182 do. Unrecorded sites keep upstream's waits,
  among them the one-beer branch of Joe's, which shares the three-beer branch's line. No item is lost to a race:
  Oddenstein's chicken is the scene's from its pick, so a second inventor's machine finds none and keeps its parts,
  and a chicken removed in the waits all the same gives the parts back (`OddensteinPartsLiveTest`); a bone, Hector's
  key and Romeo's message are credited (the count, the stage) in the tick they are taken. **Found in:** the rscsundae
  comparison (C4).
### U220. A Monk of Zamorak's curse waits a tick too long and takes a share of each maximum, where Jagex's took 1 + 6% of each current level

- **Who:** any player who attacks, casts at or shoots at a Monk of Zamorak, or takes the wine near one.
- **Upstream:** the line "A curse be upon you", a 4-tick wait, "You feel slightly weakened", Hits damaged by
  ceil((max Hits + 20) × 5%), then attack, defence and strength each lowered by ceil((its maximum + 20) × 5%)
  (`Zamorak.java:73-93`): 6 from each at a maximum of 99, whatever is left.
- **Reproduction:** from source: attack a monk.
- **Authentic:** 75 curses of the recording's player by the monks 139 and 140 in 13 recordings. The message 3 ticks
  after the line in 72 (R-399467a0 at 0:00:15.52, server packets 76 to 81). From full dumps of all 13, each of 225 stat
  drops is 1 + ⌊6% of the current level⌋, sent attack, strength, defence (R-2115afc0 at 0:00:06.18, server packets 45
  to 53: 99 to 93; at 0:00:32.56, 81 to 76; R-0695eb1d at 0:43:14.20, at a maximum of 61, 61 to 57), and the Hits splat
  in the message's tick is 1 + ⌊6% of the current Hits⌋ in 75 of 75 (R-2115afc0 at 0:00:41.36: Hits 73 to 68 as the
  levels go 76 to 71). Upstream's amounts fit 43 of the drops and 15 of the splats.
- **Fix:** `delay(3)`; `substat` of attack, strength and defence by 1 + 6% of the current level; then Hits likewise.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`ZamorakCurseLiveTest`). The aggressive monk's curse, the engine's (`MonkZamorak.java`), is
  left upstream's: no recording shows it. **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U221. Bentnoze clicked leads the goblin generals' argument, where Jagex's Wartface always did

- **Who:** any player who talks to General Bentnoze.
- **Upstream:** the general clicked says the leading lines at every stage, so Bentnoze clicked says "Red armour best"
  and Wartface answers "No no green every time" (`GoblinDiplomacy.java:61-80`), and Bentnoze asks for the armour and
  takes it at the later stages (`:111-164`, `:205-211`).
- **Reproduction:** from source: talk to Bentnoze.
- **Authentic:** 20 recorded talks to Bentnoze that open a scene, the first general's line Wartface's in all 20: "green
  armour best" 13 (R-2a2a13f0 at 0:14:02.76, client packet 183), "Now you've solved our argument..." 4 (R-7f4d0048 at
  0:05:59.76, client packet 200), "That is rather nice" 2 and "Have you got some Light Blue goblin armour yet?" 1
  (R-d7fde405 at 0:34:29.26, client packet 821). No recording has "Red armour best" or "No no green every time".
- **Fix:** Wartface's lines to Wartface and Bentnoze's to Bentnoze, whichever is clicked.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`GoblinDiplomacyLiveTest`). The menus and the player's lines stay with the general clicked, and
  the Combat Odyssey's custom lines stay upstream's. **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U223. With three beers the player tells Joe "it might be tough", where Jagex's said "must"

- **Who:** any player in Prince Ali Rescue who gives Joe three or more beers.
- **Upstream:** "Of course, it might be tough being here without a drink" (`PrinceAliRescue.java:300`); with one or
  two beers the same line says "must" (`:287`).
- **Reproduction:** from source.
- **Authentic:** both recorded three-beer scenes say "must": R-bc27fbb6 at 0:40:52.40, server packet 9029; R-ff7b5ec7
  at 2:01:27.04, server packet 29532.
- **Fix:** "must".
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`JoesBeersLiveTest`). **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U224. An emerald found while mining is "a emerald"

- **Who:** any player who mines an emerald from an ordinary rock.
- **Upstream:** "You just found a" + the gem's name without "uncut" + "!" (`Mining.java:244`).
- **Reproduction:** from source.
- **Authentic:** 8 emeralds from ordinary rocks in 5 recordings, each "You just found an emerald!" (R-4d686358 at
  0:06:32.68, server packet 2228; R-5bdd4f50 at 0:09:55.40, server packet 3167; R-b8e996e0 at 0:26:09.58, server
  packet 8004); the gem rocks say the same, which `GemMining.java` already has.
- **Fix:** "an" before a vowel.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`MiningTextsTest`). **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U225. Prospecting names the ore by its item, not in Jagex's words: "gold", "Silver", "Rocks"

- **Who:** any player who prospects gold, mithril, adamantite, runite or silver, or Tourist Trap's jail rocks.
- **Upstream:** "This rock contains " + the ore item's name (`Mining.java:180`).
- **Reproduction:** from source.
- **Authentic:** "gold!" 8 (R-24dbf06c at 0:10:47.52, server packet 2859; the Family Crest's rocks 3 of them),
  "mithril ore!" 9 (R-162e2bee at 1:09:55.38, server packet 15399), "adamantite ore!" 6, "runite ore!" 4, "silver" 9
  (R-341296c2 at 0:00:05.04, server packet 108), "unknown ores..." 3 (R-73c712cd at 6:15:26.94, server packet 83971;
  `docs/upstream-inauthentic.md` T137); copper, tin, iron, coal, clay and blurite as upstream's.
- **Fix:** Jagex's words per ore.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`MiningTextsTest`). The tutorial's rock (`:162`) is left upstream's. **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U226. The anvil's line names the metal, where Jagex's never did

- **Who:** any player who smiths at an anvil.
- **Upstream:** "You hammer the metal and make a " + the item's whole name lowercased, or the amount and the name for a
  stackable (`Smithing.java:325-331`): "a bronze kite shield", "a medium bronze helmet", "10 bronze arrow heads".
- **Reproduction:** from source.
- **Authentic:** 1,142 lines in 28 recordings, bronze to runite, none naming the metal: "a kite shield" 252, "a plate
  mail body" 164, "a chain mail body" 118 and the rest of the single items, 570 in 23 recordings, "an axe" once
  (R-6b682257 at 0:41:30.84, server packet 12273); "10 arrow heads" 495 (R-136ad9c4 at 1:07:58.18, server packet
  42756); "7 dart tips." 74 (R-ab1cc575 at 2:22:37.28, server packet 47125); "some throwing knives." 3 (T148).
- **Fix:** the name without its metal, "a" or "an" by its first letter; the dart tips' full stop and the throwing
  knives' "some throwing knives.".
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`AnvilTextTest`). **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U200. Prayer drains at a rounded rate and starts its fraction again at every level, off Jagex's 300 + 10 × bonus per point

- **Who:** any player using prayers.
- **Upstream:** each tick drains `ceil(rate * 120 / (300 * (1 + (bonus - 1) / 32)))` 120ths of a point
  (`PrayerDrainEvent.java:41`), and every level set starts the 120ths again at the new level (`Skills.java:118-121`,
  `:351-353`), the drain's own drop among them (`PrayerDrainEvent.java:53`), and the altar's full-points line and the
  staff's `::setxp` and `::setstat` (`Prayer.java:23`; `Admins.java:3276-3278`, `:3292-3294`, `:3436-3438`,
  `:3452-3454`). So no fraction outlives a point: a point every `ceil(120 / that)` ticks, 5 at rate 60 and bonus 1, 8 at
  rate 60 and bonus 20, 2 at rate 190.
- **Reproduction:** from source: put on Steel Skin and count the ticks between points.
- **Authentic:** Jagex's is an integer count: each tick the active prayers' rates are added, the tick the prayer is put
  on among them, and each time it passes 300 + 10 times the bonus a point goes and the rest is kept: 5.17 ticks a point
  at rate 60 and bonus 1 (upstream 3% faster), 8.33 at bonus 20 (4% faster), 34 at rate 10 and bonus 4 (upstream 30,
  12% faster), 1.63 at rate 190 (upstream 2, 23% slower). Of 1,753 runs of a constant set and bonus with three or more
  drops (32,578 drops, 399 recordings), the count fits 1,748, and in 30 of the 34 rate and bonus pairs with 100 or more
  intervals no other threshold fits as many (R-9c252aed, R-59a4cf77, R-9024b50e, R-848a10c0). Bounding the count at each
  boundary from the drops on both sides, it is kept across prayers put off and on (1,506 of 1,517; a fresh 0 fits 193;
  R-a4f173a7, R-cb253519), prayers added or removed (717 of 717), bonus changes (34 of 36) and level sets while praying,
  potions, altars and a death's restore (418 of 424; R-daf60646); it is 0 at the first prayer of a session (808 of 808,
  where chance gives 6%) and after running out (112 of 112, where a kept count fits 3; R-cb253519, R-b1a71d24). Prayers
  stay on through a death, as upstream's do (`Player.java:2310-2311`), and drain on.
- **Fix:** keep the count in drain-rate units against `300 + 10 * getPrayerPoints()`, set it to 0 at login and on
  running out, and leave it alone at level sets.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`PrayerDrainTest`, `PrayerDrainLiveTest`). The rates are upstream's `PrayerDef.xml` values, which the fit uses.
  **Found in:** the rscsundae comparison's check of the recordings, which had the threshold; its upstream column used
  `120 / d` and missed the reset at each drop.

### U201. A hit after a stretch at full hits is healed on the next tick: the hits cycle stands still while hits are full

- **Who:** any player hit at full hits.
- **Upstream:** the hits cycle's time moves only when a point is restored (`StatRestorationEvent.java:68`, `:113-115`),
  and a player's is never restarted (`tryResyncHit` is called only at an NPC's respawn, `Npc.java:853`). So after more
  than 100 ticks at full hits, the first hit is given a point back on the next tick, and the cycle runs from there.
- **Reproduction:** from source: stand at full hits for a minute, take a hit, and watch the next tick.
- **Authentic:** Jagex's hits cycle comes round every 101 ticks from the login whether or not hits are restoring.
  Damage sends no SEND_STAT, so hits are followed through the damage updates. Of 10,494 first regenerations after hits
  left full, in 1,263 recordings, 10,476 came within 101 ticks of the hit, spread across them (913 to 1,291 in each ten
  ticks), the next tick no more often than another (R-9e05b534, R-6218d9f9, R-73c712cd). A regeneration after a stretch
  at full is a multiple of 101 ticks after the one before it 6,637 times in 6,642, in 487 recordings (R-acc093e9,
  R-c5b440c6, R-ec90001d), across deaths too, and the first of a session 101 ticks after the login or a multiple of it in
  4,089 of 4,094. The other stats' cycle is upstream's: restarted when a stat leaves its level with none restoring (the
  first step 100 or 101 ticks later in 720 of 726; R-a4f173a7, R-6caaa432), running on otherwise.
- **Fix:** move `lastHitRestoration` each time the delay passes, restored or not.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`StatRestoreTest`). **Found in:** the rscsundae comparison, whose "exactly 101 ticks after the hit" took the first
  regeneration's SEND_STAT, its old level the full one, for the hit; the recordings show the cycle above instead.

### U202. The movement timer runs on wall time, fights included: the warning 31 ticks early and the time-out 37

- **Who:** any player standing still.
- **Upstream:** warns at `idle_timer` of time since the last move, 300,000 ms on the authentic confs, and times the
  player out at a minute more (`GameStateUpdater.java:121`, `:129-133`; `preservation.conf:19`): 469 and 563 ticks at
  640 ms a tick, ticks in a fight counted.
- **Reproduction:** from source: log in and stand still.
- **Authentic:** Jagex counts ticks out of combat since the last move: the warning at 500, the time-out 100 after it.
  Of 2,002 warnings in 593 recordings, 634 came 499 to 501 ticks after the last position change with no fight between
  (R-7b9e9ab7, R-512b97cb, R-48368fb1), none at 469. Of the 1,938 that came 400 to 1,290 ticks after it, 1,724 came
  exactly 500 ticks after it less the ticks in combat: 1,064 of the 1,076 late ones of R-793d2464, which kills an NPC
  every 115 ticks, and 660 in other recordings. 245 sessions ended exactly 100 ticks after the warning (R-13e7320b,
  R-025b3dbf, R-b74fc050); of 5 with a fight between, 3 ended 100 ticks out of combat after it (R-2449f11b,
  R-91604c81). The rest of the late warnings came later still, mostly after an NPC's dialogue before a bank or shop
  (10 to 17 ticks; R-13e7320b, R-09765b93, R-62c3a0e0), trades, sleep and duels: some state of those pauses the count
  too, which the recordings do not pin to a tick.
- **Fix:** count ticks out of combat from the last move; warn at 100 a minute of the limit, time out 100 later.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`MovementTimerTest`, `MovementTimerLiveTest`), with upstream's line and its other conditions, on a world at Jagex's
  tick and limit (640 ms, 5 minutes: the authentic confs). Every other world keeps upstream's timer whole, fights
  counted: the recordings are Jagex's authentic worlds, so Cabbage's and Coleslaw's 10 minutes stay upstream's 600 s
  (the lead's decision). The dialogues, trades, sleep and duels are left counting. **Found in:** the rscsundae comparison, which had the 500 and 100; the fights are this
  check's.

### U203. A spell whose maximum is a whole number hits it as often as any other value, where Jagex's hit it half as often

- **Who:** any player casting a strike, bolt, blast or wave whose maximum is a whole number, or Crumble Undead.
- **Upstream:** damage is U[0, floor(max)] (`CombatFormula.java:58-62`, from `SpellHandler.java:1622`, `:1803`); its
  comment guesses that powers ending in 5 were meant to hit their maximum more often, and leaves it uniform.
- **Reproduction:** from source: cast Fire Bolt at a cow and count.
- **Authentic:** Jagex's damage is a real U[0, max + 1/2) floored: for a whole-number maximum the top value comes up half
  as often as each lower one, for one ending in .5 the draw is uniform. Clean casts at an NPC (its hits before known and
  above the maximum + 1, the damage all of the change), values 1 to max, a 0 also coming from something else whose share
  varies by NPC. The strikes, bolts and waves with a whole-number maximum, 546 hits: the maximum 43 times, where
  U[0, max] gives 87.6 and the half weight 47.9; fire strike 9 of 75 (R-c315724e, R-57433d0f), fire bolt 25 of 300 in 18
  recordings (R-ff7b5ec7, R-6caaa432, R-603b8069), water wave 8 of 154 (R-e66017c9). Crumble Undead 12 of 169, against
  21.1 and 11.3 (R-e66017c9). Wind bolt's 4.5 uniform, 38 of 151 at 4 (R-e93ae319).
- **Fix:** `nextInt(2 * max + 1) / 2` for a whole-number maximum.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`MagicDamageTest`), one draw on the same stream; the chaos gauntlets' bolts at their maximum too (U204). Kept as
  upstream's: fire blast, uniform in the recordings (19 of 145 at 8 in 7 recordings; R-e66017c9, R-df1982d7,
  R-79a85579), as a power of 85 would give, beside a half-weighted water wave by the same caster in R-e66017c9; Iban
  Blast and the god spells, not pinned. **Found in:** the rscsundae comparison.

### U193. An idle NPC starts a walk only when its own five-tick timer comes due, on a coin, and never in mid-walk

- **Who:** any player near a roaming NPC.
- **Upstream:** `handleRoam` rolls a 50% coin each time five ticks have passed since its last roll with the path done,
  and every roll re-arms the timer (`NpcBehavior.java:158-167`). So an NPC whose walk is shorter than five ticks starts
  its next walk a multiple of five ticks after the last, and a walk always runs to its end before the next roll (`:158`).
- **Reproduction:** from source: watch a cow; its walks start 5, 10 or 15 ticks apart.
- **Authentic:** 8.08 M idle gaps of NPCs in view in 10,034 recordings, those cut short (the NPC left view, the player
  came within 1 tile or went past 13, a fight) counted as censored (`scratch/u193/evidence/py/u193_fit.py`).
  Start-to-start intervals mod 5 are 19.9%, 18.4%, 20.2%, 20.9% and 20.6%. The chance of a walk on idle tick g, still
  idle, is 0.124 at 1, 0.113 at 2 and 0.097 at 20; the excess at g = 1 is a pause beside another NPC. Without those
  gaps it is 0.110 at 2, 0.106 at 10 and 0.083 at 39, and fastrsc's world at 1 in 8 gives 0.108, 0.103 and 0.081. At
  one tile the hazard at g = 11 to 40 is 0.980 of that at 2 to 10, against 0.927 across tiles (fastrsc 0.987 and
  0.915), so the fall is the mix of places, whose targets fail at different rates; one-spawn NPCs are flat (Hassan
  0.121 and 0.122 over g = 2 to 10 and 11 to 40). Types run from 0.101 to 0.113 at the quartiles and at most 0.123
  (cow 0.118, guard 0.114), in the order of fastrsc's own hazard for the type (Spearman 0.46) and of no NPC definition
  field (R-62c3a0e0 cows; R-00fc0b6c, R-998fcc15 warriors). In mid-walk too: in idle runs with no other NPC within 1
  tile, a step in a walk's diagonal part breaks the one planner walk at 0.104 (0.102 to 0.106) of 1.64 M steps, flat
  with the walk's age (0.101 at its second step, 0.104 at its eleventh; R-793d2464, R-998fcc15, R-1a7e17c7), where a
  roll only at a finished path gives 0.009 in fastrsc's world; the walk after a course change is as long as one from
  rest and stays within 8 tiles of where it turned (`scratch/midwalk`).
- **Fix:** a 1-in-8 chance on each tick the roam is due, the roll not re-arming the timer, an idle walk under way
  included, which the new walk replaces.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcWanderTest`). One `nextInt(8 × tickFactor)` on its own stream, `npc-roam-start`, each tick the combat timer is
  five ticks past, the path is done or a walk that holds (an idle walk's, a retreat's) under way and a chase's last step
  five ticks past; the target, area and step choice are upstream's. Its NPC phase gives 19.8%, 18.8%, 20.2%, 20.7% and
  20.5% mod 5. Against Jagex type by type, its hazards imply a chance of 0.1276 (0.1250 to 0.1306), and no tile of 2,393
  but the undead ones' is above 1 in 8, so 1 in 8 is kept; in mid-walk it gives 0.098 where Jagex's 0.104 implies
  0.134 (0.130 to 0.137), the idle gaps' own excess before the mid-walk roll (0.134), so it is the one roll. **Found in:** the rscsundae comparison (engine.md §3.3).

### U194. Every NPC regains hits every 100 ticks; Jagex's demons and dragons regain them every 20, unicorns, imps, wolves, hounds and guards every 50, chickens every 150

- **Who:** any player fighting a demon, a dragon, the King Black Dragon, a quest's demon, a unicorn, an imp, a wolf, a
  hellhound, a guard dog, the bouncer, a rowdy guard, a mercenary captain or a chicken.
- **Upstream:** an NPC regains one hits point a 100-tick cycle, synced at its (re)spawn, whatever its type
  (`StatRestorationEvent.java:60`, `:79-83`).
- **Reproduction:** from source: hit a lesser demon and wait 60 ticks; it has regained at most one point.
- **Authentic:** an NPC's hits seen twice at least 30 ticks apart, no kill between, fitted by likelihood with the
  cycle's phase unknown and pairs that reached full hits censored. Lesser demon, 20 pairs in 5 recordings: 20 ticks
  (19.75 to 20.5) (R-6218d9f9, R-7ad9ac7a, R-9287385e, R-a9b00343). Black demon, 20 in 3: 20 (19.5 to 20.75)
  (R-9c252aed, R-a9e325e6, R-cc144355). Guard dog, 44 in 10: 49.25 (46.75 to 51.75) (R-149c91b4, R-1e1a35c5,
  R-1e49e235, R-6d8f292d). Rowdy guard, 26 in 7: 49.5 (47.75 to 51.75) (R-148528bf, R-58245752, R-61cfe699,
  R-73c712cd). The other 24 types with 8 pairs or more fit 100 (pooled 100.5, 98.5 to 103). Every pair of consecutive
  hits bars of a sighting, fitted jointly under one phase per sighting (831,692 bars), gives those four again and 100 for
  the man and the cow, and for the types Jagex's 2001 config (build 110) gives a cycle of their own: 20 for the second
  lesser demon (114 pairs in 3 recordings; R-b1a71d24, R-c1306d32, R-373c62c6), the greater demon (1,040 in 16;
  R-6abb2ddd, R-4a071040, R-e984056f), the dragon (68 in 3; R-c1306d32), the red dragon (187 in 8; R-39752388), the blue
  dragon (3,049 in 35; R-ad030b88, R-e66017c9) and the baby blue dragon (486 in 17; R-1f6736f9, R-b3b1bb35); 50 for the
  unicorn (297 in 43, 49 to 52; R-9709b59f, R-56b9d34d), the imp (324 in 61, 46 to 50; R-e9f6b4d5, R-783bbd1e), the grey
  wolf (664 in 23, 49 to 51; R-56b9d34d, R-ca44b588) and the white wolf (321 in 15, 49 to 55; R-64f3612a); 147 to 150 for
  the chicken, with the cycle synced at a respawn seen in view (1,377 pairs in 6 recordings; R-0e6f5c8e, R-87420bcc,
  R-63a4f99a), 100 rejected by 207 log-units. Beyond the 2001 config: 20 for the black dragon (1,292 pairs in 11;
  R-73db5aca), the King Black Dragon (3,813 in 15, 2018-07-01 to 2018-08-06; R-f319d446, R-dada3892; one squad session
  of 2018-08-05, three accounts, reads long, its bars hiding a second hit a tick), Chronozon, the Grand Tree's black demon,
  Othainian, Doomion, Holthion, Kolodion's demon and Nezikchened (198 to 671 in 6 to 15 each); 50 for the black unicorn
  (R-4072fca1), the hellhound, the bouncer, the mercenary captain and the Karamja wolf (176 to 1,251 in 6 to 24). The pair
  method saw none of these but the black unicorn: a fight's bars come 2 to 4 ticks apart, so few pairs are 30 apart.
- **Fix:** a cycle per NPC type.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcRegenerationTest`): 20 ticks for the demons, the dragons, the King Black Dragon and the quests' demons, 50 for the
  unicorns, the imp, the wolves, the hellhound, the dog, the bouncer, the rowdy guard and the mercenary captain, 150 for
  the chicken (2001's values where it has one, each inside the recordings' interval), 100 for the rest. A type moves off
  100 only when 3 or more recordings each favour its value over 100. The mercenary, the tree spirit and the pack leader
  (50, from 2 recordings each) fall short and keep 100, and so do the types whose 2001 value the recordings do not
  pin: the zombies and the chaos dwarf (2001's 90), the ghosts, the monk, the white wolf sentry and the shapeshifters.
  The other three stats keep 100: no packet shows an NPC's. **Found in:** the rscsundae comparison (engine.md §2.2); the
  2001 types, Jagex's 2001 server config.

### U242. A killed NPC comes back after its NpcDefs.json seconds, where Jagex's came back after its type's ticks, cut by the world's population

- **Who:** any player killing NPCs on a world at Jagex's 640 ms tick.
- **Upstream:** a killed NPC comes back after its NpcDefs.json seconds times `npc_respawn_multiplier`, a `DelayedEvent` of
  that many ms (`Npc.java:819`, `:836-860`), rounded up to whole ticks (`DelayedEvent.java:15-17`), whatever the world's
  population. From the update that removes it to the one that shows it again: a man 96 ticks, a guard 94, a hobgoblin 132,
  a goblin (153, 154) 116, a chaos druid 138, a deadly red spider 172, a barbarian 111.
- **Reproduction:** seen on fastrsc, byte-identical with the reference: kill a man and count the ticks until it is back
  (`NpcRespawnLiveTest`, before the fix: 96; a hobgoblin 132).
- **Authentic:** every NPC seen to die in view and come back on the tile it first appeared on in the 10,034 recordings
  (`scratch/lead-npc-respawn/work`, `NpcSpawn.java`), 121,313 intervals of 155 types in 715 recordings. Each type's stand
  in one narrow peak just under a round base: hobgoblin 13,783 at 133 to 137 ticks in 46 recordings (R-8cf840b9, R-8bb90ba1),
  pirate 12,000 at 96 to 99 in 104, guard 6,591 at 97 to 99 in 31, man 5,564 at 97 and 98 in 20 (R-1a7e17c7 at 0:09:49.34,
  server packet 2142), chaos druid 4,570 at 97 to 99 in 40 (R-da14d7ee), deadly red spider 57 at 114 to 119 in 11
  (R-864903ff). The bases are the 2001 config's respawn values over 5 (build 110), as rscsundae counts its timers, for 33
  types: man, guard, barbarian 100, dark wizard, giant, deadly red spider 120, goblins, hobgoblin, skeletons 140, cow 180.
  The 10 recordings labelled with their world's online count give 52 of 54 intervals within a tick of base × (1000 −
  players) / 1000 rounded down, the rocks' form (U235); upstream's ticks give 23. The chicken's 2001 value (140) is
  rejected: 3,502 at 94 to 96 in 10 recordings, a base of 100 (R-0e984bfe). No respawn waits on a condition the packets do
  not show: the recorder stood on Gunthor's spawn tile at 10,870 of his 12,392 returns, all at 96 to 99 ticks.
- **Fix:** keep each type's time in ticks, Jagex's, cut by the world's players: base × (1000 − players) / 1000.
- **fastrsc:** fixes it as the archives show (design §2), on a world at Jagex's tick for 58 types, each at the NpcDefs.json
  seconds upstream gives it: 2001's base for the 33 the recordings fit, the recorded base for 25 with no 2001 value or one
  they reject (the chicken, the thug's 130, the Khazard troop's 400, the chaos druid, the fire giant, the King Black Dragon
  and the rest); base × (N − players) / N rounded down, the players those in the world at the kill, N the world's
  `respawn_population` (the rocks' and the ground items' too), 1,000, then `npc_respawn_multiplier` of that
  (`NpcRespawnLiveTest`, `JagexRespawnsTest`). A type seen in fewer than 3 recordings or off any one base (Gunthor,
  the bandit, the fortress's black knights), every other type and every world off Jagex's tick (Cabbage's and
  Coleslaw's 430 ms) keep upstream's. **Found in:** the 2001 config's NPC respawn values, tested against the
  recordings.

### U217. Leela, giving the key, ends the talk where Jagex's went on to the escape kit's

- **Who:** any player in Prince Ali Rescue who holds the whole escape kit (a rope, a pink skirt, paste and a blonde
  wig) when Leela hands over the key her father sent.
- **Upstream:** the key's branch ends the talk with `return` (`PrinceAliRescue.java:750-756`), so the kit's talk
  ("Good, you have all the basic equipment" and its menu, `:757-777`) needs another.
- **Reproduction:** from source: talk to Leela at stage 2 with `key_sent` set and the kit held.
- **Authentic:** both recorded hand-overs of the key, R-bc27fbb6 at 0:36:03.46 (server packet 8010) and R-ff7b5ec7 at
  1:58:13.60 (28849): the key's line, the key and "Good, you have all the basic equipment" in one tick, "What are your
  plans to stop the guard interfering?" 3 ticks on, the menu 3 after that. Neither player lacked the kit, so that case
  is not recorded.
- **Fix:** go on from the key to the kit's branch when the kit is held.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`LeelaKitLiveTest`); without the kit the talk ends at the key, as upstream's. **Found in:** the U216 check of the
  recordings.


### U210. A swing at coal, mithril, adamantite, runite, gold, silver, copper, tin, clay or Tourist Trap's jail rocks gives ore at one linear chance for every ore, not Jagex's per ore

- **Who:** any player mining, on a world without `batch_progression`.
- **Upstream:** every ore on one roll, U[1, 128] against clamp(level + 40 - ⌊1.5 × requirement⌋, 1, 127)
  (`Mining.java:383-385`, `Formulae.java:332-343`): coal at level 61 succeeds 56 times in 128, clay at 50 89 times. The
  pickaxe sets the swings a click takes (`Mining.java:130-154`) and the chance only under `batch_progression`
  (`:351-378`).
- **Reproduction:** from source: mine coal at level 61 with any pickaxe.
- **Authentic:** 17,460 swings in 204 recordings, the current level and the pickaxe read from full dumps. Coal succeeds
  2,771 times in 10,620 (R-ab1cc575 425 of 1,602 at levels 63 and 64), where upstream expects 4,700; mithril 503 of
  4,037 (upstream 633), gold 280 of 1,340 (445), copper and tin 174 of 318 at levels 1 to 15 mostly (137), clay 43 of 47
  (31), Tourist Trap's jail rocks 382 of 382 (R-73c712cd, R-9c8c4007, R-ded04e82; 274). Each fits interp(low, high) of
  the level (`Formulae.java:369-373`), and where Jagex gave the pair for its later game, Jagex's: Mod Ash's percentages
  at levels 1 and 99, each the pair over 255, coal (16, 100), mithril (4, 50) and adamantite (2, 25) ("Adamantite: 0.8%
  - 9.8% Mithril: 1.6% - 19.6% Coal: 6.3% - 39.2%", 21 June 2021), gold (7, 75) (6 June 2020), clay (128, 400) ("Clay:
  50% - 157%", 11 September 2021) and runite (1, 18) ("7.1% per roll at level 99, and 0.4% at level 1", 27 March 2020),
  all inside the recordings' 95% regions (clay LR 1.5 against its bare best fit, mithril 2.4, coal 3.4; the adamantite
  and runite at 99 only, 4 of 25 and 9 of 174, where upstream expects 6.6 and 16.3). Lost City's reconstructed 2004
  table (`LostCityRS/Content`, `scripts/skill_mining/configs/mine.dbrow`) copies them, but for mithril's 5. Copper and
  tin, for which Jagex gave none, fit (96, 350), the RSC wiki's fit to players' counts (LR 0.1 and 2.5), as they do the
  OSRS wiki's measured (100, 350). The pickaxe changes the swings per click and not the chance, as Mod Ash says of the
  later game ("your pickaxe affects how often that happens", 28 October 2019): bronze, steel and rune give 87, 75 and
  218 ores where 83, 74 and 209 are expected on copper, tin, clay and iron. Iron (175 of 287, upstream 167) fits
  upstream's roll and rejects Jagex's later (96, 350) (LR 2,548), certain from level 61; silver (8 of 21) and blurite are too few
  to say, and Jagex gave no pair for either; silver takes the OSRS wiki's (25, 200), which Lost City and rscsundae use.
- **Fix:** those ores on their curves: one U[1, 256] against interp(low, high) of the level.
- **fastrsc:** fixes it as the archives show (design §2), without `batch_progression`; iron and blurite, and
  the custom batch with its pickaxe bonus, keep upstream's roll (`MiningOreRollTest`, `MiningRatesLiveTest`). **Found
  in:** the rscsundae comparison (its content report, C2), re-derived from the recordings; the curves settled in the
  pass over Jagex's own ore constants.

### U232. A gem is drawn only on a swing that got the ore at the rock's level, 1 in 200, where Jagex's drew a gem table on every swing at any level

- **Who:** any player mining an ordinary rock, Tourist Trap's jail rocks and Family Crest's gold rock among them.
- **Upstream:** the gem is drawn only inside the success branch, after the ore's roll and the level test: U[1, 200]
  against 1, or 2 with the charged dragonstone amulet worn (`Mining.java:239-240`), so a swing below the rock's level never
  finds one; the gem is a diamond, ruby, emerald or sapphire on 10, 20, 30 and 41 of U[0, 100] (`:338-349`). No swing
  ever slips.
- **Reproduction:** from source: swing at a runite rock at level 54 with any pickaxe; no gem and no slip ever comes.
- **Authentic:** 17,553 swings in 204 recordings, each to its outcome, the rock, the level, the pack and the amulet worn
  read from full dumps (`scratch/gem-roll/evidence`, `scratch/gem-research/work`), 37 of them gems and 51 slips, "You
  slip and fail to hit the rock" alone, no sound, the click's batch over and the rock left with its ore. A sapphire at a runite rock at level 54 (R-0695eb1d
  at 1:16:53.10, server packet 16835), on one of the 129 swings below a rock's level, none of which got the ore. Without
  the amulet, mithril (an ore on 0.13 of swings) found 9 gems in 3,998 swings and coal (0.26) 16 in 10,562: a draw on
  every swing expects 0.275 of the 25 at mithril (P 0.23), a draw on a success 0.156 (P 0.010) (R-b20ddba9, R-95d0f78a).
  Over every swing a draw on each fits by log-likelihood 5.3 better than one on a success whose roll comes before the
  level test, and 25 better than upstream's. The gems and the slips are one table: it hit 71 times (29 gems, 42 slips)
  in 16,624 swings without the amulet and 17 (8, 9) in 929 with it (R-9c8c4007, R-ded04e82), and Jagex's table as its
  later games document it, 1 in 256 (4 with the amulet) and gems on 58 of 128, fits all four counts with nothing fitted
  (deviance 1.6); the amulet raises the slips as it does the gems (9 in 929 against 1 in 396 without, P 0.0007); 3 in 256
  fits less well (4.1), upstream's doubling worse (10.7). Swings 6 to 12 of a click hit the table 10 times, 11.3
  expected, 1 of them a gem. No sign of the pickaxe, the level or fatigue. The mix, 24 sapphires, 8 rubies, 5 emeralds
  and no diamond, rejects upstream's (chi-squared 12.4, p 0.006) and fits the table's 32, 16, 8 and 2 (6.2) as well as
  rscsundae's 8, 4, 3 and 1 of 16 (6.1). Jagex's own constants: the RuneScript guide of about 2001 writes chances out of
  256 (ifrandom, "0=impossible, and 256=certain"); the OSRS wiki's Template:MiningPreGemDropTable gives "a 1/256 chance
  to roll on every mining attempt" on a table of nothing, sapphire, emerald, ruby and diamond on 70, 32, 16, 8 and 2 of
  128 (Mod Ash, 11 February 2020 and 6 July 2020), the charged glory a second 3/256 roll; Lost City's reconstructed 2004
  script (`LostCityRS/Content`, `scripts/skill_mining/scripts/mining.rs2:113-127`, `:238-244`) draws random(256), then
  random(128) with the same cuts. Each gem and each slip ended its click's batch, gave no XP and left the rock.
- **Fix:** draw the gem table first on every swing that reaches the roll, whatever the level, and the ore's roll only
  when it misses; the table on one U[0, 127], its nothing a slip that ends the batch.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead: U[0, 255] on its
  own stream, `mining-gem`, the table on less than 1, or 4 with the amulet; a diamond, ruby, emerald or sapphire on 2, 8,
  16 and 32 of 128 and a slip on the other 70 (`MiningGemTest`, `MiningRatesLiveTest`). The table's numbers are Jagex's
  later games'; 37 gems cannot tell its mix from rscsundae's. **Found in:** U210's check of the recordings, an open lead
  until the pass over the gem rows; the slip and the table in the pass over Jagex's constants.

### U234. A click on scenery runs on the object of the click when the player gets there, whatever the tile holds by then

- **Who:** any player who clicks scenery that changes or goes before the player reaches it: a rock another player
  empties, an empty rock that comes back, a tree felled, a stall emptied, a gate or chest opened.
- **Upstream:** the object is looked up when the click is read (`GameObjectAction.java:55`) and kept in the walk-to
  action (`:61`), whose arrival test is that object's footprint alone (`WalkToObjectAction.java:16-18`); on arrival the
  kept object's definition, command and plugin run (`GameObjectAction.java:63-80`). A rock emptied during the walk is
  mined by its kept id (`Mining.java:128`, `:193`): its ore given and its respawn started again, so a crowd of stale
  clicks on an emptied rock mines it many times over and keeps bringing it back early. An empty rock that comes back
  during the walk is still the empty rock, and scenery gone from the tile is still acted on.
- **Reproduction:** from source, seen on the reference in the bot's runite cycle (`RuniteCyclerIT`): click a rock from
  a few tiles away and have another player empty it before you arrive; you get the ore.
- **Authentic:** the recorder's own clicks on rocks, followed to the first swing's outcome
  (`scratch/stale-click-research`, `RockClick3.java`): a click on an empty rock still empty when the player acts, 66 in
  14 recordings, the swing and 3 ticks later "There is currently no ore available in this rock" (R-73c712cd at
  6:32:05.40); one on an empty rock back by the tick the player acts, 22 in 4 recordings, mined as the rock (15 ores, 7
  scratches; R-73c712cd at 6:33:21.28, R-ef8087e2 at 0:53:04.16); one on a rock emptied before the player acts, no ore,
  2 of 2 (R-64250cb4 at 0:17:49.20, R-374a719a at 0:01:30.12). A rock back during the swing's 3 ticks still gives no ore
  (R-ef8087e2): the tile when the action starts decides. rscsundae looks the loc up at the tile at each arrival test and
  runs its op on what is there (`player.c:2242-2258`).
- **Fix:** look the object up at the clicked tile in the arrival test and on arrival, and run the command of what is
  there; none, and the action ends.
- **fastrsc:** fixes it as the archives show (design §2), for both commands of all scenery: the arrival is tested
  against the scenery on the tile at each test, and its definition, command and plugin run on arrival; a tile with no
  scenery ends the action and the walk at once, nothing sent (`StaleRockClickLiveTest`). A boundary's command keeps
  upstream's, and an item used on scenery already gives nothing once the object is gone (`ItemUseOnObject.java:58-61`).
  **Found in:** the bot's runite cycle, which farms the stale clicks, checked against the recordings.

### U235. A rock stays empty for ObjectMining.xml's seconds, a fraction of Jagex's ticks

- **Who:** any player mining on a world at Jagex's 640 ms tick.
- **Upstream:** an emptied rock comes back after its ObjectMining.xml time, in seconds, passed in ms to `changeloc`
  (`Mining.java:293`); the spawn is queued as an event of its own, the ms rounded up to whole ticks
  (`Functions.java:533-535`, `:591-596`; `DelayedEvent.java:15-17`). From the tick the emptying shows to the tick the rock
  shows again: copper and tin 8 ticks, iron 12, coal 41, gold and silver 111, mithril 173, adamantite 345, blurite 798,
  runite 1,408, clay 5.
- **Reproduction:** seen on fastrsc, byte-identical with the reference: empty a coal rock and count the ticks until it is
  back (`RockRespawnLiveTest`, before the fix: 41).
- **Authentic:** 3,841 rocks seen to empty and come back in view, in 142 recordings (`scratch/stale-click-research`,
  `RockScan.java`): copper and tin 9 ticks, iron 17 to 19, coal 90 to 99, gold and silver 193 to 197, mithril 383 to 397,
  adamantite 771 and 789, blurite 796 and 797, runite 2,301 to 2,369, clay 4 (R-19351951, R-d4761d96, R-374a719a). Each
  recording's are one factor below round bases, 10, 20, 100, 200, 400, 800, 2,400 and 5 ticks, the factor falling with
  the world's population (U235's population term). Tourist Trap's jail rocks spread over 13 to 19 ticks with no one value.
- **Fix:** keep each rock's time in ticks, Jagex's, cut by the world's players: base × (1000 − players) / 1000.
- **fastrsc:** fixes it as the archives show (design §2), on a world at Jagex's tick for a rock whose time is upstream's
  own: base × (N − players) / N rounded down, the players those in the world at the emptying, N the world's
  `respawn_population`, 1,000, as the recordings labelled with their world's population fit it (Lost City's 4,000
  rejected) (`RockRespawnLiveTest`, `MiningEmptyTicksTest`). A time a world's data changed, the jail rocks and the tutorial's
  tin, and every world off Jagex's tick (Cabbage's 430 ms) keep upstream's. **Found in:** the stale rock clicks' check
  (U234), whose respawn intervals the recordings hold.

### U236. A swing at an empty rock shows the pickaxe, where Jagex's showed none

- **Who:** any player who clicks an empty rock with a pickaxe.
- **Upstream:** the empty rock's path plays the sound, shows the pickaxe over the player (`Mining.java:195-196`), sends
  "You swing your pick at the rock..." and 3 ticks later "There is currently no ore available in this rock"
  (`:193-199`). Its test for Family Crest's gold rock before the quest compares the ore, 690, with the rock's id, 315,
  and never holds (`:193`), so that rock is mined at any stage.
- **Reproduction:** from source: click an empty rock with a pickaxe.
- **Authentic:** 99 swings at the empty rock answered "There is currently no ore available in this rock", in 26
  recordings (`scratch/stale-click-build`, `EmptyRockClick.java`): none showed the pickaxe, each had the sound, the line 3
  ticks after the swing (R-73c712cd at 7:05:23.46). Family Crest's gold rock gave the same lines with the pickaxe, 3 of
  3 (R-6b0026e4 at 0:35:16.80, R-3e6784a4 at 0:10:49.42).
- **Fix:** no `thinkbubble` on that path for a rock with no mining definition.
- **fastrsc:** fixes it as the archives show (design §2): no pickaxe at an empty rock, the sound, lines and wait kept
  (`StaleRockClickLiveTest`). The gold rock's test stays upstream's: the 3 swings there do not say at which quest stage.
  **Found in:** the check of the stale rock clicks (U234) against the recordings.

### U237. A scenery changed twice before its respawn comes back on the first change's time and is registered again on the second's

- **Who:** any player at a rock, tree, stall or other scenery another player changes in the same window: two miners
  whose swings were under way when the rock emptied both empty it (`Mining.java:248-293`).
- **Upstream:** `changeloc` with a delay queues the original's respawn as its own event (`Functions.java:533-535`,
  `:591-596`), a `SingleEvent` whose kind allows many (`World.java:189-198`, `DelayedEvent.java:12`). A second change
  before the first respawn queues a second: the scenery comes back on the first change's time, early for the second, and
  is registered and sent again on the second's while it is up.
- **Reproduction:** from source: have two miners empty one rock in the same swing window; it comes back on the first
  emptying's time and is sent again later.
- **Authentic:** 4,227 rocks seen to empty and come back in view in 142 recordings (`scratch/stale-click-research`,
  `RockScan.java`): none came back early, none was sent again while up (R-19351951, R-d4761d96). Lost City's engine keeps
  one lifecycle per loc, a later change setting it again (`LostCityRS/Engine-TS`, `src/engine/World.ts:1393-1399`).
- **Fix:** one pending respawn per scenery tile; a later one of the same scenery replaces it.
- **fastrsc:** fixes it as the archives show (design §2): a scenery's delayed respawn replaces one of the same scenery
  pending on its tile (`OnePendingRespawnTest`); a boundary's, and another scenery's for the tile, keep upstream's.
  **Found in:** the respawn intervals of U235's check.

### U238. Family Crest's gold rock gives perfect gold at any stage: its test before Boot never holds

- **Who:** any player who mines Family Crest's gold rock (315) before Boot has told of the gold.
- **Upstream:** the empty-rock path is meant to take the rock before stage 6, which Boot sets when he tells of the gold
  east of Ardougne (`Boot.java:27-33`): the swing, the pickaxe and "There is currently no ore available in this rock"
  (`Mining.java:193-199`). The test compares the rock's ore, perfect gold (690), with the rock's id, 315, and never holds
  (`Mining.java:193`), so the rock is mined at any stage. Written as meant, its `< 6` would also refuse a player who has
  done the quest (stage -1).
- **Reproduction:** from source: mine the rock at stage 1 with a pickaxe; perfect gold comes.
- **Authentic:** the recorded clicks on the rock, the stage read from each recording's Family Crest dialogue and quest
  list (`scratch/stale-click-build`, `crest/`): before Boot, the swing and "There is currently no ore available in this
  rock", the pickaxe shown, 3 of 3 (R-3e6784a4 at stage 5, R-6b0026e4 before Avan); after Boot, five players mined it in
  25 clicks (R-2b20f92e, R-9e05b534); with the quest done, mined (R-9e317f50).
- **Fix:** `rock.getID() == 315` with the stage from 0 to 5.
- **fastrsc:** fixes it as the archives show (design §2): no ore at stages 0 to 5, the lines and the pickaxe upstream's;
  mined from stage 6 and once the quest is done (`FamilyCrestGoldRockLiveTest`). **Found in:** the empty-rock pickaxe
  check (U236), whose three exceptions were this rock.

### U239. A taken ground-item spawn comes back after GroundItems.json's seconds, where Jagex's came back on its 2001 class

- **Who:** any player taking a world spawn on a world at Jagex's 640 ms tick.
- **Upstream:** a taken spawn comes back after its GroundItems.json time in seconds, a DelayedEvent's ms rounded up to
  whole ticks (`GroundItem.java:135-136`, `DelayedEvent.java:15-17`), whatever the population. The times are guesses:
  Jagex's 2001 data (maps27, which upstream ships as `GroundItems27.json`, and config46's objects.txt) gives each spawn
  a respawn class, and upstream's times miss it by more than 20% at 108 of its 394 spawns: a Wilderness iron bar and two
  crossbows at 15 to 40 s where the class is about 640 s, Draynor Manor's cabbages 126 s where it is 30 s.
- **Reproduction:** seen on fastrsc, byte-identical with the reference: take the egg at 119,603 and count 40 ticks.
- **Authentic:** 218 intervals at the 2001 spawns in recordings labelled with their world's online count
  (`scratch/archive-hunt/work`, `scratch/stale-click-build`, `itemround.py`): class × (1000 − players) / 5000 rounded
  down fits 177 exactly and 204 within a tick (R-db6ba13b, R-4af6a648, R-358a6a9e, R-0b30aab8); upstream's times 87.
- **Fix:** each 2001 spawn's class, in fifths of a tick, cut by the world's population.
- **fastrsc:** fixes it as the archives show (design §2), on worlds at Jagex's tick, with `respawn_population` and
  `item_respawn_percent` (`ItemRespawnLiveTest`); the spawns upstream added since keep upstream's seconds, which the cut
  fits worse (19 of 70 within a tick against 30), and the 2001 stack sizes are not taken: a mind-rune spawn of 129 in
  2001 was taken as 1 (R-162e2bee). **Found in:** Jagex's 2001 config, against the population fit of U235.
### U243. A shop steps every item at once on its own rate, where Jagex's stepped each item on its own period on a world-wide 10-tick cycle

- **Who:** any player who buys from or sells to a shop.
- **Upstream:** each shop has one event of its `respawnRate`, 1,000 to 600,000 ms rounded up to ticks
  (`ShopRestockEvent.java:11-14`, registered by `PluginHandler.java:107-114`), run in the tick's first phase, before the
  players. Each run moves every base item one towards its base amount and takes one of every item sold to the shop,
  which leaves at none and passes over the item after it (`Shop.java:72-100`). So Aubury's runes and Lowe's arrows come
  back one every 5 ticks, Gerrant's feathers every 19, Zambo's beer every 40, Bob's axes every 24 whatever the axe,
  Horvik's armour every 47, and a sold item leaves a general store one every 20 ticks.
- **Reproduction:** from source: buy 5 air runes from Aubury and watch the shop: one comes back every 5 ticks; sell 2 of
  anything to a general store: one goes 20 ticks later.
- **Authentic:** 919 recordings with a shop window open, every SEND_SHOP_OPEN Jagex sent while it was and the player's
  own buys and sales, ticks counted as SEND_PLAYER_COORDS (`scratch/lead-shop/work`): 905 restocks and 100 decays in
  286 sessions, every one a single unit, and 904 of the 905 and all 100 on one 10-tick grid per session, across shops
  (R-138ac1af, R-30215668, R-b8d3e261). The 343 intervals between two steps of one item are 10 ticks (246), 20 (84), 80
  (2) and 200 (10), and one of 5 that another player's sale explains: Aubury's and Betty's runes, Lowe's arrows and
  bolts, Gerrant's bait and feathers and the Entrana eye of newt 10 (R-35e24da7 at 0:05:55.34, server packet 1535;
  R-64e72027); every general store's items, Zambo's beer and rum 20; Bob's steel axe over his stock 80 (R-f38b66f8 at
  0:01:28.78, server packet 395); an item sold to the Ardougne store 200 (R-62c3a0e0 at 3:20:55.26, server packet 52545).
  Periods are per item, not per shop: sold items go on their own phases of 200 while the same shop's stock steps every
  20, and a sold item's first step comes 190 to 195 ticks after the sale that put it in the shop. A purchase does not
  start the wait again: 155 first waits after one purchase from full stock at 10-tick items run 0 to 9 ticks, 37 of them
  0 and none 10, so the cycle comes after the players' actions in its tick. Jagex's 2001 server config (build 110, its
  `shop.txt`) gives each shop item a raw count, rscsundae's raw / 5 ticks, and each general store 1000 for a sold item:
  on the 10-tick cycle, raw / 50 cycles and at least one, it matches 230 of the 2001 shops' 231 intervals and allows
  every one of their 149 first waits, where the count as it stands matches 20 and makes 74 waits impossible and
  upstream's rates match 154 and make 30 impossible. No population factor: t × (1000 - p) / 1000, which Jagex's other
  timers follow, would make every 10-tick period 9 at any population, and all 246 are 10.
- **Fix:** one world-wide shop cycle every 10 ticks after the players' phase; each base item steps on the cycles its
  own period divides; a sold item counts its own 20 cycles from the sale that put it in the shop.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead: the 82
  authentic shop definitions on `ShopCycles`' periods, per item the recordings' where measured, else the 2001 config's,
  else the shop's measured period or a general store's 20 ticks, else upstream's rate in whole cycles; the custom shops
  keep upstream's event (`ShopTest`, `ShopCyclesTest`, `ShopCycleLiveTest`). The long 2001 periods (Scavvo's rune 15 to
  32 minutes, Herquin's sapphire 53, the mithril and adamantite stock) are the config's: no recorded window stayed open
  long enough to see one. **Found in:** the 2001 config's comparison with upstream (its §4.5), checked against the
  recordings.

### U211. Lighting logs fails up to level 60, where Jagex's never failed from about 35

- **Who:** any player lighting logs, on a world without `custom_firemaking`.
- **Upstream:** `lightLogs` is the production roll with failing stopping at 60 (`Formulae.java:602-604`, `:349-360`, from
  `Firemaking.java:87`): 191 in 256 at level 40, 227 at 51.
- **Reproduction:** from source: light logs at level 51.
- **Authentic:** 619 lights in 31 recordings: levels 51 to 60 catch 471 of 471 (R-d23289bf, R-fecd5f29, R-85c2a7cc),
  where upstream expects 44 failures; levels 40 and 41 26 of 26; level 31 8 of 9 (R-84659789); levels 1 and 2 18 of
  64, upstream's quarter. Upstream's formula fits with failing stopping at level 35 (95% interval 31 to 42).
- **Fix:** `calcProductionSuccessfulLegacy(1, firemakingLvl, true, 35)`.
- **fastrsc:** fixes it as the archives show (design §2) (`FiremakingRateLiveTest`). **Found in:** the rscsundae
  comparison (its content report, C3), re-derived from the recordings.

### U204. The chaos gauntlets add 1 to a bolt's maximum, where Jagex's added 1.5

- **Who:** any player casting a bolt in the chaos gauntlets of Family Crest.
- **Upstream:** a bolt cast wearing the chaos gauntlets has 1 added to its maximum (`SpellHandler.java:1795-1800`):
  wind bolt 5.5, water bolt 6, earth bolt 6.5, fire bolt 7.
- **Reproduction:** from source: cast Wind Bolt in the chaos gauntlets; 6 never comes up.
- **Authentic:** clean casts at an NPC with the gauntlets worn (item 701, read from the inventory's worn flags), values 1
  to the top. Wind bolt 70 hits, 2 of them 6, and earth bolt 55, 2 of them 7, both in R-f0670712: values upstream's +1
  never gives, each at about half a lower value's rate, as a whole-number maximum has (U203). Water bolt's 6 (16 of 75)
  and fire bolt's 7 (21 of 141 in 6 recordings: R-f0670712, R-4693a8f9, R-50af74d5) at a lower value's rate, as a .5
  maximum gives. Over the 341 hits the log likelihood is -633.8 for 1.5, -696.1 for upstream's +1 and uniform draw and
  -704.7 for +1 under U203. The values that rule out +1 come from the one recording; the rest agree with 1.5 and do not
  tell it from upstream's draw.
- **Fix:** add 1.5.
- **fastrsc:** fixes it as the archives show (design §2), under the lead's rule that the recordings lead
  (`MagicDamageTest`): wind and earth bolt reach 6 and 7, half-weighted; water and fire bolt draw as upstream's do.
  **Found in:** U203's check of the recordings.

### U228. A dragon's breath at a fight's start draws its damage, drains no level, and shows a hit of 0 where Jagex's took a share and lowered levels

- **Who:** any player fighting a blue, black or baby blue dragon or the King Black Dragon, or Elvarg behind the anti-dragon
  breath shield.
- **Upstream:** a blue dragon draws its breath of U[0, 50] and a black one of U[0, 55] at a player without the shield;
  the King Black Dragon U[0, 13] at a player behind it, or 4% of the Hits when the player attacked it, then the ranged
  levels by a share of their maximum (`DragonFireBreath.java:66-103`, `Formulae.java:620-646`); a baby blue dragon at a
  shield shows a hit of 0, or 1 or more on a 20% draw (`:82-91`); no breath lowers a melee level. Elvarg's drain leaves
  20% of the prayer from 30 on and 2 below it (`ElvargPrayerDrain.java:25-40`); neither drain sends anything at 1 or less
  (`KingBlackDragonPrayerDrain.java:25-31`).
- **Reproduction:** from source: fight a blue dragon without the shield.
- **Authentic:** 1,350 recorded breaths in 54 recordings, each dragon told by its hit points. The King Black Dragon's
  fight starts behind the shield take 15% of the current Hits, 47 of 47, whoever attacked, with no ranged level lowered
  (R-a5caa20a at 0:00:38.58, server packet 261: Hits 70 to 60, prayer 20 to 1). A blue dragon without the shield takes
  15% and 2% of each melee level, 9 of 9 (R-840fc721 at 0:04:06.50, server packet 1636); a black one 20% and 5%, 13 of 13
  (R-b735a596 at 0:03:40.34, server packet 1164); a baby blue dragon behind the shield shows no hit, 94 of 94 (R-0494d0d8
  at 0:06:47.58, server packet 1901). Elvarg's drain behind the shield takes 80% at any level (R-c1306d32 at 1:23:05.92,
  server packet 20126: 19 to 4), and both drains send the prayer at 0 and 1 too. "You are fried" fits upstream's rule
  at every breath with a hit. The King Black Dragon opened on in melee without the shield, 2 of 2, takes 20% of the
  Hits and 2% of each melee level and halves ranged after the prayer, as at a shooter or caster (U229): R-025b3dbf at
  2:31:42.32, server packet 37185, Hits 79 to 64 and ranged 9 to 5 at a maximum of 77, where upstream's table leaves 8;
  R-a84319d1 at 0:02:28.74, server packet 772, ranged 32 to 16 (upstream's 23). The King Black Dragon opening on a
  player without the shield, 2 of 2, takes 35% of the Hits and 10% of each melee level, rounded down, and no ranged
  level: R-025b3dbf at 2:41:39.66, server packet 39888, Hits 67 to 44; R-dada3892 at 0:18:51.36, server packet 4929,
  Hits 28 to 19 and defence 95 to 86, where rounding to nearest would take 10 of each. Every breath in the 10,034 recordings
  is one of these 1,349 in 54: "The dragon breathes fire at you" is in no other, and the archives' packed copies hold no
  other recording.
- **Fix:** the shares the recordings show.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead (`DragonBreathRecordedLiveTest`); the King Black Dragon opened on without the shield sends defence,
  attack, strength, prayer, ranged, the ranged level after its drain. Left upstream's, too few to pin: Elvarg and red
  dragons without the shield (one scene of Elvarg's halves the melee levels and leaves prayer 2 of 29, R-b1a71d24 at
  5:18:51.18; one red dragon's takes 7 of 63 Hits and sends the melee levels unchanged, R-b011d040 at 0:01:51.38), the
  custom armour pieces. The King Black Dragon opening on a player without the shield, two breaths, is the user's call
  ("make kbd authentic"). A ranging player's breath at a fight's start is
  never reached, the range reset as the fight starts (`Mob.java:745-748`). **Found in:** the rscsundae comparison's follow-up on the dragon breaths (`scratch/rscsundae/content.md` C8).

### U229. The breath at a player casting at the King Black Dragon or Elvarg lowers ranged by a share of its maximum and nothing else, where Jagex's lowered more

- **Who:** any player casting or shooting at the King Black Dragon, or at Elvarg behind the anti-dragon breath shield.
- **Upstream:** the breath takes its share of the Hits and, at the King Black Dragon, the ranged levels by a share of
  their maximum picked by the current's ratio to it (`RangeUtils.java:156-183`, `SpellHandler.java:1431-1458`,
  `Formulae.java:620-646`); nothing else.
- **Reproduction:** from source: cast at the King Black Dragon with ranged below its maximum.
- **Authentic:** 1,006 casts behind the shield in 12 recordings lower ranged by 30% of the current, 1,006 of 1,006
  (upstream's 943; R-ab695e48 at 0:06:11.70, server packet 2045: 27 to 19 at a maximum of 38), and prayer to a
  twenty-fifth; without the shield 8 of 8 (two more, at players who opened on it in melee, are U228's) lower defence, attack and strength by 2% and halve ranged (R-1f6736f9 at
  2:22:07.68, server packet 33798); at Elvarg behind the shield 17 of 17 take 80% of the prayer (R-b1a71d24 at
  6:19:56.92, server packet 88402: 38 to 8).
- **Fix:** the shares the recordings show.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead (`DragonBreathRecordedLiveTest`). The King Black Dragon's prayer without the shield (once from 101 to
  2, R-a84319d1 at 0:02:28.74) and Elvarg without it stay upstream's. **Found in:** the rscsundae comparison's follow-up on the dragon breaths (`scratch/rscsundae/content.md` C8).

### U230. An NPC walks onto a non-aggressive NPC's tile and past a mob beside a diagonal, and a blocked step drops its walk, where Jagex's NPCs never stepped onto one and waited behind it or stepped around

- **Who:** any player near NPCs that meet: a crowd of guards, bankers, cows or men, a herd at a spawn.
- **Upstream:** `npc_blocking` decides for an NPC walker as for a player (`PathValidation.java:671-686`), so at 2, every
  authentic conf's value (`preservation.conf:206`, `uranium.conf:200`), only an aggressive NPC blocks one (`:679-680`),
  and a diagonal step passes a mob on one of the two tiles beside it (`:535-567`). The planner sees the mobs its steps do
  (`Path.java:87-89`, `:112-122`). Any failed step drops the walk (`WalkingQueue.java:93-96`); the roam rolls again only
  once the path is done (`NpcBehavior.java:158`), and a retreat ends only then (`:78`).
- **Reproduction:** from source: two cows side by side; the west one's walk east goes onto the east one's tile.
- **Authentic:** idle NPCs in view in 10,034 recordings (`scratch/npc-blocking/tools`, `out/numbers.txt`). An NPC steps
  onto a standing NPC's tile in 9,409 of 7.35 M steps beside one (0.13%), 8,460 of them a summoned Thrantax onto another
  (R-4fc2e808), the rest 0.013% (R-7a79521f, R-6caaa432), aggressive or not, where upstream's world gives 18.4% between
  non-aggressive NPCs. NPCs move one at a time in index order, each testing the tile as it stands then: into a tile a
  neighbour left that tick 31.5% behind a lower index, 0.04% behind a higher one (R-a4f173a7, R-64f3612a). After two
  steps one way with an NPC standing ahead: orthogonal, a pause in 79.8% of 362,214, never straight on or 45 degrees;
  diagonal, never straight on, along one axis in 78.1% of 70,460 (the one with the more of the walk left in 82%), a pause
  in 12.8% (R-a4f173a7, R-cb253519). The orthogonal turns, 7.4% and 7.1% a side, are the walk's own next diagonal stepped
  around the NPC ahead: the same walkers with the tile free step 45 plus 90 degrees at 7.5% a side, the step after a turn
  heads back along the walk in 44.8% of 52,509 (9.8% after a turn with the tile free), and a side an NPC stands on is
  never taken (0 of 36,326; R-793d2464, R-998fcc15). With an NPC or a player beside the next diagonal it is taken in 58
  of 393,511.
  Blocked straight ahead, the first tick the tile is free the NPC steps in at 51.4% of 158,928, flat from idle tick 2 to
  40, so a held walk ends only by a new one (R-a4f173a7, R-cb253519, R-23cf6c65); behind a player 45.5% (R-a749b67c).
  Whether the blocker stood there when the walk began changes little (75.5% against 81.0% around a diagonal). Retreats
  held behind an NPC step into the freed tile in 7 of 13 within their fifteen ticks (R-cb253519, R-73c712cd), where a
  dropped one would wait them out.
- **Fix:** for an NPC walker, every NPC blocks, and a mob beside a diagonal blocks it; an idle walk or a retreat plans
  through NPCs, waits at a step only a mob blocks or steps along the axis with the more of its walk left, or else the
  other where the walk has some left on it, and the roam rolls while it waits, its walk replacing the held one unless it
  would only wait too.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcBlockingTest`, `NpcBlockingRatesTest`). For NPCs of the world's spawns; a plugin's, a command's or a fixture's
  walk and block as upstream's, and a chase's, a tackle's, the crown's dodge's and a plugin's walks are dropped as
  upstream's. No new stream: `npc-roam-start` is drawn on the ticks an NPC waits. Its world now gives no step onto a
  standing NPC, 32.0% and 0 into a vacated tile, a pause in 90.4% and a turn in 4.2% a side at a blocked straight step
  (with U193's roll in mid-walk 5.4% a side, and its free walkers turn 45 plus 90 degrees at 5.5% a side against
  Jagex's 7.5%), and 46.4% into a freed tile, flat with the wait. **Found in:** U193's fit (its leads).

### U231. An UndeadOne or a Rowdy Guard hunts only at `aggro_range` 1 but on every turn, and a Rowdy Guard catches in one turn with its line at the hunt's start, where Jagex's hunted a player who came within 4 tiles or whose fight ended there, and the guard caught in two turns, its line on each

- **Who:** any player near UndeadOnes (the Shilo camp's pens and the caves) or Rowdy Guards (the desert mine): a player
  at the camp's safespot, a route past one.
- **Upstream:** every NPC's scan takes a player within `aggro_range`, 1 on every authentic conf, since the id switch's
  undead one 3 never applies (`Npc.java:127-128`, `NpcBehavior.java:51-63`; U35), and it does so on every turn its
  combat timer allows (`:105-131`), a player standing there included. A chase goes on at a wall until the target leaves
  the box and four or a fight starts (`:181-237`), each of its ticks holding the next walk off five ticks (`:211`,
  `:158`). A Rowdy Guard's line, "A nearby guard spots you and decides to give you some trouble.", comes with the hunt's
  `AggroEvent` (`:126-128`, `Rowdy.java:12-35`).
- **Reproduction** (from source): stand three tiles from an UndeadOne at the camp; it never moves for you. Step from five
  tiles to three of one on open ground: nothing.
- **Authentic:** rest ticks of NPCs near the recording's player in 10,034 recordings (`scratch/aggro`, re-derived in
  `scratch/aggro-range/rederive`). Only these two of the 40-odd aggressive types step toward a player who has just come
  near above the standing baseline: 542 +0.54 ± 0.13 at 3 tiles and +0.65 ± 0.09 at 4, 716 +0.51 ± 0.08 at 4, nothing at
  5. The answer comes the turn after the player first stands within 4 (542: 0.72 at 3, 0.82 at 4, 0.09 at 5), unreachable
  players too (0.61 at 4), never a player already there (0.002 to 0.007). Line of sight changes nothing; the level limit
  and the box and four hold. 716's hunts end in a fight (78% of 90; R-73c712cd, R-ded04e82); 542's at the camp end 2 tiles
  short at the fences (59% of 384; R-1c1a40ef, R-f97f3368), where they stand while the player is calm (a step in 0 of
  39,989 rows). At the camp's safespot the player is mostly in a fight, and the turn after one ends the undead within 4
  hunt it (0.616 at 3 tiles, 0.507 at 4; R-aecbb94f, R-a342d3d1): that, not the entries, is the 19 hot tiles' excess
  (0.144, 0.123 without the fight's-end rows). The guard's catch takes two turns in 320 of 375: its line alone as it
  steps in, then the line, the yell and "You are under attack!" with the fight (R-73c712cd); one turn in 51, with no
  covariate found for a player standing 2 turns or more (48 of 122).
- **Fix:** for those two types, a hunt range of 4 and a scan that takes a player only on the turn it becomes one they
  may hunt within it; a hunt holds no walk off; the Rowdy Guard's catch over two turns, its line on each.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead, with the user's
  defaults where they are silent: logins and teleports into range count as entries, and every other type, the chase
  itself, the level limit, the box and four and the target-in-combat test stay upstream's (`AggroRangeTest`,
  `AggroRangeRatesTest`). On a hunt its scan started only; a chase a fight, a spell or a plugin starts is upstream's. The
  guard always catches in two turns, so its two lines come in all its catches against Jagex's 85%; a calm player's entry
  at 4 tiles the pens' undead cannot reach is not matched (Jagex 0.61, a seeded hopping player 0.08). No new stream.
  **Found in:** `scratch/aggro/proposed-deviation.md`, from U193's leads.

### U241. An NPC roams upstream's box of its spawn, mostly five or ten tiles a side, its walks drawn within 8 tiles of where it stands, where Jagex's roamed its spawn tile plus or minus its type's one radius and drew over the whole square

- **Who:** any player near a roaming NPC on one of the 444 spawns upstream shares with Jagex's 2001 data (88 types).
- **Upstream:** each spawn roams the box of `NpcLocs.json` (`WorldPopulator.java:342-347`): 287 boxes of five tiles a side
  of the start, 138 of ten, the rest guessed. An idle walk's target is drawn over the box within 8 tiles of the NPC
  (`Npc.java:1122-1133`, `NpcBehavior.java:164-166`). The same box bounds the retreat, the hunt, the step, the shot and
  `moveToAdjacentTile`. Its `NpcLocs27.json`, Jagex's own 2001 spawns, keeps the 2001 radius in 98 boxes of 929.
- **Reproduction:** from source: watch a black knight in the Black Knights' Fortress; it never goes past 10 tiles from
  its spawn. Watch a Lumbridge guard; it goes 5 tiles from its spawn.
- **Authentic:** Jagex's build-110 config (config46.jag's npc.txt) gives each type one wander radius, e.g. Black Knight
  20, Imp 25, Unicorn 17, Goblin and Rat 15, guard and dark wizard 3. Idle NPCs with no player within 4, one row per
  stay in view in 10,034 recordings (`scratch/lead-roam`). Around isolated 2001 spawns, no tick is past the radius on
  either axis in any common type, and the radius is reached on both sides (Man ±5 over 306,219 ticks, Unicorn ±17,
  Peksa ±3). The corners outside the disc are held (Man 25,754 ticks). The region is a square, inclusive: not a circle,
  and not rscsundae's half-open draw. Of 170 types, none passes its radius except where 2018 has spawns 2001 lacked.
  At upstream's spawns on a 2001 tile, the rule as built:
  - Black Knight: 0 of 2,658 stays past 20, 2,176 outside upstream's box (R-cbac8a72).
  - Unicorn: 0 of 12,186 past 17, 8,517 outside the box (R-793d2464).
  - Guard: 0 of 4,464 past 3, where upstream's boxes reach 5, and 3,129 stays reach 3 (R-1a7e17c7, R-5c257314).
  - Man: 0 of 15,258 past 5.

  A walk from rest's first planner walk runs past 8 tiles 1.3 to 2.6 times as often as to 8 (1.69 pooled). Upstream's
  draw within 8 gives 0.1 to 0.2 (R-793d2464, R-998fcc15).
- **Fix:** at a spawn on a 2001 spawn tile of its type, the box is the start plus or minus the type's radius, and the
  target is drawn over all of it.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcRoamRangeTest`). The box replaces upstream's at those 444 spawns, 332 of them a change, for every use of the box.
  The other spawns keep upstream's box and draw: 2001 did not have them, or upstream moved them, and the recordings
  place their centre only where a respawn was seen. No new stream. **Found in:** Jagex's 2001 server data
  (`scratch/config2001/REPORT.md` §4.4).

### U244. An idle NPC walking at a tree, a rock or a wall's end on its diagonal stops there, where Jagex's stepped along it and walked on

- **Who:** any player near a roaming NPC among trees, rocks, tables or fences: goblins, rats, unicorns, hobgoblins,
  scorpions, barbarians and the rest.
- **Upstream:** the planner's zigzag, at a diagonal the walls or a blocked tile stop while both straight steps are free,
  steps along x when the diagonal's tile can be reached from the x tile, else along y when from the y tile, else ends
  the plan (`Path.java:110-123`). At a tree or a rock on the diagonal neither can reach it, so the walk ends there.
- **Reproduction:** from source: a goblin north-east of a tree, its target beyond the tree on the same diagonal; it
  walks up to the tree and stops.
- **Authentic:** idle runs from rest to rest with no NPC near, 3.29 M in 10,034 recordings, against fastrsc's collision
  map (`scratch/lead-wall`). At such a diagonal, where the tile cannot be reached from the x tile, the next tick steps
  along x at 0.715 of 162,822, along y at 0.133, and stops at 0.070 (the wanderers 0.844, 0.062 and 0.010;
  R-793d2464, R-998fcc15). Where it can be reached from the x tile, along y at 0.232 of 8,161 and along x at 0.113,
  the diagonal itself at doorways 0.473 (R-1f9bdc6e). Steps onto floor the type's `move_restrict` forbids (U246) are
  left out. Not the axis with the more of the walk left: with more left
  along y, still along x at 0.900. The walk goes on: past a blocked tile the run steps along x twice, then the diagonal
  (10,458 runs; once then the diagonal, none). A run ends there in 0.09% of the wanderers' runs, where upstream's world
  gives 7.6%. A straight step into a wall, and a corner, still stop the walk as upstream's do, and the walk is the
  greedy plan, not the player planner's: the wanderers' runs end against a wall at 0.605 per run.
- **Fix:** at such a diagonal an idle walk's plan steps along y when the diagonal's tile can be reached from the x tile,
  else along x, and plans on toward its target.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcWallRatesTest`), for the walks that hold (U230: idle walks and retreats). Chases' and plugins' plans are
  upstream's. No new stream. Wanderers' runs get longer: on the cells the recordings share, unicorns' mean run from 11.5
  steps to 17.2 (Jagex's 26.3), goblins' 4.5 to 5.2 (7.9), rats' 4.1 to 4.7 (5.9). **Found in:** the walk-length
  lead after U241.

### U248. An NPC of 642 spawns starts and respawns 1 to 20 tiles from where Jagex's spawned, on a tile its NPC once stood on

- **Who:** any player near a moved spawn: barbarians, skeletons, thugs, goblins, guards, the Grand Tree's gnome locals,
  the Master Crafter and the rest of 223 types.
- **Upstream:** each NPC starts and respawns on its start in `NpcLocs.json` (`WorldPopulator.java:342-347`,
  `Npc.java:840-860`). At 642 spawns that tile is 1 to 20 from Jagex's spawn tile, in no one direction, inside the
  roaming square: a tile the NPC stood on, not its spawn. Upstream's own `NpcLocs27.json` holds Jagex's 2001 tiles,
  unread by the authentic world.
- **Reproduction:** from source: kill the barbarian at 235,501; it respawns on 235,501, where Jagex's came back on
  233,502.
- **Authentic:** every NPC add in view in 10,034 recordings (`scratch/lead-spawns`). A re-add after a death lands on
  the spawn tile: at isolated spawns where upstream and 2001 agree, 12,341 on the tile, 1,693 one off.
  - Respawns place 465 spawns: 277 on upstream's start, 188 off it (the barbarian above, 428 adds, R-f90ead65; all six
    thugs at 168..174,392..401, R-b6cae66f).
  - The offsets spread over all eight directions, nearly all within the type's radius: no conversion's off-by-one.
  - Where a 2001 spawn of the type lies within the radius and a respawn is seen, 48 of 49 respawn tiles are a 2001
    tile, none the start. So the rule: the 354 such spawns with no recording of their own take their 2001 tile.
  - U245's still tiles place 24, the one centre their idle stays fit 53 (the gnome locals' 703,491 and 701,500,
    R-d8ef3b0d).
  - The Master Crafter's stays fit only 346..347 by 601..604, and he never stood on 344..346,601 or south of 604:
    347,601 with his type's square of 3 matches Jagex's tiles best (L1 0.386; the room as a range 0.530; upstream
    0.816) (R-8cf840b9).

  - rsc-config's capture-based spawn list, on the respawn tile at 82 of 88 spawns the respawns place, settles 23
    more where its tile is the one source tile the stays or respawns agree with. Jagex's earlier 2001 builds,
    rscsundae and upstream's other location files add nothing.

  In fastrsc's world the moved spawns' tile distribution comes closer to Jagex's at 124 types and further at 10.
  Left out: 215 spawns whose centre is a range. U249 builds the strongest of the spawns upstream lacks or has too many of.
- **Fix:** start and respawn each such spawn on Jagex's tile, its box moved with it.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcSpawnTileTest`). The table is `npc-spawn-tiles.tsv`; U241, U245 and U247 apply at the moved start, and U245
  keeps only that a spawn stands still. No new stream. **Found in:** Jagex's 2001 spawns
  (`scratch/config2001/REPORT.md` §3) and the still lead (`scratch/lead-still`).

## Low

### U246. An NPC walks onto any floor, where Jagex's types restricted to outdoor or to indoor floor never stepped onto the other kind

- **Who:** any player near an NPC of 94 types at a building's edge: shopkeepers, bankers and barmaids at their doors,
  cows, sheep, camels, bears and bandits at barns, tents and fences, the Grand Tree's and West Ardougne's people.
- **Upstream:** an NPC's step is tested for walls and mobs alone (`WalkingQueue.java:66-112`, `:93-96`), never for the
  floor it lands on, and no type carries a floor restriction (`NpcDefs.json`).
- **Reproduction:** from source: watch Noterazzo, or a cow beside a barn; they walk out of the shop, into the barn.
- **Authentic:** Jagex's build-110 config gives each type a `move_restrict`: 15 types outdoors only, 68 indoors only
  (config46.jag npc.txt). rscsundae reads indoors as a ground overlay of floor type 2 (`npc.c:14-24`). Idle NPCs in
  10,034 recordings (`scratch/lead-still`):
  - The outdoors-only types took 4,279,254 steps and none onto indoor floor. Cows: 0 of 5,557,524 ticks indoors
    (R-8cf840b9). Jailguards: 0 of 606,847, where fastrsc gives 0.079 (R-b3b1bb35). Bandits: 0 of 106,217, where
    fastrsc gives 0.097 (R-1f9bdc6e).
  - The indoors-only types took 2,229,205 steps and 14 onto other floor, all bankers. Noterazzo: 1.000 indoors of
    116,104 ticks, where fastrsc gives 0.491.
  - NPCs standing on a floor their type forbids never stepped where every step was forbidden: the mugger walled into
    an indoor room (0 of 37,774, R-cd232aae), the Adventurer outdoors (0 of 11,776, R-162e2bee).
  - Eleven later types hold one kind the same way, among them the gnome local (0 of 142,142 indoors, R-128846ca), the
    mourner (0 of 67,450 outdoors, R-feabe247) and Gertrude.

  Run ends facing the forbidden kind, weighted to where the recordings watched: Jagex 0.215, a walk that ends at the
  step 0.186, a target redrawn 0.169. Waiting at the step is the same as ending, as the next roll replaces the walk.
  Retreats: 0 of 2,184 steps onto the forbidden kind. Chases: 1 of 16,373, too few near the edge to decide.
- **Fix:** an idle walk or a retreat of a restricted type ends at a step onto the floor its type forbids.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcFloorRestrictTest`, `MoveRestrictTest`). The table is `npc-move-restrict.tsv`, beside U241's. Chases and
  plugins' walks stay upstream's. No new stream. **Found in:** U245's sweep (`scratch/lead-still`).

### U247. An NPC at a spawn 2001 lacked roams upstream's box of it, mostly five or ten tiles a side, its walks drawn within 8 tiles of where it stands, where Jagex's roamed its start plus or minus its type's one radius and drew over the whole square

- **Who:** any player near a roaming NPC at one of 1,277 spawns of 181 types that no 2001 spawn of the type starts on.
- **Upstream:** each spawn roams its box of `NpcLocs.json` (`WorldPopulator.java:342-347`), an idle walk's target
  drawn within 8 tiles of the NPC (`Npc.java:1122-1133`, `NpcBehavior.java:164-166`). U241 gives Jagex's square only
  to the 444 spawns on a 2001 spawn tile of their type.
- **Reproduction:** from source: watch a goblin east of Lumbridge at 731,564; it never goes past 5 tiles from its start.
- **Authentic:** Jagex's build-110 config gives each type one wander radius (config46.jag npc.txt). Idle NPCs in
  10,034 recordings (`scratch/lead-walk`), against fastrsc's world with U241, U244, U245 and U246 on, over the cells of
  the changed spawns, reweighted to Jagex's ticks (`scratch/lead-still`, `py/radius.py`):
  - 56 types with 100,000 Jagex ticks or more: the square closer to Jagex's step share in 37, further in 3; mean
    |ln odds ratio| 0.257 upstream's box, 0.069 the square.
  - Runs: goblins 7.35 steps a run on Jagex's, 4.29 upstream's box, 7.34 the square; black knights 14.03, 5.85 and
    13.80; unicorns 15.73, 6.26 and 14.49 (R-793d2464, R-cbac8a72).
  - The 15 types whose step share and run both move away from Jagex's with the square keep upstream's box: among them
    a spider, Leela (6.92 steps a run on Jagex's, 5.20 the box, 9.54 the square; R-175a3b2c), Man (72), the Master
    Crafter and the guard (65).
- **Fix:** at those spawns, the start plus or minus the type's radius, drawn over all of it.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcTypeRadiusTest`). The table is `npc-wander-type-2001.tsv`, beside U241's, each type with its evidence. The square
  stops at the map's edge. No new stream. **Found in:** the walk lead's variant (`scratch/lead-walk`), checked again on
  U244 and U246.

### U249. Eight spawns Jagex's world had are missing, a giant spider Jagex's lacked is there, and Ardougne's two farmers are the free farmer

- **Who:** any player at a thug, barbarian, skeleton, bandit, goblin or dwarf spawn upstream lacks, in the wilderness
  at 272,299, or pickpocketing Ardougne's farmers.
- **Upstream:** WorldPopulator registers `NpcLocs.json`'s spawns in file order, each at the lowest free index
  (`WorldPopulator.java:342-347`, `World.java:672-682`). The file lacks eight spawns Jagex's had, has a giant spider
  at 272,299 Jagex's lacked, and puts the free farmer (63) where Jagex's were Ardougne's (319).
- **Reproduction:** from source: count the thugs around 170,395; there are six, where Jagex's world had seven.
- **Authentic:** every NPC add in view and every idle stay in 10,034 recordings (`scratch/lead-spawns`).
  - A missing spawn has 100 re-adds after a death or more on a tile no upstream spawn takes, more NPCs of its type at
    once than upstream has spawns near, and a source on the tile. The seventh thug: 2,253 re-adds at 175,400, seven at
    once against six, rsc-config's list (R-b6cae66f). A barbarian, two skeletons, two goblins and a dwarf sit on
    Jagex's 2001 tiles; a bandit on rsc-config's (R-f90ead65, R-5c257314, R-cd232aae).
  - The giant spider: not one in 50 recordings that saw NPCs at its box. No plugin, quest stage, members' gate or
    custom invisibility explains it, and all recordings come from 2018-05-25 to 2018-08-06.
  - The farmers: 322 and 298 re-adds of Ardougne's farmer on 487,491 and 488,491, and no free farmer ever in the
    old boxes (R-70154552).

  Murphy, two camels and the Rowdy Slaves are not tombstoned: each is seen elsewhere, or the recordings are too few.
- **Fix:** add the eight spawns, drop the giant spider and retype the farmers, without moving any spawn's index.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcSpawnChangesTest`). The table is `npc-spawn-changes.tsv`. The added spawns follow every upstream spawn; the
  spider's slot stays a dead NPC that never respawns; the farmers keep their indices. Plugin NPCs take indices 8
  higher. No new stream. **Found in:** U248's respawn tiles no spawn takes and its extras (`scratch/lead-spawns`).

### U250. An NPC of a type 2001 lacked roams upstream's box, where Jagex's of 37 such types kept a hard-edged range of their own, mostly smaller

- **Who:** any player near a roaming NPC of 34 types 2001 lacked, at 450 spawns: bankers, the Grand Tree's gnome
  locals, children and troops, Khazard troops, ogres, fire giants, thugs, the desert's NPCs and the slaves.
- **Upstream:** each spawn roams its box of `NpcLocs.json` (`WorldPopulator.java:342-347`), an idle walk's target
  drawn within 8 tiles of the NPC (`Npc.java:1122-1133`, `NpcBehavior.java:164-166`). Jagex's 2001 configs lack
  these types, so neither U241 nor U247 gives them a square; their boxes are mostly five tiles a side of the start.
- **Reproduction:** from source: watch the banker at 88,691; he walks up to 10 tiles from his start, where
  Jagex's kept within 2.
- **Authentic:** the long idle stays (100 ticks or more) in 10,034 recordings (`scratch/lead-spawns`,
  `py/boxsizes.py`), per type the span of each stay on each axis:
  - 37 of the 66 types with 200 long stays or more have a hard edge: no stay spans past the 99.5th percentile, and
    10% or more span the whole square. Gnome locals 3 (R-e8e57fb5), fire giants 3 (R-4fcae26d), Khazard troops 3
    (R-37cf1b9e), ogres 3 (R-56b9d34d), bankers 2 (R-998fcc15), thugs 4 (R-b6cae66f).
  - Over the changed spawns' cells, reweighted to Jagex's ticks (`scratch/lead-boxes`, lead-still's `py/radius.py`):
    the square closer to Jagex's step share in 25 of the 34 types built, further in 1, the shipyard worker, its runs
    closer; mean |ln odds ratio| 0.371 upstream's box, 0.092 the square. Bankers step on 0.249 of their idle ticks
    on Jagex's, 0.365 in upstream's box, 0.245 in the square; gnome locals run 4.09 steps, 7.26 and 3.88.
  - Kept on upstream's box by U247's rule, the step share and the runs both moving away from Jagex's with the
    square: the Paladin, Jerico and the guard (747), whose NPCs step far less than Jagex's under either box, held
    by something else (walls or floor), not looked at.
- **Fix:** at those spawns, the start plus or minus the fitted radius, drawn over all of it.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcFitRadiusTest`). The table is `npc-wander-type-fit.tsv`, beside U247's, each type with its evidence; the 29
  types with no hard edge and the three U247's rule leaves out are marked no and keep upstream's box. The square is
  around the start U248 placed and stops at the map's edge. No new stream. **Found in:** U249's sweep of the types 2001 lacked (`scratch/lead-spawns`).

### U245. An NPC of 14 spawns roams upstream's box, stepping on 13 to 36% of its idle ticks, where Jagex's never stepped from the tile it stood on, 8 of them 1 to 3 tiles from upstream's start

- **Who:** any player near one of 14 spawns of 14 types: Yohnus, the head wizard, Shilop and Wilough, Omart and Kilron,
  Gundai, the gnome pilot at 390,754 and the rest.
- **Upstream:** each spawn roams the box of `NpcLocs.json` (`WorldPopulator.java:342-347`), 2 by 4 to 11 by 11 tiles
  for these, an idle walk's target drawn within 8 of where the NPC stands (`Npc.java:1122-1133`,
  `NpcBehavior.java:164-166`).
- **Reproduction:** from source: watch Yohnus at the Shilo furnace; he walks his 11 by 11 box.
- **Authentic:** idle NPCs 2 to 13 tiles from the recording's player, 50 ticks from any fight, one row per stay in view,
  in 10,034 recordings (`scratch/lead-still`). The sweep found 35 spawns whose NPC never stepped (1,052,219 idle ticks);
  21 of them U246's floor restriction holds still. At the other 14, 744,079 idle ticks and not one step, where fastrsc's
  world steps on 13 to 36% of their ticks:
  - Yohnus: 0 of 409,951 ticks in 106 recordings, fastrsc 0.309 (R-1c1a40ef).
  - The head wizard: 0 of 108,473 in 77, fastrsc 0.159 (R-e7b0bcad).
  - Shilop and Wilough: 0 of 111,712 in 315 (R-31895151).
  - Omart and Kilron: 0 of 34,521 (R-c10355d2, R-768dbe69).

  Each NPC stood on one tile, 8 of them 1 to 3 tiles from upstream's start. Stills a wall or a crowd may explain, and
  stills with no upstream spawn within 3 tiles, are left out (`docs/deviations.tsv`, U245).
- **Fix:** at those spawns, the box is the start's tile alone, the start Jagex's tile (U248).
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead
  (`NpcStillTest`). The table is `npc-still.tsv`, beside U241's. The draws stay upstream's, and every other spawn keeps
  its box. No new stream. **Found in:** U241's check of the gnome locals (`scratch/lead-walk`), swept over the world.

### U63. An unknown client version silently gets the custom codec

- **Upstream:** `ActionSender.java:82-84`, `Player.java:2511-2513`. A version with no family (61, 74, 178 to 195, 204) is
  served custom payloads on its own framing.
- **Who / reproduction:** any client; from source, not run live.
- **Fix:** refuse the login with `CLIENT_UPDATED`.
- **fastrsc:** refuses the login with `CLIENT_UPDATED` and closes the connection, on both framings (protocol-layer.md
  §5.1; `NoFamilyLoginTest`). On the custom framing that is any version but the custom client's, 235 included. A 93 to
  177 login whose block cannot be read keeps upstream's `00 64`, written before any version is looked at
  (`LoginPacketHandler.java:398-401`). **Found in:** protocol-layer.md §5.1.

### U64. A custom forgot-password request with a short username gets no answer

- **Upstream:** `RSCConnectionHandler.java:105`: pre-login packets of 10 bytes or less reach no handler.
- **Who / reproduction:** a custom client, a username under 8 characters; from source, not run live.
- **Fix:** gate on the opcode's own minimum length.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** protocol-layer.md §6,
  quirk 3.

### U65. An authentic registration from 178 to 203 gets no answer

- **Upstream:** `LoginPacketHandler.java:622` (204 and above) and `:672` (177 and below) leave 178–203 unhandled.
- **Who / reproduction:** a 178–203 client registering; from source, not run live.
- **Fix:** answer `UNSUCCESSFUL` and close for the gap.
- **fastrsc:** refuses a 178–203 registration under either setting of `want_packet_register`: `00`, UNSUCCESSFUL and the close (design §2, "Implementation bugs of upstream's, fixed"; `Logins.authenticRegistration`). Every other layout is built as upstream's. **Found in:** protocol-layer.md §6, quirk 4.

### U66. The stock config refuses the current custom client (10010)

- **Upstream:** `ServerConfiguration.java:414-415` (`client_version` 10009, enforced), `LoginRequest.java:218-222`.
- **Who / reproduction:** the operator; any 10010 client on a conf that does not set `client_version`.
- **Fix:** default `client_version` to 10010.
- **fastrsc:** keeps it. **Found in:** protocol-layer.md §6, quirk 7.

### U67. The PvP melee catch distance is truncated to an int

- **Upstream:** `Point.java:408-410`; compared at `AttackHandler.java:103`, so √5 counts as 2.
- **Who / reproduction:** any player; seen on the reference (16 `PkInterceptIT` leases).
- **Fix:** compare squared distances.
- **fastrsc:** keeps it (content-port.md §7.3.17). **Found in:** plan.md; content-port.md §7.3.17.

### U68. The ranged skill cape's damage never reaches twice the max

- **Upstream:** `CombatFormula.java:208-209`, `nextInt(maxHit * 2)` gives 0 to 2·max − 1.
- **Who / reproduction:** a player with the cape; from source.
- **Fix:** `nextInt(maxHit * 2 + 1)`.
- **fastrsc:** keeps it. **Found in:** audit-randomness-and-time.md §1.1.

### U69. Off a 640 ms tick, a respawned NPC waits 6 ticks to aggro where its comment says 1

- **Upstream:** `Npc.java:846-850` puts the combat timer 4 ticks in the past for "a 1 tick pause"; the aggro test waits
  `5 * tickFactor` ticks (`NpcBehavior.java:105`), so at 430 ms (tick factor 2) the pause is 6 ticks.
- **Who / reproduction:** any player at a respawn on Coleslaw; from source (audit-randomness-and-time.md §2.1).
- **Fix:** subtract `5 * tickFactor - 1` ticks, the test's own count.
- **fastrsc:** keeps it. **Found in:** audit-randomness-and-time.md §2.1.

### U70. Tutorial island's 200 fishing experience cap is set, then exceeded

- **Upstream:** `Player.java:1818-1824` sets 200 and the experience is added after. Its test takes the catch before
  the skilling rate multiplies it (`:1924`), so at a rate of 2 (Coleslaw) 40-point catches run 0, 80, 160, then 240
  without the cap being set.
- **Who / reproduction:** a new player fishing on tutorial island; from source.
- **Fix:** test the multiplied catch, add only `200 - current` and return.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the cap holds 200 at any rate
  (`TutorialFishingTest`). **Found in:** engine-skeleton.md "Unverified by corpus"; the rate by the register audit.

### U71. `BallProjectileEvent` never clears the benign-projectile attributes

- **Upstream:** `BallProjectileEvent.java:13-17` replaces `action` without calling the parent's
  (`BenignProjectileEvent.java:36-41`), so the attributes set at `:23-26` stay. Nothing reads them.
- **Who / reproduction:** a gnome ball between players; from source.
- **Fix:** `super.action();` first.
- **fastrsc:** keeps it. **Found in:** content-port.md §7.5 (fourth batch).

### U72. A party's join line compares names by reference, so it is never sent

- **Upstream:** `Party.java:41`, `!=` on two references to one string.
- **Who / reproduction:** party members; from source.
- **Fix:** `!partyMember.getUsername().equals(...)`, or drop the test.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** engine-skeleton.md
  "Open points".

### U73. A party leave sends `SEND_EXPSHARED` twice

- **Upstream:** `Party.java:65-66` calls `setExpShared(0)`, which sends (`Player.java:3136-3139`), then sends again.
- **Who / reproduction:** party members; seen on the reference (`Hostile#custom`).
- **Fix:** drop `:66`.
- **fastrsc:** keeps it (hardening.md A11). **Found in:** hardening.md A11.

### U74. `player_blocking 2` blocks the walker on its own tile

- **Upstream:** `Region.java:228-235` (`includeSelf` false filters no one), `PathValidation.java:631-632` (tested from the
  walker's tile).
- **Who / reproduction:** no shipped conf sets mode 2; from source.
- **Fix:** exclude the walker in `isPlayerBlocking`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** engine-skeleton.md
  "Open points".

### U75. `RangeEventNpc` never shoots

- **Upstream:** `RangeEventNpc.java:88` damages through `getPlayerOwner()`, null for an NPC, which throws in
  `RangeUtils.java:233-234`; `:54`, `:61` cast an NPC victim to `Player`; `:65-68` repeats `:58`'s test and never runs.
- **Who / reproduction:** only `::npcrangeevent`; seen on the reference (explorer, fourth batch).
- **Fix:** take the owner as a `Mob`, and test the NPC victim case.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the NPC shoots; a lost arrow is one no one owns, not one for each player
  online. **Found in:** content-port.md §7.5 (fourth batch).

### U76. Plugins that throw on states only a test fixture makes

- **Upstream:** an NPC more than eight tiles outside its walk box: `Npc.java:1126-1127` calls `random(low, high)` with
  low above high (`DataConversions.java:493-494`); an unsummoned Kolodion form (`MageArena.java:808`); Ernest the
  Chicken's levers read unset (`ErnestTheChicken.java:216`); `arrav_gang` stored as a flag but read as an int
  (`ShieldOfArrav.java:81`); `kolodion_stage` read unset (`MageArena.java:75`); the magic instructor's stage
  (`MagicInstructor.java:80`).
- **Who / reproduction:** fixtures; seen on the reference (explorer, rounds two and three). The roam also by quest
  NPCs that quest scripts teleport from their boxes: City Guards (691), the khazard warlord (410), a Mourner (495) and
  General Khazard (383) in round five's player flows.
- **Fix:** guard each read with `hasKey`. The roam is kept: its throw keeps a moved quest NPC standing.
- **fastrsc:** fixes the guards (design §2, "Implementation bugs of upstream's, fixed"); keeps the roam, the lead's
  decision: a clamp to the walk box sent those NPCs roaming back mid-quest, and `deep-005`, `deep-011`, `deep-018`,
  `deep-019` and `deeptalk-004` of round five diverged. **Found in:** content-port.md §7.5.

### U77. `getPkChanges` writes a cache key when read

- **Upstream:** `Player.java:566-579` stores 2 the first time it is read on a PK-mode world.
- **Who / reproduction:** worlds with `uses_pk_mode`; from source.
- **Fix:** return 2 without storing.
- **fastrsc:** not modelled. **Found in:** engine-skeleton.md "What is stubbed"; protocol-layer.md §5.6.

### U78. `::becomenpc` leaks an NPC and its stat restoration event per use

- **Upstream:** `PlayerModerator.java:1202` makes an NPC for its definition and never registers it; it stays in the region
  at (0, 0) and its restoration event (`Npc.java:137`) runs for good.
- **Who / reproduction:** a moderator; seen on the reference (explorer, fourth batch).
- **Fix:** take the definition from `EntityHandler.getNpcDef(id)`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** content-port.md §7.5
  (which cites `:1206`).

### U79. `::shootme` and `::npcrangeevent` read the wrong arguments and test late

- **Upstream:** `::shootme` reads `args[2]` and `args[3]` under `length >= 2` and `>= 3` (`Admins.java:2539-2554`), and
  refuses unless an NPC 11 stands near, which it never uses (`:2529-2533`); `::npcrangeevent` reads `n.getX()` at
  `:2581` before the null test at `:2582`.
- **Who / reproduction:** an admin; seen on the reference (explorer).
- **Fix:** `args[1]`, `args[2]`; drop the NPC 11 lookup; test `n` first.
- **fastrsc:** fixes them (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** content-port.md §7.5
  (which cites `:2579-2580`).

### U80. Staff commands that throw on missing or wrong arguments

- **Upstream:** `::language` with one argument reads `args[1]` (`RegularPlayer.java:467`); `::robe` and `::becomenpc` with
  none read `args[0]` after a usage line that does not return (`PlayerModerator.java:840`, `:954`); `::debugregion`
  reads `args[3]` under `length >= 1` (`Development.java:765`); `::fishingrate` on an unknown spot (`:834`);
  `::npcfightevent` with no NPC near (`Admins.java:2612`); `::quickauction` on a world without the auction house
  (`Admins.java:1199`, `ActionSender.java:2296`), as do auctioneers spawned there (`Auctioneers.java:58`, `:106`, `:123`);
  `::points`, `::protodarts` and the NPC commands given a name where they parse a number: `::unhash` (`Admins.java:251`,
  with no argument too), `::item`'s amount (`:984`), `::getnpcstats`, `::strpotnpc`, `::combatstylenpc` and
  `::setnpcstats` (`:2658`, `:2685`, `:2712`, `:2743-2747`, each parsed outside the `try` meant for it),
  `::cycleclothing` (`Development.java:624`, with no argument too), `::fishingrate`, `::protodarts` and `::lograte`
  (`:805`, `:808`, `:875`, `:878`, `:900`, `:904`), `::points` (`:961`) and `::droptest` (`:998-1005`, on its own
  thread).
- **Who / reproduction:** staff; seen on the reference (explorer, rounds two and three).
- **Fix:** `return` after each usage line; test lengths and nulls.
- **fastrsc:** fixes them all (design §2, "Implementation bugs of upstream's, fixed"): the ten sites of the triage's
  entry, and each command that parses a number from a name ends where its parse throws. Each site is listed in
  `content-port.md` §5.6. **Found in:** content-port.md §7.5 (which cites `:958` for `::becomenpc`).

### U81. 38: a moving player's appearance is sent again every tick

- **Upstream:** `GameStateUpdater.java:320-328` drops a moved player from the view and forgets its appearance (`:328`), so
  it is new again.
- **Who / reproduction:** a 38 client; run in a differential test.
- **Fix:** keep the known appearance when the player is re-added in the same tick.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** protocol-layer.md §4.3.

### U82. 38: the retro NPC loops ignore NPC invisibility

- **Upstream:** `GameStateUpdater.java:156`, `:178` have no `isInvisibleTo` test.
- **Who / reproduction:** a 38 client on Coleslaw or Cabbage; from source.
- **Fix:** add the test as the modern loop has it (`:211`).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** plan.md (client
  revision 38).

### U83. Appearance-byte limits never apply: the value is cast to a byte first

- **Upstream:** `Payload38Generator.java:294` (and each family's like it) passes `(byte) value`, always at most 127, to
  `PacketBuilder.java:326-333`, whose limits (38's is 144, `AppearanceId.java:328-329`) are above it.
- **Who / reproduction:** none visible; run in a differential test.
- **Fix:** pass the int.
- **fastrsc:** keeps it. **Found in:** protocol-layer.md §9.

### U84. The friend list's same-world number differs between the list and an update

- **Upstream:** `ActionSender.java:512` (`< 203 ? 99 : 255`) and `:604` (`== 203 ? 255 : 99`) disagree for 204.
- **Who / reproduction:** a client reporting 204; from source.
- **Fix:** one test in both places.
- **fastrsc:** keeps it. **Found in:** protocol-layer.md §5.5.

### U85. WebSocket text frames are echoed upper-cased

- **Upstream:** `WebSocketFrameHandler.java:28-31`, left from Netty's example.
- **Who / reproduction:** anyone on the WebSocket port; from source.
- **Fix:** close on a text frame.
- **fastrsc:** keeps it (design §2, quirks). **Found in:** protocol-layer.md §7.2.

### U86. `KNOWN_PLAYERS` with more than 500 entries throws

- **Upstream:** `KnownPlayersHandler.java:11-14` writes into 500-long arrays (`Player.java:158`).
- **Who / reproduction:** a modified 38, 69 or 196–203 client; from source ("Malformed packet!", hardening.md C4).
- **Fix:** `Math.min(payload.playerCount, knownPlayerPids.length)`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** hardening.md C4.

### U87. 2001scape: the NPC index is taken modulo `maxServerId`, which can be 0

- **Upstream:** `GameStateUpdater.java:137-139` divides by the client's `maxServerId` for any non-custom client;
  2001scape's version (20010000) is not custom by `isUsingCustomClient` and has no limits case.
- **Who / reproduction:** the 2001scape conf; from source, not run (the explorer skipped 2001scape).
- **Fix:** treat 20010000 as custom there, or default `maxServerId`.
- **fastrsc:** not a family. **Found in:** protocol-layer.md §5.5.

### U88. A `System.out.println` on every undecided frame

- **Upstream:** `RSCProtocolDecoder.java:49`, on every decode before a connection's kind is known.
- **Who / reproduction:** anyone connecting; from source.
- **Fix:** remove it, or `LOGGER.debug`.
- **fastrsc:** n/a. **Found in:** this report.

### U89. `showShop` ignores the custom client's item limit

- **Upstream:** `ActionSender.java:1945-1947`: a custom client's limit is `NOTHING` (-1), which compares as unsigned
  maximum, so the world's limit wins.
- **Who / reproduction:** a custom client with a lower `maxItemId`; from source.
- **Fix:** `player.getClientLimitations().maxItemId` for every client.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** protocol-layer.md §5.5.

### U90. Sleep words and fonts load in `listFiles()` order

- **Upstream:** `CaptchaGenerator.java:96`, `:148` (`listFiles`), `:377` (`list`); ext4's order follows a per-filesystem
  hash seed, so one data root indexes its words differently on two machines.
- **Who / reproduction:** the operator; from source.
- **Fix:** `Arrays.sort(sleepwordFiles)` (and `fonts`).
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed").
- **Found in:** plan.md (which cites `:123`, `:175`); engine-skeleton.md (`:148`).

### U91. A skipped late tick skips its PID reshuffle; the SSL refresh runs on the game executor

- **Upstream:** `Server.java:956-958` advances the tick count past late ticks, so `:717-719`'s `% interval == 0` can be
  stepped over; `:484-490` schedules the hourly certificate reload on `scheduledExecutor`.
- **Who / reproduction:** the operator under lag; from source.
- **Fix:** reshuffle when the interval has passed, not on an exact tick; reload certificates on another executor.
- **fastrsc:** never skips (tick clock). **Found in:** audit-order-and-threads.md T16; audit-randomness-and-time.md §3.

### U92. A finished plugin's event can live one more tick and swallow a click

- **Upstream:** `PluginTickEvent.java:43-58`: the thread stops before its `Future` is done, so the event survives a tick
  and the store refuses the next same-key event.
- **Who / reproduction:** any player, rarely (a microsecond window); seen on the reference under load (reference
  `7de364eb6`: 1 run in 150).
- **Fix:** retire the event when the task says it is ending, not on `isDone`.
- **fastrsc:** retires it on its tick (design §2 table). **Found in:** design §2; content-port.md §2.5.

### U93. The event profile is counted and cleared in the same pass

- **Upstream:** `GameEventHandler.java:73-81` counts every event into two maps and clears them before anyone reads them.
- **Who / reproduction:** staff reading the profile; from source.
- **Fix:** clear at the start of the pass.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"), with U115. **Found in:**
  fastrsc-reference `perf` commit `155b9d413`.

### U94. Discord monitoring's hourly limit is 3.6 s

- **Upstream:** `DiscordService.java:555`: `now >= monitoringLastUpdate + 3600`, with `now` in milliseconds.
- **Who / reproduction:** the operator; from source.
- **Fix:** `+ 3600 * 1000`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** this report.

### U95. The chat cipher's scratch buffer is one static array

- **Upstream:** `StringEncryption.java:63`; two threads enciphering at once garble each other's chat.
- **Who / reproduction:** a JVM running several servers, or off-thread chat (Discord); from source.
- **Fix:** a `ThreadLocal<char[]>`.
- **fastrsc:** n/a (the reference makes it per thread, `b20fb7037`). **Found in:** audit-order-and-threads.md §3.

### U96. `Region.equals` compares `regionY` with itself; `getPlayer`'s `includeSelf` is inverted

- **Upstream:** `Region.java:292`; `:228-235` (true keeps only the observer, false keeps everyone). Neither changes
  behaviour today: the hash differs first, and every caller passes the value that works.
- **Who / reproduction:** none visible; from source.
- **Fix:** `other.regionY == regionY`; rename or invert the flag.
- **fastrsc:** keeps the behaviour. **Found in:** audit-order-and-threads.md §1.3; engine-skeleton.md "Open points".

### U97. `Mob` overrides `equals` but not `hashCode`

- **Upstream:** `Mob.java:1265-1278` (the `hashCode` is commented out), so hash sets of mobs work by identity.
- **Who / reproduction:** none visible; from source.
- **Fix:** restore `hashCode` over the UUID, once no order depends on identity hashes.
- **fastrsc:** keeps the behaviour. **Found in:** audit-order-and-threads.md §1.1; commit `c6b420f`.

### U98. `random(double low, double high)` returns `high - r * low`

- **Upstream:** `DataConversions.java:486-487`; no caller found.
- **Who / reproduction:** none; from source.
- **Fix:** `low + rand.nextDouble() * (high - low)`.
- **fastrsc:** keeps it. **Found in:** design §2 (the RNG example).

### U100. The OpenPK points' Hits floor sets the current level, not the maximum

- **Upstream:** a melee reduce that takes the Hits maximum below 10 calls `setSkill(HITS, 10, 4616)`
  (`InterfaceOptionHandler.java:754-756`, the same in each melee reduce), which sets the current level and the
  experience but not the maximum (`Skills.java:100-104`). The maximum stays below 10, with level 10's experience,
  until the next experience change recomputes it (`Skills.java:132-151`). The 1,154 floor after it (`:757-759`) never
  applies: 4,616 is above it.
- **Who / reproduction:** any player on a world with `want_openpk_points` (none of the four live confs); from source.
- **Fix:** `setExperience(HITS, 4616)`, which moves the level and the maximum together.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** content-port.md §7.5
  (the fifth batch).

### U111. A timed ban or an unban matches its name with `LIKE`, unescaped

- **Upstream:** `banPlayer` and `unbanPlayer` are `UPDATE … WHERE username LIKE ?` (`MySqlQueries.java:168-169`), and
  only the permanent ban's name is escaped (`MySqlGameDatabase.java:231`), so a name with `%` or `_` would ban or lift
  every name it matches, each counted an offence. On SQLite the escape (`SQLUtils.java:4-6`) has no `ESCAPE` clause, so
  its backslash is a character.
- **Who / reproduction:** none today: the one caller, `::ban` (`Moderator.java:1204-1205`), passes the name through the
  username hash, which keeps only letters, digits and spaces. From source.
- **Fix:** `WHERE LOWER(username) = LOWER(?)`.
- **fastrsc:** keeps it, in SQLite's terms (`StaffIndex`). **Found in:** notbuilt1.

### U112. A ban's staff log names the banning staff member twice

- **Upstream:** `GameDatabase.java:470-474`: "<staff> was banned by <staff>", the banned name never written.
- **Who / reproduction:** a moderator; from source.
- **Fix:** the banned name first.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** notbuilt1.

### U114. The daily shutdown's check logs a line and walks every event each tick

- **Upstream:** `Server.java:765` calls `dailyShutdownEvent` every tick, which with `want_auto_server_shutdown` logs
  "Daily shutdown event requested and enabled" and scans every event for a running `DailyShutdownEvent` (`:900-920`).
- **Who / reproduction:** the operator of such a world; from source.
- **Fix:** schedule it once at boot.
- **fastrsc:** one test a tick of its one daily event, no line (`Countdown.afterTick`). **Found in:** notbuilt1.

### U115. `::serverstats` lists no events: their counts are cleared as they are made

- **Upstream:** `GameEventHandler.cleanupEvents` counts each event and clears the counts in the same call
  (`GameEventHandler.java:73-82`, every tick from `Server.java:739`), so `buildProfilingDebugInformation` (`:147`)
  reads none.
- **Who / reproduction:** a developer; from source.
- **Fix:** clear the counts before counting.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"), with U93. **Found in:** notbuilt1.

### U117. Each possession adds a possession event; none before it is stopped

- **Upstream:** `setPossessing` makes a new "Moderator possessing Mob" event, `ALLOW_MULTIPLE`, and overwrites
  `possessionEvent` without stopping the one before (`Mob.java:479-527`). `::possess`, `::pn` and `::pr` while possessing
  add one each, and serial or random Lain one per interval (`:542-588`). Every one moves the possessor each tick, and each
  sends the world info on a jump of 16 tiles. A reset stops only the last (`:644-658`); the others stop themselves the
  tick after, finding no possessee and no name (`:509-510`).
- **Who / reproduction:** event staff; seen on the reference (`Facade#possess`, `Facade#lain`).
- **Fix:** `if (possessionEvent != null) possessionEvent.stop();` before making the new one.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** `notbuilt2`.

### U118. A Lain that stops itself leaves `isLain` true

- **Upstream:** serial Lain alone ("You are alone and disconnected, lain.") and random Lain with no one to find stop their
  event (`Mob.java:559`, `:580`) but leave `LAINEvent` set, and `isLain` is `LAINEvent != null` (`:1016-1018`). The player
  stays Lain: `::become god` answers "You are already god." (`PlayerModerator.java:1284-1286`), `::reset` forgets
  instead of resetting the inventory and `::weird` commences an observation (`Event.java:633-656`).
- **Who / reproduction:** event staff; seen on the reference (`Facade#lain`: "Commencing extended observation of
  flaina" after "You are alone and disconnected, lain.").
- **Fix:** `LAINEvent = null` beside each `this.stop()`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** `notbuilt2`.

### U119. `::weird` casts what Lain possesses to a player

- **Upstream:** `weirdCommand` reads `((Player) player.getPossessing()).getUsername()` for any Lain (`Event.java:651-656`).
  A Lain that found no one has possessed nothing (U118), so the cast is of null and `getUsername` throws; one that went
  on to `::pnpc` throws a ClassCastException.
- **Who / reproduction:** event staff; from source.
- **Fix:** test `getPossessing() instanceof Player`.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"). **Found in:** `notbuilt2`.

### U120. `::reloadworld` clears every scenery and boundary block from the map

- **Upstream:** `::reloadworld` reloads the landscape in play (`Admins.java:263-265`), and each tile's traversal mask is
  set from the map files alone (`WorldLoader.java:378`, `:452-555`). The blocks the scenery and boundaries put there at
  boot are not put back: players and NPCs walk through trees, rocks, walls and closed doors until a restart. The
  load's last step then throws: it checks each region for collapsing again (`WorldLoader.java:545-552`), and one
  collapsed at boot has dropped its tile array (`Region.java:270-283`), so `tiles[0][0]` is a NullPointerException and
  the command fails before its "World Reloaded".
- **Who / reproduction:** an admin; from source.
- **Fix:** register the scenery and boundaries' blocks again after the load, or drop the command.
- **fastrsc:** keeps every scenery and boundary's collision through the reload (design §2, decided by the user;
  `ReloadWorldTest`). **Found in:** `notbuilt2`.

### U122. A 233-to-235 client in the appearance screen is never timed out or autosaved

- **Upstream:** each tick, a 233-compatible client that is changing its appearance is sent the keepalive and nothing
  else (`GameStateUpdater.java:63-76`); `updateTimeouts` runs only in the other branch, where a custom client gets it
  every tick (`:77-87`). So while the screen is open the player is not autosaved (`:105-109`), not logged out after
  30 s without a packet (`:116-118`), and neither warned nor logged out for standing still (`:120-134`).
- **Who / reproduction:** any player of a 233 to 235 client with the appearance screen open: a new account at its first
  login (`LoginPacketHandler.java:218-221`), a makeover (`ActionSender.java:169-170`), or staff's `::appearance`
  (`Moderator.java:1335`). Seen on the reference: in the explorer's `other-2` flow as a 235
  session (`b62470c93-0cec610-explorer-rev235`, files 100 and 142), `::appearance explorerb` at tick 428 leaves b in the
  screen; the custom-client source times b out at tick 1012 for standing still, the 235 b stays online, and b's relogin
  at 1013 is answered 4, already logged in.
- **Impact:** an idle player keeps a slot; a dropped connection the socket does not report stays logged in. Nothing
  the player does in the screen changes its state, so the missing autosave loses little.
- **Fix:** call `updateTimeouts(player)` after `sendAppearanceKeepalive(player)` too.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): `updateTimeouts` for every player,
  the appearance screen's keepalive beside it. The two `other-2` files diverge at b's time-out, by design. **Found
  in:** `docs/coverage.md`, "Round five".

### U161. A login whose join throws leaves the player in the world half logged in

- **Who:** a player whose "Login Player" event throws. On upstream's confs: one a super moderator gave an
  `openpk_points` with `::setcache` on a world without OpenPK points, which stores an int (`SuperModerator.java:127-128`),
  at every login after.
- **Upstream:** the event runs `loadingComplete`, then the desert heat, the released-name line and the IP mute
  (`LoginRequest.java:144-158`). `loadingComplete` ends in `sendLogin` (`LoginPacketHandler.java:569-570`), which
  registers the player (`ActionSender.java:2067`) and catches and logs what the rest of its body throws (`:2166-2168`);
  what the event throws elsewhere its own catch logs, stopping the event (`GameTickEvent.java:57-64`). A stored
  `openpk_points` that is not a Long throws at its `getLong` (`ActionSender.java:2116`, `Cache.java:154-156`), after
  the registration: the player stays in the world without the update packets, the wake-up, the combat style or the
  friends and ignore lists (`ActionSender.java:2120-2161`).
- **Reproduction:** from source, not run live.
- **Fix:** close the session of a login whose join throws; read `openpk_points` only where OpenPK points are on.
- **fastrsc:** forces the player out at that tick's logout, what was queued for it sent first and its character saved;
  the tick and the joins behind it run on (design §2, "Implementation bugs of upstream's, fixed"): `GameServer.join`,
  `JoinContainedLiveTest`. **Found in:** `docs/unbuilt.md`, E2.

### U167. The login gear check's drop of an item that fits nowhere throws, and the item stays worn

- **Who:** a player on a world with the equipment tab (Cabbage, Coleslaw) who logs in wearing an item its max levels no
  longer meet, a battlestaff below its agility for one, with the inventory and the bank both full.
- **Upstream:** `checkEquipment2` unequips to the inventory, else the bank, and hands what is still worn to the drop
  trigger with a null inventory slot (`Player.java:1105-1111`). `Default.onDropObj` passes that `Integer` to
  `batchDrop`'s `int` parameter (`Default.java:148-154`, `DropObject.java:18`) and throws; the plugin handler logs it.
  The player is told of the level and of both full containers, and goes on wearing the item, at every login.
- **Reproduction:** from source; fastrsc threw the same way before the fix (`docs/unbuilt.md`, E1).
- **Fix:** pass a slot the drop of a worn item does not read (`DropObject.java:37-41`, `:60-77`), or unbox it safely.
- **fastrsc:** passes -1, so the item is dropped under the player as its own (design §2, "Implementation bugs of
  upstream's, fixed"): the facade's `Player.checkEquipment2`, `LoginGearCheckCabbageLiveTest`. **Found in:**
  `docs/unbuilt.md`, E1.

### U168. An expired listing's claim is the amount first listed, not what is left

- **Who:** nobody while `TIME_LIMIT` is `Integer.MAX_VALUE` seconds (`MarketItem.java:6`): no listing expires.
- **Upstream:** the expiry check adds the seller's claim of `auction.getAmount()`, the amount first listed
  (`Market.java:82-83`), though some may have been sold; a moderator's delete claims what is left
  (`ModeratorDeleteAuctionTask.java:36-39`).
- **Reproduction:** from source, not run live.
- **Fix:** claim `getAmountLeft()`.
- **fastrsc:** claims what is left (design §2, "Implementation bugs of upstream's, fixed"): `AuctionOps.remove`.
  **Found in:** `docs/auction-house.md` §7.

### U171. An auction house purchase or cancel of an item the client cannot show drops it to the ground

- **Who:** a player whose client declares a highest item id below the item's, buying or cancelling it where it would
  go to the inventory (an unstackable with room).
- **Upstream:** the item goes to the inventory (`BuyMarketItemTask.java:65-70`, `CancelMarketItemTask.java:44-52`),
  whose add drops it to the ground with "it drops to the ground!" for such a client, where the client cannot show it,
  and adds nothing past `restrict_item_id` (`Inventory.java:103-121`); the coins are paid either way.
- **Reproduction:** from source, not run live.
- **Fix:** send it to the bank when the inventory cannot take it.
- **fastrsc:** the bank, else a claim at the auctioneer, wherever the house adds an item (design §2, "Implementation
  bugs of upstream's, fixed"): `Market.holds`, `AuctionPacketsLiveTest`. **Found in:** the review of
  `docs/auction-house.md` (its §8).

### U172. An auction house sale of more than two stacks' worth wraps its count and takes more than it lists

- **Who:** a seller holding a stack of an item and more of it besides, together past 2^31-1, who lists close to all of
  it.
- **Upstream:** the sale's loop sums what it takes in an `int` (`NewMarketItemTask.java:83-103`): past 2^31-1 the sum
  wraps negative, so the stack that should be taken in part is taken whole, and the listing holds less than was taken.
- **Reproduction:** from source, not run live.
- **Fix:** sum in a `long`.
- **fastrsc:** sums in a `long` (design §2, "Implementation bugs of upstream's, fixed"): `Market.newAuction`,
  `AuctionPacketsLiveTest`. **Found in:** the review of `docs/auction-house.md` (its §7).

### U181. A bank removal takes at most the last stack and says it took all: a withdrawal past a full stack gives more than it takes

- **Who:** a player with more than 2^31-1 of an item in the bank, which then holds two stacks of it
  (`Bank.java:110-128`): coins, in practice.
- **Upstream:** the bank's removal by id takes from the item's last stack at most what that stack holds, and answers
  true (`Bank.java:148-182`). The banker's coin withdrawal counts every stack and gives the whole amount
  (`Bankers.java:366-368`), and so does the certers' exchange of all of an item from the bank (`Certer.java:295-296`).
  With one coin in the last stack, a withdrawal of 250 takes one coin and gives 250; a deposit of one coin opens the
  short stack again, and it repeats.
- **Reproduction:** from source; `CoinBankLiveTest#aWithdrawalFromTwoStacksTakesAllItGives` on fastrsc's `main`.
- **Fix:** take the rest from the stacks before the last.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the facade's `Bank.remove` takes what
  the last stack cannot from the stacks before it; `CoinBankLiveTest`. **Found in:** the second hygiene pass.

### U174. A player whose database id is 477 takes the King Black Dragon's breath behind the shield as a share of its hits

- **Who:** the account whose database id is 477, the King Black Dragon's NPC id.
- **Upstream:** the breath tests whether its victim is Elvarg or the King Black Dragon with `victim.getID()`
  (`DragonFireBreath.java:30`, `:73-76`), and a player's `getID` is its database id (`Player.java:3610-3612`). Behind
  the anti-dragon breath shield that account's damage from any dragon is a share of its hits by the dragon's id
  (`:80`, `:108-130`) in place of the draw of U[0, max] every other account gets (`:93`): 4% from the King Black
  Dragon, none from a baby blue.
- **Reproduction:** from source; `BreathVictimIdLiveTest` with the account's id set to 477.
- **Authentic:** nothing to compare: Jagex's database ids are unknown, so the match is a typo of OpenRSC's, not a quirk
  of the game (the user, 2026-11-21).
- **Fix:** test only an NPC victim's id.
- **fastrsc:** fixes it (design §2, "Implementation bugs of upstream's, fixed"): the account of id 477 is breathed on as
  every other account is; `BreathVictimIdLiveTest`. **Found in:** milestone 2's review (slice 01).

### U180. A gift to a player who has left the world is taken from the giver and given to nobody

- **Who:** a player whose gnome ball's catcher, cracker's partner or present's receiver logs out in the plugin's wait.
- **Upstream:** the gift is taken from the giver and, after a wait, added to the other player (`GnomeBall.java:63-74`,
  `ChristmasCracker.java:94-98`, `HalloweenCracker.java:141-167`, `Present.java:395-759`), whose inventory refuses an
  add once they have left the world, with nothing dropped (`Inventory.java:112-114`).
- **Reproduction:** `CrackerPartnerLeavesLiveTest` on `main`: the puller's Halloween cracker is gone, and the partner's
  share with it.
- **Fix:** make the gift only while the other player is in the world.
- **fastrsc:** fixes it (design §2): the ball is not thrown, and a cracker or a present comes back to the puller or the
  giver. A Christmas cracker's prize that goes to the puller is upstream's. **Found in:** the second hygiene pass.

### U183. Kaleb's pack of five dorm tickets is never sold: its option is tested as the sixth

- **Who:** any player at the Shilo Village hostel.
- **Upstream:** the menu offers five options, answered 0 to 4, and the code tests 0, 1, 2, 3 and 5
  (`Kaleb.java:20-61`): the pack does nothing.
- **Reproduction:** seen on fastrsc's live world, the plugin translated line for line: `KalebLiveTest` on `main`, where
  the fifth option gets no answer.
- **Authentic:** the rscplus archives show Kaleb's menu 15 times, always upstream's five options, and the fifth (answer
  4) chosen three times, each selling the pack: "Very good sir!" (or "madam"), "You purchase 5 tickets to access the
  dormitory.", 175 coins taken and five tickets given one by one, those the pack cannot hold dropped at the player's
  feet with no message (R-9557b6a2 at 0:02:32.84, client packet 66; R-fffcf7ba at 0:06:32.18, client packet 140;
  R-145b9aff at 0:09:32.62, client packet 303, three into the pack and two on the ground).
- **Fix:** test 4 (`Kaleb.java:61`); the branch it reaches then sells the pack as the recordings do.
- **fastrsc:** fixes it as the archives show (design §2): the fifth option is tested as 4, and upstream's branch sells
  the pack for 175 coins, a ticket the pack cannot hold dropped (`KalebLiveTest`). **Found in:** the second hygiene
  pass.

### U184. Glarial's amulet opens the Waterfall's statue with no runes placed: the check's loop never runs

- **Who:** any player in the Waterfall Quest.
- **Upstream:** the test of the six runes on the pillars loops `for (int y = 32; i < 34; i++)` inside the loop over `i`
  from 473 (`Waterfall_Quest.java:798-805`), so its body never runs and the statue opens whatever was placed
  (`:806-818`). The quest's reward clears the placements with the same loop (`:58-64`), so it clears none.
- **Reproduction:** seen on fastrsc's live world, the plugin translated line for line: `WaterfallStatueLiveTest` on
  `main`, where the amulet raises the ground with no rune placed, or 17 of the 18, and the reward leaves all 18.
- **Authentic:** in the rscplus archives each of the six stands 473 to 478 takes an air, a water and an earth rune, 18
  placements, and the statue opens only with all 18: "you hear a loud rumble beneath you", "the ground raises up before
  you" (R-f122eab6 at 1:40:47.26 and after). It refuses with none placed, "nothing happens" in the same tick
  (R-bf4fdb54 at 2:18:08.36, client packet 4601; R-ac9b8efe at 1:45:56.84), with 3 and with 12, "nothing happens" three
  ticks after the amulet's line (R-f122eab6 at 1:28:15.04 and 1:29:35.72), and with 17, the earth rune on 475 missing,
  where the cavern floods and washes the player over the falls (R-f122eab6 at 1:30:04.96), once in all the recordings.
  The quest's completion clears all 18 (R-ac9b8efe: completed at 1:44:47, every stand takes its runes again after).
- **Fix:** test every stand and rune, `for (int i = 473; i <= 478; i++)` and `for (int y = 32; y <= 34; y++)`, in both
  loops (`:58-64`, `:798-805`). Looping over `y` alone tests stands 473 to 477 and runes 32 and 33 only, and opens the
  statue with R-f122eab6's 17.
- **fastrsc:** fixes it as the archives show (design §2): the statue opens only with all 18 placed, and otherwise
  "nothing happens" with upstream's lines and timing; the flood seen once, whose rule one recording cannot fix, is not
  modelled (the user, 2026-11-22). The reward clears all 18 (`WaterfallStatueLiveTest`). **Found in:** the second
  hygiene pass.

### U185. With the Phoenix Gang question shown and only a grey wolf fur held, Baraek's quest and wolf fur options both sell a fur

- **Who:** a member in the Shield of Arrav's gang stages (`Baraek.java:201-204`) who holds a grey wolf fur and no fur.
- **Upstream:** the options skipped are counted from the first shown, `skip = start + 2` (`Baraek.java:38-41`), which
  is the fur's place only when the gang question is not shown; with it shown, the quest option and the wolf fur option
  both reach the fur purchase (`:50-56`, `:143-158`). The purchase's 12 coins for no fur are U179.
- **Text:** the quest option drops its full stop, "Hello I am in search of a quest", only with the grey wolf fur's
  option shown (`:43-44`); with only a fur it reads "Hello. I am in search of a quest".
- **Reproduction:** seen on fastrsc's live world, the plugin translated line for line: `BaraekLiveTest` on `main`, where
  the quest option and the wolf fur option both get "Lets have a look at it", and a fur held shows the full stop.
- **Authentic:** the rscplus archives show Baraek's menu 72 times in 18 recordings, in every state but this one, each
  option leading to the dialogue its text names (R-28f33a17, R-25812ae2, R-31895151, R-891553e7, R-ca44b588), and the
  quest option without the full stop whenever a fur option is shown, fur or grey wolf fur (R-28f33a17 at 0:02:46.62,
  server packet 663; R-31895151 at 1:02:20.26, server packet 12554). The state of this bug occurs in none.
- **Fix:** `skip = start + options.size()` before the wolf fur's option is added, its place as shown; drop the full stop
  with the fur's option too.
- **fastrsc:** fixes it (design §2): each option reaches the dialogue its text names in every state, and the quest
  option has no full stop whenever a fur option is shown (`BaraekLiveTest`). The purchase takes a fur or pays nothing
  (U179). **Found in:** the second hygiene pass.

### U186. An invitation accepted after its inviter left its clan as the last member joins the deleted clan

- **Who:** a player invited to a clan whose inviter logs out, logs in again and leaves the clan as its last member,
  all within the invitation's minute.
- **Upstream:** `accept` adds the invited to the clan its inviter's `Player` points to (`ClanInvite.java:99-108`). The
  logout clears only the member's `playerReference` (`ClanManager.java:95-104`), so the logged-out `Player` still points
  to the clan; the last member's leave deletes it from the list and the database (`Clan.java:76-77`,
  `ClanManager.java:53-56`), and the invited then joins that deleted `Clan` (`Clan.java:27-51`): told it joined and shown
  the clan's list and settings, in a clan no other player sees, no list holds and no row keeps (a lone member's join
  saves nothing, `:45-47`), gone at its logout.
- **Reproduction** (from source, not run live): A invites B, logs out, logs in, leaves the clan as its only member;
  B accepts.
- **Fix:** accept only into a clan the clan manager still holds.
- **fastrsc:** fixes it (design §2): such an invitation joins nobody, and never the clan the inviter is in since; one
  whose clan stands joins it, as upstream's. **Found in:** the social fix branch (`reviewfix-login`'s open item).

### U189. `ifnearvisnpc` takes the last NPC in view order within `radius - 1`, where Jagex's took the lowest index within a wider reach

- **Who:** any player at ten sites: the customs officer's gangplank at Karamja (`BoatFromKaramja.java:79`) and the
  customs official's at Brimhaven (`BoatFromBrimhaven.java:78`), the Digsite's panning point (`Panning.java:61`), Tourist
  Trap's jail door (`TouristTrap.java:3283`), the Watchtower's ladder (`WatchTowerObstacles.java:85`), bridge (`:342`) and
  north-west gate (`WatchTowerGateObstacles.java:77`), the gnome course's second net and pipe
  (`GnomeAgilityCourse.java:109`, `:128`), and the tutorial's chicken (`MagicInstructor.java:46`).
- **Upstream:** `ifnearvisnpc` widens its radius from 0 to `radius - 1` with no `break`, each pass overwriting its pick
  with every match, so it returns the last NPC of the id in view order, not busy, within `radius - 1` tiles
  (`Functions.java:609-627`; the varargs form `:629-649` likewise, with no id first). View order is the visible regions
  (`RegionManager.java:119-150`), each in its entries' order (`RegionManager.java:68-78`, `Region.java:34`), where a move
  puts an NPC last.
- **Authentic:** the U187 check and two passes over the archives. Each recorded pick at 47 call sites was found by the
  line its NPC speaks first, the NPCs of the id in the player's view tracked from the NPC position packets, and a scene
  left out when the player had acted on the speaker itself; a speaker moved onto the player in the same packet is
  measured from where it stood. Of 989 picks, the lowest index within 8 tiles fits 785, the nearest 391, upstream's rule
  383 of the 752 whose view order the recording fixes; within 5, 6, 7, 9 or 10 tiles the lowest index fits 632, 695,
  744, 781, 749. Line of sight is no part of it: speakers pass upstream's `checkPath` 560 times in 986 (the souless in
  their cages none of 124). No rule fits every site: the Armadyl guardians lean to the nearest, the ogre battlement and
  the Zamorak monks fit none tried. Per site, the lowest index within the site's reach against upstream's rule:

  | Site | Reach (upstream's) | Lowest index | Contested | Upstream's rule | Recordings |
  |---|---|---|---|---|---|
  | `BoatFromKaramja.java:79` | 6 (3) | 12 of 12 | 12 of 12 | 2, 3 not fixed by the recording | R-055216a8, R-37cf1b9e, R-5a613992, R-a9b00343, R-b1a71d24 and 3 more |
  | `BoatFromBrimhaven.java:78` | 8 (4) | 60 of 60 | none | 32: 28 acted 5 to 8 tiles away | R-00fc0b6c, R-085a0837, R-149c91b4, R-1e1a35c5, R-2bffabdb and 37 more |
  | `Panning.java:61` | 8 (14) | 11 of 11 | 11 of 11 | 2, 5 not fixed | R-0f44f7fa, R-1d4b3941, R-628d8d05, R-f2edada3, R-f9beb17c |
  | `TouristTrap.java:3283` | 4 (4) | 11 of 11 | 11 of 11 | 2, 9 not fixed; its two guards never move, so upstream's order is their spawn order and it takes the guard at 70,3627 | R-58245752, R-73c712cd, R-9c8c4007, R-ded04e82 |
  | `WatchTowerObstacles.java:85` | 7 (4) | 7 of 7 | 7 of 7 | 0: 6 acted 5 to 7 tiles away | R-4fadf5d5, R-60de50e3, R-822fc58e, R-c711ad9d |
  | `WatchTowerObstacles.java:342` | 4 (4) | 15 of 15 | 14 of 14 | 11, 2 not fixed | R-2a9ae823, R-60de50e3, R-7ca7bde0, R-822fc58e, R-8a8baff4 |
  | `WatchTowerGateObstacles.java:77` | 4 (4) | 36 of 36 | 36 of 36 | 19, 4 not fixed | R-05599fae, R-079fcbd1, R-35753bbb, R-47ec833f, R-60de50e3 and 7 more |
  | `GnomeAgilityCourse.java:109` | 8 (9) | 74 of 81 | 74 of 81 | 22, 11 not fixed | R-30725c06, R-a7eb090a, R-ed052ab5 |
  | `GnomeAgilityCourse.java:128` | 8 (9) | 62 of 62 | 2 of 2 | 60 | R-30725c06, R-a7eb090a, R-ed052ab5 |
  | `MagicInstructor.java:46` | 8 (9) | 10 of 10 | 5 of 5 | 6 | R-55e8a6c9, R-a8987ee4, R-b2cfe49d, R-b6f4df12, R-d4c3cf86 |

  A site is in when the lowest index fits at least 90% of its scenes and of its contested ones (two or more of the id
  within 10 tiles), it has at least 7, and upstream's rule misses one. Short of that: the souless (110 of 124), the
  gnome course's first net (73 of 82) and platform (56 of 64), Port Sarim's monks (29 of 40), the mourners (34 of 42).
- **Fix:** at those sites, the NPC of the id in view, not busy, of the lowest index within the site's reach: the
  furthest a recorded one acted from, raised to upstream's `radius - 1` where that is further, and no further than 8.
- **fastrsc:** fixes it at those ten sites, as the archives show (design §2; user, 2026-11-22, "Per site where it
  fits"): they call `lowestnearvisnpc`, beside `ifnearvisnpc`, which every other caller keeps (`LowestIndexPickLiveTest`).
  **Found in:** the U187 check of the recordings (`nearnpc`).

### U222. The cook takes the egg first and the milk last, where Jagex's took the milk first and the egg last

- **Who:** any player who completes Cook's Assistant.
- **Upstream:** the egg, the flour, then the milk (`CooksAssistant.java:88-90`).
- **Reproduction:** from source: the removals' slots.
- **Authentic:** 6 of 6 hand-ins remove the milk, the flour and the egg in that order, by their slots (R-2fa9cdaa at
  0:12:17.48, server packets 2803 to 2805; R-eee34768 at 0:01:10.78, 475 to 477).
- **Fix:** the milk, the flour, then the egg.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`CooksAssistantLiveTest`). **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

### U227. At Grip's drinks cabinet the guard is the last in view order within 9 tiles, where Jagex's was the lowest index in the player's own zone

- **Who:** any player who opens or searches Grip's cupboard in the Heroes' Quest.
- **Upstream:** the guard is `ifnearvisnpc`'s (`HerosQuest.java:655`): the last pirate guard in view order, not busy,
  within 9 tiles (`Functions.java:609-627`; U189).
- **Reproduction:** from source.
- **Authentic:** 49 recorded scenes in 15 recordings, all with 3 to 5 guards within 8 tiles. The lowest index in the
  player's own 8×8 zone, else the lowest outside it, fits 49; U189's lowest index within 8 fits 26, upstream's rule 5
  of the 29 its order can be rebuilt for, the nearest 14 (11 ties). The two first rules differ in 23 scenes, all the
  zone's (R-c99f6c49 at 0:14:29.12, server packet 3306: the only guard in the zone speaks, three of lower index outside
  it 2 to 5 tiles away; R-34c71b76 at 1:18:56.22, server packet 18502). At U189's ten sites the zone-first rule fits no
  better: worse at the customs officer (0 of 12 against 12), the digsite guide (9 of 11 against 11), the tower guard
  (5 of 7 against 7) and the north-west gate (12 of 36 against 36), one scene better at the second net (75 of 81
  against 74), the same at the other five. Overall it fits 641 of 989, where the lowest index fits 785: the zone rule
  is this site's, not Jagex's general one.
- **Fix:** at this site, the lowest index in the player's zone first.
- **fastrsc:** fixes it as the archives show (design §2), under the user's rule that the recordings lead on every finding of that comparison (`ZoneFirstPickLiveTest`): a helper beside U189's, `zonefirstnearvisnpc`, within 8 tiles, U189's
  reach rule (the furthest a recorded guard acted from, 8, against upstream's 9, capped at 8). **Found in:** the rscsundae comparison's check of the recordings (`scratch/rscsundae/content.md`).

## Open leads

Seen in the recordings, not built.

None open.

## Checked, not bugs

- **Two players taking one pot's worth of flour in a tick** (`PotFlour.java:26-76`): each walk-to rechecks the ground
  item, and the plugin unregisters it within that player's turn (content-port.md §7.7).
- **Trade, duel, bank, shop and ground-item races:** no dupe or loss beyond upstream's rules in hardening.md's scenarios
  (§2, "Not found").
- **The welcome screen's recovery test** (`ActionSender.java:1115-1116`), called a bug in the randomness audit: days since
  the last change equal days since the epoch only when the change time is 0, so it is a working "never set" test.
- **Privacy read by the other player's client kind** (`ActionSender.java:580`): each player's setting is stored in its
  own client's encoding, so reading it with that player's kind is right.
- **Family Crest gauntlets on death** (`Inventory.java:540-544`): upstream regrants them and its comment calls the
  duplicate authentic. Listed for the record.

## Citations corrected

| # | Cited in | Cited | Upstream at `273e630b6` |
|---|---|---|---|
| U11 | audit-randomness-and-time.md §1.12 | `DigsiteDigAreas.java:209` | `:208` |
| U8 | content-port.md §7.5, round three | three failed ticks unregister the player (`Server.java:668`, `:673-685`) | the logout stage clears the count every tick (`:676`, `:731-733`), so the kick never fires |
| U23 | audit-order-and-threads.md T9 | `MySqlGameLogger.java:37` (the throwing `add`) | `:37` is the capacity; the `add` is `:131` |
| U52 | protocol-layer.md §4.3 | `Payload115Generator.java:480` | `:494` (`:480` is the case label) |
| U78 | content-port.md §7.5, fourth batch | `PlayerModerator.java:1206` (the NPC made) | `:1202` (`:1206` is `setNpcAppearance`) |
| U79 | content-port.md §7.5, fourth batch | `Admins.java:2579-2580` (the throw) | `:2581`, before the null test at `:2582` |
| U80 | content-port.md §7.5, round three | `PlayerModerator.java:958` (`::becomenpc`) | `:954` (`:958` is guarded) |
| U90 | plan.md, "Reference fixes found by fastrsc" | `CaptchaGenerator.java:123`, `:175` | `:96`, `:148` (the `listFiles` calls), `:377` (fonts) |
| U29 | commit `60433ad` | `LoginRequest.java:297` (the per-IP count) | `:289` (commit `b302345` corrected it) |
| U161 | `deviations.tsv` U161, `GameServer.join`, `JoinContainedLiveTest` | the event's catch at `LoginRequest.java:154-170`, `LoginPacketHandler.java:546-566` (the reference's lines); the `openpk_points` throw caught there | `LoginRequest.java:144-158`, `LoginPacketHandler.java:552-570`; that throw is inside `sendLogin`, whose own catch takes it (`ActionSender.java:2166-2168`) |

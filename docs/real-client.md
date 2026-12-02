# A real 235 client on fastrsc

The user's decision on catalogue P4 of `docs/authentic-replays.md` §8: *"P4: test with a real 235 client."* fastrsc
writes upstream's 235 bytes, which the differential tests and the `b62470c93-rev235` corpus prove. This is the check
that Jagex's own client, as rscplus runs it, shows those bytes correctly: no desync, no wrong appearance, no client
exception, in the situations P3 and P4 are about and in an ordinary session. Every situation ran on fastrsc and on the
reference jar `b62470c93` (upstream `273e630b6` with the harness's patches, all off live), so a misbehaviour can be
told apart: the same on both is upstream's, kept by contract; a difference is fastrsc's.

**Line references** are to upstream `273e630b6`: `S/…` is `server/src/com/openrsc/server/…`.

## 0. Summary

- **The client:** rscplus, release "Latest" of 2025-02-02 (`RSCPlus/rscplus` on GitHub), which loads Jagex's own 235
  client (`rsclassic-1091943135.jar`, inside rscplus's jar) and patches it for its overlays, recorder and logging. Java
  8 on Xvfb, driven with xdotool. Its recordings decode with `tools/authentic-replays`.
- **fastrsc and the reference behaved the same in every situation tested**, but one: the 255 cap, where fastrsc's
  listed deviation does what it was made for (§6). No other difference was found that is fastrsc's (§2 lists two of
  timing).
- **An ordinary session works** on both: login, walking, chat, NPCs, combat, the bank, a shop, a trade, other players'
  and one's own appearance changes, teleports, logout and login, a crowd of 200 forming round the client and logging
  out again, the server stopping. Every server packet had upstream's 235 layout, and the client's player and NPC lists
  never disagreed with the server's counts, but at the reference's 256th player.
- **P4 is invisible to the client.** Jagex's client reads the type-5 appearance id and throws it away (§4.1); other
  players' clothes changed on screen as they changed them.
- **P3 shows once.** Upstream writes a tick's chats before its appearances (`S/GameStateUpdater.java:722`, :831), so a
  player who comes into view and speaks in the same tick speaks before the client has a name for them: the chat line
  has no name. Seen twice in one fastrsc session (§4.2); upstream's bytes, so the reference's too. fastrsc now sends
  an authentic client every appearance first, as Jagex's server did (design §2, U103; §5.5).
- **Three upstream bugs a 235 client sees**, the same on both servers (§5):
  1. **The client crashes on a player update over 5,000 bytes**, its packet buffer. Upstream sends one whenever some
     150 or more players need an appearance in one tick: logging in or teleporting into a crowd of 200, closing the
     appearance screen in one, a reconnect. The client stops with `error_game_crash` and must be restarted, and it
     crashes again at its next login if its player still stands in the crowd. No recording of Jagex's servers holds
     one (the largest of 1.4 million is 4,991 bytes), and where a login brought a crowd into view and the session went
     on, Jagex's server sent its appearances over several ticks.
  2. **Names become one letter.** In a packet of 65 or more appearances upstream sends every other player's second
     name as its first character (`S/GameStateUpdater.java:849-853`), and the client keeps it: rscplus's name labels
     read "w" for every crowd player. Jagex's own chat lines and menus use the first name, which stays whole.
  3. **Every moving or fighting player is removed and added again each tick** (`S/GameStateUpdater.java:399-407`),
     with its whole appearance resent, which is what fills the updates of 1 and 2: in an idle crowd of 200 shuffling
     about one tile, up to 120 entries a tick, nearly all appearances, and 4,092 bytes, 82% of the client's buffer; with
     255 in view, 137 entries and 4,652 bytes.
- **The 255 cap** (§6): with a crowd of 300 standing still, the reference's view took a 256th player, then one more
  each tick; its 8-bit count went out as 0, 1, 2, …, and both clients lost the crowd: Watch drew its camera on a river
  bank, ghosts labelled with its own name, and a combat box. fastrsc's view stopped at 255 and the crowd stayed on
  screen: the deviation design §2 lists does what it was made for.
- **The fix, built** (§5.4; design §2, decided by the user): fastrsc keeps each player update within the client's 5,000
  bytes, sends the appearances that do not fit in the next ticks, as Jagex's server spread them, and sends full names.
  Run again (`runs/updcap/`), the logins, the teleports into 200 and 255 and the appearance screen closed in the crowd
  no longer crash the client, and its labels read whole names. §5.1 and §5.2 are upstream's, the reference's still.
- **Not tested:** §7.

## 1. How it ran

### 1.1 The client

| | |
|---|---|
| rscplus | `rscplus.jar` of GitHub release "Latest" (2025-02-02, "RSCPlus v20250202.060000" on its login screen), sha256 `1f4f6ab9a8e62953…`, in `~/projects/openrsc/fastrsc-data/real-client/rscplus-Latest-20250202/`; its source, read only, at `1852579` beside it in `rscplus-src/` |
| Jagex's client | `assets/rsclassic-1091943135.jar` inside rscplus's jar: the obfuscated 235 client, loaded by rscplus's class loader and patched by `JClassPatcher` |
| Java | `adoptopenjdk-8.0.492+9`, `-Xmx512m`, `JAVA_TOOL_OPTIONS` unset |
| Display | `Xvfb :93 -screen 0 2200x1600x24 -nolisten tcp -extension GLX`; two clients side by side at rscplus's 2x scaling (1024x692 each) |

Each client runs from a portable run directory (`tools/real-client/setup-client.sh`): a copy of the jar, a `config.ini`
and one world file. The download itself is never run or written to. The config turns off the update check, records
every session, logs every exception the Jagex client catches (`exception_handler=true`), shows player names over heads
(`show_playerinfo`) and hides roofs. The world file points at `127.0.0.1` and the run's port, members (`servertype=1`),
with the login key.

**The login key.** A world takes its RSA pair from its data root, `client.pem` and `server.pem`, for every client family
alike, as upstream does (`S/net/rsc/Crypto.java:89-119`; fastrsc's `login/RsaKeys`); a 235 client must be built for
that pair. The runs use the bench's data root `data-roots/ecd3a7f13cdd2e84`, whose pair is the reference's committed
`dev-keys`, which a live fastrsc boot refuses; so the bench's own root (`<out>/root`, which it assembles with
`DataRootTool`, docs/deploy.md) holds a fresh 512-bit pair, which `run.sh` makes beside it in `<out>/root-pair` before the
bench starts (`RsaKeyTool generate`). `setup-client.sh` writes its modulus and exponent
into the world file as `rsa_pub_key` and `rsa_exponent`, which rscplus puts into the client in place of Jagex's key.

Nothing reaches another host: the world is the only one configured, world subscriptions and population checks are
off, and the update check is off.

### 1.2 The server and the crowd

The load bench (`docs/performance.md`) boots the world, seeds the accounts and logs the crowd in. Three options were
added for real clients (`load/…/Bench.java`):

- `--guests <name>,…`: accounts seeded as admins (group 1) at `--guest-at x,y` or the first player's start, password
  `password1`, never logged in by the bench. The rscplus clients log in as `rcwatch` and `rcactor`.
- `--hold-file <file>`: once every client is in, the bench holds the crowd until the file exists, then logs it out and
  stops the server.
- `--still-file <file>`: while it holds, once the file exists, the crowd stands where it is, sending only its
  heartbeat.

`tools/real-client/run.sh fastrsc|reference <players> <out dir> [port]` runs it: stock `uranium.conf`, the idle mix
(`--mix idle=100 --crowding 8`, so the crowd stands about one townsman's tile, (212, 441) in Edgeville, where the
guests start too, and chats), 5 logins a second, port 29320 (outside the box's ephemeral range and the perf benches'
43300s). fastrsc is `server/build/libs/fastrsc-server.jar` of this branch (`main` at `7552077` plus the tooling) as a
deployment on embedded Postgres; the reference is `fastrsc-corpus/jars/b62470c93.jar` on MariaDB with upstream's
schema, as `docs/persistence-bench.md` runs it. The clients start first and log in during the bench's idle window,
before the crowd: §5.1 is why.

### 1.3 The session

`tools/real-client/session.sh` holds each step; `tools/real-client/sequence.sh small|crowd|cap fastrsc|reference <out>`
runs a whole session. Windows are found by title (`RSCPlus (<world>…)`), clicks are in the 512x346 game's coordinates,
and the keyboard goes to the window under the pointer. A moving NPC is found by colour in a screenshot
(`find.py`: the general store's assistants wear the only (234, 234, 234) in the shop). The clients are "Watch"
(`rcwatch`), whose screen is shot after each step, and "Actor" (`rcactor`).

| Sequence | Crowd | Steps |
|---|---|---|
| `small` | 20 | login, the crowd logging in, chat, five capes put on in turn and one taken off (seen by the other client), one's own appearance screen, the bank (`::quickbank`, one withdrawal), a Man spawned and fought, the general store (talk, buy), a trade, a plate body and cape on and off beside the other client, a teleport to Varrock and back, a teleport out, logout, login, a teleport back in, the crowd's logouts, the server's stop |
| `crowd` | 200 | login, the crowd forming round both clients, chat and capes in it, combat beside it; then one client's appearance screen in the crowd, its login in the crowd, and a teleport into the crowd from out of view; the crowd's logouts, the server's stop |
| `cap` | 300 | login, the crowd forming past 255 in view, then standing still, a teleport out and back in, the crowd's logouts, the server's stop |

Before the scripted sequences, four sessions were played step by step with the same tools: a 20-player one on
fastrsc (`smoke`), two 200-player ones on fastrsc (`fastrsc-200-explore`, `-explore2`), and one on the reference that
logged in into a crowd still forming (`reference-crowd-latelogin`).

### 1.4 The evidence

- **Screenshots**, per step: the watching client's window (`<step>.png`) and the whole display (`<step>-both.png`).
- **The client's log** (`clients/<role>/stdout.log`, earlier ones of a restarted client `stdout-<n>.log`): rscplus's
  own lines, the game's chat and messages, and every exception the client caught, with the catching method.
  `tools/real-client/client-log.py` groups them and picks out logins, crashes and disconnects. The client's packet
  handler is `client.b(IBI)V`: a packet it cannot read is caught there, reported and ends the session. A packet
  longer than its 5,000-byte buffer fails earlier, in the socket read: "`ArrayIndexOutOfBoundsException: length ==
  6742 off == 0 buffer length == 5000`", then `error_game_crash`.
- **What the client received:** rscplus's recording (`clients/<role>/replay/<user>/<date>/`), the bytes the client
  read and wrote. A packet the client failed to read is not in it. `fastrsc.tools.authentic.RealClient <replay dir>`
  (`:authentic-replays`) checks every server packet against upstream's 235 layout, follows the player and NPC lists as
  the client keeps them (each SEND_PLAYER_COORDS' count must be the last one's less the removed plus the added), and
  reports the player updates' sizes, type order, appearance ids, one-letter names, and chats from players the client
  has no name for. `RealClient --jagex` reads the same shapes from every recording of Jagex's servers.
  `tools/real-client/analyse.sh <out dir>` runs `RealClient` and `client-log.py` over a run into `analysis.txt`.
- **The server's side:** the bench's `bench.log`, the world's log (fastrsc `logs-Uranium1/`, the reference `refroot/`)
  and the flight recording.

The runs are kept in `~/projects/openrsc/fastrsc-data/real-client/runs/<run>/`: screenshots, client logs,
recordings, `analysis.txt` and `bench.log`.

## 2. Results

| Situation | Sequence | fastrsc | reference |
|---|---|---|---|
| Login, walking, the welcome box | all | works | works |
| Chat, both ways; the crowd's chat | small, crowd, cap | works | works |
| Another player's capes, plate body: on and off | small, crowd | drawn as changed | drawn as changed |
| One's own appearance screen, out of a crowd | small | works | works |
| A Man spawned and fought to its death | small, crowd | works | works |
| The bank: open, withdraw | small | works | works |
| The general store: talk, buy | small | works | works |
| A trade, both screens | small | works | works |
| Teleports out of view and back, out of a crowd | small | works | works |
| Logout and login, out of a crowd | small | works | works |
| A crowd of 200 forming round the client | crowd | works; second names one letter (§5.2), whole since §5.4 | the same |
| Login, a teleport in, the appearance screen closed, with 150 or more players in view | crowd, cap | the client crashed (§5.1); works since §5.4 | the client crashes (§5.1) |
| 300 players in range, standing still | cap | the view holds 255; the crowd stays on screen | the view grows past 255 and the count wraps; the client loses the crowd (§6) |
| The crowd's logouts | all | works | works |
| The server stopping | all | "Lost connection" | "Lost connection" |

Per recording (`analysis.txt` of each run): the server packets with upstream's exact 235 layout; the
SEND_PLAYER_COORDS whose count disagreed with the client's list; the largest player update of those the client read (a
crashing one is not recorded); and each crash, the update's size from the client's exception.

| Run | Server | Client | Server packets, exact layout | List disagreements | Largest update read, bytes (most entries in one) | Crashes, bytes |
|---|---|---|---|---|---|---|
| `small` | fastrsc | Watch | 1,075 of 1,075 | 0 | 826 (22) | none |
| | | Actor | 1,061 of 1,061, 2 sessions | 0 | 826 (22) | none |
| `small` | reference | Watch | 1,065 of 1,065 | 0 | 826 (22) | none |
| | | Actor | 1,051 of 1,051, 2 sessions | 0 | 826 (22) | none |
| `crowd` | fastrsc | Watch | 1,017 of 1,017 | 0 | 3,981 (117) | none |
| | | Actor | 710 of 710, 3 sessions | 0 | 3,981 (117) | 5,663 appearance screen; 6,971 login; 6,873 teleport in |
| `crowd` | reference | Watch | 952 of 952 | 0 | 3,980 (116) | none |
| | | Actor | 657 of 657, 3 sessions | 0 | 3,980 (116) | 5,621 appearance screen; 6,971 login; 6,971 login |
| `cap` | fastrsc | Watch | 820 of 820 | 0 | 4,462 (131) | none |
| | | Actor | 745 of 745 | 0 | 4,462 (131) | 8,882 teleport in among 255 |
| `cap` | reference | Watch | 817 of 878 | 80 | 4,619 (138) | none |
| | | Actor | 753 of 804 | 52 | 4,619 (138) | 8,877 teleport in among 255 |
| `cap-moving` | fastrsc | Watch | 720 of 720 | 0 | 4,652 (137) | none |
| | | Actor | 624 of 624 | 0 | 4,475 (132) | 8,936 teleport in among 255 |
| `cap-moving` | reference | Watch | 755 of 758 | 4 | 4,638 (136) | none |
| | | Actor | 651 of 651 | 0 | 4,612 (136) | 8,906 teleport in among 255 |
| `smoke` | fastrsc | both, 4 sessions | 6,703 of 6,703 | 0 | 826 (22) | none |
| `fastrsc-200-explore` | fastrsc | both, 4 sessions | 2,925 of 2,925 | 0 | 3,977 (118) | 6,742 teleport in; 6,730 and 6,764 login; 6,140 reconnect |
| `fastrsc-200-explore2` | fastrsc | both, 4 sessions | 4,176 of 4,176 | 0 | 4,092 (120) | 6,592 appearance screen; 6,971 login; 5,652 teleport back in |
| `reference-crowd-latelogin` | reference | Watch | 14 of 14 | 0 | none read | 6,270 login into the forming crowd |

The reference's `cap` packets that miss upstream's layout are SEND_PLAYER_COORDS read with the wrapped count (§6).
The reference's `crowd` sequence has no teleport into the crowd: moving its logged-out player out of view failed on the
first try (the JDBC driver, since fixed in `Relocate.java`), so its third login was again in the crowd. The `cap`
sequences cover the teleport in on both.

Besides each crash's own stack (`da.a`, `b.a`, `client.K`, `client.J`, `client.e`) and, at the server's stop, the
writer's broken pipe (`b.a(IZ)V`), every client's log holds the same caught exceptions on both servers, before login
as after: `k.b(IIIII)V`, `e.a(IBLjava/lang/String;)V`, `client.b(BLjava/lang/String;Ljava/lang/String;)V`, `c.run()V`
and `sa.a(…)` (no sound device on Xvfb). None was in the packet handler.

**Gaps in fastrsc** the tooling hit, not the client: `::cycleclothing` (`Player.toggleDenyAllLogoutRequests`) and
the offline `::tele <player> x y` (`GameDatabase.updatePlayerLocation`) were refused, logged and contained (design §2's
"not built" refusal) when this ran; both are built since. `Relocate.java` moves an offline character in the database.

**Differences that are not fastrsc's:**

- The crowd's logouts: the reference's view emptied over about 8 s, some 20 players a tick, fastrsc's in one tick.
  Upstream removes a player when its save finishes on the login thread; fastrsc lands the removal on a tick boundary
  (design §2's table of timing). The client drew both.
- The general store: buying a pot took its stock from 3 to 2 on both, the same bytes; on the reference a restock came
  a tick later. The restock timer runs from the world's start (`S/plugins/handler/PluginHandler.java:112`,
  `S/event/custom/ShopRestockEvent.java:13`), so where it falls against a purchase differs from run to run.
- The Man's drop differed, as any roll does between runs.

**The client's own:** the 235 client draws no bank for some seconds after a fight. The bank is open on the server
(SEND_BANK_OPEN, the same bytes on both), and a click meant for it lands on the scene, walks, and so closes it. The
first `small` runs banked straight after the fight and failed so on both servers (`*-small-bank-after-fight`); the
sequence now banks first. In `bank-probe`, a bank opened just after a fight was not drawn 2 s later and was 25 s
later, with no other command between.

## 3. Screenshots

Under `~/projects/openrsc/fastrsc-data/real-client/runs/`; side by side, fastrsc left, the reference right:

- `evidence/e1-crowd-200-one-letter-names.png`: the `crowd` sequences after chat in the crowd. Every crowd player's
  rscplus label reads "w"; Jagex's chat lines read "w1p152: Trade me"; the two clients' lines carry the admin crown.
- `evidence/e2-crash-frozen-client.png`: two crashed clients. fastrsc, Actor teleported into the crowd: the screen
  frozen as it stood when the update came. The reference, Watch logged in among the crowd: the welcome box reads
  "Welcome to RuneScape null", the client taking its own name from its own appearance, which was in the update it
  could not read.
- `evidence/e3-fastrsc-small-crowd-session.png`: the `smoke` session's steps on fastrsc.
- `evidence/e4-cap-crowd-standing-still.png`: the `cap` sequences, Watch's screen with the crowd of 300 formed, and 15 s
  after it stood still. fastrsc's crowd stands as it was (names whole for players added in small updates since);
  the reference's has gone, the camera on a river bank, seven "rcwatch" labels in a column, the combat box up.
- `evidence/e5-small-session.png`: the `small` sequences' steps on both servers.
- Per run, `<run>/shots/`: every step's screenshot, named by step (`04-chat`, `05-cape-<slot>`,
  `06c-appearance-accepted`, `08b-fight`, `09b-withdrawn`, `10c-bought`, `11f-done`, `12c-teleported-in`,
  `04-still-<n>`, `14-logouts-<n>`, …).

## 4. P3 and P4

### 4.1 P4: the appearance id

Upstream writes the viewer's own appearance id in every type-5 entry (`S/GameStateUpdater.java:844`). Jagex's client
does not use it. Its packet handler, `client.b(IBI)V`, reads a type-5 entry as a two-byte read (`tb.f(255)`, which
advances two bytes and returns them as an unsigned short) whose result it pops, then the two names into the player's
`ta.c` and `ta.C`, the worn sprites, the colours and the level; the player not known, it reads and drops the same
fields (`javap -c` of `client.class`, offsets 3034-3144 of that method). Nothing else reads the id.

The recordings agree: every update of two or more appearances carried one id, the viewer's, on both servers, and the
clients drew each other's capes, plate bodies and colour changes as they were made (§3).

### 4.2 P3: the update order

The order matters to the client only where one packet holds two entries for one player that depend on each other.
Upstream's order puts a chat (type 1) before an appearance (type 5). When a player comes into view and speaks in the
same tick, the client is handed the chat before it has the player's name, and shows the line with no name: rscplus
logged "`(CHAT) Selling lobsters`" with no sender, twice in one fastrsc session (`fastrsc-200-explore2`, Watch's third
session, at 43.54 s and 54.88 s), at the two moments `RealClient` finds a chat from a player whose first appearance
came later in the same packet. These are upstream's bytes; the reference shares them by contract. Jagex's servers
wrote updates as they arose, so an appearance on coming into view would ordinarily come first.

Every packet of every session was in upstream's type order on both servers; no other effect of the order was seen.

## 5. Upstream bugs a 235 client sees

### 5.1 Player updates over 5,000 bytes crash the client

The 235 client reads each packet into a 5,000-byte buffer. A longer one throws in the socket read (`da.F` under `b.M`:
"`length == 6971 off == 0 buffer length == 5000`"); the client reports `error_game_crash` and stops drawing and
reading. Its window stays as it was, and it must be restarted.

Upstream writes every appearance a tick needs into one SEND_UPDATE_PLAYERS (`S/GameStateUpdater.java:831-833`) with no
bound; the only nod to the limit is the one-letter names of §5.2 (":852: will save bytes towards the 5000 allowed").
With one-letter second names an appearance takes about 34 bytes, so some 146 appearances fill the buffer. A tick needs
that many when that many players come into view at once or have their appearance resent:

| Situation | In view | fastrsc | reference |
|---|---|---|---|
| Login among the crowd | 200 | 6,971 (twice); 6,730, 6,764 | 6,971 (twice); 6,270 while the crowd formed |
| Teleport into the crowd from out of view | 200 | 6,742; 6,873 | not run |
| Teleport into the crowd from out of view | 255 | 8,936; 8,882 | 8,906; 8,877 |
| Teleport back into the crowd from Varrock | 200 | 5,652 | not run |
| Closing one's appearance screen in the crowd | 200 | 6,592; 5,663 | 5,621 |
| Reconnecting after the display froze for 2.5 minutes | 200 | 6,140 | not run |

The login among the full crowd of 200 was 6,971 bytes on both servers: the crowds are seeded alike, and the sizes
match. While the appearance screen is open upstream sends a 235 client only a keepalive
(`S/GameStateUpdater.java:63-65`), so the first update after it holds what changed meanwhile.

A crashed player stays in the world, so the next login, in the same place, crashes again; the runs move the logged-out
character out of view first (`Relocate.java`). This is why `run.sh` starts the clients first and logs them in before
the crowd: logged in, a client takes the crowd as it comes, a few players a tick.

Steady ticks come close too. Standing in a crowd of 200, the largest update read was 4,092 bytes (82% of the buffer);
with 255 in view, 4,652 (93%). A crowd that moves more than the bench's idle one would crash a client that does
nothing at all.

**Jagex's servers** (`RealClient --jagex` over the 10,034 recordings of `docs/authentic-replays.md`, 1,406,463 player
updates): none of the recorded updates is over 5,000 bytes. The largest is 4,991 bytes with 115 appearances; 58 are
over 4,000. A recording cannot hold a packet its client failed to read, though, and crowded logins are where one
would be. A SEND_PLAYER_COORDS added up to 239 players at once; 40 added 120 or more, all from RSC's last two days, 5
and 6 August 2018 (by their folders' dates, or "last day"):

- 5 sessions went on normally, the crowd's appearances arriving over two or more ticks: 147 players added, then
  updates of 105 and 41 appearances; 143: 105, 40; 143: 103, 41; 133: 109, 24, 26, 17, 11, …; 133: 105, 28.
- In the other 35 the recording holds the login's packets, the player list and at most one update (97 to 115
  appearances, 4,208 to 4,991 bytes), then nothing; where the recording goes on, the client logs in again about 20 s
  later, again and again. Their contributors describe lag and failed logins.

So Jagex's server held a crowd's appearances back and sent them over several ticks, never more than 115 in an update
that was recorded; whether it also sent packets the client could not read, in those last-day crowds, is not known.

### 5.2 One-letter names

A type-5 entry carries two names. In a packet of 65 or more appearances upstream sends every player's second name but
the viewer's own as its first character (`S/GameStateUpdater.java:849-853`); fastrsc does the same
(`protocol/rev235/ViewGenerator.java:148`, :167). The client stores it as the player's second name, `ta.C`, until an
appearance for that player arrives in a smaller packet. Jagex's client shows the first name, `ta.c`, in chat lines and
menus, which stay whole ("w1p131 (level-40): Duel with"); rscplus's labels over heads and its chat log use the second,
which read "w" (§3, `e1`). The client also tests a chat's sender against the ignore list by the second name
(`client.b(IBI)V` offsets 2773-2823), but upstream drops an ignored player's chat before sending it
(`S/GameStateUpdater.java:645-649`), so that showed nothing.

In the crowd sequences, Watch's updates held 13,575 one-letter names of 19,223 entries on fastrsc and 12,810 of 18,026
on the reference; 164 and 152 updates had 65 or more appearances.

### 5.3 Movers added again every tick

Upstream removes from a viewer's list every player that moved, fights or teleported this tick
(`S/GameStateUpdater.java:399-407`), forgets the appearance id it knew for them (:407), and adds them again in the same
pass (:426-449); the appearance pass then sends each again whole, its id being unknown (:663-664). Jagex's servers sent
a moving player's step in its position bits and nothing else: 99.9% of their player updates are under 500 bytes. The
bench's idle crowd shuffles about its tile, and in the `cap` sequences about 100 of the 255 in view left the view and
came back every tick. The steady ticks of the crowd of 200 carried up to 117 entries (3,981 bytes), nearly all
appearances, on both servers, and with 255 in view up to 137. fastrsc does the same (`view/ViewUpdater.java:223`).

### 5.4 The fix: every update within the buffer, with full names

Built on branch `updcap` (design §2, "A player update fits the client's buffer, with full names"; `docs/upstream-bugs.md`
U101 and U102). Each SEND_UPDATE_PLAYERS stays within the client's buffer: 5,000 bytes, opcode and payload, for every
authentic family, 30,000 for the custom client. Once an appearance would pass it, the rest wait for the next update, in
which they go first, in their order; the viewer's own appearance and the first one of a player who speaks or shows a
bubble that tick never wait, so no line is nameless for it, and the tick's chats, bubbles and hits that would pass the
buffer go in a further packet of the same tick. A waiting player is in the client's list but not yet drawn. Every second
name is whole.

The `crowd` and `cap` sequences again on fastrsc at `539b9e8` (`runs/updcap/crowd`, `runs/updcap/cap`; `run.sh` with the
fresh login pair of §1.1):

| Run | Client | Server packets, exact layout | List disagreements | Largest update, bytes (most entries in one) | Over 5,000 | One-letter names | Nameless chats | Crashes |
|---|---|---|---|---|---|---|---|---|
| `crowd` | Watch | 1,018 of 1,018 | 0 | 4,590 (119) | 0 | 0 of 19,098 appearances | 0 | none |
| | Actor, in the crowd: the appearance screen closed | 628 of 628 | 0 | 4,998 (130) | 0 | 0 of 13,126 | 0 | none |
| | Actor, logged in among 200 | 57 of 57 | 0 | 4,994 (128) | 0 | 0 of 1,354 | 0 | none |
| | Actor, logged in out of view, teleported into 200 | 154 of 154 | 0 | 4,995 (129) | 0 | 0 of 1,090 | 0 | none |
| `cap` | Watch, 255 in view | 824 of 824 | 0 | 4,983 (130) | 0 | 0 of 14,247 | 0 | none |
| | Actor, teleported into 255 | 824 of 824 | 0 | 4,994 (130) | 0 | 0 of 14,502 | 0 | none |

- **No crash.** Each client's log holds only the caught exceptions every session has (§2), none in the packet handler;
  where the earlier runs crashed at 5,621 to 8,936 bytes, the largest update was 4,998.
- **Spread over ticks.** The login among 200 added 201 players at once and sent their appearances over the next updates,
  128 at most in one, as Jagex's servers did (§5.1).
- **Names.** Labels over heads read every crowd player's whole name (`crowd/shots/04-chat.png`).
- **Order.** 381 updates are out of upstream's type order, every one by the narrow placement of a new speaker's
  appearance ahead of the chats that `updcap` had: `runs/updcap/order-check.txt`, `RealClient` with one check added
  (`order-check-RealClient.java.txt` beside it). Every appearance goes first now (§5.5).
- The first try of these runs used the data root's pair and every login was refused (response 3): `runs/updcap/stale-key/`.

### 5.5 Every appearance first, and 251 in view

Built on branch `appfirst` (design §2, "Every appearance first to an authentic client" and "At most 251 players in an
authentic client's view, 255 in the custom client's"; `docs/upstream-bugs.md` U103 and U45). The `crowd` and `cap`
sequences again on fastrsc at `83ec3f2` (`runs/appfirst/crowd`, `runs/appfirst/cap`). `RealClient` now also counts the
player updates in which an appearance follows another entry.

| Run | Client | Server packets, exact layout | List disagreements | Most in view | Largest update, bytes (most entries in one) | An appearance after another entry | Nameless chats |
|---|---|---|---|---|---|---|---|
| `crowd` | Watch | 990 of 990 | 0 | 201 | 4,516 (117) | 0 of 277 updates | 0 |
| | Actor, in the crowd: the appearance screen closed | 620 of 620 | 0 | 201 | 4,972 (128) | 0 of 172 | 0 |
| | Actor, logged in among 200 | 60 of 60 | 0 | 201 | 4,994 (128) | 0 of 14 | 0 |
| | Actor, logged in out of view, teleported into 200 | 150 of 150 | 0 | 197 | 4,998 (129) | 0 of 13 | 0 |
| `cap` | Watch, 251 in view | 815 of 815 | 0 | 251 | 4,937 (128) | 0 of 176 | 0 |
| | Actor, teleported into 251 | 814 of 814 | 0 | 251 | 4,962 (128) | 0 of 176 | 0 |

- **Order.** Every update that holds both an appearance and another entry, 554 of them, has all its appearances
  first, and its chats, and in two the one hit, after them. The 235 client read each as it reads Jagex's.
- **251.** In the still crowd of 300 the view held 251, every count agreeing with the client's list; the crowd stood
  on screen with every name (`cap/shots/04-still-*`). Actor's teleport into it took 251 in one tick.
- **No crash.** The clients' logs hold the same caught exceptions as `updcap`'s runs, in the same counts (§2).

## 6. The 255 cap

Design §2 lists it: upstream adds a player to the view and only then tests `size() >= 255`
(`S/GameStateUpdater.java:445-447`), so a full view takes a 256th, and the count, 8 bits (:394), goes out as 0; fastrsc
tests first and leaves the 256th out until there is room (`view/ViewUpdater.java:243-247`).

A view only takes a 256th in a tick in which none of its 255 leave it, so the `cap` sequence has the crowd of 300
stand still once formed (`--still-file`); while it shuffles, about 100 of the 255 leave and come back every tick and
the view never passes 255 on either server.

- **Reference.** In the first still tick the view took a 256th player, and the next SEND_PLAYER_COORDS said 0. Then
  one more each tick: the count went 1, 2, 3, … 45, the server's view holding 301 (the crowd and the other client).
  The client read the first packet's 256 entries' bits as new players: `RealClient`, reading as the client does,
  finds a list of 11 players built from those bits, and every packet after it disagreeing with the client's list: 80
  of Watch's, 52 of Actor's. 61 and 51 of the packets do not even fit the layout read that way. On screen
  (`reference-cap/shots/04-still-*`) Watch's crowd vanished; its camera jumped to a river bank; a column of seven
  "rcwatch" labels hung in the air; the combat style box came up as though it fought. Actor's crowd
  vanished too. Neither client caught an exception; the desync lasted until the crowd logged out.
- **fastrsc.** The view held 255 while the crowd stood still, 0 leaving and 0 coming each tick; the 46 others in range
  were not shown. Every packet had the exact layout, no count disagreed, and the crowd stood on screen as it had
  formed (`fastrsc-cap/shots/04-still-*`). When Actor teleported out, one waiting player took its place; when it
  came back, it waited in turn.

The first `cap` runs, before `--still-file` (`reference-cap-moving`, `fastrsc-cap-moving`), wrapped once on the
reference, in the one tick the crowd stood still on its release, and never on fastrsc.

An authentic client's view now holds 251, as Jagex's servers held it (design §2, U45); the same sequence held 251 with
nothing out of step (§5.5).

Actor's teleport back into the 255 crashed it on both (§5.1), 8,877 bytes on the reference and 8,882 on fastrsc.

## 7. Not tested

- Projectiles and spells (update types 3 and 4), action bubbles (type 0), the hit splats of player against player.
- Duels, the wilderness, player killing, death and respawn.
- Private messages, friends and ignore lists, the quest chat (type 6).
- The WebSocket transport (rscplus speaks TCP only), clients other than 235, APOS.
- Registration and account recovery: the accounts were seeded.
- Long sessions: the longest ran 7.5 minutes. The client logs itself out after about 5 idle minutes (its own LOGOUT
  packet, as Jagex's did), which the sequences avoid by acting.
- Crowds that move more than the idle mix: §5.1's steady-tick margin was not pushed.

## 8. Re-running it

Builds: `./gradlew :server:fatJar :load:fatJar :authentic-replays:classes` (through
`flock /tmp/headless-bot-java-build.lock`).
rscplus's jar and an Xvfb, then a sequence, then its analysis:

```sh
Xvfb :93 -screen 0 2200x1600x24 -nolisten tcp -extension GLX &
export DISPLAY=:93
tools/real-client/sequence.sh small fastrsc <out>        # or crowd, cap; or reference
tools/real-client/analyse.sh <out>
```

`setup-client.sh` takes the jar from `~/projects/openrsc/fastrsc-data/real-client/rscplus-Latest-20250202/`
(`RSCPLUS_JAR` names another) and JDK 8 from asdf (`JAVA8`). A single step:
`SHOTS=<out>/shots tools/real-client/session.sh <step>`; the session ends with `touch <out>/release`. The Jagex
comparison: `RealClient --jagex [archive root]` (its last run: `evidence/jagex-crowds.txt`).

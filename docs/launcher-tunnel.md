# fastrsc: the launcher's tunnel

A design, built: the server side (§6, §11) and the launcher's (§12). The launcher becomes a local server that every game client and bot connects to, unmodified, with
its own protocol, and that carries them all to the worlds over the bot transport (`docs/bot-transport.md`). It
overrides parts of `docs/launcher.md` and `docs/bot-transport.md`, listed in §9.

## 1. Decisions (the user's, 2026-12-03 to 2026-12-04)

- **The launcher is the only way in.** The worlds take only the bot transport's links, compressed and batched; every
  client reaches them through a launcher. Anyone's client of any protocol fastrsc supports, a custom bot included, runs
  unmodified against the launcher.
- **One local port per realm.** A port's realm is fixed; the launcher listens on one for each realm it offers (two now,
  four at most). No port per world.
- **The launcher chooses the world,** from a file per character, a world for each realm, that anything may write (§3). Clients change world by
  logging out, setting the world, and logging in.
- **One link per JVM.** The world list names each world's JVM; the launcher opens a link to a JVM when a login first
  needs one, and carries every world of that JVM on it (§6).
- **The link is signed in once, as the user,** by the launcher's session token. It opens any of the user's characters.
  No secret per character.
- **The launcher ends each client's protocol up to the login,** and checks the machine token as the client's password
  (§4). After the login a channel carries the client's own family, without RSA or ISAAC: no packet translation. The
  server picks the family's decoder, generators and `ClientProfile` by the version the open names, as now.
- **A machine token,** static per machine, guards the local ports and the HTTP API (§5).
- **Every GUI client shows a Worlds button** on its login screen: the Java client, IdleRSC, rsc-c, APOS (by its
  patcher) and the browser client (§8).
- **Old launchers are refused** (`ERROR 2`, unsupported protocol). There is no installed base to keep.

## 2. Overview

```
 Java client ──┐  127.0.0.1:<Kimchi port>       launcher                       Cloudflare
 IdleRSC ──────┤  (any family, any password  ┌──────────────────────┐
 a custom bot ─┘   = the machine token)      │ per realm: a port     │  one link per JVM, signed in once,
                                             │ per family: the login │──── zstd, batched ────▶ Kimchi's JVM
 APOS ─────────┐  127.0.0.1:<Radium port>    │ per character: a file │──── zstd, batched ────▶ Radium's JVM
 Plutonium ────┘                             │ HTTP: worlds, files   │
                                             └──────────────────────┘
```

At start the launcher updates itself, signs in (the device code, `docs/launcher.md` §4.3), and reads the realms, their
worlds, each world's JVM and population, and the user's characters from the website's API, polling them while it runs.

## 3. Characters and worlds

- **A file per character,** `~/FastRSC/characters/<name>.properties` (beside the clients' folders, so the Flatpak and
  any script reach it), written by the launcher for each character it finds that
  has none: a world for each realm (`kimchi.world=`, `radium.world=`), each the world's number or `default`. A
  port fixes the realm, so a login reads its realm's line, and nothing in the file can disagree with the port. A new
  file says `default` for every realm.
- **`default` is the launcher's choice,** so a later release can change what it means for every file that says it:
  for now the busiest world that is not full.
- **A login reads the file** at that moment. The HTTP API writes it (§7); so may a script, a bot or an editor. A
  login on a connection upgraded by `POST /play` goes to the world it named instead, and writes it once the login is in.
- **A character not the user's** is refused as the family's "invalid username or password".
- **Online in one place.** A character exists in every realm and is online in one world of one realm at most. The
  worlds enforce it, as today; the launcher only chooses where a login goes.

### 3.1 The launcher's window

The files' editor, its layout the user's (approved 2026-12-04):

```
┌ FastRSC ──────────────────────────────────── Wren ▾ ┐
│ [ Kimchi ]  [ Radium ]                               │
│                                                      │
│  Character      World               Online           │
│  Wren           [ Default (2) ▾ ]   world 2          │
│  Bob the Bot    [ 3           ▾ ]   —                │
│  Alice          [ Default (2) ▾ ]   —                │
│                                                      │
│  Client [ IdleRSC ▾ ]  [ Folder ]          [ Play ]  │
└──────────────────────────────────────────────────────┘
```

- **A tab per realm,** the characters under it, each with its world for that realm and where it is online now.
- **The world list:** `Default (n)`, n the world it picks now, then each world with its population, a full one
  marked. A choice writes the file at once; a file changed outside shows at once.
- **Play** starts the client for the selected character, which logs in on the realm's port as any client does.
- **Folder** opens the client's folder (§8), readied as Play would. Every client has one, so the button is always
  there and nothing moves when the client changes.
- **Settings** (the account menu): the machine token, Copy and Regenerate, and each realm's port.
- **Custom,** the Client list's last entry, is a client of the user's own: below the characters, `Host`
  `127.0.0.1`, `Port` (the realm's), `Username` (the selected character), `Password` (the token, Copy), `RSA exponent`
  and `RSA modulus` (the launcher's, Copy, for a client with a key compiled in; one that reads the configs gets it
  there). Play is off; Folder opens `~/FastRSC`. The character's world still decides the login, or the client's own
  `POST /play`.

## 4. A local port

Each realm's port is bound on `127.0.0.1`: the realms whose worlds take the authentic clients from 43594 (the stock
clients' own `server_port`), then the rest (Kimchi 43595), each in the website's order; Settings, or `ports`, moves one.

1. **The first bytes name the family,** as the server's first-frame classification does (`docs/protocol-layer.md` §6,
   Appendix D §1.3); the code is shared, not copied.
2. **Before the login** the launcher answers what the server would: the custom configs request (opcode 19) with the
   configs of the port's realm (the link's WELCOME), the session id of the families that ask for one (93 to 177).
3. **The login** is decrypted with the launcher's own RSA key, the key published, since the RSA hop is loopback
   alone and protects nothing: the clients that read the key from the configs get it there; one with a key compiled
   in (APOS's) is patched to it once, as it is patched to the server's today. The launcher reads the username, the
   password, the version and the custom login's limits.
4. **The password must be the machine token** (§5), compared in constant time; any other is the family's wrong
   password code.
5. **The world** is the character's file's (§3), resolved against the latest poll. The launcher opens a channel on
   that world's JVM's link with the version, the username and the limits; OPENED's code is answered to the client as
   its family's login reply.
6. **After the login** the client's frames pass into the channel and back, the launcher keeping its ISAAC state and
   its family's framing (`Codecs.Framing.CLEAR` inside the channel). The launcher reads no game packet.

As built (`L/GameSession.java`, `L/LocalPort.java`, the shared code in `:prelogin` and `:net`):

- **`:prelogin`** is a module of no dependencies, compiled for Java 17, that the server and the launcher both use: the
  frame reader (`FrameReader`, `FrameDecoder`'s logic, which now delegates to it), each family's login block with its
  RSA and XTEA, ISAAC, the custom login, the login codes and a version's family (`Families`, checked against `Codecs`
  by `FamiliesTest`). The server's classes moved there in their packages.
- **`:net`** is the server's connection layer, which the launcher's port runs on as the world's game port does
  (`docs/protocol-layer.md` §7): `SocketTransport` accepts, its shards read each connection's frames through
  `FrameDecoder` and write what is handed to it in order, a client that has 4 MiB waiting unread is dropped (U7),
  `closeAfterWrites` closes once everything before it is out, `close` at once. The port is bound on loopback with an
  `Opener`, `LocalPort`'s, which reads the first bytes on a virtual thread of the connection's own and answers HTTP
  there (§7), so a game connection is taken on with the bytes read, and a `/play` upgrade with none and its world.
  `GameSession` is what is the launcher's: the answers before the login, the token and the character, the channel, and
  the frames across it. The connection's events come on the transport's IO thread, which nothing in the session waits
  on: the configs and the channel's opening go on a virtual thread, the freed channel's close on one timer thread for all,
  and the session id's timer is `:net`'s `PreLoginGate`, the world's own ports' too.
- **The key** is a 512-bit pair (rsc-c's limit) in the launcher's jar, `launcher/src/main/resources/fastrsc/launcher/
  login-rsa.pem` and `.pub.pem`; exponent 65537. The configs answered carry it in place of the world's, the frame's
  length made again.
- **Before the login:** the session id 640 ms after the socket's accept (`session_id_sender_timer`'s default,
  ServerConfiguration.java:437; RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44), as eight bytes after a
  session request, four when nothing was read, else none; the configs request answered from the link's WELCOME, then the connection
  closed. 93 to 177's `00` and below 93's `00 00` before the code are the launcher's. The other requests before a login
  are answered as the world answers them: a forgotten password's questions 0 (the custom client's alone, the authentic
  ones' `00 00` first), a recovery attempt 0 once it is read whole (D-no-recovery), any other opcode ignored
  (LoginPacketHandler.java:79-81); a registration closes the connection, the launcher's accounts being the website's.
  A connection may wait for its login as long as it likes, as upstream's pipeline has no idle handler
  (Server.java:496-554).
- **Refusals:** a wrong token or another's character 3; no world to open, or the link unreachable, 8 (SERVER_REJECT,
  translated per family); a version of no family 5. OPENED's code is written as it comes, the server having translated it.
- **The family's framing** is installed at OPENED OK, when the world's own socket would install it.
- **Whole frames:** the client's are re-encoded as they came (the head `FrameDecoder` read, `Frame.head`) and sent
  only whole; the world's are cut whole from the channel before they are written (`:prelogin`'s `ChannelFrames`, which the browser client shares), so a link lost
  mid-frame leaves no part on either side. A client that reads too slowly (4 MiB waiting) is let go by the transport's
  bound, its line in the log the server's.
- **The channel ended by the world** (a logout, a kick, a hold run out): every frame it sent before is written to the
  client, then the client's connection closes (`closeAfterWrites`), as the world's own socket closes once the logout's confirm is out
  (ActionSender.java:1130-1146), a 235 client's confirm opcode 4 (Payload235Generator.java:26); and 2.5 s on it closes
  outright, whatever the client has not read, as the world's "Free channel memory" event does (World.java:895-916).
- **A link lost:** bot-link opens the channel again on the same world (`LinkPool.openManaged`) for up to four of the
  world's hold times, the world holding the player and sending its login state afresh; the answer is not written to the
  client again, and the frame the world had begun is dropped. The client's frames meanwhile wait, up to 64 KiB, and go
  once the channel is reattached, as a stalled socket's bytes reach the world late. A link the world's JVM ended because
  it stops (ERROR 7) is not reopened: the client's connection closes at once, as the world's own socket would. A reopen
  the world refuses closes the client's connection too; a reopen flagged reattach only (`docs/bot-transport.md` §12.3)
  is refused by a world that holds no such player, its JVM started again or the activity time-out past, so a client
  whose world went away ends at its login screen as a direct one does, while one whose link alone dropped plays on.
  bot-link's reopen sends the flag, and ends at once when its connect is refused, nothing listening (§13).


## 5. The machine token

- **20 characters of lowercase letters and digits,** about 103 bits. Every family's password field holds 20 characters
  (rev69's 20 bytes, rev177's 21 trimmed, the custom and 235 logins' 20), and the custom and 235 clients turn any other
  character into `_`.
- **Generated once per machine,** kept in `FASTRSC_TOKEN_FILE`, by default `~/FastRSC/.token` on every system (0600
  where the system has modes). The launcher shows it in its settings, with a copy button and **Regenerate**, which
  writes a new one there and into every config file the launcher generated.
- **Always required:** on every game login and every HTTP call. No setting turns it off.
- **The sign-in stays in the launcher.** The website's session token is never in a file a client reads, a config file
  or a login; a bot's config that leaks opens nothing off the machine.

## 6. The link

The launcher's client is rsc-map-renderer's `bot-link` (`openrsc.botlink`, MIT, `rsc-map-renderer/bot-link/README.md`),
the bots' own: a `LinkPool` of one link a JVM, keyed by the website's `address`, signed in with the session's token
and opened on a login's first need of the JVM; each login a raw channel of it (`openManaged`, the world's bytes handed
to the session on the link's reader thread). `tcp://` and `ws://` to loopback alone, `tls://` and `wss://` anywhere; a
WebSocket's subprotocol `fastrsc-bot.1`; zstd offered unless the server is on this machine. The launcher leaves
THROTTLED to the client (`waitOutThrottled(false)`), its family's code at once as the world's own port answers it; bot-link batches the client's frames (sent at the server's BATCH or 5 ms after the first), finds a link silent or
unanswered lost, and reopens a lost link's channels. Closing it (the launcher's exit, a sign-out) closes each channel as
a client's leaving would. The launcher's links send what the client wrote at once (`lingerMs` 0) rather than 5 ms on, so a
client's packet reaches the world as soon as through its own socket (§13).

Built: the wire is `docs/bot-transport.md` §12.2, protocol 2. The bot transport, changed so:

- **HELLO carries the launcher's session token,** once, and the link is the user's: OPEN carries no credential, and a
  character opens only if it is the user's.
- **One link per JVM.** WELCOME lists the JVM's worlds; OPEN names the world. A JVM's worlds are one realm's, so
  WELCOME's one configs body still serves every channel.
- **Batching per world.** A JVM's worlds tick each on its own thread (design §5): the link flushes after each world's
  update phase, a batch crossing characters, not worlds.
- **Every family a channel.** A channel carries the family OPEN's version names: the custom family, 233 to 235, and
  the older ones (38 to 40, 69, 115 to 203), each its own frames without ISAAC. 204 is no version the server takes
  (`ClientProfile.Family.of`), on a channel or a socket.
- **Old launchers:** a HELLO of a protocol the server does not take is `ERROR 2`.
- **As built:** a bad, lapsed or revoked session is `ERROR 11`, checked at HELLO, once a minute and after a NOT_YOURS;
  revoking the session logs out the characters it opened, as any launcher session's revocation does (a logout request,
  then the connection closed: D-self-service-logout); ERROR 11 at the once-a-minute check logs out its channels' players
  the same way first. OPEN's version decides the family; a channel's login code is the family's.

## 7. The HTTP API

On each realm's port, beside the game, told apart by the first bytes:

- `GET /worlds`: the realm's worlds, each with its population and whether it is full, and the world `default` picks now;
  with `?character=<name>`, also that character's world in the port's realm by its file (`current`).
- `GET /characters`: the user's characters and each one's file.
- `POST /characters/<name>/world`: writes the character's world for the port's realm.
- `POST /play` with `Connection: Upgrade`, `Upgrade: fastrsc-game`: the world for the login on this same connection.

As built (`L/HttpApi.java`), the shapes the clients read:

```
GET /worlds                    {"realm":"kimchi","default":1,"worlds":[{"world":1,"population":120,"full":false,"live":true}]}
GET /worlds?character=Wren     the same, then ,"current":2 (or "default"; null for a name not the user's)
GET /characters                {"realm":"kimchi","characters":[{"name":"Wren","world":"default","worlds":{"kimchi":"default"},"online":2}]}
POST /characters/Wren/world    {"world":3} or {"world":"default"}  ->  {"name":"Wren","world":3}
```

The name is percent-encoded; a character not the user's is 404, a world not the realm's 400. Errors are
`{"error":"<code>","message":"…"}`: 400, 401 (the token), 403 (an `Origin`), 404, 405 (a method, a preflight),
413 (a head over 16 KiB, a body over 4 KiB), 415 (a body not JSON), 421 (the `Host`), 426 (`/play` without the upgrade).

**`POST /play`** chooses the world over the connection the game then uses, so the choice cannot fail apart from the
login or fall out of step with it:

```
POST /play HTTP/1.1
Host: 127.0.0.1:<port>
Authorization: Bearer <machine token>
Connection: Upgrade
Upgrade: fastrsc-game
Content-Type: application/json
Content-Length: <n>

{"world":3}
```

The rules are every call's. A world not the realm's is 404, a full one 409, before anything is upgraded; then
`HTTP/1.1 101 Switching Protocols`, `Connection: Upgrade`, `Upgrade: fastrsc-game`, and the rest of the connection is
a game connection as from its first byte (its session id timed from the 101). Its login goes to that world, `default`
resolved at the login; once the login is in, the choice is written to the character's file for the port's realm, so
a reconnect, the window and a plain login agree. A plain game connection keeps reading the file.

Every call:

- `Authorization: Bearer <machine token>` or `X-Api-Key: <machine token>`, compared in constant time;
- `Host` exactly `127.0.0.1:<port>` or `localhost:<port>`, against DNS rebinding;
- no `Origin` header, which a browser sends on a page's cross-site request and no client sends;
- no CORS headers ever sent, a preflight refused;
- `Content-Type: application/json` on a body.

A browser cannot send a game login to these ports: what it sends opens with an HTTP request line and an `Origin`, a
WebSocket handshake included, and the one upgrade there is refuses a request with an `Origin`.

## 8. The clients

- **A folder each:** every client the launcher ships has its folder in `~/FastRSC/<folder>` (the manifest's `folder`),
  where its config files are written and its user's files kept: the bots' scripts and accounts, the Java client's
  `Cache`, rsc-c's `options.ini`. A client the launcher starts runs in it.
- **Where the token goes:** a client that keeps accounts in a config file gets the token as their password there, the
  launcher writing it at each launch; one that does not reads `FASTRSC_TOKEN_FILE`.

| Client | Its accounts | The token |
|---|---|---|
| IdleRSC | `accounts/*.properties`, `account-password=` | in its generated account files |
| APOS | its autologin account list | in its generated list |
| Plutonium | `accounts/*.toml`, `pass =` | in its generated files, each with a `[script]`: the stock `skip_tutorial.py`, which needs no settings (a character on Tutorial Island picks a look and skips it, any other stops) |
| rsc-c | `options.ini`, `password` | in its generated `options.ini` |
| Java client | none | read from `FASTRSC_TOKEN_FILE` |
| Browser client | none | none: the page holds the session and opens its link itself |

- **Where the port goes:** each client's own server setting, plain TCP to `127.0.0.1`:

| Client | Host and port | Built |
|---|---|---|
| Java client | `Cache/ip.txt`, `Cache/port.txt` | `clients/openrsc` |
| IdleRSC | its copy of the client's `Cache/ip.txt`, `port.txt` | `clients/idlersc` |
| APOS | `bot.properties` `host=`, `port=` (in place of the codebase and `40000 + nodeid`) | `clients/apos` |
| Plutonium | `settings.toml` | `clients/plutonium` |
| rsc-c | `worlds.cfg`: a line `<name> 127.0.0.1 <port> <exponent> <modulus>`, the realm's RSA key | `clients/rsc-c` |

- **Our builds hide the password field,** New User, registration and recovery, their upstream code kept; the password
  comes from the file. IdleRSC reads `account-password=` again at each login; its settings window's hidden password
  box holds the file's, so a save keeps it.
- **The Worlds button,** on each GUI client's login screen (Java client, IdleRSC, APOS, rsc-c), lists `GET /worlds`
  on the game port: `Default (n)` first, then each world and its population, a full one in red; drawn above the login
  screen's status lines, over its picture, covering no control (rsc-c's is a panel of its own). The client's choice
  leads for its session, and the launcher's file only seeds it (the user, 2026-12-04):
  - **At the client's start** the choice is the file's for the character it was started with, `GET
    /worlds?character=<name>`'s `current`: every GUI client the name in `FASTRSC_CHARACTER`, which Play sets and which
    fills an empty username box, else a name the box was filled with (APOS: its account; rsc-c: `options.ini`'s
    `username`). The box keeps its text when the login screen comes back. No character, or none of the user's: no
    choice.
  - **A choice,** seeded or picked, goes with every login of the session, whatever its character, and stays after it;
    each login in writes it to that character's file (§7), so the window shows it.
  - **No choice:** a plain connection, and the file decides. Clients without a login screen (Plutonium, the stock
    bots) always go by the file.
- **A chosen world goes on the login's own connection:** right after the game socket opens, before any game bytes, the
  client sends

  ```
  POST /play HTTP/1.1
  Host: 127.0.0.1:<port>
  Authorization: Bearer <token>
  Connection: Upgrade
  Upgrade: fastrsc-game
  Content-Type: application/json
  Content-Length: <n>

  {"world":3}
  ```

  (`{"world":"default"}` for Default) and reads the status line and headers to the blank line. `101`: the game stream
  follows on the same socket. Anything else: the socket is closed and the login fails with the body's `error`, else
  the status. No world chosen: no upgrade. Only the login's connection is upgraded (a reconnect's too), never the custom
  clients' configs request. APOS gets the button and the upgrade through its patcher (`RemapApplet`: `LoginWorlds`
  draws the list, and opens the game's socket); rsc-c fills its world list (`ui/worldlist.c`) from the API
  (`src/launcher/worlds-api.c`, `WITH_LAUNCHER`), and keeps `worlds.cfg` for the address.
- **The API's JSON as the clients read it,** to check against §7: `GET /worlds` is
  `{"default": 2, "worlds": [{"world": 1, "population": 12, "full": false}], "current": 1}`; a refusal's body
  `{"error": "..."}`.
- **What the launcher writes** (`L/ClientConfigs.java`), at each Play and Folder, a line at a time, the rest of each
  file the user's: the token into every account file in the folder, one the user added included (Regenerate rewrites
  them all); IdleRSC's `account-server-*` lines too; APOS's `bot.properties` `host=127.0.0.1`, `port=`; Plutonium's
  `settings.toml` `[server] address`, and its key, `data/RSA.json`, in the install, where Plutonium reads it beside its
  program; rsc-c's `worlds.cfg` (`FastRSC 127.0.0.1 <port> <exponent> <modulus>`, hex in whole 32-bit words, as rsc-c
  takes a key) and `options.ini` (`password`, `username`, `last_world = 0`: rsc-c's file is `options.ini`; our builds
  read both from the folder they run in on every system, upstream's from `~/.config/rsc-c` on Linux and macOS); the Java
  client's and IdleRSC's `Cache/ip.txt`, `port.txt`, the install's `Cache` laid out there first. A started client gets
  `FASTRSC_TOKEN_FILE` (a path), `FASTRSC_CHARACTER` (the character played), and nothing on its standard input or
  command line.
- **A client of the user's own** connects with the window's Custom details (§3.1), or `connection` headless (§10).
- **Gone:** a client reading the website's session token, `fastrsc-login.txt` (`address=`, `token-file=`), `--launcher`
  and stdin, IdleRSC's `UserFolder.token()`, APOS's `LauncherLogin.password`, Plutonium's `launcherToken()`, and every
  client's own WebSocket transport but the browser client's. `~/FastRSC/.token` is now the machine token, which the
  Java client reads when `FASTRSC_TOKEN_FILE` is unset.

## 9. What this overrides

- `docs/launcher.md` §1: "every client the launcher ships opens a WebSocket of its own"; the token "as the login's
  password"; §8's world picker as the only place a world is chosen; §5.1's "Logins are the token alone".
- `docs/bot-transport.md` §1, §2: "a link serves one world"; channels of the custom and 235 families alone; OPEN's
  credential and secret.

## 10. Headless

`fastrsc-launcher <command>` runs with no window, on a machine with no display: `java.awt.headless` set and no class
of AWT, Swing or FlatLaf loaded (checked with `-Xlog:class+load` and `DISPLAY`, `WAYLAND_DISPLAY` unset).

```
tunnel [--update]                       sign in (the code and the /link address printed), then hold the ports and links
token [--regenerate]                    print the machine token; --regenerate writes a new one into every client's files
characters                              each character's file: its world in each realm
world <character> <realm> <n|default>   set one
ports [<realm> <port>]                  the realms' ports; with a realm and a port, set it for the next start
connection <realm> [<character>]        Custom's details: host, port, username, password (the token), rsa-exponent, rsa-modulus
```

- **`tunnel`** runs in the foreground, logging to standard output (errors to standard error), never a token. It exits
  1 when it cannot sign in, reach the website at start, or bind any port; the website revoking its session ends it
  with 1. SIGTERM lets every client go, each channel closed as a client's leaving closes it, then the links, and exits 0.
  The sign-in is kept as the window keeps it, so a restart signs in by itself.
- **Updates:** at start it checks the signed release and says whether a newer launcher is out; `--update` installs it,
  and the next start runs it (the installed launcher run as a child the first waits for, so a service manager still
  stops one process). A running tunnel never changes launcher.
- The world of a character is set by `world`, the API or its file; the window's settings file holds the ports both
  share.

## 11. The server side

- **The website's world list:** built. `GET /api/launcher/worlds` (the session's bearer token), and `/api/launcher/me`'s
  `worlds`, give each world's `world`, `realm`, `players` (null while down), `full` and `address`, its JVM's link
  address from the operator's `site.launcher_addresses` file; the worlds of one JVM name the same address.

## 12. The launcher side, as built

On branch `tunnel-launcher`. `L/` is `launcher/src/main/java/fastrsc/launcher/`.

- **Files:** `Tunnel` (the ports, the website's poll every 5 s, the links, the configs with the launcher's key),
  `LocalPort`, `GameSession`, `HttpApi`, `Directory`, `Characters`,
  `MachineToken`, `ClientConfigs`, `Headless`; `Window` rebuilt to §3.1.
- **Libraries:** `:prelogin` and `:net`; rsc-map-renderer's `bot-link`, the links, from the included build (`openrsc.bot:bot-link`),
  which puts the jar on Java 26 (`launcher/build.gradle.kts`); and zstd-jni 1.5.6-9 packed into the jar with its natives
  for Linux x64 and arm64, macOS and Windows x64 and arm64.
- **Tests:** `GameSessionTest` (the custom and 235 logins encrypted as the clients encrypt them, the configs' key,
  refusals, whole frames and ISAAC both ways, `/play`'s upgrade, its refusals and the file written only after a login
  in), `HttpApiTest` (every rule), `TunnelPartsTest` (the token, the files, the frames, the key, the ports),
  `MachineStoreTest` (the clients' config files).
- **Run end to end** on Linux (`docs/launcher.md` §14, `LauncherLocalHost --worlds 2 --bot <port>`, the launcher's
  `tunnel` headless, each client in its folder as Play lays it out, the GUI clients under Xvfb): the Java client and
  IdleRSC on a custom realm, APOS, rsc-c and Plutonium on the authentic one, each logging in through the launcher's
  port on both worlds of one JVM over one link, by the character's file and by the Worlds button, the file written
  after the login, and logging out and in again to the other world in the same process; a wrong token and another
  user's character refused 3, a `/play` with an `Origin` 403. Not run: Windows and macOS, the window's Play itself.
  Over `wss://` with zstd (`LauncherLocalHost --ws <port> --link wss://…`): §13's timings, all five clients logging in
  through the launcher (Plutonium on Radium, the other four on Kimchi) and killed, and the Java client stalled.

## 13. Transparency

A player's client behaves through the launcher as it does against the world's own socket, timings included. Each case,
the world's socket as upstream builds it, then through the launcher; measured on one machine over a `wss://` link with
zstd, the custom client's login, in the world's log (`login`, `logout` lines) and at the client. E2E is §12's run.

| Case | The world's socket (upstream) | Through the launcher | Test |
|---|---|---|---|
| Session id | 4 or 8 bytes 640 ms after the accept (RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44); fastrsc's ports send it on the connection's own timer, `:net`'s `PreLoginGate`: 640 ms, silent or after a session request, rsc-c 640 ms | the same timer: 640 to 641 ms, rsc-c 640 ms | `SessionIdTimerLiveTest`, `PreLoginGateTest`, `GameSessionTest#the_session_id_comes_at_640_ms_from_the_accept`, E2E |
| Configs | the world's configs, then the connection closes | the link's WELCOME configs, the launcher's key in them, then closes | `GameSessionTest#the_custom_clients_configs_carry_the_launchers_key_and_its_login_opens_the_characters_world` |
| Waiting before the login | no idle handler: a connection may wait as long as it likes (Server.java:496-554) | no limit; both still open after 70 s | `GameSessionTest#a_connection_may_wait_for_its_login_as_long_as_it_likes` |
| Other requests before the login | forgotten password, recovery answered, other opcodes ignored (LoginPacketHandler.java:79-81) | answered the same; a registration closes, accounts being the website's | `GameSessionTest#the_pre_login_requests_are_answered_as_the_world_answers_them` |
| Garbage, a frame too long, U5 | the first-frame classification closes the connection (`docs/protocol-layer.md` §6) | the same code (`:prelogin`, `:net`) | `FrameDecoderTest` |
| Login codes, throttling | the world's checks and codes, translated per family (LoginRequest.java:131-136, 169-209); a login over the rate answered at once (LoginPacketHandler.java:198-205) | OPENED carries the world's code, translated per family by the world, THROTTLED among them at once (`waitOutThrottled(false)`); the launcher's own refusals are a wrong token 3, no world 8 | `GameSessionTest#the_worlds_refusal_is_the_logins_answer`, `#a_throttled_open_is_the_logins_answer_at_once`, `#a_wrong_token_or_another_users_character_is_refused_with_the_familys_code` |
| A refused login's close | the code written, then the connection closed | the same, `closeAfterWrites` | `GameSessionTest#the_worlds_refusal_is_the_logins_answer` |
| Logout | the confirm, then the socket closes (ActionSender.java:1130-1146); stream ends 91 / 287 ms after the request, the player out at 120 / 295 ms | 121 / 284 ms, out at 120 / 288 ms | `GameSessionTest#the_worlds_end_of_a_channel_writes_every_frame_it_sent_then_closes_the_clients_socket`, E2E |
| Kick, world stop | the players logged out, each confirm sent, then closed (Server.java:590); stream ends 25 ms after the stop, last frame `00 03 04` | 35 ms, the same last frame | E2E |
| Client killed (RST) or closed (FIN) | the channel's unregister, the player out within a tick (RSCConnectionHandler.java:137-149): 243 / 244 ms, 294 / 296 ms | the channel's CLOSE, never held: 84 / 88 ms, 87 / 88 ms; rsc-c, APOS and IdleRSC killed: 149, 123, 364 ms | `BotTransportLiveTest#links_open_characters_by_token_and_reattach_them`, E2E |
| Client stalled (sends and reads nothing) | out after 30 s without a packet (GameStateUpdater.java:116): 30.9 s | 30.7 s; the Java client stopped, 27.9 s after its last heartbeat's tick | E2E |
| Client not reading (U7) | dropped at 4 MiB waiting; the channel's memory freed 2.5 s on (World.java:895-916) | the launcher's port drops it at the same bound; a world-ended channel closes outright 2.5 s on | `GameSessionTest#a_channel_the_world_ended_is_closed_outright_two_and_a_half_seconds_on` |
| The link dropped | no counterpart: the socket is the link | reopened in 220 ms, the player reattached, no gap over 1 s at the client, the client's frames buffered meanwhile and sent | `GameSessionTest#frames_sent_while_the_link_is_down_go_once_it_is_reattached`, `BotTransportLiveTest#links_open_characters_by_token_and_reattach_them`, E2E |
| The launcher killed | closest: a connection cut where the world sees nothing, out after 30 s of no packet (GameStateUpdater.java:116-118): 30.5 s after the login | the client's socket closes at once (6 ms); the player held as that silent connection's, out 30.6 s after the kill | `BotTransportLiveTest#links_open_characters_by_token_and_reattach_them`, E2E |
| The world's JVM killed and started again | the socket ends at once with the JVM; the client's own reconnect logs in afresh | bot-link's reopen ends at once on a refused connect: the client's socket closes 41 ms after the kill, before the world is back. Behind a front that still takes connections (a proxy in the link's way) the reopens go on until the world is back, whose answer to the reopen, flagged reattach only (OPEN's `flags`), is a refusal, holding no such player: closed 3.4 s after the kill, 0.5 s after the world was back. Never logged in afresh. While the world cannot be reached at all, the reopens go on for up to four of WELCOME's hold | `BotTransportLiveTest#links_open_characters_by_token_and_reattach_them`, `GameSessionTest#a_refused_reopen_closes_the_clients_socket`, bot-link's `BotLinkTest#managed_reopens_end_at_once_when_their_connect_is_refused` and `#a_managed_reopen_reattaches_a_held_player_and_is_refused_one_no_longer_held`, E2E |
| The world's JVM stopping | as Kick, world stop | ERROR 7 on the link: not reopened, the client closed at once | E2E |

**Latency.** The launcher's own hop, from its strace on loopback over `wss://` with zstd (30 s of heartbeats every
200 ms): client to world 601 hops, median 395 µs, p90 618 µs, p99 1.6 ms; world to client 70 hops, median 497 µs, p90
782 µs. The link sends a client's frame at once (`lingerMs` 0); the world's frames leave in the batch its update
phase ends, when its sockets are flushed.

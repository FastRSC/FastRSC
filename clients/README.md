# The game clients

The clients that play on fastrsc's worlds, vendored so that one checkout builds the server, the website and every
client, and so that a change across a client and the server lands as one commit. Each client is its upstream project's
own code under its own licence, in a `git subtree --squash` folder; the folders' own LICENSE files govern them, not
fastrsc's.

| Folder | What | Upstream | Licence |
|---|---|---|---|
| `openrsc/` | OpenRSC's client: `Client_Base` (shared), `PC_Client` (desktop), `Android_Client` | [OpenRSC](https://gitlab.com/openrsc/openrsc), its client alone | AGPL-3.0 |
| `idlersc/` | IdleRSC, a bot client built on OpenRSC's client | [IdleRSC](https://gitlab.com/openrsc/idlersc) | GPL-3.0 |
| `apos/` | APOS, a bot for the 234 client | [APOS](https://gitlab.com/openrsc/APOS) | GPL-3.0 |
| `rsc-c` | rsc-c, a C port of the 204 client | [rsc-c](https://gitlab.com/openrsc/rsc-c) | AGPL-3.0; its bundled SDL2, SDL_image, GLEW and cglm under their own (zlib, BSD, MIT), SDL 1.2 under LGPL-2.1 |
| `plutonium/` | Plutonium, a headless bot in Go | [Plutonium](https://gitlab.com/openrsc/plutonium) | MIT |
| `java/`, `native/`, `go/` | fastrsc's builds of the above, outside their folders, and the browser client's platform code (`java/browser`) | | AGPL-3.0, as fastrsc |

`UPSTREAM.tsv` names each folder's upstream: its URL, the branch pulled from and the upstream commit last pulled.

## rsc-map-renderer

Not a client, but vendored and pulled the same way: `rsc-map-renderer/` at the root is headless-bot-java's
`rsc-map-renderer/` folder (the bot's world map renderer, live map and bake tool, AGPL-3.0, its own `LICENSE`), a
squashed subtree that the website (`:web`, `web/frontend`) builds on as an included build (`settings.gradle.kts`).
headless-bot-java stays its source of truth: change it there and pull it here, rather than editing it here. The bot's
repository is private, so its row in `UPSTREAM.tsv` names no URL, and a pull is given it:

```sh
CLIENT_SOURCE=$(git -C <headless-bot-java checkout> remote get-url origin) tools/clients/pull rsc-map-renderer
```

That merges the folder at the bot's `main`. It is a cut of the bot's history (`filter-branch.sh`): the folder as the root, without
`viewer/demo.webp`, the 24.5 MB demo video only its README shows. `-Pfastrsc.mapRenderer=<dir>` builds on another
checkout of it instead, such as a headless-bot-java worktree's.

## Pulling upstream

```sh
tools/clients/pull <name> [<rev>]   # e.g. tools/clients/pull idlersc; <rev> defaults to the row's branch
```

It merges upstream's `<rev>` into `clients/<name>` as a squashed subtree pull, a three-way merge: our edits in the
folder stay, and a conflict stops the merge for you to resolve and commit (then run it again to record the commit in
`UPSTREAM.tsv`). Run it from a clean checkout. `CLIENT_SOURCE=<a clone>` fetches from a local clone instead of the URL.

Three folders are subtrees of a cut of their upstream's history rather than of the history itself, so that what is not
the client, or is not needed to build it, is never in this repository:

- `openrsc/`: OpenRSC's repository is mostly its server. `tools/clients/openrsc-client-branch.sh` keeps `Client_Base`,
  `PC_Client`, `Android_Client` and the licence. Pinned at upstream `273e630b6`, the commit fastrsc's server matches: a
  newer client could send packets the server does not know, so pull it with the server's upstream tracking.
- `rsc-c/`: without SDL2's own test data and the prebuilt Windows libraries and tools no Makefile links or runs.
- `apos/`: without `bot.jar`, which its ant build writes.

The cuts (`tools/clients/filter-branch.sh`, git-filter-repo) are deterministic: cutting a newer upstream gives the
commits cut before the same ids, so the commit a pull merged is in the next cut too.

## Our edits

Kept small, so pulls merge cleanly: new files and small hooks rather than rewrites.

- Every GUI client: our builds hide the password box, New User, registration and recovery, and the in-game security
  settings (change password, recovery questions, contact details; upstream's code kept, hidden; in APOS and rsc-c, the
  authentic tab's lines on where to change them, APOS's blanked in Jagex's string table; Tab skips a hidden box), drop
  "or create a new account" from the wrong-password line, and log in with the password from a file (`docs/launcher-tunnel.md` §8); the login screen has a Worlds
  button that lists the launcher's `GET /worlds` on the game port (a failure as rsc-c's short reason, `No launcher`
  and the rest, the raw cause to the log; the Java clients' list as wide as its widest line), and a chosen world is asked for on the login's own
  connection (`POST /play`, upgraded to `fastrsc-game`) before any game bytes. They connect by their own host and port
  settings, plain TCP. Started by the launcher's Play (`FASTRSC_AUTOLOGIN=1`, the character `FASTRSC_CHARACTER`), each
  logs in as the character once, at its start, read once a process; then never on its own: its reconnect after a lost
  connection goes to the login screens instead, as a logout does, and a bot's own auto-login stays off.
- Every GUI client's title screen: in place of New User and Existing User, one centred "Click here to login" as Jagex's
  members client draws it (200 by 35, font 5), its click area with it: the Java client and IdleRSC (`createLoginPanels`;
  the browser client's asks the page for a login), and rsc-c's registration layout (`ui/login.c`); APOS and rsc-c's
  members layout draw Jagex's own. The Worlds button reads `World (n)`, n the world the next login goes to, Default's as
  the launcher last named it, `World` while unknown (`docs/launcher-tunnel.md` §8). A `::world` the client sends sets
  that choice as the launcher reads the command (`docs/launcher-tunnel.md` §4.1), then goes on to the launcher: the Java
  client's and IdleRSC's `sendCommandString` (`LauncherApi.worldCommand`), APOS's `CommandListener` (`LoginWorlds.command`),
  rsc-c's `mudclient_send_command_string` (`worldlist_command`).
- `openrsc/`: `Client_Base/.../net/LauncherApi.java`, installed by `PC_Client`'s `ORSCApplet` as
  `PC_Client/.../net/LauncherHttp.java` (HTTP and a little JSON parser kept out of the browser client's compile), the
  password from `FASTRSC_TOKEN_FILE`, else `~/FastRSC/.token`; `mudclient`'s login opens its socket through
  `openLoginSocket`, which asks for the chosen world. The launch's login (`mudclient#takeLaunchLogin`), made through the
  browser client's auto-login (`loginAnswered`), and `lostConnection`'s check of it (`launchedSession`). The browser client's platform hooks: `ClientPort`'s
  default methods (the cache's files and archives, sounds, the live view's packet, the page's login), which the desktop
  and Android clients inherit unchanged and the browser client's port overrides, and its login screens and own defaults
  behind `Config.F_BROWSER_CLIENT`.
- `openrsc/` and `idlersc/`: `ORSCApplet` extends `java.awt.Panel` in place of `java.applet.Applet`, which Java 26
  removed, so the clients run on the launcher's JDK 27 (`docs/launcher.md` §9.2).
- `idlersc/`: `LauncherApi` and `LauncherHttp` in its copy of the client, the password the account file's
  `account-password=`, read at each login (`bot.Config#getPassword`, handed to the client by `setLoginToken`); the
  settings window's password box hidden. The launch's login: `Main` logs in once and turns the Autologin box off, and the
  client's `lostConnection` checks `mudclient#launchedSession`, as the Java client's. The user's folder (`bot.UserFolder`: accounts, and scripts of the user's own, sources
  compiled at start). `buildPatchedClient` takes the client's jar as its input and the patched jar as its output, so a
  changed client is patched again. The Gradle wrapper pinned by its `distributionSha256Sum`; jitpack asked for discord-rpc's group
  alone, and the scijava repository, which nothing needed, dropped.
- `apos/`: the pre-attack fighter script and its NPC data, from the fork gitlab.com/swazrgb/APOS. Nothing for Java 27:
  `java/apos`'s build rewrites `java.applet` to its own `fastrsc.applet` in `bot.jar` and Jagex's `rsclassic.jar`. The
  server's host and port from `bot.properties`' `host=` and `port=` (`BotLoader`), in place of the codebase and node.
  The Worlds button (`LoginWorlds`), which `java/apos`'s build (`RemapApplet`) hooks into Jagex's client: drawn after
  the login panel, the panel's password read replaced by `LoginWorlds.password()`, the account's, and the game's
  `new Socket(InetAddress, int)` by `LoginWorlds.socket`, which asks for the chosen world. The launch's login, once, in
  `LoginListener`, and the client's lost connection's read of its logout timeout passed through
  `LoginListener.lostConnectionLogoutTimeout` (`RemapApplet#lostConnection`). The account window's
  password box hidden. What ships with
  it (assets, lib, the compiled scripts) read from `bot.jar`'s folder (`Constants.PATH_INSTALL`), the user's own files
  from the working directory, and scripts from both, sources anywhere in the user's `script` compiled (`UserScripts`)
  when the script list opens and at its Compile Scripts, in place of upstream's `compile_scripts` files, which the
  install does not have.
- `rsc-c/`: the Worlds panel (`ui/worldlist.c`) filled from the launcher's API (`src/launcher/worlds-api.c`,
  `WITH_LAUNCHER`, plain sockets), the login screen's Worlds button, the chosen world asked for on the game socket
  (`mudclient_login`), and the password from `options.ini`, never blanked; the launch's login
  (`worldlist_launch_login`, from the login screens' first input) and `mudclient_lost_connection`'s check of it; the address stays `worlds.cfg`'s; both files
  are read from the working folder on every system (`get_config_path`), not `~/.config/rsc-c`. The Makefiles'
  `WITH_LAUNCHER`, and `SDL2_CFLAGS`/`SDL2_LIBS` in place of `sdl2-config`'s for macOS's framework. `lib/bn.c`'s
  `bignum_from_string` and `lib/rsa/rsa-tiny.c`'s `rsa_init` refuse a key longer than they hold. The RSA block
  (`packet_stream_put_rsa`) is 65 bytes, a zero first, so the server's signed `new BigInteger(block)` reads it
  positive (`Crypto.java:91`); upstream's sends 64, read negative whenever the top bit is set. The Android build's
  Gradle wrapper jar is Gradle's own.
- `plutonium/`: walking into the Mage Arena after its gates despawn, from the fork gitlab.com/swazrgb/plutonium. The
  user's files (account files, scripts of their own, progress reports, `settings.toml`) from the working directory.
  `PLUTONIUM_ADDRESS` in place of `settings.toml`'s `[server] address`, and `PLUTONIUM_PASS_FILE`, a file whose trimmed
  contents are the password of every account file whose `pass` is empty or missing (`launcher_env.go`, hooked into `config.go`),
  for the container image (`docs/launcher.md` §6.7); unset, nothing changes. Its tests: `:clients:plutonium:test`.

## Building

| Client | Task | Output | Needs |
|---|---|---|---|
| OpenRSC desktop | `:clients:desktop:jar` | `java/desktop/build/libs/Open_RSC_Client.jar`, run beside a `Cache/` | Java 8 or later to run, 27 among them |
| OpenRSC in a browser | `:clients:browser:assemble` | `java/browser/build/site/` (also `deploy/build-web-client.sh`) | |
| APOS | `:clients:apos:assemble` | `java/apos/build/apos/`: `java -jar bot.jar` there | Java 8 or later to run |
| IdleRSC | `:clients:idlersc:idlersc`; `:clients:idlersc:dist` the release's zip | `idlersc/app/build/libs/app.jar`; `java/idlersc/build/dist/client-idlersc.zip` | a Java 21 toolchain, the network (its own Gradle 8.14 wrapper) |
| rsc-c | `:clients:rsc-c:mudclient`; `:clients:rsc-c:mudclientWindows`; `:clients:rsc-c:dist` the release's zips | `native/rsc-c/build/rsc-c/native/mudclient` beside its `cache/`; `.../windows/mudclient.exe`; `native/rsc-c/build/dist/rsc-c-<system>.zip`, Linux and Windows on Linux, both Macs on macOS | make, a C compiler, SDL2's development files, mingw-w64 (i686) for Windows, SDL2's framework on macOS (`-Prsc-c.sdl2Framework`) |
| Plutonium | `:clients:plutonium:plutonium`; `:clients:plutonium:dist` the release's zips; `:clients:plutonium:image` its container image's build context | `go/plutonium/build/plutonium/plutonium`; `go/plutonium/build/dist/plutonium-<system>.zip` for Linux, Windows and both Macs; `go/plutonium/build/image/` (`tools/launcher/docker/plutonium`) | Go 1.21 or later |

The first three are part of `assemble`; the last three are not, as they need what the build does not provide. rsc-c's
other targets (the web with Emscripten, Android, the consoles) are its own `Makefile.*` and `build-*.sh`, run by hand in
its folder. The Android client builds with its own Gradle build, in `openrsc/Android_Client`.

The browser client is TeaVM's compile of `Client_Base` as it is, beside `java/browser`'s platform code (the canvas, the
WebSocket, the cache over HTTP); `java.net.Socket` is supplied by a class library substitution (`orsc.teavm`). Its
cache is baked into the site at build time (CacheBaker): Client_Base's own, or `-Pfastrsc.clientCache=<dir>`.

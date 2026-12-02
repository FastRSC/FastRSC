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

- `openrsc/`: the desktop client's WebSocket transport (`Client_Base/.../net/ServerAddress.java`,
  `PC_Client/.../net/WebSocketSocket.java`; `ws://`/`wss://` server addresses, built for Java 11) and the launcher's
  token login (`LauncherLogin`, `--launcher`). The browser client's platform hooks: `ClientPort`'s default methods (the
  cache's files and archives, sounds, the live view's packet, the page's login), which the desktop and Android clients
  inherit unchanged and the browser client's port overrides, and its login screens and own defaults behind
  `Config.F_BROWSER_CLIENT`.
- `openrsc/` and `idlersc/`: `ORSCApplet` extends `java.awt.Panel` in place of `java.applet.Applet`, which Java 26
  removed, so the clients run on the launcher's JDK 27 (`docs/launcher.md` §9.2).
- `idlersc/`: the desktop client's WebSocket transport in its copy of the client (`client/.../net/ServerAddress.java`,
  `WebSocketSocket.java`, the same files as `openrsc/`'s; the client built for Java 11, which `java.net.http` needs);
  `--server-address` (a `ws://`, `wss://` or `tcp://host:port` address, written as `Cache/ip.txt` and `port.txt`); and
  the launcher's token login (`bot/cli/LauncherLogin.java`, `--launcher`: the login on stdin, started and logging in at
  once, no account file read or written; `client/.../orsc/LauncherLogin.java` keeps "Remember" from saving the token).
  The Gradle wrapper pinned by its `distributionSha256Sum`; jitpack asked for discord-rpc's group alone, and the
  scijava repository, which nothing needed, dropped.
- `apos/`: the pre-attack fighter script and its NPC data, from the fork gitlab.com/swazrgb/APOS. Nothing for Java 27:
  `java/apos`'s build rewrites `java.applet` to its own `fastrsc.applet` in `bot.jar` and Jagex's `rsclassic.jar`. The
  launcher's token login (`com/aposbot/LauncherLogin.java`, `--launcher` in `BotLoader`: the login on stdin, the bot
  started on it with autologin, no account file; the address in place of the codebase and node, the world's RSA key read
  from the world); `java/apos`'s build also turns the game's `new Socket(InetAddress, int)` in `rsclassic.jar` into
  `LauncherLogin.socket`, which opens a `ws://` or `wss://` address through `openrsc/`'s `WebSocketSocket`, built into
  `bot.jar`. What ships with it (assets, lib, the compiled scripts) read from `bot.jar`'s folder (`Constants.PATH_INSTALL`),
  the user's own files from the working directory, and scripts from both, so the launcher can run it in an account's
  folder.
- `rsc-c/`: the launcher's token login and a WebSocket (`src/launcher/`, `WITH_LAUNCHER`: `--launcher`, the login on
  stdin, logged in at start and the login screen filled with it after a logout, the token never saved in `options.ini`;
  the world's RSA key read from the world; RFC 6455 framing, `wss://` over mbedTLS), hooked into `packet-stream.c`,
  `mudclient.c` and `ui/login.c` (the welcome screen's world list hidden in launcher mode); the Makefiles'
  `WITH_LAUNCHER` and `MBEDTLS`, and `SDL2_CFLAGS`/`SDL2_LIBS` in place of `sdl2-config`'s for macOS's framework.
  `lib/bn.c`'s `bignum_from_string` and `lib/rsa/rsa-tiny.c`'s `rsa_init` refuse a key longer than they hold.
- `plutonium/`: walking into the Mage Arena after its gates despawn, from the fork gitlab.com/swazrgb/plutonium. A
  WebSocket connection for a `ws://` or `wss://` server address (`launcher.go`'s `dialServer`, over coder/websocket,
  ISC), and the launcher's token login (`-launcher`: the login on stdin, the world's RSA key read from the world, each
  account's script from its account file when one names it; the account files, scripts of the user's own, progress
  reports and `settings.toml` from the working directory, an account's own folder). `go.mod` asks for Go 1.23,
  coder/websocket's.

## Building

| Client | Task | Output | Needs |
|---|---|---|---|
| OpenRSC desktop | `:clients:desktop:jar` | `java/desktop/build/libs/Open_RSC_Client.jar`, run beside a `Cache/` | Java 11 or later to run, 27 among them |
| OpenRSC in a browser | `:clients:browser:assemble` | `java/browser/build/site/` (also `deploy/build-web-client.sh`) | |
| APOS | `:clients:apos:assemble` | `java/apos/build/apos/`: `java -jar bot.jar` there | Java 8 or later to run |
| IdleRSC | `:clients:idlersc:idlersc`; `:clients:idlersc:dist` the release's zip | `idlersc/app/build/libs/app.jar`; `java/idlersc/build/dist/client-idlersc.zip` | a Java 21 toolchain, the network (its own Gradle 8.14 wrapper) |
| rsc-c | `:clients:rsc-c:mudclient`; `:clients:rsc-c:mudclientWindows`; `:clients:rsc-c:dist` the release's zips | `native/rsc-c/build/rsc-c/native/mudclient` beside its `cache/`; `.../windows/mudclient.exe`; `native/rsc-c/build/dist/rsc-c-<system>.zip`, Linux and Windows on Linux, both Macs on macOS | make, a C compiler, SDL2's development files, mingw-w64 (i686) for Windows, SDL2's framework on macOS (`-Prsc-c.sdl2Framework`), the network (mbedTLS's release) |
| Plutonium | `:clients:plutonium:plutonium`; `:clients:plutonium:dist` the release's zips | `go/plutonium/build/plutonium/plutonium`; `go/plutonium/build/dist/plutonium-<system>.zip` for Linux, Windows and both Macs | Go 1.23 or later |

The first three are part of `assemble`; the last three are not, as they need what the build does not provide. rsc-c's
other targets (the web with Emscripten, Android, the consoles) are its own `Makefile.*` and `build-*.sh`, run by hand in
its folder. The Android client builds with its own Gradle build, in `openrsc/Android_Client`.

The browser client is TeaVM's compile of `Client_Base` as it is, beside `java/browser`'s platform code (the canvas, the
WebSocket, the cache over HTTP); `java.net.Socket` is supplied by a class library substitution (`orsc.teavm`). Its
cache is baked into the site at build time (CacheBaker): Client_Base's own, or `-Pfastrsc.clientCache=<dir>`.

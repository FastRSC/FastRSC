# fastrsc: the launcher

A design, and what milestones 1 to 3, 5 and 6 built of it (§13). The launcher is one double-click program that signs in with the
website, picks a realm, a world and a character, installs the game and bot clients from the latest GitHub release,
checks their signatures, and starts them logged in. Paths are relative to the repo; `B/` is
`backbone/src/main/java/fastrsc/backbone/`, `W/` `web/src/main/java/fastrsc/web/`, `L/`
`launcher/src/main/java/fastrsc/launcher/`.

## 1. Decisions

The user's, 2026-11-30 to 2026-12-02. The launcher's tunnel (`docs/launcher-tunnel.md`, the user's, 2026-12-04)
overrides those its §9 lists: every client connects to the launcher, which carries it to the worlds.

- **The launcher ships every client:** OpenRSC's Java client, rsc-c, IdleRSC, APOS and Plutonium, each built from
  fastrsc's `clients/` (§3). The site offers exactly three ways to play: the map, Play in browser, and the launcher.
- **It is a download with Java inside:** per system, the launcher and a whole runtime that every Java client runs on
  too: one JDK 27, the newest, "so we're future proof"; the clients that needed the removed Applet API are off it (§9.2).
  No "install Java" step. A bare jar is the fallback (§7).
- **The release is a GitHub release** of the public repo FastRSC/FastRSC, built and attested on GitHub's runners and
  signed at home (§6). Nothing for it on the website or its host.
- **No paid signing:** no Apple or Windows certificate. macOS apps are signed ad hoc, so Apple Silicon runs them; the
  player allows the app once (§7).
- **It has a world picker,** and signs in with the website (SSO). A character's name is all a client needs to log in.
- **WebSocket only:** every public game connection is `wss://` through Cloudflare's tunnel. Every client the launcher
  ships opens a WebSocket of its own; a local bridge only where a client cannot (§9).
- **No game password.** Tokens are the only way a player logs in. No client, launcher screen or flow asks for or stores
  one. The server's password path stays as it is (upstream parity, the replays), unused publicly.
- **One token per sign-in.** It opens every character of the user in every realm, as the login's password, and the
  launcher's API. It is got once by SSO and stored. Launchers and runners both get one; the bot transport takes it too.
- **A device-code flow is the only sign-in,** the launcher's and a runner's on a headless box alike: the code is typed
  on the website's `/link`, never carried by an address, so no approval is a click on someone else's link (§4.3).
- **Sessions, each revocable:** the account page lists the browser sessions and the launchers and runners signed in.
  Revoking one logs out the characters it logged in (§5.3). "Log out everywhere" stays.
- **A session expires only when unused** (90 days, runners too). One in use never does.
- **APOS ships with Jagex's `rsclassic.jar`,** as the RSC scene does (§9.1).
- **The user designs the site.** A page this needs is minimal and terse, and its layout is shown before it is built
  (§4.4; the Sessions card approved as drawn).

## 2. Overview

```
            browser (signed in with Discord)
              │ the code typed, Approve        ┌──────────── website (fastrsc-web) ─────────────┐
              ▼                                │ /link             the approval page             │
launcher ──── device code, then polls ───────▶ │ /api/launcher/*   the session token, characters, │
   │  ◀────── the session token (once) ─────── │                   worlds' addresses            │
   │                                           └─────────────────────────────────────────────────┘
   │  release.json + .sig, then each file ───▶ GitHub release (FastRSC/FastRSC, latest)
   │
   ▼  per launch: stdin address, account, token
client process ──▶ wss://<site>/ws/<world> ── login: name + the session token ──▶ world
```

The launcher holds one token, its session's. It calls the API with it and hands the same token to each client it
starts; since the tunnel (docs/launcher-tunnel.md §6) it signs the realm's link in with it, in HELLO, the one place a
token logs in (D-bot-transport).

## 3. Where the code lives

- **The launcher: `launcher/` in fastrsc.** The API and the launcher change together, and one build tests the launcher
  against the real website (`LauncherEndpointsTest` runs the launcher's sign-in against `WebFixture`). It stands alone
  but for the two modules it shares with the server, `:prelogin` (the login's decoding) and `:net` (the connection
  layer its local ports run on, `docs/launcher-tunnel.md` §4), and rsc-map-renderer's `bot-link`; FlatLaf, its look,
  and zstd-jni are packed into its jar (`launcher/build.gradle.kts`), which runs on Java 26 or later.
- **The clients: `clients/` in fastrsc,** each a `git subtree --squash` folder (`clients/README.md`). The release (§6.4)
  builds every client from `clients/` and signs it from the same commit, so one commit names the server, the website,
  the launcher and every client a player gets. No client is distributed from a repo of its own.

## 4. Tokens

### 4.1 The session token

A row of the login tokens (`V15__login_tokens.sql`, `V18__launcher.sql`, `B/store/SessionTokenRows.java`), beside the
browser client's kind.

| | |
|---|---|
| What | 20 characters of `[A-Za-z0-9]`, 119 bits: the browser kind's shape (`SessionTokens`), which every client's password block carries unchanged, so the world's lookup keeps its shape |
| Kind | `launcher` or `runner`, each signed in by a device code (§4.3) |
| Stored | its SHA-256, the user, no account, no realm, a label (the launcher's: its system and `launcher`, such as `Linux launcher`, `(headless)` after it for the `tunnel` mode; at most 64 characters), made, last used, the last address, its expiry |
| Scope | every account of the user, in every realm; the launcher's API (§4.2) |
| Lifetime | 90 days unused (`site.launcher_idle_days`). Every API call, every login it opens and every logout of one restart the 90 days; while a character it logged in plays, its world restarts them once a minute when half are gone (`SessionTokenRows.keepOpen`), so a session in use never ends. A lapsed session a world still holds a login of is listed on the Sessions card and never swept; the others are deleted at each device code (`SessionTokenRows.sweep`) |
| Revoked by | its own Sign out; the user on the account page; "log out everywhere"; a ban; a write of the game password (the V15 trigger), in game or by the operator, which logs its characters out as a revoke does |
| Not revoked by | a website logout |
| Revoking logs out | the characters it logged in, whose game session is still that login (`game_sessions.token_hash`, §5.3) |

The world's login read changes in one place: `SessionTokenRows.OPENS` matches a token row of the account **or of none**
(`t.account_id = a.id OR t.account_id IS NULL`), still the account's user's, of the realm or of every realm. A token
with no account opens the user's every account; the shape, the hash, the one read and every answer are as before.

### 4.2 What the token can and cannot do

The token sits in third-party bot clients' processes, so it opens only what a client needs.

| It can | It cannot |
|---|---|
| log in any character of its user, in any realm, as the login's password (the game wire and the bot transport's OPEN) | anything on `/api/me/*`: link or unlink a login, list or revoke sessions, the history, log out everywhere, set the game password, make or delete an account |
| `GET /api/launcher/me`: the user's name as the website shows it, its own session, the user's characters (name, realm, levels, where online), the worlds' addresses | approve another launcher or runner (`/api/launcher/link` takes the website's cookie alone) |
| `POST /api/launcher/signout`: revoke itself | mint a browser client's token (`/api/play/token`), or any other token |
| | anything on `/api/staff/*`, whatever the user's rank |
| | stand in for a website session: the website reads its session from the cookie alone (`StaffAuth.token`) |

A bot script can still play every character of the user, which is what a token that logs them in is. Revoking the
session ends that and logs them out.

### 4.3 Signing in: a device code

The launcher and a runner sign in alike, by a device code (RFC 8628); there is no other way.

1. It posts `{label, kind}` (`launcher` or `runner`) to `POST /api/launcher/device`: `{deviceCode, userCode,
   verificationUri, expiresIn: 600, interval: 5}`. The user code is 8 letters without look-alikes
   (`BCDFGHJKLMNPQRSTVWXZ`, 20^8, 35 bits), shown `WDJB-MJHT`; the device code is 256 random bits, kept as its SHA-256.
2. The launcher shows the code large, under one line, `Enter this code at <site>/link`, and opens the browser at
   `<site>/link`; a runner prints the same. No address ever carries the code (no `verification_uri_complete`, no
   `?code=`): an approval is never a click on a link someone sent.
3. On `/link`, behind the website's sign-in (`SignInGate`), the user types the code, sees the address that asked and how
   long ago, and presses Approve, or Cancel, which refuses it on the server (`/api/launcher/deny`) and spends the code.
4. It polls `POST /api/launcher/token {deviceCode}`: `authorization_pending`, `slow_down` (sooner than 5 s; the launcher
   adds 5 s), `expired_token`, `access_denied` (the launcher stops at once and is just not signed in), or the session's
   token, once.
5. Signed in, the launcher shows the website account's name beside Sign out (`/api/launcher/me`'s `user.name`), so a
   code approved into someone else's account shows at once.

Typing the code:

- **Forgiving:** any case; spaces and dashes ignored.
- **No hint:** a code unknown, lapsed, approved or spent gets one answer, 404 `that code is not one waiting: check it and try again`.
- **Per code:** looked up more than 5 times (Next and Approve each count), it is spent; 10 minutes at most.
- **Per user:** 10 codes that match none in 10 minutes, and the user's lookups answer 429 until the window ends; each
  lookup is counted before it is made and taken back on a match, so lookups at once never pass 10.
- **Per address:** `RateLimit`'s 20 writes a minute on `/api/launcher/device`, `/link` and `/deny`. The poll is held to
  its interval by its device code (`slow_down`) instead, so launchers behind one address sign in side by side.
- **The label** the launcher or runner sends (the launcher's `<system> launcher`, `Windows launcher`, `macOS launcher` or
  `Linux launcher`, with ` (headless)` after it in the `tunnel` mode: never the host name) is at most 64 characters with no control, format
  (bidirectional or invisible) or line-separator character; it names the session on the Sessions card, never on `/link`.

### 4.4 The site's pages

Behind `site.launcher` (off by default: every route below answers 404, and neither page exists).

`/link` (built, as the user approved it), one card about 420 px wide, the page's width on a phone:

```
Sign in to FastRSC
Enter the code shown in the launcher.
[T][K][P][P] – [Z][R][T][S]
[            Continue            ]
```

Eight boxes in the monospace face, in capitals, the first focused: typing moves on, Backspace goes back, the arrows
move, a paste into any box fills all eight (`tkpp-zrts`, `TKPPZRTS`, spaces and all). Continue (the gold primary, Enter
too) once all eight are filled. Any failure (a wrong, lapsed or spent code, 404 or 429) shakes the boxes once (not
under reduced motion) and says `That code didn't work.` below them, announced. Then the same card:

```
Sign in to FastRSC?
<address> requested access 1 min ago
Only approve this request if you initiated it.
[Approve]  [Cancel]
```

The address and the age (`just now`, `N min ago`, `N h ago`) are the server's (`ip`, `ageSeconds`). After Approve
`Signed in. You can close this tab.`, after Cancel (the sign-in refused on the server) `Cancelled.`, a refusal its
message. The page reads no parameter.

**`/account`, Sessions (built, as the user approved it).** A card between Account and History; each row a session,
newest use first; this browser's first, with no Revoke (Log out is its revoke):

```
Sessions
  ▢ This browser   Firefox    203.0.113.4    now
  ▢ Browser        Chrome     198.51.100.7   2 h       [Revoke]
  ▣ arch-pc        Launcher   203.0.113.4    5 min     [Revoke]
  ▣ vps-1          Runner     192.0.2.10     1 d       [Revoke]
                                          [Log out everywhere]
```

- The columns: the name (a browser's from its User-Agent, a launcher's or runner's label), the kind, the last address,
  how long since its last use.
- "Log out everywhere" is this card's foot; Account keeps Log out. A phone hides the address, as History does.
- `Account.tsx` (`Sessions`), from `GET /api/me/sessions`, `POST /api/me/sessions/{id}/revoke` and
  `POST /api/me/launchers/{id}/revoke`.

### 4.5 The API

JSON; errors `{"error", "message"}` as the users API's. Every answer `no-store`.

| Route | Auth | What |
|---|---|---|
| `POST /api/launcher/device` `{label, kind}` | none | `{deviceCode, userCode, verificationUri, expiresIn, interval}`; `kind` the runner's when left out; 400 a kind other than `launcher` or `runner`, a label empty, over 64 characters or with a control, format or line-separator character |
| `POST /api/launcher/link` `{userCode, approve}` | cookie | `{label, ip, ageSeconds}`: the sign-in waiting, approved when `approve`; 404 alike for every code none waits with; 403 a banned user; 429 after 10 misses in 10 minutes |
| `POST /api/launcher/deny` `{userCode}` | cookie | `{}`: the sign-in refused, its code spent; 404 and 429 as `/link`'s |
| `POST /api/launcher/token` `{deviceCode}` | none | `{token, session: {id, label}}`; 400 `authorization_pending`, `slow_down`, `expired_token`, `access_denied` |
| `GET /api/launcher/me` | token | `{user: {label, name}, session: {id, kind, label}, characters: [{id, account, realm, combatLevel, totalLevel, online, lastSeenMs}], worlds: [{world, realm, players, full, address}]}`; 401 a token unknown or lapsed |
| `GET /api/launcher/worlds` | token | `[{world, realm, players, full, address}]`, as `/me`'s `worlds`: `players` null while the world is down, `address` its JVM's link (`docs/launcher-tunnel.md` §6); 401 as `/me`'s |
| `POST /api/launcher/signout` | token | its session revoked, its characters logged out |
| `GET /api/me/sessions` | cookie | `{current, sessions: [website sessions], launchers: [{id, kind, label, createdMs, lastUsedMs, lastIp}]}`: a launcher's `id` its handle |
| `POST /api/me/sessions/{id}/revoke` | cookie | a website session ended, this one too (its cookie dropped); the characters its browser tokens logged in logged out; 404 another user's |
| `POST /api/me/launchers/{id}/revoke` | cookie | a launcher's or runner's session, by its handle, revoked, its characters logged out; 404 another user's |

No answer carries a row's id. A launcher's or runner's session is named by its handle (`session_tokens.handle`, 32 random
hex characters, as a website session's id is), a character by its account's name and its realm.

The `id` of `/token`'s and `/me`'s `session` and of each of `/me`'s `characters` stays a whole number: a released
launcher reads both with `Json.number`, which fails on anything else or on none, and sends no version a server could
tell it by, so the field keeps its type and holds an opaque number, the first 52 bits of the SHA-256 of the session's
handle, or of `<realm>/<account name in lower case>` (`LauncherEndpoints.legacyNumber`). It is the same session's or
character's at each call, as a released launcher's saved choice of character needs, and no row's id. This launcher
reads neither: it keys a character by its account and realm.

The token travels as `Authorization: Bearer`, never in a URL. The device, link and deny routes are rate limited per
address (`RateLimit`); the token route by each device code's interval.

## 5. Security

### 5.1 On the player's machine

| OS | The token's file | Protection |
|---|---|---|
| Linux, BSD | `$XDG_CONFIG_HOME/fastrsc/launcher.properties`, else `~/.config/fastrsc/` | directory 0700, file 0600, written to a temporary file in the same directory and moved over |
| macOS | `~/Library/Application Support/fastrsc/launcher.properties` | the same modes |
| Windows | `%APPDATA%\fastrsc\launcher.properties` | an ACL of the owner alone, inheritance off |

- The OS keychain is left out: it guards the token from other programs of the same user only on macOS, needs native
  code, and every client the launcher starts holds the token in memory anyway.
- **Never in a URL, a log or an argument:** no address carries a code or the token; the token travels in JSON bodies, the `Authorization` header and a client's stdin; the website logs neither.

- **The bots' own folders:** APOS, IdleRSC and Plutonium, whose scripts, account files and settings their users
  edit, each name a `folder` in the manifest. The program stays in the launcher's data folder, replaced whole at each
  release; the user's files are in `~/FastRSC/<folder>` (`APOS`, `IdleRSC`, `Plutonium`), which no update reaches.
  At each Play the launcher makes the folder if it is missing and writes `run-<id>.sh` (`run-<id>.cmd` on Windows) in
  it, which starts the installed program in the script's own folder and gives that folder as the user's: a Java bot by
  `-Dfastrsc.folder=<it>`, Plutonium by its working directory. Nothing else there is touched, and the folder is not
  special: a copy of it anywhere, script and all, runs as its own, so a user can run several, each with its own files.
  For a bot the launcher starts (APOS, IdleRSC), a **Script folder** button beside the client readies the folder as
  Play would and opens it, with no character or world needed.
  - **The stock scripts** are in the install, so each bot offers them all as it is; a script of the user's own beside
    them is offered too, and one named as a stock script is used in its place. Their sources are laid out in the
    folder's `examples/` (`Launch.examples`, from the install's `examples` or, Plutonium's, `scripts`), to read and copy
    from: at each Play where the release's differ from what it last laid out there, a file it wrote that the user has
    not changed (its SHA-256 as `.fastrsc-examples` records it) is replaced, or deleted where the release dropped it;
    a file the user changed or added is kept. A release skipped or several is no matter: it compares with what it
    wrote, not with a release.
  - **Sources compile themselves:** a `.java` file in the folder's scripts is compiled by the bundled runtime, which
    has the compiler (`jdk.compiler`, about 13 MB), into `.compiled/<sha256>` of the folder, the SHA-256 of the
    sources, the classpath and the Java: sources as they were are not compiled again, and sessions starting at once
    each compile apart, the first to finish kept; a compile more than a day old is deleted. Sources that do not compile
    print their errors to the session's log. APOS looks again before it lists or starts a script, so an edit takes at
    the script's next start, the scripts as they last compiled while the sources do not; IdleRSC reads them once, at
    its own start.
  - **APOS** reads its accounts, `bot.properties`, screenshots and scripts from the folder: sources in
    `script/src/main/java` (`UserScripts`), compiled ones in `script/out`, both before the installed ones.
    **IdleRSC** reads its accounts there, and the user's scripts from its `scripts`: sources, classes in their
    packages' folders (`scripts/scripting/idlescript/My.class`) or jars of them, a script class there before the
    installed one of its name (`bot.UserFolder`). They are defined in IdleRSC's own class loader, in the installed
    scripts' packages, so an old script that reaches a package-private member of IdleRSC's (`IdleScript.controller`)
    runs as a stock one; a loader defines a class once, so an edit takes at IdleRSC's next start. The jar's manifest
    opens `java.lang` for it (`Add-Opens`). Started by the launcher, each runs in its folder, as its run script does,
    its sessions sharing what they write there (IdleRSC's `Cache`, whose `discord_inuse.txt` lets one session alone
    load the Discord library) as upstream's run from one folder do; `workdir` is for a launcher that knows no folder.
  - **Plutonium** is run by hand, headless (`byHand` in the manifest): Play readies its folder and opens it, starting
    nothing. Run with no account given, it keeps its user's files in its working directory, its own scripts before the
    installed ones, and runs every account file there that is enabled.
  - **Logins are the machine token** (`docs/launcher-tunnel.md` §5, §8), on `127.0.0.1` at the realm's port: each
    bot's password in its own account files, the Java client's in `FASTRSC_TOKEN_FILE` (default `~/FastRSC/.token`).
    IdleRSC reads it again at each login. Anyone who can read those files can play the user's characters until the
    token is revoked.
  - **Account files:** the manifest's `accounts` (`idlersc`, `apos`, `plutonium`) names the form of a bot's own; the
    launcher makes one in its `accounts/` for each of the user's characters of the realms the bot plays that has none,
    with no password, and never touches one there. A Plutonium account made at a Play is enabled for the character
    played alone. `scripts` names the folder of the user's own scripts, made when missing.
  - A launcher that knows neither key runs each in its `workdir` as before, so they are apart from it.

### 5.2 Handing a client its login

Replaced by the tunnel (`docs/launcher-tunnel.md` §4, §8): a client logs in to `127.0.0.1` at its realm's port with
the machine token as its password, from its own config file, which the launcher writes; the website's session token
never leaves the launcher. A started client gets `FASTRSC_TOKEN_FILE` and nothing on its standard input or command
line; no client but the browser client opens a WebSocket of its own.

### 5.3 A token compromised

- **The token leaked** (a bot's folder shared, a malicious script) opens every character of the user until revoked.
  The account page shows each session's last use and address; revoking it, or "log out everywhere", ends it.
- **Revoking logs out.** A world's claim of a login a token opened records the token's hash on the account's game session
  (`game_sessions.token_hash`, for that epoch alone: every statement that moves the epoch on clears it). Revoking a token, ending a website session (its browser tokens), "log out everywhere" and a
  launcher's own Sign out find the accounts whose held session still names the token and log each out where it plays
  (`Accounts.logOut`, D-self-service-logout): an ordinary logout request, then the connection closed, so a fight or a
  duel holds the player as it holds a client that went away, never a kick, which would be a way out of one. A later
  login by another token or the password changes the epoch, so nothing else is logged out. A game password written (in
  game, on the website, or copied by staff's `::copypassword`) logs out the same way before the V15 trigger revokes.
- **A revoke racing a login.** The world's claim moves the token's expiry and records the token on the game session in
  one transaction, and only while the token row is still there and open; a revoke locks the token rows first
  (`openedBy`, by hash order), then reads the game sessions, then deletes. So a claim either lands before the revoke, which logs it out, or finds
  no token, and the login is refused as a wrong password and its session released (`SessionTokenRefused`).
- **The website account** cannot be taken over with it (§4.2).
- **A tampered download** fails its SHA-256 against the signed manifest; a tampered manifest fails its signature; an
  older signed manifest is refused (§6.2). A compromised website or Cloudflare can withhold updates, not ship a build.

## 6. Distribution

### 6.1 Where the files are

The release is a GitHub release of the public repo FastRSC/FastRSC (the user, 2026-12-02): every file an asset of it,
built and attested on GitHub's own runners, then signed at home (§6.4). Nothing of it is on the website or its host.

| Asset | What |
|---|---|
| `release.json` | the manifest (§6.2) |
| `release.json.sig` | its signature (§6.3) |
| `fastrsc-launcher-linux-x64.tar.gz`, `fastrsc-launcher-linux-x64.flatpak`, `fastrsc-launcher-windows-x64.zip`, `fastrsc-launcher-windows-x64.exe`, `fastrsc-launcher-macos-arm64.zip`, `fastrsc-launcher-macos-x64.zip` | the launcher for each system, with its runtime (§7), and Windows' installer: what a player downloads first. Stable names: the play page links `releases/latest/download/<name>` (`LAUNCHERS` in `web/frontend/src/home/logic.ts`; Windows links the installer, macOS the arm64 zip) |
| every other | a file the manifest names, by its asset address and SHA-256 |

- **Every release is a new tag, and a published release never changes** (GitHub's immutable releases); the newest one
  marked latest is the one every launcher and the play page find.
- **The launcher reads `https://github.com/FastRSC/FastRSC/releases/latest/download/release.json`** and its `.sig`
  (`Main.RELEASE`): GitHub answers `latest/download/<name>` with the newest release's asset of that name. Chosen over
  the site because the launcher then needs no route, setting or file of the website's for its release, and a release is
  one GitHub action; a draft or prerelease is never "latest", so one is published by marking it latest.
- `--release <url>` reads another folder for a test (a local release beside `LauncherLocalHost`'s website, §14): an https
  URL, or http on this machine.
- **Each file the manifest names is an asset of the manifest's own release:** the manifest carries its `tag` and each
  file's asset name, and the launcher fetches `https://github.com/FastRSC/FastRSC/releases/download/<tag>/<asset>`, not
  `latest/download/`, so a launcher holding a manifest never mixes in a newer release's files (`SiteApi.file`). Read
  from any other folder (`--release`), the files are beside the manifest.

### 6.2 The manifest: the contract

`release.json`, UTF-8 JSON, at most 1 MiB. `tools/sign-release` signs the bytes as they are; the launcher reads them so
(`Release.parse`), and `ReleaseTool sign` refuses a manifest that does not read.

```json
{"format":1,"serial":3,"tag":"v3",
 "launcher":{"version":"1.0.1","os":"any","arch":"any","asset":"fastrsc-launcher.jar","sha256":"02f3…","size":77538,
             "runtime":"jdk-27"},
 "runtimes":[{"id":"jdk-27","os":"linux","arch":"x64","asset":"runtime-linux-x64.zip","sha256":"a4ba…","size":53292848,
              "java":"bin/java"},
             {"id":"jdk-27","os":"windows","arch":"x64","asset":"runtime-windows-x64.zip","sha256":"…","size":49236410,
              "java":"bin/javaw.exe"}],
 "clients":[{"id":"java","name":"Java client","version":"v3","runtime":"jdk-27","main":"Open_RSC_Client.jar","realms":[],
             "artifacts":[{"os":"any","arch":"any","asset":"client-java.zip","sha256":"027c…","size":7251034}]}]}
```

| Field | Rule |
|---|---|
| `format` | 1 |
| `serial` | given to `publish` explicitly and grows with every release. The launcher keeps the highest it took, with that manifest's SHA-256, in `release.seen` (its own file, written atomically before the manifest is used); it refuses a lower serial (a rollback) and the same serial with other bytes. Written under a file lock, synced, and never lowered. A record it cannot read is never taken as 0: the launcher refuses every update and says so. The GitHub releases start at 1 (none was published before) |
| `tag` | the release's tag, whose assets the files are |
| `launcher` | optional: `version` (1 to 4 dotted numbers), the jar, and the `runtime` id it runs on (or null) |
| `runtimes[]` | `id` (a plain name), one per `os` and `arch`; `java` the program inside the zip (a relative path of plain names) (`bin/java`; `bin/javaw.exe` on Windows, which opens no console) |
| `clients[]` | `id`, `name`, `version`, `runtime` (null for a native build), `main` (its jar or program, a relative path of plain names; a program's Windows build is `main` with `.exe`), `realms` (empty: every realm), `workdir` (optional: `install`, the default, runs it in its install's folder; `account` in a folder of its own per account, `instances/<id>/<account>` in the data folder, kept from version to version), `artifacts` |
| a file (the launcher, a runtime, an artifact) | `os` (`linux`, `windows`, `macos`, `any`), `arch` (`x64`, `arm64`, `any`), `asset`, `sha256` (64 lowercase hex), `size` (bytes; a download longer is cut off and refused) |
| a plain name | `tag`, `asset`, a runtime's and a client's `id` and `runtime`, and each part of `main` and `java`: `[A-Za-z0-9][A-Za-z0-9_.+-]*`, at most 128 characters; the asset is a stable name of `.github/release-assets.txt` |
| a zip | unpacked into the artifact's folder (no entry may leave it); any other file is kept as `main` |

### 6.3 The signature: the contract

- **Ed25519** over the exact bytes of `release.json`, from the JDK: no library.
- `release.json.sig`, ASCII, three lines:

```
fastrsc-release 1
key <the first 8 bytes of SHA-256(the 32-byte raw public key), lowercase hex>
<the 64-byte signature, standard base64>
```

- **The public key is compiled into the launcher** (`ReleaseKeys.TRUSTED`, raw 32 bytes in base64), a list, so a key
  can be added in one release and dropped in a later. Live: `sdVf2pYy625FOBhJ6JymF6AX3WLhbxSWIKo5farqd2M=`.
- **The private key** (PKCS#8 DER, owner-only) is at home only, never on a runner. Lost, installed launchers are
  stranded until downloaded again.

### 6.4 Releasing

1. **GitHub's runners** build every client from `clients/` and the launcher's jar; on ubuntu-latest,
   `tools/launcher/package fetch` and `tools/launcher/package` build every system's launcher package and runtime (§7).
   Each file is attested and uploaded to a draft release under its stable name. The launcher's version is the tag's
   (`v0.1.0` builds `0.1.0`; the workflow refuses a tag that is not `v<major>.<minor>.<patch>`), set at build time
   (`-PlauncherVersion`); a build outside a release is `0`, older than any release.
2. **At home, `tools/sign-release`** checks the draft and writes the manifest with the launcher's `ReleaseTool`, nothing
   typed by hand:

   ```sh
   java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool spec .github/release-assets.txt <draft's files> <tag> > <draft's files>/.release-spec.json
   java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool publish <key> <draft's files>/.release-spec.json <out> \
       --previous <the latest release's release.json>      # or --serial <N>, the first release's --serial 1
   ```

   `spec` takes the launcher's catalog (`launcher/src/main/resources/fastrsc/launcher/release-catalog.json`: which
   assets are the launcher, the runtimes and each client, with their `id`, `java`, `main` and the like), each asset's
   `os` and `arch` from the asset list, the launcher's version from its jar, and the tag as each client's version; it
   refuses when an asset it names is not listed or not among the files. `publish` writes `<out>/release.json` and its
   signature, its serial given: `--serial N`, or `--previous` the latest published manifest, whose serial it takes one
   past. Nothing is read from `<out>`, so a lost folder never restarts the serial. `ReleaseTool sign <key> release.json`
   signs a manifest made otherwise, its bytes unchanged.
3. The manifest and signature are uploaded to the draft, and it is published as latest.

A new client in the release is a row in the catalog. For a local release, the same `publish` with a hand-written spec
whose `file`s are anywhere writes the files, the manifest and its signature into one folder (§14).

### 6.5 The launcher updating itself

- **The package's launcher is the bootstrap.** A fetched release naming a newer launcher has its jar and its runtime
  installed into the data folder (`launcher/<version>/`, `runtimes/<id>-<sha>/`), each checked against the manifest, and
  `launcher/next.properties` written last. Then the launcher restarts into it at once (`Updater.restart`): the newer
  jar on its runtime, started as a handed-over launcher with the same arguments, and this one ends. Clients already
  running carry on: each is a process of its own, its login written and its input closed at its start, its output in
  a file. Should the restart fail, the status line says `Updated to 0.2.0: start the launcher again to use it.`
- **At the next start** the bootstrap checks the saved release's signature against its own keys again and the jar's
  SHA-256 against it, and starts the newer jar on the newer runtime in a process of its own (`Updater.handOver`). The
  handed-over launcher does not hand over again. Anything wrong, and the bootstrap runs itself.
- The files the user installed are never written (Windows locks them; macOS seals an app).
- A newer launcher carries new trusted keys, so a key rotation reaches installed launchers; a new runtime reaches them
  the same way, so a JDK security update is a release, not a reinstall.

## 7. Packaging and runtimes

**One runtime, JDK 27** (the user, 2026-12-02: "make it ship on 27 so we're future proof"), the JDK fastrsc runs on, for
the launcher and every Java client. Java 26 dropped `java.applet`, which three clients used (§9.2); each is off it now.
Temurin 27.0.1.1+4 for Linux x64, Windows x64 and macOS arm64. Temurin builds no macOS x64 JDK 27, so Intel Macs get
Azul's Zulu 27.0.1.1+4 (the same OpenJDK update, GPLv2 with the Classpath Exception, free to redistribute).

The runtime is jlinked: `java.se`, `jdk.unsupported` (JNA), `jdk.crypto.ec`,
`jdk.zipfs`, `jdk.charsets`, `jdk.localedata`, `jdk.net`, `jdk.accessibility`; Java debug attributes, headers and man
pages stripped, zip-6. Its notices ride in it (`legal/`, and the JDK's `NOTICE` as `NOTICE-jdk`).

**One script builds all four on Linux x64**, the release's on GitHub's ubuntu-latest runner (§6.4) and a local one alike:
`tools/launcher/package [<target>...]`, after `./gradlew :launcher:jar`, with no secret. `$JAR`, `$OUT` and `$CACHE` name
the jar, the output folder and the downloads' cache (`$FASTRSC_DATA/launcher-jdks`, `$FASTRSC_DATA` defaulting to
`~/projects/openrsc/fastrsc-data`). The packages are the app folders, zipped.

**Windows also gets an installer,** `fastrsc-launcher-windows-x64.exe`, which jpackage makes on the release's Windows
runner (`release.yml`, "Launcher installer (Windows)") with the WiX Toolset: the same jar, modules and jlink options as
the zip, installed for the user alone (no administrator), with a Start menu entry and a desktop shortcut, and a fixed
upgrade id, so a later installer replaces the earlier install. It is what the play page links for Windows; the zip stays
for those who would rather unpack it. Neither carries an icon of its own yet. No msi or dmg.

**Linux also gets a Flatpak,** `fastrsc-launcher-linux-x64.flatpak` (`io.github.fastrsc.Launcher`), which
`tools/launcher/flatpak` makes from the Linux app on the release's Linux runner: the app as it is, on the Freedesktop
runtime (25.08, from Flathub, which the bundle names, so `flatpak install --user` fetches it where it is missing), with
the network, X11, IPC, sound and the GPU. Inside the sandbox `XDG_DATA_HOME` is `~/.var/app/io.github.fastrsc.Launcher/data`,
so the data folder, and the updates, clients and runtimes in it, are there; rsc-c takes the runtime's SDL2, and the
browser opens through Flatpak's portal. Not on Flathub: a bundle on each release, updated by the launcher itself.

| Target | Package | Runtime zip | What is in it |
|---|---|---|---|
| `linux-x64` | `fastrsc-launcher-linux-x64.tar.gz`, 54 MB | 53 MB | jpackage's layout: `FastRSC/bin/FastRSC`, `lib/libapplauncher.so`, `lib/app/` (the jar, `FastRSC.cfg`), `lib/runtime/` |
| `windows-x64` | `fastrsc-launcher-windows-x64.zip`, 50 MB | 49 MB | `FastRSC/FastRSC.exe` (jpackage's GUI launcher, no console), `app/`, `runtime/` |
| `macos-arm64` | `fastrsc-launcher-macos-arm64.zip`, 49 MB | 48 MB | `FastRSC.app`: `Contents/MacOS/FastRSC`, `Info.plist`, `PkgInfo`, `Resources/FastRSC.icns`, `app/`, `runtime/Contents/{Home, Info.plist, MacOS/libjli.dylib}` |
| `macos-x64` | `fastrsc-launcher-macos-x64.zip`, 50 MB | 49 MB | the same, x86_64 |

How the script does what jpackage would, on Linux:

- **The runtime:** jlink links any system's runtime from that system's `jmods` (Temurin publishes them apart for 27: its
  JDKs are linkable runtimes with none inside). jlink links only its own build: a Linux Temurin 27.0.1.1+4 links the
  Temurin targets, a Linux Zulu 27.0.1.1+4 the Intel Mac's.
- **The program that starts it:** the target JDK's own jpackage launcher (`jdk.jpackage`'s resources,
  `jpackageapplauncher`, `jpackageapplauncherw.exe`), in jpackage's layout, configured by `app/FastRSC.cfg`, as jpackage
  configures it. No icon or version resource is patched into the Windows program (that needs Windows' resource API).
- **macOS signing, ad hoc:** every Mach-O file and the bundle, by rcodesign 0.29.0. Apple Silicon runs no unsigned code;
  ad hoc is enough to run. The JDK's binaries keep their hardened runtime and Temurin's own entitlements (`allow-jit`,
  `allow-unsigned-executable-memory`, `disable-library-validation`), as jpackage's apps do.
- **Every download is pinned** by SHA-256 in the script (Adoptium's and Azul's published sums; the `.sha256.txt` beside
  each Temurin asset agrees), cached on the data volume.

**No paid signing** (the user, 2026-12-02). macOS warns about an app from an unidentified developer the first time:
on macOS 15 and later the player opens System Settings, Privacy & Security, and presses Open Anyway once; before 15,
right-click the app and Open. Windows SmartScreen says "Windows protected your PC" for an unsigned program: More info,
Run anyway. Files the launcher downloads itself (clients, runtimes, updates) get no quarantine mark, so neither system
asks again.

**What was run:**

| Target | Run |
|---|---|
| `linux-x64` | unpacked fresh: signed in, installed the JDK 27 runtime and the Java client, logged in (answer 64) |
| `windows-x64` | under Wine 11.23: `FastRSC.exe` started the Windows JDK 27 runtime, signed in through the browser, installed the Windows runtime, started the client on its `javaw.exe`, logged in |
| `macos-arm64`, `macos-x64` | not run (no Mac): the layout matches jpackage's, every Mach-O file is signed ad hoc (rcodesign `print-signature-info`), the programs are Mach-O arm64 and x86_64 |

**The fallback:** the bare `fastrsc-launcher.jar` runs on any Java 26 or later (bot-link's); it installs the release's runtime for the
clients as the packages do, and hands over to a newer launcher on that runtime.

**The clients' Java:** the release's runtime for the system (installed once, shared), else the launcher's own;
`--client-java` overrides it for a test.

**rsc-c:** its Makefiles, in `:clients:rsc-c:dist`, each a zip of the client beside its `cache/`: Linux, and Windows
cross-built by its `Makefile.windows` with mingw-w64 (32-bit, beside its `SDL2.dll`), on Linux; both Macs on macOS
(`clang -arch`, beside SDL2's universal framework from its release, the linker signing ad hoc). The RSA is rsc-c's
own, so Linux needs the system's SDL2 alone.
**Plutonium:** `GOOS`/`GOARCH` builds, all four on Linux (`:clients:plutonium:dist`, no cgo), each a zip of the binary
beside its data; Go signs a darwin/arm64 binary ad hoc as it links it.

## 8. The world picker

1. **Realm:** the realms of `/api/site`, in the site's order.
2. **World:** the realm's worlds from `/api/worlds`, the busiest first; a full world can still be picked.
3. **Character:** the user's characters in that realm from `/api/launcher/me`, searchable, with combat and total level
   and where each is online.
4. **Client:** the clients the manifest offers for the realm, the Java client first.
5. **Play** installs the client and its runtime if needed and starts it with the session's token. The launcher
   remembers the last realm, world, character and client (no secret).

The window wears the site's look (`Theme`): FlatLaf's light theme over the site's light tokens (`tokens.css`), the
system's UI font as the site's `system-ui`, a top bar with the wordmark and the account, the picker in a card, Play the
gold primary button, the sign-in code centred in the card in the first of the site's monospace faces the system has,
and a download's progress as a slim bar under the status line. It stays light: FlatLaf cannot tell the system's light
or dark setting on every system. The site has no icon, so the window keeps the system's.

The addresses come from the website (`site.launcher_addresses`, `<world> <address>` lines): `wss://<site>/ws/<world>`
live, `tcp://host:port` for a test. An authentic client also needs the world's RSA key (APOS, rsc-c, Plutonium), which
each reads from the world's configs at start (the custom config request, opcode 19, answered on every world); the
address file grows to `ClientPointerTool`'s output (address, key, families taken) in milestone 3. rsc-c takes keys of
512 bits at most (its `rsa-tiny`'s products fit 1024 bits, its login block is 64 bytes): an authentic world's key stays
at `RsaKeyTool`'s 512, upstream's, and rsc-c refuses a larger one at start, naming its size.

## 9. The clients

Every one pads its password to 20 characters and maps anything outside `[A-Za-z0-9]` to `_`, so the token passes
through each unchanged. RSC has no character select: a character is its account's name in the world's realm. Custom
worlds take only the custom clients; authentic worlds take every family.

**Each client speaks plain TCP to the launcher's local port** (`docs/launcher-tunnel.md` §4, §8), by its own server
setting; the launcher carries it to the world. The browser client alone opens a WebSocket, its page's.

| Client | Password | Worlds button |
|---|---|---|
| Java client | `FASTRSC_TOKEN_FILE`, else `~/FastRSC/.token` (`LauncherHttp`) | `mudclient`, beside Ok and Cancel |
| IdleRSC | its account file's `account-password=`, read at each login (`Config#getPassword`) | its copy of the client's, the same |
| APOS | the Java client's, read at each login (`LoginWorlds#password`); its autologin, its account list's password | `LoginWorlds`, added to Jagex's login panel by `RemapApplet` |
| Plutonium | each account's `.toml` `pass =` | none: headless |
| rsc-c | `options.ini` `password` | the welcome screen's world list and the login screen, from the API (`WITH_LAUNCHER`) |

**Bot multi-account:** IdleRSC and APOS run one account a process, so a swarm is N launches with the one token.
Plutonium runs every file in `accounts/`: the launcher hands it N `account=` lines and the token once, or a runner uses
its token on the bot transport (§11).

### 9.1 Licences

| What | Licence | What it asks of us |
|---|---|---|
| Java client | AGPL-3.0 (OpenRSC) | the source offered: fastrsc's public repo at the release's commit; the notices kept |
| IdleRSC | GPL-3.0 | the source of what we ship (`clients/idlersc` at the release's commit), the licence beside the jar; shipped beside the launcher, not linked into it, so an aggregate |
| APOS | GPL-3.0 | as IdleRSC |
| apos-patcher | BSD-2-Clause | its notice and disclaimer kept |
| Plutonium | MIT | its copyright and permission notice kept |
| rsc-c | AGPL-3.0; SDL2 zlib | as the Java client; each notice beside the binary (`COPYING`, `LICENSE-SDL2.txt` where SDL2 is shipped) |
| FlatLaf (in the launcher's jar) | Apache-2.0 | its licence kept, as `META-INF/LICENSE-flatlaf` in the jar |
| The runtime (Temurin; Zulu for Intel Macs) | GPLv2 with the Classpath Exception | redistributed unchanged but for jlink's selection; its `legal/` and the JDK's `NOTICE` inside it |
| `fastrsc.applet` (§9.2) | AGPL-3.0, fastrsc's own | the `java.applet` API's names and signatures, written anew on `java.awt.Panel` |

**Jagex's material, shipped knowingly** (the user, 2026-12-02: "known and accepted as part of the status quo for
rsc"):

- APOS ships Jagex's `rsclassic.jar` (the 234 client, patched by apos-patcher), proprietary, under no licence that
  allows redistribution, and Windows DLLs (`Joker.dll`, `FOCREngine.dll`) of unknown origin and licence.
- Every client carries or downloads Jagex's RuneScape Classic data (models, sprites, maps, sounds), under no licence.
- The launcher makes fastrsc their distributor, as OpenRSC's own downloads are today.

### 9.2 Java 27: off the Applet API

Java 26 removed `java.applet`. Every Java client runs on the one JDK 27 runtime now:

| Client | What used it | The change |
|---|---|---|
| Java client | `ORSCApplet extends Applet` (`clients/openrsc/PC_Client`) | `extends Panel`, and `@Override` off its `init` and `stop`: 3 lines. `OpenRSC` calls `init` and `start` itself, and nothing calls an `Applet` method (it compiles at `--release 27`) |
| IdleRSC | the same class, copied (`clients/idlersc/client`), and `OpenRSC`'s `Applet` local | the same 3 lines, and the local typed `ORSCApplet`: 2 more |
| APOS | Jagex's `rsclassic.jar`: its game class `e extends java.applet.Applet` and calls `getParameter`, `getCodeBase`, `getAppletContext`; APOS's own `AVStub`, `AVContext`, `BotFrame` | nothing in `clients/apos` changes: the build rewrites `java/applet/*` to `fastrsc/applet/*` in `bot.jar` and `rsclassic.jar` as `dist` lays them out (`clients/java/apos/src/remap`, ASM's `ClassRemapper`, 6 classes in each), and `bot.jar` carries `fastrsc.applet`, the same API on a `Panel` (`clients/java/apos/src/applet`). It runs on Java 8 to 27 alike |

Each was run on JDK 27: the Java client logged in through the launcher (Linux, and Windows under Wine); APOS opened its
account frame and Jagex's client its welcome screen ("Started applet", 1143 frames of animation loaded); IdleRSC started
its client panel and fetched the server's configs. IdleRSC with no account file throws a NullPointerException in its
themes menu (`Main.customColors` null from `CLIParser`), on any Java: the launcher's `--launcher` mode always names an
account.

## 10. What still depends on the game password

The game password is upstream's: the world's own login, registration and in-game change keep and check it. No website
or launcher flow sets or shows it; live logins are login tokens.

| Where | What | State |
|---|---|---|
| `/account`'s Game password row, `PUT /api/me/game-password`, `/api/me`'s `gamePassword`, `site.game_passwords` | | removed |
| Play page, signed in | "Log in with any of your characters using your game password" | "Play with the launcher", or nothing (proposed) |
| `site.password_login`, `POST /api/auth/login`, the map's and staff pages' password forms | | removed: every website session is a provider's sign-in; tests sign in through a Discord stand-in (`FakeProvider`) |
| `users.password`, `password_salt` | upstream's game password and legacy salt, which the world's login checks | kept: the replays, the imported bank PINs' legacy salt and the load and operator test accounts log in by it |
| The trigger on `users` (V15) | a write of the password revokes every token | kept |
| `PUT /api/staff/users/{id}/game-password`, `UsersCli password` | | removed |
| `AccountsCli create` and `password`, the admin API's `PUT /v1/accounts/{name}/password` | the operator setting a test account's game password | kept |
| In-game registration and password change | `want_packet_register` is off in the authentic conf | turn it off in every realm's conf; the launched clients hide New User |
| `docs/2026-11-27-users-and-accounts.md` decision 4 ("the game protocol is unchanged") | | reword: a client logs in with a token, the password path kept for parity |

## 11. The bot transport

The bot transport's OPEN takes a token in the login tokens' shape and checks it with `SessionTokenRows.OPENS`
(`docs/bot-transport.md` §4, §12.3). With `OPENS` matching a row of no account, **a runner opens every account of its
user with its one session token and each account's name.** No change to the bot transport; its §4.3's per-account
tokens and rotation stay unbuilt. A runner signs in by the device flow (§4.3) and keeps its token in its config folder,
as the launcher does (§5.1).

### 11.1 Headless

`fastrsc-launcher tunnel` runs the launcher with no window, for a server with no display: the device code printed,
the ports and links held in the foreground, SIGTERM a clean stop; `token`, `characters`, `world`, `ports` and
`connection` do what the window does. Updates are checked at start and installed with `--update` for the next start
(`docs/launcher-tunnel.md` §10).

The program to run is the package's own:

| System | Headless | Run |
|---|---|---|
| Linux | `FastRSC/bin/FastRSC tunnel` (the `.tar.gz`) | unpacked fresh, no `DISPLAY` or `WAYLAND_DISPLAY`: the device code, the ports and a client's login through them; `token`, `characters`, `world`, `ports` and `connection` print to the terminal; SIGTERM exits 0 with the links closed |
| Windows | `FastRSC\runtime\bin\java.exe -jar FastRSC\app\fastrsc-launcher.jar tunnel` | not run: `FastRSC.exe` is jpackage's GUI launcher, with no console, so its output would go nowhere |
| macOS | `FastRSC.app/Contents/MacOS/FastRSC tunnel` | not run (no Mac) |

The launcher's folders follow Java's `user.home` (the account's home directory, not `$HOME`), as the window's do.

## 12. Milestones

| # | What | State |
|---|---|---|
| 1 | The launcher's skeleton: sign-in, the world picker, the signed manifest, the Java client started logged in; the API behind `site.launcher` | built |
| 2 | One session token; the device flow and `/link`; revocation logs out; the sessions API; self-update of the launcher and its runtime | built |
| 3 | The Sessions card; one JDK 27 runtime and every Java client off the Applet API; the four systems' packages cross-built on Linux; the release on GitHub Releases, its manifest and signature the contract for `tools/sign-release` | built (§13) |
| 4 | The release workflow on GitHub's runners (the publish agent's); `ClientPointerTool`'s addresses with keys; the first live release | M |
| 5 | IdleRSC and Plutonium, each with its WebSocket and `--launcher` | built (§13) |
| 6 | APOS (the game's socket rewritten) and rsc-c (native WebSocket and TLS, three systems) | built (§13) |

## 13. Built

On fastrsc branch `launcher`.

- **Schema** (`V18__launcher.sql`): the `launcher` and `runner` kinds of `session_tokens`, with no account, an id, a
  label and the last address (`V21__public_handles.sql`: a handle); `launcher_grants` (device codes, with the address that asked and the lookups);
  the opener of each game session (`token_logins`, folded into `game_sessions.token_hash` by V23); a ban also deletes
  the user's grants.
- **Backbone:** `B/admin/Launchers.java` (device, link with its limits, poll, resolve, sessions, revoke and logout);
  `SessionTokenRows` (`OPENS` of a row of no account, `mintSession`, the claim refused once revoked, the session's opener,
  `openedBy` locking first, `keepOpen`, `sweep`); `Accounts.logOut`, `endSessionOf`, `mapLogoutByToken`, `logoutUser` and a game
  password's write (`AccountRows.logOutTokenLogins`) logging out the characters its tokens logged in.
- **Website** (`W/LauncherEndpoints.java`, `SiteEndpoints` sessions; `site.launcher`, `site.launcher_addresses`,
  `site.launcher_idle_days`): the API of §4.5; `/link` (`LinkApprove.tsx`); the Sessions card
  (`Account.tsx`); the play page's "Download for <system>" links to the latest GitHub release's launcher (§6.1).
- **Launcher** (`launcher/`): `Main`, `Window`, `SignIn`, `SiteApi`, `MachineStore`, `Places`, `Release`,
  `ReleaseKeys`, `Installer` (clients and runtimes), `Launch`, `Updater` (§6.5), `ReleaseTool` (`keygen`, `public`,
  `spec`, `publish`, `sign`) and its catalog `release-catalog.json`, `Json`.
- **Packaging:** `tools/launcher/package` (§7).
- **The clients on Java 27** (§9.2): `clients/openrsc/PC_Client` and `clients/idlersc/client` off `java.applet`;
  APOS's jars remapped by `clients/java/apos`'s build.
- **The release key:** public `sdVf2pYy625FOBhJ6JymF6AX3WLhbxSWIKo5farqd2M=` in `ReleaseKeys`; no release signed yet.
- **Milestone 5, IdleRSC and Plutonium** (§9): each opens its own WebSocket and logs in with the launcher's token
  (`clients/README.md`, "Our edits"). The catalog names `client-idlersc.zip` (`IdleRSC.jar`, on the release's runtime,
  `workdir` `account`) and `plutonium-<system>.zip` for the four systems (`plutonium`, native); the release workflow
  builds them with `:clients:idlersc:dist` and `:clients:plutonium:dist`. `Launch` runs a client in its account's folder
  when the manifest says so, and finds a program's Windows build by its `.exe`. Run through the launcher against
  `LauncherLocalHost --ws` (§14): IdleRSC (in its own folder, `instances/idlersc/wren`) and Plutonium (Linux, and the
  Windows build under Wine) each logged in as `Wren` over `ws://` with the session's token (answer 64), Plutonium with
  the RSA key read from the world. Plutonium is for the realms whose worlds take the authentic clients alone (`"realms": ["authentic"]`): it speaks
  OpenRSC's own protocol (client version 10010) but reads a ground item without the noted byte a bank-notes world adds
  (`supportBankNotes`).
- **Milestone 6, APOS and rsc-c** (§9): the same, for the realms whose worlds take the authentic clients alone (`"realms": ["authentic"]`), each
  reading the world's RSA key from the world. The catalog names `client-apos.zip` (`bot.jar`, on the release's runtime,
  `workdir` `account`, as Plutonium's) and `rsc-c-<system>.zip` for the four systems (`mudclient`, native;
  `:clients:rsc-c:dist`, §7). Run through the launcher against `LauncherLocalHost --ws`: APOS and rsc-c (Linux) each
  logged in as `Wren` over `ws://` (Jagex's 235 client, and rsc-c's 204); rsc-c logged out to its login screen holding
  the token and logged in again from it. Outside the launcher, on the same stdin: rsc-c over `wss://` (refused against an
  untrusted certificate), and its Windows build under Wine over `ws://` and `wss://`. Not run: the macOS builds (no Mac).
- **Tests:** `LauncherEndpointsTest` (off by default; a launcher's and a runner's device codes, typed loosely, approved
  once; labels refused for hidden characters; one answer for every wrong code, a code spent after 5 lookups, a user
  barred after 10 misses; the token's shape and that it opens no website route; the user's name; sessions listed and revoked, website ones too;
  "log out everywhere" and a ban; the pages' sign-in gate; the launcher's own `SignIn` against the website);
  `SessionTokensEngineTest.Launcher` (on a running world, in a link's HELLO: the token logs in two characters of its user
  and no other user's, and on the game port nothing; revoking it logs both out, then HELLO refuses it; a revoke between a login's check and its claim refuses
  the login; a lapsed session in use is listed, not swept, and kept open by its world; a game password change logs out); the launcher's `ReleaseTest` (a spec from an asset list
  and the files; a manifest made elsewhere signed byte for byte; files fetched from the manifest's own tag; anything
  but an asset's name, a path out of its folder, tampering, rollback, a serial's other bytes, an unreadable record and
  unknown keys refused), `JsonTest`, `MachineStoreTest`,
  `UpdaterTest`; the frontend's `logic.test.ts` (the card's times and browser names).

## 14. A local run

`LauncherLocalHost` (web tests) runs a scratch database, one world of `rsccoleslaw.conf` (the Kimchi realm's conf) on TCP
(`tcp://127.0.0.1:43591`) and the website on `http://127.0.0.1:43620` with `site.launcher` on; it serves `<dir>/downloads`
at `http://127.0.0.1:43621/`, which stands in for the GitHub release.

```sh
./gradlew -Pfastrsc.mapRenderer=<an rsc-map-renderer checkout> :launcher:jar :web:testClasses :web:e2eClasspath \
    :clients:desktop:jar
tools/launcher/package linux-x64            # or windows-x64, macos-arm64, macos-x64; none for all four
java -cp launcher/build/libs/fastrsc-launcher.jar fastrsc.launcher.ReleaseTool keygen <dir>/dev.ed25519   # prints the dev key
java -cp launcher/build/libs/fastrsc-launcher.jar fastrsc.launcher.ReleaseTool publish <dir>/dev.ed25519 <spec.json> <dir>/host/downloads --serial 1
java --enable-native-access=ALL-UNNAMED -cp "$(cat web/build/e2e/classpath.txt)" fastrsc.web.LauncherLocalHost \
    --dir <dir>/host --data-root <an extracted data root>
tar -xzf launcher/build/dist/fastrsc-launcher-linux-x64.tar.gz -C <dir>
<dir>/FastRSC/bin/FastRSC --site http://127.0.0.1:43620 --release http://127.0.0.1:43621/ \
    --trust-key <dev key> --home <dir>/launcher-home
```

For the launcher's tunnel (`docs/launcher-tunnel.md`), `--worlds 2 --bot <port>` boots two worlds on the one JVM with
the bot transport on that TCP port, the website naming it as both worlds' address, and makes `Otto`, another user's
character; `--overrides "enforce_custom_client_version=false, client_version=10009"` runs them as the custom realm
runs live, for IdleRSC's 10009. `fastrsc-launcher tunnel --site http://127.0.0.1:43620` signs in by the device code as
the window does. With `--ws <port> --cert <cert.pem> --key <key.pem>` as well, the WebSocket port takes the links too
and the website names `wss://127.0.0.1:<port>/`, which a launcher reaches only trusting the self-signed certificate:
`fastrsc.launcher.TrustingTunnel`, on the launcher's test classpath, is the headless `tunnel` so, offering zstd even to
this machine.

For the clients' WebSocket, `--ws <port> --cert <cert.pem> --key <key.pem>` has the world take WebSocket connections on
that port too (TLS or plain) and gives the launcher `ws://127.0.0.1:<port>/` for it; any self-signed pair does:
`openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout key.pem -out cert.pem -subj /CN=localhost
-addext subjectAltName=DNS:localhost,IP:127.0.0.1`. The other clients' zips are `:clients:idlersc:dist`'s,
`:clients:plutonium:dist`'s and `:clients:rsc-c:dist`'s, and APOS's is `clients/java/apos/build/apos` zipped (§13), each a
client of the spec as the catalog names it; APOS and rsc-c take the `radium` realm (`--realm radium --conf
uranium.conf`). On Tutorial Island the 235 client's options panel takes a click on "Click here to logout" only in its
top six pixel rows: its click area stops 265 pixels below the panel's top, and the "Skip the tutorial" line pushes the
logout line past it. A click lower sends nothing, on any server. rsc-c takes a self-signed certificate for `wss://` from `SSL_CERT_FILE`.

`spec.json` names a `tag` and `launcher/build/dist/runtime-<target>.zip` per system (`"java": "bin/java"`, `"bin/javaw.exe"` on
Windows), the Java client's zip (`clients/java/desktop/build/libs/Open_RSC_Client.jar` and
`clients/openrsc/Client_Base/Cache/`, `"runtime"` that runtime) and optionally a launcher jar of a higher
`Implementation-Version` to see the update. `--release` and `--trust-key` are for a test: a key given on the command line
is trusted only for a release on loopback. Press Sign in, then in the browser Log in with Discord: the host's Discord stand-in
lists `Wren`, who it grants as; type the launcher's code and Approve. On Windows under Wine: `wine FastRSC.exe` with the same options, from the unpacked
`fastrsc-launcher-windows-x64.zip`.

## 15. Open questions for the user

1. **Windows program details** (§7): the cross-built `FastRSC.exe` carries jpackage's generic icon and no version
   resource (they need Windows' resource API). Leave it to the GitHub Windows runner's jpackage, which sets both, or
   patch them on Linux (e.g. with `rcedit` under Wine)?
2. **Intel Macs** (§7): Temurin builds no macOS x64 JDK 27, so they get Zulu 27, as built; and the play page has one
   link per system, the arm64 one for macOS. Keep Intel Macs (a second macOS link, or a universal app made by `lipo` from
   both), or drop them?

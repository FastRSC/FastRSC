# FastRSC: running a game client or bot through the local launcher

Written by the FastRSC launcher, which rewrites it whenever it differs: edits are replaced.

This folder (normally `~/FastRSC`) is where the launcher keeps what clients use on this machine. The launcher is a
local server: every client, the bundled ones and your own, connects to it on `127.0.0.1`, and it carries the login to
the world. A client never connects to a world itself.

## This machine's values: `launcher.json`

Read `launcher.json`, beside this file, for every machine-specific value. The launcher rewrites it at each start and
whenever a value changes: edits are replaced.

```json
{
  "_written_by": "the FastRSC launcher, ...",
  "launcher_version": "0.3.0",
  "folder": "<your home>/FastRSC",
  "token_file": "<your home>/FastRSC/.token",
  "host": "127.0.0.1",
  "rsa_exponent": "65537",
  "rsa_modulus": "<decimal>",
  "realms": [
    {
      "key": "radium",
      "name": "Radium",
      "folder": "Radium",
      "port": 43594,
      "listening": true,
      "api": "http://127.0.0.1:43594",
      "authentic_clients": true
    }
  ]
}
```

- `folder`: this folder. `realms[].folder`: the realm's folder in it.
- `token_file`: the file holding the machine token, the password of every login and the key of the HTTP API.
- `host` and `realms[].port`: where a client connects for that realm. One port per realm; the port fixes the realm.
- `realms[].listening`: true while the launcher that wrote the file holds that port. A launcher stopped by a kill
  leaves it true: `GET /worlds` answering is the proof it runs.
- `realms[].api`: the HTTP API on the same port.
- `realms[].authentic_clients`: whether the realm's worlds take the authentic clients' protocols (APOS, rsc-c,
  Plutonium) besides OpenRSC's custom client's.
- `rsa_exponent`, `rsa_modulus`: the launcher's login key, in decimal. It is public and the same on every machine.

The examples below read it with `jq`:

```sh
F=~/FastRSC                                   # this folder
PORT=$(jq -r '.realms[] | select(.key=="radium") | .port' "$F/launcher.json")
TOKEN=$(cat "$(jq -r .token_file "$F/launcher.json")")
```

## The machine token

- 20 characters, `a` to `z` and `0` to `9`, made once per machine, in `token_file` (`.token` in this folder unless
  `FASTRSC_TOKEN_FILE` names another file).
- It is the password of every game login on the launcher's ports, whatever the character, and the key of every HTTP
  API call. It opens nothing off this machine.
- Read it from the file each time: `FastRSC token --regenerate` or the window's Regenerate replaces it, and a running
  launcher takes the new one at once.
- Never print it, log it, commit it or paste it anywhere.

## Connecting a client

1. Open a TCP connection to `host`:`port` of the character's realm.
2. Speak the client's own RSC protocol, unchanged. The launcher answers what a world answers before the login (the
   session id, the custom client's configs request) and reads the login itself. It takes OpenRSC's custom client
   (versions 10001 to 19999) and the authentic versions 38 to 40, 69, 115, 140, 177, 196 to 203 and 233 to 235.
3. Encrypt the login block with the launcher's key (`rsa_exponent`, `rsa_modulus`), not a world's. A custom client that
   asks for the configs gets the launcher's key in them.
4. Log in with the character's name as the username and the machine token as the password.
5. The launcher refuses a wrong token, or a character that is not the signed-in user's, with the protocol's "invalid
   username or password"; a login with no world to go to with its "server rejected". Otherwise the world's own answer
   comes back, and after it the client's packets pass to the world and back untouched.

The website sign-in stays in the launcher: no client holds it.

The world is the character's file's (below), or the one `POST /play` names on the same connection. To change world,
log out, set the world, and log in again.

The launcher must be running: the window, or `FastRSC tunnel`. Only one launcher holds the ports at a time.

## Characters and worlds

- One file per character per realm: `<realm folder>/characters/<name>.properties` (`Radium/characters/Wren.properties`).
- The launcher writes one, `world=default`, for each of the signed-in user's characters in each realm it is in that has
  none. It never removes one.
- The line that counts is `world=`: a world's number, or `default`. A value that is not a number is `default`, and a
  login goes to `default` when the number is not one of the realm's worlds. Other lines and `#` comments are ignored,
  and kept when the launcher writes the file.
- `default` is the launcher's choice, made at each login: currently the busiest live world that is not full, else the
  busiest live one.
- A login reads the file at that moment. Anything may write it: the launcher's window, the HTTP API, `FastRSC world`,
  a script, an editor.
- A character is online in one world of one realm at most; the worlds enforce it.

```properties
# Radium/characters/Wren.properties
world=3
```

## The HTTP API

On each realm's port, beside the game, one request per connection. Every call:

- `Authorization: Bearer <token>` or `X-Api-Key: <token>`;
- `Host` exactly `127.0.0.1:<port>` or `localhost:<port>` (curl sends it from the URL);
- no `Origin` header (refused with 403: no browser page may call it);
- `Content-Type: application/json` on a body.

Answers are JSON. Errors are `{"error": "<code>", "message": "..."}` with 400, 401 (the token), 403 (an `Origin`), 404,
405 (a method), 409 (a full world), 413 (a head over 16 KiB, a body over 4 KiB), 415 (a body not JSON), 421 (the
`Host`), 426 (`/play` without the upgrade).

A route's realm is the port's. A name in a path is percent-encoded (`Bob%20the%20Bot`).

### GET /worlds

```sh
curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/worlds"
```

```json
{"realm":"radium","default":2,"worlds":[{"world":2,"population":120,"full":false,"live":true}]}
```

The realm's worlds, live ones first, the busiest first; `default` is the world `default` picks now (null for none).
Empty while the launcher is signed out.

### GET /worlds?character=<name>

```sh
curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/worlds?character=Wren"
```

The same, and `"current"`: that character's world in the realm by its file, a number or `"default"`; null for a name
that is not the user's character in the realm.

### GET /characters

```sh
curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/characters"
```

```json
{"realm":"radium","characters":[{"name":"Wren","world":"default","worlds":{"kimchi":3,"radium":"default"},"online":2}]}
```

The signed-in user's characters in the realm: each one's world there, its world in each realm it has a file in, and
the world it is online in now (null when offline).

### POST /characters/<name>/world

```sh
curl -s -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"world":3}' "http://127.0.0.1:$PORT/characters/Wren/world"
```

Body `{"world": <number>}` or `{"world": "default"}`; answer `{"name":"Wren","world":3}`. Writes the character's file
for the realm. 404 for a character that is not the user's in the realm, 400 for a world that is not the realm's.

### POST /play

Chooses the world for the login on this same connection, so the choice cannot fall out of step with it. Right after
the TCP connection opens, before any game bytes, send:

```http
POST /play HTTP/1.1
Host: 127.0.0.1:<port>
Authorization: Bearer <token>
Connection: Upgrade
Upgrade: fastrsc-game
Content-Type: application/json
Content-Length: <n>

{"world":3}
```

`{"world":"default"}` for the launcher's choice. Read the status line and headers up to the blank line. On `HTTP/1.1
101 Switching Protocols` the rest of the connection is a game connection, as from its first byte: the login follows.
Anything else (404 a world not the realm's, 409 a full one) is the answer, and the connection closes. Once the login is
in, the world is written to the character's file. Without `/play`, a plain game connection goes by the file.

## Headless commands

The launcher runs with no window when given a command first. `FastRSC` here stands for its program: `FastRSC/bin/FastRSC`
from the Linux tar.gz, `flatpak run io.github.fastrsc.Launcher`, `/Applications/FastRSC.app/Contents/MacOS/FastRSC`, or
`java -jar fastrsc-launcher.jar` (Java 26 or later).

```text
FastRSC tunnel [--no-update]                    sign in (a printed code), then hold the ports until stopped
FastRSC token [--regenerate]                    print the machine token; --regenerate makes a new one
FastRSC characters                              each realm's characters' files: realm folder, name, world
FastRSC world <character> <realm> <n|default>   set a character's world in a realm (its file)
FastRSC ports [<realm> <port>]                  each realm's port; with a realm and a port, set it for the next start
FastRSC connection <realm> [<character>]        host, port, username, password (the token), rsa-exponent, rsa-modulus
```

- `tunnel` runs in the foreground and logs to standard output. SIGTERM lets every client go and exits 0; it exits 1
  when it cannot sign in, reach the website or bind any port, or when the website signs it out.
- `token` and `connection` print the token: do not run them where output is logged or shown; read `token_file` instead.
- `--home <dir>` keeps everything in `<dir>` (this folder is then `<dir>/FastRSC`).

## The bundled clients' files

Each client the launcher ships has a folder in the folder of each realm it plays, `<realm folder>/<client folder>`
(`Radium/APOS`): its account files, scripts and settings, which no update touches. The launcher writes these lines in
them at each Play and Folder in its window, the rest of each file being the user's; a token regenerate rewrites the
passwords.

| Client | Folder | Accounts (password = the token) | Server |
|---|---|---|---|
| IdleRSC | `IdleRSC` | `accounts/<name>.properties`: `account-password=`, `account-server-*` | `Cache/ip.txt`, `Cache/port.txt` |
| APOS | `APOS` | `accounts/<name>.properties`: `password=` | `bot.properties`: `host=`, `port=` |
| Plutonium | `Plutonium` | `accounts/<name>.toml`: `[account]` `pass =` | `settings.toml`: `[server]` `address =` |
| rsc-c | `rsc-c` | `options.ini`: `password =`, `username =` | `worlds.cfg`: `FastRSC 127.0.0.1 <port> <exponent> <modulus>` (hex) |
| Java client | `Java` | none: it reads the file `FASTRSC_TOKEN_FILE` names, else `.token` here | `Cache/ip.txt`, `Cache/port.txt` |

A client the launcher starts gets `FASTRSC_TOKEN_FILE` (the token file's path), `FASTRSC_CHARACTER` (the character)
and `FASTRSC_AUTOLOGIN=1` in its environment, and runs in its folder.

## Your own client

1. Make sure a launcher is running: `GET /worlds` on the realm's port answers 200.
2. Read `host`, the realm's `port`, `rsa_exponent`, `rsa_modulus` and `token_file` from `launcher.json`.
3. Pick the character: `GET /characters`. Set its world in its file, by `POST /characters/<name>/world`, or per login
   by `POST /play`.
4. Connect and log in as in "Connecting a client": the character's name, the token as the password, the launcher's key.

The window's Client list has Custom, which shows the same values for the selected realm and character.

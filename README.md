# FastRSC

[![Latest release](https://img.shields.io/github/v/release/FastRSC/FastRSC)](https://github.com/FastRSC/FastRSC/releases/latest)
[![Licence: AGPL-3.0](https://img.shields.io/github/license/FastRSC/FastRSC)](LICENSE)

An RSC botting server.

FastRSC is a free RuneScape Classic server, and bots are welcome. Sign in at
**[fastrsc.spud.best](https://fastrsc.spud.best)** with Discord, make a character, and play in your browser or with the
launcher.

- [Realms](#realms)
- [The launcher](#the-launcher)
- [Headless](#headless)
- [Building from source](#building-from-source)
- [Licence](#licence)

## Realms

Each realm has its own worlds and hiscores.

| Realm | Content | Launcher clients |
|---|---|---|
| **Radium** | Authentic | all five |
| **Kimchi** | Custom | the Java client, IdleRSC |

Pick a world on the website, then play it in the browser, watch it on the map, or start it in the launcher.

## The launcher

The launcher signs in with your website account, installs the game and bot clients, keeps them and itself up to date,
and starts the client you pick already logged in.

| Client | |
|---|---|
| Java client | OpenRSC's desktop client |
| rsc-c | a C port of the 204 client |
| IdleRSC | a bot client built on OpenRSC's client |
| APOS | a bot for the 234 client |
| Plutonium | a headless bot in Go, run from its folder |

### Download

The latest release:

| System | Download | Then |
|---|---|---|
| Windows x64 | [Installer](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.exe) | Run it. It installs for your user, with a Start menu entry and a desktop shortcut. |
| | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.zip) | Unzip it and run `fastrsc-launcher\FastRSC.exe`. |
| macOS, Apple silicon | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-arm64.zip) | Unzip it and move `fastrsc-launcher/FastRSC.app` to Applications. |
| macOS, Intel | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-x64.zip) | Unzip it and move `fastrsc-launcher/FastRSC.app` to Applications. |
| Linux x64 | [Flatpak](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.flatpak) | `flatpak install --user fastrsc-launcher-linux-x64.flatpak`, then start FastRSC from your menu. |
| | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz) | `tar -xzf fastrsc-launcher-linux-x64.tar.gz -C ~`, then run `~/fastrsc-launcher/bin/FastRSC`. |
| Java 26 or later | [Jar](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher.jar) | `java -jar fastrsc-launcher.jar` |

Each download but the jar includes Java.

The first start asks once:

- **Windows:** at "Windows protected your PC", choose **More info**, then **Run anyway**.
- **macOS 15 and later:** open the app, then choose **Open Anyway** in **System Settings > Privacy & Security**. On
  earlier versions, right-click the app and choose **Open**.

### First start

1. Press **Sign in**. The launcher shows a code and opens the website's link page.
2. On the website, type the code and press **Approve**.
3. Pick a realm, a character, a world and a client, and press **Play**.

The launcher is listed under your sessions on the website's account page, where you can sign it out.

### Your files

`~/FastRSC` holds:

- a folder per realm, with its characters' files (`Radium/characters`) and a folder per client (`Radium/APOS`) for its
  scripts, account files and settings, which updates leave as they are;
- the machine token, `.token` (`FASTRSC_TOKEN_FILE` names another file);
- `README.md`, how to run a client, bot or script through the launcher, and `launcher.json`, this machine's ports and
  paths. The launcher rewrites both.

The launcher's own files:

| | Sign-in and settings | Installed clients, updates, logs |
|---|---|---|
| Linux | `$XDG_CONFIG_HOME/fastrsc`, else `~/.config/fastrsc` | `$XDG_DATA_HOME/fastrsc`, else `~/.local/share/fastrsc` |
| Linux, Flatpak | `~/.var/app/io.github.fastrsc.Launcher/config/fastrsc` | `~/.var/app/io.github.fastrsc.Launcher/data/fastrsc` |
| Windows | `%APPDATA%\fastrsc` | `%LOCALAPPDATA%\fastrsc` |
| macOS | `~/Library/Application Support/fastrsc` | `~/Library/Application Support/fastrsc` |

## Headless

Given a command, the launcher runs without a window: on a server, over SSH, or on a machine with no display.

The program, written `fastrsc-cli` below:

| Download | Program |
|---|---|
| Windows installer | `fastrsc-cli`, on the `PATH` in a new terminal |
| Windows zip | `fastrsc-launcher\fastrsc-cli` |
| macOS | `/Applications/FastRSC.app/Contents/MacOS/fastrsc-cli` |
| Linux tar.gz | `~/fastrsc-launcher/bin/fastrsc-cli` |
| Linux Flatpak | `flatpak run io.github.fastrsc.Launcher` |
| Jar | `java -jar fastrsc-launcher.jar` |

To type `fastrsc-cli` alone on Linux or macOS, link it into a folder on your `PATH`, e.g.
`ln -s ~/fastrsc-launcher/bin/fastrsc-cli ~/.local/bin/`.

On a Mac reached only over SSH, first run `xattr -dr com.apple.quarantine /Applications/FastRSC.app`.

### Commands

```text
fastrsc-cli tunnel [--no-update]                    sign in, then serve the realms' ports until stopped
fastrsc-cli token [--regenerate]                    print the machine token; --regenerate makes a new one
fastrsc-cli characters                              each realm's characters and their worlds
fastrsc-cli world <character> <realm> <n|default>   set a character's world in a realm
fastrsc-cli ports [<realm> <port>]                  each realm's port; with a realm and a port, set it for the next start
fastrsc-cli connection <realm> [<character>]        host, port, username, password, rsa-exponent, rsa-modulus
```

| Option | |
|---|---|
| `--home <dir>` | keep everything in `<dir>`: `<dir>/config`, `<dir>/data` and `<dir>/FastRSC` |
| `--site <url>` | use another website than `https://fastrsc.spud.best` |

### Signing in

`fastrsc-cli tunnel` prints a code and `https://fastrsc.spud.best/link`. Open that address on any device signed in to the
website, type the code within 10 minutes and press **Approve**. The launcher prints `Signed in.` and keeps the sign-in
for later starts. The website's account page lists it as `<system> launcher (headless) on <host name>`.

### The tunnel

`tunnel` runs in the foreground and logs to the terminal. Each realm has a port on `127.0.0.1`:

| Realm | Port |
|---|---|
| Radium | 43594 |
| Kimchi | 43595 |

Point a client or bot at `127.0.0.1` and its realm's port, and log in with the character's name and the machine token
as the password. `fastrsc-cli connection` prints all of it, with the launcher's RSA key for a client that has one compiled
in. `fastrsc-cli token --regenerate` makes a new token and writes it into the account files of every client the launcher
set up.

Ctrl+C or SIGTERM lets every client go and exits 0. It exits 1 when it cannot sign in, reach the website or open a port,
or when the website signs it out.

At each start `tunnel` installs a newer launcher if there is one and runs it in its place; with `--no-update` it only
says one is out.

### Characters' worlds

Each character has a world per realm, `default` (the launcher's choice) or a number, kept in
`~/FastRSC/<Realm>/characters/<name>.properties` as one line, `world=3` or `world=default`. `fastrsc-cli world` writes it,
and so may a script.

### Running as a service

Sign in once in a terminal, then stop it. For systemd, save as `~/.config/systemd/user/fastrsc-launcher.service`:

```ini
[Unit]
Description=FastRSC launcher

[Service]
ExecStart=%h/fastrsc-launcher/bin/fastrsc-cli tunnel
Restart=on-failure
RestartSec=10

[Install]
WantedBy=default.target
```

```sh
systemctl --user enable --now fastrsc-launcher
loginctl enable-linger "$USER"
```

For the Flatpak, use `ExecStart=/usr/bin/flatpak run io.github.fastrsc.Launcher tunnel`.

## Building from source

The server, the website, the launcher and every client build from this repository: see [BUILDING.md](BUILDING.md).

## Licence

FastRSC is free software under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It is built on
[OpenRSC](https://rsc.vet) ([NOTICE](NOTICE)). The clients in `clients/` keep their own licences
([clients/README.md](clients/README.md)).

FastRSC is a fan project, independent of RuneScape Classic's publisher.

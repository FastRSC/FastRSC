# FastRSC

[![Latest release](https://img.shields.io/github/v/release/FastRSC/FastRSC)](https://github.com/FastRSC/FastRSC/releases/latest)
[![Licence: AGPL-3.0](https://img.shields.io/github/license/FastRSC/FastRSC)](LICENSE)

An RSC botting server.

FastRSC is a free RuneScape Classic server, and bots are welcome. Sign in at
**[fastrsc.spud.best](https://fastrsc.spud.best)** with Discord, make a character, and play in your browser or with the
launcher.

- [The launcher](#the-launcher)
- [Headless](#headless)
- [Building from source](#building-from-source)
- [Licence](#licence)

## The launcher

The launcher signs in with your website account and installs the game and bot clients.

It is required to use the launcher to connect to the game server.

### Download

The latest release:

| System | Download | Then |
|---|---|---|
| Windows x64 | [Installer](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.exe) | Run it. It installs for your user in `%LOCALAPPDATA%\fastrsc-launcher`, with a Start menu entry and a desktop shortcut. |
| | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.zip) | Unzip it and run `fastrsc-launcher\FastRSC.exe`. |
| macOS, Apple silicon | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-arm64.zip) | Unzip it and move `fastrsc-launcher/FastRSC.app` to Applications. |
| macOS, Intel | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-x64.zip) | Unzip it and move `fastrsc-launcher/FastRSC.app` to Applications. |
| Linux x64 | [Flatpak](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.flatpak) | `flatpak install --user fastrsc-launcher-linux-x64.flatpak`, then start FastRSC from your menu. |
| | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz) | `tar -xzf fastrsc-launcher-linux-x64.tar.gz -C ~`, then run `~/fastrsc-launcher/bin/FastRSC`. |
| Java 26 or later | [Jar](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher.jar) | `java -jar fastrsc-launcher.jar` |

The first start asks once:

- **Windows:** at "Windows protected your PC", choose **More info**, then **Run anyway**.
- **macOS 15 and later:** open the app, then choose **Open Anyway** in **System Settings > Privacy & Security**. On
  earlier versions, right-click the app and choose **Open**.

### First start

1. The launcher shows a code and opens the website's link page.
2. On the website, type the code and press **Approve**.
3. Pick a realm, a character, a world and a client, and press **Play**.

## Headless

| Download | Program |
|---|---|
| Windows installer | `fastrsc-cli`, on the `PATH` in a new terminal |
| Windows zip | `fastrsc-launcher\fastrsc-cli` |
| macOS | `/Applications/FastRSC.app/Contents/MacOS/fastrsc-cli` |
| Linux tar.gz | `~/fastrsc-launcher/bin/fastrsc-cli` |
| Linux Flatpak | `flatpak run io.github.fastrsc.Launcher` |
| Jar | `java -jar fastrsc-launcher.jar` |

### Commands

```text
fastrsc-cli tunnel [--no-update]                    sign in if needed, serve the realms' ports, print how to connect
fastrsc-cli token [--regenerate]                    print the machine token; --regenerate makes a new one
fastrsc-cli characters                              each realm's characters and their worlds
fastrsc-cli world <character> <realm> <n|default>   set a character's world in a realm
fastrsc-cli ports [<realm> <port>]                  each realm's port; with a realm and a port, set it for the next start
fastrsc-cli connection <realm> [<character>]        host, port, username, password, rsa-exponent, rsa-modulus
```

| Option | |
|---|---|
| `--home <dir>` | keep everything in `<dir>`: `<dir>/config`, `<dir>/data` and `<dir>/FastRSC` |

### Signing in

`fastrsc-cli tunnel` is the one command to run. When it is not signed in, it prints
`Sign in: open https://fastrsc.spud.best/link and enter <code>`. Open that address on any device signed in to the website,
type the code and press **Approve**. A code that lapses is replaced by a new one, printed the same way, and it waits as
long as it takes, in a terminal or under a service manager. It then prints `Signed in.` and keeps the sign-in for later
starts. The website's account page lists it as `<system> launcher (headless) on <host name>`.

### The tunnel

`tunnel` runs in the foreground and logs to the terminal. Each realm has a port on `127.0.0.1`:

| Realm | Port |
|---|---|
| Radium | 43594 |
| Kimchi | 43595 |

Point a client at `127.0.0.1` and its realm's port, and log in with the character's name and the machine token
as the password. `tunnel` prints all of it once the ports are open, with the launcher's RSA key for a client that has one
compiled in; `fastrsc-cli connection` prints the same for one realm. `fastrsc-cli token --regenerate` makes a new token
and writes it into the account files of every client the launcher set up.

### Characters' worlds

Each character has a world per realm, `default` or a number, kept in
`~/FastRSC/<Realm>/characters/<name>.properties` as one line, `world=3` or `world=default`.
Switch worlds with `fastrsc-cli world` or by updating the file.

### Keeping it running

`fastrsc-cli tunnel` stays in the foreground until Ctrl+C or SIGTERM. Run the same command under your service manager
to keep it running; signed out, its sign-in code is in the service's log.

### Docker

The image `ghcr.io/fastrsc/fastrsc-launcher` (linux/amd64, linux/arm64) runs `fastrsc-cli tunnel`:

```sh
docker run -it --name fastrsc --restart unless-stopped -v fastrsc:/data \
  -p 127.0.0.1:43594:43594 -p 127.0.0.1:43595:43595 \
  ghcr.io/fastrsc/fastrsc-launcher
```

- `-it` shows the sign-in code on the first start; Ctrl+P Ctrl+Q leaves it running. Started with `-d` instead,
  `docker logs fastrsc` shows the code and, once signed in, the connection details.
- Publish each port on `127.0.0.1` only, with the same number on both sides.
- The volume `/data` keeps the sign-in, the machine token and the settings. Run the other commands in the container:
  `docker exec fastrsc fastrsc-cli token`.
- The launcher in the image never updates itself. To update: `docker pull ghcr.io/fastrsc/fastrsc-launcher`, then
  remove the container and run the same command. Tags: `latest` and each release's version (`0.2.6`).

## Building from source

To build the launcher:

```
./gradlew :launcher:jar
java -jar launcher/build/libs/fastrsc-launcher.jar tunnel
```

To build the server, the website, the launcher and every client build from this repository see [BUILDING.md](BUILDING.md).

## Licence

FastRSC is free software under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It is built on
[OpenRSC](https://rsc.vet) ([NOTICE](NOTICE)). The clients in `clients/` keep their own licences
([clients/README.md](clients/README.md)).

FastRSC is a fan project, independent of RuneScape Classic's publisher.

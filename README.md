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
| | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.zip) | Unzip it and run `FastRSC.exe`. |
| Windows on Arm | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-arm64.zip) | Unzip it and run `FastRSC.exe`. |
| macOS, Apple silicon | [Disk image](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-arm64.dmg) | Open it and drag FastRSC to Applications. |
| macOS, Intel | [Disk image](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-x64.dmg) | Open it and drag FastRSC to Applications. |
| Linux x64 | [Flatpak](https://fastrsc.github.io/flatpak/io.github.fastrsc.Launcher.flatpakref) | Open it: your software centre installs FastRSC. Or `flatpak install --user https://fastrsc.github.io/flatpak/io.github.fastrsc.Launcher.flatpakref`. By hand: `flatpak remote-add --user fastrsc https://fastrsc.github.io/flatpak/fastrsc.flatpakrepo`, then `flatpak install fastrsc io.github.fastrsc.Launcher`. Start FastRSC from your menu. |
| | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz) | `tar -xzf fastrsc-launcher-linux-x64.tar.gz`, then run `./FastRSC`. |
| Linux arm64 | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-arm64.tar.gz) | `tar -xzf fastrsc-launcher-linux-arm64.tar.gz`, then run `./FastRSC`. |

The first start asks once:

- **Windows:** at "Windows protected your PC", choose **More info**, then **Run anyway**.
- **macOS 15 and later:** open the app, then choose **Open Anyway** in **System Settings > Privacy & Security**. On
  earlier versions, right-click the app and choose **Open**.

### First start

1. The launcher shows a code and opens the website's link page.
2. On the website, type the code and press **Approve**.
3. Pick a realm, a character, a world and a client, and press **Play**.

## Headless

| System | Download | Then |
|---|---|---|
| Windows x64 | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-windows-x64.zip) | Unzip it and run `fastrsc-cli.exe` in a terminal. |
| Windows on Arm | [Zip](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-windows-arm64.zip) | Unzip it and run `fastrsc-cli.exe` in a terminal. |
| macOS, Apple silicon | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-macos-arm64.tar.gz) | `tar -xzf fastrsc-cli-macos-arm64.tar.gz`, then run `./fastrsc-cli`. |
| macOS, Intel | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-macos-x64.tar.gz) | `tar -xzf fastrsc-cli-macos-x64.tar.gz`, then run `./fastrsc-cli`. |
| Linux x64 | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-linux-x64.tar.gz) | `tar -xzf fastrsc-cli-linux-x64.tar.gz`, then run `./fastrsc-cli`. |
| Linux arm64 | [tar.gz](https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-cli-linux-arm64.tar.gz) | `tar -xzf fastrsc-cli-linux-arm64.tar.gz`, then run `./fastrsc-cli`. |

### Signing in

`fastrsc-cli` is the command to run. When it is not signed in, it prints
`Sign in: open https://fastrsc.spud.best/link and enter <code>`. Open that address on any device signed in to the website,
type the code and press **Approve**.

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

### Worlds

In game, `::world 3` sets the world for the next login (`::world default` for the default).

### Commands

```text
fastrsc-cli [tunnel] [--no-update]                  sign in if needed, serve the realms' ports, print how to connect
fastrsc-cli token [--regenerate]                    print the machine token; --regenerate makes a new one
fastrsc-cli characters                              each realm's characters and their worlds
fastrsc-cli world <character> <realm> <n|default>   set a character's world in a realm
fastrsc-cli ports [<realm> <port>]                  each realm's port; with a realm and a port, set it for the next start
fastrsc-cli connection <realm> [<character>]        host, port, username, password, rsa-exponent, rsa-modulus
fastrsc-cli version                                 this program's version (also --version)
```

| Option | |
|---|---|
| `--home <dir>` | keep everything in `<dir>`: `<dir>/config`, `<dir>/data` and `<dir>/FastRSC` |

### Docker

The image `ghcr.io/fastrsc/fastrsc-launcher` (linux/amd64, linux/arm64) runs `fastrsc-cli tunnel`:

```sh
docker run -d --name fastrsc --restart unless-stopped -v fastrsc:/data \
  -p 127.0.0.1:43594:43594 -p 127.0.0.1:43595:43595 \
  ghcr.io/fastrsc/fastrsc-launcher
```

- `docker logs fastrsc` shows the sign-in code, then the connection details.
- Publish each port on `127.0.0.1` only.
- Run the other commands in the container: `docker exec fastrsc fastrsc-cli token`.

#### Plutonium in Docker

[`tools/launcher/docker/compose/compose.yaml`](tools/launcher/docker/compose/compose.yaml) runs the launcher and Plutonium
(`ghcr.io/fastrsc/fastrsc-plutonium`) together:

```sh
mkdir -p plutonium/accounts
docker compose up -d
docker compose logs launcher                      # the sign-in code
docker compose exec launcher fastrsc-cli token    # other commands
```

Each character Plutonium runs is a file in `plutonium/accounts/`, e.g. `Alder.toml`:

```toml
[account]
user = "Alder"
autologin = true
enabled = true

[script]
name = "skip_tutorial.py"
```

| Environment | |
|---|---|
| `FASTRSC_REALM` | the realm, `radium` by default; or `FASTRSC_PORT`, its port |
| `FASTRSC_HOST` | the launcher, `launcher` by default |

`plutonium/`, beside `compose.yaml`, is Plutonium's folder, edited there: `accounts/`, your `scripts/`, a
`settings.toml` of your own, `logs/`. Each enabled account file runs its `[script]`, yours in `scripts/` before
Plutonium's own; `docker compose restart plutonium` after a change.

## Building from source

To build the launcher:

```
(cd launcher-gui-rs && cargo run)               # the window, its tunnel in its own process
(cd launcher-rs && cargo build)                 # fastrsc-cli
launcher-rs/target/debug/fastrsc-cli tunnel     # headless
```

To build the server, the website, the launcher and every client build from this repository see [BUILDING.md](BUILDING.md).

## Licence

FastRSC is free software under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It is built on
[OpenRSC](https://rsc.vet) ([NOTICE](NOTICE)). The clients in `clients/` keep their own licences
([clients/README.md](clients/README.md)).

FastRSC is a fan project, independent of RuneScape Classic's publisher.

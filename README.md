# FastRSC

[![Latest release](https://img.shields.io/github/v/release/FastRSC/FastRSC)](https://github.com/FastRSC/FastRSC/releases/latest)
[![Licence: AGPL-3.0](https://img.shields.io/github/license/FastRSC/FastRSC)](LICENSE)

An RSC botting server.

FastRSC is a free RuneScape Classic server, and bots are welcome. Sign in at
**[fastrsc.spud.best](https://fastrsc.spud.best)** with Discord, make a character, and play: in your browser, or with
the launcher, which sets up the game and bot clients for you.

- [Realms](#realms)
- [Ways to play](#ways-to-play)
- [The launcher](#the-launcher)
- [Headless](#headless)
- [Building from source](#building-from-source)
- [Licence](#licence)

## Realms

Each realm has its own worlds and hiscores.

| Realm | What | Launcher clients |
|---|---|---|
| **Radium** | Authentic | all five |
| **Kimchi** | Custom content | the Java client, IdleRSC |

## Ways to play

Pick a world on the website, then:

- **Play in browser:** nothing to install, on the worlds that offer it.
- **Map:** watch the world live.
- **Launcher:** the game and bot clients on your own computer.

## The launcher

One program that does the setup for you:

- signs in with your website account (no game password: you approve the launcher once on the website);
- installs the game clients and keeps them, and itself, up to date from each new release, checking every download
  against the release's signed list;
- lets you pick a realm, a character and a world;
- starts the client already logged in.

| Client | What |
|---|---|
| Java client | OpenRSC's desktop client |
| rsc-c | a C port of the 204 client |
| IdleRSC | a bot client built on OpenRSC's client |
| APOS | a bot for the 234 client |
| Plutonium | a headless bot in Go, which you run yourself from its folder |

Your bots' scripts, account files and settings live in a folder per realm and client, `~/FastRSC/<Realm>/<client>`
(for example `~/FastRSC/Radium/APOS`), which no update touches.

### Download

Get it from the **[latest release](https://github.com/FastRSC/FastRSC/releases/latest)**:

| System | File | How |
|---|---|---|
| Windows (x64) | `fastrsc-launcher-windows-x64.exe` | Run the installer. It installs for you alone (no administrator) and adds a Start menu entry and a desktop shortcut. |
| | `fastrsc-launcher-windows-x64.zip` | Or unzip it anywhere and run `FastRSC\FastRSC.exe`. |
| macOS, Apple silicon | `fastrsc-launcher-macos-arm64.zip` | Unzip, move `FastRSC.app` to Applications and open it. |
| macOS, Intel | `fastrsc-launcher-macos-x64.zip` | The same. |
| Linux (x64) | `fastrsc-launcher-linux-x64.flatpak` | `flatpak install --user fastrsc-launcher-linux-x64.flatpak`, then start FastRSC from your menu. |
| | `fastrsc-launcher-linux-x64.tar.gz` | Or unpack it and run `FastRSC/bin/FastRSC`. |
| Any system with Java 26 or later | `fastrsc-launcher.jar` | `java -jar fastrsc-launcher.jar` |

Every package but the jar carries its own Java: there is nothing else to install.

The apps are not signed with a paid certificate, so the first start asks once:

- **Windows:** SmartScreen says "Windows protected your PC": choose **More info**, then **Run anyway**.
- **macOS 15 and later:** open the app, then in **System Settings > Privacy & Security** choose **Open Anyway**. On
  earlier versions, right-click the app and choose **Open**.

### First start

1. Press **Sign in**. The launcher shows a code and opens the website's link page.
2. On the website, signed in, type the code and press **Approve**.
3. Pick a realm, a character, a world and a client, and press **Play**.

The launcher appears under your sessions on the website's account page, where you can sign it out.

## Headless

The launcher also runs without a window: on a server, over SSH, or on any machine with no display. It signs in by a
code it prints, then keeps the realms' local ports open for your clients and bots until you stop it.

Give the command first, then any options:

```sh
FastRSC tunnel              # sign in, then serve the realms' ports until stopped
FastRSC token               # print the token your clients log in with
FastRSC characters          # list each realm's characters and their worlds
```

`FastRSC` stands for your package's program: see [Running it on your system](#running-it-on-your-system).

### Signing in

Start the tunnel:

```console
$ FastRSC tunnel
Launcher 0.2.0: the latest.
Enter WDJB-MJHT at https://fastrsc.spud.best/link
```

Open that address on any device where you are signed in to the website, type the code and press **Approve**. The code
works for 10 minutes. The launcher prints `Signed in.` and opens the ports. The sign-in is kept, so the next start
skips this step. It shows on the website's account page as `<system> launcher (headless) on <host name>`, where you can sign it out.

### Running the tunnel

`tunnel` runs in the foreground and logs to the terminal. Each realm gets a port on `127.0.0.1`:

| Realm | Port |
|---|---|
| Radium | 43594 |
| Kimchi | 43595 |

Point any client or bot at `127.0.0.1` and its realm's port, log in with your character's name and the launcher's
token as the password, and the launcher carries it to the world. Stop the tunnel with Ctrl+C, or SIGTERM from a service
manager: every client is let go cleanly and it exits 0. It exits 1 when it cannot sign in, reach the website or open
any port, or when the website signs it out.

### Logging in a client or bot

The password every client uses is the machine token, made once on each machine:

```sh
FastRSC token                # print it
FastRSC token --regenerate   # make a new one, and write it into every client's files the launcher made
```

`connection` prints everything a client of your own needs for one realm, including the launcher's RSA key for a
client that has one compiled in:

```console
$ FastRSC connection radium Wren
host 127.0.0.1
port 43594
username Wren
password <the token>
rsa-exponent 65537
rsa-modulus <the key>
```

### Characters and worlds

Each character has a world in each realm, `default` (the launcher's choice) or a number:

```sh
FastRSC characters                  # each realm's characters and their worlds
FastRSC world Wren radium 3         # log Wren in to world 3 on Radium from now on
FastRSC world Wren radium default   # back to the launcher's choice
```

These are plain files, `~/FastRSC/<Realm>/characters/<name>.properties` (`~/FastRSC/Radium/characters/Wren.properties`),
each one line, `world=3` or `world=default`, which a script may write too.

### Ports

```sh
FastRSC ports               # each realm's port
FastRSC ports kimchi 43600  # move one, from the next start
```

### Updating

At each start `tunnel` checks the latest release, installs a newer launcher and runs it in its place, as the window
does. `--no-update` only says when one is out:

```sh
FastRSC tunnel --no-update
```

The files you installed are never changed: updates go into the launcher's data folder.

### Options

| Option | |
|---|---|
| `--home <dir>` | keep everything (sign-in, settings, clients, the token, the characters) in one folder instead of the system's: `<dir>/config`, `<dir>/data` and `<dir>/FastRSC` |
| `--site <url>` | another website than `https://fastrsc.spud.best` |

### Where the files are

| | Sign-in and settings | Installed clients, updates, logs |
|---|---|---|
| Linux | `$XDG_CONFIG_HOME/fastrsc`, else `~/.config/fastrsc` | `$XDG_DATA_HOME/fastrsc`, else `~/.local/share/fastrsc` |
| Linux, Flatpak | `~/.var/app/io.github.fastrsc.Launcher/config/fastrsc` | `~/.var/app/io.github.fastrsc.Launcher/data/fastrsc` |
| Windows | `%APPDATA%\fastrsc` | `%LOCALAPPDATA%\fastrsc` |
| macOS | `~/Library/Application Support/fastrsc` | `~/Library/Application Support/fastrsc` |

On every system, `~/FastRSC` holds the token (`.token`; `FASTRSC_TOKEN_FILE` names another file) and a folder per realm
with its characters' files (`Radium/characters`) and each client's own folder (`Radium/APOS`) in it.

`~/FastRSC/README.md` says how to run a client, bot or script through the launcher, and `~/FastRSC/launcher.json` holds
this machine's ports and paths for it; the launcher rewrites both, so edits to them are replaced.

### Running it on your system

**Linux, tar.gz.** Unpack it somewhere of its own (not your home folder, where `~/FastRSC` is the clients' folder):

```sh
mkdir -p ~/.local/opt
tar -xzf fastrsc-launcher-linux-x64.tar.gz -C ~/.local/opt
~/.local/opt/FastRSC/bin/FastRSC tunnel
```

**Linux, Flatpak.** Arguments after the app's name go to the launcher:

```sh
flatpak install --user fastrsc-launcher-linux-x64.flatpak
flatpak run io.github.fastrsc.Launcher tunnel
```

**Windows.** `FastRSC.exe` has no console, so run the Java it carries in Command Prompt. Installed:

```bat
"%LOCALAPPDATA%\FastRSC\runtime\bin\java.exe" -jar "%LOCALAPPDATA%\FastRSC\app\fastrsc-launcher.jar" tunnel
```

From the zip, in the folder you unzipped it to:

```bat
FastRSC\runtime\bin\java.exe -jar FastRSC\app\fastrsc-launcher.jar tunnel
```

**macOS.** The program inside the app:

```sh
/Applications/FastRSC.app/Contents/MacOS/FastRSC tunnel
```

Open the app once from Finder first (see [Download](#download)), or, on a Mac you reach only over SSH, clear the
download's quarantine mark: `xattr -dr com.apple.quarantine /Applications/FastRSC.app`.

**Any system with Java 26 or later:**

```sh
java -jar fastrsc-launcher.jar tunnel
```

### Keeping it running

Sign in once in a terminal first, then stop it: the service starts signed in.

**Linux (systemd).** Save as `~/.config/systemd/user/fastrsc-launcher.service`:

```ini
[Unit]
Description=FastRSC launcher

[Service]
ExecStart=%h/.local/opt/FastRSC/bin/FastRSC tunnel
Restart=on-failure
RestartSec=10

[Install]
WantedBy=default.target
```

```sh
systemctl --user daemon-reload
systemctl --user enable --now fastrsc-launcher
loginctl enable-linger "$USER"        # keep it running while you are logged out
journalctl --user -u fastrsc-launcher -f
```

For the Flatpak, use `ExecStart=/usr/bin/flatpak run io.github.fastrsc.Launcher tunnel`.

**Windows.** To start it with no window when you log on, save this as `fastrsc-launcher.cmd` in your Startup folder
(press Win+R and open `shell:startup`):

```bat
@start "" "%LOCALAPPDATA%\FastRSC\runtime\bin\javaw.exe" -jar "%LOCALAPPDATA%\FastRSC\app\fastrsc-launcher.jar" tunnel
```

**macOS (launchd).** Save as `~/Library/LaunchAgents/io.github.fastrsc.launcher.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>io.github.fastrsc.launcher</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Applications/FastRSC.app/Contents/MacOS/FastRSC</string>
    <string>tunnel</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>/tmp/fastrsc-launcher.log</string>
  <key>StandardErrorPath</key><string>/tmp/fastrsc-launcher.log</string>
</dict>
</plist>
```

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.github.fastrsc.launcher.plist
```

## Building from source

The server, the website, the launcher and every client build from this repository: see [BUILDING.md](BUILDING.md).

## Licence

FastRSC is free software under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)). It is built on
[OpenRSC](https://rsc.vet) ([NOTICE](NOTICE)). The clients in `clients/` keep their own licences
([clients/README.md](clients/README.md)).

FastRSC is a fan project, not affiliated with the original RuneScape Classic nor its publisher.

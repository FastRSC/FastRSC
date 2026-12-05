# Deploying fastrsc

How a live deployment is put on a box and run: the user's layout of two realms, five worlds each, one Postgres, on one
machine (design §1, §8). What is not ready for a launch, and the questions for the user, are in `docs/live-readiness.md`;
this file says how to run what exists, and One world by hand (near the end) one world on one machine for a first test.
The example files are in `deploy/`.

| File | Goes to | What |
|---|---|---|
| `deploy/radium.properties` | `/etc/fastrsc/radium.properties` | the Radium realm's JVM: worlds 1 to 5 |
| `deploy/kimchi.properties` | `/etc/fastrsc/kimchi.properties` | the Kimchi realm's JVM: worlds 1001 to 1005 |
| `deploy/import.properties` | `/etc/fastrsc/import.properties` | the operator tools' view: both realms, the realm map, the import policy, the admin API |
| `deploy/radium.conf`, `kimchi.conf` | `/etc/fastrsc/` | each realm's rules: Uranium's and Coleslaw's upstream confs |
| `deploy/fastrsc@.service` | `/etc/systemd/system/` | one realm's JVM, `fastrsc@radium`, `fastrsc@kimchi` |
| `deploy/fastrsc-backup.sh`, `fastrsc-restore.sh` | `/opt/fastrsc/bin/fastrsc-backup`, `fastrsc-restore` | the database's dump and restore |
| `deploy/fastrsc-backup.service`, `.timer` | `/etc/systemd/system/` | a dump every day |
| `deploy/fastrsc-web.service`, `deploy/web.properties` | `/etc/systemd/system/`, `/etc/fastrsc/` | the website: both realms' world map, its logins and the staff pages, with the accounts in process (The website) |
| `deploy/fastrsc-admin.service` | `/etc/systemd/system/` | the admin API on its own (The admin API), in place of the website's |
| `deploy/logrotate.conf` | `/etc/logrotate.d/fastrsc` | the worlds' logs |
| `deploy/postgresql.conf` | Postgres's `conf.d/` | Postgres for this box, the primary of a replica |
| `deploy/postgresql-replica.conf` | the replica's `conf.d/` | a streaming replica that archives the WAL (Backups) |

`backbone/deployment.example.properties` is the older four-world example (one world per upstream conf) the importer's
tests read; the files in `deploy/` are the layout this document describes, and `DeployExamplesTest` reads them.

## What runs

| Process | Holds | Started by |
|---|---|---|
| Postgres 19 | the deployment's database: accounts, characters, sessions, clans, the bus, imports | its own unit |
| `fastrsc@radium` | worlds 1 to 5 in one JVM, the Radium realm | `java -jar fastrsc-deployment.jar /etc/fastrsc/radium.properties` |
| `fastrsc@kimchi` | worlds 1001 to 1005 in one JVM, the Kimchi realm | the same with `kimchi.properties` |
| `fastrsc-backup.timer` | a daily `pg_dump` | systemd |
| `ImportCli` | an import, when the operator runs one | the operator |
| `AccountsCli` | an account made, a password, a group, a ban, a mute, a rename, a lookup | the operator |
| `fastrsc-web` | the website on 127.0.0.1:43620: both realms' world map, public and for staff, its logins, the staff pages; the admin API on 127.0.0.1:43480 when asked | systemd |

The realms run without the website, and the website serves the map without the database (The website). The map runs
only in the website; `fastrsc-admin` is the admin API as a process of its own, the way to run it apart, which the website
replaces.

Each world listens on its own TCP port, which every client family speaks (the decoder tells a custom client from an
authentic one by its first frame), and on its own WebSocket port (`wss://` only) for the web client. The two JVMs share
the deployment through Postgres's bus: friends, private messages, global chat and clans reach every world of both realms,
and an account is online in one world at a time (design §8).

## Layout on the box

| Path | Owner | Holds |
|---|---|---|
| `/opt/fastrsc/jdk/` | root | JDK 27 (Temurin 27.0.1, what every test and measurement ran on) |
| `/opt/fastrsc/fastrsc-deployment.jar` | root | the deployment jar |
| `/opt/fastrsc/fastrsc-web.jar` | root | the website's jar (The website) |
| `/opt/fastrsc/bin/` | root | `fastrsc-backup`, `fastrsc-restore` |
| `/etc/fastrsc/` | root:fastrsc, 0750 | the three properties files, the two realm confs, `database-password` and `admin-secret` (0640), `<realm>.env`, `backup.env` |
| `/srv/fastrsc/server/` | fastrsc | the data root, shared by all ten worlds (below) |
| `/var/log/fastrsc/` | fastrsc | each world's log, `gc/`, the flight recordings at exit, `pcaps/` when a realm records sessions |
| `/var/lib/fastrsc/` | fastrsc | the flight recorder's repository, heap dumps, `admin/` (an export's database while it is read) |
| `/var/backups/fastrsc/` | fastrsc, 0700 | the database's dumps |

```sh
useradd --system --home-dir /srv/fastrsc --shell /usr/sbin/nologin fastrsc
install -d -o fastrsc -g fastrsc /srv/fastrsc/server /var/log/fastrsc /var/log/fastrsc/gc /var/lib/fastrsc
install -d -o fastrsc -g fastrsc -m 0700 /var/backups/fastrsc
install -d -o root -g fastrsc -m 0750 /etc/fastrsc
```

## The jar

Built in the fastrsc checkout, on the commit being deployed:

```sh
JAVA_HOME=/opt/fastrsc/jdk ./gradlew :backbone:fatJar   # a JDK 27 it can find: toolchain auto-download is off
install -m 0644 backbone/build/libs/fastrsc-deployment.jar /opt/fastrsc/
install -m 0755 deploy/fastrsc-backup.sh /opt/fastrsc/bin/fastrsc-backup
install -m 0755 deploy/fastrsc-restore.sh /opt/fastrsc/bin/fastrsc-restore
```

The jar holds the backbone, the server, the content and every dependency; its manifest opens `jdk.internal.vm` for the
scripts' continuations (`Add-Exports`), which applies only under `java -jar`. Record the commit deployed beside it.

## The data root

The worlds' data root is upstream's working directory, and all ten worlds share one, so each realm's worlds share one
world image (design §5). `DataRootTool` assembles it into an empty directory and writes a manifest beside its files, and a
live boot refuses a data root that differs from the manifest (Assembling it, below). It holds, listed in the manifest:

- `connections.conf`, which every world reads before its realm's conf (upstream's, as the reference has it);
- `conf/server/`: the definitions, landscapes, fonts and word lists, from the reference's `server/conf/server` at its
  pinned commit (`b62470c93`), which the corpora were recorded on, as its embedded jar holds them;
- `plugins.jar`: the reference's `:pluginsJar` at the same commit, from the same jar. fastrsc runs its own content, but
  the plugin census and the seeded plugin order are counted from this jar, as the replays count them;
- `globalrules.txt`, the reference's, read when a conf wants the global rules agreement;
- the login RSA pair, `client.pem` (public, X.509 PEM) and `server.pem` (private, PKCS#8 PEM), made for the deployment
  (below). A world refuses to boot without them;

beside these, not listed because they change in place:

- optionally `ipbans.txt` and `ipmutes.txt`, an upstream world's hosts banned and muted for good, one a line. A
  deployment's IP bans and mutes, for good and for a while, are in its store and cover every world, a world that boots
  included (`ip_sanctions`, D-ip-sanctions-shared): each world takes the files' hosts into the store as it boots, each
  host once (a boot line says so; a host added to a file is taken at the next boot, and one taken off it, or lifted in
  game since, stays as the store has it), and neither writes nor makes the files after; `::syncipbans` and
  `::syncipmutes` read the deployment's list again, not the files, so an edited file reaches the store at a world's next
  boot. A world on its own keeps upstream's files: made empty at its first boot and rewritten by `::ipban` and
  `::ipmute`, so its directory is writable;
- optionally `badwords.txt`, `goodwords.txt` and `alertwords.txt`, an upstream world's chat filter lists
  (MessageFilter.java), one word a line. A deployment's lists are in its store and cover every world
  (`filter_words`, D-filter-words-shared): each world takes the files' words into the store as it boots, each word once,
  lower-cased and of three characters or more as upstream's load keeps it (a boot line says so; a word added to a file
  is taken at the next boot, and one taken off it, or by a word command since, stays as the store has it), and neither
  writes nor makes the files after. A word command on any world (`::addbadword`, `::addgoodword`, `::addalertword`
  and the removals) changes the store, and every running world filters with the change from its next tick;
  `::syncgoodwordsbadwords` reads the store's lists again as the world holds them, not the files. The admin API reads
  and changes the lists for a staff member's live map session, named by its token (`/v1/filter-words`, `X-Map-Token`,
  `manage_filter`, Moderator and up by default). `::togglespacefiltering` stays the world's own setting. A world on its own keeps upstream's files, which
  the word commands rewrite;

and, listed like the first:

- optionally `conf/server/data/sleepwords/` and `conf/server/data/specialsleepwords/`, the prerendered sleep words
  (CaptchaGenerator.java:90-186), read where the conf sets `load_prerendered_sleepwords` and
  `load_special_prerendered_sleepwords`, which every realm conf does. fastrsc loads and serves these files as upstream
  does; its tools fill the directory from the archive of the original game's words or bake a set of their own (below).
  - **Where they come from.** Upstream ships none: its `.gitignore:135` and `:145` ignore both directories, and the
    reference's `server/conf/server/data` and the shared template data root hold neither. Upstream's loader points at
    the archive (CaptchaGenerator.java:114: "see: https://github.com/2003scape/rsc-captcha-archives/tree/master/rscplus-replay-sleepwords"),
    whose `png/` holds about 8,300 pictures taken from replays of the original game, named
    `sleep_<word>_<replay>_<n>.png`, about 5,200 with their word and the rest marked `!INCORRECT!` or
    `!SUDDENLY-AWOKE!`. A clone of the archive, from `gitlab.com/openrsc/tools/rsc-captcha-archives`, is at
    `~/projects/openrsc/rsc-captcha-archives`; its file names carry the replays' account names. Its files go into
    the data root through the tool below, not by copying. Neither the archive's files nor the tool's output belong in
    this repository or in the shared template data root. Upstream
    names no source for the special words; its only examples are two file names
    (CaptchaGenerator.java:164-165: `sleep_!ACCEPTANY!how_many_planes__special.png`, `sleep_thirteen__special.png`).
  - **Licence.** Upstream's repository records none for these files. The archive's own
    `rscplus-replay-sleepwords/README.md` says, under "License": "These images are intended to be licensed under the
    most permissive existing license legally possible. The CC0 license is chosen to this end. Attribution is
    appreciated, but not legally required.", and that the fonts' owners are unknown and a takedown request will be
    complied with; the archive's top `README.md` says under "license" only "COPYRIGHT (17 U.S.C. SECTION 108(a)(3))".
  - **Filling the directory.** The archive's pictures sit two rows higher than the images the original servers sent,
    which the archive also holds (`RLE.packet.data/`, the packets' bytes): copied as they are, upstream's conversion
    gives an authentic client every word two pixels too high (0 of 8,305 pixel-identical). The tool `:sleepwords`
    (`tools/sleepwords`, `SleepwordPictures`) writes each picture two rows lower into the data root, and keeps it only
    when upstream's conversion of the written file, read as the authentic client reads it (the client port's
    `surface.c:935-980`), is the original's image. The loader is upstream's, unchanged. Run it from the repository,
    never from inside the archive, which it only reads, into a directory of its own, from which `DataRootTool` takes the
    pictures (`--sleepwords <dir>/conf/server/data/sleepwords`):

    ```
    ./gradlew :sleepwords:run --args="<rsc-captcha-archives>/rscplus-replay-sleepwords <dir>"
    ```

    It makes `<dir>/conf/server/data/sleepwords/`, refuses one that already holds files, and prints its counts.
    On the archive at `32e5947e` it writes 8,316 files, one for every original packet the archive holds, each
    converting to that packet byte for byte (so pixel-identical; none merely an equivalent encoding), and leaves
    none out:
    - **8,304 corrected by the shift**, of the archive's 8,312 pictures: 8,297 proven against the original of their own
      name and 7, filed under another replay's name than their original, against an original of the same word.
    - **12 made from the original packet, the archive's picture being damaged or missing**: the packet decoded as the
      client decodes it and written as a picture under the on-wire file's name, its word marking kept, and kept only
      because upstream's conversion of it is the packet again. Eight have a damaged picture, which is not used (six
      `!INCORRECT!` ones, `causally`, `imploded`, `lad`, `mortars`, `ology`, `revisal`, and the words `gruesome` and
      `reflexes`: streaks where the original has a clean word, ink in the last two rows, 930 to 2,671 pixels off the
      original at the best alignment, equal to no original in the archive); four have no picture (`although`,
      `disarm`, `exclude`, `revisited`).
    - **0 left out.** A packet whose image does not convert back exactly, or a picture proven against no original,
      is not written and is listed in the tool's output; nothing is approximated.

    The archive holds no special words, so the tool writes no `specialsleepwords/`.
    `SleepwordPicturesTest` runs the same proof (`-Psleepwords.archive=<…>/rscplus-replay-sleepwords`, README "Building").

    `--verbatim` copies the archive's pictures as they are instead, byte for byte, as an upstream server given the
    archive has them: 8,312 files, 4.2 MB.

    ```
    ./gradlew :sleepwords:run --args="--verbatim <rsc-captcha-archives>/rscplus-replay-sleepwords <dir>"
    ```

    The two sets differ in what each client is sent. Verbatim, the custom client gets the archive's own files, the
    bytes an upstream server sends and the bots' bundled dictionary knows (all 5,220 of its words, `SleepwordBakeTest`),
    and an authentic client upstream's conversion of them, two rows higher than the original servers' packets, as
    upstream sends it. Corrected, an authentic client gets the original servers' packets byte for byte, and the custom
    client re-encoded files no dictionary of upstream's sets knows (the bots need the set's own, below).
  - **What a client is sent.** Each file is a picture (PNG or BMP). With `sleepwords/` holding at least one file and the
    key true, every sleep draws one file: the custom client is sent the file's bytes and a client of an authentic
    family the picture's run-length image, made at boot from the same file (CaptchaGenerator.java:209-329),
    so one set of files serves every client. The answer is checked against the word in the file's name; a file marked
    as unknown accepts any answer (SleepHandler.java:53-64).
  - **With the key false or the directory absent or empty** nothing changes from a data root without them: the custom
    client is sent a word of `words.list` drawn as a picture and an authentic client the fixed picture of "asleep"
    (CaptchaGenerator.java:76-87), and no answer is checked (SleepHandler.java:46-50, :64).
  - **Staff.** `::queuesleepword <player> <index>` queues one of the files for a player's next sleep,
    `::queuesleepwordspecial` one of `specialsleepwords/`, which is used for nothing else, and
    `::listspecialsleepwords` lists those. The indices count in file-name order (`docs/deviations.md`, U90).
  - **The authentic client's image** (`SleepImage`) is 255 by 40 pixels, each black or white, sent as run lengths of a
    byte each with no header or terminator (the 177 client's `Surface.java:676-745`, the client port's
    `surface.c:935-980`): row 0 as runs of black and white in turn, black first, a run of 0 allowed; each later row as
    runs of pixels the same as the one above, each run but the row's last followed by one pixel that is not, so a row
    the same as the one above is the byte 255 and one whose last pixel changes ends on it with no run after. Upstream's
    conversion writes a run after every row, and keeps that byte out of the image by making the last column one colour
    first (CaptchaGenerator.java:298-313). Upstream's fixed "asleep" (424 bytes) and all 8,316 packets of the archive
    decode whole and encode back to their bytes (`SleepImageTest`, `SleepwordBakeTest`).
  - **Baking a set** (`SleepwordBake`, in `:sleepwords`): every word of a list drawn by a strategy (below), each word
    `--variants` times on a stream of its own under `--seed`, written as `sleep_<word>_<strategy>_<k>.png` into
    `<dir>/conf/server/data/sleepwords/` for `DataRootTool --sleepwords`. The set is upstream's own mode, no deviation:
    one draw picks a file, both clients are served from it, and the answer is checked against its name. The tool reads
    the set back with upstream's loader and proves every file: its word, its bytes, and for a monochrome strategy its
    run-length image pixel for pixel the picture. A set serves every client, so a colourful one is refused unless it is
    for custom clients only (`--custom-only`): an authentic client would be shown only its white letters.

    ```
    ./gradlew :sleepwords:bake --args="bake <data root> <dir> --strategy noisy --seed <n> [--words <file>] [--variants <n>]"
    ```

    The data root gives the fonts (`conf/server/fonts`) and, without `--words`, the list (`conf/server/words.list`).
    The same seed, list, fonts and JDK bake the same bytes.
  - **The bot's dictionary of a set.** headless-bot-java answers the custom client's sleep word by the FNV-1 hash of the
    bytes it is sent (`HashDictResolver`); its bundled `sleep/words.json` is the hashes of the archive's own `png/`
    files, so it answers a verbatim archive set as it stands (`SleepwordBakeTest`). A set with other bytes, a baked one
    or `:sleepwords`' corrected pictures, needs its own dictionary, given the bot in `OPENRSC_SLEEPWORDS`:

    ```
    java -cp '<install>/lib/*' fastrsc.tools.sleepwords.SleepwordBake hashes <dir>/conf/server/data/sleepwords <dict>.properties
    ```
  - **Generated words, fastrsc's keys** (a realm conf's `fastrsc:` section; every one unset is upstream's). They matter
    only while no prerendered word is loaded:
    - `sleepword_words: <file>`, relative to the data root or absolute: the list generated words are drawn from, instead
      of `words.list` (D-sleepword-words). UTF-8, one word a line of 3 to 12 letters a to z in either case, no blank
      line and no word twice, 1 to 100,000 words; a list that is not one refuses the boot, naming its line (exit 2).
      Keep it outside the data root's `conf/`, where a live boot refuses a file its manifest does not list.
    - `sleepword_strategy: colourful|plain|noisy` for the custom client, `sleepword_authentic_strategy:
      asleep|plain|noisy` for an authentic one (D-sleepword-strategies). `colourful` is upstream's picture and `asleep`
      upstream's fixed image. `plain` is the original game's look: white capitals on black, one bit a pixel, each
      letter's font, size, slant, weight, lift and gap drawn. `noisy`, for servers that want to stop bots, also turns
      and crowds the letters, bends the word along a wave, crosses it with two lines and speckles it.
    - `sleepword_check_generated: true` checks a generated word's answer (D-sleepword-check). Upstream takes any answer
      to a generated word, so a strategy alone stops no bot.
    - `sleepword_cache: <dir>`, outside the data root's `conf/`, with `sleepword_cache_variants` (8) and
      `sleepword_cache_files` (100,000): generated pictures kept and sent again (D-sleepword-cache), each strategy in
      `<dir>/<strategy>/sleep_<word>_<k>.png`. A word is painted until it has its variants, then one of them is sent; the
      cache never holds more than `sleepword_cache_files` files (at most words × variants a strategy), each written
      whole. Every world of a JVM naming the directory shares it and names the same bounds; a world with the test
      capability refuses it, since what it sends depends on the disk. A monochrome strategy's directory is a
      prerendered set as it stands, for `DataRootTool --sleepwords`.

    - `sleepword_interval_ticks` (2, 0 for none): the fewest ticks between two words a sleeping player is sent for
      "-null-" or a wrong answer, and never a second such word waiting (`D-sleepword-rate`). A client that waits for its
      word before it answers again never meets it.

    A server that wants varied, hard captchas bakes a `noisy` set of many variants; one that cannot bake sets
    `sleepword_authentic_strategy` and `sleepword_strategy` to `noisy` with `sleepword_check_generated`, and a cache
    to bound the painting.

Leave out:

- the reference's `dev-keys/` pair: it is committed, so public (its README says never to serve it). A live boot refuses
  it, upstream's committed launcher key (ConfigCreator.java:35, ClientLauncher.java:244) and any key under 512 bits
  (`LiveCheck`). Make the live pair once, for all ten worlds, and keep it: a data root assembled again takes the same
  pair, which the clients are built with:

  ```sh
  sudo -u fastrsc /opt/fastrsc/jdk/bin/java -cp /opt/fastrsc/fastrsc-deployment.jar \
      fastrsc.server.login.RsaKeyTool generate /var/lib/fastrsc/rsa
  ```

  It writes `server.pem` (0600) and `client.pem` in upstream's shapes, 512 bits, upstream's size (Crypto.java:94-119),
  refuses to overwrite either, and prints the modulus and exponent; `RsaKeyTool show /srv/fastrsc/server` prints them
  again (OpenSSL 3 refuses to read a 512-bit key back). The custom client is sent the public half in the server configs;
  an rscplus world file needs the modulus and exponent, which `ClientPointerTool` writes (Pointing the clients). A
  larger key (`generate <dir> 1024`) needs every client checked first (`docs/live-readiness.md`, Q6);
- the reference's realm confs, `database/` scripts and the rest of its working directory: the realm confs are in
  `/etc/fastrsc` (below) and the store is Postgres.

**Assembling it.** `DataRootTool` copies the data root's files into an empty directory and writes
`fastrsc-data-root.manifest` last: the reference's commit and embedded jar, and each file's path and SHA-256. Run it from
the deployment jar, as the data root's owner, never from inside the data root or an archive:

```sh
sudo -u fastrsc /opt/fastrsc/jdk/bin/java -cp /opt/fastrsc/fastrsc-deployment.jar fastrsc.server.DataRootTool assemble \
    /srv/fastrsc/server --reference <b62470c93.jar> --rsa /var/lib/fastrsc/rsa \
    [--words <dir>] [--sleepwords <dir>/conf/server/data/sleepwords] [--special-sleepwords <dir>]
```

- `--reference` is the reference's embedded jar at `b62470c93`, `fastrsc-corpus/jars/b62470c93.jar` (sha256
  `893dc55e…`, the jar the corpora's META names), or the same bytes built as `docs/upstream-tracking.md` §3.2 builds it.
  Any other jar is refused. The tool takes its `data/conf/server/`, `data/connections.conf`, `data/globalrules.txt` and
  `data/plugins.jar`, and nothing else of it.
- `--rsa` is the pair's directory (above), whose `server.pem` it writes 0600. `--words` is a directory holding any of the
  three word files, which it copies but does not list. `--sleepwords` and `--special-sleepwords` are directories of
  pictures only.
- It refuses a target that is not empty, and prints the count of files it listed. A run that fails leaves no manifest,
  which a boot refuses.

A data root is never changed in place but for the files above that change in place. To change it (new sleep words,
other word files to start from), assemble a new one into an empty directory, stop the realms' units, swap the two
directories and start the units. After a base bump the corpora's reference moves, and with it the jar a data root must
come from (`docs/upstream-tracking.md` §3.6).

**The boot check.** Before any world boots, each Main checks each data root its worlds read once against its manifest
(`LiveCheck`, a deviation: D-data-root-manifest; upstream boots on whatever its working directory holds), and exits 2
for any of these, naming each file (the first twenty, then a count):

- no manifest, or one from another reference than the corpora's;
- a file the manifest lists that is missing or has other content;
- a file under `conf/` it does not list: the world lists directories there and reads what it finds, the sleep words
  among them (CaptchaGenerator.java:95-96).

The files at the top of the data root that it does not list are not checked: the IP files, which an operator edits, the
word files, which staff's commands rewrite, and a world on its own's `logs/` and conf. Every other file is the reference's
or was given to the tool, so there is no override for an edit of one.

**The realm confs.** A realm is one ruleset, which each of its worlds runs (design §8). `deploy/radium.conf` is
Uranium's `uranium.conf` and `deploy/kimchi.conf` Coleslaw's `rsccoleslaw.conf`, at upstream's `273e630b6`, key for
key and in upstream's order (the user's choice), so every setting a player can observe is upstream's until an operator
changes it. `DeployExamplesTest` reads each beside the upstream conf it follows into the same config and fails on any
difference but these, which each file's header lists:

- left out: `db_name` (the database is the deployment's); `server_name`, `server_port`, `ws_server_port` and
  `world_number`, each world's own, which the properties files set; `milliseconds_between_spells` and
  `timed_events_interval`, which nothing reads, upstream included (ServerConfiguration.java:410, :649);
- `want_discord_*` false where Uranium or Coleslaw has true (Discord built but off, the user's decision; Event sinks,
  below);
- fastrsc's own section at the end:
  - `stop_countdown_seconds: 60`, the update countdown a stop runs first (systemd, below), the user's choice; 0 stops
    at once;
  - `game_logs: all`, the game logs kept in Postgres, by kind (`chat`, `private_messages`, `trades`, `staff`, `generic`,
    `live_feed`, `drops`, `reports`), comma-separated, or `all` or `none`. Staff read abuse reports in `abuse_reports` and staff
    actions in `staff_actions`; the rest is `game_log`, a view a line a row of the packed `game_log_chunks`, read through
    `game_log_between(from_ws, to_ws)`, `game_log_by_actor(character)`, `game_log_by_target(character)` and
    `game_log_by_party(character)` ("Watching it"), each day's GINs finding a character's chunks; a read by actor costing
    about ten times a table of lines' (0.32 s against 29 ms for 24,000 lines), and about thirty once the day is packed again
    (0.95 s, docs/schema.md §3.5)
    (`game_log_retention_days`, below);
  - `not_built: contain`, written out though it is the default.
  - `rock_respawn_percent: 100`, written out though it is the default: the share of its time, in percent, an emptied rock
    stays empty, rounded down to whole ticks and at least one, so 50 makes ore come back twice as often. At 100 a rock on
    a world at Jagex's 640 ms tick stays empty Jagex's ticks (coal 100, runite 2,400; U235) and one on any other world
    upstream's seconds; any other value scales either. 1 or more.
  - `respawn_population: 1000`, written out though it is the default: on a world at Jagex's tick an emptied rock's
    Jagex ticks (U235), a taken ground-item spawn's 2001 ticks (U239) and a killed NPC's Jagex ticks, for a type the
    recordings give them (U242), are cut by the world's players at the emptying, the take or the kill, every one in the
    world's list: base × (this − players) / this, rounded down, the players counted up to half of it (the form of Lost
    City's `~scale_by_playercount`, whose 4,000 the recordings reject). Then `rock_respawn_percent`,
    `item_respawn_percent` or `npc_respawn_multiplier` scales it, rounded down. A smaller value cuts more for each
    player, so it makes ore, spawns and NPCs come back sooner on a busy world; 0 cuts nothing. 0, or 2 or more. The
    default is one value, `Settings.JAGEX_RESPAWN_POPULATION`. Every other NPC type, and every world off Jagex's tick,
    keeps upstream's seconds.
  - `item_respawn_percent: 100`, written out though it is the default: the share of its time, in percent, a taken
    world spawn stays gone, rounded down to whole ticks and at least one. At 100 a spawn of Jagex's 2001 map on a world
    at Jagex's tick keeps its 2001 class's ticks (U239) and any other spawn upstream's seconds; any other value scales
    either. 1 or more.
  - `uncapped_experience: true`, the user's choice for both realms: a player's experience is a count the world keeps as a
    long, no `experience_limit` held to and no wrap past 2^32 quarter points, the realm conf's `want_experience_cap`
    ignored (D-uncapped-experience; docs/schema.md, Experience). A client is sent the most it shows rightly once a skill
    is past it: an authentic one 536,870,911 experience, the custom one 1,073,741,823; the store and the website keep the
    true count. Unset or false, upstream's int, its limit and its wrap, as every recording has them.
  - `security_change_interval_seconds` (1, 0 for none): the fewest seconds of game time between two password changes a
    player asks for, and between two recovery questions changes; one of the kind still waiting refuses another whatever
    this is (`D-change-password-rate`). A password change is a read of the account and up to two bcrypts on the login
    lane that every login waits behind; a recovery questions change keeps nothing and runs no bcrypt
    (`D-security-details-unkept`). The recovery and contact details screens and a recovery change's cancel, which read
    and write nothing, are answered at most once each in it (`D-security-screen-rate`).
  - `login_reads_per_second` (100, 0 for none): the login and registration packets a host may have read in a second,
    each an RSA decryption or more, or twice `max_logins_per_second` if that is more; past it the connection closes
    unanswered (`D-login-read-rate`). An IPv6 /64 counts as one host; 127.0.0.1 and an admin's host are not held to it.
  - `public_clients_only: true`, both realms: a player's session has a public address or is not made (Real client
    addresses, below; `D-public-clients`). Set it false, or leave it unset, for a world on a developer's machine or under test,
    whose clients are on loopback.
  - `fastrsc_websocket` (false): the fastrsc link, the bot transport (`docs/bot-transport.md` §12), many characters on
    one link opened by session token, over the WebSocket port's subprotocol `fastrsc-bot.1` and, with
    `bot_transport_port`, over TCP with TLS; its caps and buckets are the `bot_transport_*` keys of §12.7, `bot_transport_exempt_hosts` the hosts held to
    none (`D-bot-transport`, `D-bot-reattach`, `D-bot-per-ip`). Unset, nothing differs. The website's browser client
    logs in over it too, a link signed in by the token the website mints for the character, with no zstd from anywhere,
    compressed by the browser's `permessage-deflate` (`D-browser-link`): `bot_transport_max_deflate_links` (1,000) caps
    the JVM's links compressed so at once, about 300 KB off the heap each, a link past it going plain;
    `bot_transport_max_browser_links_per_ip` (unset, the world's `max_connections_per_ip`, 20) caps
    a host's browser links apart from its `bot_transport_max_links_per_ip`, and a browser player is held to
    `max_players_per_ip` as a socket's is, so a household or several tabs behind one address are not held to a bot's
    cap. A world whose website plays in browsers needs `fastrsc_websocket: true`. A link's login takes its token alone,
    whatever `password_logins` says, and a link's player registers no account, changes no game password and is sent
    no recovery or contact details screen, whatever `want_packet_register` and `password_changes` say
    (`D-password-changes`). `bot_transport` is gone: a conf naming it refuses the boot.
  - `upstream_websocket` (true): the WebSocket port takes upstream's game wire, a client's login on it as on the game
    port. False (needs `fastrsc_websocket: true`), the port takes fastrsc links alone, the launcher's and the browser
    client's among them; any other upgrade, the game's own WebSocket of a browser client of another site or an old
    client, is answered 403 and closed (`D-ws-bot-links-only`). The game port over TCP is not touched. Upstream's
    `want_feature_websockets` opens the port at all: off, neither is served there. `ws_bot_links_only` is gone: a conf
    naming it refuses the boot.
  - `password_changes` (true, upstream's): a player may change its game password in game. False, a change is
    refused: its request logged and the host's login attempt counted, as upstream does first, then nothing changed and
    nothing sent (`D-password-changes`). For a deployment whose players never log in by their game passwords. In-game
    registration is upstream's `want_packet_register`.
  - `auction_max_listings` (0, any number, as upstream): set, the most auction house listings a seller may have at once;
    one more is refused with "You can have at most N items listed at once." (`D-auction-bounds`). Every listing is sent
    whole to each player who opens the house, so a high value such as 1,000 is the backstop should one seller's listings
    ever be abused; unset, nothing differs from upstream.
  - `auction_max_listings_per_item` (0, any number, as upstream): set, the most listings of one item id a seller may have
    at once, its noted and unnoted forms one item; one more is refused with "You can have at most N listings of that
    item at once." (`D-auction-bounds`).

Change a realm's rules in its conf, never in one world's overrides: its worlds share one world image (design §5), and
`max_players_per_ip` counts across them (below), so the boot refuses it in a world's overrides. A key that
`connections.conf` sets cannot be changed in a conf: it is read first, and the first file to set a key keeps it
(`ConfSettings`, YMLReader.java:29-82). The TLS files are such keys (TLS, below).

The load-test deployment's Radium realm conf sets `max_logins_per_server_per_tick: 40` (upstream's 5, so 62 logins a second a world at 640 ms, not 7.8), the user's decision of 2026-12-02; `deploy/radium.conf` keeps 5.

The movement time-out counts as Jagex's did (500 ticks out of combat to the warning, 600 to the time-out) only on a conf
at `game_tick: 640` and `idle_timer: 300000`, as `radium.conf` has them; any other pair runs upstream's timer
(`PlayerEvents`, U202).

## Postgres

Postgres 19 on the same box (the tests run 19.0). `deploy/postgresql.conf` holds the settings the load report ran with,
the four the schema's bench chose (`docs/schema.md` §3.3, §5), starting points for the rest, and the primary's side of a
replica (Backups); drop it into `conf.d/`. The four: `wal_compression = lz4` and `default_toast_compression = lz4`
(a server built with lz4, as PGDG's and Debian's packages are, where lz4 is TOAST's default already; one without refuses
the conf at start), `checkpoint_timeout = 15min` with `max_wal_size = 4GB` (crash recovery replays up to 15 minutes
of WAL, some 200 MB at the target, in seconds), and `shared_buffers = 512MB`. Keep data checksums on, initdb's default for a new cluster:
`SHOW data_checksums` says `on`.

```sh
sudo -u postgres createuser --pwprompt fastrsc
sudo -u postgres createdb --owner fastrsc fastrsc
printf '%s\n' '<the password>' > /etc/fastrsc/database-password
chown root:fastrsc /etc/fastrsc/database-password && chmod 0640 /etc/fastrsc/database-password
```

`pg_hba.conf`: `host fastrsc fastrsc 127.0.0.1/32 scram-sha-256` (and `::1/128`). The schema is fastrsc's own: the first
JVM to boot runs every migration not yet applied (`Database.open`, under an advisory lock, in one transaction), so there
is no separate step.

**Connections.** A realm's JVM opens one pool (`database.pool`, 20 here, the load report's 4 a world) and, outside it,
per world one connection for each store lane (`store_lanes`, 8), one for logins, one for account changes, the
heartbeat's and the bus's `LISTEN` (`PgCharacterStore`, `WorldNode`, `PgBus`): 12 a world, one more while its
partitions pass runs, 80 a JVM, 160 for both, so `deploy/postgresql.conf` sets `max_connections = 200` for the importer, the backup,
psql and a replica beside them. A lane's connection opens at its first save and stays open.

## The deployment's properties

`DeploymentConfig` reads each file (`backbone/src/main/java/fastrsc/backbone/DeploymentConfig.java` documents every key):

| Key | Here | Notes |
|---|---|---|
| `database.url`, `.user`, `.password_file`, `.pool` | localhost, `fastrsc`, the password file, 20 | the password file's first line |
| `bus` | `postgres` | `memory` only when every world of the deployment is in one JVM |
| `expiry_seconds`, `heartbeat_seconds` | 30, 5 | a crashed world's sessions free once its heartbeat is this stale; an expiry under three heartbeats is refused at boot (`docs/backbone.md`, Heartbeat and expiry) |
| `bus_retention_minutes` | 60 | a world away longer starts over from a snapshot |
| `game_log_retention_days` | 180 | how many days before today `game_log` keeps: a day is dropped whole once its every line is that old, never a row deleted; unset keeps every day, about 20 B a line packed (docs/schema.md §3.5, §5 decision 4). Abuse reports, staff rows and hand-overs are kept whatever it says. Set it alike in both realms' files: the worlds' partition upkeep takes turns, so the shorter one set holds |
| `login_history_retention_days` | 365 | likewise for the login history (`game_session_log`, `login_refusals`, with each login's address): a month is dropped whole once its every row is that old; unset keeps every month. Set it alike in both realms' files |
| `realms` | `radium, kimchi` | declared at boot; both files declare both |
| `realm.R.data_root`, `.conf` | `/srv/fastrsc/server`, `/etc/fastrsc/R.conf` | each world of the realm's, unless the world names its own |
| `realm.R.overrides` | none | applied before each world's own |
| `metrics.listen` | `127.0.0.1:9461` (authentic), `127.0.0.1:9462` (cabbage) | the JVM's metrics endpoint (Metrics, below); `off` for none, as the importer's |
| `world.N.name` | the number: `1` … `5`, `1001` … `1005` | its `server_name`, which players see: "Welcome to 1001!", and a friend's world in the custom and 235 clients' friends lists |
| `world.N.realm` | the realm | its data root and conf the realm's |
| `world.N.overrides` | `world_number=N`, both ports | applied after the confs |
| `world.N.log_dir` | `/var/log/fastrsc` | `<server name>.log`, lower case, spaces as `_` |
| `world.N.take_over`, `.store_lanes` | false, 8 | `take_over` reaps a live instance of the number: keep it off |
| `world.N.lazy_autosaves` | true (the default) | autosaves commit without waiting for the log's flush: a crash of Postgres or the box loses up to about 600 ms of them, final and forced saves staying durable (design §7, the user's decision) |

- **World numbers** are unique across the deployment (`worlds.number`), and `world_number` must equal each: a private
  message carries it, and with the world's own count it tells messages apart across worlds.
- **World numbers and names** are the user's: Radium 1 to 5, Kimchi 1001 to 1005, each named by its number. They live
  in the properties files alone, so renumbering is an edit there. A number is 1 to 65,535: a 235 client's private message
  carries it in two bytes. A client before 205 is sent a friend's world in one byte; one numbered past what it can show
  is shown online on a world it cannot number (D-friend-world-number in `docs/deviations.md`).
- **Ports**: Radium's world N listens on 43590+N (TCP) and 43490+N (WebSocket), Kimchi's 100N on 43600+N and
  43500+N, in the examples.
- **The auction house** is Cabbage's alone: every world whose realm conf has `spawn_auction_npcs` serves it, through the
  deployment's database (`docs/auction-house.md`). No world override turns it off.
- **Players per IP** (`max_players_per_ip`, upstream's 10 on Uranium and 20 on Coleslaw) count across the realm's worlds,
  the user's rule: a host with that many players in any of the realm's worlds is answered upstream's IP_IN_USE, 6
  (LoginRequest.java:248-252, LoginResponse.java:11), on each of them, and counts its own in the other realm. Upstream
  counts one server's players, and the check is upstream's but for the count it reads. 127.0.0.1 is exempt, as upstream's
  is (LoginRequest.java:249). The count is the JVM's: a realm's worlds are in one JVM here, and a realm split across two
  would count each part on its own. A world's overrides may not set it, and worlds of one realm with different limits
  are refused at boot.

**The boot refuses a live world under test.** `fastrsc.backbone.Main` reads each world's settings as its boot will, and
exits 2 before opening the database if any world has `test_capability` on or `not_built=stop` (`LiveCheck`), or a setting
the boot itself refuses; the message names the world. Lockstep, `boot_seed`, `clock_origin`, scratch stores and
auto-created accounts already need the test capability, so a world that passes has none of them, and none of the test
commands (`::testreset`, `::setcachekey`, `::setbank`, `::follow`, `hit_debug`). The world-on-its-own `Main`
(`fastrsc-server.jar`) makes the same check.

## TLS for `wss://`

A world listens for WebSockets when its conf has `want_feature_websockets` (all four upstream confs do) and both
`ssl_server_cert_path` and `ssl_server_key_path` name readable files; without them it logs
`ERROR: the WebSocket listener on port … is not started` and serves TCP only. Set both in the realm's properties file,
`realm.R.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem, ssl_server_key_path=/etc/fastrsc/tls/privkey.pkcs8.pem`
(commented in the examples): the data root's `connections.conf` sets both empty before the realm conf is read, so a
conf's lines for them are ignored (The realm confs, above). The chain is PEM (the first certificate in
its validity), the key PKCS#8 PEM (`-----BEGIN PRIVATE KEY-----`, RSA or EC). Turn an older key into PKCS#8 with
`openssl pkcs8 -topk8 -nocrypt -in key.pem -out key.pkcs8.pem`.

One certificate serves every world (each on its own port). The files are read again within an hour of either changing
(`Tls`), so a renewal needs no restart; certbot's `live/` files are root's, so give the `fastrsc` group read access to
copies a deploy hook makes, for example in `/etc/fastrsc/tls/`.

## Trusted proxies

A world takes every connection's client to be its socket's peer, as upstream does (RSCConnectionHandler.java:126,
LoginRequest.java:48). Behind a proxy that makes every player the proxy's address, 127.0.0.1 for one on the box, which
upstream exempts from the per-IP limits and bans (Network, below). Three keys, in the realm's conf or a world's
overrides, let a world take a trusted proxy's word for the client instead (D-trusted-proxies in `docs/deviations.md`):

| Key | Default | Meaning |
|---|---|---|
| `trusted_proxies` | none | addresses and CIDR blocks, by spaces (commas split an overrides list): the peers whose word is taken. None turns the rest off |
| `client_address_headers` | none | the WebSocket port: the upgrade's headers naming the client, tried in order, each read from its right past the trusted hops: `CF-Connecting-IP` behind Cloudflare |
| `proxy_protocol` | `off` | the game port: `required`, a trusted peer sends a PROXY v1 or v2 header naming a client first or is refused; `optional`, it may; `off`, it is its own client. Under `public_clients_only`, `optional` is `required`: a trusted peer's connection with no header is refused |
| `ws_origins` | none | the origins (`https://host[:port]`) whose pages a browser's WebSocket is taken from: another page's is refused, 403 (D-ws-origins). None takes any, as upstream does |

A peer not trusted is its own client whatever it sends. A trusted peer's connection reaches the world only once it has
said who its client is, and a header it sends malformed or naming trusted addresses alone, or not within 10 seconds,
refuses the connection. An IPv6 client a proxy names counts by its /64. The address is then the connection's for
everything: the packet filter, IP bans and mutes, the per-IP limits and password guesses, the login history, staff
views and the logs. A conf file drops a value with two colons (YMLReader.java:50-81), so an IPv6 block goes in the
overrides.

The word taken is only as good as the proxies. Every header listed must be set or replaced by every trusted proxy a
client can reach the port through, or the client names itself: Cloudflare replaces `CF-Connecting-IP` at its edge, so
list it alone behind the tunnel. Under `optional`, no trusted peer may relay a client's bytes unread to the game port (an
SSH forward, `cloudflared access tcp`), or the client sends its own PROXY header.

`ws_server_path` (`/` unless set) is the path a world's WebSocket port serves its upgrade on, for a proxy that routes
by path and cannot rewrite it (D-ws-server-path). Cloudflare's tunnel is one: the website's hostname routes
`/ws/<world>` to each world's WebSocket port on the loopback address (The browser client, under The website).

## Real client addresses

Every IP ban and mute, the related accounts `::banall`, `::muteall` and the website find, the per-IP limits and the login
history read a session's address, so a deployment wants each to be the player's own. Upstream takes any (`D-public-clients`
in `docs/deviations.md`); three keys, in the realm's conf or a world's overrides, make it so:

| Key | Default | Meaning |
|---|---|---|
| `public_clients_only` | `false` | `true` (the examples): a trusted peer's WebSocket names a client by one of `client_address_headers`, and its game port connection by a PROXY header under `optional` or `required`, a public one, or it is refused before the world sees it; a trusted peer's game port connection under `proxy_protocol: off` is its own client. Then a login or registration from an address that is not public (loopback, RFC 1918, CGNAT, link-local, ULA, unspecified, multicast, reserved, documentation) is refused, answered 8 (a registration as a restricted localhost is), unless the account is one of `operator_local_accounts`, judged by the account the login finds (a former name's new one). A registration or an auto-create (`auto_create_accounts`) from an address that is not public is refused whatever the name, and no registration, in a world or on the website, takes a name of `operator_local_accounts`: the operator's tools make those accounts. A world whose ports bind every interface (no `bind_address`) logs a `WARNING` at boot |
| `operator_local_accounts` | none | names, a trailing `*` a prefix (`Bot* Probe*`), by spaces (commas split an overrides list), any case, `_` for a space: the operator's own clients, which may play from loopback or the LAN. Such a session is operator-local: logged so (`login name=… ip=127.0.0.1 operator-local`), counted by the packet filter at its address, but its address is written on the account nowhere, neither as the login IP nor as a creation IP (0.0.0.0 instead), so no IP sanction or webclient-only test ever sees it, and no address that is not public is ever IP banned or muted. Needs `public_clients_only` |
| `bind_address` | every interface | the one address, a literal, the world's game, WebSocket and bot transport ports listen on: `127.0.0.1` behind a proxy on the box, so no other host reaches them but through it. `::1` goes in the overrides (two colons) |

Each refusal is logged with its reason: `refusing a WebSocket from 127.0.0.1: it names no client by cf-connecting-ip
(public_clients_only)`, `… its cf-connecting-ip header names 10.1.2.3, not a public address (public_clients_only)`,
`refusing a connection from 127.0.0.1: no PROXY header (public_clients_only)`, `refusing the login of Bob from
192.168.1.5: not a public address, nor an account of operator_local_accounts (public_clients_only)`.

Behind Cloudflare, `CF-Connecting-IP` is the visitor's address, IPv4 or IPv6, which counts by its /64. Cloudflare's
Pseudo IPv4 under "Overwrite Headers" replaces it with an address in 240.0.0.0/4, which is not public: every IPv6 player
would be refused, so keep Pseudo IPv4 off or at "Add Header". The operator's tools on the box (bots, a stress run) dial
the game port on 127.0.0.1 under `proxy_protocol: off`, or bot links over `bot_transport_port` (`tcp://127.0.0.1:<port>`),
and name their accounts in `operator_local_accounts`; through the WebSocket port they would need a header, which nothing
on the box sets, and are refused.

Under `public_clients_only` no row of the world's records a session's address that is not public: the login history's
sessions and refusals, a login nonce and the staff log have 0.0.0.0. An address not public links no characters: `::banall` and `::muteall` of a character never seen at a public
address act on no one, and say so in upstream's words (`… was a webclient-only player.`); `::ban` it by name.

Whatever the policy, accounts relate by the exact address, an IPv6 one by its /64, never by upstream's `LIKE '%ip%'`
(1.2.3.4 relates no one at 11.2.3.45), and no address that names no host (0.0.0.0), nor 127.0.0.1, relates anyone or
is IP banned or muted. An IP ban or mute of an IPv6 address holds its whole /56; one player's count of connections
and logins stays by its /64. Every address is written as the worlds write it: IPv4 dotted, IPv6 as its /64's first
address (`2a01:4f8:1:2:0:0:0:0`), on the worlds and on the website alike.

The website holds its own requests to the same rule with `map.public_clients_only = true` (the example), by its
`map.trusted_proxies` and `map.client_address_header`: a request that names no public client (a direct one to
`map.listen`, an SSH tunnel's, a proxy's naming loopback or the LAN) signs in a user made before but signs up none
(`?login=address`, logged `discord sign-up from 127.0.0.1: refused, it names no client by cf-connecting-ip
(public_clients_only)`) and makes no character (403 `address`), and every address the website records of it (its
session, its staff rows, a launcher's sign-in) is 0.0.0.0. Keep `map.listen` on loopback (`127.0.0.1:43620`, the
default) behind the proxy on the box.

## Pointing the clients

An RSC server sends no world list: each client carries its own, and none of them knows this host until it is told.
`ClientPointerTool` writes what each family OpenRSC supports needs, from the deployment's properties files and each
world's conf and `client.pem` as the world boots them; it reads neither the database password nor `server.pem`:

```sh
sudo -u fastrsc /opt/fastrsc/jdk/bin/java -cp /opt/fastrsc/fastrsc-deployment.jar fastrsc.backbone.ClientPointerTool \
    game.example.org /var/lib/fastrsc/clients /etc/fastrsc/radium.properties /etc/fastrsc/kimchi.properties
```

| File | For | What |
|---|---|---|
| `rscplus/worlds/NN_<name>.ini` | rscplus (Jagex's 235 client) | a world file: host, TCP port, the RSA modulus and exponent, `servertype` 1 for members; copy them into rscplus's `worlds/` |
| `custom/<world>/ip.txt`, `port.txt` | OpenRSC's custom client | its `Cache/ip.txt` and `port.txt`, as OpenRSC's launcher writes them; the key comes in the server configs |
| `web.txt` | the web client (the custom client in a browser) | each world's `wss://<host>:<ws port>/`, its page's `?server=` |
| `old-clients.txt` | the clients before 235 | WinRune's arguments as OpenRSC's launcher passes them; rsc-c's arguments (a 177 build) and `options.ini` lines, the key in hexadecimal; the 177 and 38 web builds' `#fragment` |
| `launcher.txt` | a fork of OpenRSC's launcher | where its servers are compiled in (`ConfigCreator.java`, `ClientLauncher.java`, `ClientUpdater.java`), and each world's ports and the clients it takes |

The authentic clients are pointed only at the worlds that take them: `custom_sprites` (Coleslaw's conf) refuses every
client below 10000, and `enforce_custom_client_version: false` lets in the custom client of any version
(LoginRequest.java:218-224), so the example writes rscplus and old-client pointers for worlds 1 to 5 and custom ones for all ten. A world has web pointers only where its WebSocket listener
starts (TLS, above). The directory must be new or empty, a world may be in one file only, and a public pair (as
`LiveCheck` refuses) is refused. Run it again after a change of host, ports or key, into a fresh directory.

OpenRSC's launcher points at upstream's servers, compiled in; a fork with this deployment's worlds is not part of
fastrsc yet (`docs/live-readiness.md`, O6, Q22).

## systemd

```sh
install -m 0644 deploy/fastrsc@.service deploy/fastrsc-backup.service deploy/fastrsc-backup.timer /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now fastrsc@radium fastrsc@kimchi fastrsc-backup.timer
```

- **The JVM** (`fastrsc@.service`): a fixed 4 GB heap a realm (`-Xms` = `-Xmx`), generational ZGC and compact object
  headers, the load report's flags, under which the full target's two JVMs took 9.1 to 9.5 GB of the 16 with Postgres
  (`docs/performance.md`). Beside them: GC logs, a heap dump on running out of memory, and a flight recording of the last
  24 hours (`fastrsc.Tick` among its events). `/etc/fastrsc/<realm>.env` can set `FASTRSC_HEAP` and add flags in
  `FASTRSC_JVM_EXTRA`. `-XX:+ExitOnOutOfMemoryError` is not set: a JVM that runs out stays up, sick, until someone stops
  it with its saves; one that exits loses everything since each player's last save, and the unit then restarts it.
- **Stopping** (`systemctl stop fastrsc@radium`) sends SIGTERM, which the shutdown hook answers: with
  `stop_countdown_seconds` set (60 in the realm confs), every world runs `::update`'s countdown and message at once
  (players see the client's system update timer) and waits for it; then each world, last booted first, logs everyone
  out and saves them (once its auction house's operations in flight have answered, up to 10 s), writes its clans, then
  marks its instance down, which frees every session; the
  JVM exits as SIGTERM's 143 (`SuccessExitStatus=143`). A full world's saves took 10 s in the persistence bench, and a
  world's stop waits at most 60 s for its saves and 10 s for its game thread: `TimeoutStopSec=420` holds the 60 s
  countdown and five worlds' longest stops. A longer countdown needs a longer timeout, and
  `systemctl kill --signal=SIGKILL` skips both countdown and saves.
- **`::update` and `::shutdown`** stop their worlds the same way when their countdown ends; once no world of the JVM is
  left it exits 0, which `Restart=on-failure` does not start again. `::restart`'s world boots again in the same JVM.
- **The daily shutdown** (`want_auto_server_shutdown`, `restart_hour`; off in both realm confs, as upstream's) stops the
  worlds the same way and exits 3, which `RestartForceExitStatus=3` starts again: upstream leaves the restart to the
  host.
- **A crash** (`Restart=on-failure`) restarts after 40 s: the crashed instance stays up until its heartbeat is 30 s
  stale, and booting the number again before that is refused (`WorldRunning`). Its players' characters are as they were
  at their last save, as upstream's are after a crash.
- **A fence** (`fenced: …`) restarts the whole realm: the fenced world stops at once, unsaved, and the process exits 75,
  which runs the same shutdown hook as a stop. The JVM's healthy worlds run the 60 s update countdown, so their players
  are warned, then save and stop as above; `Restart=on-failure` then boots the realm again after `RestartSec` (40 s). The
  fenced world is back after about the countdown, the healthy worlds' saves and `RestartSec`: some two minutes.
- **Exit 2** is a config the boot refused (`RestartPreventExitStatus=2`): fix the config, then start it.
- **Postgres** is `Wants=` and `After=`: a restart or crash of Postgres leaves the realms running, and they resume once
  it is back (Outages, below). For a planned stop of Postgres longer than a few minutes, stop the realms first: a stop
  while Postgres is away loses the saves still waiting for it.
- **The Postgres unit's name** differs between distributions (`postgresql@19-main` on Debian); edit `Wants=` and
  `After=` to match.
- `LimitNOFILE=65536`: five worlds of 2,000 players, each a socket, some two.

## Logs

| Where | What |
|---|---|
| `journalctl -u fastrsc@radium` | every world's log lines, each at its priority and named for its world (`<4>[2] Tick 812 is late: slip 92ms, took 712ms`), the backbone before a world has its log, and the content's own log lines (`LOGGER` in the ported plugins, at INFO by the unit's flags; without them only errors print) |
| `/var/log/fastrsc/<server name>.log` | the world's log, each line `<instant> <LEVEL> <text>`: its settings (`not_built: contain`), logins and logouts, a summary each minute, late and skipped ticks, failures of saves, logins and events, the packet filter's bans, outages, `fenced`, and each contained gap |
| `/var/log/fastrsc/audit/<server name>-<yyyyMMdd>-<HH>.audit` | the world's audit log (`AuditLog`): hand-overs and saves, an hour a file (UTC), gzipped once its hour is over; on unless the conf sets `audit_log: false`, `audit_movements: true` adds every container change. `fastrsc.server.audit.AuditTool` reads it (`docs/item-integrity.md` §14.6). Nothing removes old files |
| `/var/log/fastrsc/crashes/<yyyyMMdd-HHmmss-SSS>-<server name>-<kind>/` | a crash report (`CrashReports`), one directory each, made whole before it appears: `crash.txt` (what failed, the world, realm, tick, jar SHA-256 and the stack), `state.txt` (the players involved, their containers, fence, saves, events and regions) and `inbound.txt` (their packets as the inbound log's ring holds them, parsed, and the disk segment to look in for more). Written when the world fails fast (an unbuildable save row, its structures disagreeing on who is in it), when a tick throws, and when the game thread dies; the same failure at most once in ten minutes, any but a fail-fast at most once a minute, an `ALERT crash report written: <path>` line naming each. `crash_dir` moves them; past `crash_dir_cap_mb` (256) the oldest go. Not a recording: nothing in it replays. `java -cp <server jar> fastrsc.server.ops.CrashTool list <dir>`, `show <report>` or `show <dir> last` reads them |
| `inbound_log_dir` (unset: none) | the inbound log (`InboundLog`): every packet each player sends, its frame's bytes with the tick, wall time, player (character id and index) and opcode; passwords, recovery answers and details, bank PINs and any packet that would not parse withheld. Always kept in memory in a ring of `inbound_ring_mb` (32) for crash reports; with `inbound_log_dir` set, also written to zstd segments `<server name>-<yyyyMMdd-HHmmss-SSS>.ilog.zst` there, the oldest deleted past `inbound_log_mb` (10240), by a writer thread that never holds the game thread up: a writer behind loses packets to the disk, counted in the log (`LOST`) and in an alert at the stop. `java -cp <server jar> fastrsc.server.ops.InboundTool <dir> [--player <name or #id>] [--world <n>] [--opcode <n>] [--from <instant>] [--to <instant>] [--ticks <a>-<b>] [--limit <n>]` prints the packets that match, parsed. Not a recording: nothing in it replays |
| `/var/log/fastrsc/gc/<realm>.log*` | the JVM's GC log, rotated by the JVM (10 × 20 MB) |
| `/var/log/fastrsc/<realm>.jfr` | the flight recording, written at exit; `jcmd <pid> JFR.dump name=live filename=…` takes one at any time |

`deploy/logrotate.conf` rotates the worlds' logs daily (or at 200 MB) by copy and truncate, since a world never reopens
its log.

A line's level is `ERROR`, `WARN` or `INFO` (`Journal`), the same in the file and the journal, so
`journalctl -u 'fastrsc@*' -p warning` reads every world's problems, and `-p err` its failures; lines that begin `ALERT`
are INFO, so read them with `journalctl -u 'fastrsc@*' -g ALERT`. The unit names each
JVM's lines `fastrsc-<realm>` (`SyslogIdentifier`). `-Dfastrsc.journal=false` in `FASTRSC_JVM_EXTRA` keeps them to the
files. The lines a script reads are `key=value`, one event a line:

```
login name=alice ip=203.0.113.7 client=custom version=10009 index=12 online=347
logout name=alice online=346
summary players=346 ticks=94 mean_ms=4.1 max_ms=18.3 late=0 skipped=0 logins=12 saves=40 save_failures=0 not_built=0 exceptions=0
```

`logout … unsaved` is a player whose session moved to another world, saved there. The summary covers the minute since
the last; `late` and `skipped` count as the lines below do.

Lines worth an alert:

| Line | Level | Means |
|---|---|---|
| `NOT BUILT, contained: <action> of <who> failed: …` | WARN | a player reached something fastrsc has not built; only that action failed |
| `UNREACHABLE, contained: <action> of <who> failed: unreachable: …` | WARN | a guard no caller should take was reached (the line names the invariant that failed); only that action failed. A bug to report, not a gap |
| `unsupported command ::<command> of player <name>: refused` | INFO | a staff member used a command this server does not support (below) |
| `Tick N is late: slip …ms, took …ms`, `Tick N …ms behind. Skipping …` | WARN | the tick after N started more than a tenth of a tick after it was due (how far, and how long N ran); or the world fell whole ticks behind and skipped them. A tick that runs a little over its length, after which the next still starts on time, is not late |
| `ALERT could not save <name>, asking again in 10 s; …` | INFO | the store refused a save for a reason other than an outage: the character stays at its last save, asked again every 10 s (`fastrsc_saves_failing`) |
| `could not save <name> at shutdown: …`, `let <name> go unsaved: …` | ERROR | a final save failed, or the session moved to another world |
| `ALERT stopped with N of M characters unsaved, …` | INFO | a world's stop left characters at their last save |
| `ALERT the audit log in … could not be written, …` | INFO | the audit log's lines since are lost (`fastrsc_audit_write_failures_total`) |
| `fenced: …` | ERROR | the world lost its instance and stopped without saving; the process then exits 75, its other worlds saved, for systemd to start it again |
| `ALERT virtual threads have not run for N s: …`, `ALERT the I/O poller has woken no virtual thread for N s: …` | INFO | every link, socket, feed and store lane of the JVM is stalled; the line names the `threads.json` holding every thread's stack, in a crash report of the JVM's own (`<time>-jvm-carriers-stalled`, one a stall, in the first world's `crash_dir`) (`fastrsc_virtual_threads_stalled_seconds`); `virtual threads run again after N s` when it ends |
| `the database is out of reach, waiting: …`, `… still out of reach after N tries`, `the database is reached again, after N failed tries` | WARN | Postgres unreachable from a world's heartbeat, bus or clan writer, and back |
| `the database is out of reach: saves wait for it …`, `the database is still out of reach after N s: …`, `the database answers again: …` | WARN | saves waiting out an outage, and written once it is over (Outages) |
| `beat again after N s: reaping no world for the next …` | WARN | the heartbeat back from an outage, giving every other world time to beat first |
| `ALERT partitions: <partition> not made: <table>_default holds rows of its range, …` | INFO | the partitions' upkeep (below) found rows of a day or month in the table's default partition, written before the partition was made (the database out of reach as the day began, or a world whose game clock is days off): they stay there, and the range's lines keep going there, until an operator moves them out |
| `partitions: … not made, trying again at the next pass`, `partitions: a pass failed, …` | INFO | the upkeep could not take a table's lock within 5 s, or was refused; the next pass tries again |
| `game thread died`, `exception in server tick` | ERROR | a bug |

**The partitions' upkeep.** `game_log_chunks` holds a partition a day of game time, `staff_actions` and `handovers` one a month
(docs/schema.md §2.4). Each world's heartbeat starts a pass at its first beat, every hundredth and when the game day
changes, on a thread of its own and under an advisory lock, so one world passes at a time: it makes today's and
tomorrow's day and this month's and next month's, packs each closed day again into chunks of up to 1,000 lines and
gives it its GINs on the chunks' actors and targets (one transaction a day, which locks that day: about 4 to 6 s for six
hours of the stress deployment's lines), and gives the days being written GINs of their own (docs/schema.md §3.5); and with
`game_log_retention_days` drops the days past it, and with `login_history_retention_days` the login history's months past
it. `partitions: made […], indexed […], dropped […]` logs what a pass did.
A row no partition covers goes to the table's default partition, which is empty while the upkeep keeps up.

## Watching it

```sql
-- the worlds and their heartbeats
SELECT number, name, realm, up, now() - heartbeat AS since_beat, booted_at FROM worlds ORDER BY number;
-- players online, by world
SELECT world, count(*) FROM game_sessions WHERE world IS NOT NULL GROUP BY world ORDER BY world;
-- the game log is read through two functions: the lines of a span of wall seconds (to the second not included), and a
-- character's lines; a read of the view game_log by at_ws alone unpacks every chunk of the days it reads
SELECT at_ws, kind, actor, target, message, detail FROM game_log_between(1795874400, 1795874460) WHERE world = 1
 ORDER BY chunk, line;
SELECT at_ws, world, kind, target, message, detail FROM game_log_by_actor(42) WHERE at_ws >= 1795874400
 ORDER BY at_ws, chunk, line;
-- to or about a character, and by, to or about it
SELECT at_ws, world, kind, actor, message, detail FROM game_log_by_target(42) WHERE at_ws >= 1795874400 ORDER BY at_ws;
SELECT at_ws, world, kind, actor, target, message FROM game_log_by_party(42) WHERE at_ws >= 1795874400 ORDER BY at_ws;
```

Tick times, players and NPCs per tick, each phase's time and the bytes sent are in the flight recording:
`jfr print --events fastrsc.Tick <file>`, or `jfr summary`. Staff in game have upstream's `::online` and `::uptime`.

## Metrics

Each realm's JVM serves its metrics in Prometheus's text format at `metrics.listen` (`http://127.0.0.1:9461/metrics`
for the Radium realm, `:9462` for Cabbage), on the loopback address only unless the file says otherwise: there is
no authentication, so put a scraper on the box or a tunnel in front, never an open port. `GET` and `HEAD` of `/metrics`;
anything else is 405. Every world's series carry `world`, `realm` (and `fastrsc_world_info` the name).

| Metric | Type | What |
|---|---|---|
| `fastrsc_world_info` | gauge | 1, with the world's name |
| `fastrsc_tick_seconds` | histogram | each tick's run time, buckets from 5 ms to 5 s with 430 and 640 ms among them |
| `fastrsc_ticks_late_total`, `fastrsc_ticks_skipped_total` | counter | late ticks as above, and ticks skipped behind |
| `fastrsc_players_online` | gauge | players in the world |
| `fastrsc_realm_players_online` | gauge | players in the realm's worlds in this JVM |
| `fastrsc_players_by_family` | gauge | players by client family (`custom`, `authentic`, …) |
| `fastrsc_connections{transport}` | gauge | open connections, `tcp` and `websocket` |
| `fastrsc_bot_links`, `fastrsc_bot_link_channels`, `fastrsc_bot_link_channels_max`, `fastrsc_bot_link_opens_in_flight` | gauge | open bot transport links; the channels on them, and the most on one; their opens not yet answered (docs/bot-transport.md §3.8) |
| `fastrsc_bot_link_queue_peak_bytes` | gauge | the most bytes any open bot transport link has had waiting to be written since it opened |
| `fastrsc_bot_link_write_seconds_max`, `fastrsc_bot_link_since_write_seconds_max` | gauge | the longest any open link's write under way has taken (0 for none), and the longest since any open link's last write ended |
| `fastrsc_bot_link_read_bytes_total`, `fastrsc_bot_link_written_bytes_total` | counter | bytes the bot transport's links have read, and written as sent (compressed) |
| `fastrsc_logins_total`, `fastrsc_login_refusals_total{code}` | counter | logins let in, and refused by upstream's answer code |
| `fastrsc_login_queue` | gauge | logins waiting for the next login pass |
| `fastrsc_save_seconds` | histogram | each save, from the pass that asks for it to its completion on the game thread |
| `fastrsc_saves_total{outcome}` | counter | saves `written`, `unreachable` (waiting out an outage), `session_lost`, `failed` |
| `fastrsc_saves_waiting` | gauge | saves waiting for the database |
| `fastrsc_saves_failing` | gauge | characters whose save the store refuses, asked again until one goes through |
| `fastrsc_audit_lines_total`, `_bytes_total`, `_write_failures_total` | counter | the audit log's lines and bytes written, and its writes that failed |
| `fastrsc_not_built_contained_total` | counter | actions failed on something not built |
| `fastrsc_unreachable_contained_total` | counter | actions failed on a guard no caller should take (`UNREACHABLE, contained`) |
| `fastrsc_exceptions_contained_total{kind}` | counter | exceptions caught and logged, `plugin` or `engine` |
| `fastrsc_database_up` | gauge | 1 while the world's heartbeat reaches Postgres |
| `fastrsc_heartbeat_age_seconds` | gauge | since the world's last beat |
| `fastrsc_fenced` | gauge | 1 once the world has lost its instance |
| `fastrsc_worlds_reaped_total` | counter | stale worlds this one reaped |
| `fastrsc_bus_lag_messages`, `fastrsc_bus_lag_seconds` | gauge | how far the world's bus reader is behind the bus |
| `fastrsc_virtual_threads_stalled_seconds` | gauge | the JVM's: how long the oldest virtual thread the carrier watch started, or loopback byte it wrote, has waited to run or be read; 0 while they run |
| `jvm_memory_used_bytes`, `_committed_bytes`, `_max_bytes{area}` | gauge | heap and non-heap |
| `jvm_memory_pool_used_bytes{pool}` | gauge | each memory pool |
| `jvm_gc_collection_seconds_count`, `_sum{gc}` | counter | each collector's collections and their time |
| `jvm_threads_current`, `process_uptime_seconds` | gauge | |

The game thread's cost is a few counter writes a tick (15 ns a tick, 9 ns a login or save, `MetricsTest`); a scrape
reads them on the endpoint's thread. Alerts worth setting: `fastrsc_database_up == 0`, `fastrsc_fenced == 1`,
`fastrsc_virtual_threads_stalled_seconds > 3`,
`rate(fastrsc_ticks_skipped_total[5m]) > 0`, `fastrsc_saves_waiting > 0` for minutes, `fastrsc_saves_failing > 0`, any `fastrsc_audit_write_failures_total`, a rise in
`fastrsc_not_built_contained_total` or `fastrsc_exceptions_contained_total`, any `fastrsc_unreachable_contained_total`, and `fastrsc_bus_lag_seconds` above a few.

## The world feed

A world can serve its whole state to the map service (`docs/2026-11-24-world-map.md`): every player with position,
look, what it wears, combat level and hits, every NPC (those nobody sees too), every ground item, every scenery and
boundary that is not the one the world booted with (a fire lit, a stump, a mined rock, a door opened, anything content
adds, removes or replaces), and the public, private, clan and global chat. It is off unless the world's overrides (or the realm's conf) ask for it; each world has a feed, and a port,
of its own. At each sampled tick's cleanup, after the update packets, the game thread copies what changed since the last
sample into a buffer and hands it to the feed's thread through a bounded queue (`FeedRecorder`, `WorldFeed`); that
thread keeps the world as the samples left it, diffs, encodes and serves. The game thread never waits for it: with no
buffer free the tick goes unsampled and the next sample is full. It reads the world and changes nothing a player sees
(every corpus replays clean with it on). Scenery costs a tick nothing until an object is registered or unregistered,
which appends it to a journal; a sample reads only the places the journal names, and keeps only those that differ from
the boot, so a fire burnt out is forgotten.

| Key (conf or `world.N.overrides`) | Default | Notes |
|---|---|---|
| `world_feed` | `off` | `host:port`, or a port alone on 127.0.0.1. Keep it on the loopback address: the feed carries what players hide (chat, opted-out players, invisible staff) |
| `world_feed_token_file` | none, required with a feed | its first line, 32 characters or more, is the token every reader sends; without it the world refuses to boot |
| `world_feed_interval` | 1 | a sample every this many ticks |

```sh
head -c 48 /dev/urandom | base64 > /etc/fastrsc/world-feed-token
chown root:fastrsc /etc/fastrsc/world-feed-token && chmod 0640 /etc/fastrsc/world-feed-token
# in radium.properties, world 1's feed on 127.0.0.1:44001:
world.1.overrides = world_number=1, server_port=43591, ws_server_port=43491, world_feed=44001, world_feed_token_file=/etc/fastrsc/world-feed-token
```

`GET /v1/feed` with `Authorization: Bearer <token>` answers 200 and a stream of binary frames
(`application/vnd.fastrsc.world-feed`), each after its length as a varint: the format of rsc-map-renderer's `WorldWire`,
written by `FeedWire` and specified in `docs/2026-11-24-world-map.md` §6.2. A wrong or missing token is 401, a
seventeenth reader 503. The first frame is the hello (the format, the world's number, realm and name, the interval,
the game tick's ms), then one tick frame a sample: the first a full snapshot, each after it a delta of each class (players, NPCs, ground
items: rows gone, rows new, steps, rows changed; a row the reader holds named by its rank among them, a step a bit of
a bitmap and three of direction), the chat with the players each line was sent to, the teleport bubbles, the live ticks
timed and the JVM's memory read since the last sample (each tick's time on the game thread, how late it started, what
it allocated there and the players online; the heap and the collections every second or so), and the scenery. A
player's key is its server index, an NPC's its index, a ground item's a number the feed gives it; `z` is the tile's y,
its floor `z / 944`. A reader more than 256 frames behind loses them and is sent a full snapshot instead. A sample is
encoded only in the encodings its readers read.

**Scenery:** after each frame's memory, a section each of the `objects` and `walls` classes, the same as the bot
runner's and the session proxy's maps carry (live-map's `WorldPool`): a row a place whose object differs from the boot,
keyed by its tile and direction (`BotLiveEncoder.objectKey`), its id the object there now (a nullable varint) and with
id -1 the booted object gone; a place back as it booted is a row gone. A row's flags carry the wilderness (1), which the
public map leaves out as it does an NPC's.

**One format, one build:** the feed writes one format, 8, and the map service and the pages read that one alone. A map
service of another build refuses a feed of another format at its hello (it logs `the feed's frames are of format N;
this map service reads format 8 only ...`, shows the world empty and asks again every 30 s), and a map page loaded
before the service's upgrade meets the new service's hello, says the map has been updated, and asks for a reload. So
deploy the map service and the worlds of one build together; while they differ, the map shows the worlds empty, and
nothing else breaks.

`GET /v1/feed?format=ndjson` serves the same frames as newline-delimited JSON, for reading by hand, each
`{"e": event, "d": data}` (live-map's `Frame`):

```sh
curl -sN -H "Authorization: Bearer $(cat /etc/fastrsc/world-feed-token)" 'http://127.0.0.1:44001/v1/feed?format=ndjson'
```

The first is `hello`: the world's number, realm and name, the interval, `tickMs`, the columns and the flag bits. Each
`tick` carries, per class, live-map's `WorldPool` delta: `u` rows new or replacing one, `p` `[key, column, value, ...]`
patches, `r` keys gone; then `chat`, `{"k": public|private|clan|global, "f": from, "i": its index, "t": to, "m": line,
"h": [the keys of the players it was sent to]}`, `h` left out for none;
`bubbles`; `ticks`, `[tick, µs, µs late, KiB allocated or null, players]`; and `memory`, `[tick, KiB used, KiB
committed, collections, ms paused, the last pause's ms or null]`, each when there are any.
A row's columns are `WorldPool`'s in its order (key, id, x, z, name, dir, inCombat, hp, maxHp, combatLvl, appearance,
skulled, dmg, dmgTick, msg, msgTick, bubble, bubbleTick), then `flags` (1 in the wilderness, 2 opted out, 4 invisible
staff, 8 a dialogue line, 16 one naming a player, 32 a ground item every player sees), then a player's group or a ground item's amount and noted; trailing nulls are cut; `appearance` is the
renderer's token.

**Watched players' details** (`docs/2026-11-24-world-map.md` §6.12): each stream's answer names its reader in a
`Feed-Reader` header, and `PUT /v1/feed/watch` with the same token and `{"reader": "<that id>", "players": [index,
...]}` (at most 64 indexes from 0 to 2047, a body of at most 4 KiB) sets the players that reader watches: 204; 401
without the token; 404 a reader not streaming; 400 a body that does not read; 413 too many players or too large a body.
From the next sample on the stream carries, after a sample's tick frame, a frame of the inventory and bank of each
watched player whose changed (kind 4; in JSON a `details` line), every watched player's after a full snapshot, and a
record without a name for one that left. A record carries the lists its sample changed (in binary, bits after the name:
1 the inventory, 2 the bank; in JSON, `inv` and `bank`); a list left out is as that reader's last record of the player
left it, and a player just watched, and every watched player after a full snapshot, comes with both. The game thread
reads a player's inventory and bank only while some reader watches it. A map service that never sets a watch never
meets the frame.

```sh
curl -s -X PUT -H "Authorization: Bearer $(cat /etc/fastrsc/world-feed-token)" \
  -d '{"reader": "<the Feed-Reader of a stream>", "players": [0, 17]}' http://127.0.0.1:44001/v1/feed/watch
```

A player is flagged opted out while its account's `map_hidden` is set (`::mapoptout`, cleared by `::mapoptin`,
D-map-opt-out) or upstream's hide status is on; the feed sends the flag and the player, and the map service leaves
them out of its public map (The world map, below). What it costs a tick at 2,000 players is in `docs/performance.md`, The world feed.

## The website

The website (`docs/2026-11-24-world-map.md` §3.4) is one JVM beside the realms: fastrsc's `web` module, which runs the
world map (`fastrsc.web.map`, The world map, below) on rsc-map-renderer's live map and bake libraries, with the admin
module's accounts in its own process. It serves the map at `/map` (`/` redirects there, 302, keeping the query, so a link
to the map at the root still opens it), the logins to it, the Play now page, the staff pages at `/staff` and their routes
under `/api/staff` (`web/src/main/resources/fastrsc/web/staff-api.yaml`), and, when asked, the admin
API's HTTP surface on loopback (The admin API, below). Its login is the whole website's, every user's of any group
(Logins, below), called in process (`WebSessions` over `Accounts.userLogin`, `mapResolve` and the logout), so it needs
no admin API process and no shared secret; its cookie is `fastrsc_session`, and a browser logged in to the map under
`worldmap_session` stays logged in.

**Building.** The module builds on rsc-map-renderer, which Gradle includes as a build of its own, for its libraries:
the vendored `rsc-map-renderer/`, a subtree of headless-bot-java's (`clients/README.md`, `tools/clients/pull
rsc-map-renderer`). The website's pages (`/staff`, `/map`: `web/frontend`, `docs/web-frontend.md`) are built here with
its viewer and live map, with node, which Gradle downloads, and checked (lint, types, unit tests) before they go in the
jar:

```sh
JAVA_HOME=/opt/fastrsc/jdk ./gradlew :web:shadowJar
install -m 0644 web/build/libs/fastrsc-web.jar /opt/fastrsc/
```

`-Pfastrsc.mapRenderer=<dir>` builds on another rsc-map-renderer checkout instead, such as a headless-bot-java
worktree's `rsc-map-renderer`. The map's bake tool (`map-bake.jar`, Baking the map) comes from the same rsc-map-renderer
commit. The jar holds the web module with its pages, the backbone with the server, the map's libraries and every dependency, at backbone's own versions of the database drivers
(`:web:checkBackboneVersions`).

**Running.** `/etc/fastrsc/web.properties` (`deploy/web.properties`) holds both halves: the map's keys (The world map,
below), each under `map.`, and the deployment as
the operator's tools read it, as `import.properties` (the database, the realms' first worlds, the realm map, the import
policy and the `admin.*` keys of the map's sessions and imports: The admin API, below).

```sh
install -m 0640 -g fastrsc deploy/web.properties /etc/fastrsc/
install -d -o fastrsc -g fastrsc /var/lib/fastrsc/admin
install -m 0644 deploy/fastrsc-web.service /etc/systemd/system/ && systemctl daemon-reload
systemctl disable --now fastrsc-map fastrsc-admin     # when they ran before; their sessions are the database's, and stay
systemctl enable --now fastrsc-web
journalctl -u fastrsc-web    # "the website serves http://127.0.0.1:43620/map: the map of radium, kimchi"
```

With `admin.bind` set (and `admin.port`, `admin.secret_file`), the website also serves the admin API's HTTP surface
there, for scripts and `curl` on the box; it refuses an address that is not loopback (exit 2). It is off by default:
nothing on the box needs it, and `AccountsCli` is the operator's tool as before. The unit's `-Xmx768m`, the sum of
the two processes it replaces, is a start, not a measurement.

**Slow answers.** An `/api` request that takes a second or more logs a `WARN` with where its time went, and so does the
process not running for a second (`journalctl -u fastrsc-web -g 'slow request|stalled'`):

```
slow request: GET /api/worlds 200 in 5234 ms on http-nio-…-exec-7: cpu 3 ms, blocked 5100 ms (2), waited 0 ms (0), db 0 ms (0), gc 0 ms, in flight 12 then 13
website stalled: 5120 ms, gc 40 ms
```

`blocked` is the wait to enter a monitor (the feeds' worlds), `waited` a wait or a park (the database pool's among
them), `db` the time in the database's calls, `gc` the collector's time meanwhile, `in flight` the `/api` requests in
progress as it began and as it ended. A request a client found slow with no such line spent its time before the
website: in the tunnel, or waiting for one of Tomcat's threads.

A request that waits 2 s for one of the pool's connections (`database.pool`), every one in use, answers 503
`database_unavailable` alone, and the requests after it run as usual; it logs at most a line a second, with the oldest
call in progress:

```
database pool busy: 8 of 8 in use, 3 waiting; GET /api/site gave up after 2000 ms; longest call 8412 ms, GET /api/hiscores/{realm} on http-nio-…-exec-3
```

The database out of reach, by contrast, fails every call at once for 5 s after the first that found it so (below).

**The database away.** The map needs no database, so the website serves it through an outage of Postgres, and starts
without it, opening the deployment once Postgres answers (asked again every 5 s; `the database answers: accounts and
logins are served` in the journal). A session revoked is a write to the database (a ban, a password change, a change
of group, a logout), so none can be revoked meanwhile: a session the website answered for just before (an open map's,
asked about every 15 s, or one used in the 30 s before the first failure) stays served, as staff's or its owner's,
until Postgres is back or the session's end; one answered for longer before may have been revoked since, and is
treated as a cookie never seen. A cookie it never answered for (the website
restarted during the outage) is shown the public map with `Can't check your login right now. Showing the public map.`,
its cookie kept, and its page turns to the session's own view about 15 s after Postgres answers. A login is refused 503,
and every staff route answers 503 `{"error": "database_unavailable", "message": "database unavailable"}`. Once a call
finds the database out of reach, calls fail at once for 5 s and are then tried one at a time, so a viewer waits on the
pool's 2 s timeout only once an outage.

## The world map

The map service (`docs/2026-11-24-world-map.md` §3.2, `web/src/main/java/fastrsc/web/map`) runs in the website (above),
one for every realm. It reads every world feed of each realm (above), keeps each world as its frames leave it, and serves each
realm's 2D and 3D map from the realm's bake, made ahead of time by rsc-map-renderer's bake tool, `map-bake`
(`:map-bake:shadowJar`, `rsc-map-renderer/map-bake/target/map-bake.jar`), from that realm's data root, conf and
landscape (Coleslaw's `Custom_Landscape.orsc`) and the client's cache. The service bakes nothing and reads none of the
realm's data: a realm whose bake is missing, of another format or changed since it was baked stops it at its start (exit
2), naming the command that bakes it (Baking the map, below). The world
picker lists every realm's worlds under the realm's name; a world of another realm opens that realm's map with the camera
where it was. Each realm's assets are served under `/c/<key>/<bake>/` (Caching, below; `/api/realms` lists
them); the page is the website's at `/map`, and the logins and the stream are under `/api`. Staff logged in see the admin mode: every player, NPC and ground item on every floor, and all chat. Anyone else
sees the public map, with no login: each world's name and its `::online` count (players of the default group), and of
the world watched, every player by position, floor, facing, look, combat state, hits and HP only (no name or combat
level), under public ids shared by every public viewer, one per login, kept through every stretch out of sight and a
restart of the map (`public_ids_file`; `docs/2026-11-24-world-map.md` §4.1); NPCs, with their hits but without what they say, ground items, and the scenery and doors that differ from the bake (a fire, a stump, a door opened);
nothing in the wilderness on any floor, no opted-out player, no invisible staff and no chat. The wilderness is drawn
blanked under a label: the public's 2D floors are a set of their own in the bake, the blank drawn into them and the
wilderness's walls, doors and spawns left out, and the staff's set is sent to a staff session alone. The service filters before it sends, so none of that reaches a browser. Each world's frame is
encoded once per audience, with the chat its audience hears, and sent to every viewer of it as one binary WebSocket
message; a viewer's seed goes deflated, a tick's frame raw. The socket takes up no extension (permessage-deflate would
deflate each viewer's copy again). It reads nothing else of fastrsc's, and
the feed's wire format is all that ties the two.

**Logins** are the website's, a provider's sign-in (Users and Discord, below): every user, of any group, a banned one too (with the operator's switch
`admin.map_player_logins = false`, staff alone: the admin API, below). What a session sees is its group's staff
capabilities (`StaffRules`): with `worlds`, the staff's view of every world (`StaffScope`), of which others' private
lines need `see_private`, the public, global and clan lines `logs_chat`, and a player's inventory and bank `character`,
and in which invisible staff of a senior group are hidden, as the game hides them (Player.java:3683-3685); otherwise its
own characters. A change of group or of the rules sends its open maps the new view within 15 s. None of it decides
whether it may log in. A sign-in's session is started by the admin module in the website's process (`Accounts.userLogin`, once the
provider has proved the login). A session is a `website_sessions` row (`V2__map_sessions`,
renamed by `V9__website_sessions` with every row kept), which the admin module keeps and the map only asks about, so a
login outlives a restart of the website, the admin API and the realms. The login hands out a random token (256 bits),
which the browser holds in a cookie, `session_cookie` (`worldmap_session` unless set; the website's is
`fastrsc_session`, with `session_cookie_former = worldmap_session` so a browser logged in to the map stays logged in,
its cookie moved to the new name at its next answer: `HttpOnly`, `SameSite=Lax`, `Path=/`, `Max-Age` until the
session's end, `Secure` over https: `cookie_secure`); the row keeps only its SHA-256. A session ends `admin.map_session_days` (30) after its last
use, each use renewing it (the map asks `Accounts.mapResolve` at each page load and socket, and every 15 s while a map
is open), and `admin.map_session_max_days` (90) after its login at most; at its logout, which deletes the
row; and at once when its account's password changes, or its group becomes staff or stops being staff: the next
resolve ends it and the map closes its sockets, so a demoted moderator's map turns public within 15 s and the next
login is a player's. A ban refuses the game's login, never the website's: a banned account logs in, and its session
stays, as its own account's with no staff capability whatever its group (a banned moderator's map turns to its own
characters at the next resolve), so it can see why it is banned; a lifted ban gives the staff view back. Each start and end is a `staff_actions` row (`action = 'map_session'`, `detail` `{"event":
"login"|"end", "session", "peer"|"reason"}`). Ten wrong logins from an address in five minutes are refused for the rest
of them, as a game login's are; an address none of whose wrong logins is that recent is forgotten, and at most 65,536
are counted at once. The map's sockets are capped: 8 anonymous ones an address, 16 an account over all its sessions.

```sh
head -c 48 /dev/urandom | base64 > /etc/fastrsc/world-feed-token     # once, for every world (The world feed)
chown root:fastrsc /etc/fastrsc/world-feed-token && chmod 0640 /etc/fastrsc/world-feed-token
# each world's overrides gain world_feed=4400<n> (radium.properties) or world_feed=4401<n> (kimchi.properties, world
# 100<n>), and world_feed_token_file=/etc/fastrsc/world-feed-token
install -d -o fastrsc -g fastrsc /var/lib/fastrsc-map
# each realm's bake, made where the jars are built (Baking the map) and copied in: a folder per bake, then bake.json
rsync -a bake-radium/ bake-kimchi/ … /var/lib/fastrsc-map/{radium,kimchi}/
systemctl restart fastrsc-web
```

| Key (`web.properties`, each under `map.`) | Default | Notes |
|---|---|---|
| `listen` | 127.0.0.1:43620 | keep it on the loopback address behind a TLS reverse proxy |
| `realms` | none | `<key>, …`: the realms, in the world picker's order, each set by the `realm.<key>.` keys below; a key is lowercase letters, digits and `-`, and names the realm in the map's URLs |
| `realm.<key>.name` | the key | what the world picker heads the realm's worlds with |
| `realm.<key>.conf` | none | the realm's conf, relative to its data root or absolute: what its bake is made from, read by the bake tool alone and named in the service's command for a missing bake |
| `realm.<key>.bake_dir` | required | the realm's bake (Baking the map), which the service serves and never writes; one per realm |
| `realm.<key>.worlds` | required | `<world>=<host>:<port>, …`: each world's `world_feed`, in the world picker's order; a world is one realm's |
| `data_root`, `realm.<key>.data_root` | none | the realm's data root, the realm's own, else the shared one: as `conf`, the bake's, named in the command for a missing bake |
| `client_cache`, `realm.<key>.client_cache` | none | the client's `Cache` folder: as `conf`, the bake's |
| `feed_token_file`, `realm.<key>.feed_token_file` | required | the worlds' `world_feed_token_file` |
| `cookie_secure` | auto | `auto`: the cookie is `Secure` for a request that came over https, the connection's own or a `trusted_proxies` address's `X-Forwarded-Proto: https`, so the map logs in over https and over plain http on a LAN; `true` always, `false` never. How long a session lasts is the admin module's (`admin.map_session_days`) |
| `client_address_header` | none | the headers naming the viewer's address, tried in order, each read from its right past the trusted hops: `X-Forwarded-For` behind the reverse proxy below, `CF-Connecting-IP` behind Cloudflare's tunnel; without one every viewer counts as the proxy's address. The worlds' own rules (`trusted_proxies` and `client_address_headers` in a world's conf, Trusted proxies, above) |
| `trusted_proxies` | 127.0.0.1, ::1 | the only addresses and CIDR blocks whose `client_address_header` is believed: a header from anyone else is ignored |
| `session_cookie`, `session_cookie_former` | `worldmap_session`, none | the session cookie's name, and the names it had before (comma-separated), still read and dropped at the next answer that sets the cookie: the website's are `fastrsc_session` and `worldmap_session` |
| `play_client` | none | the browser game client's built folder (`deploy/build-web-client.sh`'s output from `clients/java/browser`, holding `teavm/classes.js`), served with the Play now page at `/play/`; without it there is no such page |
| `play_addresses` | none, required with `play_client` | `ClientPointerTool`'s `web.txt` (Pointing the clients): each world's `wss://` address; the realms' worlds it lists are the ones the page offers |

Without `realms` the map shows one realm, from `bake_dir`, `worlds` and `name` without the `realm.<key>.` prefix, keyed
by `realm_conf`'s file name, else by the bake's key.

**Play now** (`/play/web`; `/play` redirects there) is a route of the website's home page, with no map: the site's top
bar as the map's, its world button listing the realms' worlds that `play_addresses` gives an address (a world at its
realm conf's `max_players`, at most 2,000, says "Full"), and the browser game client running against the one picked in a
frame filling the rest (`/play/web/frame?world=<n>`), with a fullscreen switch; nothing of the login passes through the
map service, and `?world=<n>` opens a world at once. It needs the website's sign-in: signed out, the page and the frame
are a 302 to `/login?return=<the page>`, which comes back after. The frame asks the website for a login token for the
user's character, `&character=<id>` (the home page's Play links carry it) or else the one seen last in the world's
realm, and the client logs in as it at once over the world's bot link, the token sent once, in the link's HELLO
(`docs/2026-11-27-users-and-accounts.md`, Login tokens; `D-browser-link`): the world needs `fastrsc_websocket: true`.
With no character of the user's there, the client's own login screen, on a plain game WebSocket, which a world with
`upstream_websocket: false` refuses. After a logout the client can ask the frame for a new token, and the
sign-in once the website's session is gone. The client's folder goes beside the cache,
`install -d /opt/fastrsc-map/client` and its files copied in (`teavm/classes.js`, `cache/`, `pack/`:
`deploy/build-web-client.sh <cache> <dir>`, the `clients/java/browser` build baked from the client cache the map bakes
from); it is served at `/play/web/client/`. Rerun
`ClientPointerTool` into a fresh directory after a change of host, ports or paths, then point `play_addresses` at its
`web.txt` and restart the website. A world's address is either its own `wss://` port, whose certificate must then be
one browsers trust (TLS for `wss://`, above), or, for a world with a `ws_server_path`, that path on the website's own
origin, which the proxy in front of the website routes to the world's WebSocket port (Trusted proxies, above).
Behind Cloudflare's tunnel, an ingress rule a world on the website's hostname, ahead of the website's own:

```yaml
ingress:
  - hostname: fastrsc.example.org
    path: ^/ws/1$
    service: https://127.0.0.1:43491
    originRequest:
      originServerName: localhost
      caPool: /etc/fastrsc/tls/ws-origin.pem
  # … one a world …
  - hostname: fastrsc.example.org
    service: http://127.0.0.1:43620
  - service: http_status:404
```

with each world's overrides `ws_server_path=/ws/<n>` and the realm's (`realm.R.overrides`, not its conf, for `::1`)
`trusted_proxies=127.0.0.1 ::1, client_address_headers=CF-Connecting-IP, ws_origins=https://fastrsc.example.org`,
and the worlds' `ssl_server_cert_path` and `ssl_server_key_path` a
certificate for `localhost` that `caPool` names (`openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes
-days 3650 -subj /CN=localhost -addext subjectAltName=DNS:localhost,IP:127.0.0.1 -keyout key.pem -out cert.pem`, the
key then made PKCS#8). cloudflared forwards the path unchanged and cannot rewrite it, hence `ws_server_path`.

A feed that is down, refuses the token or goes quiet for 20 s is asked again, from a second's wait doubling to 30 s;
its world shows empty meanwhile, and the journal says why (`world 3 feed at …: the feed refused the token (401)`). Each
login, refusal and session end is a line too, without the password. The page and its stream are on the same origin:
the reverse proxy passes `/api/ws` as a WebSocket and keeps the `Host` header, since a login or a stream whose
`Origin` is not the `Host` it was sent to is refused. It sets the viewer's address itself, replacing any the viewer
sent, as the wrong logins are counted by it (nginx: `proxy_set_header Host $host; proxy_set_header X-Forwarded-For
$remote_addr;` with `client_address_header = X-Forwarded-For`), and says whether it was reached over https (nginx:
`proxy_set_header X-Forwarded-Proto $scheme;`; Cloudflare's tunnel sets it). A logout the database could not take
while it was away is recorded once it is back; while it is away an open map keeps its session to its end, and a page
whose session is not held meanwhile shows the public map with `Can't check your login right now. Showing the public
map.` until it is back, its cookie kept (The website, above).

**Caching.** Every answer says how long it may be kept, so a cache in front of the service (a CDN) can keep the map's
assets, and for a few seconds the public answers that are the same for every caller, and nothing else. A realm's assets are under a root named by their content, `/c/<realm>/<bake>/`: `bake` the hash
of every file of the realm's bake, which the bake's folder is named by. A new bake is a new root, which the service
takes up at its next start, so what a root serves never changes; `/api/realms` names each realm's root.

| Path | `Cache-Control` | What |
|---|---|---|
| `/c/<realm>/<bake>/…` | `public, max-age=31536000, immutable`, `ETag` the bake | the realm's 3D world (below), the public's 2D floors, scenery, NPC spawns, items |
| `/c/<realm>/<bake>/api/map/floor/<n>.png`, `.walls-fill.png`, `.walls-lines.png`, `.geojson` | `private, no-cache`, revalidated by the `ETag` each time; to anyone but a staff session `no-store`, 403 | the staff's 2D floors, the wilderness in them: a browser whose session ended is refused them too |
| `/c/…` of a root not served, or not found | `no-store`, 404 | |
| `/map/assets/…`, `/staff/assets/…` | `public, max-age=31536000, immutable` | the pages' bundles, named by their content |
| `/map`, `/staff` and every route below them, `/` | `no-store` | the pages, which name their bundles; the root's redirect to `/map` |
| `/play/web` | `no-store` | the Play now page, the home page's |
| `/play/web/frame`, `/play/web/client/…`, anything else | `no-cache` | the Play now page's frame and the client, revalidated each time |
| `/api/realms`, `/api/play` | `no-cache` | the roots; the Play now page's worlds |
| `/api/ws`, `/api/auth/…`, every other `/api/…` | `no-store` | the stream (world lists and counts, every frame), logins, anything per viewer |

A public answer the same for every caller also says how long a shared cache, and no browser, may keep it, in
`CDN-Cache-Control` (RFC 9213), which a browser ignores; its `Cache-Control` is the one above. None of them reads the
request's cookies or sets one, and an error never carries it.

| Path | `CDN-Cache-Control` |
|---|---|
| `/api/realms/players`, `/api/worlds`, `/api/realms` | `public, max-age=1` |
| `/api/hiscores/<realm>` | `public, max-age=30` |
| `/api/site`, `/api/activity` | `public, max-age=60` |

The public's 2D floors are `api/map/floor/<n>.public.png`, `<n>.walls-fill.public.png`, `<n>.walls-lines.public.png`
and `<n>.public.geojson`, which `api/map/floors` lists as the `public` image set. A JSON file of a kilobyte or more is
sent gzipped (`Content-Encoding: gzip`, `Vary: Accept-Encoding`, its `ETag` the bake's and `-gz`) to a browser that
takes it, from a gzipped copy the bake made.

The 3D world's files under a root's `api/world3d/` are the bake's: `manifest.json` (the format, 26, and the bundles),
`bundle/f<floor>_<part>.bin` (a floor's cells, gzipped: sent as they are, with no `Content-Encoding`, and unpacked by
the page), `objlib.json` and `objlib.bin`, `doorlib.json`, `npc-atlas.json`, `npc-atlas.png` and its quarter-size
`npc-atlas-low.png`, `item-atlas.*`, `font-h12b.*`, `player-layers/*`, `tex/<n>.png`, `projectile/<n>.png` and the
splats. The bake hash covers every file of the bake, so a warm load asks for nothing under `/c/`: only the page (revalidated), `/api/realms`, `/api/auth/status` and the socket.

An error is never kept, whatever its path. With Cloudflare in front, three Cache Rules on the website's hostname:

- the URI path starting with `/c/` or `/assets/`: "eligible for cache", edge and browser TTL "respect origin"; the
  staff's floors, `private`, stay out of it;
- the URI path one of the public answers' above: "eligible for cache", edge and browser TTL "respect origin", the edge's
  read from their `CDN-Cache-Control`;
- every path: browser TTL "respect origin", or the zone's Browser Cache TTL raises a shorter one, `no-cache` among them
  (the client's files, a realm's card), to its own.

**Baking the map.** Each realm's bake is made where the jars are built, with the `map-bake.jar` of the rsc-map-renderer
commit `fastrsc-web.jar` was built with, from the data root and conf the realm runs on and the client's cache, and copied to the box before
the service starts on it:

```sh
java -Xmx1g -jar map-bake.jar --out bake-radium --data-root /srv/fastrsc/server --conf /etc/fastrsc/radium.conf \
    --client-cache /opt/fastrsc-map/cache --key radium           # a few minutes; nothing when the inputs are unchanged
java -Xmx1g -jar map-bake.jar --out bake-kimchi --data-root /srv/fastrsc/server --conf /etc/fastrsc/kimchi.conf \
    --client-cache /opt/fastrsc-map/cache --key kimchi
h=$(jq -r .hash bake-radium/bake.json)
rsync -a bake-radium/$h /var/lib/fastrsc-map/radium/ && rsync bake-radium/bake.json /var/lib/fastrsc-map/radium/
systemctl restart fastrsc-web
```

A bake folder holds `bake.json`, naming the current bake, and a folder per bake named by its hash: the bake's files,
under the paths the pages ask for them by. A new bake is a new folder beside the old one, and `bake.json` moves to it
last (rsync renames it into place), so a service still running on the old bake keeps serving it until it restarts. The
bake tool keeps the bake it replaced and deletes older ones; on the box, delete a folder no `bake.json` names once the
service restarted off it. A bake of the same inputs (the conf, the `conf/server` tree, the landscape, the client cache
and the bake's format) is skipped, so a deploy can run it every time; it bakes again when one of them or the format
changes (the format moves with what the bake writes: the 3D world's, 26, and the 2D floors' and data's). A bake peaks
at 1.5 GB RSS with `-Xmx1g` and takes four to five minutes a realm.

**Sizing.** The service holds only the feeds' worlds, its viewers and its own code, none of the realms' data: with
both realms of three worlds each, replaying 2,000 players a world to two viewers, about 55 MB live after a full
collection (it held 172 MB when it loaded the realms' data and kept the 2D floors' renders), allocating about 17 MB/s
(the feeds' rows), and about 5 ms of CPU a world's tick. `-Xmx256m` with the serial collector holds that with room for
many viewers at a resident size near 460 MB (880 MB at `-Xmx1g` before; 1.4 GB after a bake in the service); G1 at the
same heap kept the process 30 MB smaller but spent nearly twice the CPU collecting. `MALLOC_ARENA_MAX=2` keeps glibc
from growing an arena per thread.

## Event sinks and Discord

A world hands what upstream sends its Discord service (staff commands and what they did, filtered chat and alert words,
filter list changes, late ticks, errors staff report, the bot's chat channel) to its event sink as data (`OpsEvent`), on
the game thread and without waiting. The only sink is Discord's webhooks (`DiscordWebhooks`), upstream's lines and
embeds posted from a thread of its own every 50 ms (DiscordService.java:604-748), and a world has it only when its conf
wants a Discord webhook or the bot, as upstream makes its service (Server.java:276-285). Both realm confs want none: no
log line goes to Discord. To turn one on, set its `want_discord_*` and its `discord_*_webhook_url` in the realm's conf
(a want without its URL is off, as upstream's); the webhook's URL is a secret, so keep the conf unreadable to others.
Built: staff commands and actions, naughty and alert words, baby mode, filter list changes, monitoring (without the
event handler's profile upstream adds to a late tick's line), the general log's errors. Unsupported: the bot
(`want_discord_bot` with a `<server name>.tok` in the data root is refused at boot), and the auction, abuse report and
downtime webhooks, each named in a boot line by a world whose conf wants it (next section).

## Unsupported settings and commands

Some of upstream's settings and staff commands are not part of this server. None is a gap a player can fall into: a
setting is refused by name before any world boots, a command answers one line.

**Settings a live boot refuses.** Both mains check every world's conf before booting any (`LiveCheck`,
`UnsupportedSettings`) and exit 2 with `<world>: <key> … is unsupported: <why>`, every such key of the conf in one line:

| Setting | Refused when | Upstream's feature |
|---|---|---|
| `want_reset_event` | true | the hourly scenery reset |
| `want_experience_elixirs` | true | experience elixirs and their timer |
| `want_improved_pathfinding` | true | the A* chase of aggressive NPCs |
| `skip_tutorial_gives_items` | true | the tutorial's items given on a skip |
| `form_fitting_chainmail` | true with `custom_sprites` and without `want_equipment_tab` | chainmail fitted to the wearer in the inventory; with the equipment tab, as Coleslaw has it, it is supported |
| `custom_sprites` | true without `want_custom_quests` and without `want_openpk_points` | the King Black Dragon's custom rare table, which only custom quests fill: upstream's kill throws there. Cabbage and Coleslaw set both |
| `max_walking_speed` | above 1 | more than one tile a tick |
| `want_discord_bot` | true with a `cross_chat_channel` and a `<server name>.tok` in the data root | the Discord bot; without the token file the world logs upstream's "not found. Cannot start bot." and boots |

Neither realm's conf sets any of them. A world booted by a test or a replay is refused only the last two, as it is made.

**Settings that boot and do nothing, said in the world's log at boot:**

| Setting | Boot line |
|---|---|
| `monitor_ip` other than `localhost` | `monitor_ip is unsupported: this server has no offline monitor … and never probes <address>`. `monitor_online`, `monitor_ip_timeout` and `monitor_automatic_shutdown` are read and unused, and the admin commands `::mip`, `::smtm`, `::mas` and `::sddrmdbr` answer as upstream's and change nothing. systemd's restarts, the metrics endpoint and the outage handling (Outages, below) stand in for it |
| `want_discord_auction_updates` | `want_discord_auction_updates is unsupported: auction sales and cancellations are not posted to Discord` |
| `want_discord_report_abuse_updates` | `want_discord_report_abuse_updates is unsupported: abuse reports are not posted to Discord; they are kept in game_reports` |
| `want_discord_downtime_reports` | `want_discord_downtime_reports is unsupported: this server has no offline monitor to report a downtime` |

Each Discord want counts only with its webhook URL set, as upstream's. Upstream's own confs have the abuse report and
downtime ones on, so a conf copied from upstream logs those two lines.

**Settings read and ignored, with no line:** `avatar_generator` (avatar pictures for a website, which the website makes)
and `want_threading__break_pid_priority` (events on several threads, which would break the order every tick keeps).
The 2001scape settings (`short_max_stacks`, `no_confirm_trades`, `uses_pk_mode`, `uses_classes`,
`divided_good_evil`, `influence_instead_qp`, `wants_kill_stealing`) are not supported either: the first two refuse the
boot, the rest are logged `NOT BUILT, contained` at the first player to reach them.

**Staff commands that answer "That command is not supported on this server."** The player must hold the command's rank;
below it the command does what upstream's does for them, nothing. The world logs
`unsupported command ::<command> of player <name>: refused`.

| Command | Rank | Upstream's feature |
|---|---|---|
| `::droptest` | developer | simulates an NPC's drop table |
| `::simlogin`, `::simregister` | super moderator | run upstream's login and registration checks for a name and address; accounts are made by the website, the admin API and `AccountsCli` |
| `::resetevent` | admin | starts the hourly scenery reset. `::stopresetevent` finds none to stop and says nothing |

## Session recording

`want_pcap_logging` (upstream's key, off in both realm confs, as in Uranium's and Coleslaw's) records each player's
session from its login to its logout as upstream's `PcapLogger` does (PcapLogger.java): one gzipped pcap a session,
`/var/log/fastrsc/pcaps/<server name>/<player>/<yyyy-MM>/<yyyy-MM-dd_HH.mm.ss player>.pcap.gz`, its first record the
session's metadata, then every frame sent and packet received in rscminus's framing, which rscminus reads. Upstream
holds a session in memory until the logout; here it is written in 64 KB chunks as it grows, under a `.part` name until
the logout closes it, so a crash leaves the session up to its last chunk. A world's stop closes every recording. Nothing
removes old recordings: prune them, for example `find /var/log/fastrsc/pcaps -name '*.pcap.gz' -mtime +30 -delete` from
a timer. They hold every player's chat and private messages: keep them as private as the database.

## Backups

`fastrsc-backup` dumps the database (`pg_dump --format=custom`, one snapshot, consistent while the worlds run), reads the
dump's table of contents back before giving it its name, writes its sha256 beside it, and deletes dumps older than
`FASTRSC_BACKUP_KEEP_DAYS` (14). The timer runs it daily at 04:30. `/etc/fastrsc/backup.env`:

```sh
PGHOST=localhost
PGUSER=fastrsc
PGPASSFILE=/etc/fastrsc/pgpass        # localhost:5432:fastrsc:fastrsc:<the password>, mode 0600, owned by fastrsc
FASTRSC_BACKUP_DIR=/var/backups/fastrsc
FASTRSC_BACKUP_KEEP_DAYS=14
```

A dump on the same disk as the database is not a backup: copy `/var/backups/fastrsc` off the box (Q13). Roles are not in
the dump; the setup above makes them again. A daily dump loses up to a day; a replica (below) loses seconds.

### A replica

A streaming replica on a second machine follows the game box's Postgres seconds behind, archives every WAL segment it
receives, and keeps its own base backups, so it is both the standby to promote if the game box's disk dies and where a
point-in-time recovery is made. The game box does no archiving and never waits for the replica (replication is
asynchronous): a replica that is slow or away holds no save back. `deploy/postgresql.conf` already has the primary's
settings (`wal_level = replica`, the senders and slots, `max_slot_wal_keep_size = 20GB` so a replica away for long costs
its slot, not the game box's disk); `deploy/postgresql-replica.conf` is the replica's.

On the game box:

```sh
sudo -u postgres psql -c "CREATE ROLE fastrsc_replicator WITH REPLICATION LOGIN"
sudo -u postgres psql -c "\password fastrsc_replicator"
sudo -u postgres psql -c "SELECT pg_create_physical_replication_slot('fastrsc_replica', true)"
```

- `pg_hba.conf`: `host replication fastrsc_replicator <replica's address>/32 scram-sha-256`;
- `listen_addresses = 'localhost, <the game box's address the replica reaches>'` in `deploy/postgresql.conf`, and 5432
  open to the replica alone;
- restart Postgres for `wal_level` and `listen_addresses` (`systemctl restart postgresql`): the worlds wait it out
  (Outages, below).

On the replica, Postgres 19 as on the game box, its cluster stopped and its data directory empty:

```sh
# ~postgres/.pgpass, 0600: game-box:5432:replication:fastrsc_replicator:<password>
sudo -u postgres pg_basebackup -h game-box -U fastrsc_replicator -D /var/lib/postgresql/19/main \
    -S fastrsc_replica -X stream -R -P
install -d -o postgres -g postgres -m 0700 /var/lib/postgresql/19/wal-archive
install -m 0644 deploy/postgresql-replica.conf /etc/postgresql/19/main/conf.d/   # primary_conninfo's host set
systemctl start postgresql
```

`-R` writes `standby.signal` and the connection; the conf names the slot and turns on the archive. Check it on the game
box with `SELECT application_name, state, replay_lag FROM pg_stat_replication`, and on the replica with
`SELECT pg_is_in_recovery(), now() - pg_last_xact_replay_timestamp()` and `SELECT * FROM pg_stat_archiver`. If the slot
was dropped (the replica away past 20 GB of WAL), make the slot again and the replica from a new base backup.

**Base backups and the archive.** A weekly base backup taken on the replica, beside the archive, both on a disk other
than its data directory:

```sh
sudo -u postgres pg_basebackup -D /var/backups/pg/base-$(date +%F) -Ft -z -X stream -c fast
find /var/lib/postgresql/19/wal-archive -type f -mtime +15 -delete   # keeping two weeks of base backups
```

A segment is archived once full (16 MB); the one being written is in the replica's `pg_wal` until then.

**Recovery to a moment** (a bad import, a staff mistake), on a spare cluster, never the replica itself:

1. Unpack the last base backup before the moment into an empty data directory (`base.tar.gz`, and `pg_wal.tar.gz` into
   its `pg_wal`).
2. Set `restore_command = 'cp /var/lib/postgresql/19/wal-archive/%f %p'`, `recovery_target_time = '<the moment, with its
   zone>'`, `recovery_target_action = 'promote'` and `archive_mode = off`, drop `primary_conninfo` and
   `primary_slot_name`, and `touch recovery.signal`.
3. Start it: it replays the archive to the moment and opens. `pg_dump --format=custom fastrsc` from it, then restore
   that dump on the game box as above (`fastrsc-restore … --replace`, the realms stopped).

**If the game box's database is lost**, promote the replica (`SELECT pg_promote()`), point both realms'
`database.url` at it (`listen_addresses` and `pg_hba.conf` on it for the game box's address), and start them; make a new
replica from it later.

The primary and replica settings were run together on Postgres 18.6 (a base backup, streaming through the slot,
replay, the standby archiving each segment it received); the base backup, recovery and promotion steps are Postgres's
own and were not rehearsed here.

## Outages

Postgres going away under running worlds (a restart, a crash, a stall) is waited out (`docs/backbone.md`, Outages): the
worlds tick and their players play; a login is refused (the store failing, as any store failure is answered); saves wait
and are written once Postgres answers; the bus and clans resume from where they were; no world is reaped or fenced for
the outage itself, and the sessions stay as they were. The journal shows `the database is out of reach` as it starts, a
line a minute, and `the database answers again` and `the database is reached again` after; `fastrsc_database_up` and
`fastrsc_saves_waiting` show it in the metrics. What it still costs: a realm stopped during an outage loses the saves
still waiting, and a JVM that dies during one loses what its players did since their last save, as any crash does.

## Restoring

```sh
fastrsc-restore /var/backups/fastrsc/fastrsc-<stamp>.dump              # into fastrsc_restored_<stamp>, then a report
systemctl stop 'fastrsc@*'
fastrsc-restore /var/backups/fastrsc/fastrsc-<stamp>.dump --replace    # and put it in place of fastrsc
systemctl start fastrsc@radium fastrsc@kimchi
```

The restore never writes the deployment's database: it checks the dump's sha256, restores it in one transaction into a
new database, and prints its migrations, accounts, characters and held sessions. `--replace` refuses while any world is
up with a fresh heartbeat or anything is connected, then renames `fastrsc` to `fastrsc_before_<stamp>` and the restored
one to `fastrsc`; drop the old one once checked. `PGUSER` needs `CREATEDB` and membership in the owner role
(`FASTRSC_DB_OWNER`, `fastrsc`): the restored tables are made as that role.

After a restore every character is as it was at the dump, sessions included; the worlds' next boot reaps the instances the
dump still had up (their heartbeats are long stale), which frees every session. An import made after the dump is gone
with its provenance row, so that source character can be imported again.

## Upgrades

1. `fastrsc-backup`.
2. `systemctl stop fastrsc@radium fastrsc@kimchi`: both realms, since they share the schema.
3. Install the new jar.
4. Start them. The first JVM up runs the new migrations.

Never run two versions of the jar on one database. An older jar refuses to boot on a schema a newer one migrated, and
any jar refuses a schema whose applied migration has another text than its own (`Database.SchemaMismatch`); nothing
refuses a newer jar migrating beside an older one still running. To go back, restore the dump taken in step 1.

## Staff

The ported staff commands run with upstream's group gates (Group.java: 0 owner, 1 admin, 2 super moderator, 3 moderator,
5 developer, 7 event, 8 player moderator, 9 tester, 10 player). A group is the account's, in every realm, and the
account is made with its character in every realm. The first staff are made with the account tools (Accounts,
below), after the first boot: a group change writes a `staff_actions` row, and one written before any world has made
the month's partition stays in `staff_actions_default`, which logs `ALERT partitions: … not made` at every pass that
month:

```sh
J=/opt/fastrsc/jdk/bin/java; CP=/opt/fastrsc/fastrsc-deployment.jar; TOOLS=fastrsc.backbone.admin.AccountsCli
$J -cp $CP $TOOLS /etc/fastrsc/import.properties group <name> admin
$J -cp $CP $TOOLS /etc/fastrsc/import.properties group <name> owner --owner
```

Which staff commands work, and which fail contained, is in `docs/live-readiness.md` (Accounts, A8).

**What each group may see** outside the game's own gates is `fastrsc.server.staff.StaffRules`: a capability's least group
along upstream's staff chain (Owner, Admin, Super Moderator, Moderator, Player Moderator; Developer, Event, Tester and
players hold none). The defaults are upstream's split: addresses and private messages, one threshold for both in the
game and on the website (`see_private`), every staff member's audit rows (`audit_all`) and a user's rank on the website
(`manage_ranks`) for Admins; the users related to one by address banned on the website (`ban_related`) and the IP bans and mutes
(`ip_sanctions`) for Super Moderators; stored characters, trades, generic lines and drops, login history, and a ban and a kick on the website
(`ban`, `kick`) for Moderators; the rest of the staff pages and a mute on the website (`mute`) for Player Moderators. A `staff_rules` row moves one capability for
the whole deployment; the staff reads read it at every call and each world at its boot, so restart the worlds after a
change:

```sql
-- Super Moderators see addresses and private messages too
INSERT INTO staff_rules VALUES ('see_private', 2) ON CONFLICT (capability) DO UPDATE SET min_group = excluded.min_group;
-- back to the default
DELETE FROM staff_rules WHERE capability = 'see_private';
```

**`staff_rules` is who may act, in the game too** (`D-staff-rules-in-game`): the game's sanction commands ask the same
capability as the website's button for the same action, in place of their plugin's rank: `::ban` and `::unban` `ban`;
`::mute`, `::unmute`, `::gmute`, `::ungmute`, `::muteall` and `::unmuteall` `mute`; `::kick` `kick`; `::banall` and
`::unbanall` `ban_related`; `::ipban`, `::ipmute`, `::viewipbans`, `::viewipmutes`, `::syncipbans` and `::syncipmutes`
`ip_sanctions`; `::addbadword`, `::removebadword`, `::addgoodword`, `::removegoodword`, `::addalertword` and
`::removealertword` `manage_filter`; `::setgroup`'s change of a group `manage_ranks`. With no row each runs for the groups
upstream runs it for. Every other staff command keeps its plugin's rank. A `staff_command_<name>` switch (below) only
takes a command out of the game; it never changes who may use the website's button.

Every staff read writes a `staff_actions` row (`action = 'staff_read'`): the issuer's account from their session
(`issuer_id`), the account looked at, and in `detail` the read, its arguments, its counts, the session and the address.

### Staff commands

Each of upstream's staff commands has a switch in the realm conf's fastrsc section, `staff_command_<name>: on|off`
(`D-staff-commands`). A switch removes the in-game command alone: who may act is `staff_rules` (above), and the website's
button for the same action stays. A command is on unless its key says off, so a conf without the keys runs upstream's commands. The
key names a command by its first name in the worksheet (`ban`, `teleport`, `possessnpc`), and its aliases follow it:
`staff_command_teleport: off` turns off `::tp`, `::goto` and the rest. An off command is answered as upstream answers a
command no one has, with nothing; the world logs `staff command ::<name> of <player>: off`, and each boot logs
`staff commands off: …`. The client's staff menus send the commands, so they follow them: with `setgroup` off (its
aliases `rank`, `group` and `setrank` with it), "Promote to admin" does nothing. `staff_auction_delete: on|off` is the auction house's "[Staff] Delete Item", and an admin's
cancel of another player's listing, which is a delete (`D-auction-staff-cancel`); off answers a moderator as a player, "Unable to remove auction", and logs the moderator as suspicious, as upstream logs a player who
tries it. A key that names no command, an alias (`staff_command_tp`), or a value other than on or off stops the boot
with exit 2 and names the key. Like any conf key, a world's overrides in the realm's `.properties` can set one for that
world alone. Both realms' confs list every key; the ones off are the user's choice, and `docs/deviations.tsv` lists them.

Staff items have switches of the same kind, `staff_item_<name>: on|off` (`D-staff-items`): `resetcrystal` (the reset
crystal's smiting and scenery resets, and the superchisel's ResetCrystal option), `superchisel` (the superchisel on
Reldo, and his gift of one), `fluffs` (Fluffs on a player, and its list of players), `biggum` (Biggum Flodrot's Combat
Odyssey developer options) and `partychest` (an administrator's untradable items in the party chests). Off answers the
staff member as a player is answered. Both realms' confs set each one on.

Every use of a staff command or a staff item writes a `staff_actions` row, action `staff_command` (`D-staff-audit`): who,
the command and its arguments, the character it names, where, the result and what it answered. The rows are game log rows
of the `staff` kind, so `game_logs` must keep `staff` for them. With `want_discord_staff_commands` on, every use also posts
the Discord staff line, after it has run. The website posts what staff change there (a user's rank; `docs/staff-pages.md`) to the same webhook, as
each realm's first world's conf names it, never a lookup.

A player's IP address in a staff command's answer (`::info`, `::ipcount`, `::ipban` and `::ipmute` by name,
`::viewipbans`, `::viewipmutes`, `::check`) is shown only to the staff rules' `see_private` rank, the website's threshold for addresses and private messages too, an
administrator unless a `staff_rules` row moves it (`D-staff-ips`).

## Accounts

`AccountsCli` is the operator's tool for accounts beside the website's sign-up (Users and Discord, below), on the
importer's config file, which names the database and a world of each realm (whose conf gives the name rules):

```sh
J=/opt/fastrsc/jdk/bin/java; CP=/opt/fastrsc/fastrsc-deployment.jar; TOOLS=fastrsc.backbone.admin.AccountsCli
$J -cp $CP $TOOLS /etc/fastrsc/import.properties lookup <name>
$J -cp $CP $TOOLS /etc/fastrsc/import.properties name <name>                    # can a new account take it?
$J -cp $CP $TOOLS /etc/fastrsc/import.properties create <name> [--ip <address>] [--admin-only] [--user <user>]  # the password asked twice, without --user
$J -cp $CP $TOOLS /etc/fastrsc/import.properties password <name>
$J -cp $CP $TOOLS /etc/fastrsc/import.properties group <name> <group id or name> [--owner]
$J -cp $CP $TOOLS /etc/fastrsc/import.properties ban <name> <minutes, -1 for good> [--by <who>]
$J -cp $CP $TOOLS /etc/fastrsc/import.properties unban <name>
$J -cp $CP $TOOLS /etc/fastrsc/import.properties mute <name> <minutes, -1 for good, 0 lifts> [--global-chat]
$J -cp $CP $TOOLS /etc/fastrsc/import.properties rename <name> <new name> [--inappropriate] [--reason <text>] [--by <who>] [--admin-only]
```

- **A password** is asked twice on the console without echo, or read from `--password-file`'s first line, or from
  standard input's first line; never put one on the command line. It is 4 to 20 characters, hashed as a login checks it.
- **A name** follows registration's rules in every realm, upstream's reserved names refused: "Mod Bob", "Admin",
  "Global" and the like (`name <name>` says why). A name only an Admin gives ("shar", `AdminOnlyNames`, D-admin-only-names)
  is made or given by a rename only with `--admin-only`, `"adminOnly": true` in the admin API; registration, imports and
  staff below Admin in game never give it.
- **A new account** is made with its character in every realm whose worlds have booted, as a registration there makes
  it, never logged in, so its first login opens the appearance screen; a realm's first boot makes it for every account
  made before. The running worlds learn of the account and its characters at once over Postgres's bus.
- **A group** follows `::setgroup`'s limits with the operator as the Owner: one of upstream's groups, and no one is made
  an Owner, nor an Owner's group changed, without `--owner`.
- **A group, a ban and a mute** are the whole account's, in every realm (`--realm` is a usage error); `unban` lifts the
  ban.
- **A rename** keeps the old name among the former names, and moves every friends and ignore entry of it; with
  `--inappropriate` a login by the old name leads to the account and tells the player why.
- **A player online** is changed where they play: the world holding them is told on the bus and takes a group, a ban
  or a mute into its play at its next tick, as the staff commands in game do, a ban logging them out. A password is set
  whoever is online. A rename of a player online is made at their logout by the world holding them, which tells them
  so ("Bob is online: renamed to Robert at their logout"); anyone with the name on their friends or ignore list follows
  on every world. A rename is refused only while a world that is down or whose heartbeat is stale holds the session:
  run it again once the deployment frees it. Refusals exit 1.
- **There is no password recovery** (the user's decision): recovery questions and contact details set in game are not
  kept (`D-security-details-unkept`), and every client's forgotten password and recovery attempt are answered as for an
  account without questions. A lost game password is reset with `password`.
- **Password logins** can be turned off: `password_logins: false` in a realm's conf (or a world's overrides) logs a
  character in only over a fastrsc link, by its session or browser token (`D-password-logins`). Any other password,
  the right one too, is answered as a wrong password and counted as a guess. Every client the operator runs must then
  open a link, the operator's own bots and probes among them. Unset, it is `true`, upstream's: a deployment without
  the website logs players in by their game passwords, on the game port and upstream's WebSocket. A link never takes
  a game password, whatever it is.
- **Password changes and registration in game** follow `password_changes` and upstream's `want_packet_register`, each
  true unless set; a deployment whose players log in only over fastrsc links sets both false. On a link neither is
  ever taken (`D-password-changes`).
- **The password, the group, a ban and a mute are the account's user's** (Users and Discord, below): every account the
  user owns shares them. `create <name>` alone makes the account a user of its own with the password asked, as a
  registration does; `create <name> --user <user>` gives it to a user, whose game password it takes (none asked).

## Users and Discord

A person is a **user** (`docs/2026-11-27-users-and-accounts.md`): they sign in to the website with Discord, own as many
accounts as they make, may have up to their **online limit** of characters logged in at once over every world of every
realm (100 unless set; a login past it is answered "You may only use 1 character at once."), and have one **game
password** that every account of theirs logs in to the game with, by the account's name. There is no email and no website password: a lost Discord is an admin's to mend (the
staff routes under `/api/staff/users`, or `UsersCli`), a lost game password the operator's (`AccountsCli password`).

**What the operator makes in the Discord developer portal** (<https://discord.com/developers/applications>):

1. **New Application**, named as the site (players see the name and icon on Discord's grant page).
2. **OAuth2**, **Redirects**: add exactly `<site.public_url>/api/auth/oauth/discord/callback`, for instance
   `https://fastrsc.example/api/auth/oauth/discord/callback`; Discord compares it character for character.
3. **OAuth2**: copy the **Client ID**; **Reset Secret** and copy the **Client Secret** once. Leave **Public Client** off
   (the website keeps the secret; it also sends PKCE). The website asks the `identify` scope alone (no email, no
   guilds); nothing else in the portal needs setting, no bot.

**The settings** (`/etc/fastrsc/web.properties`; `SiteSettings`):

```properties
site.public_url = https://fastrsc.example
site.oauth.providers = discord
site.oauth.discord.client_id = <the Client ID>
site.oauth.discord.client_secret_file = /etc/fastrsc/discord-client-secret
# or site.oauth.discord.client_secret_env = FASTRSC_DISCORD_SECRET, set in the unit's environment
```

```sh
install -m 0400 -o fastrsc /dev/stdin /etc/fastrsc/discord-client-secret   # paste the secret, then ^D
systemctl restart fastrsc-web
```

The secret is read at the start and never logged; a missing or empty one stops the website at its start, naming the key
(exit 2). Another OAuth 2 provider is a config entry too: its id in `site.oauth.providers` and its `authorize_url`,
`token_url`, `user_url`, `scope` and user object's `subject_field`, `username_field`, `display_field` and
`avatar_field`.

**Invite codes.** `site.invite_codes = <code>, <code>` (none unless set) closes sign-up to people without a code: a
first sign-in with Discord makes no user until the browser gives one of the codes on the sign-in page, which it asks
then; a user made before signs in as ever, and the public pages stay open to all. A code is up to 64 characters of
ASCII with no space, its case its own, and any number of people may use it. Unset or empty, sign-up is open. The codes are
read at the website's start, so a change is a restart of the website.

**The realms' labels.** `site.realm.<key>.label` (the realm's key as in `map.realms`; unset: none) is the few words the
home page's card shows beside the realm's name. The example sets `Authentic` and `Custom content` for its two realms;
a deployment's `web.properties` names its own realms', such as `site.realm.radium.label = Authentic` and
`site.realm.kimchi.label = Custom content`, read at the website's start. The card's tick and XP rate are the realm's
conf's (`game_tick`, `combat_exp_rate`, `skilling_exp_rate`), never settings of the website.

**The browser client's login tokens.** `site.play_token_unused_seconds` (120), `site.play_token_idle_seconds` (900)
and `site.play_tokens_per_minute` (10): how long a token the Play now frame is minted opens a login unused, how long
after each login it opened and its logout (the client's reconnect), and how many a user is minted a minute.

**The launcher's downloads.** The website serves no binary: the play page links each system's launcher to the latest
GitHub release, which also holds the launcher's clients, runtimes and updates (`docs/launcher.md` §6).

**The launcher's sign-in.** `site.launcher = true` (false unless set) serves the launcher's and runners' routes and the
`/link` approval page (`docs/launcher.md` §4); off, they are 404 and nothing on the site links to them.
With it, `site.launcher_addresses = <file>` names each world's address for the launcher, its JVM's bot link (the worlds of
one JVM may name one address), a line each, `<world> <address>`, `wss://<site>/ws/<world>` live (`tcp://host:port` for a test), and `site.launcher_idle_days` (90)
how long a launcher's or runner's session lasts unused; one in use never ends. `site.public_url` is the device flow's
address (`<public url>/link`).

**The bootstrap.** Each account made before users (the stress and demo bots, the operator's test accounts) is a user
of its own, labelled by the account's name, with that account's group, ban, mutes and game password: nothing changes
for them in game. Link your own Discord to the user of your own staff account, which keeps its group, and gather your
other accounts under it if you want them to share its password and group (your Discord user id: Discord's settings,
Advanced, Developer Mode on, then your profile's **Copy User ID**):

```sh
J=/opt/fastrsc/jdk/bin/java; CP=/opt/fastrsc/fastrsc-deployment.jar; U=fastrsc.backbone.admin.UsersCli
$J -cp $CP $U /etc/fastrsc/import.properties show account:<your staff account>     # its user, #<n>, and its group
$J -cp $CP $U /etc/fastrsc/import.properties link '#<n>' discord <your Discord user id>
$J -cp $CP $U /etc/fastrsc/import.properties group discord:<your Discord user id> Owner --owner   # if it is not the Owner yet
$J -cp $CP $U /etc/fastrsc/import.properties give <another account of yours> discord:<your Discord user id>   # optional
```

An account given to your user takes your user's game password and group from then on; its own user is left with no
account. Leave the bots as they are: each keeps its own password and group.

Sign in at the site with Discord once to check it. The website signs in with a provider alone: until your Discord is
linked to your user, `UsersCli` is the only way to the staff pages' powers.

**Every user tool** (a user is `#<id>`, `handle:<handle>` (the staff pages' name for them), `discord:<subject>`,
`account:<name>`, `label:<label>` only one user has, or a bare name, refused when it is one user's account and another's
label):

```sh
$J -cp $CP $U <config> show <user>
$J -cp $CP $U <config> new <label>                                  # a user with no login yet
$J -cp $CP $U <config> link <user> discord <subject> [--move]       # --move: from a user with no account, no rank
$J -cp $CP $U <config> unlink <user> discord                        # ends the sessions it started
$J -cp $CP $U <config> group <user> <group id or name> [--owner]
$J -cp $CP $U <config> online-limit <user> <characters, or default>
$J -cp $CP $U <config> give <account> <user> [--last]               # the account takes that user's password and group
$J -cp $CP $U <config> delete-user <user>                           # a user with no account who is not the last Owner
$J -cp $CP $U <config> policy [--default-online-limit <n>] [--accounts-need-login true|false] \
    [--create-burst <n>] [--create-refill-seconds <n>]
C=$($J -cp $CP $U <config> session <user> [--hours <1 to 24>] | tail -n 1)   # a website session's cookie value, for checks and bots
```

`session` prints the cookie's value once, the last line of standard output; keep it out of shell history and logs. How to turn
it into a play token or a launcher session: docs/2026-11-27-users-and-accounts.md, Operator sessions.

`give` refuses a signed-in user's last account, which they keep; `--last` gives it anyway, the account then logging in
by its new user's game password, and leaves its old user with none. `delete-user` deletes such a user: refused while
they own an account (so while a character of theirs is online) and for the last Owner. Their logins, website sessions,
session tokens and launcher approvals go with them; the staff rows naming them, their sanctions' among them, stay, the
staff pages showing them as `deleted`, and a staff row by "operator" (`user_deleted`) keeps their handle and label. To
move an account to your user and drop the user it leaves: `give <account> <you> --last`, then `delete-user <old user>`.

**The sign-up policy** (`signup_policy`, one row in the database, `UsersCli policy` to show or change it, read at each
use, no restart): `default_online_limit` (100), the characters a user without an admin's own limit may have logged in
at once, which the site's Rules and FAQ show; `accounts_need_login` (true), whether making an account on the website
needs a linked Discord; `create_burst` (100) and `create_refill_seconds` (600), the pace of making accounts on the
website: that many at once, then one more each refill (a user's bucket is kept in the database, so a restart refills
nothing). The operator's tools make accounts outside the pace, and nothing caps how many a user owns.


## The admin API

`fastrsc.backbone.admin.AdminApi` serves the same account tools, and a website export's import, as JSON over HTTP: in
the website's JVM on loopback when `web.properties` sets `admin.bind` (The website, above), or as a process of its own,
`fastrsc-admin`, for scripts on a box without the website. Its contract is
`backbone/src/main/resources/fastrsc/backbone/admin/openapi.yaml`, also served at `/openapi.yaml`. Its `admin.*` keys
below are the website's too, in `web.properties`.

```sh
head -c 48 /dev/urandom | base64 > /etc/fastrsc/admin-secret
chown root:fastrsc /etc/fastrsc/admin-secret && chmod 0640 /etc/fastrsc/admin-secret
install -d -o fastrsc -g fastrsc /var/lib/fastrsc/admin
install -m 0644 deploy/fastrsc-admin.service /etc/systemd/system/ && systemctl daemon-reload
systemctl enable --now fastrsc-admin
```

| Key (`import.properties`) | Here | Notes |
|---|---|---|
| `admin.secret_file` | `/etc/fastrsc/admin-secret` | required: its first line, 32 characters or more; without it the API exits 2 |
| `admin.bind`, `admin.port` | 127.0.0.1, 43480 | keep it on the loopback address: scripts and `curl` call it on the box |
| `admin.max_export_bytes` | 16 MiB | a larger export is answered 413 |
| `admin.scratch` | `/var/lib/fastrsc/admin` | where an export's database is written while it is read |
| `admin.map_player_logins` | `true` | every account logs in to the website, of any group, a banned one too (as a player: no staff capability while the ban holds) (`docs/2026-11-24-world-map.md` §6.13, §6.16); `false` lets staff alone (a group `StaffRules` gives any capability). A login's answer says `staff` and lists the `characters` it owns |
| `admin.map_session_days`, `admin.map_session_max_days` | `30`, `90` | a world map session's life after its last use, renewed by each use, and after its login at most (`docs/2026-11-24-world-map.md` §6.15) |

Every request carries the secret, `Authorization: Bearer <secret>`:

```sh
S=$(cat /etc/fastrsc/admin-secret); A=http://127.0.0.1:43480
curl -s -H "Authorization: Bearer $S" $A/v1/names/Zezima
curl -s -H "Authorization: Bearer $S" -H 'Content-Type: application/json' -d '{"name":"Zezima","password":"…"}' $A/v1/accounts
curl -s -H "Authorization: Bearer $S" -H 'Content-Type: application/zip' --data-binary @export.zip "$A/v1/imports?name=Zezima"
```

A refusal is a status with `{"error": …, "message": …}`: 409 `online` (a player online, as above; never for a ban or its lift), `taken`, or
`imported_before`; 422 `rules` (a reserved name, a name only an Admin gives without `"adminOnly": true`, a short password, an Owner without `"owner": true`); 404 `not_found`.
Its log (the journal) has a line per request, method, path and status, and never a body.

## Importing characters

```sh
J=/opt/fastrsc/jdk/bin/java; CP=/opt/fastrsc/fastrsc-deployment.jar; CLI=fastrsc.backbone.importer.ImportCli
$J --enable-native-access=ALL-UNNAMED -cp $CP $CLI /etc/fastrsc/import.properties website <export.zip>
$J --enable-native-access=ALL-UNNAMED -cp $CP $CLI /etc/fastrsc/import.properties sqlite <upstream.db> <source server>
$J -cp $CP $CLI /etc/fastrsc/import.properties mysql <jdbc url> <user> <password file> <table prefix> <source server>
```

Add `--old-names` to take every old name without asking. The rules are the user's (design §9, `docs/backbone.md`, The
importer):

- each account's name is asked on the console, the old one by default; it must pass the realm's name rules and be free
  across the deployment, else it is asked again; a reserved old name ("Mod Bob") is always asked again, and with
  `--old-names` that account is refused at "name", for a later run to name it;
- a source character is imported once, ever, whatever name it takes;
- the source's bans, mutes and offences are recorded and ignored: a banned account imports and logs in unbanned;
- the source server picks the realm through `import.<source>` (a website export's Server line, or the name given for a
  database); a source not mapped is refused;
- upstream staff import as players; `import_group.<n>` maps a source group to another, `keep`, or `refuse`;
- clans start empty: the source's clan membership is kept aside, not carried;
- bank presets come over into a realm whose conf keeps them (`want_bank_presets`, Coleslaw's); in another they are kept
  aside;
- an account's auction listings and claims: `import_market = carry` (the default, the user's decision) makes each
  listing still on sale a listing of the new character's on its realm's auction house, and each uncollected claim
  (a sale's coins, a cancelled listing's items) a claim to collect there (`docs/backbone.md`, the importer), whatever
  worlds are running; a realm without the auction house takes them into the bank. `bank` puts each
  listing's unsold items and each uncollected claim into the character's bank (what does not fit is kept aside);
  `drop` and `refuse` are the others. The report lists what was carried, with each listing's and claim's new id in the
  realm's auction house, or what was returned.

Players will hand in their own exports through the website, which calls the admin API's `POST /v1/imports` (The admin
API, above): the same rules, the name the player chose or the old one.

The report goes to standard output, and each account's `imports` row keeps the same text. An import reaches the
running worlds through Postgres's bus, so a friend request for an imported name works from each world's next tick
boundary.

## Network

Open the worlds' TCP and WebSocket ports (43591 to 43595 and 43601 to 43605, 43491 to 43495 and 43501 to 43505 here); Postgres listens on localhost, and
to the replica alone when there is one; the metrics ports (9461, 9462) stay on the loopback address.
Players reach the worlds directly, or through a proxy the worlds trust (Trusted proxies, above): upstream exempts
127.0.0.1 from the connection limits, the password guesses, the players per IP and IP bans (RSCPacketFilter.java:200,
:263, :399; LoginRequest.java:208, :249), and fastrsc keeps that, so a proxy on the box the worlds do not trust makes
every player 127.0.0.1. fastrsc terminates `wss://` itself. A host an admin has logged in from is exempt from the packet, connection and login rates too
(RSCPacketFilter.java:362, :399, :431).

## One world by hand

One authentic world on one machine, as the deployment jar runs it, for a first test with a real client. Postgres 18 is
set up as in Postgres, above (`createuser`, `createdb`, `pg_hba.conf`); everything else sits in one directory, run as
yourself, with JDK 27 as `java`:

```sh
./gradlew :backbone:fatJar                                   # in the fastrsc checkout
JAR=$PWD/backbone/build/libs/fastrsc-deployment.jar
mkdir -p ~/fastrsc-try && cp deploy/radium.conf ~/fastrsc-try/ && cd ~/fastrsc-try
java -cp $JAR fastrsc.server.login.RsaKeyTool generate rsa
java -cp $JAR fastrsc.server.DataRootTool assemble root --reference <b62470c93.jar> --rsa rsa
mv radium.conf root/                                      # a conf at the top of the data root is not checked
printf '%s\n' '<the password>' > database-password
```

`one.properties`, its paths relative to itself but the conf's, which is relative to the data root:

```properties
database.url = jdbc:postgresql://localhost/fastrsc
database.user = fastrsc
database.password_file = database-password
realms = radium
realm.radium.data_root = root
realm.radium.conf = radium.conf
world.1.name = 1
world.1.realm = radium
world.1.overrides = world_number=1, server_port=43591, ws_server_port=43491, stop_countdown_seconds=0
world.1.log_dir = logs
```

```sh
java -Xmx2g -jar $JAR one.properties                         # "world 1 (1) listening on 43591"; Ctrl-C stops and saves
# in a second shell, once it is up (Staff, above):
java -cp $JAR fastrsc.backbone.admin.AccountsCli one.properties create <name>      # the password asked twice
java -cp $JAR fastrsc.backbone.admin.AccountsCli one.properties group <name> admin
java -cp $JAR fastrsc.backbone.ClientPointerTool 127.0.0.1 clients one.properties
```

- The authentic conf has `want_packet_register: false`, so no client can register in game: accounts come from
  `AccountsCli`, which reads the same file. The schema is made at the first boot.
- rscplus: copy `clients/rscplus/worlds/01_1.ini` into its `worlds/`. The custom client: `clients/custom/1/ip.txt` and
  `port.txt` into its `Cache/`.
- `logs/1.log` shows `login name=<name> … client=…` and the minute's summary; the metrics are at
  `http://127.0.0.1:9460/metrics` (the default `metrics.listen`). The line `ERROR StatusLogger Log4j2 could not find a
  logging implementation` is the content's logger without the unit's `-Dlog4j2…` flags (`fastrsc@.service`), harmless.
- With no TLS files the world serves TCP only and logs `ERROR: the WebSocket listener on port 43491 is not started`.
- `stop_countdown_seconds=0` makes Ctrl-C stop at once; without it the realm conf's 60 s countdown runs first.

## A world on its own

`fastrsc-server.jar` (`:server:fatJar`) runs one world on a Postgres database it names, with its own socials, as an
upstream server runs alone (its autosaves commit lazily too, design §7): `java -jar fastrsc-server.jar <data root> <conf> store_host=localhost:5432
store_database=<db> store_user=<user> store_password_file=<file>`, the conf relative to the data root or absolute, the
log in the data root's `logs/`, and any other `key=value` an override. The user's deployment does not use it.

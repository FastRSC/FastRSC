# fastrsc

A from-scratch, modern-Java server for RuneScape Classic worlds. Every behaviour a player can observe is identical to
OpenRSC's server, bug for bug, and checked by replaying recorded sessions against it. Start with
`docs/2026-11-13-design.md`; the other dated files in `docs/` are the snapshots behind it. How a deployment is put on a
machine and run is `docs/deploy.md`, with its example files in `deploy/`.

| Folder | What |
|---|---|
| `server/`, `world/`, `content-api/`, `content/` | the game server, its world model, the content runtime and the content |
| `backbone/` | Postgres persistence and the cross-world services, and the importer of upstream databases |
| `harness/` | record and replay: the differential checks against the reference server |
| `web/` | the website: home page, world map, staff pages (`web/frontend` for its pages) |
| `load/` | the load generator and its bench |
| `clients/` | the game clients, each its upstream's under its own licence (`clients/README.md`) |
| `tools/` | the content port's tools, the authentic-replay oracle, the deviation register and others |

## Building

You need JDK 27 (Temurin 27.0.1, as `.tool-versions` names it): the build does not download one
(`org.gradle.java.installations.auto-download=false`). Point `JAVA_HOME` at it, or let Gradle find it among your
installed JDKs. Then:

```sh
./gradlew build
```

builds every module but the website and runs the unit tests. Some tests read files that are not in this repository.
Each is named by a Gradle property, and has a default under the home directory (buildSrc's `TestInputs`):

| Property | Default (under `~/projects/openrsc/`) | Read by |
|---|---|---|
| `fastrsc.dataRoot` | `fastrsc-data/scratch/dataroot/root` | the suites that boot a world, in `server`, `content-api`, `harness` and `backbone`: a data root that `DataRootTool` assembled (`docs/deploy.md`, "The data root") |
| `server.referenceJar`, `world.referenceJar` | `fastrsc-corpus/jars/b62470c93.jar` | `DataRootToolTest` and the differential tests (`:server:differentialTest`, `:world:differentialTest`): the reference server's jar, upstream `273e630b6` with the harness's patches, all off live |
| `content.referenceJar` | `fastrsc-corpus/jars/6698c15ee.jar` | `PluginOrderTest`: the reference jar whose plugins the content's command order was recorded on |
| `server.upstreamServer`, `world.upstreamServer`, `sleepwords.upstreamServer` | `openrsc-upstream/server` | the sleep word tests (its fonts and word lists), the jag words and the world differential tests: OpenRSC's own checkout (`git clone https://gitlab.com/openrsc/openrsc.git`, at `273e630b6`) |
| `backbone.upstreamDatabase` | `fastrsc-reference/server/database` | the importer's tests: the reference server's database schema |
| `replays.root` | `authentic-replays` | the rscplus archives, the authentic-behaviour oracle (`docs/authentic-replays.md`) |
| `server.sleepwords`, `sleepwords.archive` | `rsc-captcha-archives/rscplus-replay-sleepwords` | the archived sleep words of the original servers |
| `sleepwords.botDictionary` | `headless-bot-java/core/src/main/resources/sleep/words.json` | the bot's dictionary of those sleep words |
| `fastrsc.deploymentJar` | `:backbone:fatJar`'s jar, built first | the harness's deployment replays |
| `fastrsc.docs` | this checkout's `docs/` | the tests of the deviation register and the plugins' hand edits: the design notes, which are kept in the maintainers' repository |

A test whose input is missing fails, naming the input, so a build that passes has run everything. A path named on the
command line that is missing fails its task as it starts. The importer's MariaDB tests also need MariaDB4j's linux-amd64
binaries or an installed MariaDB 11.4 (`-Pbackbone.mariadbBase=<dir>`), and `WebsiteExportTest` needs `gpg`.

Without those files, as on GitHub's CI, `-Pfastrsc.public` skips the tests whose inputs are missing instead, and the
build ends with the list of what it skipped and for want of what:

```sh
./gradlew build -Pfastrsc.public
```

The lab's branches build and run every test strictly on GitHub's runners, their trees and private inputs encrypted
(`tools/checks/gh-check`, `docs/checks.md`).

- **Large data** (benches, scratch, the embedded MariaDB's binaries for the importer tests) goes in
  `~/projects/openrsc/fastrsc-data` when that directory exists (`FASTRSC_DATA` for the scripts in `tools/`), else in
  the build.
- **Test JVMs:** one per test task by default; `-Pfastrsc.testForks=<n>` runs more side by side.

**The website** (`:web`, `:web:frontend`) uses the live map and viewer of
[rsc-map-renderer](https://github.com/swazrgb/rsc-map-renderer), which this repository carries in `rsc-map-renderer/`
and builds as an included build: `./gradlew :web:build` needs nothing else. `-Pfastrsc.mapRenderer=<dir>` builds
against another checkout of it instead, in a directory named `rsc-map-renderer` (Gradle names the included build after
it). Gradle downloads Node.js for the pages itself.
`:web:browserTest` runs the pages in a headless Chromium (`CHROMIUM` names the browser).

**The clients** build with their own tasks (`clients/README.md`, "Building"): `:clients:desktop:jar`,
`:clients:browser:assemble`, `:clients:apos:assemble`, and `:clients:rsc-c:mudclient` (make, a C compiler, SDL2,
libcrypto) and `:clients:plutonium:plutonium` (Go 1.21 or later), which `build` leaves out.

## Licence

fastrsc is free software under the GNU Affero General Public License, version 3 (`LICENSE`). It is built on OpenRSC
(`NOTICE`). The clients in `clients/` keep their own licences.

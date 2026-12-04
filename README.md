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

builds every module but the website and runs the unit tests. What the tests need that is not in this repository is
optional: a suite whose input is missing is skipped, not failed.

- **Worlds.** The suites that boot a world (in `server`, `content-api`, `harness`, `backbone`) run only against a data
  root: `-Pfastrsc.dataRoot=<dir>` and `-Pfastrsc.testHeap=1536m`. `docs/deploy.md`, "The data root", says how one is
  assembled.
- **Upstream's data.** Some tests read OpenRSC's own checkout, by default `~/projects/openrsc/openrsc-upstream`
  (`git clone https://gitlab.com/openrsc/openrsc.git`, at `273e630b6`), and the reference server's database schema,
  `~/projects/openrsc/fastrsc-reference/server/database` (`-Pbackbone.upstreamDatabase=<dir>`).
- **The rscplus archives**, the authentic-behaviour oracle (`docs/authentic-replays.md`): `-Preplays.root=<dir>`, by
  default `~/projects/openrsc/authentic-replays`.
- **The reference server's jar**, which `DataRootToolTest` and the differential tests (`:server:differentialTest`)
  compare against: `-Pserver.referenceJar=<jar>`, by default `~/projects/openrsc/fastrsc-corpus/jars/b62470c93.jar`
  (upstream `273e630b6` with the harness's patches, all off live). For this input and the archives, a path named on
  the command line that is missing fails the task; only an absent default skips.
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

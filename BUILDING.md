# Building FastRSC

FastRSC is a from-scratch, modern-Java server for RuneScape Classic worlds. Every behaviour a player can observe is
identical to OpenRSC's server, bug for bug, and checked by replaying recorded sessions against it. Start with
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

The build runs on JDK 27 (Temurin 27.0.1, as `.tool-versions` names it); Gradle itself starts on any Java from 17 on.
Where no JDK 27 is installed, Gradle downloads one, for its daemon (`gradle/gradle-daemon-jvm.properties`) and the
modules, and a JDK 21 for IdleRSC's own build, through Foojay's resolver (`settings.gradle.kts`), into its user home
(`~/.gradle/jdks`). An installed JDK of the version asked for comes first: `JAVA_HOME`'s, and those Gradle finds among
the system's. Then:

```sh
./gradlew build
```

builds every module but the website and runs the unit tests. Some tests read files that are not in this repository.
Each is named by a Gradle property, `-P<property>=<path>` (buildSrc's `TestInputs`); the maintainers keep their own
paths in their repository. `fastrsc.deploymentJar`, `fastrsc.docs` and `server.actFixture` have a default inside the
checkout:

| Property | Read by |
|---|---|
| `fastrsc.dataRoot` | the suites that boot a world, in `server`, `content-api`, `harness` and `backbone`: a data root that `DataRootTool` assembled (`docs/deploy.md`, "The data root") |
| `server.referenceJar`, `world.referenceJar` | `DataRootToolTest` and the differential tests (`:server:differentialTest`, `:world:differentialTest`): the reference server's jar, upstream `273e630b6` with the harness's patches, all off live |
| `content.referenceJar` | `PluginOrderTest`: the reference jar whose plugins the content's command order was recorded on |
| `server.upstreamServer`, `world.upstreamServer`, `sleepwords.upstreamServer` | the sleep word tests (its fonts and word lists), the jag words and the world differential tests: the `server` directory of OpenRSC's own checkout (`git clone https://gitlab.com/openrsc/openrsc.git`, at `273e630b6`) |
| `backbone.upstreamDatabase` | the importer's tests: the reference server's database schema (`server/database`) |
| `replays.root` | the rscplus archives, the authentic-behaviour oracle (`docs/authentic-replays.md`): a directory holding `rscplus-replays` and `rscplus-supplemental-replays` |
| `server.sleepwords`, `sleepwords.archive` | the archived sleep words of the original servers (rsc-captcha-archives' `rscplus-replay-sleepwords`) |
| `sleepwords.botDictionary` | the bot's dictionary of those sleep words (headless-bot-java's `sleep/words.json`) |
| `deploy.dataRoot` | not a test: `:web:mapBake`, the realms' map bakes for a deployment (`docs/deploy.md`), from the deployment's own data root with its realm confs |
| `fastrsc.deploymentJar` | the harness's deployment replays; by default `:backbone:fatJar`'s jar, built first |
| `fastrsc.docs` | the tests of the deviation register and the plugins' hand edits; by default this checkout's `docs/`, the design notes, which are kept in the maintainers' repository: a test needs the files it reads there, not the directory, which a clone has with only a stand-in |
| `server.actFixture` | `ActFixtureTest`: the bot walker's reach fixture, which `Reach` must give byte for byte; by default `bot-lang-rs/walk/tests/act-fixture.json`, in the walker's submodule, which a clone does not have. `-Pfastrsc.actFixture=<path>` writes the fixture to that path instead of checking it |

A test whose input is missing fails, naming the input, so a build that passes has run everything. A path named on the
command line that is missing fails its task as it starts. The importer's MariaDB tests also need MariaDB4j's linux-amd64
binaries or an installed MariaDB 11.4 (`-Pbackbone.mariadbBase=<dir>`), and `WebsiteExportTest` needs `gpg`.

Without those files, as for a pull request on GitHub, `-Pfastrsc.public` skips the tests whose inputs are missing
instead, and the build ends with the list of what it skipped and for want of what:

```sh
./gradlew build -Pfastrsc.public
```

The lab's branches, and a snapshot on GitHub's `main` when its check is dispatched, build and run every test strictly on
GitHub's runners, their trees and private inputs encrypted, the tests' output too (`tools/checks/gh-check`,
`.github/workflows/ci.yml`).

- **Large data** (benches, scratch, the embedded MariaDB's binaries for the importer tests) goes in the directory
  `FASTRSC_DATA` names when it exists, else in the build.
- **Test JVMs:** one per test task by default; `-Pfastrsc.testForks=<n>` runs more side by side.

**The website** (`:web`, `:web:frontend`) uses the live map and viewer of
[rsc-map-renderer](https://github.com/swazrgb/rsc-map-renderer), whose projects (`rsc-map-renderer/`) are part of
this build: `./gradlew :web:build` needs nothing else. Gradle downloads Node.js for the pages itself.
`:web:browserTest` runs the pages in a headless Chromium (`CHROMIUM` names the browser).

**The clients** build with their own tasks (`clients/README.md`, "Building"): `:clients:desktop:jar`,
`:clients:browser:assemble`, `:clients:apos:assemble`, and `:clients:rsc-c:mudclient` (make, a C compiler, SDL2,
libcrypto) and `:clients:plutonium:plutonium` (Go 1.21 or later), which `build` leaves out.

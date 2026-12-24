pluginManagement {
    // The map renderer's build logic (openrsc.java, and npm-packages: Node.js and the npm tasks every page builds with)
    // and the bot's (openrsc.bot, openrsc.app, openrsc.source-checks).
    includeBuild("rsc-map-renderer/build-logic")
    if (file("hbj/build-logic").isDirectory) includeBuild("hbj/build-logic") { name = "bot-build-logic" }
    repositories {
        gradlePluginPortal()
        mavenCentral()
    }
}

// Where Gradle downloads a JDK that no installed one matches: the modules' Java 27 toolchain, IdleRSC's Java 21, and the
// daemon's own Java 27 (gradle/gradle-daemon-jvm.properties). An installed JDK of the version asked for is used first.
plugins {
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

// One build for the whole repository (docs/monorepo.md): fastrsc's projects, the map renderer's (rsc-map-renderer/) and
// the bot's (hbj/), each at the root under its own name. The bot's are where hbj/ is: a fastrsc snapshot has no hbj/.
val hbj = file("hbj/gradle/projects.settings.gradle.kts").isFile

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        mavenCentral()
        // Node.js for the pages, which Gradle downloads from here (npm-packages).
        ivy {
            name = "Node.js"
            setUrl("https://nodejs.org/dist/")
            patternLayout { artifact("v[revision]/[artifact](-v[revision]-[classifier]).[ext]") }
            metadataSources { artifact() }
            content { includeModule("org.nodejs", "node") }
        }
    }
    // The versions every project here takes: the map renderer's (libs), and the bot's own (bot).
    versionCatalogs {
        create("libs") { from(files("rsc-map-renderer/gradle/libs.versions.toml")) }
        if (hbj) create("bot") { from(files("hbj/gradle/bot.versions.toml")) }
    }
}

rootProject.name = "fastrsc"

include(":harness")
include(":world")
// The game's protocol before a login, which the server and the launcher share.
include(":prelogin")
// The connection layer: accepting, the TCP and WebSocket wires, each connection's ordered reads and bounded writes, which
// the server and the launcher share.
include(":net")
include(":server")

// The content port: its tools (inventory, codemod, slice survey), the content API with the script
// runtime, and the content, which is codemod output and the hand edits docs/content-port.md §5.6 lists.
include(":content-tools")
project(":content-tools").projectDir = file("tools/content-tools")
include(":content-api")
include(":content")

// The rscplus archives of Jagex's own servers, read as an authentic-behaviour oracle (docs/authentic-replays.md).
include(":authentic-replays")
project(":authentic-replays").projectDir = file("tools/authentic-replays")

// What the tests read from outside the checkout, failing (or with -Pfastrsc.public skipping) a test whose input is missing.
include(":test-inputs")
project(":test-inputs").projectDir = file("tools/test-inputs")

// The embedded Postgres the tests, the replays and the bench start, and the ports the tests' and the replays' take.
include(":embedded-postgres")
project(":embedded-postgres").projectDir = file("tools/embedded-postgres")

// The deviation register: docs/deviations.tsv rendered as docs/deviations.md, and checked against the code's markers.
include(":deviations")
project(":deviations").projectDir = file("tools/deviations")

// Custom-client sessions translated into protocol-235 clients and recorded by the reference itself: the 235 corpus.
include(":rerecord")
project(":rerecord").projectDir = file("tools/rerecord")

// The archived sleep word pictures moved two rows down into a data root's sleepwords directory, each proven against the
// bytes the original servers sent (docs/deploy.md).
include(":sleepwords")
project(":sleepwords").projectDir = file("tools/sleepwords")

// The stock game GUI's assets for the map's pages, from the client's cache (docs/2026-12-09-map-client.md §13.3).
include(":stock-ui")
project(":stock-ui").projectDir = file("tools/stock-ui")

include(":walk-lockstep")
project(":walk-lockstep").projectDir = file("tools/walk-lockstep")

// Phase 5: Postgres persistence and the cross-world backbone (identities, sessions, messaging, socials),
// and the importer of upstream databases.
include(":backbone")

// Phase 6: the load generator and its bench (design §11), off the replay path.
include(":load")

// fastrsc-cli natively, a cargo crate: the window's tunnel and the headless launcher (docs/launcher-tunnel.md §10).
include(":launcher-rs")
// The launcher's window in Rust and Slint, a cargo crate on launcher-rs (launcher-gui-rs/src/lib.rs).
include(":launcher-gui-rs")
// The bot scripts' runtime in Rust, a cargo crate (bot-lang-rs/src/lib.rs).
include(":bot-lang-rs")
// The server in Rust, a cargo workspace held to the Java modules it ports (rust/build.gradle.kts).
include(":rust")

// The game world compiled to WebAssembly (WasmGC) by TeaVM, and the class library it runs on there (docs/wasm-sandbox.md).
include(":sandbox")
include(":sandbox:classlib")

// The map renderer (rsc-map-renderer/README.md): its live map and bake libraries the website's JVM runs its world map on,
// the viewer and live map pages it compiles, and bot-link.
apply(from = "rsc-map-renderer/gradle/projects.settings.gradle.kts")
// The bot (hbj/CLAUDE.md), and :hbj, its folder's own build script: what spans the bot's projects (its source checks, the
// TeaVM compiles one at a time).
if (hbj) {
    apply(from = "hbj/gradle/projects.settings.gradle.kts")
    include(":hbj")
}

// The world map's audiences, which each world's map hub runs and the website reads its worlds with
// (docs/2026-11-24-world-map.md §7).
include(":map")
include(":realm-bake")
project(":realm-bake").projectDir = file("tools/realm-bake")
include(":web")
// The website's pages, built with Node.js (npm-packages).
include(":web:frontend")

// The game clients (clients/README.md), built from their vendored sources in place: OpenRSC's desktop client and its
// browser build (TeaVM), APOS, IdleRSC through its own Gradle build, and rsc-c and Plutonium with their own toolchains
// (make and C, Go). Nothing else here depends on them.
for ((client, dir) in listOf("desktop" to "java", "browser" to "java", "apos" to "java", "idlersc" to "java",
        "rsc-c" to "native", "plutonium" to "go")) {
    include(":clients:$client")
    project(":clients:$client").projectDir = file("clients/$dir/$client")
}

import fastrsc.gradle.TestInputs

// The server in Rust: the crates here (each folder with a Cargo.toml, and content/crates/*), members of the
// repository's cargo workspace (Cargo.toml at the root). `check` runs their tests, clippy with every warning an error,
// rustfmt's check, and the engine's build for WebAssembly without its host (fastrsc-server without the `host` feature:
// no file and no clock). The tests hold each crate to the Java it ports: to the vectors the Java modules' tests write
// beside them (<crate>/tests/vectors), and the world's loaders to the Java loaders' image of each realm
// (world/tests/golden.rs), which :world:dumpImage writes here, fresh, from this tree's Java: the dumps must be the ones
// world/tests/golden/SHA256SUMS names, so a change to the Java image shows here until the hashes follow it
// (gh-check full --fetch world/build/world-golden/SHA256SUMS :world:dumpImage brings them back).
plugins {
    base
    id("jvm-toolchains")
}

// The store's crate is held to the Java store on a Postgres of its own (backbone/tests/parity.rs): the embedded
// Postgres's programs, which :embedded-postgres:binaries unpacks and names, and the Java server's jar, run by this
// build's JDK.
val jdk = javaToolchains.launcherFor { languageVersion = JavaLanguageVersion.of(27) }
val postgresBinaries = ":embedded-postgres:binaries"
val postgresBin = rootProject.file("tools/embedded-postgres/build/postgres-bin.txt")

// The importer's MySQL path runs on MariaDB4j's own amd64 binaries, as the Java importer's tests do (MariaDb.java):
// unpacked from its jar into build/mariadb/base-11.4.5, which FASTRSC_MARIADB_BASE names.
val mariadb: Configuration by configurations.creating {
    isCanBeConsumed = false
    isCanBeResolved = true
}

dependencies {
    mariadb("ch.vorburger.mariaDB4j:mariaDB4j-db-linux64:11.4.5")
}

val mariadbBase = layout.buildDirectory.dir("mariadb/base-11.4.5")
val mariadbBinaries = tasks.register<Sync>("mariadbBinaries") {
    description = "MariaDB4j's MariaDB 11.4.5 for linux-amd64, unpacked for the importer's tests"
    from({ zipTree(mariadb.singleFile) }) {
        include("ch/vorburger/mariadb4j/mariadb-11.4.5/linux/**")
        eachFile { relativePath = RelativePath(true, *relativePath.segments.drop(5).toTypedArray()) }
        filePermissions { unix("rwxr-xr-x") }
    }
    includeEmptyDirs = false
    into(mariadbBase)
}

// The workspace's Rust (rust-toolchain.toml), installed by launcher-rs's task: two rustup installs at once fail on each
// other's files.
val rustToolchain = ":launcher-rs:rustToolchain"

val rustComponents = tasks.register<fastrsc.gradle.RustToolchain>("rustComponents") {
    description = "clippy and rustfmt of rust-toolchain.toml's Rust, added by rustup where they are missing"
    dependsOn(rustToolchain)
    toolchainFile = rootProject.layout.projectDirectory.file("rust-toolchain.toml")
    components.addAll("clippy", "rustfmt")
}

// The packages, by name, as cargo's -p arguments: the cargo tasks here run these and none of the workspace's others.
val crateManifests = fileTree(projectDir) { include("*/Cargo.toml", "content/crates/*/Cargo.toml") }
val packages: List<String> = crateManifests.files.sorted().flatMap { manifest ->
    val name = Regex("""(?m)^name = "([^"]+)"""").find(manifest.readText())?.groupValues?.get(1)
        ?: throw GradleException("$manifest names no package")
    listOf("-p", name)
}

// Every file of the crates: a crate added here is an input with them.
val crates = fileTree(projectDir) { exclude("build/**", "build.gradle.kts") }

/** A cargo command over the crates whose result the build cache keeps: a file it writes once the command passed. */
fun Exec.cachedCheck() {
    val done = layout.buildDirectory.file("cargo-check/$name.ok")
    outputs.file(done).withPropertyName("passed")
    outputs.cacheIf { true }
    doLast {
        done.get().asFile.writeText("passed\n")
    }
}

// The public mode has no data root to dump the Java image from: there the golden test skips (FASTRSC_PUBLIC).
val publicMode = TestInputs.publicMode(project)
val golden = rootProject.file("world/build/world-golden")

// What a crate's tests take from the Java build and the unpacked databases, by the variable that names it to them.
// Each crate's tests get what their own files name, the files those include from other crates (`#[path]`,
// `include_str!`) name, and the library code of the crates they build on names: a crate's tests that need none of the
// Java jars or the image dumps start without waiting for them. The whole run's parts (cargoTest) get all of them.
val prerequisites = mapOf(
    "FASTRSC_SERVER_JAR" to "serverJar", "FASTRSC_DEPLOYMENT_JAR" to "deploymentJar", "FASTRSC_LOAD_JAR" to "loadJar",
    "FASTRSC_WORLD_GOLDEN" to "golden", "FASTRSC_PG_BIN" to "postgres", "FASTRSC_MARIADB_BASE" to "mariadb",
)

/** The crates' tests by cargo over [cratePackages] (cargo's -p arguments), given the prerequisites [needs] names. */
fun Exec.rustTests(cratePackages: List<String>, needs: Set<String>) {
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    // Every test binary runs: one that fails leaves the others' results in the log.
    commandLine(listOf("cargo", "test", "--locked", "--no-fail-fast") + cratePackages)
    if ("serverJar" in needs) {
        dependsOn(":server:fatJar")
        val serverJar = project(":server").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
        inputs.file(serverJar).withPropertyName("serverJar").withPathSensitivity(PathSensitivity.NONE)
        environment("FASTRSC_SERVER_JAR", serverJar.get().asFile.absolutePath)
    }
    // The importer's parity test runs the Java importer on the deployment's jar (importer/tests/parity.rs).
    if ("deploymentJar" in needs) {
        dependsOn(":backbone:fatJar")
        val deploymentJar = project(":backbone").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
        inputs.file(deploymentJar).withPropertyName("deploymentJar").withPathSensitivity(PathSensitivity.NONE)
        environment("FASTRSC_DEPLOYMENT_JAR", deploymentJar.get().asFile.absolutePath)
    }
    // The load tool's parity test runs the Java load tool (load/tests/parity.rs).
    if ("loadJar" in needs) {
        dependsOn(":load:fatJar")
        val loadJar = project(":load").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
        inputs.file(loadJar).withPropertyName("loadJar").withPathSensitivity(PathSensitivity.NONE)
        environment("FASTRSC_LOAD_JAR", loadJar.get().asFile.absolutePath)
    }
    if ("mariadb" in needs) {
        dependsOn(mariadbBinaries)
        inputs.files(mariadbBinaries).withPropertyName("mariadb").withPathSensitivity(PathSensitivity.RELATIVE)
        environment("FASTRSC_MARIADB_BASE", mariadbBase.get().asFile.absolutePath)
    }
    environment("FASTRSC_JAVA", jdk.get().executablePath.asFile.absolutePath)
    inputs.property("java", jdk.get().metadata.javaRuntimeVersion)
    // The Postgres programs' directory, named by their version's digest.
    if ("postgres" in needs) {
        dependsOn(postgresBinaries)
        val binFile = postgresBin
        inputs.file(binFile).withPropertyName("postgresBin").withPathSensitivity(PathSensitivity.NONE)
        doFirst {
            environment("FASTRSC_PG_BIN", binFile.readText())
        }
    }
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    // The one process's shipped config, which daemon/tests/deployment.rs reads.
    inputs.file(rootProject.file("deploy/fastrsc.properties")).withPropertyName("oneProcessConfig")
        .withPathSensitivity(PathSensitivity.NONE)
    // What the tests read of the Java modules: the world's data tables and its damaged data roots' table, the
    // connection layer's test certificates, the launcher's login key, the store's schema, the website's signing key and
    // the example deployment config the importer reads, and the inputs' default paths.
    inputs.files(
        "../world/src/main/resources/fastrsc/world", "../world/src/test/resources/fastrsc/world/quests",
        "../world/src/test/resources/fastrsc/world/golden/damage.tsv",
        "../net/src/testFixtures/resources/fastrsc/server/net", "../launcher-rs/resources",
        "../backbone/src/main/resources/fastrsc/backbone/db", "../backbone/src/main/resources/fastrsc/backbone/importer",
        "../backbone/deployment.example.properties", "../ops/test-inputs.properties",
        // The hosted link's frames and their wire as the Java server writes them (engine-link's tests).
        "../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt",
        "../server/src/test/resources/fastrsc/server/net/hosted-link-vectors.txt",
    ).withPropertyName("javaModules").withPathSensitivity(PathSensitivity.RELATIVE)
    // The map renderer's: the drop tables the map bake writes, the item, NPC and scenery ids game-data's tables are held
    // to and the transports nav's golden test freezes; the server conf tree its tests read, found as the Java tests
    // find it (ServerConf.resolve); the client cache its renderer's tests draw; and the NPC portraits the viewer
    // lists, which the 3D bake's portrait test holds the atlas to; and the bot lab's realms, whose every item the realm
    // bake's item atlas frames.
    inputs.files(
        "../rsc-map-renderer/world3d-bake/src/main/resources/openrsc/maprender/bake",
        "../rsc-map-renderer/game-data/src/main/java/openrsc/gamedata/data/ItemId.java",
        "../rsc-map-renderer/game-data/src/main/java/openrsc/gamedata/data/NpcId.java",
        "../rsc-map-renderer/game-data/src/main/java/openrsc/gamedata/data/SceneryId.java",
        "../rsc-map-renderer/nav/src/test/resources/openrsc/nav/transports",
        "../hbj/openrsc/server/conf/server",
        fileTree("../hbj/openrsc/server") { include("*.conf") },
        "../clients/openrsc/Client_Base/Cache",
        "../rsc-map-renderer/viewer/src/npc-portraits.json",
        "../web/frontend/src/lab/bots/gamedata/realms.json",
    ).withPropertyName("mapRenderer").withPathSensitivity(PathSensitivity.RELATIVE)
    // The website's: the deployment's example settings its tests read, the realm cards' fixture scenes and golden
    // images, and the jar's resources the map's tests serve (the Play page's frame).
    inputs.files(
        "../deploy/web.properties", "../deploy/import.properties",
        "../web/src/test/resources/fastrsc/web/map/card3d/fixture",
        "../web/src/main/resources",
    ).withPropertyName("website").withPathSensitivity(PathSensitivity.RELATIVE)
    if (publicMode) {
        environment("FASTRSC_PUBLIC", "true")
    } else {
        if ("golden" in needs) {
            dependsOn(":world:dumpImage")
            inputs.dir(golden).withPropertyName("golden").withPathSensitivity(PathSensitivity.RELATIVE)
            environment("FASTRSC_WORLD_GOLDEN", golden.absolutePath)
        }
        // The data root and upstream's server the tests boot and read, the ones :world:dumpImage read, which a check's
        // runner has because that task names them; and the reference's database schema the importer's upstream
        // databases are made from.
        val named = listOf(
            "fastrsc.dataRoot" to "FASTRSC_DATA_ROOT",
            "world.upstreamServer" to "FASTRSC_UPSTREAM_SERVER",
            "backbone.upstreamDatabase" to "FASTRSC_UPSTREAM_DATABASE",
        )
        for ((key, variable) in named) {
            TestInputs.path(project, key)?.let {
                inputs.dir(it).withPropertyName(key).withPathSensitivity(PathSensitivity.RELATIVE)
                environment(variable, it.absolutePath)
            }
        }
        // The corpora's reference jar the data root tool assembles from (daemon/tests/operator_tools.rs).
        TestInputs.path(project, "server.referenceJar")?.let {
            inputs.file(it).withPropertyName("server.referenceJar").withPathSensitivity(PathSensitivity.NONE)
            environment("FASTRSC_REFERENCE_JAR", it.absolutePath)
        }
    }
    fastrsc.gradle.Cargo.workspace(this)
    fastrsc.gradle.Cargo.cachedTest(this)
}

// The game server crate's tests in two cargo runs, which a check deals to two runners: the test binaries that replay the
// Java server's vectors at length (serverVectorTests: on a runner, about 575 s with their build, of the two runs'
// 1,450 s), and its library's tests with every other binary (a test file or a tests/<dir>/main.rs). The crate has no
// doc-tests, which neither run would run.
val serverVectorTests = listOf("combat", "exchange", "magic")
val serverTestTargets = file("server/tests").listFiles().orEmpty().mapNotNull { f ->
    when {
        f.isFile && f.name.endsWith(".rs") -> f.name.removeSuffix(".rs")
        f.isDirectory && f.resolve("main.rs").isFile -> f.name
        else -> null
    }
}.sorted()
check(serverTestTargets.containsAll(serverVectorTests)) { "no server/tests/ binary of ${serverVectorTests - serverTestTargets}" }
fun serverTestRuns(name: String, needs: Set<String>): List<TaskProvider<Exec>> = listOf(
    tasks.register<Exec>("${name}Main") {
        description = "the game server crate's library tests and its test binaries but the vectors', by cargo"
        rustTests(listOf("-p", "fastrsc-server", "--lib") + (serverTestTargets - serverVectorTests).flatMap { listOf("--test", it) }, needs)
    },
    tasks.register<Exec>("${name}Vectors") {
        description = "the game server crate's test binaries over the Java server's vectors, by cargo"
        rustTests(listOf("-p", "fastrsc-server") + serverVectorTests.flatMap { listOf("--test", it) }, needs)
    },
)

// The tests in three parts, each a cargo run of its own, which a check deals to three runners: the game server's crate
// (its tests a third of the whole run's time, its test binaries a third of the build: two runs of its own above), the
// website's, the admin's and the tools' crates, and every other crate. Each crate is in exactly one part; each part has
// every input of the whole run but the Java image dumps, which only the world crate's tests read.
val packageNames = packages.windowed(2, 2).map { it[1] }
val serverCrates = listOf("fastrsc-server")
val toolCrates = listOf(
    "fastrsc-addresses", "fastrsc-admin", "fastrsc-engine-link", "fastrsc-importer", "fastrsc-live-map", "fastrsc-load",
    "fastrsc-map-bake", "fastrsc-nav", "fastrsc-web",
)
check(packageNames.containsAll(serverCrates + toolCrates)) { "a part names a crate the workspace lacks: ${(serverCrates + toolCrates) - packageNames}" }
val testParts = mapOf(
    "cargoServerTest" to ("the game server crate's tests, by cargo" to serverCrates),
    "cargoToolsTest" to ("the website's, the admin's and the tools' crates' tests, by cargo" to toolCrates),
    "cargoCoreTest" to ("the Rust server's other crates' tests, by cargo" to packageNames - serverCrates - toolCrates),
)
val cargoTests = testParts.map { (name, part) ->
    val golden = if ("fastrsc-world" in part.second) setOf("golden") else emptySet()
    val needs = prerequisites.values.toSet() - "golden" + golden
    if (part.second == serverCrates) {
        val runs = serverTestRuns(name, needs)
        tasks.register(name) {
            description = part.first + ": its two runs'"
            group = "verification"
            dependsOn(runs)
        }
    } else {
        tasks.register<Exec>(name) {
            description = part.first
            rustTests(part.second.flatMap { listOf("-p", it) }, needs)
        }
    }
}

val cargoTest = tasks.register("cargoTest") {
    description = "the Rust server's tests, by cargo: its parts'"
    group = "verification"
    dependsOn(cargoTests)
}

// Each crate's tests and clippy on their own, cargoTest<Crate> and cargoClippy<Crate> (fastrsc-content-api's
// cargoTestContentApi): the quick check runs those of the crates a change reaches (tools/checks/checks.py's
// `affected`), check runs the whole. Their inputs are the whole runs'.
val crateDirs = crateManifests.files.associate { manifest ->
    manifest.parentFile.canonicalFile to Regex("""(?m)^name = "([^"]+)"""").find(manifest.readText())!!.groupValues[1]
}
val pathDependency = Regex("""(?m)^[A-Za-z0-9_-]+\s*=\s*\{[^}\n]*\bpath\s*=\s*"([^"]+)"""")
val crateDeps = crateDirs.entries.associate { (dir, name) ->
    name to pathDependency.findAll(dir.resolve("Cargo.toml").readText())
        .mapNotNull { crateDirs[dir.resolve(it.groupValues[1]).canonicalFile] }.toSet()
}
val includedFile = Regex("""(?:#\[path\s*=\s*|include_str!\(\s*|include_bytes!\(\s*)"([^"]+)"""")

/** The prerequisites the Rust files under [dir] name, following the files they include. */
fun namedIn(dir: File, seen: MutableSet<File> = mutableSetOf()): Set<String> {
    val found = mutableSetOf<String>()
    val todo = ArrayDeque(dir.walkTopDown().onEnter { it.name != "target" && it.name != "build" }
        .filter { it.isFile && it.name.endsWith(".rs") }.toList())
    while (todo.isNotEmpty()) {
        val f = todo.removeFirst().canonicalFile
        if (!seen.add(f) || !f.isFile) continue
        val text = f.readText()
        prerequisites.forEach { (variable, need) -> if (variable in text) found.add(need) }
        includedFile.findAll(text).forEach { m ->
            val target = f.parentFile.resolve(m.groupValues[1])
            if (target.name.endsWith(".rs")) todo.add(target)
        }
    }
    return found
}
val ownNeeds = crateDirs.entries.associate { (dir, name) -> name to namedIn(dir) }
val libraryNeeds = crateDirs.entries.associate { (dir, name) -> name to namedIn(dir.resolve("src")) }
fun buildsOn(name: String): Set<String> {
    val seen = mutableSetOf<String>()
    val todo = ArrayDeque(crateDeps.getValue(name))
    while (todo.isNotEmpty()) {
        val d = todo.removeFirst()
        if (seen.add(d)) todo.addAll(crateDeps.getValue(d))
    }
    return seen
}
fun taskSuffix(name: String) = name.removePrefix("fastrsc-").split('-').joinToString("") { it.replaceFirstChar(Char::uppercase) }
for (name in crateDirs.values.sorted()) {
    val needs = ownNeeds.getValue(name) + buildsOn(name).flatMap { libraryNeeds.getValue(it) }
    if (name in serverCrates) {
        val runs = serverTestRuns("cargoTest${taskSuffix(name)}", needs)
        tasks.register("cargoTest${taskSuffix(name)}") {
            description = "$name's tests, by cargo: its two runs'"
            group = "verification"
            dependsOn(runs)
        }
    } else {
        tasks.register<Exec>("cargoTest${taskSuffix(name)}") {
            description = "$name's tests, by cargo"
            rustTests(listOf("-p", name), needs)
        }
    }
    tasks.register<Exec>("cargoClippy${taskSuffix(name)}") {
        description = "clippy over $name and its tests, every warning an error"
        group = "verification"
        dependsOn(rustComponents)
        workingDir = projectDir
        commandLine("cargo", "clippy", "--locked", "-p", name, "--all-targets", "--", "-D", "warnings")
        inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        cachedCheck()
    }
}

val cargoClippy = tasks.register<Exec>("cargoClippy") {
    description = "clippy over the Rust server and its tests, every warning an error"
    group = "verification"
    dependsOn(rustComponents)
    workingDir = projectDir
    commandLine(listOf("cargo", "clippy", "--locked") + packages + listOf("--all-targets", "--", "-D", "warnings"))
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    cachedCheck()
}

val cargoFmtCheck = tasks.register<Exec>("cargoFmtCheck") {
    description = "rustfmt's check of the Rust server's sources"
    group = "verification"
    dependsOn(rustComponents)
    workingDir = projectDir
    commandLine(listOf("cargo", "fmt", "--check") + packages)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    cachedCheck()
}

// The engine without its host builds for a target that has no file and no clock: WebAssembly's.
val wasmCheck = tasks.register<Exec>("wasmCheck") {
    description = "the Rust server's engine, without its host, checked for WebAssembly"
    group = "verification"
    dependsOn(":bot-lang-rs:wasmTarget")
    workingDir = projectDir
    commandLine(
        "cargo", "check", "--locked", "--target", "wasm32-unknown-unknown", "-p", "fastrsc-server",
        "--no-default-features", "--lib",
    )
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    cachedCheck()
}

tasks.register<Exec>("cargoFmt") {
    description = "rustfmt over the Rust server's sources, as the translator's output wants after each run"
    dependsOn(rustComponents)
    workingDir = projectDir
    commandLine(listOf("cargo", "fmt") + packages)
    outputs.upToDateWhen { false }
}

// The 235 parser and its opcode check against the reference's on real clients' packets (server/tests/authentic.rs,
// ignored in cargoTest): the authentic recordings' sample as :server:authenticPackets reads it with the reference jar
// (-Preplays.root, -Pserver.referenceJar, -Pserver.replays), beside AuthenticRecordingsDifferentialTest in the replay
// timer's authentic job. Not part of check: the archives are not a check's input.
tasks.register<Exec>("authenticTest") {
    description = "the Rust server's 235 parser against the reference's on the authentic recordings' client packets, by cargo"
    group = "verification"
    dependsOn(rustToolchain, ":server:authenticPackets")
    workingDir = projectDir
    commandLine(
        "cargo", "test", "--locked", "-p", "fastrsc-server", "--test", "authentic", "--", "--ignored", "--nocapture",
    )
    val packets = rootProject.file("server/build/authentic/client-packets.tsv.gz")
    inputs.file(packets).withPropertyName("packets").withPathSensitivity(PathSensitivity.NONE)
    environment("FASTRSC_AUTHENTIC_PACKETS", packets.absolutePath)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    fastrsc.gradle.Cargo.cachedTest(this)
}

// The translator (:content-tools:rustPort) writes the plugin crates and rust/content-api's generated modules: cargo
// never reads them while it does.
tasks.withType<Exec>().configureEach {
    mustRunAfter(":content-tools:rustPort")
}

tasks.check {
    dependsOn(cargoTest, cargoClippy, cargoFmtCheck, wasmCheck)
}

// The deployment's process, fastrsc-deployment, as a box runs it, into build/deployment-process/: built with the
// workspace's `deploy` profile (Cargo.toml) for the box's CPU, -Pfastrsc.deploy.cpu (rustc's target-cpu, skylake by
// default: the production host's i5-6600K), `native` for this machine's or `x86-64` for any. A binary started on a CPU
// without what it was built for refuses to start (daemon/src/cpu.rs). It runs on jemalloc, its heap profile sampled
// every 512 KiB (prof:true, lg_prof_sample:19) and its purging on a thread of its own (background_thread), the
// configuration baked in; and with frame pointers, for a sampling profiler's stacks. The flags go through cargo's
// --config, whose list joins .cargo/config.toml's (a RUSTFLAGS variable would replace it).
// bot-lang-rs/build.gradle.kts's deploymentHosted builds fastrsc-deployment-hosted, the process with the hosted engine in
// it, the same way: a deployment that runs hosted bots runs that one in this one's place.
val deployCpu = providers.gradleProperty("fastrsc.deploy.cpu").getOrElse("skylake")
val deployMallocConf = "prof:true,lg_prof_sample:19,background_thread:true"
val deploymentProcessDir = layout.buildDirectory.dir("deployment-process")
tasks.register<Exec>("deploymentProcess") {
    description = "the deployment's process, fastrsc-deployment, built for the box's CPU (-Pfastrsc.deploy.cpu)"
    group = "build"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked", "--profile", "deploy", "-p", "fastrsc-daemon", "--bin", "fastrsc-deployment",
        "--features", "fastrsc-daemon/jemalloc", "--config",
        "target.x86_64-unknown-linux-gnu.rustflags=[\"-C\", \"target-cpu=$deployCpu\", \"-C\", \"force-frame-pointers=yes\"]")
    environment("JEMALLOC_SYS_WITH_MALLOC_CONF", deployMallocConf)
    inputs.property("cpu", deployCpu)
    inputs.property("mallocConf", deployMallocConf)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files("../backbone/src/main/resources/fastrsc/backbone/db")
        .withPropertyName("migrations").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.dir(deploymentProcessDir)
    outputs.cacheIf { true }
    val target = providers.environmentVariable("CARGO_TARGET_DIR")
        .map { File(it) }.getOrElse(rootProject.file("target"))
    val out = deploymentProcessDir.get().asFile
    doLast {
        out.deleteRecursively()
        out.mkdirs()
        target.resolve("deploy/fastrsc-deployment").copyTo(out.resolve("fastrsc-deployment"))
        out.resolve("fastrsc-deployment").setExecutable(true)
    }
}

// The deployment's released binaries, in one cargo build: into build/deployment/, the operator commands the box runs
// beside the process (fastrsc-ctl, fastrsc-frec, crash-tool, inbound-tool, fastrsc-users, fastrsc-accounts); into
// build/deployment-released/, what the deployment's build runs or ships apart: the website (rust/web's fastrsc-web,
// web's rustWeb), the map bakes' tools (rust/realm-bake's realm-bake and planner-inputs, rust/map-bake's world3d-bake,
// web's -Pfastrsc.mapBake.tool=rust) and the bakes' spawns (npc-spawns-tool, server's npcSpawns). The other tools are
// built where they are run (docs/deploy.md). One build is one resolution of the packages' features, so the crates they
// share (the server's, the content's) compile once. Built with the release profile for any x86-64, on the system's
// allocator: none is profiled or runs a world, so none takes the process's whole-program optimisation, CPU, allocator,
// frame pointers or full debug information. tools/checks/quick.tsv names the task, so the checks' cargo cache holds its
// packages' builds.
val deploymentDir = layout.buildDirectory.dir("deployment")
val deploymentReleasedDir = layout.buildDirectory.dir("deployment-released")
val deploymentBins = mapOf(
    "fastrsc-daemon" to listOf("crash-tool", "inbound-tool"),
    "fastrsc-frec" to listOf("fastrsc-frec", "fastrsc-ctl"),
)
val deploymentReleasedBins = mapOf(
    "fastrsc-web" to listOf("fastrsc-web"),
    "fastrsc-realm-bake" to listOf("realm-bake", "planner-inputs"),
    "fastrsc-map-bake" to listOf("world3d-bake"),
    "fastrsc-daemon" to listOf("npc-spawns-tool"),
)
tasks.register<Exec>("deploymentBinaries") {
    description = "the deployment's operator commands, website and bake tools, built released into build/deployment and " +
        "build/deployment-released"
    group = "build"
    dependsOn(rustToolchain)
    workingDir = projectDir
    val bins = (deploymentBins.keys + deploymentReleasedBins.keys).distinct().flatMap { p ->
        listOf("-p", p) + (deploymentBins[p].orEmpty() + deploymentReleasedBins[p].orEmpty()).flatMap { listOf("--bin", it) }
    }
    // fastrsc-users and fastrsc-accounts are behind the admin's cli feature.
    val adminBins = listOf("fastrsc-users", "fastrsc-accounts")
    val admin = listOf("-p", "fastrsc-admin", "--features", "fastrsc-admin/cli") + adminBins.flatMap { listOf("--bin", it) }
    // Line tables, as a backtrace needs: the release profile's full debug information doubles these builds' links.
    commandLine(listOf("cargo", "build", "--locked", "--release", "--config", "profile.release.debug=\"line-tables-only\"") +
        bins + admin)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    // The backbone's resources, which the crates include (the migrations, the admin's API).
    inputs.files("../backbone/src/main/resources/fastrsc/backbone")
        .withPropertyName("backboneResources").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.dir(deploymentDir).withPropertyName("tools")
    outputs.dir(deploymentReleasedDir).withPropertyName("released")
    outputs.cacheIf { true }
    val target = providers.environmentVariable("CARGO_TARGET_DIR")
        .map { File(it) }.getOrElse(rootProject.file("target"))
    val out = deploymentDir.get().asFile
    val released = deploymentReleasedDir.get().asFile
    val names = deploymentBins.values.flatten() + adminBins
    val releasedNames = deploymentReleasedBins.values.flatten()
    doLast {
        for ((dir, ns) in listOf(out to names, released to releasedNames)) {
            dir.deleteRecursively()
            dir.mkdirs()
            for (n in ns) {
                target.resolve("release/$n").copyTo(dir.resolve(n))
                dir.resolve(n).setExecutable(true)
            }
        }
    }
}

// The stress client (rust/load's fastrsc-stress), built as the deployment's binaries are, into build/stress/: it runs
// on the box beside the worlds, outside the deployment (gh-check full --fetch rust/build/stress :rust:stressBinary).
val stressDir = layout.buildDirectory.dir("stress")
tasks.register<Exec>("stressBinary") {
    description = "the stress client, built for the box's CPU (-Pfastrsc.deploy.cpu) into build/stress"
    group = "build"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine(listOf("cargo", "build", "--locked", "--profile", "deploy", "-p", "fastrsc-load", "--bin",
        "fastrsc-stress", "--features", "fastrsc-daemon/jemalloc", "--config",
        "target.x86_64-unknown-linux-gnu.rustflags=[\"-C\", \"target-cpu=$deployCpu\", \"-C\", \"force-frame-pointers=yes\"]"))
    environment("JEMALLOC_SYS_WITH_MALLOC_CONF", deployMallocConf)
    inputs.property("cpu", deployCpu)
    inputs.property("mallocConf", deployMallocConf)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.dir(stressDir)
    outputs.cacheIf { true }
    val target = providers.environmentVariable("CARGO_TARGET_DIR")
        .map { File(it) }.getOrElse(rootProject.file("target"))
    val out = stressDir.get().asFile
    val cpu = deployCpu
    doLast {
        out.deleteRecursively()
        out.mkdirs()
        target.resolve("deploy/fastrsc-stress").copyTo(out.resolve("fastrsc-stress"))
        out.resolve("fastrsc-stress").setExecutable(true)
        out.resolve("BUILD").writeText("cpu=$cpu\nprofile=deploy\nallocator=jemalloc\nframe-pointers=yes\n")
    }
}

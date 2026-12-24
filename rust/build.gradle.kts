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

val cargoTest = tasks.register<Exec>("cargoTest") {
    description = "the Rust server's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain, postgresBinaries, ":server:fatJar", ":backbone:fatJar", ":load:fatJar", mariadbBinaries)
    workingDir = projectDir
    // Every test binary runs: one that fails leaves the others' results in the log.
    commandLine(listOf("cargo", "test", "--locked", "--no-fail-fast") + packages)
    val serverJar = project(":server").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
    inputs.file(serverJar).withPropertyName("serverJar").withPathSensitivity(PathSensitivity.NONE)
    environment("FASTRSC_SERVER_JAR", serverJar.get().asFile.absolutePath)
    // The importer's parity test runs the Java importer on the deployment's jar (importer/tests/parity.rs).
    val deploymentJar = project(":backbone").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
    inputs.file(deploymentJar).withPropertyName("deploymentJar").withPathSensitivity(PathSensitivity.NONE)
    environment("FASTRSC_DEPLOYMENT_JAR", deploymentJar.get().asFile.absolutePath)
    // The load tool's parity test runs the Java load tool (load/tests/parity.rs).
    val loadJar = project(":load").tasks.named<Jar>("fatJar").flatMap { it.archiveFile }
    inputs.file(loadJar).withPropertyName("loadJar").withPathSensitivity(PathSensitivity.NONE)
    environment("FASTRSC_LOAD_JAR", loadJar.get().asFile.absolutePath)
    inputs.files(mariadbBinaries).withPropertyName("mariadb").withPathSensitivity(PathSensitivity.RELATIVE)
    environment("FASTRSC_MARIADB_BASE", mariadbBase.get().asFile.absolutePath)
    environment("FASTRSC_JAVA", jdk.get().executablePath.asFile.absolutePath)
    inputs.property("java", jdk.get().metadata.javaRuntimeVersion)
    // The Postgres programs' directory, named by their version's digest.
    inputs.file(postgresBin).withPropertyName("postgresBin").withPathSensitivity(PathSensitivity.NONE)
    doFirst {
        environment("FASTRSC_PG_BIN", postgresBin.readText())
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
    ).withPropertyName("javaModules").withPathSensitivity(PathSensitivity.RELATIVE)
    if (publicMode) {
        environment("FASTRSC_PUBLIC", "true")
    } else {
        dependsOn(":world:dumpImage")
        inputs.dir(golden).withPropertyName("golden").withPathSensitivity(PathSensitivity.RELATIVE)
        environment("FASTRSC_WORLD_GOLDEN", golden.absolutePath)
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

// The deployment's binaries as the box runs them, into build/deployment/: the worlds' process, a world on its own and
// the operator's tools, built with the workspace's `deploy` profile (Cargo.toml: whole-program optimised) for the box's
// CPU, -Pfastrsc.deploy.cpu (rustc's target-cpu, skylake by default: the production host's i5-6600K), `native` for
// this machine's or `x86-64` for any. A binary started on a CPU without what it was built for refuses to start
// (daemon/src/cpu.rs). A deployment's build runs it on the runners (gh-check full --fetch rust/build/deployment
// :rust:deploymentBinaries).
val deployCpu = providers.gradleProperty("fastrsc.deploy.cpu").getOrElse("skylake")
val deploymentDir = layout.buildDirectory.dir("deployment")
val deploymentBins = mapOf(
    "fastrsc-daemon" to listOf(
        "fastrsc-deployment", "fastrsc-server", "fastrsc-client-pointers", "audit-tool", "crash-tool", "inbound-tool",
        "rsa-key-tool", "data-root-tool",
    ),
    "fastrsc-importer" to listOf("fastrsc-import"),
)
tasks.register<Exec>("deploymentBinaries") {
    description = "the deployment's binaries, built for the box's CPU (-Pfastrsc.deploy.cpu) into build/deployment"
    group = "build"
    dependsOn(rustToolchain)
    workingDir = projectDir
    val bins = deploymentBins.flatMap { (p, bs) -> listOf("-p", p) + bs.flatMap { listOf("--bin", it) } }
    // The admin's binaries are behind its features.
    val admin = listOf("-p", "fastrsc-admin", "--features", "fastrsc-admin/api-bin,fastrsc-admin/cli",
        "--bin", "fastrsc-accounts", "--bin", "fastrsc-users", "--bin", "fastrsc-admin-api")
    commandLine(listOf("cargo", "build", "--locked", "--profile", "deploy") + bins + admin +
        listOf("--config", "target.x86_64-unknown-linux-gnu.rustflags=[\"-C\", \"target-cpu=$deployCpu\"]"))
    inputs.property("cpu", deployCpu)
    inputs.files(crates).withPropertyName("crates").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files("../backbone/src/main/resources/fastrsc/backbone/db")
        .withPropertyName("migrations").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.dir(deploymentDir)
    outputs.cacheIf { true }
    val target = providers.environmentVariable("CARGO_TARGET_DIR")
        .map { File(it) }.getOrElse(rootProject.file("target"))
    val out = deploymentDir.get().asFile
    val names = deploymentBins.values.flatten() + listOf("fastrsc-accounts", "fastrsc-users", "fastrsc-admin-api")
    val cpu = deployCpu
    doLast {
        out.deleteRecursively()
        out.mkdirs()
        for (n in names) {
            target.resolve("deploy/$n").copyTo(out.resolve(n))
            out.resolve(n).setExecutable(true)
        }
        out.resolve("BUILD").writeText("cpu=$cpu\nprofile=deploy\n")
    }
}

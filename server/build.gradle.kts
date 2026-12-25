import fastrsc.gradle.TestInputs

plugins {
    `java-library`
    `java-test-fixtures`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation(project(":world"))
    // The live map's audiences, which the JVM's map links are sent (fastrsc.server.net.MapLinks).
    implementation(project(":map"))
    api(project(":prelogin"))
    api(project(":net"))
    // The inbound log's segments on disk (fastrsc.server.ops.InboundLogWriter), loaded only where a world keeps them.
    implementation("com.github.luben:zstd-jni:1.5.6-9")

    // A scripted bot link client (fastrsc.server.net.TestBotLink), for this module's tests and the backbone's.
    testFixturesApi(testFixtures(project(":net")))
    testFixturesImplementation("com.github.luben:zstd-jni:1.5.6-9")
    // MapEndpoint: a JVM endpoint serving map links of worlds a test feeds.
    testFixturesImplementation(project(":map"))
    // TestWorld and TapWorld: a world of the data root's conf with no server around it, owner taps on it.
    testFixturesImplementation(project(":world"))
    testFixturesImplementation(project(":test-inputs"))
    testImplementation(testFixtures(project(":net")))
    testImplementation(project(":authentic-replays"))
    testImplementation(project(":test-inputs"))
    // A world's store is Postgres, the backbone module's: the tests that boot one take it, and an embedded Postgres,
    // from its test fixtures.
    testImplementation(project(":backbone"))
    testImplementation(testFixtures(project(":backbone")))
    // Accounts' constructor names a PGP key type, which a test revoking a session through it compiles against.
    testImplementation("org.bouncycastle:bcpg-jdk18on:1.80.2")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

fun Test.serverTest() {
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("1536m")
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // LiveLoadTest reads the data root (-Pfastrsc.dataRoot=<dir>, the root build), its knobs as
    // -Pfastrsc.load.<name>=<value>; WorldFeedReplayBench its recorded feed, -Pfastrsc.feed.recording=<file>;
    // MapLinkCostBench its rows' flight recordings, -Pfastrsc.map.jfr=<dir>.
    for (key in listOf("fastrsc.load.accounts", "fastrsc.load.seconds", "fastrsc.load.conf", "fastrsc.load.out",
            "fastrsc.feed.recording", "fastrsc.feed.from", "fastrsc.feed.to", "fastrsc.map.jfr")) {
        providers.gradleProperty(key).orNull?.let { systemProperty(key, it) }
    }
    // The reference jar DataRootToolTest reads (-Pserver.referenceJar, buildSrc's TestInputs): its bytes, not its classes,
    // since DataRootTool refuses a jar of another SHA-256. Upstream's server directory, for the sleep words' fonts and
    // lists (-Pserver.upstreamServer).
    TestInputs.declare(this, "server.referenceJar") { withPathSensitivity(PathSensitivity.NONE) }
    TestInputs.declare(this, "server.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
}

tasks.test {
    useJUnitPlatform {
        excludeTags("differential", "soak")
    }
    serverTest()
    // SceneryHooksTest reads every project's main sources, relative to this project's directory: a region's scenery and
    // boundaries change only in SceneryChanges.
    val mainSources = rootProject.allprojects.map { it.projectDir.resolve("src/main/java") }.filter { it.isDirectory }.sorted()
    systemProperty("fastrsc.mainSources", mainSources.joinToString(File.pathSeparator) { it.relativeTo(projectDir).path })
    inputs.files(mainSources).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("mainSources")
    // ActFixtureTest checks Reach against the walker's reach fixture, in its submodule, which a snapshot leaves out
    // (-Pserver.actFixture names another); -Pfastrsc.actFixture=<path> has it write the fixture there instead.
    TestInputs.declare(this, "server.actFixture", rootProject.file("bot-lang-rs/walk/tests/act-fixture.json")) {
        withPathSensitivity(PathSensitivity.NONE)
    }
    providers.gradleProperty("fastrsc.actFixture").orNull?.let {
        systemProperty("fastrsc.actFixture", file(it).absolutePath)
        outputs.upToDateWhen { false }
        outputs.doNotCacheIf("writes the act fixture") { true }
    }
}

// The deliberately long runs, tagged "soak" (LiveLoadTest): `soakTest`, against a data root.
tasks.register<Test>("soakTest") {
    description = "The live load run, on the data root (-Pfastrsc.dataRoot)."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("soak")
    }
    serverTest()
}

// The protocols against the reference jar's own parsers, generator, codec and ciphers, loaded in a class loader of their
// own (-Pserver.referenceJar=<jar>); the authentic recordings' client packets through both parsers (-Preplays.root,
// -Pserver.replays=<how many>); CaptchaDifferentialTest's archived sleep words (-Pserver.sleepwords); upstream's jag
// words (-Pserver.upstreamServer). Each has a default (buildSrc's TestInputs).

val differentialTest = tasks.register<Test>("differentialTest") {
    description = "The 235 protocol against the reference jar's."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("differential")
    }
    maxHeapSize = "1536m"
    jvmArgs("--enable-native-access=ALL-UNNAMED", "-XX:MaxMetaspaceSize=512m")
    TestInputs.declare(this, "server.referenceJar") { withPathSensitivity(PathSensitivity.NONE) }
    // The sample of recordings is spread over the whole directory's listing, so all of it is the input.
    TestInputs.declare(this, "replays.root") { withPathSensitivity(PathSensitivity.RELATIVE) }
    providers.gradleProperty("server.replays").orNull?.let { systemProperty("server.replays", it) }
    TestInputs.declare(this, "server.sleepwords") { withPathSensitivity(PathSensitivity.RELATIVE) }
    TestInputs.declare(this, "server.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
    providers.gradleProperty("server.sleepwords.stride").orNull?.let { systemProperty("server.sleepwords.stride", it) }
    outputs.upToDateWhen { false }
    testLogging {
        showStandardStreams = true
        events("passed", "failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}

// The authentic recordings' client packets and the reference's reading of each, AuthenticRecordingsDifferentialTest's
// sample under its two flag sets, which the Rust server's parser is held to (:rust:authenticTest,
// rust/server/tests/authentic.rs). The file holds real players' chat and names: it stays in build/, its task's output
// is never cached, and the task prints only counts.
tasks.register<JavaExec>("authenticPackets") {
    description = "The authentic recordings' client packets as the reference jar's 235 parser reads them, for the Rust test."
    group = "verification"
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "fastrsc.server.protocol.rev235.AuthenticPackets"
    maxHeapSize = "1536m"
    jvmArgs("--enable-native-access=ALL-UNNAMED", "-XX:MaxMetaspaceSize=512m")
    TestInputs.declare(this, "server.referenceJar") { withPathSensitivity(PathSensitivity.NONE) }
    TestInputs.declare(this, "replays.root") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val replays = providers.gradleProperty("server.replays").orElse("200")
    inputs.property("replays", replays)
    systemProperty("server.replays", replays.get())
    val packets = layout.buildDirectory.file("authentic/client-packets.tsv.gz")
    outputs.file(packets).withPropertyName("packets")
    argumentProviders.add(CommandLineArgumentProvider { listOf(packets.get().asFile.absolutePath) })
}

// The content module and what it needs, which the server finds at boot (action/Content), and the backbone module, whose
// Postgres store a world on its own keeps its characters in (WorldHost.onItsOwn): in the jar, not on the server's compile
// path, since both are built on the server. The importer's source drivers stay out: a world reads no upstream database.
val content: Configuration by configurations.creating {
    isCanBeConsumed = false
    isCanBeResolved = true
}

dependencies {
    content(project(":content"))
    content(project(":backbone")) {
        exclude(group = "org.xerial", module = "sqlite-jdbc")
        exclude(group = "com.mysql", module = "mysql-connector-j")
        exclude(group = "org.bouncycastle")
    }
}

// One jar holding the server, the world module, the content and every dependency: what `rrec verify
// --target` loads in a class loader of its own, and what a live world runs. Scripts run on
// jdk.internal.vm.Continuation: `java -jar` takes the export from the manifest, a host that loads the
// jar needs --add-exports java.base/jdk.internal.vm=ALL-UNNAMED.
val fatJar = tasks.register<Jar>("fatJar") {
    description = "The server with its content and dependencies, for rrec verify and live runs."
    group = "build"
    archiveFileName = "fastrsc-server.jar"
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    from(sourceSets.main.get().output)
    dependsOn(configurations.runtimeClasspath, content)
    from({ (configurations.runtimeClasspath.get() + content).filter { it.name.endsWith(".jar") }.map { zipTree(it) } }) {
        exclude("META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA", "META-INF/MANIFEST.MF", "module-info.class")
    }
    // Multi-Release: the libraries' versioned classes apply, log4j-api's StackWalker caller lookup among
    // them, which a plugin's LogManager.getLogger() needs (Quest.java:12).
    manifest {
        attributes(
            "Main-Class" to "fastrsc.server.Main",
            "Embedded-Contract" to "fastrsc.server.embed.Embedded",
            // Each embedded world keeps its rows on a Postgres server the host starts (Embedded.STORE_PROPERTY).
            "Embedded-Store" to "postgres",
            "Add-Exports" to "java.base/jdk.internal.vm",
            "Multi-Release" to "true",
        )
    }
}

tasks.assemble {
    dependsOn(fatJar)
}

// Each realm's NPC spawns as its worlds place them (NpcSpawnsTool), for web's mapBake: the realms
// -Pfastrsc.mapBake.realms=<key>:<conf>,… names, over the deployment's data root (deploy.dataRoot, buildSrc's TestInputs),
// into build/npc-spawns/<key>.json. With -Pfastrsc.mapBake.tool=rust (as web's mapBake takes it), rust/daemon's
// npc-spawns-tool, built released by cargo, writes the same files on the same arguments.
val spawnsTool = providers.gradleProperty("fastrsc.mapBake.tool").getOrElse("java")
val npcSpawnsArgs = run {
    val dataRoot = TestInputs.path(project, "deploy.dataRoot")
    val realms = providers.gradleProperty("fastrsc.mapBake.realms").getOrElse("")
    val out = layout.buildDirectory.dir("npc-spawns")
    Triple(dataRoot, realms, out)
}
val rustNpcSpawnsTool = rootProject.file(providers.environmentVariable("CARGO_TARGET_DIR").getOrElse("target"))
    .resolve("release/npc-spawns-tool")
val rustNpcSpawnsBuild = tasks.register<Exec>("rustNpcSpawnsTool") {
    description = "rust/daemon's npc-spawns-tool built released by cargo, for -Pfastrsc.mapBake.tool=rust"
    dependsOn(":launcher-rs:rustToolchain")
    workingDir = rootDir
    commandLine("cargo", "build", "--locked", "--release", "-p", "fastrsc-daemon", "--bin", "npc-spawns-tool")
    outputs.file(rustNpcSpawnsTool).withPropertyName("tool")
    outputs.upToDateWhen { false }
}
val npcSpawns = if (spawnsTool == "rust") {
    tasks.register<Exec>("npcSpawns") {
        dependsOn(rustNpcSpawnsBuild)
        executable = rustNpcSpawnsTool.absolutePath
        inputs.file(rustNpcSpawnsTool).withPropertyName("tool").withPathSensitivity(PathSensitivity.NONE)
        inputs.files(listOfNotNull(npcSpawnsArgs.first)).withPropertyName("deploy.dataRoot")
            .withPathSensitivity(PathSensitivity.RELATIVE)
    }
} else {
    tasks.register<JavaExec>("npcSpawns") {
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass = "fastrsc.server.NpcSpawnsTool"
        maxHeapSize = "1g"
        TestInputs.declare(this, "deploy.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    }
}
npcSpawns.configure {
    description = "Each realm's NPC spawns as its worlds place them, for the map bake (-Pfastrsc.mapBake.realms)."
    group = "application"
    val (dataRoot, realms, out) = npcSpawnsArgs
    inputs.property("realms", realms)
    inputs.property("tool", spawnsTool)
    outputs.dir(out).withPropertyName("spawns")
    val args = CommandLineArgumentProvider {
        listOf("--data-root", dataRoot?.absolutePath ?: "", "--out", out.get().asFile.absolutePath) +
            realms.split(',').map { it.trim() }.filter { it.isNotEmpty() }.map { it.replaceFirst(':', '=') }
    }
    when (this) {
        is JavaExec -> argumentProviders.add(args)
        is Exec -> argumentProviders.add(args)
    }
    doFirst {
        check(realms.isNotBlank()) { "no realms: -Pfastrsc.mapBake.realms=<key>:<conf>,…" }
        check(dataRoot != null && dataRoot.isDirectory) { "no deployment data root: -Pdeploy.dataRoot=<dir>" }
    }
}

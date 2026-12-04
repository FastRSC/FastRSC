import fastrsc.gradle.PathProperty

plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation(project(":world"))
    api(project(":prelogin"))
    api(project(":net"))
    // The inbound log's segments on disk (fastrsc.server.ops.InboundLogWriter), loaded only where a world keeps them.
    implementation("com.github.luben:zstd-jni:1.5.6-9")

    testImplementation(testFixtures(project(":net")))
    testImplementation(project(":authentic-replays"))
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

// The reference jar DataRootToolTest and the differential tests read: -Pserver.referenceJar=<jar>, else the corpora's
// embedded jar where it is kept (.pool-ship sends it to a builder); the tests skip only when that default is absent. Its
// bytes, not its classes, since DataRootTool refuses a jar of another SHA-256.
val referenceJar = providers.gradleProperty("server.referenceJar").orNull?.let(::file)
val defaultReferenceJar = file(System.getProperty("user.home") + "/projects/openrsc/fastrsc-corpus/jars/b62470c93.jar")

fun Test.serverTest() {
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("512m")
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // LiveLoadTest runs only against a data root (-Pfastrsc.dataRoot=<dir>, the root build), its knobs as
    // -Pfastrsc.load.<name>=<value>; WorldFeedReplayBench its recorded feed, -Pfastrsc.feed.recording=<file>.
    for (key in listOf("fastrsc.load.accounts", "fastrsc.load.seconds", "fastrsc.load.conf", "fastrsc.load.out",
            "fastrsc.feed.recording", "fastrsc.feed.from", "fastrsc.feed.to")) {
        providers.gradleProperty(key).orNull?.let { systemProperty(key, it) }
    }
    PathProperty.declare(this, "server.referenceJar", referenceJar, defaultReferenceJar) { withPathSensitivity(PathSensitivity.NONE) }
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
}

// The deliberately long runs, tagged "soak" (LiveLoadTest): `soakTest`, against a data root.
tasks.register<Test>("soakTest") {
    description = "The live load run; it needs -Pfastrsc.dataRoot."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("soak")
    }
    serverTest()
}

// The 235 protocol against the reference jar's own parsers, generator, codec and ciphers, loaded in a class loader
// of their own (-Pserver.referenceJar=<jar>); the authentic recordings' client packets through both parsers
// (-Preplays.root, -Pserver.replays=<how many>). A jar or root named and missing fails the task; without one, a
// default that is absent skips the tests that need it.
val replaysRoot = providers.gradleProperty("replays.root").orNull?.let(::file)
// CaptchaDifferentialTest's archived sleep words: -Pserver.sleepwords=<rsc-captcha-archives>/rscplus-replay-sleepwords.
val sleepwords = providers.gradleProperty("server.sleepwords").orNull?.let(::file)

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
    PathProperty.declare(this, "server.referenceJar", referenceJar, defaultReferenceJar) { withPathSensitivity(PathSensitivity.NONE) }
    // The sample of recordings is spread over the whole directory's listing, so all of it is the input.
    PathProperty.declare(this, "replays.root", replaysRoot, file(System.getProperty("user.home") + "/projects/openrsc/authentic-replays")) { withPathSensitivity(PathSensitivity.RELATIVE) }
    providers.gradleProperty("server.replays").orNull?.let { systemProperty("server.replays", it) }
    PathProperty.declare(this, "server.sleepwords", sleepwords, null) { withPathSensitivity(PathSensitivity.RELATIVE) }
    providers.gradleProperty("server.sleepwords.stride").orNull?.let { systemProperty("server.sleepwords.stride", it) }
    outputs.upToDateWhen { false }
    testLogging {
        showStandardStreams = true
        events("passed", "failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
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

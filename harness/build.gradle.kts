import fastrsc.gradle.TestInputs

plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("com.github.luben:zstd-jni:1.5.6-9")
    implementation("tools.jackson.core:jackson-databind:3.1.2")
    // A deployment's replay boots its worlds on an empty database: an embedded Postgres unless one is named.
    implementation(project(":embedded-postgres"))
    implementation("org.postgresql:postgresql:42.7.10")
    runtimeOnly("org.slf4j:slf4j-nop:2.0.17")

    // The deployment test's clients build their login and chat bytes with the server's own RSA and chat cipher;
    // ExtraDrawTest runs the server's NPC phase on a world the data root's conf builds.
    testImplementation(project(":server"))
    testImplementation(project(":world"))
    testImplementation(project(":test-inputs"))

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

application {
    mainClass = "fastrsc.harness.cli.Rrec"
    applicationName = "rrec"
    // Every replay loads a whole server in a class loader of its own; fastrsc's scripts run on
    // jdk.internal.vm.Continuation, which the target's unnamed module needs exported, and a target's
    // close lists the JVM's virtual threads through jdk.internal.vm's thread containers.
    // A reference's plugin threads take the default stack size, and a dialogue that calls itself on every answer runs
    // out of the default 1 MB at a depth set by frame sizes and JIT state: a replay must not run out where its
    // recording did not (record/replay §10.4, stack-overflow). 64 MB is far deeper than any recording goes; a stack
    // is reserved, not committed, until used.
    applicationDefaultJvmArgs = listOf("-XX:MaxMetaspaceSize=2g", "-Xss64m", "--enable-native-access=ALL-UNNAMED",
        "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
}

// rrec-host, beside rrec in the distribution: a contract jar's server as a process of its own (ProcessHost), on the
// JVM options a replay in rrec's own JVM runs on.
val hostStartScripts = tasks.register<CreateStartScripts>("hostStartScripts") {
    mainClass = "fastrsc.harness.replay.ProcessHost"
    applicationName = "rrec-host"
    outputDir = layout.buildDirectory.dir("host-scripts").get().asFile
    classpath = tasks.startScripts.get().classpath
    defaultJvmOpts = application.applicationDefaultJvmArgs
}

distributions {
    main {
        contents {
            from(hostStartScripts) {
                into("bin")
            }
        }
    }
}

// What hostedFleetTest runs: the hosted engine's process, and the radium realm's walker files and placement from the
// bake. -Pfastrsc.hostedNav=<dir> (radium/walk, cut, edges, sites in it) and -Pfastrsc.hostedPlacement=<dir>
// (radium.tsv in it) name files already made instead.
val hostedEngineScope = configurations.dependencyScope("hostedEngine")
val hostedEngineFiles = configurations.resolvable("hostedEngineFiles") { extendsFrom(hostedEngineScope.get()) }
// And the bot-lang compiler, which compiles the program a hosted bot's row holds, as the website's assign does.
val botCompilerScope = configurations.dependencyScope("botCompiler")
val botCompilerFiles = configurations.resolvable("botCompilerFiles") { extendsFrom(botCompilerScope.get()) }
val hostedNavScope = configurations.dependencyScope("hostedNav")
val hostedNavFiles = configurations.resolvable("hostedNavFiles") { extendsFrom(hostedNavScope.get()) }
val hostedPlacementScope = configurations.dependencyScope("hostedPlacement")
val hostedPlacementFiles = configurations.resolvable("hostedPlacementFiles") { extendsFrom(hostedPlacementScope.get()) }
dependencies {
    "hostedEngine"(project(":bot-lang-rs", "hostedEngine"))
    "botCompiler"(project(":bot-lang-rs", "botCompiler"))
    if (!providers.gradleProperty("fastrsc.hostedNav").isPresent) {
        "hostedNav"(project(":realm-bake", "labNav"))
    }
    if (!providers.gradleProperty("fastrsc.hostedPlacement").isPresent) {
        "hostedPlacement"(project(":realm-bake", "rulerWorld"))
    }
}

fun Test.deploymentTest() {
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("1536m")
    jvmArgs("--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-XX:MaxMetaspaceSize=1g")
    // The deployment tests read the data root (-Pfastrsc.dataRoot, the root build) and run a deployment's jar: the one
    // -Pfastrsc.deploymentJar=<jar> names, else :backbone:fatJar's, built first. The heap (-Pfastrsc.testHeap) holds two
    // worlds per replay. The jar's classes are the input. In a run that also builds a named one, the tests start after
    // it, which is also what Gradle's check of a task reading another's output asks, and only then is its presence checked.
    mustRunAfter(":backbone:fatJar")
    if (!providers.gradleProperty("fastrsc.deploymentJar").isPresent) {
        dependsOn(":backbone:fatJar")
    }
    TestInputs.declare(this, "fastrsc.deploymentJar", rootDir.resolve("backbone/build/libs/fastrsc-deployment.jar")) {
        withNormalizer(ClasspathNormalizer::class)
    }
    providers.gradleProperty("fastrsc.deployment.keep").orNull?.let { systemProperty("fastrsc.deployment.keep", it) }
    // InboundLogSizingTest reads the recordings under -Pfastrsc.sizingCorpus=<dir>, and runs only with it.
    providers.gradleProperty("fastrsc.sizingCorpus").orNull?.let { systemProperty("fastrsc.sizingCorpus", it) }
    // BotZstdBench carries the recordings under -Pfastrsc.botZstdCorpus=<dir> as bot links, BrowserDeflateBench each of
    // their connections as a browser link; each runs only with it.
    providers.gradleProperty("fastrsc.botZstdCorpus").orNull?.let { systemProperty("fastrsc.botZstdCorpus", it) }
    // The corpora's contents are no input, and the benches measure the machine: never from the build cache with either.
    val corpus = providers.gradleProperty("fastrsc.sizingCorpus").isPresent ||
        providers.gradleProperty("fastrsc.botZstdCorpus").isPresent
    outputs.doNotCacheIf("reads a corpus by its path, or measures") { corpus }
}

// The hosted fleet's run (HostedFleetTest, tagged "hosted-fleet") is left out of `test`: `hostedFleetTest` runs it, with
// the hosted engine built and the realm's files baked. Part of check.
tasks.test {
    useJUnitPlatform {
        excludeTags("hosted-fleet")
    }
    deploymentTest()
}

val hostedFleetTest = tasks.register<Test>("hostedFleetTest") {
    description = "Hosted bots running the lab's shipped scripts on a deployment's world, through the hosted engine."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("hosted-fleet")
    }
    deploymentTest()
    // The most its processes hold at once (tools/checks/shard.gradle's slots): its JVM, and the hosted engine's beside
    // it, 2.1 GB while it bakes Radium's table planner's files (its first run of these walker files), 1.4 GB loaded.
    extensions.extraProperties["checks.memory"] = 4096L
    val engine: FileCollection = hostedEngineFiles.get()
    inputs.files(engine).withPropertyName("hostedEngine").withPathSensitivity(PathSensitivity.NONE)
    val compiler: FileCollection = botCompilerFiles.get()
    inputs.files(compiler).withPropertyName("botCompiler").withPathSensitivity(PathSensitivity.NONE)
    val nav = providers.gradleProperty("fastrsc.hostedNav")
    val placement = providers.gradleProperty("fastrsc.hostedPlacement")
    val navFiles: FileCollection = if (nav.isPresent) files(nav.get()) else hostedNavFiles.get()
    val placementFiles: FileCollection = if (placement.isPresent) files(placement.get()) else hostedPlacementFiles.get()
    inputs.files(navFiles).withPropertyName("hostedNav").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(placementFiles).withPropertyName("hostedPlacement").withPathSensitivity(PathSensitivity.RELATIVE)
    // The engine's table planner's files (fastrsc-hosted --tables), baked there by its first run of these walker files
    // and kept for the next.
    val tables = layout.buildDirectory.dir("hosted-tables")
    val defs = rootDir.resolve("web/frontend/src/lab/bots/gamedata/defs.ts")
    val scripts = rootDir.resolve("web/frontend/src/lab/bots/scripts")
    inputs.files(defs, scripts).withPropertyName("lab").withPathSensitivity(PathSensitivity.RELATIVE)
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf(
            "-Dfastrsc.hostedEngine=" + engine.singleFile.resolve("fastrsc-hosted").path,
            "-Dfastrsc.botCompiler=" + compiler.singleFile.resolve("bot-lang-compile").path,
            "-Dfastrsc.hostedNav=" + navFiles.singleFile.path,
            "-Dfastrsc.hostedPlacement=" + placementFiles.singleFile.path,
            "-Dfastrsc.hostedTables=" + tables.get().asFile.path,
            "-Dfastrsc.labDefs=" + defs.path,
            "-Dfastrsc.labScripts=" + scripts.path,
        )
    })
    for (key in listOf("fastrsc.hostedFleet.bots", "fastrsc.hostedFleet.ticks", "fastrsc.hostedFleet.threads")) {
        providers.gradleProperty(key).orNull?.let { systemProperty(key, it) }
    }
}

tasks.check {
    dependsOn(hostedFleetTest)
}

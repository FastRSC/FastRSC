import fastrsc.gradle.TestInputs

plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

// ShapeProcessor, which writes each @Shaped package's record shapes as the module compiles.
val processor = sourceSets.create("processor")

dependencies {
    annotationProcessor(processor.output)
    // The versions upstream's server/lib holds, so the data files parse with the same quirks.
    implementation("org.json:json:20190722")
    implementation("org.apache.commons:commons-compress:1.18")

    testImplementation(project(":harness"))
    testImplementation(project(":test-inputs"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

tasks.test {
    useJUnitPlatform {
        excludeTags("differential")
    }
    maxHeapSize = "512m"
    // BotDefsTest: each realm's defs, from upstream's defs and the realms' confs, against the bot language's.
    TestInputs.declare(this, "world.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
    inputs.files(rootDir.resolve("deploy/radium.conf"), rootDir.resolve("deploy/kimchi.conf"))
        .withPropertyName("realmConfs").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(rootDir.resolve("web/frontend/src/lab/bots/gamedata/realms.json"))
        .withPropertyName("botDefs").withPathSensitivity(PathSensitivity.RELATIVE)
}

// A JVM that boots the reference: one at a time, since the box's memory is shared. The reference jar and upstream's server
// directory it compares against (-Pworld.referenceJar, -Pworld.upstreamServer, buildSrc's TestInputs): the jar by its
// bytes, the server directory by its files' paths inside it.
fun <T> T.bootsReference() where T : Task, T : JavaForkOptions {
    maxHeapSize = "1536m"
    // A target's close lists the JVM's virtual threads through jdk.internal.vm's thread containers (harness TargetServer).
    jvmArgs("--enable-native-access=ALL-UNNAMED", "-XX:MaxMetaspaceSize=512m", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
    TestInputs.declare(this, "world.referenceJar") { withPathSensitivity(PathSensitivity.NONE) }
    TestInputs.declare(this, "world.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
    systemProperty("world.dataRoot", layout.buildDirectory.dir("reference-data").get().asFile.absolutePath)
    systemProperty("world.logDir", layout.buildDirectory.dir("reference-logs").get().asFile.absolutePath)
}

val differentialTest = tasks.register<Test>("differentialTest") {
    description = "fastrsc's world image against the reference's loaded world, one JVM per world config."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("differential")
    }
    forkEvery = 1
    maxParallelForks = 1
    bootsReference()
    outputs.upToDateWhen { false }
    testLogging {
        showStandardStreams = true
        events("passed", "failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}

// Rewrites the committed quest-plugin table from the reference (QuestExtract). The build itself only
// reads the table, so it never needs the reference jar.
tasks.register<JavaExec>("extractQuests") {
    description = "The reference's quest plugins, in load order, into src/main/resources."
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "fastrsc.world.reference.QuestExtract"
    bootsReference()
    args(layout.projectDirectory.file("src/main/resources/fastrsc/world/quests/quest-plugins.tsv").asFile.absolutePath)
}

// Rewrites the committed drop-table resource from the reference (DropsExtract), booting it once per
// pair of the settings NpcDrops reads. The build itself only reads the resource.
tasks.register<JavaExec>("extractDrops") {
    description = "The reference's NPC drop tables into src/main/resources."
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "fastrsc.world.reference.DropsExtract"
    bootsReference()
    args(layout.projectDirectory.file("src/main/resources/fastrsc/world/drops/npc-drops.tsv").asFile.absolutePath)
}

// Each realm's world image as text (ImageDump), which the Rust port's loaders are held to: rust/world/tests/golden.rs
// compares its own dump with these, by the hashes it has committed. The dumps are a function of the classpath and the
// two inputs, so the build cache keeps them: the folder is named relative to the task's working folder, the project's.
tasks.register<JavaExec>("dumpImage") {
    description = "Each realm's world image as text, in build/world-golden, for the Rust port's golden test."
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "fastrsc.world.golden.ImageDump"
    maxHeapSize = "1g"
    TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    TestInputs.declare(this, "world.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
    outputs.dir(layout.buildDirectory.dir("world-golden")).withPropertyName("dumps")
    outputs.cacheIf { true }
    args("build/world-golden")
}

// Rewrites the vectors the Rust port's readers are held to (Vectors): what org.json, commons-compress's bzip2 and
// java.util.zip make of texts and streams, whole and damaged.
tasks.register<JavaExec>("rustVectors") {
    description = "What the libraries the loaders read with make of texts and streams, into rust/world/tests/vectors."
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "fastrsc.world.golden.Vectors"
    args(rootDir.resolve("rust/world/tests/vectors").absolutePath)
}

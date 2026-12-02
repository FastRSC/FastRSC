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
    // The versions upstream's server/lib holds, so the data files parse with the same quirks.
    implementation("org.json:json:20190722")
    implementation("org.apache.commons:commons-compress:1.18")

    testImplementation(project(":harness"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

// The reference jar and upstream's server directory the differential tests compare against. Without
// them the differential tests are skipped.
val referenceJar = providers.gradleProperty("world.referenceJar").orNull?.let(::file)
val upstreamServer = providers.gradleProperty("world.upstreamServer").orNull?.let(::file)

tasks.test {
    useJUnitPlatform {
        excludeTags("differential")
    }
    maxHeapSize = "512m"
}

// A JVM that boots the reference: one at a time, since the box's memory is shared. The jar by its bytes, the
// server directory by its files' paths inside it (buildSrc's PathProperty).
fun <T> T.bootsReference() where T : Task, T : JavaForkOptions {
    maxHeapSize = "1536m"
    jvmArgs("--enable-native-access=ALL-UNNAMED", "-XX:MaxMetaspaceSize=512m")
    PathProperty.declare(this, "world.referenceJar", referenceJar, null) { withPathSensitivity(PathSensitivity.NONE) }
    PathProperty.declare(this, "world.upstreamServer", upstreamServer,
        file(System.getProperty("user.home") + "/projects/openrsc/openrsc-upstream/server")) { withPathSensitivity(PathSensitivity.RELATIVE) }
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

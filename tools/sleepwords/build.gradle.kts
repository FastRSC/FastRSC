import fastrsc.gradle.TestInputs
import org.gradle.api.tasks.options.Option

plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // Upstream's conversion of a picture into the authentic client's run-length image (Captcha.runLength), its loader, the
    // sleep image's format (SleepImage) and the strategies the bake draws with.
    implementation(project(":server"))
    // ConfigException, which a word list that is not one is refused with.
    implementation(project(":world"))

    testImplementation(project(":test-inputs"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

// ./gradlew :sleepwords:run --args="<rsc-captcha-archives>/rscplus-replay-sleepwords <data root>"
application {
    mainClass = "fastrsc.tools.sleepwords.SleepwordPictures"
    applicationName = "sleepword-pictures"
    applicationDefaultJvmArgs = listOf("-Djava.awt.headless=true")
}

// ./gradlew :sleepwords:bake --args="bake <data root> <out> --strategy plain --seed <n> [--words <file>] [--variants <n>]"
// runs rust/daemon's sleepword-bake, built released by cargo, which bakes the same bytes on the same arguments (its
// arguments split at spaces); -Pfastrsc.sleepwords.tool=java runs the JVM's SleepwordBake.
val sleepwordsTool = providers.gradleProperty("fastrsc.sleepwords.tool").getOrElse("rust")
require(sleepwordsTool == "java" || sleepwordsTool == "rust") {
    "-Pfastrsc.sleepwords.tool is java or rust, not $sleepwordsTool"
}

abstract class ToolExec : Exec() {
    @get:Input
    @get:Optional
    @get:Option(option = "args", description = "The tool's arguments, separated by spaces.")
    abstract val toolArgs: Property<String>
}

if (sleepwordsTool == "rust") {
    val rustBake = rootProject.file(providers.environmentVariable("CARGO_TARGET_DIR").getOrElse("target"))
        .resolve("release/sleepword-bake")
    val rustBakeBuild = tasks.register<Exec>("rustSleepwordBake") {
        description = "rust/daemon's sleepword-bake built released by cargo, for -Pfastrsc.sleepwords.tool=rust"
        dependsOn(":launcher-rs:rustToolchain")
        workingDir = rootDir
        commandLine("cargo", "build", "--locked", "--release", "-p", "fastrsc-daemon", "--bin", "sleepword-bake")
        outputs.file(rustBake).withPropertyName("tool")
        outputs.upToDateWhen { false }
    }
    tasks.register<ToolExec>("bake") {
        description = "Bakes a set of prerendered sleep words (rust/daemon's sleepword-bake)."
        dependsOn(rustBakeBuild)
        executable = rustBake.absolutePath
        argumentProviders.add(CommandLineArgumentProvider {
            toolArgs.getOrElse("").split(' ').filter { it.isNotEmpty() }
        })
    }
} else {
    tasks.register<JavaExec>("bake") {
        description = "Bakes a set of prerendered sleep words (SleepwordBake)."
        classpath = sourceSets["main"].runtimeClasspath
        mainClass = "fastrsc.tools.sleepwords.SleepwordBake"
        jvmArgs("-Djava.awt.headless=true")
    }
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
    // The archive itself, for the proof over every file (-Psleepwords.archive=<rsc-captcha-archives>/rscplus-replay-sleepwords);
    // upstream's server directory, for its font (-Psleepwords.upstreamServer); the bot's bundled dictionary of the
    // archive's pictures (-Psleepwords.botDictionary). Each has a default (buildSrc's TestInputs).
    TestInputs.declare(this, "sleepwords.archive") { withPathSensitivity(PathSensitivity.RELATIVE) }
    TestInputs.declare(this, "sleepwords.upstreamServer") { withPathSensitivity(PathSensitivity.RELATIVE) }
    TestInputs.declare(this, "sleepwords.botDictionary") { withPathSensitivity(PathSensitivity.NONE) }
    providers.gradleProperty("sleepwords.out").orNull?.let { systemProperty("sleepwords.out", it) }
    testLogging {
        showStandardStreams = true
    }
}

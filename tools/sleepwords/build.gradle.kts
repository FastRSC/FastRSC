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
tasks.register<JavaExec>("bake") {
    description = "Bakes a set of prerendered sleep words (SleepwordBake)."
    classpath = sourceSets["main"].runtimeClasspath
    mainClass = "fastrsc.tools.sleepwords.SleepwordBake"
    jvmArgs("-Djava.awt.headless=true")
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

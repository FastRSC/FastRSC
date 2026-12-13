plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // The world booted on its own, in lockstep, its clients the tool (Sandbox).
    implementation(project(":sandbox"))
    implementation(project(":server"))

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

// ./gradlew :walk-lockstep:run --args="<data root> <conf> <realm>.stretches.tsv <out dir> [--sample <n>] [--set <key>=<value>]..."
application {
    mainClass = "fastrsc.tools.walklockstep.WalkLockstep"
    applicationName = "walk-lockstep"
    // The content's scripts run on the JDK's continuations. One realm a JVM: a JVM holds one skill table.
    applicationDefaultJvmArgs = listOf("-Xmx3g", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED",
        "--enable-native-access=ALL-UNNAMED", "-Duser.timezone=UTC")
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "256m"
}

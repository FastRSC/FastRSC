// The embedded Postgres (zonky's binaries), and the port each one the tests and the replays start takes: one no other
// JVM on the machine is given while it runs (PostgresPort, HeldPort), as are the ports of the tests' worlds.
plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    api("io.zonky.test:embedded-postgres:2.2.2")
    api(platform("io.zonky.test.postgres:embedded-postgres-binaries-bom:19.0.0"))
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-amd64")
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-arm64v8")
    implementation("org.postgresql:postgresql:42.7.10")

    testRuntimeOnly("org.slf4j:slf4j-nop:2.0.17")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

tasks.test {
    useJUnitPlatform()
}

// For a test that is no JVM and starts its own server (rust's): the programs unpacked on this machine, their directory
// written to build/postgres-bin.txt.
tasks.register<JavaExec>("binaries") {
    description = "the embedded Postgres's programs unpacked on this machine, their directory in build/postgres-bin.txt"
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "fastrsc.embeddedpg.Binaries"
    javaLauncher = javaToolchains.launcherFor(java.toolchain)
    args(layout.buildDirectory.file("postgres-bin.txt").get().asFile.absolutePath)
    outputs.upToDateWhen { false }
}

// The connection layer the server and the launcher share (docs/protocol-layer.md, docs/launcher-tunnel.md §4): accepting
// on a port, the TCP and WebSocket wires, each connection's frames read in order and its bytes written in order through a
// bounded queue, a close after the writes or at once. Nothing of a world's: :prelogin's frame reader and ISAAC alone, and
// Java 26, which the launcher runs on.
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
    api(project(":prelogin"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 26
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
}

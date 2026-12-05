import fastrsc.gradle.TestInputs

plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

// The codemod's output (tools/content-tools, `port`; ported.txt lists the files), edited since: each behaviour change is a
// design §2 deviation, marked and listed in docs/content-port.md §5.6, which HandEditsTest checks.
dependencies {
    api(project(":content-api"))
    // Dummy.java imports com.google.inject.spi.Message and never uses it. server/lib holds a 5.0.2
    // build that Maven Central lacks; the import resolves the same in 5.0.1.
    compileOnly("com.google.inject:guice:5.0.1")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testImplementation(project(":test-inputs"))
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

val continuations = listOf("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")

// Upstream's code as it is: its warnings are upstream's.
tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-nowarn", "-Xlint:none", "-Xmaxerrs", "2000") + continuations)
}

tasks.test {
    useJUnitPlatform()
    // HandEditsTest reads the plugin sources and the table of their hand edits.
    systemProperty("content.plugins", file("src/main/java/fastrsc/content/plugins").path)
    inputs.dir("src/main/java/fastrsc/content/plugins")
    TestInputs.declare(this, "fastrsc.docs", rootProject.file("docs")) { withPathSensitivity(PathSensitivity.RELATIVE) }
}

import fastrsc.gradle.TestInputs

plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

// Hand-written facade and runtime in src/main/java; the core files the codemod takes over whole (ids,
// enums, the trigger interfaces) in src/generated/java, never edited by hand.
sourceSets {
    main {
        java.srcDir("src/generated/java")
    }
}

dependencies {
    // The engine's model, wire records and keyed streams; the world image's definitions and config.
    api(project(":server"))
    api(project(":world"))
    // Libraries upstream's plugins and core signatures use directly, at server/lib's versions.
    api("org.apache.logging.log4j:log4j-api:2.17.0")
    api("commons-lang:commons-lang:2.6")
    api("org.apache.commons:commons-lang3:3.12.0")
    api("com.google.guava:guava:30.1.1-jre")
    // CombatOdysseyData reads its JSON with org.json, as upstream does.
    api("org.json:json:20190722")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
    // The tests that boot a live world with its content: the content on the class path, where the server finds it
    // (action/Content), and a Postgres for the world's characters from the backbone's test fixtures.
    testRuntimeOnly(project(":content"))
    testImplementation(project(":backbone"))
    testImplementation(testFixtures(project(":backbone")))
    testImplementation(project(":test-inputs"))
    // A map link's play of a world with its content (MapPlayContentLiveTest).
    testImplementation(testFixtures(project(":server")))
    testImplementation(project(":map"))
}

// Scripts run on jdk.internal.vm.Continuation (design §5).
val continuations = listOf("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all,-serial,-processing,-options,-deprecation,-removal,-unchecked,-rawtypes,-static,-cast,-fallthrough,-overrides,-varargs,-this-escape,-dep-ann") + continuations)
}

// The tests on a Cabbage world, tagged "cabbage", in a JVM of their own: Skill holds one world's skill table per JVM,
// and Cabbage's has skills Uranium's has not. They run after the module's other tests, in `check` (and so `build`), not
// behind every run of `test`: a run of one class (--tests) leaves them out.
val cabbageTest = tasks.register<Test>("cabbageTest") {
    description = "The content tests on a Cabbage world."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("cabbage")
    }
    maxHeapSize = "1024m"
    jvmArgs(continuations + listOf("--enable-native-access=ALL-UNNAMED"))
    testLogging {
        events("passed", "failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}

tasks.test {
    useJUnitPlatform {
        excludeTags("cabbage")
    }
    maxHeapSize = "1024m"
    jvmArgs(continuations + listOf("--enable-native-access=ALL-UNNAMED"))
    // The live-world tests read the data root, -Pfastrsc.dataRoot=<dir> (the root build).
    testLogging {
        events("passed", "failed", "skipped")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
    // The reference jar whose data root PluginOrderTest's command-order table was made on (-Pcontent.referenceJar,
    // buildSrc's TestInputs): its bytes, not its classes.
    TestInputs.declare(this, "content.referenceJar") { withPathSensitivity(PathSensitivity.NONE) }
}
cabbageTest.configure { mustRunAfter(tasks.test) }
tasks.check { dependsOn(cabbageTest) }

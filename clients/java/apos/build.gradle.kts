// APOS (clients/apos, read in place): the bot, bot.jar, and its scripts, as its own ant build (build.xml) makes them,
// from Java 8 sources. `dist` lays out build/apos as the bot runs from: bot.jar beside lib/, the compiled scripts in
// script/out, their sources in examples/, and the ids, assets and accounts it reads; `java -jar bot.jar` there.
//
// Jagex's client (lib/rsclassic.jar) is an applet, and Java 26 has no java.applet: bot.jar and rsclassic.jar as `dist`
// lays them out name fastrsc.applet in its place (src/applet, the same API on a Panel), rewritten by src/remap's
// RemapApplet, so APOS runs on any Java from 8, 27 among them. Nothing in clients/apos changes for it.
//
// RemapApplet also takes the password box off the client's login screen, which logs in with the account's password
// instead, and has the login panel's draw call APOS's LoginWorlds, the Worlds button's list (docs/launcher-tunnel.md §8).
plugins {
    java
}

val apos = layout.projectDirectory.dir("../../apos")
val rsclassic = files(apos.file("lib/rsclassic.jar"))

sourceSets {
    main {
        java.setSrcDirs(listOf(apos.dir("client/src/main/java")))
        resources.setSrcDirs(emptyList<Any>())
    }
    main {
        java.srcDir("src/applet/java")
    }
    create("remap") {
        java.setSrcDirs(listOf("src/remap/java"))
        resources.setSrcDirs(emptyList<Any>())
    }
    create("scripts") {
        java.setSrcDirs(listOf(apos.dir("script/src/main/java")))
        resources.setSrcDirs(emptyList<Any>())
        compileClasspath += sourceSets.main.get().output + rsclassic
    }
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 8
}

dependencies {
    compileOnly(rsclassic)
    "remapImplementation"("org.ow2.asm:asm-commons:9.8")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.named<JavaCompile>("compileRemapJava") {
    options.release = 17
}

tasks.named<JavaCompile>("compileTestJava") {
    options.release = 17
}

tasks.jar {
    archiveFileName = "bot.jar"
    manifest {
        attributes("Main-Class" to "ClientInit", "Class-Path" to "lib/rsclassic.jar")
    }
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}

/** RemapApplet's arguments, its jar in and its jar out: the jar in keyed on its content alone, not where it is. */
abstract class RemapFiles : CommandLineArgumentProvider {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val input: RegularFileProperty

    @get:OutputFile
    abstract val output: RegularFileProperty

    override fun asArguments() = listOf(input.get().asFile.path, output.get().asFile.path)
}

// A jar off java.applet: `RemapApplet <in> <out>` on this build's Java. Restored from the build cache when the jar in
// and RemapApplet's classes are the same: it reads nothing else, and keeps each entry's time from the jar in.
fun remap(name: String, input: Provider<RegularFile>, output: String) = tasks.register<JavaExec>(name) {
    description = "$output with fastrsc.applet in place of java.applet."
    classpath = sourceSets["remap"].runtimeClasspath
    mainClass = "fastrsc.applet.RemapApplet"
    argumentProviders.add(objects.newInstance<RemapFiles>().apply {
        this.input = input
        this.output = layout.buildDirectory.file("remapped/$output")
    })
    outputs.cacheIf { true }
}

val remapBot = remap("remapBot", tasks.jar.flatMap { it.archiveFile }, "bot.jar")
val remapRsclassic = remap("remapRsclassic", provider { layout.projectDirectory.file("../../apos/lib/rsclassic.jar") }, "lib/rsclassic.jar")

val dist = tasks.register<Sync>("dist") {
    description = "APOS as it runs: build/apos."
    group = "build"
    into(layout.buildDirectory.dir("apos"))
    from(remapBot)
    from(remapRsclassic) { into("lib") }
    from(apos) {
        include("lib/**", "ids/**", "assets/**", "accounts/**")
        exclude("lib/rsclassic.jar")
    }
    from(sourceSets["scripts"].output.classesDirs) { into("script/out") }
    // The stock scripts' sources, which the launcher lays out in the user's folder as examples/.
    from(apos.dir("script/src/main/java")) { into("examples") }
}

tasks.assemble { dependsOn(dist) }

// The tests run APOS as `dist` lays it out, bot.jar in place of the classes, so that it finds its install (bot.jar's
// folder) and compiles a user's scripts against it; the user's folder the task's own.
tasks.test {
    useJUnitPlatform()
    val apos = layout.buildDirectory.dir("apos")
    dependsOn(dist)
    classpath = files(apos.map { it.file("bot.jar") }, apos.map { it.file("lib/rsclassic.jar") }) +
        sourceSets.test.get().output + configurations.testRuntimeClasspath.get()
    systemProperty("fastrsc.folder", temporaryDir.resolve("user").absolutePath)
}

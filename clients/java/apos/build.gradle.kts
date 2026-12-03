// APOS (clients/apos, read in place): the bot, bot.jar, and its scripts, as its own ant build (build.xml) makes them,
// from Java 8 sources. `dist` lays out build/apos as the bot runs from: bot.jar beside lib/, the compiled scripts in
// script/out, their sources in examples/, and the ids, assets and accounts it reads; `java -jar bot.jar` there.
//
// Jagex's client (lib/rsclassic.jar) is an applet, and Java 26 has no java.applet: bot.jar and rsclassic.jar as `dist`
// lays them out name fastrsc.applet in its place (src/applet, the same API on a Panel), rewritten by src/remap's
// RemapApplet, so APOS runs on any Java from 8, 27 among them. Nothing in clients/apos changes for it.
//
// For the launcher (docs/launcher.md §9), RemapApplet also turns the game's `new Socket(InetAddress, int)` in Jagex's
// client into APOS's LauncherLogin.socket, which opens a ws:// or wss:// address through the desktop client's
// WebSocketSocket (clients/openrsc/PC_Client, built here for Java 11, the release java.net.http needs, into bot.jar).
// It also takes the password box off the client's login screen, which logs in with the launcher's token instead.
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
    create("net") {
        java.setSrcDirs(listOf(layout.projectDirectory.dir("../../openrsc/PC_Client/src")))
        java.include("orsc/net/WebSocketSocket.java")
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
}

tasks.named<JavaCompile>("compileRemapJava") {
    options.release = 17
}

tasks.named<JavaCompile>("compileNetJava") {
    options.release = 11
}

tasks.jar {
    archiveFileName = "bot.jar"
    from(sourceSets["net"].output)
    manifest {
        attributes("Main-Class" to "ClientInit", "Class-Path" to "lib/rsclassic.jar")
    }
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}

// A jar off java.applet: `RemapApplet <in> <out>` on this build's Java.
fun remap(name: String, input: Provider<RegularFile>, output: String) = tasks.register<JavaExec>(name) {
    description = "$output with fastrsc.applet in place of java.applet."
    classpath = sourceSets["remap"].runtimeClasspath
    mainClass = "fastrsc.applet.RemapApplet"
    val out = layout.buildDirectory.file("remapped/$output")
    inputs.file(input)
    outputs.file(out)
    argumentProviders.add(CommandLineArgumentProvider { listOf(input.get().asFile.path, out.get().asFile.path) })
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

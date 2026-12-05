// IdleRSC (clients/idlersc) builds with its own Gradle build, under its own wrapper's Gradle (8.14), which runs on
// Java 17 to 24, not on this build's 27: `:clients:idlersc:idlersc` runs its `assemble` on a Java 21 toolchain, apart
// from this build's own `assemble`, as it needs that Java and the network. Its bot is clients/idlersc/app/build/libs/app.jar. Without its Spotless tasks: its compile would otherwise reformat the vendored
// sources in place (spotlessApply), and Spotless fails on Java 21 there. `:clients:idlersc:dist` zips it as the
// release's asset, build/dist/client-idlersc.zip: IdleRSC.jar, as upstream names it, beside its licence and examples/,
// the stock scripts' sources.
plugins {
    `java-base`
}

val idlersc = layout.projectDirectory.dir("../../idlersc")
val java21 = javaToolchains.launcherFor { languageVersion = JavaLanguageVersion.of(21) }
    .map { it.metadata.installationPath.asFile.path }

val idlerscBuild = tasks.register<Exec>("idlersc") {
    description = "IdleRSC's own `gradlew assemble`, in clients/idlersc."
    group = "build"
    workingDir(idlersc)
    commandLine("./gradlew", "--no-daemon", "--quiet", "assemble", "-x", "test", "-x", "spotlessApply", "-x", "spotlessCheck")
    // Looked up as the task runs, so a build without a Java 21 fails only when it builds IdleRSC.
    val javaHome = java21
    doFirst { environment("JAVA_HOME", javaHome.get()) }
}

tasks.register<Zip>("dist") {
    description = "IdleRSC as the launcher installs it: build/dist/client-idlersc.zip."
    group = "build"
    dependsOn(idlerscBuild)
    archiveFileName = "client-idlersc.zip"
    destinationDirectory = layout.buildDirectory.dir("dist")
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
    from(idlersc.file("app/build/libs/app.jar")) { rename { "IdleRSC.jar" } }
    from(idlersc.file("LICENSE"))
    // The stock scripts' sources (the jar holds them compiled), which the launcher lays out in the user's folder as
    // examples/.
    from(idlersc.dir("app/src/main/java")) {
        include("scripting/**")
        into("examples")
    }
}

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

val java21Version = javaToolchains.launcherFor { languageVersion = JavaLanguageVersion.of(21) }
    .map { "${it.metadata.vendor} ${it.metadata.javaRuntimeVersion}" }

/** What a git command prints in clients/idlersc, as IdleRSC's git-metadata.gradle reads it for its jar's manifest. */
fun git(vararg args: String) = providers.exec {
    workingDir(idlersc)
    commandLine("git", *args)
}.standardOutput.asText.map { it.trim() }

val idlerscBuild = tasks.register<Exec>("idlersc") {
    description = "IdleRSC's own `gradlew assemble`, in clients/idlersc."
    group = "build"
    workingDir(idlersc)
    // Every dependency it resolves is checked against its gradle/verification-metadata.xml. With
    // -Pidlersc.writeVerificationMetadata (and --rerun) that file is written afresh from what it resolves, after a change
    // of its dependencies (Gradle's --write-verification-metadata sha256).
    val write = if (providers.gradleProperty("idlersc.writeVerificationMetadata").isPresent)
        listOf("--write-verification-metadata", "sha256") else emptyList()
    commandLine(listOf("./gradlew", "--no-daemon", "--quiet") + write +
        listOf("assemble", "-x", "test", "-x", "spotlessApply", "-x", "spotlessCheck"))
    // Looked up as the task runs, so a build without a Java 21 fails only when it builds IdleRSC.
    val javaHome = java21
    doFirst { environment("JAVA_HOME", javaHome.get()) }
    // Restored from the build cache when nothing it reads has changed: IdleRSC's own files, by their paths inside it,
    // without what its build writes there (its build folders and its copies of the cache and the sleep words); the Java
    // its build runs on; and the commit its manifest names (git-metadata.gradle: the hash, the date and the count of the
    // checkout's HEAD), so a jar is never restored under another commit's name.
    inputs.files(fileTree(idlersc) {
        exclude("**/build/**", "**/.gradle/**", "app/src/main/resources/cache/**",
            "app/src/main/resources/assets/sleep/hashes.properties")
    }).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.property("java", java21Version)
    inputs.property("commit", git("rev-parse", "--short", "HEAD"))
    inputs.property("commitDate", git("show", "--no-patch", "--format=%cd", "--date=format:%Y.%m.%d"))
    inputs.property("commitCount", git("rev-list", "--count", "HEAD"))
    outputs.file(idlersc.file("app/build/libs/app.jar")).withPropertyName("jar")
    outputs.cacheIf { true }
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

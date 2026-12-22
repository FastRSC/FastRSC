plugins {
    id("openrsc.oss")
    alias(libs.plugins.shadow)
}

dependencies {
    api(project(":world3d-bake"))
    api(project(":map2d"))
    api(project(":game-data"))
    api(libs.jackson.databind)
    runtimeOnly(libs.logback.classic)
    testImplementation(libs.junit.jupiter)
    testImplementation(testFixtures(project(":nav")))
}

// The manifest goes on the module jar, which the merged jar inherits: set on the merged jar, it reaches the module
// jar only in a build that configures the merged one, and the module jar's bytes, and the cache key of every task
// that reads it, would depend on what the build was asked for.
tasks.jar {
    manifest { attributes("Main-Class" to "openrsc.mapbake.MapBakeMain") }
}

// The bake as one self-contained command-line jar, apart from the module's own jar.
tasks.shadowJar {
    archiveFileName = "map-bake.jar"
    // Target/map-bake.jar, where the scripts look.
    destinationDirectory = layout.buildDirectory
    mergeServiceFiles()
    // Dependencies' module descriptors and jar signatures do not hold for the merged jar.
    exclude("module-info.class", "META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA")
}

tasks.assemble { dependsOn(tasks.shadowJar) }

tasks.register<JavaExec>("run") {
    description = "Runs the bake; pass its arguments with --args."
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "openrsc.mapbake.MapBakeMain"
    workingDir = projectDir.parentFile
}

plugins {
    id("openrsc.oss")
    alias(libs.plugins.shadow)
}

dependencies {
    api(project(":game-data"))
    api(project(":nav"))
    api(libs.slf4j.api)
    api(libs.jackson.databind)
    api(libs.commons.compress)
    runtimeOnly(libs.logback.classic)
    testImplementation(libs.junit.jupiter)
    testImplementation(testFixtures(project(":nav")))
}

// The manifest goes on the module jar, which the merged jar inherits: set on the merged jar, it reaches the module
// jar only in a build that configures the merged one, and the module jar's bytes, and the cache key of every task
// that reads it, would depend on what the build was asked for.
tasks.jar {
    manifest { attributes("Main-Class" to "openrsc.map.MapRendererMain") }
}

// The command-line tool as one self-contained jar, apart from the module's own jar.
tasks.shadowJar {
    archiveFileName = "rsc-map-renderer.jar"
    // Target/rsc-map-renderer.jar, where the scripts look.
    destinationDirectory = layout.buildDirectory
    mergeServiceFiles()
    // Dependencies' module descriptors and jar signatures do not hold for the merged jar.
    exclude("module-info.class", "META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA")
}

tasks.assemble { dependsOn(tasks.shadowJar) }

tasks.register<JavaExec>("run") {
    description = "Runs the map renderer."
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "openrsc.map.MapRendererMain"
    workingDir = projectDir.parentFile
}

// The world map's audiences (docs/2026-11-24-world-map.md §7): a world's rows as each audience is sent them, encoded once
// for all its viewers. The worlds' JVMs run it (the map hub of their map links, fastrsc.server.map); the website reads
// each world with it for its cards and counts. WorldWire, the frames' codec, is the map renderer's, compiled here from
// its source: its module, live-map, brings the renderer's web server, which has no place in a world.
plugins {
    `java-library`
    `java-test-fixtures`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

val mapRenderer = rootProject.layout.projectDirectory.dir(providers.gradleProperty("fastrsc.mapRenderer").get())
val worldWireSources = tasks.register<Sync>("worldWireSources") {
    description = "Copies the map renderer's WorldWire, the map's frames, into this module's sources."
    from(mapRenderer.file("live-map/src/main/java/openrsc/livemap/live/WorldWire.java")) { into("openrsc/livemap/live") }
    into(layout.buildDirectory.dir("generated/sources/worldwire"))
}

// Compiled apart, under the renderer's own warnings rather than this module's -Werror.
val worldWire = sourceSets.create("worldWire") {
    java.srcDir(worldWireSources)
}

tasks.jar {
    from(worldWire.output)
}

dependencies {
    "worldWireCompileOnly"("org.jspecify:jspecify:1.0.0")
    api(files(worldWire.output))
    // LongMap.
    implementation(project(":world"))
    // The hidden area the public map leaves out (HiddenArea), and the client's walk the website's cards step (MobGait).
    // Without the Spring Boot BOM they enforce on themselves, which would move the versions of what the world and the
    // website run on (the website's backbone pins).
    for (library in listOf("openrsc.bot:game-data", "openrsc.bot:client-render")) {
        api(library) {
            exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
        }
    }
    api("tools.jackson.core:jackson-databind:3.1.2")
    compileOnlyApi("org.jspecify:jspecify:1.0.0")
    constraints {
        // The renderer's modules name SLF4J's API without a version, which their BOM gives where they are built.
        api("org.slf4j:slf4j-api:2.0.17")
    }

    testFixturesApi("tools.jackson.core:jackson-databind:3.1.2")
    testFixturesCompileOnly("org.jspecify:jspecify:1.0.0")
    // The staff groups' reads under upstream's split (StaffRules), and the world feed's golden frames.
    testImplementation(project(":server"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
    testCompileOnly("org.jspecify:jspecify:1.0.0")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    if (name != "compileWorldWireJava") {
        options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
    }
}

// The world feed's golden frames, which the server's WorldFeedGoldenTest pins, at the server's path (GoldenFramesTest).
tasks.processTestResources {
    from(rootDir.resolve("server/src/test/resources")) { include("fastrsc/server/feed/*golden.*") }
}

/** GoldenFramesTest's `-Dfastrsc.web.feedWireGolden`: the page decoder's golden file, in the renderer's checkout. */
abstract class FeedWireGolden : CommandLineArgumentProvider {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val file: RegularFileProperty

    override fun asArguments() = listOf("-Dfastrsc.web.feedWireGolden=" + file.get().asFile.absolutePath)
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("512m")
    jvmArgumentProviders.add(objects.newInstance<FeedWireGolden>().apply {
        file = mapRenderer.file("live-map-web/src/feedWire.golden.json")
    })
}

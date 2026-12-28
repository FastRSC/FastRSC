import com.github.jengelman.gradle.plugins.shadow.transformers.PropertiesFileTransformer
import fastrsc.gradle.TestInputs

// The website's JVM (docs/deploy.md, The website): the world map (fastrsc.web.map) over rsc-map-renderer's live map and
// bake libraries, from the build settings.gradle.kts includes, with fastrsc's accounts in the same process.
plugins {
    `java-library`
    alias(libs.plugins.shadow)
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation(project(":backbone"))
    // The worlds' rows and the public's scope, read over the worlds' map links (SiteWorlds), and map tokens.
    implementation(project(":map"))
    // The realm conf's client flags, as the server reads them, for the cards' client definitions (CardRender).
    implementation(project(":world"))
    // The map's libraries, without the BOM they enforce on themselves: here the BOM only recommends, so that it moves
    // none of backbone's versions (below).
    for (library in listOf(":live-map", ":map-bake")) {
        implementation(project(library)) {
            exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
        }
    }
    implementation(platform(libs.spring.boot.bom))
    implementation(libs.jackson.databind)
    runtimeOnly(libs.logback.classic)

    testImplementation(testFixtures(project(":backbone")))
    // MapEndpoint: the worlds' JVM endpoints the website and its pages read the map from.
    testImplementation(testFixtures(project(":server")))
    testImplementation(project(":test-inputs"))
    // The route planner's files added to a bake as mapBake adds them (Rebake), for the realms' roots serving them.
    testImplementation(project(":realm-bake"))
    // The content, which a world a test boots finds at boot (server's action/Content): WalkToBrowserTest's doors. Its
    // log4j-api at the BOM's version, as Spring Boot's log4j property source (in spring-boot's jar) needs.
    testRuntimeOnly(project(":content"))
    // The live map's stream client on a fake socket, a viewer of the map's tests.
    testImplementation((testFixtures(project(":live-map")) as ModuleDependency).apply {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    })
    // JUnit and SnakeYAML at the BOM's versions.
    testImplementation("org.junit.jupiter:junit-jupiter")
    testImplementation("org.yaml:snakeyaml")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

// What backbone runs on, at backbone's own versions, which the BOM would otherwise move (sqlite-jdbc is upstream's, and
// mysql-connector-j older than the BOM's): checkBackboneVersions keeps these equal to backbone's.
dependencies {
    constraints {
        for (pin in listOf(
            "org.postgresql:postgresql:42.7.10",
            "com.zaxxer:HikariCP:7.0.2",
            "org.xerial:sqlite-jdbc:3.34.0",
            "com.mysql:mysql-connector-j:9.4.0",
            "org.bouncycastle:bcpg-jdk18on:1.80.2",
            "org.apache.commons:commons-lang3:3.18.0",
        )) {
            implementation(pin.substringBeforeLast(':')) { version { strictly(pin.substringAfterLast(':')) } }
        }
    }
}

// The map's logging is logback's; backbone's no-op binding would take SLF4J's lines instead. The map serves bakes made
// ahead of time (map-bake), and the cards draw with the client's renderer (client-render, world3d-bake's RealmScene):
// the 2D map's baker and the bot's navigation stay out of what it runs on.
configurations.matching { it.name in setOf("runtimeClasspath", "testRuntimeClasspath") }.configureEach {
    exclude(group = "org.slf4j", module = "slf4j-nop")
    for (bakeOnly in listOf("map2d", "nav")) {
        exclude(group = "openrsc.bot", module = bakeOnly)
    }
}

/** A runtime classpath resolved on its own: a library's jars, as a JVM runs them. */
fun AttributeContainer.javaRuntime() {
    attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
    attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category.LIBRARY))
    attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling.EXTERNAL))
    attribute(LibraryElements.LIBRARY_ELEMENTS_ATTRIBUTE, objects.named(LibraryElements.JAR))
    attribute(TargetJvmEnvironment.TARGET_JVM_ENVIRONMENT_ATTRIBUTE, objects.named(TargetJvmEnvironment.STANDARD_JVM))
}

// Backbone's runtime classpath as backbone resolves it on its own, against which this one is checked.
val backbone = configurations.dependencyScope("backbone")
val backboneRuntime = configurations.resolvable("backboneRuntime") {
    extendsFrom(backbone.get())
    attributes { javaRuntime() }
}
dependencies {
    "backbone"(project(":backbone"))
}

val checkBackboneVersions = tasks.register("checkBackboneVersions") {
    description = "Fails when this module runs any of backbone's dependencies at another version than backbone does."
    group = "verification"
    // The map's newer versions of what both run, each checked to change nothing backbone reads of it.
    val newerAllowed = setOf(
        // 1.28.0 to world's 1.18: both read only Jagex archives' bzip2 (BZip2CompressorInputStream), unchanged between.
        "org.apache.commons:commons-compress",
    )
    val ours = configurations.runtimeClasspath.flatMap { it.incoming.resolutionResult.rootComponent }
        .map { fastrsc.gradle.ModuleVersions.of(it) }
    val theirs = backboneRuntime.flatMap { it.incoming.resolutionResult.rootComponent }
        .map { fastrsc.gradle.ModuleVersions.of(it) }
    inputs.property("ours", ours)
    inputs.property("theirs", theirs)
    val marker = layout.buildDirectory.file("checkBackboneVersions.txt")
    outputs.file(marker)
    doLast {
        val a = ours.get()
        val b = theirs.get()
        val moved = b.filter { (module, v) -> a[module] != null && a[module] != v && module !in newerAllowed }
            .map { (module, v) -> "$module: backbone runs $v, web ${a[module]}" }
        check(moved.isEmpty()) { "web moves backbone's dependencies:\n  " + moved.joinToString("\n  ") }
        marker.get().asFile.writeText(b.keys.filter { it in a }.sorted().joinToString("\n") + "\n")
    }
}
tasks.check { dependsOn(checkBackboneVersions) }

// The website's pages (web/frontend), in the jar under fastrsc/web/pages/<page>/, which WebMain.PAGES serves; their
// lint, types and tests are this module's checks too.
val pages = configurations.dependencyScope("pages")
val pageFiles = configurations.resolvable("pageFiles") { extendsFrom(pages.get()) }
dependencies {
    "pages"(project(":web:frontend", "pages"))
}
// The page the bot engine on a player's machine serves (:web:frontend's bundleLocal), for LocalPageBrowserTest.
val localPage = configurations.dependencyScope("localPage")
val localPageFiles = configurations.resolvable("localPageFiles") { extendsFrom(localPage.get()) }
dependencies {
    "localPage"(project(":web:frontend", "localPage"))
}
// With them the lab's examples as this build ships them, under fastrsc/web/examples/ (HostedUpdates.Examples): the
// examples' paths the pages offer (web/frontend/src/home/bots/examples.ts), which hosted bots are compiled from.
tasks.processResources {
    from(pageFiles) { into("fastrsc/web/pages") }
    from(rootDir.resolve("web/frontend/src/lab/bots/scripts")) {
        include("*.ts")
        exclude("*.d.ts", "library.ts")
        into("fastrsc/web/examples")
    }
}
tasks.check { dependsOn(":web:frontend:check") }

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    // Spring binds request parameters and bodies by the names of what they annotate.
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing", "-parameters"))
}

/** CardGoldenTest's `-Dfastrsc.web.clientCache`: the client's own cache, in the checkout. */
abstract class ClientCache : CommandLineArgumentProvider {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val dir: DirectoryProperty

    override fun asArguments() = listOf("-Dfastrsc.web.clientCache=" + dir.get().asFile.absolutePath)
}

/** GoldenFramesTest's `-Dfastrsc.web.feedWireGolden`: the page decoder's golden file, in the checkout. */
abstract class FeedWireGolden : CommandLineArgumentProvider {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val file: RegularFileProperty

    override fun asArguments() = listOf("-Dfastrsc.web.feedWireGolden=" + file.get().asFile.absolutePath)
}

val renderer = rootDir.resolve("rsc-map-renderer")

// The world feed's golden frames, which the server's WorldFeedGoldenTest pins, on the test classpath at the server's
// path (GoldenFramesTest).
tasks.processTestResources {
    from(rootDir.resolve("server/src/test/resources")) { include("fastrsc/server/feed/*golden.*") }
}

// rust/web's fastrsc-web, released, for -Pfastrsc.web.rustSite=cargo: the checks' runners get no path from outside the
// checkout. With it its example fastrsc-web-probe, the website with the tests' Probe route, and rust/daemon's
// fastrsc-map-endpoint, the game process the Rust site reads (RustWorlds). In cargo's target folder
// (CARGO_TARGET_DIR, else the workspace's target/); cargo decides what it rebuilds, as the binaries are built of crates
// well past rust/web.
val cargoRelease = providers.environmentVariable("CARGO_TARGET_DIR").map { rootDir.resolve(it) }
    .getOrElse(rootDir.resolve("target")).resolve("release")
val rustSiteBuild = tasks.register<Exec>("rustSite") {
    description = "rust/web's fastrsc-web and fastrsc-web-probe, and rust/daemon's fastrsc-map-endpoint, built released by " +
        "cargo, for -Pfastrsc.web.rustSite=cargo"
    dependsOn(":launcher-rs:rustToolchain")
    workingDir = rootDir
    commandLine("cargo", "build", "--locked", "--release", "-p", "fastrsc-web", "--bin", "fastrsc-web",
        "--example", "fastrsc-web-probe", "-p", "fastrsc-daemon", "--bin", "fastrsc-map-endpoint")
    outputs.file(cargoRelease.resolve("fastrsc-web")).withPropertyName("binary")
    outputs.file(cargoRelease.resolve("examples/fastrsc-web-probe")).withPropertyName("probe")
    outputs.file(cargoRelease.resolve("fastrsc-map-endpoint")).withPropertyName("mapEndpoint")
    outputs.upToDateWhen { false }
}

// The deployment's released Rust binaries (rust/build.gradle.kts's deploymentBinaries, one cargo build) the box does
// not run from its tools' folder: the website's, and with -Pfastrsc.mapBake.tool=rust the bakes' tools.
val deploymentReleased = rootDir.resolve("rust/build/deployment-released")

// The website as a deployment runs rust/web's fastrsc-web (deploy/fastrsc-web-rs.service), in build/rust-web: the binary
// released by cargo, and beside it resources/, the jar's resources (fastrsc/web/…: the pages, the icons, the Play page's
// frame), which it reads from there as RustSite lays them out. The folder is the one the unit runs.
tasks.register<Sync>("rustWeb") {
    description = "The website as rust/web's fastrsc-web, in build/rust-web: the binary and its resources/ beside it."
    group = "build"
    dependsOn(":rust:deploymentBinaries")
    from(deploymentReleased.resolve("fastrsc-web"))
    from(tasks.processResources) { into("resources") }
    into(layout.buildDirectory.dir("rust-web"))
}

tasks.withType<Test>().configureEach {
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("512m")
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    jvmArgumentProviders.add(objects.newInstance<FeedWireGolden>().apply {
        file = renderer.resolve("live-map-web/src/feedWire.golden.json")
    })
    jvmArgumentProviders.add(objects.newInstance<ClientCache>().apply {
        dir = rootDir.resolve("clients/openrsc/Client_Base/Cache")
    })
    // WebFixture's sites, both opt-in: -Pfastrsc.web.rustSite=<rust/web's fastrsc-web binary> starts the Rust site in
    // place of Java's (RustSite, laid out in build/rust-site), with -Pfastrsc.web.rustSiteProbe=<its fastrsc-web-probe>
    // for the tests that add Probe and -Pfastrsc.web.rustMapEndpoint=<rust/daemon's fastrsc-map-endpoint> for the game
    // process it reads (RustWorlds), =cargo the ones rustSite builds; and -Pfastrsc.web.pairs=<dir> writes every exchange
    // of the tests with the site there (WirePairs), the tests then run again however up to date.
    val root = rootDir
    val release = cargoRelease
    val rustSiteGiven = providers.gradleProperty("fastrsc.web.rustSite")
    val cargo = rustSiteGiven.orNull == "cargo"
    val rustSite = rustSiteGiven.map { if (cargo) release.resolve("fastrsc-web").absolutePath else root.resolve(it).absolutePath }
    val probe = if (cargo) rustSiteGiven.map { release.resolve("examples/fastrsc-web-probe").absolutePath }
        else providers.gradleProperty("fastrsc.web.rustSiteProbe").map { root.resolve(it).absolutePath }
    val mapEndpoint = if (cargo) rustSiteGiven.map { release.resolve("fastrsc-map-endpoint").absolutePath }
        else providers.gradleProperty("fastrsc.web.rustMapEndpoint").map { root.resolve(it).absolutePath }
    val pairs = providers.gradleProperty("fastrsc.web.pairs").map { root.resolve(it).absolutePath }
    val rustSiteDir = layout.buildDirectory.dir("rust-site")
    if (cargo) {
        dependsOn(rustSiteBuild)
    }
    if (rustSite.isPresent) {
        inputs.file(rustSite).withPropertyName("rustSite").withPathSensitivity(PathSensitivity.NONE)
    }
    if (probe.isPresent) {
        inputs.file(probe).withPropertyName("rustSiteProbe").withPathSensitivity(PathSensitivity.NONE)
    }
    if (mapEndpoint.isPresent) {
        inputs.file(mapEndpoint).withPropertyName("rustMapEndpoint").withPathSensitivity(PathSensitivity.NONE)
    }
    val recording = pairs.isPresent
    inputs.property("pairs", recording)
    outputs.upToDateWhen { !recording }
    outputs.cacheIf { !recording }
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        rustSite.map { listOf("-Dfastrsc.web.rustSite=$it", "-Dfastrsc.web.rustSiteDir=" + rustSiteDir.get().asFile.absolutePath) }
            .getOrElse(listOf()) + probe.map { listOf("-Dfastrsc.web.rustSiteProbe=$it") }.getOrElse(listOf()) +
            mapEndpoint.map { listOf("-Dfastrsc.web.rustMapEndpoint=$it") }.getOrElse(listOf()) +
            pairs.map { listOf("-Dfastrsc.web.pairs=$it") }.getOrElse(listOf())
    })
}

// The bot-lang compiler (:bot-lang-rs:botCompiler), which HostedEndpointsTest's assigns run.
val botCompilerScope = configurations.dependencyScope("botCompiler")
val botCompilerFiles = configurations.resolvable("botCompilerFiles") { extendsFrom(botCompilerScope.get()) }
dependencies {
    "botCompiler"(project(":bot-lang-rs", "botCompiler"))
}

tasks.test {
    useJUnitPlatform { excludeTags("browser") }
    val compiler: FileCollection = botCompilerFiles.get()
    inputs.files(compiler).withPropertyName("botCompiler").withPathSensitivity(PathSensitivity.NONE)
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf("-Dfastrsc.botCompiler=" + compiler.singleFile.resolve("bot-lang-compile").path)
    })
    // LauncherEndpointsTest: the native fastrsc-cli's sign-in against the website.
    dependsOn(":launcher-rs:cargoBuild")
    val nativeCli = rootProject.file("target/debug/fastrsc-cli"
        + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "")
    inputs.file(nativeCli).withPropertyName("nativeCli").withPathSensitivity(PathSensitivity.NONE)
    systemProperty("fastrsc.nativeCli", nativeCli.absolutePath)
}

// The realm cards by hand (fastrsc.web.map.card3d.CardTool): --args="bench|frame|cards …"; -PcardTool.jfr=<file>
// records it under JFR's profile settings.
tasks.register<JavaExec>("cardTool") {
    description = "The realm cards by hand: a bench to profile, one frame, the golden images (CardTool)."
    group = "application"
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "fastrsc.web.map.card3d.CardTool"
    val dir = layout.projectDirectory.asFile
    val jfr = providers.gradleProperty("cardTool.jfr")
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        jfr.map { listOf("-XX:StartFlightRecording=filename=${dir.resolve(it)},settings=profile") }.getOrElse(listOf())
    })
}

// The realms' map bakes for a deployment (docs/deploy.md, Baking the map), each realm's into build/map-bakes/<key>/ by
// :realm-bake: the bake of rsc-map-renderer's map-bake, the one this build's website reads, with the route planner the
// pages run beside its files (api/nav/: nav-web's module, the world's snapshot and the realm's walker file). The realms
// -Pfastrsc.mapBake.realms=<key>:<conf>,… names, from the deployment's data root
// (deploy.dataRoot, buildSrc's TestInputs) and the client's own cache, with each realm's NPC spawns as its worlds place
// them (:server:npcSpawns), or, with -Pfastrsc.mapBake.npcSpawns=<dir>, the <key>.json files there, written by the
// NpcSpawnsTool of the server commit the realms run.
val realmBake = configurations.dependencyScope("realmBake")
val realmBakeClasspath = configurations.resolvable("realmBakeClasspath") {
    extendsFrom(realmBake.get())
    attributes { javaRuntime() }
}
dependencies {
    "realmBake"(project(":realm-bake"))
}
// The world bundle a realm's bake carries for the bot lab (docs/wasm-sandbox.md §6): :sandbox's WorldBundle on the
// deployment's data root and the realm's conf, in a JVM of its own.
val worldBundleTool = configurations.dependencyScope("worldBundleTool")
val worldBundleToolClasspath = configurations.resolvable("worldBundleToolClasspath") {
    extendsFrom(worldBundleTool.get())
    attributes { javaRuntime() }
}
dependencies {
    "worldBundleTool"(project(":sandbox", "worldBundleTool"))
}
// The world's module and its runtime, which a realm's bake carries beside its bundle for the bot lab to run it in.
val worldModuleScope = configurations.dependencyScope("worldModule")
val worldModuleFiles = configurations.resolvable("worldModuleFiles") { extendsFrom(worldModuleScope.get()) }
dependencies {
    "worldModule"(project(":sandbox", "worldModule"))
}
val worldModule = tasks.register<Sync>("worldModule") {
    description = "The world's module and its runtime, in build/world-module, for the realms' bakes."
    from(worldModuleFiles)
    into(layout.buildDirectory.dir("world-module"))
}
// The lab's world bundles on the test data root, a folder a realm, for the lab's browser check's bakes (LabPageBrowserTest).
val labBundleScope = configurations.dependencyScope("labBundle")
val labBundleFiles = configurations.resolvable("labBundleFiles") { extendsFrom(labBundleScope.get()) }
dependencies {
    "labBundle"(project(":sandbox", "labBundle"))
}
val labBundle = tasks.register<Sync>("labBundle") {
    description = "The lab's world bundles on the test data root, in build/lab-bundle/<realm>/, for the browser checks."
    from(labBundleFiles)
    into(layout.buildDirectory.dir("lab-bundle"))
}
val navWeb = renderer.resolve("nav-web/target/nav-web")
val bakeRealms = providers.gradleProperty("fastrsc.mapBake.realms").getOrElse("")
    .split(',').map { it.trim() }.filter { it.isNotEmpty() }
    .map { it.substringBefore(':') to it.substringAfter(':', "") }
val givenSpawns = providers.gradleProperty("fastrsc.mapBake.npcSpawns").orNull?.let { rootProject.file(it) }
// The walker's tools (:bot-lang-rs:walkerTools), with which a bake makes the hosted planner's files the bot lab's bots
// route with (:realm-bake's PlannerFiles): an empty folder in a build without the walker, whose bakes have none.
val walkerToolsScope = configurations.dependencyScope("walkerTools")
val walkerToolsFiles = configurations.resolvable("walkerToolsFiles") { extendsFrom(walkerToolsScope.get()) }
dependencies {
    "walkerTools"(project(":bot-lang-rs", "walkerTools"))
}
val worldBundles = bakeRealms.associate { (key, conf) ->
    val bundleDir = layout.buildDirectory.dir("world-bundles/$key")
    key to tasks.register<JavaExec>("worldBundle-$key") {
        description = "The world bundle of the realm $key ($conf), in build/world-bundles/$key."
        group = "build"
        classpath = files(worldBundleToolClasspath)
        mainClass = "fastrsc.sandbox.WorldBundle"
        maxHeapSize = "512m"
        jvmArgs("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "--enable-native-access=ALL-UNNAMED")
        TestInputs.declare(this, "deploy.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
        val dataRoot = TestInputs.path(project, "deploy.dataRoot")
        // The arguments' provider is the same for every realm: without the conf among the inputs, one realm's cached
        // bundle would be another's.
        inputs.property("conf", conf)
        outputs.dir(bundleDir).withPropertyName("bundle")
        outputs.cacheIf { true }
        argumentProviders.add(CommandLineArgumentProvider {
            listOf(dataRoot?.absolutePath ?: "", bundleDir.get().asFile.absolutePath, conf)
        })
        doFirst {
            check(dataRoot != null && dataRoot.isDirectory) { "no deployment data root: -Pdeploy.dataRoot=<dir>" }
            // The folder holds this bundle alone, so that no earlier one is read in its place.
            bundleDir.get().asFile.deleteRecursively()
        }
    }
}
// -Pfastrsc.mapBake.tool=rust: map3d, plannerInputs and mapBake run rust/map-bake's world3d-bake and rust/realm-bake's
// planner-inputs and realm-bake, the deployment's released builds (:rust:deploymentBinaries), in place of the JVM's
// World3dBake, PlannerInputs and RealmBake, on the same arguments, inputs and folders; java, the default, runs the JVM's.
val bakeTool = providers.gradleProperty("fastrsc.mapBake.tool").getOrElse("java")
require(bakeTool == "java" || bakeTool == "rust") { "-Pfastrsc.mapBake.tool is java or rust, not $bakeTool" }
/**
 * The bake task [name]: [mainClass] on :realm-bake's classpath in a JVM of [heap], or, with -Pfastrsc.mapBake.tool=rust,
 * cargo's released [binary]; on the arguments [args] gives, with the deployment's data root among its inputs.
 */
fun bakeTask(name: String, mainClass: String, binary: String, heap: String, args: () -> List<String>):
    TaskProvider<out Task> {
    if (bakeTool == "rust") {
        val dataRoot = TestInputs.path(project, "deploy.dataRoot")
        val tool = deploymentReleased.resolve(binary)
        return tasks.register<Exec>(name) {
            dependsOn(":rust:deploymentBinaries")
            executable = tool.absolutePath
            inputs.file(tool).withPropertyName("tool").withPathSensitivity(PathSensitivity.NONE)
            inputs.files(listOfNotNull(dataRoot)).withPropertyName("deploy.dataRoot")
                .withPathSensitivity(PathSensitivity.RELATIVE)
            // A check's shard finds the inputs a program reads in the environment it sets (tools/checks/shard.gradle),
            // not in its arguments: the data root is named there too, so the shard that runs this task fetches it.
            dataRoot?.let { environment("FASTRSC_DEPLOY_DATA_ROOT", it.absolutePath) }
            argumentProviders.add(CommandLineArgumentProvider { args() })
        }
    }
    return tasks.register<JavaExec>(name) {
        classpath = realmBakeClasspath.get()
        this.mainClass = mainClass
        maxHeapSize = heap
        TestInputs.declare(this, "deploy.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
        argumentProviders.add(CommandLineArgumentProvider { args() })
    }
}
// Every realm's 3D world (World3dBake, map-bake's bake3d), which mapBake takes in place of exporting it again: it reads the
// client's cache, the data root and the realm's conf, never the NPC spawns or the server, so the build cache keeps it
// across the deployments that change those.
val map3dDir = layout.buildDirectory.dir("map-3d")
val map3dDataRoot = TestInputs.path(project, "deploy.dataRoot")
val clientCache = rootDir.resolve("clients/openrsc/Client_Base/Cache")
// The arguments and checks of map3d and mapBake hold locals alone, never the script's own values, in what the
// configuration cache keeps.
val map3d = run {
    val realms = bakeRealms
    val out = map3dDir
    val dataRoot = map3dDataRoot
    val cache = clientCache
    bakeTask("map3d", "fastrsc.tools.realmbake.World3dBake", "world3d-bake", "1g") {
        realms.flatMapIndexed { i, (key, conf) ->
            (if (i > 0) listOf("--and") else listOf()) + listOf(
                "--out", out.get().dir(key).asFile.absolutePath, "--data-root", dataRoot?.absolutePath ?: "",
                "--conf", conf, "--client-cache", cache.absolutePath, "--key", key)
        }
    }
}
map3d.configure {
    description = "The realms' 3D worlds (-Pfastrsc.mapBake.realms), in build/map-3d/<key>, for mapBake."
    group = "build"
    val realms = bakeRealms
    val dataRoot = map3dDataRoot
    inputs.dir(clientCache).withPropertyName("clientCache").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.property("realms", realms.joinToString(",") { (key, conf) -> "$key:$conf" })
    outputs.dir(map3dDir).withPropertyName("worlds")
    outputs.cacheIf { true }
    doFirst {
        check(realms.isNotEmpty()) { "no realms: -Pfastrsc.mapBake.realms=<key>:<conf>,…" }
        check(dataRoot != null && dataRoot.isDirectory) { "no deployment data root: -Pdeploy.dataRoot=<dir>" }
    }
}
// LabPageBrowserTest's 3D world, in build/lab-map-3d/radium: radium's (uranium.conf on the test data root), which its lab
// bake takes, so that the lab's world view draws.
val labMap3dDir = layout.buildDirectory.dir("lab-map-3d")
val labMap3d = tasks.register<JavaExec>("labMap3d") {
    description = "Radium's 3D world on the test data root, in build/lab-map-3d/radium, for LabPageBrowserTest."
    classpath = realmBakeClasspath.get()
    mainClass = "fastrsc.tools.realmbake.World3dBake"
    maxHeapSize = "1g"
    TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val dataRoot = TestInputs.path(project, "fastrsc.dataRoot")
    val cache = rootDir.resolve("clients/openrsc/Client_Base/Cache")
    inputs.dir(cache).withPropertyName("clientCache").withPathSensitivity(PathSensitivity.RELATIVE)
    // Locals, never the script's own values, in what the configuration cache keeps.
    val out = labMap3dDir
    outputs.dir(out).withPropertyName("world")
    outputs.cacheIf { true }
    argumentProviders.add(CommandLineArgumentProvider {
        listOf("--out", out.get().dir("radium").asFile.absolutePath, "--data-root", dataRoot?.absolutePath ?: "",
            "--conf", "uranium.conf", "--client-cache", cache.absolutePath, "--key", "radium")
    })
    doFirst { check(dataRoot != null && dataRoot.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" } }
}
val mapBakeSpawns = bakeRealms.associate { (key, _) ->
    key to (givenSpawns?.resolve("$key.json") ?: rootDir.resolve("server/build/npc-spawns/$key.json"))
}
// The hosted planner's files of the realms' walker files, which mapBake takes (RealmBake's --planner-files) in place of
// making them: plannerInputs writes what they are made of (PlannerInputs: the walker file, the overlay and the sites), and
// plannerFiles makes them of those with the walker's tools, a task of those files and the tools alone, which the build
// cache keeps across the deployments that change the server's code but not the walks. Neither runs in a build without the
// walker.
val plannerInputsDir = layout.buildDirectory.dir("planner-inputs")
val plannerInputs = run {
    val realms = bakeRealms
    val out = plannerInputsDir
    val dataRoot = map3dDataRoot
    val spawns = mapBakeSpawns
    bakeTask("plannerInputs", "fastrsc.tools.realmbake.PlannerInputs", "planner-inputs", "1g") {
        realms.flatMapIndexed { i, (key, conf) ->
            (if (i > 0) listOf("--and") else listOf()) + listOf(
                "--out", out.get().asFile.absolutePath, "--data-root", dataRoot?.absolutePath ?: "",
                "--conf", conf, "--key", key, "--npc-spawns", spawns.getValue(key).absolutePath)
        }
    }
}
plannerInputs.configure {
    description = "What the realms' hosted planner files are made of (-Pfastrsc.mapBake.realms), in build/planner-inputs."
    val realms = bakeRealms
    val dataRoot = map3dDataRoot
    val out = plannerInputsDir
    val tools: FileCollection = files(walkerToolsFiles)
    inputs.property("realms", realms.joinToString(",") { (key, conf) -> "$key:$conf" })
    if (givenSpawns == null && realms.isNotEmpty()) {
        dependsOn(":server:npcSpawns")
    }
    for ((key, _) in realms) {
        inputs.file(mapBakeSpawns.getValue(key)).withPropertyName("npcSpawns.$key").withPathSensitivity(PathSensitivity.NONE)
    }
    outputs.dir(out).withPropertyName("inputs")
    outputs.cacheIf { true }
    // After the tools, whose folder says whether the build has them; they are none of these files' inputs.
    dependsOn(tools)
    onlyIf("the build has the walker's tools") { tools.singleFile.resolve("table").isFile }
    doFirst {
        check(realms.isNotEmpty()) { "no realms: -Pfastrsc.mapBake.realms=<key>:<conf>,…" }
        check(dataRoot != null && dataRoot.isDirectory) { "no deployment data root: -Pdeploy.dataRoot=<dir>" }
        out.get().asFile.deleteRecursively()
    }
}
val plannerFilesDir = layout.buildDirectory.dir("planner-files")
val plannerFiles = tasks.register<Exec>("plannerFiles") {
    description = "The realms' hosted planner files (-Pfastrsc.mapBake.realms), in build/planner-files, for mapBake."
    val tools: FileCollection = files(walkerToolsFiles)
    val given: FileCollection = files(plannerInputs)
    inputs.files(tools).withPropertyName("walkerTools").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(given).withPropertyName("plannerInputs").withPathSensitivity(PathSensitivity.RELATIVE)
    val keys = bakeRealms.map { it.first }
    val inDir = plannerInputsDir
    val out = plannerFilesDir
    outputs.dir(out).withPropertyName("files")
    outputs.cacheIf { true }
    onlyIf("the build has the walker's tools") { tools.singleFile.resolve("table").isFile }
    // Each realm's `table labfiles <walk> <overlay> <sites> <out>` at once, what it prints in <key>.log; the realm's
    // inputs beside its files, which the bake holds to its own.
    commandLine("bash", "-c", """
        set -euo pipefail
        tools=${'$'}1 in=${'$'}2 out=${'$'}3
        shift 3
        rm -rf "${'$'}out"
        mkdir -p "${'$'}out"
        pids=()
        for k in "${'$'}@"; do
            cp "${'$'}in/${'$'}k".in-* "${'$'}out/"
            "${'$'}tools/table" labfiles "${'$'}in/${'$'}k.in-walk" "${'$'}in/${'$'}k.in-overlay" "${'$'}in/${'$'}k.in-sites" \
                "${'$'}out/${'$'}k" > "${'$'}out/${'$'}k.log" 2>&1 &
            pids+=(${'$'}!)
        done
        failed=0
        for p in "${'$'}{pids[@]}"; do wait "${'$'}p" || failed=1; done
        if [ ${'$'}failed != 0 ]; then tail -n 8 "${'$'}out"/*.log >&2; exit 1; fi
    """.trimIndent(), "bash")
    argumentProviders.add(CommandLineArgumentProvider {
        listOf(tools.singleFile.absolutePath, inDir.get().asFile.absolutePath, out.get().asFile.absolutePath) + keys
    })
}
// Every realm's bake at once (RealmBake's --and), each in a process of its own: Gradle runs one task of a project at a
// time.
val mapBakesDir = layout.buildDirectory.dir("map-bakes")
val mapBake = run {
    val realms = bakeRealms
    val out = mapBakesDir
    val world3d = map3dDir
    val dataRoot = map3dDataRoot
    val cache = clientCache
    val spawns = mapBakeSpawns
    val nav = navWeb
    val build = layout.buildDirectory
    val walkerTools: FileCollection = walkerToolsFiles.get()
    val planner = plannerFilesDir
    bakeTask("mapBake", "fastrsc.tools.realmbake.RealmBake", "realm-bake", "1g") {
        val tools = walkerTools.singleFile
        val walker = if (tools.resolve("table").isFile) {
            listOf("--walker-tools", tools.absolutePath, "--planner-files", planner.get().asFile.absolutePath)
        } else {
            listOf()
        }
        realms.flatMapIndexed { i, (key, conf) ->
            (if (i > 0) listOf("--and") else listOf()) + listOf(
                "--out", out.get().dir(key).asFile.absolutePath, "--data-root", dataRoot?.absolutePath ?: "",
                "--conf", conf, "--client-cache", cache.absolutePath, "--key", key,
                "--npc-spawns", spawns.getValue(key).absolutePath, "--nav-web", nav.absolutePath,
                "--world-bundle", build.dir("world-bundles/$key").get().asFile.absolutePath,
                "--world-module", build.dir("world-module").get().asFile.absolutePath,
                "--world3d", world3d.get().dir(key).asFile.absolutePath) + walker
        }
    }
}
mapBake.configure {
    description = "The realms' map bakes for a deployment (-Pfastrsc.mapBake.realms), in build/map-bakes/<key>."
    group = "build"
    dependsOn(":nav-web:assemble")
    val realms = bakeRealms
    val dataRoot = map3dDataRoot
    inputs.dir(clientCache).withPropertyName("clientCache").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.dir(navWeb).withPropertyName("navWeb").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(worldModule).withPropertyName("worldModule").withPathSensitivity(PathSensitivity.NONE)
    inputs.files(map3d).withPropertyName("world3d").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.property("realms", bakeRealms.joinToString(",") { (key, conf) -> "$key:$conf" })
    if (givenSpawns == null && bakeRealms.isNotEmpty()) {
        dependsOn(":server:npcSpawns")
    }
    for ((key, _) in bakeRealms) {
        inputs.file(mapBakeSpawns.getValue(key)).withPropertyName("npcSpawns.$key").withPathSensitivity(PathSensitivity.NONE)
        inputs.files(worldBundles.getValue(key)).withPropertyName("worldBundle.$key").withPathSensitivity(PathSensitivity.NONE)
    }
    inputs.files(walkerToolsFiles).withPropertyName("walkerTools").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(plannerFiles).withPropertyName("plannerFiles").withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.dir(mapBakesDir).withPropertyName("bakes")
    doFirst {
        check(realms.isNotEmpty()) { "no realms: -Pfastrsc.mapBake.realms=<key>:<conf>,…" }
        realms.forEach { (key, conf) ->
            check(conf.isNotEmpty()) { "the realm $key names no conf: -Pfastrsc.mapBake.realms=<key>:<conf>,…" }
        }
        check(dataRoot != null && dataRoot.isDirectory) { "no deployment data root: -Pdeploy.dataRoot=<dir>" }
    }
}

// The bot lab's browser tests' bakes (WebFixture.labBakes), as mapBake makes a deployment's but on the test data root:
// radium (uranium.conf, with labMap3d's 3D world) and kimchi (rsccoleslaw.conf, 2D only), each with the lab's world in it,
// its NPC spawns as its worlds place them (labNpcSpawns) and, where the build has the walker, the hosted planner's files,
// into build/lab-bakes/<key>. A task of its own, so that a shard makes them once, beside the other tasks it builds,
// however many of the lab's test classes it runs.
val labRealms = listOf("radium" to "uranium.conf", "kimchi" to "rsccoleslaw.conf")
val npcSpawnsTool = configurations.dependencyScope("npcSpawnsTool")
val npcSpawnsToolClasspath = configurations.resolvable("npcSpawnsToolClasspath") {
    extendsFrom(npcSpawnsTool.get())
    attributes { javaRuntime() }
}
dependencies {
    "npcSpawnsTool"(project(":server"))
}
val labSpawnsDir = layout.buildDirectory.dir("lab-npc-spawns")
val labNpcSpawns = tasks.register<JavaExec>("labNpcSpawns") {
    description = "The bot lab's realms' NPC spawns on the test data root, in build/lab-npc-spawns/<key>.json."
    classpath = files(npcSpawnsToolClasspath)
    mainClass = "fastrsc.server.NpcSpawnsTool"
    maxHeapSize = "1g"
    TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val dataRoot = TestInputs.path(project, "fastrsc.dataRoot")
    val out = labSpawnsDir
    val realms = labRealms
    outputs.dir(out).withPropertyName("spawns")
    outputs.cacheIf { true }
    argumentProviders.add(CommandLineArgumentProvider {
        listOf("--data-root", dataRoot?.absolutePath ?: "", "--out", out.get().asFile.absolutePath) +
            realms.map { (key, conf) -> "$key=$conf" }
    })
    doFirst {
        check(dataRoot != null && dataRoot.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" }
        out.get().asFile.deleteRecursively()
    }
}
val labBakesDir = layout.buildDirectory.dir("lab-bakes")
val labBakes = tasks.register<JavaExec>("labBakes") {
    description = "The bot lab's browser tests' realm bakes on the test data root, in build/lab-bakes/<key>."
    dependsOn(":nav-web:assemble")
    classpath = files(realmBakeClasspath)
    mainClass = "fastrsc.tools.realmbake.RealmBake"
    maxHeapSize = "1g"
    TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val dataRoot = TestInputs.path(project, "fastrsc.dataRoot")
    val cache = rootDir.resolve("clients/openrsc/Client_Base/Cache")
    inputs.dir(cache).withPropertyName("clientCache").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.dir(navWeb).withPropertyName("navWeb").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(worldModule).withPropertyName("worldModule").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(labBundle).withPropertyName("labBundle").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(labMap3d).withPropertyName("world3d").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(labNpcSpawns).withPropertyName("npcSpawns").withPathSensitivity(PathSensitivity.RELATIVE)
    val tools: FileCollection = files(walkerToolsFiles)
    inputs.files(tools).withPropertyName("walkerTools").withPathSensitivity(PathSensitivity.RELATIVE)
    val out = labBakesDir
    val realms = labRealms
    val spawns = labSpawnsDir
    val world3d = labMap3dDir
    val nav = navWeb
    outputs.dir(out).withPropertyName("bakes")
    outputs.cacheIf { true }
    val moduleDir = worldModule.map { it.destinationDir }
    val bundleDir = labBundle.map { it.destinationDir }
    argumentProviders.add(CommandLineArgumentProvider {
        val walker = tools.singleFile
        realms.flatMapIndexed { i, (key, conf) ->
            (if (i > 0) listOf("--and") else listOf()) + listOf(
                "--out", out.get().dir(key).asFile.absolutePath, "--data-root", dataRoot?.absolutePath ?: "",
                "--conf", conf, "--key", key, "--npc-spawns", spawns.get().file("$key.json").asFile.absolutePath,
                "--nav-web", nav.absolutePath, "--world-bundle", bundleDir.get().resolve(key).absolutePath,
                "--world-module", moduleDir.get().absolutePath) +
                (if (walker.resolve("table").isFile) listOf("--walker-tools", walker.absolutePath) else listOf()) +
                // Radium's 3D world, which the lab's world view draws; kimchi's bake goes without one.
                (if (key == "radium") listOf("--client-cache", cache.absolutePath,
                    "--world3d", world3d.get().dir(key).asFile.absolutePath) else listOf())
        }
    })
    doFirst {
        check(dataRoot != null && dataRoot.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" }
        out.get().asFile.deleteRecursively()
    }
}

// The pages in a headless Chromium against the website (StaffPageBrowserTest): CHROMIUM names the browser, CHROMIUM_FLAGS
// adds flags to it; each step's capture goes to build/browser/.
val browserTest = tasks.register<Test>("browserTest") {
    description = "The website's pages in a headless Chromium, against the website over a scratch database."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform { includeTags("browser") }
    val chromium = providers.environmentVariable("CHROMIUM").getOrElse("chromium")
    val flags = providers.environmentVariable("CHROMIUM_FLAGS").getOrElse("")
    environment("CHROMIUM", chromium)
    environment("CHROMIUM_FLAGS", flags)
    inputs.property("chromium", chromium)
    inputs.property("chromiumFlags", flags)
    outputs.dir(layout.buildDirectory.dir("browser")).withPropertyName("captures")
    // WalkToBrowserTest: radium's real bake with the route planner's module (WebFixture.radiumBake), made by :realm-bake
    // in a JVM of its own as mapBake makes it, and a world of the realm in the JVM, whose content's scripts run on
    // jdk.internal.vm.Continuation (design §5).
    dependsOn(":nav-web:assemble")
    inputs.dir(navWeb).withPropertyName("navWeb").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("fastrsc.web.navWeb", navWeb.absolutePath)
    // A file collection, not the configuration's provider: the configuration cache stores the one, not the other.
    val bakeClasspath: FileCollection = files(realmBakeClasspath)
    inputs.files(bakeClasspath).withPropertyName("realmBakeClasspath").withNormalizer(ClasspathNormalizer::class.java)
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf("-Dfastrsc.web.realmBakeClasspath=" + bakeClasspath.asPath)
    })
    // The bot lab's tests (LabPageBrowserTest, LabEditorBrowserTest): both realms' bakes with the lab's world in them.
    val labBakesFiles: FileCollection = files(labBakes)
    inputs.files(labBakesFiles).withPropertyName("labBakes").withPathSensitivity(PathSensitivity.RELATIVE)
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf("-Dfastrsc.web.labBakes=" + labBakesFiles.singleFile.absolutePath)
    })
    // LocalPageBrowserTest: the bot engine's page.
    val localPageDir: FileCollection = files(localPageFiles)
    inputs.files(localPageDir).withPropertyName("localPage").withPathSensitivity(PathSensitivity.RELATIVE)
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf("-Dfastrsc.web.localPage=" + localPageDir.singleFile.absolutePath)
    })
    jvmArgs("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
    maxHeapSize = "2g"
}

// The test classpath in build/e2e/classpath.txt, which web/frontend's browser checks run E2eHost on (e2e/jank.mjs): a
// local build's paths, so it is built here.
tasks.register("e2eClasspath") {
    description = "Writes the test classpath for E2eHost, what the world map's browser checks run the website over."
    val classpath = sourceSets.test.get().runtimeClasspath
    inputs.files(classpath).withPropertyName("classpath")
    val out = layout.buildDirectory.file("e2e/classpath.txt")
    outputs.file(out)
    doLast { out.get().asFile.writeText(classpath.files.joinToString(File.pathSeparator) + "\n") }
}

// The manifest goes on the module jar, which the merged jar inherits: set on the merged jar, it reaches the module
// jar only in a build that configures the merged one, and the module jar's bytes, and the cache key of every task
// that reads it, would depend on what the build was asked for.
tasks.jar {
    manifest {
        attributes(
            "Main-Class" to "fastrsc.web.WebMain",
            "Multi-Release" to "true",
        )
    }
}

// The website's JVM as one jar (deploy/fastrsc-web.service): this module, backbone with the server, the map's libraries
// and every dependency. Spring's modules each list what they contribute in files of the same name, which the merged jar
// holds one of: each is the modules' lists joined.
tasks.shadowJar {
    archiveFileName = "fastrsc-web.jar"
    val springLists = listOf(
        "META-INF/spring/org.springframework.boot.autoconfigure.AutoConfiguration.imports",
        "META-INF/spring/org.springframework.boot.actuate.autoconfigure.web.ManagementContextConfiguration.imports",
        "META-INF/spring.handlers",
        "META-INF/spring.schemas",
    )
    val springProperties = listOf(
        "META-INF/spring.factories",
        "META-INF/spring/aot.factories",
        "META-INF/spring-autoconfigure-metadata.properties",
    )
    filesMatching(listOf("META-INF/services/**") + springLists + springProperties) {
        duplicatesStrategy = DuplicatesStrategy.INCLUDE
    }
    mergeServiceFiles()
    springLists.forEach { append(it) }
    transform(PropertiesFileTransformer::class.java) {
        paths.addAll(springProperties)
        mergeStrategy = PropertiesFileTransformer.MergeStrategy.Append
    }
    exclude("module-info.class", "META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA")
}

tasks.assemble { dependsOn(tasks.shadowJar) }

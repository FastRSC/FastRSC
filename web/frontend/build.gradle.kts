import com.github.gradle.node.pnpm.task.PnpmTask

// The website's pages (docs/web-frontend.md), which :web serves: one Vite build per page, compiled with rsc-map-renderer's
// viewer (@rsc-map-renderer/world3d) and live map (@rsc-map-renderer/livemap) from their sources in rsc-map-renderer/,
// packages of the pnpm workspace, as the bot's runner compiles them. Node.js, pnpm and the tasks are the map renderer's
// npm-packages plugin's.
plugins {
    id("npm-packages")
}

val renderer = rootDir.resolve("rsc-map-renderer")
val viewer = renderer.resolve("viewer")
val liveMap = renderer.resolve("live-map-web")
val nodeVersion = node.version

/** Each page: its directory under src/, and the path :web serves it at (WebMain.PAGES). */
val pages = mapOf("home" to "/", "world" to "/map", "lab" to "/lab/bots")


// The stock game GUI's assets (:stock-ui, docs/2026-12-09-map-client.md §13.3) in target/stock/, which the map page
// imports as @stock/<file>.
val stockUi = configurations.dependencyScope("stockUi")
val stockUiFiles = configurations.resolvable("stockUiFiles") { extendsFrom(stockUi.get()) }
dependencies {
    "stockUi"(project(":stock-ui", "stockUi"))
}
val stockAssets = tasks.register<Sync>("stockAssets") {
    description = "Copies the stock game GUI's assets into target/stock, for the map page."
    from(stockUiFiles)
    into(layout.buildDirectory.dir("stock"))
}

// The bot language's compiler, built for WebAssembly by :bot-lang-rs, in target/wasm/, which lab/bots/lang/compiler.ts
// loads.
val compilerWasmScope = configurations.dependencyScope("compilerWasm")
val compilerWasmFiles = configurations.resolvable("compilerWasmFiles") { extendsFrom(compilerWasmScope.get()) }
dependencies {
    "compilerWasm"(project(":bot-lang-rs", "compilerWasm"))
}
val compilerWasm = tasks.register<Sync>("compilerWasm") {
    description = "Copies the bot language's compiler, built for WebAssembly, into target/wasm."
    from(compilerWasmFiles)
    into(layout.buildDirectory.dir("wasm"))
}

// The walker, built for WebAssembly by :bot-lang-rs (an empty file in a snapshot's build, which has none), in
// target/walker/, which lab/planner/walker.ts loads for the Route panel.
val walkerWasmScope = configurations.dependencyScope("walkerWasm")
val walkerWasmFiles = configurations.resolvable("walkerWasmFiles") { extendsFrom(walkerWasmScope.get()) }
dependencies {
    "walkerWasm"(project(":bot-lang-rs", "walkerWasm"))
}
val walkerWasm = tasks.register<Sync>("walkerWasm") {
    description = "Copies the walker, built for WebAssembly, into target/walker."
    from(walkerWasmFiles)
    into(layout.buildDirectory.dir("walker"))
}

// The hosted engine the lab's bots run on, built for WebAssembly by :bot-lang-rs (an empty file in a snapshot's build,
// which has none), in target/engine/, which lab/bots/game/engine.ts loads.
val engineWasmScope = configurations.dependencyScope("engineWasm")
val engineWasmFiles = configurations.resolvable("engineWasmFiles") { extendsFrom(engineWasmScope.get()) }
dependencies {
    "engineWasm"(project(":bot-lang-rs", "engineWasm"))
}
val engineWasm = tasks.register<Sync>("engineWasm") {
    description = "Copies the hosted engine, built for WebAssembly, into target/engine."
    from(engineWasmFiles)
    into(layout.buildDirectory.dir("engine"))
}

// The game world built for WebAssembly by :sandbox (docs/wasm-sandbox.md), for the lab's tests (lab/bots/game): in
// target/sandbox/ the module and its runtime, and in target/lab-bundle/<realm>/ the bundle of each realm's world on the
// test data root, and in target/lab-place/<realm>.tsv what stands in each realm (:realm-bake's RulerWorld). The page
// runs its realm's, from the realm's bake.
val worldModuleScope = configurations.dependencyScope("worldModule")
val worldModuleFiles = configurations.resolvable("worldModuleFiles") { extendsFrom(worldModuleScope.get()) }
val labBundleScope = configurations.dependencyScope("labBundle")
val labBundleFiles = configurations.resolvable("labBundleFiles") { extendsFrom(labBundleScope.get()) }
val labNavScope = configurations.dependencyScope("labNav")
val labNavFiles = configurations.resolvable("labNavFiles") { extendsFrom(labNavScope.get()) }
val labPlaceScope = configurations.dependencyScope("labPlace")
val labPlaceFiles = configurations.resolvable("labPlaceFiles") { extendsFrom(labPlaceScope.get()) }
dependencies {
    "worldModule"(project(":sandbox", "worldModule"))
    "labBundle"(project(":sandbox", "labBundle"))
    "labNav"(project(":realm-bake", "labNav"))
    "labPlace"(project(":realm-bake", "rulerWorld"))
}
val worldModule = tasks.register<Sync>("worldModule") {
    description = "Copies the world's WebAssembly module and its runtime into target/sandbox, for the lab's tests."
    from(worldModuleFiles)
    into(layout.buildDirectory.dir("sandbox"))
}
val labNav = tasks.register<Sync>("labNav") {
    description = "Copies the lab's tests' walker files to target/lab-nav/<realm>/walk."
    from(labNavFiles)
    into(layout.buildDirectory.dir("lab-nav"))
}
val labPlace = tasks.register<Sync>("labPlace") {
    description = "Copies what stands in each realm, as the lab's tests' bots read it, to target/lab-place/<realm>.tsv."
    from(labPlaceFiles)
    into(layout.buildDirectory.dir("lab-place"))
}
val labBundle = tasks.register<Sync>("labBundle") {
    description = "Copies the lab's tests' world bundles to target/lab-bundle/<realm>/world.bundle."
    from(labBundleFiles) { rename { "world.bundle" } }
    into(layout.buildDirectory.dir("lab-bundle"))
}

val lintRules = renderer.resolve("eslint-config")
val sources = files(npmSources(projectDir), npmSources(viewer), npmSources(liveMap), npmSources(lintRules))

/** `pnpm run <script>` over the pages' sources and the libraries' they compile, passed once for those sources. */
fun npmRun(name: String, script: String, what: String): TaskProvider<PnpmTask> {
    val marker = layout.buildDirectory.file("checks/$name")
    return tasks.register<PnpmTask>(name) {
        description = "$what over the website's pages."
        group = "verification"
        usesService(nodeSlots())
        dependsOn(PNPM_INSTALL, stockAssets)
        workingDir.set(projectDir)
        args.set(listOf("run", "--silent", script))
        environment.putAll(npmQuiet)
        inputs.property("node", nodeVersion)
        inputs.files(sources).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.file(marker).withPropertyName("marker")
        outputs.cacheIf { true }
        doLast { marker.get().asFile.writeText("passed\n") }
    }
}

val lint = npmRun("lint", "lint", "prettier and eslint")
val typecheck = npmRun("typecheck", "typecheck", "tsc")

/**
 * The unit tests (node --test) of one tier (testTiers.ts): `test`, the quick check's, and `worldTest`, the tests that
 * boot the lab's world or read the walker or the hosted engine, and the long runs, which the quick check leaves to the
 * full check (tools/checks/quick.tsv).
 */
fun nodeTests(name: String, script: String, what: String) = npmRun(name, script, what).also { task ->
    task.configure {
        // The bot language's compiler (target/wasm), which the tests load; prettier, eslint and tsc never read it, and
        // start without waiting for its build.
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
        // The server's quest list and quest code, which the quest stages' table is checked against
        // (gamedata/questScan.ts).
        inputs.files(
            rootDir.resolve("world/src/main/resources/fastrsc/world/quests/quest-plugins.tsv"),
            rootDir.resolve("content-api/src/main/java/fastrsc/content/api/constants/Quests.java"),
            fileTree(rootDir.resolve("content/src/main/java/fastrsc/content/plugins")),
        ).withPropertyName("quests").withPathSensitivity(PathSensitivity.RELATIVE)
        // The stock GUI's assets the map's tests load from target/stock (world/stock/testAssets.ts).
        inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
        // The public mode's skips (lab/bots/game/nodeWorld.ts), listed where buildSrc's MissingInputsReport reads a
        // test task's: relative, as the environment is the task's input.
        val missing = layout.buildDirectory.dir("missing-inputs/$name")
        environment.put("FASTRSC_PUBLIC", fastrsc.gradle.TestInputs.publicMode(project).toString())
        environment.put("FASTRSC_MISSING_INPUTS", missing.get().asFile.relativeTo(projectDir).path)
        outputs.dir(missing).withPropertyName("missingInputs")
        // Each test's result as JUnit XML too, beside the Java tests' (a check's runner sends them back, gh-check
        // counts them): node's junit reporter beside its own, set for the test runner only.
        val junit = layout.buildDirectory.dir("test-results/$name")
        environment.put("NODE_OPTIONS", "--test-reporter=spec --test-reporter-destination=stdout " +
            "--test-reporter=junit --test-reporter-destination=" + junit.get().asFile.relativeTo(projectDir).path +
            "/TEST-node.xml")
        outputs.dir(junit).withPropertyName("junit")
        // The most its processes hold at once (tools/checks/shard.gradle's slots): node --test runs a file in each of
        // one fewer processes than the processors, each up to V8's default heap, 4 GB, which the world's tests reach.
        extensions.extraProperties["checks.memory"] = maxOf(1, Runtime.getRuntime().availableProcessors() - 1) * 4096L
        doFirst {
            missing.get().asFile.deleteRecursively()
            junit.get().asFile.deleteRecursively()
            junit.get().asFile.mkdirs()
        }
    }
}

val test = nodeTests("test", "test", "The unit tests but the world's (node --test)")
test.configure {
    // A test that spins never yields to node's own timeout (testTiers.ts's --test-timeout): the tier, under 30 s on a
    // runner, fails here instead of holding it.
    timeout.set(java.time.Duration.ofMinutes(10))
}
val worldTest = nodeTests("worldTest", "test:world", "The unit tests that boot the lab's world, and the long runs")
worldTest.configure {
    // As test's: the tier, about 4 minutes on a runner.
    timeout.set(java.time.Duration.ofMinutes(20))
    inputs.files(worldModule, labBundle, labNav, labPlace).withPropertyName("world")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(walkerWasm).withPropertyName("walker").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(engineWasm).withPropertyName("engine").withPathSensitivity(PathSensitivity.RELATIVE)
}
val checks = listOf(lint, typecheck, test, worldTest)
tasks.check { dependsOn(checks) }

/** Page `page`'s production bundle at `base`, into `out`. */
fun bundleTask(name: String, page: String, base: String, out: Provider<Directory>, what: String) =
    tasks.register<PnpmTask>(name) {
        description = what
        group = "build"
        usesService(nodeSlots())
        dependsOn(PNPM_INSTALL, stockAssets)
        // After the checks when a build runs both (check, build); a build of the jar alone (a deployment's) runs neither.
        mustRunAfter(lint, typecheck)
        workingDir.set(projectDir)
        args.set(listOf("exec", "vite", "build"))
        environment.putAll(npmQuiet)
        environment.put("PAGE", page)
        environment.put("BASE", base)
        // Relative, as the environment is the task's input: a bundle built in another checkout is reused.
        environment.put("STATIC_OUT", out.map { it.asFile.relativeTo(projectDir).path })
        inputs.property("node", nodeVersion)
        inputs.files(sources).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(walkerWasm).withPropertyName("walker").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(engineWasm).withPropertyName("engine").withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.dir(out).withPropertyName("bundle")
        outputs.cacheIf { true }
    }

// target/pages/<page>/: index.html and assets/, which :web puts in its jar under fastrsc/web/pages/.
val pagesDir = layout.buildDirectory.dir("pages")
val bundles = pages.map { (page, path) ->
    bundleTask(
        "bundle${page.replaceFirstChar(Char::uppercase)}", page, if (path == "/") path else "$path/",
        pagesDir.map { it.dir(page) }, "The $page page's production bundle, served at $path.",
    )
}
val bundle = tasks.register("bundle") {
    description = "Every page's production bundle."
    group = "build"
    dependsOn(bundles)
}
tasks.assemble { dependsOn(bundle) }

configurations.consumable("pages")
artifacts {
    add("pages", pagesDir) { builtBy(bundles) }
}

// target/local-page/: the page the bot engine on a player's machine serves on its control port (src/local,
// docs/self-hosted-bots.md §5), which the release puts beside fastrsc-bots in its zip, as page/.
val localPageDir = layout.buildDirectory.dir("local-page")
val bundleLocal = bundleTask(
    "bundleLocal", "local", "/", localPageDir,
    "The page the bot engine on a player's machine serves, its bots and its lab.",
)
tasks.assemble { dependsOn(bundleLocal) }

configurations.consumable("localPage")
artifacts {
    add("localPage", localPageDir) { builtBy(bundleLocal) }
}

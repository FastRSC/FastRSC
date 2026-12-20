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
// target/walker/, which lab/bots/game/walker.ts loads.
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

// The game world built for WebAssembly by :sandbox (docs/wasm-sandbox.md), for the lab's tests (lab/bots/game): in
// target/sandbox/ the module and its runtime, and in target/lab-bundle/<realm>/ the bundle of each realm's world on the
// test data root. The page runs its realm's, from the realm's bake.
val worldModuleScope = configurations.dependencyScope("worldModule")
val worldModuleFiles = configurations.resolvable("worldModuleFiles") { extendsFrom(worldModuleScope.get()) }
val labBundleScope = configurations.dependencyScope("labBundle")
val labBundleFiles = configurations.resolvable("labBundleFiles") { extendsFrom(labBundleScope.get()) }
val labNavScope = configurations.dependencyScope("labNav")
val labNavFiles = configurations.resolvable("labNavFiles") { extendsFrom(labNavScope.get()) }
dependencies {
    "worldModule"(project(":sandbox", "worldModule"))
    "labBundle"(project(":sandbox", "labBundle"))
    "labNav"(project(":realm-bake", "labNav"))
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
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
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
val test = npmRun("test", "test", "The unit tests (node --test)")
test.configure {
    // A test that spins never yields to node's own timeout (package.json's --test-timeout): the suite, 1 to 2 minutes on
    // a runner, fails here instead of holding it.
    timeout.set(java.time.Duration.ofMinutes(15))
    inputs.files(worldModule, labBundle, labNav).withPropertyName("world").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(walkerWasm).withPropertyName("walker").withPathSensitivity(PathSensitivity.RELATIVE)
    // The walker's view fixture, which lab/bots/game/stepView.test.ts writes byte for byte (none in a snapshot).
    inputs.files(rootProject.file("bot-lang-rs/walk/tests/view-fixture.json"))
        .withPropertyName("viewFixture").withPathSensitivity(PathSensitivity.RELATIVE)
    // The stock GUI's assets the map's tests load from target/stock (world/stock/testAssets.ts).
    inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
    // The public mode's skips (lab/bots/game/nodeWorld.ts), listed where buildSrc's MissingInputsReport reads a test
    // task's: relative, as the environment is the task's input.
    val missing = layout.buildDirectory.dir("missing-inputs/test")
    environment.put("FASTRSC_PUBLIC", fastrsc.gradle.TestInputs.publicMode(project).toString())
    environment.put("FASTRSC_MISSING_INPUTS", missing.get().asFile.relativeTo(projectDir).path)
    outputs.dir(missing).withPropertyName("missingInputs")
    // Each test's result as JUnit XML too, beside the Java tests' (a check's runner sends them back, gh-check counts
    // them): node's junit reporter beside its own, set for the test runner only.
    val junit = layout.buildDirectory.dir("test-results/test")
    environment.put("NODE_OPTIONS", "--test-reporter=spec --test-reporter-destination=stdout --test-reporter=junit " +
        "--test-reporter-destination=" + junit.get().asFile.relativeTo(projectDir).path + "/TEST-node.xml")
    outputs.dir(junit).withPropertyName("junit")
    doFirst {
        missing.get().asFile.deleteRecursively()
        junit.get().asFile.deleteRecursively()
        junit.get().asFile.mkdirs()
    }
}
val checks = listOf(lint, typecheck, test)
tasks.check { dependsOn(checks) }

// target/pages/<page>/: index.html and assets/, which :web puts in its jar under fastrsc/web/pages/.
val pagesDir = layout.buildDirectory.dir("pages")
val bundles = pages.map { (page, path) ->
    tasks.register<PnpmTask>("bundle${page.replaceFirstChar(Char::uppercase)}") {
        description = "The $page page's production bundle, served at $path."
        group = "build"
        usesService(nodeSlots())
        dependsOn(PNPM_INSTALL, stockAssets)
        // After the checks when a build runs both (check, build); a build of the jar alone (a deployment's) runs neither.
        mustRunAfter(lint, typecheck)
        workingDir.set(projectDir)
        args.set(listOf("exec", "vite", "build"))
        environment.putAll(npmQuiet)
        environment.put("PAGE", page)
        environment.put("BASE", if (path == "/") path else "$path/")
        // Relative, as the environment is the task's input: a bundle built in another checkout is reused.
        environment.put("STATIC_OUT", pagesDir.map { it.dir(page).asFile.relativeTo(projectDir).path })
        inputs.property("node", nodeVersion)
        inputs.files(sources).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(walkerWasm).withPropertyName("walker").withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.dir(pagesDir.map { it.dir(page) }).withPropertyName("bundle")
        outputs.cacheIf { true }
    }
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

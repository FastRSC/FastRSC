import com.github.gradle.node.npm.task.NpmTask
import com.github.gradle.node.npm.task.NpxTask
import groovy.json.JsonOutput

// The website's pages (docs/web-frontend.md), which :web serves: one Vite build per page, compiled with rsc-map-renderer's
// viewer (@world3d) and live map (@livemap) from the sources of the checkout fastrsc.mapRenderer names (the vendored
// rsc-map-renderer/ unless -P says another), as the bot's runner compiles them. Node.js and the npm tasks are that
// checkout's npm-packages plugin's (settings.gradle.kts).
plugins {
    id("npm-packages")
}

val renderer = rootDir.resolve(providers.gradleProperty("fastrsc.mapRenderer").get()).normalize()
val viewer = renderer.resolve("viewer")
val liveMap = renderer.resolve("live-map-web")
val nodeVersion = node.version

/** Each page: its directory under src/, and the path :web serves it at (WebMain.PAGES). */
val pages = mapOf("home" to "/", "world" to "/map", "lab" to "/lab/bots")

val ci = npmCi("npmCi", projectDir)
// The pages compile the viewer's and the live map's sources, which import from their own packages' node_modules.
val sourcePackagesCi = listOf(":live-map-web:viewerNpmCi", ":live-map-web:npmCi")
    .map { gradle.includedBuild("rsc-map-renderer").task(it) }

// Where the checkout is, for what reads it outside Gradle: tsconfig.json extends target/renderer/tsconfig.json (the
// aliases, and the libraries' ambient declarations, which no import reaches), and vite.config.ts and eslint.config.js
// read target/renderer/renderer.json (renderer.ts).
val rendererDir = layout.buildDirectory.dir("renderer")
val rendererConfig = tasks.register("renderer") {
    description = "Writes where the rsc-map-renderer checkout is, for tsc, eslint and Vite."
    val root = renderer.absolutePath
    val stock = layout.buildDirectory.dir("stock").get().asFile
    inputs.property("stock", stock.absolutePath)
    val out = rendererDir
    val declarations = files(viewer.resolve("src"), liveMap.resolve("src")).asFileTree.matching { include("**/*.d.ts") }
    inputs.property("root", root)
    inputs.files(declarations).withPropertyName("declarations").withPathSensitivity(PathSensitivity.ABSOLUTE)
    outputs.dir(out).withPropertyName("config")
    doLast {
        val dir = out.get().asFile
        dir.mkdirs()
        dir.resolve("renderer.json").writeText(JsonOutput.prettyPrint(JsonOutput.toJson(mapOf("root" to root))) + "\n")
        val aliases = mapOf(
            "@world3d" to listOf("$root/viewer/src/index.ts"),
            "@world3d/*" to listOf("$root/viewer/src/*"),
            "@livemap" to listOf("$root/live-map-web/src/index.ts"),
            "@livemap/*" to listOf("$root/live-map-web/src/*"),
            "@stock/*" to listOf("${stock.absolutePath}/*"),
        )
        val tsconfig = mapOf(
            "compilerOptions" to mapOf("paths" to aliases),
            "files" to declarations.files.map { it.absolutePath }.sorted(),
        )
        dir.resolve("tsconfig.json").writeText(JsonOutput.prettyPrint(JsonOutput.toJson(tsconfig)) + "\n")
    }
}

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

// The game world built for WebAssembly by :sandbox (docs/wasm-sandbox.md), for the lab's tests (lab/bots/game): in
// target/sandbox/ the module and its runtime, and in target/lab-bundle/<realm>/ the bundle of each realm's world on the
// test data root. The page runs its realm's, from the realm's bake.
val worldModuleScope = configurations.dependencyScope("worldModule")
val worldModuleFiles = configurations.resolvable("worldModuleFiles") { extendsFrom(worldModuleScope.get()) }
val labBundleScope = configurations.dependencyScope("labBundle")
val labBundleFiles = configurations.resolvable("labBundleFiles") { extendsFrom(labBundleScope.get()) }
dependencies {
    "worldModule"(project(":sandbox", "worldModule"))
    "labBundle"(project(":sandbox", "labBundle"))
}
val worldModule = tasks.register<Sync>("worldModule") {
    description = "Copies the world's WebAssembly module and its runtime into target/sandbox, for the lab's tests."
    from(worldModuleFiles)
    into(layout.buildDirectory.dir("sandbox"))
}
val labBundle = tasks.register<Sync>("labBundle") {
    description = "Copies the lab's tests' world bundles to target/lab-bundle/<realm>/world.bundle."
    from(labBundleFiles) { rename { "world.bundle" } }
    into(layout.buildDirectory.dir("lab-bundle"))
}

val sources = files(npmSources(projectDir), npmSources(viewer), npmSources(liveMap))

/** `npm run <script>` over the pages' sources and the libraries' they compile, passed once for those sources. */
fun npmRun(name: String, script: String, what: String): TaskProvider<NpmTask> {
    val marker = layout.buildDirectory.file("checks/$name")
    return tasks.register<NpmTask>(name) {
        description = "$what over the website's pages."
        group = "verification"
        usesService(nodeSlots())
        dependsOn(ci, sourcePackagesCi, rendererConfig, stockAssets)
        workingDir.set(projectDir)
        args.set(listOf("run", "--silent", script))
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
        environment.putAll(npmQuiet)
        inputs.property("node", nodeVersion)
        inputs.files(sources).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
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
    inputs.files(worldModule, labBundle).withPropertyName("world").withPathSensitivity(PathSensitivity.RELATIVE)
    // The stock GUI's assets the map's tests load from target/stock (world/stock/testAssets.ts).
    inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
    // The public mode's skips (lab/bots/game/nodeWorld.ts), listed where buildSrc's MissingInputsReport reads a test
    // task's: relative, as the environment is the task's input.
    val missing = layout.buildDirectory.dir("missing-inputs/test")
    environment.put("FASTRSC_PUBLIC", fastrsc.gradle.TestInputs.publicMode(project).toString())
    environment.put("FASTRSC_MISSING_INPUTS", missing.get().asFile.relativeTo(projectDir).path)
    outputs.dir(missing).withPropertyName("missingInputs")
    doFirst { missing.get().asFile.deleteRecursively() }
}
val checks = listOf(lint, typecheck, test)
tasks.check { dependsOn(checks) }

// target/pages/<page>/: index.html and assets/, which :web puts in its jar under fastrsc/web/pages/.
val pagesDir = layout.buildDirectory.dir("pages")
val bundles = pages.map { (page, path) ->
    tasks.register<NpxTask>("bundle${page.replaceFirstChar(Char::uppercase)}") {
        description = "The $page page's production bundle, served at $path."
        group = "build"
        usesService(nodeSlots())
        dependsOn(ci, sourcePackagesCi, rendererConfig, stockAssets)
        // After the checks when a build runs both (check, build); a build of the jar alone (a deployment's) runs neither.
        mustRunAfter(lint, typecheck)
        workingDir.set(projectDir)
        command.set("vite")
        args.set(listOf("build"))
        environment.putAll(npmQuiet)
        environment.put("PAGE", page)
        environment.put("BASE", if (path == "/") path else "$path/")
        // Relative, as the environment is the task's input: a bundle built in another checkout is reused.
        environment.put("STATIC_OUT", pagesDir.map { it.dir(page).asFile.relativeTo(projectDir).path })
        inputs.property("node", nodeVersion)
        inputs.files(sources).withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(stockAssets).withPropertyName("stock").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(compilerWasm).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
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

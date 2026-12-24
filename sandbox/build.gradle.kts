import java.lang.reflect.Modifier
import org.gradle.kotlin.dsl.support.serviceOf

// The game world compiled to WebAssembly (docs/wasm-sandbox.md): the server's own classes, unchanged, and its seams wired
// for a world with no sockets, disk or AWT (fastrsc.sandbox), compiled by TeaVM to WasmGC over the class library in
// :sandbox:classlib. `generateWasmGC` writes build/generated/teavm/wasm-gc/world.wasm; `wasmRuntime`, the runtime that loads
// it; `worldBundle`, the data it boots from.
plugins {
    java
    id("org.teavm") version "0.17.1"
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
    // teavm-classlib declares a Java 17 runtime: its compiler's, not that of the classes compiled against it.
    disableAutoTargetJvm()
}

// The Node.js the determinism check runs the module in (settings.gradle.kts's Node.js repository).
val nodeVersion = "26.2.0"
val node = configurations.create("node") {
    isCanBeConsumed = false
    isCanBeResolved = true
}

// TeaVM's core, whose WasmGC runtime (the readable one) loads the module.
val teavmRuntime = configurations.create("teavmRuntime") {
    isCanBeConsumed = false
    isCanBeResolved = true
}

// TeaVM's annotation processor, which the plugin adds, is for libraries that ship TeaVM extensions; this module ships none.
configurations.named("annotationProcessor") {
    withDependencies { removeIf { it.group == "org.teavm" } }
}

val classlib = configurations.create("classlib") {
    isCanBeConsumed = false
    isCanBeResolved = true
}

dependencies {
    implementation(project(":server"))
    implementation(project(":content"))
    teavm(teavm.libs.jsoApis)
    classlib(project(":sandbox:classlib"))
    node(group = "org.nodejs", name = "node", version = nodeVersion, classifier = "linux-x64", ext = "tar.gz")
    teavmRuntime("org.teavm:teavm-core:0.17.1") { isTransitive = false }

    testImplementation(project(":harness"))
    testImplementation(project(":test-inputs"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

// Every resource the world's modules hold, for TeaVM to embed (fastrsc.sandbox.compiler.Resources).
val resourceList = tasks.register("resourceList") {
    description = "Lists the world's class path resources, which the WebAssembly module embeds."
    val roots = listOf("world", "server", "content-api", "content").map { rootProject.file("$it/src/main/resources") }
    val out = layout.buildDirectory.file("generated/resource-list/fastrsc/sandbox/compiler/resources.txt")
    inputs.files(roots).withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(out)
    doLast {
        val names = roots.filter { it.isDirectory }.flatMap { root ->
            root.walkTopDown().filter { it.isFile }.map { it.relativeTo(root).invariantSeparatorsPath }
                .filterNot { it.startsWith("META-INF/") }.toList()
        }.sorted()
        out.get().asFile.writeText(names.joinToString("\n", postfix = "\n"))
    }
}
sourceSets.named("teavm") {
    resources.srcDir(resourceList.map { layout.buildDirectory.dir("generated/resource-list").get() })
}

teavm {
    wasmGC {
        mainClass = "fastrsc.sandbox.wasm.Exports"
        targetFileName = "world.wasm"
        asyncEnabled = true
        // -Psandbox.debug: names kept, for a readable stack trace.
        obfuscated = !providers.gradleProperty("sandbox.debug").isPresent
        debugInformation = providers.gradleProperty("sandbox.debug").isPresent
        optimization = org.teavm.gradle.api.OptimizationLevel.AGGRESSIVE
        outOfProcess = true
        processMemory = 3072
    }
}

val wasmDir = layout.buildDirectory.dir("generated/teavm/wasm-gc")

// The class library's conformance program (fastrsc.sandbox.conformance.Conformance), compiled as the world is: every
// option and the class path generateWasmGC has, another main class and file.
val generateConformance = tasks.register<org.teavm.gradle.tasks.GenerateWasmGCTask>("generateConformance") {
    description = "TeaVM: the class library's conformance program to WasmGC."
    val world = tasks.named<org.teavm.gradle.tasks.GenerateWasmGCTask>("generateWasmGC").get()
    group = world.group
    org.teavm.gradle.tasks.GenerateWasmGCTask::class.java.methods
        .filter { it.parameterCount == 0 && it.name.startsWith("get") && Modifier.isAbstract(it.modifiers) }
        .forEach { getter ->
            val value = getter.invoke(world)
            @Suppress("UNCHECKED_CAST")
            when (val own = getter.invoke(this)) {
                is ConfigurableFileCollection -> own.from(value as FileCollection)
                is DirectoryProperty -> own.set(value as DirectoryProperty)
                is RegularFileProperty -> own.set(value as RegularFileProperty)
                is Property<*> -> (own as Property<Any>).set(value as Property<Any>)
                is ListProperty<*> -> (own as ListProperty<Any>).set(value as ListProperty<Any>)
                is MapProperty<*, *> -> (own as MapProperty<Any, Any>).set(value as MapProperty<Any, Any>)
                is SetProperty<*> -> (own as SetProperty<Any>).set(value as SetProperty<Any>)
                else -> error("${getter.name}: ${own?.javaClass} is not copied; say how")
            }
        }
    mainClass = "fastrsc.sandbox.conformance.Conformance"
    targetFileName = "conformance.wasm"
    outputDir = layout.buildDirectory.dir("generated/teavm/conformance").map { it.asFile }
}

// TeaVM's runtime, its green threads resumed off a MessageChannel rather than setTimeout(0), which a browser clamps to
// 4 ms once timeouts nest and Node to 1 ms: a tick waits on the world's own thread, so every wait would cost that much.
val wasmRuntime = tasks.register("wasmRuntime") {
    description = "TeaVM's WasmGC runtime for the world's module, its green threads resumed without timer clamping."
    val core = objects.fileCollection().from(teavmRuntime)
    val archives = project.serviceOf<ArchiveOperations>()
    val out = layout.buildDirectory.file("wasm/world-runtime.js")
    inputs.files(core)
    outputs.file(out)
    doLast {
        var s = archives.zipTree(core.singleFile).matching { include("org/teavm/backend/wasm/wasm-gc-runtime.js") }.singleFile.readText()
        fun swap(old: String, new: String) {
            require(old in s) { "TeaVM's runtime has changed: no \"${old.lines().first().trim()}\"" }
            s = s.replace(old, new)
        }
        swap("        const dt = Math.max(0, time - Date.now());\n        return setTimeout(() => {",
            "        const dt = Math.max(0, time - Date.now());\n        return (dt === 0 ? soon : setTimeout)(() => {")
        swap("      kill(id) {\n        clearTimeout(id);",
            "      kill(id) {\n        if (typeof id === \"number\" && id < 0) {\n          soonQueue.delete(id);\n          return;\n        }\n        clearTimeout(id);")
        swap("  function asyncImports(imports, context) {", """
            |  const soonQueue = new Map();
            |  let soonNext = -1;
            |  const soonChannel = new MessageChannel();
            |  soonChannel.port1.onmessage = (e) => {
            |    const fn = soonQueue.get(e.data);
            |    if (fn !== undefined) {
            |      soonQueue.delete(e.data);
            |      fn();
            |    }
            |  };
            |  function soon(fn) {
            |    const id = soonNext--;
            |    soonQueue.set(id, fn);
            |    soonChannel.port2.postMessage(id);
            |    return id;
            |  }
            |  function asyncImports(imports, context) {""".trimMargin())
        out.get().asFile.writeText("// TeaVM's WasmGC runtime (https://teavm.org, Apache-2.0: sandbox/classlib/LICENSE-teavm), its green\n"
            + "// threads resumed through a message channel in place of a clamped timer.\n" + s)
    }
}

// What a JVM running a world needs: the content's scripts run on the JDK's continuations.
val worldJvm = listOf("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "--enable-native-access=ALL-UNNAMED")

// A world's data bundle (fastrsc.sandbox.WorldBundle), for its WebAssembly module to boot from: the world files of
// -Psandbox.dataRoot (the test data root when not given) and its confs -Psandbox.confs (comma-separated, default.conf when
// not given), with an RSA key pair made for the bundle alone. Written to build/bundle/world-<hash>.bundle.
val worldBundle = tasks.register<JavaExec>("worldBundle") {
    description = "Writes a world's data bundle, content-hashed, with a key pair of its own."
    group = "build"
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "fastrsc.sandbox.WorldBundle"
    val root = providers.gradleProperty("sandbox.dataRoot").orNull?.let { file(it) }
        ?: fastrsc.gradle.TestInputs.path(project, "fastrsc.dataRoot")
    val confs = providers.gradleProperty("sandbox.confs").getOrElse("default.conf").split(",").map { it.trim() }.filter { it.isNotEmpty() }
    val out = layout.buildDirectory.dir("bundle").get().asFile
    args(listOf(root?.path ?: "", out.path) + confs)
    doFirst { check(root != null && root.isDirectory) { "no data root: -Psandbox.dataRoot=<dir>" } }
    outputs.dir(out)
    // What it reads of the data root is known only once a world has booted from it.
    doNotTrackState("reads what a world reads of the data root")
    maxHeapSize = "512m"
    jvmArgs(worldJvm)
}

// The lab's tests' worlds (web/frontend's lab/bots/game), a bundle a realm, each written to
// build/lab-bundle/<realm>/world-<hash>.bundle: radium's conf, uranium.conf, and kimchi's, rsccoleslaw.conf, on the test
// data root. One JVM boots one realm: its skill table is the JVM's.
fun labBundle(realm: String, conf: String) = tasks.register<JavaExec>("labBundle${realm.replaceFirstChar { it.uppercase() }}") {
    description = "Writes the bot lab's tests' $realm world bundle: $conf on the test data root."
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "fastrsc.sandbox.WorldBundle"
    fastrsc.gradle.TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val root = fastrsc.gradle.TestInputs.path(project, "fastrsc.dataRoot")
    val out = layout.buildDirectory.dir("lab-bundle/$realm")
    argumentProviders.add(CommandLineArgumentProvider { listOf(root?.path ?: "", out.get().asFile.path, conf) })
    // The argument provider is no input: the conf is, so that the two realms' tasks are not each other's from the cache.
    inputs.property("conf", conf)
    outputs.dir(out).withPropertyName("bundle")
    outputs.cacheIf { true }
    // A public build's empty folder is no strict build's result.
    val publicMode = fastrsc.gradle.TestInputs.publicMode(project)
    inputs.property("public", publicMode)
    doFirst {
        // The folder holds this bundle alone, so that no earlier one is read in its place.
        out.get().asFile.deleteRecursively()
        // In the public mode, with no test data root, there is no bundle, and the tests that need the root skip
        // (web/frontend's lab tests among them, nodeWorld.ts).
        if (publicMode && root?.isDirectory != true) throw StopExecutionException("no test data root (-Pfastrsc.public)")
        check(root != null && root.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" }
    }
    maxHeapSize = "512m"
    jvmArgs(worldJvm)
}
val labBundles = listOf(labBundle("radium", "uranium.conf"), labBundle("kimchi", "rsccoleslaw.conf"))

// What other builds take of this one: the module and its runtime (web/frontend's lab page), the bundle maker's class path
// (web's mapBake), and the lab's tests' bundle.
configurations.consumable("worldModule")
configurations.consumable("worldBundleTool") { extendsFrom(configurations.runtimeClasspath.get()) }
configurations.consumable("labBundle")
artifacts {
    add("worldModule", wasmDir.map { it.file("world.wasm") }) { builtBy("generateWasmGC") }
    add("worldModule", layout.buildDirectory.file("wasm/world-runtime.js")) { builtBy(wasmRuntime) }
    add("worldBundleTool", tasks.jar)
    add("labBundle", layout.buildDirectory.dir("lab-bundle")) { builtBy(labBundles) }
}

val nodeDist = tasks.register<Sync>("nodeDist") {
    description = "Unpacks the Node.js the determinism check runs the module in."
    val archive = objects.fileCollection().from(node)
    from({ tarTree(archive.singleFile) })
    into(layout.buildDirectory.dir("node"))
}

tasks.named<org.teavm.gradle.tasks.GenerateWasmGCTask>("generateWasmGC") {
    // The class library's classes ahead of TeaVM's, which they replace by name: TeaVM reads a class from the first entry
    // of the class path that has it.
    val rest = classpath.from.toList()
    classpath.setFrom(classlib, rest)
    // Its inputs are the class path and the plugin's options, so a module built from the same ones comes from the cache.
    outputs.cacheIf { true }
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "1g"
    // A JVM holds one skill table, and the recordings' realms have different ones: a JVM a class.
    forkEvery = 1
    dependsOn("generateWasmGC", generateConformance, wasmRuntime, nodeDist)
    fastrsc.gradle.TestInputs.declare(this, "sandbox.recordings") { withPathSensitivity(PathSensitivity.RELATIVE) }
    systemProperty("user.timezone", "UTC")
    jvmArgs(worldJvm)
    val nodeHome = layout.buildDirectory.dir("node/node-v$nodeVersion-linux-x64")
    inputs.files(wasmDir.map { it.file("world.wasm") }, wasmRuntime).withPropertyName("module")
    inputs.file("src/main/js/replay.mjs").withPropertyName("replayJs")
    systemProperty("sandbox.wasm", wasmDir.get().file("world.wasm").asFile.path)
    systemProperty("sandbox.runtime", layout.buildDirectory.file("wasm/world-runtime.js").get().asFile.path)
    systemProperty("sandbox.node", nodeHome.get().file("bin/node").asFile.path)
    systemProperty("sandbox.replayJs", file("src/main/js/replay.mjs").path)
    inputs.files(generateConformance, "src/main/js/main.mjs").withPropertyName("conformance")
    systemProperty("sandbox.conformance", layout.buildDirectory.file("generated/teavm/conformance/conformance.wasm").get().asFile.path)
    systemProperty("sandbox.mainJs", file("src/main/js/main.mjs").path)
    // RetainedTest's world: the lab's radium bundle.
    val radium = labBundles.first()
    inputs.files(radium).withPropertyName("labBundle").withPathSensitivity(PathSensitivity.NONE)
    inputs.file("src/main/js/retained.mjs").withPropertyName("retainedJs")
    systemProperty("sandbox.labBundle", layout.buildDirectory.dir("lab-bundle/radium").get().asFile.path)
    systemProperty("sandbox.retainedJs", file("src/main/js/retained.mjs").path)
}

// The lab's bots are the hosted engine's (EngineConformanceTest, tagged "engine-conformance", left out of `test`): the
// lab's two modules on Node (web/frontend's lab/bots/game/conformance.ts, over what :web:frontend puts in its target/)
// and fastrsc-hosted on this JVM's world send the same commands for the same script, seed and start. A snapshot has no
// engine: in the public mode with none, check leaves it out.
val hostedEngineScope = configurations.dependencyScope("hostedEngine")
val hostedEngineFiles = configurations.resolvable("hostedEngineFiles") { extendsFrom(hostedEngineScope.get()) }
dependencies {
    "hostedEngine"(project(":bot-lang-rs", "hostedEngine"))
}
tasks.test {
    useJUnitPlatform {
        excludeTags("engine-conformance")
    }
}
val engineConformanceTest = tasks.register<Test>("engineConformanceTest") {
    description = "The lab's engine and world modules on Node, and fastrsc-hosted on a JVM's world, send the same commands."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("engine-conformance")
    }
    maxHeapSize = "1g"
    // The most its processes hold at once (tools/checks/shard.gradle's slots): its JVM, the lab's side on Node, and the
    // hosted engine's, 2.1 GB while it bakes Radium's table planner's files (its first run of these walker files).
    extensions.extraProperties["checks.memory"] = 4608L
    systemProperty("user.timezone", "UTC")
    jvmArgs(worldJvm)
    fastrsc.gradle.TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    dependsOn(nodeDist)
    val nodeHome = layout.buildDirectory.dir("node/node-v$nodeVersion-linux-x64")
    systemProperty("sandbox.node", nodeHome.get().file("bin/node").asFile.path)
    val engine: FileCollection = hostedEngineFiles.get()
    inputs.files(engine).withPropertyName("hostedEngine").withPathSensitivity(PathSensitivity.NONE)
    // What the lab's side reads in web/frontend's target/: the engine's and the compiler's modules, the world's and its
    // runtime, the realm's bundle, walker files and placement.
    val frontend = rootDir.resolve("web/frontend")
    val target = frontend.resolve("target")
    for (t in listOf("engineWasm", "compilerWasm", "worldModule", "labBundle", "labNav", "labPlace")) {
        dependsOn(":web:frontend:$t")
    }
    inputs.files(listOf("engine", "wasm", "sandbox", "lab-bundle/radium", "lab-nav/radium", "lab-place").map(target::resolve))
        .withPropertyName("labTarget").withPathSensitivity(PathSensitivity.RELATIVE)
    val lab = frontend.resolve("src/lab/bots")
    inputs.files(lab.resolve("lang"), lab.resolve("game/conformance.ts"), lab.resolve("game/engine.ts"),
        lab.resolve("game/module.ts"), lab.resolve("gamedata/defs.ts"), lab.resolve("scripts"))
        .withPropertyName("lab").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("sandbox.labConformance", lab.resolve("game/conformance.ts").path)
    systemProperty("sandbox.labDefs", lab.resolve("gamedata/defs.ts").path)
    systemProperty("sandbox.labScripts", lab.resolve("scripts").path)
    systemProperty("sandbox.labNav", target.resolve("lab-nav").path)
    systemProperty("sandbox.labPlace", target.resolve("lab-place").path)
    // The engine's table planner's files (fastrsc-hosted --tables), baked there by its first run of these walker files
    // and kept for the next.
    val tables = layout.buildDirectory.dir("hosted-tables")
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        listOf("-Dsandbox.hostedEngine=" + engine.singleFile.resolve("fastrsc-hosted").path,
            "-Dsandbox.hostedTables=" + tables.get().asFile.path)
    })
}
if (rootDir.resolve("bot-lang-rs/engine/lab/Cargo.toml").isFile || !fastrsc.gradle.TestInputs.publicMode(project)) {
    tasks.check {
        dependsOn(engineConformanceTest)
    }
}

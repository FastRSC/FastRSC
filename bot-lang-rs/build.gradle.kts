// The bot scripts' runtime in Rust (bot-lang-rs/src/lib.rs) and their compiler (compile/), and the walker bots share
// (walk/), private, which the published snapshots leave out: crates of the repository's cargo workspace (Cargo.toml). `check` runs their
// tests: the recorded ticks of the TypeScript interpreter the runtime replaced (tests/corpus.json.gz) replayed through
// the runtime, the compiler against its snapshot (compile/tests/snapshot.json, harness/compile-snapshot.ts), the walker on
// small maps of its own, and the compiler's fuzz target (fuzz/, built by cargo-fuzz on the fuzzing's runners) over its
// seeds.
plugins {
    base
}

// The workspace's Rust (rust-toolchain.toml), installed by launcher-rs's task: two rustup installs at once fail on each
// other's files. The workspace's target/ is cargo's: CARGO_TARGET_DIR, else the root's.
val rustToolchain = ":launcher-rs:rustToolchain"
val target = rootProject.layout.projectDirectory.dir(providers.environmentVariable("CARGO_TARGET_DIR").getOrElse("target"))

/**
 * The folders whose paths rustc would write into a WebAssembly module the pages publish (panic locations, file!()), each
 * as a fixed name, as tools/launcher/remap-paths gives the release's programs: the home directory as ~, then the
 * checkout as /fastrsc, cargo's home as /cargo, rustup's as /rustup and cargo's target folder as /target (of several
 * that match, rustc takes the last). Flags cargo joins to .cargo/config.toml's for the target; not an input, as the
 * module is the same wherever it is built.
 */
fun Exec.remapPaths() {
    val home = System.getProperty("user.home")
    val remaps = listOf(
        home to "~",
        rootDir.path to "/fastrsc",
        (System.getenv("CARGO_HOME") ?: "$home/.cargo") to "/cargo",
        (System.getenv("RUSTUP_HOME") ?: "$home/.rustup") to "/rustup",
        target.asFile.path to "/target",
    )
    environment(
        "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS",
        remaps.joinToString(" ") { (from, to) -> "--remap-path-prefix=$from=$to" },
    )
}

/** The walker's open crates, which it and the engine build on: the view a host fills, a realm's inputs, and the trait
 * over the walker's calls with the data they carry. */
fun openWalkerData() =
    listOf(
        fileTree("view/src"), file("view/Cargo.toml"), fileTree("inputs/src"), file("inputs/Cargo.toml"),
        fileTree("walker/src"), file("walker/Cargo.toml"),
    )

/** The runtime's and the compiler's tests by cargo, ARGS after the two crates: what they read is every one's inputs. */
fun botLangTest(name: String, what: String, vararg args: String) = tasks.register<Exec>(name) {
    description = what
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine(listOf("cargo", "test", "--locked", "-p", "fastrsc-bot-lang", "-p", "fastrsc-bot-lang-compile") + args)
    inputs.files(
        fileTree("src"), fileTree("tests"), fileTree("benches"), fileTree("compile/src"), fileTree("compile/tests"),
        fileTree("compile/examples"),
        fileTree("fuzz/src"), fileTree("fuzz/seeds"), fileTree("harness/scripts"),
        "compile/build.rs", "compile/Cargo.toml", "build.rs", "Cargo.toml",
        fileTree("view/tests"), openWalkerData(),
        // The script ruler's probes, which compile/tests/ruler_probes.rs compiles (the lab's: a snapshot has none).
        fileTree("ruler/probes") { include("*.ts") },
        "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
        "../web/frontend/src/lab/bots/scripts",
        "../backbone/src/main/java/fastrsc/backbone/admin/HostedBots.java",
        "../rust/backbone/src/hosted_bots.rs",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    fastrsc.gradle.Cargo.cachedTest(this)
}

// The long runs, which the crates' manifests leave out of `cargo test` (test = false) and the quick check leaves to the
// full check (tools/checks/quick.tsv): the runtime against the interpreter's recorded ticks, memory, text against
// node's vectors, and the fuzz target over its seeds; cargoTest the rest.
// With the view a bot host fills the walker (view/), open beside the closed walker.
val cargoTest = botLangTest(
    "cargoTest", "the bot runtime's, compiler's and the walker's open crates' tests, by cargo, but the long runs",
    "-p", "fastrsc-bot-view", "-p", "fastrsc-bot-inputs", "-p", "fastrsc-bot-walker",
)
val cargoLongTest = botLangTest(
    "cargoLongTest", "the bot runtime's and compiler's long runs, by cargo",
    "--test", "equivalence", "--test", "memory", "--test", "text", "--test", "fuzz_seeds",
)

tasks.check {
    dependsOn(cargoTest, cargoLongTest)
}

// A snapshot has no walk/, and only the public mode builds without it.
if (file("walk/Cargo.toml").isFile || !fastrsc.gradle.TestInputs.publicMode(project)) {
    val walkTest = tasks.register<Exec>("walkTest") {
        description = "the walker's tests, by cargo"
        group = "verification"
        dependsOn(rustToolchain)
        val walk = file("walk")
        workingDir = walk
        commandLine("cargo", "test", "--locked")
        inputs.files(fileTree("walk") { exclude("target/**") }, openWalkerData())
            .withPropertyName("walker").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        fastrsc.gradle.Cargo.cachedTest(this)
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
    // The hosted bot engine (engine/), built on the walker: its buckets, view tables and host.
    val engineTest = tasks.register<Exec>("engineTest") {
        description = "the hosted bot engine's tests, by cargo"
        group = "verification"
        dependsOn(rustToolchain)
        val walker = file("walk/Cargo.toml")
        workingDir = file("engine")
        // With the self-hosted mode (src/selfhosted), whose links are the launcher's, and both walkers: the one linked
        // in and its module in the sandbox (src/walker), held to the same commands (fleet/tests/walkers.rs).
        commandLine("cargo", "test", "--locked", "-p", "fastrsc-bot-engine", "--features", "selfhosted,native-walker")
        dependsOn("walkerWasm")
        val module = target.file("wasm32-unknown-unknown/wasm/walk.wasm")
        inputs.file(module).withPropertyName("walkerModule").withPathSensitivity(PathSensitivity.NONE)
        inputs.files(
            fileTree("engine/src"), fileTree("engine/tests"), "engine/Cargo.toml", "engine/build.rs", fileTree("src"),
            "build.rs",
            "Cargo.toml",
            // The engine's dependency graph by build (engine/tests/no_walker.rs).
            "../Cargo.toml", "../Cargo.lock",
            // fastrsc-hosted compiles its script (the socket feature).
            fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
            "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/scripts",
            fileTree("walk") { exclude("target/**") }, openWalkerData(),
            "../web/frontend/src/lab/bots/gamedata/defs.ts",
            // fastrsc-bots' sleep words (src/bin/fastrsc-bots).
            "../clients/plutonium/data/Words.json",
            // The link's frames as the server's side makes them (engine/src/link/frames.rs).
            "../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt",
            // The views of a crowd as the server makes them (engine/src/seen.rs).
            "../server/src/test/resources/fastrsc/server/view/engine-crowd-vectors.txt",
            // A seat's link beside what its client was shown (engine/src/fleet/tests/shown.rs).
            "../server/src/test/resources/fastrsc/server/hosted-shown-vectors.txt.gz",
            "../server/src/test/resources/fastrsc/server/hosted-crowd-vectors.txt.gz",
            // The link's wire as the server's side writes it (rust/engine-link's wire, engine/src/link/frames.rs).
            "../rust/engine-link/src",
            // The self-hosted mode's links and the launcher's sign-in and control port (engine/src/selfhosted).
            "../rust/botlink/src", "../rust/botlink/Cargo.toml",
            fileTree("../launcher-rs/src"), "../launcher-rs/Cargo.toml", "../launcher-rs/build.rs",
            "../launcher-rs/THIRD-PARTY.txt",
            // fastrsc-bots' third-party notices, built in (engine/build.rs).
            "engine/THIRD-PARTY.txt",
        )
            .withPropertyName("engine").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        fastrsc.gradle.Cargo.cachedTest(this)
        doFirst {
            if (!walker.isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
            environment("FASTRSC_WALK_WASM", module.asFile.absolutePath)
        }
    }
    // The deployment's process with the engine beside its worlds (engine/deploy): built on the engine, the daemon and
    // the server, its inputs deploymentHosted's.
    val deploymentHostedTest = tasks.register<Exec>("deploymentHostedTest") {
        description = "the tests of the deployment's process with the hosted engine, fastrsc-deployment-hosted, by cargo"
        group = "verification"
        dependsOn(rustToolchain)
        val walker = file("walk/Cargo.toml")
        workingDir = file("engine/deploy")
        commandLine("cargo", "test", "--locked", "-p", "fastrsc-deployment-hosted")
        inputs.files(
            fileTree("engine") { exclude("target/**", "lab/**") }, fileTree("src"), "build.rs", "Cargo.toml",
            fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
            "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/scripts",
            fileTree("walk") { exclude("target/**") }, openWalkerData(),
            fileTree("../rust") { exclude("**/target/**", "build/**", "**/tests/**") },
            "../Cargo.toml", "../Cargo.lock",
            // Its tests' defs (engine/deploy/src/lib.rs).
            "../web/frontend/src/lab/bots/gamedata/defs.ts",
        ).withPropertyName("deployment").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        fastrsc.gradle.Cargo.cachedTest(this)
        doFirst {
            if (!walker.isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
    tasks.check {
        dependsOn(walkTest, engineTest, deploymentHostedTest)
    }
}

val wasmTarget = tasks.register<fastrsc.gradle.RustToolchain>("wasmTarget") {
    description = "the WebAssembly target of rust-toolchain.toml's Rust, added by rustup where it is missing"
    dependsOn(rustToolchain)
    toolchainFile = rootProject.layout.projectDirectory.file("rust-toolchain.toml")
    targets.add("wasm32-unknown-unknown")
}

// The compiler as the lab's pages load it (web/frontend/src/lab/bots/lang/compiler.ts): the wasm profile's build.
val compilerWasmFile = target.file("wasm32-unknown-unknown/wasm/bot_lang_compile.wasm")
val compilerWasm = tasks.register<Exec>("compilerWasm") {
    description = "the bot language's compiler, built for WebAssembly"
    group = "build"
    dependsOn(wasmTarget)
    workingDir = projectDir
    commandLine(
        "cargo", "build", "--locked", "--profile", "wasm", "--target", "wasm32-unknown-unknown",
        "-p", "fastrsc-bot-lang-compile",
    )
    remapPaths()
    inputs.files(
        fileTree("src"), fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml", "build.rs", "Cargo.toml",
        "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
        "../web/frontend/src/lab/bots/scripts/library.ts", "../web/frontend/src/lab/bots/scripts/bot.d.ts",
        "../web/frontend/src/lab/bots/scripts/language.d.ts", "../web/frontend/src/lab/bots/scripts/kimchi.d.ts",
        "../web/frontend/src/lab/bots/scripts/config.d.ts", "../web/frontend/src/lab/bots/scripts/defs",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.file(compilerWasmFile)
    // Its inputs are the crates' sources, the lock file, the toolchain's pin, the two files build.rs reads, and the
    // library and the declarations, which the compiler embeds.
    outputs.cacheIf { true }
}

configurations.consumable("compilerWasm")
artifacts {
    add("compilerWasm", compilerWasmFile) { builtBy(compilerWasm) }
}

// The walker as the lab's pages load it: src/ffi.rs's C ABI (web/frontend/src/lab/bots/game/walker.ts), with
// its hosted world's planner and the routes read-out the lab's Route panel lists (the routes feature, which a host's
// native build leaves out), in one module, the wasm profile's build.
// Only its build reaches the published pages, never its source. A snapshot has no walk/: in the public mode the pages
// get an empty file in its place, which they read as no walker in the build; elsewhere a missing walk/ fails the build.
val hasWalker = file("walk/Cargo.toml").isFile || !fastrsc.gradle.TestInputs.publicMode(project)
val walkerWasmFile: Provider<RegularFile> =
    if (hasWalker) provider { target.file("wasm32-unknown-unknown/wasm/walk.wasm") }
    else layout.buildDirectory.file("no-walker/walk.wasm")
val walkerWasm = if (hasWalker) {
    tasks.register<Exec>("walkerWasm") {
        description = "the walker, built for WebAssembly"
        group = "build"
        dependsOn(wasmTarget)
        val walk = file("walk")
        workingDir = walk
        commandLine(
            "cargo", "build", "--locked", "--profile", "wasm", "--target", "wasm32-unknown-unknown", "--features",
            "ffi,routes",
        )
        remapPaths()
        inputs.files(
            fileTree("walk/src"), openWalkerData(), "walk/Cargo.toml",
        ).withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        outputs.file(walkerWasmFile)
        outputs.cacheIf { true }
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
} else {
    tasks.register("walkerWasm") {
        description = "no walker: an empty file in its place, for a snapshot's build"
        group = "build"
        val out = walkerWasmFile
        outputs.file(out)
        doLast { out.get().asFile.writeBytes(ByteArray(0)) }
    }
}

configurations.consumable("walkerWasm")
artifacts {
    add("walkerWasm", walkerWasmFile) { builtBy(walkerWasm) }
}

// The hosted engine as the lab's pages run their bots on it (engine/lab, web/frontend/src/lab/bots/game/engine.ts), the
// wasm profile's build. Its source is private, as the walker's is: a snapshot has no engine/, and in the public mode the
// pages get an empty file in its place, which they read as no bots in the build.
val hasEngine = file("engine/lab/Cargo.toml").isFile || !fastrsc.gradle.TestInputs.publicMode(project)
val engineWasmFile: Provider<RegularFile> =
    if (hasEngine) provider { target.file("wasm32-unknown-unknown/wasm/lab.wasm") }
    else layout.buildDirectory.file("no-engine/lab.wasm")
val engineWasm = if (hasEngine) {
    tasks.register<Exec>("engineWasm") {
        description = "the hosted engine as the lab runs it, built for WebAssembly"
        group = "build"
        dependsOn(wasmTarget)
        workingDir = projectDir
        commandLine(
            "cargo", "build", "--locked", "--profile", "wasm", "--target", "wasm32-unknown-unknown",
            "-p", "fastrsc-bot-lab",
        )
        remapPaths()
        inputs.files(
            fileTree("src"), "build.rs", "Cargo.toml", fileTree("engine/src"), "engine/Cargo.toml", "engine/build.rs",
            fileTree("engine/lab/src"), "engine/lab/Cargo.toml", fileTree("walk/src"), "walk/Cargo.toml",
            openWalkerData(),
            "../web/frontend/src/lab/bots/gamedata/defs.ts", "../web/frontend/src/lab/bots/scripts/bot.d.ts",
            "../web/frontend/src/lab/bots/scripts/kimchi.d.ts", "../web/frontend/src/lab/bots/scripts/defs",
        ).withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        outputs.file(engineWasmFile)
        // Its inputs are the crates' sources, the lock file, the toolchain's pin, and the lab's defs, which it embeds,
        // and the declarations the runtime's build.rs reads its sets of names from.
        outputs.cacheIf { true }
        val lab = file("engine/lab/Cargo.toml")
        doFirst {
            if (!lab.isFile) {
                throw GradleException("no bot-lang-rs/engine/: a snapshot has no engine")
            }
        }
    }
} else {
    tasks.register("engineWasm") {
        description = "no engine: an empty file in its place, for a snapshot's build"
        group = "build"
        val out = engineWasmFile
        outputs.file(out)
        doLast { out.get().asFile.writeBytes(ByteArray(0)) }
    }
}

configurations.consumable("engineWasm")
artifacts {
    add("engineWasm", engineWasmFile) { builtBy(engineWasm) }
}

// The walker's own tool a bake makes the hosted planner's files with (:realm-bake's PlannerFiles): examples/table.rs
// (`labfiles`), built for this machine into build/walker-tools. A snapshot has no walk/: in the
// public mode the folder is empty, which a bake reads as no walker, and makes none of the files.
val walkerToolsDir = layout.buildDirectory.dir("walker-tools")
val walkerTools = if (hasWalker) {
    tasks.register<Exec>("walkerTools") {
        description = "the walker's tools that make a realm's hosted planner's files"
        group = "build"
        dependsOn(rustToolchain)
        val walk = file("walk")
        workingDir = walk
        commandLine(
            "cargo", "build", "--locked", "--release", "--features", "ffi,labplan", "--example", "table",
        )
        inputs.files(
            fileTree("walk/src"), openWalkerData(), fileTree("walk/examples"), "walk/Cargo.toml",
        ).withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        outputs.dir(walkerToolsDir)
        outputs.cacheIf { true }
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
        // The task's action holds files alone: a script's value read in it is no configuration cache's.
        val outDir = walkerToolsDir
        val examples = target.dir("release/examples").asFile
        doLast {
            val out = outDir.get().asFile
            out.deleteRecursively()
            out.mkdirs()
            for (tool in listOf("table")) {
                examples.resolve(tool).copyTo(out.resolve(tool))
                out.resolve(tool).setExecutable(true)
            }
        }
    }
} else {
    tasks.register("walkerTools") {
        description = "no walker: an empty folder in its tools' place, for a snapshot's build"
        group = "build"
        val out = walkerToolsDir
        outputs.dir(out)
        doLast { out.get().asFile.mkdirs() }
    }
}

configurations.consumable("walkerTools")
artifacts {
    add("walkerTools", walkerToolsDir) { builtBy(walkerTools) }
}
// Gradle runs one task of a project at a time: the walker's tools first, so that the bakes waiting on them (web's
// mapBake, labBakes, minutes each) start before this project's other cargo builds and tests rather than after them.
tasks.withType<Exec>().configureEach {
    if (name != "walkerTools") {
        mustRunAfter(walkerTools)
    }
}

// The hosted engine's process, fastrsc-hosted (engine/src/bin), built for this machine into build/hosted-engine: what
// the harness's hostedFleetTest runs on a deployment's world. A snapshot has no walk/: there the folder is empty.
// -Pfastrsc.deploy.cpu=<cpu> builds it for that x86-64 CPU (rustc's target-cpu, e.g. x86-64-v3) in place of the
// baseline: a deployment's build, for the oldest CPU its hosts have. Cargo joins the flag to .cargo/config.toml's.
val hostedEngineCpu = providers.gradleProperty("fastrsc.deploy.cpu").getOrElse("")
val hostedEngineDir = layout.buildDirectory.dir("hosted-engine")

/**
 * The engine task [name]: fastrsc-hosted built for [cpu] (none: the baseline) into [dir], by cargo in [targetDir]
 * (none: the workspace's target/).
 */
fun engineTask(name: String, what: String, cpu: String, dir: Provider<Directory>, targetDir: Directory?) =
    tasks.register<Exec>(name) {
        description = what
        group = "build"
        dependsOn(rustToolchain)
        workingDir = projectDir
        val flags = if (cpu.isEmpty()) listOf()
            else listOf("--config", "target.x86_64-unknown-linux-gnu.rustflags=[\"-C\", \"target-cpu=$cpu\"]")
        // Relative to the project, so that the command, which the task's cache key holds, is the same in every checkout.
        val into = targetDir?.let { listOf("--target-dir", it.asFile.relativeTo(projectDir).path) } ?: listOf()
        commandLine(listOf("cargo", "build", "--locked", "--release", "-p", "fastrsc-bot-engine", "--features",
            "socket,native-walker", "--bin", "fastrsc-hosted") + into + flags)
        inputs.property("cpu", cpu)
        inputs.files(
            fileTree("engine/src"), "engine/Cargo.toml", "engine/build.rs", fileTree("src"), "build.rs", "Cargo.toml",
            fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
            "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
            "../web/frontend/src/lab/bots/scripts/library.ts", "../web/frontend/src/lab/bots/scripts/bot.d.ts",
            "../web/frontend/src/lab/bots/scripts/language.d.ts", "../web/frontend/src/lab/bots/scripts/kimchi.d.ts",
            "../web/frontend/src/lab/bots/scripts/config.d.ts", "../web/frontend/src/lab/bots/scripts/defs",
            fileTree("walk") { exclude("target/**") }, openWalkerData(),
        ).withPropertyName("engine").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        outputs.dir(dir)
        outputs.cacheIf { true }
        val walker = file("walk/Cargo.toml")
        val out = dir.get().asFile
        val built = (targetDir ?: target).file("release/fastrsc-hosted").asFile
        doFirst {
            if (!walker.isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
        doLast {
            out.deleteRecursively()
            out.mkdirs()
            built.copyTo(out.resolve("fastrsc-hosted"))
            out.resolve("fastrsc-hosted").setExecutable(true)
        }
    }
val hostedEngine = if (hasWalker) {
    engineTask("hostedEngine", "the hosted engine's process, fastrsc-hosted, built for this machine", hostedEngineCpu,
        hostedEngineDir, null)
} else {
    tasks.register("hostedEngine") {
        description = "no walker: an empty folder in the hosted engine's place, for a snapshot's build"
        group = "build"
        val out = hostedEngineDir
        outputs.dir(out)
        doLast { out.get().asFile.mkdirs() }
    }
}

configurations.consumable("hostedEngine")
artifacts {
    add("hostedEngine", hostedEngineDir) { builtBy(hostedEngine) }
}

// The hosted engine a deployment runs (ops/deploy/), into build/deployment-engine: fastrsc-hosted built for the box's
// CPU, -Pfastrsc.deploy.cpu (skylake by default: the production host's i5-6600K), whatever the hosted engine above is
// built for, so that the main check builds the deployment's engine beside the tests' baseline one. Its own target
// directory: in target/ the two builds' flags would make cargo build the other's packages again each time.
if (hasWalker) {
    engineTask("deploymentEngine", "the hosted engine's process as a deployment runs it, built for the box's CPU",
        providers.gradleProperty("fastrsc.deploy.cpu").getOrElse("skylake"),
        layout.buildDirectory.dir("deployment-engine"), target.dir("deployment-engine"))
}

// A deployment's process with the hosted engine beside its worlds, fastrsc-deployment-hosted (engine/deploy), built for
// the box's CPU (-Pfastrsc.deploy.cpu, skylake by default, as deploymentEngine) into build/deployment-hosted. A snapshot
// has no walk/, and no task. The box runs it as its fastrsc-deployment, so it is built as rust/build.gradle.kts's
// deploymentProcess builds that: the deploy profile, jemalloc with its configuration baked in, frame pointers.
if (hasWalker) {
    tasks.register<Exec>("deploymentHosted") {
        description = "a deployment's process with the hosted engine beside its worlds, fastrsc-deployment-hosted"
        group = "build"
        dependsOn(rustToolchain)
        workingDir = projectDir
        val mallocConf = "prof:true,lg_prof_sample:19,background_thread:true"
        val cpu = providers.gradleProperty("fastrsc.deploy.cpu").getOrElse("skylake")
        commandLine("cargo", "build", "--locked", "--profile", "deploy", "-p", "fastrsc-deployment-hosted",
            "--features", "fastrsc-daemon/jemalloc", "--config",
            "target.x86_64-unknown-linux-gnu.rustflags=[\"-C\", \"target-cpu=$cpu\", \"-C\", \"force-frame-pointers=yes\"]")
        environment("JEMALLOC_SYS_WITH_MALLOC_CONF", mallocConf)
        inputs.property("cpu", cpu)
        inputs.property("mallocConf", mallocConf)
        inputs.files(
            fileTree("engine") { exclude("target/**", "lab/**") }, fileTree("src"), "build.rs", "Cargo.toml",
            fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
            fileTree("walk") { exclude("target/**") }, openWalkerData(),
            fileTree("../rust") { exclude("**/target/**", "build/**", "**/tests/**") },
            "../Cargo.toml", "../Cargo.lock",
        ).withPropertyName("deployment").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        val out = layout.buildDirectory.dir("deployment-hosted")
        outputs.dir(out)
        outputs.cacheIf { true }
        val built = target.file("deploy/fastrsc-deployment-hosted").asFile
        doLast {
            val dir = out.get().asFile
            dir.deleteRecursively()
            dir.mkdirs()
            built.copyTo(dir.resolve("fastrsc-deployment-hosted"))
            dir.resolve("fastrsc-deployment-hosted").setExecutable(true)
        }
    }
}

// The bot-lang compiler the website runs on a hosted bot's assign (compile/src/bin/bot-lang-compile.rs), built for this
// machine into build/bot-compiler: what the web module's tests of the hosted bots' API run.
val botCompilerDir = layout.buildDirectory.dir("bot-compiler")
val botCompiler = tasks.register<Exec>("botCompiler") {
    description = "the bot-lang compiler the website runs, bot-lang-compile, built for this machine"
    group = "build"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked", "--release", "-p", "fastrsc-bot-lang-compile", "--features", "cli",
        "--bin", "bot-lang-compile")
    inputs.files(
        fileTree("src"), "build.rs", "Cargo.toml", fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
        "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
        "../web/frontend/src/lab/bots/scripts/library.ts", "../web/frontend/src/lab/bots/scripts/bot.d.ts",
        "../web/frontend/src/lab/bots/scripts/language.d.ts", "../web/frontend/src/lab/bots/scripts/kimchi.d.ts",
        "../web/frontend/src/lab/bots/scripts/config.d.ts", "../web/frontend/src/lab/bots/scripts/defs",
    ).withPropertyName("compiler").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    outputs.dir(botCompilerDir)
    outputs.cacheIf { true }
    val out = botCompilerDir.get().asFile
    val built = target.file("release/bot-lang-compile").asFile
    doLast {
        out.deleteRecursively()
        out.mkdirs()
        built.copyTo(out.resolve("bot-lang-compile"))
        out.resolve("bot-lang-compile").setExecutable(true)
    }
}

configurations.consumable("botCompiler")
artifacts {
    add("botCompiler", botCompilerDir) { builtBy(botCompiler) }
}

// The fleet ruler (walk/examples/fleet.rs): a fleet of bots walking on one thread over each realm's walker file from
// the bake (:realm-bake's labNav), drawing their trips from walk/fleet/<realm>.mix.tsv, the time per bot-tick printed to
// build/fleet/<realm>.txt with the CPU it ran on. Asked for, never part of check:
//   tools/checks/gh-check full :bot-lang-rs:fleetBench --fetch bot-lang-rs/build/fleet/radium.txt \
//       --fetch bot-lang-rs/build/fleet/kimchi.txt [-PfleetBots=16000 -PfleetTicks=1000 -PfleetDwell=live]
// A snapshot has no walk/: there it does nothing, and says so.
val labNavScope = configurations.dependencyScope("labNav")
val labNavFiles = configurations.resolvable("labNavFiles") { extendsFrom(labNavScope.get()) }
dependencies {
    "labNav"(project(":realm-bake", "labNav"))
}
val fleetNav = tasks.register<Sync>("fleetNav") {
    description = "Copies the realms' walker files to build/lab-nav/<realm>/walk, for the fleet ruler, straightWalk and walkRealTest."
    from(labNavFiles)
    into(layout.buildDirectory.dir("lab-nav"))
}
// The walker's tests on the realms' maps (walk/src/tests.rs, module realm, ignored without WALK_LAB_NAV): the
// bake's walker files (fleetNav) and fixtures of the realms' landscape in walk/tests/. Optimised: they plan
// thousands of trips. Part of check, failing without walk/ as walkTest does.
if (hasWalker) {
    val walkRealTest = tasks.register<Exec>("walkRealTest") {
        description = "the walker's tests on the realms' maps, by cargo"
        group = "verification"
        dependsOn(rustToolchain, fleetNav)
        val walk = file("walk")
        workingDir = walk
        commandLine("cargo", "test", "--locked", "--release", "--lib", "--", "--ignored", "tests::realm::")
        environment("WALK_LAB_NAV", layout.buildDirectory.dir("lab-nav").get().asFile.path)
        inputs.files(fileTree("walk/src"), openWalkerData(), fileTree("walk/tests"), "walk/Cargo.toml")
            .withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        inputs.files(fleetNav).withPropertyName("nav").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.cachedTest(this)
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
    tasks.check {
        dependsOn(walkRealTest)
    }
}
val fleetBench = tasks.register("fleetBench") {
    description = "the fleet ruler on both realms: time per bot-tick of a fleet's walking on one thread"
    group = "verification"
}
val fleetArgs = listOf(
    providers.gradleProperty("fleetBots").orElse("16000"),
    providers.gradleProperty("fleetTicks").orElse("1000"),
    providers.gradleProperty("fleetDwell").orElse("live"),
)
// One realm at a time: each is timed on one thread, and two at once would share the machine.
if (hasWalker) {
    var before: TaskProvider<Exec>? = null
    for (realm in listOf("radium", "kimchi")) {
        val after = before
        val run = tasks.register<Exec>("fleetBench${realm.replaceFirstChar { it.uppercase() }}") {
            description = "the fleet ruler on $realm"
            group = "verification"
            dependsOn(rustToolchain, fleetNav)
            val walk = file("walk")
            workingDir = walk
            after?.let { mustRunAfter(it) }
            // A timing: after the builds asked with it, not beside them.
            mustRunAfter("build", ":realm-bake:build")
            val nav = layout.buildDirectory.dir("lab-nav/$realm")
            val hosted = layout.buildDirectory.dir("ruler-hosted")
            val out = layout.buildDirectory.file("fleet/$realm.txt")
            // A local copy: a lambda that reads the script's own vals holds the script, which the cache cannot keep.
            val args = fleetArgs
            argumentProviders.add(CommandLineArgumentProvider {
                listOf("run", "--locked", "--release", "--example", "fleet", "--",
                    nav.get().asFile.path, "fleet/$realm.mix.tsv") + args.map { it.get() }
            })
            executable = "cargo"
            outputs.file(out)
            outputs.upToDateWhen { false }
            doFirst {
                if (!walk.resolve("Cargo.toml").isFile) {
                    throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
                }
                out.get().asFile.parentFile.mkdirs()
                standardOutput = java.io.FileOutputStream(out.get().asFile)
            }
            doLast { standardOutput.close() }
        }
        before = run
        fleetBench { dependsOn(run) }
    }
} else {
    fleetBench {
        doLast {
            logger.lifecycle("fleetBench: no bot-lang-rs/walk/ here (a snapshot leaves the walker out), so no fleet ruler")
        }
    }
}

// The straight walk against the planner's search over each realm's walker file from the bake (walk/examples/straight.rs):
// at seeded random tiles, goals and classes, where the straight walk stands for the route it must be no worse than the
// search's. Part of check, failing without walk/ as walkTest does.
if (hasWalker) {
    val straightWalk = tasks.register<Exec>("straightWalk") {
        description = "the straight walk against the planner's search, over both realms' walker files"
        group = "verification"
        dependsOn(rustToolchain, fleetNav)
        val walk = file("walk")
        workingDir = walk
        val navs = listOf("radium", "kimchi").map { layout.buildDirectory.file("lab-nav/$it/walk") }
        argumentProviders.add(CommandLineArgumentProvider {
            listOf("run", "--locked", "--release", "--example", "straight", "--") + navs.map { it.get().asFile.path }
        })
        executable = "cargo"
        outputs.upToDateWhen { false }
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
    tasks.check {
        dependsOn(straightWalk)
    }
}

// The worst case of each query kind a host asks the walker (walk/tests/worst.rs), on each realm's walker file from the
// bake (fleetNav): the sweep of walk/examples/worst.rs natively, then its queries again under WebAssembly in the pages'
// Node.js (:web:frontend's). walkWorst, part of check, holds each kind's most work under a limit about twice today's: the
// walker's own count, the same on a busy runner as on a quiet one. walkWorstTimes, asked for and never part of check,
// holds each kind's slowest time to its limit too, which only a runner doing nothing else measures:
//   tools/checks/gh-check full :bot-lang-rs:walkWorstTimes
// Not in the public mode, which has no data root to bake from; failing without walk/ as walkTest does.
if (hasWalker && !fastrsc.gradle.TestInputs.publicMode(project)) {
    fun Exec.worstSweep(times: Boolean) {
        group = "verification"
        dependsOn(wasmTarget, fleetNav, ":web:frontend:nodeSetup")
        val walk = file("walk")
        workingDir = walk
        commandLine("cargo", "test", "--locked", "--release", "--features", "ffi", "--test", "worst", "--",
            "--ignored", "--nocapture")
        environment("WALK_LAB_NAV", layout.buildDirectory.dir("lab-nav").get().asFile.path)
        environment("WALK_WORST_TIMES", if (times) "1" else "0")
        val nodes = rootDir.resolve("web/frontend/target/nodejs")
        outputs.upToDateWhen { false }
        // After the bake's build asked with it, not beside it. Not after this project's own build, which runs it
        // through check.
        mustRunAfter(":realm-bake:build")
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
            val node = nodes.walkTopDown().firstOrNull { it.name == "node" && it.parentFile.name == "bin" }
                ?: throw GradleException("no Node.js under $nodes")
            environment("NODE", node.path)
        }
    }
    val walkWorst = tasks.register<Exec>("walkWorst") {
        description = "the most work of each walker query kind on both realms' maps, natively and under WebAssembly"
        worstSweep(times = false)
    }
    tasks.register<Exec>("walkWorstTimes") {
        description = "the worst time of each walker query kind on both realms' maps, natively and under WebAssembly"
        worstSweep(times = true)
    }
    tasks.check {
        dependsOn(walkWorst)
    }
}

// The script ruler (ruler/, a crate beside the walker it needs): fleets of bots on one thread
// running the lab's scripts (web/frontend/src/lab/bots/scripts) on the runtime, walking with the walker's step
// navigator on the realm's hosted world (its table and tiles' ends baked into build/ruler-hosted/ at the first run,
// some 1.6 GB a realm), in a small world of each realm (:realm-bake's labNav and rulerWorld); per bot-tick the time
// of the script, its host's answers, the walk, the view's decode and encode, and each script's plans, printed to
// build/ruler/<realm>.txt with the CPU it ran on. ruler/src/main.rs says what its world leaves out. Asked for, never
// part of check:
//   tools/checks/gh-check full :bot-lang-rs:rulerBench --fetch bot-lang-rs/build/ruler/radium.txt \
//       --fetch bot-lang-rs/build/ruler/kimchi.txt [-PrulerBots=2000,16000 -PrulerTicks=1000 -PrulerWarmup=200]
// A snapshot has neither walk/ nor ruler/: there it does nothing, and says so.
val rulerWorldScope = configurations.dependencyScope("rulerWorld")
val rulerWorldFiles = configurations.resolvable("rulerWorldFiles") { extendsFrom(rulerWorldScope.get()) }
dependencies {
    "rulerWorld"(project(":realm-bake", "rulerWorld"))
}
val rulerWorld = tasks.register<Sync>("rulerWorld") {
    description = "Copies the realms' ruler worlds to build/ruler-world/<realm>.tsv, for the script ruler."
    from(rulerWorldFiles)
    into(layout.buildDirectory.dir("ruler-world"))
}

// The release's walker.zip (tools/launcher/walker-zip, docs/self-hosted-bots.md §10) made of the walker's module and
// the realms' bake on the test data root (fleetNav's walker files, rulerWorld's placements, which the bake's are), and
// loaded as fastrsc-bots loads it, held to the walker linked in on the same files
// (engine/src/selfhosted/walker_zip.rs). Part of check; not in the public mode, which has no data root to bake from;
// failing without walk/ as walkTest does.
if (hasWalker && !fastrsc.gradle.TestInputs.publicMode(project)) {
    val walkerZipFile = layout.buildDirectory.file("walker-zip/walker.zip")
    val walkerZip = tasks.register<Exec>("walkerZip") {
        description = "the release's walker.zip of the walker's module and the realms' bake on the test data root"
        group = "build"
        dependsOn(walkerWasm, fleetNav, rulerWorld)
        val nav = layout.buildDirectory.dir("lab-nav")
        val world = layout.buildDirectory.dir("ruler-world")
        val module = walkerWasmFile
        inputs.file(module).withPropertyName("module").withPathSensitivity(PathSensitivity.NONE)
        inputs.files(fleetNav, rulerWorld).withPropertyName("realms").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.file(rootProject.file("tools/launcher/walker-zip")).withPropertyName("tool")
            .withPathSensitivity(PathSensitivity.NONE)
        outputs.file(walkerZipFile)
        executable = rootProject.file("tools/launcher/walker-zip").path
        argumentProviders.add(CommandLineArgumentProvider {
            listOf(walkerZipFile.get().asFile.path, module.get().asFile.path) +
                listOf("radium", "kimchi").map { realm ->
                    "$realm:nav=${nav.get().dir(realm).asFile.path},placement=${world.get().file("$realm.tsv").asFile.path}" +
                        (if (realm == "kimchi") ",kimchi" else "")
                }
        })
        doFirst { walkerZipFile.get().asFile.parentFile.mkdirs() }
    }
    val walkerZipTest = tasks.register<Exec>("walkerZipTest") {
        description = "the release's walker.zip of the realms' maps, loaded as fastrsc-bots loads it, against the walker linked in"
        group = "verification"
        dependsOn(rustToolchain, walkerZip)
        workingDir = file("engine")
        commandLine(
            "cargo", "test", "--locked", "--release", "-p", "fastrsc-bot-engine", "--features",
            "selfhosted,native-walker", "--lib", "--", "--ignored", "selfhosted::walker_zip::tests::",
        )
        environment("WALK_LAB_NAV", layout.buildDirectory.dir("lab-nav").get().asFile.path)
        environment("FASTRSC_WALKER_ZIP", walkerZipFile.get().asFile.path)
        inputs.file(walkerZipFile).withPropertyName("zip").withPathSensitivity(PathSensitivity.NONE)
        inputs.files(fleetNav).withPropertyName("nav").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(
            fileTree("engine/src"), "engine/Cargo.toml", "engine/build.rs", fileTree("src"), "build.rs", "Cargo.toml",
            "../Cargo.toml", "../Cargo.lock", fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml",
            fileTree("walk") { exclude("target/**") }, openWalkerData(), "../web/frontend/src/lab/bots/gamedata/defs.ts",
            "../rust/engine-link/src", "../rust/botlink/src", "../rust/botlink/Cargo.toml", fileTree("../launcher-rs/src"),
            "../launcher-rs/Cargo.toml", "../launcher-rs/build.rs", "../launcher-rs/THIRD-PARTY.txt",
            "engine/THIRD-PARTY.txt",
        ).withPropertyName("engine").withPathSensitivity(PathSensitivity.RELATIVE)
        fastrsc.gradle.Cargo.workspace(this)
        fastrsc.gradle.Cargo.cachedTest(this)
        doFirst {
            if (!file("walk/Cargo.toml").isFile) {
                throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
            }
        }
    }
    tasks.check {
        dependsOn(walkerZipTest)
    }
}
val rulerBench = tasks.register("rulerBench") {
    description = "the script ruler on both realms: time per bot-tick of fleets running the lab's scripts on one thread"
    group = "verification"
}
val rulerArgs = listOf(
    providers.gradleProperty("rulerBots").orElse("2000,16000"),
    providers.gradleProperty("rulerTicks").orElse("1000"),
    providers.gradleProperty("rulerWarmup").orElse("200"),
)
// One realm at a time: each is timed on one thread, and two at once would share the machine.
if (hasWalker) {
    var before: TaskProvider<Exec>? = null
    for (realm in listOf("radium", "kimchi")) {
        val after = before
        val run = tasks.register<Exec>("rulerBench${realm.replaceFirstChar { it.uppercase() }}") {
            description = "the script ruler on $realm"
            group = "verification"
            dependsOn(rustToolchain, fleetNav, rulerWorld)
            val ruler = file("ruler")
            workingDir = ruler
            after?.let { mustRunAfter(it) }
            // A timing: after the builds asked with it, not beside them.
            mustRunAfter("build", ":realm-bake:build")
            val nav = layout.buildDirectory.dir("lab-nav/$realm")
            val hosted = layout.buildDirectory.dir("ruler-hosted")
            val world = layout.buildDirectory.file("ruler-world/$realm.tsv")
            val defs = rootDir.resolve("web/frontend/src/lab/bots/gamedata/defs.ts")
            val scripts = rootDir.resolve("web/frontend/src/lab/bots/scripts")
            val out = layout.buildDirectory.file("ruler/$realm.txt")
            // A local copy: a lambda that reads the script's own vals holds the script, which the cache cannot keep.
            val args = rulerArgs
            argumentProviders.add(CommandLineArgumentProvider {
                listOf("run", "--locked", "--release", "--", realm, nav.get().asFile.path, hosted.get().asFile.path,
                    world.get().asFile.path,
                    defs.path, scripts.path) + args.map { it.get() }
            })
            executable = "cargo"
            outputs.file(out)
            outputs.upToDateWhen { false }
            doFirst {
                if (!ruler.resolveSibling("walk").resolve("Cargo.toml").isFile) {
                    throw GradleException("no bot-lang-rs/walk/: a snapshot has no walker")
                }
                out.get().asFile.parentFile.mkdirs()
                standardOutput = java.io.FileOutputStream(out.get().asFile)
            }
            doLast { standardOutput.close() }
        }
        before = run
        rulerBench { dependsOn(run) }
    }
} else {
    rulerBench {
        doLast {
            logger.lifecycle("rulerBench: no bot-lang-rs/walk/ here (a snapshot leaves the walker out), so no script ruler")
        }
    }
}

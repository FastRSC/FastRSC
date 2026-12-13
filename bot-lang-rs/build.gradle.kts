// The bot scripts' runtime in Rust (bot-lang-rs/src/lib.rs) and their compiler (compile/), a cargo workspace, and the
// walker bots share (walk/), a private submodule of the lab's that the published snapshots leave out. `check` runs their
// tests: the lab's TypeScript runtime's recorded ticks (tests/corpus.json.gz, harness/record.ts) replayed through the
// runtime, the compiler against its snapshot (compile/tests/snapshot.json, harness/compile-snapshot.ts), the walker on
// small maps of its own, and the compiler's fuzz target (fuzz/, built by cargo-fuzz on the fuzzing's runners) over its
// seeds.
plugins {
    base
}

// The Rust of rust-toolchain.toml, the same as launcher-rs's, installed by launcher-rs's task: two rustup installs at
// once fail on each other's files.
val rustToolchain = ":launcher-rs:rustToolchain"

val cargoTest = tasks.register<Exec>("cargoTest") {
    description = "the bot runtime's and compiler's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "test", "--locked", "--workspace")
    inputs.files(
        fileTree("src"), fileTree("tests"), fileTree("benches"), fileTree("compile/src"), fileTree("compile/tests"),
        fileTree("fuzz/src"), fileTree("fuzz/seeds"), fileTree("harness/scripts"),
        "compile/build.rs", "compile/Cargo.toml", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
        "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
        "../web/frontend/src/lab/bots/scripts",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.upToDateWhen { false }
}

tasks.check {
    dependsOn(cargoTest)
}

// A snapshot has no walk/, and only the public mode builds without it. Elsewhere walkTest fails without it, not the
// build: what does not test the walker still builds in a checkout whose submodule is not checked out.
if (file("walk/Cargo.toml").isFile || !fastrsc.gradle.TestInputs.publicMode(project)) {
    val walkTest = tasks.register<Exec>("walkTest") {
        description = "the walker's tests, by cargo"
        group = "verification"
        dependsOn(rustToolchain)
        val walk = file("walk")
        workingDir = walk
        commandLine("cargo", "test", "--locked")
        inputs.files(
            fileTree("walk/src"), fileTree("walk/benches"), fileTree("walk/examples"), "walk/Cargo.toml",
            "walk/Cargo.lock", "walk/rust-toolchain.toml",
        )
            .withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.upToDateWhen { false }
        doFirst {
            if (!walk.resolve("Cargo.toml").isFile) {
                throw GradleException("bot-lang-rs/walk/ is empty: git submodule update --init bot-lang-rs/walk")
            }
        }
    }
    tasks.check {
        dependsOn(walkTest)
    }
}

val wasmTarget = tasks.register<Exec>("wasmTarget") {
    description = "the WebAssembly target of rust-toolchain.toml's Rust, added by rustup where it is missing"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("rustup", "target", "add", "wasm32-unknown-unknown")
    outputs.upToDateWhen { false }
}

// The compiler as the lab's pages load it (web/frontend/src/lab/bots/lang/compiler.ts): the wasm profile's build.
val compilerWasmFile = layout.projectDirectory.file("target/wasm32-unknown-unknown/wasm/bot_lang_compile.wasm")
val compilerWasm = tasks.register<Exec>("compilerWasm") {
    description = "the bot language's compiler, built for WebAssembly"
    group = "build"
    dependsOn(wasmTarget)
    workingDir = projectDir
    commandLine(
        "cargo", "build", "--locked", "--profile", "wasm", "--target", "wasm32-unknown-unknown",
        "-p", "fastrsc-bot-lang-compile",
    )
    inputs.files(
        fileTree("src"), fileTree("compile/src"), "compile/build.rs", "compile/Cargo.toml", "Cargo.toml", "Cargo.lock",
        "rust-toolchain.toml", "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/gamedata/defs.ts",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(compilerWasmFile)
    // Its inputs are the crates' sources, the lock file, the toolchain's pin and the two files build.rs reads.
    outputs.cacheIf { true }
}

configurations.consumable("compilerWasm")
artifacts {
    add("compilerWasm", compilerWasmFile) { builtBy(compilerWasm) }
}

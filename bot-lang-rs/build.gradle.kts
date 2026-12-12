// The bot scripts' runtime in Rust (bot-lang-rs/src/lib.rs) and their compiler (compile/), a cargo workspace. `check` runs
// their tests: the lab's TypeScript runtime's recorded ticks (tests/corpus.json.gz, harness/record.ts) replayed through
// the runtime, the compiler against its snapshot (compile/tests/snapshot.json, harness/compile-snapshot.ts), and the
// compiler's fuzz target (fuzz/, built by cargo-fuzz on the fuzzing's runners) over its seeds.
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
        "../web/frontend/src/lab/bots/lang/api.ts", "../web/frontend/src/lab/bots/scripts",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.upToDateWhen { false }
}

tasks.check {
    dependsOn(cargoTest)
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
        "rust-toolchain.toml", "../web/frontend/src/lab/bots/lang/api.ts",
    )
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(compilerWasmFile)
}

configurations.consumable("compilerWasm")
artifacts {
    add("compilerWasm", compilerWasmFile) { builtBy(compilerWasm) }
}

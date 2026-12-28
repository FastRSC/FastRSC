// The launcher's window in Rust and Slint (launcher-gui-rs/src/lib.rs): a cargo crate beside launcher-rs, whose library it
// uses, its tunnel among it. `check` runs its tests: the window on Slint's testing backend, and its tunnel, attached to
// this tree's headless fastrsc-cli too.
plugins {
    base
}

// The workspace's Rust (rust-toolchain.toml), installed by launcher-rs's task: two rustup installs at once fail on each
// other's files.
val rustToolchain = ":launcher-rs:rustToolchain"

val cargoTest by tasks.registering(Exec::class) {
    description = "the window's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain, ":launcher-rs:cargoBuild")
    workingDir = projectDir
    commandLine("cargo", "test", "--locked")
    val cli = rootProject.file("target/debug/fastrsc-cli"
        + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "")
    environment("FASTRSC_CLI", cli.absolutePath)
    // The crate as a whole, launcher-rs's, whose library it builds on, and the headless fastrsc-cli its tests run.
    inputs.files(fileTree(".") { exclude("build/**", "target/**") }).withPropertyName("crate")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(rootProject.fileTree("launcher-rs") { include("src/**", "resources/**", "Cargo.toml", "build.rs", "THIRD-PARTY.txt") })
        .withPropertyName("cliCrate").withPathSensitivity(PathSensitivity.RELATIVE)
    // And the game server's crates launcher-rs builds on (rust/).
    inputs.files(rootProject.fileTree("rust") {
        for (c in listOf("java", "addresses", "prelogin", "net", "botlink")) {
            include("$c/src/**", "$c/Cargo.toml")
        }
    }).withPropertyName("sharedCrates").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(cli).withPropertyName("cli").withPathSensitivity(PathSensitivity.NONE)
    fastrsc.gradle.Cargo.workspace(this)
    fastrsc.gradle.Cargo.cachedTest(this)
}

tasks.check {
    dependsOn(cargoTest)
}

val cargoBuild by tasks.registering(Exec::class) {
    description = "the window built by cargo, release"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked", "--release")
    outputs.upToDateWhen { false }
}

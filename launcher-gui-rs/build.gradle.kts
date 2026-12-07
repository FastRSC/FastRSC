// The launcher's window in Rust and Slint (launcher-gui-rs/src/lib.rs): a cargo crate beside launcher-rs, whose library it
// uses and whose fastrsc-cli it runs as its tunnel. `check` runs its tests: the window on Slint's testing backend, and its
// tunnel against this tree's fastrsc-cli.
plugins {
    base
}

// The Rust of rust-toolchain.toml, the same as launcher-rs's, installed by launcher-rs's task: two rustup installs at
// once fail on each other's files.
val rustToolchain = ":launcher-rs:rustToolchain"

val cargoTest by tasks.registering(Exec::class) {
    description = "the window's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain, ":launcher-rs:cargoBuild")
    workingDir = projectDir
    commandLine("cargo", "test", "--locked")
    environment("FASTRSC_CLI", rootProject.file("launcher-rs/target/debug/fastrsc-cli"
        + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "").absolutePath)
    outputs.upToDateWhen { false }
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

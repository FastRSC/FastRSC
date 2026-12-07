// A prototype of the launcher's window in Rust and Slint (launcher-gui-rs/src/main.rs): a cargo crate beside
// launcher-rs, whose library it uses. Built and tested only when asked (`:launcher-gui-rs:cargoTest`), never by `build`
// or `check`: nothing ships it.
plugins {
    base
}

val rustToolchain by tasks.registering(Exec::class) {
    description = "the Rust of rust-toolchain.toml, installed by rustup where it is missing"
    workingDir = projectDir
    commandLine("rustup", "toolchain", "install")
    inputs.file("rust-toolchain.toml").withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.upToDateWhen { false }
}

val cargoTest by tasks.registering(Exec::class) {
    description = "the window prototype built and its tests run, by cargo"
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "test", "--locked")
    outputs.upToDateWhen { false }
}

val cargoBuild by tasks.registering(Exec::class) {
    description = "the window prototype built by cargo, release"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked", "--release")
    outputs.upToDateWhen { false }
}

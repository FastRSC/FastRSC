// fastrsc-cli, the launcher's tunnel and headless commands as one native program (docs/launcher-tunnel.md §10): a cargo
// crate. `check` runs its tests, the parity vectors :launcher's NativeCliVectorsTest holds to the Java code among them;
// cargo and the Rust of rust-toolchain.toml come from the machine (GitHub's runners have rustup).
plugins {
    base
}

/**
 * rust-toolchain.toml's Rust installed once, before any cargo runs: two cargo tasks at once on a machine without it each
 * install it, and the second fails on the first's files.
 */
val rustToolchain by tasks.registering(Exec::class) {
    description = "the Rust of rust-toolchain.toml, installed by rustup where it is missing"
    workingDir = projectDir
    commandLine("rustup", "toolchain", "install")
    inputs.file("rust-toolchain.toml").withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.upToDateWhen { false }
}

val cargoTest by tasks.registering(Exec::class) {
    description = "fastrsc-cli's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "test", "--locked")
    inputs.files(fileTree("src"), fileTree("tests"), "Cargo.toml", "Cargo.lock", "rust-toolchain.toml")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(fileTree(rootProject.file("launcher/src/main/resources/fastrsc/launcher")))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.upToDateWhen { false }
}

tasks.check {
    dependsOn(cargoTest)
}

/** The native fastrsc-cli built for this machine: :launcher's tests run it, and a source build's window (CliTunnel). */
val cargoBuild by tasks.registering(Exec::class) {
    description = "fastrsc-cli built by cargo, for the tests and a source build's window"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked")
    inputs.files(fileTree("src"), "Cargo.toml", "Cargo.lock", "rust-toolchain.toml").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(fileTree(rootProject.file("launcher/src/main/resources/fastrsc/launcher")))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(layout.projectDirectory.file(
        "target/debug/fastrsc-cli" + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""))
}

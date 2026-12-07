// fastrsc-cli, the headless launcher built natively (docs/launcher.md §11.1): a cargo crate, beside the Java launcher it
// ports. `check` runs its tests, the parity vectors the Java launcher writes (NativeCliVectorsTest) among them; cargo and
// the Rust of rust-toolchain.toml come from the machine (GitHub's runners have rustup).
plugins {
    base
}

val cargoTest by tasks.registering(Exec::class) {
    description = "fastrsc-cli's tests, by cargo"
    group = "verification"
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

/** The native fastrsc-cli built for this machine, which :launcher's NativeCliTunnelTest runs beside the Java one. */
val cargoBuild by tasks.registering(Exec::class) {
    description = "fastrsc-cli built by cargo, for the tests"
    workingDir = projectDir
    commandLine("cargo", "build", "--locked")
    inputs.files(fileTree("src"), "Cargo.toml", "Cargo.lock", "rust-toolchain.toml").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(fileTree(rootProject.file("launcher/src/main/resources/fastrsc/launcher")))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.file(layout.projectDirectory.file(
        "target/debug/fastrsc-cli" + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""))
}

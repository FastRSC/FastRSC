// Plutonium (clients/plutonium), a headless bot in Go: `:clients:plutonium:plutonium` builds it with the Go toolchain
// (`go build`, its modules fetched by Go) into build/plutonium, beside the data, ids, scripts and settings it reads from
// its folder. `:clients:plutonium:dist` builds it for each system the launcher installs it on (Go cross-builds, no cgo)
// into build/dist/plutonium-<system>.zip, the release's assets. It needs Go 1.23 or later, which this build does not
// provide; apart from `assemble` for that reason.
plugins {
    base
}

val plutonium = layout.projectDirectory.dir("../../plutonium")
val out = layout.buildDirectory.dir("plutonium")

/** What Plutonium reads beside its binary, and the notices that go with it. */
fun CopySpec.plutoniumFiles() {
    from(plutonium) {
        include("data/**", "ids/**", "scripts/**", "accounts/**", "logs/**", "settings.toml", "LICENSE")
    }
    from(layout.projectDirectory.file("LICENSE-websocket.txt"))
}

val files = tasks.register<Sync>("plutoniumFiles") {
    description = "What Plutonium reads beside its binary."
    plutoniumFiles()
    into(out)
    preserve { include("plutonium", "plutonium.exe") }
}

tasks.register<Exec>("plutonium") {
    description = "Plutonium: go build into build/plutonium."
    group = "build"
    dependsOn(files)
    workingDir(plutonium)
    val binary = out.map { it.file("plutonium").asFile.path }
    commandLine("go", "build", "-trimpath", "-o", binary.get(), ".")
}

// The launcher's systems (docs/launcher.md §6.2) and Go's names for them.
val systems = mapOf(
    "linux-x64" to ("linux" to "amd64"),
    "windows-x64" to ("windows" to "amd64"),
    "macos-arm64" to ("darwin" to "arm64"),
    "macos-x64" to ("darwin" to "amd64"),
)

val dist = tasks.register("dist") {
    description = "Plutonium for each system the launcher installs it on: build/dist/plutonium-<system>.zip."
    group = "build"
}

for ((system, goos) in systems) {
    val exe = if (goos.first == "windows") "plutonium.exe" else "plutonium"
    val binary = layout.buildDirectory.file("cross/$system/$exe")
    val build = tasks.register<Exec>("plutonium-$system") {
        description = "Plutonium for $system."
        workingDir(plutonium)
        environment("GOOS", goos.first)
        environment("GOARCH", goos.second)
        environment("CGO_ENABLED", "0")
        inputs.files(fileTree(plutonium) { include("*.go", "go.mod", "go.sum") })
        outputs.file(binary)
        commandLine("go", "build", "-trimpath", "-o", binary.get().asFile.path, ".")
    }
    val zip = tasks.register<Zip>("plutoniumZip-$system") {
        archiveFileName = "plutonium-$system.zip"
        destinationDirectory = layout.buildDirectory.dir("dist")
        isPreserveFileTimestamps = false
        isReproducibleFileOrder = true
        plutoniumFiles()
        from(build)
    }
    dist.configure { dependsOn(zip) }
}

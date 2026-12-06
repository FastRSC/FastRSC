// Plutonium (clients/plutonium), a headless bot in Go: `:clients:plutonium:plutonium` builds it with the Go toolchain
// (`go build`, its modules fetched by Go) into build/plutonium, beside the data, ids, scripts and settings it reads from
// its folder. `:clients:plutonium:dist` builds it for each system the launcher installs it on (Go cross-builds, no cgo)
// into build/dist/plutonium-<system>.zip, the release's assets. It needs Go 1.21 or later, which this build does not
// provide; apart from `assemble` for that reason.
plugins {
    base
}

val plutonium = layout.projectDirectory.dir("../../plutonium")
val out = layout.buildDirectory.dir("plutonium")

/** What Plutonium reads beside its binary, and its licence. */
fun CopySpec.plutoniumFiles() {
    from(plutonium) {
        include("data/**", "ids/**", "scripts/**", "accounts/**", "logs/**", "settings.toml", "LICENSE")
    }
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

// The Go toolchain's version, read when a build runs: with the sources, the target and -trimpath, all a binary depends on.
val goVersion = providers.exec { commandLine("go", "env", "GOVERSION") }.standardOutput.asText.map { it.trim() }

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
            .withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.property("go", goVersion)
        inputs.property("target", "${goos.first}/${goos.second} CGO_ENABLED=0 -trimpath")
        outputs.file(binary).withPropertyName("binary")
        // The binary named relative to the working directory: the command's arguments are part of the cache key, so an
        // absolute path would give every checkout a key of its own. -trimpath keeps every path out of the binary.
        commandLine("go", "build", "-trimpath", "-o", binary.get().asFile.relativeTo(plutonium.asFile).path, ".")
        outputs.cacheIf { true }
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

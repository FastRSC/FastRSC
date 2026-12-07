// Plutonium (clients/plutonium), a headless bot in Go: `:clients:plutonium:plutonium` builds it with the Go toolchain
// (`go build`, its modules fetched by Go) into build/plutonium, beside the data, ids, scripts and settings it reads from
// its folder. `:clients:plutonium:dist` builds it for each system the launcher installs it on (Go cross-builds, no cgo)
// into build/dist/plutonium-<system>.zip, the release's assets. `:clients:plutonium:image` is the build context of
// its container image (tools/launcher/docker/plutonium): the linux-x64 build the zip holds, a linux-arm64 one, and its
// files with the launcher's login key as data/RSA.json. `:clients:plutonium:test` is `go test`. It needs Go 1.21 or
// later, which this build does not provide; apart from `assemble` and `check` for that reason.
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

tasks.register<Exec>("test") {
    description = "Plutonium's tests: go test."
    group = "verification"
    workingDir(plutonium)
    commandLine("go", "test", ".")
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

/** Plutonium cross-built for `system`, Go's `goos` and `goarch`, into build/cross/<system>. */
fun cross(system: String, goos: Pair<String, String>): TaskProvider<Exec> {
    val exe = if (goos.first == "windows") "plutonium.exe" else "plutonium"
    val binary = layout.buildDirectory.file("cross/$system/$exe")
    return tasks.register<Exec>("plutonium-$system") {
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
}

val builds = systems.mapValues { (system, goos) -> cross(system, goos) }
for ((system, build) in builds) {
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

// The container image's context: linux-amd64/plutonium, the very build plutonium-linux-x64.zip holds;
// linux-arm64/plutonium, built the same way; and plutonium/, the files the zips hold beside it, data/RSA.json the
// launcher's login key as ClientConfigs writes it, since the image's Plutonium logs in through a launcher alone; and the
// image's entry point.
val launcherKey = rootProject.layout.projectDirectory
    .file("launcher/src/main/resources/fastrsc/launcher/login-rsa.pub.pem")
val rsaJson = tasks.register("plutoniumImageKey") {
    description = "The launcher's login key as Plutonium's data/RSA.json."
    val pem = launcherKey
    val out = layout.buildDirectory.file("image-key/RSA.json")
    inputs.file(pem).withPropertyName("key").withPathSensitivity(PathSensitivity.NONE)
    outputs.file(out)
    doLast {
        val der = java.util.Base64.getMimeDecoder().decode(
            pem.asFile.readText().replace(Regex("-----[A-Z ]+-----"), ""))
        val key = java.security.KeyFactory.getInstance("RSA")
            .generatePublic(java.security.spec.X509EncodedKeySpec(der)) as java.security.interfaces.RSAPublicKey
        out.get().asFile.writeText("{\"Exponent\":\"${key.publicExponent}\",\"Modulus\":\"${key.modulus}\"}\n")
    }
}
val arm64 = cross("linux-arm64", "linux" to "arm64")
tasks.register<Sync>("image") {
    description = "Plutonium's container image's build context: build/image."
    group = "build"
    into(layout.buildDirectory.dir("image"))
    into("plutonium") {
        plutoniumFiles()
        exclude("data/RSA.json")
    }
    into("plutonium/data") { from(rsaJson) }
    into("linux-amd64") { from(builds.getValue("linux-x64")) }
    into("linux-arm64") { from(arm64) }
    from(rootProject.layout.projectDirectory.file("tools/launcher/docker/plutonium/entrypoint"))
}

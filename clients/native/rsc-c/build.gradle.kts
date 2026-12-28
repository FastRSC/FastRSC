// rsc-c (clients/rsc-c), a C client, built with its own Makefiles in copies of its sources under build/, so no object
// file lands in the vendored tree. Every build has fastrsc's Worlds panel in it (WITH_LAUNCHER, src/launcher: the
// launcher's API on 127.0.0.1) and rsc-c's own RSA (src/lib/rsa/rsa-tiny.c) in place of OpenSSL's, so the client needs
// SDL2 alone:
// - `mudclient`: this system's client, build/rsc-c/native/mudclient beside its cache/: on Linux on the system's SDL2
//   (sdl2-config); on macOS on SDL2 built from its release's source and linked in (tools/clients/sdl2, universal);
// - `mudclientWindows`: the Windows x64 client, cross-built by its Makefile.windows with zig (tools/clients/zig) on SDL2
//   built from source the same way and linked in, build/rsc-c/windows/mudclient.exe;
// - `dist`: this system's release assets, build/dist/rsc-c-<system>.zip: linux-x64 and windows-x64 on Linux,
//   macos-arm64 and macos-x64 on macOS.
// It needs make, a C compiler, cmake (SDL2's build) and on Linux SDL2's development files; apart from `assemble` for
// that reason. Its other targets (the web, the consoles) are its Makefile.* and build-*.sh, by hand.

plugins {
    base
}

val rscC = layout.projectDirectory.dir("../../rsc-c")

/** The paths of rsc-c a build of these extra paths reads. */
fun included(vararg extra: String) = listOf("Makefile", "src/**", "cache/**", *extra)

/** rsc-c's sources with these paths too, copied to build/rsc-c/<target> to build there. */
fun sources(target: String, vararg extra: String) = tasks.register<Sync>("rscCSources-$target") {
    description = "rsc-c's sources, copied to build/rsc-c/$target to build there."
    from(rscC) {
        include(included(*extra))
    }
    into(layout.buildDirectory.dir("rsc-c/$target"))
}

/** What a command prints, read when a build runs: a toolchain's account of itself, for a build's cache key. */
fun printed(vararg command: String) = providers.exec { commandLine(*command) }.standardOutput.asText

/**
 * A make restored from the build cache when nothing it reads has changed: rsc-c's paths it copies (`extra` beside the
 * common ones), keyed on their paths inside rsc-c; the make's arguments; and each toolchain's account of itself
 * (`toolchain`: the compiler's version, the libraries'). Its output is the binary alone: built without debug information
 * and stripped, with no date and no path of the build compiled in, it is the same for the same inputs. Each run builds
 * from no objects: make does not see a changed argument, and would link the objects of the last.
 */
fun Exec.cachedMake(work: Provider<Directory>, binary: String, args: List<String>, extra: List<String>,
        toolchain: Map<String, Provider<String>>) {
    inputs.files(fileTree(rscC) { include(included(*extra.toTypedArray())) })
        .withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.property("make", args)
    toolchain.forEach { (name, value) -> inputs.property(name, value) }
    outputs.file(work.map { it.file(binary) }).withPropertyName("binary")
    outputs.cacheIf { true }
    val dir = work.get().asFile
    doFirst {
        dir.walk().filter { it.isFile && (it.extension == "o" || it.name == binary) }
            .forEach { it.delete() }
    }
}

val macos = System.getProperty("os.name").startsWith("Mac")
val tools = rootDir.resolve("tools/clients")
/** cli-build's zig pins, which tools/clients/zig takes. */
val zigPins = providers.fileContents(layout.settingsDirectory.file("tools/launcher/cli-build")).asText
    .map { text -> text.lines().filter { it.startsWith("ZIG_") }.joinToString("\n") }

/**
 * SDL2 built from its release's source for a target of tools/clients/sdl2, into build/sdl2/<target>: restored from the
 * build cache while the script (its pinned tarball and flags), its key and, for Windows, zig's pins are unchanged.
 */
fun sdl2(target: String, toolchain: Map<String, Provider<String>>): TaskProvider<Exec> =
    tasks.register<Exec>("sdl2-$target") {
        description = "SDL2 from its release's source, static, for $target: build/sdl2/$target."
        val out = layout.buildDirectory.dir("sdl2/$target")
        inputs.files(tools.resolve("sdl2"), tools.resolve("keys")).withPropertyName("script")
            .withPathSensitivity(PathSensitivity.RELATIVE)
        toolchain.forEach { (name, value) -> inputs.property(name, value) }
        outputs.dir(out).withPropertyName("sdl2")
        outputs.cacheIf { true }
        doFirst { delete(out) }
        commandLine(tools.resolve("sdl2").path, target, out.get().asFile.path)
    }

/**
 * Make's arguments that link the SDL2 installed in `prefix` in, its path relative to the make's folder `work`, and
 * `libs` after its libraries.
 */
fun linkedSdl2(work: Provider<Directory>, prefix: Provider<Directory>, libs: String = ""): List<String> {
    val config = work.get().asFile.toPath().relativize(prefix.get().asFile.toPath()).resolve("bin/sdl2-config")
    return listOf("SDL2_CFLAGS=\$(shell $config --cflags)", "SDL2_LIBS=\$(shell $config --static-libs) $libs".trim())
}

/** This system's client for one architecture: make in build/rsc-c/<target>, `cc` there given as cc. */
fun native(target: String, cc: String, sdl2: TaskProvider<Exec>? = null): TaskProvider<Exec> {
    val copy = sources(target)
    val work = layout.buildDirectory.dir("rsc-c/$target")
    val make = tasks.register<Exec>("mudclient-$target") {
        description = "rsc-c's client for $target: make in build/rsc-c/$target."
        dependsOn(copy)
        workingDir(work)
        val args = mutableListOf("make", "-j4", "DEBUG=0", "WITH_OPENSSL=0", "WITH_LAUNCHER=1", "CC=$cc")
        val toolchain = mutableMapOf("cc" to printed(cc.split(' ')[0], "--version"))
        if (sdl2 != null) {
            dependsOn(sdl2)
            args += linkedSdl2(work, layout.buildDirectory.dir("sdl2/macos"))
            inputs.files(sdl2).withPropertyName("sdl2").withPathSensitivity(PathSensitivity.RELATIVE)
        } else {
            toolchain["sdl2"] = printed("sdl2-config", "--version", "--cflags", "--libs")
            toolchain["libc"] = printed("getconf", "GNU_LIBC_VERSION")
        }
        commandLine(args)
        cachedMake(work, "mudclient", args, emptyList(), toolchain)
    }
    return make
}

val dist = tasks.register("dist") {
    description = "rsc-c for the systems this one builds: build/dist/rsc-c-<system>.zip."
    group = "build"
}

fun zip(system: String, build: TaskProvider<Exec>, binary: String, extra: CopySpec.() -> Unit) {
    val zip = tasks.register<Zip>("rscCZip-$system") {
        archiveFileName = "rsc-c-$system.zip"
        destinationDirectory = layout.buildDirectory.dir("dist")
        isPreserveFileTimestamps = false
        isReproducibleFileOrder = true
        dependsOn(build)
        val work = build.map { it.workingDir }
        from(work) {
            include(binary, "cache/**")
            exclude("cache/*.backup")
        }
        from(rscC.file("COPYING"))
        extra()
    }
    dist.configure { dependsOn(zip) }
}

if (macos) {
    // SDL2 is built universal: each architecture links it in.
    val sdl2 = sdl2("macos", mapOf("cc" to printed("clang", "--version")))
    for ((system, arch) in listOf("macos-arm64" to "arm64", "macos-x64" to "x86_64")) {
        val build = native(system, "clang -arch $arch", sdl2)
        zip(system, build, "mudclient") {
            from(sdl2.map { layout.buildDirectory.file("sdl2/macos/share/licenses/SDL2/LICENSE.txt") }) {
                rename { "LICENSE-SDL2.txt" }
            }
        }
    }
    tasks.register("mudclient") {
        description = "rsc-c's client for this Mac's architecture."
        group = "build"
        val arch = System.getProperty("os.arch")
        dependsOn(if (arch == "aarch64") "mudclient-macos-arm64" else "mudclient-macos-x64")
    }
} else {
    val build = native("native", "cc")
    tasks.register("mudclient") {
        description = "rsc-c's client for this system: build/rsc-c/native/mudclient."
        group = "build"
        dependsOn(build)
    }
    zip("linux-x64", build, "mudclient") {}

    val sdl2Windows = sdl2("windows-x64", mapOf("zig" to zigPins))
    // The resource scripts, not the compiled .res beside them, which make would take as built.
    val windowsPaths = listOf("Makefile.windows", "win/*.rc", "win/*.ico", "cglm/include/**")
    val windowsCopy = sources("windows", *windowsPaths.toTypedArray())
    val windows = tasks.register<Exec>("mudclientWindows") {
        description = "rsc-c's Windows x64 client, cross-built with zig: build/rsc-c/windows/mudclient.exe."
        group = "build"
        dependsOn(windowsCopy, sdl2Windows)
        val work = layout.buildDirectory.dir("rsc-c/windows")
        workingDir(work)
        val zig = work.get().asFile.toPath().relativize(tools.resolve("zig").toPath())
        // DEBUG empty: Makefile.windows's release flags (stripped). zig takes no -mwindows: the subsystem that opens no
        // console window is the linker's. Upstream's packet-stream.c trips clang's pointer-type errors on Windows. zig
        // links the same bytes from the same sources (no link time). No OpenGL: the software renderer.
        val args = listOf("make", "-f", "Makefile.windows", "-j4", "DEBUG=", "WITH_LAUNCHER=1",
            "CC=$zig cc -target x86_64-windows-gnu -Wno-error=incompatible-pointer-types", "WINDRES=$zig rc /fo",
            "GL_CFLAGS=", "GL_LIBS=") +
            linkedSdl2(work, layout.buildDirectory.dir("sdl2/windows-x64"), "-Wl,--subsystem,windows")
        commandLine(args)
        cachedMake(work, "mudclient.exe", args, windowsPaths, mapOf("zig" to zigPins))
        inputs.files(sdl2Windows).withPropertyName("sdl2").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.file(tools.resolve("zig")).withPropertyName("zigScript").withPathSensitivity(PathSensitivity.NONE)
    }
    zip("windows-x64", windows, "mudclient.exe") {
        from(sdl2Windows.map { layout.buildDirectory.file("sdl2/windows-x64/share/licenses/SDL2/LICENSE.txt") }) {
            rename { "LICENSE-SDL2.txt" }
        }
    }
}

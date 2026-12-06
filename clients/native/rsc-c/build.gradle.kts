// rsc-c (clients/rsc-c), a C client, built with its own Makefiles in copies of its sources under build/, so no object
// file lands in the vendored tree. Every build has fastrsc's Worlds panel in it (WITH_LAUNCHER, src/launcher: the
// launcher's API on 127.0.0.1) and rsc-c's own RSA (src/lib/rsa/rsa-tiny.c) in place of OpenSSL's, so the client needs
// SDL2 alone:
// - `mudclient`: this system's client, build/rsc-c/native/mudclient beside its cache/ (Linux; macOS needs
//   -Prsc-c.sdl2Framework=<the folder holding SDL2.framework>, from SDL2's release dmg);
// - `mudclientWindows`: the Windows client, cross-built by its Makefile.windows with mingw-w64 (32-bit, on the SDL2
//   2.0.20 beside it), build/rsc-c/windows/mudclient.exe;
// - `dist`: this system's release assets, build/dist/rsc-c-<system>.zip: linux-x64 and windows-x64 on Linux,
//   macos-arm64 and macos-x64 on macOS.
// It needs make, a C compiler and SDL2's development files (sdl2-config), and for Windows i686-w64-mingw32-gcc, which
// this build does not provide; apart from `assemble` for that reason. Its other targets (the web, the consoles) are its
// Makefile.* and build-*.sh, by hand.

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
val sdl2Framework = providers.gradleProperty("rsc-c.sdl2Framework")

/** This system's client for one architecture: make in build/rsc-c/<target>, `cc` there given as cc. */
fun native(target: String, cc: String): TaskProvider<Exec> {
    val copy = sources(target)
    val work = layout.buildDirectory.dir("rsc-c/$target")
    val make = tasks.register<Exec>("mudclient-$target") {
        description = "rsc-c's client for $target: make in build/rsc-c/$target."
        dependsOn(copy)
        workingDir(work)
        val args = mutableListOf("make", "-j4", "DEBUG=0", "WITH_OPENSSL=0", "WITH_LAUNCHER=1", "CC=$cc")
        val toolchain = mutableMapOf("cc" to printed(cc.split(' ')[0], "--version"))
        if (macos) {
            val frameworks = sdl2Framework.orNull
                ?: throw GradleException("rsc-c on macOS needs -Prsc-c.sdl2Framework=<the folder holding SDL2.framework>")
            args += "SDL2_CFLAGS=-F$frameworks -I$frameworks/SDL2.framework/Headers"
            args += "SDL2_LIBS=-F$frameworks -framework SDL2 -Wl,-rpath,@executable_path"
            inputs.dir(frameworks).withPropertyName("sdl2Framework").withPathSensitivity(PathSensitivity.RELATIVE)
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
    // SDL2.framework is universal: each architecture links it, and it goes beside each, found by the rpath.
    for ((system, arch) in listOf("macos-arm64" to "arm64", "macos-x64" to "x86_64")) {
        val build = native(system, "clang -arch $arch")
        zip(system, build, "mudclient") {
            from(sdl2Framework.map { file(it) }) { include("SDL2.framework/**") }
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

    val mingw = "i686-w64-mingw32"
    val windowsPaths = listOf("Makefile.windows", "win/**", "SDL2-2.0.20/$mingw/**", "glew-2.1.0/include/**",
        "glew-2.1.0/lib/Release/Win32/**", "cglm/include/**")
    val windowsCopy = sources("windows", *windowsPaths.toTypedArray())
    val windows = tasks.register<Exec>("mudclientWindows") {
        description = "rsc-c's Windows client, cross-built with mingw-w64: build/rsc-c/windows/mudclient.exe."
        group = "build"
        dependsOn(windowsCopy)
        val work = layout.buildDirectory.dir("rsc-c/windows")
        workingDir(work)
        // DEBUG empty: Makefile.windows's release flags (stripped, no console window). GCC 14 made its pointer-type
        // warnings errors, which upstream's packet-stream.c trips on Windows. No link time in the executable's header,
        // so the same sources link the same bytes.
        val args = listOf("make", "-f", "Makefile.windows", "-j4", "DEBUG=", "WITH_LAUNCHER=1",
            "CC=$mingw-gcc -Wno-error=incompatible-pointer-types -Wl,--no-insert-timestamp")
        commandLine(args)
        cachedMake(work, "mudclient.exe", args, windowsPaths, mapOf(
            "cc" to printed("$mingw-gcc", "--version"),
            "windres" to printed("$mingw-windres", "--version")))
        // mingw-w64's own libraries, which the executable links statically: their folder, by content.
        inputs.dir(printed("$mingw-gcc", "-print-file-name=libmingwex.a").map { File(it.trim()).parentFile })
            .withPropertyName("crt").withPathSensitivity(PathSensitivity.RELATIVE)
    }
    zip("windows-x64", windows, "mudclient.exe") {
        from(rscC.dir("SDL2-2.0.20/$mingw/bin")) { include("SDL2.dll") }
        from(rscC.file("SDL2-2.0.20/COPYING.txt")) { rename { "LICENSE-SDL2.txt" } }
    }
}

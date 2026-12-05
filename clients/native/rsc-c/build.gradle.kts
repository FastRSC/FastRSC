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

/** rsc-c's sources with these paths too, copied to build/rsc-c/<target> to build there. */
fun sources(target: String, vararg extra: String) = tasks.register<Sync>("rscCSources-$target") {
    description = "rsc-c's sources, copied to build/rsc-c/$target to build there."
    from(rscC) {
        include("Makefile", "src/**", "cache/**", *extra)
    }
    into(layout.buildDirectory.dir("rsc-c/$target"))
    // The objects and the binary of the last build stay, so make rebuilds only what changed.
    preserve { include("**/*.o", "**/*.res", "mudclient", "mudclient.exe") }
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
        if (macos) {
            val frameworks = sdl2Framework.orNull
                ?: throw GradleException("rsc-c on macOS needs -Prsc-c.sdl2Framework=<the folder holding SDL2.framework>")
            args += "SDL2_CFLAGS=-F$frameworks -I$frameworks/SDL2.framework/Headers"
            args += "SDL2_LIBS=-F$frameworks -framework SDL2 -Wl,-rpath,@executable_path"
        }
        commandLine(args)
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
    val windowsCopy = sources("windows", "Makefile.windows", "win/**", "SDL2-2.0.20/$mingw/**", "glew-2.1.0/include/**",
        "glew-2.1.0/lib/Release/Win32/**", "cglm/include/**")
    val windows = tasks.register<Exec>("mudclientWindows") {
        description = "rsc-c's Windows client, cross-built with mingw-w64: build/rsc-c/windows/mudclient.exe."
        group = "build"
        dependsOn(windowsCopy)
        workingDir(layout.buildDirectory.dir("rsc-c/windows"))
        // DEBUG empty: Makefile.windows's release flags (stripped, no console window). GCC 14 made its pointer-type
        // warnings errors, which upstream's packet-stream.c trips on Windows.
        commandLine("make", "-f", "Makefile.windows", "-j4", "DEBUG=", "WITH_LAUNCHER=1",
            "CC=$mingw-gcc -Wno-error=incompatible-pointer-types")
    }
    zip("windows-x64", windows, "mudclient.exe") {
        from(rscC.dir("SDL2-2.0.20/$mingw/bin")) { include("SDL2.dll") }
        from(rscC.file("SDL2-2.0.20/COPYING.txt")) { rename { "LICENSE-SDL2.txt" } }
    }
}

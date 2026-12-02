// rsc-c (clients/rsc-c), a C client, built with its own Makefiles in copies of its sources under build/, so no object
// file lands in the vendored tree. Every build has fastrsc's launcher in it (WITH_LAUNCHER, src/launcher: --launcher and
// the WebSocket) on a static mbedTLS this build fetches from its release, checked against the SHA-256 below, and rsc-c's
// own RSA (src/lib/rsa/rsa-tiny.c) in place of OpenSSL's, so the client needs SDL2 alone:
// - `mudclient`: this system's client, build/rsc-c/native/mudclient beside its cache/ (Linux; macOS needs
//   -Prsc-c.sdl2Framework=<the folder holding SDL2.framework>, from SDL2's release dmg);
// - `mudclientWindows`: the Windows client, cross-built by its Makefile.windows with mingw-w64 (32-bit, on the SDL2
//   2.0.20 beside it), build/rsc-c/windows/mudclient.exe;
// - `dist`: this system's release assets, build/dist/rsc-c-<system>.zip: linux-x64 and windows-x64 on Linux,
//   macos-arm64 and macos-x64 on macOS.
// It needs make, a C compiler and SDL2's development files (sdl2-config), and for Windows i686-w64-mingw32-gcc, which
// this build does not provide; apart from `assemble` for that reason. Its other targets (the web, the consoles) are its
// Makefile.* and build-*.sh, by hand.
import java.security.MessageDigest

plugins {
    base
}

val rscC = layout.projectDirectory.dir("../../rsc-c")

val mbedtlsVersion = "3.6.8"
val mbedtlsSha256 = "bc54b818e87f49c0b3281dd85d24adaede0e63b4e822e3fbd49c005a38b9595b"
val mbedtlsUrl = "https://github.com/Mbed-TLS/mbedtls/releases/download/mbedtls-$mbedtlsVersion/mbedtls-$mbedtlsVersion.tar.bz2"
val mbedtlsTarball = layout.buildDirectory.file("mbedtls/mbedtls-$mbedtlsVersion.tar.bz2")

val mbedtlsDownload = tasks.register("mbedtlsDownload") {
    description = "mbedTLS $mbedtlsVersion's release, checked against its SHA-256."
    val url = mbedtlsUrl
    val sha256 = mbedtlsSha256
    val file = mbedtlsTarball
    inputs.property("sha256", sha256)
    outputs.file(file)
    doLast {
        val f = file.get().asFile
        f.parentFile.mkdirs()
        java.net.URI(url).toURL().openStream().use { s -> f.outputStream().use { s.copyTo(it) } }
        val got = MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) }
        if (got != sha256) {
            f.delete()
            throw GradleException("$url has SHA-256 $got, not $sha256")
        }
    }
}

/** mbedTLS's static libraries built in build/mbedtls/<target> by `make lib` with these make variables. */
fun mbedtls(target: String, vararg make: String): Pair<TaskProvider<Exec>, Provider<Directory>> {
    val dir = layout.buildDirectory.dir("mbedtls/$target")
    val source = dir.map { it.dir("mbedtls-$mbedtlsVersion") }
    val unpack = tasks.register<Sync>("mbedtlsSources-$target") {
        description = "mbedTLS's sources for $target."
        dependsOn(mbedtlsDownload)
        from(tarTree(resources.bzip2(mbedtlsTarball)))
        into(dir)
        preserve { include("**/*.o", "**/*.a") }
    }
    val build = tasks.register<Exec>("mbedtls-$target") {
        description = "mbedTLS's static libraries for $target."
        dependsOn(unpack)
        workingDir(source)
        inputs.property("make", make.toList())
        outputs.files(source.map { s -> listOf("tls", "x509", "crypto").map { s.file("library/libmbed$it.a") } })
        commandLine(listOf("make", "-j4", "lib") + make)
    }
    return build to source
}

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

/** The notices that go beside the client: rsc-c's AGPL and mbedTLS's licence. */
fun CopySpec.notices(mbedtlsSource: Provider<Directory>) {
    from(rscC.file("COPYING"))
    from(mbedtlsSource.map { it.file("LICENSE") }) { rename { "LICENSE-mbedtls.txt" } }
}

val macos = System.getProperty("os.name").startsWith("Mac")
val sdl2Framework = providers.gradleProperty("rsc-c.sdl2Framework")

/** This system's client for one architecture: make in build/rsc-c/<target>, `cc` there given as cc. */
fun native(target: String, cc: String): Pair<TaskProvider<Exec>, Provider<Directory>> {
    val (mbedtlsLib, mbedtlsSource) = mbedtls(target, "CC=$cc")
    val copy = sources(target)
    val work = layout.buildDirectory.dir("rsc-c/$target")
    val make = tasks.register<Exec>("mudclient-$target") {
        description = "rsc-c's client for $target: make in build/rsc-c/$target."
        dependsOn(copy, mbedtlsLib)
        workingDir(work)
        val args = mutableListOf(
            "make", "-j4", "DEBUG=0", "WITH_OPENSSL=0", "WITH_LAUNCHER=1", "CC=$cc",
            "MBEDTLS=" + mbedtlsSource.get().asFile.path)
        if (macos) {
            val frameworks = sdl2Framework.orNull
                ?: throw GradleException("rsc-c on macOS needs -Prsc-c.sdl2Framework=<the folder holding SDL2.framework>")
            args += "SDL2_CFLAGS=-F$frameworks -I$frameworks/SDL2.framework/Headers"
            args += "SDL2_LIBS=-F$frameworks -framework SDL2 -Wl,-rpath,@executable_path"
        }
        commandLine(args)
    }
    return make to mbedtlsSource
}

val dist = tasks.register("dist") {
    description = "rsc-c for the systems this one builds: build/dist/rsc-c-<system>.zip."
    group = "build"
}

fun zip(system: String, build: TaskProvider<Exec>, mbedtlsSource: Provider<Directory>, binary: String,
        extra: CopySpec.() -> Unit) {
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
        notices(mbedtlsSource)
        extra()
    }
    dist.configure { dependsOn(zip) }
}

if (macos) {
    // SDL2.framework is universal: each architecture links it, and it goes beside each, found by the rpath.
    for ((system, arch) in listOf("macos-arm64" to "arm64", "macos-x64" to "x86_64")) {
        val (build, mbedtlsSource) = native(system, "clang -arch $arch")
        zip(system, build, mbedtlsSource, "mudclient") {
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
    val (build, mbedtlsSource) = native("native", "cc")
    tasks.register("mudclient") {
        description = "rsc-c's client for this system: build/rsc-c/native/mudclient."
        group = "build"
        dependsOn(build)
    }
    zip("linux-x64", build, mbedtlsSource, "mudclient") {}

    val mingw = "i686-w64-mingw32"
    val (windowsMbedtls, windowsMbedtlsSource) = mbedtls("windows", "CC=$mingw-gcc", "AR=$mingw-ar", "WINDOWS_BUILD=1")
    val windowsCopy = sources("windows", "Makefile.windows", "win/**", "SDL2-2.0.20/$mingw/**", "glew-2.1.0/include/**",
        "glew-2.1.0/lib/Release/Win32/**", "cglm/include/**")
    val windows = tasks.register<Exec>("mudclientWindows") {
        description = "rsc-c's Windows client, cross-built with mingw-w64: build/rsc-c/windows/mudclient.exe."
        group = "build"
        dependsOn(windowsCopy, windowsMbedtls)
        workingDir(layout.buildDirectory.dir("rsc-c/windows"))
        // DEBUG empty: Makefile.windows's release flags (stripped, no console window). GCC 14 made its pointer-type
        // warnings errors, which upstream's packet-stream.c trips on Windows.
        commandLine("make", "-f", "Makefile.windows", "-j4", "DEBUG=", "WITH_LAUNCHER=1",
            "CC=$mingw-gcc -Wno-error=incompatible-pointer-types",
            "MBEDTLS=" + windowsMbedtlsSource.get().asFile.path)
    }
    zip("windows-x64", windows, windowsMbedtlsSource, "mudclient.exe") {
        from(rscC.dir("SDL2-2.0.20/$mingw/bin")) { include("SDL2.dll") }
        from(rscC.file("SDL2-2.0.20/COPYING.txt")) { rename { "LICENSE-SDL2.txt" } }
    }
}

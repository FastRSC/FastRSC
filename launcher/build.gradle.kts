// The launcher (docs/launcher.md, docs/launcher-tunnel.md): signs in with the website, installs the clients from the
// signed release, and is the local server they log in to, carrying each login to its world over a link. It stands alone
// but for :prelogin (the login's decoding) and :net (the connections: accepting, reading, writing in order), both shared
// with the server, rsc-map-renderer's bot-link (MIT), the links, from the build settings.gradle.kts includes, and the
// libraries packed into the jar with it: FlatLaf (Apache-2.0), its look, without its native libraries, in Noto Sans (SIL
// OFL 1.1, in its resources beside its licence); zstd-jni (BSD-2-Clause), bot-link's compression, with its native
// libraries for every system the launcher ships for. The jar runs on Java 26 or later, bot-link's.
plugins {
    java
}

// A release's version, from its tag (.github/workflows/release.yml sets launcherVersion); a build of no release is "source"
// (Main.isSourceBuild), which runs its own classes always: it never hands over to an installed launcher or updates itself.
version = providers.gradleProperty("launcherVersion").getOrElse("source")

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation(project(":prelogin"))
    implementation(project(":net"))
    // Without the BOM rsc-map-renderer's modules enforce on themselves, as the website takes its libraries.
    implementation("openrsc.bot:bot-link") {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
    implementation("com.formdev:flatlaf:3.7.2")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 26
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

tasks.jar {
    archiveFileName = "fastrsc-launcher.jar"
    manifest {
        attributes("Main-Class" to "fastrsc.launcher.Main", "Implementation-Version" to project.version, "Multi-Release" to "true",
            // zstd-jni loads its native library, which Java 24 and later warn of unless the jar is let.
            "Enable-Native-Access" to "ALL-UNNAMED")
    }
    dependsOn(configurations.runtimeClasspath)
    from({ configurations.runtimeClasspath.get().map { zipTree(it) } }) {
        exclude("META-INF/MANIFEST.MF", "**/module-info.class", "com/formdev/flatlaf/natives/**")
        exclude("aix/**", "freebsd/**", "linux/arm/**", "linux/i386/**", "linux/loongarch64/**", "linux/mips64/**",
                "linux/ppc64/**", "linux/ppc64le/**", "linux/riscv64/**", "linux/s390x/**", "win/x86/**")
        rename("LICENSE", "LICENSE-flatlaf")
    }
    // bot-link's MIT notice, which its jar does not carry.
    from(gradle.includedBuild("rsc-map-renderer").projectDir.resolve("bot-link/LICENSE")) {
        into("META-INF")
        rename { "LICENSE-bot-link" }
    }
    duplicatesStrategy = DuplicatesStrategy.FAIL
}

tasks.test {
    useJUnitPlatform()
    systemProperty("java.awt.headless", "true")
    // ReadmeLinksTest: the public README's download links against the release's asset list.
    val readme = rootProject.file("README.md")
    val assets = rootProject.file(".github/release-assets.txt")
    inputs.files(readme, assets).withPropertyName("readmeLinks").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("fastrsc.readme", readme.relativeTo(projectDir).path)
    systemProperty("fastrsc.releaseAssets", assets.relativeTo(projectDir).path)
    // UpdaterTest: the packages' JVM options against a hand-over's.
    val packageScript = rootProject.file("tools/launcher/package")
    inputs.file(packageScript).withPropertyName("packageScript").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("fastrsc.packageScript", packageScript.relativeTo(projectDir).path)
    // NativeCliVectorsTest: the parity vectors fastrsc-cli (launcher-rs) is tested against, held to this launcher's code.
    inputs.dir(rootProject.file("launcher-rs/tests/vectors")).withPropertyName("nativeCliVectors")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    // NativeCliTunnelTest: the native fastrsc-cli run beside the Java one, end to end.
    dependsOn(":launcher-rs:cargoBuild")
    val binary = rootProject.file("launcher-rs/target/debug/fastrsc-cli"
            + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "")
    inputs.file(binary).withPropertyName("nativeCli").withPathSensitivity(PathSensitivity.NONE)
    systemProperty("fastrsc.nativeCli", binary.relativeTo(projectDir).path)
}

// The packages and runtimes for every system: tools/launcher/package (docs/launcher.md §7), from this jar.

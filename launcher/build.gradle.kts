// The launcher's window (docs/launcher.md, docs/launcher-tunnel.md): signs in with the website, installs the clients from
// the signed release, and runs the native fastrsc-cli (launcher-rs) as its tunnel, the local server the clients log in
// to. It stands alone but for the libraries packed into the jar with it: FlatLaf (Apache-2.0), its look, without its
// native libraries, in Noto Sans (SIL OFL 1.1, in its resources beside its licence). The jar runs on Java 26 or later.
plugins {
    java
}

// A release's version, from its tag (.github/workflows/release.yml sets launcherVersion); a build of no release is "source"
// (Main.isSourceBuild), which runs its own classes always: it never hands over to an installed launcher or updates itself,
// and runs the fastrsc-cli built beside it in this tree (CliTunnel.bundled), which its jar's build builds too.
version = providers.gradleProperty("launcherVersion").getOrElse("source")
val sourceBuild = version == "source"

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("com.formdev:flatlaf:3.7.2")
    // The parity tests: :prelogin's code against fastrsc-cli's vectors (NativeCliVectorsTest), and a stand-in world's
    // bot-link wire for its end-to-end run (NativeCliTunnelTest). Without the BOM rsc-map-renderer's modules enforce on
    // themselves, as the website takes its libraries.
    testImplementation(project(":prelogin"))
    testImplementation("openrsc.bot:bot-link") {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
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
        attributes("Main-Class" to "fastrsc.launcher.Main", "Implementation-Version" to project.version, "Multi-Release" to "true")
    }
    if (sourceBuild) {
        dependsOn(":launcher-rs:cargoBuild")
    }
    dependsOn(configurations.runtimeClasspath)
    from({ configurations.runtimeClasspath.get().map { zipTree(it) } }) {
        exclude("META-INF/MANIFEST.MF", "**/module-info.class", "com/formdev/flatlaf/natives/**")
        rename("LICENSE", "LICENSE-flatlaf")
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
    // UpdaterTest: the package's JVM options against a hand-over's.
    val packageScript = rootProject.file("tools/launcher/package")
    inputs.file(packageScript).withPropertyName("packageScript").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("fastrsc.packageScript", packageScript.relativeTo(projectDir).path)
    // NativeCliVectorsTest: the parity vectors fastrsc-cli (launcher-rs) is tested against, held to the Java code they come
    // from; NativeCliTunnelTest's transcript, frozen there.
    inputs.dir(rootProject.file("launcher-rs/tests/vectors")).withPropertyName("nativeCliVectors")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    // NativeCliTunnelTest and CliTunnelTest: the native fastrsc-cli run end to end.
    dependsOn(":launcher-rs:cargoBuild")
    val binary = rootProject.file("launcher-rs/target/debug/fastrsc-cli"
            + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "")
    inputs.file(binary).withPropertyName("nativeCli").withPathSensitivity(PathSensitivity.NONE)
    systemProperty("fastrsc.nativeCli", binary.relativeTo(projectDir).path)
}

// The packages and runtimes for every system: tools/launcher/package (docs/launcher.md §7), from this jar.

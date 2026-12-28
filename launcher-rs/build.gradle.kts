// fastrsc-cli, the launcher's tunnel and headless commands as one native program (docs/launcher-tunnel.md §10): a cargo
// crate. `check` runs its tests: cargo's, the parity vectors the Java launcher made frozen in tests/vectors among them,
// and NativeCliTunnelTest (tests/java), the program end to end against a stand-in website and world, held to the
// transcript the Java tunnel made. Cargo and the Rust of rust-toolchain.toml come from the machine (GitHub's runners have
// rustup).
plugins {
    java
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

sourceSets {
    main {
        java.setSrcDirs(listOf<String>())
        resources.setSrcDirs(listOf<String>())
    }
    test {
        java.setSrcDirs(listOf("tests/java"))
        resources.setSrcDirs(listOf<String>())
    }
}

dependencies {
    // The world's side of the run: :prelogin's frames and ISAAC, and a stand-in world's bot-link wire. Without the BOM
    // rsc-map-renderer's modules enforce on themselves, as the website takes its libraries.
    testImplementation(project(":prelogin"))
    testImplementation(project(":bot-link")) {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

/**
 * The workspace's Rust (rust-toolchain.toml, at the root) installed once, before any cargo runs: every cargo task here
 * depends on this one, since two cargo tasks at once on a machine without it each install it, and the second fails on
 * the first's files.
 */
val rustToolchain by tasks.registering(fastrsc.gradle.RustToolchain::class) {
    description = "the Rust of rust-toolchain.toml, installed by rustup where it is missing"
    toolchainFile = rootProject.layout.projectDirectory.file("rust-toolchain.toml")
}

/** The crates it shares with the world's Rust (rust/), built from their sources as path dependencies. */
val sharedSources = rootProject.files(
    "rust/java/Cargo.toml", "rust/java/src", "rust/prelogin/Cargo.toml", "rust/prelogin/src",
    "rust/net/Cargo.toml", "rust/net/src", "rust/botlink/Cargo.toml", "rust/botlink/src",
    "rust/addresses/Cargo.toml", "rust/addresses/src",
)

val cargoTest by tasks.registering(Exec::class) {
    description = "fastrsc-cli's tests, by cargo"
    group = "verification"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "test", "--locked")
    // The crate as a whole (its fuzz targets' sources and seeds among it, which tests/fuzz_seeds.rs reads), the
    // release catalog the release tool's tests read, and tools/launcher/local-release with the asset list it reads
    // (tests/local_release.rs).
    inputs.files(fileTree(".") { exclude("build/**", "target/**", "fuzz/target/**", "fuzz/corpus/**", "fuzz/artifacts/**") })
        .withPropertyName("crate").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(rootProject.file("tools/launcher/release-catalog.json")).withPropertyName("releaseCatalog")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(rootProject.file("tools/launcher/local-release"), rootProject.file(".github/release-assets.txt"))
        .withPropertyName("localRelease").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(sharedSources).withPropertyName("sharedCrates").withPathSensitivity(PathSensitivity.RELATIVE)
    // tests/notices.rs: every released program's third-party notices regenerated from the workspace's manifests and
    // bundled files (tools/launcher/notices) and held to the committed ones.
    inputs.files(
        rootProject.files(
            "tools/launcher/notices", "tools/launcher/licenses", "launcher-gui-rs/THIRD-PARTY.txt",
            "bot-lang-rs/engine/THIRD-PARTY.txt", "launcher-gui-rs/ui/fonts/OFL.txt", "clients/plutonium/LICENSE",
        ),
        rootProject.fileTree("launcher-gui-rs") { include("Cargo.toml") },
        rootProject.fileTree("bot-lang-rs") { include("Cargo.toml", "*/Cargo.toml") },
        rootProject.fileTree("rust") { include("*/Cargo.toml", "vendor/*/Cargo.toml") },
    ).withPropertyName("notices").withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    fastrsc.gradle.Cargo.cachedTest(this)
}

tasks.check {
    dependsOn(cargoTest)
}

/** The native fastrsc-cli built for this machine: the tests run it (this project's, the website's, the window's). */
val cargoBuild by tasks.registering(Exec::class) {
    description = "fastrsc-cli built by cargo, for the tests and a source build's window"
    dependsOn(rustToolchain)
    workingDir = projectDir
    commandLine("cargo", "build", "--locked")
    inputs.files(fileTree("src"), "Cargo.toml", "build.rs", "THIRD-PARTY.txt")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(sharedSources).withPropertyName("sharedCrates").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(fileTree("resources"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
    fastrsc.gradle.Cargo.workspace(this)
    inputs.property("system", System.getProperty("os.name") + " " + System.getProperty("os.arch"))
    outputs.file(rootProject.layout.projectDirectory.file(
        "target/debug/fastrsc-cli" + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""))
    // Its inputs are the crate's sources, resources and manifest and the workspace's.
    outputs.cacheIf { true }
}

tasks.test {
    useJUnitPlatform()
    dependsOn(cargoBuild)
    inputs.dir("tests/vectors").withPropertyName("vectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val binary = rootProject.file("target/debug/fastrsc-cli" + if (System.getProperty("os.name").startsWith("Windows")) ".exe" else "")
    inputs.file(binary).withPropertyName("nativeCli").withPathSensitivity(PathSensitivity.NONE)
    systemProperty("fastrsc.nativeCli", binary.absolutePath)
    // ReadmeLinksTest: the public README's download links against the release's asset list.
    val readme = rootProject.file("README.md")
    val assets = rootProject.file(".github/release-assets.txt")
    inputs.files(readme, assets).withPropertyName("readmeLinks").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("fastrsc.readme", readme.absolutePath)
    systemProperty("fastrsc.releaseAssets", assets.absolutePath)
}

// The launcher (docs/launcher.md): signs in with the website, picks a world and a character, installs the clients from
// the signed release and starts them logged in. It stands alone: no other module's code, and one library, FlatLaf
// (Apache-2.0), its look, packed into the jar without its native libraries, so the jar runs on Java 17 or later.
plugins {
    java
}

// A release's version, from its tag (.github/workflows/release.yml sets launcherVersion); a build of no release is 0, older
// than every release, so it takes the newest.
version = providers.gradleProperty("launcherVersion").getOrElse("0")

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("com.formdev:flatlaf:3.7.2")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 17
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

tasks.jar {
    archiveFileName = "fastrsc-launcher.jar"
    manifest {
        attributes("Main-Class" to "fastrsc.launcher.Main", "Implementation-Version" to project.version, "Multi-Release" to "true")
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
}

// The packages and runtimes for every system: tools/launcher/package (docs/launcher.md §7), from this jar.

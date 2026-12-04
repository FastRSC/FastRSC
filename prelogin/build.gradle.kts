// The game's protocol before a login, shared by the server and the launcher (docs/launcher-tunnel.md §4): the first
// frames' reader that tells the families apart, each family's login packet with its RSA and XTEA blocks, ISAAC, the
// login codes. No dependency, and Java 17, which the launcher runs on.
plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 17
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing,-options"))
}

tasks.test {
    useJUnitPlatform()
}

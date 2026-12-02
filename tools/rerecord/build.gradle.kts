plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // The recording reader, the target server and the ISAAC stream.
    implementation(project(":harness"))
    // The chat codes and the username hash a 196 to 203 client writes.
    implementation(project(":server"))
    implementation("tools.jackson.core:jackson-databind:3.1.2")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

application {
    mainClass = "fastrsc.tools.rerecord.Rerecord"
    applicationName = "rerecord"
    // The reference runs in this JVM, in a class loader of its own, as under `rrec verify`.
    applicationDefaultJvmArgs = listOf("-XX:MaxMetaspaceSize=1g", "--enable-native-access=ALL-UNNAMED",
        "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
}

// What the tests read from outside the checkout, as the build names it (buildSrc's TestInputs): TestInputs.dir(key) and the
// rest, which fail the test when it is missing, or skip it with -Pfastrsc.public, and MissingInputsListener, which writes
// down each test skipped so for the build's list at its end.
plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    api(platform("org.junit:junit-bom:5.11.3"))
    api("org.junit.jupiter:junit-jupiter-api")
    compileOnly("org.junit.platform:junit-platform-launcher")

    testImplementation("org.junit.jupiter:junit-jupiter")
    testImplementation("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

tasks.test {
    useJUnitPlatform()
}

import fastrsc.gradle.TestInputs

plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("com.github.luben:zstd-jni:1.5.6-9")
    implementation("tools.jackson.core:jackson-databind:3.1.2")
    // A deployment's replay boots its worlds on an empty database: an embedded Postgres unless one is named.
    implementation("io.zonky.test:embedded-postgres:2.2.2")
    implementation(platform("io.zonky.test.postgres:embedded-postgres-binaries-bom:19.0.0"))
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-amd64")
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-arm64v8")
    implementation("org.postgresql:postgresql:42.7.10")
    runtimeOnly("org.slf4j:slf4j-nop:2.0.17")

    // The deployment test's clients build their login and chat bytes with the server's own RSA and chat cipher;
    // ExtraDrawTest runs the server's NPC phase on a world the data root's conf builds.
    testImplementation(project(":server"))
    testImplementation(project(":world"))
    testImplementation(project(":test-inputs"))

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

application {
    mainClass = "fastrsc.harness.cli.Rrec"
    applicationName = "rrec"
    // Every replay loads a whole server in a class loader of its own; fastrsc's scripts run on
    // jdk.internal.vm.Continuation, which the target's unnamed module needs exported, and a target's
    // close lists the JVM's virtual threads through jdk.internal.vm's thread containers.
    applicationDefaultJvmArgs = listOf("-XX:MaxMetaspaceSize=2g", "--enable-native-access=ALL-UNNAMED",
        "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("1536m")
    jvmArgs("--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-XX:MaxMetaspaceSize=1g")
    // The deployment tests read the data root (-Pfastrsc.dataRoot, the root build) and run a deployment's jar: the one
    // -Pfastrsc.deploymentJar=<jar> names, else :backbone:fatJar's, built first. The heap (-Pfastrsc.testHeap) holds two
    // worlds per replay. The jar's classes are the input. In a run that also builds a named one, the tests start after
    // it, which is also what Gradle's check of a task reading another's output asks, and only then is its presence checked.
    mustRunAfter(":backbone:fatJar")
    if (!providers.gradleProperty("fastrsc.deploymentJar").isPresent) {
        dependsOn(":backbone:fatJar")
    }
    TestInputs.declare(this, "fastrsc.deploymentJar", rootDir.resolve("backbone/build/libs/fastrsc-deployment.jar")) {
        withNormalizer(ClasspathNormalizer::class)
    }
    providers.gradleProperty("fastrsc.deployment.keep").orNull?.let { systemProperty("fastrsc.deployment.keep", it) }
    // InboundLogSizingTest reads the recordings under -Pfastrsc.sizingCorpus=<dir>, and runs only with it.
    providers.gradleProperty("fastrsc.sizingCorpus").orNull?.let { systemProperty("fastrsc.sizingCorpus", it) }
    // BotZstdBench carries the recordings under -Pfastrsc.botZstdCorpus=<dir> as bot links, BrowserDeflateBench each of
    // their connections as a browser link; each runs only with it.
    providers.gradleProperty("fastrsc.botZstdCorpus").orNull?.let { systemProperty("fastrsc.botZstdCorpus", it) }
}

import fastrsc.gradle.LabPaths
import fastrsc.gradle.TestInputs

plugins {
    `java-library`
    `java-test-fixtures`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // The engine's store and socials interfaces this module implements.
    api(project(":server"))
    // The world's config, which a world's host reads its realm's defaults from.
    implementation(project(":world"))
    implementation("org.postgresql:postgresql:42.7.10")
    implementation("com.zaxxer:HikariCP:7.0.2")
    runtimeOnly("org.slf4j:slf4j-nop:2.0.17")
    // The importer's sources: upstream's SQLite (the version in upstream's server/lib) and MySQL schemas, and the
    // website export's OpenPGP signature.
    implementation("org.xerial:sqlite-jdbc:3.34.0")
    implementation("com.mysql:mysql-connector-j:9.4.0")
    implementation("org.bouncycastle:bcpg-jdk18on:1.80.2")

    // One embedded Postgres per test JVM, for this module's tests and every module whose tests boot a world.
    testFixturesApi("io.zonky.test:embedded-postgres:2.2.2")
    testFixturesApi(platform("io.zonky.test.postgres:embedded-postgres-binaries-bom:19.0.0"))
    testFixturesRuntimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-amd64")
    testFixturesRuntimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-arm64v8")
    testFixturesRuntimeOnly("org.slf4j:slf4j-nop:2.0.17")
    // The importer's MySQL path against a real server: MariaDB, which upstream's own deployment runs (docker-compose.yml).
    testImplementation("ch.vorburger.mariaDB4j:mariaDB4j-core:3.3.1")
    testRuntimeOnly("ch.vorburger.mariaDB4j:mariaDB4j-db-linux64:11.4.5")
    testImplementation(project(":test-inputs"))
    // A bot link's client, for the login tokens a link alone takes (SessionTokensEngineTest).
    testImplementation(testFixtures(project(":server")))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

// In the data directory FASTRSC_DATA names (buildSrc's LabPaths) where there is one, else in the build.
val dataVolume = LabPaths.get(project, "FASTRSC_DATA")?.let { file(it) }
val mariadbDir = providers.gradleProperty("backbone.mariadbDir")
    .orElse((if (dataVolume?.isDirectory == true) dataVolume.resolve("mariadb") else layout.buildDirectory.dir("mariadb").get().asFile).path)

// The load generator's class path, for the soak's crowd (fastrsc.load.Crowd).
val crowd: Configuration by configurations.creating {
    isCanBeConsumed = false
    isCanBeResolved = true
}

dependencies {
    crowd(project(":load"))
}

// The deliberately long runs, tagged "soak" (RandomKillTest, SoakTest), are left out of `test`: `soakTest` runs them.
fun Test.backboneTest() {
    // The box's memory is shared: one embedded Postgres per test JVM, small buffers. The tests that boot worlds read a
    // data root (-Pfastrsc.dataRoot=<dir>, the root build), with a heap for two worlds (-Pfastrsc.testHeap, 1536m).
    maxHeapSize = providers.gradleProperty("fastrsc.testHeap").getOrElse("1536m")
    jvmArgs("--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")
    // The reference's schema files the importer's fixture is built from: upstream's own SQLite schema, as the reference
    // creates it at boot (server/database/sqlite), -Pbackbone.upstreamDatabase.
    TestInputs.declare(this, "backbone.upstreamDatabase") { withPathSensitivity(PathSensitivity.RELATIVE) }
    // DeployExamplesTest's staff commands: the register's row (the design notes, -Pfastrsc.docs).
    TestInputs.declare(this, "fastrsc.docs", rootProject.file("docs")) { withPathSensitivity(PathSensitivity.RELATIVE) }
    // The embedded MariaDB's binaries (unpacked once, 370 MB) and each test JVM's data directory: on the data volume.
    systemProperty("backbone.mariadbDir", mariadbDir.get())
    // backbone.mariadbBase: an installed MariaDB 11.4 to run instead of MariaDB4j's linux-amd64 binaries.
    for (key in listOf("backbone.mariadbBase", "fastrsc.smoke.seconds", "fastrsc.smoke.out", "backbone.clanLatency.out",
            "fastrsc.kill.rounds", "fastrsc.kill.workers", "fastrsc.kill.seed",
            "fastrsc.kill.minutes", "fastrsc.soak.minutes", "fastrsc.soak.killEvery", "fastrsc.soak.players", "fastrsc.soak.seed",
            "fastrsc.soak.heap", "fastrsc.soak.dir")) {
        providers.gradleProperty(key).orNull?.let { systemProperty(key, it) }
    }
    // The tests that boot worlds in JVMs of their own (KilledWorld) run them on the deployment's jar: it is built first and
    // its classes are the input. A jar left in build/libs by an earlier build of other sources is never what they run.
    inputs.files(tasks.named("fatJar")).withPropertyName("deploymentJar").withNormalizer(ClasspathNormalizer::class)
}

tasks.test {
    useJUnitPlatform {
        excludeTags("soak")
    }
    backboneTest()
}

tasks.register<Test>("soakTest") {
    description = "The kill-at-a-random-tick and soak runs, on the data root (-Pfastrsc.dataRoot)."
    group = "verification"
    testClassesDirs = sourceSets.test.get().output.classesDirs
    classpath = sourceSets.test.get().runtimeClasspath
    useJUnitPlatform {
        includeTags("soak")
    }
    backboneTest()
    // The load generator's players, which the soak runs beside its worlds in a JVM of their own (SoakTest).
    val crowdPath: FileCollection = crowd
    inputs.files(crowdPath).withPropertyName("crowd").withNormalizer(ClasspathNormalizer::class)
    jvmArgumentProviders.add(CommandLineArgumentProvider { listOf("-Dfastrsc.crowd.classpath=" + crowdPath.asPath) })
}

// The content, which a world finds at boot (server's action/Content): in the jar, not on the compile path.
val content: Configuration by configurations.creating {
    isCanBeConsumed = false
    isCanBeResolved = true
}

dependencies {
    content(project(":content"))
}

// One jar for the worlds of one JVM of a deployment: the backbone, the server, the content and every dependency.
// Scripts run on jdk.internal.vm.Continuation, whose export `java -jar` takes from the manifest.
val fatJar = tasks.register<Jar>("fatJar") {
    description = "The backbone with the server, its content and dependencies, for a deployment's live worlds."
    group = "build"
    archiveFileName = "fastrsc-deployment.jar"
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    from(sourceSets.main.get().output)
    dependsOn(configurations.runtimeClasspath, content)
    from({ (configurations.runtimeClasspath.get() + content).filter { it.name.endsWith(".jar") }.map { zipTree(it) } }) {
        exclude("META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA", "META-INF/MANIFEST.MF", "module-info.class")
    }
    manifest {
        attributes(
            "Main-Class" to "fastrsc.backbone.Main",
            "Deployment-Contract" to "fastrsc.backbone.embed.EmbeddedDeployment",
            "Add-Exports" to "java.base/jdk.internal.vm",
            "Multi-Release" to "true",
        )
    }
}

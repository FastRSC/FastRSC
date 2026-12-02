plugins {
    java
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // The custom client's pieces (the login's RSA, the chat cipher), the stores accounts are seeded into, and the
    // deployment's schema for a Postgres world.
    implementation(project(":server"))
    implementation(project(":world"))
    implementation(project(":backbone"))
    implementation("org.postgresql:postgresql:42.7.10")
    implementation("io.zonky.test:embedded-postgres:2.2.2")
    implementation(platform("io.zonky.test.postgres:embedded-postgres-binaries-bom:19.0.0"))
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-amd64")
    runtimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-arm64v8")
    runtimeOnly("org.slf4j:slf4j-nop:2.0.17")
    // The persistence bench's upstream side: upstream's MySQL schema on MariaDB, the server its deployment runs
    // (docker-compose.yml), with the driver upstream's server/lib ships.
    implementation("ch.vorburger.mariaDB4j:mariaDB4j-core:3.3.1")
    runtimeOnly("ch.vorburger.mariaDB4j:mariaDB4j-db-linux64:11.4.5")
    implementation("com.mysql:mysql-connector-j:9.4.0")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

// One jar with every dependency: `java -jar fastrsc-load.jar bench …` or `… report …`.
tasks.register<Jar>("fatJar") {
    description = "The load generator, its bench and its report, with their dependencies."
    group = "build"
    archiveFileName = "fastrsc-load.jar"
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    from(sourceSets.main.get().output)
    dependsOn(configurations.runtimeClasspath)
    from({ configurations.runtimeClasspath.get().filter { it.name.endsWith(".jar") }.map { zipTree(it) } }) {
        exclude("META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA", "META-INF/MANIFEST.MF", "module-info.class")
    }
    manifest {
        attributes("Main-Class" to "fastrsc.load.Main", "Multi-Release" to "true")
    }
}

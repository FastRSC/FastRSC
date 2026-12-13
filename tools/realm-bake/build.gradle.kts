// A realm's map bake for a deployment (web's mapBake-<key>, docs/deploy.md, Baking the map): rsc-map-renderer's map-bake,
// then the route planner the pages run beside the bake's files, under api/nav/ (NavFiles).
plugins {
    java
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    // The bake itself, and under it the world's data, the planner's snapshot (world3d-bake) and its transports (nav).
    // Without the BOM it enforces on itself, which here only recommends, as in web.
    implementation("openrsc.bot:map-bake") {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
    implementation(platform(map.spring.boot.bom))

    testImplementation(project(":test-inputs"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "1g"
    // ItemSpritesTest: the client's cache, and the items each realm's server defines.
    inputs.dir(rootDir.resolve("clients/openrsc/Client_Base/Cache")).withPropertyName("clientCache")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(rootDir.resolve("web/frontend/src/lab/bots/gamedata/realms.json")).withPropertyName("realms")
        .withPathSensitivity(PathSensitivity.NONE)
}

// A realm's map bake for a deployment (web's mapBake, docs/deploy.md, Baking the map): rsc-map-renderer's map-bake,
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
    implementation(project(":map-bake")) {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
    implementation(platform(libs.spring.boot.bom))
    // The world's movement timer as its server reads its conf (RulerWorld's rules row).
    implementation(project(":server"))
    implementation(project(":world"))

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

// The walker's tools (:bot-lang-rs:walkerTools), which make the hosted planner's files of a walker file
// (PlannerFiles): an empty folder in a build without the walker.
val walkerToolsScope = configurations.dependencyScope("walkerTools")
val walkerToolsFiles = configurations.resolvable("walkerToolsFiles") { extendsFrom(walkerToolsScope.get()) }
dependencies {
    "walkerTools"(project(":bot-lang-rs", "walkerTools"))
}

// LabNav's classpath: this project's classes and the bake's (:map-bake's) runtime, which hold the game's data and the
// planner. Without the server and the world, which this project's other tools run with and LabNav never loads, a
// change to them bakes neither realm again (some 400 s each on a check's runner) for the same files.
val labNavRuntime = configurations.dependencyScope("labNavRuntime")
val labNavClasspath = configurations.resolvable("labNavClasspath") {
    extendsFrom(labNavRuntime.get())
    attributes {
        attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
        attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category.LIBRARY))
        attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling.EXTERNAL))
        attribute(LibraryElements.LIBRARY_ELEMENTS_ATTRIBUTE, objects.named(LibraryElements.JAR))
        attribute(TargetJvmEnvironment.TARGET_JVM_ENVIRONMENT_ATTRIBUTE, objects.named(TargetJvmEnvironment.STANDARD_JVM))
    }
}
dependencies {
    "labNavRuntime"(project(":map-bake")) {
        exclude(group = "org.springframework.boot", module = "spring-boot-dependencies")
    }
    "labNavRuntime"(platform(libs.spring.boot.bom))
}

// The bot lab's tests' routing files, a realm's walker file and the hosted planner's files of it (LabNav), over the
// test data root: what the lab's worlds on Node route with (web/frontend's lab/bots/game/nodeWorld.ts), as the page's
// do with its bake's.
fun labNav(realm: String, conf: String) = tasks.register<JavaExec>("labNav${realm.replaceFirstChar { it.uppercase() }}") {
    description = "Writes the bot lab's tests' $realm routing files: $conf on the test data root."
    classpath = sourceSets.main.get().output + labNavClasspath.get()
    mainClass = "fastrsc.tools.realmbake.LabNav"
    fastrsc.gradle.TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
    val root = fastrsc.gradle.TestInputs.path(project, "fastrsc.dataRoot")
    val out = layout.buildDirectory.dir("lab-nav/$realm")
    // A file collection of its own: the provider reads no script's value, which the configuration cache cannot keep.
    val toolsFiles: FileCollection = files(walkerToolsFiles)
    inputs.files(toolsFiles).withPropertyName("walkerTools").withPathSensitivity(PathSensitivity.RELATIVE)
    argumentProviders.add(CommandLineArgumentProvider {
        val tools = toolsFiles.singleFile
        listOf(root?.path ?: "", conf, out.get().asFile.path) +
            (if (tools.resolve("table").isFile) listOf(tools.path) else listOf())
    })
    inputs.property("conf", conf)
    outputs.dir(out).withPropertyName("nav")
    outputs.cacheIf { true }
    val publicMode = fastrsc.gradle.TestInputs.publicMode(project)
    inputs.property("public", publicMode)
    doFirst {
        out.get().asFile.deleteRecursively()
        // In the public mode, with no test data root, the lab's tests that boot a world skip (nodeWorld.ts).
        if (publicMode && root?.isDirectory != true) throw StopExecutionException("no test data root (-Pfastrsc.public)")
        check(root != null && root.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" }
    }
    maxHeapSize = "2g"
}
val labNavs = listOf(labNav("radium", "uranium.conf"), labNav("kimchi", "rsccoleslaw.conf"))

configurations.consumable("labNav")
artifacts {
    add("labNav", layout.buildDirectory.dir("lab-nav")) { builtBy(labNavs) }
}

// What bot-lang-rs's script ruler puts in its worlds (RulerWorld), a realm's on the test data root, beside its walker
// file: build/ruler-world/<realm>.tsv.
fun rulerWorld(realm: String, conf: String) =
    tasks.register<JavaExec>("rulerWorld${realm.replaceFirstChar { it.uppercase() }}") {
        description = "Writes the script ruler's $realm world: $conf on the test data root."
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass = "fastrsc.tools.realmbake.RulerWorld"
        fastrsc.gradle.TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
        val root = fastrsc.gradle.TestInputs.path(project, "fastrsc.dataRoot")
        val out = layout.buildDirectory.file("ruler-world/$realm.tsv")
        argumentProviders.add(CommandLineArgumentProvider { listOf(root?.path ?: "", conf, out.get().asFile.path) })
        inputs.property("conf", conf)
        outputs.file(out).withPropertyName("world")
        outputs.cacheIf { true }
        val publicMode = fastrsc.gradle.TestInputs.publicMode(project)
        inputs.property("public", publicMode)
        doFirst {
            // In the public mode, with no test data root, the tests that read a realm's placements skip, as labNav's do.
            if (publicMode && root?.isDirectory != true) throw StopExecutionException("no test data root (-Pfastrsc.public)")
            check(root != null && root.isDirectory) { "no test data root: -Pfastrsc.dataRoot=<dir>" }
        }
        maxHeapSize = "2g"
    }
val rulerWorlds = listOf(rulerWorld("radium", "uranium.conf"), rulerWorld("kimchi", "rsccoleslaw.conf"))

configurations.consumable("rulerWorld")
artifacts {
    add("rulerWorld", layout.buildDirectory.dir("ruler-world")) { builtBy(rulerWorlds) }
}

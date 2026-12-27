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
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testImplementation(project(":test-inputs"))
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

// CheckResultTest and ItemWritesTest read the compiled main classes of the connection layer, the engine, the world image,
// the content API, the plugins and the backbone: their class directories, not their jars or dependencies.
val scanned: Configuration by configurations.creating {
    isCanBeConsumed = false
    isCanBeResolved = true
    isTransitive = false
    attributes {
        attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
        attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category.LIBRARY))
        attribute(LibraryElements.LIBRARY_ELEMENTS_ATTRIBUTE, objects.named(LibraryElements.CLASSES))
        attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling.EXTERNAL))
    }
}

dependencies {
    for (module in listOf(":net", ":server", ":world", ":content-api", ":content", ":backbone")) {
        scanned(project(module))
    }
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

application {
    mainClass = "fastrsc.tools.deviations.Render"
}

val register = rootProject.file("docs/deviations.tsv")
val template = file("deviations.md.in")
val rendered = rootProject.file("docs/deviations.md")

tasks.register<JavaExec>("render") {
    description = "docs/deviations.md from docs/deviations.tsv and deviations.md.in."
    group = "documentation"
    mainClass = "fastrsc.tools.deviations.Render"
    classpath = sourceSets.main.get().runtimeClasspath
    maxHeapSize = "256m"
    args(register.path, template.path, rendered.path)
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
    // DeviationsTest reads the register, its rendering and the notes that cite it (the design notes, -Pfastrsc.docs), and
    // every module's sources for their markers; TrustedGrantTest the Java and Rust sources, the engine's among them, for
    // the hosted link's grant.
    systemProperty("repo.root", rootProject.projectDir.path)
    TestInputs.within(this, "fastrsc.docs", rootProject.file("docs"))
    inputs.file(template)
    inputs.files(rootProject.fileTree(rootProject.projectDir) {
        include("**/src/main/java/**/*.java", "**/src/test/java/**/*.java", "**/src/testFixtures/java/**/*.java", "rust/**/*.rs",
            "bot-lang-rs/**/*.rs")
        // Build outputs, the website's among them (web/frontend/target: Node.js and the renderer's copied sources), and
        // the Rust port's vendored crates.
        exclude("**/build/**", "**/target/**", "**/node_modules/**", ".worktrees/**", "tools/deviations/**", "rust/vendor/**",
            "bot-lang-rs/vendor/**")
    })
    val classes: FileCollection = scanned
    inputs.files(classes).withPropertyName("checkResultClasses")
    jvmArgumentProviders.add(CommandLineArgumentProvider { listOf("-Dcheckresult.classes=" + classes.asPath) })
}

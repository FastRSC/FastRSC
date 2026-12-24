import fastrsc.gradle.LabPaths

plugins {
    application
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("com.github.javaparser:javaparser-symbol-solver-core:3.27.1")
    // Slices reads recordings.
    implementation(project(":harness"))
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

application {
    mainClass = "fastrsc.tools.content.Inventory"
}

// The reference checkout whose plugins are the content to port (its main, upstream 273e630b6 plus
// determinism patches and the test commands): -Pcontent.reference, else FASTRSC_REFERENCE (buildSrc's LabPaths).
val reference = providers.gradleProperty("content.reference")
    .orElse(LabPaths.provider(project, "FASTRSC_REFERENCE", "content.reference"))

// The arguments, read when the task runs: an IDE sync configures every task, with no reference checkout.
fun JavaExec.argsAtRun(args: () -> List<String>) {
    argumentProviders.add(CommandLineArgumentProvider { args() })
}

// Symbol resolution over the whole server holds every parsed file: one heap, within the shared box's
// limit.
fun JavaExec.resolvesServer() {
    classpath = sourceSets.main.get().runtimeClasspath
    maxHeapSize = "1536m"
    outputs.upToDateWhen { false }
}

tasks.register<JavaExec>("inventory") {
    description = "The API the reference's plugin tree uses outside itself: docs/content-api-inventory.{md,csv}."
    group = "content port"
    mainClass = "fastrsc.tools.content.Inventory"
    resolvesServer()
    val md = rootProject.layout.projectDirectory.file("docs/content-api-inventory.md").asFile.absolutePath
    val csv = rootProject.layout.projectDirectory.file("docs/content-api-inventory.csv").asFile.absolutePath
    argsAtRun { listOf(reference.get() + "/server", md, csv) }
}

// -Pcodemod.files=<plugin source paths relative to the plugin root, comma separated>
// -Pcodemod.out=<source root the ported files are written under>
tasks.register<JavaExec>("codemod") {
    description = "Rewrites reference plugin sources onto fastrsc's content API."
    group = "content port"
    mainClass = "fastrsc.tools.content.Codemod"
    resolvesServer()
    val files = providers.gradleProperty("codemod.files").orElse("")
    val out = providers.gradleProperty("codemod.out")
        .orElse(rootProject.layout.projectDirectory.dir("content/src/main/java").asFile.absolutePath)
    argsAtRun { listOf(reference.get() + "/server", out.get(), files.get()) }
}

// -Pport.files=<plugin files relative to the plugin root, comma separated>: ported with every file
// already in content/ported.txt, and everything they reach.
tasks.register<JavaExec>("port") {
    description = "Ports plugin files: the codemod's output into :content, the core files taken whole and the API's stubs into :content-api."
    group = "content port"
    mainClass = "fastrsc.tools.content.Port"
    resolvesServer()
    val root = rootProject.layout.projectDirectory
    val dirs = listOf("content/src/main/java", "content-api/src/main/java", "content-api/src/generated/java")
        .map { root.dir(it).asFile.absolutePath }
    val portFiles = providers.gradleProperty("port.files").getOrElse("")
    argsAtRun { listOf(reference.get() + "/server") + dirs + portFiles }
    systemProperty("port.explain", providers.gradleProperty("port.explain").getOrElse(""))
}

// -Pslices.corpus=<corpus dir> -Pslices.logs=<log dir of `rrec verify --jobs 1 --target <its reference jar>
// --log-dir <dir> <corpus dir>`>
tasks.register<JavaExec>("slices") {
    description = "Which plugin handlers each corpus file runs, and an order of slices: docs/content-slices.md."
    group = "content port"
    mainClass = "fastrsc.tools.content.Slices"
    classpath = sourceSets.main.get().runtimeClasspath
    maxHeapSize = "512m"
    outputs.upToDateWhen { false }
    // Read when the task runs: an IDE sync configures every task, without the -P properties.
    argumentProviders.add(CommandLineArgumentProvider {
        listOf(
            providers.gradleProperty("slices.corpus").get(),
            providers.gradleProperty("slices.logs").get(),
            rootProject.layout.projectDirectory.file("docs/content-slices.md").asFile.absolutePath,
            rootProject.layout.projectDirectory.file("content-api/src/test/resources/command-order.tsv").asFile.absolutePath,
        )
    })
}

// The library jars the content sources compile against are content-api's compile classpath.
// The Rust it writes is formatted afterwards: :rust:cargoFmt (cargo fmt over rust/'s packages). rust/'s cargo tasks run
// after it, never while it writes.
evaluationDependsOn(":content-api")
evaluationDependsOn(":content")
tasks.register<JavaExec>("rustPort") {
    description = "Translates the content plugins to Rust: rust/content and its crates, and the facade's signatures in rust/content-api."
    group = "content port"
    mainClass = "fastrsc.tools.content.RustPort"
    classpath = sourceSets.main.get().runtimeClasspath
    maxHeapSize = "4g"
    jvmArgs("-Xss64m")
    outputs.upToDateWhen { false }
    val checkout = rootProject.layout.projectDirectory.asFile.absolutePath
    val report = layout.buildDirectory.file("rust-port-report.txt").get().asFile.absolutePath
    val libs = project(":content-api").configurations.named("compileClasspath")
    inputs.files(libs)
    // The compiled content, which the anonymous classes' binary names are held to.
    val compiled = files(
        project(":content").extensions.getByType<SourceSetContainer>()["main"].output.classesDirs,
        project(":content-api").extensions.getByType<SourceSetContainer>()["main"].output.classesDirs,
    )
    inputs.files(compiled)
    argsAtRun {
        listOf(
            checkout,
            libs.get().files.filter { it.name.endsWith(".jar") }.sorted().joinToString(","),
            report,
            compiled.files.filter { it.exists() }.sorted().joinToString(","),
        )
    }
}

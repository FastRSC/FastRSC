import fastrsc.gradle.LabPaths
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
    mainClass = "fastrsc.tools.authentic.Dump"
}

// The two archives, each cloned into its own directory under this root. Their contents are untrusted
// data: these tools only read them.
// -Preplays.root, else REPLAYS_ROOT (buildSrc's LabPaths).
val archives = providers.gradleProperty("replays.root")
    .orElse(LabPaths.provider(project, "REPLAYS_ROOT", "replays.root"))
// Upstream's checkout, read for its plugin strings and timings.
val upstream = providers.gradleProperty("upstream")
    .orElse(LabPaths.provider(project, "OPENRSC_UPSTREAM", "upstream"))
// The full listings' directory: -Plisting, else FASTRSC_DATA's authentic-report.
val listing = providers.gradleProperty("listing")
    .orElse(LabPaths.provider(project, "FASTRSC_DATA", "listing").map { "$it/authentic-report" })

fun JavaExec.reads(main: String, heap: String) {
    group = "authentic replays"
    mainClass = main
    classpath = sourceSets.main.get().runtimeClasspath
    maxHeapSize = heap
    outputs.upToDateWhen { false }
}

// The arguments, read when the task runs: an IDE sync configures every task, without the -P properties.
fun JavaExec.argsAtRun(args: () -> List<String>) {
    argumentProviders.add(CommandLineArgumentProvider { args() })
}

// -Preplay=<replay directory or recording ID> [-Pdump.out=<file>]
tasks.register<JavaExec>("dump") {
    description = "One replay as timestamped, opcode-named server and client packets."
    reads("fastrsc.tools.authentic.Dump", "512m")
    // The archives (-Preplays.root, buildSrc's TestInputs), all of them the input.
    TestInputs.declare(this, "replays.root") { withPathSensitivity(PathSensitivity.RELATIVE) }
    argsAtRun { listOf(providers.gradleProperty("replay").get(), providers.gradleProperty("dump.out").getOrElse("-"), upstream.get()) }
}

// -Pid=<ID>[,<ID>...]: local only, it prints archive paths to the terminal.
tasks.register<JavaExec>("recording") {
    description = "The archive directories holding each recording ID (local only: never cite the paths)."
    reads("fastrsc.tools.authentic.Recordings", "512m")
    argsAtRun { listOf(archives.get(), "find") + providers.gradleProperty("id").get().split(",") }
}

// -Pin=<file> -Pout=<file>
tasks.register<JavaExec>("cite-ids") {
    description = "A text's citations of recordings by path rewritten as recording IDs."
    reads("fastrsc.tools.authentic.Recordings", "512m")
    argsAtRun { listOf(archives.get(), "rewrite", providers.gradleProperty("in").get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for timeline-0.tsv to timeline-f.tsv> [-Ptimeline.npcs]
tasks.register<JavaExec>("timeline") {
    description = "Every recording as a searchable timeline of game text and actions, by recording ID; no chat or names."
    reads("fastrsc.tools.authentic.Timeline", "1536m")
    argsAtRun {
        listOf(archives.get(), upstream.get(), providers.gradleProperty("out").get()) +
            (if (providers.gradleProperty("timeline.npcs").isPresent) listOf("npcs") else listOf())
    }
}

// -Pout=<directory for the CSV and summary> [-Pinventory.names: folder names and paths, for local use only]
tasks.register<JavaExec>("inventory") {
    description = "Every replay in both archives: format, dates, lengths, decode health, activities."
    reads("fastrsc.tools.authentic.Inventory", "1536m")
    argsAtRun {
        listOf(archives.get(), providers.gradleProperty("out").get()) +
            (if (providers.gradleProperty("inventory.names").isPresent) listOf("--names") else listOf())
    }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("shapes") {
    description = "Every server and client packet checked against upstream's protocol-235 layouts."
    reads("fastrsc.tools.authentic.Shapes", "1536m")
    argsAtRun { listOf(archives.get(), providers.gradleProperty("out").get(), upstream.get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("dialogue") {
    description = "NPC dialogue, server messages and menus from the replays, matched against upstream's plugin strings and call sites."
    reads("fastrsc.tools.authentic.Dialogue", "3g")
    argsAtRun { listOf(archives.get(), upstream.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("cadence") {
    description = "Tick cadences of skilling successes and combat rounds in the replays."
    reads("fastrsc.tools.authentic.Cadence", "1536m")
    argsAtRun { listOf(archives.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("protocol") {
    description = "The protocol differences from upstream (authentic-replays.md §5.2), counted, with example packets."
    reads("fastrsc.tools.authentic.Protocol", "1536m")
    argsAtRun { listOf(archives.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("crowds") {
    description = "Jagex's player view: the most players in view, player-update sizes, second names, a new speaker's order."
    reads("fastrsc.tools.authentic.Crowds", "1536m")
    argsAtRun { listOf(archives.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("update-order") {
    description = "The order of the entries in Jagex's player updates, by type and by player, against upstream's."
    reads("fastrsc.tools.authentic.UpdateOrder", "1536m")
    argsAtRun { listOf(archives.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("shops") {
    description = "Shops and the coins each one-item trade cost, against upstream's shop definitions and prices."
    reads("fastrsc.tools.authentic.Shops", "1536m")
    argsAtRun { listOf(archives.get(), upstream.get(), providers.gradleProperty("out").get()) }
}

// -Pout=<directory for the report>
tasks.register<JavaExec>("experience") {
    description = "Experience per action and per kill, against upstream's definitions and kill formula."
    reads("fastrsc.tools.authentic.Experience", "3g")
    argsAtRun { listOf(archives.get(), upstream.get(), providers.gradleProperty("out").get()) }
}

// -Pevidence=<directory holding dialogue.tsv, dialogue-types.tsv, protocol.tsv, shops.tsv, experience.tsv>
// [-Plisting=<directory for the full message-type listing>]
tasks.register<JavaExec>("report") {
    description = "docs/upstream-inauthentic.md and .tsv, from the reviewed verdicts and the other tasks' evidence."
    reads("fastrsc.tools.authentic.Report", "1g")
    argsAtRun { listOf(layout.projectDirectory.dir("review").asFile.path, providers.gradleProperty("evidence").get(),
        layout.projectDirectory.file("review/upstream-inauthentic.md.in").asFile.path,
        rootProject.layout.projectDirectory.file("docs/upstream-inauthentic.md").asFile.path,
        rootProject.layout.projectDirectory.file("docs/upstream-inauthentic.tsv").asFile.path,
        listing.get()) }
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
    // The archives (-Preplays.root, buildSrc's TestInputs), all of them the input.
    TestInputs.declare(this, "replays.root") { withPathSensitivity(PathSensitivity.RELATIVE) }
}

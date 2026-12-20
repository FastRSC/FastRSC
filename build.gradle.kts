import fastrsc.gradle.PostgresLogs
import fastrsc.gradle.TestInputs
import fastrsc.gradle.TestInputsPlugin

// A missing test input fails the test that reads it, or skips it with -Pfastrsc.public (buildSrc's TestInputsPlugin).
apply<TestInputsPlugin>()

// fastrsc's own projects: not the map renderer's and the bot's, which their own build logic configures.
val fastrscProjects = subprojects.filterNot { p ->
    listOf("hbj", "rsc-map-renderer").any { p.projectDir.startsWith(rootDir.resolve(it)) }
}

// Test JVMs per test task, side by side: -Pfastrsc.testForks, -Pfastrsc.testForks.<project> for one project, or
// -Pfastrsc.testForks.<project>.<task> for one task (1 by default, since the box's memory is shared; a check's runner
// sets 4, .github/workflows/checks.yml). Each JVM starts its own embedded Postgres, on a port no other JVM here is given
// (tools/embedded-postgres), logging into build/reports/postgres, and its worlds on such ports too, so the classes split
// freely. Gradle deals a task's classes to its JVMs in turn, up front, so a project of a few long classes
// among many short ones needs more JVMs than its share (and gradle/long-test-classes.txt, below).
// -Pfastrsc.testJvmArgs=<options>: more options for the test JVMs and the world JVMs their tests start
// (fastrsc.childJvmArgs).
configure(fastrscProjects) {
    fun prop(key: String) = providers.gradleProperty(key)
    val module = name
    val forks = prop("fastrsc.testForks.$module").orElse(prop("fastrsc.testForks")).map(String::toInt).getOrElse(1)
    val extra = prop("fastrsc.testJvmArgs").map { it.split(' ').filter(String::isNotBlank) }.getOrElse(emptyList())
    tasks.withType<Test>().configureEach {
        PostgresLogs.declare(this)
        val own = prop("fastrsc.testForks.$module.$name").map(String::toInt).orNull
        if (this.name == "test" || this.name == "cabbageTest") {
            maxParallelForks = own ?: forks
            jvmArgs(extra)
            systemProperty("fastrsc.childJvmArgs", extra.joinToString(" "))
        } else if (own != null) {
            maxParallelForks = own
        }
    }
}

// What a project's tests read in the tree outside the project (gradle/test-reads.tsv): each test task's input, so that a
// result the build cache holds never outlives a change to it.
val testReads = providers.fileContents(layout.projectDirectory.file("gradle/test-reads.tsv")).asText.get().lines()
    .map { it.substringBefore('#').trim() }.filter(String::isNotEmpty)
    .map { it.split('\t') }.groupBy({ it[0] }, { it[1] })
for ((path, reads) in testReads) {
    project(path) {
        tasks.withType<Test>().configureEach {
            reads.forEachIndexed { i, read ->
                val f = rootDir.resolve(read)
                // A file a published snapshot leaves out (the design notes) is no input there, nor a missing one.
                (if (f.isDirectory) inputs.dir(f) else inputs.files(f)).withPropertyName("testReads.$i")
                    .withPathSensitivity(PathSensitivity.RELATIVE)
            }
        }
    }
}

// Results the build cache never serves: the soaks and benchmarks measure the machine they ran on, and the browser tests
// depend on the browser installed, which no input names.
configure(fastrscProjects) {
    tasks.withType<Test>().matching { it.name == "soakTest" || it.name == "browserTest" }.configureEach {
        outputs.doNotCacheIf("a measurement, or a test of what the machine has installed") { true }
    }
}

// The long classes gradle/long-test-classes.txt names for a test task come first in its testClassesDirs, which Gradle
// reads in order: a copy of the test classes split into those (first/) and the rest (rest/). The JVMs load the classes
// from the classpath as before.
val longClasses = providers.fileContents(layout.projectDirectory.file("gradle/long-test-classes.txt")).asText.get().lines()
    .map { it.substringBefore('#').trim() }.filter(String::isNotEmpty)
    .map { it.split(Regex("\\s+")) }.groupBy({ it[0] }, { it[1].replace('.', '/') + ".class" })
for ((path, first) in longClasses) {
    val taskName = path.substringAfterLast(':')
    project(path.substringBeforeLast(':')) {
        val dir = layout.buildDirectory.dir("test-order/$taskName")
        val order = tasks.register<Sync>("${taskName}Order") {
            val classes = project.the<SourceSetContainer>()["test"].output.classesDirs
            into(dir)
            into("first") { from(classes) { include(first) } }
            into("rest") { from(classes) { exclude(first) } }
            doLast {
                val missing = first.filterNot { dir.get().file("first/$it").asFile.isFile }
                check(missing.isEmpty()) { "gradle/long-test-classes.txt names $path classes that are gone: $missing" }
            }
        }
        // After the project's own script, whose registration of a task may set its testClassesDirs.
        afterEvaluate {
            tasks.named<Test>(taskName) {
                testClassesDirs = files(dir.map { it.dir("first") }, dir.map { it.dir("rest") }).builtBy(order)
            }
        }
    }
}

// The data root these projects' tests read (-Pfastrsc.dataRoot=<dir>, buildSrc's TestInputs), the web's for its cards:
// its files by their paths inside it are the tests' input, so a copy of it elsewhere hits the same cached results.
for (p in listOf(":server", ":content-api", ":harness", ":backbone", ":web")) {
    project(p) {
        tasks.withType<Test>().matching { it.name != "differentialTest" }.configureEach {
            TestInputs.declare(this, "fastrsc.dataRoot") { withPathSensitivity(PathSensitivity.RELATIVE) }
        }
    }
}

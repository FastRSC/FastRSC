import com.github.gradle.node.NodeExtension
import com.github.gradle.node.pnpm.task.PnpmTask
import java.io.File
import org.gradle.api.GradleException
import org.gradle.api.Project
import org.gradle.api.file.FileCollection
import org.gradle.api.file.FileTree
import org.gradle.api.services.BuildService
import org.gradle.api.services.BuildServiceParameters
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskProvider
import org.gradle.kotlin.dsl.register

/** Two Node.js processes at once, build-wide. */
abstract class NodeSlots : BuildService<BuildServiceParameters.None>

fun Project.nodeSlots() = gradle.sharedServices.registerIfAbsent("nodeSlots", NodeSlots::class.java) {
    maxParallelUsages.set(2)
}

val npmQuiet = mapOf(
    "npm_config_progress" to "false",
    "npm_config_update_notifier" to "false",
    "npm_config_fund" to "false",
    "npm_config_audit" to "false",
    "NODE_OPTIONS" to "--max-old-space-size=1024",
)

/** A package's sources, without what pnpm, Node.js, Vite or Gradle write into it. */
fun Project.npmSources(dir: File): FileTree = fileTree(dir) {
    exclude("node_modules/**", "node/**", "dist/**", ".vite/**", "target/**")
}

/** The pnpm workspace this project's packages are in: the nearest directory above with a pnpm-workspace.yaml. */
fun Project.pnpmWorkspace(): File =
    generateSequence(projectDir) { it.parentFile }.firstOrNull { File(it, "pnpm-workspace.yaml").isFile }
        ?: throw GradleException("$projectDir is in no pnpm workspace (pnpm-workspace.yaml)")

/** The workspace's packages, as its pnpm-workspace.yaml lists them (one directory a line, no globs). */
fun Project.pnpmPackages(): List<File> {
    val root = pnpmWorkspace()
    val list = providers.fileContents(layout.projectDirectory.file(File(root, "pnpm-workspace.yaml").path)).asText.get()
    return list.lines()
        .map { it.trim() }
        .filter { it.startsWith("- ") }
        .map { File(root, it.removePrefix("- ").trim().trim('"', '\'')) }
}

/** The workspace's files that decide what is installed: its lock, its package list and every manifest. */
fun Project.pnpmManifests(): FileCollection {
    val root = pnpmWorkspace()
    return files(
        File(root, "pnpm-workspace.yaml"),
        File(root, "pnpm-lock.yaml"),
        File(root, "package.json"),
        pnpmPackages().map { File(it, "package.json") },
    )
}

/** The path of the one task that installs the workspace: in the live map's project, which every layout has. */
const val PNPM_INSTALL = ":live-map-web:workspaceInstall"

/** `pnpm install --frozen-lockfile` at the workspace's root: every package's node_modules, from the one lock. */
fun Project.workspaceInstall(): TaskProvider<PnpmTask> {
    val nodeVersion = extensions.getByType(NodeExtension::class.java).version
    val root = pnpmWorkspace()
    return tasks.register<PnpmTask>("workspaceInstall") {
        description = "pnpm install in the workspace at ${root.relativeTo(rootDir)}."
        usesService(nodeSlots())
        workingDir.set(root)
        args.set(listOf("install", "--frozen-lockfile", "--config.confirmModulesPurge=false"))
        environment.putAll(npmQuiet)
        inputs.property("node", nodeVersion)
        inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.dir(File(root, "node_modules")).withPropertyName("rootModules")
        pnpmPackages().forEachIndexed { i, dir ->
            outputs.dir(File(dir, "node_modules")).withPropertyName("nodeModules$i")
        }
        outputs.cacheIf { false }
    }
}

/** The package's `pnpm run check` (prettier, eslint and tsc), over its sources and the other packages it compiles. */
fun Project.npmCheck(name: String, dir: File, vararg alsoReads: File): TaskProvider<PnpmTask> {
    val nodeVersion = extensions.getByType(NodeExtension::class.java).version
    val slots = nodeSlots()
    val marker = layout.buildDirectory.file("checks/$name")
    val lintRules = pnpmPackages().first { it.name == "eslint-config" }
    return tasks.register<PnpmTask>(name) {
        description = "prettier, eslint and tsc over ${dir.relativeTo(rootDir)}."
        usesService(slots)
        group = "verification"
        dependsOn(PNPM_INSTALL)
        workingDir.set(dir)
        args.set(listOf("run", "--silent", "check"))
        environment.putAll(npmQuiet)
        inputs.property("node", nodeVersion)
        inputs.files(npmSources(dir), *alsoReads.map { npmSources(it) }.toTypedArray(), npmSources(lintRules))
            .withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
        inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
        outputs.file(marker).withPropertyName("marker")
        outputs.cacheIf { true }
        doLast { marker.get().asFile.writeText("passed\n") }
    }
}

import com.github.gradle.node.pnpm.task.PnpmTask

plugins {
    id("npm-packages")
}

// The 3D viewer is compiled from source into this package's page, so it is checked here too. The workspace's one install
// is this project's (PNPM_INSTALL), as every layout of the map renderer has it.
val viewer = file("../viewer")

workspaceInstall()

val checkViewer = npmCheck("checkViewer", viewer)
// Its tests read the 2D map's static page too.
val checkPage = npmCheck("checkPage", projectDir, viewer, file("../map2d/web"))

val nodeVersion = node.version
val bundleDir = layout.buildDirectory.dir("static")

val bundle = tasks.register<PnpmTask>("bundle") {
    description = "The live map page's production bundle, which session-proxy-core serves as its static/ resources."
    usesService(nodeSlots())
    group = "build"
    dependsOn(PNPM_INSTALL, checkViewer, checkPage)
    workingDir = projectDir
    args = listOf("exec", "vite", "build")
    environment.putAll(npmQuiet)
    environment.put("STATIC_OUT", bundleDir.map { it.asFile.relativeTo(projectDir).path })
    inputs.property("node", nodeVersion)
    inputs.files(npmSources(projectDir), npmSources(viewer))
        .withPropertyName("sources").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(pnpmManifests()).withPropertyName("manifests").withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.dir(bundleDir).withPropertyName("bundle")
    outputs.cacheIf { true }
}

tasks.check { dependsOn(checkViewer, checkPage) }

tasks.assemble { dependsOn(bundle) }

// The bundle by name within this build, and by its openrsc.page attribute to a build that includes this one, whose
// dependency on openrsc.bot:live-map-web asks for that attribute.
group = "openrsc.bot"
val page = Attribute.of("openrsc.page", String::class.java)
configurations.consumable("staticBundle") { attributes { attribute(page, "static") } }
artifacts {
    add("staticBundle", bundleDir) { builtBy(bundle) }
}

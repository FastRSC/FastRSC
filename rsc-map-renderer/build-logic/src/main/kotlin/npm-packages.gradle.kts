// A project that builds packages of the pnpm workspace: Node.js, downloaded from the settings' Node.js repository, pnpm,
// and the tasks of Npm.kt to run pnpm in each package.
plugins {
    base
    id("com.github.node-gradle.node")
}

layout.buildDirectory = layout.projectDirectory.dir("target")

node {
    version = "26.2.0"
    download = true
    distBaseUrl = null
    workDir = layout.buildDirectory.dir("nodejs")
    pnpmVersion = "10.30.3"
    pnpmWorkDir = layout.buildDirectory.dir("pnpm")
}

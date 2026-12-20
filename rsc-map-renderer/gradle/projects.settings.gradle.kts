// The map renderer's projects, for every build that holds them: this repo's own (settings.gradle.kts), the bot's
// (../hbj) and the monorepo's root. Each is a project at the build's root, named by its folder.
val renderer: File = buildscript.sourceFile!!.parentFile.parentFile

for (name in listOf(
    "game-data",
    "account-data",
    "bot-api",
    "nav",
    "bot-link",
    "game-client",
    "session-proxy-core",
    "teavm-classlib-patch",
    "nav-web",
    "client-render",
    "world3d-bake",
    "map2d",
    "map-bake",
    "live-map",
    "live-map-web",
)) {
    include(":$name")
    project(":$name").projectDir = renderer.resolve(name)
}

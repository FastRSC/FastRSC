// The stock game GUI's assets for the world map's pages (docs/2026-12-09-map-client.md §13.3), from the client's own
// cache in the checkout: its item definitions and fonts through rsc-map-renderer's client reader (client-render), and its
// sprites (with the sprite packs its config.txt turns on), spells, prayers and minimap from the OpenRSC client itself
// (:clients:desktop), loaded apart from client-render's classes of the same names. web/frontend bundles what `stockUi`
// writes.
plugins {
    java
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

dependencies {
    implementation("openrsc.bot:client-render")
}

// The OpenRSC client's classes, which the bake loads in a class loader of their own.
val client = configurations.dependencyScope("client")
val clientClasspath = configurations.resolvable("clientClasspath") { extendsFrom(client.get()) }
dependencies {
    "client"(project(":clients:desktop"))
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Werror", "-Xlint:all,-serial,-processing"))
}

/** The bake's arguments: the cache, the client's classes and where it writes. */
abstract class BakeArgs : CommandLineArgumentProvider {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val cache: DirectoryProperty

    @get:Classpath
    abstract val client: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val out: DirectoryProperty

    override fun asArguments() = listOf(
        "--cache", cache.get().asFile.absolutePath,
        "--client", client.files.joinToString(File.pathSeparator) { it.absolutePath },
        "--out", out.get().asFile.absolutePath,
    )
}

val stockUiDir = layout.buildDirectory.dir("stock-ui")
val stockUi = tasks.register<JavaExec>("stockUi") {
    description = "The stock game GUI's assets for the map's pages, in build/stock-ui."
    group = "build"
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "fastrsc.tools.stockui.StockUiBake"
    jvmArgs("-Djava.awt.headless=true")
    argumentProviders.add(objects.newInstance<BakeArgs>().apply {
        cache = rootDir.resolve("clients/openrsc/Client_Base/Cache")
        client.from(clientClasspath)
        out = stockUiDir
    })
    outputs.cacheIf { true }
}

configurations.consumable("stockUi")
artifacts {
    add("stockUi", stockUiDir) { builtBy(stockUi) }
}

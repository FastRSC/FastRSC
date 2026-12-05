import java.lang.reflect.Modifier
import org.teavm.gradle.tasks.GenerateJavaScriptTask

// The OpenRSC client in a browser: Client_Base (clients/openrsc, read in place) and this module's platform code,
// compiled to JavaScript by TeaVM, beside the client cache baked into static assets. `assemble` writes build/site/, a
// directory any static host serves: teavm/classes.js and its source map, cache/ and pack/ (the baked cache), and
// index.html, a page that runs it on its own. deploy/build-web-client.sh copies the first three for the website.
plugins {
    java
    id("org.teavm") version "0.16.0"
}

val clientBase = layout.projectDirectory.dir("../../openrsc/Client_Base")

// The bot transport's wire (bot-link's Wire, rsc-map-renderer/bot-link), compiled here from its source: bot-link's own
// classes are of a release TeaVM does not read, and the rest of bot-link (sockets, zstd, threads) has no place in a page.
val botLinkWire = rootProject.layout.projectDirectory.dir(providers.gradleProperty("fastrsc.mapRenderer").get())
    .file("bot-link/src/main/java/openrsc/botlink/Wire.java")
val botLinkSources = tasks.register<Sync>("botLinkSources") {
    description = "Copies bot-link's Wire, the bot transport's wire, into this client's sources."
    from(botLinkWire) { into("openrsc/botlink") }
    into(layout.buildDirectory.dir("generated/sources/botlink"))
}

sourceSets.main {
    java.setSrcDirs(listOf(clientBase.dir("src"), "src/main/java"))
    java.srcDir(botLinkSources)
}

java {
    // TeaVM needs a Java 17 runtime; the classes it compiles are Java 17: the desktop client's, :prelogin's and Wire.
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
    // ...which is also why dependency resolution must not match libraries against it: teavm-classlib declares it
    // needs a Java 17 runtime, true of TeaVM's own compiler, not of the classes compiled against it here.
    disableAutoTargetJvm()
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 17
}

dependencies {
    // The game's protocol before a login, which the link answers in the world's place (orsc.net.PageLink).
    implementation(project(":prelogin"))
    compileOnly("org.teavm:teavm-classlib:0.16.0")
    compileOnly("org.teavm:teavm-jso-apis:0.16.0")
    // The class library substitution and Config's reflection (orsc.teavm), which run inside the TeaVM compiler.
    compileOnly("org.teavm:teavm-extension-spi:0.16.0")
    compileOnly("org.teavm:teavm-extension-apis:0.16.0")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
    useJUnitPlatform()
}

val generated = layout.buildDirectory.dir("generated/js")

// Minified, full optimisation, source maps with the sources copied beside them: they cost nothing at runtime (the .map
// is fetched only with devtools open). For an unminified build: -Dteavm.minify=false -Dteavm.opt=SIMPLE
val minify = providers.systemProperty("teavm.minify").orElse("true").get().toBoolean()
val teavmOptimization = when (providers.systemProperty("teavm.opt").orElse("FULL").get()) {
    "SIMPLE" -> org.teavm.gradle.api.OptimizationLevel.NONE
    "ADVANCED" -> org.teavm.gradle.api.OptimizationLevel.BALANCED
    else -> org.teavm.gradle.api.OptimizationLevel.AGGRESSIVE
}

// The TeaVM compile, restored from the build cache when nothing it reads has changed. The plugin's own task,
// generateJavaScript, cannot be: it declares its sourceFiles (the source map's sources) by absolute path, so every
// checkout had a cache key of its own. compileJavaScript is that task with the sources keyed on their relative paths and
// nothing else changed: it takes every value the plugin configured on generateJavaScript, which is switched off.
// Cacheable by hand, as the plugin does not mark its task cacheable either.
abstract class RelocatableGenerateJavaScript : GenerateJavaScriptTask() {
    @InputFiles
    @PathSensitive(PathSensitivity.RELATIVE)
    abstract override fun getSourceFiles(): ConfigurableFileCollection
}

val pluginJs = tasks.named<GenerateJavaScriptTask>("generateJavaScript") { enabled = false }
val compileJavaScript = tasks.register<RelocatableGenerateJavaScript>("compileJavaScript") {
    description = "TeaVM: the client to JavaScript (generateJavaScript, keyed on relative paths)."
    group = pluginJs.get().group
    val configured = pluginJs.get()
    // Every option, classpath and source the task type declares, as the plugin set it.
    GenerateJavaScriptTask::class.java.methods
        .filter { it.parameterCount == 0 && it.name.startsWith("get") && Modifier.isAbstract(it.modifiers) }
        .forEach { getter ->
            val value = getter.invoke(configured)
            @Suppress("UNCHECKED_CAST")
            when (val own = getter.invoke(this)) {
                is ConfigurableFileCollection -> own.from(value)
                is Property<*> -> (own as Property<Any>).set(value as Property<Any>)
                is ListProperty<*> -> (own as ListProperty<Any>).set(value as ListProperty<Any>)
                is MapProperty<*, *> -> (own as MapProperty<Any, Any>).set(value as MapProperty<Any, Any>)
                is SetProperty<*> -> (own as SetProperty<Any>).set(value as SetProperty<Any>)
                else -> error("${getter.name}: ${own?.javaClass} is not copied; say how")
            }
        }
    outputs.cacheIf { true }
}

teavm {
    js {
        mainClass = "orsc.BrowserMain"
        // build/generated/js/teavm/classes.js: the pages load teavm/classes.js.
        outputDir = generated
        relativePathInOutputDir = "teavm"
        targetFileName = "classes.js"
        addedToWebApp = false
        obfuscated = minify
        optimization = teavmOptimization
        debugInformation = false
        sourceMap = true
        sourceFilePolicy = org.teavm.gradle.api.SourceFilePolicy.COPY
    }
}

// The OpenRSC client cache, baked into static assets (pack/ and cache/) for the site's root, so the client is
// self-contained: by default Client_Base's own, -Pfastrsc.clientCache=<dir> for another.
val cacheDir = providers.gradleProperty("fastrsc.clientCache").map { file(it) }.orElse(clientBase.dir("Cache").asFile).get()
val baked = layout.buildDirectory.dir("generated/baked")
// Handed to the baker relative to this project (its working directory), because a task's arguments are part of its
// cache key: absolute ones would give every checkout a key of its own.
fun relative(f: File) = f.relativeTo(projectDir).path

val bakeCache = tasks.register<JavaExec>("bakeCache") {
    description = "Bakes the OpenRSC client cache into the client's static assets."
    classpath = sourceSets.main.get().runtimeClasspath
    mainClass = "orsc.tools.CacheBaker"
    args(relative(cacheDir), relative(baked.get().asFile))
    inputs.dir(cacheDir).withPropertyName("cache").withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.dir(baked).withPropertyName("baked")
    maxHeapSize = "1g"
    // Every input is declared (the cache tree, the baker's classpath, its arguments), so a baked cache is restored
    // rather than baked again when none has changed.
    outputs.cacheIf { true }
}

val site = tasks.register<Sync>("site") {
    description = "The client as a static site: build/site."
    group = "build"
    into(layout.buildDirectory.dir("site"))
    from("src/main/webapp")
    from(compileJavaScript) { into("teavm") }
    from(bakeCache)
}

tasks.assemble { dependsOn(site) }

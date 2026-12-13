import fastrsc.gradle.TestInputs

plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

// The codemod's output (tools/content-tools, `port`; ported.txt lists the files), edited since: each behaviour change is a
// design §2 deviation, marked and listed in docs/content-port.md §5.6, which HandEditsTest checks.
dependencies {
    api(project(":content-api"))
    // Dummy.java imports com.google.inject.spi.Message and never uses it. server/lib holds a 5.0.2
    // build that Maven Central lacks; the import resolves the same in 5.0.1.
    compileOnly("com.google.inject:guice:5.0.1")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testImplementation(project(":test-inputs"))
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

val continuations = listOf("--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED")

// Upstream's code as it is: its warnings are upstream's.
tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-nowarn", "-Xlint:none", "-Xmaxerrs", "2000") + continuations)
}

tasks.test {
    useJUnitPlatform()
    // HandEditsTest reads the plugin sources and the table of their hand edits.
    systemProperty("content.plugins", file("src/main/java/fastrsc/content/plugins").path)
    inputs.dir("src/main/java/fastrsc/content/plugins")
    TestInputs.declare(this, "fastrsc.docs", rootProject.file("docs")) { withPathSensitivity(PathSensitivity.RELATIVE) }
}

// The plugin maker (content-api's PluginMaker): each plugin class the registry may make, made with `new`, so a world makes
// its plugins with no reflection. A class is one when it is top-level, public and concrete, with no constructor or a
// public one without parameters, as reflection's getDeclaredConstructor().newInstance() makes one; PortedPluginsTest
// checks the list against the compiled classes.
val pluginMaker = tasks.register("pluginMaker") {
    description = "Writes fastrsc.content.PortedPlugins, which makes the plugin classes by name."
    val plugins = file("src/main/java/fastrsc/content/plugins")
    val root = file("src/main/java")
    val out = layout.buildDirectory.dir("generated/plugin-maker")
    inputs.dir(plugins).withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.dir(out)
    doLast {
        val names = plugins.walkTopDown().filter { it.isFile && it.name.endsWith(".java") && it.name != "package-info.java" }
            .filter { f ->
                val simple = f.name.removeSuffix(".java")
                val text = f.readText()
                val concrete = Regex("(?m)^public\\s+(?:final\\s+)?class\\s+${Regex.escape(simple)}\\b").containsMatchIn(text)
                val constructors = Regex("(?m)^\\s*(public|protected|private)?\\s*${Regex.escape(simple)}\\s*\\(([^)]*)\\)")
                    .findAll(text).toList()
                concrete && (constructors.isEmpty() || constructors.any { it.groupValues[1] == "public" && it.groupValues[2].isBlank() })
            }
            .map { it.relativeTo(root).invariantSeparatorsPath.removeSuffix(".java").replace('/', '.') }.sorted().toList()
        val java = StringBuilder()
        java.append("package fastrsc.content;\n\n")
        java.append("/** Written by the build (content's pluginMaker): each plugin class the registry may make, by name. */\n")
        java.append("public final class PortedPlugins implements fastrsc.content.runtime.PluginMaker {\n\n")
        java.append("    @Override\n    public Object make(String name) {\n        return switch (name) {\n")
        for (n in names) {
            java.append("            case \"").append(n).append("\" -> new ").append(n).append("();\n")
        }
        java.append("            default -> null;\n        };\n    }\n}\n")
        val dir = out.get().asFile.resolve("fastrsc/content")
        dir.mkdirs()
        dir.resolve("PortedPlugins.java").writeText(java.toString())
    }
}
sourceSets.main {
    java.srcDir(pluginMaker)
}

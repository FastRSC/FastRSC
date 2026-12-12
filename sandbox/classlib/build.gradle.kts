// The class library a world compiled to WebAssembly runs on (docs/wasm-sandbox.md), over TeaVM's: the JDK API the world
// calls that TeaVM's lacks, TeaVM's classes it calls changed where they fail it, and java.util's hash maps and sets in the
// JVM's iteration order. Each file copied from TeaVM keeps its header (Apache-2.0, LICENSE-teavm beside this file). Its
// classes stand in TeaVM's class path before teavm-classlib, which they replace by name.
plugins {
    `java-library`
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

val teavmVersion = "0.17.1"

dependencies {
    for (module in listOf("teavm-classlib", "teavm-core", "teavm-interop", "teavm-platform", "teavm-jso", "teavm-jso-apis",
            "teavm-extension-spi")) {
        compileOnly("org.teavm:$module:$teavmVersion")
    }
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all,-serial,-processing,-options,-rawtypes,-unchecked,-cast,-static,-this-escape,-varargs,-deprecation,-lossy-conversions", "-Werror"))
}

tasks.jar {
    into("META-INF") { from("LICENSE-teavm", "LICENSE-jzlib", "LICENSE-threetenbp") }
}

tasks.test {
    useJUnitPlatform()
    maxHeapSize = "512m"
}

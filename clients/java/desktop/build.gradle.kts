// The OpenRSC desktop client: Client_Base and PC_Client (clients/openrsc, read in place) as one runnable jar, what
// upstream's ant build (Client_Base/build.xml) makes as Open_RSC_Client.jar. Java 8, as upstream's, so it runs on any Java from 8:
// `java -jar build/libs/Open_RSC_Client.jar`, beside a Cache directory as upstream's is.
plugins {
    java
}

val openrsc = layout.projectDirectory.dir("../../openrsc")
val discordRpc = files(openrsc.file("PC_Client/lib/discord-rpc.jar"))

sourceSets.main {
    java.setSrcDirs(listOf(openrsc.dir("Client_Base/src"), openrsc.dir("PC_Client/src")))
    // The icons and fonts the desktop launcher loads from /res.
    resources.setSrcDirs(listOf(openrsc.dir("Client_Base/src")))
    resources.include("res/**")
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(27)
    }
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 8
}

dependencies {
    implementation(discordRpc)
}

// zipTree through an injected ArchiveOperations: the build script's own zipTree would capture the script, which the
// configuration cache cannot store.
interface Injected {
    @get:Inject val archives: ArchiveOperations
}
val archives = objects.newInstance<Injected>().archives

tasks.jar {
    archiveFileName = "Open_RSC_Client.jar"
    manifest {
        attributes("Main-Class" to "orsc.OpenRSC")
    }
    // The libraries inside, as the ant build's zipgroupfileset puts them.
    val ops = archives
    from(discordRpc.elements.map { jars -> jars.map { ops.zipTree(it) } }) {
        exclude("META-INF/MANIFEST.MF")
    }
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}

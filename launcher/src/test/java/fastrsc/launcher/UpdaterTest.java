package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The launcher updating itself (docs/launcher.md §6.5): the bootstrap hands over only to a newer launcher installed from a
 * release its own keys trust, whose jar is still the one that release signed.
 */
class UpdaterTest {

    @TempDir
    Path dir;

    @Test
    void versions_compare_by_their_numbers() {
        assertTrue(Updater.newer("1.0.1", "1.0.0"));
        assertTrue(Updater.newer("1.10", "1.9.9"));
        assertTrue(Updater.newer("1.0.0", "0"), "a launcher run from its classes is older than any release");
        assertFalse(Updater.newer("1.0", "1.0.0"));
        assertFalse(Updater.newer("1.0.0", "1.0.1"));
        assertFalse(Updater.newer("1.0.0-beta", "0"), "not a version");
    }

    @Test
    void the_bootstrap_hands_over_to_a_newer_launcher_the_release_signed() throws Exception {
        Path key = dir.resolve("release.ed25519");
        byte[] pub = ReleaseTool.keygen(key);
        Path jarSource = dir.resolve("fastrsc-launcher.jar");
        Files.writeString(jarSource, "a newer launcher");
        Path spec = dir.resolve("spec.json");
        Files.writeString(spec, "{\"tag\": \"v2\", \"launcher\": {\"version\": \"2.0.0\", \"file\": \"fastrsc-launcher.jar\"}, \"clients\": []}");
        Path downloads = dir.resolve("downloads");
        ReleaseTool.publish(key, spec, downloads, 1);

        Places places = Places.of(java.util.Map.of(), "Linux", "amd64", "/h/u", dir.resolve("home"));
        Files.createDirectories(places.data().resolve("launcher/2.0.0"));
        Files.copy(downloads.resolve(Release.FILE), places.releaseFile());
        Files.copy(downloads.resolve(Release.SIGNATURE), places.data().resolve(Release.SIGNATURE));
        Path jar = places.data().resolve("launcher/2.0.0/fastrsc-launcher.jar");
        Files.copy(jarSource, jar);
        Release r = Release.verify(Files.readAllBytes(places.releaseFile()), Files.readString(places.data().resolve(Release.SIGNATURE)),
                List.of(pub), Release.Seen.NONE);
        assertEquals("2.0.0", r.launcher().version());
        Files.writeString(places.data().resolve("launcher/next.properties"), "version=2.0.0\njar=" + jar + "\nsha256="
                + r.launcher().artifact().sha256() + "\n");

        Path java = Path.of("/j/bin/java");
        List<String> cmd = Updater.handOver(places, "1.0.0", List.of(pub), java, new String[] {"--site", "x"});
        assertEquals(List.of("/j/bin/java", "-cp", jar.toString(), Main.class.getName(), "--site", "x"), cmd);
        assertNull(Updater.handOver(places, "2.0.0", List.of(pub), java, new String[0]), "not newer");
        assertFalse(Updater.restart(places, "2.0.0", List.of(pub), java, new String[0]), "nothing newer: no restart");
        assertNull(Updater.handOver(places, "1.0.0", List.of(ReleaseTool.keygen(dir.resolve("other.ed25519"))), java, new String[0]),
                "a release its keys do not trust");
        Files.writeString(jar, "a changed launcher");
        assertNull(Updater.handOver(places, "1.0.0", List.of(pub), java, new String[0]), "a jar not the one signed");
    }
}

package fastrsc.tools.rerecord;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class DataRootTest {

    /** A data root as the ITs extract one: its plugins and the RSA pair. */
    private static Path root(Path dir, String name, String serverPem, String clientPem) throws IOException {
        Path r = Files.createDirectories(dir.resolve(name));
        Files.writeString(r.resolve("plugins.jar"), name);
        Files.writeString(r.resolve("server.pem"), serverPem);
        Files.writeString(r.resolve("client.pem"), clientPem);
        return r;
    }

    @Test
    void withNoRootGivenTheSourcesBoots(@TempDir Path dir) throws IOException {
        Path source = root(dir, "source", "private", "public");
        assertEquals(source, Rerecord.dataRoot(source, null));
    }

    @Test
    void aGivenRootWithTheSourcesPairBoots(@TempDir Path dir) throws IOException {
        Path source = root(dir, "source", "private", "public");
        Path jars = root(dir, "jars", "private", "public");
        assertEquals(jars, Rerecord.dataRoot(source, jars), "its own plugins.jar, the source's keys");
    }

    @Test
    void aGivenRootWithAnotherServerKeyIsRefused(@TempDir Path dir) throws IOException {
        Path source = root(dir, "source", "private", "public");
        Path jars = root(dir, "jars", "other private", "public");
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> Rerecord.dataRoot(source, jars));
        assertTrue(e.getMessage().contains("server.pem"), e.getMessage());
    }

    @Test
    void aGivenRootWithoutTheClientKeyIsRefused(@TempDir Path dir) throws IOException {
        Path source = root(dir, "source", "private", "public");
        Path jars = root(dir, "jars", "private", "public");
        Files.delete(jars.resolve("client.pem"));
        assertThrows(IllegalArgumentException.class, () -> Rerecord.dataRoot(source, jars));
    }

    @Test
    void aDirectoryWithoutPluginsIsNoDataRoot(@TempDir Path dir) throws IOException {
        Path source = root(dir, "source", "private", "public");
        Path empty = Files.createDirectories(dir.resolve("empty"));
        assertThrows(IllegalArgumentException.class, () -> Rerecord.dataRoot(source, empty));
    }

    @Test
    void aLeadingDataRootIsTakenOffTheArgumentsOfRerecordHostileAndMembers() {
        Rerecord.Args given = Rerecord.Args.of(new String[] {"--data-root", "/r", "base.rrec", "ref.jar", "out", "logs", "items"});
        assertEquals(Path.of("/r"), given.dataRoot());
        assertArrayEquals(new String[] {"base.rrec", "ref.jar", "out", "logs", "items"}, given.rest());
        Rerecord.Args none = Rerecord.Args.of(new String[] {"base.rrec", "ref.jar", "out", "logs"});
        assertNull(none.dataRoot(), "without the flag the base's own root boots");
        assertArrayEquals(new String[] {"base.rrec", "ref.jar", "out", "logs"}, none.rest());
    }
}

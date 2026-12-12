package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.PluginCensus;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A data bundle unpacks to the files packed, under its root alone, is named by its content, and carries its data root's
 * plugin census in place of the jar.
 */
class BundleTest {

    private static SortedMap<String, byte[]> files() {
        SortedMap<String, byte[]> f = new TreeMap<>();
        f.put("conf/server/a.txt", "a".getBytes(StandardCharsets.UTF_8));
        f.put("conf/server/data/empty", new byte[0]);
        f.put("default.conf", "server_port: 43594\n".getBytes(StandardCharsets.UTF_8));
        return f;
    }

    @Test
    void unpacksWhatWasPacked(@TempDir Path dir) throws IOException {
        byte[] b = Bundle.pack(files());
        assertEquals(3, Bundle.unpack(b, dir));
        for (var e : files().entrySet()) {
            assertArrayEquals(e.getValue(), Files.readAllBytes(dir.resolve(e.getKey())), e.getKey());
        }
        assertEquals(WorldBundle.name(b), WorldBundle.name(Bundle.pack(files())));
        assertTrue(WorldBundle.name(b).matches("world-[0-9a-f]{16}\\.bundle"));
    }

    @Test
    void packsNoPathOutsideTheRoot() {
        for (String bad : new String[] {"../x", "/etc/x", "a/../../x", ""}) {
            SortedMap<String, byte[]> f = new TreeMap<>();
            f.put(bad, new byte[1]);
            assertThrows(IllegalArgumentException.class, () -> Bundle.pack(f), bad);
        }
    }

    /** The census a bundle carries in place of the data root's plugins.jar reads back as the jar's, triggers in order. */
    @Test
    void carriesTheJarsCensus() throws IOException {
        try (var roots = Files.list(TestInputs.dir("sandbox.recordings", "data-roots"))) {
            for (Path root : roots.sorted().toList()) {
                List<PluginCensus.Instance> jar = PluginCensus.instances(root.resolve(WorldBundle.PLUGINS));
                assertFalse(jar.isEmpty(), root + " has plugins");
                List<PluginCensus.Instance> read = PluginCensus.parse(PluginCensus.text(jar));
                assertEquals(jar, read, root.toString());
                for (int i = 0; i < jar.size(); i++) {
                    assertEquals(List.copyOf(jar.get(i).triggers()), List.copyOf(read.get(i).triggers()), jar.get(i).name());
                }
                byte[] b = WorldBundle.of(root, new TreeSet<>(), Map.of());
                Path dir = Files.createTempDirectory("bundle-census");
                try {
                    Bundle.unpack(b, dir);
                    assertFalse(Files.exists(dir.resolve(WorldBundle.PLUGINS)), "no plugins.jar");
                    assertEquals(jar, new SandboxPlatform().plugins(dir), "the sandbox reads the census");
                } finally {
                    try (var left = Files.walk(dir)) {
                        for (Path f : left.sorted(java.util.Comparator.reverseOrder()).toList()) {
                            Files.delete(f);
                        }
                    }
                }
            }
        }
    }

    @Test
    void unpacksNothingButABundle(@TempDir Path dir) throws IOException {
        assertThrows(IOException.class, () -> Bundle.unpack("not a bundle".getBytes(StandardCharsets.UTF_8), dir));
        byte[] b = Bundle.pack(files());
        assertThrows(IOException.class, () -> Bundle.unpack(Arrays.copyOf(b, b.length - 1), dir));
    }
}

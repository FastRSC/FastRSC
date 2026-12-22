package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;
import java.util.zip.GZIPInputStream;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.defs.NpcLocs;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

class World3dBakeTest {

    private static final ServerConf CONF = ServerConf.resolve();

    private static final Path CACHE = ServerConf.clientCache();

    @Test
    void theNpcSpawnsAndTheKeyLeaveTheHashOfThe3dWorldAlone(@TempDir Path dir) throws Exception {
        Path spawns = dir.resolve("npc-spawns.json");
        NpcLocs.write(spawns, List.of());
        WorldBake.Inputs own = new WorldBake.Inputs("uranium", CONF, null, CACHE, null);
        WorldBake.Inputs spawned = new WorldBake.Inputs("radium", CONF, null, CACHE, null, spawns);
        assertNotEquals(own.hash(false), spawned.hash(false));
        assertEquals(own.hash3d(), spawned.hash3d());
        assertNotEquals(own.hash3d(), coleslaw().hash3d(), "another realm's conf");
        assertThrows(
                IllegalStateException.class, () -> new WorldBake.Inputs("uranium", CONF, null, null, null).hash3d());
    }

    @Test
    void aBakeRefusesThe3dWorldOfOtherInputs(@TempDir Path dir) throws Exception {
        WorldBake.Inputs uranium = new WorldBake.Inputs("uranium", CONF, null, CACHE, null);
        WorldBake.Inputs coleslaw = coleslaw();
        Path world3d = Files.createDirectories(dir.resolve("world3d"));
        Path bakeDir = dir.resolve("bake");
        IOException none = assertThrows(
                IOException.class, () -> WorldBake.bake(uranium, bakeDir, false, world3d, World3dBakeTest::quiet));
        assertTrue(none.getMessage().contains("no readable " + WorldBake.WORLD3D_INFO), none.getMessage());

        Files.createDirectories(world3d.resolve("api"));
        Files.write(
                world3d.resolve(WorldBake.WORLD3D_INFO),
                BakedTree.JSON.writeValueAsBytes(
                        new WorldBake.World3d(WorldBake.WORLD3D_FORMAT, coleslaw.hash3d(), "coleslaw")));
        assertTrue(WorldBake.isCurrent3d(world3d, coleslaw));
        assertFalse(WorldBake.isCurrent3d(world3d, uranium));
        IOException other = assertThrows(
                IOException.class, () -> WorldBake.bake(uranium, bakeDir, false, world3d, World3dBakeTest::quiet));
        assertTrue(other.getMessage().contains(coleslaw.hash3d()), other.getMessage());
        assertTrue(other.getMessage().contains(uranium.hash3d()), other.getMessage());
        assertThrows(
                IOException.class,
                () -> WorldBake.bakeSite(uranium, dir.resolve("site"), world3d, World3dBakeTest::quiet));
        assertFalse(Files.exists(bakeDir.resolve(BakedTree.INFO)), "nothing baked");
    }

    /**
     * Every file of a bake on a {@link WorldBake#bake3d} directory is the one a bake that exports its 3D world itself
     * writes, but for the time each 3D file's {@code baked} stamps, which no two exports share.
     */
    @Test
    @Timeout(value = 20, unit = TimeUnit.MINUTES)
    void aBakeOnA3dWorldIsTheBakeThatExportsIt(@TempDir Path dir) throws Exception {
        WorldBake.Inputs in = new WorldBake.Inputs("uranium", CONF, null, CACHE, null);
        Path world3d = dir.resolve("world3d");
        Files.createDirectories(world3d.resolve("stale"));
        BakedTree reused;
        BakedTree exported;
        // The bake that exports its 3D world itself needs nothing of the other two, so it runs beside them.
        try (ExecutorService beside = Executors.newSingleThreadExecutor()) {
            Future<BakedTree.Info> exporting =
                    beside.submit(() -> WorldBake.bake(in, dir.resolve("exported"), false, World3dBakeTest::quiet));
            WorldBake.bake3d(in, world3d, World3dBakeTest::quiet);
            assertFalse(Files.exists(world3d.resolve("stale")), "replaced whole");
            assertTrue(WorldBake.isCurrent3d(world3d, in));
            reused = open(
                    WorldBake.bake(in, dir.resolve("reused"), false, world3d, World3dBakeTest::quiet),
                    dir.resolve("reused"));
            exported = open(exporting.get(), dir.resolve("exported"));
        }
        List<String> paths = paths(exported.files());
        assertEquals(paths, paths(reused.files()));
        assertTrue(paths.contains("api/world3d/manifest.json") && paths.contains("api/map/scenery-atlas.png"));
        int copied = 0;
        for (String p : paths) {
            assertArrayEquals(
                    content(exported.files().resolve(p)), content(reused.files().resolve(p)), p);
            Path from = world3d.resolve(p);
            if (Files.isRegularFile(from)) {
                assertArrayEquals(
                        Files.readAllBytes(from),
                        Files.readAllBytes(reused.files().resolve(p)),
                        p);
                copied++;
            }
        }
        assertEquals(
                paths(world3d),
                Stream.concat(
                                Stream.of(WorldBake.WORLD3D_INFO),
                                paths(world3d).stream().filter(p -> p.startsWith("api/")))
                        .sorted()
                        .toList());
        assertEquals(paths(world3d).size() - 1, copied, "every file of the 3D world is in the bake");
        assertEquals(reused.hash(), BakedTree.hash(reused.files()));
    }

    private static void quiet(String line) {}

    private static WorldBake.Inputs coleslaw() {
        return new WorldBake.Inputs("coleslaw", CONF, CONF.serverDir().resolve("rsccoleslaw.conf"), CACHE, null);
    }

    private static BakedTree open(BakedTree.Info info, Path bakeDir) throws Exception {
        BakedTree tree = BakedTree.open(bakeDir);
        assertEquals(info.hash(), tree.hash());
        assertTrue(info.has3d());
        return tree;
    }

    private static List<String> paths(Path root) throws IOException {
        try (Stream<Path> walk = Files.walk(root)) {
            return walk.filter(Files::isRegularFile)
                    .map(f -> root.relativize(f).toString().replace('\\', '/'))
                    .sorted()
                    .toList();
        }
    }

    /** A file's bytes, unzipped, and with a JSON object's {@code baked} stamp left out. */
    private static byte[] content(Path f) throws IOException {
        String name = f.getFileName().toString();
        byte[] bytes;
        if (name.endsWith(".gz")) {
            try (InputStream in = new GZIPInputStream(Files.newInputStream(f))) {
                bytes = in.readAllBytes();
            }
            name = name.substring(0, name.length() - ".gz".length());
        } else {
            bytes = Files.readAllBytes(f);
        }
        if (!name.endsWith(".json")) {
            return bytes;
        }
        JsonNode json = BakedTree.JSON.readTree(bytes);
        if (json instanceof ObjectNode o) {
            o.remove("baked");
        }
        return BakedTree.JSON.writeValueAsBytes(json);
    }
}

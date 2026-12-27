package openrsc.livemap.assets;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.TimeUnit;
import openrsc.gamedata.ServerConf;
import openrsc.mapbake.BakedTree;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;

class BakedWorldTest {

    @Test
    // A hang guard: the world's bake takes 2 to 4 minutes on a runner beside its other test JVMs.
    @Timeout(value = 10, unit = TimeUnit.MINUTES)
    void bakesInAJvmOfItsOwnAndThenServesTheBakeAsItFindsItAtTheNextStart(@TempDir Path dir) throws Exception {
        WorldAssets assets = new WorldAssets(dir.resolve("no-client-cache"), dir, ServerConf.resolve(), null);
        BakedWorld world = new BakedWorld(assets, RealDefs.serverData());
        world.openOrBake();
        assertNull(world.root(), "baking");
        while (world.tree() == null && world.failure() == null) {
            Thread.sleep(200);
        }
        assertNull(world.failure());
        BakedTree tree = world.tree();
        assertNotNull(tree);
        assertEquals("/c/uranium/" + tree.hash(), world.root());
        assertFalse(tree.info().has3d());
        assertTrue(Files.isRegularFile(tree.files().resolve("api/map/floor/0.public.png")));

        BakedWorld again = new BakedWorld(assets, RealDefs.serverData());
        again.openOrBake();
        assertEquals(world.root(), again.root(), "the same inputs: the bake it finds, at once");
    }

    @Test
    void aStopReturnsOnceTheBakeJvmHasExited(@TempDir Path dir) throws Exception {
        WorldAssets assets = new WorldAssets(dir.resolve("no-client-cache"), dir, ServerConf.resolve(), null);
        BakedWorld world = new BakedWorld(assets, RealDefs.serverData());
        world.openOrBake();
        Process bake;
        while ((bake = world.bakeProcess()) == null) {
            assertNull(world.failure());
            assertNull(world.tree(), "the bake ended before the stop");
            Thread.sleep(20);
        }
        world.stop();
        assertFalse(bake.isAlive(), "no bake JVM left writing into " + assets.bakes());
        world.stop();
    }
}

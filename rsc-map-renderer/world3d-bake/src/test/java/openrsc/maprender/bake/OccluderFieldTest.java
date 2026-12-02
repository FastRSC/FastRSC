package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import openrsc.bot.render.ObjectSpriteRenderer;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.landscape.LandscapeSource;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import orsc.graphics.three.MeshExporter;
import orsc.graphics.three.RSModel;
import orsc.graphics.three.RegionExporter;

/**
 * The occluder field over a patch of the wilderness: the ground where nothing stands, and a tree's crown, clear of the
 * ground and topped where its model is, where one does, each where the 3D world draws it.
 */
class OccluderFieldTest {

    /** A patch of the wilderness's open ground and trees, floor-local rows. */
    private static final HiddenArea.Tiles PATCH = new HiddenArea.Tiles(200, 224, 300, 324);

    private static WorldRenderer renderer;
    private static List<SceneryLocs.Loc> scenery;
    private static OccluderField field;

    @BeforeAll
    static void bake() throws Exception {
        String cache = ServerConf.clientCache().toString();
        WorldRenderer.configureCache(cache);
        ServerConf conf = ServerConf.resolve();
        WorldProfile world = WorldProfile.authentic();
        scenery = new ArrayList<>();
        for (var p : world.sceneryLocs(conf)) {
            scenery.addAll(SceneryLocs.load(p));
        }
        try (LandscapeSource landscape = LandscapeSource.resolve(conf, world)) {
            renderer = new WorldRenderer(cache, 512, 512);
            LandscapeSectorProvider provider = new LandscapeSectorProvider(landscape);
            renderer.setSectorProvider(provider);
            renderer.loadModels();
            Path texDir = Files.createTempDirectory("occluder-tex");
            int textureCount = renderer.dumpTextures(texDir.toFile());
            field = new OccluderField(PATCH);
            field.bake(
                    renderer, provider, landscape, scenery, OccluderField.readTextures(texDir, textureCount), s -> {});
        }
    }

    @Test
    void openGroundIsTheGroundsHeight() {
        List<int[]> open = new ArrayList<>();
        for (int x = PATCH.x0(); x <= PATCH.x1() && open.size() < 3; x++) {
            for (int z = PATCH.z0(); z <= PATCH.z1() && open.size() < 3; z++) {
                if (nearest(x, z) > 2) {
                    open.add(new int[] {x, z});
                }
            }
        }
        assertEquals(3, open.size(), "open tiles in the patch");
        for (int[] t : open) {
            int ground = groundAt(t[0], t[1]);
            int[] texel = field.atTile(0, t[0], t[1]);
            assertEquals(ground, texel[0], 1, "the ground at " + t[0] + "," + t[1]);
            assertEquals(ground, texel[2], 1, "nothing over the ground at " + t[0] + "," + t[1]);
        }
    }

    @Test
    void aTreeStandsToItsModelsTop() {
        int checked = 0;
        for (SceneryLocs.Loc loc : scenery) {
            int x = loc.pos().x();
            int z = loc.pos().y();
            if (checked == 3 || z >= 944 || !PATCH.covers(x, z) || !isTree(loc.id()) || nearest(x, z, loc) < 4) {
                continue;
            }
            int top = topOf(loc);
            assertTrue(
                    top > groundAt(x, z) + 64, "tree " + loc.id() + " at " + x + "," + z + " stands over the ground");
            int highest = 0;
            for (int dx = -2; dx <= 2; dx++) {
                for (int dz = -2; dz <= 2; dz++) {
                    highest = Math.max(highest, field.highestOnTile(0, x + dx, z + dz));
                }
            }
            // Its top, but where a see-through texture leaves out the very top.
            int ground = groundAt(x, z);
            assertTrue(
                    highest <= top + 1 && highest >= ground + 0.75 * (top - ground),
                    "the field round tree " + loc.id() + " at " + x + "," + z + ": " + highest + ", its top " + top);
            // Its crown stands clear of the ground somewhere round its trunk, so a low sheet passes under it.
            boolean crown = false;
            for (int dx = -1; dx <= 1; dx++) {
                for (int dz = -1; dz <= 1; dz++) {
                    int[] texel = field.atTile(0, x + dx, z + dz);
                    crown |= texel[1] > texel[0] + 32;
                }
            }
            assertTrue(crown, "a crown over the ground round tree " + loc.id() + " at " + x + "," + z);
            // Its top is over it, not tiles off.
            assertTrue(field.highestOnTile(0, x, z) > groundAt(x, z) + 64, "over the tree's own tile");
            checked++;
        }
        assertEquals(3, checked, "isolated trees in the patch");
    }

    private static boolean isTree(int id) {
        var def = ObjectSpriteRenderer.objectDef(id);
        return def != null && def.getName().equalsIgnoreCase("Tree");
    }

    /** Tiles to the nearest scenery from tile {@code x, z}, Chebyshev. */
    private static int nearest(int x, int z) {
        return nearest(x, z, null);
    }

    private static int nearest(int x, int z, SceneryLocs.Loc except) {
        int best = Integer.MAX_VALUE;
        for (SceneryLocs.Loc loc : scenery) {
            if (loc == except || loc.pos().y() >= 944) {
                continue;
            }
            best = Math.min(
                    best,
                    Math.max(Math.abs(loc.pos().x() - x), Math.abs(loc.pos().y() - z)));
        }
        return best;
    }

    /** The load whose window holds tile {@code x, z}: its first tile. */
    private static int[] load(int x, int z) {
        int a = Math.floorDiv(x - 24, 48) + 49;
        int b = Math.floorDiv(z - 24, 48) + 38;
        renderer.loadRegion(a * 48 + 23, b * 48 + 23, 0);
        return new int[] {(a - 49) * 48, (b - 38) * 48};
    }

    /** The ground's height at tile {@code x, z}'s centre, engine units up. */
    private static int groundAt(int x, int z) {
        int[] at = load(x, z);
        return renderer.elevation((x - at[0]) * 128 + 64, (z - at[1]) * 128 + 64);
    }

    /** The highest point of {@code loc}'s model as the engine places it, engine units up. */
    private static int topOf(SceneryLocs.Loc loc) {
        int[] at = load(loc.pos().x(), loc.pos().y());
        RSModel m = renderer.placeObjectClient(
                loc.id(), loc.pos().x() - at[0], loc.pos().y() - at[1], loc.direction());
        MeshExporter ex = new MeshExporter();
        RegionExporter.exportPlaced(m, ex);
        renderer.removeModel(m);
        double top = Double.NEGATIVE_INFINITY;
        for (MeshExporter.Group g : ex.groups()) {
            for (float[] p : g.positions) {
                top = Math.max(top, -p[1]);
            }
        }
        return (int) Math.round(top);
    }
}

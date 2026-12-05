package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.NPCDef;
import java.awt.image.BufferedImage;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.landscape.LandscapeSource;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import orsc.Config;

/** {@link RealmScene}: a realm's sectors as the client draws them, and its definitions its own. */
class RealmSceneTest {

    private static final int W = 320;
    private static final int H = 240;
    /** By Lumbridge. */
    private static final int X = 128;

    private static final int Z = 640;
    /** 45 degrees down; 12 tiles high. */
    private static final int PITCH = 896;

    private static final int SCALE = H * 256 / (12 * 128);

    private static EntityHandler defs;

    @BeforeAll
    static void defs() {
        defs = WorldRenderer.defs(ServerConf.clientCache().toString());
    }

    @Test
    void worldsWithOtherFlagsHaveDefinitionsOfTheirOwn() {
        Config pride = new Config("unread");
        pride.S_PRIDE_MONTH = true;
        EntityHandler june = new EntityHandler(pride, false);
        EntityHandler plain = new EntityHandler(new Config("unread"), false);
        // The make-over mage's cape: the rainbow one in June where the server says so.
        assertEquals(509, mage(june).getSprite(11));
        assertEquals(68, mage(plain).getSprite(11));
        assertEquals(509, mage(june).getSprite(11), "made after it, the other world's left it as it was");
    }

    @Test
    void theSectorsShownAreDrawnWholeWithWhatIsAddedOnThem() throws Exception {
        ServerConf conf = ServerConf.resolve();
        try (RealmScene scene = new RealmScene(defs, conf, WorldProfile.authentic(), W, H)) {
            assertFalse(scene.holds(X, Z), "nothing before the first show");
            scene.show(0, X, Z);
            assertTrue(scene.holds(X - 48, Z - 48) && scene.holds(X + 48, Z + 48), "the sectors round it");
            assertFalse(scene.holds(X + 96, Z), "two sectors on");
            int x = X * 128 + 64;
            int z = Z * 128 + 64;
            int y = scene.groundY(x, z);
            BufferedImage empty = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            int undrawn = 0;
            for (int py = 0; py < H; py++) {
                for (int px = 0; px < W; px++) {
                    if ((empty.getRGB(px, py) & 0xFFFFFF) == WorldRenderer.SENTINEL) {
                        undrawn++;
                    }
                }
            }
            assertEquals(0, undrawn, "pixels nothing drew");

            scene.show(0, X, Z);
            scene.addNpc(X, Z, 0, man());
            BufferedImage crowd = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            assertTrue(differ(empty, crowd, W / 2 - 10, H / 2 - 40, 20, 40), "the man stands at the middle");

            scene.show(0, X, Z);
            BufferedImage again = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            assertFalse(differ(empty, again, 0, 0, W, H), "show drops what was added");
        }
    }

    @Test
    void threeSectorsASideHoldTheTwoTheClientDoes() throws Exception {
        ServerConf conf = ServerConf.resolve();
        try (LandscapeSource landscape = LandscapeSource.resolve(conf, WorldProfile.authentic())) {
            LandscapeSectorProvider provider = new LandscapeSectorProvider(landscape);
            WorldRenderer two = new WorldRenderer(defs, W, H, 2);
            WorldRenderer three = new WorldRenderer(defs, W, H, 3);
            for (WorldRenderer r : new WorldRenderer[] {two, three}) {
                r.setSectorProvider(provider);
                r.loadRegion(51 * 48 + 23, 51 * 48 + 23, 0);
            }
            int differing = 0;
            for (int tz = 0; tz < 95; tz++) {
                for (int tx = 0; tx < 95; tx++) {
                    int ux = tx * 128 + 64;
                    int uz = tz * 128 + 64;
                    if (two.elevation(ux, uz) != three.elevation(ux, uz)) {
                        differing++;
                    }
                }
            }
            assertEquals(0, differing, "tiles of other heights");
            int beyond = 0;
            for (int tz = 0; tz < 143; tz++) {
                for (int tx = 96; tx < 143; tx++) {
                    if (three.elevation(tx * 128 + 64, tz * 128 + 64) != 0) {
                        beyond++;
                    }
                }
            }
            assertTrue(beyond > 0, "the third sector's land");
        }
    }

    private static NPCDef mage(EntityHandler h) {
        for (int id = 0; id < h.npcCount(); id++) {
            if (h.getNpcDef(id).getName().equals("Make over mage")) {
                return h.getNpcDef(id);
            }
        }
        throw new AssertionError("no make-over mage");
    }

    private static int man() {
        for (int id = 0; id < defs.npcCount(); id++) {
            if (defs.getNpcDef(id).getName().equals("Man")) {
                return id;
            }
        }
        throw new AssertionError("no man");
    }

    private static boolean differ(BufferedImage a, BufferedImage b, int x0, int y0, int w, int h) {
        for (int y = y0; y < y0 + h; y++) {
            for (int x = x0; x < x0 + w; x++) {
                if (a.getRGB(x, y) != b.getRGB(x, y)) {
                    return true;
                }
            }
        }
        return false;
    }
}

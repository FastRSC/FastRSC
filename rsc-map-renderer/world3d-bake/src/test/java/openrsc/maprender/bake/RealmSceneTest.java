package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.NPCDef;
import java.awt.image.BufferedImage;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.landscape.LandscapeSource;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import orsc.Config;
import orsc.graphics.three.Buildings;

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
    void aBuildingWithSomeoneIndoorsIsDrawnOpen() throws Exception {
        ServerConf conf = ServerConf.resolve();
        int[] indoors = indoorTileNear(conf);
        try (RealmScene scene = new RealmScene(defs, conf, WorldProfile.authentic(), W, H)) {
            int x = indoors[0] * 128 + 64;
            int z = indoors[1] * 128 + 64;
            scene.show(0, indoors[0], indoors[1]);
            int y = scene.groundY(x, z);
            BufferedImage roofed = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);

            scene.show(0, indoors[0], indoors[1]);
            scene.addNpc(indoors[0], indoors[1], 0, man());
            BufferedImage open = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            int beyondTheMan = 0;
            for (int py = 0; py < H; py++) {
                for (int px = 0; px < W; px++) {
                    boolean man = Math.abs(px - W / 2) <= 24 && py >= H / 2 - 60 && py <= H / 2 + 10;
                    if (!man && roofed.getRGB(px, py) != open.getRGB(px, py)) {
                        beyondTheMan++;
                    }
                }
            }
            assertTrue(beyondTheMan > 500, "the roof over him gone: " + beyondTheMan + " pixels changed");

            scene.show(0, indoors[0], indoors[1]);
            BufferedImage again = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            assertFalse(differ(roofed, again, 0, 0, W, H), "the roof back once he is gone");
        }
    }

    @Test
    void withoutCustomSpritesTheCrowdIsDrawnFromTheAuthenticArchive() throws Exception {
        Config authentic = WorldRenderer.cacheConfig(ServerConf.clientCache().toString());
        authentic.S_WANT_CUSTOM_SPRITES = false;
        EntityHandler plain = new EntityHandler(authentic, false);
        ServerConf conf = ServerConf.resolve();
        try (RealmScene scene = new RealmScene(plain, conf, WorldProfile.authentic(), W, H)) {
            int x = X * 128 + 64;
            int z = Z * 128 + 64;
            scene.show(0, X, Z);
            int y = scene.groundY(x, z);
            BufferedImage empty = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            scene.show(0, X, Z);
            scene.addNpc(X, Z, 0, man());
            scene.addPlayer(X + 1, Z, 0, new int[] {1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0}, 0, 0, 0, 0);
            BufferedImage crowd = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
            assertTrue(differ(empty, crowd, W / 2 - 10, H / 2 - 40, 20, 40), "the man stands at the middle");
            assertTrue(differ(empty, crowd, W / 2 + 10, H / 2 - 40, 20, 40), "the player beside him");
        }
    }

    /** BoundaryId.java:9-10 and SceneryId.java:105 at 273e630b6. */
    private static final int DOORFRAME = 1;

    private static final int DOOR = 2;
    private static final int FIRE = 97;
    private static final int ROCK = 98;
    private static final int TABLE = 3;
    private static final int COINS = 10;

    @Test
    void theLocsStandAsTheChangesSay() throws Exception {
        ServerConf conf = ServerConf.resolve();
        List<BoundaryLocs.Loc> doors = new ArrayList<>();
        for (Path p : WorldProfile.authentic().boundaryLocs(conf)) {
            for (BoundaryLocs.Loc b : BoundaryLocs.load(p)) {
                if (b.id() == DOOR && b.pos().y() < 944) {
                    doors.add(b);
                }
            }
        }
        doors.sort(Comparator.comparingInt(
                b -> Math.abs(b.pos().x() - X) + Math.abs(b.pos().y() - Z)));
        try (RealmScene scene = new RealmScene(defs, conf, WorldProfile.authentic(), W, H)) {
            // Most doors are under their building's roof: the first one seen from above.
            for (BoundaryLocs.Loc door : doors) {
                int dx = door.pos().x();
                int dz = door.pos().y();
                scene.show(0, dx, dz);
                scene.change(List.of());
                int x = dx * 128 + 64;
                int z = dz * 128 + 64;
                int y = scene.groundY(x, z);
                BufferedImage closed = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                RealmScene.Change opened = new RealmScene.Change(true, DOORFRAME, dx, dz, door.direction());
                scene.change(List.of(opened));
                BufferedImage open = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                if (!differ(closed, open, W / 2 - 30, H / 2 - 40, 60, 60)) {
                    continue;
                }

                RealmScene.Change fire = new RealmScene.Change(false, FIRE, dx + 2, dz + 2, 0);
                scene.change(List.of(fire));
                BufferedImage lit = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                assertTrue(differ(closed, lit, 0, 0, W, H), "a fire lit");
                scene.change(List.of(
                        new RealmScene.Change(false, -1, dx + 2, dz + 2, 0),
                        fire,
                        new RealmScene.Change(false, ROCK, dx + 2, dz + 2, 0)));
                assertFalse(
                        differ(lit, scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL), 0, 0, W, H),
                        "on a tile, an object over a removal, and the first object listed");

                scene.change(List.of(new RealmScene.Change(true, DOOR, dx, dz, door.direction())));
                assertFalse(
                        differ(
                                closed,
                                scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL),
                                0,
                                0,
                                W,
                                H),
                        "the locs' own door named: as the locs have it");

                scene.change(List.of(opened, fire));
                scene.change(List.of());
                BufferedImage back = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                assertFalse(differ(closed, back, 0, 0, W, H), "as the locs have it again");

                scene.change(List.of(new RealmScene.Change(true, -1, dx, dz, door.direction())));
                BufferedImage gone = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                assertTrue(differ(closed, gone, W / 2 - 30, H / 2 - 40, 60, 60), "the door gone");
                scene.change(List.of());
                assertFalse(
                        differ(
                                closed,
                                scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL),
                                0,
                                0,
                                W,
                                H),
                        "the door back");

                BufferedImage[] coins = new BufferedImage[3];
                List<List<RealmScene.Change>> under =
                        List.of(List.of(), List.of(new RealmScene.Change(false, TABLE, dx + 2, dz + 2, 0)), List.of());
                for (int i = 0; i < 3; i++) {
                    scene.show(0, dx, dz);
                    scene.change(under.get(i));
                    scene.addItem(dx + 2, dz + 2, COINS);
                    coins[i] = scene.render(x, y, z, PITCH, 0, 8000, SCALE, WorldRenderer.SENTINEL);
                }
                assertFalse(differ(coins[0], coins[2], 0, 0, W, H), "coins on the ground again once the table is gone");
                return;
            }
        }
        throw new AssertionError("no door near seen open");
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

    /** A tile indoors by Lumbridge, in a building the scene shown there holds whole. */
    private static int[] indoorTileNear(ServerConf conf) throws Exception {
        try (LandscapeSource landscape = LandscapeSource.resolve(conf, WorldProfile.authentic())) {
            WorldRenderer r = new WorldRenderer(defs, W, H, RealmScene.SPAN);
            r.setSectorProvider(new LandscapeSectorProvider(landscape));
            int ox = (X / 48 - 1) * 48;
            int oz = (Z / 48 - 1) * 48;
            r.loadRegion((ox / 48 + 49) * 48 + 23, (oz / 48 + 38) * 48 + 23, 0);
            Buildings b = new Buildings(r.world(), 0);
            for (int d = 0; d < 48; d++) {
                for (int dz = -d; dz <= d; dz++) {
                    for (int dx = -d; dx <= d; dx++) {
                        if (Math.max(Math.abs(dx), Math.abs(dz)) == d && b.indoorsAt(X - ox + dx, Z - oz + dz) >= 0) {
                            return new int[] {X + dx, Z + dz};
                        }
                    }
                }
            }
            throw new AssertionError("nobody's indoors by Lumbridge");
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

package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import javax.imageio.ImageIO;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.defs.NpcLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.world.CollisionMap;
import openrsc.map.render.TerrainRenderer;
import openrsc.maprender.bake.SpriteSet;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

class WorldBakeTest {

    @Test
    @Timeout(value = 4, unit = TimeUnit.MINUTES)
    void bakesBothAudiencesOnceAndOpensAsAHostNeedsIt(@TempDir Path dir) throws Exception {
        // The spawns a server that spawns its own way runs: Baraek roaming a square of 6, a spawn that never spawns.
        List<NpcLocs.Spawn> spawns = new ArrayList<>(RealDefs.serverData().npcLocs());
        int baraek = indexOf(spawns, 26, 128, 505);
        int gone = baraek + 1;
        spawns.set(
                baraek,
                new NpcLocs.Spawn(26, new NpcLocs.Pos(128, 505), new NpcLocs.Pos(122, 499), new NpcLocs.Pos(134, 511)));
        NpcLocs.Spawn was = spawns.get(gone);
        spawns.set(gone, new NpcLocs.Spawn(-1, was.start(), was.min(), was.max()));
        Path spawnsFile = dir.resolve("npc-spawns.json");
        NpcLocs.write(spawnsFile, spawns);
        WorldBake.Inputs in = new WorldBake.Inputs("uranium", ServerConf.resolve(), null, null, null, spawnsFile);
        Path bakeDir = dir.resolve("bake");
        BakedTree.Info info = WorldBake.bake(in, bakeDir, false, line -> {});
        assertFalse(info.has3d(), "no client cache");
        assertEquals(BakedTree.FORMAT, info.format());
        assertTrue(WorldBake.isCurrent(bakeDir, in));
        BakedTree tree = BakedTree.open(bakeDir);
        assertEquals(info.hash(), tree.hash());

        BufferedImage staff = png(tree, "api/map/floor/0.png");
        BufferedImage anyone = png(tree, "api/map/floor/0.public.png");
        int s = TerrainRenderer.SCALE;
        int wildX = (CollisionMap.WIDTH - 1 - 200) * s;
        assertEquals(
                staff.getRGB(wildX, 300 * s),
                anyone.getRGB(wildX, 300 * s),
                "the wilderness's terrain as it is: the page draws the hidden tiles over it");
        int lumbridgeX = (CollisionMap.WIDTH - 1 - 120) * s;
        assertEquals(staff.getRGB(lumbridgeX, 650 * s), anyone.getRGB(lumbridgeX, 650 * s), "the rest as it is");
        assertTrue(inside(json(tree, "api/map/floor/0.geojson")), "the staff's features in the wilderness");
        assertFalse(inside(json(tree, "api/map/floor/0.public.geojson")), "the public's without them");
        assertEquals(
                BakedTree.JSON.readTree("{\"x0\": 47, \"x1\": 336, \"z0\": 95, \"z1\": 430}"),
                json(tree, "api/map/floors").path("hidden"),
                "the tiles the page draws as hidden, over both views");
        JsonNode tiles = json(tree, "api/map/floors").path("tiles");
        assertEquals(FloorTiles.PX, tiles.path("px").asInt());
        assertEquals(6, tiles.path("pxPerTile").path("walls-lines").asInt());
        int levels = tiles.path("levels").path("walls-lines").asInt();
        assertEquals(FloorTiles.levels(CollisionMap.WIDTH * 6, CollisionMap.FLOOR_HEIGHT * 6), levels);
        BufferedImage lines = png(tree, "api/map/floor/0.walls-lines.public.png");
        BufferedImage tile = png(tree, "api/map/floor/0.walls-lines.public.tiles/0/1_2.png");
        assertEquals(
                lines.getRGB(FloorTiles.PX + 17, 2 * FloorTiles.PX + 5),
                tile.getRGB(17, 5),
                "level 0 is the image cut");
        BufferedImage top = png(tree, "api/map/floor/0.walls-lines.tiles/" + (levels - 1) + "/0_0.png");
        assertTrue(top.getWidth() <= FloorTiles.PX && top.getHeight() <= FloorTiles.PX, "the last level is one tile");
        assertTrue(Files.isRegularFile(tree.files().resolve("api/items/defs-full.gz")), "a gzipped copy");

        JsonNode baked = json(tree, "api/world/npc-spawns.json");
        JsonNode b = spawnAt(baked, baraek);
        assertEquals(
                List.of(122, 499, 134, 511),
                List.of(
                        b.path("minX").asInt(),
                        b.path("minZ").asInt(),
                        b.path("maxX").asInt(),
                        b.path("maxZ").asInt()),
                "Baraek's box as the spawns file gives it");
        assertEquals(-1, spawnAt(baked, gone).path("id").asInt(), "a spawn that never spawns keeps its place");
        assertFalse(hasSpawnFeature(json(tree, "api/map/floor/0.geojson"), gone), "and the 2D map draws none for it");
        JsonNode upstream = spawnAt(baked, baraek + 2);
        NpcLocs.Spawn u = spawns.get(baraek + 2);
        assertEquals(
                List.of(u.min().x(), u.max().z()),
                List.of(upstream.path("minX").asInt(), upstream.path("maxZ").asInt()));
        assertEquals(
                BakedTree.JSON.readTree("[122, 499, 135, 512]"),
                spawnFeature(json(tree, "api/map/floor/0.geojson"), baraek)
                        .path("properties")
                        .path("box"),
                "and the 2D map's wander zone");

        assertEquals(info, WorldBake.bake(in, bakeDir, false, line -> {}), "the same inputs: not baked again");
        BakedTree.Info again = WorldBake.bake(in, bakeDir, true, line -> {});
        assertTrue(Files.isDirectory(bakeDir.resolve(info.hash())), "the bake it replaced stays beside it");
        assertEquals(again.hash(), BakedTree.open(bakeDir).hash());
    }

    @Test
    void aBakeIsOfItsSpriteSetsNamesAndIds() throws Exception {
        ServerConf conf = ServerConf.resolve();
        SpriteSet lab = new SpriteSet("lab", Set.of(10, 14), Set.of(62), Set.of(306), Set.of(0));
        String none = inputs(conf, List.of()).hash(false);
        String withLab = inputs(conf, List.of(lab)).hash(false);
        assertNotEquals(none, withLab);
        assertEquals(
                none,
                new WorldBake.Inputs("uranium", conf, null, null, null).hash(false),
                "no sets: what a bake was of before");
        assertEquals(
                withLab,
                inputs(conf, List.of(new SpriteSet("lab", Set.of(14, 10), Set.of(62), Set.of(306), Set.of(0))))
                        .hash(false),
                "the ids, not their order");
        assertNotEquals(
                withLab,
                inputs(conf, List.of(new SpriteSet("lab", Set.of(10, 15), Set.of(62), Set.of(306), Set.of(0))))
                        .hash(false));
        assertNotEquals(
                withLab,
                inputs(conf, List.of(new SpriteSet("lab", Set.of(10, 14), Set.of(62), Set.of(), Set.of(306, 0))))
                        .hash(false),
                "an id of another kind");
        assertNotEquals(
                withLab,
                inputs(conf, List.of(new SpriteSet("lab2", Set.of(10, 14), Set.of(62), Set.of(306), Set.of(0))))
                        .hash(false));
        SpriteSet other = new SpriteSet("other", Set.of(20), Set.of(), Set.of(), Set.of());
        assertEquals(
                inputs(conf, List.of(lab, other)).hash(false),
                inputs(conf, List.of(other, lab)).hash(false),
                "the sets, not their order");
        assertThrows(IllegalArgumentException.class, () -> inputs(conf, List.of(lab, lab)));
        assertThrows(
                IllegalArgumentException.class,
                () -> inputs(conf, List.of(new SpriteSet("api", Set.of(), Set.of(), Set.of(), Set.of()))));
    }

    private static WorldBake.Inputs inputs(ServerConf conf, List<SpriteSet> sets) {
        return new WorldBake.Inputs("uranium", conf, null, null, null, null, sets);
    }

    private static BufferedImage png(BakedTree tree, String path) throws Exception {
        return ImageIO.read(
                new ByteArrayInputStream(Files.readAllBytes(tree.files().resolve(path))));
    }

    private static JsonNode json(BakedTree tree, String path) throws Exception {
        return BakedTree.JSON.readTree(Files.readAllBytes(tree.files().resolve(path)));
    }

    private static int indexOf(List<NpcLocs.Spawn> spawns, int id, int x, int z) {
        for (int i = 0; i < spawns.size(); i++) {
            NpcLocs.Spawn s = spawns.get(i);
            if (s.id() == id && s.start().x() == x && s.start().z() == z) {
                return i;
            }
        }
        throw new AssertionError("no spawn of " + id + " at " + x + "," + z);
    }

    private static JsonNode spawnAt(JsonNode spawns, int serverIndex) {
        for (JsonNode s : spawns) {
            if (s.path("serverIndex").asInt() == serverIndex) {
                return s;
            }
        }
        throw new AssertionError("no spawn " + serverIndex);
    }

    private static boolean hasSpawnFeature(JsonNode fc, int serverIndex) {
        for (JsonNode f : fc.path("features")) {
            JsonNode p = f.path("properties");
            if ("npcSpawn".equals(p.path("kind").asString())
                    && p.path("serverIndex").asInt() == serverIndex) {
                return true;
            }
        }
        return false;
    }

    private static JsonNode spawnFeature(JsonNode fc, int serverIndex) {
        for (JsonNode f : fc.path("features")) {
            JsonNode p = f.path("properties");
            if ("npcSpawn".equals(p.path("kind").asString())
                    && p.path("serverIndex").asInt() == serverIndex
                    && "Point".equals(f.path("geometry").path("type").asString())) {
                return f;
            }
        }
        throw new AssertionError("no spawn feature " + serverIndex);
    }

    /** Whether a point feature (a spawn, a transport) lies in the blank. */
    private static boolean inside(JsonNode fc) {
        for (JsonNode f : fc.path("features")) {
            JsonNode c = f.path("geometry").path("coordinates");
            if (!f.path("geometry").path("type").asString().equals("Point")) {
                continue;
            }
            if (HiddenArea.DRAWN.covers(
                    (int) c.get(0).asDouble(), (int) c.get(1).asDouble())) {
                return true;
            }
        }
        return false;
    }
}

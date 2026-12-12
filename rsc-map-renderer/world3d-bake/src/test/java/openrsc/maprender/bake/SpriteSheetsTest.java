package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.openrsc.client.entityhandling.EntityHandler;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.ConcurrentHashMap;
import javax.imageio.ImageIO;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * One export of a sprite baker into three sheets: each holds exactly its ids, a sprite two hold the same pixels in
 * both, and one of no ids is an empty atlas a loader still reads.
 */
class SpriteSheetsTest {

    @TempDir
    static Path out;

    static Path a;
    static Path b;
    static Path none;

    private static final Map<Path, BufferedImage> IMAGES = new ConcurrentHashMap<>();

    @BeforeAll
    static void bake() throws Exception {
        String cache = ServerConf.clientCache().toString();
        EntityHandler defs = WorldRenderer.defs(cache);
        a = out.resolve("a");
        b = out.resolve("b");
        none = out.resolve("none");
        ItemSpriteAtlasBaker.export(defs, sheets(Set.of(10, 14, 87), Set.of(10), ""), s -> {});
        NpcSpriteAtlasBaker.export(defs, sheets(Set.of(1, 62), Set.of(62), ""), s -> {});
        ObjectPreviewBaker.export(cache, sheets(Set.of(1, 306), Set.of(306), ""), s -> {});
        PlayerLayerAtlasBaker.export(defs, sheets(Set.of(0, 1, 2, 108), Set.of(0), "player-layers"), s -> {});
    }

    private static List<Sheet> sheets(Set<Integer> inA, Set<Integer> inB, String sub) {
        return List.of(
                new Sheet(a.resolve(sub), inA::contains),
                new Sheet(b.resolve(sub), inB::contains),
                new Sheet(none.resolve(sub), id -> false));
    }

    @Test
    void items() throws Exception {
        assertEquals(Set.of(10, 14, 87), ids(json(a, "item-atlas.json").path("frames")));
        assertEquals(Set.of(10), ids(json(b, "item-atlas.json").path("frames")));
        assertArrayEquals(
                pixels(a, "item-atlas", frame(json(a, "item-atlas.json").path("frames"), 10)),
                pixels(b, "item-atlas", frame(json(b, "item-atlas.json").path("frames"), 10)));
        assertEquals(json(a, "sprites.json"), json(b, "sprites.json"), "the GUI sprites in both");
    }

    @Test
    void npcs() throws Exception {
        JsonNode inA = json(a, "npc-atlas.json");
        JsonNode inB = json(b, "npc-atlas.json");
        assertEquals(Set.of(1, 62), ids(inA.path("frames")));
        assertEquals(Set.of(62), ids(inB.path("frames")));
        assertEquals(Set.of(1, 62), ids(inA.path("npcs")));
        assertEquals(Set.of(62), ids(inB.path("npcs")));
        int framesOf62 = 0;
        for (JsonNode f : inB.path("frames")) {
            JsonNode same = null;
            for (JsonNode g : inA.path("frames")) {
                if (g.path("id").equals(f.path("id"))
                        && g.path("o").equals(f.path("o"))
                        && g.path("f").equals(f.path("f"))) {
                    same = g;
                }
            }
            assertNotNull(same, "frame " + f + " in both");
            assertArrayEquals(pixels(a, "npc-atlas", same), pixels(b, "npc-atlas", f));
            framesOf62++;
        }
        assertTrue(framesOf62 > 0);
        assertEquals(
                ImageIO.read(b.resolve("npc-atlas.png").toFile()).getWidth()
                        / inB.path("lowFactor").asInt(),
                ImageIO.read(b.resolve("npc-atlas-low.png").toFile()).getWidth(),
                "the low atlas beside it");
    }

    @Test
    void objects() throws Exception {
        assertEquals(Set.of(1, 306), ids(json(a, "object-previews.json").path("entries")));
        assertEquals(Set.of(306), ids(json(b, "object-previews.json").path("entries")));
        assertArrayEquals(
                pixels(
                        a,
                        "object-previews",
                        frame(json(a, "object-previews.json").path("entries"), 306)),
                pixels(
                        b,
                        "object-previews",
                        frame(json(b, "object-previews.json").path("entries"), 306)));
    }

    @Test
    void playerLayers() throws Exception {
        JsonNode inA = json(a, "player-layers/index.json");
        JsonNode inB = json(b, "player-layers/index.json");
        assertEquals(Set.of(0, 1, 2, 108), keys(inA.path("crops")));
        assertEquals(Set.of(0), keys(inB.path("crops")));
        JsonNode cropsA = inA.path("crops").path("0");
        JsonNode cropsB = inB.path("crops").path("0");
        assertEquals(keys(cropsA), keys(cropsB), "the same slot classes");
        Set<Integer> used = new TreeSet<>();
        for (String slot : cropsB.propertyNames()) {
            for (String frame : cropsB.path(slot).propertyNames()) {
                JsonNode ca = cropsA.path(slot).path(frame);
                JsonNode cb = cropsB.path(slot).path(frame);
                assertEquals(ca.get(1), cb.get(1));
                assertEquals(ca.get(2), cb.get(2));
                assertArrayEquals(
                        pixels(
                                a,
                                "player-layers/atlas",
                                box(inA.path("atlas").get(ca.get(0).asInt()))),
                        pixels(
                                b,
                                "player-layers/atlas",
                                box(inB.path("atlas").get(cb.get(0).asInt()))),
                        slot + " " + frame);
                used.add(cb.get(0).asInt());
            }
        }
        assertEquals(inB.path("atlas").size(), used.size(), "only the tiles its crops use");
        assertEquals(used.size() - 1, used.stream().mapToInt(i -> i).max().orElse(-1), "numbered from 0");
    }

    @Test
    void aSheetOfNoIdsIsAnEmptyAtlas() throws Exception {
        assertEquals(Set.of(), ids(json(none, "item-atlas.json").path("frames")));
        assertEquals(Set.of(), ids(json(none, "npc-atlas.json").path("frames")));
        assertEquals(Set.of(), ids(json(none, "npc-atlas.json").path("npcs")));
        assertEquals(Set.of(), ids(json(none, "object-previews.json").path("entries")));
        assertEquals(Set.of(), keys(json(none, "player-layers/index.json").path("crops")));
        assertEquals(0, json(none, "player-layers/index.json").path("atlas").size());
        for (String png : List.of(
                "item-atlas.png",
                "npc-atlas.png",
                "npc-atlas-low.png",
                "object-previews.png",
                "player-layers/atlas.png")) {
            assertNotNull(ImageIO.read(none.resolve(png).toFile()), png);
        }
    }

    @Test
    void aSetIsNamedAsAFolder() {
        assertThrows(
                IllegalArgumentException.class, () -> new SpriteSet("Bot lab", Set.of(), Set.of(), Set.of(), Set.of()));
        assertThrows(
                IllegalArgumentException.class, () -> new SpriteSet("../x", Set.of(), Set.of(), Set.of(), Set.of()));
        assertEquals("bot-lab", new SpriteSet("bot-lab", Set.of(), Set.of(), Set.of(), Set.of()).name());
    }

    private static JsonNode json(Path dir, String name) throws Exception {
        return BakeJson.MAPPER.readTree(Files.readAllBytes(dir.resolve(name)));
    }

    private static Set<Integer> ids(JsonNode rows) {
        Set<Integer> ids = new TreeSet<>();
        for (JsonNode r : rows) {
            ids.add(r.path("id").asInt());
        }
        return ids;
    }

    private static Set<Integer> keys(JsonNode map) {
        Set<Integer> ids = new TreeSet<>();
        for (String k : map.propertyNames()) {
            ids.add(Integer.parseInt(k));
        }
        return ids;
    }

    private static JsonNode frame(JsonNode rows, int id) {
        for (JsonNode r : rows) {
            if (r.path("id").asInt() == id) {
                return r;
            }
        }
        throw new AssertionError("no frame of " + id);
    }

    private static JsonNode box(JsonNode xywh) {
        return BakeJson.MAPPER
                .createObjectNode()
                .put("x", xywh.get(0).asInt())
                .put("y", xywh.get(1).asInt())
                .put("w", xywh.get(2).asInt())
                .put("h", xywh.get(3).asInt());
    }

    /** The pixels of the box {@code r} ({@code x, y, w, h}) of {@code <atlas>.png} in {@code dir}. */
    private static int[] pixels(Path dir, String atlas, JsonNode r) throws Exception {
        Path file = dir.resolve(atlas + ".png");
        BufferedImage img = IMAGES.get(file);
        if (img == null) {
            img = ImageIO.read(file.toFile());
            IMAGES.put(file, img);
        }
        int w = r.path("w").asInt();
        int h = r.path("h").asInt();
        return img.getRGB(r.path("x").asInt(), r.path("y").asInt(), w, h, null, 0, w);
    }
}

package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.TimeUnit;
import openrsc.gamedata.ServerConf;
import openrsc.maprender.bake.SpriteSet;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/** A 3D bake with an extra sprite set: its sheets beside the realm's {@code api/}, as a host serves them. */
class WorldBakeSheetsTest {

    @Test
    @Timeout(value = 20, unit = TimeUnit.MINUTES)
    void aSetsSheetsSitInTheirFolderWithTheRealmsBakeTime(@TempDir Path dir) throws Exception {
        SpriteSet lab = new SpriteSet("lab", Set.of(10, 14), Set.of(62), Set.of(306), Set.of(0));
        WorldBake.Inputs in = new WorldBake.Inputs(
                "uranium", ServerConf.resolve(), null, ServerConf.clientCache(), null, null, List.of(lab));
        BakedTree.Info info = WorldBake.bake(in, dir, false, line -> {});
        assertTrue(info.has3d());
        BakedTree tree = BakedTree.open(dir);

        String sheet = "lab/api/world3d/";
        assertEquals(Set.of(10, 14), ids(json(tree, sheet + "item-atlas.json").path("frames")));
        assertEquals(Set.of(62), ids(json(tree, sheet + "npc-atlas.json").path("npcs")));
        assertEquals(Set.of(306), ids(json(tree, sheet + "object-previews.json").path("entries")));
        assertEquals(
                List.of("0"),
                List.copyOf(json(tree, sheet + "player-layers/index.json")
                        .path("crops")
                        .propertyNames()));
        for (String f : List.of(
                "item-atlas.png",
                "npc-atlas.png",
                "npc-atlas-low.png",
                "object-previews.png",
                "player-layers/atlas.png",
                "sprites.json",
                "sprites.png")) {
            assertNotNull(tree.file(sheet + f), f);
        }
        assertEquals(
                json(tree, "api/world3d/manifest.json").path("baked"),
                json(tree, sheet + "manifest.json").path("baked"),
                "the realm's bake time, which the viewer versions its loads by");
        assertNotNull(tree.file(sheet + "npc-atlas.json.gz"), "gzipped as the realm's are");
        assertTrue(
                Files.size(tree.file(sheet + "item-atlas.png")) < Files.size(tree.file("api/world3d/item-atlas.png")));
    }

    private static JsonNode json(BakedTree tree, String path) throws Exception {
        return BakedTree.JSON.readTree(Files.readAllBytes(tree.files().resolve(path)));
    }

    private static Set<Integer> ids(JsonNode rows) {
        Set<Integer> ids = new TreeSet<>();
        for (JsonNode r : rows) {
            ids.add(r.path("id").asInt());
        }
        return ids;
    }
}

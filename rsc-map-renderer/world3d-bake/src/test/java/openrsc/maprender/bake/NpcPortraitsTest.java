package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.openrsc.client.entityhandling.EntityHandler;
import com.openrsc.client.entityhandling.defs.NPCDef;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import org.junit.jupiter.api.Test;
import orsc.graphics.two.HeadlessSurface;
import tools.jackson.databind.JsonNode;

/** The viewer's NPC portrait table: a row for every NPC the atlas has a frame of, each naming a frame it has. */
class NpcPortraitsTest {

    private static final Path TABLE = Path.of("../viewer/src/npc-portraits.json");
    private static final Set<String> CROPS = Set.of("whole", "bust");

    @Test
    void everyNpcWithASpriteHasOneRowNamingAFrameTheAtlasHas() throws Exception {
        EntityHandler defs = WorldRenderer.defs(ServerConf.clientCache().toString());
        HeadlessSurface surface = NpcSpriteAtlasBaker.surface(defs);
        List<String> problems = new ArrayList<>();
        Map<Integer, JsonNode> rows = new HashMap<>();
        for (JsonNode row : BakeJson.MAPPER.readTree(Files.readAllBytes(TABLE))) {
            if (rows.put(row.path("id").asInt(-1), row) != null) {
                problems.add("two rows for " + row.path("id"));
            }
        }
        for (int id = 0; id < defs.npcCount(); id++) {
            NPCDef def = defs.getNpcDef(id);
            JsonNode row = rows.remove(id);
            if (row == null) {
                if (def != null && hasAnyFrame(surface, defs, def)) {
                    problems.add(id + " " + def.getName() + ": no row");
                }
                continue;
            }
            int o = row.path("o").asInt(-1);
            int f = row.path("f").asInt(-1);
            if (def == null) {
                problems.add(id + ": a row, but no NPC");
            } else if (!def.getName().equals(row.path("name").asString())) {
                problems.add(id + ": named " + row.path("name") + ", but the NPC is " + def.getName());
            } else if (!CROPS.contains(row.path("crop").asString())) {
                problems.add(id + " " + def.getName() + ": crop " + row.path("crop"));
            } else if (o < 0
                    || o > 9
                    || f < 0
                    || f > 2
                    || NpcSpriteAtlasBaker.compose(surface, defs, def, o, f) == null) {
                problems.add(id + " " + def.getName() + ": no frame " + f + " of order " + o);
            }
        }
        rows.keySet().forEach(id -> problems.add(id + ": a row, but no NPC"));
        assertEquals(List.of(), problems);
    }

    private static boolean hasAnyFrame(HeadlessSurface surface, EntityHandler defs, NPCDef def) {
        for (int o = 0; o < 10; o++) {
            for (int f = 0; f < 3; f++) {
                if (NpcSpriteAtlasBaker.compose(surface, defs, def, o, f) != null) {
                    return true;
                }
            }
        }
        return false;
    }
}

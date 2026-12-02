package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.openrsc.client.entityhandling.EntityHandler;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import openrsc.bot.render.ObjectSpriteRenderer;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;

/** The object preview table: one row for every object with a model, each naming a view and a turn. */
class ObjectPreviewsTest {

    private static final Set<String> VIEWS = Arrays.stream(ObjectPreviewBaker.View.values())
            .map(v -> v.name().toLowerCase(Locale.ROOT))
            .collect(Collectors.toSet());

    @Test
    void everyObjectWithAModelHasOneRowNamingAViewAndATurn() throws Exception {
        String cache = ServerConf.clientCache().toString();
        WorldRenderer.configureCache(cache);
        ObjectSpriteRenderer renderer = new ObjectSpriteRenderer(cache);
        List<String> problems = new ArrayList<>();
        Map<Integer, JsonNode> rows = new HashMap<>();
        for (JsonNode row : BakeJson.MAPPER.readTree(ObjectPreviewBaker.tableJson())) {
            if (rows.put(row.path("id").asInt(-1), row) != null) {
                problems.add("two rows for " + row.path("id"));
            }
        }
        for (int id : ObjectPreviewBaker.objectsWithModels(renderer)) {
            String name = EntityHandler.getObjectDef(id).getName();
            JsonNode row = rows.remove(id);
            if (row == null) {
                problems.add(id + " " + name + ": no row");
            } else if (!name.equals(row.path("name").asString())) {
                problems.add(id + ": named " + row.path("name") + ", but the object is " + name);
            } else if (!VIEWS.contains(row.path("view").asString())) {
                problems.add(id + " " + name + ": view " + row.path("view"));
            } else if (row.path("turn").asInt(-1) < 0 || row.path("turn").asInt(-1) > 7) {
                problems.add(id + " " + name + ": turn " + row.path("turn"));
            }
        }
        rows.keySet().forEach(id -> problems.add(id + ": a row, but no object with a model"));
        assertEquals(List.of(), problems);
    }
}

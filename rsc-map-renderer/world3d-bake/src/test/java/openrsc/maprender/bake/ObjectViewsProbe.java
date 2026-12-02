package openrsc.maprender.bake;

import com.openrsc.client.entityhandling.EntityHandler;
import java.io.File;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import openrsc.bot.render.ObjectSpriteRenderer;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;

/**
 * Bakes every object with a model in every candidate view and turn, one atlas each, into target/reports/object-views,
 * with ids.json listing the objects and their models: what object-previews.json is chosen from. {@code -Dviews=front-0,top-4}
 * bakes only those, and {@code table} the table's own choices.
 */
class ObjectViewsProbe {

    @Test
    @Timeout(value = 30, unit = TimeUnit.MINUTES)
    void bakeCandidates() throws Exception {
        String cache = ServerConf.clientCache().toString();
        WorldRenderer.configureCache(cache);
        ObjectSpriteRenderer r = new ObjectSpriteRenderer(cache);
        File out = new File("target/reports/object-views");
        out.mkdirs();
        List<Integer> ids = ObjectPreviewBaker.objectsWithModels(r);
        StringBuilder sb = new StringBuilder("[\n");
        for (int i = 0; i < ids.size(); i++) {
            var def = EntityHandler.getObjectDef(ids.get(i));
            sb.append(String.format(
                    "{\"id\": %d, \"model\": %d, \"w\": %d, \"h\": %d, \"name\": \"%s\"}%s%n",
                    def.id,
                    def.modelID,
                    def.getWidth(),
                    def.getHeight(),
                    def.getName().replace("\"", "'"),
                    i + 1 < ids.size() ? "," : ""));
        }
        Files.writeString(new File(out, "ids.json").toPath(), sb.append("]\n"));
        String only = System.getProperty("views", "");
        if (only.contains("table")) {
            ObjectPreviewBaker.bake(r, ObjectPreviewBaker.table(), out, "table", System.out::println);
        }
        for (ObjectPreviewBaker.View v : ObjectPreviewBaker.View.values()) {
            for (int turn = 0; turn < 8; turn++) {
                String name = v.name().toLowerCase(Locale.ROOT) + "-" + turn;
                if ((v == ObjectPreviewBaker.View.TOP && turn != 4) || (!only.isEmpty() && !only.contains(name))) {
                    continue;
                }
                List<ObjectPreviewBaker.Row> rows = new ArrayList<>();
                for (int id : ids) {
                    rows.add(new ObjectPreviewBaker.Row(id, "", v, turn));
                }
                long t0 = System.nanoTime();
                ObjectPreviewBaker.bake(r, rows, out, name, System.out::println);
                System.out.println(name + " in " + (System.nanoTime() - t0) / 1_000_000 + " ms");
            }
        }
    }
}

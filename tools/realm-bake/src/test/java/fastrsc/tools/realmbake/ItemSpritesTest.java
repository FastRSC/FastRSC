package fastrsc.tools.realmbake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;
import java.util.TreeSet;
import openrsc.bot.render.WorldRenderer;
import openrsc.maprender.bake.ItemSpriteAtlasBaker;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;

/**
 * Every item each realm's server defines has a sprite in a realm bake's item atlas, which the bot lab draws every item
 * from: the atlas baked as a bake bakes it, from the client's cache in the checkout, and the items as the server loads
 * them for each realm (the lab's {@code realms.json}, which {@code BotDefsTest} keeps).
 */
class ItemSpritesTest {

    private static final Path CACHE = Path.of("..", "..", "clients", "openrsc", "Client_Base", "Cache");
    private static final Path REALMS = Path.of("..", "..", "web", "frontend", "src", "lab", "bots", "gamedata", "realms.json");

    @TempDir
    Path dir;

    @Test
    void everyItemOfBothRealmsHasASprite() throws Exception {
        ItemSpriteAtlasBaker.export(WorldRenderer.defs(CACHE.toString()), dir.toFile(), line -> {});
        JsonMapper json = JsonMapper.builder().build();
        Set<Integer> framed = new TreeSet<>();
        for (JsonNode f : json.readTree(dir.resolve("item-atlas.json").toFile()).get("frames")) {
            framed.add(f.get("id").asInt());
        }
        JsonNode items = json.readTree(Files.readString(REALMS)).get("items");
        Set<Integer> radium = new TreeSet<>();
        for (int id = 0; id < items.get("radium").size(); id++) {
            radium.add(id);
        }
        Set<Integer> kimchi = new TreeSet<>(radium);
        for (JsonNode row : items.get("kimchi")) {
            kimchi.add(row.get(0).asInt());
        }
        assertEquals(Set.of(), missing(radium, framed), "Radium's items without a sprite");
        assertEquals(Set.of(), missing(kimchi, framed), "Kimchi's items without a sprite");
    }

    private static Set<Integer> missing(Set<Integer> items, Set<Integer> framed) {
        Set<Integer> m = new TreeSet<>(items);
        m.removeAll(framed);
        return m;
    }
}

package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.map.FeedWorld;
import java.util.List;
import java.util.Set;
import openrsc.maprender.bake.RealmScene;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The 3D cards' live scenery, from the world's rows whole as the website reads them ({@link SiteWorlds}): what the public
 * is sent of it ({@code fastrsc.map.PublicSceneryTest}), nothing the feed flags in the wilderness nor in the hidden area.
 */
class CardSceneryTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO = "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,"
            + "\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    private static final int FLAGS = FeedWorld.COLUMNS.indexOf("flags");

    private final FeedWorld world = new FeedWorld(1);
    private long tick;

    private static String row(int id, int x, int z, @Nullable String name, int dir, boolean wild) {
        return "[" + key(x, z, dir) + "," + id + "," + x + "," + z + "," + (name == null ? "null" : "\"" + name + "\"") + ","
                + dir + (wild ? ",null".repeat(FLAGS - 6) + ",1" : "") + "]";
    }

    /** The feed's {@code WorldFeed.objectKey}. */
    private static long key(int x, int z, int dir) {
        return ((x & 0x1FFFL) << 16) | ((z & 0x1FFFL) << 3) | (dir & 7);
    }

    private void tick(String body) {
        tick++;
        world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":" + tick + "," + body + "}}"), tick * 640);
    }

    @Test
    void theCardsDrawTheSceneryThePublicIsSent() {
        world.apply(MAPPER.readTree(HELLO), 0);
        tick("\"full\":true,\"players\":{\"u\":[]},\"npcs\":{\"u\":[]},\"ground\":{\"u\":[]},\"objects\":{\"u\":["
                + String.join(",", row(97, 125, 650, "fire", 0, false), row(97, 221, 301, "fire", 0, true),
                        row(-1, 130, 652, null, 2, false), row(-1, 222, 302, null, 4, true), row(97, 300, 428, "fire", 0, false))
                + "]},\"walls\":{\"u\":[" + row(1, 134, 654, "Doorframe", 1, false) + "," + row(1, 230, 310, "Doorframe", 0, true)
                + "]}");
        assertEquals(Set.of(new RealmScene.Change(false, 97, 125, 650, 0), new RealmScene.Change(false, -1, 130, 652, 2),
                new RealmScene.Change(true, 1, 134, 654, 1)), Set.copyOf(RealmCard3d.scenery(world)),
                "the 3D cards draw what the public is sent");

        tick("\"objects\":{\"p\":[[" + key(130, 652, 2) + "," + FLAGS + ",1]],\"r\":[" + key(125, 650, 0) + ","
                + key(221, 301, 0) + "]},\"walls\":{\"r\":[" + key(134, 654, 1) + "," + key(230, 310, 0) + "]}");
        assertEquals(List.of(), RealmCard3d.scenery(world), "the 3D cards as the world booted");
    }
}

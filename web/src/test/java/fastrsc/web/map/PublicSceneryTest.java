package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.stream.Viewer;
import openrsc.maprender.bake.RealmScene;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The feed's live scenery ({@code objects}, {@code walls}: what differs from the world's boot) as the public and staff
 * are sent it: a fire lit and burnt out, a tree taken away (id -1), a door opened, in and out of the wilderness, and in
 * the hidden area unflagged. The public is sent a row's key, id, place, name and direction, and nothing the feed flags
 * in the wilderness or that stands in the hidden area, as an NPC's; a row flagged later goes from it. Staff, every row.
 * The 3D cards draw the public's.
 */
class PublicSceneryTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO = "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,"
            + "\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    private static final int FLAGS = FeedWorld.COLUMNS.indexOf("flags");

    private final FeedWorld world = new FeedWorld(1);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private long tick;

    /** A scenery row as the feed sends it: key, id, x, z, name (null for a removal), dir, and with {@code wild} flag 1. */
    private static String row(int id, int x, int z, @Nullable String name, int dir, boolean wild) {
        return "[" + key(x, z, dir) + "," + id + "," + x + "," + z + "," + (name == null ? "null" : "\"" + name + "\"") + ","
                + dir + (wild ? ",null".repeat(FLAGS - 6) + ",1" : "") + "]";
    }

    /** {@code BotLiveEncoder.objectKey}, the feed's {@code WorldFeed.objectKey}. */
    private static long key(int x, int z, int dir) {
        return ((x & 0x1FFFL) << 16) | ((z & 0x1FFFL) << 3) | (dir & 7);
    }

    private void tick(String body) {
        tick++;
        String frame = "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + "," + body + "}}";
        hub.publish(world, world.apply(MAPPER.readTree(frame), tick * 640));
    }

    /** A staff member's copy of the scenery classes, rebuilt from its frames. */
    private static final class Staff {
        final Viewer viewer = new Viewer(true);
        final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();

        Staff(WorldHub hub) throws InterruptedException {
            rows.put("objects", new LinkedHashMap<>());
            rows.put("walls", new LinkedHashMap<>());
            hub.join(Subs.of(viewer.client), "token", WorldHub.FIRST);
            next();
        }

        void next() throws InterruptedException {
            JsonNode d = viewer.next("world");
            for (Map.Entry<String, Map<Long, List<@Nullable Object>>> e : rows.entrySet()) {
                if (d.path("full").asBoolean()) {
                    e.getValue().clear();
                }
                JsonNode c = d.path(e.getKey());
                for (JsonNode r : c.path("u")) {
                    List<@Nullable Object> row = new ArrayList<>();
                    r.forEach(v -> row.add(v.isNull() ? null : v.isString() ? v.asString() : v.asLong()));
                    e.getValue().put(r.get(0).asLong(), row);
                }
                for (JsonNode p : c.path("p")) {
                    List<@Nullable Object> row = e.getValue().get(p.get(0).asLong());
                    assertNotNull(row, "a patch of a row staff were not sent: " + p);
                    for (int k = 1; k + 1 < p.size(); k += 2) {
                        int col = p.get(k).asInt();
                        while (row.size() <= col) {
                            row.add(null);
                        }
                        JsonNode v = p.get(k + 1);
                        row.set(col, v.isNull() ? null : v.isString() ? v.asString() : v.asLong());
                    }
                }
                for (JsonNode r : c.path("r")) {
                    e.getValue().remove(r.asLong());
                }
            }
        }
    }

    @Test
    void thePublicIsSentTheSceneryOutOfTheWildernessAndTheHiddenAreaAndStaffAllOfIt() throws Exception {
        hub.publish(world, world.apply(MAPPER.readTree(HELLO), 0));
        AnonymousViewer anon = new AnonymousViewer(hub, List.of());
        Staff staff = new Staff(hub);
        anon.nextWorld();

        tick("\"full\":true,\"players\":{\"u\":[]},\"npcs\":{\"u\":[]},\"ground\":{\"u\":[]},\"objects\":{\"u\":["
                + String.join(",", row(97, 125, 650, "fire", 0, false), row(97, 221, 301, "fire", 0, true),
                        row(-1, 130, 652, null, 2, false), row(-1, 222, 302, null, 4, true), row(97, 300, 428, "fire", 0, false))
                + "]},\"walls\":{\"u\":[" + row(1, 134, 654, "Doorframe", 1, false) + "," + row(1, 230, 310, "Doorframe", 0, true)
                + "]}");
        anon.nextWorld();
        staff.next();
        assertEquals(Set.of(key(125, 650, 0), key(130, 652, 2)), anon.rows.get("objects").keySet(),
                "the fire and the tree taken away out of the wilderness; not the fire or removal in it, nor the fire in the"
                        + " hidden area");
        assertEquals(Set.of(key(134, 654, 1)), anon.rows.get("walls").keySet(), "the door opened out of the wilderness");
        assertEquals(Arrays.asList(key(125, 650, 0), 97L, 125L, 650L, "fire", 0L),
                anon.rows.get("objects").get(key(125, 650, 0)), "its key, id, place, name and direction, no flags");
        assertEquals(Arrays.asList(key(130, 652, 2), -1L, 130L, 652L, null, 2L), anon.rows.get("objects").get(key(130, 652, 2)),
                "a removal is sent as one");
        assertEquals(5, staff.rows.get("objects").size(), "staff are sent every row");
        assertEquals(2, staff.rows.get("walls").size());
        assertEquals(Set.of(new RealmScene.Change(false, 97, 125, 650, 0), new RealmScene.Change(false, -1, 130, 652, 2),
                new RealmScene.Change(true, 1, 134, 654, 1)), Set.copyOf(RealmCard3d.scenery(world)),
                "the 3D cards draw what the public is sent");

        tick("\"objects\":{\"p\":[[" + key(130, 652, 2) + "," + FLAGS + ",1]],\"r\":[" + key(125, 650, 0) + ","
                + key(221, 301, 0) + "]},\"walls\":{\"r\":[" + key(134, 654, 1) + "," + key(230, 310, 0) + "]}");
        anon.nextWorld();
        staff.next();
        assertTrue(anon.rows.get("objects").isEmpty(), "the fires burnt out, and the removal flagged in the wilderness gone");
        assertTrue(anon.rows.get("walls").isEmpty(), "the doors closed again");
        assertEquals(Set.of(key(130, 652, 2), key(222, 302, 4), key(300, 428, 0)), staff.rows.get("objects").keySet());
        assertTrue(staff.rows.get("walls").isEmpty());
        assertEquals(List.of(), RealmCard3d.scenery(world), "the 3D cards as the world booted");
    }
}

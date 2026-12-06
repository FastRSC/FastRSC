package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Ground items as each audience is sent them, by whether the feed marks them public ({@link FeedWorld#PUBLIC_ITEM}):
 * a public viewer is sent only an item every player sees, in a seed, a reconnect's seed, a delta's new rows and a full
 * snapshot alike, and an item that turns public as an add in the frame it does, with nothing of its private stretch;
 * staff are sent every item, the private ones with {@link FeedWorld#PRIVATE_ITEM}, so the page can mark them. A feed
 * that marks no item shows the public none.
 */
class PublicPrivateGroundTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    private static final int FLAGS = WorldWire.COLUMNS.indexOf("flags");
    private static final int AMOUNT = WorldWire.COLUMNS.indexOf("group|amount");
    private static final long PUBLIC = FeedWorld.PUBLIC_ITEM;
    private static final long PRIVATE = FeedWorld.PRIVATE_ITEM;

    /** A ground item row: key, item id, place, the flags given (0 for none), the amount. */
    private static String item(int key, int id, int x, int z, long flags, int amount) {
        return "[" + key + "," + id + "," + x + "," + z + ",null".repeat(14) + "," + (flags == 0 ? "null" : flags) + ","
                + amount + "]";
    }

    /** A feed of one world, a tick a frame. */
    private static final class Feed {
        final FeedWorld world = new FeedWorld(1);
        final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
        long tick;

        Feed() {
            hub.publish(world, world.apply(MAPPER.readTree(HELLO), 0));
        }

        void tick(String body) {
            tick++;
            String frame = "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + (body.isEmpty() ? "" : "," + body) + "}}";
            hub.publish(world, world.apply(MAPPER.readTree(frame), tick * 640));
        }

        void full(String body) {
            tick("\"full\":true," + body);
        }
    }

    /** A staff member's copy of the world, rebuilt from its frames. */
    private static final class Staff {
        final Viewer viewer = new Viewer(true);
        final Map<Long, List<@Nullable Object>> ground = new LinkedHashMap<>();

        Staff(Feed f, String token) throws InterruptedException {
            f.hub.join(Subs.of(viewer.client), token, WorldHub.FIRST);
            next();
        }

        void next() throws InterruptedException {
            JsonNode d = viewer.next("world");
            if (d.path("full").asBoolean()) {
                ground.clear();
            }
            JsonNode c = d.path("ground");
            for (JsonNode row : c.path("u")) {
                ground.put(row.get(0).asLong(), values(row));
            }
            for (JsonNode p : c.path("p")) {
                List<@Nullable Object> row = ground.get(p.get(0).asLong());
                assertNotNull(row, "a patch of a row staff were not sent: " + p);
                for (int k = 1; k + 1 < p.size(); k += 2) {
                    int col = p.get(k).asInt();
                    while (row.size() <= col) {
                        row.add(null);
                    }
                    row.set(col, p.get(k + 1).isNull() ? null : p.get(k + 1).asLong());
                }
            }
            for (JsonNode r : c.path("r")) {
                ground.remove(r.asLong());
            }
        }

        long flags(long key) {
            List<@Nullable Object> row = ground.get(key);
            assertNotNull(row, "staff hold item " + key);
            return FLAGS < row.size() && row.get(FLAGS) instanceof Long f ? f : 0;
        }
    }

    @Test
    void aPrivateItemReachesStaffMarkedAndThePublicOnlyFromTheFrameItTurnsPublic() throws Exception {
        Feed f = new Feed();
        AnonymousViewer anon = new AnonymousViewer(f.hub, List.of());
        anon.nextWorld();
        f.full("\"ground\":{\"u\":[" + item(1, 10, 130, 650, PUBLIC, 5) + "," + item(2, 10, 131, 650, 0, 7) + ","
                + item(3, 1288, 132, 650, 0, 1) + "," + item(4, 10, 220, 300, 1 | PUBLIC, 9) + "]}");
        anon.nextWorld();
        assertEquals(
                Set.of(1L), anon.rows.get("ground").keySet(), "the public item; not the private ones, nor the wild's");
        Staff staff = new Staff(f, "token");
        assertEquals(Set.of(1L, 2L, 3L, 4L), staff.ground.keySet(), "staff hold every item");
        assertEquals(PUBLIC, staff.flags(1));
        assertEquals(PRIVATE, staff.flags(2), "a private one, marked for the page");
        assertEquals(PRIVATE, staff.flags(3));
        assertEquals(1 | PUBLIC, staff.flags(4), "the wild's, as the feed sent it");

        AnonymousViewer reconnect = new AnonymousViewer(f.hub, List.of());
        reconnect.nextWorld();
        assertEquals(Set.of(1L), reconnect.rows.get("ground").keySet(), "a reconnect's seed: the public item alone");

        // Private: restacked, a new drop, taken. The public is sent nothing of it.
        f.tick("\"ground\":{\"u\":[" + item(5, 20, 133, 650, 0, 1) + "],\"p\":[[2,19,8]],\"r\":[3]}");
        staff.next();
        assertEquals(Set.of(1L, 2L, 4L, 5L), staff.ground.keySet());
        assertEquals(8L, staff.ground.get(2L).get(AMOUNT), "staff see the restack");
        anon.drainQuiet();
        reconnect.drainQuiet();

        // The owner's time runs out: the bit's patch is an add for the public, in that frame.
        f.tick("\"ground\":{\"p\":[[2,18," + PUBLIC + "]]}");
        JsonNode d = anon.nextWorld();
        JsonNode added = d.path("ground").path("u");
        assertEquals(1, added.size(), "one add: " + d);
        assertEquals(List.of(2L, 10L, 131L, 650L), values(added.get(0)).subList(0, 4), "the item, at its place");
        assertEquals(8L, values(added.get(0)).get(AMOUNT), "its amount now, not as it was dropped");
        assertTrue(
                values(added.get(0)).size() <= FLAGS || values(added.get(0)).get(FLAGS) == null,
                "no flags to the public");
        assertFalse(d.path("ground").has("p"), "an add, not a patch of a row it never held");
        assertEquals(Set.of(1L, 2L), anon.rows.get("ground").keySet());
        reconnect.nextWorld();
        assertEquals(Set.of(1L, 2L), reconnect.rows.get("ground").keySet(), "every public viewer");
        staff.next();
        assertEquals(PUBLIC, staff.flags(2), "staff are sent the bit, the private mark gone");

        AnonymousViewer late = new AnonymousViewer(f.hub, List.of());
        late.nextWorld();
        assertEquals(Set.of(1L, 2L), late.rows.get("ground").keySet(), "and a later seed");

        // A full snapshot, as after a feed's resync: the item still private is left out, the new public one is sent.
        f.full("\"ground\":{\"u\":[" + item(1, 10, 130, 650, PUBLIC, 5) + "," + item(2, 10, 131, 650, PUBLIC, 8) + ","
                + item(5, 20, 133, 650, 0, 1) + "," + item(6, 20, 134, 650, PUBLIC, 1) + "]}");
        for (AnonymousViewer v : List.of(anon, reconnect, late)) {
            v.nextWorld();
            assertEquals(Set.of(1L, 2L, 6L), v.rows.get("ground").keySet(), "after a full snapshot");
        }
        f.tick("\"ground\":{\"r\":[5]}");
        staff.next();
        staff.next();
        assertFalse(staff.ground.containsKey(5L));
        anon.drainQuiet();
        reconnect.drainQuiet();
        late.drainQuiet();
    }

    /** A feed that marks no item public, as one from before the bit: the public is shown no item; staff, every one. */
    @Test
    void aFeedThatMarksNoItemShowsThePublicNone() throws Exception {
        Feed f = new Feed();
        AnonymousViewer anon = new AnonymousViewer(f.hub, List.of());
        anon.nextWorld();
        f.full("\"npcs\":{\"u\":[[3,11,130,651,\"Man\",0,null,7,7,9]]},\"ground\":{\"u\":["
                + item(1, 10, 130, 650, 0, 5) + "," + item(2, 20, 131, 650, 0, 1) + "]}");
        anon.nextWorld();
        assertEquals(Set.of(3L), anon.rows.get("npcs").keySet(), "the rest of the world is shown");
        assertTrue(anon.rows.get("ground").isEmpty(), "no ground item");
        f.tick("\"ground\":{\"u\":[" + item(3, 10, 132, 650, 0, 2) + "],\"p\":[[1,19,6]]}");
        anon.drainQuiet();
        Staff staff = new Staff(f, "token");
        assertEquals(Set.of(1L, 2L, 3L), staff.ground.keySet());
        assertEquals(PRIVATE, staff.flags(1), "each one marked private for staff");
    }

    private static List<@Nullable Object> values(JsonNode row) {
        List<@Nullable Object> out = new ArrayList<>();
        row.forEach(n -> out.add(n.isNull() ? null : n.isIntegralNumber() ? (Object) n.asLong() : n.asString()));
        return out;
    }
}

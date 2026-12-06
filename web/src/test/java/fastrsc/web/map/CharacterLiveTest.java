package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import openrsc.livemap.live.WorldWire;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The staff character page's live view of a character ({@link CharacterLive}): found in its world's feed by name, its
 * tile and floor, what it holds once the feed is asked for it, the feed asked only while the view is open, and invisible
 * staff of a senior group not shown.
 */
class CharacterLiveTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

    private final FeedWorld world = new FeedWorld(3);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private final List<Set<Long>> asked = new CopyOnWriteArrayList<>();

    private void publish(String frame) {
        hub.publish(world, world.apply(MAPPER.readTree(frame), 1_000));
    }

    private void publish(WorldWire.Details d) {
        WorldWire.Frame f = new WorldWire.Decoder().decode(WorldWire.details(d.tick(), d.players()));
        hub.publish(world, world.apply(f, 1_000));
    }

    /** A player row: key, tile, name, hits, combat level, flags and group. */
    private static String player(int key, int x, int z, String name, int flags, int group) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,7,10,23,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + "," + group + "]";
    }

    private void start() {
        world.askWith(asked::add);
        publish("{\"e\":\"hello\",\"d\":{\"world\":3,\"realm\":\"radium\",\"name\":\"W3\",\"interval\":1,\"columns\":" + COLUMNS + "}}");
        publish("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":[" + player(0, 120, 648, "Wren", 0, 10) + ","
                + player(1, 200, 1600, "Owl", (int) FeedWorld.HIDDEN_STAFF, StaffRules.ADMIN) + "]}}}");
    }

    @Test
    void aCharacterOnlineIsFoundByNameAndWhatItHoldsFollows() {
        start();
        try (CharacterLive live = new CharacterLive(hub, 3, "WREN", StaffRules.MOD)) {
            Map<String, Object> now = live.now();
            assertNotNull(now);
            assertEquals(3, now.get("world"));
            assertEquals(120L, now.get("x"));
            assertEquals(648L, now.get("y"));
            assertEquals(0L, now.get("floor"));
            assertEquals(7L, now.get("hp"));
            assertEquals(23L, now.get("combat"));
            assertNull(now.get("inventory"), "nothing held until the feed has sent it");
            assertEquals(Set.of(0L), asked.getLast(), "the feed is asked for the character's details");

            publish(new WorldWire.Details(101, List.of(new WorldWire.PlayerDetails(0, "Wren",
                    List.of(new WorldWire.Held(10, 25, 0), new WorldWire.Held(1277, 1, WorldWire.HELD_WIELDED)),
                    List.of(new WorldWire.Held(546, 300, WorldWire.HELD_NOTED))))));
            now = live.now();
            assertNotNull(now);
            assertEquals(List.of(Map.of("item", 10L, "amount", 25L, "noted", false, "worn", false),
                    Map.of("item", 1277L, "amount", 1L, "noted", false, "worn", true)), now.get("inventory"));
            assertEquals(List.of(Map.of("item", 546L, "amount", 300L, "noted", true, "worn", false)), now.get("bank"));

            publish("{\"e\":\"tick\",\"d\":{\"tick\":102,\"players\":{\"u\":[" + player(0, 121, 648 + 944, "Wren", 0, 10) + "]}}}");
            now = live.now();
            assertNotNull(now);
            assertEquals(1L, now.get("floor"), "a tile of the first floor");
            assertEquals(648L, now.get("y"));

            publish("{\"e\":\"tick\",\"d\":{\"tick\":103,\"players\":{\"r\":[0]}}}");
            assertNull(live.now(), "logged out: no longer shown");
        }
        assertTrue(asked.getLast().isEmpty(), "the asking ends with the view");
    }

    @Test
    void invisibleSeniorStaffAreNotShown() {
        start();
        try (CharacterLive mod = new CharacterLive(hub, 3, "Owl", StaffRules.MOD)) {
            assertNull(mod.now());
        }
        try (CharacterLive owner = new CharacterLive(hub, 3, "Owl", StaffRules.OWNER)) {
            Map<String, Object> now = owner.now();
            assertNotNull(now);
            assertEquals(1L, now.get("floor"));
        }
        try (CharacterLive elsewhere = new CharacterLive(hub, 4, "Wren", StaffRules.OWNER)) {
            assertNull(elsewhere.now(), "a world the hub has not");
        }
    }
}

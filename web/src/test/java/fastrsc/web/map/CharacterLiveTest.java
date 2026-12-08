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
 * The staff character page's live view of a character ({@link CharacterLive}): found by name in whichever of its realm's
 * worlds shows it, its tile and floor, what it holds once the feed is asked for it, the feed asked only while the view
 * is open, a hop to another of the worlds followed, and invisible staff of a senior group not shown.
 */
class CharacterLiveTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

    private final FeedWorld world = new FeedWorld(3);
    private final FeedWorld other = new FeedWorld(4);
    private final WorldHub hub = new WorldHub(List.of(world, other), ViewScope.PUBLIC, MAPPER);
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
        try (CharacterLive live = new CharacterLive(hub, Set.of(3), "WREN", StaffRules.MOD)) {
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

    /**
     * The skills, quests, cache, fatigue and equipment follow as the feed sends them, each as the stored character's, a
     * record that leaves a part out keeping what came before; a JSON feed's records the same.
     */
    @Test
    void theOtherDetailsFollowEachKeptUntilSentAgain() {
        start();
        try (CharacterLive live = new CharacterLive(hub, Set.of(3), "Wren", StaffRules.MOD)) {
            assertNull(live.now().get("skills"), "nothing until the feed has sent it");
            Map<String, Object> cache = new java.util.LinkedHashMap<>();
            cache.put("ticket", 5);
            cache.put("last_spell_cast", 77L);
            cache.put("a_flag", true);
            cache.put("a_name", "Wren");
            publish(new WorldWire.Details(101, List.of(new WorldWire.PlayerDetails(0, "Wren", List.of(), List.of(),
                    List.of(new WorldWire.Skill(9, 10, 4_600), new WorldWire.Skill(1, 1, 0)),
                    List.of(new WorldWire.QuestStage(2, -1), new WorldWire.QuestStage(7, 3)), cache, 1_200L,
                    List.of(new WorldWire.Worn(4, 1277, 1, 0))))));
            Map<String, Object> now = live.now();
            assertEquals(List.of(Map.of("current", 9L, "max", 10L, "experience", 1_150L),
                    Map.of("current", 1L, "max", 1L, "experience", 0L)), now.get("skills"), "whole experience, the feed's quarter points over 4");
            assertEquals(List.of(Map.of("id", 2L, "stage", -1L), Map.of("id", 7L, "stage", 3L)), now.get("quests"));
            assertEquals(List.of(Map.of("key", "a_flag", "type", "boolean", "value", "true"),
                    Map.of("key", "a_name", "type", "string", "value", "Wren"),
                    Map.of("key", "last_spell_cast", "type", "long", "value", "77"),
                    Map.of("key", "ticket", "type", "int", "value", "5")), now.get("cache"), "by key");
            assertEquals(1_200L, now.get("fatigue"));
            assertEquals(List.of(Map.of("slot", 4L, "item", 1277L, "amount", 1L, "noted", false)), now.get("equipment"));

            publish(new WorldWire.Details(102, List.of(new WorldWire.PlayerDetails(0, "Wren", null, null, null, null, null,
                    1_300L, null))));
            now = live.now();
            assertEquals(1_300L, now.get("fatigue"));
            assertEquals(2, ((List<?>) now.get("skills")).size(), "the skills kept");
            assertEquals(List.of(), now.get("inventory"), "the inventory kept");

            publish("{\"e\":\"details\",\"d\":{\"tick\":103,\"players\":[{\"key\":0,\"name\":\"Wren\",\"quests\":[[2,-1]],"
                    + "\"cache\":[[\"ticket\",0,6]],\"skills\":[[8,10,4703]]}]}}");
            now = live.now();
            assertEquals(List.of(Map.of("id", 2L, "stage", -1L)), now.get("quests"));
            assertEquals(List.of(Map.of("key", "ticket", "type", "int", "value", "6")), now.get("cache"));
            assertEquals(List.of(Map.of("current", 8L, "max", 10L, "experience", 1_175L)), now.get("skills"), "a part of a point dropped");
            assertEquals(1_300L, now.get("fatigue"), "the fatigue kept");
        }
    }

    @Test
    void invisibleSeniorStaffAreNotShown() {
        start();
        try (CharacterLive mod = new CharacterLive(hub, Set.of(3), "Owl", StaffRules.MOD)) {
            assertNull(mod.now());
        }
        try (CharacterLive owner = new CharacterLive(hub, Set.of(3), "Owl", StaffRules.OWNER)) {
            Map<String, Object> now = owner.now();
            assertNotNull(now);
            assertEquals(1L, now.get("floor"));
        }
        try (CharacterLive elsewhere = new CharacterLive(hub, Set.of(5), "Wren", StaffRules.OWNER)) {
            assertNull(elsewhere.now(), "a world the hub has not");
        }
    }

    @Test
    void aHopToAnotherWorldOfTheRealmIsFollowed() {
        start();
        other.askWith(asked::add);
        hub.publish(other, other.apply(MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":4,\"realm\":\"radium\","
                + "\"name\":\"W4\",\"interval\":1,\"columns\":" + COLUMNS + "}}"), 1_000));
        hub.publish(other, other.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true}}"), 1_000));
        try (CharacterLive live = new CharacterLive(hub, Set.of(3, 4), "Wren", StaffRules.MOD)) {
            assertEquals(3, live.now().get("world"));
            publish("{\"e\":\"tick\",\"d\":{\"tick\":101,\"players\":{\"r\":[0]}}}");
            assertNull(live.now(), "between the worlds");
            assertTrue(asked.getLast().isEmpty(), "world 3 is no longer asked");
            hub.publish(other, other.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":101,\"players\":{\"u\":["
                    + player(5, 130, 650, "Wren", 0, 10) + "]}}}"), 1_000));
            Map<String, Object> now = live.now();
            assertNotNull(now);
            assertEquals(4, now.get("world"));
            assertEquals(130L, now.get("x"));
            assertEquals(Set.of(5L), asked.getLast(), "world 4 is asked for it");
        }
        assertTrue(asked.getLast().isEmpty());
    }
}

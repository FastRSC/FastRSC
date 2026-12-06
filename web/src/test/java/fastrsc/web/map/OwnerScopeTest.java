package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A session owning characters ({@link OwnerScope}) through the hub: its own characters in full wherever they stand,
 * their inventories and banks, and in the wilderness only what they see, players and NPCs within their view of mobs and
 * ground items within their view of the ground; another session, owning none of them, and an anonymous viewer, nothing
 * there.
 */
class OwnerScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

    private final FeedWorld world = new FeedWorld(1);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
    private final List<Set<Long>> asked = new CopyOnWriteArrayList<>();

    private void publish(String frame) {
        hub.publish(world, world.apply(MAPPER.readTree(frame), 1_000));
    }

    private static String player(int key, int x, int z, String name, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private static String npc(int key, int x, int z, String name) {
        return "[" + key + ",50," + x + "," + z + ",\"" + name
                + "\",2,null,7,7,21,null,null,null,null,null,null,null,null," + (wild(x, z) ? 1 : "null") + "]";
    }

    private static String item(int key, int x, int z) {
        return "[" + key + ",526," + x + "," + z
                + ",null,null,null,null,null,null,null,null,null,null,null,null,null,null,"
                + (32 | (wild(x, z) ? 1 : 0)) + ",1]";
    }

    private static boolean wild(int x, int z) {
        return AnonymousViewer.inWilderness(x, z);
    }

    /**
     * Owner in Lumbridge and Wildling in the wilderness, both owned; around Wildling at 218,380: Near 8 tiles off
     * (within its view of mobs), Between 18 tiles east (outside it, inside its view of the ground), Far 42 east
     * (outside both), Shy within view but opted out; a Skeleton within view and one between; an item within each view and
     * one outside both. Townie in Lumbridge, owned by nobody here.
     */
    private void start() {
        world.askWith(asked::add);
        publish("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + COLUMNS + "}}");
        publish("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":["
                + String.join(
                        ",",
                        player(0, 130, 652, "Owner", 0),
                        player(1, 133, 652, "Townie", 0),
                        player(2, 218, 380, "Wildling", 1),
                        player(3, 224, 386, "Near", 1),
                        player(4, 236, 380, "Between", 1),
                        player(5, 260, 380, "Far", 1),
                        player(6, 220, 380, "Shy", 1 | 2))
                + "]},\"npcs\":{\"u\":[" + npc(1, 214, 376, "Skeleton") + "," + npc(2, 238, 376, "Skeleton")
                + "]},\"ground\":{\"u\":[" + item(1, 222, 382) + "," + item(2, 238, 384) + "," + item(3, 262, 384)
                + "]}}}");
    }

    /** A viewer's rows rebuilt from its world frames, and the other frames it was sent. */
    private static final class Seen {
        final Viewer viewer = new Viewer(true);
        final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();
        final List<JsonNode> details = new ArrayList<>();
        final List<String> frames = new ArrayList<>();
        WorldHub.Watcher watcher;

        Seen() {
            for (String cls : FeedWorld.CLASSES) {
                rows.put(cls, new LinkedHashMap<>());
            }
        }

        /** Reads every frame sent within {@code ms} of the last. */
        Seen read(long ms) throws InterruptedException {
            for (String f; (f = viewer.sent.poll(ms, TimeUnit.MILLISECONDS)) != null; ) {
                frames.add(f);
                JsonNode n = MAPPER.readTree(f);
                switch (n.get("e").asString()) {
                    case "world" -> apply(n.get("d"));
                    case "details" -> details.add(n.get("d"));
                    default -> {}
                }
            }
            return this;
        }

        private void apply(JsonNode d) {
            if (d.path("full").asBoolean()) {
                rows.values().forEach(Map::clear);
            }
            for (String cls : FeedWorld.CLASSES) {
                Map<Long, List<@Nullable Object>> pool = rows.get(cls);
                for (JsonNode row : d.path(cls).path("u")) {
                    List<@Nullable Object> r = new ArrayList<>();
                    row.forEach(v -> r.add(v.isNull() ? null : v.isString() ? v.asString() : v.asLong()));
                    pool.put(row.get(0).asLong(), r);
                }
                for (JsonNode p : d.path(cls).path("p")) {
                    List<@Nullable Object> r = pool.get(p.get(0).asLong());
                    assertNotNull(r, "a patch of a row not sent: " + p);
                    for (int k = 1; k + 1 < p.size(); k += 2) {
                        while (r.size() <= p.get(k).asInt()) {
                            r.add(null);
                        }
                        JsonNode v = p.get(k + 1);
                        r.set(p.get(k).asInt(), v.isNull() ? null : v.isString() ? v.asString() : v.asLong());
                    }
                }
                for (JsonNode r : d.path(cls).path("r")) {
                    assertNotNull(pool.remove(r.asLong()), "a removal of a row not sent: " + r);
                }
            }
        }

        /** The tiles of the rows of {@code cls} held, each {@code "x,z"}. */
        Set<String> tiles(String cls) {
            Set<String> out = new java.util.TreeSet<>();
            for (List<@Nullable Object> r : rows.get(cls).values()) {
                out.add(r.get(2) + "," + r.get(3));
            }
            return out;
        }

        /** The key of the player row at {@code x}, {@code z}; null for none. */
        @Nullable
        Long playerAt(long x, long z) {
            for (Map.Entry<Long, List<@Nullable Object>> e : rows.get("players").entrySet()) {
                if (e.getValue().get(2).equals(x) && e.getValue().get(3).equals(z)) {
                    return e.getKey();
                }
            }
            return null;
        }
    }

    private Seen owner(String session, String... owns) throws InterruptedException {
        Seen s = new Seen();
        s.watcher = hub.joinOwner(Subs.of(s.viewer.client), session, Set.of(owns), WorldHub.FIRST);
        return s.read(300);
    }

    @Test
    void anOwnerSeesItsCharactersAndOnlyWhatTheySeeInTheWilderness() throws Exception {
        start();
        Seen own = owner("own", "OWNER", "wildling");
        assertEquals(
                Set.of("130,652", "133,652", "218,380", "224,386"),
                own.tiles("players"),
                "both owned, Townie in Lumbridge, and Near; not Between, Far nor the opted-out Shy");
        assertEquals(Set.of("214,376"), own.tiles("npcs"), "the Skeleton in view of mobs, not the one between");
        assertEquals(
                Set.of("222,382", "238,384"),
                own.tiles("ground"),
                "the items in view of the ground, not the one beyond");
        List<@Nullable Object> wildling = own.rows.get("players").get(own.playerAt(218, 380));
        assertEquals("Wildling", wildling.get(WorldWire.NAME), "an own character in full, its name included");
        assertEquals(1L, wildling.get(WorldWire.FLAGS));
        List<@Nullable Object> near = own.rows.get("players").get(own.playerAt(224, 386));
        assertTrue(
                near.size() <= WorldWire.NAME || near.get(WorldWire.NAME) == null,
                "another player as the public is sent one: " + near);
        assertNull(own.rows.get("players").get(own.playerAt(133, 652)).get(WorldWire.NAME), "Townie without its name");

        Seen other = owner("other", "Someone");
        assertEquals(Set.of("130,652", "133,652"), other.tiles("players"), "another session's view: the public's");
        assertEquals(Set.of(), other.tiles("npcs"));
        assertEquals(Set.of(), other.tiles("ground"));

        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Wildling", "Owner", "Near", "Townie"));
        anon.nextWorld();
        assertEquals(2, anon.rows.get("players").size(), "Owner and Townie, nameless");

        // Wildling steps four tiles east: Between comes within its view of mobs.
        publish("{\"e\":\"tick\",\"d\":{\"tick\":101,\"players\":{\"p\":[[2,2,222]]}}}");
        own.read(300);
        assertEquals(Set.of("130,652", "133,652", "222,380", "224,386", "236,380"), own.tiles("players"));
        assertEquals(Set.of("130,652", "133,652"), other.read(300).tiles("players"));
        anon.drainQuiet();

        // Near walks out of the wilderness and the hidden area: the public is sent it under the id the owner knows it
        // by.
        long nearOwn = own.playerAt(224, 386);
        publish("{\"e\":\"tick\",\"d\":{\"tick\":102,\"players\":{\"p\":[[3,3,460,18,null]]}}}");
        own.read(300);
        anon.nextWorld();
        assertEquals(nearOwn, findKey(anon, 224, 460));
        assertEquals(nearOwn, (long) own.playerAt(224, 460), "and the owner keeps it under the same id");

        // Wildling logs out: the wilderness goes blank for its owner again.
        publish("{\"e\":\"tick\",\"d\":{\"tick\":103,\"players\":{\"r\":[2]}}}");
        own.read(300);
        assertEquals(Set.of("130,652", "133,652", "224,460"), own.tiles("players"));
        assertEquals(Set.of(), own.tiles("npcs"));
        assertEquals(Set.of(), own.tiles("ground"));
    }

    private static long findKey(AnonymousViewer anon, long x, long z) {
        for (Map.Entry<Long, List<@Nullable Object>> e :
                anon.rows.get("players").entrySet()) {
            if (e.getValue().get(2).equals(x) && e.getValue().get(3).equals(z)) {
                return e.getKey();
            }
        }
        return -1;
    }

    @Test
    void anOwnerIsSentWhatItsOwnCharactersHoldAndNobodyElses() throws Exception {
        start();
        Seen own = owner("own", "Owner", "Wildling");
        Seen other = owner("other", "Someone");
        long wildling = own.playerAt(218, 380);
        long near = own.playerAt(224, 386);
        long ownerInTown = own.playerAt(130, 652);
        long ownerAsOther = other.playerAt(130, 652);

        hub.inspect(other.watcher, ownerAsOther);
        hub.inspect(own.watcher, near);
        assertTrue(asked.isEmpty() || asked.getLast().isEmpty(), "nobody's asked for: " + asked);
        hub.inspect(own.watcher, wildling);
        assertEquals(Set.of(2L), asked.getLast(), "the feed's key of the owner's own character");
        hub.publish(
                world,
                world.apply(
                        new WorldWire.Details(
                                101,
                                List.of(
                                        new WorldWire.PlayerDetails(
                                                2, "Wildling", List.of(new WorldWire.Held(10, 5, 0)), List.of()),
                                        new WorldWire.PlayerDetails(
                                                0, "Owner", List.of(new WorldWire.Held(10, 9, 0)), List.of()))),
                        1_000));
        own.read(300);
        other.read(300);
        // Each session told at once that none will come of a character not its own.
        assertEquals(List.of(near), keysOf(own.details, true), own.details.toString());
        assertEquals(List.of(ownerAsOther), keysOf(other.details, true), other.details.toString());
        assertEquals(List.of(wildling), keysOf(own.details, false), "under the owner's key for it");
        assertEquals(List.of(), keysOf(other.details, false), "another session is never sent them");

        // The owner's other character: watched once inspected, and sent what the feed says of it then.
        hub.inspect(own.watcher, ownerInTown);
        assertEquals(Set.of(0L), asked.getLast());
        hub.publish(
                world,
                world.apply(
                        new WorldWire.Details(
                                102,
                                List.of(new WorldWire.PlayerDetails(
                                        0, "Owner", List.of(new WorldWire.Held(10, 9, 0)), List.of()))),
                        1_000));
        own.read(300);
        assertEquals(9, own.details.getLast().get("inv").get(0).get(1).asInt());
        for (String f : other.frames) {
            assertFalse(f.contains("\"inv\""), "another session was sent what a player holds: " + f);
        }
    }

    /** The keys of {@code details}' records that say none will come ({@code none}), or of those that hold. */
    private static List<Long> keysOf(List<JsonNode> details, boolean none) {
        List<Long> out = new ArrayList<>();
        for (JsonNode d : details) {
            if (d.path("none").asBoolean(false) == none) {
                out.add(d.get("key").asLong());
            }
        }
        return out;
    }

    @Test
    void anOwnersAudienceGoesWithItsLastViewer() throws Exception {
        start();
        Seen a = owner("own", "Wildling");
        Seen b = owner("own", "Wildling");
        assertEquals(a.tiles("players"), b.tiles("players"), "one session, one audience: the same rows");
        hub.leave(a.watcher);
        hub.leave(b.watcher);
        Seen c = owner("own", "Wildling");
        assertEquals(a.tiles("players"), c.tiles("players"), "a new audience seeded from the world as it stands");
    }
}
